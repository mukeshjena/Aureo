package PKG

import android.annotation.SuppressLint
import android.content.Intent
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioFormat
import android.media.AudioManager
import android.media.AudioRecord
import android.media.MediaRecorder
import android.os.Build
import android.os.ParcelFileDescriptor
import android.speech.RecognizerIntent
import kotlin.concurrent.thread

/**
 * The microphone, handed to the recogniser as a stream. Opening it here lets a song play on,
 * only quieter, while someone speaks to the pilot.
 */
class PilotTape private constructor(private val record: AudioRecord, private val reader: ParcelFileDescriptor, writer: ParcelFileDescriptor, before: (() -> ByteArray?)?) {
    companion object {
        private const val RATE = 16_000
        /** Eight seconds: while the first words are handed over, the next ones must not get lost. */
        private const val ROOM = RATE * 2 * 8
        /** The last second, in pieces of a tenth. */
        private const val LAST = 10

        /** Null where Android is too old for it, or the microphone is taken. `before` was heard already. */
        @SuppressLint("MissingPermission")
        fun start(intent: Intent, before: (() -> ByteArray?)? = null): PilotTape? {
            if (Build.VERSION.SDK_INT < 33) return null
            return try {
                val mono = AudioFormat.CHANNEL_IN_MONO
                val pcm = AudioFormat.ENCODING_PCM_16BIT
                val size = AudioRecord.getMinBufferSize(RATE, mono, pcm).coerceAtLeast(RATE / 5)
                val record = AudioRecord(MediaRecorder.AudioSource.VOICE_RECOGNITION, RATE, mono, pcm, maxOf(size * 2, ROOM))
                if (record.state != AudioRecord.STATE_INITIALIZED) {
                    record.release()
                    return null
                }
                val (reader, writer) = ParcelFileDescriptor.createPipe()
                intent.putExtra(RecognizerIntent.EXTRA_AUDIO_SOURCE, reader)
                    .putExtra(RecognizerIntent.EXTRA_AUDIO_SOURCE_CHANNEL_COUNT, 1)
                    .putExtra(RecognizerIntent.EXTRA_AUDIO_SOURCE_ENCODING, pcm)
                    .putExtra(RecognizerIntent.EXTRA_AUDIO_SOURCE_SAMPLING_RATE, RATE)
                PilotTape(record, reader, writer, before)
            } catch (e: Exception) {
                null
            }
        }
    }

    @Volatile private var running = true
    private val last = ArrayDeque<ByteArray>()

    /** The last second, for a next round: somebody may have begun to speak in it. */
    fun tail(): ByteArray? = synchronized(last) {
        last.fold(ByteArray(0)) { all, piece -> all + piece }.takeIf { it.isNotEmpty() }
    }
    private val audio = Pilot.app.getSystemService(AudioManager::class.java)
    private val quieter = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN_TRANSIENT_MAY_DUCK)
        .setAudioAttributes(AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_ASSISTANT)
            .setContentType(AudioAttributes.CONTENT_TYPE_SPEECH).build())
        .build()

    init {
        audio.requestAudioFocus(quieter)
        record.startRecording()
        // Only now, when this one hears by itself.
        val early = before?.invoke()
        thread(name = "pilot-tape", isDaemon = true) {
            val piece = ByteArray(3_200)
            try {
                ParcelFileDescriptor.AutoCloseOutputStream(writer).use { out ->
                    early?.let { out.write(it) }
                    while (running) {
                        val n = record.read(piece, 0, piece.size)
                        if (n <= 0) break
                        synchronized(last) {
                            last.addLast(piece.copyOf(n))
                            if (last.size > LAST) last.removeFirst()
                        }
                        out.write(piece, 0, n)
                    }
                }
            } catch (e: Exception) {
                // The recogniser has heard enough and closed its end.
            }
            try {
                record.stop()
            } catch (e: Exception) {
            }
            record.release()
        }
    }

    fun stop() {
        if (!running) return
        running = false
        audio.abandonAudioFocusRequest(quieter)
        try {
            reader.close()
        } catch (e: Exception) {
        }
    }
}
