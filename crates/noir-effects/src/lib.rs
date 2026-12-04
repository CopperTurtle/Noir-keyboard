//! Effect engine: `render(effect, params, t, leds) -> colour per key`. Pure, no I/O.
//!
//! Vendor effects run in the keyboard firmware; their `render` here is an approximate preview
//! (how the firmware draws them is not captured yet). Noir effects have no firmware mode: the app
//! will stream them as per-key frames once that packet is CONFIRMED (docs/prd.md, P5).

use std::f32::consts::TAU;

pub type Rgb = [u8; 3];

/// LED position, normalised to the board: x and y in 0..=1, (0, 0) = top-left.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Led {
    pub x: f32,
    pub y: f32,
}

/// Where an effect runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// Built into the firmware; `index` is the vendor `effect` value (`Profiles/light.json`).
    Vendor { index: u8 },
    /// Computed on the PC and streamed as per-key frames.
    Noir,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    Off,
    Static,
    Breathe,
    Neon,
    Stars,
    Fade,
    Runs,
    Marquee,
    Laser,
    Ripple,
    CycleLamp,
    BirdFly,
    Flowers,
    Ambilight,
    Rotate,
    Spring,
    Musical,
    Custom,
    Aurora,
    Plasma,
    Fire,
    Rain,
    Ocean,
    Heartbeat,
    Comet,
}

impl Effect {
    /// Vendor order (`lang/Lang_en.ini` `IDS_Light_word14..31`), then Noir effects.
    pub const ALL: [Effect; 25] = [
        Self::Off,
        Self::Static,
        Self::Breathe,
        Self::Neon,
        Self::Stars,
        Self::Fade,
        Self::Runs,
        Self::Marquee,
        Self::Laser,
        Self::Ripple,
        Self::CycleLamp,
        Self::BirdFly,
        Self::Flowers,
        Self::Ambilight,
        Self::Rotate,
        Self::Spring,
        Self::Musical,
        Self::Custom,
        Self::Aurora,
        Self::Plasma,
        Self::Fire,
        Self::Rain,
        Self::Ocean,
        Self::Heartbeat,
        Self::Comet,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Static => "Always on",
            Self::Breathe => "Breathe",
            Self::Neon => "Neon",
            Self::Stars => "Stars",
            Self::Fade => "Fade",
            Self::Runs => "Runs",
            Self::Marquee => "Marquee",
            Self::Laser => "Laser",
            Self::Ripple => "Ripple",
            Self::CycleLamp => "Cycle lamp",
            Self::BirdFly => "Bird fly",
            Self::Flowers => "Flowers",
            Self::Ambilight => "Ambilight",
            Self::Rotate => "Rotate",
            Self::Spring => "Spring",
            Self::Musical => "Musical",
            Self::Custom => "Custom",
            Self::Aurora => "Aurora",
            Self::Plasma => "Plasma",
            Self::Fire => "Fire",
            Self::Rain => "Matrix rain",
            Self::Ocean => "Ocean",
            Self::Heartbeat => "Heartbeat",
            Self::Comet => "Comet",
        }
    }

    pub fn source(self) -> Source {
        match Self::ALL.iter().position(|e| *e == self) {
            Some(i) if i < 18 => Source::Vendor { index: i as u8 }, // Off = 0 … Musical = 16, Custom = 17 (0x11)
            _ => Source::Noir,
        }
    }

    /// False for effects whose look does not depend on the chosen colour.
    pub fn uses_color(self) -> bool {
        !matches!(
            self,
            Self::Off | Self::Custom | Self::Aurora | Self::Plasma | Self::Fire | Self::Ocean
        )
    }
}

/// Light bar (top right) modes: vendor `loglight.json`, `IDS_Light_word33..38`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarEffect {
    Off,
    Static,
    Neon,
    Breathe,
    Ambilight,
    Marquee,
}

impl BarEffect {
    pub const ALL: [BarEffect; 6] = [
        Self::Off,
        Self::Static,
        Self::Neon,
        Self::Breathe,
        Self::Ambilight,
        Self::Marquee,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Static => "Always on",
            Self::Neon => "Neon",
            Self::Breathe => "Breathe",
            Self::Ambilight => "Ambilight",
            Self::Marquee => "Marquee",
        }
    }

    /// Same look as the keyboard effect of the same name.
    fn as_effect(self) -> Effect {
        match self {
            Self::Off => Effect::Off,
            Self::Static => Effect::Static,
            Self::Neon => Effect::Neon,
            Self::Breathe => Effect::Breathe,
            Self::Ambilight => Effect::Ambilight,
            Self::Marquee => Effect::Marquee,
        }
    }
}

