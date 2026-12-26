"""Puts the ways into the app from outside (assets/android/reach) into the generated Android
project: share target, menu over marked text, shortcuts and widget. Safe to run again.

usage: patch_reach.py <WryActivity.kt> <AndroidManifest.xml> <res folder> <proguard rules> <build.gradle.kts>
"""
import glob, os, re, sys

wa, manifest, res, rules, gradle = sys.argv[1:6]
home = 'assets/android/reach'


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


def block(text, start, end, body, before):
    """Puts `body` between two marks, or replaces what an earlier run put there."""
    new = start + body + end
    if start in text:
        return re.sub(re.escape(start) + '.*?' + re.escape(end), lambda _: new, text, count=1, flags=re.S)
    assert text.count(before) == 1, before
    return text.replace(before, new + '\n    ' + before)


pkg = re.search(r'^package\s+([\w.]+)', read(wa), re.M).group(1)
app = re.search(r'applicationId\s*=\s*"([^"]+)"', read(gradle)).group(1)

sources = sorted(glob.glob(home + '/*.kt'))
assert sources, 'the sources are missing'
for source in sources:
    text = read(source)
    assert text.startswith('package PKG\n'), source
    write(os.path.join(os.path.dirname(wa), os.path.basename(source)), text.replace('package PKG', 'package ' + pkg, 1))
for source in glob.glob(home + '/res/*/*.xml'):
    kind, name = source.replace('\\', '/').split('/')[-2:]
    write('/'.join([res, kind, name]), read(source).replace('PKG.', pkg + '.').replace('"APP"', '"%s"' % app))

s = read(wa)
start, end = '    // reach: asked from outside the app', '    // /reach\n'
body = """
    fun aureoOutside(): String = Reach.take(this)

    // Signing in at a website: the code is copied, and the page opens as a tab of the browser
    // inside this window. No program but the browser may take the address.
    fun aureoWithCode(page: String, code: String, hint: String) {
        runOnUiThread {
            getSystemService(android.content.ClipboardManager::class.java)
                .setPrimaryClip(android.content.ClipData.newPlainText(hint, code))
            val web = android.content.Intent(android.content.Intent.ACTION_VIEW, android.net.Uri.fromParts("http", "", null))
                .addCategory(android.content.Intent.CATEGORY_BROWSABLE)
            val browser = packageManager.resolveActivity(web, android.content.pm.PackageManager.MATCH_DEFAULT_ONLY)?.activityInfo?.packageName
            val tab = android.content.Intent(android.content.Intent.ACTION_VIEW, android.net.Uri.parse(page))
            tab.putExtras(android.os.Bundle().apply { putBinder("android.support.customtabs.extra.SESSION", null) })
            try {
                // "android" stands for the question which browser to take.
                if (browser != null && browser != "android") tab.setPackage(browser)
                startActivity(tab)
            } catch (e: Exception) {
                try { startActivity(tab.setPackage(null)) } catch (e: Exception) { return@runOnUiThread }
            }
            android.widget.Toast.makeText(this, hint, android.widget.Toast.LENGTH_LONG).show()
        }
    }

    // The notice of running work, with a bar.
    fun aureoProgress(title: String, text: String, done: Int, all: Int, go: String) {
        try {
            val open = packageManager.getLaunchIntentForPackage(packageName)?.let {
                it.putExtra("go", go)
                android.app.PendingIntent.getActivity(this, 2, it, android.app.PendingIntent.FLAG_IMMUTABLE or android.app.PendingIntent.FLAG_UPDATE_CURRENT)
            }
            val n = PilotNotice.builder(this, "running", "Running", 2).addAction(PilotNotice.stop(this, go)).setSmallIcon(applicationContext.resources.getIdentifier("ic_stat_aureo", "drawable", packageName))
                .setContentTitle(title).setContentText(text).setProgress(all, done, all == 0).setOngoing(true).setOnlyAlertOnce(true).setContentIntent(open).build()
            getSystemService(android.app.NotificationManager::class.java).notify(2, n)
        } catch (e: Exception) { }
    }

    // Closes that tab, which shows the app again.
    fun aureoFront() {
        runOnUiThread {
            try {
                startActivity(android.content.Intent(this, javaClass).addFlags(android.content.Intent.FLAG_ACTIVITY_CLEAR_TOP or android.content.Intent.FLAG_ACTIVITY_SINGLE_TOP))
            } catch (e: Exception) { }
        }
    }

    // A page may not open the keyboard by itself, so the cursor goes to the message box from here.
    fun aureoKeyboard() { runOnUiThread { aureoTypeHere(0) } }

    private fun aureoTypeHere(tries: Int) {
        if (tries > 25 || !::mWebView.isInitialized) return
        val again = { mWebView.postDelayed({ aureoTypeHere(tries + 1) }, 120); Unit }
        if (!hasWindowFocus()) { again(); return }
        mWebView.requestFocus()
        mWebView.evaluateJavascript("(function(){var t=document.querySelector('.composer textarea');if(!t)return false;if(document.activeElement!==t){t.focus();t.selectionStart=t.selectionEnd=t.value.length;t.scrollTop=t.scrollHeight}return true})()") { there ->
            if (there != "true") again()
            else mWebView.postDelayed({
                val keys = getSystemService(android.view.inputmethod.InputMethodManager::class.java)
                if (!keys.showSoftInput(mWebView, 0)) again()
            }, 120)
        }
    }
"""
hook = '    open fun onWebViewCreate(webView: WebView) { }\n'
assert hook in s
if start in s:
    s = re.sub(re.escape(start) + '.*?' + re.escape(end), lambda _: start + body + end, s, count=1, flags=re.S)
