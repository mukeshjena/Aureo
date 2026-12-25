package PKG

import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.os.SystemClock
import android.text.TextUtils
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.view.WindowManager
import android.widget.LinearLayout
import android.widget.TextView
import com.aureo.ai.R

/** The bar that says what the pilot is doing. Main thread only. */
object PilotPill {
    var view: View? = null
        private set
    private var mark: Mark? = null
    private var line: TextView? = null
    private var stop: TextView? = null
    private var answers: View? = null
    private var yes: TextView? = null
    private var no: TextView? = null
    /** Only whether to open something that is ready. */
    private var offer = false
    /** The question can wait: when it leaves the screen, it is not answered with no. */
    private var keep = false
    private var state = "idle"
    private var text = ""

    private val away = Runnable {
        // A question nobody answered counts as no, so that whoever asked is not left waiting.
        if (!keep && answers?.visibility == View.VISIBLE) Pilot.push("answer", "yes", false)
        remove()
    }

    fun show(state: String, text: String) {
        this.state = state
        this.text = text
        Pilot.main.removeCallbacks(away)
        if (state == "idle" || !build()) {
            remove()
            return
        }
        answers?.visibility = View.GONE
        apply()
        Pilot.main.postDelayed(away, life(state, text))
    }

    /** A brain that went away must not leave the bar on screen for ever. */
    fun life(state: String, text: String) = when (state) {
        // Long enough to read it, and to hear it.
        "done", "failed", "cancelled" -> 4_000L + 60L * text.length.coerceAtMost(200)
        "asking" -> 120_000L
        else -> 180_000L
    }

    private var missed: Pair<String, String>? = null

    /** What the bar would say if the service were on. */
    fun later(state: String, text: String) {
        missed = Pair(state, text).takeIf { state in listOf("listening", "thinking", "acting", "speaking") }
    }

    /** The service came in the middle of a task. */
    fun catchUp() {
        missed?.let { show(it.first, it.second) }
        missed = null
    }

    /** True when the question is on screen; the press comes back as an `answer` event. */
    fun confirm(question: String, offer: Boolean = false, keep: Boolean = false): Boolean {
        this.offer = offer
        this.keep = keep
        show("asking", question)
        val buttons = answers ?: return false
        buttons.visibility = View.VISIBLE
        yes?.setText(if (offer) R.string.pilot_open else R.string.pilot_allow)
        no?.setText(if (offer) R.string.pilot_not_now else R.string.pilot_cancel)
        stop?.visibility = View.GONE
        line?.maxLines = 6
        return true
    }

    fun asks() = answers?.visibility == View.VISIBLE

    fun listens() = state == "listening"

    /** New words while listening: only the text changes. */
    fun heard(words: String) {
        if (state != "listening") return
        text = words
        line?.text = words
    }

    fun level(value: Float) {
        mark?.level = value
    }

    /** Out of sight while the Pilot page is in front, which shows the same and more. */
    fun veil() {
        place()
        view?.visibility = if (Pilot.watched()) View.GONE else View.VISIBLE
    }

    fun remove() {
        Pilot.main.removeCallbacks(away)
        view?.let { PilotOverlay.remove(it) }
        view = null
        mark = null
        line = null
        stop = null
        answers = null
        yes = null
        no = null
        state = "idle"
    }

    fun redraw() {
        if (view == null) return
        val s = state
        val t = text
        val asking = answers?.visibility == View.VISIBLE
        remove()
        if (asking) confirm(t, offer, keep) else show(s, t)
    }

    /** At the bottom, above the gesture bar, or above the tabs and the input of the app itself; at the top while the keyboard is open. */
    fun place() {
        val bar = view ?: return
        val p = bar.layoutParams as? WindowManager.LayoutParams ?: return
        val top = PilotService.instance?.keyboardOpen == true
        p.gravity = (if (top) Gravity.TOP else Gravity.BOTTOM) or Gravity.CENTER_HORIZONTAL
        p.y = PilotOverlay.dp(if (top) 8f else if (Pilot.atHome()) 128f else 16f)
        PilotOverlay.update(bar, p)
    }

    private fun apply() {
        val words = text.ifBlank {
            val c = PilotOverlay.context() ?: return
            c.getString(when (state) {
                "listening" -> R.string.pilot_listening
                "thinking" -> R.string.pilot_thinking
                "acting" -> R.string.pilot_acting
                "speaking" -> R.string.pilot_speaking
                "done" -> R.string.pilot_done
                "failed" -> R.string.pilot_failed
                "cancelled" -> R.string.pilot_cancelled
                else -> R.string.pilot_asking
            })
        }
        line?.maxLines = if (state == "done" || state == "failed" || state == "cancelled") 5 else 2
        // While someone talks the newest words matter most.
        line?.ellipsize = if (state == "listening") TextUtils.TruncateAt.START else TextUtils.TruncateAt.END
        line?.text = words
        mark?.state = state
        stop?.visibility = if (state == "done" || state == "failed" || state == "cancelled") View.GONE else View.VISIBLE
        val p = view?.layoutParams as? WindowManager.LayoutParams ?: return
        val awake = WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON
        p.flags = if (state == "done" || state == "failed" || state == "cancelled") p.flags and awake.inv() else p.flags or awake
        PilotOverlay.update(view!!, p)
    }

    private fun round(color: Int, radius: Float) = GradientDrawable().apply {
        setColor(color)
        cornerRadius = PilotOverlay.dp(radius).toFloat()
    }

