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
from PIL import Image, ImageDraw, ImageFilter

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


# --- Physical layout of the user's Noir x Yunzii IF98 Pro (white), units of 1u ---
# Source: the user's own top-down photo (2026-12-03). 1800 layout, 98 physical keys: Home/End/PgUp/PgDn sit
# above the numpad (no nameplate on this unit). Order = k1..k98 from the vendor defaultkeyfunc.json.
ARROW_DROP = 0.1  # arrow cluster sits slightly lower than its row


def layout():
    np_ = 15.25  # numpad / nav block starts after a 0.25u gap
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


# Keycap legends as printed on the user's board (photo). (style, main, sub)
#   alpha: one big glyph top-left | dual: shifted glyph over base glyph | numpad: digit + small sub-legend
#   mod: word(s) left, mid-height | small: F-row / nav word top-left | center: arrow glyph centred
def legend(kid, name):
    n = int(kid[1:])
    dual = {18: ("~", "`"), 19: ("!", "1"), 20: ("@", "2"), 21: ("#", "3"), 22: ("$", "4"), 23: ("%", "5"),
            24: ("^", "6"), 25: ("&", "7"), 26: ("*", "8"), 27: ("(", "9"), 28: (")", "0"), 29: ("_", "-"),
            30: ("+", "="), 47: ("{", "["), 48: ("}", "]"), 49: ("|", "\\"), 64: (":", ";"), 65: ('"', "'"),
            78: ("<", ","), 79: (">", "."), 80: ("?", "/")}
    numpad = {50: ("7", "Home"), 51: ("8", "↑"), 52: ("9", "PgUp"), 67: ("4", "←"), 68: ("5", ""), 69: ("6", "→"),
              83: ("1", "End"), 84: ("2", "↓"), 85: ("3", "PgDn"), 97: ("0", "Ins"), 98: (".", "Del")}
    mods = {31: "← Backspace", 32: "Num\nLock", 36: "Tab", 54: "Caps Lock", 66: "↵ Enter", 70: "⇧ Shift",
            81: "⇧ Shift", 86: "Enter", 87: "Control", 88: "Win", 89: "Alt", 91: "Alt", 92: "Fn", 93: "Ctrl"}
    small = {1: "ESC", 14: "Home", 15: "End", 16: "PgUp", 17: "PgDn", 33: "Print", 34: "×", 35: "−", 53: "+"}
    center = {82: "↑", 94: "←", 95: "↓", 96: "→", 90: ""}
    if n in dual:
        return ("dual",) + dual[n]
    if n in numpad:
        return ("numpad",) + numpad[n]
    if n in mods:
        return ("mod", mods[n], "")
    if n in small:
        return ("small", small[n], "")
    if 2 <= n <= 13:
        return ("small", name, "")
    if n in center:
        return ("center", center[n], "")
    return ("alpha", name, "")


# Keycap colours of the white unit (photo). Device-render colours, not UI tokens.
CAP_CREAM, CAP_GREY, CAP_DARK = "#EEEAD9", "#C9CAC3", "#3A3E41"
CASE, CASE_EDGE, LEGEND_DARK = "#F3F1E7", "#D8D5C7", "#16191C"
DARK = {"k1", "k66", "k82", "k86", "k90", "k94", "k95", "k96"}  # Esc, Enter, arrows, KP Enter, Space
GREY = {"k6", "k7", "k8", "k9", "k14", "k15", "k16", "k17", "k31", "k32", "k33", "k34", "k35", "k36", "k53",
        "k54", "k70", "k81", "k87", "k88", "k89", "k91", "k92", "k93"}  # F5-F8, nav, numpad ops, modifiers
CASE_PAD = 14  # px of case around the keys


def cap_colour(kid):
    return CAP_DARK if kid in DARK else CAP_GREY if kid in GREY else CAP_CREAM


def keys(u=46, gap=5):
    data = json.loads(KEYFILE.read_text(encoding="utf-8"))["keyboard"]
    ids = sorted((k for k in data if re.fullmatch(r"k\d+", k)), key=lambda k: int(k[1:]))
    geo = layout()
    assert len(ids) == len(geo) == 98, (len(ids), len(geo))
    res = []
    for kid, (x, y, w, h) in zip(ids, geo):
        name = data[kid]["name"]
        res.append({"id": kid, "name": name, "legend": legend(kid, name), "cap": cap_colour(kid),
                    "x": round(CASE_PAD + x * u + gap / 2), "y": round(CASE_PAD + y * u + gap / 2),
                    "w": round(w * u - gap), "h": round(h * u - gap)})
    return res


def board_size(ks):
    return (max(k["x"] + k["w"] for k in ks) + CASE_PAD + 2, max(k["y"] + k["h"] for k in ks) + CASE_PAD + 2)


def face(k):
    """Keycap top face (cherry-style: inset, shifted up)."""
    return k["x"] + 3, k["y"] + 2, k["x"] + k["w"] - 3, k["y"] + k["h"] - 6