else:
    s = s.replace(hook, hook + '\n' + start + body + end, 1)
# Sharing from the app does not offer the app itself.
s = s.replace('startActivity(android.content.Intent.createChooser(i, null))',
              'startActivity(android.content.Intent.createChooser(i, null).putExtra(android.content.Intent.EXTRA_EXCLUDE_COMPONENTS, arrayOf(android.content.ComponentName(this, ReachShare::class.java))))')
write(wa, s)

m = read(manifest)
# Text of every kind the app reads, plus the kinds that are text under another name.
texts = ['text/*'] + ['application/' + t for t in ('json', 'xml', 'javascript', 'x-javascript', 'x-yaml', 'yaml', 'toml', 'sql', 'x-sh')]


def data(types):
    return ''.join('\n                <data android:mimeType="%s" />' % t for t in types)


parts = """
        <activity android:name="PKG.ReachShare" android:label="@string/app_name" android:theme="@android:style/Theme.Translucent.NoTitleBar" android:taskAffinity="" android:excludeFromRecents="true" android:exported="true">
            <intent-filter>
                <action android:name="android.intent.action.SEND" />
                <category android:name="android.intent.category.DEFAULT" />TYPES
            </intent-filter>
            <intent-filter>
                <action android:name="android.intent.action.SEND_MULTIPLE" />
                <category android:name="android.intent.category.DEFAULT" />
                <data android:mimeType="image/*" />
            </intent-filter>
            <intent-filter android:label="@string/reach_ask">
                <action android:name="android.intent.action.PROCESS_TEXT" />
                <category android:name="android.intent.category.DEFAULT" />
                <data android:mimeType="text/plain" />
            </intent-filter>
        </activity>
        <activity android:name="PKG.ReachDoor" android:theme="@android:style/Theme.NoDisplay" android:taskAffinity="" android:excludeFromRecents="true" android:exported="false" />
        <receiver android:name="PKG.ReachWidget" android:label="@string/app_name" android:exported="false">
            <intent-filter><action android:name="android.appwidget.action.APPWIDGET_UPDATE" /></intent-filter>
            <meta-data android:name="android.appwidget.provider" android:resource="@xml/reach_widget" />
        </receiver>
        <receiver android:name="PKG.ReachRoutines" android:label="Routines" android:exported="false">
            <intent-filter><action android:name="android.appwidget.action.APPWIDGET_UPDATE" /></intent-filter>
            <meta-data android:name="android.appwidget.provider" android:resource="@xml/reach_routines" />
        </receiver>
        <receiver android:name="PKG.ReachFlora" android:label="Flora" android:exported="false">
            <intent-filter><action android:name="android.appwidget.action.APPWIDGET_UPDATE" /></intent-filter>
            <meta-data android:name="android.appwidget.provider" android:resource="@xml/reach_flora" />
        </receiver>
        """.replace('PKG', pkg).replace('TYPES', data(texts + ['image/*']))
m = block(m, '<!-- reach -->', '<!-- /reach -->', parts, '</application>')
if 'android.app.shortcuts' not in m:
    main = '<meta-data android:name="android.app.lib_name" android:value="main" />'
    assert m.count(main) == 1, main
    m = m.replace(main, '<meta-data android:name="android.app.shortcuts" android:resource="@xml/reach_shortcuts" />\n            ' + main)
write(manifest, m)

r = read(rules)
if '# reach\n' not in r:
    write(rules, r.rstrip('\n') + '\n\n# reach\n-keep class %s.WryActivity { public java.lang.String aureoOutside(); public void aureoKeyboard(); }\n' % pkg +
          ''.join('-keep class %s.%s { *; }\n' % (pkg, c) for c in ('ReachShare', 'ReachDoor', 'ReachWidget', 'ReachRoutines', 'ReachFlora')))
r = read(rules)
if '# reach: web\n' not in r:
    write(rules, r.rstrip('\n') + '\n\n# reach: web\n-keep class %s.WryActivity { public void aureoWithCode(java.lang.String, java.lang.String, java.lang.String); public void aureoFront(); public void aureoProgress(java.lang.String, java.lang.String, int, int, java.lang.String); }\n' % pkg)
