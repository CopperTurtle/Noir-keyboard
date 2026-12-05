# Findings Log

## 2026-12-03 — Vendor install folder inspection (read-only)

Action: listed vendor install folder, read `config.ini` and `Profiles/*.json`. No device I/O.

Finding: `Profiles/level1.json` differs from `defaultkeyfunc.json` in 3 keys. Status: CONFIRMED (file diff).

| Key | Default | level1.json |
|-----|---------|-------------|
| k14 `Del` | keycode `00 00 00 4C` (Delete), type 0, index 0 | `00 00 00 4A` (Home), type 1, index 43 |
| k15 `End` | `00 00 00 4D` (End), type 0, index 0 | `00 00 00 4A` (Home), type 1, index 43 |
| k33 `/` | `00 00 00 54` (Keypad /), type 0, index 0 | `00 00 00 46` (PrintScreen), type 1, index 48 |

- `level1.json` mtime: 2026-01-08 16:03. All other keymap files: 2022-07-08 (install defaults).
- `level1.json` is re-serialized (keys sorted alphabetically, 4-space indent) while the vendor's own files use tab indent and insertion order.

HYPOTHESIS: `level1.json` was rewritten by an external script (e.g. Python `json.dump(sort_keys=True, indent=4)`) during the earlier attempt that corrupted the keymap, not by the vendor app. Two keys mapped to Home and one to PrintScreen matches a broken remap.

Not yet verified:
- Whether the keyboard's onboard keymap matches this file (test: do Del, End and the `/` key behave as Home/Home/PrtSc?).
- Whether the vendor app writes this file to the device on startup or on apply.

Backup: local copy at `backups/vendor-profiles-20261203-202611/` (git-ignored; same files are already in the repo root `Profiles/`).

## 2026-12-03 — Static analysis of vendor `Driver.exe` (read-only, no execution, no device I/O)

Target: `Noir x Yunzii IF98 Pro Driver.exe`, SHA-256 `3511fdac5e191790d4b7b7101a460a31e1cc97487eaefab6b01e2f497966be13`, PE32 x86, image base `0x400000`.
Tools: REA 7.0.0 `inspect_pe_imports` (evidence `ev_a3fc5b0c…`), `inspect_pe_resources` (evidence `ev_38233154…`), MinGW `objdump -d -M intel`, `strings`. Addresses below are VAs.

Observed in the binary (static facts, not runtime behaviour):

- Imports from `HID.DLL`: only `HidD_SetFeature`, `HidD_GetAttributes`, `HidD_GetPreparsedData`, `HidP_GetCaps`, `HidD_GetHidGuid`. No `HidD_GetFeature`, no `HidD_GetInputReport`. Plus `SetupDi*`, `CreateFileW`, `WriteFile`, `ReadFile`.
- Device match, function at `0x443970`: `wsprintfW(buf, L"USB\\VID_%04X&PID_%04X", 0x05AC, 0x024F)`, then `SetupDiGetClassDevsW(NULL, L"USB", NULL, 6)`.
- Interface filter: device path must contain `L"mi_02"` (`0x4f50ec`). Config interface = USB interface 2.
- `HidP_GetCaps` result is checked against `0x110000` (`HIDP_STATUS_SUCCESS`), then Usage/UsagePage-adjacent fields at `0x517864`/`0x517866` are stored.
- `CreateFileW(path, GENERIC_READ|GENERIC_WRITE, FILE_SHARE_READ|FILE_SHARE_WRITE, NULL, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL|FILE_FLAG_OVERLAPPED, NULL)` at `~0x443c1d`.
- All 11 `HidD_SetFeature` call sites use the same buffer and length: `HidD_SetFeature(handle@0x517968, buf@0x517760, 9)`.
  - `buf[0]` (`0x517760`) is never written by code and lies in zero-initialised `.data`/BSS. Feature report = report ID `0x00` + 8 payload bytes.
  - `buf[1..]` is filled right before each call, e.g. dword at `0x517761` = command byte(s) and dword at `0x517765` = arguments.

