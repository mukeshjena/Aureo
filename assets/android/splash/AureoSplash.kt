package PKG

import android.app.Activity
import android.content.res.Configuration
import android.graphics.Color
import android.graphics.ImageDecoder
import android.graphics.drawable.AnimatedImageDrawable
import android.os.Build
import android.os.SystemClock
import android.provider.Settings
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.webkit.WebView
import android.widget.FrameLayout
import android.widget.ImageView
import androidx.annotation.RequiresApi

/**
 * The crescent draws itself while the app loads, then fades into the first page. Android's own
 * opening screen has the same ground and no picture, so the two are one to the eye.
 */
object AureoSplash {
    private const val SIZE_DP = 280
    /** The crescent is complete by then. */
    private const val DRAWN_MS = 1050L
    /** It never stands in the way for longer, even if the page does not come. */
    private const val LONGEST_MS = 8000L
    private const val READY = "!!(document.getElementById('main') && document.getElementById('main').childElementCount)"

    fun over(a: Activity, page: () -> WebView?) {
        if (Build.VERSION.SDK_INT < 28) return
        // Somebody who turned animations off gets the app straight away.
        if (Settings.Global.getFloat(a.contentResolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f) == 0f) return
        try {
            show(a, page)
        } catch (e: Exception) {
        }
    }

    @RequiresApi(28)
    private fun show(a: Activity, page: () -> WebView?) {
        val moving = ImageDecoder.decodeDrawable(ImageDecoder.createSource(a.resources, com.aureo.ai.R.raw.aureo_splash)) as? AnimatedImageDrawable ?: return
        moving.repeatCount = 0
        val night = a.resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK == Configuration.UI_MODE_NIGHT_YES
        val side = (SIZE_DP * a.resources.displayMetrics.density).toInt()
        val sign = ImageView(a).apply { setImageDrawable(moving) }
        val cover = FrameLayout(a).apply {
            setBackgroundColor(if (night) Color.BLACK else Color.WHITE)
            isClickable = true
            importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS
            addView(sign, FrameLayout.LayoutParams(side, side, Gravity.CENTER))
        }
        (a.window.decorView as ViewGroup).addView(cover, ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))

        var began = 0L
        fun begin() {
            if (began != 0L) return
            began = SystemClock.uptimeMillis()
            moving.start()
            watch(cover, sign, page, began)
        }
        // It starts when Android's own screen is gone, so that none of it is missed.
        if (Build.VERSION.SDK_INT >= 31) {
            a.splashScreen.setOnExitAnimationListener { it.remove(); begin() }
            cover.postDelayed({ begin() }, 700)
        } else {
            cover.post { begin() }
        }
    }

    private fun watch(cover: View, sign: View, page: () -> WebView?, began: Long) {
        val past = SystemClock.uptimeMillis() - began
        if (past >= LONGEST_MS) return leave(cover, sign)
        val web = page()
        if (past < DRAWN_MS || web == null) {
            cover.postDelayed({ watch(cover, sign, page, began) }, 60)
            return
        }
        web.evaluateJavascript(READY) { ready ->
            if (ready == "true") leave(cover, sign)
            else cover.postDelayed({ watch(cover, sign, page, began) }, 60)
        }
    }

    private fun leave(cover: View, sign: View) {
        cover.isClickable = false
        sign.animate().scaleX(1.12f).scaleY(1.12f).setDuration(280).start()
        cover.animate().alpha(0f).setDuration(280).withEndAction { (cover.parent as? ViewGroup)?.removeView(cover) }.start()
    }
}
