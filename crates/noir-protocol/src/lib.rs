//! Pure packet builders: no I/O, nothing here talks to the device.
//!
//! Every format below is a HYPOTHESIS from static analysis of the vendor app
//! (docs/protocol.md). No USB capture has confirmed it yet, so nothing built here may be
//! sent to the keyboard until one does (CLAUDE.md, "Never send unknown/untested write commands").

/// Keys with an LED, vendor ids `k1..k98` (`Profiles/lightCus.json`).
pub const KEYS: usize = 98;
/// LED matrix the per-key frame is laid out in (docs/protocol.md, "Per-key colour frame").
pub const ROWS: usize = 6;
pub const COLS: usize = 22;
pub const PLANE: usize = ROWS * COLS; // 132
/// One frame = blue plane, then green, then red.
pub const FRAME: usize = 3 * PLANE; // 396
/// Output report: report ID `00` + 64 data bytes (MI_02, no report IDs).
pub const REPORT: usize = 65;

/// Feature report sent before the frame: opcode `01` (write block), page `0x2C`, `0x14`.
/// From `Driver.exe` 0x443DA0. Meaning of bytes 5, 7 and 8 unknown.
pub const CUSTOM_FRAME_HEADER: [u8; 9] = [0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x2C, 0x00, 0x14];

/// `(row, col)` of key `k(i+1)` in the LED matrix. From the byte stores in `Driver.exe` 0x443DA0.
pub const MATRIX: [(u8, u8); KEYS] = [
    (0, 0),
    (0, 2),
    (0, 3),
    (0, 4),
    (0, 5),
    (0, 6),
    (0, 7),
    (0, 8),
    (0, 9),
    (0, 10),
    (0, 11),
    (0, 12),
    (0, 13),
    (0, 14),
    (0, 15),
    (0, 16),
    (0, 17),
    (1, 0),
    (1, 1),
    (1, 2),
    (1, 3),
    (1, 4),
    (1, 5),
    (1, 6),
    (1, 7),
    (1, 8),
    (1, 9),
    (1, 10),
    (1, 11),
    (1, 12),
    (1, 13),
    (1, 14),
    (1, 15),
    (1, 16),
    (1, 17),
    (2, 0),
    (2, 1),
    (2, 2),
    (2, 3),
    (2, 4),
    (2, 5),
    (2, 6),
    (2, 7),
    (2, 8),
    (2, 9),
    (2, 10),
    (2, 11),
    (2, 12),
    (2, 13),
    (2, 14),
    (2, 15),
    (2, 16),
    (2, 17),
    (3, 0),
    (3, 1),
    (3, 2),
    (3, 3),
    (3, 4),
    (3, 5),
    (3, 6),
    (3, 7),
    (3, 8),
    (3, 9),
    (3, 10),
    (3, 11),
    (3, 13),
    (3, 14),
    (3, 15),
    (3, 16),
    (4, 0),
    (4, 2),
    (4, 3),
    (4, 4),
    (4, 5),
    (4, 6),
    (4, 7),
    (4, 8),
    (4, 9),
    (4, 10),
    (4, 11),
    (4, 12),
    (4, 13),
    (4, 14),
    (4, 15),
    (4, 16),
    (4, 17),
    (5, 0),
    (5, 1),
    (5, 2),
    (5, 6),
    (5, 9),
    (5, 10),
    (5, 11),
    (5, 12),
    (5, 13),
    (5, 14),
    (5, 15),
    (5, 16),
];

/// Per-key colour frame: `rgb[i]` is `[R, G, B]` of key `k(i+1)`. Unused matrix cells stay 0.
pub fn custom_frame(rgb: &[[u8; 3]; KEYS]) -> [u8; FRAME] {
    let mut f = [0u8; FRAME];
    for (c, &(r, col)) in rgb.iter().zip(MATRIX.iter()) {
        let cell = r as usize * COLS + col as usize;
        f[cell] = c[2]; // blue plane
        f[PLANE + cell] = c[1];
        f[2 * PLANE + cell] = c[0];
    }
    f
}

/// Split a frame into the 7 output reports the vendor app writes after the header.
/// The vendor leaves stale bytes after byte 396 of the last report; this pads with zeros.
pub fn output_reports(frame: &[u8; FRAME]) -> Vec<[u8; REPORT]> {
    frame
        .chunks(REPORT - 1)
        .map(|c| {
            let mut r = [0u8; REPORT];
            r[1..=c.len()].copy_from_slice(c);
            r
        })
        .collect()
}