| Call site | `buf[1..4]` (dword LE @0x517761) | `buf[5..8]` (dword LE @0x517765) |
|-----------|----------------------------------|----------------------------------|
| `0x443d44` | `0x0000000E` | `0x00080000` |
| `0x443df4` | `0x00000001` | `0x14002C00` |
| `0x445a6b` | `0x00000001` | `0x14000040` |
| `0x446844` | `0x00000001` | `0x14000000` |
| `0x4469cd` | (unchanged) | word `0x2800` @0x517765, word `0x1400` @0x517767 |
| `0x44d8fe`, `0x454e7d` | (unchanged) | words `0x1400`, `0x1400` |
| `0x46b68f` | `0x00000006` | `0x00400040` |
| `0x4840a2`, `0x4844a5` | `0x00000008` | `0x00080000` |

- `WriteFile` (13 sites) and `ReadFile` (5 sites) are also used on handles; likely bulk data (lighting/keymap tables) via output/input reports. Not yet traced.
- Debug format string `L"test:%x-%x-%x-%x-%x-%x-%…"` at `0x4f5224` near the `0x45d0e2` call site.
- Imports `WriteProcessMemory` + `VirtualProtect` + `SetWindowsHookExW`: purpose not yet traced (could be an in-process IAT hook or crash handler; `MiniDumpWriteDump` is also imported).

HYPOTHESIS:
- VID `0x05AC` is Apple's vendor ID. Many keyboards on generic MCUs (e.g. Sinowealth) enumerate as `05AC:024F`. Confirm in Device Manager (Hardware Ids) before relying on it.
- Command byte `buf[1]` values `0x01`, `0x06`, `0x08`, `0x0E` are opcodes; meaning unknown. Do NOT replay any of them until a USBPcap capture shows which UI action sends which packet.

Not yet done: trace `WriteFile`/`ReadFile` buffers and sizes; map each `SetFeature` site to its UI action (needs Ghidra or a capture); confirm VID:PID and interface 2 on the real device.

## 2026-12-03 — Physical layout vs. vendor key list (photo of my own board, no device I/O)

Source: my own top-down photo of the white Noir x Yunzii IF98 Pro, RGB on. (Replaces an earlier note based on stock IF98 photos, which show a nameplate above the numpad; my unit has none.)

Finding: 1800 layout with **98 physical keys**, matching the 98 `k` slots in `defaultkeyfunc.json`. Status: CONFIRMED (photo).
- Top row after F12: `Home`, `End`, `PgUp`, `PgDn` keycaps (vendor names for k14..k17: Del, End, Pg Up, Pg Dn).
- Numpad top row: `Num Lock`, `Print`, `×`, `−` (vendor names k32..k35: Num, /, *, -).
- Right modifiers: Alt, Fn, Ctrl (vendor name for k92: Win).
- Keycaps are not shine-through; the LEDs light the plate around each cap.

Compared with the `level1.json` drift (entry above):

| Key | Vendor default | level1.json | Keycap legend | Match? |
|-----|----------------|-------------|---------------|--------|
| k14 | Del (`4C`) | Home (`4A`) | Home | yes |
| k15 | End (`4D`) | Home (`4A`) | End | **no** |
| k33 | Keypad / (`54`) | PrintScreen (`46`) | Print | yes |

HYPOTHESIS: two of the three changes make the keys match the Noir keycaps, so `level1.json` may be partly an intended Noir layout, not pure corruption. k15 (End sending Home) is the one that looks wrong. Test (read-only, no writes): press the `Home`, `End` and `Print` keys in a key-event viewer and note what each sends.

Design use: `design/gen_assets.py` draws this layout and these legends; per-key geometry in `design/assets/keys.json`.

