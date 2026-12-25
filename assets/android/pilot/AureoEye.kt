package PKG

import android.annotation.SuppressLint
import android.app.Presentation
import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.PixelFormat
import android.hardware.display.DisplayManager
import android.hardware.display.VirtualDisplay
import android.media.Image
import android.media.ImageReader
import android.os.Handler
import android.os.HandlerThread
import android.util.Base64
import android.view.ViewGroup
import android.view.WindowManager
import android.webkit.JsResult
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.webkit.WebViewClient
import org.json.JSONArray
import org.json.JSONObject
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Semaphore
import java.util.concurrent.TimeUnit

/**
 * Pictures of a web page as a phone or a computer shows it, for models that can see. The page is
 * drawn on a screen that exists only in memory, so nothing of it is visible and it also works
 * while another app is in front. A page has no way back into the app from there.
 */
object AureoEye {
    private const val OPEN_MS = 20_000L
    private const val LOOK_MS = 420L
    private const val QUALITY = 80
    /** Where a page of the person's own seems to come from. */
    private const val OWN = "https://preview.aureo.invalid/"
    private val turn = Semaphore(1)
    private val frames by lazy { HandlerThread("aureo-eye").apply { start() } }

    /** `url` or `html`; `wide` and `high` of the screen in CSS pixels; `most` screens; `beside` in one picture. */
    fun look(d: JSONObject): JSONObject {
        if (!turn.tryAcquire(60, TimeUnit.SECONDS)) throw PilotFail("another page is being looked at")
        try {
            val eye = Eye(Pilot.app, d.optInt("wide", 390), d.optInt("high", 844), d.optInt("sharp", 1))
            try {
                eye.open(d.optString("url"), d.optString("html"))
                return eye.report(d.optString("script"), d.optInt("most", 6), d.optInt("beside", 3), d.optBoolean("stack"))
            } finally {
                eye.close()
            }
        } finally {
            turn.release()
        }
    }

    private fun <T> onMain(then: () -> T): T {
        val done = CountDownLatch(1)
        var out: Result<T>? = null
        Pilot.main.post { out = runCatching(then); done.countDown() }
        if (!done.await(10, TimeUnit.SECONDS)) throw PilotFail("the phone is busy")
        return out!!.getOrThrow()
    }

    private class Eye(private val app: Context, val wide: Int, val high: Int, val sharp: Int) {
        private var screen: VirtualDisplay? = null
        private var window: Presentation? = null
        private var web: WebView? = null
        private val opened = CountDownLatch(1)
        private val lock = Object()
        private var held: Image? = null
        private var number = 0
        @Volatile private var failed: String? = null
        private val reader = ImageReader.newInstance(wide * sharp, high * sharp, PixelFormat.RGBA_8888, 3)

        init {
            reader.setOnImageAvailableListener({ r ->
                synchronized(lock) {
                    val next = try { r.acquireLatestImage() } catch (e: Exception) { null }
                    if (next != null) {
                        held?.close()
                        held = next
                        number++
                        lock.notifyAll()
                    }
                }
            }, Handler(frames.looper))
        }

        @SuppressLint("SetJavaScriptEnabled")
        fun open(url: String, html: String) {
            onMain {
                val displays = app.getSystemService(DisplayManager::class.java)
                val made = displays.createVirtualDisplay(
                    "aureo-eye", wide * sharp, high * sharp, 160 * sharp, reader.surface,
                    DisplayManager.VIRTUAL_DISPLAY_FLAG_OWN_CONTENT_ONLY,
                ) ?: throw PilotFail("no room for another screen")
                screen = made
                val shown = Presentation(app, made.display)
                window = shown
                shown.window?.addFlags(
                    WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE or
                        WindowManager.LayoutParams.FLAG_HARDWARE_ACCELERATED or WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS,
                )
                val page = WebView(shown.context)
                web = page
                page.settings.apply {
                    javaScriptEnabled = true
                    domStorageEnabled = true
                    allowFileAccess = false
                    allowContentAccess = false
                    mediaPlaybackRequiresUserGesture = true
                    textZoom = 100
                    useWideViewPort = wide < 700
                    if (wide >= 700) userAgentString = desk(userAgentString)
                }
                page.isVerticalScrollBarEnabled = false
                page.isHorizontalScrollBarEnabled = false
                page.setBackgroundColor(Color.WHITE)
                page.webViewClient = Guard(if (url.isEmpty()) html else null)
                page.webChromeClient = object : WebChromeClient() {
                    override fun onJsAlert(v: WebView?, u: String?, m: String?, r: JsResult): Boolean { r.cancel(); return true }
                    override fun onJsConfirm(v: WebView?, u: String?, m: String?, r: JsResult): Boolean { r.cancel(); return true }
                    override fun onJsBeforeUnload(v: WebView?, u: String?, m: String?, r: JsResult): Boolean { r.confirm(); return true }
                }
                shown.setContentView(page, ViewGroup.LayoutParams(wide * sharp, high * sharp))
                shown.show()
                // Handed over as text, a page of more than 20 MB would stay empty.
                page.loadUrl(url.ifEmpty { OWN })
            }
            // A page that never finishes is looked at as far as it came.
            opened.await(OPEN_MS, TimeUnit.MILLISECONDS)
            failed?.let { throw PilotFail(it) }
            Thread.sleep(1200)
        }

