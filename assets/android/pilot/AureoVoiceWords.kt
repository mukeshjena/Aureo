package PKG

import java.text.Normalizer

/**
 * Turns the text of an answer into plain words for the Aureo voice. The model gets each word on its
 * own, so everything that is not a word is written out, and small words are made to sound the way
 * they do inside a sentence.
 */
object AureoVoiceWords {
    /** A stretch of the text; `phone`: in letters the model does not know, so the phone reads it. */
    data class Run(val text: String, val phone: Boolean)

    private val greek = mapOf(
        'π' to "pi", 'α' to "alpha", 'β' to "beta", 'γ' to "gamma", 'δ' to "delta", 'Δ' to "delta", 'θ' to "theta", 'λ' to "lambda",
        'μ' to "mu", 'σ' to "sigma", 'Σ' to "sigma", 'φ' to "phi", 'ω' to "omega", 'Ω' to "omega", 'ε' to "epsilon", 'ρ' to "rho", 'τ' to "tau",
    )
    private val signs = mapOf(
        "→" to " to ", "⇒" to " to ", "&" to " and ", "×" to " times ", "÷" to " divided by ", "≈" to " about ", "≥" to " at least ",
        "≤" to " at most ", "≠" to " is not ", "±" to " plus or minus ", "²" to " squared ", "³" to " cubed ", "√" to " root of ",
        "©" to "", "®" to "", "™" to "", "½" to " one half ", "¼" to " one quarter ", "¾" to " three quarters ", "∞" to " infinity ",
    )
    private val short = listOf(
        "e\\.\\s?g\\." to "for example", "i\\.\\s?e\\." to "that is", "vs\\.?" to "versus", "approx\\." to "about",
        "Mr\\." to "Mister", "Mrs\\." to "Missis", "Ms\\." to "Miz", "Dr\\." to "Doctor", "Prof\\." to "Professor", "St\\." to "Saint",
        "Jr\\." to "Junior", "Sr\\." to "Senior", "Inc\\." to "Inc", "Ltd\\." to "Limited", "w/o" to "without", "w/" to "with ",
    ).map { (sign, word) ->
        val whole = "(?<![\\w.])$sign" + (if (sign.endsWith("/")) "" else "(?!\\w)")
        (if (sign[0].isLowerCase()) Regex(whole, RegexOption.IGNORE_CASE) else Regex(whole)) to word
    }
    private val soOn = Regex("""\betc\.""")

    private val number = Regex("""\b(?:No\.|no\.|#)\s?(?=\d)""")
    private val site = Regex("""(?:https?://|www\.)([^\s<>"')\]]+)""")
    private val mail = Regex("""\b([\w.+-]+)@([\w-]+(?:\.[\w-]+)+)\b""")
    private val dotted = Regex("""(?<=[A-Za-z_])\.(?=[A-Za-z]{2,}\b)|(?<=\w)\.(?=[A-Za-z][A-Za-z0-9]{1,4}\b)""")
    private val initials = Regex("""\b((?:[A-Z]\.){2,})""")
    private val initial = Regex("""\b([A-Z])\.(?=\s[A-Z][a-z])""")
    private val hump = Regex("""(?<=[a-z])(?=[A-Z])|(?<=[A-Z]{2})(?=[A-Z][a-z]{2})""")
    private val either = Regex("""(?<![\w/])([a-z]{2,})/([a-z]{2,})(?![\w/])""")
    private val bullet = Regex("""^\s*(?:[-•*·▪◦‣]\s+)+""")
    private val listed = Regex("""^\s*(\d{1,2})[.)]\s+""")
    private val ended = Regex("""[.!?,:;]["')]*$""")
    private val dash = Regex("""\s+[-–—]+\s+|\s*[—]\s*""")
    private val trail = Regex("""(?:\.{2,}|…)(\s*)(?=(\p{L})?)""")
    private val unknown = Regex("""[^A-Za-z0-9' .,!?;:]""")
    private val gap = Regex("""[ \t]+""")
    private val beforeMark = Regex("""\s+(?=[.,!?;:])""")
    private val marks = Regex("""([.!?])[.,;:]+|[,;:]+([.!?])|([,;:])[,;:]+""")
    private val quote = Regex("""(?<![A-Za-z])'|'(?![A-Za-z])""")
    private val letter = Regex("""(?<![A-Za-z'])([b-z])(?![A-Za-z'])""")
    private val brand = Regex("""\bAureo\s?AI\b|\bAUREO\b|\baureo\b""")