def keyboard(ks, led=None, selected=None, drift=(), pitch=3):
    """Top-down white IF98 Pro. Keycaps are not shine-through, so the LED of each key shows as a
    halftone glow on the white plate around the cap and a tint on the cap skirt. led(key) -> (r, g, b) or None."""
    w, h = board_size(ks)
    img = Image.new("RGBA", (w * SS, h * SS), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    S = lambda *v: [x * SS for x in v]
    d.rounded_rectangle(S(1, 1, w - 1, h - 1), radius=12 * SS, fill=rgb(CASE), outline=rgb(CASE_EDGE), width=SS)
    if led:
        # glow: each key's colour, a bit larger than the cap and pushed down (south-facing LEDs), blurred
        col = Image.new("RGB", (w, h), (0, 0, 0))
        msk = Image.new("L", (w, h), 0)
        dc, dm = ImageDraw.Draw(col), ImageDraw.Draw(msk)
        for k in ks:
            box = [k["x"] - 2, k["y"], k["x"] + k["w"] + 2, k["y"] + k["h"] + 3]
            dc.rounded_rectangle(box, radius=5, fill=led(k))
            dm.rounded_rectangle(box, radius=5, fill=255)
        col = col.filter(ImageFilter.GaussianBlur(2))
        msk = np.asarray(msk.filter(ImageFilter.GaussianBlur(1.6)), np.float32) / 255
        cola = np.asarray(col, np.float32)
        for cy in range(1, h, pitch):
            for cx in range(1, w, pitch):
                a = float(msk[cy, cx])
                if a < 0.18:
                    continue
                c = tuple(int(min(255, v / max(a, 0.35))) for v in cola[cy, cx])
                r = 0.3 + 1.0 * a ** 1.2
                d.ellipse(S(cx - r, cy - r, cx + r, cy + r), fill=c)
    for k in ks:
        x0, y0, x1, y1 = k["x"], k["y"], k["x"] + k["w"], k["y"] + k["h"]
        sel = k["id"] == selected
        cap = rgb(INK) if sel else rgb(k["cap"])
        if sel:  # ring in the gap: selection reads even on dark caps
            d.rounded_rectangle(S(x0 - 3, y0 - 3, x1 + 3, y1 + 3), radius=6 * SS, outline=rgb(INK), width=2 * SS)
        skirt = lerp(cap, (0, 0, 0), 0.12)
        if led and not sel:
            skirt = lerp(skirt, led(k), 0.22)  # light leaking at the cap skirt
        d.rounded_rectangle(S(x0, y0, x1, y1), radius=4 * SS, fill=skirt)
        fx0, fy0, fx1, fy1 = face(k)
        d.rounded_rectangle(S(fx0, fy0, fx1, fy1), radius=3 * SS, fill=lerp(cap, (255, 255, 255), 0.08))
        if k["id"] in drift:  # corner tag = entry differs from default
            tag = rgb(PAPER) if sel or k["cap"] == CAP_DARK else rgb(INK)
            d.polygon([(x1 * SS - 10 * SS, y0 * SS), (x1 * SS - 2 * SS, y0 * SS), (x1 * SS, y0 * SS + 2 * SS),
                       (x1 * SS, y0 * SS + 10 * SS)], fill=tag)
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
    """Keycap legends as SVG <text> (Segoe UI) so FigCraft imports them as editable text layers."""
    esc = lambda t: t.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;").replace('"', "&quot;")
    rows = []

    def t(x, y, s, size, weight, fill, anchor="start"):
        rows.append(f'<text x="{x:.1f}" y="{y:.1f}" font-family="Segoe UI" font-size="{size}" font-weight="{weight}" '
                    f'fill="{fill}" text-anchor="{anchor}">{esc(s)}</text>')

    for k in ks:
        style, main, sub = k["legend"]
        if not main:
            continue
        fill = PAPER if k["id"] == selected or k["cap"] == CAP_DARK else LEGEND_DARK
        fx0, fy0, fx1, fy1 = face(k)
        if style == "alpha":
            t(fx0 + 4, fy0 + 14, main, 13, 700, fill)
        elif style == "dual":
            t(fx0 + 4, fy0 + 11, main, 10, 600, fill)
            t(fx0 + 4, fy0 + 24, sub, 10, 600, fill)
        elif style == "numpad":
            t(fx0 + 4, fy0 + 14, main, 13, 700, fill)
            if sub:
                t(fx0 + 4, fy1 - 3, sub, 7.5, 600, fill)
        elif style == "mod":
            if k["h"] > 60:  # tall keypad Enter: legend near the bottom
                t(fx1 - 4, fy1 - 8, main, 8.5, 600, fill, "end")
            else:
                lines = main.split("\n")
                for i, line in enumerate(lines):
                    t(fx0 + 4, (fy0 + fy1) / 2 + 3 + (i - (len(lines) - 1) / 2) * 10, line, 8.5, 600, fill)
        elif style == "small":
            t(fx0 + 4, fy0 + 11, main, 8.5, 600, fill)
        else:  # centre
            t((fx0 + fx1) / 2, (fy0 + fy1) / 2 + 5, main, 13, 700, fill, "middle")
    head = f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">'
    path.write_text("\n".join([head, *rows, "</svg>", ""]), encoding="utf-8")


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    U = 46
    ks = keys(U)
    KW, KH = board_size(ks)
    (OUT / "keys.json").write_text(json.dumps({"unit": U, "width": KW, "height": KH, "keys": ks}, indent=1))

    def led(k):  # rainbow across the board like the user's photo: blue (left) -> green -> yellow -> red (right)
        hue = 0.6 * (1 - (k["x"] + k["w"] / 2) / KW)
        return tuple(round(c * 255) for c in colorsys.hsv_to_rgb(hue, 0.85, 1.0))

    keyboard(ks, led).save(OUT / "lighting-keyboard.png")

    drift = {"k14", "k15", "k33"}  # level1.json differs from default (docs/findings-log.md)
    keyboard(ks, selected="k15", drift=drift).save(OUT / "keymap-keyboard.png")
    labels_svg(ks, KW, KH, OUT / "labels-lighting.svg")
    labels_svg(ks, KW, KH, OUT / "labels-keymap.svg", selected="k15")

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
