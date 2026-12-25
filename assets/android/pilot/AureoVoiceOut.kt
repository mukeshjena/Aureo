package PKG

import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioManager
import android.media.AudioTrack

/** One open line to the loudspeaker. All but `cut` belongs to the thread that plays. */
class AureoVoiceOut(private val rate: Int, pitch: Float, private val over: () -> Boolean, private val started: () -> Unit) {
    private val step = rate / 50
    private val quiet = ShortArray(step)
    private var written = 0L
    private var heard = false

    private val track = AudioTrack(
        AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA).setContentType(AudioAttributes.CONTENT_TYPE_SPEECH).build(),
        AudioFormat.Builder().setSampleRate(rate).setEncoding(AudioFormat.ENCODING_PCM_16BIT).setChannelMask(AudioFormat.CHANNEL_OUT_MONO).build(),
        // A quarter of a second: enough to never run dry, little enough to begin at once.
        maxOf(AudioTrack.getMinBufferSize(rate, AudioFormat.CHANNEL_OUT_MONO, AudioFormat.ENCODING_PCM_16BIT), rate / 2),
        AudioTrack.MODE_STREAM, AudioManager.AUDIO_SESSION_ID_GENERATE,
    )

    init {
        check(track.state == AudioTrack.STATE_INITIALIZED)
        if (pitch != 1f) {
            try {
                track.playbackParams = track.playbackParams.setPitch(pitch).setSpeed(1f)
            } catch (e: RuntimeException) {
            }
        }
        track.play()
    }

    private fun played() = track.playbackHeadPosition.toLong() and 0xFFFFFFFFL

    fun write(pcm: ShortArray, gone: (Int) -> Unit = {}) {
        var at = 0
        var stuck = 0
        while (at < pcm.size && !over()) {
            val n = track.write(pcm, at, minOf(step, pcm.size - at))
            check(n >= 0) { "sound output $n" }
            if (n == 0) {
                check(++stuck < 400) { "sound output stopped" }
                Thread.sleep(5)
                continue
            }
            stuck = 0
            at += n
            written += n
            gone(n)
            tell()
        }
    }

    private fun tell() {
        if (heard || played() <= 0L) return
        heard = true
        started()
    }

    fun silence(ms: Int) {
        if (ms > 0) write(ShortArray(rate / 1000 * ms))
    }

    /** Keeps the line open with silence while nothing is there to be said; returns how much, in milliseconds. */
    fun fill(): Int {
        tell()
        if (written - played() > rate / 10) return 0
        write(quiet)
        return 20
    }

    /** Waits until the last word was heard, and closes. */
    fun finish() {
        try {
            val left = written - played()
            // Also begins to play what was too short to fill the buffer.
            track.stop()
            val end = System.nanoTime() + (left * 1000 / rate + 60) * 1_000_000
            if (!heard && !over()) {
                heard = true
                started()
            }
            while (!over() && System.nanoTime() < end) Thread.sleep(10)
        } finally {
            close()
        }
    }

    /** From any thread: silent now. The player closes the line afterwards. */
    fun cut() {
        try {
            track.setVolume(0f)
            track.pause()
            track.flush()
        } catch (e: IllegalStateException) {
        }
    }

    fun close() {
        try {
            track.release()
        } catch (e: IllegalStateException) {
        }
    }
}
