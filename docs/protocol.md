# Protocol

Source of truth for packet formats. Every entry is marked `CONFIRMED` (reproduced on the device) or `HYPOTHESIS` (inferred only).

**Status 2026-12-04: the apply transaction and the effect table record are CONFIRMED by a USB capture (`captures/20261204-static-red.txt`). The per-key frame is CONFIRMED for k1 (Esc) by `captures/20261204-custom-esc-blue.txt`; other keys' matrix positions are from static analysis.** Everything below comes from static analysis of the vendor `Driver.exe` 1.0.0.2 (SHA-256 `3511fdac…66be13`), because the vendor app hangs before it sends anything (findings-log, 2026-12-03). No packet here may be sent to the keyboard until a USB capture or a deliberate, user-approved single test confirms it.

## Transport (CONFIRMED)

- USB `05AC:024F`, HID interface 2 (`MI_02`), usage page `FF01`, no report IDs.
- Feature report: 8 bytes (9-byte buffer with the leading `00`).
- Output report: 64 bytes (65-byte buffer with the leading `00`).

## Command pattern (HYPOTHESIS)

The vendor app always does the same thing:

1. `HidD_SetFeature` with a 9-byte header: `00 OP a b c d e f g`.
2. `Sleep(50)`.
3. Zero or more 65-byte output reports (`WriteFile`), each `00` + 64 data bytes.

`OP` = header byte 1. Byte 6 looks like a start page in 64-byte units: each sender's page step equals its number of 64-byte reports.

| OP | Header (9 bytes) | Output reports | Sender in `Driver.exe` | Likely meaning |
|----|------------------|----------------|------------------------|----------------|
| `01` | `00 01 00 00 00 00 2C 00 14` | 7 | `0x443DA0` | Per-key colour frame (see below) |
| `01` | `00 01 00 00 00 40 00 00 14` | 6 | `0x445A30` | Lighting effect table (from `light.json`) |
| `01` | `00 01 00 00 00 00 00 00 14` | 1 | `0x446810` | Unknown, page 0 |
| `01` | page `08`, `0C`, `10`, `14` (`… 00 PP 00 14`) | 4 per page | `0x44D870`, `0x454DF0` | **Keymap.** Builds entries with `" 00 %x 00 %x"` and `" 06 %x 00 E0..E7"` (HID modifier usages) |
| `01` | page `1C`, `20`, `24`, `28` | 4 per page | `0x446940` | Unknown, uses `" FF FF FF FF"` filler (another keymap layer or macros?) |
| `06` | `00 06 00 00 00 40 00 40 00` | ? | `0x469C30` | Unknown (dialog handler) |
| `08` | `00 08 00 00 00 00 00 08 00` | 0 | end of `0x483CF0` / `0x484190` | Last step of the vendor "apply" transaction (commit or save?). Not firmware as first feared, but RAM vs flash unknown. Not allowlisted |
| `0E` | `00 0E 00 00 00 00 00 08 00` | 1, starts `00 B5 02 01 00 B5 08 08 08` | `0x443D10` | Unknown, short fixed command |

Keymap writes are the highest-risk area (CLAUDE.md). The keymap and `08` senders are documented here only so they are never sent by accident.

## Apply transaction (CONFIRMED, capture 2026-12-04)

The vendor app sends lighting only as one transaction, `0x483CF0`:

1. `0E` header + one output report `00 B5 02 01 00 B5 08 08 08 …` (begin?)
2. Effect table (`0x445A30`): `00 01 00 00 00 40 00 00 14` + 6 reports. Stream byte 3 = mode, byte 2 = (mode == 0x11)
3. Per-key frame, only when mode = `0x11` (17, custom)
4. `08` header, no reports (commit?)

Captured (vendor app: AlwaysOn, red, Apply), host-to-device only:

| # | Transfer | Data (no report ID on the wire) |
|---|----------|----------------------------------|
| 1 | SET_REPORT feature | `0e 00 00 00 00 00 08 00` |
| 2 | interrupt OUT, ep `0x04` | `b5 02 01 00 b5 08 08 08` + 56 × `00` |
| 3 | SET_REPORT feature | `01 00 00 00 40 00 00 14` |
| 4-9 | 6 × interrupt OUT | effect table (below) |
| 10 | SET_REPORT feature | `08 00 00 00 00 00 08 00` |