## 2026-12-03 — Drift check on the device (read-only key events)

Action: `python tools/keytest.py` (low-level hook on the PC, nothing sent to the keyboard), wired USB. Pressed the keys by their keycap legend.

| Keycap | Slot | Host received | Vendor default | level1.json | Result |
|--------|------|---------------|----------------|-------------|--------|
| Home | k14 | `vk 0x24 HOME`, scan E0 47 | Del | Home | sends Home |
| End | k15 | `vk 0x23 END`, scan E0 4F | End | Home | sends End (default) |
| PgUp | k16 | `vk 0x21 PGUP`, scan E0 49 | Pg Up | - | default |
| PgDn | k17 | `vk 0x22 PGDN`, scan E0 51 | Pg Dn | - | default |
| Print | k33 | `vk 0x6F KEYPAD /`, scan E0 35 | Keypad / | PrintScreen | sends Keypad / (default) |

Status: CONFIRMED (observed host events, repeated 2-4 times each).

- The `level1.json` remaps for k15 (End → Home) and k33 (KP / → PrtSc) are **not active on the device**. The keyboard behaves like the vendor default on these keys, so this drift lives in the file only.
- k14 sends Home, not the vendor-default Del. HYPOTHESIS: the Noir firmware default for this slot is Home (it matches the keycap), and `defaultkeyfunc.json` is the generic Yunzii default. Not proven: the onboard keymap has not been read.
- The `Print` keycap sends Keypad /, so this key's legend does not match its default function (maybe PrtSc is on an Fn layer; untested).

Next (read-only): none needed for these keys. Before any keymap write, the Key Mapping Safety Protocol still applies in full.

## 2026-12-03 — HID enumeration on the device (read-only)

Action: `cargo run -p noir-cli -- list --descriptors` (hidapi `windows-native`: enumerate, open, read report descriptors; no reports sent or received). Wired USB.

Finding: `05AC:024F`, product string `IF98S Gaming Keyboard`, 3 USB interfaces. Status: CONFIRMED. Full table in `docs/device-notes.md`.
- VID:PID hypothesis from `Driver.exe` is now CONFIRMED.
- Interface 2 (`MI_02`) = vendor usage page `FF01`: 64-byte input, 64-byte output, 8-byte feature report, no report IDs. With the leading `00` report-ID byte Windows needs, that is the 9-byte feature buffer seen in `Driver.exe`. CONFIRMED.
- Interface 0 also declares a 64-byte feature report (page `000C`) on the boot keyboard. Unknown use; not touched.
- Interface 1 Col05 is a vendor collection (`FF00`, report ID 3, 3-byte input). Unknown use.

Next (read-only): capture vendor-app traffic on `MI_02` with USBPcap to see which of feature / output reports carry lighting commands.

## 2026-12-03 — Vendor app hangs on launch; USB capture of the launch (read-only)

Action: `tools/capture.ps1 idle-open` (USBPcapCMD on `\.\USBPcap1`, device address 1 = the keyboard), then launched `Noir x Yunzii IF98 Pro Driver.exe` 1.0.0.2. It hung at once (spinner, "Not Responding") and was closed from the Windows hang dialog.

Finding: the app hangs before it sends anything to the keyboard. Status: CONFIRMED.
- Event Viewer: `Application Hang` (1002) at 22:46:07 and 22:50:02. The second hang falls inside the capture window (22:49:18-22:50:12).
- The capture holds only the injected descriptors and one boot-keyboard input report (the Enter key that stopped the capture). It holds no control transfer (`SET_REPORT` / `GET_REPORT`) and no interrupt-OUT transfer. So the app sent no feature or output report during the launch.
- Therefore this launch wrote nothing to the device, and the keymap and lighting are unchanged.
- HYPOTHESIS: the hang is host-side. It is either a blocking `ReadFile` on `MI_02` that waits for an input report the keyboard never sends, or a UI or init problem. A capture cannot tell these apart, because hidclass NAK polling is not recorded.
- The earlier `static-red` capture (22:40) is empty too. The app never got as far as the lighting page.

