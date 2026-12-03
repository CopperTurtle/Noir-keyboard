# Noir keyboard

Open replacement for the vendor configuration app of the **Noir x Yunzii IF98 Pro** (98-key) keyboard.

The vendor app (v1.0.0.2, native Win32/MFC) is unstable and offers few RGB modes. This project reverse engineers its USB HID protocol (interoperability on my own hardware only) and builds a stable app with:

- RGB lighting control (per-key if supported, more effect modes)
- Indicator / auxiliary light control
- Key remapping (host-side first; onboard writes only under the safety protocol in `CLAUDE.md`)
- Reliable device detection and reconnect

No firmware flashing. No vendor binaries in this repo.

## Status

Research phase. Wired USB only.

## Docs

| File | Content |
|------|---------|
| `CLAUDE.md` | Project rules, keymap safety protocol, roadmap |
| `docs/device-notes.md` | Device identity, vendor app layout, profile file schema |
| `docs/findings-log.md` | Dated experiment log |
| `docs/stack.md` | Planned Rust workspace and UI framework options |
| `docs/design.md` | App visual design spec |
| `docs/protocol.md` | Confirmed packet formats (not written yet) |

## Planned layout

```
crates/
  noir-protocol/   # pure packet builders/parsers, unit-tested
  noir-device/     # HID I/O, reconnect, throttling
  noir-effects/    # RGB effect engine
  noir-keymap/     # host-side remap, onboard keymap read/backup
  noir-app/        # GUI
tools/             # capture diff / pcap parsers
```
