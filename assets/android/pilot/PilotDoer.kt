package PKG

import android.accessibilityservice.AccessibilityService
import android.accessibilityservice.GestureDescription
import android.content.ClipData
import android.content.ClipboardManager
import android.graphics.Path
import android.graphics.Point
import android.graphics.Rect
import android.os.Build
import android.os.Bundle
import android.os.SystemClock
import android.view.accessibility.AccessibilityNodeInfo
import android.view.accessibility.AccessibilityNodeInfo.AccessibilityAction
import android.view.accessibility.AccessibilityWindowInfo
import org.json.JSONObject
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/** Everything done with a finger or a key: taps, typing, scrolling, the system buttons. */
object PilotDoer {
    fun act(d: JSONObject): String {
        return when (val what = d.getString("do")) {
            "tap" -> press(d, false)
            "hold" -> press(d, true)
            "type" -> type(d)
            "enter" -> enter()
            "key" -> key(d.getString("name"))
            "scroll" -> scroll(d)
            "swipe" -> swipe(d)
            "shutter" -> shutter()
            "copy" -> { copy(d.getString("text")); "copied" }
            "brightness", "rotate", "ringer", "dnd", "contact", "way", "map", "share", "sweep" -> PilotDevice.act(what, d)
            else -> PilotIntents.act(what, d)
        }
    }

    private fun unlocked() {
        if (Pilot.locked()) throw PilotFail("the phone is locked")
    }

    /** The element a number stands for, if it is still the same one. */
    private fun live(n: Int): PilotReader.Ref {
        val ref = PilotReader.ref(n)
        if (!ref.node.refresh()) return again(ref)
        // Lists reuse their rows: the same node may show something else by now.
        val changed = when {
            ref.node.isEditable || ref.node.isCheckable -> false
            ref.own.isNotEmpty() -> PilotReader.ownText(ref.node) != ref.own
            ref.inner.isNotEmpty() -> find(ref.node, 0, { PilotReader.ownText(it) == ref.inner }, Budget(200)) == null
            else -> false
        }
        return if (changed) again(ref) else ref
    }

    /** Lists that play or load draw their rows anew all the time; the same row is looked up again. */
    private fun again(old: PilotReader.Ref): PilotReader.Ref {
        if (old.own.isEmpty()) throw PilotFail("stale")
        val kind = old.node.className?.toString()
        val now = matching { it.className?.toString() == kind && PilotReader.ownText(it) == old.own }
        return PilotReader.Ref(now.singleOrNull() ?: throw PilotFail("stale"), old.own, old.inner)
    }

    private fun box(node: AccessibilityNodeInfo): Rect {
        val box = Rect()
        node.getBoundsInScreen(box)
        val screen = PilotOverlay.screenSize()
        if (!box.intersect(0, 0, screen.x, screen.y)) box.setEmpty()
        return box
    }

    private fun press(d: JSONObject, long: Boolean): String {
        Pilot.needService()
        val done = if (long) "held" else "tapped"
        if (!d.has("n")) {
            val x = d.getInt("x")
            val y = d.getInt("y")
            val screen = PilotOverlay.screenSize()
            if (x < 0 || y < 0 || x >= screen.x || y >= screen.y) throw PilotFail("that point is not on the screen")
            // What was meant has moved once the keyboard is gone, so it is looked at again.
            if (uncovered(x, y)) throw PilotFail("stale")
            gesture(x, y, x, y, if (long) 700L else 60L)
            return "$done at $x, $y"
        }
        val ref = live(d.getInt("n"))
        if (!ref.node.isEnabled) throw PilotFail("that element is disabled")
        val box = box(ref.node)
        if (box.isEmpty) throw PilotFail("stale")
        val action = if (long) AccessibilityNodeInfo.ACTION_LONG_CLICK else AccessibilityNodeInfo.ACTION_CLICK
        var target: AccessibilityNodeInfo? = ref.node
        val screen = PilotOverlay.screenSize()
        var steps = 0
        while (target != null && steps < 5) {
            if (if (long) target.isLongClickable else target.isClickable) break
            target = target.parent
            steps++
        }
        // A parent as large as the page is not the row that was meant.
        val near = target != null && steps < 5 &&
            (steps == 0 || box(target).let { it.width().toLong() * it.height() < screen.x.toLong() * screen.y / 2 })
        if (near && target?.performAction(action) == true) {
            Pilot.main.post { PilotOverlay.ring(Point(box.centerX(), box.centerY())) }
        } else {
            val at = if (uncovered(box.centerX(), box.centerY())) box(live(d.getInt("n")).node) else box
            if (at.isEmpty) throw PilotFail("stale")
            gesture(at.centerX(), at.centerY(), at.centerX(), at.centerY(), if (long) 700L else 60L)
        }
        return (done + " " + ref.own.ifEmpty { ref.inner }.take(60)).trim()
    }

