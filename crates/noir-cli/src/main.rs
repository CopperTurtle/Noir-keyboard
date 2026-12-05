//! `noir list [--descriptors]`: show the keyboard's HID interfaces (read-only).
//! Lighting commands build a full vendor-style apply (docs/protocol.md, "Apply transaction"):
//! - `noir static <R> <G> <B> [--apply]`: AlwaysOn, one colour.
//! - `noir color <R> <G> <B> [--apply]`: Custom mode, every key one colour.
//! - `noir gradient [--apply]`: Custom mode, red to blue left to right, more green lower down
//!   (checks that every key sits at its real row/column).
//! - `noir stream-test [--apply]`: gradient apply (Custom mode), then green and blue frame + commit,
//!   3 s apart (does a bare frame update the LEDs? docs/prd.md P5).
//! - `noir effect <0-16> [--apply]`: a built-in effect with the vendor's own settings.
//! - `noir music-probe [--apply]`: with the keyboard already in Musical mode, sends fixed band
//!   patterns for 8 s each (to learn how the firmware draws them). Only the Musical audio packet.
//! - `noir profile <lightCus.json> [--apply]`: Custom mode from a vendor per-key profile.
//! - `noir replay <capture.txt> [--apply]`: resend a captured vendor apply byte for byte.
//!
//! Each prints the exact packets. Nothing is sent without `--apply` and a typed `YES`, and only
//! shapes that pass `Transaction::is_allowed` can be sent (docs/prd.md R2).

use std::process::ExitCode;

use noir_protocol::{Step, Transaction};

fn hex(b: &[u8]) -> String {
    b.iter()
        .map(|x| format!("{x:02X}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut a: Vec<&str> = args.iter().map(String::as_str).collect();
    let apply = a.last() == Some(&"--apply");
    if apply {
        a.pop();
    }
    let t = match a.as_slice() {
        ["list"] if !apply => return list(false),
        ["list", "--descriptors"] if !apply => return list(true),
        ["static", r, g, b] => rgb(r, g, b).map(|c| noir_protocol::static_color(c, 6, 3)),
        ["color", r, g, b] => {
            rgb(r, g, b).map(|c| noir_protocol::custom_colors(&[c; noir_protocol::KEYS]))
        }
        ["stream-test"] => return stream_test(apply),
        ["music-probe"] => return music_probe(apply),
        ["effect", m] => match m.parse::<u8>() {
            Ok(m) if m <= 16 => Ok(noir_protocol::vendor_effect(m, None)),
            _ => Err("effect must be 0..=16".into()),
        },
        ["gradient"] => Ok(noir_protocol::custom_colors(&gradient())),
        ["profile", path] => read(path)
            .and_then(|t| noir_protocol::lightcus_from_json(&t))
            .map(|c| noir_protocol::custom_colors(&c)),
        ["replay", path] => read(path).and_then(|t| noir_protocol::parse_capture(&t)),
        _ => {
            eprintln!(
                "usage: noir list [--descriptors]
       noir static|color <R> <G> <B> [--apply]
       noir gradient [--apply]
       noir stream-test [--apply]
       noir music-probe [--apply]
       noir effect <0-16> [--apply]
       noir profile <lightCus.json> [--apply]
       noir replay <capture.txt> [--apply]"
            );
            return ExitCode::from(2);
        }
    };
    match t {
        Ok(t) => send(&t, apply),
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(2)
        }
    }
}

fn rgb(r: &str, g: &str, b: &str) -> Result<[u8; 3], String> {
    match (r.parse(), g.parse(), b.parse()) {
        (Ok(r), Ok(g), Ok(b)) => Ok([r, g, b]),
        _ => Err("R G B must each be 0..=255".into()),
    }
}

/// Gradient full apply, then two frame + commit steps. One confirmation for the whole sequence.
fn stream_test(apply: bool) -> ExitCode {
    let steps = [
        noir_protocol::custom_colors(&gradient()),
        noir_protocol::frame_commit(&[[0, 255, 0]; noir_protocol::KEYS]),
        noir_protocol::frame_commit(&[[0, 0, 255]; noir_protocol::KEYS]),
    ];
    for t in &steps {
        print(t);
        println!();
    }
    if !apply {
        println!("DRY RUN, nothing sent. Add --apply to send.");
        return ExitCode::SUCCESS;
    }
    print!("Sends: gradient, then (3 s) all green, then (3 s) all blue. Type YES to send: ");
    let _ = std::io::Write::flush(&mut std::io::stdout());
    let mut answer = String::new();
    if std::io::stdin().read_line(&mut answer).is_err() || answer.trim() != "YES" {
        println!("Not sent.");
        return ExitCode::FAILURE;
    }
    let api = match hidapi::HidApi::new() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };
    for (i, t) in steps.iter().enumerate() {
        if i > 0 {
            std::thread::sleep(std::time::Duration::from_secs(3));
        }
        if let Err(e) = noir_device::send(&api, t) {
            eprintln!("error at step {}: {e}", i + 1);
            return ExitCode::FAILURE;
        }
        println!("step {} sent", i + 1);
    }
    ExitCode::SUCCESS
}

/// Musical packet from 16 levels 0..1 (16 stereo i16 frames, both channels the same).
fn music_levels(levels: [f32; 16]) -> noir_protocol::Transaction {
    let mut a = [0u8; 64];
    for (i, v) in levels.iter().enumerate() {
        let s = ((v * 32767.0) as i16).to_le_bytes();
        a[i * 4..i * 4 + 2].copy_from_slice(&s);
        a[i * 4 + 2..i * 4 + 4].copy_from_slice(&s);
    }
    noir_protocol::music_packet(&a)
}

