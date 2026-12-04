# Device Notes

## Identity

- Product: Noir x Yunzii IF98 Pro (98-key layout, `keynumber: 98` in vendor profiles)
- USB VID:PID: `05AC:024F`, product string `IF98S Gaming Keyboard` (CONFIRMED, `noir list`, wired USB, 2026-12-03)
- Physical layout: 1800, 98 keys, white colourway (see `docs/design.md`)
- Firmware version: `TODO`

## HID interfaces (wired USB, CONFIRMED by `noir list --descriptors`)

| Interface | Collection | Usage page:usage | Reports (from descriptor) | Role |
|-----------|-----------|------------------|---------------------------|------|
| 0 | - | 0001:0006 Keyboard | Input 8 B boot keyboard (mods + 5 keys + vendor byte FF:03); Output 1 B LEDs; **Feature 64 B** on page 000C, no report ID | Boot keyboard |
| 1 | Col01 | 0001:0080 System Control | ID 01, input 1 B | Power/sleep |
| 1 | Col02 | 000C:0001 Consumer | ID 02, input 16-bit usage | Media keys |
| 1 | Col03 | 000C:0001 Consumer | ID 11, input 1 B (B8 eject + vendor FF:03 bit) | ? |
| 1 | Col04 | 0001:0006 Keyboard | ID 08, input 13 B bitmap of usages 00-67 | NKRO keyboard |
| 1 | Col05 | FF00:0001 Vendor | ID 03, input 3 B | Vendor events (?) |
| 1 | Col06 | 0001:0002 Mouse | ID 07, buttons + 16-bit X/Y + wheel + AC Pan | Mouse keys |
| **2** | - | **FF01:0001 Vendor** | Input 64 B, Output 64 B, **Feature 8 B**; no report IDs | **Config interface** (path contains `MI_02`; the vendor app opens this one) |

Interface 2 descriptor: `06 01 FF 09 01 A1 01 09 20 15 00 26 FF 00 75 08 95 40 81 02 09 21 15 00 26 FF 00 75 08 95 40 91 02 09 22 15 00 26 FF 00 75 08 95 08 B1 02 C0`.
With no report IDs, Windows buffers carry a leading `00`: feature = 9 bytes, input/output = 65 bytes. This matches the 9-byte feature buffers in `Driver.exe`.

## Vendor software

- Install path: `C:\Program Files (x86)\Noir x Yunzii IF98 Pro\`
- Main binary: `Noir x Yunzii IF98 Pro Driver.exe`, FileVersion 1.0.0.2, ~1.2 MB
- Native Win32 app, likely MFC (ProductName left as the MFC template placeholder `TODO: <产品名>`). Static analysis tool: Ghidra (not dnSpy/ILSpy).
- `config.ini`: `[Setting] language, ui, close, autorun` and `[Light] effect, brightness, speed` (Light values empty at time of inspection).
- `lang/`: `Lang_en.ini`, `Lang_zh.ini` (UI strings, useful for naming modes/functions).
- `UI1/`: bitmap skins per dialog: Light, MainKey, MediaKey, MouseKey, Macro, KeyProgram, KpApply, LevelSwitch, Enhance, Keytest, SetUni (has `factroy.bmp` → factory reset button exists in the vendor UI).

## Profiles (`Profiles/`)

| File | Purpose (HYPOTHESIS unless noted) |
|------|-----------------------------------|
| `defaultkeyfunc.json` | Default keymap, 98 entries `k1..k98` |
| `level1.json` .. `level5.json` | Keymap per profile/layer ("level") |
| `light.json`, `lightCus.json`, `loglight.json` | Lighting state / custom per-key colors / last-used lighting |
| `macroInfo.json`, `macroname.ini` | Macro table (currently empty: `number: 0`) |

Keymap entry schema (CONFIRMED from file contents, meaning of fields is HYPOTHESIS):

```json
"k1": {
  "name": "Esc",
  "vkCode": "1B",              // Windows virtual-key code
  "keycode": "00 00 00 29",    // last byte = HID usage ID (0x29 = Escape)
  "longPress": "0",
  "longPressTime": "0",
  "changeFuncType": "0",       // 0 = default, 1 = remapped to main key (?)
  "changeFuncIndex": "0"       // index into the vendor's function list (?)
}
```

The `kN` index is the vendor's key index, not a scancode or matrix position. Do not assume it matches the device-side addressing until confirmed by a capture.

## Recovery

- Vendor UI has a factory-reset control (SetUni dialog). Hardware reset combo: `TODO` (find and test before any keymap write).

### Lighting hotkeys (on the keyboard, no software needed)

Reported by the user 2026-12-04. These are the recovery path for lighting tests.

| Combo | Action |
|-------|--------|
| right Fn + right Ctrl | cycle backlight mode (effect) |
| right Fn + right Alt | mode of the long light bar at the top right |
| right Fn + right Shift | RGB on / off |
| right Fn + Up / Down | RGB brightness up / down |

Not yet known: a hotkey for effect speed or colour, and the hardware factory-reset combo. These hotkeys do not touch the keymap.

## Light bar (2026-12-04, user check)

- Vertical strip in the gap between Backspace and Num Lock.
- Right Fn + right Alt cycles 6 modes including off, the same set as the vendor app
  (`Profiles/loglight.json` no1..no6: Off, Always on, Neon, Breathe, Ambilight, Marquee).
- Animations can run top to bottom or bottom to top.

## Vendor app without admin (2026-12-04)

- The vendor exe manifest says `requireAdministrator`. An elevated app blocks UI automation (UIPI).
- Set per user, no admin needed: `HKCU\Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers`,
  value = full exe path, data `RunAsInvoker`. Delete the value to undo.
- Without admin the app cannot write `Program Files (x86)\...\Profiles`; HID writes still work.
