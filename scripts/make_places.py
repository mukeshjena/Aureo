"""Cuts the signs of Source Control, Terminal and More out of pictures of about 350 pixels:
python scripts/make_places.py SOURCE.png TERMINAL.png MORE.png

Each picture shows a tile with round corners on black. Made from it:
  assets/img/NAME-icon.png  the tile with transparent corners, for opening pages (not for More)
  assets/img/NAME-mark.png  the sign alone, for menus and small places
"""
import sys
import numpy as np
from PIL import Image, ImageDraw, ImageFilter
from scipy import ndimage

# The pictures are small, so they are cut at a multiple of their size: that keeps the edges smooth.
BIG = 4


def carried_on(px, inside):
    """The colours at the edge of `inside`, carried on outside of it."""
    near = ndimage.distance_transform_edt(~inside, return_distances=False, return_indices=True)
    return px[near[0], near[1]]


def save(px, shape, room, side, name):
    """Puts what `shape` covers into the middle of a square, with its own colours up to the edge."""
    colours = carried_on(px, ndimage.binary_erosion(shape, iterations=BIG))
    img = Image.fromarray(colours.clip(0, 255).astype("uint8")).convert("RGBA")
    img.putalpha(Image.fromarray((shape * 255).astype("uint8")).filter(ImageFilter.GaussianBlur(BIG * 0.5)))
    ys, xs = np.where(shape)
    full = int(max(np.ptp(xs), np.ptp(ys)) * room)
    left, top = (xs.min() + xs.max() - full) // 2, (ys.min() + ys.max() - full) // 2
    box = (int(left), int(top), int(left) + full, int(top) + full)
    img.crop(box).resize((side, side), Image.LANCZOS).save(f"assets/img/{name}.png", optimize=True)


def rounder(shape, by):
    """Takes the steps out of an edge that was found pixel by pixel."""
    return ndimage.gaussian_filter(shape.astype(float), by) > 0.5


def inner_part(shape):
    """The part of `shape` in the middle of the picture."""
    parts, _ = ndimage.label(shape)
    h, w = shape.shape
    middle = parts[h * 2 // 5 : h * 3 // 5, w * 2 // 5 : w * 3 // 5]
    return ndimage.binary_fill_holes(parts == np.bincount(middle[middle > 0]).argmax())


def diamond(px):
    return rounder(inner_part(px.max(axis=2) > 60), BIG)


def window(px):
    """The window has no edge at its lower end, so its outline is given."""
    out = Image.new("L", (px.shape[1], px.shape[0]), 0)
    ImageDraw.Draw(out).rounded_rectangle([v * BIG for v in (98, 106, 332, 297)], 52 * BIG, fill=255)
    return np.asarray(out) > 0


def stack(px):
    """The sheets have more colour than their shadow. At the lower left their rim is as pale as the
    ground; both sides are alike, so there the right one is taken, turned over."""
    colour = px.max(axis=2) - px.min(axis=2)
    yy, xx = np.mgrid[0 : px.shape[0], 0 : px.shape[1]] / BIG
    room = (yy > 85) & (yy < 286) & (xx > 80) & (xx < 268)
    pink = (np.abs(px - [223.0, 206.0, 251.0]).sum(axis=2) > 34) & (xx < 125) & (yy < 180)
    sheets = room & (np.where(xx < 140, colour > 72, colour > 104) | pink)
    middle = int(174.6 * BIG)
    turned = np.zeros_like(sheets)
    turned[:, : middle + 1] = sheets[:, middle : 2 * middle + 1][:, ::-1]
    sheets = np.where((xx < 174.6) & (yy > 168), turned, sheets)
    return rounder(inner_part(sheets), BIG * 1.2)


for (name, sign), path in zip((("source", diamond), ("terminal", window), ("more", stack)), sys.argv[1:4]):
    small = Image.open(path).convert("RGB")
    px = np.asarray(small.resize((small.width * BIG, small.height * BIG), Image.LANCZOS)).astype(float)
    if name != "more":
        tile = rounder(inner_part(px.max(axis=2) > 9), BIG * 2)
        save(px, ndimage.binary_erosion(tile, iterations=BIG), 1.0, 256, f"{name}-icon")
    save(px, sign(px), 1.04, 192, f"{name}-mark")
