package PKG

import android.content.Context
import android.media.AudioFormat
import android.media.AudioRecord
import android.media.MediaRecorder
import com.k2fsa.sherpa.onnx.KeywordSpotter
import com.k2fsa.sherpa.onnx.KeywordSpotterConfig
import java.io.File
import kotlin.concurrent.thread

/**
 * Hears "Hey Flora", and nothing else: a small model on the phone compares the sound of the last
 * moments with these two words. Only the last moments are held, and nothing is sent. It rests while
 * the microphone is needed for listening, during calls and while the phone talks.
 *
 * Once it heard its name, it holds on to what is said next until [PilotEars] listens itself. Nobody
 * waits after "Hey Flora", and the service may need a second or two to come.
 */
object PilotCall {
    private const val RATE = 16_000
    /** A tenth of a second at a time. */
    private const val STEP = RATE / 10
    private const val REST_MS = 700L
    /** What was said just before counts too: the name is known only a moment after it was spoken. */
    private const val EARLIER = 16
    /** Short pieces while others are about to take over, so that no word falls between. */
    private const val SHORT = RATE / 50
    /** Longer than the service ever takes to come. */
    private const val HOLD_MS = 9_000L

    private val ANY = setOf(RegexOption.IGNORE_CASE)
    /** The ways in which a phone writes "Hey Flora", with whatever was heard before it. */
    private val NAMES = listOf(
        Regex("""^.*?(?<![\p{L}\p{M}])(?:hey|hay|hei|hi|he|hello|ok|okay|a|eh|हे|है|हाय|हेलो|ए|अरे)[\s,.!]+(?:flora|florah|florida|flor|floor|flower|flaura|laura|lora|fora|clora|फ्लोरा|फ़्लोरा|फलोरा|फ्लोर|लोरा)(?![\p{L}\p{M}])[\s,.!?।]*""", ANY),
        Regex("""^\s*(?:flora|फ्लोरा|फ़्लोरा|फलोरा)(?![\p{L}\p{M}])[\s,.!?।]*""", ANY),
        // The name alone, half understood.
        Regex("""^\s*(?:hey|hay|hi|हे|है|हाय)(?:[\s,.!]+[\p{L}\p{M}]+)?[\s,.!?।]*$""", ANY),
    )

    /** A request without the name it began with; empty when nothing but the name was said. */
    fun without(said: String): String {
        val name = NAMES.firstNotNullOfOrNull { it.find(said) } ?: return said.trim()
        return said.substring(name.range.last + 1).trim()
    }

    private val held = java.io.ByteArrayOutputStream()
    @Volatile private var holds = false

    private fun hold(piece: ShortArray, n: Int) {
        val bytes = ByteArray(n * 2)
        for (i in 0 until n) {
            bytes[2 * i] = piece[i].toInt().toByte()
            bytes[2 * i + 1] = (piece[i].toInt() shr 8).toByte()
        }
        synchronized(held) { held.write(bytes, 0, bytes.size) }
    }

    /** What was said since the name, for the one who listens from now on. */
    fun take(): ByteArray? = synchronized(held) {
        holds = false
        held.toByteArray().also { held.reset() }.takeIf { it.isNotEmpty() }
    }
    private val FILES = listOf("encoder.onnx", "decoder.onnx", "joiner.onnx", "tokens.txt", "keywords.txt")

    @Volatile private var wanted = false
    @Volatile private var worker: Thread? = null

    /** The phone's processor can run it. */
    fun fits(c: Context) = File(c.applicationInfo.nativeLibraryDir, "libsherpa-onnx-jni.so").exists() &&
        android.os.Process.is64Bit()

    @Synchronized
    fun set(c: Context, on: Boolean) {
        wanted = on
        if (!on || worker?.isAlive == true || !fits(c) || !Pilot.mayListen()) return
        worker = thread(name = "aureo-call") {
            try {
                android.os.Process.setThreadPriority(android.os.Process.THREAD_PRIORITY_AUDIO)
                run(c.applicationContext)
            } catch (e: Throwable) {
            }
        }
    }

    /** The library opens files, so the model is laid out once, again after each update. */
    private fun files(c: Context): File {
        val dir = File(c.noBackupFilesDir, "call")
        val now = c.packageManager.getPackageInfo(c.packageName, 0).lastUpdateTime.toString()
        val mark = File(dir, "of")
        if (!mark.exists() || mark.readText() != now) {
            dir.mkdirs()
            FILES.forEach { n -> c.assets.open("aureo/call/$n").use { from -> File(dir, n).outputStream().use { from.copyTo(it) } } }
            mark.writeText(now)
        }
        return dir
    }

    private fun open(c: Context): KeywordSpotter {
        val dir = files(c)
        fun at(name: String) = File(dir, name).absolutePath
        return KeywordSpotter(KeywordSpotterConfig().apply {
            modelConfig.apply {
                transducer.encoder = at("encoder.onnx")
                transducer.decoder = at("decoder.onnx")
                transducer.joiner = at("joiner.onnx")
                tokens = at("tokens.txt")
                modelType = "zipformer2"
            }
            keywordsFile = at("keywords.txt")
        })
    }

    /** Somebody else needs the microphone, or there is sound that only sounds like the person. */
    private fun rests(c: Context): Boolean {
        val audio = c.getSystemService(android.media.AudioManager::class.java)
        // A locked phone answers nobody, and rests its battery.
        return Pilot.locked() || PilotEars.busy() || PilotVoice.busy() || audio.mode != android.media.AudioManager.MODE_NORMAL
    }

    @Suppress("MissingPermission")
    private fun run(c: Context) {
        val spotter = open(c)
        val earlier = ArrayDeque<ShortArray>()
        val least = AudioRecord.getMinBufferSize(RATE, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT)
        val part = ShortArray(STEP)
        var failed = 0
        try {
            while (wanted && failed < 20) {
                if (rests(c)) {
                    Thread.sleep(REST_MS)
                    continue
                }
                val mic = AudioRecord(
                    MediaRecorder.AudioSource.VOICE_RECOGNITION, RATE, AudioFormat.CHANNEL_IN_MONO,
                    AudioFormat.ENCODING_PCM_16BIT, maxOf(least, STEP * 8),
                )
                val stream = spotter.createStream()
                var heard = false
                try {
                    earlier.clear()
                    mic.startRecording()
                    while (wanted && !heard) {
                        val n = mic.read(part, 0, STEP)
                        if (n <= 0) {
                            failed++
                            break
                        }
                        failed = 0
                        if (rests(c)) break
                        earlier.addLast(part.copyOf(n))
                        if (earlier.size > EARLIER) earlier.removeFirst()
                        stream.acceptWaveform(FloatArray(n) { part[it] / 32768f }, RATE)
                        while (spotter.isReady(stream)) {
                            spotter.decode(stream)
                            if (spotter.getResult(stream).keyword.isNotEmpty()) heard = true
                        }
                    }
                    if (heard) {
                        synchronized(held) { held.reset() }
                        earlier.forEach { hold(it, it.size) }
                        holds = true
                        Pilot.main.post { Pilot.wake(c, true) }
                        val end = android.os.SystemClock.elapsedRealtime() + HOLD_MS
                        while (holds && android.os.SystemClock.elapsedRealtime() < end) {
                            val n = mic.read(part, 0, SHORT)
                            if (n <= 0) break
                            hold(part, n)
                        }
                    }
                } finally {
                    try {
                        mic.stop()
                    } catch (e: IllegalStateException) {
                    }
                    mic.release()
                    stream.release()
                }
                Thread.sleep(REST_MS)
            }
        } finally {
            spotter.release()
        }
    }
}
