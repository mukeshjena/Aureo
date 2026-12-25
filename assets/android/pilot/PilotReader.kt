package PKG

import android.graphics.Rect
import android.os.Build
import android.os.SystemClock
import android.view.View
import android.view.accessibility.AccessibilityNodeInfo
import android.view.accessibility.AccessibilityWindowInfo
import org.json.JSONArray
import org.json.JSONObject

/** Turns the windows on screen into the short numbered list the brain reads. */
object PilotReader {
    private const val MOST_ITEMS = 120
    private const val MOST_NODES = 4000
    private const val DEEPEST = 60
    private const val LONGEST_TEXT = 160
    private const val TIME_MS = 700L

    /** What a number stood for at the last look. */
    class Ref(val node: AccessibilityNodeInfo, val own: String, val inner: String)

    private class Item(val node: AccessibilityNodeInfo, val box: Rect, val own: String) {
        val absorbed = StringBuilder()
        /** The first text taken over from a child. */
        var inner = ""
        var role = "text"
        var state: String? = null
        var secret = false
        val does = ArrayList<String>(2)
        fun text(): String = own.ifEmpty { absorbed.toString() }
    }

    @Volatile
    private var refs: List<Ref> = emptyList()

    fun ref(n: Int): Ref =
        refs.getOrNull(n - 1) ?: throw PilotFail("stale")

    fun forget() {
        refs = emptyList()
    }

    /** The windows a person can see and use, the front one first; ours and the keyboard left out. */
    fun roots(service: PilotService): List<AccessibilityNodeInfo> {
        val screen = PilotOverlay.screenSize()
        val windows = try {
            service.windows.sortedByDescending { it.layer }
        } catch (e: Exception) {
            emptyList()
        }
        val roots = ArrayList<AccessibilityNodeInfo>()
        for (w in windows) {
            if (w.type == AccessibilityWindowInfo.TYPE_INPUT_METHOD ||
                w.type == AccessibilityWindowInfo.TYPE_ACCESSIBILITY_OVERLAY ||
                w.type == AccessibilityWindowInfo.TYPE_SPLIT_SCREEN_DIVIDER) continue
            if (w.type == AccessibilityWindowInfo.TYPE_SYSTEM) {
                // The status and gesture bars are thin; the notification panel and dialogs are not.
                val box = Rect()
                w.getBoundsInScreen(box)
                if (box.height() < screen.y / 4 || box.width() < screen.x / 4) continue
            }
            w.root?.let { roots.add(it) }
        }
        if (roots.isEmpty()) service.rootInActiveWindow?.let { roots.add(it) }
        return roots
    }

    fun screen(): JSONObject {
        val service = Pilot.needService()
        if (Build.VERSION.SDK_INT >= 33) service.clearCache()
        val size = PilotOverlay.screenSize()
        val whole = Rect(0, 0, size.x, size.y)
        val deadline = SystemClock.uptimeMillis() + TIME_MS
        val roots = roots(service)
        val rtl = service.resources.configuration.layoutDirection == View.LAYOUT_DIRECTION_RTL
        val row = PilotOverlay.dp(16f).coerceAtLeast(1)
        val walk = Walk(whole, deadline)
        val items = ArrayList<Item>()
        for (root in roots) {
            if (items.size >= MOST_ITEMS) break
            val found = ArrayList<Item>()
            walk.node(root, null, 0, found)
            found.sortWith(compareBy<Item>({ it.box.centerY() / row }, { if (rtl) -it.box.right else it.box.left }))
            items.addAll(found.filter { it.text().isNotEmpty() || it.does.isNotEmpty() || it.role == "image" })
        }
        val shown = items.take(MOST_ITEMS)
        refs = shown.map { Ref(it.node, it.own, it.inner) }
        val list = JSONArray()
        shown.forEachIndexed { i, item ->
            val o = JSONObject().put("n", i + 1).put("role", item.role)
                .put("text", item.text().take(LONGEST_TEXT))
                .put("box", JSONArray().put(item.box.left).put(item.box.top).put(item.box.right).put(item.box.bottom))
                .put("does", JSONArray(item.does))
            item.state?.let { o.put("state", it) }
            if (item.secret) o.put("secret", true)
            list.put(o)
        }
        // A finger on our bubble makes our own window the active one for a moment.
        val active = service.rootInActiveWindow
            ?.takeUnless { it.window?.type == AccessibilityWindowInfo.TYPE_ACCESSIBILITY_OVERLAY }
        val front = (active ?: roots.firstOrNull())?.packageName?.toString().orEmpty()
        return JSONObject()
            .put("app", label(front))
            .put("package", front)
            .put("w", size.x)
            .put("h", size.y)
            .put("keyboard", service.keyboardOpen)
            .put("locked", Pilot.locked())
            .put("sound", Pilot.app.getSystemService(android.media.AudioManager::class.java).isMusicActive)
            .put("items", list)
    }