Next (read-only): find the lighting packet layout statically in `Driver.exe`: the code that fills the 9-byte feature or 65-byte output buffer before `HidD_SetFeature` / `WriteFile`.

## 2026-12-03 — Static analysis pass 2: output-report writes in `Driver.exe` (read-only, partial)

Tools: MSVC `dumpbin /disasm` + `pefile` (REA Ghidra provider not installed). Same SHA-256 as above.

Observed (CONFIRMED by disassembly):
- IAT: `WriteFile` `0x4E619C`, `ReadFile` `0x4E618C`, `HidD_SetFeature` `0x4E6088`, `Sleep` `0x4E6194`, `CreateFileW` `0x4E6198`. No `GetOverlappedResult` import.
- The app uses three handles: `0x517968` (feature), `0x51796C` (output writes), `0x517970`. The output buffer is `0x517978`, written with `WriteFile(h@0x51796C, buf@0x517978, 0x41, &n, NULL)`, that is 65 bytes with a NULL OVERLAPPED.
- Pattern: `HidD_SetFeature` with a 9-byte header, then `Sleep(50)`, then one or more 65-byte `WriteFile` writes.
- `0x443D10`: feature `00 0E 00 00 00 00 00 08 00`, `Sleep(50)`, output starts `00 B5 02 01 00 B5 08 08 08` (rest of buffer as left by earlier code).
- `0x443DA0`: `Sleep(50)`, feature `00 01 00 00 00 00 2C 00 14`, then 64 payload bytes. Each byte is `wtoi()` of a string global (`0x51A878` + 16*k), so the source is a table of numeric strings.
- App-level `WriteFile` sites: `0x443D7C`, `0x444226` (and more in `0x443DA0`), `0x445BF0`, `0x446925`, `0x45D1C3`, `0x45D505`, `0x46B708`. Sites at `0x4BBxxx` look like CRT file I/O. `ReadFile`: `0x465198` (app), the rest at `0x4BDxxx` (CRT).
- `light.json` keys (`effect`, `RBG_R/G/B`, `brightness`, `speed`, `location`, `defcolorinde`) are parsed by four similar functions near `0x4932F0`, `0x494226`, `0x494E53`, `0x495C06`. The first stores `effect` into `0x51F650`.

HYPOTHESIS (not proven):
- `0x443DA0` uploads a lighting or keymap table (the string-number source fits `light.json`, whose colours are strings). Its link to `0x51A878` is not traced yet.
- The NULL OVERLAPPED on a handle opened with `FILE_FLAG_OVERLAPPED` is undefined behaviour. It could be part of the launch hang.

Next (read-only): find who writes `0x51A878..0x51ABB8` and `0x51F650` and what calls `0x443DA0`. Map the feature `buf[1]` opcodes (01/06/08/0E) to UI actions. No packet may be replayed until then.

## 2026-12-04 — Static analysis pass 3: lighting and keymap senders mapped (read-only, offline)

Keyboard not connected; disassembly only (`dumpbin`, scripts in session scratchpad). Full write-up: `docs/protocol.md`.

- Per-key colour upload decoded (HYPOTHESIS, strong). `0x443DA0` sends header `00 01 00 00 00 00 2C 00 14`, then a 396-byte frame of B, G, R planes over a 6×22 LED matrix, as 7 output reports. The source is `lightCus.json` (`R`/`G`/`B` order traced in loader `0x48A6F0`). All 98 key positions agree across the 3 planes.
- `01` behaves as "write block": header byte 6 is a start page in 64-byte units.
- Keymap senders identified (`0x44D870`, `0x454DF0`, pages `08..17`) by their `"06 %x 00 E0..E7"` modifier format strings. Not to be sent.
- Opcode `08` senders (`0x483CF0`, `0x484190`) open a progress-bar dialog, so they may be a reset or firmware step. Marked never-send.
- Effect table `0x445A30`: 8-byte records ending `5A A5`, built from `light.json` fields.
- Vendor `lightCus.json` is all black (0/98 keys set). Active `light.json` effect is 16: colour `128,255,0`, brightness 6, speed 2.

