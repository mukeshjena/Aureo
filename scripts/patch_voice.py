"""The Aureo voice (assets/android/voice and AureoVoice*.kt of assets/android/pilot) in the generated
Android project: the speech library, its Kotlin side, the voice sample, the methods of the activity,
the service that reads on with the screen off, and what R8 has to keep. Safe to run again."""
import glob, hashlib, io, os, re, sys, tarfile, urllib.request, zipfile

wa, manifest, rules = sys.argv[1:4]
main = os.path.dirname(manifest)

VERSION = '1.13.8'
AAR = 'https://github.com/k2-fsa/sherpa-onnx/releases/download/v%s/sherpa-onnx-static-link-onnxruntime-%s.aar' % (VERSION, VERSION)
AAR_SUM = 'b22c3fc1b6a45666d28892bb2f7694beeb77a8362d7ebd77c1a5431ec9435471'
LIB = 'libsherpa-onnx-jni.so'
LIB_SUM = 'b4a53d915c19cb6d09b1cdc9a8084be54419b647aab9097ffdfb46f30c3c4dd8'


def read(p):
    with open(p, encoding='utf-8') as f:
        return f.read()


def keep(p, data):
    """Writes only what changed, so that Gradle does not build it again."""
    if isinstance(data, str):
        data = data.encode('utf-8')
    if os.path.exists(p):
        with open(p, 'rb') as f:
            if f.read() == data:
                return
    os.makedirs(os.path.dirname(p), exist_ok=True)
    with open(p, 'wb') as f:
        f.write(data)


def total(data):
    return hashlib.sha256(data).hexdigest()


def library():
    """24 MB is too much for git, so it is fetched once and kept beside the other build files."""
    kept = os.path.join('target', 'aureo-voice', VERSION, LIB)
    if os.path.exists(kept):
        with open(kept, 'rb') as f:
            data = f.read()
        if total(data) == LIB_SUM:
            return data
    print('fetching the speech library (37 MB, once)', flush=True)
    with urllib.request.urlopen(AAR, timeout=120) as r:
        aar = r.read()
    assert total(aar) == AAR_SUM, 'the speech library is not the one expected'
    data = zipfile.ZipFile(io.BytesIO(aar)).read('jni/arm64-v8a/' + LIB)
    assert total(data) == LIB_SUM
    keep(kept, data)
    return data


arm = os.path.join(main, 'jniLibs', 'arm64-v8a')
if os.path.isdir(arm):
    keep(os.path.join(arm, LIB), library())
keep(os.path.join(main, 'kotlin', 'com', 'k2fsa', 'sherpa', 'onnx', 'SherpaTts.kt'), read('assets/android/voice/SherpaTts.kt'))
# What the voices are copied from, and what makes the files of the Hindi model fit the library.
for name in os.listdir('assets/android/voice'):
    if name.endswith(('.wav', '.patch', '.json')):
        with open(os.path.join('assets/android/voice', name), 'rb') as f:
            keep(os.path.join(main, 'assets', 'aureo', 'voice.wav' if name == 'aureo.wav' else name), f.read())

# "Hey Flora": a small model that finds these words in what the microphone hears, on the phone.
KWS = 'sherpa-onnx-kws-zipformer-gigaspeech-3.3M-2024-01-01'
KWS_FROM = 'https://github.com/k2-fsa/sherpa-onnx/releases/download/kws-models/%s.tar.bz2' % KWS
KWS_SUM = 'f170013b4716e41b62b9bfd809687c207cef798ef9bc6534d524e17af9b6561a'
# How the model spells the words, with a name for what was found.
KWS_WORDS = '\u2581HE Y \u2581F LO RA @HEY_FLORA\n'


def call_model():
    kept = os.path.join('target', 'aureo-voice', KWS + '.tar.bz2')
    data = b''
    if os.path.exists(kept):
        with open(kept, 'rb') as f:
            data = f.read()
    if total(data) != KWS_SUM:
        print('fetching the model for Hey Flora (18 MB, once)', flush=True)
        with urllib.request.urlopen(KWS_FROM, timeout=120) as r:
            data = r.read()
        assert total(data) == KWS_SUM, 'the model is not the one expected'
        keep(kept, data)
    to = os.path.join(main, 'assets', 'aureo', 'call')
    with tarfile.open(fileobj=io.BytesIO(data), mode='r:bz2') as t:
        for part in ('encoder', 'decoder', 'joiner'):
            name = '%s/%s-epoch-12-avg-2-chunk-16-left-64.int8.onnx' % (KWS, part)
            keep(os.path.join(to, part + '.onnx'), t.extractfile(name).read())
        keep(os.path.join(to, 'tokens.txt'), t.extractfile(KWS + '/tokens.txt').read())
    keep(os.path.join(to, 'keywords.txt'), KWS_WORDS)


