package PKG

import android.app.ActivityManager
import android.content.ComponentCallbacks2
import android.content.Context
import android.content.res.Configuration
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import com.k2fsa.sherpa.onnx.GenerationConfig
import com.k2fsa.sherpa.onnx.OfflineTts
import com.k2fsa.sherpa.onnx.OfflineTtsConfig
import java.io.File
import kotlin.concurrent.thread

/** The model of the Aureo voice in memory. It is opened when it is needed and goes some minutes after. */
object AureoVoiceEngine {
    class Sound(val pcm: ShortArray, val rate: Int)

    private const val LIBRARY = "libsherpa-onnx-jni.so"
    /** What is said in `assets/aureo/voice.wav`. */
    private const val SAMPLE_WORDS = "That may be why they prefer to crawl. The more we learn about them, the stranger and more intelligent they turn out to be."
    private const val IDLE_MS = 5 * 60_000L
    /** Phones sold with 6 GB show a little less. */
    private const val LEAST_MEMORY = 5_000_000_000L
    /** Speech is made this much slower than the sample was spoken, and gets a little air. */
    private const val CALM = 0.9
    private const val AIR = 0.25
    /** With fewer steps it sounds rough. A phone that cannot keep up takes the few. */
    private const val STEPS = 6
    private const val FEW_STEPS = 4
    /** How closely it follows the sample; the makers of the model recommend this for it. */
    private const val LIKENESS = 3f
    private const val THREADS = 2
    /** Two pieces are made side by side, so each may take this much longer than it is heard. */
    private const val PAIR = 1.7

    private val main = Handler(Looper.getMainLooper())
    private val lock = Any()
    @Volatile private var tts: OfflineTts? = null
    private var sample = FloatArray(0)
    private var sampleRate = 0
    private var users = 0
    private var usedAt = 0L
    @Volatile private var broken = false
    private var watching = false
    private var fits: Boolean? = null

    /** Seconds of work for one second of speech, as measured here; see `AureoVoiceCut.room`. */
    @Volatile var effort = 0.9
        private set
    private var measured = 0
    @Volatile private var steps = STEPS
    @Volatile private var slowUntil = 0L

    private fun prefs(c: Context) = c.getSharedPreferences("aureo_voice", 0)

    /** The phone can run it at all. */
    fun fits(c: Context): Boolean {
        fits?.let { return it }
        val memory = ActivityManager.MemoryInfo()
        val manager = c.getSystemService(ActivityManager::class.java)
        manager.getMemoryInfo(memory)
        val library = File(c.applicationInfo.nativeLibraryDir, LIBRARY)
        val good = Build.SUPPORTED_64_BIT_ABIS.contains("arm64-v8a") && android.os.Process.is64Bit() &&
            !manager.isLowRamDevice && memory.totalMem >= LEAST_MEMORY && library.exists()
        fits = good
        return good
    }

    fun broken() = broken
    /** It is open. */
    fun here() = tts != null

    /** It could not keep up a moment ago, for example because the phone is hot. */
    fun slow() = SystemClock.elapsedRealtime() < slowUntil

    fun warm(c: Context) {
        val app = c.applicationContext
        // Not asked under the lock: someone may be opening it right now, and this is the main thread.
        if (tts != null || broken) return
        thread(name = "aureo-voice-open", isDaemon = true) {
            if (take(app) != null) give()
        }
    }

    /** Speech for a piece of clean text; null when it cannot be made. Takes a second or more. */
    fun make(c: Context, text: String, rate: Float): Sound? {
        val engine = take(c.applicationContext) ?: return null
        try {
            val before = SystemClock.elapsedRealtime()
            val config = GenerationConfig()
            config.silenceScale = 1f
            config.speed = speed(text, rate)
            config.numSteps = steps
            config.referenceAudio = sample
            config.referenceSampleRate = sampleRate
            config.referenceText = SAMPLE_WORDS
            // The pieces are cut here already; cut again they would lose their melody.
            config.extra = mapOf("max_char_in_sentence" to "1000", "min_char_in_sentence" to "1000")
            val made = engine.generate(text, config) ?: return null
            if (made.samples.isEmpty()) return null
            val pcm = AureoVoiceSound.ready(made.samples, made.sampleRate)
            measure((SystemClock.elapsedRealtime() - before) / 1000.0, pcm.size / made.sampleRate.toDouble())
            return if (pcm.isEmpty()) null else Sound(pcm, made.sampleRate)
        } catch (e: Throwable) {
            return null
        } finally {
            give()
        }
    }