Code: new crate `noir-protocol` (pure, unit-tested `custom_frame` / `output_reports` / `lightcus_from_json`) and `noir profile <lightCus.json>` (dry run, prints hex, no send path).

Next (needs the keyboard): confirm the per-key frame with a USB capture of the vendor app, if it ever runs. Otherwise send one user-approved test (all keys one colour, after a profile backup) and watch the result.

## 2026-12-04 — P3 test 1: per-key colour frame alone (WRITE, user-approved)

Action: `noir color 255 0 0 --apply` after the user's "Ya, kirim". It sent feature `00 01 00 00 00 00 2C 00 14`, waited 50 ms, then sent 7 output reports (all keys R=255). Logged in `%LOCALAPPDATA%\noir\writes.log`. Wired USB, `MI_02`.

Result: no HID error, **no visible change** (user: "Tidak berubah"). Typing not reported broken.

Cause, from static analysis after the test (HYPOTHESIS, strong): the vendor app never sends the frame alone. All lighting senders are called from one "apply" routine `0x483CF0` (progress dialog) in this order:
1. `0x443D10`: feature `00 0E 00 00 00 00 00 08 00`, 50 ms, then output `00 B5 02 01 00 B5 08 08 08 …` (probably begin a write session).
2. `0x445A30(mode=[0x51F470], b=[0x51F650])`: effect table (feature `00 01 00 00 00 40 00 00 14` + 6 reports). `mode` goes to stream byte 3; byte 2 = (mode == 0x11).
3. Only if `mode == 0x11` (custom): `0x443DA0`, the per-key frame (test 1 sent only this).
4. 50 ms, then feature `00 08 00 00 00 00 00 08 00` with no output reports (probably commit or save).

So opcode `08` is the end of the normal "apply", not a firmware step as first feared. Its effect (RAM vs flash) is still unknown.

The `ReadFile` loop at `0x465160` runs on its own thread and reads 4-byte reports from the third handle (`0x517970`, likely interface 1 `Col05`, page `FF00`). It does not explain the launch hang.

Next: either (a) get the vendor app running and capture one real "apply" (CONFIRMED packets), or (b) send the full 4-step sequence with mode 17, after the effect table is fully decoded and the user approves.

## 2026-12-04 — Mode cycle after test 1 (read-only observation)

Action: the user cycled every backlight mode with right Fn + right Ctrl. Nothing was sent from the PC.

Result: no mode shows all keys red. Status: CONFIRMED (observation). The test 1 frame was not stored in any mode the hotkey reaches, which fits the apply-transaction model: without `0E` begin and `08` commit, the frame is dropped.

## 2026-12-04 — Vendor app hang: root cause found (read-only)

Action: the user launched the vendor app and let it hang. `tools/hangstack.py`, run as admin, read each thread's EIP and the exe return addresses on its stack. Nothing was sent to the device.

Finding: the UI thread is stuck in a busy-wait for audio. Status: CONFIRMED for where it hangs (stack sample); HYPOTHESIS for the trigger.
- Main thread: `Sleep(1)` at `0x473424`, inside `0x473390`, called from the window procedure `0x469C30` for message `0x40F` (`0x46B63A`).
- `0x473390` loops until it has `0x80` bytes from an `IAudioCaptureClient` (`[0x518BB0]`, vtable `+0x14` GetNextPacketSize, `+0x0C` GetBuffer, `+0x10` ReleaseBuffer). The client comes from `IAudioClient::Initialize(shared, AUDCLNT_STREAMFLAGS_LOOPBACK 0x20000, …)` at `0x473338`, which captures the speaker output.
- The loop has no timeout. WASAPI loopback delivers no packets while nothing is playing, and the client stays NULL if init fails. Either way the loop never ends.
- Message `0x40F` is posted at startup when the effect `[0x51F470] == 0x10` (`0x472BF8`). Effect 16 is the music-reactive mode, and `Profiles/light.json` has `"effect": 16`.

