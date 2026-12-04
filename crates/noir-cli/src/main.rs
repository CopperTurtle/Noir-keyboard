//! `noir list [--descriptors]`: show the keyboard's HID interfaces.
//! `noir profile <lightCus.json>`: dry run, print the packets a per-key colour upload would use.
//! Nothing in this binary sends anything to the device.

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
        _ => {
            eprintln!("usage: noir list [--descriptors] | noir profile <lightCus.json>");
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
    println!("feature  {}", hex(&noir_protocol::CUSTOM_FRAME_HEADER));
    for (i, r) in noir_protocol::output_reports(&noir_protocol::custom_frame(&rgb))
        .iter()
        .enumerate()
    {
        println!("output{i}  {}", hex(r));
    }
    ExitCode::SUCCESS
}
