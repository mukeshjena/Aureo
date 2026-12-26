package PKG

import android.Manifest
import android.app.Activity
import android.content.ComponentName
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.Settings

/** Sends the person to the dialog or settings page where one thing can be allowed. */
object PilotGrant {
    fun open(what: String) {
        when (what) {
            "service" -> {
                val own = ComponentName(Pilot.app, PilotService::class.java).flattenToString()
                // Some phones scroll to and mark our entry when they are told which one it is.
                val extras = Bundle().apply { putString(":settings:fragment_args_key", own) }
                start(Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS)
                    .putExtra(":settings:fragment_args_key", own)
                    .putExtra(":settings:show_fragment_args", extras))
            }
            "mic" -> ask(Manifest.permission.RECORD_AUDIO)
            "inbox" -> start(Intent("android.settings.ACTION_NOTIFICATION_LISTENER_SETTINGS"))
            // Android wants the two asked one after the other.
            "place" -> if (!PilotWatch.may(Pilot.app)) {
                ask(Manifest.permission.ACCESS_FINE_LOCATION)
            } else if (Build.VERSION.SDK_INT >= 29) {
                ask("android.permission.ACCESS_BACKGROUND_LOCATION")
            }
            "contacts" -> ask(Manifest.permission.READ_CONTACTS)
            "phone" -> ask(Manifest.permission.CALL_PHONE)
            "notify" -> {
                if (Build.VERSION.SDK_INT >= 33 && !Pilot.allowed("android.permission.POST_NOTIFICATIONS")) {
                    ask("android.permission.POST_NOTIFICATIONS")
                } else if (Build.VERSION.SDK_INT >= 26) {
                    start(Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS)
                        .putExtra(Settings.EXTRA_APP_PACKAGE, Pilot.app.packageName))
                } else {
                    info()
                }
            }
            "files" -> {
                val own = Uri.parse("package:" + Pilot.app.packageName)
                if (Build.VERSION.SDK_INT >= 30) {
                    start(Intent(Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION, own))
                } else {
                    info()
                }
            }
            "write" -> start(Intent(Settings.ACTION_MANAGE_WRITE_SETTINGS, Uri.parse("package:" + Pilot.app.packageName)))
            "dnd" -> start(Intent(Settings.ACTION_NOTIFICATION_POLICY_ACCESS_SETTINGS))
            "battery" -> start(Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS))
            "restricted", "info" -> info()
            else -> throw PilotFail("there is nothing called $what to allow")
        }
    }

    /** Only Android can take a permission away, so this leads to where it does. */
    fun revoke(what: String) {
        when (what) {
            "service", "inbox", "files", "battery", "write", "dnd" -> open(what)
            "notify" -> if (Build.VERSION.SDK_INT >= 26) {
                start(Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS)
                    .putExtra(Settings.EXTRA_APP_PACKAGE, Pilot.app.packageName))
            } else {
                info()
            }
            else -> info()
        }
    }

    fun info() {
        start(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:" + Pilot.app.packageName)))
    }

    private fun ask(permission: String) {
        if (Pilot.allowed(permission)) return
        start(Intent(Pilot.app, PilotAsk::class.java).putExtra("permission", permission))
    }

    private fun start(intent: Intent) {
        intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        try {
            (PilotService.instance ?: Pilot.app).startActivity(intent)
        } catch (e: Exception) {
            throw PilotFail("the settings page could not be opened")
        }
    }
}

/** An invisible screen that only shows Android's permission dialog, over whatever is in front. */
class PilotAsk : Activity() {
    private var couldExplain = false

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        Pilot.init(this)
        val permission = intent.getStringExtra("permission")
        if (permission == null) {
            finish()
            return
        }
        couldExplain = shouldShowRequestPermissionRationale(permission)
        if (savedInstanceState == null) requestPermissions(arrayOf(permission), 41)
    }

    override fun onRequestPermissionsResult(code: Int, permissions: Array<out String>, results: IntArray) {
        val permission = permissions.firstOrNull()
        if (permission != null) {
            val key = "asked_$permission"
            val before = Pilot.prefs().getBoolean(key, false)
            val refused = results.firstOrNull() != android.content.pm.PackageManager.PERMISSION_GRANTED
            // Android shows nothing any more once something was refused for good.
            if (refused && before && !couldExplain && !shouldShowRequestPermissionRationale(permission)) {
                PilotGrant.info()
            }
            Pilot.prefs().edit().putBoolean(key, true).apply()
        }
        finish()
    }
}
