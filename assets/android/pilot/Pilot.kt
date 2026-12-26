package PKG

import android.Manifest
import android.app.Activity
import android.app.Application
import android.app.KeyguardManager
import android.app.NotificationManager
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.PowerManager
import android.os.SystemClock
import org.json.JSONObject
import java.util.concurrent.CountDownLatch
import java.util.concurrent.LinkedBlockingDeque
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger
import java.util.concurrent.atomic.AtomicReference

/** A reason in plain words; it reaches the caller as `-reason`. */
class PilotFail(message: String) : RuntimeException(message)

/**
 * The one door between the brain (Rust) and the hands (Kotlin). It lives as long as the process,
 * so it keeps working while the activity is stopped or gone. Nothing said or shown is ever logged.
 */
object Pilot {
    /** Events older than this are of no use to a brain that arrives late. */
    private const val KEEP_MS = 60_000L
    /** The brain asks all the time; this long without a question means there is none. */
    private const val BRAIN_MS = 3_000L

    private class Event(val at: Long, val kind: String, val json: String)

    val main = Handler(Looper.getMainLooper())

    @Volatile
    private var context: Context? = null
    val app: Context get() = context ?: throw PilotFail("Aureo is not ready yet")

    private val events = LinkedBlockingDeque<Event>()
    private val listening = AtomicInteger()
    @Volatile private var lastNext = 0L
    @Volatile private var wokeHere = false

    /** The Pilot page of the app is open. It shows everything itself. */
    @Volatile private var pageOpen = false
    /** The app's own screen is in front; it is when the page first asks for something. */
    @Volatile private var inFront = true

    fun watched() = pageOpen && inFront
    /** The app itself is on the screen, on whatever page. */
    fun atHome() = inFront

    /** The app's own screen, as long as it is there. */
    private var screen = java.lang.ref.WeakReference<Activity>(null)
    fun front(): Activity = screen.get() ?: throw PilotFail("Aureo is not on the screen")

    fun init(c: Context) {
        if (c is WryActivity) screen = java.lang.ref.WeakReference(c)
        if (context != null) return
        context = c.applicationContext
        (c.applicationContext as? Application)?.registerActivityLifecycleCallbacks(FrontWatch)
    }

    private object FrontWatch : Application.ActivityLifecycleCallbacks {
        private fun turn(a: Activity, front: Boolean) {
            if (a !is WryActivity) return
            inFront = front
            if (front) screen = java.lang.ref.WeakReference(a)
            PilotPill.veil()
        }

        override fun onActivityResumed(a: Activity) = turn(a, true)
        override fun onActivityPaused(a: Activity) = turn(a, false)
        override fun onActivityCreated(a: Activity, state: Bundle?) {}
        override fun onActivityStarted(a: Activity) {}
        override fun onActivityStopped(a: Activity) {}
        override fun onActivitySaveInstanceState(a: Activity, state: Bundle) {}
        override fun onActivityDestroyed(a: Activity) {
            if (a is WryActivity) pageOpen = false
        }
    }

    fun prefs() = app.getSharedPreferences("aureo_pilot", Context.MODE_PRIVATE)

    fun call(c: Context, op: String, data: String): String {
        return try {
            init(c)
            val d = if (data.isBlank()) JSONObject() else JSONObject(data)
            "+" + run(op, d).toString()
        } catch (e: PilotFail) {
            "-" + e.message
        } catch (e: org.json.JSONException) {
            "-the request is not understood"
        } catch (e: SecurityException) {
            "-Android does not allow that"
        } catch (e: Throwable) {
            "-something went wrong on the phone (" + e.javaClass.simpleName + ")"
        }
    }