    /**
     * How small words sound inside a sentence. The engine would say each as if it stood alone, and
     * "a" even as another sound. Read by the engine as its word list.
     */
    val weak = mapOf(
        "a" to "ɐ", "to" to "t ə", "in" to "ɪ n", "on" to "ɔ n", "by" to "b a ɪ", "be" to "b i ː", "his" to "h ɪ z", "that" to "ð æ t",
        "this" to "ð ɪ s", "so" to "s ˌ o ʊ", "can" to "k æ n", "could" to "k ʊ d", "would" to "w ʊ d", "should" to "ʃ ˌ ʊ d", "will" to "w ɪ l",
        "have" to "h æ v", "has" to "h æ z", "had" to "h æ d", "there" to "ð ɛ ɹ", "what" to "w ʌ t", "when" to "w ɛ n", "my" to "m a ɪ",
        "up" to "ˌ ʌ p", "just" to "d ʒ ˌ ʌ s t", "into" to "ˌ ɪ n t ʊ",
    )
    private val capital = Regex("""((?<=^|[.!?:,] )A(?= [a-z])|\b(?:""" + weak.keys.filter { it.length > 1 }.joinToString("|") { it.replaceFirstChar(Char::uppercase) } + """)\b)""")

    /** Letters outside the Latin script. */
    private fun strange(c: Char) =
        c.isLetter() && c !in greek && Character.UnicodeScript.of(c.code).let { it != Character.UnicodeScript.LATIN && it != Character.UnicodeScript.COMMON && it != Character.UnicodeScript.INHERITED }

    /** Common Hindi words as they are written in Latin letters; none of them is an English word. */
    private val hindi = (
        "hai hain hoon hun kya kyun kyon kaise kaisa kaisi aap aapka aapki aapke aapko tum tumhara tumhe mujhe mujhko mera meri " +
            "mein nahi nahin haan acha accha achha achhe theek thik bahut bohot bhi aur lekin kuch karo karna karne raha rahe rahi tha thi " +
            "ho ke ko yeh woh abhi kal kaun kahan matlab hota hoti hote gaya gayi liye wala wale apna apne apni chahiye sakte sakta sakti " +
            "batao bataiye dost yaar namaste shukriya dhanyavaad kijiye karein hum humein isliye kyunki phir zaroor bilkul " +
            "ek jahan yahan yahin wahan uska uski uske unka unki unke iska iski rehta rehti rehte chhota chhoti chhote ghar raat boliye bolo " +
            "poori poora tarah saath diya diye kiya laga hua hui agar magar toh"
        ).split(' ').toSet()
    private val latin = Regex("[a-z]+")

    /** Whether this is Hindi in Latin letters: two or more of its words, and not just quoted ones. */
    fun hinglish(text: String): Boolean {
        val words = latin.findAll(text.lowercase()).map { it.value }.toList()
        val known = words.filter { it in hindi }
        if (known.toSet().size >= 2) return known.size * 6 >= words.size
        // "Haan bhai!": one word that can only be Hindi is enough for something so short.
        return words.size <= 4 && known.any { it.length > 3 }
    }

    /** Cuts the text where the script changes, at ends of sentences only. */
    fun runs(text: String): List<Run> {
        if (hinglish(text)) return listOf(Run(text, true))
        if (text.none { strange(it) }) return listOf(Run(text, false))
        if (text.count { strange(it) } * 3 > text.count { it.isLetter() }) return listOf(Run(text, true))
        val out = ArrayList<Run>()
        var from = 0
        for (i in text.indices) {
            val end = text[i] == '\n' || i == text.lastIndex || (text[i] in ".!?।" && text[i + 1].isWhitespace())
            if (!end) continue
            val piece = text.substring(from, i + 1)
            from = i + 1
            val phone = piece.any { strange(it) }
            val last = out.lastOrNull()
            if (last != null && (last.phone == phone || piece.isBlank())) out[out.lastIndex] = Run(last.text + piece, last.phone)
            else out.add(Run(piece, phone))
        }
        return out
    }

