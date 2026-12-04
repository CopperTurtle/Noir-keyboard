//! Musical mode: listens to the PC's audio output (WASAPI loopback, not the microphone) and, while
//! `streaming` is on, sends the vendor's Musical audio packet every 128 ms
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
            let (l, lv) = (latest.clone(), level.clone());
            let f32_samples = cfg.sample_format() == cpal::SampleFormat::F32;
            let s = dev
                .build_input_stream_raw(
                    cfg.config(),
                    cfg.sample_format(),
                    move |data: &cpal::Data, _: &_| {
                        let b = data.bytes();
                        if b.len() < 64 {
                            return;
                        }
                        if let Ok(mut g) = l.lock() {
                            g.0.copy_from_slice(&b[..64]);
                            g.1 = Instant::now();
                        }
                        if f32_samples {
                            let peak = b
                                .chunks_exact(4)
                                .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]).abs())
                                .fold(0.0f32, f32::max);
                            lv.store(peak.min(1.0).to_bits(), Ordering::Relaxed);
                        }
                    },
                    |_| {},
                    None,
                )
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
        while !stop.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(128));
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
                continue;
            }
            let Some(api) = &api else {
                set_err("USB: HID init failed".into());
                continue;
            };
            let _g = usb.lock();
            match noir_device::send_unlogged(api, &noir_protocol::music_packet(&audio)) {
                Ok(()) => set_err(String::new()),
                Err(e) => set_err(format!("USB: {e}")),
            }
        }
    });
    m
}