/// Vendor ranges as seen in `Profiles/light.json` (brightness 0..=6, speed 0..=5). HYPOTHESIS:
/// the firmware maximums are not confirmed.
pub const MAX_BRIGHTNESS: u8 = 6;
pub const MAX_SPEED: u8 = 5;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Params {
    pub brightness: u8,
    pub speed: u8,
    /// Vendor "Direction": false = left to right, true = right to left.
    pub reverse: bool,
    /// `None` = rainbow (vendor "Chromatogram").
    pub color: Option<Rgb>,
    /// Live meter level 0..1 for the Musical preview; `None` draws a fake one.
    pub audio: Option<f32>,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            brightness: MAX_BRIGHTNESS,
            speed: 2,
            reverse: false,
            color: None,
            audio: None,
        }
    }
}

/// Colour of every LED at time `t` seconds. `custom` is used by [`Effect::Custom`] (one entry per LED).
pub fn render(effect: Effect, p: &Params, t: f32, leds: &[Led], custom: &[Rgb]) -> Vec<Rgb> {
    let s = 0.25 + p.speed.min(MAX_SPEED) as f32 * 0.35; // animation rate
    let tt = t * s;
    let gain = p.brightness.min(MAX_BRIGHTNESS) as f32 / MAX_BRIGHTNESS as f32;
    leds.iter()
        .enumerate()
        .map(|(i, l)| {
            let x = if p.reverse { 1.0 - l.x } else { l.x };
            let c = pixel(effect, p, tt, i, x, l.y, custom.get(i).copied());
            scale(c, gain)
        })
        .collect()
}

/// Light bar preview: `n` LEDs in a row.
pub fn render_bar(effect: BarEffect, p: &Params, t: f32, n: usize) -> Vec<Rgb> {
    let leds: Vec<Led> = (0..n)
        .map(|i| Led {
            x: (i as f32 + 0.5) / n as f32,
            y: 0.5,
        })
        .collect();
    render(effect.as_effect(), p, t, &leds, &[])
}

