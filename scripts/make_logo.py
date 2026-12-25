"""Cuts the app's pictures of its logo out of the artwork: python scripts/make_logo.py ARTWORK.png

The artwork is a square with round corners on black, with a crescent of light in it. Made from it:
  assets/img/icon.png       the icon with transparent corners, for the app's own pages
  assets/img/icon-full.png  the same without corners or rim, for Android, which cuts its own shape
  assets/img/logo-hi.png    the crescent alone as transparency, for marks in one colour
"""
import sys
import numpy as np
from PIL import Image, ImageDraw, ImageFilter
from scipy import ndimage

art = Image.open(sys.argv[1]).convert("RGB")
px = np.asarray(art).astype(float)
bright = px.max(axis=2)

# The icon: everything that is not the black around it.
labels, _ = ndimage.label(bright < 26)
shape = ndimage.binary_fill_holes(labels != labels[0, 0])
shape = ndimage.binary_opening(shape, iterations=2)
ys, xs = np.where(shape)
box = (int(xs.min()), int(ys.min()), int(xs.max()) + 1, int(ys.max()) + 1)
print("icon at", box)

soft = Image.fromarray((ndimage.binary_erosion(shape, iterations=2) * 255).astype("uint8"))
icon = art.convert("RGBA")
icon.putalpha(soft.filter(ImageFilter.GaussianBlur(1.1)))
icon.crop(box).resize((512, 512), Image.LANCZOS).save("assets/img/icon.png", optimize=True)

# Without its light rim, and the colours of its edge carried on into the corners and beyond.
inner = ndimage.binary_erosion(shape, iterations=14)
near = ndimage.distance_transform_edt(~inner, return_distances=False, return_indices=True)
filled = px[near[0], near[1]]
smooth = np.stack([ndimage.gaussian_filter(filled[..., c], 26) for c in range(3)], axis=2)
part = np.clip(ndimage.distance_transform_edt(~inner) / 24, 0, 1)[..., None]
full = Image.fromarray((filled * (1 - part) + smooth * part).clip(0, 255).astype("uint8"))
full.crop(box).resize((768, 768), Image.LANCZOS).save("assets/img/icon-full.png", optimize=True)

# The crescent: a circle, less the dark disc before it. Its inner edge is read from the picture.
CX, CY, R = 626.0, 846.0, 380.0
turns, inside = [], []
for deg in range(-172, -12, 2):
    a = np.radians(deg)
    r = np.arange(R - 4, R - 120, -1.0)
    line = ndimage.map_coordinates(ndimage.gaussian_filter(bright, 1.5), [CY + r * np.sin(a), CX + r * np.cos(a)], order=1)
    fall = np.convolve(line[:-6] - line[6:], np.ones(3) / 3, "same")
    if fall.max() > 6:
        turns.append(deg)
        inside.append(r[int(fall.argmax()) + 3])
fit = np.poly1d(np.polyfit(turns, inside, 6, w=np.where(np.abs(np.array(turns) + 90) < 75, 1.0, 0.6)))
print("inner edge read at", len(turns), "places, off by", round(float(np.abs(fit(turns) - inside).mean()), 1), "px")
BIG = 4
size = int(R * 2.08) * BIG
mid = size / 2
arc = [(mid + BIG * R * np.cos(np.radians(d)), mid + BIG * R * np.sin(np.radians(d))) for d in np.arange(-190, 2, 0.5)]
back = [(mid + BIG * min(R, fit(np.clip(d, turns[0], turns[-1]))) * np.cos(np.radians(d)), mid + BIG * min(R, fit(np.clip(d, turns[0], turns[-1]))) * np.sin(np.radians(d))) for d in np.arange(1.5, -190.5, -0.5)]
mark = Image.new("L", (size, size), 0)
ImageDraw.Draw(mark).polygon(arc + back, fill=255)
# Its left end fades out, as in the picture.
yy, xx = np.mgrid[0:size, 0:size]
angle = np.degrees(np.arctan2(yy - mid, xx - mid))
angle = np.where(angle > 90, angle - 360, angle)
fade = np.clip((angle + 189) / 40, 0, 1) * np.clip((4 - angle) / 10, 0, 1)
alpha = Image.fromarray((np.asarray(mark) * fade).astype("uint8"))
alpha = alpha.resize((512, 512), Image.LANCZOS)
Image.merge("LA", (Image.new("L", alpha.size, 0), alpha)).save("assets/img/logo-hi.png", optimize=True)
