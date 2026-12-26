package PKG

import android.app.Activity
import android.graphics.pdf.PdfRenderer
import android.net.Uri
import android.os.Build
import android.os.ParcelFileDescriptor
import android.print.PrintAttributes
import android.print.PrintManager
import android.webkit.WebView
import android.webkit.WebViewClient
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

/** Paper in both directions: a page for the printer or a PDF, and the words in a PDF. */
object PilotPaper {
    /** Held while it prints: the system asks it for its pages. */
    private var page: WebView? = null

    /** Opens Android's own printing, where "Save as PDF" is one of the printers. */
    fun print(activity: Activity, name: String, html: String) {
        activity.runOnUiThread {
            val view = WebView(activity)
            page = view
            // The page is only looked at: nothing in it may run or reach anything.
            view.settings.javaScriptEnabled = false
            view.settings.blockNetworkLoads = true
            view.settings.allowFileAccess = false
            view.webViewClient = object : WebViewClient() {
                override fun onPageFinished(v: WebView, url: String?) {
                    try {
                        activity.getSystemService(PrintManager::class.java).print(
                            name, v.createPrintDocumentAdapter(name),
                            PrintAttributes.Builder().setMediaSize(PrintAttributes.MediaSize.ISO_A4).build()
                        )
                    } catch (e: Exception) {
                    }
                }
            }
            view.loadDataWithBaseURL(null, html, "text/html", "utf-8", null)
        }
    }

    /**
     * The words on each page. Android's reader can do that since version 15, and on older ones with
     * updated system parts under another name; both are called by name, as the app is built for more.
     */
    fun words(path: String): JSONObject {
        val pages = JSONArray()
        ParcelFileDescriptor.open(File(path), ParcelFileDescriptor.MODE_READ_ONLY).use { file ->
            if (Build.VERSION.SDK_INT >= 35) {
                PdfRenderer(file).use { pdf ->
                    for (i in 0 until pdf.pageCount) pdf.openPage(i).use { pages.put(textOf(it)) }
                }
            } else if (Build.VERSION.SDK_INT >= 30) {
                val kind = try {
                    Class.forName("android.graphics.pdf.PdfRendererPreV")
                } catch (e: ClassNotFoundException) {
                    throw PilotFail("this phone cannot read the words of a PDF")
                }
                val pdf = kind.getConstructor(ParcelFileDescriptor::class.java).newInstance(file)
                try {
                    val count = kind.getMethod("getPageCount").invoke(pdf) as Int
                    val open = kind.getMethod("openPage", Int::class.javaPrimitiveType)
                    for (i in 0 until count) {
                        val page = open.invoke(pdf, i)!!
                        pages.put(textOf(page))
                        (page as AutoCloseable).close()
                    }
                } finally {
                    (pdf as AutoCloseable).close()
                }
            } else {
                throw PilotFail("this phone cannot read the words of a PDF")
            }
        }
        return JSONObject().put("pages", pages)
    }

    private fun textOf(page: Any): String {
        val parts = page.javaClass.getMethod("getTextContents").invoke(page) as List<*>
        return parts.filterNotNull().joinToString("\n") { it.javaClass.getMethod("getText").invoke(it) as String }
    }

    /** Copies what was picked into the app, and tells where each lies. Not for the main thread. */
    fun take(activity: Activity, picked: List<Uri>): JSONArray {
        val home = File(activity.filesDir, "incoming")
        // What was sent long ago is in the chat; its copy is of no use.
        home.listFiles()?.forEach { if (System.currentTimeMillis() - it.lastModified() > DAY) it.deleteRecursively() }
        val out = JSONArray()
        picked.take(MOST).forEach { uri ->
            var name = "file"
            var size = 0L
            activity.contentResolver.query(uri, null, null, null, null)?.use { c ->
                val n = c.getColumnIndex(android.provider.OpenableColumns.DISPLAY_NAME)
                val s = c.getColumnIndex(android.provider.OpenableColumns.SIZE)
                if (c.moveToFirst()) {
                    if (n >= 0) name = c.getString(n) ?: name
                    if (s >= 0) size = c.getLong(s)
                }
            }
            val one = JSONObject().put("name", name)
            if (size > LARGE) {
                out.put(one.put("error", "larger than 50 MB"))
                return@forEach
            }
            val dir = File(home, java.util.UUID.randomUUID().toString())
            dir.mkdirs()
            // A name given by another app must not lead anywhere else.
            val file = File(dir, name.replace(Regex("[/\\\\\\u0000-\\u001f]"), "_").trimStart('.').ifEmpty { "file" })
            try {
                activity.contentResolver.openInputStream(uri)!!.use { from -> file.outputStream().use { from.copyTo(it) } }
                out.put(one.put("path", file.path))
            } catch (e: Exception) {
                out.put(one.put("error", "could not be opened"))
            }
        }
        return out
    }

    private const val DAY = 24 * 60 * 60 * 1000L
    private const val LARGE = 50L * 1024 * 1024
    private const val MOST = 10
}