fn pixel(e: Effect, p: &Params, t: f32, i: usize, x: f32, y: f32, custom: Option<Rgb>) -> [f32; 3] {
    // Base colour: the chosen colour, or a rainbow hue that depends on position.
    let base = |hue: f32| p.color.map_or_else(|| hsv(hue, 1.0, 1.0), rgbf);
    match e {
        Effect::Off => [0.0; 3],
        Effect::Static => base(0.6 * (1.0 - x)),
        Effect::Breathe => mul(base(0.6 * (1.0 - x)), 0.5 - 0.5 * (t * 1.6).cos()),
        Effect::Neon => base(t * 0.1), // whole board, hue drifts over time
        Effect::Stars => {
            // Each key twinkles in its own random slot.
            let slot = (t * 1.5 + hash(i, 7) * 10.0).floor();
            let r = hash(i, slot as u32);
            let ph = (t * 1.5 + hash(i, 7) * 10.0).fract();
            let v = if r > 0.75 {
                (ph * std::f32::consts::PI).sin()
            } else {
                0.0
            };
            mul(base(hash(i, slot as u32 + 1)), v)
        }
        Effect::Fade => {
            let ph = (t * 0.6 + hash(i, 3)).fract();
            mul(base(hash(i, 4)), (ph * TAU).sin().max(0.0))
        }
        Effect::Runs => {
            // One runner per row, rows offset.
            let row = (y * 6.0).floor();
            let head = (t * 0.5 + row * 0.17).fract();
            let d = (x - head).rem_euclid(1.0);
            mul(base(row / 6.0), (1.0 - d * 6.0).max(0.0))
        }
        Effect::Marquee => {
            let band = ((x * 4.0 - t).rem_euclid(1.0) < 0.5) as u8 as f32;
            mul(base(0.6 * (1.0 - x) + t * 0.05), 0.15 + 0.85 * band)
        }
        Effect::Laser => {
            let pos = 0.5 + 0.55 * (t * 1.2).sin();
            mul(base(t * 0.07), (1.0 - (x - pos).abs() * 12.0).max(0.0))
        }
        Effect::Ripple => {
            let d = dist(x, y, 0.5, 0.5);
            let ring = (d * 3.0 - t * 0.8).rem_euclid(1.0);
            mul(base(d), (1.0 - ring * 4.0).max(0.0))
        }
        Effect::CycleLamp => base(t * 0.15),
        Effect::BirdFly => {
            // Two "birds" crossing diagonally with fading trails.
            let a = trail(x, y, (t * 0.4).fract(), 0.3 + 0.2 * (t * 1.7).sin());
            let b = trail(
                1.0 - x,
                y,
                (t * 0.4 + 0.5).fract(),
                0.7 + 0.2 * (t * 1.3).cos(),
            );
            mul(base(x * 0.5 + t * 0.05), a.max(b))
        }
        Effect::Flowers => {
            // Blooms that open and close at random keys.
            let ph = (t * 0.5 + hash(i, 11)).fract();
            let bloom = (ph * TAU).sin().max(0.0).powi(2);
            mul(base(hash(i, 12)), 0.15 + 0.85 * bloom)
        }
        Effect::Ambilight => base(0.6 * (1.0 - x) + t * 0.08),
        Effect::Rotate => {
            let ang = (y - 0.5).atan2((x - 0.5) * 2.8) / TAU;
            base(ang + t * 0.15)
        }
        Effect::Spring => {
            let wave = 0.5 + 0.5 * (x * TAU * 1.5 - t * 2.0).sin();
            let on = (1.0 - y > wave * 0.9) as u8 as f32;
            mul(base(1.0 - y), on)
        }
        Effect::Musical => {
            // The firmware's VU meter: whole rows light from the bottom by the level
            // (music-probe 2026-12-04). Without live audio, a fake beat.
            let level = p
                .audio
                .unwrap_or_else(|| 0.55 + 0.3 * (t * 2.3).sin() * (t * 0.7).cos());
            let row = ((1.0 - y) * 6.0).floor(); // 0 = bottom row
            // Rainbow: every lit key takes a new random colour about 8 times a second, as the
            // keyboard does (user, 2026-12-04). Single colour: that colour.
            let slot = (t * 8.0) as u32;
            mul(base(hash(i, slot)), (row < level * 6.0) as u8 as f32)
        }
        Effect::Custom => custom.map_or([0.0; 3], rgbf),
        Effect::Aurora => {
            let a = (x * 3.0 + t * 0.7).sin()
                + (y * 4.0 - t * 0.5).sin()
                + (x * 5.0 - y * 2.0 + t).sin();
            let hue = 0.33 + 0.15 * (a / 3.0); // green to violet
            hsv(
                hue + 0.25 * (y - 0.5),
                0.85,
                0.35 + 0.65 * (0.5 + 0.5 * (a * 1.3).sin()),
            )
        }
        Effect::Plasma => {
            let v = (x * 10.0 + t).sin()
                + (y * 8.0 - t * 1.3).sin()
                + ((x * 7.0 + y * 6.0) + t * 0.8).sin()
                + (dist(x, y, 0.5 + 0.4 * t.sin(), 0.5) * 12.0).sin();
            hsv(v / 8.0 + t * 0.05, 1.0, 1.0)
        }
        Effect::Fire => {
            let flick = 0.6 + 0.4 * ((t * 7.0 + hash(i, 5) * TAU).sin() * 0.5 + 0.5);
            let heat = (y * 1.25 - 0.15 + 0.15 * (x * 9.0 + t * 3.0).sin()).clamp(0.0, 1.0) * flick;
            [
                1.0f32.min(heat * 1.6),
                (heat * heat * 1.1).min(1.0),
                (heat.powi(4) * 0.6).min(1.0),
            ]
        }
        Effect::Rain => {
            let col = (x * 22.0).floor() as usize;
            let speed = 0.6 + hash(col, 21) * 0.8;
            let head = (t * speed * 0.6 + hash(col, 22)).fract() * 1.4 - 0.2;
            let d = head - y;
            let v = if (0.0..0.45).contains(&d) {
                1.0 - d / 0.45
            } else {
                0.0
            };
            let c = p.color.map_or([0.1, 1.0, 0.3], rgbf); // classic green
            if (0.0..0.06).contains(&d) {
                [0.85, 1.0, 0.9]
            } else {
                mul(c, v)
            }
        }
        Effect::Ocean => {
            let w = 0.5 + 0.5 * (x * 7.0 - t * 1.4 + (y * 3.0).sin()).sin();
            let foam = ((x * 13.0 + y * 5.0 - t * 2.2).sin() > 0.93) as u8 as f32;
            let deep = hsv(0.58 - 0.06 * w, 0.95, 0.35 + 0.6 * w);
            [
                deep[0] + foam * 0.6,
                deep[1] + foam * 0.6,
                deep[2] + foam * 0.4,
            ]
        }
        Effect::Heartbeat => {
            let ph = (t * 0.55).fract();
            let beat =
                (-((ph - 0.1) * 30.0).powi(2)).exp() + 0.7 * (-((ph - 0.28) * 30.0).powi(2)).exp();
            let d = dist(x, y, 0.5, 0.55);
            let c = p.color.map_or([1.0, 0.05, 0.12], rgbf);
            mul(c, (beat * (1.3 - d * 1.6)).clamp(0.04, 1.0))
        }
        Effect::Comet => {
            let head = (t * 0.45).fract() * 1.3 - 0.15;
            let cy = 0.5 + 0.35 * (t * 0.9).sin();
            let along = head - x;
            let v = if along >= 0.0 {
                (1.0 - along * 3.0).max(0.0)
            } else {
                0.0
            };
            let v = v * (1.0 - (y - cy).abs() * 3.0).max(0.0);
            mul(base(t * 0.1 + along), v)
        }
    }
    .map(|c| c.clamp(0.0, 1.0))
}

