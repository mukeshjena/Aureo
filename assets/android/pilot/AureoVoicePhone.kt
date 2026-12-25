package PKG

import android.content.Context
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.speech.tts.TextToSpeech
import android.speech.tts.UtteranceProgressListener

/** The phone's own speech engine: for other voices, other scripts, and whenever Aureo is not there. */
object AureoVoicePhone {
    private val main = Handler(Looper.getMainLooper())
    private var tts: TextToSpeech? = null
    private var ready = false
    private val waiting = ArrayList<() -> Unit>()

    // Guarded by `this`: read by the player while the engine answers on threads of its own.
    private var turn = 0
    private var left = 0
    private var due = 0L
    private var started: (() -> Unit)? = null

    /** Reads this after what it reads already. */
    fun add(c: Context, text: String, onStart: () -> Unit) {
        val mine: Int
        synchronized(this) {
            mine = turn
            left++
            started = onStart
            // An engine that never answers must not keep anyone waiting for ever.
            val now = SystemClock.elapsedRealtime()
            due = maxOf(due, now + 15_000L) + text.length * 120L
        }
        main.post { if (mine == turn) say(c.applicationContext, mine, text, true) }
    }

    @Synchronized fun busy(): Boolean {
        if (left > 0 && SystemClock.elapsedRealtime() > due) left = 0
        return left > 0
    }

    fun stop() {
        synchronized(this) {
            turn++
            left = 0
            due = 0L
            started = null
        }
        main.post {
            try {
                tts?.stop()
            } catch (e: Exception) {
            }
        }
    }

    /** The voices to choose from as JSON; "[]" when the phone has no engine. */
    fun list(c: Context, then: (String) -> Unit) {
        main.post { withEngine(c.applicationContext) { then(tts?.let { PilotVoices.list(it) } ?: "[]") } }
    }

    private fun ended(mine: Int) {
        synchronized(this) { if (mine == turn && left > 0) left-- }
    }

    private fun say(c: Context, mine: Int, text: String, again: Boolean): Unit = withEngine(c) {
        val engine = tts
        if (mine != turn) return@withEngine
        if (engine == null) {
            ended(mine)
            return@withEngine
        }
        try {
            PilotVoices.apply(engine, c, text)
            engine.setOnUtteranceProgressListener(object : UtteranceProgressListener() {
                override fun onStart(id: String?) {
                    synchronized(this@AureoVoicePhone) { if (id != null && id.startsWith("$turn-")) started else null }?.invoke()
                }
                override fun onDone(id: String?) = over(id)
                @Deprecated("Deprecated in Java")
                override fun onError(id: String?) = over(id)
                override fun onStop(id: String?, interrupted: Boolean) = over(id)
                private fun over(id: String?) {
                    if (id != null && id.endsWith("-last")) id.substringBefore('-').toIntOrNull()?.let { ended(it) }
                }
            })
            val pieces = text.chunked(TextToSpeech.getMaxSpeechInputLength() - 1)
            pieces.forEachIndexed { i, piece ->
                val id = "$mine-" + (if (i == pieces.lastIndex) "last" else "$i")
                if (engine.speak(piece, TextToSpeech.QUEUE_ADD, null, id) != TextToSpeech.SUCCESS) {
                    // The engine was updated or ended since the last time.
                    drop()
                    if (again && i == 0) say(c, mine, text, false) else ended(mine)
                    return@withEngine
                }
            }
        } catch (e: Exception) {
            ended(mine)
        }
    }

    private fun drop() {
        try {
            tts?.shutdown()
        } catch (e: Exception) {
        }
        tts = null
        ready = false
    }

    /** Main thread only. Runs `then` once the engine is there, or has turned out to be missing. */
    private fun withEngine(c: Context, then: () -> Unit) {
        if (ready) {
            then()
            return
        }
        waiting.add(then)
        if (tts != null) return
        // Google's engine has the most natural voices; fall back to the phone's own.
        val google = "com.google.android.tts"
        val hasGoogle = try {
            c.packageManager.getPackageInfo(google, 0)
            true
        } catch (e: Exception) {
            false
        }
        val onReady = TextToSpeech.OnInitListener { status ->
            main.post {
                if (status == TextToSpeech.SUCCESS) ready = true else drop()
                val all = ArrayList(waiting)
                waiting.clear()
                all.forEach { it() }
            }
        }
        tts = if (hasGoogle) TextToSpeech(c, onReady, google) else TextToSpeech(c, onReady)
    }
}