/// Fixed patterns, 4 s each, so the user can say what the firmware draws for each.
fn music_probe(apply: bool) -> ExitCode {
    let ramp: [f32; 16] = std::array::from_fn(|i| i as f32 / 15.0);
    let phases: [(&str, [f32; 16]); 7] = [
        ("1 silence (all 0)", [0.0; 16]),
        ("2 all full (1.0)", [1.0; 16]),
        ("3 all half (0.5)", [0.5; 16]),
        (
            "4 first 4 frames full, rest 0",
            std::array::from_fn(|i| if i < 4 { 1.0 } else { 0.0 }),
        ),
        (
            "5 last 4 frames full, rest 0",
            std::array::from_fn(|i| if i >= 12 { 1.0 } else { 0.0 }),
        ),
        ("6 ramp 0 -> 1", ramp),
        ("7 silence again", [0.0; 16]),
    ];
    for (n, l) in &phases {
        println!("{n}");
        print(&music_levels(*l));
    }
    if !apply {
        println!("DRY RUN, nothing sent. Add --apply to send.");
        return ExitCode::SUCCESS;
    }
    print!("Keyboard must be in Musical mode. Sends 7 patterns, 8 s each. Type YES to send: ");
    let _ = std::io::Write::flush(&mut std::io::stdout());
    let mut answer = String::new();
    if std::io::stdin().read_line(&mut answer).is_err() || answer.trim() != "YES" {
        println!("Not sent.");
        return ExitCode::FAILURE;
    }
    let dev = match hidapi::HidApi::new()
        .map_err(noir_device::SendError::Hid)
        .and_then(|api| noir_device::open_config(&api))
    {
        Ok(d) => d,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };
    for (n, l) in &phases {
        println!("{n}");
        let t = music_levels(*l);
        let start = std::time::Instant::now();
        while start.elapsed() < std::time::Duration::from_secs(8) {
            if let Err(e) = noir_device::send_unpaced(&dev, &t) {
                eprintln!("error: {e}");
                return ExitCode::FAILURE;
            }
            std::thread::sleep(std::time::Duration::from_millis(64));
        }
    }
    ExitCode::SUCCESS
}

/// Colour from matrix position: red to blue by column, green rises by row.
fn gradient() -> [[u8; 3]; noir_protocol::KEYS] {
    noir_protocol::MATRIX.map(|(row, col)| {
        let x = (col as u32 * 255 / (noir_protocol::COLS as u32 - 1)) as u8;
        [255 - x, row * 50, x]
    })
}

fn read(path: &str) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))
}

fn list(descriptors: bool) -> ExitCode {
    let api = match hidapi::HidApi::new() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("error: HID init failed: {e}");
            return ExitCode::FAILURE;
        }
    };
    let found = noir_device::list(&api);
    if found.is_empty() {
        println!(
            "no HID interface with {:04X}:{:04X} found",
            noir_device::VID,
            noir_device::PID
        );
        println!("(is the keyboard plugged in over USB? 2.4 GHz and Bluetooth use other IDs)");
        return ExitCode::FAILURE;
    }
    for i in &found {
        let tag = if i.is_config() {
            "  <- config (mi_02)"
        } else {
            ""
        };
        println!(
            "{:04X}:{:04X}  if {:>2}  usage {:04X}:{:04X}  {}{tag}",
            i.vid, i.pid, i.interface, i.usage_page, i.usage, i.product
        );
        println!("    {}", i.path);
        if descriptors {
            match noir_device::report_descriptor(&api, &i.path) {
                Ok(d) => println!("    descriptor ({} B): {}", d.len(), hex(&d)),
                Err(e) => println!("    descriptor: unavailable ({e})"),
            }
        }
    }
    ExitCode::SUCCESS
}

fn print(t: &Transaction) {
    for (i, s) in t.0.iter().enumerate() {
        match s {
            Step::Feature(f) => println!("{i:2} feature {}", hex(f)),
            Step::Output(o) => println!("{i:2} output  {}", hex(o)),
        }
    }
}

/// Prints the transaction; sends it only with `--apply` and a typed `YES`.
fn send(t: &Transaction, apply: bool) -> ExitCode {
    print(t);
    if !t.is_allowed() {
        eprintln!("error: not an allowed lighting apply (Transaction::is_allowed); refusing");
        return ExitCode::FAILURE;
    }
    if !apply {
        println!("DRY RUN, nothing sent. Add --apply to send.");
        return ExitCode::SUCCESS;
    }
    println!();
    println!("This writes the lighting settings to the keyboard, like Apply in the vendor app.");
    println!("The keymap is not touched. Lighting can be changed back with right Fn + right Ctrl.");
    print!("Type YES to send: ");
    let _ = std::io::Write::flush(&mut std::io::stdout());
    let mut answer = String::new();
    if std::io::stdin().read_line(&mut answer).is_err() || answer.trim() != "YES" {
        println!("Not sent.");
        return ExitCode::FAILURE;
    }
    let result = hidapi::HidApi::new()
        .map_err(noir_device::SendError::Hid)
        .and_then(|api| noir_device::send(&api, t)); // send() also appends to writes.log
    match result {
        Ok(()) => {
            println!("Sent. Check the keyboard and record the result in docs/findings-log.md.");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: not sent: {e}");
            ExitCode::FAILURE
        }
    }
}
