//! Pure packet builders: no I/O, nothing here talks to the device.
//!
//! Formats: docs/protocol.md. The apply transaction, effect table and per-key frame (Esc) are
//! CONFIRMED by USB captures of the vendor app (`captures/*.txt`), and the tests below rebuild those
//! captures byte for byte. Only the shapes in [`Transaction::is_allowed`] may be sent.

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

/// One USB transfer to the config interface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// HID SET_REPORT(Feature): report ID `00` + 8 bytes.
    Feature([u8; 9]),
    /// Interrupt OUT (ep `0x04`): report ID `00` + 64 bytes.
    Output([u8; REPORT]),
}

/// A whole vendor-style "apply" (docs/protocol.md, "Apply transaction", CONFIRMED by capture).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transaction(pub Vec<Step>);

/// Begin: feature `0E`, then one output starting `b5 02 01 00 b5 08 08 08`.
pub const BEGIN: [u8; 9] = [0x00, 0x0E, 0x00, 0x00, 0x00, 0x00, 0x00, 0x08, 0x00];
pub const BEGIN_OUTPUT: [u8; 8] = [0xB5, 0x02, 0x01, 0x00, 0xB5, 0x08, 0x08, 0x08];
/// Effect table: feature header, then 6 output reports (384 bytes).
pub const TABLE_HEADER: [u8; 9] = [0x00, 0x01, 0x00, 0x00, 0x00, 0x40, 0x00, 0x00, 0x14];
pub const TABLE: usize = 6 * (REPORT - 1);
/// Commit: feature `08`, no output reports.
pub const COMMIT: [u8; 9] = [0x00, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x08, 0x00];
/// Musical (effect 16) audio packet header: feature `06 00 00 00 40 00 40 00`, then one 64-byte
/// output of raw loopback audio. No begin, no commit. The vendor sends it every 128 ms
/// (`SetTimer` id 0x40F, 0x80 ms) from `0x46B66E` (HYPOTHESIS: static analysis, not captured).
pub const MUSIC_HEADER: [u8; 9] = [0x00, 0x06, 0x00, 0x00, 0x00, 0x40, 0x00, 0x40, 0x00];
/// Musical effect index.
pub const MODE_MUSICAL: u8 = 16;

/// Vendor effect index of Custom (per-key) mode; only this mode sends the per-key frame.
pub const MODE_CUSTOM: u8 = 0x11;

/// Captured vendor apply (AlwaysOn red, fresh app start, no stale bytes). Its effect table is the
/// template every builder patches, so unknown table bytes are always the vendor's own.
const TEMPLATE_CAPTURE: &str = include_str!("../../../captures/20261204-static-red.txt");

impl Transaction {
    /// The allowlist: only the exact shape the vendor app sends for lighting.
    /// `BEGIN`, its output, `TABLE_HEADER` + 6 outputs, optional `CUSTOM_FRAME_HEADER` + 7 outputs,
    /// `COMMIT`. Also a frame + commit (`CUSTOM_FRAME_HEADER` + 7 outputs + `COMMIT`, the vendor's
    /// own tail) for streaming in Custom mode; a bare frame is ignored by the keyboard. And the
    /// Musical audio packet (`MUSIC_HEADER` + 1 output). Anything else (keymap pages, other opcodes, extra or
    /// missing steps) is refused.
    pub fn is_allowed(&self) -> bool {
        let s = &self.0;
        let feature = |i: usize, h: &[u8; 9]| matches!(s.get(i), Some(Step::Feature(f)) if f == h);
        let outputs = |from: usize, n: usize| {
            (from..from + n).all(|i| matches!(s.get(i), Some(Step::Output(_))))
        };
        let begin_ok =
            matches!(s.get(1), Some(Step::Output(o)) if o[0] == 0 && o[1..9] == BEGIN_OUTPUT);
        let base = feature(0, &BEGIN) && begin_ok && feature(2, &TABLE_HEADER) && outputs(3, 6);
        match s.len() {
            2 => feature(0, &MUSIC_HEADER) && outputs(1, 1),
            9 => feature(0, &CUSTOM_FRAME_HEADER) && outputs(1, 7) && feature(8, &COMMIT),
            10 => base && feature(9, &COMMIT),
            18 => {
                base && feature(9, &CUSTOM_FRAME_HEADER) && outputs(10, 7) && feature(17, &COMMIT)
            }
            _ => false,
        }
    }
}

