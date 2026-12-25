package PKG

import android.animation.ValueAnimator
import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import android.view.WindowManager
import android.view.animation.DecelerateInterpolator
import com.aureo.ai.R

/** The floating button. Main thread only. */
object PilotBubble {
    var view: View? = null
        private set
    private var slide: ValueAnimator? = null
    private val rest = Runnable { view?.animate()?.alpha(0.5f)?.setDuration(400)?.start() }

    fun add(context: Context) {
        if (view != null) return
        val size = PilotOverlay.dp(52f)
        val bubble = Face(context)
        val p = PilotOverlay.params(size, size)
        p.flags = p.flags or WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN
        // Left and right are meant as seen, also in right-to-left languages.
        p.gravity = Gravity.TOP or Gravity.LEFT
        val screen = PilotOverlay.screenSize()
        val prefs = Pilot.prefs()
        p.x = if (prefs.getBoolean("bubble_left", false)) 0 else screen.x - size
        p.y = (prefs.getFloat("bubble_y", 0.35f) * screen.y).toInt().coerceIn(PilotOverlay.dp(40f), screen.y - size * 2)
        if (!PilotOverlay.add(bubble, p)) return
        view = bubble
        restSoon()
    }

    fun remove() {
        slide?.cancel()
        Pilot.main.removeCallbacks(rest)
        view?.let { PilotOverlay.remove(it) }
        view = null
    }

    private fun restSoon() {
        Pilot.main.removeCallbacks(rest)
        Pilot.main.postDelayed(rest, 2500)
    }

    private class Face(context: Context) : View(context) {
        private val paint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)
        private val logo = context.getDrawable(R.drawable.pilot_mark)
        private val slop = ViewConfiguration.get(context).scaledTouchSlop
        private var downX = 0f
        private var downY = 0f
        private var startX = 0
        private var startY = 0
        private var dragged = false

        init {
            contentDescription = context.getString(R.string.pilot_bubble)
            isClickable = true
        }

        override fun onDraw(canvas: Canvas) {
            val dark = PilotOverlay.dark()
            val r = width / 2f
            paint.style = Paint.Style.FILL
            paint.color = if (dark) 0xF21C1C22.toInt() else 0xF2FFFFFF.toInt()
            canvas.drawCircle(r, r, r - PilotOverlay.dp(2f), paint)
            paint.style = Paint.Style.STROKE
            paint.strokeWidth = PilotOverlay.dp(1f).toFloat()
            paint.color = if (dark) 0x40FFFFFF else 0x2E000000
            canvas.drawCircle(r, r, r - PilotOverlay.dp(2f), paint)
            val half = (width * 0.29f).toInt()
            logo?.let {
                it.setBounds(width / 2 - half, height / 2 - half, width / 2 + half, height / 2 + half)
                it.draw(canvas)
            }
        }

        override fun onTouchEvent(event: MotionEvent): Boolean {
            val p = layoutParams as? WindowManager.LayoutParams ?: return false
            when (event.actionMasked) {
                MotionEvent.ACTION_DOWN -> {
                    slide?.cancel()
                    Pilot.main.removeCallbacks(rest)
                    animate().cancel()
                    alpha = 1f
                    downX = event.rawX
                    downY = event.rawY
                    startX = p.x
                    startY = p.y
                    dragged = false
                }
                MotionEvent.ACTION_MOVE -> {
                    val dx = event.rawX - downX
                    val dy = event.rawY - downY
                    if (!dragged && Math.hypot(dx.toDouble(), dy.toDouble()) > slop) dragged = true
                    if (dragged) {
                        val screen = PilotOverlay.screenSize()
                        p.x = (startX + dx).toInt().coerceIn(0, screen.x - width)
                        p.y = (startY + dy).toInt().coerceIn(0, screen.y - height)
                        PilotOverlay.update(this, p)
                    }
                }
                MotionEvent.ACTION_UP -> {
                    if (dragged) stick(p) else performClick()
                    restSoon()
                }
                MotionEvent.ACTION_CANCEL -> {
                    if (dragged) stick(p)
                    restSoon()
                }
            }
            return true
        }

        override fun performClick(): Boolean {
            super.performClick()
            try {
                Pilot.wake(context)
            } catch (e: Throwable) {
            }
            return true
        }

        private fun stick(p: WindowManager.LayoutParams) {
            val screen = PilotOverlay.screenSize()
            val left = p.x + width / 2 < screen.x / 2
            Pilot.prefs().edit()
                .putBoolean("bubble_left", left)
                .putFloat("bubble_y", p.y.toFloat() / screen.y)
                .apply()
            slide = ValueAnimator.ofInt(p.x, if (left) 0 else screen.x - width).apply {
                duration = 220
                interpolator = DecelerateInterpolator()
                addUpdateListener {
                    p.x = it.animatedValue as Int
                    PilotOverlay.update(this@Face, p)
                }
                start()
            }
        }
    }
}
