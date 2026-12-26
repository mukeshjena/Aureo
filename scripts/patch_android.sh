#!/usr/bin/env bash
# Patches the dx-generated Android project: app label "Aureo" and the logo launcher icon.
set -euo pipefail
cd "$(dirname "$0")/.."
export PYTHONUTF8=1
python -c "" >/dev/null 2>&1 || python() { python3 "$@"; }
APP="$1"   # .../android/app
RES="$APP/app/src/main/res"
sed -i 's#<string name="app_name">[^<]*</string>#<string name="app_name">Aureo</string>#' "$RES/values/strings.xml"
python scripts/make_icons.py "$RES"
# Themed window background so there is no white/default flash before the UI paints.
mkdir -p "$RES/values-night"
cat > "$RES/values/styles.xml" <<'XML'
<resources>
    <style name="AppTheme" parent="@style/Theme.AppCompat.Light.NoActionBar">
        <item name="android:windowBackground">#FFFFFF</item>
        <item name="android:statusBarColor">@android:color/transparent</item>
        <item name="android:navigationBarColor">@android:color/transparent</item>
        <item name="android:windowLightStatusBar">true</item>
    </style>
</resources>
XML
cat > "$RES/values-night/styles.xml" <<'XML'
<resources>
    <style name="AppTheme" parent="@style/Theme.AppCompat.NoActionBar">
        <item name="android:windowBackground">#000000</item>
        <item name="android:statusBarColor">@android:color/transparent</item>
        <item name="android:navigationBarColor">@android:color/transparent</item>
    </style>
</resources>
XML

# Size: Material is unused (AppCompat + WebKit are enough); shrink resources in release.
GR="$1/app/build.gradle.kts"
sed -i '/com.google.android.material:material/d' "$GR"
# A higher number for each build. Launchers keep the name and place of an app until it changes.
sed -i -E "s/versionCode = [0-9]+/versionCode = $(( $(date +%s) / 60 ))/" "$GR"
grep -q shrinkResources "$GR" || sed -i 's/getByName("release") {/getByName("release") {\n            isShrinkResources = true/' "$GR"

WA=$(find "$1/app/src/main/kotlin" -name WryActivity.kt)
# Android can close the screen while a task keeps the app alive. Opening it again then needs a new process.
grep -q aureoDrawn "$WA" || python - "$WA" <<'PY'
import sys
p=sys.argv[1]; s=open(p,encoding='utf-8').read()
for old,new in [("        create(this)\n","        PilotCrash.watch(this)\n        if (aureoDrawn) { AureoEnd.again(this); return }\n        aureoDrawn = true\n        create(this)\n"),
                ("    companion object {\n","    companion object {\n        private var aureoDrawn = false\n\n")]:
    assert s.count(old)==1, old
    s=s.replace(old,new)
open(p,'w',encoding='utf-8').write(s)
PY

# Photo picking: the WebView file chooser is not surfaced on all devices, so use the system photo picker.
grep -q aureoPick "$WA" || python - "$WA" <<'PY'
import sys
p=sys.argv[1]; s=open(p,encoding='utf-8').read()
add = """
    private val aureoPick = registerForActivityResult(androidx.activity.result.contract.ActivityResultContracts.GetContent()) { uri ->
        if (uri == null) return@registerForActivityResult
        try {
            val bounds = android.graphics.BitmapFactory.Options().apply { inJustDecodeBounds = true }
            contentResolver.openInputStream(uri)?.use { android.graphics.BitmapFactory.decodeStream(it, null, bounds) }
            var sample = 1
            while (bounds.outWidth / sample > 2000 || bounds.outHeight / sample > 2000) sample *= 2
            val opts = android.graphics.BitmapFactory.Options().apply { inSampleSize = sample }
            val bmp = contentResolver.openInputStream(uri)?.use { android.graphics.BitmapFactory.decodeStream(it, null, opts) } ?: return@registerForActivityResult
            val exif = contentResolver.openInputStream(uri)?.use { android.media.ExifInterface(it) }
            val deg = when (exif?.getAttributeInt(android.media.ExifInterface.TAG_ORIENTATION, 1)) { 6 -> 90f; 3 -> 180f; 8 -> 270f; else -> 0f }
            val m = android.graphics.Matrix(); m.postRotate(deg)
            val rot = android.graphics.Bitmap.createBitmap(bmp, 0, 0, bmp.width, bmp.height, m, true)
            val out = java.io.ByteArrayOutputStream()
            rot.compress(android.graphics.Bitmap.CompressFormat.JPEG, 88, out)
            val b64 = android.util.Base64.encodeToString(out.toByteArray(), android.util.Base64.NO_WRAP)
            mWebView.evaluateJavascript("window.aureoPicked && window.aureoPicked('data:image/jpeg;base64," + b64 + "')", null)
        } catch (e: Exception) { }
    }

    fun pickImage() { runOnUiThread { aureoPick.launch("image/*") } }

    private val aureoPickFile = registerForActivityResult(androidx.activity.result.contract.ActivityResultContracts.GetMultipleContents()) { picked ->
        if (picked.isEmpty()) return@registerForActivityResult
        // Copying may take a while, for example out of a cloud.
        Thread {
            val list = try { PilotPaper.take(this, picked).toString() } catch (e: Exception) { "[]" }
            runOnUiThread { mWebView.evaluateJavascript("window.aureoFiles && window.aureoFiles(" + list + ")", null) }
        }.start()
    }

    fun pickFile() { runOnUiThread { aureoPickFile.launch("*/*") } }
"""
s=s.replace("    open fun onWebViewCreate(webView: WebView) { }", "    open fun onWebViewCreate(webView: WebView) { }\n"+add,1)
open(p,'w',encoding='utf-8').write(s)
PY

