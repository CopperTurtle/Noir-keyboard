//! Musical mode: listens to the PC's audio output (WASAPI loopback, not the microphone) and, while
//! `streaming` is on, sends the vendor's Musical audio packet every 64 ms
//! (`noir_protocol::music_packet`). Runs on its own thread, so silence or a missing audio device
//! never blocks the UI (the vendor app hangs there: docs/findings-log.md).
//!
//! The firmware draws a VU meter: rows light from the bottom by the peak of the 16 frames, about
//! 6 dB per row, and it strobes at full scale (music-probe, docs/findings-log.md). SMOOTH (default)
//! sends one smoothed, auto-gained level mapped to that dB scale and kept under full scale. RAW
//! sends the first 16 audio frames like the vendor app.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

pub struct Music {
    stop: Arc<AtomicBool>,
    /// Send packets to the keyboard (set after a Musical apply succeeded).
    pub streaming: Arc<AtomicBool>,
    /// Meter level 0..1 (fraction of the 6 rows), f32 bits, for the preview.
    level: Arc<AtomicU32>,
    /// true = send the smoothed level, false = raw audio like the vendor.
    pub smooth: Arc<AtomicBool>,
    /// SPEED slider 0..5: how fast the bars rise and fall.
    pub speed: Arc<AtomicU8>,
    /// Last audio or USB error, empty when fine.
    pub error: Arc<Mutex<String>>,
}

impl Music {
    pub fn level(&self) -> f32 {
        f32::from_bits(self.level.load(Ordering::Relaxed))
    }
}

/// Samples per level measurement (about 21 ms at 48 kHz).
const WINDOW: usize = 1024;

impl Drop for Music {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// Names of the PC's audio outputs, for the AUDIO SOURCE picker.
pub fn outputs() -> Vec<String> {
    cpal::default_host()
        .output_devices()
        .map(|d| d.map(|d| d.to_string()).collect())
        .unwrap_or_default()
}

fn source_file() -> Option<std::path::PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|d| {
        std::path::PathBuf::from(d)
            .join("noir")
            .join("audio-source.txt")
    })
}

/// The output picked last time; `None` = the Windows default output.
pub fn saved_source() -> Option<String> {
    let s = std::fs::read_to_string(source_file()?).ok()?;
    Some(s.trim().to_owned()).filter(|s| !s.is_empty())
}

pub fn save_source(name: Option<&str>) {
    if let Some(f) = source_file() {
        let _ = f.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(f, name.unwrap_or(""));
    }
}

/// Starts listening. `usb` serialises device writes with lighting applies. `source` names the
/// output to capture; `None` (or a name no longer present) = the Windows default output.
/// Mixers like SteelSeries Sonar or Voicemeeter make the default a virtual channel that misses
/// other channels; their physical output carries the full mix.
pub fn start(usb: Arc<Mutex<()>>, source: Option<String>) -> Music {
    let m = Music {
        stop: Arc::default(),
        streaming: Arc::default(),
        level: Arc::default(),
        smooth: Arc::new(AtomicBool::new(true)),
        speed: Arc::new(AtomicU8::new(2)),
        error: Arc::default(),
    };
    let speed = m.speed.clone();
    let (stop, streaming, error, level, smooth) = (
        m.stop.clone(),
        m.streaming.clone(),
        m.error.clone(),
        m.level.clone(),
        m.smooth.clone(),
    );
    std::thread::spawn(move || {
        let set_err = |e: String| {
            if let Ok(mut s) = error.lock() {
                *s = e;
            }
        };
        // Latest first 64 bytes of a loopback packet and when it arrived.
        let latest: Arc<Mutex<([u8; 64], Instant)>> =
            Arc::new(Mutex::new(([0; 64], Instant::now())));
        // Recent mono samples for the level.
        let ring: Arc<Mutex<VecDeque<f32>>> = Arc::default();
        let stream = (|| -> Result<cpal::Stream, String> {
            let host = cpal::default_host();
            let dev = source
                .and_then(|n| host.output_devices().ok()?.find(|d| d.to_string() == n))
                .or_else(|| host.default_output_device())
                .ok_or("no audio output device")?;
            let cfg = dev.default_output_config().map_err(|e| e.to_string())?;
            let ch = cfg.channels() as usize;
            let config = cfg.config();
            // The vendor opens loopback as 16-bit PCM stereo 48 kHz (`0x473224`), so the keyboard
            // reads 16 stereo i16 frames. Convert whatever Windows gives to that.
            macro_rules! stream {
                ($t:ty, $to_f32:expr) => {{
                    let (l, rg) = (latest.clone(), ring.clone());
                    dev.build_input_stream::<$t, _, _>(
                        config,
                        move |data: &[$t], _: &_| {
                            if let Ok(mut r) = rg.lock() {
                                for f in data.chunks(ch.max(1)) {
                                    let m = f.iter().map($to_f32).sum::<f32>() / f.len() as f32;
                                    r.push_back(m);
                                }
                                let extra = r.len().saturating_sub(WINDOW);
                                r.drain(..extra);
                            }
                            if let Some(pcm) = pcm16(data.iter().map($to_f32), ch) {
                                if let Ok(mut g) = l.lock() {
                                    *g = (pcm, Instant::now());
                                }
                            }
                        },
                        |_| {},
                        None,
                    )
                }};
            }
            let s = match cfg.sample_format() {
                cpal::SampleFormat::F32 => stream!(f32, |x: &f32| *x),
                cpal::SampleFormat::I16 => stream!(i16, |x: &i16| *x as f32 / 32768.0),
                cpal::SampleFormat::I32 => stream!(i32, |x: &i32| *x as f32 / 2_147_483_648.0),
                f => return Err(format!("unsupported sample format {f}")),
            }
            .map_err(|e| e.to_string())?;
            s.play().map_err(|e| e.to_string())?;
            Ok(s)
        })();
        let _stream = match stream {
            Ok(s) => s,
            Err(e) => {
                set_err(format!("AUDIO: {e}"));
                return;
            }
        };
        let api = hidapi::HidApi::new().ok();
        let mut dev: Option<hidapi::HidDevice> = None;
        let mut shown = 0f32;
        let mut gain = 1e-3f32;
        while !stop.load(Ordering::Relaxed) {
            // Twice the vendor's rate (128 ms) for less lag; the packet is tiny and not saved.
            std::thread::sleep(Duration::from_millis(64));
            let (mut audio, at) = latest
                .lock()
                .map(|g| *g)
                .unwrap_or(([0; 64], Instant::now()));
            if at.elapsed() > Duration::from_millis(300) {
                // Loopback delivers nothing while the PC is silent: send silence.
                audio = [0; 64];
                if let Ok(mut r) = ring.lock() {
                    r.clear();
                }
            }
            let rms = ring
                .lock()
                .map(|r| (r.iter().map(|x| x * x).sum::<f32>() / r.len().max(1) as f32).sqrt())
                .unwrap_or(0.0);
            // Auto gain: the loudest recent moment fills the meter, quiet songs still move it.
            gain = (gain * 0.997).max(rms).max(1e-3);
            let v = if rms < 1e-4 {
                0.0
            } else {
                (rms / gain).clamp(0.0, 1.0)
            };
            // Smooth rise and slower fall, so the meter bounces on beats instead of blinking.
            // SPEED 0: rise 0.25, fall 0.95 per tick; SPEED 5: rise 0.85, fall 0.80.
            let sp = speed.load(Ordering::Relaxed).min(5) as f32;
            let (rise, fall) = (0.25 + sp * 0.12, 0.95 - sp * 0.03);
            shown = if v > shown {
                shown + (v - shown) * rise
            } else {
                (shown * fall).max(v)
            };
            level.store(shown.to_bits(), Ordering::Relaxed);
            if smooth.load(Ordering::Relaxed) {
                audio = encode_level(shown);
            }
            if !streaming.load(Ordering::Relaxed) {
                dev = None; // release, so applies open it freely
                continue;
            }
            let Some(api) = &api else {
                set_err("USB: HID init failed".into());
                continue;
            };
            let _g = usb.lock();
            if dev.is_none() {
                dev = noir_device::open_config(api).ok();
            }
            let r = match &dev {
                Some(d) => noir_device::send_unpaced(d, &noir_protocol::music_packet(&audio)),
                None => Err(noir_device::SendError::NoDevice),
            };
            match r {
                Ok(()) => set_err(String::new()),
                Err(e) => {
                    dev = None; // unplugged: reopen next time
                    set_err(format!("USB: {e}"));
                }
            }
        }
    });
    m
}

