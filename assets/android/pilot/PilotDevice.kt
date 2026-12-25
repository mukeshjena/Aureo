package PKG

import android.app.NotificationManager
import android.content.Intent
import android.media.AudioDeviceInfo
import android.media.AudioManager
import android.net.Uri
import android.os.BatteryManager
import android.provider.ContactsContract
import android.provider.Settings
import android.view.accessibility.AccessibilityNodeInfo
import org.json.JSONObject
import kotlin.math.exp
import kotlin.math.ln
import kotlin.math.roundToInt
import kotlin.math.sqrt

/** Settings of the phone and pages of other apps that Android opens or changes when asked. */
object PilotDevice {
    fun act(what: String, d: JSONObject): String = when (what) {
        "brightness" -> brightness(d)
        "rotate" -> rotate(d.getString("name"))
        "ringer" -> ringer(d.getString("name"))
        "dnd" -> quiet(d.getBoolean("on"))
        "contact" -> contact(d.getString("who"))
        "way" -> way(d.getString("to"), d.optString("by", "drive"))
        "map" -> map(d.getString("to"))
        "share" -> share(d.getString("text"))
        "sweep" -> sweep()
        else -> throw PilotFail("there is nothing called $what to do")
    }

    fun mayWrite() = Settings.System.canWrite(Pilot.app)

    private val notices get() = Pilot.app.getSystemService(NotificationManager::class.java)
    private val audio get() = Pilot.app.getSystemService(AudioManager::class.java)

    fun mayQuiet() = notices.isNotificationPolicyAccessGranted

    /** Adds what small questions and the voice have to know. */
    fun describe(state: JSONObject): JSONObject {
        val battery = Pilot.app.getSystemService(BatteryManager::class.java)
        return state
            .put("level", battery.getIntProperty(BatteryManager.BATTERY_PROPERTY_CAPACITY))
            .put("charging", battery.isCharging)
            .put("write", mayWrite())
            .put("dnd", mayQuiet())
            .put("hush", hush())
    }

    /** Nobody wants to be spoken to now: a call goes on, or the phone was silenced and the
     * voice would come out of its speaker. */
    private fun hush(): Boolean {
        if (audio.mode != AudioManager.MODE_NORMAL) return true
        val silent = audio.ringerMode != AudioManager.RINGER_MODE_NORMAL ||
            notices.currentInterruptionFilter > NotificationManager.INTERRUPTION_FILTER_ALL
        return silent && !inEar()
    }

    private fun inEar(): Boolean {
        val worn = setOf(
            AudioDeviceInfo.TYPE_WIRED_HEADSET, AudioDeviceInfo.TYPE_WIRED_HEADPHONES,
            AudioDeviceInfo.TYPE_BLUETOOTH_A2DP, AudioDeviceInfo.TYPE_BLUETOOTH_SCO,
            AudioDeviceInfo.TYPE_USB_HEADSET, 26,
        )
        return audio.getDevices(AudioManager.GET_DEVICES_OUTPUTS).any { it.type in worn }
    }

    /** Opens the page where the person can allow it, and says so. */
    private fun need(what: String, why: String): Nothing {
        PilotGrant.open(what)
        throw PilotFail("Aureo may not change $why yet; the page to allow it is open now")
    }

    private fun start(intent: Intent) {
        if (Pilot.locked()) throw PilotFail("the phone is locked")
        intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        try {
            PilotSwitch.door().startActivity(intent)
        } catch (e: android.content.ActivityNotFoundException) {
            throw PilotFail("no app on this phone can do that")
        }
    }

    // The slider of Android moves by what the eye sees, not by the light. These are its own
    // numbers (the hybrid log gamma curve), so 40 percent stands where 40 is expected.
    private const val R = 0.5
    private const val A = 0.17883277
    private const val B = 0.28466892
    private const val C = 0.55991073

    private fun light(seen: Double): Double =
        (if (seen <= R) (seen / R) * (seen / R) else exp((seen - C) / A) + B) / 12

    private fun seen(light: Double): Double {
        val v = light * 12
        return if (v <= 1) sqrt(v) * R else A * ln(v - B) + C
    }

    private fun brightness(d: JSONObject): String {
        if (!mayWrite()) need("write", "the brightness")
        val box = Pilot.app.contentResolver
        val mode = Settings.System.SCREEN_BRIGHTNESS_MODE
        if (d.optString("dir") == "auto") {
            Settings.System.putInt(box, mode, Settings.System.SCREEN_BRIGHTNESS_MODE_AUTOMATIC)
            return "the brightness follows the light around now"
        }
        val old = Settings.System.getInt(box, Settings.System.SCREEN_BRIGHTNESS, 128)
        val now = (seen(old / 255.0) * 100).roundToInt()
        val to = when (d.optString("dir")) {
            "up" -> now + 20
            "down" -> now - 20
            else -> d.getInt("to")
        }.coerceIn(1, 100)
        Settings.System.putInt(box, mode, Settings.System.SCREEN_BRIGHTNESS_MODE_MANUAL)
        val value = (light(to / 100.0) * 255).roundToInt().coerceIn(2, 255)
        Settings.System.putInt(box, Settings.System.SCREEN_BRIGHTNESS, value)
        return "the brightness is at $to percent"
    }