# Background notification: shown only when the activity is not resumed (needs POST_NOTIFICATIONS on 13+).
grep -q notifyDone "$WA" || python - "$WA" <<'PY'
import sys
p=sys.argv[1]; s=open(p,encoding='utf-8').read()
add = """
    fun askNotifyPermission() {
        if (android.os.Build.VERSION.SDK_INT >= 33 &&
            checkSelfPermission("android.permission.POST_NOTIFICATIONS") != android.content.pm.PackageManager.PERMISSION_GRANTED) {
            runOnUiThread { requestPermissions(arrayOf("android.permission.POST_NOTIFICATIONS"), 7) }
        }
    }

    fun notifyDone(title: String, text: String, go: String) {
        if (lifecycle.currentState.isAtLeast(androidx.lifecycle.Lifecycle.State.RESUMED)) return
        if (android.os.Build.VERSION.SDK_INT >= 33 &&
            checkSelfPermission("android.permission.POST_NOTIFICATIONS") != android.content.pm.PackageManager.PERMISSION_GRANTED) return
        val nm = getSystemService(android.app.NotificationManager::class.java)
        val open = android.content.Intent(this, javaClass).putExtra("go", go).addFlags(android.content.Intent.FLAG_ACTIVITY_SINGLE_TOP or android.content.Intent.FLAG_ACTIVITY_REORDER_TO_FRONT)
        val pi = android.app.PendingIntent.getActivity(this, 100 + (go.hashCode() and 0xffffff), open, android.app.PendingIntent.FLAG_IMMUTABLE or android.app.PendingIntent.FLAG_UPDATE_CURRENT)
        val n = PilotNotice.builder(this, "replies", "Replies", 3).setSmallIcon(com.aureo.ai.R.drawable.ic_stat_aureo).setContentTitle(title).setContentText(text).setStyle(android.app.Notification.BigTextStyle().bigText(text)).setContentIntent(pi).setAutoCancel(true).apply { PilotNotice.reply(this@WryActivity, go)?.let { addAction(it) } }.build()
        // One notice for each page: a second finished chat does not replace the first.
        nm.notify(go, 1, n)
    }

    private var target = ""

    /// The page a tapped notification belongs to, handed over once.
    fun aureoTarget(): String {
        val i = intent
        val old = i != null && (i.flags and android.content.Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY) != 0
        val go = if (target.isNotEmpty() || old) target else i?.getStringExtra("go") ?: ""
        target = ""
        i?.removeExtra("go")
        return go
    }

    override fun onNewIntent(intent: android.content.Intent) {
        super.onNewIntent(intent)
        val go = intent.getStringExtra("go") ?: return
        target = go
        if (::mWebView.isInitialized) mWebView.evaluateJavascript("window.dispatchEvent(new Event('aureogo'))", null)
    }
"""
s=s.replace("    open fun onWebViewCreate(webView: WebView) { }", "    open fun onWebViewCreate(webView: WebView) { }\n"+add,1)
open(p,'w',encoding='utf-8').write(s)
PY
# A notice about a chat or project goes once the person has that page in front of them.
grep -q aureoOnScreen "$WA" || python - "$WA" <<'PY'
import sys
p=sys.argv[1]; s=open(p,encoding='utf-8').read()
add = """
    private var aureoPage = ""
    private var aureoPageWatch = false

    private fun aureoPageSeen() {
        if (aureoPage.isNotEmpty() && lifecycle.currentState.isAtLeast(androidx.lifecycle.Lifecycle.State.RESUMED)) {
            getSystemService(android.app.NotificationManager::class.java).cancel(aureoPage, 1)
        }
    }

    fun aureoOnScreen(go: String) {
        runOnUiThread {
            aureoPage = go
            if (!aureoPageWatch) {
                aureoPageWatch = true
                lifecycle.addObserver(androidx.lifecycle.LifecycleEventObserver { _, e ->
                    if (e == androidx.lifecycle.Lifecycle.Event.ON_RESUME) window.decorView.post { aureoPageSeen() }
                })
            }
            aureoPageSeen()
        }
    }
"""
s=s.replace("    open fun onWebViewCreate(webView: WebView) { }", "    open fun onWebViewCreate(webView: WebView) { }\n"+add,1)
open(p,'w',encoding='utf-8').write(s)
PY
# Export and backup: Storage Access Framework save/open dialogs (no storage permission needed).
grep -q aureoSaveDoc "$WA" || python - "$WA" <<'PY'
import sys
p=sys.argv[1]; s=open(p,encoding='utf-8').read()
add = """
    private var aureoPendingSave: String = ""

    private val aureoSaveDoc = registerForActivityResult(androidx.activity.result.contract.ActivityResultContracts.StartActivityForResult()) { res ->
        var ok = false
        val uri = res.data?.data
        if (res.resultCode == android.app.Activity.RESULT_OK && uri != null) {
            try {
                contentResolver.openOutputStream(uri, "wt")?.use { it.write(aureoPendingSave.toByteArray(Charsets.UTF_8)) }
                ok = true
            } catch (e: Exception) { }
        }
        aureoPendingSave = ""
        mWebView.evaluateJavascript("window.aureoSaved && window.aureoSaved(" + ok + ")", null)
    }

    fun createDocument(name: String, content: String) {
        aureoPendingSave = content
        runOnUiThread {
            val i = android.content.Intent(android.content.Intent.ACTION_CREATE_DOCUMENT)
            i.addCategory(android.content.Intent.CATEGORY_OPENABLE)
            i.setType(if (name.endsWith(".json")) "application/json" else if (name.endsWith(".html")) "text/html" else "text/markdown")
            i.putExtra(android.content.Intent.EXTRA_TITLE, name)
            aureoSaveDoc.launch(i)
        }
    }

    private val aureoOpenDoc = registerForActivityResult(androidx.activity.result.contract.ActivityResultContracts.StartActivityForResult()) { res ->
        var text: String? = null
        val uri = res.data?.data
        if (res.resultCode == android.app.Activity.RESULT_OK && uri != null) {
            try {
                val limit = 33554432
                val buf = java.io.ByteArrayOutputStream()
                val chunk = ByteArray(65536)
                var total = 0
                var tooBig = false
                contentResolver.openInputStream(uri)?.use { input ->
                    while (true) {
                        val n = input.read(chunk)
                        if (n < 0) break
                        total += n
                        if (total > limit) { tooBig = true; break }
                        buf.write(chunk, 0, n)
                    }
                }
                if (!tooBig) text = String(buf.toByteArray(), Charsets.UTF_8)
            } catch (e: Exception) { }
        }
        val arg = if (text == null) "null" else org.json.JSONObject.quote(text)
        mWebView.evaluateJavascript("window.aureoRestore && window.aureoRestore(" + arg + ")", null)
    }

    fun openDocument() {
        runOnUiThread {
            val i = android.content.Intent(android.content.Intent.ACTION_OPEN_DOCUMENT)
            i.addCategory(android.content.Intent.CATEGORY_OPENABLE)
            i.setType("*/*")
            aureoOpenDoc.launch(i)
        }
    }
"""
s=s.replace("    open fun onWebViewCreate(webView: WebView) { }", "    open fun onWebViewCreate(webView: WebView) { }\n"+add,1)
open(p,'w',encoding='utf-8').write(s)
PY
# Foreground service: keeps the process running while a reply generates in the background.
RS="$(dirname "$WA")/ReplyService.kt"
python - "$WA" "$RS" <<'PY'
import sys,re
pkg=re.search(r'^package\s+([\w.]+)', open(sys.argv[1],encoding='utf-8').read(), re.M).group(1)
code = """package PKG

// Taking the app out of the recent apps ends everything it runs: programs, servers, downloads.
object AureoEnd {
    fun all(s: android.app.Service) {
        try {
            s.stopForeground(true)
            val nm = s.getSystemService(android.app.NotificationManager::class.java)
            nm.cancel(2)
            nm.cancel(3)
        } catch (e: Exception) {
        }
        s.stopSelf()
        kill()
    }

    // The app can be drawn only once per process, so a second start gets a new process.
    fun again(a: android.app.Activity) {
        a.packageManager.getLaunchIntentForPackage(a.packageName)?.component?.let {
            a.startActivity(android.content.Intent.makeRestartActivityTask(it))
        }
        kill()
    }

    private fun kill() {
        // Android only lets an app see and end its own programs.
        val me = android.os.Process.myPid()
        java.io.File("/proc").list()?.mapNotNull { it.toIntOrNull() }?.filter { it != me }
            ?.forEach { android.os.Process.killProcess(it) }
        android.os.Process.killProcess(me)
    }
}

class ReplyService : android.app.Service() {
    // Android ends the app when a foreground service is stopped before its start has arrived,
    // so a stop waits for every start that was asked for.
    companion object {
        private var asked = 0
        private var arrived = 0
        private var stop = false

        @Synchronized fun start(c: android.content.Context, title: String, go: String) {
            val i = android.content.Intent(c, ReplyService::class.java).putExtra("title", title).putExtra("go", go)
            if (android.os.Build.VERSION.SDK_INT >= 26) c.startForegroundService(i) else c.startService(i)
            stop = false
            asked++
        }

        @Synchronized fun end(c: android.content.Context) {
            stop = true
            if (arrived >= asked) c.stopService(android.content.Intent(c, ReplyService::class.java))
        }

        @Synchronized fun done(): Boolean {
            arrived++
            return stop && arrived >= asked
        }
    }

    private var lock: android.os.PowerManager.WakeLock? = null

    override fun onBind(intent: android.content.Intent?): android.os.IBinder? = null

    override fun onTaskRemoved(rootIntent: android.content.Intent?) = AureoEnd.all(this)

    override fun onStartCommand(intent: android.content.Intent?, flags: Int, startId: Int): Int {
        val title = intent?.getStringExtra("title") ?: "Generating reply"
        val open = packageManager.getLaunchIntentForPackage(packageName)?.let {
            it.putExtra("go", intent?.getStringExtra("go") ?: "")
            android.app.PendingIntent.getActivity(this, 2, it, android.app.PendingIntent.FLAG_IMMUTABLE or android.app.PendingIntent.FLAG_UPDATE_CURRENT)
        }
        val n = PilotNotice.builder(this, "running", "Running", 2).setSmallIcon(com.aureo.ai.R.drawable.ic_stat_aureo).setContentTitle(title).setOngoing(true).setContentIntent(open).addAction(PilotNotice.stop(this, intent?.getStringExtra("go") ?: "")).build()
        if (android.os.Build.VERSION.SDK_INT >= 29) {
            startForeground(2, n, android.content.pm.ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC)
        } else {
            startForeground(2, n)
        }
        if (done()) {
            stopSelf()
            return START_NOT_STICKY
        }
        // Keeps the CPU awake with the screen off; released as soon as the work ends.
        if (lock?.isHeld != true) {
            lock = getSystemService(android.os.PowerManager::class.java).newWakeLock(android.os.PowerManager.PARTIAL_WAKE_LOCK, "aureo:work")
            lock?.acquire(3 * 60 * 60 * 1000L)
        }
        return START_NOT_STICKY
    }

    override fun onDestroy() {
        if (lock?.isHeld == true) lock?.release()
        try {
            stopForeground(true)
            getSystemService(android.app.NotificationManager::class.java).cancel(2)
        } catch (e: Exception) {
        }
        super.onDestroy()
    }
}
""".replace("PKG", pkg)
open(sys.argv[2],'w',encoding='utf-8').write(code)
PY
grep -q startReplyService "$WA" || python - "$WA" <<'PY'
import sys
p=sys.argv[1]; s=open(p,encoding='utf-8').read()
add = """
    fun startReplyService(title: String, go: String) {
        try {
            ReplyService.start(this, title, go)
        } catch (e: Exception) {
        }
    }

    fun stopReplyService() {
        try {
            ReplyService.end(this)
        } catch (e: Exception) {
        }
    }
"""
s=s.replace("    open fun onWebViewCreate(webView: WebView) { }", "    open fun onWebViewCreate(webView: WebView) { }\n"+add,1)
open(p,'w',encoding='utf-8').write(s)
PY
# Share, through the system's own sheet. Speech is added by patch_voice.py.
grep -q 'fun shareText' "$WA" || python - "$WA" <<'PY'
import sys
p=sys.argv[1]; s=open(p,encoding='utf-8').read()
add = """
    fun shareText(text: String) {
        runOnUiThread {
            val i = android.content.Intent(android.content.Intent.ACTION_SEND)
            i.setType("text/plain")
            i.putExtra(android.content.Intent.EXTRA_TEXT, text)
            startActivity(android.content.Intent.createChooser(i, null))
        }
    }
"""
s=s.replace("    open fun onWebViewCreate(webView: WebView) { }", "    open fun onWebViewCreate(webView: WebView) { }\n"+add,1)
open(p,'w',encoding='utf-8').write(s)
PY
# Voice conversation (in-app recogniser; the speech comes from patch_voice.py) and saving pictures.
grep -q aureoListen "$WA" || python - "$WA" <<'PY'
import sys
p=sys.argv[1]; s=open(p,encoding='utf-8').read()
add = """
    private var aureoListen: android.speech.SpeechRecognizer? = null

    private fun aureoJs(code: String) { runOnUiThread { mWebView.evaluateJavascript(code, null) } }

    fun listenVoice() {
        runOnUiThread {
            if (checkSelfPermission("android.permission.RECORD_AUDIO") != android.content.pm.PackageManager.PERMISSION_GRANTED) {
                requestPermissions(arrayOf("android.permission.RECORD_AUDIO"), 8)
                aureoAwaitMic(aureoMicWait, 0)
                return@runOnUiThread
            }
            // One recogniser is kept: creating a new one for each round makes it fail at once.
            val r = aureoListen ?: android.speech.SpeechRecognizer.createSpeechRecognizer(this).also { aureoListen = it }
            aureoTurn += 1
            val turn = aureoTurn
            var partial = ""
            r.cancel()
            r.setRecognitionListener(object : android.speech.RecognitionListener {
                override fun onResults(results: android.os.Bundle?) {
                    if (turn != aureoTurn) return
                    val said = results?.getStringArrayList(android.speech.SpeechRecognizer.RESULTS_RECOGNITION)?.firstOrNull()?.ifBlank { null } ?: partial
                    if (said.isBlank()) aureoJs("window.aureoIdle && window.aureoIdle()")
                    else aureoJs("window.aureoHeard && window.aureoHeard(" + org.json.JSONObject.quote(said) + ")")
                }
                override fun onError(error: Int) {
                    if (turn != aureoTurn) return
                    android.util.Log.w("AureoVoice", "recogniser error " + error)
                    if (error == android.speech.SpeechRecognizer.ERROR_CLIENT || error == android.speech.SpeechRecognizer.ERROR_RECOGNIZER_BUSY) {
                        r.destroy(); if (aureoListen === r) aureoListen = null
                    }
                    // Words that were heard already are not lost with the rest.
                    if (partial.isNotBlank()) aureoJs("window.aureoHeard && window.aureoHeard(" + org.json.JSONObject.quote(partial) + ")")
                    else aureoJs("window.aureoIdle && window.aureoIdle()")
                }
                override fun onReadyForSpeech(params: android.os.Bundle?) {}
                override fun onBeginningOfSpeech() {}
                override fun onRmsChanged(rmsdB: Float) { aureoJs("window.aureoLevel && window.aureoLevel(" + ((rmsdB + 2f) / 12f).coerceIn(0f, 1f) + ")") }
                override fun onBufferReceived(buffer: ByteArray?) {}
                override fun onEndOfSpeech() {}
                override fun onPartialResults(partialResults: android.os.Bundle?) {
                    if (turn != aureoTurn) return
                    val part = partialResults?.getStringArrayList(android.speech.SpeechRecognizer.RESULTS_RECOGNITION)?.firstOrNull()
                    if (part.isNullOrBlank()) return
                    partial = part
                    aureoJs("window.aureoPartial && window.aureoPartial(" + org.json.JSONObject.quote(part) + ")")
                }
                override fun onEvent(eventType: Int, params: android.os.Bundle?) {}
            })
            val i = android.content.Intent(android.speech.RecognizerIntent.ACTION_RECOGNIZE_SPEECH)
            i.putExtra(android.speech.RecognizerIntent.EXTRA_LANGUAGE_MODEL, android.speech.RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
            i.putExtra(android.speech.RecognizerIntent.EXTRA_PARTIAL_RESULTS, true)
            mWebView.postDelayed({ if (turn == aureoTurn) r.startListening(i) }, 60)
        }
    }

    private var aureoMicWait = 0

    // Starts listening as soon as the permission dialog is answered with yes.
    private fun aureoAwaitMic(turn: Int, tries: Int) {
        mWebView.postDelayed({
            if (turn != aureoMicWait) return@postDelayed
            if (checkSelfPermission("android.permission.RECORD_AUDIO") == android.content.pm.PackageManager.PERMISSION_GRANTED) listenVoice()
            else if (tries < 120 && !hasWindowFocus()) aureoAwaitMic(turn, tries + 1)
            else aureoJs("window.aureoDenied && window.aureoDenied()")
        }, 500)
    }

    private var aureoTurn = 0

    fun stopListening() { runOnUiThread { aureoMicWait += 1; aureoTurn += 1; aureoListen?.cancel() } }

    fun voiceScreen(on: String) {
        runOnUiThread {
            val awake = android.view.WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON
            if (on.isEmpty()) {
                window.clearFlags(awake)
                // Leaving voice mode releases the microphone for good.
                aureoTurn += 1; aureoListen?.destroy(); aureoListen = null
            } else window.addFlags(awake)
        }
    }

    fun saveImage(dataUrl: String): Boolean {
        return try {
            val bytes = android.util.Base64.decode(dataUrl.substringAfter(","), android.util.Base64.DEFAULT)
            val values = android.content.ContentValues()
            values.put(android.provider.MediaStore.Images.Media.DISPLAY_NAME, "aureo-" + System.currentTimeMillis() + ".jpg")
            values.put(android.provider.MediaStore.Images.Media.MIME_TYPE, "image/jpeg")
            val uri = contentResolver.insert(android.provider.MediaStore.Images.Media.EXTERNAL_CONTENT_URI, values) ?: return false
            contentResolver.openOutputStream(uri)?.use { it.write(bytes) } != null
        } catch (e: Exception) { false }
    }
"""
s=s.replace("    open fun onWebViewCreate(webView: WebView) { }", "    open fun onWebViewCreate(webView: WebView) { }\n"+add,1)
open(p,'w',encoding='utf-8').write(s)
PY
# Camera: the shot goes into a media entry that is removed again once the page has it.
grep -q aureoSnap "$WA" || python - "$WA" <<'PY'
import sys
p=sys.argv[1]; s=open(p,encoding='utf-8').read()
add = """
    private var aureoShot: android.net.Uri? = null

    private val aureoSnap = registerForActivityResult(androidx.activity.result.contract.ActivityResultContracts.TakePicture()) { ok ->
        val uri = aureoShot ?: return@registerForActivityResult
        aureoShot = null
        if (ok) aureoDeliver(uri)
        try { contentResolver.delete(uri, null, null) } catch (e: Exception) { }
    }

    private fun aureoDeliver(uri: android.net.Uri) {
        try {
            val bounds = android.graphics.BitmapFactory.Options().apply { inJustDecodeBounds = true }
            contentResolver.openInputStream(uri)?.use { android.graphics.BitmapFactory.decodeStream(it, null, bounds) }
            var sample = 1
            while (bounds.outWidth / sample > 2000 || bounds.outHeight / sample > 2000) sample *= 2
            val opts = android.graphics.BitmapFactory.Options().apply { inSampleSize = sample }
            val bmp = contentResolver.openInputStream(uri)?.use { android.graphics.BitmapFactory.decodeStream(it, null, opts) } ?: return
            val exif = contentResolver.openInputStream(uri)?.use { android.media.ExifInterface(it) }
            val deg = when (exif?.getAttributeInt(android.media.ExifInterface.TAG_ORIENTATION, 1)) { 6 -> 90f; 3 -> 180f; 8 -> 270f; else -> 0f }
            val m = android.graphics.Matrix(); m.postRotate(deg)
            val rot = android.graphics.Bitmap.createBitmap(bmp, 0, 0, bmp.width, bmp.height, m, true)
            val out = java.io.ByteArrayOutputStream()
            rot.compress(android.graphics.Bitmap.CompressFormat.JPEG, 88, out)
            val b64 = android.util.Base64.encodeToString(out.toByteArray(), android.util.Base64.NO_WRAP)
            mWebView.evaluateJavascript("window.aureoPicked && window.aureoPicked('data:image/jpeg;base64," + b64 + "')", null)
        } catch (e: Exception) { }
    }

    fun takePhoto() {
        runOnUiThread {
            try {
                val values = android.content.ContentValues()
                values.put(android.provider.MediaStore.Images.Media.DISPLAY_NAME, "aureo-camera-" + System.currentTimeMillis() + ".jpg")
                values.put(android.provider.MediaStore.Images.Media.MIME_TYPE, "image/jpeg")
                val uri = contentResolver.insert(android.provider.MediaStore.Images.Media.EXTERNAL_CONTENT_URI, values) ?: return@runOnUiThread
                aureoShot = uri
                aureoSnap.launch(uri)
            } catch (e: Exception) { }
        }
    }
"""
s=s.replace("    open fun onWebViewCreate(webView: WebView) { }", "    open fun onWebViewCreate(webView: WebView) { }\n"+add,1)
open(p,'w',encoding='utf-8').write(s)
PY
# Coding agent: a granted folder (document tree) and an isolated full-screen page preview.
grep -q aureoFs "$WA" || python - "$WA" <<'PY'
import sys
p=sys.argv[1]; s=open(p,encoding='utf-8').read()
add = """
    private val aureoFolderPick = registerForActivityResult(androidx.activity.result.contract.ActivityResultContracts.OpenDocumentTree()) { uri ->
        if (uri == null) return@registerForActivityResult
        try {
            val flags = android.content.Intent.FLAG_GRANT_READ_URI_PERMISSION or android.content.Intent.FLAG_GRANT_WRITE_URI_PERMISSION
            contentResolver.takePersistableUriPermission(uri, flags)
            val id = android.provider.DocumentsContract.getTreeDocumentId(uri)
            val name = id.substringAfterLast(':').substringAfterLast('/').ifEmpty { "Folder" }
            mWebView.evaluateJavascript("window.aureoFolder && window.aureoFolder(" + org.json.JSONObject.quote(uri.toString()) + "," + org.json.JSONObject.quote(name) + ")", null)
        } catch (e: Exception) { }
    }

    // Starts in Documents: with no starting point some phones open an empty "Recent" view,
    // and Android refuses the storage root and Download itself.
    fun aureoPickFolder() {
        runOnUiThread {
            aureoFolderPick.launch(android.provider.DocumentsContract.buildDocumentUri(
                "com.android.externalstorage.documents", "primary:Documents"))
        }
    }

    // All files access: "-" below Android 11, "" after opening the settings switch, else the storage path.
    // window.aureoFilesAllowed() fires once the user turns the switch on and comes back.
    fun aureoFiles(): String {
        if (android.os.Build.VERSION.SDK_INT < 30) return "-"
        if (android.os.Environment.isExternalStorageManager()) return android.os.Environment.getExternalStorageDirectory().absolutePath
        runOnUiThread {
            val own = android.net.Uri.parse("package:" + packageName)
            try { startActivity(android.content.Intent(android.provider.Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION, own)) }
            catch (e: Exception) { startActivity(android.content.Intent(android.provider.Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION)) }
            aureoFilesWait += 1
            aureoAwaitFiles(aureoFilesWait, 0)
        }
        return ""
    }

    private var aureoFilesWait = 0

    private fun aureoAwaitFiles(turn: Int, tries: Int) {
        mWebView.postDelayed({
            if (turn != aureoFilesWait || android.os.Build.VERSION.SDK_INT < 30) return@postDelayed
            if (android.os.Environment.isExternalStorageManager() && hasWindowFocus()) mWebView.evaluateJavascript("window.aureoFilesAllowed && window.aureoFilesAllowed()", null)
            else if (tries < 360) aureoAwaitFiles(turn, tries + 1)
        }, 500)
    }

    private data class AureoItem(val id: String, val name: String, val dir: Boolean, val size: Long)

    private fun aureoChildren(tree: android.net.Uri, id: String): List<AureoItem> {
        val C = android.provider.DocumentsContract.Document.COLUMN_DOCUMENT_ID
        val uri = android.provider.DocumentsContract.buildChildDocumentsUriUsingTree(tree, id)
        val cols = arrayOf(C, android.provider.DocumentsContract.Document.COLUMN_DISPLAY_NAME, android.provider.DocumentsContract.Document.COLUMN_MIME_TYPE, android.provider.DocumentsContract.Document.COLUMN_SIZE)
        val out = ArrayList<AureoItem>()
        val cursor = contentResolver.query(uri, cols, null, null, null) ?: throw java.io.IOException("the folder cannot be read")
        cursor.use { c ->
            while (c.moveToNext()) {
                out.add(AureoItem(c.getString(0), c.getString(1) ?: "", c.getString(2) == android.provider.DocumentsContract.Document.MIME_TYPE_DIR, c.getLong(3)))
            }
        }
        return out
    }

    private fun aureoFind(tree: android.net.Uri, parts: List<String>): AureoItem? {
        var item = AureoItem(android.provider.DocumentsContract.getTreeDocumentId(tree), "", true, 0)
        for (name in parts) {
            if (!item.dir) return null
            item = aureoChildren(tree, item.id).firstOrNull { it.name == name } ?: return null
        }
        return item
    }

    private fun aureoUri(tree: android.net.Uri, item: AureoItem) = android.provider.DocumentsContract.buildDocumentUriUsingTree(tree, item.id)

    private fun aureoMake(tree: android.net.Uri, parent: AureoItem, mime: String, name: String): android.net.Uri =
        android.provider.DocumentsContract.createDocument(contentResolver, aureoUri(tree, parent), mime, name) ?: throw java.io.IOException("could not create " + name)

    private fun aureoFolders(tree: android.net.Uri, parts: List<String>): AureoItem {
        var item = aureoFind(tree, emptyList())!!
        for (name in parts) {
            val next = aureoChildren(tree, item.id).firstOrNull { it.name == name }
            if (next != null && !next.dir) throw java.io.IOException(name + " is a file")
            item = next ?: AureoItem(android.provider.DocumentsContract.getDocumentId(aureoMake(tree, item, android.provider.DocumentsContract.Document.MIME_TYPE_DIR, name)), name, true, 0)
        }
        return item
    }

    fun aureoFs(root: String, op: String, path: String, data: String): String {
        return try {
            val tree = android.net.Uri.parse(root)
            val parts = path.split('/').filter { it.isNotEmpty() }
            when (op) {
                "list" -> {
                    val dir = aureoFind(tree, parts) ?: throw java.io.IOException(path + ": no such folder")
                    "+" + aureoChildren(tree, dir.id).joinToString("\\n") { (if (it.dir) "d" else "f") + "\\t" + it.size + "\\t" + it.name }
                }
                "read" -> {
                    val f = aureoFind(tree, parts) ?: throw java.io.IOException(path + ": no such file")
                    if (f.dir) throw java.io.IOException(path + " is a folder")
                    if (f.size > 1048576) throw java.io.IOException(path + ": larger than 1 MB")
                    val bytes = contentResolver.openInputStream(aureoUri(tree, f))?.use { it.readBytes() } ?: throw java.io.IOException("cannot read " + path)
                    "+" + String(bytes, Charsets.UTF_8)
                }
                "write" -> {
                    val dir = aureoFolders(tree, parts.dropLast(1))
                    val old = aureoChildren(tree, dir.id).firstOrNull { it.name == parts.last() }
                    if (old != null && old.dir) throw java.io.IOException(path + " is a folder")
                    val uri = if (old != null) aureoUri(tree, old) else aureoMake(tree, dir, "application/octet-stream", parts.last())
                    val out = contentResolver.openOutputStream(uri, "wt") ?: throw java.io.IOException("cannot write " + path)
                    out.use { it.write(data.toByteArray(Charsets.UTF_8)) }
                    "+"
                }
                "mkdir" -> { aureoFolders(tree, parts); "+" }
                "delete" -> {
                    val f = aureoFind(tree, parts) ?: throw java.io.IOException(path + ": no such file")
                    if (f.dir && aureoChildren(tree, f.id).isNotEmpty()) throw java.io.IOException(path + ": the folder is not empty")
                    if (!android.provider.DocumentsContract.deleteDocument(contentResolver, aureoUri(tree, f))) throw java.io.IOException("could not delete " + path)
                    "+"
                }
                else -> "-unknown operation"
            }
        } catch (e: Exception) {
            "-" + (e.message ?: e.javaClass.simpleName)
        }
    }

    // A second web view with no JavaScript interfaces, so a previewed page cannot reach the app.
    fun aureoPreview(title: String, html: String) {
        runOnUiThread {
            val dialog = android.app.Dialog(this, android.R.style.Theme_DeviceDefault_NoActionBar)
            val column = android.widget.LinearLayout(this)
            column.orientation = android.widget.LinearLayout.VERTICAL
            column.fitsSystemWindows = true
            val bar = android.widget.LinearLayout(this)
            bar.gravity = android.view.Gravity.CENTER_VERTICAL
            val pad = (12 * resources.displayMetrics.density).toInt()
            bar.setPadding(pad, pad / 2, pad / 2, pad / 2)
            val label = android.widget.TextView(this)
            label.text = title
            label.textSize = 16f
            label.maxLines = 1
            bar.addView(label, android.widget.LinearLayout.LayoutParams(0, android.widget.LinearLayout.LayoutParams.WRAP_CONTENT, 1f))
            val close = android.widget.Button(this)
            close.text = "Close"
            bar.addView(close)
            val web = android.webkit.WebView(this)
            web.settings.javaScriptEnabled = true
            web.settings.domStorageEnabled = true
            web.settings.allowFileAccess = false
            web.settings.allowContentAccess = false
            web.isVerticalScrollBarEnabled = false
            web.isHorizontalScrollBarEnabled = false
            web.webViewClient = object : android.webkit.WebViewClient() {
                override fun shouldOverrideUrlLoading(view: android.webkit.WebView?, request: android.webkit.WebResourceRequest?): Boolean = true
            }
            web.webChromeClient = android.webkit.WebChromeClient()
            column.addView(bar)
            column.addView(web, android.widget.LinearLayout.LayoutParams(android.widget.LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f))
            dialog.setContentView(column)
            close.setOnClickListener { dialog.dismiss() }
            dialog.setOnDismissListener { web.destroy() }
            dialog.show()
            web.loadDataWithBaseURL("https://preview.aureo.invalid/", html, "text/html", "utf-8", null)
        }
    }
"""
s=s.replace("    open fun onWebViewCreate(webView: WebView) { }", "    open fun onWebViewCreate(webView: WebView) { }\n"+add,1)
open(p,'w',encoding='utf-8').write(s)
PY
# Edge to edge: the page draws behind both system bars and gets their heights as CSS values.
grep -q aureoBars "$WA" || python - "$WA" <<'PY'
import sys
p=sys.argv[1]; s=open(p,encoding='utf-8').read()
add = """
    fun aureoBars(dark: Boolean) {
        runOnUiThread {
            val w = window
            androidx.core.view.WindowCompat.setDecorFitsSystemWindows(w, false)
            w.clearFlags(android.view.WindowManager.LayoutParams.FLAG_TRANSLUCENT_STATUS or android.view.WindowManager.LayoutParams.FLAG_TRANSLUCENT_NAVIGATION)
            w.addFlags(android.view.WindowManager.LayoutParams.FLAG_DRAWS_SYSTEM_BAR_BACKGROUNDS)
            w.statusBarColor = android.graphics.Color.TRANSPARENT
            w.navigationBarColor = android.graphics.Color.TRANSPARENT
            if (android.os.Build.VERSION.SDK_INT >= 29) {
                w.isNavigationBarContrastEnforced = false
                w.isStatusBarContrastEnforced = false
            }
            if (android.os.Build.VERSION.SDK_INT >= 28) {
                val a = w.attributes
                a.layoutInDisplayCutoutMode = android.view.WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES
                w.attributes = a
            }
            val icons = androidx.core.view.WindowCompat.getInsetsController(w, w.decorView)
            icons.isAppearanceLightStatusBars = !dark
            icons.isAppearanceLightNavigationBars = !dark
            val back = if (dark) android.graphics.Color.BLACK else android.graphics.Color.WHITE
            w.decorView.setBackgroundColor(back)
            val content = findViewById<android.view.View>(android.R.id.content)
            var typing = false
            androidx.core.view.ViewCompat.setOnApplyWindowInsetsListener(content) { v, insets ->
                val bars = insets.getInsets(androidx.core.view.WindowInsetsCompat.Type.systemBars() or androidx.core.view.WindowInsetsCompat.Type.displayCutout())
                val keyboard = insets.getInsets(androidx.core.view.WindowInsetsCompat.Type.ime()).bottom
                // The keyboard shrinks the page; the gesture bar is then covered by it.
                v.setPadding(bars.left, 0, bars.right, keyboard)
                val d = resources.displayMetrics.density
                val top = bars.top / d
                val bottom = if (keyboard > 0) 0f else bars.bottom / d
                mWebView.evaluateJavascript("(function(){var s=document.getElementById('aureo-insets');if(!s){s=document.createElement('style');s.id='aureo-insets';document.head.appendChild(s)}s.textContent=':root:root{--sat:" + top + "px!important;--sab:" + bottom + "px!important}'})()", null)
                // Put away with Back, the field lets go too, so the tabs come back.
                if (typing && keyboard == 0) mWebView.evaluateJavascript("(function(){var a=document.activeElement;if(a&&a!==document.body)a.blur()})()", null)
                typing = keyboard > 0
                androidx.core.view.WindowInsetsCompat.CONSUMED
            }
            androidx.core.view.ViewCompat.requestApplyInsets(content)
        }
    }
"""
s=s.replace("    open fun onWebViewCreate(webView: WebView) { }", "    open fun onWebViewCreate(webView: WebView) { }\n"+add,1)
open(p,'w',encoding='utf-8').write(s)
PY
# The phone's Linux: its starter travels as native libraries, unpacked and left as they are.
for ABI in "$1"/app/src/main/jniLibs/*/; do
    ABI=$(basename "$ABI")
    [ ! -d "assets/android/lib/$ABI" ] || cp assets/android/lib/"$ABI"/*.so "$1/app/src/main/jniLibs/$ABI/"
done
# Drawings of answers are kept as PNG, and can be handed to another app.
grep -q shareImage "$WA" || python - "$WA" <<'PY'
import sys
p=sys.argv[1]; s=open(p,encoding='utf-8').read()
add = """
    private fun aureoKeepPng(dataUrl: String): android.net.Uri? {
        return try {
            val bytes = android.util.Base64.decode(dataUrl.substringAfter(","), android.util.Base64.DEFAULT)
            val values = android.content.ContentValues()
            values.put(android.provider.MediaStore.Images.Media.DISPLAY_NAME, "aureo-" + System.currentTimeMillis() + ".png")
            values.put(android.provider.MediaStore.Images.Media.MIME_TYPE, "image/png")
            val uri = contentResolver.insert(android.provider.MediaStore.Images.Media.EXTERNAL_CONTENT_URI, values)
            if (uri != null) contentResolver.openOutputStream(uri)?.use { it.write(bytes) }
            uri
        } catch (e: Exception) { null }
    }

    fun shareImage(dataUrl: String): Boolean {
        val uri = aureoKeepPng(dataUrl) ?: return false
        runOnUiThread {
            val i = android.content.Intent(android.content.Intent.ACTION_SEND)
            i.setType("image/png")
            i.putExtra(android.content.Intent.EXTRA_STREAM, uri)
            i.addFlags(android.content.Intent.FLAG_GRANT_READ_URI_PERMISSION)
            startActivity(android.content.Intent.createChooser(i, null))
        }
        return true
    }
"""
s=s.replace("    open fun onWebViewCreate(webView: WebView) { }", "    open fun onWebViewCreate(webView: WebView) { }\n"+add,1)
old="    fun saveImage(dataUrl: String): Boolean {\n"
s=s.replace(old, old+"        if (dataUrl.startsWith(\"data:image/png\")) return aureoKeepPng(dataUrl) != null\n",1)
open(p,'w',encoding='utf-8').write(s)
PY
grep -q useLegacyPackaging "$GR" || sed -i '0,/^    buildFeatures {/s##    packaging {\n        jniLibs.useLegacyPackaging = true\n        jniLibs.keepDebugSymbols += setOf("**/libproot*.so", "**/libtalloc.so", "**/libandroid-shmem.so")\n    }\n    buildFeatures {#' "$GR"
# Pages served on the phone itself are plain http.
mkdir -p "$RES/xml"
cat > "$RES/xml/network_security_config.xml" <<'XML'
<?xml version="1.0" encoding="utf-8"?>
<network-security-config>
    <domain-config cleartextTrafficPermitted="true">
        <domain includeSubdomains="true">dioxus.index.html</domain>
        <domain includeSubdomains="true">localhost</domain>
        <domain includeSubdomains="false">127.0.0.1</domain>
    </domain-config>
