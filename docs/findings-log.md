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
