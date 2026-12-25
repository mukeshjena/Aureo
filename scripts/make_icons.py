"""Generates the launcher and status bar icons from assets/img into an Android res dir."""
import sys, os
import numpy as np
from PIL import Image, ImageFilter
res = sys.argv[1]
icon = Image.open("assets/img/icon.png").convert("RGBA")
full = Image.open("assets/img/icon-full.png").convert("RGB")
mask = Image.open("assets/img/logo-hi.png").convert("RGBA").split()[-1]

# Adaptive foreground (108dp at xxxhdpi = 432px). Android shows the middle 72dp and cuts its own
# shape, so the icon fills a little more than that; its edge colours go on outside for the motion.
SIDE, SEEN = 432, 304
pad = (SIDE - SEEN) // 2


def widened(full):
    art = full.resize((SEEN, SEEN), Image.LANCZOS)
    out = Image.fromarray(np.pad(np.asarray(art), ((pad, pad), (pad, pad), (0, 0)), mode="edge"))
    out = out.filter(ImageFilter.GaussianBlur(12))
    out.paste(art, (pad, pad))
    return out


wide = widened(full)
os.makedirs(f"{res}/drawable-v24", exist_ok=True)
xml = f"{res}/drawable-v24/ic_launcher_foreground.xml"
if os.path.exists(xml): os.remove(xml)
wide.save(f"{res}/drawable-v24/ic_launcher_foreground.png", optimize=True)
open(f"{res}/drawable/ic_launcher_background.xml", "w").write(
 '<?xml version="1.0" encoding="utf-8"?>\n<shape xmlns:android="http://schemas.android.com/apk/res/android"><solid android:color="#100B38"/></shape>\n')
# Status bar icons: Android draws them from transparency alone, so they are the bare white shapes.
for name, shape in (("aureo", mask), ("pilot", Image.open("assets/img/pilot-mark.png").split()[-1])):
    box = shape.crop(shape.getbbox())
    for d, px in (("mdpi",24),("hdpi",36),("xhdpi",48),("xxhdpi",72),("xxxhdpi",96)):
        g = box.copy(); g.thumbnail((px * 11 // 12,) * 2, Image.LANCZOS)
        img = Image.new("RGBA", (px, px), (0,0,0,0))
        img.paste(Image.new("RGBA", g.size, (255,255,255,255)), ((px - g.width) // 2, (px - g.height) // 2), g)
        os.makedirs(f"{res}/drawable-{d}", exist_ok=True)
        img.save(f"{res}/drawable-{d}/ic_stat_{name}.png", optimize=True)
# Chat, Code and Pilot: their shortcuts on the home screen, the widget and the button over other apps.
big = f"{res}/drawable-xxxhdpi"
for name in ("chat", "code", "pilot"):
    widened(Image.open(f"assets/img/{name}-full.png").convert("RGB")).save(f"{big}/{name}_wide.png", optimize=True)
    Image.open(f"assets/img/{name}-icon.png").resize((192, 192), Image.LANCZOS).save(f"{big}/{name}_icon.png", optimize=True)
    Image.open(f"assets/img/{name}-mark.png").resize((160, 160), Image.LANCZOS).save(f"{big}/{name}_mark.png", optimize=True)
# Icons for Android without adaptive ones.
for d, px in (("mdpi",48),("hdpi",72),("xhdpi",96),("xxhdpi",144),("xxxhdpi",192)):
    img = icon.resize((px, px), Image.LANCZOS)
    for name in ("ic_launcher.webp","ic_launcher_round.webp"):
        p = f"{res}/mipmap-{d}/{name}"
        if os.path.exists(p): img.save(p, "WEBP", quality=95)
