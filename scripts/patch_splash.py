"""Puts the opening animation (assets/android/splash) into the generated Android project.

usage: patch_splash.py <WryActivity.kt> <res folder>
"""
import os
import re
import shutil
import sys

activity, res = sys.argv[1:3]
home = 'assets/android/splash'


def read(path):
    with open(path, encoding='utf-8') as f:
        return f.read()


def write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, 'w', encoding='utf-8', newline='\n') as f:
        f.write(text)


os.makedirs(res + '/raw', exist_ok=True)
shutil.copyfile(home + '/aureo_splash.webp', res + '/raw/aureo_splash.webp')

s = read(activity)
pkg = re.search(r'^package\s+([\w.]+)', s, re.M).group(1)
write(os.path.join(os.path.dirname(activity), 'AureoSplash.kt'), read(home + '/AureoSplash.kt').replace('package PKG', 'package ' + pkg, 1))
if 'AureoSplash.over' not in s:
    start = "        create(this)\n"
    assert s.count(start) == 1
    write(activity, s.replace(start, start + "        AureoSplash.over(this) { if (::mWebView.isInitialized) mWebView else null }\n"))

# Android 12 and later show a screen of their own first: here only the plain ground.
write(res + '/drawable/aureo_nothing.xml', """<?xml version="1.0" encoding="utf-8"?>
<shape xmlns:android="http://schemas.android.com/apk/res/android" android:shape="rectangle">
    <size android:width="108dp" android:height="108dp" />
    <solid android:color="@android:color/transparent" />
</shape>
""")
for folder, ground in (('values', '#FFFFFF'), ('values-night', '#000000')):
    style = read(res + '/' + folder + '/styles.xml')
    assert style.count('    </style>') == 1
    more = """        <item name="android:windowSplashScreenBackground">%s</item>
        <item name="android:windowSplashScreenAnimatedIcon">@drawable/aureo_nothing</item>
    </style>""" % ground
    write(res + '/' + folder + '-v31/styles.xml', style.replace('    </style>', more))
