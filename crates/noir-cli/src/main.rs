//! `noir list [--descriptors]`: show the keyboard's HID interfaces.
//! `noir profile <lightCus.json>`: dry run, print the packets a per-key colour upload would use.
//! `noir color <R> <G> <B> [--apply]`: all keys one colour. Dry run unless `--apply`, then it asks
//! for a typed `YES` and sends through `noir_device::send` (allowlisted only, docs/prd.md R2).

use std::process::ExitCode;

fn hex(b: &[u8]) -> String {
    b.iter()
        .map(|x| format!("{x:02X}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["list"] => list(false),
        ["list", "--descriptors"] => list(true),
        ["profile", path] => profile(path),
        ["color", r, g, b] => color(r, g, b, false),
        ["color", r, g, b, "--apply"] => color(r, g, b, true),
        _ => {
            eprintln!(
                "usage: noir list [--descriptors] | noir profile <lightCus.json> | noir color <R> <G> <B> [--apply]"
            );
            ExitCode::from(2)
        }
    }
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

/// Dry run only: builds the per-key colour packets from a vendor `lightCus.json` and prints them.
/// The format is a HYPOTHESIS (docs/protocol.md); there is no send path.
fn profile(path: &str) -> ExitCode {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("error: {path}: {e}");
            return ExitCode::FAILURE;
        }
    };
    let rgb = match noir_protocol::lightcus_from_json(&text) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("error: {path}: {e}");
            return ExitCode::FAILURE;
        }
    };
    let lit = rgb.iter().filter(|c| **c != [0, 0, 0]).count();
    println!(
        "DRY RUN, nothing sent. {lit}/{} keys non-black. Format: HYPOTHESIS (docs/protocol.md)",
        rgb.len()
    );
    print_command(&noir_protocol::custom_frame_command(&rgb));
    ExitCode::SUCCESS
}

fn print_command(cmd: &noir_protocol::Command) {
    println!("feature  {}", hex(&cmd.header));
    for (i, r) in cmd.reports.iter().enumerate() {
        println!("output{i}  {}", hex(r));
    }
}

/// All keys one colour: the first device test planned for phase P3 (docs/prd.md).
fn color(r: &str, g: &str, b: &str, apply: bool) -> ExitCode {
    let (Ok(r8), Ok(g8), Ok(b8)) = (r.parse::<u8>(), g.parse::<u8>(), b.parse::<u8>()) else {
        eprintln!("error: R G B must each be 0..=255");
        return ExitCode::from(2);
    };
    let cmd = noir_protocol::custom_frame_command(&[[r8, g8, b8]; noir_protocol::KEYS]);
    println!(
        "Per-key colour frame, all keys {r8},{g8},{b8}. Format: HYPOTHESIS (docs/protocol.md)"
    );
    print_command(&cmd);
    if !apply {
        println!("DRY RUN, nothing sent. Add --apply to send.");
        return ExitCode::SUCCESS;
    }
    println!();
    println!("This writes to the keyboard. The format is not confirmed by a capture yet.");
    println!(
        "Risk: the keyboard may switch to custom-colour mode or ignore the packet; the vendor app,"
    );
    println!(
        "which normally restores lighting, currently hangs. The keymap is not touched by this command."
    );
    print!("Type YES to send: ");
    let _ = std::io::Write::flush(&mut std::io::stdout());
    let mut answer = String::new();
    if std::io::stdin().read_line(&mut answer).is_err() || answer.trim() != "YES" {
        println!("Not sent.");
        return ExitCode::FAILURE;
    }
    let api = match hidapi::HidApi::new() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("error: HID init failed: {e}");
            return ExitCode::FAILURE;
        }
    };
    let result = noir_device::send(&api, &cmd);
    log_write(&cmd, &result);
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
fn log_write(cmd: &noir_protocol::Command, result: &Result<(), noir_device::SendError>) {
    let Some(dir) =
        std::env::var_os("LOCALAPPDATA").map(|d| std::path::PathBuf::from(d).join("noir"))
    else {
        return;
    };
    let _ = std::fs::create_dir_all(&dir);
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let status = match result {
        Ok(()) => "sent".to_string(),
        Err(e) => format!("failed: {e}"),
    };
    let mut line = format!("{t} {status}\nfeature {}\n", hex(&cmd.header));
    for r in &cmd.reports {
        line += &format!("output {}\n", hex(r));
    }
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("writes.log"))
    {
        let _ = std::io::Write::write_all(&mut f, line.as_bytes());
    }
}