</network-security-config>
XML
# Typing in the terminal goes out letter by letter: no suggestions, corrections or composing.
# The terminal's text field names itself by asking for the "previous" key, which nothing else uses.
WV=$(find "$1/app/src/main/kotlin" -name RustWebView.kt)
grep -q onCreateInputConnection "$WV" || python - "$WV" <<'PY'
import sys
p=sys.argv[1]; s=open(p,encoding='utf-8').read()
s=s.replace("""    fun loadUrlMainThread(url: String) {""","""    override fun onCreateInputConnection(info: android.view.inputmethod.EditorInfo): android.view.inputmethod.InputConnection? {
        val made = super.onCreateInputConnection(info)
        if (info.imeOptions and android.view.inputmethod.EditorInfo.IME_MASK_ACTION == android.view.inputmethod.EditorInfo.IME_ACTION_PREVIOUS) {
            info.inputType = android.text.InputType.TYPE_CLASS_TEXT or android.text.InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD or android.text.InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
            info.imeOptions = android.view.inputmethod.EditorInfo.IME_ACTION_NONE or android.view.inputmethod.EditorInfo.IME_FLAG_NO_EXTRACT_UI or android.view.inputmethod.EditorInfo.IME_FLAG_NO_FULLSCREEN
        }
        return made
    }

    fun loadUrlMainThread(url: String) {""",1)