    /** True when the keyboard lay over this point and was closed. */
    private fun uncovered(x: Int, y: Int): Boolean {
        val service = Pilot.needService()
        val keyboard = service.windows.firstOrNull { it.type == AccessibilityWindowInfo.TYPE_INPUT_METHOD } ?: return false
        val area = Rect()
        keyboard.getBoundsInScreen(area)
        if (!area.contains(x, y)) return false
        service.performGlobalAction(AccessibilityService.GLOBAL_ACTION_BACK)
        Thread.sleep(450)
        return true
    }

    fun gesture(x1: Int, y1: Int, x2: Int, y2: Int, ms: Long) {
        val service = Pilot.needService()
        val path = Path()
        path.moveTo(x1.toFloat(), y1.toFloat())
        if (x1 != x2 || y1 != y2) path.lineTo(x2.toFloat(), y2.toFloat())
        val gesture = GestureDescription.Builder()
            .addStroke(GestureDescription.StrokeDescription(path, 0, ms))
            .build()
        val area = Rect(minOf(x1, x2), minOf(y1, y2), maxOf(x1, x2) + 1, maxOf(y1, y2) + 1)
        val ok = PilotOverlay.aside(area, Point(x1, y1)) {
            val done = CountDownLatch(1)
            var completed = false
            val sent = service.dispatchGesture(gesture, object : AccessibilityService.GestureResultCallback() {
                override fun onCompleted(description: GestureDescription?) {
                    completed = true
                    done.countDown()
                }

                override fun onCancelled(description: GestureDescription?) {
                    done.countDown()
                }
            }, null)
            sent && done.await(ms + 3000, TimeUnit.MILLISECONDS) && completed
        }
        if (!ok) throw PilotFail("the touch did not go through")
    }

    private fun swipe(d: JSONObject): String {
        Pilot.needService()
        val screen = PilotOverlay.screenSize()
        fun x(name: String) = d.getInt(name).coerceIn(0, screen.x - 1)
        fun y(name: String) = d.getInt(name).coerceIn(0, screen.y - 1)
        gesture(x("x1"), y("y1"), x("x2"), y("y2"), d.optLong("ms", 300).coerceIn(50L, 5000L))
        return "swiped"
    }

    private fun focused(): AccessibilityNodeInfo? {
        val service = Pilot.needService()
        for (root in PilotReader.roots(service)) {
            val node = root.findFocus(AccessibilityNodeInfo.FOCUS_INPUT)
            if (node != null && node.isEditable) return node
        }
        return service.findFocus(AccessibilityNodeInfo.FOCUS_INPUT)?.takeIf { it.isEditable }
    }

    /** How far a search may go, so an app that answers slowly cannot hold us up. */
    private class Budget(private var nodes: Int) {
        private val end = SystemClock.uptimeMillis() + 1500
        fun spend() = nodes-- > 0 && SystemClock.uptimeMillis() < end
    }

    private fun find(node: AccessibilityNodeInfo, depth: Int, wanted: (AccessibilityNodeInfo) -> Boolean, left: Budget): AccessibilityNodeInfo? {
        if (depth > 60 || !left.spend()) return null
        if (node.isVisibleToUser && wanted(node)) return node
        for (i in 0 until node.childCount) {
            val child = node.getChild(i) ?: continue
            find(child, depth + 1, wanted, left)?.let { return it }
        }
        return null
    }

    private fun all(node: AccessibilityNodeInfo, depth: Int, wanted: (AccessibilityNodeInfo) -> Boolean, out: MutableList<AccessibilityNodeInfo>, left: Budget) {
        if (depth > 60 || !left.spend()) return
        if (node.isVisibleToUser && wanted(node)) out.add(node)
        for (i in 0 until node.childCount) {
            val child = node.getChild(i) ?: continue
            all(child, depth + 1, wanted, out, left)
        }
    }

    fun matching(wanted: (AccessibilityNodeInfo) -> Boolean): List<AccessibilityNodeInfo> {
        val out = ArrayList<AccessibilityNodeInfo>()
        val left = Budget(3000)
        PilotReader.roots(Pilot.needService()).forEach { all(it, 0, wanted, out, left) }
        return out
    }

