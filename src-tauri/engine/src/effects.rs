//! Bounded, deterministic waveforms. No IO, allocation, or dependence on wall-clock time.
use crate::show::{Effect, EffectKind};

pub(crate) fn unit(value: f32) -> f32 {
    if value.is_finite() { value.clamp(0.0, 1.0) } else { 0.0 }
}

/// A show that asks for gentle flashing never flashes more than three times a second: the limit that broadcasters and the
/// web's accessibility rules use for people with photosensitive epilepsy.
const GENTLE: f32 = 1.0 / 3.0;

/// The shortest cycle allowed, in seconds.
fn shortest(kind: EffectKind, gentle: bool) -> f32 {
    match kind {
        EffectKind::Circle => 0.025,
        // Its noise has sixteen steps in a cycle, so at most eight ups and downs.
        EffectKind::Flicker if gentle => 8.0 * GENTLE,
        _ if gentle => GENTLE,
        EffectKind::Strobe => 0.1,
        _ => 0.025,
    }
}

pub(crate) fn period(effect: &Effect, gentle: bool) -> f32 {
    if effect.speed.is_finite() { effect.speed.clamp(shortest(effect.kind, gentle), 3600.0) } else { 4.0 }
}

/// Slowest and fastest tempo, in beats a minute.
pub const TEMPO_RANGE: std::ops::RangeInclusive<f32> = 40.0..=240.0;

/// Seconds a cycle takes at `bpm`: `beats` of them for an effect that follows the tempo, else its own `speed`.
pub(crate) fn period_at(effect: &Effect, bpm: f32, gentle: bool) -> f32 {
    match effect.beats {
        Some(beats) if beats.is_finite() && beats > 0.0 && bpm.is_finite() && bpm > 0.0 => {
            let mut period = beats * 60.0 / bpm;
            // Too fast for a gentle show: every second beat, or every fourth, so that it stays with the music.
            while gentle && period < shortest(effect.kind, gentle) - 0.0001 {
                period = (period * 2.0).max(0.001);
            }
            period.clamp(shortest(effect.kind, false), 3600.0)
        }
        _ => period(effect, gentle),
    }
}

pub(crate) fn phase(effect: &Effect, bpm: f32, gentle: bool, elapsed: f64, offset: f32) -> f32 {
    // Lights that flash one after another make the room flash faster than any one of them, so a gentle strobe is all at once.
    let spread = if gentle && effect.kind == EffectKind::Strobe { 0.0 } else { unit(effect.spread) };
    (elapsed / f64::from(period_at(effect, bpm, gentle)) - f64::from(offset * spread)).rem_euclid(1.0) as f32
}

pub(crate) fn intensity(kind: EffectKind, phase: f32) -> f32 {
    use std::f32::consts::TAU;
    match kind {
        EffectKind::Strobe => if phase < 0.5 { 1.0 } else { 0.0 },
        EffectKind::Chase => (1.0 - 2.0 * phase).abs(),
        EffectKind::Pulse => (1.0 + (phase * TAU).cos()) * 0.5,
        EffectKind::Flicker => {
            // Periodic smooth noise, with no shared RNG or frame-rate-dependent state.
            let x = phase * 16.0;
            let i = x.floor() as u32;
            let noise = |n: u32| {
                let mut h = (n % 16).wrapping_add(17).wrapping_mul(0x45d9f3b);
                h = (h ^ (h >> 16)).wrapping_mul(0x45d9f3b);
                (h ^ (h >> 16)) as f32 / u32::MAX as f32
            };
            let t = x.fract();
            let t = t * t * (3.0 - 2.0 * t);
            0.45 + 0.55 * (noise(i) + (noise(i + 1) - noise(i)) * t)
        }
        _ => 1.0,
    }
}

pub(crate) fn rainbow(phase: f32) -> [f32; 3] {
    let h = phase * 6.0;
    let x = 255.0 * (1.0 - (h.rem_euclid(2.0) - 1.0).abs());
    match h as u8 {
        0 => [255.0, x, 0.0],
        1 => [x, 255.0, 0.0],
        2 => [0.0, 255.0, x],
        3 => [0.0, x, 255.0],
        4 => [x, 0.0, 255.0],
        _ => [255.0, 0.0, x],
    }
}