open(p,'w',encoding='utf-8').write(s)
PY
MF="$1/app/src/main/AndroidManifest.xml"
# Chats and settings stay on the phone: neither Google's backup nor a move to a new phone takes them along.
# Keys could not be opened there anyway. Aureo's own backup is for that.
cat > "$RES/xml/aureo_no_backup.xml" <<'XML'
<?xml version="1.0" encoding="utf-8"?>
<data-extraction-rules>
    <cloud-backup><exclude domain="root" /><exclude domain="file" /><exclude domain="database" /><exclude domain="sharedpref" /><exclude domain="external" /></cloud-backup>
    <device-transfer><exclude domain="root" /><exclude domain="file" /><exclude domain="database" /><exclude domain="sharedpref" /><exclude domain="external" /></device-transfer>
</data-extraction-rules>
XML
grep -q allowBackup "$MF" || sed -i 's#<application #<application android:allowBackup="false" android:fullBackupContent="false" android:dataExtractionRules="@xml/aureo_no_backup" #' "$MF"
grep -q 'allowBackup="false"' "$MF" || { echo "error: the manifest still allows a backup" >&2; exit 1; }
grep -q WAKE_LOCK "$MF" || sed -i 's#<uses-permission android:name="android.permission.INTERNET" />#&\n    <uses-permission android:name="android.permission.WAKE_LOCK" />#' "$MF"
grep -q MANAGE_EXTERNAL_STORAGE "$MF" || sed -i 's#<uses-permission android:name="android.permission.INTERNET" />#&\n    <uses-permission android:name="android.permission.MANAGE_EXTERNAL_STORAGE" />#' "$MF"
grep -q RECORD_AUDIO "$MF" || sed -i 's#<uses-permission android:name="android.permission.INTERNET" />#&\n    <uses-permission android:name="android.permission.RECORD_AUDIO" />#' "$MF"
# Back asks the page first (see use_back_button); on the last page it puts the app away and
# never ends it, so running tasks and replies go on.
grep -q aureoBack "$WA" || python - "$WA" <<'PY'
import re,sys
p=sys.argv[1]; s=open(p,encoding='utf-8').read()
old=re.compile(r"        if \(handleBackNavigation && keyCode == KeyEvent\.KEYCODE_BACK && mWebView\.canGoBack\(\)\) \{\s*mWebView\.goBack\(\)\s*return true\s*\}\n")
new="""        if (keyCode == KeyEvent.KEYCODE_BACK) {
            if (!::mWebView.isInitialized) { moveTaskToBack(true); return true }
            mWebView.evaluateJavascript("!!(window.aureoBack && window.aureoBack())") { if (it != "true") moveTaskToBack(true) }
            return true
        }
"""
s,n=old.subn(lambda m:new,s)
assert n==1
open(p,'w',encoding='utf-8').write(s)
PY
# Android 11+ hides other apps unless declared; the speech engine must be visible.
grep -q TTS_SERVICE "$MF" || sed -i 's#<application#<queries><intent><action android:name="android.intent.action.TTS_SERVICE" /></intent></queries>\n    <application#' "$MF"
grep -q RecognitionService "$MF" || sed -i 's#<queries>#<queries><intent><action android:name="android.speech.RecognitionService" /></intent>#' "$MF"
grep -q POST_NOTIFICATIONS "$MF" || sed -i 's#<uses-permission android:name="android.permission.INTERNET" />#&\n    <uses-permission android:name="android.permission.POST_NOTIFICATIONS" />#' "$MF"
PKG=$(grep -m1 '^package ' "$WA" | sed 's/^package *//; s/[ ;].*$//')
grep -q FOREGROUND_SERVICE_DATA_SYNC "$MF" || sed -i 's#<uses-permission android:name="android.permission.INTERNET" />#&\n    <uses-permission android:name="android.permission.FOREGROUND_SERVICE" />\n    <uses-permission android:name="android.permission.FOREGROUND_SERVICE_DATA_SYNC" />#' "$MF"
grep -q ReplyService "$MF" || sed -i "s#</application>#    <service android:name=\"$PKG.ReplyService\" android:foregroundServiceType=\"dataSync\" android:exported=\"false\" />\n    </application>#" "$MF"
# The Rust side can hold only one activity per process: a second one (a notification tap or a
# relaunch over the file picker) or a recreation on a theme or font change would crash it.
grep -q 'android:launchMode="singleTask"' "$MF" || sed -i 's#android:configChanges="[^"]*"#android:launchMode="singleTask" android:configChanges="orientation|screenLayout|screenSize|smallestScreenSize|keyboardHidden|keyboard|navigation|uiMode|density|fontScale|fontWeightAdjustment|locale|layoutDirection|colorMode"#' "$MF"
grep -q ACCESS_NETWORK_STATE "$MF" || sed -i 's#<uses-permission android:name="android.permission.INTERNET" />#&\n    <uses-permission android:name="android.permission.ACCESS_NETWORK_STATE" />#' "$MF"
grep -q RECEIVE_BOOT_COMPLETED "$MF" || sed -i 's#<uses-permission android:name="android.permission.INTERNET" />#&\n    <uses-permission android:name="android.permission.RECEIVE_BOOT_COMPLETED" />#' "$MF"
printf '\n-keep class dev.dioxus.main.WryActivity { public void pickImage(); public void pickFile(); public void notifyDone(java.lang.String, java.lang.String, java.lang.String); public java.lang.String aureoTarget(); public void askNotifyPermission(); public void createDocument(java.lang.String, java.lang.String); public void openDocument(); public void startReplyService(java.lang.String, java.lang.String); public void stopReplyService(); public void speakText(java.lang.String); public void stopSpeaking(); public void shareText(java.lang.String); }\n-keep class dev.dioxus.main.ReplyService { *; }\n' >> "$1/app/proguard-rules.pro"
printf -- '-keep class dev.dioxus.main.WryActivity { public void listenVoice(); public void stopListening(); public void voiceSpeak(java.lang.String); public void voiceQueue(java.lang.String); public void voiceConfig(java.lang.String); public void voiceList(); public void voiceScreen(java.lang.String); public boolean saveImage(java.lang.String); public boolean shareImage(java.lang.String); }\n' >> "$1/app/proguard-rules.pro"
printf -- '-keep class dev.dioxus.main.WryActivity { public void takePhoto(); }\n' >> "$1/app/proguard-rules.pro"
printf -- '-keep class dev.dioxus.main.WryActivity { public void aureoPickFolder(); public java.lang.String aureoFs(java.lang.String, java.lang.String, java.lang.String, java.lang.String); public void aureoPreview(java.lang.String, java.lang.String); }\n' >> "$1/app/proguard-rules.pro"
printf -- '-keep class dev.dioxus.main.WryActivity { public java.lang.String aureoFiles(); }\n' >> "$1/app/proguard-rules.pro"
printf -- '-keep class dev.dioxus.main.WryActivity { public void aureoBars(boolean); public void aureoOnScreen(java.lang.String); }\n' >> "$1/app/proguard-rules.pro"
# Pilot: voice tasks on the phone. The Kotlin is in assets/android/pilot; here it gets the app's
# package, its resources and its manifest entries. Safe to run again on a patched project.
python - "$WA" "$MF" "$RES" "$1/app/proguard-rules.pro" <<'PY'
import glob, os, re, sys
wa, manifest, res, rules = sys.argv[1:5]