    private fun type(d: JSONObject): String {
        unlocked()
        val text = d.getString("text")
        var field: AccessibilityNodeInfo? = null
        if (d.has("n")) {
            val ref = live(d.getInt("n"))
            field = find(ref.node, 0, { it.isEditable }, Budget(200))
            if (field == null) {
                // A search bar that is only a button until it is tapped.
                press(JSONObject().put("n", d.getInt("n")), false)
                Thread.sleep(500)
                field = focused()
            }
        } else {
            field = focused() ?: matching { it.isEditable }.singleOrNull()
        }
        if (field == null) throw PilotFail("there is no text field to type in")
        if (field.isPassword) throw PilotFail("secret")
        typedIn = field
        // Enter goes to the field that has the cursor.
        if (!field.isFocused) field.performAction(AccessibilityNodeInfo.ACTION_FOCUS)
        val value = Bundle()
        value.putCharSequence(AccessibilityNodeInfo.ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE, text)
        if (field.performAction(AccessibilityNodeInfo.ACTION_SET_TEXT, value)) return "typed the text"
        // Some fields, mostly in web pages, only take a paste.
        field.performAction(AccessibilityNodeInfo.ACTION_FOCUS)
        field.performAction(AccessibilityNodeInfo.ACTION_CLICK)
        copy(text)
        Thread.sleep(200)
        field.refresh()
        val selection = Bundle()
        selection.putInt(AccessibilityNodeInfo.ACTION_ARGUMENT_SELECTION_START_INT, 0)
        selection.putInt(AccessibilityNodeInfo.ACTION_ARGUMENT_SELECTION_END_INT, field.text?.length ?: 0)
        field.performAction(AccessibilityNodeInfo.ACTION_SET_SELECTION, selection)
        if (!field.performAction(AccessibilityNodeInfo.ACTION_PASTE)) throw PilotFail("that field does not take text")
        return "pasted the text"
    }

    /** The field typed into last, for apps that never give it the cursor. */
    @Volatile private var typedIn: AccessibilityNodeInfo? = null

    private fun sent(field: AccessibilityNodeInfo?) = Build.VERSION.SDK_INT >= 30 && field != null &&
        field.performAction(AccessibilityAction.ACTION_IME_ENTER.id)

    private fun enter(): String {
        unlocked()
        val service = Pilot.needService()
        val last = typedIn?.takeIf { it.refresh() && it.isVisibleToUser && it.isEditable }
        if (sent(focused() ?: last)) return "pressed enter"
        if (last != null && last.performAction(AccessibilityNodeInfo.ACTION_CLICK)) {
            // A field takes enter only once the keyboard is connected to it.
            Thread.sleep(600)
            if (sent(focused())) return "pressed enter"
        }
        // The keyboard's own key does what the field asks for: search, send, go or done.
        val names = Regex("^(enter|return|search|send|go|done|next)( key)?$", RegexOption.IGNORE_CASE)
        val keyboard = service.windows.firstOrNull { it.type == AccessibilityWindowInfo.TYPE_INPUT_METHOD }?.root
        val key = keyboard?.let { root ->
            find(root, 0, { names.matches(it.contentDescription?.toString().orEmpty().trim()) }, Budget(400))
        } ?: throw PilotFail("enter cannot be pressed here; tap the button on the screen")
        val box = box(key)
        gesture(box.centerX(), box.centerY(), box.centerX(), box.centerY(), 60)
        return "pressed enter"
    }

    fun key(name: String): String {
        val service = Pilot.needService()
        val action = when (name) {
            "back" -> AccessibilityService.GLOBAL_ACTION_BACK
            "home" -> AccessibilityService.GLOBAL_ACTION_HOME
            "recents" -> AccessibilityService.GLOBAL_ACTION_RECENTS
            "notifications" -> AccessibilityService.GLOBAL_ACTION_NOTIFICATIONS
            "quick" -> AccessibilityService.GLOBAL_ACTION_QUICK_SETTINGS
            // Lock and screenshot came with Android 9.
            "lock" -> if (Build.VERSION.SDK_INT >= 28) AccessibilityService.GLOBAL_ACTION_LOCK_SCREEN else 0
            "screenshot" -> if (Build.VERSION.SDK_INT >= 28) AccessibilityService.GLOBAL_ACTION_TAKE_SCREENSHOT else 0
            else -> throw PilotFail("there is no key called $name")
        }
        if (action == 0) throw PilotFail("not available on this Android version")
        val done = if (name == "screenshot") {
            PilotOverlay.hidden {
                val sent = service.performGlobalAction(action)
                // The phone takes its picture a little later.
                Thread.sleep(700)
                sent
            }
        } else {
            service.performGlobalAction(action)
        }
        if (!done) throw PilotFail("the phone did not do it")
        return "pressed $name"
    }

