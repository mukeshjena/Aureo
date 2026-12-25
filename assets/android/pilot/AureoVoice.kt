package PKG

import android.app.Activity
import android.app.Application
import android.content.Context
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import org.json.JSONObject
import java.util.concurrent.Callable
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors
import java.util.concurrent.Future
import java.util.concurrent.LinkedBlockingDeque
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicLong
import kotlin.concurrent.thread

/**
 * The one speaker of the app: read aloud, the voice conversation and Pilot all talk through it.
 * One thread makes the next piece of speech while another plays the one before, so it goes on
 * without gaps. What Aureo cannot say, the phone's own voice says at its place.
 */
object AureoVoice {
    const val APP = "app"
    const val PILOT = "pilot"
    /** As chosen in the settings; also when nothing was chosen. */
    private const val AUREO = "aureo"
    /** No more than this is made ahead, in seconds: most readings are stopped before their end. */
    private const val AHEAD = 20.0
    private const val JOBS = 2
    private const val ALONE = 1_500L
    private const val NEAR = 4.5
    /** The first words wait this long, in milliseconds, for the next ones: else a gap comes between them. */
    private const val LEAD = 1_000L

    /** Text to be made (`clean`), in Hindi or not, or to be read by the phone (`phone`). */
    private class Part(val clean: StringBuilder?, val phone: String?, val hindi: Boolean = false)

    /** A piece that is being made, beside another one. */
    private class Job(val piece: AureoVoiceCut.Piece, val sound: Future<AureoVoiceEngine.Sound?>)

    private class Item(val sound: AureoVoiceEngine.Sound?, val rest: Int, val phone: String?)

    /** Everything said in one go; more text may be added until it has ended. */
    private class Talk(val who: String, val rate: Float, val pitch: Float, val aureo: Boolean, val started: () -> Unit, val done: () -> Unit) {
        /** Text as it came, until the maker takes it. */
        val raw = ArrayDeque<String>()
        val items = LinkedBlockingDeque<Item>()
        val waiting = AtomicLong()
        var making = false
        var closed = false
        /** It began in a language Aureo does not speak, so one voice says all of it. Maker only. */
        var foreign: Boolean? = null
        /** That language is Hindi. Maker only. */
        var hindi = false
        /** Whether Aureo or the phone says what is Hindi in it; once decided it stays. Maker only. */
        var ownHindi: Boolean? = null
        @Volatile var over = false
        @Volatile var out: AureoVoiceOut? = null
        private var told = false

        @Synchronized fun begun() {
            if (told || over) return
            told = true
            main.post { if (!over) started() }
        }
    }

    private val main = Handler(Looper.getMainLooper())
    private var talk: Talk? = null
    private var focus: AudioFocusRequest? = null
    @Volatile private var inFront = true
    private var watching = false

    private fun saved(c: Context): List<String> {
        val prefs = c.getSharedPreferences("aureo_voice", 0)
        val now = (prefs.getString("choice", "") ?: "").split("\t")
        if (prefs.getBoolean("own", false)) return now
        // Picked before the app had its own voice; that one speaks from now on, in its natural tone.
        val own = "$AUREO\t${now.getOrNull(1) ?: "1.0"}\t1.0"
        choose(c, own)
        return own.split("\t")
    }

    /** Which voice speaks, how fast and how high, as `id\trate\tpitch`. */
    fun choose(c: Context, config: String) {
        c.getSharedPreferences("aureo_voice", 0).edit().putString("choice", config).putBoolean("own", true).apply()
    }

    /** Without a choice by hand it is Aureo. */
    private fun chosen(c: Context) = saved(c)[0].let { it.isEmpty() || it == AUREO }

    /** Whether Aureo speaks now. If its files are missing they are fetched, and the phone speaks meanwhile. */
    private fun mine(c: Context): Boolean {
        if (!chosen(c) || !AureoVoiceEngine.fits(c) || AureoVoiceEngine.broken()) return false
        if (!AureoVoiceFiles.ready(c)) {
            AureoVoiceFiles.want(c)
            return false
        }
        return !AureoVoiceEngine.slow()
    }

    /** Something will be said soon, so the voice is made ready. */
    fun warm(c: Context) {
        if (mine(c)) AureoVoiceEngine.warm(c)
    }