    /**
     * The model plans the sample and the new words as one long recording and divides its length by
     * the speed. So the speed that makes the new words come out right depends on how many there are.
     */
    private fun speed(text: String, rate: Float): Float {
        val heard = sample.size / sampleRate.toDouble()
        val natural = heard * text.length / SAMPLE_WORDS.length
        val wanted = natural / (rate * CALM) + AIR
        return ((heard + natural) / (heard + wanted)).toFloat()
    }

    private fun measure(took: Double, long: Double) {
        // A few words say little: most of their time went into the sample.
        if (long < 2.0) return
        synchronized(lock) {
            val now = took / (long + AureoVoiceCut.EXTRA)
            effort = if (measured == 0) now else effort * 0.7 + now * 0.3
            measured++
            android.util.Log.i("AureoVoice", "%.1f s of speech in %.1f s with %d steps, effort %.2f".format(long, took, steps, effort))
            if (measured >= 3 && steps > FEW_STEPS && effort > 0.8 * PAIR) {
                steps = FEW_STEPS
                measured = 0
            } else if (measured >= 4 && effort > PAIR) {
                slowUntil = SystemClock.elapsedRealtime() + 10 * 60_000L
                measured = 0
            }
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

    private val rest = Runnable { free(IDLE_MS - 1_000L) }

    private fun free(idle: Long) {
        // Never on the main thread: closing it takes a moment.
        thread(name = "aureo-voice-close", isDaemon = true) {
            synchronized(lock) {
                if (users == 0 && SystemClock.elapsedRealtime() - usedAt >= idle) {
                    tts?.release()
                    tts = null
                }
            }
        }
    }

    private fun open(c: Context) {
        val memory = ActivityManager.MemoryInfo()
        c.getSystemService(ActivityManager::class.java).getMemoryInfo(memory)
        // Not now; the next text asks again.
        if (memory.lowMemory || memory.availMem - memory.threshold < 600_000_000L) return
        // The library ends the whole app when a file is missing or wrong. A start that never came
        // back twice is not tried a third time until the app is updated.
        val version = c.packageManager.getPackageInfo(c.packageName, 0).lastUpdateTime
        val tries = if (prefs(c).getLong("try_version", 0L) == version) prefs(c).getInt("tries", 0) else 0
        if (tries >= 2 || !AureoVoiceFiles.ready(c)) {
            broken = tries >= 2
            return
        }
        prefs(c).edit().putLong("try_version", version).putInt("tries", tries + 1).commit()
        try {
            if (sample.isEmpty()) AureoVoiceSound.sample(c, "voice.wav").let {
                sample = it.sound
                sampleRate = it.rate
            }
            val config = OfflineTtsConfig()
            config.model.numThreads = THREADS
            val voice = config.model.zipvoice
            voice.tokens = AureoVoiceFiles.path(c, "tokens.txt")
            voice.encoder = AureoVoiceFiles.path(c, "encoder.onnx")
            voice.decoder = AureoVoiceFiles.path(c, "decoder.onnx")
            voice.vocoder = AureoVoiceFiles.path(c, "vocoder.onnx")
            voice.dataDir = AureoVoiceFiles.path(c, "espeak-ng-data")
            voice.lexicon = AureoVoiceFiles.words(c)
            voice.guidanceScale = LIKENESS
            tts = OfflineTts(config)
            usedAt = SystemClock.elapsedRealtime()
            watch(c)
        } catch (e: Throwable) {
            broken = true
        } finally {
            prefs(c).edit().putInt("tries", 0).apply()
        }
    }

    private fun watch(c: Context) {
        if (watching) return
        watching = true
        c.registerComponentCallbacks(object : ComponentCallbacks2 {
            override fun onConfigurationChanged(new: Configuration) {}
            @Deprecated("Deprecated in Java")
            override fun onLowMemory() = free(0L)
            @Suppress("DEPRECATION")
            override fun onTrimMemory(level: Int) {
                if (level == ComponentCallbacks2.TRIM_MEMORY_RUNNING_CRITICAL || level >= ComponentCallbacks2.TRIM_MEMORY_MODERATE) free(0L)
            }
        })
    }
}
