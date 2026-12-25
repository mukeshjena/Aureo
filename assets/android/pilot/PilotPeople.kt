package PKG

import android.Manifest
import android.provider.ContactsContract.CommonDataKinds.Phone
import android.telephony.PhoneNumberUtils
import android.telephony.TelephonyManager
import org.json.JSONArray
import org.json.JSONObject
import java.util.Locale

/** The phone book: finding the person who was named. */
object PilotPeople {
    /** From here on the name that was said is really part of the contact's name. */
    private const val SURE = 75

    class Person(val name: String, val number: String, val score: Int, val rank: Int)

    fun find(wanted: String): List<Person> {
        if (!Pilot.allowed(Manifest.permission.READ_CONTACTS)) throw PilotFail("contacts permission is needed")
        val columns = arrayOf(Phone.CONTACT_ID, Phone.DISPLAY_NAME, Phone.NUMBER, Phone.STARRED, Phone.TYPE, Phone.IS_SUPER_PRIMARY)
        val best = HashMap<Long, Person>()
        val scores = HashMap<String, Int>()
        Pilot.app.contentResolver.query(Phone.CONTENT_URI, columns, null, null, null)?.use { c ->
            while (c.moveToNext()) {
                val id = c.getLong(0)
                val name = c.getString(1) ?: continue
                val number = c.getString(2) ?: continue
                val match = scores.getOrPut(name) { PilotMatch.score(wanted, name) }
                if (match < PilotMatch.ENOUGH) continue
                // Favourites come first among equals; a person's main or mobile number is meant.
                val score = match + if (c.getInt(3) != 0) 3 else 0
                val rank = when {
                    c.getInt(5) != 0 -> 3
                    c.getInt(4) == Phone.TYPE_MOBILE -> 2
                    else -> 1
                }
                if (rank > (best[id]?.rank ?: 0)) best[id] = Person(name, number, score, rank)
            }
        }
        // The same person is often saved twice, once by the phone and once by an app.
        return best.values.sortedWith(compareBy<Person>({ -it.score }, { it.name.length }, { it.name }))
            .distinctBy { it.name.lowercase() + it.number.filter(Char::isDigit).takeLast(8) }
    }

    fun answer(name: String): JSONObject {
        val found = JSONArray()
        find(name).take(5).forEach { found.put(JSONObject().put("name", it.name).put("number", it.number)) }
        return JSONObject().put("found", found)
    }

    /** A name or a number as spoken, as one name and number; never a guess between two people. */
    fun resolve(who: String): Pair<String, String> {
        val raw = who.trim()
        if (raw.count(Char::isDigit) >= 3 && raw.all { it.isDigit() || it in "+ -().*#" }) return "" to raw
        val found = find(raw)
        val first = found.firstOrNull() ?: throw PilotFail("no contact called $raw")
        // A name that only sounds or looks alike is somebody else until the person says so.
        if (first.score < SURE) {
            val near = found.map { it.name }.distinct().take(3).joinToString(", ")
            throw PilotFail("no contact called $raw; close names: $near")
        }
        val equal = found.filter { it.score == first.score }.map { it.name }.distinct()
        if (equal.size > 1) {
            throw PilotFail("several contacts match $raw: " + equal.take(5).joinToString(", ") + "; say which one")
        }
        return first.name to first.number
    }

    /** The number with its country code and digits only, the form WhatsApp wants. */
    fun international(number: String): String {
        val plain = number.filter { it.isDigit() || it == '+' }
        if (plain.startsWith("+")) return plain.filter(Char::isDigit)
        if (plain.startsWith("00")) return plain.drop(2)
        val phone = Pilot.app.getSystemService(TelephonyManager::class.java)
        val country = phone?.simCountryIso.orEmpty()
            .ifEmpty { phone?.networkCountryIso.orEmpty() }
            .ifEmpty { Locale.getDefault().country }
        val full = PhoneNumberUtils.formatNumberToE164(plain, country.uppercase(Locale.ROOT))
            ?: throw PilotFail("the number $number has no country code")
        return full.filter(Char::isDigit)
    }
}