    private fun run(op: String, d: JSONObject): JSONObject {
        val none = JSONObject()
        return when (op) {
            "state" -> state()
            "may_files" -> JSONObject().put("on", android.os.Build.VERSION.SDK_INT < 30 || android.os.Environment.isExternalStorageManager())
            "look" -> AureoEye.look(d)
            "grant" -> { PilotGrant.open(d.getString("what")); none }
            "revoke" -> { PilotGrant.revoke(d.getString("what")); none }
            "bubble" -> {
                val on = d.getBoolean("on")
                prefs().edit().putBoolean("bubble", on).apply()
                if (on) PilotSwitch.turnOn() else PilotSwitch.over()
                onMain { PilotOverlay.syncBubble() }
                none
            }
            "next" -> next(d.optLong("ms", 0))
            "page" -> { pageOpen = d.getBoolean("open"); onMain { PilotPill.veil() }; none }
            // `soft`: in a conversation, where a silence needs no word about it.
            "listen" -> { PilotSwitch.working(); PilotEars.listen(d.optBoolean("soft"), d.optBoolean("beside")); none }
            "routines" -> { PilotRoutines.set(app, d.getJSONArray("list")); none }
            "watch" -> { PilotWatch.set(app, d.getJSONArray("cues"), d.optBoolean("wake")); none }
            "here" -> PilotWatch.here(app)
            "lesson" -> if (d.getBoolean("on")) { PilotLesson.begin(); none } else PilotLesson.end()
            "remind" -> { PilotReminder.set(app, d.optLong("at"), d.getString("text"), d.getString("go")); none }
            "tiles" -> { ReachRoutines.set(app, d.getJSONArray("list")); none }
            "add_tile" -> { addTile(); none }
            "replies" -> PilotNotice.replies()
            "try_install" -> PilotTrial.install(d.getString("path"))
            "try_state" -> PilotTrial.state(d.getString("package"))
            "try_open" -> PilotTrial.open(d.getString("package"))
            "pdf_words" -> PilotPaper.words(d.getString("path"))
            "print" -> { PilotPaper.print(front(), d.getString("name"), d.getString("html")); none }
            "hush" -> {
                // Without `only` both fall silent.
                val only = d.optString("only")
                if (only != "voice") PilotEars.stop()
                if (only != "ears") PilotVoice.stop()
                none
            }
            "show" -> {
                val state = d.getString("state")
                val text = d.optString("text")
                try {
                    // The bar comes with the service. To say how it goes is no reason to turn that on.
                    if (PilotSwitch.may() && PilotService.instance == null) {
                        PilotPill.later(state, text)
                    } else {
                        needService()
                        onMain { PilotPill.show(state, text) }
                    }
                } finally {
                    // Last, because asking for the service counts as work going on.
                    when (state) {
                        "idle" -> PilotSwitch.over()
                        "done", "failed", "cancelled" -> PilotSwitch.over(PilotPill.life(state, text))
                        else -> PilotSwitch.working()
                    }
                }
                none
            }
            "confirm" -> {
                val text = d.getString("text")
                val offer = d.optBoolean("offer")
                val keep = d.optBoolean("keep")
                // The page shows it itself, and what can wait does not turn the service on.
                if (PilotSwitch.may() && PilotService.instance == null && (watched() || keep)) return none
                needService()
                // Never while a gesture of ours is on its way: it must not land on Allow.
                if (PilotOverlay.calm { onMain { PilotPill.confirm(text, offer, keep) } } != true) {
                    throw PilotFail("the question could not be shown")
                }
                none
            }
            "say" -> { PilotVoice.say(d.getString("text"), d.optBoolean("after"), d.optBoolean("cut")); none }
            "app" -> { bring(d.getString("go")); none }
            "words" -> PilotReader.words(d.optInt("max", 12_000))
            "screen" -> PilotReader.screen()
            "shot" -> PilotShot.take(d.optInt("max", 1024))
            "act" -> JSONObject().put("note", PilotDoer.act(d))
            "apps" -> PilotApps.list()
            "contacts" -> PilotPeople.answer(d.getString("name"))
            "settle" -> { settle(d.optLong("ms", 1500)); none }
            else -> throw PilotFail("unknown operation $op")
        }
    }

    /** The system takes the service away for a moment now and then, and after an update. */
    fun needService(): PilotService {
        val off = "the accessibility service is off"
        PilotSwitch.working()
        PilotService.instance?.let { if (!PilotSwitch.leaving) return it }
        if (Looper.myLooper() == Looper.getMainLooper()) {
            PilotSwitch.turnOn()
            throw PilotFail(off)
        }
        if (!serviceOn()) throw PilotFail(off)
        return PilotSwitch.wait(if (PilotSwitch.may()) 6_000L else 3_000L) ?: throw PilotFail(off)
    }