/// Parses a capture export (`captures/*.txt`): `frame;time;endpoint;type;feature_hex;output_hex`.
/// Lines starting with `#` are comments.
pub fn parse_capture(text: &str) -> Result<Transaction, String> {
    let hex = |h: &str| -> Result<Vec<u8>, String> {
        (0..h.len())
            .step_by(2)
            .map(|i| {
                u8::from_str_radix(h.get(i..i + 2).unwrap_or("x"), 16)
                    .map_err(|e| format!("{h}: {e}"))
            })
            .collect()
    };
    let mut steps = Vec::new();
    for line in text
        .lines()
        .map(|l| l.trim().trim_start_matches('\u{feff}')) // PowerShell writes a UTF-8 BOM
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let f: Vec<&str> = line.split(';').collect();
        let (feat, out) = (
            f.get(4).copied().unwrap_or(""),
            f.get(5).copied().unwrap_or(""),
        );
        let (data, len) = if !feat.is_empty() {
            (hex(feat)?, 8)
        } else {
            (hex(out)?, REPORT - 1)
        };
        if data.len() != len {
            return Err(format!("{line}: expected {len} bytes, got {}", data.len()));
        }
        steps.push(if len == 8 {
            let mut r = [0u8; 9];
            r[1..].copy_from_slice(&data);
            Step::Feature(r)
        } else {
            let mut r = [0u8; REPORT];
            r[1..].copy_from_slice(&data);
            Step::Output(r)
        });
    }
    Ok(Transaction(steps))
}

/// The vendor's effect table from the template capture.
pub fn template_table() -> [u8; TABLE] {
    let t = parse_capture(TEMPLATE_CAPTURE).expect("template capture parses (tested)");
    let mut table = [0u8; TABLE];
    for (i, step) in t.0[3..9].iter().enumerate() {
        if let Step::Output(o) = step {
            table[i * 64..(i + 1) * 64].copy_from_slice(&o[1..]);
        }
    }
    table
}

/// One effect's settings: `[flag, brightness, speed, R, G, B, 5A, A5]` (CONFIRMED).
/// `flag` 7 = Chromatogram/rainbow (`defcolorinde` 15), 8 = one colour, the RGB (CONFIRMED,
/// captures/20261204-lighting-bar.txt: Rotate rainbow = 7, Rotate red = 8 + FF0000).
/// Effects without animation (AlwaysOn) show the RGB with flag 7 too.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Record {
    pub flag: u8,
    pub brightness: u8,
    pub speed: u8,
    pub rgb: [u8; 3],
}

/// Writes the record of `effect` (1 = AlwaysOn … 16 = Musical; Off has none) into the table.
pub fn set_record(table: &mut [u8; TABLE], effect: u8, r: Record) {
    assert!((1..=16).contains(&effect), "effect {effect} has no record");
    let o = 48 + (effect as usize - 1) * 8;
    table[o..o + 8].copy_from_slice(&[
        r.flag,
        r.brightness,
        r.speed,
        r.rgb[0],
        r.rgb[1],
        r.rgb[2],
        0x5A,
        0xA5,
    ]);
}

/// Reads the record of `effect` (1..=16) from a table, e.g. the vendor's own from [`template_table`].
pub fn record(table: &[u8; TABLE], effect: u8) -> Record {
    assert!((1..=16).contains(&effect), "effect {effect} has no record");
    let o = 48 + (effect as usize - 1) * 8;
    Record {
        flag: table[o],
        brightness: table[o + 1],
        speed: table[o + 2],
        rgb: [table[o + 3], table[o + 4], table[o + 5]],
    }
}

/// Light bar mode byte in the table: 0 Off, 1 Always on, 2 Neon, 3 Breathe, 4 Ambilight,
/// 5 Marquee (CONFIRMED, captures/20261204-lighting-bar.txt).
pub const BAR_MODE: usize = 11;
/// Light bar record of mode `m` (1..=5) starts at `BAR_RECORDS + (m - 1) * 8`, same layout as
/// [`Record`] (CONFIRMED for Always on and Marquee).
pub const BAR_RECORDS: usize = 240;

