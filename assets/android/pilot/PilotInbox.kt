package PKG

import android.app.Notification
import android.app.RemoteInput
import android.content.ComponentName
import android.content.Intent
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import android.service.notification.NotificationListenerService
import android.service.notification.StatusBarNotification
import org.json.JSONArray
import org.json.JSONObject

/**
 * Reads the notifications that are there when the person asks what they missed, and answers one when
 * they say so. It listens to nothing by itself and keeps nothing: each time Android is asked anew.
 */
class PilotInbox : NotificationListenerService() {
    companion object {
        @Volatile private var here: PilotInbox? = null
        private const val MOST = 40
        private const val LETTERS = 700

        fun may(): Boolean {
            val all = Settings.Secure.getString(Pilot.app.contentResolver, "enabled_notification_listeners").orEmpty()
            val own = ComponentName(Pilot.app, PilotInbox::class.java)
            return all.split(':').any { ComponentName.unflattenFromString(it) == own }
        }

        private fun need(): PilotInbox {
            if (!may()) throw PilotFail("reading notifications is not allowed; the person can allow it under Permissions in Aureo")
            here?.let { return it }
            if (Build.VERSION.SDK_INT >= 24) requestRebind(ComponentName(Pilot.app, PilotInbox::class.java))
            repeat(20) {
                Thread.sleep(100)
                here?.let { return it }
            }
            throw PilotFail("Android did not hand over the notifications; try again")
        }

        private fun answers(n: Notification) =
            n.actions?.firstOrNull { a -> a.remoteInputs?.any { it.allowFreeFormInput } == true }

        private fun words(n: Notification): String {
            val x = n.extras
            // A conversation holds its last messages one by one.
            @Suppress("DEPRECATION")
            val said = x.getParcelableArray(Notification.EXTRA_MESSAGES)?.filterIsInstance<Bundle>()?.takeLast(6)?.map {
                val who = it.getCharSequence("sender")?.toString().orEmpty()
                (if (who.isEmpty()) "" else "$who: ") + it.getCharSequence("text")?.toString().orEmpty()
            }.orEmpty()
            val lines = x.getCharSequenceArray(Notification.EXTRA_TEXT_LINES)?.map { it.toString() }.orEmpty()
            val big = x.getCharSequence(Notification.EXTRA_BIG_TEXT) ?: x.getCharSequence(Notification.EXTRA_TEXT) ?: ""
            return (said.ifEmpty { lines }.ifEmpty { listOf(big.toString()) }).joinToString("\n").take(LETTERS)
        }

        fun list(): JSONObject {
            val pm = Pilot.app.packageManager
            val out = JSONArray()
            need().activeNotifications.orEmpty().sortedByDescending { it.postTime }.forEach { s ->
                val n = s.notification
                val summary = n.flags and Notification.FLAG_GROUP_SUMMARY != 0
                if (s.isOngoing || summary || s.packageName == Pilot.app.packageName || out.length() >= MOST) return@forEach
                val title = n.extras.getCharSequence(Notification.EXTRA_TITLE)?.toString().orEmpty().take(120)
                val text = words(n)
                if (title.isBlank() && text.isBlank()) return@forEach
                val app = try {
                    pm.getApplicationLabel(pm.getApplicationInfo(s.packageName, 0)).toString()
                } catch (e: Exception) {
                    s.packageName
                }
                out.put(JSONObject().put("key", s.key).put("app", app).put("package", s.packageName).put("title", title)
                    .put("text", text).put("at", s.postTime / 1000).put("answers", answers(n) != null))
            }
            return JSONObject().put("list", out)
        }

        private fun find(key: String): StatusBarNotification =
            need().activeNotifications.orEmpty().firstOrNull { it.key == key }
                ?: throw PilotFail("this notification is gone")

        /** Sends an answer the way the notification itself offers it. */
        fun answer(key: String, text: String) {
            val action = answers(find(key).notification) ?: throw PilotFail("this notification takes no answer")
            val all = action.remoteInputs
            val put = Bundle()
            all.filter { it.allowFreeFormInput }.forEach { put.putCharSequence(it.resultKey, text) }
            val intent = Intent()
            RemoteInput.addResultsToIntent(all, intent, put)
            action.actionIntent.send(Pilot.app, 0, intent)
        }

        fun clear(key: String) = need().cancelNotification(find(key).key)
    }

    override fun onListenerConnected() {
        Pilot.init(this)
        here = this
    }

    override fun onListenerDisconnected() {
        here = null
    }
}
