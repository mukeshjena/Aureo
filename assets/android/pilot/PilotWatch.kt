package PKG

import android.Manifest
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ServiceInfo
import android.location.Location
import android.location.LocationManager
import android.media.AudioDeviceCallback
import android.media.AudioDeviceInfo
import android.media.AudioManager
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.net.NetworkRequest
import android.net.wifi.WifiInfo
import android.net.wifi.WifiManager
import android.os.BatteryManager
import android.os.Build
import android.os.IBinder
import android.os.SystemClock
import org.json.JSONArray
import org.json.JSONObject

/**
 * Waits for what routines hang on besides the time: power, battery, headphones, a Wi-Fi network or a
 * place. It also keeps the ear for "Hey Flora" open. It runs only while one of these is wanted, and a
 * quiet notification says so, as Android asks for.
 */
class PilotWatch : Service() {
    companion object {
        private const val CHANNEL = "aureo_watch"
        private const val NUMBER = 77
        /** The same thing does not start a routine twice within this time. */
        private const val AGAIN_MS = 60_000L
        private const val NEAR = 150f

        @Volatile private var running = false

        private fun prefs(c: Context) = c.getSharedPreferences("aureo_watch", Context.MODE_PRIVATE)

        fun cues(c: Context): List<JSONObject> {
            val list = JSONArray(prefs(c).getString("cues", "[]"))
            return (0 until list.length()).map { list.getJSONObject(it) }
        }

        fun wake(c: Context) = prefs(c).getBoolean("wake", false)

        fun set(c: Context, list: JSONArray, wake: Boolean) {
            val old = cues(c)
            prefs(c).edit().putString("cues", list.toString()).putBoolean("wake", wake).apply()
            old.forEach { place(c, it, false) }
            begin(c)
        }

        /** "Hey Flora" was turned off on the notification; the app takes it into its settings when it asks. */
        fun deafen(c: Context) {
            Pilot.prefs().edit().putBoolean("deaf", true).commit()
            prefs(c).edit().putBoolean("wake", false).commit()
            begin(c)
        }

        /** Starts or ends the watching, by what is wanted now. */
        fun begin(c: Context) {
            val all = cues(c)
            all.forEach { place(c, it, true) }
            val needed = wake(c) || all.any { !it.getString("cue").startsWith("place") }
            val self = Intent(c, PilotWatch::class.java)
            try {
                if (!needed) {
                    c.stopService(self)
                } else if (Build.VERSION.SDK_INT >= 26) {
                    c.startForegroundService(self)
                } else {
                    c.startService(self)
                }
            } catch (e: Exception) {
                // Android allows it only at some moments; the next start of the app tries again.
            }
        }

        fun may(c: Context) = Pilot.allowed(Manifest.permission.ACCESS_FINE_LOCATION)
        fun mayAlways(c: Context) = may(c) &&
            (Build.VERSION.SDK_INT < 29 || Pilot.allowed("android.permission.ACCESS_BACKGROUND_LOCATION"))

        /** A place is watched by Android itself: it rings when the edge of it is crossed. */
        @Suppress("MissingPermission", "DEPRECATION")
        private fun place(c: Context, routine: JSONObject, on: Boolean) {
            val cue = routine.getString("cue")
            if (!cue.startsWith("place")) return
            val manager = c.getSystemService(LocationManager::class.java)
            val ring = PendingIntent.getBroadcast(
                c, 0, Intent(c, PilotPlace::class.java).setData(PilotRoutines.uri(routine.getString("id"))),
                PendingIntent.FLAG_UPDATE_CURRENT or (if (Build.VERSION.SDK_INT >= 31) PendingIntent.FLAG_MUTABLE else 0),
            )
            try {
                manager.removeProximityAlert(ring)
                if (!on || !mayAlways(c)) return
                val (lat, lng) = cue.substringAfter(':').split(',').map { it.toDouble() }
                missed(c, manager, routine, lat, lng)
                manager.addProximityAlert(lat, lng, NEAR, -1, ring)
            } catch (e: Exception) {
            }
        }

        private fun mark(routine: JSONObject) = "in " + routine.getString("id") + " " + routine.getString("cue")

        /**
         * Android calls it an arrival when the watching begins at the place, so what was known before is
         * kept. A place is always chosen while the person is there.
         */
        fun crossed(c: Context, routine: JSONObject, into: Boolean): Boolean {
            val was = prefs(c).getBoolean(mark(routine), true)
            prefs(c).edit().putBoolean(mark(routine), into).apply()
            return was != into
        }

        /** Left while nobody watched, such as during a restart of the phone: the next arrival counts. */
        @Suppress("MissingPermission")
        private fun missed(c: Context, manager: LocationManager, routine: JSONObject, lat: Double, lng: Double) {
            val seen = manager.getProviders(true).mapNotNull { manager.getLastKnownLocation(it) }.maxByOrNull { it.time } ?: return
            if (System.currentTimeMillis() - seen.time > 15 * 60_000L) return
            val far = FloatArray(1)
            Location.distanceBetween(lat, lng, seen.latitude, seen.longitude, far)
            if (far[0] > 2 * NEAR + seen.accuracy) prefs(c).edit().putBoolean(mark(routine), false).apply()
        }

        /** Where the phone is and which network it is in, for choosing "here". */
        @Suppress("MissingPermission", "DEPRECATION")
        fun here(c: Context): JSONObject {
            if (!may(c)) throw PilotFail("the location is not allowed")
            val out = JSONObject()
            wifi(c)?.let { out.put("wifi", it) }
            val manager = c.getSystemService(LocationManager::class.java)
            var best: Location? = manager.getProviders(true).mapNotNull { manager.getLastKnownLocation(it) }
                .filter { System.currentTimeMillis() - it.time < 5 * 60_000L }.minByOrNull { it.accuracy }
            if (Build.VERSION.SDK_INT >= 30 && (best == null || best.accuracy > 100)) {
                val done = java.util.concurrent.CountDownLatch(1)
                val from = if (Build.VERSION.SDK_INT >= 31 && manager.hasProvider(LocationManager.FUSED_PROVIDER))
                    LocationManager.FUSED_PROVIDER else LocationManager.GPS_PROVIDER
                manager.getCurrentLocation(from, null, { it.run() }) { got ->
                    if (got != null) best = got
                    done.countDown()
                }
                done.await(20, java.util.concurrent.TimeUnit.SECONDS)
            }
            best?.let { out.put("lat", it.latitude).put("lng", it.longitude) }
            return out
        }

        @Suppress("DEPRECATION")
        private fun wifi(c: Context): String? {
            val info = c.applicationContext.getSystemService(WifiManager::class.java)?.connectionInfo
            return name(info)
        }

        private fun name(info: WifiInfo?): String? =
            info?.ssid?.trim('"')?.takeIf { it.isNotBlank() && it != "<unknown ssid>" }
    }

