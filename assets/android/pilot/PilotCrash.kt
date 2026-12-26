package PKG

import android.content.Context
import android.os.Build
import android.os.Process
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * Notes why the app ended, on the phone alone. What the person wrote or saw is never in it: only
 * where in the program it happened.
 */
object PilotCrash {
    private const val KEPT = 60_000

    fun file(c: Context) = File(c.filesDir, "crash.log")

    fun watch(c: Context) {
        val before = Thread.getDefaultUncaughtExceptionHandler()
        if (before is Watch) return
        Thread.setDefaultUncaughtExceptionHandler(Watch(c.applicationContext, before))
    }

    private class Watch(val c: Context, val before: Thread.UncaughtExceptionHandler?) : Thread.UncaughtExceptionHandler {
        override fun uncaughtException(t: Thread, e: Throwable) {
            try {
                val at = SimpleDateFormat("yyyy-MM-dd HH:mm:ss", Locale.US).format(Date())
                val text = StringBuilder("== $at, Android ${Build.VERSION.SDK_INT}, ${Build.MANUFACTURER} ${Build.MODEL}, ${t.name}\n")
                var cause: Throwable? = e
                var deep = 0
                while (cause != null && deep++ < 5) {
                    // The message may hold words of the person, the kind and the place do not.
                    text.append(cause.javaClass.name).append('\n')
                    cause.stackTrace.take(25).forEach { text.append("  at ").append(it).append('\n') }
                    cause = cause.cause
                }
                val f = file(c)
                val old = if (f.isFile) f.readText().takeLast(KEPT - text.length.coerceAtMost(KEPT)) else ""
                f.writeText(old + text + "\n")
            } catch (x: Throwable) {
            }
            if (before != null) before.uncaughtException(t, e) else Process.killProcess(Process.myPid())
        }
    }
}
