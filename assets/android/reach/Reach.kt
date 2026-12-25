package PKG

import android.app.Activity
import android.content.ContentResolver
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Matrix
import android.media.ExifInterface
import android.net.Uri
import android.os.Bundle
import android.provider.OpenableColumns
import android.util.Base64
import android.view.Gravity
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.ProgressBar
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.IOException
import org.json.JSONArray
import org.json.JSONObject

/**
 * The ways into the app from the rest of the phone: the share sheet, the menu over marked text,
 * the shortcuts of the app icon and the widget. Each ends as one small request in a file, which
 * the page takes once (see src/state/session/outside). What other apps give is only ever data:
 * it is limited here, cleaned there, and nothing is sent before the person taps.
 */
object Reach {
    private const val TEXT = 200_000
    private const val TEXT_FILE = 800_000L
    private const val PICTURE_FILE = 40L * 1024 * 1024
    private const val PICTURES = 4
    private const val SIDE = 1280
    /** A request that nobody took for this long is not wanted any more. */
    private const val FRESH = 30 * 60 * 1000L
    private val DOORS = setOf("new", "voice", "pilot", "code", "photo")

    private fun folder(c: Context): File = File(c.cacheDir, "reach").apply { mkdirs() }

    private fun old(f: File): Boolean = System.currentTimeMillis() - f.lastModified() !in 0L..FRESH

    /** Keeps a request until the page asks for it. A file also outlives a new start of the app. */
    @Synchronized
    fun keep(c: Context, request: JSONObject) {
        val folder = folder(c)
        val part = File(folder, "request.part")
        part.writeText(request.toString())
        part.renameTo(File(folder, "request.json"))
    }

    /** The waiting request, once; empty when there is none. */
    @Synchronized
    fun take(c: Context): String {
        val file = File(folder(c), "request.json")
        return try {
            if (!file.exists() || old(file)) "" else file.readText()
        } catch (e: Exception) {
            ""
        } finally {
            file.delete()
        }
    }

    /** Brings the app to the front; it asks for the request by itself. */
    fun show(from: Activity) {
        val app = from.packageManager.getLaunchIntentForPackage(from.packageName) ?: return
        from.startActivity(app.putExtra("go", "outside"))
    }

    /** A request of the app's own shortcuts and widget. */
    fun door(name: String?): JSONObject? = if (name != null && name in DOORS) JSONObject().put("kind", name) else null

    fun unreadable(): JSONObject = JSONObject().put("kind", "share").put("trouble", JSONArray().put("unreadable"))

    /** Reads what another app gave. It may take a while, so never on the main thread. */
    fun read(c: Context, given: Intent): JSONObject {
        folder(c).listFiles()?.forEach { if (old(it)) it.delete() }
        if (given.action == Intent.ACTION_PROCESS_TEXT) {
            return JSONObject().put("kind", "select").put("text", words(given, Intent.EXTRA_PROCESS_TEXT))
        }
        val trouble = JSONArray()
        val photos = JSONArray()
        val request = JSONObject().put("kind", "share")
            .put("text", words(given, Intent.EXTRA_TEXT))
            .put("subject", words(given, Intent.EXTRA_SUBJECT))
        for (uri in streams(given)) {
            try {
                if (!foreign(c, uri)) throw IOException("not from another app")
                val type = c.contentResolver.getType(uri) ?: given.type ?: ""
                if (type.startsWith("image/")) {
                    if (photos.length() == PICTURES) {
                        trouble.put("many")
                        break
                    }
                    photos.put(picture(c, uri))
                } else if (request.has("file")) {
                    trouble.put("many")
                    break
                } else {
                    request.put("file", textFile(c, uri, trouble))
                }
            } catch (e: Throwable) {
                // Also a picture too large for the memory. The others may still be fine.
                trouble.put("unreadable")
            }
        }
        return request.put("photos", photos).put("trouble", trouble)
    }

    /** One letter more than is used, so the page can tell that something was left out. */
    private fun words(given: Intent, name: String): String =
        given.getCharSequenceExtra(name)?.toString()?.take(TEXT + 1) ?: ""

    @Suppress("DEPRECATION")
    private fun streams(given: Intent): List<Uri> {
        val all = given.extras?.get(Intent.EXTRA_STREAM)
        return if (all is List<*>) all.filterIsInstance<Uri>() else listOfNotNull(all as? Uri)
    }

    /** Only what another app holds: no file paths, and nothing from this app's own stores. */
    private fun foreign(c: Context, uri: Uri): Boolean {
        val owner = uri.authority?.substringAfterLast('@') ?: return false
        if (uri.scheme != ContentResolver.SCHEME_CONTENT || owner.startsWith(c.packageName)) return false
        return c.packageManager.resolveContentProvider(owner, 0)?.packageName != c.packageName
    }

