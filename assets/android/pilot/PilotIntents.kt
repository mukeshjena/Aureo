package PKG

import android.Manifest
import android.app.SearchManager
import android.content.ActivityNotFoundException
import android.content.ComponentName
import android.content.Intent
import android.hardware.camera2.CameraCharacteristics
import android.hardware.camera2.CameraManager
import android.media.AudioManager
import android.net.Uri
import android.os.Build
import android.os.SystemClock
import android.provider.AlarmClock
import android.provider.CalendarContract
import android.provider.MediaStore
import android.provider.Settings
import android.provider.Telephony
import android.telephony.TelephonyManager
import android.view.KeyEvent
import org.json.JSONObject

/** What Android can be asked to do directly, without touching the screen. */
object PilotIntents {
    fun act(what: String, d: JSONObject): String = when (what) {
        "open" -> open(d.getString("name"))
        "link" -> link(d.getString("url"))
        "call" -> call(d.getString("who"))
        "text" -> text(d.getString("who"), d.optString("text"), d.optString("app", "sms"))
        "play" -> play(d.getString("query"), d.optString("app"))
        "media" -> media(d.getString("what"))
        "volume" -> volume(d)
        "torch" -> torch(d.getBoolean("on"))
        "alarm" -> alarm(d)
        "timer" -> timer(d)
        "event" -> event(d)
        "navigate" -> navigate(d.getString("to"))
        "search" -> search(d.getString("query"))
        "settings" -> settings(d.getString("page"))
        "camera" -> camera(d.optString("mode", "photo"))
        else -> throw PilotFail("there is nothing called $what to do")
    }

    private fun start(intent: Intent) {
        // A page behind the lock screen would not be seen.
        if (Pilot.locked()) throw PilotFail("the phone is locked")
        launch(intent)
    }

    /** The accessibility service may open screens while another app is in front. */
    private fun launch(intent: Intent) {
        intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        try {
            PilotSwitch.door().startActivity(intent)
        } catch (e: ActivityNotFoundException) {
            throw PilotFail("no app on this phone can do that")
        }
    }

    private fun tried(intent: Intent): Boolean = try {
        start(intent)
        true
    } catch (e: PilotFail) {
        if (Pilot.locked()) throw e
        false
    } catch (e: SecurityException) {
        false
    }

    private fun installed(pkg: String) = Pilot.app.packageManager.getLaunchIntentForPackage(pkg) != null

