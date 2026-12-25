package PKG

/**
 * Cuts clean text (see `AureoVoiceWords`) into pieces that are spoken one after the other. A piece must be
 * made while the one before it is heard, so its size follows how much sound is waiting.
 */
object AureoVoiceCut {
    /** `rest`: the silence after it, in milliseconds. */
    data class Piece(val text: String, val rest: Int)

    /** Letters spoken in a second, more or less. */
    const val PACE = 13.0
    /** About nine seconds. Longer pieces sound no better, and a stop would waste more work. */
    const val MOST = 130
    /** The first piece; shorter ones start sooner, but sound chopped. */
    const val FIRST = 50
    const val EXTRA = 0.8
    /** The model needs a few words to speak well. */
    private const val LEAST = 16

    private val joints = listOf(" and ", " but ", " because ", " so ", " which ", " when ", " while ", " that ", " or ", " if ", " with ", " for ", " from ", " in ", " on ", " to ", " of ")

    private val number = Regex("""\b(?:one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve|zero|oh|point|hundred|thousand|million|\w+teen|(?:twen|thir|for|fif|six|seven|eigh|nine)ty)$""")

    private fun end(s: CharSequence, i: Int): Boolean {
        if (s[i] == '\n') return true
        return s[i] in ".!?" && (i + 1 >= s.length || s[i + 1].isWhitespace())
    }

    private fun rest(s: CharSequence, i: Int): Int = when {
        i >= s.length -> 220
        s[i] == '\n' -> 420
        s[i] in ".!?" -> if (i + 1 < s.length && s[i + 1] == '\n') 420 else 260
        s[i] == ':' -> 260
        s[i] in ",;" -> 110
        else -> 0
    }

    /**
     * How long a piece may be when `ahead` seconds of sound wait. Making `s` seconds of speech takes
     * `effort` * (`s` + `EXTRA`) seconds, because the voice sample is worked through every time.
     */
    fun room(ahead: Double, effort: Double): Int {
        if (ahead < 0.3) return FIRST
        return (((ahead - 0.3) / effort.coerceAtLeast(0.1) - EXTRA) * PACE).toInt().coerceIn(FIRST, MOST)
    }

    /** Takes the next piece away from the front of `text`; null when nothing is left. */
    fun next(text: StringBuilder, room: Int): Piece? {
        while (text.isNotEmpty() && text[0].isWhitespace()) text.deleteCharAt(0)
        if (text.isEmpty()) return null
        var stop = -1
        var i = 0
        while (i < text.length) {
            if (end(text, i)) {
                if (stop >= LEAST && i + 1 > room) break
                stop = i
                // Over a line only while the piece is too short to stand alone.
                if (stop + 1 >= LEAST && (text[i] == '\n' || (i + 1 < text.length && text[i + 1] == '\n'))) break
                if (i + 1 >= room) break
            }
            i++
        }
        if (stop < 0) stop = text.length - 1
        if (stop + 1 > room * 3 / 2) inside(text, room, stop)?.let { return take(text, it.first, it.second) }
        return take(text, stop, null)
    }

    /** A place inside a long sentence: after a comma, else before a small word, else between two words. */
    private fun inside(text: CharSequence, room: Int, stop: Int): Pair<Int, Int?>? {
        val far = minOf(stop - LEAST, room * 3 / 2)
        if (far <= LEAST) return null
        val comma = (LEAST..far).filter { text[it] in ",;:" && text[it + 1].isWhitespace() }
        (comma.lastOrNull { it <= room } ?: comma.firstOrNull())?.let { return it to null }
        if (stop + 1 <= room * 2) return null
        val low = text.toString().lowercase()
        for (word in joints) {
            val at = low.lastIndexOf(word, far)
            if (at >= room / 2) return at to 30
        }
        // A number stays with what it counts.
        val space = (far downTo LEAST).firstOrNull { low[it] == ' ' && !number.containsMatchIn(low.substring(0, it)) }
        return space?.let { it to 20 }
    }

    private fun take(text: StringBuilder, stop: Int, pause: Int?): Piece {
        val rest = pause ?: rest(text, stop)
        val said = text.substring(0, stop + 1).replace('\n', ' ').trim()
        text.delete(0, stop + 1)
        return Piece(if (said.last().isLetter()) "$said," else said, rest)
    }
}
