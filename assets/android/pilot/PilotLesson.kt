package PKG

import android.view.accessibility.AccessibilityEvent
import org.json.JSONArray
import org.json.JSONObject

/**
 * Watches while the person shows how something is done, and writes the steps down in words. It runs
 * only between "Show me" and "Done". What stands in password fields is never taken in, and typed
 * words are shown to the person before anything is kept.
 */
object PilotLesson {
    private const val MOST = 60

    @Volatile private var on = false
    private val steps = ArrayList<Pair<String, String>>()
    private var app = ""

    @Synchronized
    fun begin() {
        Pilot.needService()
        steps.clear()
        app = ""
        on = true
        Pilot.main.post { PilotPill.show("working", "Show me. Come back to Aureo when you are done.") }
    }

    @Synchronized
    fun end(): JSONObject {
        on = false
        Pilot.main.post { PilotPill.show("idle", "") }
        PilotSwitch.over()
        val out = JSONArray()
        steps.forEach { out.put(JSONObject().put("do", it.first).put("what", it.second)) }
        steps.clear()
        return JSONObject().put("steps", out)
    }

    fun running() = on

    private fun add(what: String, words: String) {
        val clean = words.replace(Regex("\\s+"), " ").trim().take(200)
        if (clean.isEmpty() || steps.size >= MOST) return
        val last = steps.lastOrNull()
        // Each letter is an event of its own; only the whole counts.
        if (what == "type" && last?.first == "type") steps.removeAt(steps.size - 1)
        if (last == what to clean && what != "tap") return
        steps.add(what to clean)
    }

    @Synchronized
    fun note(e: AccessibilityEvent) {
        if (!on) return
        PilotSwitch.working()
        val pkg = e.packageName?.toString().orEmpty()
        if (pkg == Pilot.app.packageName || pkg == "com.android.systemui") return
        when (e.eventType) {
            AccessibilityEvent.TYPE_WINDOW_STATE_CHANGED -> {
                val pm = Pilot.app.packageManager
                // Only what can be opened from the home screen is an app to people, and the keyboard is none.
                if (pkg == app || pm.getLaunchIntentForPackage(pkg) == null) return
                app = pkg
                val name = try {
                    pm.getApplicationLabel(pm.getApplicationInfo(pkg, 0)).toString()
                } catch (x: Exception) {
                    return
                }
                add("open", name)
            }
            AccessibilityEvent.TYPE_VIEW_CLICKED, AccessibilityEvent.TYPE_VIEW_LONG_CLICKED -> {
                if (app != pkg) return
                val said = e.contentDescription?.toString() ?: e.text.joinToString(" ")
                val id = try { e.source?.viewIdResourceName?.substringAfterLast('/')?.replace('_', ' ') } catch (x: Exception) { null }
                add(if (e.eventType == AccessibilityEvent.TYPE_VIEW_CLICKED) "tap" else "hold", said.ifBlank { id.orEmpty() })
            }
            AccessibilityEvent.TYPE_VIEW_TEXT_CHANGED -> {
                val secret = e.isPassword || try { e.source?.isPassword == true } catch (x: Exception) { false }
                if (!secret && app == pkg) add("type", e.text.joinToString(" "))
            }
        }
    }
}
