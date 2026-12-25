package PKG

/**
 * Turns an answer in Hindi into words the Hindi voice can say. It knows the letters of Devanagari
 * only, so figures become words, and what is written in Latin letters is spelled as it sounds.
 */
object AureoVoiceHindiWords {
    private val devanagari = 'ऀ'..'ॿ'

    /** Hindi, in either script, and no third one; not English with a word of Hindi in it. */
    fun fits(text: String): Boolean {
        val own = text.count { it in devanagari && it.isLetter() } * 3 > text.count { it.isLetter() }
        val other = text.any { it.isLetter() && it !in devanagari && Character.UnicodeScript.of(it.code) != Character.UnicodeScript.LATIN }
        return !other && (own || AureoVoiceWords.hinglish(text))
    }

    // Numbers.

    private val low = (
        "शून्य एक दो तीन चार पाँच छह सात आठ नौ दस ग्यारह बारह तेरह चौदह पंद्रह सोलह सत्रह अठारह उन्नीस बीस इक्कीस बाईस तेईस चौबीस पच्चीस " +
            "छब्बीस सत्ताईस अट्ठाईस उनतीस तीस इकतीस बत्तीस तैंतीस चौंतीस पैंतीस छत्तीस सैंतीस अड़तीस उनतालीस चालीस इकतालीस बयालीस तैंतालीस " +
            "चौवालीस पैंतालीस छियालीस सैंतालीस अड़तालीस उनचास पचास इक्यावन बावन तिरेपन चौवन पचपन छप्पन सत्तावन अट्ठावन उनसठ साठ इकसठ " +
            "बासठ तिरेसठ चौंसठ पैंसठ छियासठ सड़सठ अड़सठ उनहत्तर सत्तर इकहत्तर बहत्तर तिहत्तर चौहत्तर पचहत्तर छिहत्तर सतहत्तर अठहत्तर उन्यासी " +
            "अस्सी इक्यासी बयासी तिरासी चौरासी पचासी छियासी सत्तासी अट्ठासी नवासी नब्बे इक्यानवे बानवे तिरानवे चौरानवे पंचानवे छियानवे " +
            "सत्तानवे अट्ठानवे निन्यानवे"
        ).split(' ')
    private val big = listOf(10_000_000L to "करोड़", 100_000L to "लाख", 1_000L to "हज़ार", 100L to "सौ")

    fun whole(n: Long): String {
        if (n < 100) return low[n.toInt()]
        val (size, name) = big.first { n >= it.first }
        return whole(n / size) + " " + name + (if (n % size == 0L) "" else " " + whole(n % size))
    }

    private fun digits(s: String) = s.filter { it.isDigit() }.map { low[it - '0'] }.joinToString(" ")

    private fun amount(s: String): String {
        val parts = s.replace(",", "").split('.')
        val head = parts[0]
        val first = when {
            head.length > 9 || (head.length > 1 && head[0] == '0') -> digits(head)
            // Years, and prices alike: "nineteen hundred forty-seven".
            ',' !in s && head.length == 4 && head[0] == '1' && head[1] != '0' -> low[head.take(2).toInt()] + " सौ" + (if (head.endsWith("00")) "" else " " + low[head.drop(2).toInt()])
            else -> whole(head.toLong())
        }
        return if (parts.size > 1) first + " दशमलव " + digits(parts[1]) else first
    }

    /** 7:30 is "half with seven", 7:15 a quarter over it, 7:45 a quarter to eight. */
    private fun clock(m: MatchResult): String {
        val hour = m.groupValues[1].toInt().let { if (it > 12) it - 12 else if (it == 0) 12 else it }
        return when (val minute = m.groupValues[2].toInt()) {
            0 -> low[hour]
            15 -> "सवा " + low[hour]
            30 -> if (hour == 1) "डेढ़" else if (hour == 2) "ढाई" else "साढ़े " + low[hour]
            45 -> "पौने " + low[hour % 12 + 1]
            else -> low[hour] + " बजकर " + low[minute] + " मिनट"
        }
    }

