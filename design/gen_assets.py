"""Generate halftone PNG assets for the FigCraft design (design/noir.figcraft).

Run from the repo root:  python design/gen_assets.py
Outputs go to design/assets/. Deterministic (fixed seeds), so re-running gives the same files.
Also writes design/assets/keys.json: per-key geometry (px, relative to the keyboard image) and label.
"""
import colorsys
import json
import math
import re
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "design" / "assets"
KEYFILE = ROOT / "backups" / "vendor-profiles-20261203-202611" / "defaultkeyfunc.json"

INK, SLATE, SAGE, SILVER, BONE, PAPER = "#080F19", "#525D5D", "#8D9490", "#BEC1B9", "#E6E7DA", "#FBF9E9"
SS = 4  # supersampling factor for anti-aliased dots
PITCH = 11  # halftone dot pitch, px


def rgb(h):
    h = h.lstrip("#")
    return tuple(int(h[i:i + 2], 16) for i in (0, 2, 4))


def lerp(a, b, t):
    return tuple(round(x + (y - x) * t) for x, y in zip(a, b))


def ramp(t):
    """Tone 0..1 -> dot colour: slate (dark) -> silver -> bone (light)."""
    stops = [rgb(SLATE), rgb(SAGE), rgb(SILVER), rgb(BONE)]
    t = min(max(t, 0.0), 1.0) * (len(stops) - 1)
    i = min(int(t), len(stops) - 2)
    return lerp(stops[i], stops[i + 1], t - i)


def fbm(w, h, seed, cells=4, octaves=5):
    """Smooth value noise in 0..1 (bicubic-upscaled random grids, summed per octave)."""
    rng = np.random.default_rng(seed)
    acc = np.zeros((h, w), np.float32)
    amp, total = 1.0, 0.0
    for o in range(octaves):
        gx, gy = cells * 2 ** o + 2, max(2, int(cells * 2 ** o * h / w) + 2)
        grid = Image.fromarray(rng.random((gy, gx)).astype(np.float32), "F")
        acc += amp * np.asarray(grid.resize((w, h), Image.BICUBIC))
        total += amp
        amp *= 0.5
    acc /= total
    return (acc - acc.min()) / (acc.max() - acc.min())


