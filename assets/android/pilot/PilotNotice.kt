package PKG

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.RemoteInput
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.os.Build
import org.json.JSONArray
import org.json.JSONObject

/** What can be done with work right on its notification: ending it, and answering. */
object PilotNotice {
    private const val WORDS = "words"

    /** A notice, with a channel where Android knows them (from 8 on). */
    @Suppress("DEPRECATION")
    fun builder(c: Context, channel: String, name: String, importance: Int): Notification.Builder {
        if (Build.VERSION.SDK_INT < 26) return Notification.Builder(c)
        c.getSystemService(NotificationManager::class.java).createNotificationChannel(NotificationChannel(channel, name, importance))
        return Notification.Builder(c, channel)
    }

    private fun intent(c: Context, what: String, go: String) =
        Intent(c, PilotNoticeTap::class.java).setAction("$what:$go").putExtra("what", what).putExtra("go", go)

    @Suppress("DEPRECATION")
    fun stop(c: Context, go: String): Notification.Action = Notification.Action.Builder(
        0, "Stop", PendingIntent.getBroadcast(c, 0, intent(c, "halt", go), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
    ).build()

    /** Ends listening for "Hey Flora" without opening the app. */
    @Suppress("DEPRECATION")
    fun deaf(c: Context): Notification.Action = Notification.Action.Builder(
        0, "Turn off", PendingIntent.getBroadcast(c, 0, intent(c, "deaf", ""), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
    ).build()

    /** She was called, but cannot come. */
    fun needs(c: Context) {
        val open = c.packageManager.getLaunchIntentForPackage(c.packageName)?.putExtra("go", "pilot") ?: return
        val tap = PendingIntent.getActivity(c, 78, open, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        val n = builder(c, "aureo_called", "Flora was called", NotificationManager.IMPORTANCE_HIGH)
            .setSmallIcon(com.aureo.ai.R.drawable.ic_stat_pilot).setContentTitle("Flora heard you")
            .setContentText("She needs the accessibility service to help. Tap to turn it on.")
            .setContentIntent(tap).setAutoCancel(true).build()
        c.getSystemService(NotificationManager::class.java).notify("called", 1, n)
    }

    /** Nothing for pages that are no conversation. */
    @Suppress("DEPRECATION")
    fun reply(c: Context, go: String): Notification.Action? {
        if (!go.startsWith("chat:") && !go.startsWith("code:")) return null
        // Android writes the answer into the intent, so that one may be changed.
        val flags = (if (Build.VERSION.SDK_INT >= 31) PendingIntent.FLAG_MUTABLE else 0) or PendingIntent.FLAG_UPDATE_CURRENT
        val tap = PendingIntent.getBroadcast(c, 0, intent(c, "reply", go), flags)
        return Notification.Action.Builder(0, "Reply", tap)
            .addRemoteInput(RemoteInput.Builder(WORDS).setLabel("Message").build()).build()
    }

    fun tapped(c: Context, i: Intent) {
        Pilot.init(c)
        val go = i.getStringExtra("go") ?: return
        when (i.getStringExtra("what")) {
            "halt" -> Pilot.push("halt", "go", go)
            "deaf" -> PilotWatch.deafen(c)
            "reply" -> {
                val words = RemoteInput.getResultsFromIntent(i)?.getCharSequence(WORDS)?.toString()?.trim().orEmpty()
                if (words.isEmpty()) return
                // Kept until the app has taken it: the process may have been started just for this.
                val all = JSONArray(Pilot.prefs().getString("replies", "[]")).put(JSONObject().put("go", go).put("text", words))
                Pilot.prefs().edit().putString("replies", all.toString()).commit()
                Pilot.push("reply")
                // The same notice again without the field ends the little wheel in it.
                c.getSystemService(NotificationManager::class.java).cancel(go, 1)
                if (!Pilot.hears()) Pilot.openApp(go)
            }
        }
    }

    /** The answers that came in, once. */
    fun replies(): JSONObject {
        val all = JSONArray(Pilot.prefs().getString("replies", "[]"))
        if (all.length() > 0) Pilot.prefs().edit().remove("replies").commit()
        return JSONObject().put("list", all)
    }
}

class PilotNoticeTap : BroadcastReceiver() {
    override fun onReceive(c: Context, i: Intent) {
        try {
            PilotNotice.tapped(c, i)
        } catch (e: Throwable) {
        }
    }
}
