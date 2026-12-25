package PKG

import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.PixelFormat
import android.graphics.Point
import android.graphics.Rect
import android.os.Build
import android.view.Gravity
import android.view.View
import android.view.WindowManager
import java.util.concurrent.locks.ReentrantLock

/**
 * The windows drawn over other apps. An accessibility overlay needs no draw-over-apps permission.
 * Everything here runs on the main thread, except [aside] and [hidden] which wrap other work.
 */
object PilotOverlay {
    /** One gesture or screenshot at a time, so neither restores the overlay under the other. */
    private val busy = ReentrantLock()

    private var service: PilotService? = null
    private var ring: View? = null

    fun attach(s: PilotService) {
        detach()
        service = s
        syncBubble()
    }

    fun detach() {
        PilotPill.remove()
        PilotBubble.remove()
        ring?.let { remove(it) }
        ring = null
        service = null
    }

    fun context(): Context? = service

    private fun manager(): WindowManager? = service?.getSystemService(WindowManager::class.java)

    fun dp(value: Float): Int = (value * Pilot.app.resources.displayMetrics.density + 0.5f).toInt()

    fun dark(): Boolean {
        val mode = service?.resources?.configuration?.uiMode ?: 0
        return mode and android.content.res.Configuration.UI_MODE_NIGHT_MASK ==
            android.content.res.Configuration.UI_MODE_NIGHT_YES
    }

    /** The whole screen in pixels, the space boxes and gestures are given in. */
    @Suppress("DEPRECATION")
    fun screenSize(): Point {
        val wm = manager() ?: Pilot.app.getSystemService(WindowManager::class.java)
        if (Build.VERSION.SDK_INT >= 30) {
            val b = wm.maximumWindowMetrics.bounds
            return Point(b.width(), b.height())
        }
        val size = Point()
        wm.defaultDisplay.getRealSize(size)
        return size
    }

    fun params(width: Int, height: Int): WindowManager.LayoutParams {
        val p = WindowManager.LayoutParams(
            width, height, WindowManager.LayoutParams.TYPE_ACCESSIBILITY_OVERLAY,
            WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or WindowManager.LayoutParams.FLAG_NOT_TOUCH_MODAL,
            PixelFormat.TRANSLUCENT,
        )
        if (Build.VERSION.SDK_INT >= 28) {
            p.layoutInDisplayCutoutMode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES
        }
        return p
    }

    fun add(view: View, p: WindowManager.LayoutParams): Boolean = try {
        manager()?.addView(view, p) != null
    } catch (e: Exception) {
        false
    }

    fun update(view: View, p: WindowManager.LayoutParams) {
        try {
            if (view.isAttachedToWindow) manager()?.updateViewLayout(view, p)
        } catch (e: Exception) {
        }
    }

    fun remove(view: View) {
        try {
            manager()?.removeViewImmediate(view)
        } catch (e: Exception) {
        }
    }

    fun syncBubble() {
        val s = service ?: return
        // Nothing floats over the lock screen: a tap there must not start anything.
        val wanted = Pilot.prefs().getBoolean("bubble", false) && !Pilot.locked()
        if (wanted) PilotBubble.add(s) else PilotBubble.remove()
    }

    /** The theme, the rotation or the font size changed. */
    fun redraw() {
        PilotBubble.remove()
        syncBubble()
        PilotPill.redraw()
    }

    private fun views(): List<View> = listOfNotNull(PilotBubble.view, PilotPill.view)

    private fun covers(view: View, target: Rect): Boolean {
        val at = IntArray(2)
        view.getLocationOnScreen(at)
        return Rect.intersects(Rect(at[0], at[1], at[0] + view.width, at[1] + view.height), target)
    }

    private fun touchable(view: View, on: Boolean) {
        val p = view.layoutParams as? WindowManager.LayoutParams ?: return
        val off = WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE
        p.flags = if (on) p.flags and off.inv() else p.flags or off
        update(view, p)
    }

    /**
     * Runs a gesture with our own windows letting every touch through, and out of sight where they
     * cover the path. So a gesture of ours can never press Allow or Stop.
     */
    fun <T> aside(path: Rect, from: Point, gesture: () -> T): T {
        busy.lock()
        try {
            Pilot.onMain {
                views().forEach {
                    if (covers(it, path)) it.visibility = View.INVISIBLE
                    touchable(it, false)
                }
                ring(from)
            }
            // The window manager needs a moment before the change counts for touches.
            Thread.sleep(80)
            return gesture()
        } finally {
            restore()
            busy.unlock()
        }
    }

    /** Runs `work` between two gestures, never during one. */
    fun <T> calm(work: () -> T): T {
        busy.lock()
        try {
            return work()
        } finally {
            busy.unlock()
        }
    }

    /** Runs `work` while nothing of ours is on screen. */
    fun <T> hidden(work: () -> T): T {
        busy.lock()
        try {
            Pilot.onMain {
                views().forEach { it.visibility = View.INVISIBLE }
                ring?.visibility = View.INVISIBLE
            }
            // Two or three frames, so the picture is taken without them.
            Thread.sleep(120)
            return work()
        } finally {
            restore()
            busy.unlock()
        }
    }

    private fun restore() {
        Pilot.main.post {
            views().forEach {
                it.visibility = View.VISIBLE
                touchable(it, true)
            }
            // The bar may have been out of sight for a reason of its own.
            PilotPill.veil()
        }
    }

    /** A soft ring where a tap lands, so the person sees what is being done. */
    fun ring(at: Point) {
        val s = service ?: return
        ring?.let { remove(it) }
        val size = dp(56f)
        val view = object : View(s) {
            private val paint = Paint(Paint.ANTI_ALIAS_FLAG)
            override fun onDraw(canvas: Canvas) {
                val r = width / 2f
                paint.style = Paint.Style.FILL
                paint.color = 0x332F7BF6
                canvas.drawCircle(r, r, r - dp(2f), paint)
                paint.style = Paint.Style.STROKE
                paint.strokeWidth = dp(2f).toFloat()
                paint.color = 0xCC2F7BF6.toInt()
                canvas.drawCircle(r, r, r - dp(2f), paint)
            }
        }
        val p = params(size, size)
        p.flags = p.flags or WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE or
            WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN or WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS
        p.gravity = Gravity.TOP or Gravity.LEFT
        p.x = at.x - size / 2
        p.y = at.y - size / 2
        if (!add(view, p)) return
        ring = view
        view.scaleX = 0.5f
        view.scaleY = 0.5f
        view.animate().scaleX(1f).scaleY(1f).alpha(0f).setStartDelay(120).setDuration(420).withEndAction {
            if (ring === view) {
                remove(view)
                ring = null
            }
        }.start()
    }
}
