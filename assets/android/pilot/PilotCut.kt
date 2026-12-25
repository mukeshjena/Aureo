package PKG

import android.annotation.SuppressLint
import android.media.AudioFormat
import android.media.AudioRecord
import android.media.MediaRecorder
import android.media.audiofx.AcousticEchoCanceler
import kotlin.concurrent.thread
import kotlin.math.sqrt

/**
 * Notices that the person begins to speak while the pilot is talking, so that it falls silent and
 * listens. Only where the phone can take its own voice out of the sound. Nothing is kept but the
 * last second, which holds the words it was cut off with.
 */
object PilotCut {
    private const val RATE = 16_000
    /** 30 ms. */
    private const val PIECE = 480
    private const val KEPT = 40
    /** Its own voice is measured this long before anything counts. */
    private const val LEARN = 25
    /** Louder than what is left of its own voice, for about a third of a second. */
    private const val TIMES = 2.5
    private const val LEAST = 900.0
    private const val ENOUGH = 10

    @Volatile private var turn = 0

    /** Main thread only. */
    fun start() {
        if (!Pilot.mayListen() || !AcousticEchoCanceler.isAvailable()) return
        val mine = ++turn
        thread(name = "pilot-cut", isDaemon = true) {
            val words = try {
                wait(mine)
            } catch (e: Exception) {
                null
            } ?: return@thread
            Pilot.main.post {
                // A question for leave is only answered on purpose.
                if (mine != turn || !PilotVoice.busy() || PilotPill.asks()) return@post
                Pilot.push("cut")
                PilotEars.listen(soft = true, before = words)
            }
        }
    }

    fun stop() {
        turn++
    }

    /** The sound of the person's first words, or null when it is over before that. */
    @SuppressLint("MissingPermission")
    private fun wait(mine: Int): ByteArray? {
        val mono = AudioFormat.CHANNEL_IN_MONO
        val pcm = AudioFormat.ENCODING_PCM_16BIT
        val size = AudioRecord.getMinBufferSize(RATE, mono, pcm).coerceAtLeast(PIECE * 4)
        val record = AudioRecord(MediaRecorder.AudioSource.VOICE_COMMUNICATION, RATE, mono, pcm, size * 2)
        var echo: AcousticEchoCanceler? = null
        try {
            if (record.state != AudioRecord.STATE_INITIALIZED) return null
            echo = AcousticEchoCanceler.create(record.audioSessionId) ?: return null
            echo.enabled = true
            if (!echo.enabled) return null
            record.startRecording()
            val last = ArrayDeque<ShortArray>()
            var own = 0.0
            var seen = 0
            var hits = 0
            while (mine == turn) {
                val piece = ShortArray(PIECE)
                if (record.read(piece, 0, PIECE) < PIECE) return null
                last.addLast(piece)
                if (last.size > KEPT) last.removeFirst()
                val loud = sqrt(piece.sumOf { it.toDouble() * it } / PIECE)
                if (++seen > LEARN && loud > maxOf(LEAST, own * TIMES)) {
                    if (++hits >= ENOUGH) return bytes(last)
                } else {
                    own = maxOf(loud, own * 0.995)
                    if (hits > 0) hits--
                }
            }
            return null
        } finally {
            echo?.release()
            record.release()
        }
    }

    private fun bytes(pieces: Collection<ShortArray>): ByteArray {
        val out = ByteArray(pieces.size * PIECE * 2)
        var i = 0
        for (piece in pieces) for (s in piece) {
            out[i++] = s.toInt().toByte()
            out[i++] = (s.toInt() shr 8).toByte()
        }
        return out
    }
}