    /** Copies into the app's own cache, uses the copy and removes it. `then` also hears whether it was cut. */
    private fun <T> copied(c: Context, uri: Uri, most: Long, then: (File, Boolean) -> T): T {
        val copy = File.createTempFile("shared", null, folder(c))
        try {
            var left = most
            var cut = false
            val input = c.contentResolver.openInputStream(uri) ?: throw IOException("nothing to read")
            input.use { from ->
                copy.outputStream().use { to ->
                    val part = ByteArray(65536)
                    while (!cut) {
                        val n = from.read(part)
                        if (n < 0) break
                        val fits = minOf(n.toLong(), left).toInt()
                        to.write(part, 0, fits)
                        left -= fits
                        cut = fits < n
                    }
                }
            }
            return then(copy, cut)
        } finally {
            copy.delete()
        }
    }

    private fun textFile(c: Context, uri: Uri, trouble: JSONArray): JSONObject =
        copied(c, uri, TEXT_FILE) { file, cut ->
            val bytes = file.readBytes()
            val wide = bytes.size > 1 && (bytes[0].toInt() and 0xff) + (bytes[1].toInt() and 0xff) == 0xff + 0xfe
            if (!wide && bytes.contains(0.toByte())) throw IOException("not a text")
            val text = String(bytes, if (wide) Charsets.UTF_16 else Charsets.UTF_8)
            // A file that is not text, or in an unknown alphabet, is mostly unknown letters.
            if (text.count { it == '\uFFFD' } > text.length / 10 + 1) throw IOException("not a text")
            if (cut || text.length > TEXT) trouble.put("cut")
            JSONObject().put("name", name(c, uri)).put("text", text.take(TEXT).trimEnd('\uFFFD'))
        }

    private fun name(c: Context, uri: Uri): String {
        val name = try {
            c.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use {
                if (it.moveToFirst()) it.getString(0) else null
            }
        } catch (e: Exception) {
            null
        }
        return name?.take(200) ?: ""
    }

    /** The picture upright, at most SIDE wide and high, as a data address. */
    private fun picture(c: Context, uri: Uri): String = copied(c, uri, PICTURE_FILE) { file, cut ->
        if (cut) throw IOException("too large")
        val size = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeFile(file.path, size)
        val longest = maxOf(size.outWidth, size.outHeight)
        if (longest <= 0) throw IOException("not a picture")
        var step = 1
        while (longest / (step * 2) >= SIDE) step *= 2
        val read = BitmapFactory.decodeFile(file.path, BitmapFactory.Options().apply { inSampleSize = step })
            ?: throw IOException("not a picture")
        val matrix = Matrix()
        val scale = minOf(1f, SIDE.toFloat() / maxOf(read.width, read.height))
        matrix.postScale(scale, scale)
        matrix.postRotate(turn(file))
        val upright = Bitmap.createBitmap(read, 0, 0, read.width, read.height, matrix, true)
        // JPEG has no see-through parts; they would turn black.
        val page = Bitmap.createBitmap(upright.width, upright.height, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(page)
        canvas.drawColor(Color.WHITE)
        canvas.drawBitmap(upright, 0f, 0f, null)
        val out = ByteArrayOutputStream()
        page.compress(Bitmap.CompressFormat.JPEG, 85, out)
        "data:image/jpeg;base64," + Base64.encodeToString(out.toByteArray(), Base64.NO_WRAP)
    }

    private fun turn(file: File): Float = try {
        when (ExifInterface(file.path).getAttributeInt(ExifInterface.TAG_ORIENTATION, 1)) {
            6 -> 90f
            3 -> 180f
            8 -> 270f
            else -> 0f
        }
    } catch (e: Exception) {
        0f
    }
}

/** Opened by the share sheet and by the menu over marked text of other apps. */
class ReachShare : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val given = intent
        if (given == null) {
            finish()
            return
        }
        // Usually it is over before anything is seen; a file from the net can take a while.
        window.decorView.postDelayed({
            if (!isFinishing) {
                val size = ViewGroup.LayoutParams.WRAP_CONTENT
                setContentView(ProgressBar(this), FrameLayout.LayoutParams(size, size, Gravity.CENTER))
            }
        }, 500)
        // Read now: the right to read what was shared ends with this screen.
        Thread {
            val request = try {
                Reach.read(applicationContext, given)
            } catch (e: Throwable) {
                Reach.unreadable()
            }
            runOnUiThread {
                // Left with Back, or started anew after a turn of the phone.
                if (!isFinishing && !isDestroyed) {
                    try {
                        Reach.keep(this, request)
                        Reach.show(this)
                    } catch (e: Exception) {
                    }
                    finish()
                }
            }
        }.start()
    }
}

/** Opened by the shortcuts and the widget; closed to other apps, because it can start the voice. */
class ReachDoor : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        try {
            val request = Reach.door(intent?.action?.substringAfterLast('.'))
            if (request != null) Reach.keep(this, request)
            Reach.show(this)
        } catch (e: Exception) {
        }
        finish()
    }
}