def read(p):
    with open(p, encoding='utf-8') as f:
        return f.read()

def write(p, s):
    # An unchanged file keeps its time, so Gradle does not compile it again.
    if os.path.exists(p) and read(p) == s:
        return
    os.makedirs(os.path.dirname(p), exist_ok=True)
    with open(p, 'w', encoding='utf-8', newline='\n') as f:
        f.write(s)

pkg = re.search(r'^package\s+([\w.]+)', read(wa), re.M).group(1)
here = os.path.dirname(wa)
sources = sorted(glob.glob('assets/android/pilot/*.kt'))
assert sources, 'the pilot sources are missing'
names = {os.path.basename(p) for p in sources}
for old in glob.glob(os.path.join(here, 'Pilot*.kt')):
    if os.path.basename(old) not in names:
        os.remove(old)
for source in sources:
    text = read(source)
    assert text.startswith('package PKG\n'), source
    write(os.path.join(here, os.path.basename(source)), text.replace('package PKG', 'package ' + pkg, 1))

s = read(wa)
if 'fun pilot(' not in s:
    add = """
    // The brain's one way to the hands; called from any thread, also while the app is not on screen.
    fun pilot(op: String, data: String): String {
        return try {
            // The voice screen of the app lets go of the microphone and the speaker first.
            if (op == "listen" || op == "say") { stopListening(); stopSpeaking() }
            Pilot.call(applicationContext, op, data)
        } catch (e: Throwable) {
            "-something went wrong on the phone"
        }
    }
"""
    hook = "    open fun onWebViewCreate(webView: WebView) { }"
    assert hook in s
    write(wa, s.replace(hook, hook + "\n" + add, 1))