def halftone(tone, pitch=PITCH, bg=None):
    """Round-dot halftone of a tone map (h x w, 0..1). Dot area ~ tone. Transparent bg unless bg given."""
    h, w = tone.shape
    img = Image.new("RGBA", (w * SS, h * SS), rgb(bg) + (255,) if bg else (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    for cy in range(pitch // 2, h, pitch):
        for cx in range(pitch // 2, w, pitch):
            t = float(tone[cy, cx])
            r = math.sqrt(max(t, 0)) * pitch * 0.5
            if r < 0.7:
                continue
            d.ellipse([(cx - r) * SS, (cy - r) * SS, (cx + r) * SS, (cy + r) * SS], fill=ramp(t))
    return img.resize((w, h), Image.LANCZOS)


def cloud(w, h, seed, bias):
    """Cloudy-sky tone map; bias(y01) shifts density by height."""
    n = fbm(w, h, seed, cells=max(2, w // 170))
    y = np.linspace(0, 1, h, dtype=np.float32)[:, None]
    t = n + bias(y)
    return np.clip((t - 0.40) / 0.55, 0, 1) ** 1.6 * 0.85


# --- Physical layout of the Noir x Yunzii IF98 Pro (1800 layout, units of 1u) ---
# Source: top-down IF98 photo (TechPowerUp review, keyboard-1.jpg) and Noir white product photos (Tokopedia).
# Order = k1..k98 from the vendor defaultkeyfunc.json. k14..k17 (Del/End/PgUp/PgDn) have no physical key:
# that spot is the nameplate above the numpad (HYPOTHESIS: unpopulated matrix slots; numpad keys carry
# Del/End/PgUp/PgDn as secondary legends). They are drawn as ghost slots on the nameplate.
NAMEPLATE = ("k14", "k15", "k16", "k17")
ARROW_DROP = 0.2  # arrow cluster sits ~0.2u lower than its row


def layout():
    np_ = 15.25  # numpad starts after a 0.25u gap
    rows = [
        (0, [(0, 1)] + [(2 + i, 1) for i in range(4)] + [(6.5 + i, 1) for i in range(4)]
         + [(11 + i, 1) for i in range(4)] + [(np_ + i, 1) for i in range(4)]),
        (1.25, [(i, 1) for i in range(13)] + [(13, 2)] + [(np_ + i, 1) for i in range(4)]),
        (2.25, [(0, 1.5)] + [(1.5 + i, 1) for i in range(12)] + [(13.5, 1.5)]
         + [(np_ + i, 1) for i in range(3)] + [(np_ + 3, 1, 2)]),
        (3.25, [(0, 1.75)] + [(1.75 + i, 1) for i in range(11)] + [(12.75, 2.25)]
         + [(np_ + i, 1) for i in range(3)]),
        (4.25, [(0, 2.25)] + [(2.25 + i, 1) for i in range(10)] + [(12.25, 1.75), (14, 1, 1, ARROW_DROP)]
         + [(np_ + i, 1) for i in range(3)] + [(np_ + 3, 1, 2)]),
        (5.25, [(0, 1.25), (1.25, 1.25), (2.5, 1.25), (3.75, 6.25), (10, 1), (11, 1), (12, 1)]
         + [(13 + i, 1, 1, ARROW_DROP) for i in range(3)] + [(np_ + 1, 1), (np_ + 2, 1)]),
    ]
    out = []
    for y, keys in rows:
        for k in keys:
            h = k[2] if len(k) > 2 else 1
            dy = k[3] if len(k) > 3 else 0
            out.append((k[0], y + dy, k[1], h))
    return out


LABEL = {"Pg Up": "PGUP", "Pg Dn": "PGDN", "Backspace": "BKSP", "CapsLock": "CAPS",
         "Left": "←", "Right": "→", "Up": "↑", "Down": "↓", "Space": "", "Num": "NUM"}
LABEL_BY_ID = {"k92": "FN"}  # vendor file says "Win"; the physical key is Fn (photos)

# White colourway, mapped onto the palette (approximate, from product photos).
ACCENT = {"k1", "k66", "k82", "k86", "k90", "k94", "k95", "k96"}  # dark caps: Esc, Enter, arrows, KP Enter, Space
MODS = {"k18", "k31", "k32", "k33", "k34", "k35", "k36", "k49", "k53", "k54", "k70", "k81", "k87", "k88", "k89",
        "k91", "k92", "k93"}  # light-grey caps
CASE_PAD = 14  # px of white case around the keys


def cap_colour(kid):
    return SLATE if kid in ACCENT else SILVER if kid in MODS else BONE


def keys(u=46, gap=4):
    data = json.loads(KEYFILE.read_text(encoding="utf-8"))["keyboard"]
    ids = sorted((k for k in data if re.fullmatch(r"k\d+", k)), key=lambda k: int(k[1:]))
    geo = layout()
    assert len(ids) == len(geo) == 98, (len(ids), len(geo))
    res = []
    for kid, (x, y, w, h) in zip(ids, geo):
        name = data[kid]["name"]
        res.append({"id": kid, "name": name, "label": LABEL_BY_ID.get(kid, LABEL.get(name, name.upper())),
                    "physical": kid not in NAMEPLATE, "cap": cap_colour(kid),
                    "x": round(CASE_PAD + x * u + gap / 2), "y": round(CASE_PAD + y * u + gap / 2),
                    "w": round(w * u - gap), "h": round(h * u - gap)})
    return res


def board_size(ks):
    return (max(k["x"] + k["w"] for k in ks) + CASE_PAD + 2, max(k["y"] + k["h"] for k in ks) + CASE_PAD + 2)


def keyboard(ks, dot, selected=None, drift=(), pitch=6, top=17):
    """Top-down white IF98 Pro: paper case, bone/silver/slate caps, nameplate over the numpad.
    Each physical key carries a dot matrix below its label; dot(key, cx, cy) -> (colour, radius) or None."""
    w, h = board_size(ks)
    img = Image.new("RGBA", (w * SS, h * SS), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    S = lambda *v: [x * SS for x in v]
    d.rounded_rectangle(S(1, 1, w - 1, h - 1), radius=12 * SS, fill=rgb(PAPER), outline=rgb(SILVER), width=SS)
    plate = [k for k in ks if not k["physical"]]
    px0, py0 = min(k["x"] for k in plate), min(k["y"] for k in plate)
    px1, py1 = max(k["x"] + k["w"] for k in plate), max(k["y"] + k["h"] for k in plate)
    d.rounded_rectangle(S(px0, py0, px1, py1), radius=3 * SS, fill=rgb(INK))
    neb = halftone(cloud(px1 - px0, py1 - py0, 5, lambda y: 0.05 * y), pitch=5)  # tiny halftone sky on the plate
    img.alpha_composite(neb.resize(((px1 - px0) * SS, (py1 - py0) * SS)), (px0 * SS, py0 * SS))
    for k in plate:
        if k["id"] in drift:  # ghost slot outline: drifted entry with no physical key
            d.rounded_rectangle(S(k["x"] + 3, k["y"] + 3, k["x"] + k["w"] - 3, k["y"] + k["h"] - 3),
                                radius=2 * SS, outline=rgb(BONE), width=SS)
    for k in ks:
        if not k["physical"]:
            continue
        x0, y0, x1, y1 = k["x"], k["y"], k["x"] + k["w"], k["y"] + k["h"]
        sel = k["id"] == selected
        if sel:  # selection ring in the gap, then an inverted cap
            d.rounded_rectangle(S(x0 - 2, y0 - 2, x1 + 2, y1 + 2), radius=4 * SS, fill=rgb(INK))
        cap = INK if sel else k["cap"]
        d.rounded_rectangle(S(x0, y0, x1, y1), radius=3 * SS, fill=rgb(cap))
        d.rounded_rectangle(S(x0 + 2, y0 + 1, x1 - 2, y1 - 4), radius=2 * SS,
                            fill=lerp(rgb(cap), rgb(PAPER), 0.25))  # keycap top face
        if k["id"] in drift:
            d.polygon([(x1 * SS - 11 * SS, y0 * SS), (x1 * SS, y0 * SS), (x1 * SS, y0 * SS + 11 * SS)],
                      fill=rgb(PAPER if sel or cap == SLATE else INK))
        cols = max(1, (k["w"] - 8) // pitch)
        rws = max(1, (k["h"] - top - 6) // pitch)
        ox = x0 + (k["w"] - cols * pitch) / 2 + pitch / 2
        oy = y0 + top + (k["h"] - top - 6 - rws * pitch) / 2 + pitch / 2
        for j in range(rws):
            for i in range(cols):
                cx, cy = ox + i * pitch, oy + j * pitch
                res = dot(k, cx, cy)
                if not res:
                    continue
                col, r = res
                if sel:
                    col = rgb(PAPER)
                # dark rim keeps light LED colours readable on light caps
                d.ellipse(S(cx - r - 0.6, cy - r - 0.6, cx + r + 0.6, cy + r + 0.6), fill=lerp(col, (0, 0, 0), 0.45))
                d.ellipse(S(cx - r, cy - r, cx + r, cy + r), fill=col)
    return img.resize((w, h), Image.LANCZOS)


def effect(name, w=136, h=32, pitch=6, colour=BONE):
    """Small monochrome preview pattern for an effect tile."""
    img = Image.new("RGBA", (w * SS, h * SS), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    rng = np.random.default_rng(len(name) * 7919)
    rand = rng.random((h // pitch + 1, w // pitch + 1))
    for j, cy in enumerate(range(pitch // 2, h, pitch)):
        for i, cx in enumerate(range(pitch // 2, w, pitch)):
            u, v = cx / w, cy / h
            t = {
                "STATIC": 0.55,
                "BREATHE": 1 - min(1, math.hypot(u - 0.5, (v - 0.5) * h / w) * 2.6),
                "WAVE": 0.5 + 0.5 * math.sin(u * 2 * math.pi * 2 - v * 2),
                "RIPPLE": 0.5 + 0.5 * math.cos(math.hypot(u - 0.3, (v - 0.5) * h / w) * 60),
                "REACTIVE": max(0, 1 - math.hypot(u - 0.62, (v - 0.4) * h / w) * 7),
                "SPECTRUM": u,
                "STARFIELD": 1.0 if rand[j, i] > 0.86 else 0.0,
                "RAIN": max(0, 1 - ((v + rand[0, i] * 3) % 1.0) * 2.2) if rand[1, i] > 0.35 else 0,
                "CUSTOM": 1.0 if rand[j, i] > 0.5 else 0.2,
            }[name]
            r = math.sqrt(max(t, 0)) * pitch * 0.46
            if r < 0.5:
                r = 0.6  # keep a faint grid so the matrix is always visible
            d.ellipse([(cx - r) * SS, (cy - r) * SS, (cx + r) * SS, (cy + r) * SS],
                      fill=rgb(colour) if t > 0.05 else rgb(SLATE))
    return img.resize((w, h), Image.LANCZOS)


def slider(value, cells=40, pitch=10, h=12):
    w = cells * pitch
    img = Image.new("RGBA", (w * SS, h * SS), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    on = round(value * cells)
    for i in range(cells):
        cx, cy, r = i * pitch + pitch / 2, h / 2, 3.5 if i < on else 1.5
        d.ellipse([(cx - r) * SS, (cy - r) * SS, (cx + r) * SS, (cy + r) * SS],
                  fill=rgb(PAPER if i < on else SLATE))
    return img.resize((w, h), Image.LANCZOS)


def labels_svg(ks, w, h, path, selected=None):
    """Key labels as SVG <text> so FigCraft imports them as editable text layers."""
    esc = lambda t: t.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")
    rows = [f'<text x="{k["x"] + 5}" y="{k["y"] + 12}" font-family="Cascadia Mono" font-size="9" '
            f'fill="{PAPER if k["id"] == selected or k["cap"] == SLATE else INK}">{esc(k["label"])}</text>'
            for k in ks if k["label"] and k["physical"]]
    head = f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">'
    path.write_text("\n".join([head, *rows, "</svg>", ""]), encoding="utf-8")


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    U = 46
    ks = keys(U)
    KW, KH = board_size(ks)
    (OUT / "keys.json").write_text(json.dumps({"unit": U, "width": KW, "height": KH, "keys": ks}, indent=1))

    def led(k, cx, cy):  # rainbow wave: hue by x, dot size = wave brightness
        hue = (cx / KW * 0.85 + cy / KH * 0.08) % 1.0
        b = 0.5 + 0.5 * math.sin(cx / KW * math.pi * 3 - cy / KH * 1.5)
        return tuple(round(c * 255) for c in colorsys.hsv_to_rgb(hue, 0.85, 1.0)), 0.9 + 1.4 * b

    keyboard(ks, led).save(OUT / "lighting-keyboard.png")

    drift = {"k14", "k15", "k33"}  # level1.json remaps (docs/findings-log.md)

    def mono(k, cx, cy):
        return (rgb(SAGE), 1.0)

    keyboard(ks, mono, selected="k33", drift=drift).save(OUT / "keymap-keyboard.png")
    labels_svg(ks, KW, KH, OUT / "labels-lighting.svg")
    labels_svg(ks, KW, KH, OUT / "labels-keymap.svg", selected="k33")

    for name in ["STATIC", "BREATHE", "WAVE", "RIPPLE", "REACTIVE", "SPECTRUM", "STARFIELD", "RAIN", "CUSTOM"]:
        effect(name).save(OUT / f"fx-{name.lower()}.png")
    effect("WAVE", colour=INK).save(OUT / "fx-wave-selected.png")

    slider(0.75).save(OUT / "slider-75.png")
    slider(0.40).save(OUT / "slider-40.png")

    # Rail art: clouds denser toward the bottom.
    halftone(cloud(220, 264, 11, lambda y: y * 0.4 - 0.1)).save(OUT / "rail-cloud.png")
    # Device hero: wide cloudy sky, clearer band in the middle-left for the title.
    halftone(cloud(996, 220, 23, lambda y: 0.12 - np.abs(y - 0.6) * 0.35)).save(OUT / "device-hero.png")
    print("wrote", len(list(OUT.glob("*.png"))), "png to", OUT)


if __name__ == "__main__":
    main()
