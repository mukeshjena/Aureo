package PKG

import android.accessibilityservice.AccessibilityService
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.res.Configuration
import android.os.SystemClock
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityWindowInfo

/** The permission to see and touch other apps. Android keeps it running once it is switched on. */
class PilotService : AccessibilityService() {
    companion object {
        @Volatile
        var instance: PilotService? = null
            private set

        /** When the screen last changed, for `settle`. */
        @Volatile
        var changedAt = 0L
            private set
    }

    @Volatile
    var keyboardOpen = false
        private set

    private val screenWatch = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            try {
                // Nobody is listened to through a dark screen.
                if (intent.action == Intent.ACTION_SCREEN_OFF) PilotEars.abandon()
                PilotOverlay.syncBubble()
                if (intent.action != Intent.ACTION_SCREEN_OFF) PilotRoutines.awake(context)
            } catch (e: Throwable) {
            }
        }
    }
    private var watching = false

    override fun onServiceConnected() {
        super.onServiceConnected()
        try {
            Pilot.init(this)
            instance = this
            val filter = IntentFilter(Intent.ACTION_SCREEN_OFF)
            filter.addAction(Intent.ACTION_SCREEN_ON)
            filter.addAction(Intent.ACTION_USER_PRESENT)
            if (!watching) registerReceiver(screenWatch, filter)
            watching = true
            PilotOverlay.attach(this)
            PilotPill.catchUp()
            PilotSwitch.connected()
            Pilot.push("service", "on", true)
            // The phone may have ended the app when a routine was due.
            PilotRoutines.awake(this)
        } catch (e: Throwable) {
        }
    }

    override fun onAccessibilityEvent(event: AccessibilityEvent?) {
        try {
            if (event == null) return
            PilotLesson.note(event)
            // Our own pill animates all the time; that is not the screen changing.
            if (event.packageName?.toString() != packageName) changedAt = SystemClock.uptimeMillis()
            if (event.eventType == AccessibilityEvent.TYPE_WINDOWS_CHANGED ||
                event.eventType == AccessibilityEvent.TYPE_WINDOW_STATE_CHANGED) {
                val open = windows.any { it.type == AccessibilityWindowInfo.TYPE_INPUT_METHOD }
                if (open != keyboardOpen) {
                    keyboardOpen = open
                    PilotPill.place()
                }
            }
        } catch (e: Throwable) {
        }
    }

    override fun onInterrupt() {}

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        try {
            PilotOverlay.redraw()
        } catch (e: Throwable) {
        }
    }

    override fun onUnbind(intent: Intent?): Boolean {
        gone()
        return super.onUnbind(intent)
    }

    override fun onDestroy() {
        gone()
        super.onDestroy()
    }

    private fun gone() {
        if (instance !== this) return
        try {
            PilotEars.abandon()
            PilotOverlay.detach()
            PilotReader.forget()
            if (watching) unregisterReceiver(screenWatch)
            watching = false
        } catch (e: Throwable) {
        }
        instance = null
        PilotSwitch.gone()
        Pilot.push("service", "on", false)
    }
}