About 60 ms passes between transfers. No per-key frame is sent when the mode is not Custom. After step 2 the keyboard answered on interface 1 (`0x82`: `08 00…`, `02 00 00`, `01 00`); the meaning is unknown.

P3 test 1 (2026-12-04) sent the per-key frame alone, and the keyboard showed no change. That fits this model.

## Per-key colour frame (CONFIRMED for layout and k1; other key positions HYPOTHESIS)

Sender: `Driver.exe` `0x443DA0`. Data: vendor per-key table at `0x51A870` (98 entries × 16 bytes, CString `R`, `G`, `B` at `+0`, `+4`, `+8`). It is loaded from `Profiles/lightCus.json` (`0x48A6F0`), where key `k(i+1)` is entry `i`.

- Header: `00 01 00 00 00 00 2C 00 14`.
- Frame: 396 bytes = blue plane, green plane, red plane. Each plane is a 6 × 22 LED matrix (132 bytes, row-major), and unused cells are `00`.
- The frame goes out as 7 output reports of 64 data bytes. After byte 396 the vendor's last report holds stale bytes from the previous report; our builder pads with zeros.
- LED matrix (vendor key ids; `--` = unused, columns 18-21 always unused):

```
row 0: k1  --  k2  k3  k4  k5  k6  k7  k8  k9  k10 k11 k12 k13 k14 k15 k16 k17
row 1: k18 k19 k20 k21 k22 k23 k24 k25 k26 k27 k28 k29 k30 k31 k32 k33 k34 k35
row 2: k36 k37 k38 k39 k40 k41 k42 k43 k44 k45 k46 k47 k48 k49 k50 k51 k52 k53
row 3: k54 k55 k56 k57 k58 k59 k60 k61 k62 k63 k64 k65 --  k66 k67 k68 k69
row 4: k70 --  k71 k72 k73 k74 k75 k76 k77 k78 k79 k80 k81 k82 k83 k84 k85 k86
row 5: k87 k88 k89 --  --  --  k90 --  --  k91 k92 k93 k94 k95 k96 k97 k98
```

The three planes give identical positions for all 98 keys (cross-checked). Builder: `noir_protocol::custom_frame`, `output_reports`, `MATRIX`. Dry run: `noir profile <lightCus.json>`.

Unknown: whether this frame alone switches the keyboard to custom mode, or whether an effect-select command must come first. In the vendor UI, custom mode is effect `0x11` (17); the reset-all-colours button (`0x594`) is only active there.

## Lighting effect table (record CONFIRMED, header partly)

Sender: `Driver.exe` `0x445A30`. Effect structs are 28 bytes each: `brightness, speed, location, defcolorinde, R, G, B`, in `light.json` field order (`no1..`, parser `0x4932F0`). Each effect becomes an 8-byte record in the output stream:

`[7 if defcolorinde == 15 else 8, brightness, speed, R, G, B, 5A, A5]` (CONFIRMED)

Capture check:
- AlwaysOn set to red gives `08 06 03 ff 00 00 5a a5`.
- Breathe from `light.json` no3 (254,156,110, br 6, sp 2, def 15) gives `07 06 02 fe 9c 6e 5a a5`.

Stream start (output report 1), CONFIRMED values from the capture:

`02 00 | custom? 00 | mode 01 | 00 09 00 00 | 00 00 05 | bar mode 04 | 00 00 00 00 | ff ff ff 00 ff ff 00 00 | 09 03 09 03 00 00 5a a5 | ff × 16`, then 16 effect records (effects 1..16; Off has none).

- `mode` = vendor effect index (0 Off … 16 Musical, 17 Custom).
- `bar mode` = light bar effect (`loglight.json`).
- Reports 4-6 hold the light bar block: its own header, then records such as `08 03 03 ff 78 75 5a a5`.
- Meaning of the fixed bytes (`09`, `05`, `ff…`, `09 03 09 03`) is unknown. Keep them byte for byte.

## Colour flag and light bar (CONFIRMED 2026-12-04, captures/20261204-lighting-bar.txt)

- Effect record `[flag, brightness, speed, R, G, B, 5A, A5]`: flag 7 = Chromatogram (rainbow), flag 8 = the RGB. AlwaysOn shows the RGB with either flag.
- Light bar mode: table byte 11. 0 Off, 1 Always on, 2 Neon, 3 Breathe, 4 Ambilight, 5 Marquee.
- Light bar records: table offset 240 + (mode-1)*8, same layout as effect records.
- Builder: `noir_protocol::lighting(mode, record, frame, bar)`.