Workaround to test (no file edits): play any sound before launching the vendor app, then switch it to a non-music effect.

## 2026-12-04 — Vendor hang workaround applied (PC file only)

The cause is confirmed in code: the startup effect `[0x51F470]` is loaded from `Profiles\light.json` (loader `0x494CD0`, path string `0x4F9D94`). `[0x51F650]` is the light bar, from `Profiles\loglight.json` (`0x4F9D14`). With user approval, `tools/set_vendor_effect.py 1` (run as admin) changed `light.json` `"effect"` from 16 (Musical) to 1 (Always on). Backup: `backups/light.json.20261204-212549.bak`. Nothing was sent to the keyboard.

## 2026-12-04 — First real capture: vendor "apply" for AlwaysOn red (CONFIRMED)

With `light.json` effect set to 1, the vendor app opens normally. The launch capture (`20261204-212824-launch.pcap`) is empty: the app sends nothing on start.

Capture `static-red` (user: Lighting > AlwaysOn > red > Apply), exported host-to-device only to `captures/20261204-static-red.txt`:
- The transaction matches the static model exactly: feature `0E`, an output `b5 02 01 00 b5 08 08 08`, feature `01 … 40 00 00 14`, 6 effect-table reports, then feature `08`. Status: CONFIRMED.
- The feature report is 8 bytes on the wire (SET_REPORT, no report ID). Output reports go to interrupt OUT ep `0x04`.
- Effect record `[flag, brightness, speed, R, G, B, 5A, A5]`: CONFIRMED. AlwaysOn red = `08 06 03 ff 00 00`.
- Stream byte 3 = mode (`01` = AlwaysOn); byte 12 = light bar mode (`04`).
- No per-key frame is sent outside Custom mode.

Next:
1. Capture Custom mode (per-key) to confirm the frame and the mode-17 path.
2. Replay this exact capture from `noir` to confirm our send path (allowlist exact bytes).

## 2026-12-04 — Capture: Custom mode apply; per-key frame CONFIRMED (Esc)

Capture `custom-red` (user: Lighting > Custom > Edit Colors > Apply), export `captures/20261204-custom-esc-blue.txt`. Only Esc ended up coloured, at (0,128,255).
- Transaction: begin, effect table with byte 2 = `01` and mode = `11`, then feature `01 00 00 00 00 2c 00 14` + 7 outputs (per-key frame), then commit. Status: CONFIRMED.
- Frame: B plane byte 0 = `ff` and G plane byte 132 = `80` for Esc, the rest zero. This confirms B/G/R plane order, the 132-byte plane and k1 at matrix cell 0. Other keys' positions come from the static map; only k1 is proven by capture.
- The begin output and table byte 19 carry stale bytes from the previous apply (vendor buffer reuse); the static-red capture from a fresh start has `00` there.
- `noir-protocol` tests now rebuild both captures byte for byte (stale bytes masked).

## 2026-12-04 — P3 test 2: replay of the static-red capture (WRITE, user-approved) — SUCCESS

Action: `noir replay captures/20261204-static-red.txt --apply` after the user's "Ya, kirim". Vendor app closed. It sent the 10 transfers byte for byte (begin, table, commit; 50 ms after each feature, 30 ms between outputs).

Result: no HID error; **all keys turned static red** (user: "Semua merah"). Status: CONFIRMED. Our send path (hidapi `send_feature_report` with report ID `00`, then `write` of 65-byte outputs) drives the keyboard the same way the vendor app does. This is the first CONFIRMED write from our own code.

