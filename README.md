# Noir keyboard

Open replacement for the vendor configuration app of the **Noir x Yunzii IF98 Pro** (98-key) keyboard.

The vendor app (v1.0.0.2, native Win32/MFC) is unstable and offers few RGB modes. This project reverse engineers its USB HID protocol (interoperability on my own hardware only) and builds a stable app with:

- RGB lighting control (per-key if supported, more effect modes)
- Indicator / auxiliary light control
- Key remapping (host-side first; onboard writes only under the safety protocol in `CLAUDE.md`)
- Reliable device detection and reconnect

No firmware flashing. No vendor binaries in this repo.

## Status

Phase P1 (protocol discovery) finishing, P2 (gated write path) next. Wired USB only. See `docs/prd.md`.

- Device identified: `05AC:024F`, config interface `MI_02` (vendor page `FF01`, 64 B in/out, 8 B feature).
- Rust workspace builds: `noir list` (read-only HID discovery) and the egui app shell (Lighting / Keymap / Device screens). Nothing writes to the keyboard yet.

## Docs

| File | Content |
|------|---------|
| `docs/prd.md` | Requirements, phases, current position (progress tracker) |
| `CLAUDE.md` | Project rules, keymap safety protocol, roadmap |
| `docs/device-notes.md` | Device identity, vendor app layout, profile file schema |
| `docs/findings-log.md` | Dated experiment log |
| `docs/stack.md` | Planned Rust workspace and UI framework options |
| `docs/design.md` | App visual design spec |
| `docs/protocol.md` | Packet formats (CONFIRMED / HYPOTHESIS) |

## Layout

```
crates/
  noir-device/     # read-only HID discovery (done); I/O, reconnect, throttling later
  noir-protocol/   # pure packet builders (per-key colour frame, HYPOTHESIS)
  noir-effects/    # effect engine: vendor effect previews + Noir effects (pure)
  noir-cli/        # `noir list [--descriptors]`, `noir profile <lightCus.json>` (dry run)
  noir-app/        # egui GUI shell
  (planned) noir-keymap/
design/            # FigCraft design, assets generator, previews
tools/             # keytest.py; capture diff / pcap parsers later
```

Build: Rust stable (MSVC). See "Useful Commands" in `CLAUDE.md`.
