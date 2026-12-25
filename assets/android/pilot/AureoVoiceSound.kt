package PKG

import android.content.Context
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.math.abs
import kotlin.math.sqrt
import kotlin.math.tanh

/**
 * Makes what comes out of the model ready to be played: without the silence at both ends, always
 * about as loud, never clipped, and without a click at the joins.
 */
object AureoVoiceSound {
    /** How loud speech is on the average. */
    private const val LOUD = 0.12f
    private const val KNEE = 0.8f

    class Sample(val sound: FloatArray, val rate: Int)

    /** A voice sample of the app: 16 bit, one channel, as a plain WAV file. */
    fun sample(c: Context, name: String): Sample {
        val bytes = c.assets.open("aureo/$name").use { it.readBytes() }
        val b = ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN)
        var at = 12
        while (String(bytes, at, 4, Charsets.US_ASCII) != "data") at += 8 + b.getInt(at + 4)
        val size = minOf(b.getInt(at + 4), bytes.size - at - 8) / 2
        return Sample(FloatArray(size) { b.getShort(at + 8 + it * 2) / 32768f }, b.getInt(24))
    }

    fun ready(raw: FloatArray, rate: Int): ShortArray {
        val step = rate / 100
        val frames = raw.size / step
        if (frames == 0) return ShortArray(0)
        val power = FloatArray(frames) { f ->
            var sum = 0.0
            for (i in f * step until (f + 1) * step) sum += raw[i] * raw[i]
            sqrt(sum / step).toFloat()
        }
        val floor = maxOf(0.004f, power.max() * 0.03f)
        val first = power.indexOfFirst { it > floor }
        if (first < 0) return ShortArray(0)
        val last = power.indexOfLast { it > floor }
        val from = maxOf(0, first - 3) * step
        val to = minOf(raw.size, (last + 7) * step)

        var sum = 0.0
        var count = 0
        for (p in power) if (p > floor * 2) {
            sum += p * p
            count++
        }
        val gain = if (count == 0) 1f else (LOUD / sqrt(sum / count).toFloat()).coerceIn(0.4f, 3f)
        val fade = minOf(rate / 200, (to - from) / 2)
        return ShortArray(to - from) { i ->
            var v = raw[from + i] * gain
            val size = abs(v)
            if (size > KNEE) v = (if (v < 0) -1 else 1) * (KNEE + (0.98f - KNEE) * tanh((size - KNEE) / (1 - KNEE)))
            val edge = minOf(i, to - from - 1 - i)
            if (edge < fade) v *= edge.toFloat() / fade
            (v * 32767f).toInt().toShort()
        }
    }
}
