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
 * moments with these two words. Nothing is recorded, kept or sent. It rests while the microphone is
 * needed for listening, during calls and while the phone talks.
 */
object PilotCall {
    private const val RATE = 16_000
    /** A tenth of a second at a time. */
    private const val STEP = RATE / 10
    private const val REST_MS = 700L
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
                    mic.startRecording()
                    while (wanted && !heard) {
                        val n = mic.read(part, 0, STEP)
                        if (n <= 0) {
                            failed++
                            break
                        }
                        failed = 0
                        if (rests(c)) break
                        stream.acceptWaveform(FloatArray(n) { part[it] / 32768f }, RATE)
                        while (spotter.isReady(stream)) {
                            spotter.decode(stream)
                            if (spotter.getResult(stream).keyword.isNotEmpty()) heard = true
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
                if (heard) Pilot.main.post { Pilot.wake(c) }
                Thread.sleep(if (heard) 3 * REST_MS else REST_MS)
            }
        } finally {
            spotter.release()
        }
    }
}
