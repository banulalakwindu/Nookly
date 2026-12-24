"""The Store page's logos (store/logos/): Nookly's mark, as logo_pixels in
src/gfx.rs draws it, on its own ink from edge to edge.
Run: python store/logos.py (needs numpy and Pillow)."""
import os
import numpy as np
from PIL import Image, ImageDraw, ImageFont

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "logos")
INK = (42, 38, 62), (17, 16, 25)
AMBER = (255, 196, 74), (255, 128, 56)
TEAL = (92, 225, 210)
SS = 3


def mix(a, b, t):
    return np.asarray(a, float) * (1 - t[..., None]) + np.asarray(b, float) * t[..., None]


def draw(w, h, unit, cy):
    """The mark's 32-unit grid is `unit` px a step, its middle at `cy` px."""
    px, py = np.meshgrid((np.arange(w * SS) + 0.5) / SS, (np.arange(h * SS) + 0.5) / SS)
    x, y = (px - w / 2) / unit + 16, (py - cy) / unit + 17
    light = np.hypot(x - 16, y - 22.4)
    c = mix(*INK, py / h)
    glow = np.exp(-((light / 4.5) ** 2)) * 0.35
    c = c * (1 - glow[..., None]) + np.array(TEAL) * glow[..., None]
    arc = np.where(y <= 15, np.abs(np.hypot(x - 16, y - 15) - 6), 1e9)
    leg = lambda lx: np.hypot(x - lx, y - y.clip(15, 25))
    n = np.minimum(np.minimum(arc, leg(10)), leg(22)) <= 2.4
    c[n] = mix(*AMBER, ((y - 9) / 16).clip(0, 1))[n]
    c[light <= 2.5] = TEAL
    c = c.reshape(h, SS, w, SS, 3).mean((1, 3))
    return Image.fromarray(c.round().astype("uint8"))


os.makedirs(OUT, exist_ok=True)
draw(1080, 1080, 1080 / 32, 540).save(f"{OUT}/box-1080.png")
draw(300, 300, 300 / 32, 150).save(f"{OUT}/tile-300.png")
p = draw(1440, 2160, 40, 900)
d = ImageDraw.Draw(p)
fonts = os.path.join(os.environ["WINDIR"], "Fonts")
d.text((720, 1500), "Nookly Notch", font=ImageFont.truetype(f"{fonts}/seguisb.ttf", 150), fill="white", anchor="mm")
p.save(f"{OUT}/poster-1440x2160.png")