/// Meter level 0..1 (fraction of the 6 rows) as 16 equal stereo i16 frames. The firmware reads
/// about 6 dB per row, so the amplitude is 0.5^(6 * (1 - level)); capped at 0.9 because full scale
/// makes the firmware strobe. Below 2 % sends silence.
fn encode_level(level: f32) -> [u8; 64] {
    let a = if level < 0.02 {
        0.0
    } else {
        0.9 * 0.5f32.powf(6.0 * (1.0 - level.min(1.0)))
    };
    let s = ((a * 32767.0) as i16).to_le_bytes();
    let mut out = [0u8; 64];
    for f in out.chunks_exact_mut(2) {
        f.copy_from_slice(&s);
    }
    out
}

/// First 16 frames as interleaved stereo i16 little-endian (64 bytes).
/// `None` when fewer than 16 frames arrived.
fn pcm16(samples: impl Iterator<Item = f32>, channels: usize) -> Option<[u8; 64]> {
    let ch = channels.max(1);
    let mut out = [0u8; 64];
    let mut frames = 0;
    let mut it = samples;
    while frames < 16 {
        let frame: Vec<f32> = it.by_ref().take(ch).collect();
        if frame.len() < ch {
            return None;
        }
        for c in 0..2 {
            let x = frame[c.min(ch - 1)].clamp(-1.0, 1.0); // mono: same sample twice
            let v = (x * 32767.0) as i16;
            out[frames * 4 + c * 2..frames * 4 + c * 2 + 2].copy_from_slice(&v.to_le_bytes());
        }
        frames += 1;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn pcm16_takes_16_stereo_frames() {
        let s = [0.5f32, -0.5, 1.0, 0.0].repeat(10); // 20 stereo frames
        let b = super::pcm16(s.into_iter(), 2).unwrap();
        assert_eq!(&b[..4], &[0xFF, 0x3F, 0x01, 0xC0]); // 16383, -16383
        assert_eq!(&b[4..8], &[0xFF, 0x7F, 0, 0]);
        assert!(super::pcm16([0.1f32; 10].into_iter(), 2).is_none());
    }

    #[test]
    fn level_maps_to_the_db_rows() {
        assert_eq!(super::encode_level(0.0), [0; 64]);
        let full = super::encode_level(1.0);
        assert_eq!(
            i16::from_le_bytes([full[0], full[1]]),
            (0.9 * 32767.0) as i16
        );
        assert_eq!(&full[..2], &full[62..]);
        let half = super::encode_level(0.5);
        let h = i16::from_le_bytes([half[0], half[1]]) as f32 / 32767.0;
        assert!((h - 0.9 / 8.0).abs() < 1e-3, "{h}"); // 3 rows down = 18 dB
    }
}