    /**
     * Says the text: at once when it is `fresh`, else after what the same speaker still says.
     * `done` is called once, on the main thread, when all of it was heard, or when another speaker
     * cuts it off; never after `stop`.
     */
    @Synchronized
    fun say(c: Context, who: String, text: String, fresh: Boolean, started: () -> Unit, done: () -> Unit) {
        val app = c.applicationContext
        watch(app)
        val now = talk
        if (now != null && (fresh || now.who != who)) end(now, now.who != who)
        val going = talk
        if (going != null && add(going, text)) return
        if (text.isBlank()) {
            main.post(done)
            return
        }
        val saved = saved(app)
        val rate = (saved.getOrNull(1)?.toFloatOrNull() ?: 1f).coerceIn(0.5f, 2f)
        val pitch = (saved.getOrNull(2)?.toFloatOrNull() ?: 1f).coerceIn(0.5f, 2f)
        val next = Talk(who, rate, pitch, mine(app), started, done)
        add(next, text)
        talk = next
        if (!inFront) stay(app, next)
        thread(name = "aureo-voice-make", isDaemon = true) { make(app, next) }
        thread(name = "aureo-voice-play", isDaemon = true) { play(app, next) }
    }

    /** Falls silent at once. */
    @Synchronized
    fun stop(who: String) {
        talk?.let { if (it.who == who) end(it, false) }
    }

    /** The person stops it from outside; whoever waits for the end hears of it. */
    @Synchronized
    fun quit() {
        talk?.let { end(it, true) }
    }

    private fun end(t: Talk, tell: Boolean) {
        t.over = true
        if (talk === t) talk = null
        t.out?.cut()
        AureoVoicePhone.stop()
        if (tell) main.post(t.done)
    }

    /** False when the talk has just ended. */
    private fun add(t: Talk, text: String): Boolean = synchronized(t) {
        if (!t.closed && !t.over) t.raw.addLast(text)
        !t.closed && !t.over
    }

    // The maker.

    private fun make(c: Context, t: Talk) {
        val parts = ArrayDeque<Part>()
        // Two at once: one alone keeps up only just, and then every longer sentence begins with a gap.
        val jobs = ArrayDeque<Job>()
        val hands = Executors.newFixedThreadPool(JOBS) { Thread(it, "aureo-voice-job").apply { isDaemon = true } }
        try {
            work(c, t, parts, jobs, hands)
        } finally {
            hands.shutdown()
        }
    }

    private fun work(c: Context, t: Talk, parts: ArrayDeque<Part>, jobs: ArrayDeque<Job>, hands: ExecutorService) {
        var lineEnds = false
        var began = 0L
        while (!t.over) {
            val texts = synchronized(t) {
                if (t.closed) return
                val new = ArrayList(t.raw)
                t.raw.clear()
                t.making = new.isNotEmpty() || parts.isNotEmpty() || jobs.isNotEmpty()
                new
            }
            for (text in texts) {
                val runs = if (t.aureo && t.foreign != true) AureoVoiceWords.runs(text) else listOf(AureoVoiceWords.Run(text, true))
                if (t.foreign == null && text.isNotBlank()) {
                    t.foreign = runs.all { it.phone }
                    t.hindi = t.foreign == true && AureoVoiceHindiWords.fits(text)
                }
                for (run in runs) lineEnds = put(c, t, parts, run, lineEnds)
            }
            val part = parts.firstOrNull()
            val ahead = t.waiting.get() / 24_000.0 + jobs.sumOf { it.piece.text.length } / AureoVoiceCut.PACE
            val english = part?.clean != null && !part.hindi
            // The first words get the phone for themselves at the start, so they are heard sooner.
            val alone = began != 0L && t.waiting.get() == 0L && SystemClock.elapsedRealtime() - began < ALONE
            if (jobs.isNotEmpty() && (jobs.first().sound.isDone || !english || alone || jobs.size >= JOBS || ahead > AHEAD)) {
                val job = jobs.first()
                if (!job.sound.isDone) {
                    Thread.sleep(10)
                    continue
                }
                jobs.removeFirst()
                made(t, parts, job.piece, job.sound.get(), AureoVoiceEngine.here())
            } else if (part == null || (part.phone == null && ahead > AHEAD) || (english && ahead > NEAR && parts.size == 1 && part.clean!!.length < AureoVoiceCut.FIRST)) {
                // Each piece costs the work for the sample too, so few words wait for more while there is time.
                Thread.sleep(30)
            } else if (part.clean == null) {
                parts.removeFirst()
                give(t, Item(null, 0, part.phone))
            } else {
                val piece = AureoVoiceCut.next(part.clean, AureoVoiceCut.room(ahead, if (part.hindi) AureoVoiceHindi.effort else AureoVoiceEngine.effort))
                if (piece == null) {
                    parts.removeFirst()
                    continue
                }
                if (part.hindi) made(t, parts, piece, AureoVoiceHindi.make(c, piece.text, t.rate), AureoVoiceHindi.here())
                else {
                    if (began == 0L) began = SystemClock.elapsedRealtime()
                    jobs.addLast(Job(piece, hands.submit(Callable { if (t.over) null else AureoVoiceEngine.make(c, piece.text, t.rate) })))
                }
            }
        }
    }

