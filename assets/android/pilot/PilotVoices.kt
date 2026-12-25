package PKG

import android.content.Context
import android.speech.tts.TextToSpeech
import android.speech.tts.Voice
import java.util.Locale

/**
 * Which voice speaks. Android does not tell women's voices from men's, so the names of Google's
 * voices are known here (as listed by the Readium project). Without a choice a woman's voice speaks.
 */
object PilotVoices {
    private val women = setOf(
        "en-in-x-ena", "en-in-x-enc", "hi-in-x-hia", "hi-in-x-hic",
        "en-us-x-tpf", "en-us-x-iob", "en-us-x-iog", "en-us-x-tpc", "en-us-x-sfg",
        "en-gb-x-gba", "en-gb-x-gbc", "en-gb-x-gbg", "en-au-x-aua", "en-au-x-auc",
    )
    private val men = setOf(
        "en-in-x-end", "en-in-x-ene", "hi-in-x-hid", "hi-in-x-hie",
        "en-us-x-iom", "en-us-x-iol", "en-us-x-tpd",
        "en-gb-x-rjs", "en-gb-x-gbb", "en-gb-x-gbd", "en-au-x-aub", "en-au-x-aud",
    )

    /** The same voice comes twice: kept on the phone, and made online. */
    private fun code(name: String) = name.lowercase(Locale.ROOT).removeSuffix("-local").removeSuffix("-network")

    private fun here(v: Voice) =
        !v.features.orEmpty().contains(TextToSpeech.Engine.KEY_FEATURE_NOT_INSTALLED)

    private fun all(engine: TextToSpeech): List<Voice> =
        try { engine.voices?.filter { it != null && here(it) } ?: emptyList() } catch (e: Exception) { emptyList() }

    /** A woman's voice kept on the phone, so that it answers at once and without internet. */
    private fun woman(voices: List<Voice>, language: String): Voice? {
        val country = Locale.getDefault().country
        return voices.filter { it.locale.language == language && code(it.name) in women }.minWithOrNull(
            compareBy({ it.isNetworkConnectionRequired }, { it.locale.country != country }, { women.indexOf(code(it.name)) })
        )
    }

    private val scripts = mapOf(
        Character.UnicodeScript.DEVANAGARI to "hi", Character.UnicodeScript.BENGALI to "bn", Character.UnicodeScript.GURMUKHI to "pa",
        Character.UnicodeScript.GUJARATI to "gu", Character.UnicodeScript.ORIYA to "or", Character.UnicodeScript.TAMIL to "ta",
        Character.UnicodeScript.TELUGU to "te", Character.UnicodeScript.KANNADA to "kn", Character.UnicodeScript.MALAYALAM to "ml",
        Character.UnicodeScript.ARABIC to "ar", Character.UnicodeScript.HEBREW to "he", Character.UnicodeScript.CYRILLIC to "ru",
        Character.UnicodeScript.GREEK to "el", Character.UnicodeScript.THAI to "th", Character.UnicodeScript.HANGUL to "ko",
        Character.UnicodeScript.HIRAGANA to "ja", Character.UnicodeScript.KATAKANA to "ja", Character.UnicodeScript.HAN to "zh",
    )

    /** The language that the letters call for, or null for Latin ones, which any voice can read. */
    private fun language(text: String): String? {
        val found = text.filter { it.isLetter() }.groupingBy { scripts[Character.UnicodeScript.of(it.code)] }.eachCount()
        // Japanese is written with Chinese letters too.
        if ("ja" in found) return "ja"
        return found.filterKeys { it != null }.maxByOrNull { it.value }?.key ?: if (AureoVoiceWords.hinglish(text)) "hi" else null
    }

    /** Old codes that Android still gives for a few languages. */
    private fun same(a: String, b: String) = Locale(a).language == Locale(b).language

    /** Sets speed, tone and voice as chosen in the app, for the text that is said next. */
    fun apply(engine: TextToSpeech, context: Context, text: String) {
        val saved = context.getSharedPreferences("aureo_voice", 0).getString("choice", "") ?: ""
        val part = saved.split("\t")
        engine.setSpeechRate(part.getOrNull(1)?.toFloatOrNull() ?: 1f)
        engine.setPitch(part.getOrNull(2)?.toFloatOrNull() ?: 1f)
        val voices = all(engine)
        val name = part.getOrNull(0) ?: ""
        val chosen = if (name.isEmpty()) null else voices.firstOrNull { it.name == name }
        // English voices cannot read other letters; a chosen man stays a man.
        val needed = language(text)?.takeIf { chosen == null || !same(chosen.locale.language, it) }
        if (needed != null) {
            val able = voices.filter { same(it.locale.language, needed) }.sortedBy { it.isNetworkConnectionRequired }
            val man = chosen != null && code(chosen.name) in men
            val voice = (if (man) able.firstOrNull { code(it.name) in men } else woman(voices, needed)) ?: able.firstOrNull()
            if (voice != null) engine.voice = voice
            // The engine may know the language without listing a voice, or fetch it.
            else engine.setLanguage(if (needed == "hi") Locale("hi", "IN") else Locale(needed))
            return
        }
        // In any other language the phone's own voice knows best.
        val voice = chosen ?: woman(voices, Locale.getDefault().language)
            ?: try { engine.defaultVoice } catch (e: Exception) { null }
        if (voice != null) engine.voice = voice
    }

    /** The voices to choose from as JSON, women first. */
    fun list(engine: TextToSpeech): String {
        val home = Locale.getDefault()
        val wanted = setOf(home.language, "en", "hi")
        fun kind(v: Voice) = when (code(v.name)) { in women -> 0; in men -> 1; else -> 2 }
        val usable = all(engine).filter { it.locale.language in wanted }.sortedWith(
            compareBy(
                { it.locale.country != home.country }, { it.locale.toString() }, { kind(it) },
                { code(it.name) }, { it.isNetworkConnectionRequired },
            )
        ).take(60)
        val number = HashMap<String, Int>()
        val count = HashMap<String, Int>()
        val list = org.json.JSONArray()
        for (v in usable) {
            val group = v.locale.displayName + " \u00b7 " + listOf("Female", "Male", "Voice")[kind(v)]
            val n = number.getOrPut(code(v.name)) { (count[group] ?: 0) + 1 }
            count[group] = maxOf(count[group] ?: 0, n)
            list.put(org.json.JSONObject().put("id", v.name).put("name", "$group $n").put("online", v.isNetworkConnectionRequired))
        }
        return list.toString()
    }
}
