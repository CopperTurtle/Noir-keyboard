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

## 2026-12-03 — Physical layout vs. vendor key list (photos only, no device I/O)

Sources: top-down photo of the IF98 (TechPowerUp review, `keyboard-1.jpg`) and Noir x Yunzii IF98 Pro white product photos (Tokopedia listing).

Finding: the board is an 1800 layout with **94 physical keys**. Right of F12 there is a nameplate above the numpad, not keys. The numpad carries Del (on `.`), End (`1`), PgDn (`3`), PgUp (`9`), Home (`7`), Ins (`0`) as secondary legends. The right-hand modifier between Alt and Ctrl is Fn. Status: CONFIRMED for the photographed boards; not yet checked on my unit.

HYPOTHESIS: `defaultkeyfunc.json` lists 98 slots because the firmware matrix has 4 unpopulated positions; `k14..k17` (Del/End/PgUp/PgDn, right after F12) are those slots. If true, the `level1.json` drift on `k14` (Del → Home) and `k15` (End → Home) has no physical key to act on, and only `k33` (KP / → PrtSc) is user-visible. Test: press KP `/` and see whether it sends PrtSc.

Design use: `design/gen_assets.py` draws this layout; per-key geometry in `design/assets/keys.json`.