Next: test 3, `noir color 0 0 255 --apply` (Custom mode, every key blue). It checks the per-key matrix positions beyond Esc.

## 2026-12-04 — P3 test 3: Custom mode, all keys blue, built by noir-protocol (WRITE, user-approved) — SUCCESS

Action: `noir color 0 0 255 --apply`. This is a builder-made transaction, not a replay: begin, template table with mode `11`, a per-key frame with all 98 keys (0,0,255), commit.

Result: no HID error; **all keys blue** (user: "Semua biru"). Status: CONFIRMED. The builder's Custom transaction works, and every one of the 98 matrix cells we write drives a lit key. Not yet proven: that each key sits at exactly its own cell (a swap of two keys is invisible with one colour). A per-column gradient test would check that.

## 2026-12-04 — App Apply: "rainbow" record turned keys black (WRITE, user)

The user applied effects from the app. Breathe with a single colour and Custom worked. After Apply on other effects with the default colour, the keys went dark and stayed dark across modes.

Cause (strong HYPOTHESIS): the app sent the default ("RAINBOW") as record flag `8` + RGB `0,0,0`. The firmware draws that as black. Flag 8 picks the record's RGB, not a rainbow. These app writes were not logged, because only the CLI logged.

Fixes:
- With the default colour selected, the app now keeps the vendor's own record for that effect (`noir_protocol::record` of the template) and changes only brightness and speed. The button is renamed DEFAULT.
- `noir_device::send` itself now appends every write to `writes.log`, so app writes are logged too.

How the vendor encodes rainbow ("Chromatogram") is still unknown: capture it.
- Recovery (user): ALWAYS ON + SINGLE colour + Apply from the app brought the lights back. Status: CONFIRMED that the flag 7 + RGB record works for AlwaysOn too.

## 2026-12-04 evening: rainbow flag and light bar (CONFIRMED)

- Capture `captures/20261204-lighting-bar.txt`: vendor app driven by the agent (run without admin), 5 applies.
- Rotate + Chromatogram: record `07 06 02 EA B8 DA` (flag 7, RGB left as stored). Rotate + red: `08 06 02 FF 00 00`. So flag 7 = rainbow, flag 8 = one colour. The earlier "rainbow = flag 8 + RGB 0" made keys black because flag 8 means "this RGB".
- Light bar: table byte 11 = mode (0 Off, 1 Always on, 2 Neon, 3 Breathe, 4 Ambilight, 5 Marquee). Records at table 240 + (mode-1)*8, same 8-byte layout. Always on red `08 06 02 FF 00 00`, blue `08 06 02 00 00 FF`.
- The vendor UI has no direction control for Rotate or the light bar.
- Builder (`noir_protocol::lighting`) reproduces all 5 applies; only stale buffer bytes differ (table byte 19, begin output tail).

## 2026-12-04 22:43 and 22:44: bare frame does not update LEDs (CONFIRMED, twice)

- `noir stream-test --apply`: full Custom apply (gradient), then `CUSTOM_FRAME_HEADER` + 7 outputs alone (green), then the same (blue), 3 s apart.
- User saw the gradient only. Green and blue never showed. The keyboard ignores a frame without begin/table/commit, even in Custom mode.
- So streaming needs at least a commit per frame. Open: is a shorter shape (frame + commit) enough, and does commit `08` write flash?

## 2026-12-04 22:47: frame + commit updates LEDs (CONFIRMED)

