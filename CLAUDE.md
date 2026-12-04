# CLAUDE.md

## Project Overview

Reverse engineering the vendor's PC software for my keyboard, then building a **new, open replacement app** that talks to the keyboard directly.

**Why:** the official software is unstable (force-closes randomly even when idle) and offers very few RGB modes. The goal is a stable app with richer lighting control and key remapping.

**Scope of the new app:**
1. RGB lighting control (per-key if the hardware supports it, plus many more effect modes than the vendor app)
2. Control of the other indicator/auxiliary lights on the keyboard
3. Custom key mapping (remap, layers/macros if the firmware supports it)
4. Reliable device detection and reconnect handling

**Out of scope:** modifying keyboard firmware (do NOT flash anything), bypassing licensing, distributing vendor binaries.

## Hardware & Environment

- Keyboard: Noir x Yunzii IF98 Pro (98 keys), firmware `TODO`. Vendor app v1.0.0.2 (native Win32/MFC), see `docs/device-notes.md`
- USB IDs: `05AC:024F` (CONFIRMED 2026-12-03); config interface = USB interface 2 (`MI_02`, usage page `FF01`), see `docs/device-notes.md`
- Connection modes: **wired USB**, **2.4GHz dongle**, **Bluetooth**
- **Current focus: wired USB only.** 2.4GHz and Bluetooth come later (see Roadmap).
- Host OS: Windows 11 (laptop)
- Language/stack for new app: Rust (stable, MSVC toolchain) + egui/eframe 0.38 + hidapi (`windows-native`), see `docs/stack.md`

## Ground Rules (read first)

- This is interoperability work on **my own hardware**. Only analyze traffic between the vendor software and my own keyboard.
- **Never send unknown/untested write commands blindly.** Unknown commands can brick or misconfigure the device (e.g. overwrite onboard memory, trigger firmware-update mode). Always:
  1. Identify the command from a captured trace first.
  2. Prefer replaying exact captured packets before crafting new ones.
  3. Change one byte/field at a time and observe.
