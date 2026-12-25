package PKG

import android.content.Context
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import com.k2fsa.sherpa.onnx.GenerationConfig
import com.k2fsa.sherpa.onnx.OfflineTts
import com.k2fsa.sherpa.onnx.OfflineTtsConfig
import java.io.File
import kotlin.concurrent.thread

/** The Aureo voice in Hindi: another model, which knows no English, with a Hindi sample of the same voice. */
object AureoVoiceHindi {
    private const val IDLE_MS = 5 * 60_000L
    private const val THREADS = 2
    /** At 0.3 it is flat like a machine; from 0.7 on the sound gets rough. */
    private const val LIVELY = "0.5"

    private val main = Handler(Looper.getMainLooper())
    private val lock = Any()
    private var tts: OfflineTts? = null
    private var sample = AureoVoiceSound.Sample(FloatArray(0), 0)
    private var users = 0
    private var usedAt = 0L
    @Volatile private var broken = false

    /** Seconds of work for one second of speech, as measured here. */
    @Volatile var effort = 0.5
        private set

    /** It can speak now. If only its files are missing they are fetched, and the phone reads meanwhile. */
    fun ready(c: Context): Boolean {
        if (broken || !AureoVoiceEngine.fits(c)) return false
        if (AureoVoiceHindiFiles.ready(c)) return true
        AureoVoiceHindiFiles.want(c)
        return false
    }

    fun here() = synchronized(lock) { tts != null }

    fun make(c: Context, text: String, rate: Float): AureoVoiceEngine.Sound? {
        // It learned from text without marks, and babbles at the end of a sentence that has one.
        val bare = AureoVoiceHindiWords.bare(text)
        if (bare.isEmpty()) return null
        val engine = take(c.applicationContext) ?: return null
        try {
            val before = SystemClock.elapsedRealtime()
            val config = GenerationConfig()
            config.numSteps = 1
            config.referenceAudio = sample.sound
            config.referenceSampleRate = sample.rate
            config.extra = mapOf("temperature" to LIVELY, "frames_after_eos" to "3")
            val made = engine.generate(bare, config) ?: return null
            val pcm = AureoVoiceSound.ready(AureoVoicePace.of(made.samples, made.sampleRate, rate), made.sampleRate)
            if (pcm.isEmpty()) return null
            val long = pcm.size / made.sampleRate.toDouble()
            val took = (SystemClock.elapsedRealtime() - before) / 1000.0
            if (long >= 1.0) effort = effort * 0.6 + took / (long + AureoVoiceCut.EXTRA) * 0.4
            android.util.Log.i("AureoVoice", "%.1f s of Hindi in %.1f s, effort %.2f".format(long, took, effort))
            return AureoVoiceEngine.Sound(pcm, made.sampleRate)
        } catch (e: Throwable) {
            return null
        } finally {
            give()
        }
    }

    private fun take(c: Context): OfflineTts? = synchronized(lock) {
        if (tts == null && !broken) open(c)
        tts?.also { users++ }
    }

    private fun give() {
        synchronized(lock) {
            users--
            usedAt = SystemClock.elapsedRealtime()
        }
        main.removeCallbacks(rest)
        main.postDelayed(rest, IDLE_MS)
    }

    // Never on the main thread: closing it takes a moment.
    private val rest = Runnable {
        thread(name = "aureo-hindi-close", isDaemon = true) {
            synchronized(lock) {
                if (users == 0 && SystemClock.elapsedRealtime() - usedAt >= IDLE_MS - 1_000L) {
                    tts?.release()
                    tts = null
                }
            }
        }
    }

    private fun open(c: Context) {
        // The library ends the whole app when a file is wrong; see `AureoVoiceEngine.open`.
        val prefs = c.getSharedPreferences("aureo_voice", 0)
        val version = c.packageManager.getPackageInfo(c.packageName, 0).lastUpdateTime
        val tries = if (prefs.getLong("hindi_version", 0L) == version) prefs.getInt("hindi_tries", 0) else 0
        if (tries >= 2 || !AureoVoiceHindiFiles.ready(c)) {
            broken = tries >= 2
            return
        }
        prefs.edit().putLong("hindi_version", version).putInt("hindi_tries", tries + 1).commit()
        try {
            if (sample.rate == 0) sample = AureoVoiceSound.sample(c, "hindi.wav")
            val config = OfflineTtsConfig()
            config.model.numThreads = THREADS
            val voice = config.model.pocket
            voice.lmFlow = AureoVoiceHindiFiles.path(c, "flow.onnx")
            voice.lmMain = AureoVoiceHindiFiles.path(c, "main.onnx")
            voice.encoder = AureoVoiceHindiFiles.path(c, "encoder.onnx")
            voice.decoder = AureoVoiceHindiFiles.path(c, "decoder.onnx")
            voice.textConditioner = AureoVoiceHindiFiles.path(c, "text.onnx")
            voice.vocabJson = own(c, "hindi-vocab.json")
            voice.tokenScoresJson = own(c, "hindi-scores.json")
            tts = OfflineTts(config)
            usedAt = SystemClock.elapsedRealtime()
        } catch (e: Throwable) {
            broken = true
        } finally {
            prefs.edit().putInt("hindi_tries", 0).apply()
        }
    }

    /** A small file that comes with the app, where the library can open it. */
    private fun own(c: Context, name: String): String {
        val file = File(AureoVoiceHindiFiles.path(c, name))
        file.writeBytes(c.assets.open("aureo/$name").use { it.readBytes() })
        return file.absolutePath
    }
}