    /** Hands a piece to the player. Without a sound the phone reads it. */
    private fun made(t: Talk, parts: ArrayDeque<Part>, piece: AureoVoiceCut.Piece, sound: AureoVoiceEngine.Sound?, here: Boolean) {
        if (sound != null) {
            t.waiting.addAndGet(sound.pcm.size.toLong())
            give(t, Item(sound, piece.rest, null))
        } else if (here || parts.firstOrNull()?.clean == null) {
            give(t, Item(null, 0, piece.text))
        } else {
            // The model could not be opened: the phone reads the rest in one go.
            give(t, Item(null, 0, piece.text + " " + parts.removeFirst().clean))
        }
    }

    private fun give(t: Talk, item: Item) = synchronized(t) { t.items.add(item) }

    /** Adds a stretch of text to what is still to be made; true when a line ends with it. */
    private fun put(c: Context, t: Talk, parts: ArrayDeque<Part>, run: AureoVoiceWords.Run, lineEnds: Boolean): Boolean {
        var hindi = run.phone && t.aureo && run.text.isNotBlank() && (t.hindi || AureoVoiceHindiWords.fits(run.text))
        if (hindi) hindi = t.ownHindi ?: AureoVoiceHindi.ready(c).also { t.ownHindi = it }
        if (run.phone && !hindi) {
            if (run.text.isNotBlank()) parts.addLast(Part(null, run.text))
            return true
        }
        val clean = if (hindi) AureoVoiceHindiWords.clean(run.text) else AureoVoiceWords.clean(run.text)
        if (clean.isNotEmpty()) {
            val last = parts.lastOrNull()?.takeIf { it.hindi == hindi }?.clean
            if (last == null) parts.addLast(Part(StringBuilder(clean), null, hindi))
            else last.append(if (lineEnds || run.text.startsWith("\n")) '\n' else ' ').append(clean)
        }
        return run.text.trimEnd(' ').endsWith("\n")
    }

    // The player.

    private fun idle(t: Talk) = synchronized(t) { t.raw.isEmpty() && !t.making && t.items.isEmpty() }

    /** Making the second piece takes longer than a short first one is heard. */
    private fun lead(t: Talk, first: AureoVoiceEngine.Sound) {
        val short = 3_000L - first.pcm.size * 1_000L / first.rate
        val end = SystemClock.elapsedRealtime() + short.coerceIn(0L, LEAD)
        while (!t.over && SystemClock.elapsedRealtime() < end && !idle(t) && t.items.isEmpty()) Thread.sleep(20)
    }

    private fun play(c: Context, t: Talk) {
        try {
            take(c, t)
            var rest = 0
            while (!t.over) {
                val item = t.items.poll(10, TimeUnit.MILLISECONDS)
                val out = t.out
                if (item == null) {
                    if (!idle(t)) {
                        // The next piece is still being made. What is waited now is part of the pause.
                        if (out != null) rest = maxOf(0, rest - out.fill())
                    } else if (out != null) {
                        out.finish()
                        t.out = null
                        rest = 0
                    } else if (!AureoVoicePhone.busy()) {
                        val ended = synchronized(t) {
                            t.closed = t.raw.isEmpty() && !t.making && t.items.isEmpty()
                            t.closed
                        }
                        if (ended) break
                    }
                } else if (item.sound != null) {
                    while (!t.over && AureoVoicePhone.busy()) Thread.sleep(20)
                    if (out == null) lead(t, item.sound)
                    if (t.over) break
                    val to = out ?: AureoVoiceOut(item.sound.rate, t.pitch, { t.over }, { t.begun() }).also { t.out = it }
                    to.silence(rest)
                    to.write(item.sound.pcm) { t.waiting.addAndGet(-it.toLong()) }
                    rest = (item.rest / t.rate).toInt()
                } else if (item.phone != null) {
                    out?.finish()
                    t.out = null
                    rest = 0
                    if (!t.over) AureoVoicePhone.add(c, item.phone) { t.begun() }
                    // Several in a row are handed over together, so the phone reads them without a gap.
                }
            }
        } catch (e: Throwable) {
            // The sound output is gone; whoever waits must still hear of the end.
            synchronized(t) { t.closed = true }
        } finally {
            t.out?.close()
            t.out = null
            finished(c, t)
        }
    }