    /** All text of what is open, also what the app keeps ready further down. No passwords. */
    fun words(max: Int): JSONObject {
        val service = Pilot.needService()
        if (Build.VERSION.SDK_INT >= 33) service.clearCache()
        val end = SystemClock.uptimeMillis() + 2_500L
        val out = StringBuilder()
        var last = ""
        var left = MOST_NODES * 2
        fun walk(node: AccessibilityNodeInfo, depth: Int) {
            if (depth > DEEPEST || left-- <= 0 || out.length >= max || SystemClock.uptimeMillis() > end) return
            if (!node.isPassword) {
                val shown = Build.VERSION.SDK_INT >= 26 && node.isShowingHintText
                val said = (if (shown) null else node.text) ?: node.contentDescription
                val text = said?.take(4_000)?.toString()?.replace(Regex("[ \\t]+"), " ")?.trim().orEmpty()
                // A row often repeats what its own label says.
                if (text.isNotEmpty() && text != last) {
                    out.append(text).append('\n')
                    last = text
                }
            }
            for (i in 0 until node.childCount) node.getChild(i)?.let { walk(it, depth + 1) }
        }
        roots(service).forEach { walk(it, 0) }
        return JSONObject().put("text", out.toString().take(max))
    }

    private fun label(pkg: String): String = try {
        val pm = Pilot.app.packageManager
        pm.getApplicationLabel(pm.getApplicationInfo(pkg, 0)).toString()
    } catch (e: Exception) {
        pkg.substringAfterLast('.')
    }

    private fun clean(value: CharSequence?): String {
        if (value == null) return ""
        val s = value.take(400).toString().replace(Regex("\\s+"), " ").trim()
        return s.take(LONGEST_TEXT)
    }

    /** What the node says itself. A password is never read. */
    fun ownText(node: AccessibilityNodeInfo): String {
        val hint = if (Build.VERSION.SDK_INT >= 26) node.hintText else null
        val showingHint = Build.VERSION.SDK_INT >= 26 && node.isShowingHintText
        val text = if (node.isPassword || showingHint) null else node.text
        return clean(text).ifEmpty { clean(node.contentDescription) }.ifEmpty { clean(hint) }
    }

    private class Walk(val screen: Rect, val deadline: Long) {
        private var seen = 0
        // A clickable thing this large is a page, not a button; it must not swallow the texts.
        private val largest = screen.width().toLong() * screen.height() * 35 / 100

        fun node(node: AccessibilityNodeInfo, into: Item?, depth: Int, out: MutableList<Item>) {
            if (depth > DEEPEST || seen >= MOST_NODES || SystemClock.uptimeMillis() > deadline) return
            seen++
            val box = Rect()
            node.getBoundsInScreen(box)
            val onScreen = box.intersect(screen) && !box.isEmpty
            val visible = node.isVisibleToUser
            // Pages kept beside the screen would use up the time.
            if (!visible && !onScreen && !box.isEmpty) return
            var owner = into
            if (visible && onScreen) {
                val own = ownText(node)
                val acts = node.isClickable || node.isLongClickable || node.isCheckable || node.isEditable
                if (acts || node.isScrollable) {
                    val item = item(node, box, own)
                    out.add(item)
                    val small = box.width().toLong() * box.height() <= largest
                    owner = if (acts && !node.isEditable && !node.isScrollable && small) item else null
                } else if (own.isNotEmpty()) {
                    if (into == null) {
                        out.add(item(node, box, own))
                    } else if (into.own.isEmpty()) {
                        if (!into.absorbed.contains(own) && into.absorbed.length < LONGEST_TEXT) {
                            if (into.absorbed.isEmpty()) into.inner = own
                            if (into.absorbed.isNotEmpty()) into.absorbed.append(", ")
                            into.absorbed.append(own)
                        }
                    } else if (!into.own.contains(own)) {
                        out.add(item(node, box, own))
                    }
                } else if (into == null && isImage(node) && box.width() > PilotOverlay.dp(64f)) {
                    out.add(item(node, box, own))
                }
            }
            for (i in 0 until node.childCount) {
                val child = node.getChild(i) ?: continue
                node(child, owner, depth + 1, out)
            }
        }

        private fun isImage(node: AccessibilityNodeInfo) = node.className?.endsWith("ImageView") == true

        private fun item(node: AccessibilityNodeInfo, box: Rect, own: String): Item {
            val item = Item(node, Rect(box), own)
            val kind = node.className?.toString().orEmpty()
            val extras = node.extras
            val web = extras?.getCharSequence("AccessibilityNodeInfo.chromeRole")?.toString().orEmpty()
            item.role = when {
                node.isEditable -> "field"
                kind.contains("Switch") || kind.contains("Toggle") -> "switch"
                kind.contains("CheckBox") || kind.contains("RadioButton") || node.isCheckable -> "check"
                kind.contains("SeekBar") || kind.contains("Slider") -> "slider"
                kind.contains("Tab") && !kind.contains("Table") && node.isClickable -> "tab"
                web == "link" -> "link"
                kind.endsWith("Button") || web == "button" -> "button"
                node.isScrollable -> "list"
                isImage(node) -> "image"
                node.isClickable && node.collectionItemInfo != null -> "item"
                node.isClickable || node.isLongClickable -> "button"
                else -> "text"
            }
            item.secret = node.isPassword
            item.state = when {
                !node.isEnabled -> "disabled"
                node.isCheckable -> if (node.isChecked) "on" else "off"
                node.isSelected -> "selected"
                node.isFocused && node.isEditable -> "focused"
                else -> null
            }
            if (node.isClickable || node.isCheckable) item.does.add("tap")
            if (node.isLongClickable) item.does.add("hold")
            if (node.isEditable) item.does.add("type")
            if (node.isScrollable) item.does.add("scroll")
            return item
        }
    }
}