    private val fired = HashMap<String, Long>()
    private var low = false
    private var charging: Boolean? = null
    private var network: String? = null
    private var bound = false

    private fun fire(match: (String) -> Boolean) {
        cues(this).filter { match(it.getString("cue")) }.forEach {
            val id = it.getString("id")
            val now = SystemClock.elapsedRealtime()
            if (now - (fired[id] ?: -AGAIN_MS) < AGAIN_MS) return@forEach
            fired[id] = now
            PilotRoutines.begin(this, it)
        }
    }

    private val power = object : BroadcastReceiver() {
        override fun onReceive(c: Context, i: Intent) {
            try {
                val on = i.getIntExtra(BatteryManager.EXTRA_PLUGGED, 0) != 0
                val percent = i.getIntExtra(BatteryManager.EXTRA_LEVEL, 100) * 100 / i.getIntExtra(BatteryManager.EXTRA_SCALE, 100).coerceAtLeast(1)
                val before = charging
                charging = on
                // The first look only tells how things stand.
                if (before != null && before != on) fire { it == if (on) "charging" else "unplugged" }
                val under = percent <= 20 && !on
                if (before != null && under && !low) fire { it == "battery" }
                low = under
            } catch (e: Throwable) {
            }
        }
    }

    private val sound = object : AudioDeviceCallback() {
        private var first = true
        private val ears = setOf(
            AudioDeviceInfo.TYPE_WIRED_HEADPHONES, AudioDeviceInfo.TYPE_WIRED_HEADSET,
            AudioDeviceInfo.TYPE_BLUETOOTH_A2DP, AudioDeviceInfo.TYPE_USB_HEADSET, 26 /* BLE headset */,
        )

        override fun onAudioDevicesAdded(added: Array<out AudioDeviceInfo>) {
            // Android begins with all that are there already.
            if (first) {
                first = false
                return
            }
            if (added.any { it.isSink && it.type in ears }) fire { it == "headphones" }
        }
    }

