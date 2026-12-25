package PKG

import android.Manifest
import android.content.ComponentName
import android.content.Context
import android.os.SystemClock
import android.provider.Settings

/**
 * Turns the accessibility service on when a task needs another app, and off when it is over.
 * Payment apps refuse to open while such a service is on, and it has nothing to do in between.
 *
 * Only an app with WRITE_SECURE_SETTINGS may do this, which the owner of the phone gives once from
 * a computer. Without it the service stays as the person set it in Android's settings.
 */
object PilotSwitch {
    /** After the last word, so that a next request at once finds it still on. */
    private const val LINGER_MS = 1_500L
    /** No sign of a task for this long means that it was forgotten. */
    private const val FORGOTTEN_MS = 190_000L
    /** How long it is looked again whether the voice or the microphone is done. */
    private const val AGAIN_MS = 1_000L

    /** What was asked for; a service that is on without that was left over from before. */
    @Volatile private var wanted = false
    /** It was told to go, and is not gone yet. */
    @Volatile var leaving = false
        private set

    private val off = Runnable { turnOff() }

    fun may() = Pilot.allowed(Manifest.permission.WRITE_SECURE_SETTINGS)

    /** The floating button is drawn by the service, so with it the service stays on. */
    fun auto() = may() && !Pilot.prefs().getBoolean("bubble", false)

    private fun mine() = ComponentName(Pilot.app, PilotService::class.java)

    private fun listed(): List<String> =
        Settings.Secure.getString(Pilot.app.contentResolver, Settings.Secure.ENABLED_ACCESSIBILITY_SERVICES)
            .orEmpty().split(':').filter { it.isNotBlank() && it != "null" }

    /** Switched on in Android's settings, by whomever. */
    fun listedOn() = listed().any { ComponentName.unflattenFromString(it) == mine() }

    /** Asks Android for the service; it connects a moment later. Others that are on stay on. */
    @Synchronized
    fun turnOn() {
        if (!may()) return
        working()
        if (listedOn()) return
        try {
            val cr = Pilot.app.contentResolver
            val all = (listed() + mine().flattenToString()).joinToString(":")
            Settings.Secure.putString(cr, Settings.Secure.ENABLED_ACCESSIBILITY_SERVICES, all)
            Settings.Secure.putInt(cr, Settings.Secure.ACCESSIBILITY_ENABLED, 1)
        } catch (e: SecurityException) {
        }
    }

    /** A task goes on. */
    fun working() {
        wanted = true
        after(FORGOTTEN_MS)
    }

    /** Nothing is left to do, once `ms` for reading what came of it are over. */
    fun over(ms: Long = 0L) {
        wanted = false
        after(ms + LINGER_MS)
    }

    private fun after(ms: Long) {
        Pilot.main.removeCallbacks(off)
        Pilot.main.postDelayed(off, ms)
    }

    /** It connected: after a restart of the app or the phone nobody may have asked for it. */
    fun connected() {
        if (!wanted) over()
    }

    fun gone() {
        leaving = false
    }

    private fun turnOff() {
        val service = PilotService.instance ?: return
        if (!auto()) return
        if (PilotVoice.busy() || PilotEars.busy() || PilotPill.asks()) return after(AGAIN_MS)
        wanted = false
        leaving = true
        try {
            service.disableSelf()
        } catch (e: Exception) {
            leaving = false
        }
    }

    /**
     * What opens other screens. From behind another app only the service may do that; while our
     * own screen is in front, the app does it itself.
     */
    fun door(): Context {
        PilotService.instance?.let { if (!leaving) return it }
        if (auto() && !Pilot.atHome()) {
            try {
                return Pilot.needService()
            } catch (e: PilotFail) {
            }
        }
        return Pilot.app
    }

    /** Waits for the service; null when it did not come. */
    fun wait(ms: Long): PilotService? {
        val end = SystemClock.uptimeMillis() + ms
        while (SystemClock.uptimeMillis() < end) {
            if (!leaving) {
                PilotService.instance?.let { return it }
                // It may have been on its way out when it was asked for.
                if (may() && !listedOn()) turnOn()
            }
            Thread.sleep(50)
        }
        return null
    }
}