    /** The dot of a shortened word also ends the sentence when a new one follows. */
    fun stop(s: String, m: MatchResult): String {
        if (!m.value.endsWith(".")) return ""
        val after = s.substring(m.range.last + 1).trimStart()
        return if (after.isEmpty() || (after[0].isUpperCase() && s[m.range.last + 1].isWhitespace())) "." else ""
    }

    private fun address(s: String): String {
        val bare = s.trimEnd('.', ',', '!', '?', ':', ';')
        return " " + bare.substringBefore('/').removePrefix("www.").replace(".", " dot ") + s.drop(bare.length) + " "
    }

    private fun line(raw: String): String {
        var s = listed.replace(bullet.replace(raw, "")) { AureoVoiceNumbers.amount(it.groupValues[1]) + ", " }
        if (s.isBlank()) return ""
        s = site.replace(s) { address(it.groupValues[1]) }
        s = mail.replace(s) { it.groupValues[1].replace(".", " dot ") + " at " + it.groupValues[2].replace(".", " dot ") }
        for ((sign, word) in short) s = sign.replace(s, word)
        s = s.let { t -> soOn.replace(t) { "and so on" + stop(t, it) } }
        s = number.replace(s, "number ")
        s = dash.replace(s, ", ")
        s = trail.replace(s) { m -> if (m.groupValues[2].firstOrNull()?.isLowerCase() == true) ", " else ". " }
        s = initial.replace(s.replace("C++", "C plus plus").replace("C#", "C sharp"), "$1")
        s = AureoVoiceNumbers.say(s)
        for ((sign, word) in signs) if (sign in s) s = s.replace(sign, word)
        s = s.replace(Regex(" ?= ?"), " equals ").replace(Regex(" \\+ "), " plus ").replace("%", " percent ").replace("@", " at ")
        s = brand.replace(s, "Aureo")
        s = s.let { t -> initials.replace(t) { it.value.replace(".", " ") + stop(t, it) } }
        s = dotted.replace(s, " dot ")
        s = either.replace(s.replace("and/or", "and or"), "$1 or $2").replace(Regex("(?<=\\w)/(?=\\w)"), " slash ")
        s = s.replace(Regex("\\s*\\(\\s*"), ", ").replace(Regex("\\s*\\)(?=\\s*[.,!?;:]|\\s*$)"), "").replace(Regex("\\s*\\)\\s*"), ", ")
        s = hump.replace(s, " ")
        s = Normalizer.normalize(s.replace("ß", "ss").replace("æ", "ae").replace("ø", "o").replace("ł", "l"), Normalizer.Form.NFD)
            .filter { Character.getType(it) != Character.NON_SPACING_MARK.toInt() }
        s = unknown.replace(s, " ")
        s = quote.replace(s, " ")
        // One small letter alone would be taken for a sound, not for a letter.
        s = letter.replace(s) { it.value.uppercase() }
        s = capital.replace(s) { it.value.lowercase() }
        s = beforeMark.replace(gap.replace(s, " "), "")
        repeat(2) { s = marks.replace(s) { m -> m.groupValues.drop(1).first { it.isNotEmpty() } } }
        s = s.trim().trimStart('.', ',', '!', '?', ';', ':', ' ')
        if (s.none { it.isLetter() }) return ""
        return if (ended.containsMatchIn(s)) s else "$s."
    }

    /** What is said, one line for each line of the text. Empty when there is nothing to say. */
    fun clean(text: String): String {
        val plain = buildString {
            for (c in text) when (c) {
                '’', '‘', '`' -> append('\'')
                '“', '”', '"', '\r' -> {}
                '\u00A0', '\u202F', '\u2009', '\t' -> append(' ')
                '\u200B', '\u200D', '\uFE0F', '\uFEFF' -> {}
                in '0'..'9' -> append(c)
                else -> if (c.isDigit()) append(Character.digit(c, 10)) else greek[c]?.let { append(' ').append(it).append(' ') } ?: append(c)
            }
        }
        return plain.lines().map { line(it) }.filter { it.isNotEmpty() }.joinToString("\n")
    }
}
