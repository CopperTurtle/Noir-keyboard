//! `noir list [--descriptors]`: show the keyboard's HID interfaces (read-only).
//! Lighting commands build a full vendor-style apply (docs/protocol.md, "Apply transaction"):
//! - `noir static <R> <G> <B> [--apply]`: AlwaysOn, one colour.
//! - `noir color <R> <G> <B> [--apply]`: Custom mode, every key one colour.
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
        ["profile", path] => read(path)
            .and_then(|t| noir_protocol::lightcus_from_json(&t))
            .map(|c| noir_protocol::custom_colors(&c)),
        ["replay", path] => read(path).and_then(|t| noir_protocol::parse_capture(&t)),
        _ => {
            eprintln!(
                "usage: noir list [--descriptors]
       noir static|color <R> <G> <B> [--apply]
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
        .and_then(|api| noir_device::send(&api, t));
    log_write(t, &result);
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

/// Appends every attempted write to %LOCALAPPDATA%\noir\writes.log (unix time, result, hex).
fn log_write(t: &Transaction, result: &Result<(), noir_device::SendError>) {
    let Some(dir) =
        std::env::var_os("LOCALAPPDATA").map(|d| std::path::PathBuf::from(d).join("noir"))
    else {
        return;
    };
    let _ = std::fs::create_dir_all(&dir);
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let status = match result {
        Ok(()) => "sent".to_string(),
        Err(e) => format!("failed: {e}"),
    };
    let mut line = format!(
        "{secs} {status}
"
    );
    for s in &t.0 {
        line += &match s {
            Step::Feature(f) => format!(
                "feature {}
",
                hex(f)
            ),
            Step::Output(o) => format!(
                "output {}
",
                hex(o)
            ),
        };
    }
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("writes.log"))
    {
        let _ = std::io::Write::write_all(&mut f, line.as_bytes());
    }
}
