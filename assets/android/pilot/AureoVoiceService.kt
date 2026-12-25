package PKG

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder

/** Keeps the app awake while it reads aloud and is not on the screen, with a notice that stops it. */
class AureoVoiceService : Service() {
    // Android ends the app when such a service is stopped before its start has arrived, so a stop
    // waits for every start that was asked for.
    companion object {
        private const val STOP = "stop"
        private const val NOTICE = 7
        private var asked = 0
        private var arrived = 0
        private var stop = true

        @Synchronized fun start(c: Context) {
            if (!stop) return
            val i = Intent(c, AureoVoiceService::class.java)
            try {
                if (Build.VERSION.SDK_INT >= 26) c.startForegroundService(i) else c.startService(i)
                stop = false
                asked++
            } catch (e: RuntimeException) {
                // Not allowed from here; it reads on for as long as Android lets it.
            }
        }

        @Synchronized fun end(c: Context) {
            if (stop) return
            stop = true
            if (arrived >= asked) c.stopService(Intent(c, AureoVoiceService::class.java))
        }

        @Synchronized private fun late(): Boolean {
            arrived++
            return stop && arrived >= asked
        }
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onTaskRemoved(rootIntent: Intent?) = AureoEnd.all(this)

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == STOP) {
            AureoVoice.quit()
            return START_NOT_STICKY
        }
        val fixed = PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
        val open = packageManager.getLaunchIntentForPackage(packageName)?.let { PendingIntent.getActivity(this, NOTICE, it, fixed) }
        val end = PendingIntent.getService(this, NOTICE, Intent(this, AureoVoiceService::class.java).setAction(STOP), fixed)
        val builder = if (Build.VERSION.SDK_INT >= 26) {
            getSystemService(NotificationManager::class.java)
                .createNotificationChannel(NotificationChannel("voice", "Reading aloud", NotificationManager.IMPORTANCE_LOW))
            Notification.Builder(this, "voice")
        } else {
            @Suppress("DEPRECATION")
            Notification.Builder(this)
        }
        @Suppress("DEPRECATION")
        val notice = builder.setSmallIcon(com.aureo.ai.R.drawable.ic_stat_aureo).setContentTitle("Reading aloud").setOngoing(true)
            .setContentIntent(open).addAction(0, "Stop", end).build()
        try {
            if (Build.VERSION.SDK_INT >= 29) startForeground(NOTICE, notice, ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK)
            else startForeground(NOTICE, notice)
        } catch (e: RuntimeException) {
        }
        if (late()) stopSelf()
        return START_NOT_STICKY
    }
}