        /** What a browser on a computer calls itself, so that sites send their wide pages. */
        private fun desk(own: String): String {
            val version = Regex("Chrome/([0-9.]+)").find(own)?.groupValues?.get(1) ?: "140.0.0.0"
            return "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/$version Safari/537.36"
        }

        private inner class Guard(private val own: String?) : WebViewClient() {
            override fun shouldInterceptRequest(view: WebView?, request: WebResourceRequest?): WebResourceResponse? {
                if (own == null || request?.isForMainFrame != true) return null
                return WebResourceResponse("text/html", "utf-8", ByteArrayInputStream(own.toByteArray()))
            }

            override fun shouldOverrideUrlLoading(view: WebView?, request: WebResourceRequest?): Boolean {
                val kind = request?.url?.scheme
                return own != null || (kind != "https" && kind != "http")
            }

            override fun onPageFinished(view: WebView?, url: String?) = opened.countDown()

            override fun onReceivedError(view: WebView?, request: WebResourceRequest?, error: android.webkit.WebResourceError?) {
                if (request?.isForMainFrame == true) {
                    failed = "the page did not open: " + (error?.description ?: "no answer")
                    opened.countDown()
                }
            }

            override fun onRenderProcessGone(view: WebView?, detail: android.webkit.RenderProcessGoneDetail?): Boolean {
                failed = "the page was too much for the phone"
                opened.countDown()
                return true
            }
        }

        private fun ask(code: String): String {
            val done = CountDownLatch(1)
            var said = ""
            Pilot.main.post {
                val page = web
                if (page == null) done.countDown()
                else page.evaluateJavascript(code) { said = it ?: ""; done.countDown() }
            }
            done.await(8, TimeUnit.SECONDS)
            return said
        }

        /** The screen as it is once the page has come to rest. */
        private fun take(): Bitmap? {
            Thread.sleep(LOOK_MS)
            synchronized(lock) {
                if (held == null) lock.wait(2500)
                val image = held ?: return null
                val plane = image.planes[0]
                val across = plane.rowStride / plane.pixelStride
                val raw = Bitmap.createBitmap(across, image.height, Bitmap.Config.ARGB_8888)
                plane.buffer.rewind()
                raw.copyPixelsFromBuffer(plane.buffer)
                if (across == image.width) return raw
                return Bitmap.createBitmap(raw, 0, 0, image.width, image.height).also { raw.recycle() }
            }
        }

        fun report(script: String, most: Int, beside: Int, stack: Boolean): JSONObject {
            if (script.isNotEmpty()) ask(script)
            // Going down once wakes what loads or appears only when it is seen.
            var all = ask("window.aureoEye?aureoEye.wake($most):1").trim('"').toIntOrNull() ?: 1
            Thread.sleep(((all.coerceAtMost(most) + 1) * 340L).coerceAtMost(7000))
            all = ask("window.aureoEye?aureoEye.top():1").trim('"').toIntOrNull() ?: all
            val shots = ArrayList<Bitmap>()
            for (i in 0 until all.coerceIn(1, most)) {
                ask("window.aureoEye&&aureoEye.go($i)")
                take()?.let { shots.add(it) }
            }
            val told = if (script.isEmpty()) "" else org.json.JSONTokener(ask("window.aureoEye?aureoEye.tell():''").ifEmpty { "\"\"" }).nextValue().toString()
                .let { AureoEyePale.with(it, shots) }
            val images = JSONArray()
            shots.chunked(beside.coerceAtLeast(1)).forEach { images.put(join(it, stack)) }
            shots.forEach { it.recycle() }
            if (images.length() == 0) throw PilotFail("the page could not be drawn")
            return JSONObject().put("images", images).put("screens", all).put("told", told)
        }

        /** Several screens in one picture, no side longer than models look at closely. */
        private fun join(shots: List<Bitmap>, stack: Boolean): String {
            val gap = 12
            val w = if (stack) shots[0].width else shots.sumOf { it.width } + gap * (shots.size - 1)
            val h = if (stack) shots.sumOf { it.height } + gap * (shots.size - 1) else shots[0].height
            val scale = minOf(1f, 1560f / maxOf(w, h))
            val out = Bitmap.createBitmap((w * scale).toInt().coerceAtLeast(1), (h * scale).toInt().coerceAtLeast(1), Bitmap.Config.ARGB_8888)
            val canvas = Canvas(out)
            canvas.drawColor(Color.rgb(255, 0, 170))
            val paint = Paint(Paint.FILTER_BITMAP_FLAG or Paint.ANTI_ALIAS_FLAG)
            var at = 0f
            for (shot in shots) {
                val m = Matrix()
                m.setScale(scale, scale)
                if (stack) m.postTranslate(0f, at) else m.postTranslate(at, 0f)
                // Smooth when it is made much smaller.
                canvas.drawBitmap(shot, m, paint)
                at += ((if (stack) shot.height else shot.width) + gap) * scale
            }
            val bytes = ByteArrayOutputStream()
            out.compress(Bitmap.CompressFormat.JPEG, QUALITY, bytes)
            out.recycle()
            return "data:image/jpeg;base64," + Base64.encodeToString(bytes.toByteArray(), Base64.NO_WRAP)
        }

        fun close() {
            try {
                onMain {
                    web?.stopLoading()
                    window?.dismiss()
                    web?.destroy()
                    web = null
                    screen?.release()
                }
            } catch (e: Exception) {
            }
            synchronized(lock) { held?.close(); held = null }
            reader.close()
        }
    }
}
