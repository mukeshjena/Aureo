package PKG

import android.app.AlarmManager
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import java.util.Calendar

/** One reminder at a time that something waits in the app, such as questions to repeat. */
class PilotReminder : BroadcastReceiver() {
    companion object {
        private const val NUMBER = 78
        /** The hours in which a reminder is welcome. */
        private const val FROM = 9
        private const val TO = 20

        private fun prefs(c: Context) = c.getSharedPreferences("aureo_reminder", Context.MODE_PRIVATE)

        private fun ring(c: Context) = PendingIntent.getBroadcast(
            c, NUMBER, Intent(c, PilotReminder::class.java), PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )

        /** `at` in seconds since 1970; 0 takes the reminder back. */
        fun set(c: Context, at: Long, text: String, go: String) {
            prefs(c).edit().putLong("at", at).putString("text", text).putString("go", go).apply()
            c.getSystemService(NotificationManager::class.java).cancel(NUMBER)
            arm(c)
        }

        fun arm(c: Context) {
            val at = prefs(c).getLong("at", 0L)
            val manager = c.getSystemService(AlarmManager::class.java)
            manager.cancel(ring(c))
            if (at <= 0L) return
            val time = Calendar.getInstance()
            time.timeInMillis = maxOf(at * 1000, System.currentTimeMillis() + 60_000L)
            val hour = time.get(Calendar.HOUR_OF_DAY)
            if (hour >= TO) time.add(Calendar.DATE, 1)
            if (hour >= TO || hour < FROM) {
                time.set(Calendar.HOUR_OF_DAY, FROM)
                time.set(Calendar.MINUTE, 0)
            }
            // A quarter of an hour more or less does not matter, so the phone may choose the moment.
            manager.setWindow(AlarmManager.RTC, time.timeInMillis, 15 * 60_000L, ring(c))
        }
    }

    override fun onReceive(c: Context, intent: Intent) {
        try {
            // After a restart of the phone or an update it only sets the alarm again.
            if (intent.action != null) return arm(c)
            val p = prefs(c)
            val go = p.getString("go", "") ?: ""
            p.edit().putLong("at", 0L).apply()
            if (Pilot.atHome()) return
            val open = c.packageManager.getLaunchIntentForPackage(c.packageName)?.putExtra("go", go) ?: return
            val n = PilotNotice.builder(c, "aureo_reminders", "Reminders", NotificationManager.IMPORTANCE_DEFAULT)
                .setSmallIcon(com.aureo.ai.R.drawable.ic_stat_pilot).setContentTitle("Aureo").setContentText(p.getString("text", ""))
                .setAutoCancel(true).setContentIntent(PendingIntent.getActivity(c, NUMBER, open, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT))
            c.getSystemService(NotificationManager::class.java).notify(NUMBER, n.build())
        } catch (e: Throwable) {
        }
    }
}