    private val wifi: ConnectivityManager.NetworkCallback =
        if (Build.VERSION.SDK_INT >= 31) object : ConnectivityManager.NetworkCallback(FLAG_INCLUDE_LOCATION_INFO) {
            override fun onCapabilitiesChanged(n: Network, c: NetworkCapabilities) = joined(name(c.transportInfo as? WifiInfo))
            override fun onLost(n: Network) = left()
        } else object : ConnectivityManager.NetworkCallback() {
            override fun onAvailable(n: Network) = joined(wifi(this@PilotWatch))
            override fun onLost(n: Network) = left()
        }
    private var seenWifi = false

    private fun joined(name: String?) {
        if (name == null || name == network) return
        network = name
        val first = !seenWifi
        seenWifi = true
        // In it already when the watching began: nobody came home just now.
        if (!first || SystemClock.elapsedRealtime() - began > 5_000L) fire { it == "wifi+:$name" }
    }

    private fun left() {
        val name = network ?: return
        network = null
        fire { it == "wifi-:$name" }
    }

    private var began = 0L

    override fun onCreate() {
        super.onCreate()
        Pilot.init(this)
        began = SystemClock.elapsedRealtime()
    }

    override fun onStartCommand(intent: Intent?, flags: Int, id: Int): Int {
        try {
            val hears = wake(this) && Pilot.mayListen()
            show(hears)
            if (!bound) {
                registerReceiver(power, IntentFilter(Intent.ACTION_BATTERY_CHANGED))
                getSystemService(AudioManager::class.java).registerAudioDeviceCallback(sound, Pilot.main)
                val ask = NetworkRequest.Builder().addTransportType(NetworkCapabilities.TRANSPORT_WIFI).build()
                getSystemService(ConnectivityManager::class.java).registerNetworkCallback(ask, wifi)
                bound = true
            }
            PilotCall.set(this, hears)
            running = true
        } catch (e: Throwable) {
            stopSelf()
        }
        return START_STICKY
    }

    private fun show(hears: Boolean) {
        val text = if (hears) "Listening for \u201cHey Flora\u201d" else "Waiting for the moment of your routines"
        val open = packageManager.getLaunchIntentForPackage(packageName)?.putExtra("go", "pilot")
        val n = PilotNotice.builder(this, CHANNEL, "Routines and Hey Flora", NotificationManager.IMPORTANCE_MIN)
            .setSmallIcon(com.aureo.ai.R.drawable.ic_stat_pilot).setContentTitle("Flora").setContentText(text).setOngoing(true)
            .setContentIntent(PendingIntent.getActivity(this, NUMBER, open, PendingIntent.FLAG_IMMUTABLE)).apply { if (hears) addAction(PilotNotice.deaf(this@PilotWatch)) }.build()
        if (Build.VERSION.SDK_INT >= 34) {
            var kind = ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE
            if (hears) kind = kind or ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE
            try {
                startForeground(NUMBER, n, kind)
            } catch (e: SecurityException) {
                // From behind, right after a restart, Android gives no microphone. The routines go on.
                startForeground(NUMBER, n, ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE)
            }
        } else if (Build.VERSION.SDK_INT >= 30 && hears) {
            startForeground(NUMBER, n, ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE)
        } else {
            startForeground(NUMBER, n)
        }
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onDestroy() {
        running = false
        PilotCall.set(this, false)
        if (bound) try {
            unregisterReceiver(power)
            getSystemService(AudioManager::class.java).unregisterAudioDeviceCallback(sound)
            getSystemService(ConnectivityManager::class.java).unregisterNetworkCallback(wifi)
        } catch (e: Throwable) {
        }
        super.onDestroy()
    }
}

/** Rings when the phone comes to a place or leaves it. */
class PilotPlace : BroadcastReceiver() {
    override fun onReceive(c: Context, intent: Intent) {
        try {
            Pilot.init(c)
            val id = intent.data?.lastPathSegment ?: return
            val into = intent.getBooleanExtra(LocationManager.KEY_PROXIMITY_ENTERING, false)
            val routine = PilotWatch.cues(c).firstOrNull { it.getString("id") == id } ?: return
            val cue = routine.getString("cue")
            if (PilotWatch.crossed(c, routine, into) && cue.startsWith(if (into) "place+" else "place-")) PilotRoutines.begin(c, routine)
        } catch (e: Throwable) {
        }
    }
}
