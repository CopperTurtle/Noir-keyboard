# PRD: Noir keyboard app

Product requirements and the phase plan. **This file is the tracker.** Every session starts by reading "Current position" and ends by updating it (CLAUDE.md, "Session start/end").

Rules, safety protocol and reverse-engineering workflow live in `CLAUDE.md`. Packet formats live in `docs/protocol.md`. Dated experiments live in `docs/findings-log.md`.

## 1. Problem

The vendor app for the Noir x Yunzii IF98 Pro (v1.0.0.2, Win32/MFC):

- force-closes at random, and since 2026-12-03 it hangs on launch before it talks to the keyboard;
- offers few RGB modes;
- an earlier remap attempt corrupted the keymap, so the user does not trust keymap tools.

## 2. Goal

A stable Windows app that controls the keyboard over wired USB:

1. RGB: static colour, vendor effects, per-key colour, and new effects the vendor app does not have.
2. Other lights (indicators, side light), if the hardware has them.
3. Key remapping: host-side first (fully reversible), onboard only under the Key Mapping Safety Protocol.
4. Reliable detection and reconnect.

Non-goals: firmware flashing, bypassing licensing, shipping vendor binaries, 2.4 GHz / Bluetooth before wired USB is done.

## 3. Users and success criteria

User: the keyboard owner on Windows 11 (laptop), Indonesian speaker, wants it to "just work" without the vendor app.

The product succeeds when:

- the app runs for days in the tray without a crash;
- setting a colour or effect takes effect in under 200 ms and survives a replug, if the firmware stores it;
- no session ever leaves the keyboard in a state the user cannot restore;
- the keymap is never written until backup and restore are proven.

## 4. Requirements

| ID | Requirement | Priority |
|----|-------------|----------|
| R1 | Detect the keyboard (`05AC:024F`, `MI_02`); show connected / disconnected; reconnect automatically | Must |
| R2 | Every device write goes through one gated path: allowlisted packets only, dry run by default, `--apply` plus confirmation, hex log | Must |
| R3 | Static colour + brightness for the whole board | Must |
| R4 | Select vendor built-in effects with speed / direction / colour | Must |
| R5 | Per-key colour, edited on the keyboard preview | Should |
| R6 | Custom effects computed on the PC and streamed as per-key frames | Should |
| R7 | Host-side key remap (low-level hook), off when the app closes | Should |
| R8 | Read and back up the onboard keymap; restore tested | Should |
| R9 | Onboard keymap write, one key at a time, under the safety protocol | Could |
| R10 | Indicator / side light control | Could |
| R11 | Tray icon, start with Windows, single instance | Could |
| R12 | 2.4 GHz dongle, then Bluetooth | Later |

## 5. Phases

Each phase has an exit criterion. A phase is done only when its exit criterion is met and logged. "Device" says whether the keyboard must be plugged in.

| Phase | Scope | Device | Exit criterion | Status |
|-------|-------|--------|----------------|--------|
| **P0 Foundation** | Device ID, Rust workspace, `noir list`, app shell, visual design | yes (ID only) | `05AC:024F` / `MI_02` CONFIRMED; app shell runs | **done** 2026-12-03 |
| **P1 Protocol discovery (static)** | Decode the vendor app's packets from `Driver.exe`, since the app hangs and cannot be captured | no | `protocol.md` has a HYPOTHESIS entry for per-key colour, effect table, and every opcode the app sends, with never-send list | **in progress**: per-key frame done; effect table partly; opcodes `0E`, `06`, page 0 unknown |
| **P2 Safety tooling** | One gated write path (R2): allowlist in `noir-protocol`, `send` in `noir-device`, dry run / `--apply` / typed confirm in `noir-cli`, hex log | no | Unit tests prove non-allowlisted packets cannot be sent; dry run prints exact bytes | **done** 2026-12-04 |
| **P3 First confirmed write** | One user-approved test: all keys one colour via the per-key frame. Then static colour, brightness, effect select | **yes** | At least one lighting packet CONFIRMED in `protocol.md`; recovery noted (Fn combo or vendor reset) | blocked on device |
| **P4 Lighting in the app** | Lighting screen sends colour / effect / per-key edits through the P2 path; device thread; reconnect (R1, R3-R5) | yes for test | Change colour from the GUI; unplug and replug without crash | not started |
| **P5 Custom effects** | `noir-effects`: `frame(t) -> [Rgb; 98]`, streaming with throttle (R6) | yes for test | 3 new effects run 30 min without a stall | not started |
| **P6 Keymap, safe side** | Host-side remap (R7). Static analysis of keymap read; read-only dump + backup (R8) | partly | Host remap works and turns off on exit; full keymap backup file exists | not started |
| **P7 Onboard keymap write** | One harmless key, Key Mapping Safety Protocol in full (R9) | yes | Write, read-back and restore verified 3 times | not started |
| **P8 Extras** | Other lights (R10), tray / autostart (R11) | yes | per feature | not started |
| **P9 Wireless** | 2.4 GHz dongle, then Bluetooth (R12) | yes | per mode | not started |
| **P10 Release** | Embed fonts, installer, README for users | no | Clean install on a second PC | not started |

Phases that need the device can be prepared offline: write the code, keep it dry-run, and run the device test when the keyboard is plugged in.

## 6. Current position

Updated: 2026-12-04.

- **Phase:** P2 done. P1 has loose ends (effect table byte order, opcodes `0E` / `06`, page 0). P3 is next and needs the keyboard.
- **Last done:** gated write path. `noir_protocol::ALLOWED` holds only the per-key colour frame. `noir_device::send` is the only write function and checks the allowlist first. `noir color R G B [--apply]` runs as a dry run unless `--apply` is given, then asks for a typed `YES` and logs to `%LOCALAPPDATA%\noir\writes.log`.
- **Next task (needs device):** P3 test 1. Plug in over USB, run `noir list`, then `noir color 255 0 0` (dry run). After the user says yes, add `--apply`. Watch the LEDs and log the result in `findings-log.md`.
- **Next task (offline):** finish P1 loose ends; start the P4 device thread (UI never blocks on I/O).
- **Blocked:** P3 needs the keyboard plugged in and the user's explicit "yes" for the first write.
- **Open questions:** does the per-key frame alone switch to custom mode? What do opcodes `0E` and `06` do? Is there a hardware reset combo (not found yet)?

## 7. Risks

| Risk | Mitigation |
|------|------------|
| A wrong write corrupts onboard config (it happened before with the keymap) | Allowlist + dry run + confirm (P2); keymap last (P6-P7); never-send list in `protocol.md` |
| The vendor app cannot restore defaults because it hangs | Find a hardware reset combo before P3 writes; keep the vendor app installed |
| Static-analysis hypotheses are wrong | P3 starts with the lowest-risk packet (colour only) and one change per test |
| Opcode `08` may be a firmware / reset step | Never sent; not on the allowlist |
| Session context lost between sessions | This file's "Current position" is updated every session |
