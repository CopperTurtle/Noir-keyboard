//! Musical mode: listens to the PC's audio output (WASAPI loopback, not the microphone) and, while
//! `streaming` is on, sends the vendor's Musical audio packet every 64 ms
//! (`noir_protocol::music_packet`). Runs on its own thread, so silence or a missing audio device
//! never blocks the UI (the vendor app hangs there: docs/findings-log.md).
//!
//! SPECTRUM (default) sends 16 band levels, bass to treble, as the 16 audio frames, with auto gain
//! and a falling-peak decay, so the firmware's bars read as a spectrum. RAW sends the first 16
//! audio frames like the vendor app.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

pub struct Music {
    stop: Arc<AtomicBool>,
    /// Send packets to the keyboard (set after a Musical apply succeeded).
    pub streaming: Arc<AtomicBool>,
    /// Band levels 0..1, bass to treble, for the preview.
    bands: Arc<Mutex<[f32; BANDS]>>,
    /// true = send the spectrum, false = raw audio like the vendor.
    pub spectrum: Arc<AtomicBool>,
    /// SPEED slider 0..5: how fast the bars rise and fall.
    pub speed: Arc<AtomicU8>,
    /// Last audio or USB error, empty when fine.
    pub error: Arc<Mutex<String>>,
}

impl Music {
    pub fn bands(&self) -> [f32; BANDS] {
        self.bands.lock().map(|b| *b).unwrap_or_default()
    }
}

pub const BANDS: usize = 16;
/// Samples per spectrum (about 21 ms at 48 kHz).
const WINDOW: usize = 1024;

impl Drop for Music {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// Starts listening. `usb` serialises device writes with lighting applies.
pub fn start(usb: Arc<Mutex<()>>) -> Music {
    let m = Music {
        stop: Arc::default(),
        streaming: Arc::default(),
        bands: Arc::default(),
        spectrum: Arc::new(AtomicBool::new(true)),
        speed: Arc::new(AtomicU8::new(2)),
        error: Arc::default(),
    };
    let speed = m.speed.clone();
    let (stop, streaming, error, bands_out, spectrum) = (
        m.stop.clone(),
        m.streaming.clone(),
        m.error.clone(),
        m.bands.clone(),
        m.spectrum.clone(),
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
        // Recent mono samples for the spectrum.
        let ring: Arc<Mutex<VecDeque<f32>>> = Arc::default();
        let mut rate = 48_000f32;
        let stream = (|| -> Result<cpal::Stream, String> {
            let dev = cpal::default_host()
                .default_output_device()
                .ok_or("no audio output device")?;
            let cfg = dev.default_output_config().map_err(|e| e.to_string())?;
            let ch = cfg.channels() as usize;
            rate = cfg.sample_rate() as f32;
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
        let mut shown = [0f32; BANDS];
        let mut gain = 1e-3f32;
        while !stop.load(Ordering::Relaxed) {
            // Twice the vendor's rate (128 ms) for less lag; the packet is tiny and not saved.
            std::thread::sleep(Duration::from_millis(64));
            let (mut audio, at) = latest
                .lock()
                .map(|g| *g)
                .unwrap_or(([0; 64], Instant::now()));
            let silent = at.elapsed() > Duration::from_millis(300);
            if silent {
                // Loopback delivers nothing while the PC is silent: send silence.
                audio = [0; 64];
                if let Ok(mut r) = ring.lock() {
                    r.clear();
                }
            }
            let samples: Vec<f32> = ring
                .lock()
                .map(|r| r.iter().copied().collect())
                .unwrap_or_default();
            let raw = spectrum_bands(&samples, rate);
            gain = (gain * 0.995).max(raw.iter().copied().fold(1e-3, f32::max));
            // Smooth rise and slower fall, so bars bounce on beats instead of blinking.
            // SPEED 0: rise 0.25, fall 0.95 per tick; SPEED 5: rise 0.85, fall 0.80.
            let sp = speed.load(Ordering::Relaxed).min(5) as f32;
            let (rise, fall) = (0.25 + sp * 0.12, 0.95 - sp * 0.03);
            for (s, r) in shown.iter_mut().zip(raw) {
                let v = (r / gain).powf(0.7);
                *s = if v > *s {
                    *s + (v - *s) * rise
                } else {
                    (*s * fall).max(v)
                };
            }
            if let Ok(mut b) = bands_out.lock() {
                *b = shown;
            }
            if spectrum.load(Ordering::Relaxed) {
                audio = encode_bands(&shown);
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

/// Magnitude of 16 log-spaced bands, 60 Hz to 12 kHz (Goertzel on a Hann window).
fn spectrum_bands(x: &[f32], rate: f32) -> [f32; BANDS] {
    let mut out = [0f32; BANDS];
    if x.len() < 64 {
        return out;
    }
    let n = x.len() as f32;
    for (k, o) in out.iter_mut().enumerate() {
        let f = 60.0 * (12_000f32 / 60.0).powf(k as f32 / (BANDS - 1) as f32);
        let c = 2.0 * (std::f32::consts::TAU * f / rate).cos();
        let (mut s1, mut s2) = (0f32, 0f32);
        for (i, v) in x.iter().enumerate() {
            let w = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n).cos();
            let s0 = v * w + c * s1 - s2;
            s2 = s1;
            s1 = s0;
        }
        *o = (s1 * s1 + s2 * s2 - c * s1 * s2).max(0.0).sqrt() / n;
    }
    out
}

/// Band levels 0..1 as 16 stereo i16 frames (both channels the same), the Musical packet layout.
fn encode_bands(b: &[f32; BANDS]) -> [u8; 64] {
    let mut out = [0u8; 64];
    for (i, v) in b.iter().enumerate() {
        let s = (v.clamp(0.0, 1.0) * 32767.0) as i16;
        out[i * 4..i * 4 + 2].copy_from_slice(&s.to_le_bytes());
        out[i * 4 + 2..i * 4 + 4].copy_from_slice(&s.to_le_bytes());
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
    fn spectrum_finds_a_bass_tone() {
        let rate = 48_000.0;
        let tone: Vec<f32> = (0..1024)
            .map(|i| (std::f32::consts::TAU * 60.0 * i as f32 / rate).sin())
            .collect();
        let b = super::spectrum_bands(&tone, rate);
        let top = (0..super::BANDS)
            .max_by(|&i, &j| b[i].total_cmp(&b[j]))
            .unwrap();
        assert_eq!(top, 0, "{b:?}");
        let e = super::encode_bands(&[1.0; super::BANDS]);
        assert_eq!(&e[..4], &[0xFF, 0x7F, 0xFF, 0x7F]);
    }
}
