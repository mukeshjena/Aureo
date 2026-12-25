package PKG

import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sqrt

/** Speech faster or slower at the same height, for a model that knows one speed only. */
object AureoVoicePace {
    /** Lays short pieces of the sound over each other, each where it goes on best from the one before. */
    fun of(sound: FloatArray, rate: Int, speed: Float): FloatArray {
        val half = rate * 15 / 1000
        val reach = rate * 8 / 1000
        if (speed in 0.97f..1.03f || sound.size < half * 8) return sound
        val rise = FloatArray(half) { (0.5 - 0.5 * cos(PI * it / half)).toFloat() }
        val out = FloatArray((sound.size / speed).toInt() + half * 2)
        sound.copyInto(out, 0, 0, half)
        var from = 0
        var at = 0
        while (true) {
            // What would follow the last piece, and the place near the wanted one that is most like it.
            val next = from + half
            val wanted = ((at + half) * speed).toInt()
            if (next + half > sound.size || wanted + reach + half * 2 > sound.size) break
            from = (maxOf(0, wanted - reach)..wanted + reach step 2).maxBy { like(sound, next, it, half) }
            at += half
            for (i in 0 until half) out[at + i] = sound[next + i] * (1 - rise[i]) + sound[from + i] * rise[i]
        }
        // The rest as it is.
        val left = minOf(sound.size - from - half, out.size - at - half).coerceAtLeast(0)
        sound.copyInto(out, at + half, from + half, from + half + left)
        return out.copyOf(at + half + left)
    }

    private fun like(sound: FloatArray, a: Int, b: Int, size: Int): Float {
        var both = 0f
        var own = 1e-6f
        for (i in 0 until size step 3) {
            both += sound[a + i] * sound[b + i]
            own += sound[b + i] * sound[b + i]
        }
        return both / sqrt(own)
    }
}