call_model()
keep(os.path.join(main, 'kotlin', 'com', 'k2fsa', 'sherpa', 'onnx', 'SherpaKws.kt'), read('assets/android/voice/SherpaKws.kt'))

s = read(wa)
pkg = re.search(r'^package\s+([\w.]+)', s, re.M).group(1)
here = os.path.dirname(wa)
wanted = {os.path.basename(p) for p in glob.glob('assets/android/pilot/AureoVoice*.kt')}
assert 'AureoVoice.kt' in wanted
for old in glob.glob(os.path.join(here, 'AureoVoice*.kt')):
    if os.path.basename(old) not in wanted:
        os.remove(old)

# A project patched before the Aureo voice existed still has the two speech engines of that time.
s = re.sub(r'    private var aureoTts: .*?(?=    fun shareText\()', '', s, flags=re.S)
s = re.sub(r'    private var aureoVoiceTts: [^\n]*\n', '', s)
s = re.sub(r'    private var aureoTtsReady = false\n.*?(?=    fun saveImage\()', '', s, flags=re.S)
awake = '            } else window.addFlags(awake)\n'
if awake in s:
    s = s.replace(awake, '''            } else {
                window.addFlags(awake)
                AureoVoice.warm(applicationContext)
            }
''', 1)
assert 'AureoVoice.warm(applicationContext)' in s, 'voiceScreen has changed'

start, end = '    // The Aureo voice, see AureoVoice.kt.\n', '    // End of the Aureo voice.\n'
body = '''    fun speakText(text: String) { voiceSpeak(text) }

    fun stopSpeaking() { AureoVoice.stop(AureoVoice.APP) }

    fun voiceSpeak(text: String) { aureoTalk(text, true) }

    fun voiceQueue(text: String) { aureoTalk(text, false) }

    private fun aureoTalk(text: String, fresh: Boolean) {
        AureoVoice.say(applicationContext, AureoVoice.APP, text, fresh, {}) { aureoJs("window.aureoSpoke && window.aureoSpoke()") }
    }

    fun voiceConfig(config: String) {
        AureoVoice.choose(applicationContext, config)
    }

    fun voiceList() {
        AureoVoicePhone.list(applicationContext) { aureoJs("window.aureoVoices && window.aureoVoices(" + org.json.JSONObject.quote(it) + ")") }
    }

    fun aureoVoice(op: String): String {
        AureoVoiceFiles.onChange = { aureoJs("window.aureoVoiceState && window.aureoVoiceState(" + org.json.JSONObject.quote(AureoVoice.page(applicationContext, "state")) + ")") }
        return AureoVoice.page(applicationContext, op)
    }
'''
hook = '    open fun onWebViewCreate(webView: WebView) { }\n'
assert hook in s
if start in s:
    s = re.sub(re.escape(start) + '.*?' + re.escape(end), lambda _: start + body + end, s, count=1, flags=re.S)
else:
    s = s.replace(hook, hook + '\n' + start + body + end, 1)
for name in ('stopSpeaking', 'voiceSpeak', 'voiceQueue', 'voiceConfig', 'voiceList', 'speakText', 'shareText', 'saveImage', 'aureoJs'):
    assert len(re.findall(r'fun %s\(' % name, s)) == 1, name
keep(wa, s)

m = read(manifest)
if 'FOREGROUND_SERVICE_MEDIA_PLAYBACK' not in m:
    net = '<uses-permission android:name="android.permission.INTERNET" />'
    assert net in m
    m = m.replace(net, net + '\n    <uses-permission android:name="android.permission.FOREGROUND_SERVICE_MEDIA_PLAYBACK" />', 1)
if '.AureoVoiceService"' not in m:
    assert '</application>' in m
    m = m.replace('</application>', '    <service android:name="%s.AureoVoiceService" android:foregroundServiceType="mediaPlayback" android:exported="false" />\n    </application>' % pkg, 1)
keep(manifest, m)

r = read(rules)
if '# aureo voice\n' not in r:
    # The library finds these classes, their fields and their methods by name.
    keep(rules, r.rstrip('\n') + '\n\n# aureo voice\n-keep class com.k2fsa.sherpa.onnx.** { *; }\n'
         '-keep class %s.WryActivity { public java.lang.String aureoVoice(java.lang.String); }\n-keep class %s.AureoVoiceService { *; }\n' % (pkg, pkg))
