//! Read-only device discovery. Nothing in this crate writes to the keyboard.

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