/// Light bar setting: `mode` 0..=5, its record replaced when given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bar {
    pub mode: u8,
    pub record: Option<Record>,
}

/// Writes the light bar mode and, for modes 1..=5, its record into the table.
pub fn set_bar(table: &mut [u8; TABLE], bar: Bar) {
    assert!(bar.mode <= 5, "light bar mode {} out of range", bar.mode);
    table[BAR_MODE] = bar.mode;
    if let (1..=5, Some(r)) = (bar.mode, bar.record) {
        let o = BAR_RECORDS + (bar.mode as usize - 1) * 8;
        table[o..o + 8].copy_from_slice(&[
            r.flag,
            r.brightness,
            r.speed,
            r.rgb[0],
            r.rgb[1],
            r.rgb[2],
            0x5A,
            0xA5,
        ]);
    }
}

/// Reads the light bar record of `mode` (1..=5).
pub fn bar_record(table: &[u8; TABLE], mode: u8) -> Record {
    assert!(
        (1..=5).contains(&mode),
        "light bar mode {mode} has no record"
    );
    let o = BAR_RECORDS + (mode as usize - 1) * 8;
    Record {
        flag: table[o],
        brightness: table[o + 1],
        speed: table[o + 2],
        rgb: [table[o + 3], table[o + 4], table[o + 5]],
    }
}

/// Keyboard effect `mode` (its record replaced when given, `frame` for Custom) plus the light bar.
pub fn lighting(
    mode: u8,
    record: Option<Record>,
    frame: Option<&[u8; FRAME]>,
    bar: Option<Bar>,
) -> Transaction {
    let mut t = template_table();
    if let (1..=16, Some(r)) = (mode, record) {
        set_record(&mut t, mode, r);
    }
    if let Some(b) = bar {
        set_bar(&mut t, b);
    }
    apply(mode, t, frame)
}

/// Builds the full apply: begin, table with `mode` selected, the per-key frame when `mode` is
/// Custom, commit.
pub fn apply(mode: u8, mut table: [u8; TABLE], frame: Option<&[u8; FRAME]>) -> Transaction {
    table[2] = u8::from(mode == MODE_CUSTOM);
    table[3] = mode;
    let mut begin = [0u8; REPORT];
    begin[1..9].copy_from_slice(&BEGIN_OUTPUT);
    let mut s = vec![
        Step::Feature(BEGIN),
        Step::Output(begin),
        Step::Feature(TABLE_HEADER),
    ];
    for c in table.chunks(64) {
        let mut r = [0u8; REPORT];
        r[1..].copy_from_slice(c);
        s.push(Step::Output(r));
    }
    if let (MODE_CUSTOM, Some(f)) = (mode, frame) {
        s.push(Step::Feature(CUSTOM_FRAME_HEADER));
        s.extend(output_reports(f).into_iter().map(Step::Output));
    }
    s.push(Step::Feature(COMMIT));
    Transaction(s)
}

/// AlwaysOn in one RGB colour.
pub fn static_color(rgb: [u8; 3], brightness: u8, speed: u8) -> Transaction {
    let mut t = template_table();
    set_record(
        &mut t,
        1,
        Record {
            flag: 8,
            brightness,
            speed,
            rgb,
        },
    );
    apply(1, t, None)
}

/// Any built-in effect: `mode` 0 (Off) … 16 (Musical), with its record replaced when given.
/// Custom (17) needs a frame: use [`custom_colors`].
pub fn vendor_effect(mode: u8, record: Option<Record>) -> Transaction {
    assert!(
        mode < MODE_CUSTOM,
        "mode {mode}: use custom_colors for Custom"
    );
    lighting(mode, record, None, None)
}

/// Custom mode with one colour per key (`rgb[i]` = key `k(i+1)`).
pub fn custom_colors(rgb: &[[u8; 3]; KEYS]) -> Transaction {
    lighting(MODE_CUSTOM, None, Some(&custom_frame(rgb)), None)
}