    private fun button(c: Context, label: Int, back: Int, ink: Int, press: () -> Unit) = TextView(c).apply {
        setText(label)
        textSize = 15f
        typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL)
        setTextColor(ink)
        gravity = Gravity.CENTER
        background = round(back, 22f)
        minHeight = PilotOverlay.dp(44f)
        setPadding(PilotOverlay.dp(18f), PilotOverlay.dp(8f), PilotOverlay.dp(18f), PilotOverlay.dp(8f))
        isClickable = true
        setOnClickListener {
            try {
                press()
            } catch (e: Throwable) {
            }
        }
    }

    private fun answer(yes: Boolean) {
        Pilot.push("answer", "yes", yes)
        show("thinking", "")
    }

    private fun build(): Boolean {
        if (view != null) return true
        val c = PilotOverlay.context() ?: return false
        val dark = PilotOverlay.dark()
        val ink = if (dark) 0xFFF4F4F8.toInt() else 0xFF1A1A22.toInt()
        val soft = if (dark) 0xFF33333C.toInt() else 0xFFECECF1.toInt()
        val dp = PilotOverlay::dp

        val column = LinearLayout(c)
        column.orientation = LinearLayout.VERTICAL
        column.background = round(if (dark) 0xF71C1C22.toInt() else 0xF7FFFFFF.toInt(), 28f).apply {
            setStroke(dp(1f), if (dark) 0x26FFFFFF else 0x1A000000)
        }
        column.setPadding(dp(16f), dp(10f), dp(10f), dp(10f))

        val row = LinearLayout(c)
        row.gravity = Gravity.CENTER_VERTICAL
        val dot = Mark(c)
        row.addView(dot, LinearLayout.LayoutParams(dp(28f), dp(28f)))
        val words = TextView(c)
        words.textSize = 15f
        words.setTextColor(ink)
        words.setPadding(dp(12f), dp(4f), dp(12f), dp(4f))
        // A tap on the words is the way to cut in: it stops talking and listens.
        words.setOnClickListener { if (state != "listening") Pilot.wake(c) }
        row.addView(words, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        val halt = button(c, R.string.pilot_stop, soft, ink) {
            Pilot.push("stop")
            Pilot.hush()
            remove()
        }
        row.addView(halt)
        column.addView(row)

        val buttons = LinearLayout(c)
        buttons.setPadding(0, dp(10f), dp(6f), dp(4f))
        val no = button(c, R.string.pilot_cancel, soft, ink) { answer(false) }
        val yes = button(c, R.string.pilot_allow, 0xFF2F7BF6.toInt(), -1) { answer(true) }
        buttons.addView(no, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply { marginEnd = dp(10f) })
        buttons.addView(yes, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        buttons.visibility = View.GONE
        column.addView(buttons)

        val screen = PilotOverlay.screenSize()
        val p = PilotOverlay.params(minOf(screen.x - dp(24f), dp(480f)), WindowManager.LayoutParams.WRAP_CONTENT)
        p.gravity = Gravity.BOTTOM or Gravity.CENTER_HORIZONTAL
        p.y = dp(16f)
        if (!PilotOverlay.add(column, p)) return false
        view = column
        mark = dot
        line = words
        stop = halt
        answers = buttons
        this.yes = yes
        this.no = no
        veil()
        column.alpha = 0f
        column.translationY = dp(12f).toFloat()
        column.animate().alpha(1f).translationY(0f).setDuration(220).start()
        return true
    }

    /** A small sign of life: bars while listening or speaking, dots while working. */
    private class Mark(context: Context) : View(context) {
        private val paint = Paint(Paint.ANTI_ALIAS_FLAG)
        private var shown = 0f
        var level = 0f
        var state = "idle"
            set(value) {
                field = value
                invalidate()
            }

        override fun onDraw(canvas: Canvas) {
            val w = width.toFloat()
            val mid = height / 2f
            val t = SystemClock.uptimeMillis() / 1000.0
            paint.color = when (state) {
                "done" -> 0xFF34C759.toInt()
                "failed" -> 0xFFFF453A.toInt()
                "cancelled" -> 0xFF8E8E93.toInt()
                "asking" -> 0xFFFF9F0A.toInt()
                else -> 0xFF2F7BF6.toInt()
            }
            when (state) {
                "listening", "speaking" -> {
                    shown += (level - shown) * 0.25f
                    val loud = if (state == "speaking") 0.6f else shown
                    val bar = w / 9f
                    for (i in 0..4) {
                        val wave = (Math.sin(t * 7 + i * 1.1) + 1) / 2
                        val half = bar / 2 + (mid - bar) * (0.1f + loud * 0.9f) * wave.toFloat()
                        val x = i * bar * 2
                        canvas.drawRoundRect(x, mid - half, x + bar, mid + half, bar / 2, bar / 2, paint)
                    }
                }
                "thinking", "acting" -> {
                    val speed = if (state == "acting") 7.0 else 4.0
                    for (i in 0..2) {
                        val wave = ((Math.sin(t * speed - i * 0.9) + 1) / 2).toFloat()
                        paint.alpha = (90 + 165 * wave).toInt()
                        canvas.drawCircle(w * (0.18f + 0.32f * i), mid, w * (0.08f + 0.05f * wave), paint)
                    }
                }
                else -> canvas.drawCircle(w / 2, mid, w * 0.22f, paint)
            }
            if (state == "listening" || state == "speaking" || state == "thinking" || state == "acting") {
                postInvalidateOnAnimation()
            }
        }
    }
}
