//! Effect engine: `render(effect, params, t, leds) -> colour per key`. Pure, no I/O.
//!
//! Every effect runs in the keyboard firmware; `render` here is an approximate preview. PC-side
//! effects were dropped: the keyboard stores every frame in flash (docs/findings-log.md).

use std::f32::consts::TAU;

pub type Rgb = [u8; 3];

/// LED position, normalised to the board: x and y in 0..=1, (0, 0) = top-left.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Led {
    pub x: f32,
    pub y: f32,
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
}

impl Effect {
    /// Vendor order (`lang/Lang_en.ini` `IDS_Light_word14..31`); the position is the vendor
    /// `effect` value (`Profiles/light.json`): Off = 0 … Musical = 16, Custom = 17 (0x11).
    pub const ALL: [Effect; 18] = [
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
        }
    }

    pub fn index(self) -> u8 {
        Self::ALL.iter().position(|e| *e == self).unwrap_or(0) as u8
    }

    /// False for effects whose look does not depend on the chosen colour.
    pub fn uses_color(self) -> bool {
        !matches!(self, Self::Off | Self::Custom)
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
            let c = pixel(effect, p, tt, i, l.x, l.y, custom.get(i).copied());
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
        assert_eq!(Effect::Off.index(), 0);
        assert_eq!(Effect::Musical.index(), 16);
        assert_eq!(Effect::Custom.index(), 0x11);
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
            render(Effect::Neon, &p, 1.0, &leds, &[])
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
