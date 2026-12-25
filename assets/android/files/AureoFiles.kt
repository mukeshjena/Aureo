package PKG

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.ClipData
import android.content.ContentValues
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Color
import android.graphics.pdf.PdfRenderer
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.os.ParcelFileDescriptor
import android.provider.MediaStore
import android.util.Base64
import androidx.core.content.FileProvider
import java.io.ByteArrayOutputStream
import java.io.File

/** Lends files to other apps. It can only reach the copies in the app's own cache. */
class AureoFileProvider : FileProvider()

/**
 * Opens, shares and keeps a file the app made. Which file may be used is decided on the other
 * side; here only a copy of it leaves the app, so its real place stays private.
 */
object AureoFiles {
    private const val DAY = 24 * 60 * 60 * 1000L

    /** Answers `+` when it worked, or `-` and the reason. Called from any thread but the UI's. */
    fun run(activity: Activity, op: String, path: String, mime: String): String {
        val file = File(path)
        if (!file.isFile) return "-The file is no longer there."
        return try {
            when (op) {
                "open" -> open(activity, lend(activity, file), mime)
                "share" -> share(activity, lend(activity, file), mime, file.name)
                "keep" -> keep(activity, file, mime)
                "page" -> page(file, mime)
                else -> "-unknown"
            }
        } catch (e: ActivityNotFoundException) {
            "-No app on this phone opens such files."
        } catch (e: Exception) {
            "-That did not work."
        }
    }

    /** One page of a PDF as a JPEG; `what` is its number and its width. Answers how many there are, then the picture. */
    @Synchronized
    private fun page(file: File, what: String): String {
        val (number, wide) = what.split(':').map { it.toInt() }
        ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY).use { opened ->
            PdfRenderer(opened).use { pdf ->
                if (number !in 0 until pdf.pageCount) return "-"
                pdf.openPage(number).use { page ->
                    val high = (wide.toLong() * page.height / page.width.coerceAtLeast(1)).toInt().coerceIn(1, wide * 3)
                    val picture = Bitmap.createBitmap(wide, high, Bitmap.Config.ARGB_8888)
                    // A page has no colour of its own.
                    picture.eraseColor(Color.WHITE)
                    page.render(picture, null, null, PdfRenderer.Page.RENDER_MODE_FOR_DISPLAY)
                    val out = ByteArrayOutputStream()
                    picture.compress(Bitmap.CompressFormat.JPEG, 88, out)
                    picture.recycle()
                    return "+" + pdf.pageCount + "\n" + Base64.encodeToString(out.toByteArray(), Base64.NO_WRAP)
                }
            }
        }
    }

    /** A copy another app may read, by an address that says nothing about where the file is. */
    private fun lend(activity: Activity, file: File): Uri {
        val all = File(activity.cacheDir, "aureo-shared")
        // The other app may still read yesterday's copy, but not the older ones.
        all.listFiles()?.forEach { if (System.currentTimeMillis() - it.lastModified() > DAY) it.deleteRecursively() }
        val dir = File(all, System.nanoTime().toString(36))
        dir.mkdirs()
        val copy = File(dir, file.name)
        file.copyTo(copy, overwrite = true)
        return FileProvider.getUriForFile(activity, activity.packageName + ".aureofiles", copy)
    }

    private fun open(activity: Activity, uri: Uri, mime: String): String {
        val intent = Intent(Intent.ACTION_VIEW).setDataAndType(uri, mime).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        try {
            activity.startActivity(intent)
        } catch (e: ActivityNotFoundException) {
            // Few phones know what Markdown or a table is, but all can show text.
            if (!mime.startsWith("text/") && mime != "image/svg+xml") throw e
            activity.startActivity(intent.setDataAndType(uri, "text/plain"))
        }
        return "+"
    }

    private fun share(activity: Activity, uri: Uri, mime: String, name: String): String {
        val intent = Intent(Intent.ACTION_SEND).setType(mime).putExtra(Intent.EXTRA_STREAM, uri).putExtra(Intent.EXTRA_TITLE, name)
            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        // The share sheet passes the right to read on only with this.
        intent.clipData = ClipData.newRawUri(name, uri)
        activity.startActivity(Intent.createChooser(intent, null).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION))
        return "+"
    }

    private fun keep(activity: Activity, file: File, mime: String): String {
        if (Build.VERSION.SDK_INT < 29) {
            @Suppress("DEPRECATION")
            val dir = Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS)
            dir.mkdirs()
            var to = File(dir, file.name)
            var n = 1
            while (to.exists()) to = File(dir, file.nameWithoutExtension + " (" + n++ + ")." + file.extension)
            file.copyTo(to)
            return "+"
        }
        val values = ContentValues().apply {
            put(MediaStore.MediaColumns.DISPLAY_NAME, file.name)
            put(MediaStore.MediaColumns.MIME_TYPE, mime)
            put(MediaStore.MediaColumns.RELATIVE_PATH, Environment.DIRECTORY_DOWNLOADS)
            put(MediaStore.MediaColumns.IS_PENDING, 1)
        }
        val resolver = activity.contentResolver
        val uri = resolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values) ?: return "-That did not work."
        try {
            val out = resolver.openOutputStream(uri) ?: throw java.io.IOException()
            out.use { o -> file.inputStream().use { it.copyTo(o) } }
        } catch (e: Exception) {
            // Nothing half written stays behind.
            resolver.delete(uri, null, null)
            throw e
        }
        resolver.update(uri, ContentValues().apply { put(MediaStore.MediaColumns.IS_PENDING, 0) }, null, null)
        return "+"
    }
}
