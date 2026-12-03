# App Design Direction

> **Update 2026-12-03:** design moves from Figma to **FigCraft** (file to live at `design/noir.figcraft`). The palette below is superseded by the halftone reference palette (cool ink + bone paper, round-dot halftone instead of ASCII glyphs). Layout and screen list below still apply.
>
> | Token | Value | Use |
> |-------|-------|-----|
> | color/ink | #080F19 | window background |
> | color/slate | #525D5D | dark halftone tone, borders |
> | color/sage | #8D9490 | mid tone, muted text |
> | color/silver | #BEC1B9 | light mid tone |
> | color/bone | #E6E7DA | secondary text, light tone |
> | color/paper | #FBF9E9 | primary text, active fills |
>
> Halftone: round dots on a ~11 px grid (at 1125 px wide reference), dot radius = tone. Colour only where it means LED colour.

Old Figma file (frozen, tokens/components only): https://www.figma.com/design/s34wAgt5v8TjAjSRtl8ef4 ("Noir Keyboard App")

## Concept

Inspired by an ASCII/dot-matrix halftone rendering of a wave: everything is built from monospace glyphs on pure black. The UI chrome stays monochrome; color appears only where it means LED color (keyboard preview, color picker).

- Pixel = glyph. Density ramp ` . : 0 O` stands in for brightness.
- Keycaps render as a small glyph grid; glyph fill = that key's LED color.
- Selection = inverted block (white fill, black text), like a terminal cursor.
- Sliders are ASCII bars: `■■■■■■■■····` (40 cells).

## Tokens (Figma variables, collection `Noir`, mode `Dark`)

| Token | Value | Use |
|-------|-------|-----|
| color/bg | #000000 | window background |
| color/surface | #0A0A0A | panels, keycaps |
| color/surface-2 | #141414 | selected tile |
| color/border | #262626 | default strokes |
| color/border-strong | #4A4A4A | secondary buttons |
| color/fg | #F2F2F2 | primary text, active fills |
| color/fg-muted | #8C8C8C | secondary text |
| color/fg-dim | #4D4D4D | idle glyphs |
| color/on-accent | #000000 | text on white fills |
| color/ok / warn / danger | #7CFFA0 / #FFC857 / #FF5C5C | status only |
| space/4..32, radius/sm 2, radius/md 4 | | |

Type: JetBrains Mono only. Styles: display 28 ExtraBold, title 14 Bold, body 13, body-strong 13 Medium, label 11 Medium uppercase +8%, caption 11, glyph 8/8.

## Components (built)

Key, NavItem (Default/Active), Button (Primary/Secondary/Danger), StatusChip, Slider, EffectTile (Selected True/False).

## Screens (not built yet, 1280x800 window)

Shell: 40px title bar (wordmark `NOIR//IF98`, StatusChip, window controls) + 220px left rail (01 LIGHTING, 02 KEYMAP, 03 MACROS (disabled), 04 DEVICE; small ASCII wave at bottom).

1. **Lighting**: 98-key dot-matrix preview (19u wide, 6 rows, numpad right; layout from vendor `defaultkeyfunc.json` order), effect grid (STATIC, BREATHE, WAVE, RIPPLE, REACTIVE, SPECTRUM, STARFIELD, RAIN, CUSTOM), parameters (brightness, speed, direction, colors), `[ APPLY TO DEVICE ]`.
2. **Keymap**: mode switch HOST (SAFE) / ONBOARD (LOCKED until backup+restore verified), keyboard with selected key inverted and remapped keys tagged, side panel (selected key, HID usage, assign target), "Detected drift" card listing the `level1.json` remaps (Del/End → Home, KP / → PrtSc).
3. **Device**: large procedural ASCII wave, model / VID:PID / firmware / interface (unknowns shown as `—`), connection modes (WIRED active, 2.4G and BT later), backups list, raw HID packet log (hex).