    private const val AMOUNT = """\d[\d,]*(?:\.\d+)?"""
    private val time = Regex("""\b([01]?\d|2[0-3]):([0-5]\d)(?::[0-5]\d)?(?:\s?[aApP]\.?[mM]\b\.?)?""")
    private val money = Regex("""(?:₹|\bRs\.?)\s?($AMOUNT)((?:\s?(?:हज़ार|लाख|करोड़))?)""")
    private val dollars = Regex("""\$\s?($AMOUNT)((?:\s?(?:हज़ार|लाख|करोड़|million|billion))?)""")
    private val range = Regex("""(?<=\d)\s?[–-]\s?(?=\d)""")
    private val phone = Regex("""\+?\d{10,}|\b\d{5} \d{5}\b""")
    private val minus = Regex("""(?<![\w)])[-−](?=\d)""")
    private val any = Regex(AMOUNT)
    private val units = listOf(
        "°\\s?C" to "डिग्री", "°\\s?F" to "डिग्री फ़ारेनहाइट", "°" to "डिग्री", "%" to "प्रतिशत", "km/h" to "किलोमीटर प्रति घंटा", "km" to "किलोमीटर",
        "cm" to "सेंटीमीटर", "mm" to "मिलीमीटर", "kg" to "किलो", "m" to "मीटर", "g" to "ग्राम", "ml" to "मिलीलीटर", "GB" to "जीबी", "MB" to "एमबी",
    ).map { (sign, word) -> Regex("""(?<=\d)\s?$sign(?![\w])""") to " $word" }

    private fun figures(text: String): String {
        var s = text.map { if (it in '०'..'९') '0' + (it - '०') else it }.joinToString("")
        if (s.none { it.isDigit() }) return s
        s = time.replace(s) { clock(it) }
        s = phone.replace(s) { digits(it.value) }
        s = money.replace(s) { it.groupValues[1].trimEnd(',') + it.groupValues[2] + " रुपये" }
        s = dollars.replace(s) { it.groupValues[1].trimEnd(',') + it.groupValues[2] + " डॉलर" }
        s = minus.replace(range.replace(s, " से "), "माइनस ")
        for ((sign, word) in units) s = sign.replace(s, word)
        return any.replace(s) { " " + amount(it.value.trimEnd(',')) + (if (it.value.endsWith(",")) ", " else " ") }
    }

    // Latin letters.

    private val letters = "ए बी सी डी ई एफ़ जी एच आई जे के एल एम एन ओ पी क्यू आर एस टी यू वी डब्ल्यू एक्स वाई ज़ेड".split(' ')