- **Never send anything that looks like a firmware update / bootloader command** (check captures for DFU, "update", large chunked writes, or a different PID appearing). Stop and ask me.
- **KEY MAPPING IS THE HIGHEST-RISK AREA.** A previous attempt at this project corrupted my keymap. Treat any keymap-related write as dangerous. See "Key Mapping Safety Protocol" below. These rules override everything else.
- Always keep a way to restore defaults (document the vendor software's reset procedure once found).
- Do not commit vendor binaries, installers, or firmware images to the repo.
- Be honest about uncertainty: mark protocol findings as `CONFIRMED` (reproduced) or `HYPOTHESIS` (inferred only).

## Key Mapping Safety Protocol (MANDATORY)

Background: an earlier attempt messed up my key mapping. The cause is unknown (`TODO: note what happened / which tool was used, once I remember`), so assume the worst: writes may persist in the keyboard's onboard memory and survive replugging.

**Before ANY keymap write, all of these must be true:**

1. **Recovery path is verified, not assumed.**
   - I have found and tested the keyboard's hardware reset/factory-reset method (e.g. a Fn/key combo or a reset button) and noted it in `docs/device-notes.md`.
   - The vendor software can still restore the default map (keep it installed until the new app is proven).
   - I have a second keyboard or the laptop's built-in keyboard available to use while testing.
2. **Full backup exists.** Read the *entire* current keymap from the device (all layers/profiles) and save it to `backups/keymap-<timestamp>.json`, plus raw hex dump. If the read command is not fully understood, **do not write**.
3. **Read-before-write, always.** Every write is preceded by a read of the target region, and the old value is logged.
4. **Write-then-verify.** After each write, read back and compare. On any mismatch: stop, restore from backup, report.
5. **Smallest possible change.** Remap exactly ONE key per test, preferably a harmless one (e.g. a rarely-used key), never Esc/Enter/Backspace/modifiers/Fn while testing.
6. **Dry-run by default.** The tool prints the exact bytes it *would* send and does nothing unless I pass an explicit `--apply` flag.
7. **Confirm with me first.** Show: target key, old value, new value, raw packet, and what could go wrong. Wait for my explicit "yes".

**Hard rules:**
- Never write a full keymap table/block in one go until single-key writes are 100% understood and verified, including the layout/addressing scheme (scancode vs. matrix position vs. index; they are not the same).
- Never guess key indices or offsets. Derive them from captures, and verify on a harmless key first.
- Never mix experiments: one change, one verification, one log entry in `docs/findings-log.md`.
- Never write to a keymap region that has not been read and decoded successfully first.
- If anything unexpected happens (wrong key fires, keyboard stops responding, device re-enumerates with a different PID), STOP all writes immediately and tell me.

**Safer alternative to prefer first:** implement remapping **on the host side** (the app intercepts key events and remaps them in software, like AutoHotkey/Interception-style remapping) instead of writing to the keyboard's memory. This is fully reversible (close the app and everything returns to normal) and cannot corrupt the device. Onboard (firmware-level) remapping should only be added after read/backup/restore are proven.

## Reverse Engineering Workflow

1. **Enumerate** the device: HID descriptors, interfaces, endpoints, usage pages (keyboard interface vs. vendor-defined interface). RGB/config traffic usually goes over a **vendor-defined HID interface** (e.g. usage page `0xFF00`+) using feature reports or output reports, separate from the normal typing interface.
2. **Capture** traffic while the vendor software performs one action at a time (change one color, change one mode, remap one key, change brightness/speed).
   - Windows: Wireshark + USBPcap
   - Linux: Wireshark + usbmon
3. **Diff** captures: isolate packets that change when exactly one setting changes. Build a table of report ID → byte offsets → meaning.
4. **Replay** captured packets from my own script to confirm understanding.
5. **Generalize**: build/verify a packet builder (e.g. arbitrary RGB values, per-key addressing, checksums/CRC if any).
6. **Document** every confirmed finding in `docs/protocol.md` before writing app code against it.

Optional (static analysis of the vendor app, only for understanding the protocol): Ghidra / dnSpy / ILSpy depending on whether it is native or .NET/Electron. Check the vendor app's install folder for hints first (config JSONs, effect definition files, DLLs with readable strings). Use these only on software I legitimately have installed, for interoperability.

## Suggested Repo Structure

```
/
├── CLAUDE.md
├── README.md
├── docs/
│   ├── protocol.md          # confirmed packet formats (source of truth)
│   ├── device-notes.md      # descriptors, VID/PID, quirks per connection mode
│   └── findings-log.md      # dated log of experiments + results
├── backups/                 # keymap/profile dumps taken BEFORE any write (never delete)
├── captures/                # .pcapng files + short README per capture (what action was done)
├── tools/                   # analysis scripts (diff captures, parse reports)
├── src/
│   ├── device/              # low-level HID I/O, reconnect, error handling
│   ├── protocol/            # packet builders/parsers (pure functions, unit-testable)
│   ├── effects/             # RGB effect engine
│   ├── keymap/              # key remap logic
│   └── ui/                  # GUI (later)
└── tests/                   # tests for protocol/ (no hardware needed)
```

## Coding Conventions

- Keep **protocol logic pure and separate from I/O** so it can be unit-tested without the keyboard connected.
- Every magic number (report ID, offset, opcode) gets a named constant with a comment referencing `docs/protocol.md`.
- Wrap all device I/O with timeouts and explicit error handling. The app must **never crash** on device disconnect, wrong mode, or a failed write; it should show a clear status and retry.
- Throttle writes (rapid RGB animation can overflow the device buffer). Make the update rate configurable.
- Log raw packets (hex) at debug level to make debugging easy.
- Small commits; commit message format: `capture:`, `protocol:`, `feat:`, `fix:`, `docs:`.

## Roadmap

Phases, exit criteria and the current position are tracked in `docs/prd.md` (source of truth for progress; this list is the original feature order).

**Session start/end:** read `docs/prd.md` "Current position" first; update it (phase, last done, next task, blockers) before ending a session.

1. [x] Identify device (VID/PID, interfaces, HID descriptors) → `docs/device-notes.md`
2. [ ] Capture + decode: static color / brightness
3. [ ] Capture + decode: vendor's built-in effect modes (mode ID, speed, direction, colors)
4. [ ] Per-key RGB addressing (if supported)
5. [ ] Other lights (indicator LEDs, side/underglow, etc.)
6. [ ] Key mapping, **read-only first**: decode and dump the full keymap, build backup + restore tooling, test restore
7. [ ] Host-side (software) key remapping as the safe default
8. [ ] Onboard keymap write: single harmless key only, following the Key Mapping Safety Protocol; expand only after repeated verified success
9. [ ] Prototype CLI/script that controls everything over wired USB
10. [ ] Custom effects engine (new modes beyond the vendor's)
11. [ ] GUI app
12. [ ] Investigate 2.4GHz dongle (likely a separate PID/protocol, may be a different report format)
13. [ ] Investigate Bluetooth (BLE GATT vs. HID over GATT; config may not be exposed at all over BT, so verify before investing)

## Notes on Connection Modes

- **Wired USB:** simplest; start here. Config interface is usually available.
- **2.4GHz:** the dongle is its own USB device; config commands may be relayed to the keyboard with a different framing. Capture separately.
- **Bluetooth:** many keyboards disable config/RGB control over BT, or use a different channel. Treat as a stretch goal.
- Document differences per mode in `docs/device-notes.md`. Do not assume the wired protocol carries over.

## How I Want You (Claude) To Work

- I communicate in **Indonesian**; reply in Indonesian, but keep code, comments, identifiers, and docs in **English**.
- Be critical and rigorous: point out flawed assumptions, risky commands, or weak evidence instead of just agreeing.
- Before running or suggesting any command that **writes to the device**, explain what it does and what could go wrong, and wait for my confirmation.
- When analyzing captures, show your reasoning (which bytes changed, which action caused it) and label findings `CONFIRMED` / `HYPOTHESIS`.
- Prefer minimal, incremental steps over big rewrites.
- If information is missing (model, firmware, OS), ask me instead of guessing.

## Useful Commands

```bash
cargo test --workspace                       # unit tests (no hardware needed)
cargo clippy --workspace --all-targets
cargo run -p noir-cli -- list --descriptors  # read-only: HID interfaces + report descriptors
cargo run -p noir-cli -- profile "C:/Program Files (x86)/Noir x Yunzii IF98 Pro/Profiles/lightCus.json"   # dry run: per-key colour packets, nothing sent
cargo run -p noir-cli -- color 255 0 0            # dry run; --apply asks for typed YES and WRITES to the keyboard (allowlisted packets only)
cargo run -p noir-app                        # GUI (read-only for now)
cargo run -p noir-app -- --screen keymap --screenshot out.png   # render a screen to PNG and quit
python tools/keytest.py                      # read-only: what each key press sends to the PC
python design/gen_assets.py                  # regenerate design assets + design/assets/keys.json
```