- `noir stream-test --apply`: gradient apply, then `CUSTOM_FRAME_HEADER` + 7 outputs + `COMMIT` (green), then the same in blue.
- User saw the keys end blue. So in Custom mode the vendor's tail (frame + commit) is enough; begin and table are not needed per frame.
- Still open: does commit `08` write flash (replug test)?
- Replug (USB out 3 s, back in): keys still blue. The setting survives an unplug. HYPOTHESIS: commit saves to flash, or the keyboard's battery keeps RAM alive while unplugged. Check with the power switch off/on.
- Power switch off 5 s, USB out, then on: keys still blue. CONFIRMED enough to act on: an apply (commit `08`) is stored in non-volatile memory.
- Decision: no streaming with a commit per frame. Flash endurance is often 10k-100k cycles; 2 fps would use that up in hours. Noir effects stay preview-only.
- Lead: vendor Musical mode (16) updates LEDs from audio in real time (handler `0x40F` -> `0x473390`). Capture it while audio plays to find a non-saving real-time packet.

## 2026-12-04 23:10: Musical mode packet (static analysis, HYPOTHESIS until sent)

- Vendor `0x46B623` (WM_TIMER id 0x40F, `SetTimer` 0x80 = 128 ms, armed when effect = 16):
  1. `0x473390` collects >= 0x80 bytes from the WASAPI loopback client `[0x518BB0]` (system output, not the mic). It loops on `Sleep(1)` with no timeout; with a null client or no packets it never returns: this is the vendor hang.
  2. `HidD_SetFeature(9 bytes)`: report ID 0, `06 00 00 00 40 00 40 00`.
  3. `WriteFile(65 bytes)`: report ID 0 + the first 64 raw bytes of loopback audio (mix format, usually f32 stereo).
- No begin, no commit: likely not saved to flash. The firmware draws the Musical effect itself from those bytes.
- Noir app: `music.rs` listens with cpal loopback on its own thread and sends `music_packet` every 128 ms after a Musical apply. Silence sends zeros. Not tested on the device yet.

## 2026-12-04 23:28: how the firmware draws Musical (CONFIRMED by user, `noir music-probe`)

- Keyboard in Musical mode, fixed audio packets 8 s each: silence = all off; all frames 1.0 = all on and strobing; all 0.5 = every row but the F row on; first 4 frames full / last 4 full / ramp = all on.
- So the firmware draws a VU meter: whole rows from the bottom by the peak of the 16 frames, about 6 dB per row (0.5 = -6 dB = one row down). Full scale strobes. The frame index does not pick a column.
- App: SMOOTH sends one auto-gained, smoothed level as amplitude 0.9 * 0.5^(6 * (1 - level)); the preview draws the same rows.

## 2026-12-04 23:35: Musical went dark (OPEN)

- Musical worked from the app (rows + random colours) until 23:37. Then: the hung vendor app was killed (it covered the app window), Musical applied with speed 0 (record `07 06 00 FF 00 00`): keyboard dark.
- Re-applied speed 2 (table byte-identical to the working applies, writes.log): still dark while the app showed live audio and sent packets without error.
- `noir static 255 0 0` lit the board red (device fine). Then `noir effect 16` + `noir music-probe` at 23:39:39-23:40:36: result not reported yet.
- Suspects: firmware state after speed 0; or the vendor app (if it was alive) had been sending its own Musical packets.

## 2026-12-05 19:13: Musical probe repeated, still dark (OPEN)

- No vendor app or Noir app running. `noir effect 16 --apply` at 19:13:04 (sent), then `noir music-probe --apply` 19:13:04-19:14:01, all 7 patterns sent without error.
- User: keyboard silent/dark for the whole probe (on 2026-12-04 23:28 the same probe lit rows). Fixed packets do not use PC audio, so audio routing (SteelSeries Sonar) is not the cause here.
- Next: power-cycle (USB out, keyboard off 10 s), then probe again. If still dark: compare the Musical record bytes with the 23:28 working apply in writes.log.
- Side note (HYPOTHESIS): with SteelSeries Sonar the Windows default output is a Sonar virtual device, so loopback of the default output may miss audio routed to other Sonar channels. Possible fix: AUDIO SOURCE picker listing all output devices.