    /** Words whose sound does not follow from their letters. */
    private val known: Map<String, String> = (
        "hai=है hain=हैं hoon=हूँ hun=हूँ hu=हूँ ho=हो tha=था thi=थी the=थे main=मैं mai=मैं mein=में me=में maine=मैंने mujhe=मुझे mera=मेरा meri=मेरी mere=मेरे " +
            "hum=हम humein=हमें hamara=हमारा aap=आप aapka=आपका aapki=आपकी aapke=आपके aapko=आपको aapne=आपने tum=तुम tumhara=तुम्हारा tumhe=तुम्हें yeh=यह ye=ये " +
            "woh=वह wo=वो vo=वो kya=क्या kyun=क्यों kyon=क्यों kyunki=क्योंकि kaise=कैसे kaisa=कैसा kaisi=कैसी kaun=कौन kab=कब kahan=कहाँ kitna=कितना kitne=कितने " +
            "ka=का ki=की ke=के ko=को se=से par=पर pe=पे aur=और ya=या bhi=भी hi=ही toh=तो to=तो na=ना nahi=नहीं nahin=नहीं haan=हाँ han=हाँ ji=जी ek=एक " +
            "acha=अच्छा accha=अच्छा achha=अच्छा achhi=अच्छी acchi=अच्छी achhe=अच्छे theek=ठीक thik=ठीक bahut=बहुत bohot=बहुत bilkul=बिल्कुल kuch=कुछ sab=सब " +
            "lekin=लेकिन magar=मगर agar=अगर phir=फिर fir=फिर ab=अब abhi=अभी aaj=आज kal=कल yahan=यहाँ yahin=यहीं wahan=वहाँ jab=जब tab=तब saath=साथ sath=साथ " +
            "poori=पूरी puri=पूरी poora=पूरा pura=पूरा tarah=तरह liye=लिए isliye=इसलिए kar=कर karo=करो karna=करना karne=करने karein=करें kare=करे karta=करता karti=करती " +
            "karte=करते kiya=किया kijiye=कीजिए raha=रहा rahi=रही rahe=रहे sakta=सकता sakti=सकती sakte=सकते chahiye=चाहिए chahte=चाहते chahta=चाहता boliye=बोलिए " +
            "bolo=बोलो batao=बताओ bataiye=बताइए bata=बता dekho=देखो dekhiye=देखिए gaya=गया gayi=गई gaye=गए hota=होता hoti=होती hote=होते hoga=होगा hogi=होगी " +
            "dost=दोस्त doston=दोस्तों yaar=यार bhai=भाई namaste=नमस्ते namaskar=नमस्कार shukriya=शुक्रिया dhanyavaad=धन्यवाद dhanyavad=धन्यवाद madad=मदद zaroor=ज़रूर " +
            "matlab=मतलब din=दिन raat=रात subah=सुबह shaam=शाम ghar=घर kaam=काम baat=बात log=लोग paani=पानी pani=पानी khana=खाना mausam=मौसम samay=समय " +
            "wala=वाला wali=वाली wale=वाले apna=अपना apni=अपनी apne=अपने unka=उनका uska=उसका iska=इसका jo=जो koi=कोई sirf=सिर्फ़ thoda=थोड़ा thodi=थोड़ी chhota=छोटा chhoti=छोटी chhote=छोटे bada=बड़ा badi=बड़ी bade=बड़े gaon=गाँव kisan=किसान rehta=रहता rehti=रहती rehte=रहते jahan=जहाँ " +
            "phone=फ़ोन file=फ़ाइल files=फ़ाइलें app=ऐप apps=ऐप्स save=सेव share=शेयर code=कोड website=वेबसाइट online=ऑनलाइन offline=ऑफ़लाइन internet=इंटरनेट " +
            "computer=कंप्यूटर laptop=लैपटॉप mobile=मोबाइल message=मैसेज call=कॉल email=ईमेल mail=मेल photo=फ़ोटो video=वीडियो music=म्यूज़िक song=सॉन्ग " +
            "ready=रेडी okay=ओके ok=ओके please=प्लीज़ sorry=सॉरी thanks=थैंक्स hello=हेलो hey=हे hi=हाय good=गुड great=ग्रेट nice=नाइस cool=कूल wow=वाओ time=टाइम " +
            "project=प्रोजेक्ट model=मॉडल data=डेटा download=डाउनलोड upload=अपलोड update=अपडेट open=ओपन close=क्लोज़ start=स्टार्ट stop=स्टॉप search=सर्च " +
            "google=गूगल youtube=यूट्यूब whatsapp=व्हाट्सऐप facebook=फ़ेसबुक instagram=इंस्टाग्राम android=एंड्रॉइड python=पाइथन java=जावा aureo=ऑरियो " +
            "idea=आइडिया question=क्वेश्चन problem=प्रॉब्लम help=हेल्प try=ट्राई use=यूज़ type=टाइप page=पेज link=लिंक list=लिस्ट game=गेम cricket=क्रिकेट " +
            "movie=मूवी office=ऑफ़िस meeting=मीटिंग plan=प्लान train=ट्रेन ticket=टिकट hotel=होटल bus=बस car=कार doctor=डॉक्टर battery=बैटरी screen=स्क्रीन " +
            "degree=डिग्री celsius=सेल्सियस percent=प्रतिशत weather=वेदर report=रिपोर्ट design=डिज़ाइन alarm=अलार्म second=सेकंड minute=मिनट hour=आवर and=एंड of=ऑफ़ for=फ़ॉर with=विद is=इज़ you=यू your=योर"
        ).split(' ').associate { it.substringBefore('=') to it.substringAfter('=') }

    private val consonants = listOf(
        "chh" to "छ", "sch" to "श", "tch" to "च", "kh" to "ख", "gh" to "घ", "ch" to "च", "jh" to "झ", "th" to "थ", "dh" to "ध", "ph" to "फ़", "bh" to "भ",
        "sh" to "श", "ck" to "क", "ng" to "ंग", "qu" to "क्व", "b" to "ब", "c" to "क", "d" to "द", "f" to "फ़", "g" to "ग", "h" to "ह", "j" to "ज", "k" to "क",
        "l" to "ल", "m" to "म", "n" to "न", "p" to "प", "q" to "क", "r" to "र", "s" to "स", "t" to "त", "v" to "व", "w" to "व", "x" to "क्स", "y" to "य", "z" to "ज़",
    )
    /** Alone, and after a consonant. */
    private val vowels = listOf(
        "aa" to ("आ" to "ा"), "ai" to ("ऐ" to "ै"), "au" to ("औ" to "ौ"), "ee" to ("ई" to "ी"), "ea" to ("ई" to "ी"), "ii" to ("ई" to "ी"), "oo" to ("ऊ" to "ू"),
        "uu" to ("ऊ" to "ू"), "ou" to ("आउ" to "ाउ"), "a" to ("अ" to ""), "i" to ("इ" to "ि"), "u" to ("उ" to "ु"), "e" to ("ए" to "े"), "o" to ("ओ" to "ो"),
    )
    private val long = mapOf("a" to "e", "i" to "aai", "u" to "oo")
    private val atEnd = mapOf("a" to ("आ" to "ा"), "i" to ("ई" to "ी"), "u" to ("ऊ" to "ू"))

