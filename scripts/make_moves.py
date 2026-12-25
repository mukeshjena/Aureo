"""Makes the moving signs of Chat, Code and Pilot from their loops: python scripts/make_moves.py [NAME...]
(needs ffmpeg)

A loop is `assets/img/moves/NAME.webm`: 720 px, 60 pictures a second, clear ground. In it the sign
is drawn, rests, and is wiped away again. Chat's loop shows its dark tile too; the others do not,
so the tile of Code is `code-tile.webp`. Made from them, in the same folder:
  NAME-loop.anim  wiped away and drawn again without a pause, for small places while a model works
  NAME-draw.anim  the sign is drawn once and stays
  NAME-icon.anim  the loop with its rests on the tile, for opening pages
  pilot-tab.anim  as pilot-draw, for the bottom bar
  pilot-wave.anim the petals ripple and never leave, for listening and speaking
assets/android/splash/aureo_splash.webp  the crescent is drawn once, for the opening of the app
An `.anim` is an ordinary moving WebP. `dx` would keep only the first picture of a `.webp`; what it does
not know it copies as it is.
The signs have `ROOM` around them for what flies past their edge; `.sign.move` in CSS undoes it.
"""
import subprocess
import sys
from concurrent.futures import ProcessPoolExecutor

import numpy as np
from PIL import Image

HOME = "assets/img/moves"
SIDE = 720
ROOM = 1.25
# Where the first line shows, a picture in the first rest, the last one of the last rest, and where
# the sign is gone.
CUTS = {"chat": (22, 100, 186, 240), "code": (44, 108, 180, 236), "pilot": (12, 103, 171, 234)}
WAVE = (103, 171)
# The crescent, from where its light starts to move until it rests.
SPLASH = (34, 112)
# The tiles of Chat and Code in the picture.
TILES = {"chat": (52, 56, 660, 664), "code": (59, 60, 657, 663)}


def frames(name):
    raw = subprocess.run(
        ["ffmpeg", "-v", "error", "-c:v", "libvpx-vp9", "-i", f"{HOME}/{name}.webm", "-f", "rawvideo", "-pix_fmt", "rgba", "-"],
        capture_output=True, check=True).stdout
    return np.frombuffer(raw, np.uint8).reshape(-1, SIDE, SIDE, 4)


def richer(px):
    """As in make_marks.py: the pale parts in enough green to be seen on white."""
    hsv = np.asarray(Image.fromarray(px).convert("HSV")).astype(float)
    pale = np.clip(1 - hsv[..., 1] / 115, 0, 1)
    hsv[..., 0] += (98 - hsv[..., 0]) * pale
    hsv[..., 1] += (100 - hsv[..., 1]) * pale
    hsv[..., 2] *= 1 - 0.1 * pale
    return np.asarray(Image.fromarray(hsv.astype("uint8"), "HSV").convert("RGB"))


def off_tile(shots, rest):
    """Chat's sign without its tile: what differs from the empty tile, as a colour and how much of it."""
    dark = np.concatenate([shots[:20], shots[-12:]])[..., :3].min(axis=0).astype(float)
    full = shots[rest][..., :3].astype(float)
    way = full - dark
    size = (way ** 2).sum(axis=2)
    sign = size > 60 ** 2
    for shot in shots:
        now = shot[..., :3].astype(float)
        more = now - dark
        part = np.where(sign, (more * way).sum(axis=2) / np.maximum(size, 1), 0)
        light = np.where(more > 9, more / (255 - dark), 0).max(axis=2)
        alpha = np.clip(np.maximum(part, light), 0, 1)
        alpha[alpha < 0.03] = 0
        colour = dark + more / np.maximum(alpha, 0.03)[..., None]
        yield np.dstack([richer(colour.clip(0, 255).astype("uint8")), (alpha * 255).astype("uint8")])


def cut(shot, box, side):
    """Cut and made smaller with the colours weighed by how solid they are, so edges stay clean."""
    img = Image.fromarray(shot).crop(box).convert("RGBa").resize((side, side), Image.LANCZOS)
    return img.convert("RGBA")


def save(job):
    path, pics, wait, loop = job
    times = [round((i + 1) * wait) - round(i * wait) for i in range(len(pics))]
    pics[0].save(path, "WEBP", save_all=True, append_images=pics[1:], duration=times, loop=loop,
                 quality=86 if pics[0].width < 260 else 76, alpha_quality=90, method=4, minimize_size=False)


def jobs(name):
    shots = frames(name)
    if name == "splash":
        pics = [cut(shots[i], (0, 0, SIDE, SIDE), 600) for i in range(SPLASH[0], SPLASH[1] + 1)]
        return [("assets/android/splash/aureo_splash.webp", pics, 1000 / 60, 1)]
    first, rest, again, gone = CUTS[name]
    count = len(shots)
    round_trip = [*range(again, gone), *range(first, rest + 1)]
    out = []
    if name in TILES:
        box, tile = TILES[name], None
        if name == "code":
            tile = Image.open(f"{HOME}/code-tile.webp").convert("RGBA").resize((240, 240), Image.LANCZOS)
        whole = [cut(shots[i], box, 240) for i in range(count)]
        if tile:
            whole = [Image.alpha_composite(tile, p) for p in whole]
        # It starts as the first line shows, not on an empty tile.
        out.append((f"{HOME}/{name}-icon.anim", whole[first:gone], 1000 / 60, 0))
    if name == "chat":
        shots = np.stack(list(off_tile(shots, rest)))
    # The still sign has a margin of 4 in 100: the same here, so that one can take the other's place.
    ys, xs = np.where(shots[rest][..., 3] > 128)
    side = max(np.ptp(xs), np.ptp(ys)) * 1.04 * ROOM
    x, y = (xs.min() + xs.max()) / 2, (ys.min() + ys.max()) / 2
    box = tuple(round(v) for v in (x - side / 2, y - side / 2, x + side / 2, y + side / 2))
    big = name == "pilot"
    px, skip = (260, 1) if big else (108, 2)
    small = {i: cut(shots[i], box, px) for i in range(count)}
    out.append((f"{HOME}/{name}-loop.anim", [small[i] for i in round_trip[::skip]], 1000 / 60 * skip, 0))
    out.append((f"{HOME}/{name}-draw.anim", [small[i] for i in range(first, rest + 1, skip)] + [small[rest]], 1000 / 60 * skip, 1))
    if big:
        out.append((f"{HOME}/{name}-tab.anim", [cut(shots[i], box, 108) for i in range(first, rest + 1, 2)] + [cut(shots[rest], box, 108)], 1000 / 30, 1))
        out.append((f"{HOME}/{name}-wave.anim", [small[i] for i in range(*WAVE)], 1000 / 60, 0))
    return out


def make(name):
    for job in jobs(name):
        save(job)
        print(job[0], len(job[1]), "pictures")


if __name__ == "__main__":
    with ProcessPoolExecutor(3) as pool:
        list(pool.map(make, sys.argv[1:] or [*CUTS, "splash"]))
