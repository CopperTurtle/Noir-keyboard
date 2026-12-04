//! Musical mode: listens to the PC's audio output (WASAPI loopback, not the microphone) and, while
//! `streaming` is on, sends the vendor's Musical audio packet every 64 ms
//! (`noir_protocol::music_packet`). Runs on its own thread, so silence or a missing audio device
//! never blocks the UI (the vendor app hangs there: docs/findings-log.md).

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

pub struct Music {
    stop: Arc<AtomicBool>,
    /// Send packets to the keyboard (set after a Musical apply succeeded).
    pub streaming: Arc<AtomicBool>,
    /// Audio level 0..1 as f32 bits, for the preview.
    level: Arc<AtomicU32>,
    /// Last audio or USB error, empty when fine.
    pub error: Arc<Mutex<String>>,
}

impl Music {
    pub fn level(&self) -> f32 {
        f32::from_bits(self.level.load(Ordering::Relaxed))
    }
}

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
        level: Arc::default(),
        error: Arc::default(),
    };
    let (stop, streaming, level, error) = (
        m.stop.clone(),
        m.streaming.clone(),
        m.level.clone(),
        m.error.clone(),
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
        let stream = (|| -> Result<cpal::Stream, String> {
            let dev = cpal::default_host()
                .default_output_device()
                .ok_or("no audio output device")?;
            let cfg = dev.default_output_config().map_err(|e| e.to_string())?;
            let ch = cfg.channels() as usize;
            let config = cfg.config();
            // The vendor opens loopback as 16-bit PCM stereo 48 kHz (`0x473224`), so the keyboard
            // reads 16 stereo i16 frames. Convert whatever Windows gives to that.
            macro_rules! stream {
                ($t:ty, $to_f32:expr) => {{
                    let (l, lv) = (latest.clone(), level.clone());
                    dev.build_input_stream::<$t, _, _>(
                        config,
                        move |data: &[$t], _: &_| {
                            if let Some((pcm, peak)) = pcm16(data.iter().map($to_f32), ch) {
                                if let Ok(mut g) = l.lock() {
                                    *g = (pcm, Instant::now());
                                }
                                lv.store(peak.to_bits(), Ordering::Relaxed);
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
        while !stop.load(Ordering::Relaxed) {
            // Twice the vendor's rate (128 ms) for less lag; the packet is tiny and not saved.
            std::thread::sleep(Duration::from_millis(64));
            let (mut audio, at) = latest
                .lock()
                .map(|g| *g)
                .unwrap_or(([0; 64], Instant::now()));
            if at.elapsed() > Duration::from_millis(300) {
                // Loopback delivers nothing while the PC is silent: send silence, show 0.
                audio = [0; 64];
                level.store(0f32.to_bits(), Ordering::Relaxed);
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

/// First 16 frames as interleaved stereo i16 little-endian (64 bytes) and the peak level 0..1.
/// `None` when fewer than 16 frames arrived.
fn pcm16(samples: impl Iterator<Item = f32>, channels: usize) -> Option<([u8; 64], f32)> {
    let ch = channels.max(1);
    let mut out = [0u8; 64];
    let mut peak = 0f32;
    let mut frames = 0;
    let mut it = samples;
    while frames < 16 {
        let frame: Vec<f32> = it.by_ref().take(ch).collect();
        if frame.len() < ch {
            return None;
        }
        for c in 0..2 {
            let x = frame[c.min(ch - 1)].clamp(-1.0, 1.0); // mono: same sample twice
            peak = peak.max(x.abs());
            let v = (x * 32767.0) as i16;
            out[frames * 4 + c * 2..frames * 4 + c * 2 + 2].copy_from_slice(&v.to_le_bytes());
        }
        frames += 1;
    }
    Some((out, peak))
}

#[cfg(test)]
mod tests {
    #[test]
    fn pcm16_takes_16_stereo_frames() {
        let s = [0.5f32, -0.5, 1.0, 0.0].repeat(10); // 20 stereo frames
        let (b, peak) = super::pcm16(s.into_iter(), 2).unwrap();
        assert_eq!(&b[..4], &[0xFF, 0x3F, 0x01, 0xC0]); // 16383, -16383
        assert_eq!(&b[4..8], &[0xFF, 0x7F, 0, 0]);
        assert_eq!(peak, 1.0);
        assert!(super::pcm16([0.1f32; 10].into_iter(), 2).is_none());
    }
}