fn trail(x: f32, y: f32, head: f32, cy: f32) -> f32 {
    let along = head - x;
    if along < 0.0 {
        return 0.0;
    }
    ((1.0 - along * 4.0) * (1.0 - (y - cy - along * 0.6).abs() * 5.0)).max(0.0)
}

fn dist(x: f32, y: f32, cx: f32, cy: f32) -> f32 {
    let dx = (x - cx) * 2.8; // the board is ~2.8x wider than tall
    let dy = y - cy;
    (dx * dx + dy * dy).sqrt() / 1.5
}

/// Deterministic pseudo-random 0..1 from (key, salt). Stable across frames, no RNG state.
fn hash(i: usize, salt: u32) -> f32 {
    let mut h = (i as u32).wrapping_mul(0x9E37_79B9) ^ salt.wrapping_mul(0x85EB_CA6B);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    (h & 0xFFFF) as f32 / 65535.0
}

fn hsv(h: f32, s: f32, v: f32) -> [f32; 3] {
    let h = h.rem_euclid(1.0) * 6.0;
    let f = |n: f32| {
        let k = (n + h) % 6.0;
        v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)
    };
    [f(5.0), f(3.0), f(1.0)]
}

fn rgbf(c: Rgb) -> [f32; 3] {
    c.map(|v| v as f32 / 255.0)
}

fn mul(c: [f32; 3], k: f32) -> [f32; 3] {
    c.map(|v| v * k)
}

fn scale(c: [f32; 3], gain: f32) -> Rgb {
    c.map(|v| (v * gain * 255.0).round().clamp(0.0, 255.0) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid() -> Vec<Led> {
        (0..98)
            .map(|i| Led {
                x: (i % 18) as f32 / 17.0,
                y: (i / 18) as f32 / 5.0,
            })
            .collect()
    }

    #[test]
    fn vendor_indices_match_light_json() {
        assert_eq!(Effect::Off.source(), Source::Vendor { index: 0 });
        assert_eq!(Effect::Musical.source(), Source::Vendor { index: 16 });
        assert_eq!(Effect::Custom.source(), Source::Vendor { index: 0x11 });
        assert_eq!(Effect::Aurora.source(), Source::Noir);
    }

    #[test]
    fn every_effect_renders_one_colour_per_led_at_any_time() {
        let leds = grid();
        let p = Params::default();
        for e in Effect::ALL {
            for t in [0.0, 0.37, 5.0, 1234.5] {
                assert_eq!(render(e, &p, t, &leds, &[]).len(), 98, "{e:?}");
            }
        }
        for b in BarEffect::ALL {
            assert_eq!(render_bar(b, &p, 1.0, 12).len(), 12);
        }
    }

    #[test]
    fn off_and_zero_brightness_are_black() {
        let leds = grid();
        let mut p = Params::default();
        assert!(
            render(Effect::Off, &p, 1.0, &leds, &[])
                .iter()
                .all(|c| *c == [0, 0, 0])
        );
        p.brightness = 0;
        assert!(
            render(Effect::Plasma, &p, 1.0, &leds, &[])
                .iter()
                .all(|c| *c == [0, 0, 0])
        );
    }

    #[test]
    fn static_colour_and_custom_are_exact() {
        let leds = grid();
        let p = Params {
            color: Some([10, 200, 30]),
            ..Params::default()
        };
        assert!(
            render(Effect::Static, &p, 3.0, &leds, &[])
                .iter()
                .all(|c| *c == [10, 200, 30])
        );
        let custom = vec![[1, 2, 3]; 98];
        assert!(
            render(Effect::Custom, &p, 0.0, &leds, &custom)
                .iter()
                .all(|c| *c == [1, 2, 3])
        );
    }

    #[test]
    fn hsv_primaries() {
        assert_eq!(scale(hsv(0.0, 1.0, 1.0), 1.0), [255, 0, 0]);
        assert_eq!(scale(hsv(1.0 / 3.0, 1.0, 1.0), 1.0), [0, 255, 0]);
        assert_eq!(scale(hsv(2.0 / 3.0, 1.0, 1.0), 1.0), [0, 0, 255]);
    }
}
