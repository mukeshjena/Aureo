"""Cuts the signs of Code, Pilot and Chat out of their artwork:
python scripts/make_marks.py CODE.png PILOT.png CHAT.png

Each artwork is a tile with round corners on black, with a coloured sign in it. Made from it:
  assets/img/NAME-icon.png  the tile with transparent corners, for opening pages
  assets/img/NAME-full.png  the same without corners or rim, for Android, which cuts its own shape
  assets/img/NAME-mark.png  the sign alone in its colours, for menus and small places
"""
import sys
import numpy as np
from PIL import Image, ImageFilter
from scipy import ndimage

# How much colour (0 to 1) tells the sign from the pale tile under it. The tile of Chat is dark:
# there it is the light that tells them apart.
LINES = {"code": 0.48, "pilot": 0.32, "chat": 0.36}


def richer(px):
    """The nearly white parts of a sign made for a dark tile, in enough green to be seen on white."""
    hsv = np.asarray(Image.fromarray(px.clip(0, 255).astype("uint8")).convert("HSV")).astype(float)
    pale = np.clip(1 - hsv[..., 1] / 115, 0, 1)
    hsv[..., 0] += (98 - hsv[..., 0]) * pale
    hsv[..., 1] += (100 - hsv[..., 1]) * pale
    hsv[..., 2] *= 1 - 0.1 * pale
    return np.asarray(Image.fromarray(hsv.astype("uint8"), "HSV").convert("RGB")).astype(float)


def carried_on(px, inside):
    """The colours at the edge of `inside`, carried on outside of it."""
    near = ndimage.distance_transform_edt(~inside, return_distances=False, return_indices=True)
    return px[near[0], near[1]]


def save(px, alpha, box, side, name):
    img = Image.fromarray(px.clip(0, 255).astype("uint8")).convert("RGBA")
    img.putalpha(alpha)
    out = img.crop(box).resize((side, side), Image.LANCZOS)
    out.save(f"assets/img/{name}.png", optimize=True)


for (name, line), path in zip(LINES.items(), sys.argv[1:4]):
    px = np.asarray(Image.open(path).convert("RGB")).astype(float)
    high, low = px.max(axis=2), px.min(axis=2)

    labels, _ = ndimage.label(high < (22 if name == "chat" else 60))
    tile = ndimage.binary_opening(ndimage.binary_fill_holes(labels != labels[0, 0]), iterations=2)
    ys, xs = np.where(tile)
    box = (int(xs.min()), int(ys.min()), int(xs.max()) + 1, int(ys.max()) + 1)
    inner = ndimage.binary_erosion(tile, iterations=14)
    full = carried_on(px, inner)
    soft = Image.fromarray((ndimage.binary_erosion(tile, iterations=2) * 255).astype("uint8"))
    save(full, soft.filter(ImageFilter.GaussianBlur(1.1)), box, 256, f"{name}-icon")
    Image.fromarray(full.astype("uint8")).crop(box).resize((512, 512), Image.LANCZOS).save(
        f"assets/img/{name}-full.png", optimize=True)

    # The sign, with its own colour up to the edge so that nothing of the tile shines through.
    if name == "chat":
        sign = (high / 255 > line) & ndimage.binary_erosion(tile, iterations=120)
    else:
        sign = ((high - low) / np.maximum(high, 1) > line) & inner
    parts, count = ndimage.label(sign)
    sizes = ndimage.sum(sign, parts, range(1, count + 1))
    sign = np.isin(parts, 1 + np.where(sizes > 4000)[0])
    # Small gaps are closed; the open middle of a loop is not one.
    gaps, count = ndimage.label(~sign)
    small = 1 + np.where(ndimage.sum(~sign, gaps, range(1, count + 1)) < 2000)[0]
    sign |= np.isin(gaps, small)
    ys, xs = np.where(sign)
    side = int(max(np.ptp(xs), np.ptp(ys)) * 1.04)
    left, top = (xs.min() + xs.max() - side) // 2, (ys.min() + ys.max() - side) // 2
    colours = carried_on(px, ndimage.binary_erosion(sign, iterations=4))
    if name == "chat":
        colours = richer(colours)
    edge = Image.fromarray((sign * 255).astype("uint8")).filter(ImageFilter.GaussianBlur(1.2))
    save(colours, edge, (int(left), int(top), int(left) + side, int(top) + side), 256, f"{name}-mark")
    print(name, "tile", box, "sign", (int(xs.min()), int(ys.min()), int(xs.max()), int(ys.max())), "parts", int((sizes > 4000).sum()),
          "box", int(left), int(top), side)
