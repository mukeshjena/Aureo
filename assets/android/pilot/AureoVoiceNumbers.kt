package PKG

/**
 * Numbers as words. The voice model knows words only: a figure, a comma inside a number or a
 * currency sign would be skipped or read wrong.
 */
object AureoVoiceNumbers {
    private val ones = listOf(
        "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve",
        "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen",
    )
    private val tens = listOf("", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety")
    private val big = listOf("" to 1L, "thousand" to 1_000L, "million" to 1_000_000L, "billion" to 1_000_000_000L, "trillion" to 1_000_000_000_000L)
    private val months = listOf(
        "January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December",
    )
    private val odd = mapOf(
        "one" to "first", "two" to "second", "three" to "third", "five" to "fifth", "eight" to "eighth", "nine" to "ninth", "twelve" to "twelfth",
    )
    private val money = mapOf(
        "$" to listOf("dollar", "dollars", "cent", "cents"), "€" to listOf("euro", "euros", "cent", "cents"),
        "£" to listOf("pound", "pounds", "penny", "pence"), "₹" to listOf("rupee", "rupees", "paisa", "paise"),
        "¥" to listOf("yen", "yen", "sen", "sen"),
    )
    private val scale = mapOf("k" to "thousand", "m" to "million", "mn" to "million", "bn" to "billion", "b" to "billion", "t" to "trillion")
    /** One of it, and several. */
    private val units = mapOf(
        "km/h" to ("kilometer per hour" to "kilometers per hour"), "mph" to ("mile per hour" to "miles per hour"),
        "km" to ("kilometer" to "kilometers"), "cm" to ("centimeter" to "centimeters"), "mm" to ("millimeter" to "millimeters"),
        "m" to ("meter" to "meters"), "kg" to ("kilogram" to "kilograms"), "mg" to ("milligram" to "milligrams"), "g" to ("gram" to "grams"),
        "ml" to ("milliliter" to "milliliters"), "l" to ("liter" to "liters"), "ft" to ("foot" to "feet"), "lb" to ("pound" to "pounds"),
        "lbs" to ("pound" to "pounds"), "oz" to ("ounce" to "ounces"), "TB" to ("terabyte" to "terabytes"), "GB" to ("gigabyte" to "gigabytes"),
        "MB" to ("megabyte" to "megabytes"), "KB" to ("kilobyte" to "kilobytes"), "kB" to ("kilobyte" to "kilobytes"),
        "Mbps" to ("megabit per second" to "megabits per second"), "Gbps" to ("gigabit per second" to "gigabits per second"),
        "GHz" to ("gigahertz" to "gigahertz"), "MHz" to ("megahertz" to "megahertz"), "kHz" to ("kilohertz" to "kilohertz"), "Hz" to ("hertz" to "hertz"),
        "kWh" to ("kilowatt hour" to "kilowatt hours"), "kW" to ("kilowatt" to "kilowatts"), "W" to ("watt" to "watts"), "V" to ("volt" to "volts"),
        "mAh" to ("milliamp hour" to "milliamp hours"), "ms" to ("millisecond" to "milliseconds"), "s" to ("second" to "seconds"),
        "sec" to ("second" to "seconds"), "min" to ("minute" to "minutes"), "mins" to ("minute" to "minutes"), "h" to ("hour" to "hours"),
        "hr" to ("hour" to "hours"), "hrs" to ("hour" to "hours"), "px" to ("pixel" to "pixels"), "fps" to ("frame per second" to "frames per second"),
        "°C" to ("degree Celsius" to "degrees Celsius"), "°F" to ("degree Fahrenheit" to "degrees Fahrenheit"), "°" to ("degree" to "degrees"),
        "%" to ("percent" to "percent"),
    )
    private const val AMOUNT = """\d[\d,]*(?:\.\d+)?"""
    private val unitNames = units.keys.sortedByDescending { it.length }.joinToString("|") { Regex.escape(it) }

    private val isoDate = Regex("""\b(\d{4})-(\d{2})-(\d{2})\b""")
    private val clock = Regex("""\b([01]?\d|2[0-3]):([0-5]\d)(?::[0-5]\d)?(?:\s?([aApP])\.?[mM]\b\.?)?""")
    private val hourOnly = Regex("""\b(\d{1,2})\s?([aApP])\.?[mM]\b\.?""")
    private val price = Regex("""([$€£₹¥])\s?($AMOUNT)(?:\s?(k|K|m|M|mn|bn|B|T|thousand|million|billion|trillion|lakh|crore)\b)?""")
    private val rupees = Regex("""\bRs\.?\s?(?=\d)""")
    private val phone = Regex("""(?<![\w.])\+?\d[\d]*(?:[ -]\d{2,}){2,}(?![\w.]\d)|(?<![\w.])\+\d{7,}|\b\d{3}-\d{4}\b""")
    private val version = Regex("""\b\d+(?:\.\d+){2,}\b""")
    private val decade = Regex("""\b(1[1-9]|20)(\d)0s\b""")
    private val tenYears = Regex("""(?i)(?:'|(?<=\bthe )|(?<=\bearly )|(?<=\blate ))([2-9])0s\b""")
    private val always = Regex("""\b24/7\b""")
    private val part = Regex("""\b(\d{1,3})/(\d{1,3})\b(?!/)""")
    private val nth = Regex("""\b(\d[\d,]*)(st|nd|rd|th)\b""")
    private val range = Regex("""(?<=\d)\s?[–-]\s?(?=[$€£₹]?\d)""")
    private val unit = Regex("""(?<![\w.])(-?$AMOUNT)[\s-]?($unitNames)(?![\w/])""")
    private val short = Regex("""\b($AMOUNT)(k|K|M|bn|B)\b""")
    private val year = Regex("""(?i)\b(in|since|from|by|until|till|year|early|late|before|after)\s(1(?!000)\d{3}|20\d\d)\b(?![.,]\d)""")
    private val recent = Regex("""(?<![\d.,])(19\d\d|20[0-4]\d)(?![\d.,]*\d)""")
    private val minus = Regex("""(?<![\w)])[-−](?=\d)""")
    private val any = Regex(AMOUNT)

    fun whole(n: Long): String {
        if (n < 0) return "minus " + whole(-n)
        if (n < 20) return ones[n.toInt()]
        if (n < 100) return tens[(n / 10).toInt()] + (if (n % 10 == 0L) "" else " " + ones[(n % 10).toInt()])
        if (n < 1000) return ones[(n / 100).toInt()] + " hundred" + (if (n % 100 == 0L) "" else " " + whole(n % 100))
        val (name, size) = big.last { n >= it.second }
        return whole(n / size) + " " + name + (if (n % size == 0L) "" else " " + whole(n % size))
    }

    private fun digits(s: String) = s.filter { it.isDigit() }.map { ones[it - '0'] }.joinToString(" ")

    /** "1,234.50" in words. A long number, or one that begins with a zero, is read figure by figure. */
    fun amount(s: String): String {
        val parts = s.replace(",", "").trimEnd('.').split('.')
        val head = parts[0]
        val first = if (head.length > 15 || (head.length > 1 && head[0] == '0') || (head.length > 9 && ',' !in s)) digits(head) else whole(head.toLong())
        return if (parts.size > 1) first + " point " + digits(parts[1]) else first
    }

    fun ordinal(n: Long): String {
        val words = whole(n)
        val last = words.substringAfterLast(' ')
        val turned = odd[last] ?: if (last.endsWith("y")) last.dropLast(1) + "ieth" else last + "th"
        return words.dropLast(last.length) + turned
    }

    fun yearWords(y: Int): String {
        val low = y % 100
        return when {
            y in 2000..2009 -> whole(y.toLong())
            low == 0 && y % 1000 == 0 -> whole(y.toLong())
            low == 0 -> whole((y / 100).toLong()) + " hundred"
            low < 10 -> whole((y / 100).toLong()) + " oh " + ones[low]
            else -> whole((y / 100).toLong()) + " " + whole(low.toLong())
        }
    }

    private fun time(m: MatchResult): String {
        val hour = m.groupValues[1].toLong()
        val minute = m.groupValues[2].toInt()
        val half = m.groupValues[3].uppercase()
        val tail = when {
            minute == 0 -> if (half.isEmpty()) (if (hour in 1..12) " o'clock" else " hundred hours") else ""
            minute < 10 -> " oh " + ones[minute]
            else -> " " + whole(minute.toLong())
        }
        return whole(hour) + tail + (if (half.isEmpty()) "" else " $half M")
    }

    private fun cost(m: MatchResult): String {
        val (sign, number, size) = m.destructured
        val names = money.getValue(sign)
        if (size.isNotEmpty()) return amount(number) + " " + (scale[size.lowercase()] ?: size) + " " + names[1]
        val parts = number.replace(",", "").split('.')
        val cents = parts.getOrNull(1)
        val main = amount(parts[0]) + " " + (if (parts[0] == "1") names[0] else names[1])
        if (cents == null || cents.toLong() == 0L) return main
        if (cents.length != 2) return amount(number) + " " + names[1]
        val small = whole(cents.toLong()) + " " + (if (cents == "01") names[2] else names[3])
        return if (parts[0].toLong() == 0L) small else "$main and $small"
    }

    private fun fraction(m: MatchResult): String {
        val (a, b) = m.destructured
        return when ("$a/$b") {
            "1/2" -> "one half"
            "1/3" -> "one third"
            "2/3" -> "two thirds"
            "1/4" -> "one quarter"
            "3/4" -> "three quarters"
            else -> amount(a) + (if (a.toInt() <= b.toInt()) " out of " else " over ") + amount(b)
        }
    }

    /** Every figure in the text becomes words. */
    fun say(text: String): String {
        if (text.none { it.isDigit() }) return text
        var s = isoDate.replace(text) { m ->
            val (y, mo, d) = m.destructured
            val month = months.getOrNull(mo.toInt() - 1)
            if (month == null || d.toInt() !in 1..31) m.value else "$month ${ordinal(d.toLong())}, ${yearWords(y.toInt())}"
        }
        s = s.let { t -> clock.replace(t) { time(it) + AureoVoiceWords.stop(t, it) } }
        s = s.let { t -> hourOnly.replace(t) { whole(it.groupValues[1].toLong()) + " " + it.groupValues[2].uppercase() + " M" + AureoVoiceWords.stop(t, it) } }
        s = price.replace(rupees.replace(s, "₹")) { cost(it) }
        s = phone.replace(s) { m ->
            (if (m.value.startsWith("+")) "plus " else "") + m.value.split(' ', '-').joinToString(", ") { digits(it) }
        }
        s = version.replace(s) { m -> m.value.split('.').joinToString(" point ") { amount(it) } }
        s = decade.replace(s) { m ->
            val (c, d) = m.destructured
            if (d == "0") whole(c.toLong() * 100) + "s" else whole(c.toLong()) + " " + tens.getOrElse(d.toInt()) { "" }.let { if (d == "1") "tens" else it.dropLast(1) + "ies" }
        }
        s = tenYears.replace(s) { tens[it.groupValues[1].toInt()].dropLast(1) + "ies" }
        s = always.replace(s, "twenty four seven")
        s = part.replace(s) { fraction(it) }
        s = nth.replace(s) { m -> m.groupValues[1].replace(",", "").toLongOrNull()?.let { ordinal(it) } ?: m.value }
        s = range.replace(s, " to ")
        s = minus.replace(s, "minus ")
        s = unit.replace(s) { m ->
            val name = units.getValue(m.groupValues[2])
            amount(m.groupValues[1]) + " " + (if (m.groupValues[1] == "1") name.first else name.second)
        }
        s = short.replace(s) { m -> amount(m.groupValues[1]) + " " + scale.getValue(m.groupValues[2].lowercase()) }
        s = year.replace(s) { m -> m.groupValues[1] + " " + yearWords(m.groupValues[2].toInt()) }
        s = recent.replace(s) { yearWords(it.value.toInt()) }
        return any.replace(s) { m ->
            // Letters that touch the figure, as in "MP3", get a space.
            val before = m.range.first > 0 && s[m.range.first - 1].isLetter()
            val after = m.range.last + 1 < s.length && s[m.range.last + 1].isLetter()
            val end = if (m.value.endsWith(",")) "," else ""
            (if (before) " " else "") + amount(m.value.trimEnd(',')) + end + (if (after) " " else "")
        }
    }
}
