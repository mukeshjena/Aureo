package PKG

import android.content.Context
import android.content.Intent
import android.media.AudioManager
import android.os.Bundle
import android.speech.RecognitionListener
import android.speech.RecognizerIntent
import android.speech.SpeechRecognizer
import android.view.KeyEvent
import com.aureo.ai.R

/** Listening for one sentence. Each round ends in one `heard`, `silence` or `denied` event. */
object PilotEars {
    private const val LONGEST_MS = 30_000L
    /** The recogniser gives up by itself in silence, but not when it is fed from a tape. */
    private const val TAPE_SILENCE_MS = 9_000L
    /** Beside a task it may take longer: every new round is a moment in which nothing is heard. */
    private const val BESIDE_SILENCE_MS = 25_000L
    /** It was only a noise that cut the pilot off, so it soon goes on. */
    private const val CUT_SILENCE_MS = 4_000L
    /** After its name: then it listens anew, straight from the microphone. */
    private const val CALL_SILENCE_MS = 5_000L
    /** Rounds in which only the name was heard. */
    private const val CALL_ROUNDS = 2

    // One recogniser is kept: creating a new one for each round makes it fail at once.
    private var recognizer: SpeechRecognizer? = null
    private var owner: Context? = null
    private var turn = 0
    @Volatile private var listening = false
    private var partial = ""
    private var watchdog: Runnable? = null
    /** A song was on when listening began; it goes on afterwards. */
    private var song = false
    private var tape: PilotTape? = null
    /** Hearing nothing needs no word on the screen. */
    private var soft = false
    /** A task goes on meanwhile, and the bar shows it until something is said. */
    private var beside = false
    /** The first words, heard before listening began. */
    private var before: (() -> ByteArray?)? = null
    /** It was called by its name, which is not part of the request. */
    private var called = false
    private var rounds = 0

    /** Something of another app can be heard. */
    fun playing() = !PilotVoice.busy() && Pilot.app.getSystemService(AudioManager::class.java).isMusicActive

    /** The person chose what is to be heard now, so an earlier song stays as it is. */
    fun forgetSong() {
        song = false
    }

    fun listen(soft: Boolean = false, beside: Boolean = false, before: ByteArray? = null, called: Boolean = false) {
        if (!Pilot.mayListen()) {
            PilotCall.take()
            Pilot.push("denied", "what", "mic")
            Pilot.main.post { PilotPill.show("failed", Pilot.app.getString(R.string.pilot_no_mic)) }
            return
        }
        Pilot.main.post {
            if (listening) {
                if (called) PilotCall.take()
                // It is open already; now the person wants to see it too.
                if (this.beside && !beside) {
                    this.beside = false
                    this.soft = soft
                    PilotPill.show("listening", partial)
                }
                return@post
            }
            song = playing()
            // The phone must never listen to its own voice.
            PilotVoice.silence()
            listening = true
            this.soft = soft
            this.beside = beside
            this.called = called
            rounds = if (called) CALL_ROUNDS else 0
            this.before = if (called) PilotCall::take else before?.let { { it } }
            partial = ""
            Pilot.push("listening")
            if (!beside) PilotPill.show("listening", "")
            start(true)
        }
    }

    /** Stops without a word: whoever asked for it knows. */
    fun busy() = listening

    fun stop() {
        Pilot.main.post { quiet() }
    }

    /** Listening was cut off by the phone, so the one waiting has to be told. */
    fun abandon() {
        Pilot.main.post {
            val was = listening
            quiet()
            drop()
            if (was) {
                Pilot.push("silence")
                if (!beside) PilotPill.remove()
            }
        }
    }

    /** Main thread only. */
    fun quiet() {
        turn++
        listening = false
        watchdog?.let { Pilot.main.removeCallbacks(it) }
        try {
            recognizer?.cancel()
        } catch (e: Exception) {
        }
        tape?.stop()
        tape = null
        if (song) Pilot.main.postDelayed({ goOn() }, 1_200)
    }

    /** Most players go on by themselves once the microphone is free. */
    private fun goOn() {
        if (!song || listening) return
        song = false
        val audio = Pilot.app.getSystemService(AudioManager::class.java)
        if (audio.isMusicActive) return
        audio.dispatchMediaKeyEvent(KeyEvent(KeyEvent.ACTION_DOWN, KeyEvent.KEYCODE_MEDIA_PLAY))
        audio.dispatchMediaKeyEvent(KeyEvent(KeyEvent.ACTION_UP, KeyEvent.KEYCODE_MEDIA_PLAY))
    }

    private fun drop() {
        try {
            recognizer?.destroy()
        } catch (e: Exception) {
        }
        recognizer = null
        owner = null
    }