/// One device write: a feature-report header, then output reports (docs/protocol.md, "Command pattern").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    pub header: [u8; 9],
    pub reports: Vec<[u8; REPORT]>,
}

/// The only commands that may reach the device: (header, number of output reports).
/// Lighting candidates only. Keymap pages and opcode `08` must never be added (docs/protocol.md).
pub const ALLOWED: &[([u8; 9], usize)] = &[(CUSTOM_FRAME_HEADER, 7)];

impl Command {
    /// True only for an exact allowlisted header with its exact report count.
    pub fn is_allowed(&self) -> bool {
        ALLOWED
            .iter()
            .any(|(h, n)| *h == self.header && *n == self.reports.len())
    }
}

/// Per-key colour upload as one command.
pub fn custom_frame_command(rgb: &[[u8; 3]; KEYS]) -> Command {
    Command {
        header: CUSTOM_FRAME_HEADER,
        reports: output_reports(&custom_frame(rgb)),
    }
}

/// Reads `Profiles/lightCus.json` text: `{"keyboard": {"k1": {"R": "0", "G": "0", "B": "0", ...}}}`.
pub fn lightcus_from_json(text: &str) -> Result<[[u8; 3]; KEYS], String> {
    let v: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let kb = &v["keyboard"];
    let mut out = [[0u8; 3]; KEYS];
    for (i, c) in out.iter_mut().enumerate() {
        let id = format!("k{}", i + 1);
        for (j, ch) in ["R", "G", "B"].iter().enumerate() {
            let s = kb[&id][ch]
                .as_str()
                .ok_or_else(|| format!("{id}.{ch}: missing or not a string"))?;
            c[j] = s
                .parse()
                .map_err(|_| format!("{id}.{ch}: {s:?} is not 0..=255"))?;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matrix_cells_unique_and_in_bounds() {
        let mut seen = [false; PLANE];
        for &(r, c) in &MATRIX {
            assert!((r as usize) < ROWS && (c as usize) < COLS);
            let cell = r as usize * COLS + c as usize;
            assert!(!seen[cell], "cell {r},{c} used twice");
            seen[cell] = true;
        }
    }

    #[test]
    fn frame_matches_vendor_offsets() {
        let mut rgb = [[0u8; 3]; KEYS];
        rgb[0] = [0x11, 0x22, 0x33]; // k1 Esc
        rgb[53] = [0x44, 0x55, 0x66]; // k54, row 3 col 0
        let f = custom_frame(&rgb);
        // Vendor stream offsets from Driver.exe 0x443DA0: B1 at 0, G1 at 132, R1 at 264, B54 at 66.
        assert_eq!((f[0], f[132], f[264]), (0x33, 0x22, 0x11));
        assert_eq!((f[66], f[132 + 66], f[264 + 66]), (0x66, 0x55, 0x44));
        assert_eq!(f.iter().filter(|&&b| b != 0).count(), 6);
    }

    #[test]
    fn seven_reports_with_report_id_zero() {
        let r = output_reports(&[0xAB; FRAME]);
        assert_eq!(r.len(), 7);
        assert!(r.iter().all(|p| p[0] == 0));
        assert_eq!(r[6][1..=12], [0xAB; 12]); // 396 - 6*64 = 12 bytes in the last report
        assert!(r[6][13..].iter().all(|&b| b == 0));
    }

    #[test]
    fn only_allowlisted_commands_pass() {
        let ok = custom_frame_command(&[[1, 2, 3]; KEYS]);
        assert!(ok.is_allowed());
        let mut short = ok.clone();
        short.reports.pop();
        assert!(!short.is_allowed());
        // Keymap page 0x08 and opcode 08 (docs/protocol.md never-send list).
        for h in [
            [0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x08, 0x00, 0x14],
            [0x00, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x08, 0x00],
        ] {
            assert!(
                !Command {
                    header: h,
                    ..ok.clone()
                }
                .is_allowed()
            );
        }
    }

    #[test]
    fn lightcus_parse() {
        let mut j = String::from(r#"{"keyboard":{"#);
        for k in 1..=KEYS {
            let r = if k == 2 { "255" } else { "0" };
            j += &format!(r#""k{k}":{{"R":"{r}","G":"0","B":"7","name":"x"}},"#);
        }
        j.pop();
        j += "}}";
        let c = lightcus_from_json(&j).unwrap();
        assert_eq!((c[0], c[1]), ([0, 0, 7], [255, 0, 7]));
        assert!(lightcus_from_json(&j.replace("\"255\"", "\"256\"")).is_err());
    }
}
