# Tech Stack (Rust)

Status: in use since 2026-12-03 (workspace: `noir-device`, `noir-cli`, `noir-app`). Crates below marked planned are not created yet.

## Workspace layout

```
crates/
  noir-protocol/   # pure packet builders/parsers (no I/O), unit-tested
  noir-device/     # HID I/O thread, reconnect, throttling, raw hex logging
  noir-effects/    # effect engine: frame(t) -> [Rgb; 98]
  noir-keymap/     # host-side remap (WH_KEYBOARD_LL), onboard keymap read/backup
  noir-app/        # GUI
tools/             # capture diff / pcap parsers
```

The UI crate is the only one that depends on the GUI framework, so it can be swapped.

## UI framework candidates

| Framework | Looks / visual freedom | Fit for this app | Risk |
|-----------|------------------------|------------------|------|
| **egui / eframe** (0.34) | Default look is "tool-like", but custom `Painter` and wgpu paint callbacks draw anything; monochrome + mono font theme is easy | Immediate mode is ideal for a 60 fps LED preview; pure Rust; most-downloaded Rust GUI crate | Complex widgets need hand work |
| **Tauri 2** + web frontend | Highest: CSS, Canvas/WebGL, GSAP; Figma/HTML mockups map 1:1 | Rust backend for all device logic; UI in TS/HTML (two languages, IPC boundary). Uses WebView2 (bundled with Windows 11) | Not pure Rust |
| **iced** (0.14, Dec 2025) | Good; `shader` widget (wgpu) + Animation API; `iced_anim` for springs | Elm architecture, pure Rust | Slower ecosystem pace |
| **GPUI** + gpui-component | Most polished pure-Rust look (Zed editor), 60+ components | Pure Rust, GPU | Thin docs, steep curve; Windows support newer; risky for the "never crash" goal |
| **Slint** | Declarative `.slint` DSL, live preview, custom styling | Good for a designed UI | DSL instead of Rust; royalty-free license required for closed source (fine for desktop) |
| ratatui in a window (`egui_ratatui`, `ratatui-wgpu`) | Literal terminal/ASCII look | Matches the dot-matrix concept exactly; can be embedded as a panel inside egui | Not a full app framework alone |

Skipped: Dioxus desktop (also webview: use Tauri instead), Makepad, Freya, Xilem/Masonry, Vizia, Floem (younger or experimental).

## Supporting libraries

| Need | Crate | Note |
|------|-------|------|
| HID I/O | `hidapi` 2.6 with `windows-native` (pure Rust backend, no C build) | Mature, feature + output reports on Windows. `async-hid` is cleaner but its feature-report API is still unfinished |
| Packet structs | `binrw` | Declarative read/write of report layouts; pairs with `proptest`/`insta` for tests |
| Read captures | `pcap-file` | Parse USBPcap `.pcapng` in `tools/` for diffing |
| Color math | `palette` | OKLCH gradients look much better than HSV rainbows |
| Procedural effects | `noise`, `glam` | Simplex noise for "starfield"/"rain"/"ocean wave" effects |
| Audio-reactive (later) | `cpal` + `spectrum-analyzer` | Music visualizer mode |
| Host-side remap | `windows` (Win32 `SetWindowsHookExW` WH_KEYBOARD_LL) | Fully reversible. Study `kanata` (LGPL-3.0) for design; do not copy code into a differently-licensed app. Avoid the Interception kernel driver at first |
| Tray / menus | `tray-icon`, `muda` | Run in background, quick effect switch |
| Startup, single instance | `auto-launch`, `single-instance` | |
| Window polish | `window-vibrancy` | Mica/Acrylic; optional with a pure-black theme |
| Logging | `tracing`, `tracing-appender` | Raw packets in hex at debug level |
| Config | `serde`, `serde_json`, `toml`, `directories` | |
| Errors | `thiserror` (libs), `anyhow` (app) | |
| Threads | `crossbeam-channel` | UI never blocks on device I/O |
| Font | Cascadia Mono (UI) + Segoe UI Bold (keycap legends), loaded from `C:\Windows\Fonts` for now | embed before release |

## Reverse-engineering tooling

| Tool | Purpose | Installed on dev PC (2026-12-03) |
|------|---------|----------------------------------|
| Rust toolchain (rustup) | build | yes: rustc 1.100.1 stable-x86_64-pc-windows-msvc + VS 2022 Build Tools (C++ workload, Windows SDK) |
| Wireshark + USBPcap | capture vendor app traffic | no |
| Ghidra (needs JDK 21+) | static analysis of the MFC `.exe` | no (JDK 11 only) |
| REA plugin 7.0.0 | agent-driven binary/protocol analysis | works since Node 22.23.5; no deep provider (Ghidra needs `GHIDRA_INSTALL_DIR`, Ghidra >=12.2) |
| FigCraft 0.18.1 | app design (MCP server `figcraft`) | yes, `E:\Workspace\figcraft\` |

## Decision

**Decided 2026-12-03: egui / eframe with `egui-wgpu`.** In use: eframe 0.38 (API: `App::ui`, `egui::Panel::top/left(..).show(ui, ..)`). Reasons: the core visuals (98-key dot-matrix preview, halftone backgrounds, 60 fps LED preview) are custom-drawn, which egui paints every frame, and `egui-wgpu` paint callbacks can run shaders in the same render pass; single language (Rust); Apache-2.0/MIT. Trade-offs accepted: egui is 0.x with breaking releases (pin the version), and the design is translated by hand into `egui::Style`. Tauri 2 stays the fallback if pixel-exact design matching becomes more important than all-Rust.

Design tool: FigCraft (not Figma), see `docs/design.md`.
