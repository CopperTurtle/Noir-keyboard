# Device Notes

## Identity

- Product: Noir x Yunzii IF98 Pro (98-key layout, `keynumber: 98` in vendor profiles)
- USB VID:PID: `TODO` (Device Manager → Details → Hardware Ids)
- Firmware version: `TODO`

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