words = {
    'pilot_name': 'Aureo Flora',
    'pilot_about': 'Lets Aureo do what you ask by voice: read the screen, tap, type and scroll in other apps, and show a floating button. It acts only when you ask. While a task runs, what is on the screen is sent to the AI model you chose in Aureo.',
    'pilot_bubble': 'Talk to Aureo',
    'pilot_listening': 'Listening\u2026',
    'pilot_thinking': 'Thinking\u2026',
    'pilot_acting': 'Working\u2026',
    'pilot_speaking': 'Speaking\u2026',
    'pilot_done': 'Done',
    'pilot_failed': 'That did not work',
    'pilot_cancelled': 'Cancelled',
    'pilot_asking': 'Allow this?',
    'pilot_stop': 'Stop',
    'pilot_cancel': 'Cancel',
    'pilot_allow': 'Allow',
    'pilot_open': 'Open',
    'pilot_not_now': 'Not now',
    'pilot_no_mic': 'Allow the microphone for Aureo first',
    'pilot_no_speech': 'This phone has no speech recognition',
    'pilot_nothing': 'I did not hear anything',
}
write(res + '/values/pilot_strings.xml', '<?xml version="1.0" encoding="utf-8"?>\n<resources>\n' +
      ''.join('    <string name="%s">%s</string>\n' % kv for kv in words.items()) + '</resources>\n')