    private fun open(name: String): String {
        val app = PilotApps.find(name)
        start(Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER)
            .setComponent(ComponentName(app.pkg, app.activity))
            .addFlags(Intent.FLAG_ACTIVITY_RESET_TASK_IF_NEEDED))
        return "opened ${app.name}"
    }

    private fun link(url: String): String {
        val uri = Uri.parse(url.trim()).normalizeScheme()
        val action = when (uri.scheme) {
            "http", "https", "geo" -> Intent.ACTION_VIEW
            "tel" -> Intent.ACTION_DIAL
            "mailto" -> Intent.ACTION_SENDTO
            else -> throw PilotFail("only web, map, phone and mail links can be opened")
        }
        start(Intent(action, uri))
        return "opened the link"
    }

    private fun call(who: String): String {
        val (name, number) = PilotPeople.resolve(who)
        val label = if (name.isEmpty()) number else "$name ($number)"
        val phone = Pilot.app.getSystemService(TelephonyManager::class.java)
        val urgent = Build.VERSION.SDK_INT >= 29 && try {
            phone?.isEmergencyNumber(number) == true
        } catch (e: Exception) {
            false
        }
        // Codes with * or # can change the phone's settings, so the person presses call.
        val direct = Pilot.allowed(Manifest.permission.CALL_PHONE) && !urgent && number.none { it == '*' || it == '#' }
        val uri = Uri.fromParts("tel", number, null)
        if (direct) {
            launch(Intent(Intent.ACTION_CALL, uri))
            return "calling $label"
        }
        start(Intent(Intent.ACTION_DIAL, uri))
        return "opened the dialer with $label; the call button still has to be pressed"
    }

    private fun text(who: String, body: String, app: String): String {
        val (name, number) = PilotPeople.resolve(who)
        val label = if (name.isEmpty()) number else "$name ($number)"
        when (app) {
            "whatsapp" -> {
                val pkg = listOf("com.whatsapp", "com.whatsapp.w4b").firstOrNull(::installed)
                    ?: throw PilotFail("WhatsApp is not installed")
                val link = Uri.parse("https://api.whatsapp.com/send").buildUpon()
                    .appendQueryParameter("phone", PilotPeople.international(number))
                    .appendQueryParameter("text", body)
                    .build()
                start(Intent(Intent.ACTION_VIEW, link).setPackage(pkg))
            }
            "sms", "" -> {
                val message = Intent(Intent.ACTION_SENDTO, Uri.parse("smsto:" + Uri.encode(number)))
                    .putExtra("sms_body", body)
                Telephony.Sms.getDefaultSmsPackage(Pilot.app)?.let { message.setPackage(it) }
                start(message)
            }
            else -> throw PilotFail("only sms and whatsapp messages can be written")
        }
        return "opened the chat with $label with the text filled in; it is not sent yet"
    }

    private fun play(query: String, app: String): String {
        val target = if (app.isBlank()) null else PilotApps.find(app)
        quiet()
        val fromSearch = Intent(MediaStore.INTENT_ACTION_MEDIA_PLAY_FROM_SEARCH)
            .putExtra(MediaStore.EXTRA_MEDIA_FOCUS, "vnd.android.cursor.item/*")
            .putExtra(SearchManager.QUERY, query)
        if (target == null) {
            if (tried(fromSearch) && begins()) return "music is playing now, asked for $query"
            val web = Uri.parse("https://www.youtube.com/results").buildUpon().appendQueryParameter("search_query", query).build()
            start(Intent(Intent.ACTION_VIEW, web))
            return "showing results for $query on YouTube; tap one to play it"
        }
        val search = Intent(Intent.ACTION_SEARCH).setPackage(target.pkg).putExtra(SearchManager.QUERY, query)
        // YouTube only searches; most music apps start playing by themselves.
        val video = target.pkg == "com.google.android.youtube"
        if (!video && tried(fromSearch.setPackage(target.pkg)) && begins()) return "${target.name} is playing now, asked for $query"
        // YouTube Music opens but stays silent for many requests; its result page always works.
        if (target.pkg == "com.google.android.apps.youtube.music") {
            val page = Uri.parse("https://music.youtube.com/search").buildUpon().appendQueryParameter("q", query).build()
            if (tried(Intent(Intent.ACTION_VIEW, page).setPackage(target.pkg))) {
                return "nothing plays yet; showing results for $query in ${target.name}; tap the best song to play it"
            }
        }
        if (tried(search)) return "showing results for $query in ${target.name}; tap one to play it"
        open(target.name)
        return "opened ${target.name}; search there for $query"
    }

    private val sound get() = Pilot.app.getSystemService(AudioManager::class.java)

    /** Stops what plays now, so sound afterwards means the new song. */
    private fun quiet() {
        if (!sound.isMusicActive) return
        press(KeyEvent.KEYCODE_MEDIA_PAUSE)
        heard(false, 1500)
    }

    /** An app that was asked for a song often opens without playing it. */
    private fun begins(): Boolean = heard(true, 6000)

    private fun heard(playing: Boolean, ms: Long): Boolean {
        val end = SystemClock.uptimeMillis() + ms
        while (sound.isMusicActive != playing) {
            if (SystemClock.uptimeMillis() > end) return false
            Thread.sleep(150)
        }
        return true
    }

    private fun press(code: Int) {
        PilotEars.forgetSong()
        sound.dispatchMediaKeyEvent(KeyEvent(KeyEvent.ACTION_DOWN, code))
        sound.dispatchMediaKeyEvent(KeyEvent(KeyEvent.ACTION_UP, code))
    }

    private fun media(what: String): String {
        val code = when (what) {
            "play" -> KeyEvent.KEYCODE_MEDIA_PLAY
            "pause" -> KeyEvent.KEYCODE_MEDIA_PAUSE
            "next" -> KeyEvent.KEYCODE_MEDIA_NEXT
            "previous" -> KeyEvent.KEYCODE_MEDIA_PREVIOUS
            "stop" -> KeyEvent.KEYCODE_MEDIA_STOP
            else -> throw PilotFail("the player cannot do $what")
        }
        press(code)
        if (what == "play" && !heard(true, 2500)) throw PilotFail("nothing was paused; play a song in a music app instead")
        return "sent $what to the player"
    }

    private fun volume(d: JSONObject): String {
        val audio = Pilot.app.getSystemService(AudioManager::class.java)
        val stream = AudioManager.STREAM_MUSIC
        val show = AudioManager.FLAG_SHOW_UI
        val top = audio.getStreamMaxVolume(stream)
        if (d.has("to")) {
            val to = d.getInt("to").coerceIn(0, 100)
            audio.setStreamVolume(stream, (to * top + 50) / 100, show)
        } else {
            val dir = when (d.getString("dir")) {
                "up" -> AudioManager.ADJUST_RAISE
                "down" -> AudioManager.ADJUST_LOWER
                "mute" -> AudioManager.ADJUST_MUTE
                else -> throw PilotFail("the volume goes up, down or mute")
            }
            audio.adjustStreamVolume(stream, dir, show)
        }
        return "volume is at ${audio.getStreamVolume(stream) * 100 / top.coerceAtLeast(1)} percent"
    }

    private fun torch(on: Boolean): String {
        val cameras = Pilot.app.getSystemService(CameraManager::class.java)
        try {
            val flash = cameras.cameraIdList.filter {
                cameras.getCameraCharacteristics(it).get(CameraCharacteristics.FLASH_INFO_AVAILABLE) == true
            }
            val back = flash.firstOrNull {
                cameras.getCameraCharacteristics(it).get(CameraCharacteristics.LENS_FACING) == CameraCharacteristics.LENS_FACING_BACK
            }
            cameras.setTorchMode(back ?: flash.firstOrNull() ?: throw PilotFail("this phone has no torch"), on)
        } catch (e: android.hardware.camera2.CameraAccessException) {
            throw PilotFail("the torch is busy while the camera is in use")
        }
        return if (on) "torch is on" else "torch is off"
    }

    private fun alarm(d: JSONObject): String {
        val hour = d.getInt("hour")
        val minute = d.optInt("minute", 0)
        if (hour !in 0..23 || minute !in 0..59) throw PilotFail("that is not a time of day")
        start(Intent(AlarmClock.ACTION_SET_ALARM)
            .putExtra(AlarmClock.EXTRA_HOUR, hour)
            .putExtra(AlarmClock.EXTRA_MINUTES, minute)
            .putExtra(AlarmClock.EXTRA_MESSAGE, d.optString("label"))
            .putExtra(AlarmClock.EXTRA_SKIP_UI, true))
        return "set an alarm for %02d:%02d".format(hour, minute)
    }

    private fun timer(d: JSONObject): String {
        val seconds = d.getInt("seconds")
        if (seconds !in 1..86400) throw PilotFail("a timer runs from one second to a day")
        start(Intent(AlarmClock.ACTION_SET_TIMER)
            .putExtra(AlarmClock.EXTRA_LENGTH, seconds)
            .putExtra(AlarmClock.EXTRA_MESSAGE, d.optString("label"))
            .putExtra(AlarmClock.EXTRA_SKIP_UI, true))
        return "started a timer of $seconds seconds"
    }

    private fun event(d: JSONObject): String {
        val begin = d.getLong("start")
        start(Intent(Intent.ACTION_INSERT, CalendarContract.Events.CONTENT_URI)
            .putExtra(CalendarContract.Events.TITLE, d.getString("title"))
            .putExtra(CalendarContract.EXTRA_EVENT_BEGIN_TIME, begin)
            .putExtra(CalendarContract.EXTRA_EVENT_END_TIME, begin + d.optLong("minutes", 60).coerceAtLeast(1) * 60_000))
        return "opened the new event in the calendar; it still has to be saved"
    }

    private fun navigate(to: String): String {
        val maps = Intent(Intent.ACTION_VIEW, Uri.parse("google.navigation:q=" + Uri.encode(to)))
            .setPackage("com.google.android.apps.maps")
        if (!tried(maps)) start(Intent(Intent.ACTION_VIEW, Uri.parse("geo:0,0?q=" + Uri.encode(to))))
        return "opened the way to $to"
    }

    private fun search(query: String): String {
        if (!tried(Intent(Intent.ACTION_WEB_SEARCH).putExtra(SearchManager.QUERY, query))) {
            val web = Uri.parse("https://www.google.com/search").buildUpon().appendQueryParameter("q", query).build()
            start(Intent(Intent.ACTION_VIEW, web))
        }
        return "searched for $query"
    }

    private fun settings(page: String): String {
        val action = when (page) {
            "wifi" -> Settings.ACTION_WIFI_SETTINGS
            "bluetooth" -> Settings.ACTION_BLUETOOTH_SETTINGS
            "display" -> Settings.ACTION_DISPLAY_SETTINGS
            "sound" -> Settings.ACTION_SOUND_SETTINGS
            "battery" -> Intent.ACTION_POWER_USAGE_SUMMARY
            "apps" -> Settings.ACTION_APPLICATION_SETTINGS
            "location" -> Settings.ACTION_LOCATION_SOURCE_SETTINGS
            "data" -> if (Build.VERSION.SDK_INT >= 28) Settings.ACTION_DATA_USAGE_SETTINGS else Settings.ACTION_WIRELESS_SETTINGS
            "about" -> Settings.ACTION_DEVICE_INFO_SETTINGS
            "storage" -> Settings.ACTION_INTERNAL_STORAGE_SETTINGS
            "notifications" -> "android.settings.NOTIFICATION_SETTINGS"
            "security" -> Settings.ACTION_SECURITY_SETTINGS
            "accounts" -> Settings.ACTION_SYNC_SETTINGS
            "language" -> Settings.ACTION_LOCALE_SETTINGS
            "keyboard" -> Settings.ACTION_INPUT_METHOD_SETTINGS
            "date" -> Settings.ACTION_DATE_SETTINGS
            "hotspot" -> "android.settings.TETHER_SETTINGS"
            "airplane" -> Settings.ACTION_AIRPLANE_MODE_SETTINGS
            "nfc" -> Settings.ACTION_NFC_SETTINGS
            "accessibility" -> Settings.ACTION_ACCESSIBILITY_SETTINGS
            "update" -> "android.settings.SYSTEM_UPDATE_SETTINGS"
            "main" -> Settings.ACTION_SETTINGS
            else -> throw PilotFail("there is no settings page called $page")
        }
        if (tried(Intent(action))) return "opened the $page settings"
        start(Intent(Settings.ACTION_SETTINGS))
        return "opened the first page of the settings, there is no direct way to $page"
    }

    private fun camera(mode: String): String {
        val intent = Intent(if (mode == "video") MediaStore.INTENT_ACTION_VIDEO_CAMERA else MediaStore.INTENT_ACTION_STILL_IMAGE_CAMERA)
        if (mode == "selfie") {
            // No official way to ask for the front camera; camera apps know one or another of these.
            intent.putExtra("android.intent.extras.CAMERA_FACING", 1)
                .putExtra("android.intent.extras.LENS_FACING_FRONT", 1)
                .putExtra("android.intent.extra.USE_FRONT_CAMERA", true)
                .putExtra("com.google.assistant.extra.USE_FRONT_CAMERA", true)
        }
        start(intent)
        return when (mode) {
            "selfie" -> "opened the camera for a selfie; if it shows the back camera, tap the switch camera button"
            "video" -> "opened the video camera"
            else -> "opened the camera"
        }
    }
}