/// Per-key frame + commit, no begin / table: for streaming while the board is in Custom mode.
/// A bare frame is ignored (CONFIRMED 2026-12-04); whether this shape works is being tested.
pub fn frame_commit(rgb: &[[u8; 3]; KEYS]) -> Transaction {
    let mut s = vec![Step::Feature(CUSTOM_FRAME_HEADER)];
    s.extend(
        output_reports(&custom_frame(rgb))
            .into_iter()
            .map(Step::Output),
    );
    s.push(Step::Feature(COMMIT));
    Transaction(s)
}

/// One Musical audio packet: the first 64 bytes of loopback audio, as the vendor sends them.
pub fn music_packet(audio: &[u8; 64]) -> Transaction {
    let mut out = [0u8; REPORT];
    out[1..].copy_from_slice(audio);
    Transaction(vec![Step::Feature(MUSIC_HEADER), Step::Output(out)])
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

    const CUSTOM_CAPTURE: &str = include_str!("../../../captures/20261204-custom-esc-blue.txt");

    #[test]
    fn captures_parse_and_pass_the_allowlist() {
        for c in [TEMPLATE_CAPTURE, CUSTOM_CAPTURE] {
            let t = parse_capture(c).unwrap();
            assert!(t.is_allowed(), "{:?}", t.0.len());
        }
    }

    #[test]
    fn builder_reproduces_the_vendor_captures() {
        // Static: the template itself, rebuilt through apply().
        let vendor = parse_capture(TEMPLATE_CAPTURE).unwrap();
        assert_eq!(apply(1, template_table(), None), vendor);
        // Custom, Esc = (0,128,255): equal except bytes the vendor left stale from the last apply
        // (begin output after byte 8, table byte 19, which its code never writes).
        let mut rgb = [[0u8; 3]; KEYS];
        rgb[0] = [0, 128, 255];
        let ours = custom_colors(&rgb).0;
        let mut theirs = parse_capture(CUSTOM_CAPTURE).unwrap().0;
        theirs[1] = ours[1].clone();
        if let (Step::Output(t), Step::Output(o)) = (&mut theirs[3], &ours[3]) {
            t[1 + 19] = o[1 + 19];
        }
        assert_eq!(ours, theirs);
    }

    #[test]
    fn allowlist_refuses_other_shapes() {
        let ok = static_color([1, 2, 3], 6, 3);
        assert!(ok.is_allowed() && custom_colors(&[[9; 3]; KEYS]).is_allowed());
        let mut no_commit = ok.clone();
        no_commit.0.pop();
        assert!(!no_commit.is_allowed());
        let mut keymap = ok.clone(); // keymap page 0x08 in place of the table header
        keymap.0[2] = Step::Feature([0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x08, 0x00, 0x14]);
        assert!(!keymap.is_allowed());
        let frame_alone = Transaction(vec![Step::Feature(CUSTOM_FRAME_HEADER)]);
        assert!(!frame_alone.is_allowed());
    }

    #[test]
    fn vendor_effect_selects_mode_and_its_record() {
        let r = Record {
            flag: 8,
            brightness: 3,
            speed: 5,
            rgb: [0, 0, 0],
        };
        let t = vendor_effect(2, Some(r)); // Breathe
        assert!(t.is_allowed());
        let Step::Output(first) = &t.0[3] else {
            panic!()
        };
        assert_eq!((first[1 + 2], first[1 + 3]), (0, 2));
        assert_eq!(first[1 + 56..1 + 62], [8, 3, 5, 0, 0, 0]); // record 2 at 48 + 8
        assert_eq!(vendor_effect(0, Some(r)), apply(0, template_table(), None)); // Off: no record
    }

    #[test]
    fn record_reads_back_what_set_record_wrote() {
        let mut t = template_table();
        assert_eq!(
            record(&t, 2),
            Record {
                flag: 7,
                brightness: 6,
                speed: 2,
                rgb: [254, 156, 110]
            }
        ); // Breathe, from the capture
        let r = Record {
            flag: 7,
            brightness: 1,
            speed: 4,
            rgb: [9, 8, 7],
        };
        set_record(&mut t, 16, r);
        assert_eq!(record(&t, 16), r);
    }

    #[test]
    fn static_color_patches_mode_and_record_only() {
        let t = static_color([10, 20, 30], 4, 1);
        let Step::Output(first) = &t.0[3] else {
            panic!()
        };
        assert_eq!(first[1 + 3], 1); // mode AlwaysOn
        assert_eq!(first[1 + 48..1 + 56], [8, 4, 1, 10, 20, 30, 0x5A, 0xA5]);
    }

    #[test]
    fn builder_reproduces_rainbow_and_light_bar_captures() {
        let text = include_str!("../../../captures/20261204-lighting-bar.txt");
        let all = parse_capture(text).unwrap().0;
        let txs: Vec<&[Step]> = all.chunks(10).collect();
        assert_eq!(txs.len(), 5);
        let rec = |flag, rgb| Record {
            flag,
            brightness: 6,
            speed: 2,
            rgb,
        };
        let red = rec(8, [0xFF, 0, 0]);
        let blue = rec(8, [0, 0, 0xFF]);
        let built = [
            lighting(14, None, None, None),
            lighting(14, Some(red), None, None),
            lighting(
                14,
                Some(red),
                None,
                Some(Bar {
                    mode: 1,
                    record: Some(red),
                }),
            ),
            lighting(
                14,
                Some(red),
                None,
                Some(Bar {
                    mode: 1,
                    record: Some(blue),
                }),
            ),
            {
                // The vendor keeps the Always on record from apply 4.
                let mut t = template_table();
                set_record(&mut t, 14, red);
                set_bar(
                    &mut t,
                    Bar {
                        mode: 1,
                        record: Some(blue),
                    },
                );
                set_bar(
                    &mut t,
                    Bar {
                        mode: 5,
                        record: Some(rec(8, [0xFF, 0, 0xFF])),
                    },
                );
                apply(14, t, None)
            },
        ];
        for (n, (b, c)) in built.iter().zip(&txs).enumerate() {
            assert_eq!(b.0.len(), c.len(), "apply {}", n + 1);
            for (i, (x, y)) in b.0.iter().zip(c.iter()).enumerate() {
                let (mut x, mut y) = (x.clone(), y.clone());
                // Stale vendor buffer bytes: table byte 19 and the begin output's tail.
                for s in [&mut x, &mut y] {
                    match s {
                        Step::Output(o) if i == 1 => o[9..].fill(0),
                        Step::Output(o) if i == 3 => o[1 + 19] = 0,
                        _ => {}
                    }
                }
                assert_eq!(x, y, "apply {} step {i}", n + 1);
            }
        }
    }

    #[test]
    fn frame_commit_is_allowed_and_nothing_else_short() {
        let f = frame_commit(&[[0, 255, 0]; KEYS]);
        assert!(f.is_allowed());
        let mut cut = f.clone();
        cut.0.pop();
        assert!(!cut.is_allowed(), "bare frame");
        let mut wrong = f;
        wrong.0[0] = Step::Feature(COMMIT);
        assert!(!wrong.is_allowed());
    }

    #[test]
    fn music_packet_is_allowed() {
        let m = music_packet(&[7; 64]);
        assert!(m.is_allowed());
        let Step::Output(o) = &m.0[1] else { panic!() };
        assert_eq!((o[0], o[1], o[64]), (0, 7, 7));
        let mut w = m;
        w.0[0] = Step::Feature(COMMIT);
        assert!(!w.is_allowed());
    }

    #[test]
    fn bar_mode_and_record_land_where_the_vendor_puts_them() {
        let red = Record {
            flag: 8,
            brightness: 6,
            speed: 2,
            rgb: [0xFF, 0, 0],
        };
        let mut t = template_table();
        set_bar(
            &mut t,
            Bar {
                mode: 1,
                record: Some(red),
            },
        );
        assert_eq!(t[BAR_MODE], 1);
        assert_eq!(&t[240..248], &[8, 6, 2, 0xFF, 0, 0, 0x5A, 0xA5]);
        assert_eq!(bar_record(&t, 1), red);
        let before = template_table();
        let changed: Vec<usize> = (0..TABLE).filter(|&i| t[i] != before[i]).collect();
        assert!(
            changed
                .iter()
                .all(|&i| i == BAR_MODE || (240..248).contains(&i)),
            "{changed:?}"
        );
        assert!(
            lighting(
                4,
                None,
                None,
                Some(Bar {
                    mode: 5,
                    record: None
                })
            )
            .is_allowed()
        );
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
