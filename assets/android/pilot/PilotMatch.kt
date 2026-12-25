package PKG

import java.text.Normalizer
import java.util.Locale

/** How well a spoken name fits a written one. Speech recognition spells names its own way. */
object PilotMatch {
    /** Below this two names are different things. */
    const val ENOUGH = 50

    // Only the accents of Latin letters; the vowel signs of other scripts must stay.
    private val accents = Regex("[\\u0300-\\u036f]")
    private val gaps = Regex("[^\\p{L}\\p{M}\\p{N}]+")

    fun words(value: String): List<String> =
        Normalizer.normalize(value, Normalizer.Form.NFD).replace(accents, "")
            .lowercase(Locale.ROOT).split(gaps).filter { it.isNotEmpty() }

    fun score(wanted: String, name: String): Int {
        val q = words(wanted)
        val n = words(name)
        if (q.isEmpty() || n.isEmpty()) return 0
        val a = q.joinToString("")
        val b = n.joinToString("")
        return when {
            a == b -> 100
            q.sorted() == n.sorted() -> 95
            q.all { it in n } -> 85
            a.length >= 3 && b.startsWith(a) -> 80
            q.all { part -> n.any { it.startsWith(part) } } -> 75
            a.length >= 4 && b.contains(a) -> 60
            b.length >= 4 && n.all { it in q } -> 55
            close(a, b) || (q.size == 1 && n.any { close(a, it) }) -> 50
            else -> 0
        }
    }

    private fun close(a: String, b: String): Boolean {
        val allowed = when {
            a.length >= 8 -> 2
            a.length >= 4 -> 1
            else -> 0
        }
        return allowed > 0 && Math.abs(a.length - b.length) <= allowed && distance(a, b) <= allowed
    }

    fun distance(a: String, b: String): Int {
        var last = IntArray(b.length + 1) { it }
        var now = IntArray(b.length + 1)
        for (i in 1..a.length) {
            now[0] = i
            for (j in 1..b.length) {
                val swap = if (a[i - 1] == b[j - 1]) 0 else 1
                now[j] = minOf(now[j - 1] + 1, last[j] + 1, last[j - 1] + swap)
            }
            val t = last
            last = now
            now = t
        }
        return last[b.length]
    }
}