write(res + '/xml/pilot_service.xml', """<?xml version="1.0" encoding="utf-8"?>
<accessibility-service xmlns:android="http://schemas.android.com/apk/res/android"
    android:accessibilityEventTypes="typeWindowStateChanged|typeWindowContentChanged|typeWindowsChanged|typeViewScrolled|typeViewTextChanged|typeViewClicked|typeViewLongClicked"
    android:accessibilityFeedbackType="feedbackGeneric"
    android:accessibilityFlags="flagRetrieveInteractiveWindows|flagReportViewIds"
    android:canPerformGestures="true"
    android:canRetrieveWindowContent="true"
    android:canTakeScreenshot="true"
    android:description="@string/pilot_about"
    android:notificationTimeout="50" />
""")

m = read(manifest)
internet = '<uses-permission android:name="android.permission.INTERNET" />'
for name in ('android.permission.READ_CONTACTS', 'android.permission.CALL_PHONE', 'com.android.alarm.permission.SET_ALARM',
             # Brightness and rotation; do not disturb and silent. Both are given on a page of their own.
             'android.permission.WRITE_SETTINGS', 'android.permission.ACCESS_NOTIFICATION_POLICY',
             # Given once from a computer: the accessibility service is then on only during a task.
             'android.permission.WRITE_SECURE_SETTINGS',
             # For the apps Swift builds: Android itself still asks before each one.
             'android.permission.REQUEST_INSTALL_PACKAGES',
             # Routines that begin at a place or in a Wi-Fi network, whose name Android counts as a place.
             'android.permission.ACCESS_COARSE_LOCATION', 'android.permission.ACCESS_FINE_LOCATION',
             'android.permission.ACCESS_BACKGROUND_LOCATION', 'android.permission.ACCESS_WIFI_STATE',
             # What waits for these moments, and for "Hey Flora".
             'android.permission.FOREGROUND_SERVICE_SPECIAL_USE', 'android.permission.FOREGROUND_SERVICE_MICROPHONE'):
    if '"%s"' % name not in m:
        m = m.replace(internet, internet + '\n    <uses-permission android:name="%s" />' % name, 1)
