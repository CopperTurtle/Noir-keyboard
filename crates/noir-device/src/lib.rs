//! Device discovery and the single write path.
//!
//! [`send`] is the only function that writes to the keyboard. It refuses any transaction that fails
//! `noir_protocol::Transaction::is_allowed` (docs/prd.md R2). Everything else here is read-only.

/// USB vendor ID. CONFIRMED by enumeration 2026-12-03 (docs/findings-log.md); same value the vendor app
/// matches in `Driver.exe` at 0x443970.
pub const VID: u16 = 0x05AC;
/// USB product ID. CONFIRMED, same source as [`VID`].
pub const PID: u16 = 0x024F;
/// The vendor app only opens device paths containing this interface tag (config interface = USB interface 2).
pub const CONFIG_INTERFACE_TAG: &str = "mi_02";

/// One HID interface as enumerated by the OS.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Interface {
    pub vid: u16,
    pub pid: u16,
    pub interface: i32,
    pub usage_page: u16,
    pub usage: u16,
    pub path: String,
    pub product: String,
}

impl Interface {
    pub fn is_noir(&self) -> bool {
        self.vid == VID && self.pid == PID
    }

    /// Same match the vendor app uses: right VID/PID and a path that contains `mi_02`.
    pub fn is_config(&self) -> bool {
        self.is_noir()
            && self
                .path
                .to_ascii_lowercase()
                .contains(CONFIG_INTERFACE_TAG)
    }
}

impl From<&hidapi::DeviceInfo> for Interface {
    fn from(d: &hidapi::DeviceInfo) -> Self {
        Self {
            vid: d.vendor_id(),
            pid: d.product_id(),
            interface: d.interface_number(),
            usage_page: d.usage_page(),
            usage: d.usage(),
            path: d.path().to_string_lossy().into_owned(),
            product: d.product_string().unwrap_or_default().to_owned(),
        }
    }
}

/// All HID interfaces of the keyboard (VID/PID match), sorted by interface then usage page.
pub fn list(api: &hidapi::HidApi) -> Vec<Interface> {
    let mut v: Vec<Interface> = api
        .device_list()
        .map(Interface::from)
        .filter(Interface::is_noir)
        .collect();
    v.sort_by_key(|i| (i.interface, i.usage_page, i.usage));
    v
}

/// Reads the HID report descriptor of one interface. Opening a HID handle sends nothing to the device.
pub fn report_descriptor(api: &hidapi::HidApi, path: &str) -> hidapi::HidResult<Vec<u8>> {
    let c = std::ffi::CString::new(path).map_err(|e| hidapi::HidError::HidApiError {
        message: e.to_string(),
    })?;
    let dev = api.open_path(&c)?;
    let mut buf = vec![0u8; hidapi::MAX_REPORT_DESCRIPTOR_SIZE];
    let n = dev.get_report_descriptor(&mut buf)?;
    buf.truncate(n);
    Ok(buf)
}

/// Why [`send`] did not write.
#[derive(Debug)]
pub enum SendError {
    /// Fails `Transaction::is_allowed`; nothing was opened or sent.
    NotAllowed,
    /// No interface with VID/PID and `mi_02` is present.
    NoDevice,
    Hid(hidapi::HidError),
}

impl std::fmt::Display for SendError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotAllowed => write!(
                f,
                "transaction is not an allowed lighting apply (Transaction::is_allowed)"
            ),
            Self::NoDevice => write!(
                f,
                "config interface (mi_02) not found; is the keyboard plugged in over USB?"
            ),
            Self::Hid(e) => write!(f, "HID: {e}"),
        }
    }
}

impl From<hidapi::HidError> for SendError {
    fn from(e: hidapi::HidError) -> Self {
        Self::Hid(e)
    }
}

/// Writes one transaction to the config interface with the vendor app's pacing: 50 ms after each
/// feature report, 30 ms between output reports. Checks the allowlist before touching the device.
/// A failure part-way leaves the keyboard without a commit, so its previous lighting stays.
pub fn send(api: &hidapi::HidApi, t: &noir_protocol::Transaction) -> Result<(), SendError> {
    if !t.is_allowed() {
        return Err(SendError::NotAllowed);
    }
    let r = send_steps(api, t);
    log_write(t, &r);
    r
}

/// Opens the config interface once, for repeated [`send_unpaced`] calls.
pub fn open_config(api: &hidapi::HidApi) -> Result<hidapi::HidDevice, SendError> {
    let iface = list(api)
        .into_iter()
        .find(Interface::is_config)
        .ok_or(SendError::NoDevice)?;
    let path = std::ffi::CString::new(iface.path).map_err(|_| SendError::NoDevice)?;
    Ok(api.open_path(&path)?)
}

/// Sends on an open device with no pacing and no log: for the Musical audio packet, sent many
/// times a second (the vendor sends it back to back too). Still allowlist-checked.
pub fn send_unpaced(
    dev: &hidapi::HidDevice,
    t: &noir_protocol::Transaction,
) -> Result<(), SendError> {
    if !t.is_allowed() {
        return Err(SendError::NotAllowed);
    }
    for step in &t.0 {
        match step {
            noir_protocol::Step::Feature(f) => dev.send_feature_report(f)?,
            noir_protocol::Step::Output(o) => {
                dev.write(o)?;
            }
        }
    }
    Ok(())
}

fn send_steps(api: &hidapi::HidApi, t: &noir_protocol::Transaction) -> Result<(), SendError> {
    let dev = open_config(api)?;
    let ms = |n| std::thread::sleep(std::time::Duration::from_millis(n));
    for step in &t.0 {
        match step {
            noir_protocol::Step::Feature(f) => {
                dev.send_feature_report(f)?;
                ms(50);
            }
            noir_protocol::Step::Output(o) => {
                dev.write(o)?;
                ms(30);
            }
        }
    }
    Ok(())
}

/// Appends every write attempt to %LOCALAPPDATA%\noir\writes.log: unix time, result, then each
/// step in hex. Logging problems never block a write.
fn log_write(t: &noir_protocol::Transaction, result: &Result<(), SendError>) {
    let Some(dir) =
        std::env::var_os("LOCALAPPDATA").map(|d| std::path::PathBuf::from(d).join("noir"))
    else {
        return;
    };
    let hex = |b: &[u8]| {
        b.iter()
            .map(|x| format!("{x:02X}"))
            .collect::<Vec<_>>()
            .join(" ")
    };
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let status = match result {
        Ok(()) => "sent".to_string(),
        Err(e) => format!("failed: {e}"),
    };
    let mut text = format!("{secs} {status}\n");
    for s in &t.0 {
        text += &match s {
            noir_protocol::Step::Feature(f) => format!("feature {}\n", hex(f)),
            noir_protocol::Step::Output(o) => format!("output {}\n", hex(o)),
        };
    }
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("writes.log"))
    {
        let _ = std::io::Write::write_all(&mut f, text.as_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn iface(vid: u16, pid: u16, path: &str) -> Interface {
        Interface {
            vid,
            pid,
            interface: 2,
            usage_page: 0xFF00,
            usage: 1,
            path: path.into(),
            product: String::new(),
        }
    }

    #[test]
    fn config_interface_needs_ids_and_mi_02() {
        let p =
            r"\\?\HID#VID_05AC&PID_024F&MI_02#7&1&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}";
        assert!(iface(VID, PID, p).is_config()); // case-insensitive like the Windows path
        assert!(!iface(VID, PID, &p.replace("MI_02", "MI_00")).is_config());
        assert!(!iface(VID, 0x0250, p).is_config());
        assert!(!iface(0x046D, PID, p).is_config());
    }
}