    private fun rotate(way: String): String {
        if (!mayWrite()) need("write", "the screen rotation")
        val box = Pilot.app.contentResolver
        val auto = way == "auto"
        if (!auto) Settings.System.putInt(box, Settings.System.USER_ROTATION, if (way == "landscape") 1 else 0)
        Settings.System.putInt(box, Settings.System.ACCELEROMETER_ROTATION, if (auto) 1 else 0)
        return if (auto) "the screen turns by itself now" else "the screen stays in $way now, where the app allows it"
    }

    private fun ringer(name: String): String {
        val mode = when (name) {
            "silent" -> AudioManager.RINGER_MODE_SILENT
            "vibrate" -> AudioManager.RINGER_MODE_VIBRATE
            else -> AudioManager.RINGER_MODE_NORMAL
        }
        try {
            audio.ringerMode = mode
        } catch (e: SecurityException) {
            // Silent counts as "do not disturb", which has a permission of its own.
            need("dnd", "that")
        }
        if (audio.ringerMode != mode) throw PilotFail("the phone did not change its ringer")
        return "the phone is on $name now"
    }

    private fun quiet(on: Boolean): String {
        if (!mayQuiet()) need("dnd", "do not disturb")
        val all = NotificationManager.INTERRUPTION_FILTER_ALL
        notices.setInterruptionFilter(if (on) NotificationManager.INTERRUPTION_FILTER_PRIORITY else all)
        Thread.sleep(300)
        val isOn = notices.currentInterruptionFilter != all
        // From Android 15 on an app can only end what it began itself.
        if (isOn != on) throw PilotFail("do not disturb was set by the phone itself; press quick and switch it there")
        return if (on) "do not disturb is on" else "do not disturb is off"
    }

    private fun contact(who: String): String {
        val (name, number) = PilotPeople.resolve(who)
        val look = Uri.withAppendedPath(ContactsContract.PhoneLookup.CONTENT_FILTER_URI, Uri.encode(number))
        val columns = arrayOf(ContactsContract.PhoneLookup._ID, ContactsContract.PhoneLookup.LOOKUP_KEY)
        val card = Pilot.app.contentResolver.query(look, columns, null, null, null)?.use {
            if (it.moveToFirst()) ContactsContract.Contacts.getLookupUri(it.getLong(0), it.getString(1)) else null
        } ?: throw PilotFail("no contact called $who")
        start(Intent(Intent.ACTION_VIEW, card))
        return "opened the contact ${name.ifEmpty { who }}"
    }

    private fun way(to: String, by: String): String {
        val mode = when (by) {
            "walk" -> "walking"
            "bike" -> "bicycling"
            "transit" -> "transit"
            else -> "driving"
        }
        val page = Uri.parse("https://www.google.com/maps/dir/").buildUpon()
            .appendQueryParameter("api", "1")
            .appendQueryParameter("destination", to)
            .appendQueryParameter("travelmode", mode)
            .build()
        val maps = "com.google.android.apps.maps"
        val has = Pilot.app.packageManager.getLaunchIntentForPackage(maps) != null
        start(Intent(Intent.ACTION_VIEW, page).apply { if (has) setPackage(maps) })
        return "opened the way to $to ($mode); press Start there to be guided"
    }

    private fun map(place: String): String {
        start(Intent(Intent.ACTION_VIEW, Uri.parse("geo:0,0?q=" + Uri.encode(place))))
        return "opened $place on the map"
    }

    private fun share(text: String): String {
        val send = Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, text)
        start(Intent.createChooser(send, null))
        return "opened the share menu; choose the app there"
    }

    /** Android has no command for this, so the button of the overview is looked for. */
    private fun sweep(): String {
        if (Pilot.locked()) throw PilotFail("the phone is locked")
        PilotDoer.key("recents")
        Thread.sleep(900)
        val name = Regex("^(clear|close|dismiss) all( apps)?$|^सभी (साफ़|साफ|बंद) कर", RegexOption.IGNORE_CASE)
        val id = Regex("clear_all|close_all|clear_button|recents_clear", RegexOption.IGNORE_CASE)
        val size = PilotOverlay.screenSize()
        for (round in 0..7) {
            val button = PilotDoer.matching {
                it.isClickable && (name.containsMatchIn(PilotReader.ownText(it)) ||
                    id.containsMatchIn(it.viewIdResourceName.orEmpty()))
            }.firstOrNull()
            if (button?.performAction(AccessibilityNodeInfo.ACTION_CLICK) == true) return "closed the recent apps"
            // On some phones the button stands behind the oldest app.
            PilotDoer.gesture(size.x / 5, size.y / 2, size.x * 9 / 10, size.y / 2, 180)
            Thread.sleep(500)
        }
        PilotDoer.key("home")
        throw PilotFail("there are no open apps, or this phone has no button to close them all")
    }
}