    private fun start(mayRetry: Boolean) {
        try {
            if (!SpeechRecognizer.isRecognitionAvailable(Pilot.app)) {
                nothing(R.string.pilot_no_speech)
                return
            }
            // The accessibility service's context is what lets the mic work behind other apps.
            val context: Context = PilotService.instance ?: Pilot.app
            if (owner !== context) drop()
            val r = recognizer ?: SpeechRecognizer.createSpeechRecognizer(context).also {
                recognizer = it
                owner = context
            }
            val mine = ++turn
            r.cancel()
            r.setRecognitionListener(listener(mine, mayRetry))
            val intent = Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH)
                .putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
                .putExtra(RecognizerIntent.EXTRA_PARTIAL_RESULTS, true)
                .putExtra(RecognizerIntent.EXTRA_CALLING_PACKAGE, Pilot.app.packageName)
            tape?.stop()
            // The recogniser would stop the song to use the microphone; ours only turns it down.
            // Beside a task it also spares the sound that each new round begins with.
            tape = if ((song || beside || before != null) && mayRetry) PilotTape.start(intent, before) else null
            // Where the sound cannot be handed over, it is let go.
            if (called) PilotCall.take()
            val patience = if (called) CALL_SILENCE_MS else if (beside) BESIDE_SILENCE_MS else if (before != null) CUT_SILENCE_MS else TAPE_SILENCE_MS
            before = null
            Pilot.main.postDelayed({
                if (mine == turn) {
                    try {
                        r.startListening(intent)
                    } catch (e: Exception) {
                        nothing(R.string.pilot_no_speech)
                    }
                }
            }, 60)
            // Some recognisers die without saying anything.
            watchdog?.let { Pilot.main.removeCallbacks(it) }
            watchdog = Runnable { if (mine == turn && listening) finish(partial) }
            Pilot.main.postDelayed(watchdog!!, LONGEST_MS)
            if (tape != null) Pilot.main.postDelayed({
                if (mine == turn && listening && asked(partial).isBlank()) finish("")
            }, patience)
        } catch (e: Exception) {
            nothing(R.string.pilot_no_speech)
        }
    }

    private fun nothing(why: Int) {
        quiet()
        Pilot.push("silence")
        if (beside) {
            if (PilotPill.listens()) PilotPill.show("thinking", "")
            return
        }
        if (soft && why == R.string.pilot_nothing) PilotPill.remove() else PilotPill.show("failed", Pilot.app.getString(why))
    }

    /** What was asked for, without the name. */
    private fun asked(said: String) = if (called) PilotCall.without(said) else said

    /** After the name alone it goes on listening, first from where it was, then from the microphone itself. */
    private fun again(): Boolean {
        if (rounds <= 0) return false
        rounds--
        val rest = if (rounds > 0) tape?.tail() else null
        before = rest?.let { { it } }
        partial = ""
        start(rest != null)
        return true
    }

    private fun finish(heard: String) {
        val said = asked(heard)
        if (said.isBlank() && again()) return
        if (said.isBlank()) {
            nothing(R.string.pilot_nothing)
            return
        }
        quiet()
        Pilot.push("heard", "text", said)
        if (!beside || !PilotPill.asks()) PilotPill.show("thinking", said)
    }

    private fun words(results: Bundle?): String =
        results?.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)?.firstOrNull().orEmpty()

    private fun listener(mine: Int, mayRetry: Boolean) = object : RecognitionListener {
        override fun onResults(results: Bundle?) {
            if (mine != turn) return
            finish(words(results).ifBlank { partial })
        }

        override fun onPartialResults(partialResults: Bundle?) {
            if (mine != turn) return
            partial = words(partialResults).ifBlank { return }
            val part = asked(partial)
            if (part.isBlank()) return
            Pilot.push("partial", "text", part)
            // The buttons of a question stay where they are.
            if (beside && !PilotPill.asks() && !PilotPill.listens()) PilotPill.show("listening", part)
            PilotPill.heard(part)
        }

        override fun onError(error: Int) {
            if (mine != turn) return
            // 11 is "the recognition service went away", named only from Android 12 on.
            val unheard = error == SpeechRecognizer.ERROR_NO_MATCH || error == SpeechRecognizer.ERROR_SPEECH_TIMEOUT
            if (unheard && asked(partial).isBlank() && again()) return
            val taped = tape != null && partial.isBlank() && error != SpeechRecognizer.ERROR_NO_MATCH &&
                error != SpeechRecognizer.ERROR_SPEECH_TIMEOUT
            val stuck = taped || error == SpeechRecognizer.ERROR_CLIENT ||
                error == SpeechRecognizer.ERROR_RECOGNIZER_BUSY || error == 11
            if (stuck) drop()
            if (stuck && mayRetry) {
                val again = ++turn
                Pilot.main.postDelayed({ if (again == turn && listening) start(false) }, 250)
            } else if (error == SpeechRecognizer.ERROR_INSUFFICIENT_PERMISSIONS) {
                quiet()
                Pilot.push("denied", "what", "mic")
                PilotPill.show("failed", Pilot.app.getString(R.string.pilot_no_mic))
            } else {
                nothing(R.string.pilot_nothing)
            }
        }

        override fun onRmsChanged(rmsdB: Float) {
            if (mine == turn) PilotPill.level(((rmsdB + 2f) / 12f).coerceIn(0f, 1f))
        }

        override fun onReadyForSpeech(params: Bundle?) {}
        override fun onBeginningOfSpeech() {}
        override fun onBufferReceived(buffer: ByteArray?) {}
        override fun onEndOfSpeech() {}
        override fun onEvent(eventType: Int, params: Bundle?) {}
    }
}