    /** Connected, about to connect, or there as soon as it is needed. */
    private fun serviceOn() = PilotService.instance != null || PilotSwitch.may() || PilotSwitch.listedOn()

    fun allowed(permission: String) =
        app.checkSelfPermission(permission) == PackageManager.PERMISSION_GRANTED

    fun mayListen() = allowed(Manifest.permission.RECORD_AUDIO)

    fun locked(): Boolean {
        val guard = app.getSystemService(KeyguardManager::class.java)
        val power = app.getSystemService(PowerManager::class.java)
        return guard.isKeyguardLocked || !power.isInteractive
    }

    private fun state(): JSONObject {
        val notices = app.getSystemService(NotificationManager::class.java).areNotificationsEnabled()
        return PilotDevice.describe(JSONObject())
            .put("service", serviceOn())
            .put("auto", PilotSwitch.may())
            .put("mic", mayListen())
            .put("contacts", allowed(Manifest.permission.READ_CONTACTS))
            .put("phone", allowed(Manifest.permission.CALL_PHONE))
            .put("notify", notices)
            .put("place", PilotWatch.mayAlways(app))
            .put("call", PilotCall.fits(app))
            .put("files", android.os.Build.VERSION.SDK_INT < 30 || android.os.Environment.isExternalStorageManager())
            .put("battery", app.getSystemService(PowerManager::class.java).isIgnoringBatteryOptimizations(app.packageName))
            .put("bubble", prefs().getBoolean("bubble", false))
            .put("locked", locked())
            .put("front", inFront)
            .put("sound", PilotEars.playing())
            .put("sdk", Build.VERSION.SDK_INT)
    }

    fun push(kind: String, key: String? = null, value: Any? = null) {
        val json = JSONObject().put("kind", kind)
        if (key != null) json.put(key, value)
        synchronized(events) {
            // Only the newest words matter while someone is still talking.
            if (kind == "partial" && events.peekLast()?.kind == "partial") events.pollLast()
            while (events.size >= 100) events.pollFirst()
            events.addLast(Event(SystemClock.elapsedRealtime(), kind, json.toString()))
        }
    }

    private fun next(ms: Long): JSONObject {
        listening.incrementAndGet()
        try {
            resumeWake()
            resumeRoutine()
            if (prefs().getBoolean("deaf", false)) {
                prefs().edit().remove("deaf").apply()
                push("deaf")
            }
            val wait = if (Looper.myLooper() == Looper.getMainLooper()) 0L else ms.coerceIn(0L, 60_000L)
            val end = SystemClock.elapsedRealtime() + wait
            while (true) {
                val left = end - SystemClock.elapsedRealtime()
                val e = events.pollFirst(left.coerceAtLeast(0L), TimeUnit.MILLISECONDS) ?: break
                if (SystemClock.elapsedRealtime() - e.at <= KEEP_MS) return JSONObject(e.json)
            }
            return JSONObject().put("kind", "none")
        } finally {
            lastNext = SystemClock.elapsedRealtime()
            listening.decrementAndGet()
        }
    }

    private fun brainAlive() =
        listening.get() > 0 || (lastNext != 0L && SystemClock.elapsedRealtime() - lastNext < BRAIN_MS)

    fun hears() = brainAlive()

    /** The bubble, the tile and the assistant button all end here. */
    fun wake(c: Context, called: Boolean = false) {
        init(c)
        if (PilotService.instance == null || PilotSwitch.leaving) {
            if (!PilotSwitch.may()) return cannot(called)
            // Waiting for it would hold up the screen.
            Thread {
                try {
                    needService()
                    main.post { awake(called) }
                } catch (e: Throwable) {
                    cannot(called)
                }
            }.start()
            return
        }
        awake(called)
    }

    /** Without the service nothing can be shown over other apps, and Android may not let the app come to the front. */
    private fun cannot(called: Boolean) {
        if (called) {
            PilotCall.take()
            if (!inFront || screen.get() == null) PilotNotice.needs(app)
        }
        openApp()
    }