    /** As it sounds. English says t and d with the tongue further back, and no e at the end. */
    private fun spelled(word: String, english: Boolean): String {
        var w = word.lowercase()
        if (english) {
            w = Regex("c(?=[eiy])").replace(w, "s")
            w = Regex("(?<=[^aeiou])y$").replace(w, "i")
            w = Regex("(?<=[^aeiou])er$").replace(w, "ar")
            // The e at the end is silent, and makes the vowel before it long: place, line, phone.
            w = Regex("([aiou])([^aeiouwxy])e$").replace(w) { m -> (long[m.groupValues[1]] ?: m.groupValues[1]) + m.groupValues[2] }
            if (w.length > 3 && w.endsWith("e") && w[w.length - 2] !in "aeiou") w = w.dropLast(1)
        }
        val out = StringBuilder()
        var at = 0
        var after = false
        while (at < w.length) {
            val vowel = vowels.firstOrNull { w.startsWith(it.first, at) }
            if (vowel != null) {
                val last = at + vowel.first.length == w.length
                val sound = (if (last) atEnd[vowel.first] else null) ?: vowel.second
                out.append(if (after) sound.second else sound.first)
                at += vowel.first.length
                after = false
                continue
            }
            val same = consonants.firstOrNull { w.startsWith(it.first, at) }
            if (same == null) {
                at++
                continue
            }
            // Two consonants with nothing between them are joined; doubled ones are one in English.
            if (english && at > 0 && w[at] == w[at - 1]) {
                at++
                continue
            }
            if (after && !same.second.startsWith("ं")) out.append('्')
            out.append(if (english) same.second.replace('त', 'ट').replace('द', 'ड') else same.second)
            at += same.first.length
            after = true
        }
        return out.toString()
    }

    private val latin = Regex("""[A-Za-z][A-Za-z']*""")
    private val site = Regex("""(?:https?://|www\.)\S+""")

    private fun word(raw: String, english: Boolean): String {
        val w = raw.replace("'", "")
        // A capital that begins an ordinary word means nothing; several are said letter by letter.
        if (w.length == 1 || (w.length <= 5 && w.all { it.isUpperCase() } && w.lowercase() !in known)) {
            return w.lowercase().map { letters[it - 'a'] }.joinToString(" ")
        }
        return known[w.lowercase()] ?: spelled(w, english)
    }

    private val odd = Regex("""[^ऀ-ॿ0-9 .,!?\n]""")
    private val gap = Regex("""[ \t]+""")
    private val trail = Regex("""\.{2,}|…""")
    private val marks = Regex("""([.!?])[.,]+|,+([.!?])|(,),+""")

    /** Words with commas and full stops, one line for each line. */
    fun clean(text: String): String = text.split('\n').map { raw ->
        val english = !AureoVoiceWords.hinglish(raw)
        var s = figures(site.replace(raw, " "))
        s = latin.replace(s) { " " + word(it.value, english) + " " }
        s = trail.replace(s, ", ").replace("।", ". ").replace("॥", ". ").replace("&", " और ").replace(Regex(" [-–—]+ |—|[;:]"), ", ")
        s = gap.replace(odd.replace(s, " "), " ").replace(Regex(""" (?=[.,!?])"""), "")
        marks.replace(s) { it.groupValues.drop(1).first { g -> g.isNotEmpty() } }.trim().trim(',').trim()
    }.filter { it.isNotEmpty() }.joinToString("\n")

    /** Without any marks, as the voice wants it. */
    fun bare(text: String): String = gap.replace(text.map { if (it in ".,!?\n") ' ' else it }.joinToString(""), " ").trim()
}