    private fun finished(c: Context, t: Talk) {
        synchronized(this) {
            if (talk === t) talk = null
            if (talk == null) {
                release(c)
                AureoVoiceService.end(c)
            }
        }
        // Something new of the same speaker has begun already: its end counts.
        main.post { if (!t.over && synchronized(this) { talk?.who != t.who }) t.done() }
    }

    // Music is turned down meanwhile. A call or another player ends the talk.

    @Suppress("DEPRECATION")
    private fun take(c: Context, t: Talk) {
        val audio = c.getSystemService(AudioManager::class.java)
        val heard = AudioManager.OnAudioFocusChangeListener { change ->
            if (change == AudioManager.AUDIOFOCUS_LOSS || change == AudioManager.AUDIOFOCUS_LOSS_TRANSIENT) {
                synchronized(this) { if (talk === t) end(t, true) }
            }
        }
        synchronized(this) {
            if (t.over) return
            release(c)
            if (Build.VERSION.SDK_INT < 26) {
                audio.requestAudioFocus(null, AudioManager.STREAM_MUSIC, AudioManager.AUDIOFOCUS_GAIN_TRANSIENT_MAY_DUCK)
                return
            }
            val attributes = AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA)
                .setContentType(AudioAttributes.CONTENT_TYPE_SPEECH).build()
            val request = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN_TRANSIENT_MAY_DUCK)
                .setAudioAttributes(attributes).setOnAudioFocusChangeListener(heard, main).build()
            focus = request
            audio.requestAudioFocus(request)
        }
    }

    @Suppress("DEPRECATION")
    private fun release(c: Context) {
        val audio = c.getSystemService(AudioManager::class.java)
        if (Build.VERSION.SDK_INT < 26) {
            audio.abandonAudioFocus(null)
            return
        }
        focus?.let { audio.abandonAudioFocusRequest(it) }
        focus = null
    }

    // Android freezes an app that is not seen. A notice keeps it reading with the screen off.

    private fun stay(c: Context, t: Talk) {
        if (t.who == APP) AureoVoiceService.start(c)
    }

    private fun watch(c: Context) {
        if (watching) return
        watching = true
        (c as? Application)?.registerActivityLifecycleCallbacks(object : Application.ActivityLifecycleCallbacks {
            override fun onActivityPaused(a: Activity) {
                if (a !is WryActivity) return
                inFront = false
                synchronized(this@AureoVoice) { talk?.let { stay(c, it) } }
            }
            override fun onActivityResumed(a: Activity) {
                if (a !is WryActivity) return
                inFront = true
                AureoVoiceService.end(c)
            }
            override fun onActivityCreated(a: Activity, state: Bundle?) {}
            override fun onActivityStarted(a: Activity) {}
            override fun onActivityStopped(a: Activity) {}
            override fun onActivitySaveInstanceState(a: Activity, state: Bundle) {}
            override fun onActivityDestroyed(a: Activity) {}
        })
    }

    // The settings.

    /**
     * What the pages ask for: `state` as JSON, `warm`, `get` (also over a network that costs
     * money), `again`, and `ask`, which answers "yes" once when the person has to decide.
     */
    fun page(c: Context, op: String): String {
        val app = c.applicationContext
        when (op) {
            "warm" -> warm(app)
            "get" -> AureoVoiceFiles.allow(app)
            "again" -> AureoVoiceFiles.again(app)
            "ask" -> {
                // Also begins to fetch the voice where that costs nothing.
                mine(app)
                val prefs = app.getSharedPreferences("aureo_voice", 0)
                val now = chosen(app) && AureoVoiceEngine.fits(app) && AureoVoiceFiles.state(app) == AureoVoiceState.ASK && !prefs.getBoolean("asked", false)
                if (now) prefs.edit().putBoolean("asked", true).apply()
                return if (now) "yes" else ""
            }
        }
        val state = when {
            !AureoVoiceEngine.fits(app) || AureoVoiceEngine.broken() -> "unfit"
            else -> AureoVoiceFiles.state(app).name.lowercase()
        }
        return JSONObject().put("state", state).put("percent", AureoVoiceFiles.percent()).toString()
    }
}