    private fun awake(called: Boolean) {
        PilotSwitch.working()
        val alone = !brainAlive()
        if (mayListen()) {
            push("wake")
            PilotEars.listen(called = called)
        } else {
            push("denied", "what", "mic")
            onMain { PilotPill.show("failed", app.getString(com.aureo.ai.R.string.pilot_no_mic)) }
        }
        if (alone) {
            // Opening the app may restart the whole process; the note outlives that.
            wokeHere = true
            prefs().edit().putLong("woke", System.currentTimeMillis()).commit()
            openApp()
        }
    }

    /** Runs a saved request. Whatever is in front stays there, unless the app has to start first. */
    fun routine(c: Context, id: String, show: Boolean) {
        init(c)
        push("routine", "id", id)
        val alone = !brainAlive()
        if (alone) {
            wokeHere = true
            val ids = prefs().getStringSet("routines", null).orEmpty() + id
            prefs().edit().putStringSet("routines", ids).putLong("routine_at", System.currentTimeMillis()).commit()
        }
        // Opening it from behind another app may have to wait for the service.
        if (alone || show) Thread {
            // In a process that an alarm just started nothing of ours is in front yet.
            if (alone && PilotService.instance == null && PilotSwitch.may()) {
                try {
                    needService()
                } catch (e: PilotFail) {
                }
            }
            openApp()
        }.start()
    }

    private fun resumeRoutine() {
        val ids = prefs().getStringSet("routines", null) ?: return
        val at = prefs().getLong("routine_at", 0L)
        prefs().edit().remove("routines").apply()
        if (!wokeHere && System.currentTimeMillis() - at < 60_000L) ids.forEach { push("routine", "id", it) }
    }

    private fun addTile() {
        if (android.os.Build.VERSION.SDK_INT < 33) return
        onMain {
            app.getSystemService(android.app.StatusBarManager::class.java).requestAddTileService(
                android.content.ComponentName(app, PilotTile::class.java),
                app.getString(com.aureo.ai.R.string.app_name),
                android.graphics.drawable.Icon.createWithResource(app, com.aureo.ai.R.drawable.ic_stat_pilot),
                app.mainExecutor
            ) {}
        }
    }

    private fun resumeWake() {
        val at = prefs().getLong("woke", 0L)
        if (at == 0L) return
        prefs().edit().remove("woke").apply()
        if (!wokeHere && System.currentTimeMillis() - at < 30_000L && mayListen()) {
            push("wake")
            PilotEars.listen()
        }
    }

    /** Opens a page of the app because the person asked for it. */
    private fun bring(go: String) {
        if (locked()) throw PilotFail("the phone is locked")
        openApp(go)
    }

    fun openApp(go: String = "pilot") {
        val start = app.packageManager.getLaunchIntentForPackage(app.packageName) ?: return
        start.putExtra("go", go).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        try {
            PilotSwitch.door().startActivity(start)
        } catch (e: Exception) {
        }
    }

    fun hush() {
        PilotEars.stop()
        PilotVoice.stop()
    }

    private fun settle(ms: Long) {
        val limit = ms.coerceIn(0L, 15_000L)
        val start = SystemClock.uptimeMillis()
        if (PilotService.instance == null) {
            Thread.sleep(limit.coerceAtMost(500L))
            return
        }
        while (SystemClock.uptimeMillis() - start < limit) {
            val quiet = SystemClock.uptimeMillis() - maxOf(start, PilotService.changedAt)
            if (quiet >= 250L) return
            Thread.sleep(40)
        }
    }

    /** Runs view work on the main thread and waits for it; null when the main thread is stuck. */
    fun <T : Any> onMain(block: () -> T): T? {
        if (Looper.myLooper() == Looper.getMainLooper()) return block()
        val done = CountDownLatch(1)
        val result = AtomicReference<T?>()
        val error = AtomicReference<Throwable?>()
        main.post {
            try {
                result.set(block())
            } catch (e: Throwable) {
                error.set(e)
            }
            done.countDown()
        }
        if (!done.await(3, TimeUnit.SECONDS)) return null
        error.get()?.let { throw it }
        return result.get()
    }
}
