package PKG

import android.content.Intent
import android.net.Uri
import android.provider.Telephony
import org.json.JSONArray
import org.json.JSONObject

/** The apps on the home screen: listing them and picking the one that was named. */
object PilotApps {
    class App(val name: String, val pkg: String, val activity: String)

    private fun all(): List<App> {
        val pm = Pilot.app.packageManager
        val main = Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER)
        return pm.queryIntentActivities(main, 0).map {
            App(it.loadLabel(pm).toString(), it.activityInfo.packageName, it.activityInfo.name)
        }
    }

    fun list(): JSONObject {
        val names = all().map { it.name }.distinct().sortedWith(String.CASE_INSENSITIVE_ORDER)
        return JSONObject().put("names", JSONArray(names))
    }

    /** The app for a spoken name: the exact one first, never a wildly different one. */
    fun find(wanted: String): App {
        val apps = all()
        val scored = apps.map { it to PilotMatch.score(wanted, it.name) }.filter { it.second >= PilotMatch.ENOUGH }
        // Among equals a longer spoken name means the longer app name, a shorter one the shorter.
        val best = scored.sortedWith(compareBy<Pair<App, Int>>(
            { -it.second }, { if (it.second == 55) -it.first.name.length else it.first.name.length },
        )).firstOrNull()?.first
        if (best != null) return best
        role(wanted)?.let { pkg -> apps.firstOrNull { it.pkg == pkg }?.let { return it } }
        val q = PilotMatch.words(wanted).joinToString("")
        val near = apps.map { it.name }.distinct()
            .sortedBy { PilotMatch.distance(q, PilotMatch.words(it).joinToString("")) }.take(3)
        throw PilotFail("no app called $wanted; close names: " + near.joinToString(", "))
    }

    /** "The browser" or "messages" mean whichever app has that job on this phone. */
    private fun role(wanted: String): String? {
        val pm = Pilot.app.packageManager
        fun handler(intent: Intent) = pm.resolveActivity(intent, 0)?.activityInfo?.packageName
        return when (PilotMatch.words(wanted).joinToString("")) {
            "browser", "internet", "web" -> handler(Intent(Intent.ACTION_VIEW, Uri.parse("https://example.com")))
            "messages", "message", "sms", "texts" -> Telephony.Sms.getDefaultSmsPackage(Pilot.app)
            "phone", "dialer", "dialler" -> handler(Intent(Intent.ACTION_DIAL))
            else -> null
        }
    }
}
