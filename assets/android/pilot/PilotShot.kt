package PKG

import android.accessibilityservice.AccessibilityService
import android.graphics.Bitmap
import android.os.Build
import android.util.Base64
import android.view.Display
import org.json.JSONObject
import java.io.ByteArrayOutputStream
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicReference

/** A picture of the screen for models that can see. */
object PilotShot {
    private val worker = Executors.newSingleThreadExecutor()

    /** Android refused: it was asked again sooner than about a third of a second. */
    private const val TOO_SOON = 3
    private const val SECURE_WINDOW = 6

    private class Outcome(val bitmap: Bitmap?, val error: Int)

    fun take(max: Int): JSONObject {
        val service = Pilot.needService()
        if (Build.VERSION.SDK_INT < 30) throw PilotFail("not available")
        val full = PilotOverlay.hidden {
            var got = capture(service)
            if (got.error == TOO_SOON) {
                Thread.sleep(360)
                got = capture(service)
            }
            got
        }
        val bitmap = full.bitmap ?: throw PilotFail(
            if (full.error == SECURE_WINDOW) "this screen may not be captured" else "the screen could not be captured"
        )
        val longer = maxOf(bitmap.width, bitmap.height)
        val side = max.coerceIn(256, 2048)
        val small = if (longer <= side) bitmap else Bitmap.createScaledBitmap(
            bitmap, (bitmap.width.toLong() * side / longer).toInt().coerceAtLeast(1),
            (bitmap.height.toLong() * side / longer).toInt().coerceAtLeast(1), true,
        )
        val out = ByteArrayOutputStream()
        small.compress(Bitmap.CompressFormat.JPEG, 70, out)
        return JSONObject()
            .put("image", "data:image/jpeg;base64," + Base64.encodeToString(out.toByteArray(), Base64.NO_WRAP))
            .put("w", small.width)
            .put("h", small.height)
    }

    @androidx.annotation.RequiresApi(30)
    private fun capture(service: PilotService): Outcome {
        val done = CountDownLatch(1)
        val result = AtomicReference(Outcome(null, -1))
        service.takeScreenshot(Display.DEFAULT_DISPLAY, worker, object : AccessibilityService.TakeScreenshotCallback {
            override fun onSuccess(shot: AccessibilityService.ScreenshotResult) {
                try {
                    val buffer = shot.hardwareBuffer
                    try {
                        // The picture lives in graphics memory; a plain copy can be read.
                        val hard = Bitmap.wrapHardwareBuffer(buffer, shot.colorSpace)
                        result.set(Outcome(hard?.copy(Bitmap.Config.ARGB_8888, false), -1))
                    } finally {
                        buffer.close()
                    }
                } catch (e: Throwable) {
                }
                done.countDown()
            }

            override fun onFailure(code: Int) {
                result.set(Outcome(null, code))
                done.countDown()
            }
        })
        done.await(4, TimeUnit.SECONDS)
        return result.get()
    }
}
