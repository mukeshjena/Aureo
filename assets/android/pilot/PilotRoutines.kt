package PKG

import android.app.AlarmManager
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.media.AudioManager
import android.net.Uri
import android.os.Build
import org.json.JSONArray
import org.json.JSONObject
import java.util.Calendar

/**
 * Saved requests that run by themselves. The phone has to be unlocked for that; one whose time
 * came earlier starts when it is, and a notification says so.
 */
object PilotRoutines {
    private const val CHANNEL = "aureo_routines"
    /** After this long, one that had to wait is no longer started by itself. */
    private const val LATE_MS = 60 * 60_000L
    /** Time to put the phone in order after it was unlocked. */
    private const val SETTLE_MS = 1_500L

    private fun prefs(c: Context) = c.getSharedPreferences("aureo_routines", Context.MODE_PRIVATE)

    private fun stored(c: Context): List<JSONObject> {
        val list = JSONArray(prefs(c).getString("list", "[]"))
        return (0 until list.length()).map { list.getJSONObject(it) }
    }

    fun uri(id: String): Uri = Uri.parse("aureo://routine/$id")

    private fun alarm(c: Context, id: String) = PendingIntent.getBroadcast(
        c, 0, Intent(c, PilotRoutine::class.java).setData(uri(id)),
        PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
    )

    fun set(c: Context, list: JSONArray) {
        val manager = c.getSystemService(AlarmManager::class.java)
        stored(c).forEach { manager.cancel(alarm(c, it.getString("id"))) }
        prefs(c).edit().putString("list", list.toString()).apply()
        armAll(c)
    }

    fun armAll(c: Context) = stored(c).forEach { arm(c, it) }

    private fun arm(c: Context, routine: JSONObject) {
        val at = routine.getInt("at")
        val next = Calendar.getInstance()
        next.set(Calendar.HOUR_OF_DAY, at / 60)
        next.set(Calendar.MINUTE, at % 60)
        next.set(Calendar.SECOND, 0)
        if (next.timeInMillis <= System.currentTimeMillis() + 1000) next.add(Calendar.DATE, 1)
        // One bit for each weekday, Monday first; Calendar counts from Sunday, which is 1.
        val days = routine.optInt("days", 127)
        var tries = 0
        while (days shr ((next.get(Calendar.DAY_OF_WEEK) + 5) % 7) and 1 == 0) {
            if (++tries > 7) return
            next.add(Calendar.DATE, 1)
        }
        val manager = c.getSystemService(AlarmManager::class.java)
        val ring = alarm(c, routine.getString("id"))
        // An inexact alarm may come up to an hour late.
        if (Build.VERSION.SDK_INT < 31 || manager.canScheduleExactAlarms()) {
            manager.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, next.timeInMillis, ring)
        } else {
            manager.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, next.timeInMillis, ring)
        }
    }

    /** Nobody is on the phone, and it can be used. */
    private fun ready(c: Context): Boolean {
        val audio = c.getSystemService(AudioManager::class.java)
        val talking = audio.mode == AudioManager.MODE_IN_CALL || audio.mode == AudioManager.MODE_IN_COMMUNICATION
        return (PilotService.instance != null || PilotSwitch.may()) && !Pilot.locked() && !talking
    }

    /** Its time has come. */
    fun due(c: Context, id: String) {
        Pilot.init(c)
        val routine = stored(c).firstOrNull { it.getString("id") == id } ?: return
        arm(c, routine)
        begin(c, routine)
    }

    /** Runs it now, or as soon as the phone can be used. */
    fun begin(c: Context, routine: JSONObject) {
        val id = routine.getString("id")
        if (ready(c)) {
            Pilot.routine(c, id, false)
            return
        }
        val late = late(c)
        late.put(id, System.currentTimeMillis())
        keep(c, late)
        notice(c, routine)
    }

    /** The phone was unlocked: what had to wait starts now. */
    fun awake(c: Context) {
        if (late(c).length() == 0) return
        Pilot.main.postDelayed({
            try {
                if (ready(c)) startLate(c)
            } catch (e: Throwable) {
            }
        }, SETTLE_MS)
    }

    private fun startLate(c: Context) {
        val late = late(c)
        keep(c, JSONObject())
        val notices = c.getSystemService(NotificationManager::class.java)
        late.keys().asSequence().toList().sortedBy { late.getLong(it) }.forEach { id ->
            // An older one keeps its notification, and starts with a tap on it.
            if (System.currentTimeMillis() - late.getLong(id) <= LATE_MS) {
                notices.cancel(id.hashCode())
                Pilot.routine(c, id, false)
            }
        }
    }

    /** A tap on the notification. */
    fun tapped(c: Context, id: String) {
        val late = late(c)
        late.remove(id)
        keep(c, late)
        Pilot.routine(c, id, true)
    }

    private fun late(c: Context) = JSONObject(prefs(c).getString("late", "{}") ?: "{}")

    private fun keep(c: Context, late: JSONObject) = prefs(c).edit().putString("late", late.toString()).apply()

    @Suppress("DEPRECATION")
    private fun notice(c: Context, routine: JSONObject) {
        val id = routine.getString("id")
        val notices = c.getSystemService(NotificationManager::class.java)
        val builder = if (Build.VERSION.SDK_INT >= 26) {
            notices.createNotificationChannel(
                NotificationChannel(CHANNEL, "Routines", NotificationManager.IMPORTANCE_HIGH)
            )
            Notification.Builder(c, CHANNEL)
        } else {
            Notification.Builder(c)
        }
        val open = Intent(c, PilotAssist::class.java).setData(uri(id)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        builder.setSmallIcon(com.aureo.ai.R.drawable.ic_stat_pilot)
            .setContentTitle(routine.getString("name"))
            // Only a service that is always on sees the phone being unlocked.
            .setContentText(if (Pilot.locked() && PilotService.instance != null) "Starts when you unlock the phone" else "Tap to run")
            .setAutoCancel(true)
            .setContentIntent(PendingIntent.getActivity(c, id.hashCode(), open, PendingIntent.FLAG_IMMUTABLE))
        notices.notify(id.hashCode(), builder.build())
    }
}

/** Rings when a routine is due, and sets them all again after a restart or an update. */
class PilotRoutine : BroadcastReceiver() {
    override fun onReceive(c: Context, intent: Intent) {
        try {
            val id = intent.data?.lastPathSegment
            if (id == null) {
                PilotRoutines.armAll(c)
                PilotWatch.begin(c)
            } else PilotRoutines.due(c, id)
        } catch (e: Throwable) {
        }
    }
}