# The reminders of routines come on the minute.
if 'USE_EXACT_ALARM' not in m:
    m = m.replace(internet, internet + '\n    <uses-permission android:name="android.permission.USE_EXACT_ALARM" />\n    <uses-permission android:name="android.permission.SCHEDULE_EXACT_ALARM" android:maxSdkVersion="32" />', 1)
# Calling must not hide the app from devices without a phone.
if 'android.hardware.telephony' not in m:
    m = m.replace(internet, internet + '\n    <uses-feature android:name="android.hardware.telephony" android:required="false" />', 1)

def block(m, start, end, body, before=None, after=None):
    m = re.sub(re.escape(start) + '.*?' + re.escape(end), lambda _: start + body + end, m, flags=re.S) if start in m else m
    if start not in m:
        anchor = before or after
        assert anchor in m, anchor
        new = start + body + end
        m = m.replace(anchor, new + '\n    ' + anchor if before else anchor + new, 1)
    return m

def intent(action, data=None, category=None):
    return ('<intent><action android:name="android.intent.action.%s" />' % action if '.' not in action
            else '<intent><action android:name="%s" />' % action) + \
        ('<category android:name="android.intent.category.%s" />' % category if category else '') + \
        ('<data android:scheme="%s" />' % data if data else '') + '</intent>'

queries = ''.join([
    intent('MAIN', category='LAUNCHER'), intent('VIEW', 'http'), intent('VIEW', 'https'), intent('VIEW', 'geo'),
    intent('DIAL', 'tel'), intent('SENDTO', 'smsto'), intent('SENDTO', 'mailto'),
    intent('android.media.action.MEDIA_PLAY_FROM_SEARCH'), intent('android.media.action.IMAGE_CAPTURE'),
    intent('android.media.action.STILL_IMAGE_CAMERA'), intent('SEND'),
    '<package android:name="com.whatsapp" />', '<package android:name="com.whatsapp.w4b" />',
])
m = block(m, '<!-- pilot-queries -->', '<!-- /pilot-queries -->', queries, after='<queries>')

parts = """
        <service android:name="PKG.PilotService" android:label="@string/pilot_name" android:permission="android.permission.BIND_ACCESSIBILITY_SERVICE" android:exported="true">
            <intent-filter><action android:name="android.accessibilityservice.AccessibilityService" /></intent-filter>
            <meta-data android:name="android.accessibilityservice" android:resource="@xml/pilot_service" />
        </service>
        <service android:name="PKG.PilotTile" android:label="@string/app_name" android:icon="@drawable/ic_stat_pilot" android:permission="android.permission.BIND_QUICK_SETTINGS_TILE" android:exported="true">
            <intent-filter><action android:name="android.service.quicksettings.action.QS_TILE" /></intent-filter>
        </service>
        <activity android:name="PKG.PilotAssist" android:label="@string/app_name" android:theme="@android:style/Theme.Translucent.NoTitleBar" android:taskAffinity="" android:noHistory="true" android:excludeFromRecents="true" android:exported="true">
            <intent-filter>
                <action android:name="android.intent.action.ASSIST" />
                <category android:name="android.intent.category.DEFAULT" />
            </intent-filter>
        </activity>
        <service android:name="PKG.PilotWatch" android:foregroundServiceType="specialUse|microphone" android:exported="false">
            <property android:name="android.app.PROPERTY_SPECIAL_USE_FGS_SUBTYPE" android:value="Starts the person's own routines when the phone is plugged in, joins a network or gets headphones" />
        </service>
        <receiver android:name="PKG.PilotPlace" android:exported="false" />
        <receiver android:name="PKG.PilotReminder" android:exported="false">
            <intent-filter>
                <action android:name="android.intent.action.BOOT_COMPLETED" />
                <action android:name="android.intent.action.MY_PACKAGE_REPLACED" />
            </intent-filter>
        </receiver>
        <service android:name="PKG.PilotInbox" android:label="@string/app_name" android:permission="android.permission.BIND_NOTIFICATION_LISTENER_SERVICE" android:exported="true">
            <intent-filter><action android:name="android.service.notification.NotificationListenerService" /></intent-filter>
        </service>
        <receiver android:name="PKG.PilotNoticeTap" android:exported="false" />
        <receiver android:name="PKG.PilotRoutine" android:exported="false">
            <intent-filter>
                <action android:name="android.intent.action.BOOT_COMPLETED" />
                <action android:name="android.intent.action.MY_PACKAGE_REPLACED" />
            </intent-filter>
        </receiver>
        <activity android:name="PKG.PilotAsk" android:theme="@android:style/Theme.Translucent.NoTitleBar" android:taskAffinity="" android:excludeFromRecents="true" android:exported="false" />
        """.replace('PKG', pkg)
m = block(m, '<!-- pilot -->', '<!-- /pilot -->', parts, before='</application>')
write(manifest, m)

keep = '\n# pilot\n-keep class %s.WryActivity { public java.lang.String pilot(java.lang.String, java.lang.String); }\n' % pkg + \
    ''.join('-keep class %s.%s { *; }\n' % (pkg, c) for c in ('PilotService', 'PilotTile', 'PilotAssist', 'PilotAsk', 'PilotRoutine', 'PilotNoticeTap', 'PilotWatch', 'PilotPlace', 'PilotInbox', 'PilotReminder'))
r = read(rules)
if '# pilot\n' not in r:
    write(rules, r + keep)
PY

# Files the app made: opened, shared and kept through assets/android/files. Other apps read a copy
# by an address of the app's own provider, never the file itself. Safe to run again.
python - "$WA" "$MF" "$RES" "$1/app/proguard-rules.pro" <<'PY'
import os, re, sys
wa, manifest, res, rules = sys.argv[1:5]

def read(p):
    with open(p, encoding='utf-8') as f:
        return f.read()

def write(p, s):
    if os.path.exists(p) and read(p) == s:
        return
    os.makedirs(os.path.dirname(p), exist_ok=True)
    with open(p, 'w', encoding='utf-8', newline='\n') as f:
        f.write(s)

s = read(wa)
pkg = re.search(r'^package\s+([\w.]+)', s, re.M).group(1)
text = read('assets/android/files/AureoFiles.kt')
assert text.startswith('package PKG\n')
write(os.path.join(os.path.dirname(wa), 'AureoFiles.kt'), text.replace('package PKG', 'package ' + pkg, 1))

if 'fun aureoFile(' not in s:
    hook = "    open fun onWebViewCreate(webView: WebView) { }"
    assert hook in s
    add = "\n    fun aureoFile(op: String, path: String, mime: String): String = AureoFiles.run(this, op, path, mime)\n"
    write(wa, s.replace(hook, hook + "\n" + add, 1))

write(res + '/xml/aureo_files.xml', """<?xml version="1.0" encoding="utf-8"?>
<paths>
    <cache-path name="shared" path="aureo-shared/" />
</paths>
""")

m = read(manifest)
if '.AureoFileProvider"' not in m:
    assert '</application>' in m
    provider = """    <provider android:name="PKG.AureoFileProvider" android:authorities="${applicationId}.aureofiles" android:exported="false" android:grantUriPermissions="true">
            <meta-data android:name="android.support.FILE_PROVIDER_PATHS" android:resource="@xml/aureo_files" />
        </provider>
    </application>""".replace('PKG', pkg)
    write(manifest, m.replace('</application>', provider, 1))

r = read(rules)
if '# made files\n' not in r:
    write(rules, r + '\n# made files\n-keep class %s.WryActivity { public java.lang.String aureoFile(java.lang.String, java.lang.String, java.lang.String); }\n-keep class %s.AureoFileProvider { *; }\n' % (pkg, pkg))
PY
# The Aureo voice: read aloud, voice conversation and Pilot speak through it.
python scripts/patch_voice.py "$WA" "$MF" "$1/app/proguard-rules.pro"
# Share target, menu over marked text, shortcuts and widget (assets/android/reach).
python scripts/patch_reach.py "$WA" "$MF" "$RES" "$1/app/proguard-rules.pro" "$GR"
# The opening animation (assets/android/splash).
python scripts/patch_splash.py "$WA" "$RES"