    private fun scroll(d: JSONObject): String {
        unlocked()
        Pilot.needService()
        val dir = d.getString("dir")
        val (directed, plain) = when (dir) {
            "down" -> AccessibilityAction.ACTION_SCROLL_DOWN to AccessibilityNodeInfo.ACTION_SCROLL_FORWARD
            "up" -> AccessibilityAction.ACTION_SCROLL_UP to AccessibilityNodeInfo.ACTION_SCROLL_BACKWARD
            "right" -> AccessibilityAction.ACTION_SCROLL_RIGHT to AccessibilityNodeInfo.ACTION_SCROLL_FORWARD
            "left" -> AccessibilityAction.ACTION_SCROLL_LEFT to AccessibilityNodeInfo.ACTION_SCROLL_BACKWARD
            else -> throw PilotFail("there is no direction called $dir")
        }
        val upright = dir == "down" || dir == "up"
        val screen = PilotOverlay.screenSize()
        var node: AccessibilityNodeInfo? = null
        var area = Rect(0, 0, screen.x, screen.y)
        if (d.has("n")) {
            val ref = live(d.getInt("n"))
            node = ref.node
            while (node != null && !node.isScrollable) node = node.parent
            area = box(node ?: ref.node)
        } else {
            val lists = matching { it.isScrollable }.sortedByDescending { box(it).let { b -> b.width().toLong() * b.height() } }
            node = lists.firstOrNull { it.actionList.contains(directed) } ?: lists.firstOrNull()
            node?.let { area = box(it) }
        }
        if (node != null) {
            val kind = node.className?.toString().orEmpty()
            val sideways = kind.contains("Horizontal") || kind.contains("ViewPager")
            val ok = when {
                node.actionList.contains(directed) -> node.performAction(directed.id)
                upright != sideways -> node.performAction(plain)
                else -> false
            }
            if (ok) return "scrolled $dir"
        }
        if (area.isEmpty) area = Rect(0, 0, screen.x, screen.y)
        val x = area.centerX()
        val y = area.centerY()
        val dx = area.width() * 3 / 10
        val dy = area.height() * 3 / 10
        // To see what is further down the finger moves up.
        when (dir) {
            "down" -> gesture(x, y + dy, x, y - dy, 350)
            "up" -> gesture(x, y - dy, x, y + dy, 350)
            "right" -> gesture(x + dx, y, x - dx, y, 300)
            else -> gesture(x - dx, y, x + dx, y, 300)
        }
        return "swiped $dir"
    }

    private fun shutter(): String {
        unlocked()
        val service = Pilot.needService()
        val front = service.rootInActiveWindow?.packageName?.toString().orEmpty()
        // Only in a camera: elsewhere a "capture" button may mean something else.
        if (!front.contains("camera", ignoreCase = true)) throw PilotFail("the camera is not open")
        val id = Regex("shutter|capture_button|take_picture|record_button", RegexOption.IGNORE_CASE)
        val label = Regex("shutter|take (picture|photo)|capture|(start|stop) recording|record video", RegexOption.IGNORE_CASE)
        val button = matching { it.isClickable && id.containsMatchIn(it.viewIdResourceName.orEmpty()) }.firstOrNull()
            ?: matching { it.isClickable && label.containsMatchIn(it.contentDescription?.toString().orEmpty()) }.firstOrNull()
            ?: throw PilotFail("no shutter button found")
        if (!button.performAction(AccessibilityNodeInfo.ACTION_CLICK)) {
            val box = box(button)
            gesture(box.centerX(), box.centerY(), box.centerX(), box.centerY(), 60)
        }
        return "pressed the shutter button"
    }

    private fun copy(text: String) {
        Pilot.onMain {
            val clipboard = (PilotService.instance ?: Pilot.app).getSystemService(ClipboardManager::class.java)
            clipboard.setPrimaryClip(ClipData.newPlainText("Aureo", text))
        } ?: throw PilotFail("the text could not be copied")
    }
}
