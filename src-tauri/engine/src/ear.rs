//! A 4" touch panel's microphone as an ear for Follow the band (panel program 40). UNTESTED with a live band.
//!
//! The panel never sends sound, only what following a beat needs: 100 times a second, how sharply the sound changes
//! and how loud it is, in half-decibel steps, as one line every half second (see the panel's ear.h):
//! `EAR:<count>:<gain>:<50 pairs of hex bytes>`. It sends them only while HouseLights asks, with an `EAR:1` line at
//! least every five seconds; a sound input named `panel:<id>` asks the panel with that chip id.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

/// The first panel program with an ear (on the 4" board only).
pub const PROGRAM: u32 = 40;
/// Frames a second, as FollowCore listens.
pub const FPS: usize = 100;
/// Frames kept for a listener that has not taken them: ten seconds.
const KEEP: usize = 10 * FPS;

/// A sound input that is a panel's ear: the panel's chip id.
pub fn panel_of(input: Option<&str>) -> Option<&str> {
    input?.strip_prefix("panel:").filter(|id| !id.is_empty())
}

#[derive(Default)]
struct Feed {
    /// The count the panel's next line should carry.
    next: Option<u32>,
    frames: Vec<(f32, f32)>,
    /// Lines went missing or the panel started again: what was heard before does not join on.
    broken: bool,
    at: Option<Instant>,
    /// Loudness of the newest frames (0 to 1), kept apart from `frames`: Follow takes those, and the Sound input meter
    /// must still show the panel hearing (review 9).
    level: f32,
}

#[derive(Default)]
struct Ears {
    /// Panels being listened to, and by how many (Follow and the Sound input meter can share one).
    wanted: HashMap<String, usize>,
    feeds: HashMap<String, Feed>,
}

static EARS: LazyLock<Mutex<Ears>> = LazyLock::new(Mutex::default);

fn ears() -> std::sync::MutexGuard<'static, Ears> {
    EARS.lock().unwrap_or_else(|e| e.into_inner())
}

/// One more listener for a panel's ear; each `start` is matched by a `stop`.
pub fn start(id: &str) {
    let mut ears = ears();
    *ears.wanted.entry(id.to_owned()).or_default() += 1;
    ears.feeds.entry(id.to_owned()).or_default();
}

pub fn stop(id: &str) {
    let mut ears = ears();
    if let Some(count) = ears.wanted.get_mut(id) {
        *count -= 1;
        if *count == 0 {
            ears.wanted.remove(id);
            ears.feeds.remove(id);
        }
    }
}

fn listened(ears: &Ears, id: &str) -> bool {
    !id.is_empty() && ears.wanted.contains_key(id)
}

/// What to tell the panel with chip id `id` now: "EAR:1" while it is being listened to.
pub fn ask(id: &str) -> &'static str {
    if listened(&ears(), id) { "EAR:1\n" } else { "" }
}

/// The panel's highest microphone gain step (42 dB); its frames are read as if heard at it.
const FULL_GAIN: i32 = 7;

/// One `EAR:` line's frames, as (sharpness, loudness) power figures as if heard at the panel's full gain.
pub fn decode(line: &str) -> Option<(u32, Vec<(f32, f32)>)> {
    let mut parts = line.strip_prefix("EAR:")?.splitn(3, ':');
    let count: u32 = parts.next()?.parse().ok()?;
    let gain: i32 = parts.next()?.parse().ok().filter(|g| (0..=7).contains(g))?;
    let hex = parts.next()?.trim();
    if hex.len() % 4 != 0 || hex.len() > 400 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    // Each gain step is 6 dB: brought to the panel's full gain (7), so a change of gain is not heard as the band
    // getting louder. Full gain, not none: the board's microphone is quiet (a song from a laptop's speakers read
    // about -96 dB at no gain, far under Follow's "nothing to follow"), while at full gain its own noise stays just
    // under that line and music on the room's speakers rises well above it.
    let value = |pair: &str| {
        let step = u8::from_str_radix(pair, 16).unwrap_or(0) as f32;
        10f32.powf((step / 2.0 - 120.0 + 6.0 * (FULL_GAIN - gain) as f32) / 10.0)
    };
    let frames = hex.as_bytes().chunks(4).map(|c| std::str::from_utf8(c).unwrap_or("0000")).map(|c| (value(&c[..2]), value(&c[2..]))).collect();
    Some((count, frames))
}

/// Lines a panel sent (over USB or Wi-Fi); ignored unless that panel is being listened to.
pub fn heard(id: &str, lines: &str) {
    let mut ears = ears();
    if !listened(&ears, id) {
        return;
    }
    let feed = ears.feeds.entry(id.to_owned()).or_default();
    for line in lines.lines() {
        let Some((count, frames)) = decode(line) else { continue };
        match feed.next {
            Some(next) if count == next => {}
            // One line lost (a slow request): hold the last frame through it rather than hear a jump.
            Some(next) if count == next.wrapping_add(1) => {
                let last = feed.frames.last().copied().unwrap_or((0.0, 0.0));
                feed.frames.extend(std::iter::repeat_n(last, frames.len()));
            }
            Some(_) => feed.broken = true,
            None => {}
        }
        feed.next = Some(count.wrapping_add(1));
        let recent = &frames[frames.len().saturating_sub(10)..];
        feed.level = (recent.iter().map(|f| f.1).sum::<f32>() / recent.len().max(1) as f32).sqrt().min(1.0);
        feed.frames.extend(frames);
        feed.at = Some(Instant::now());
    }
    if feed.frames.len() > KEEP {
        let extra = feed.frames.len() - KEEP;
        feed.frames.drain(..extra);
    }
}

/// What a listener takes from a panel's ear.
#[derive(Default)]
pub struct Taken {
    pub frames: Vec<(f32, f32)>,
    /// Start afresh: lines went missing or the panel started again.
    pub broken: bool,
    /// How long ago the panel last sent anything (None: never).
    pub since: Option<Duration>,
}

pub fn take(id: &str) -> Taken {
    let mut ears = ears();
    let Some(feed) = ears.feeds.get_mut(id) else { return Taken::default() };
    Taken { frames: std::mem::take(&mut feed.frames), broken: std::mem::take(&mut feed.broken), since: feed.at.map(|at| at.elapsed()) }
}

/// Loudness now (0 to 1, like a sound input's), from the newest frames without taking them.
pub fn level(id: &str) -> Option<f32> {
    let ears = ears();
    let feed = ears.feeds.get(id)?;
    feed.at.filter(|at| at.elapsed() < Duration::from_secs(2))?;
    Some(feed.level)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(count: u32, gain: i32, pair: &str) -> String {
        format!("EAR:{count}:{gain}:{}", pair.repeat(50))
    }

    #[test]
    fn a_panel_line_is_read_as_if_heard_at_full_gain() {
        // 0x96 = 150 half-decibels = -45 dB; heard at gain 1, six steps of 6 dB under full gain, that is -9 dB.
        let (count, frames) = decode(&line(7, 1, "96a0")).unwrap();
        assert_eq!((count, frames.len()), (7, 50));
        assert!((10.0 * frames[0].0.log10() + 9.0).abs() < 0.01);
        assert!((10.0 * frames[0].1.log10() + 4.0).abs() < 0.01);
        // The same sound at another gain reads the same.
        let (_, louder) = decode(&line(8, 7, "ccd6")).unwrap();
        assert!((10.0 * louder[0].0.log10() + 18.0).abs() < 0.01);
        let (_, quieter) = decode(&line(9, 4, "a8b2")).unwrap();
        assert!((10.0 * quieter[0].0.log10() + 18.0).abs() < 0.01);
        for bad in ["EAR:x:1:0000", "EAR:1:9:0000", "EAR:1:1:000", "EAR:1:1:zz00", "HB:1"] {
            assert!(decode(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn only_the_panel_listened_to_is_asked_and_heard() {
        start("abc");
        assert_eq!(ask("abc"), "EAR:1\n");
        assert_eq!(ask("other"), "");
        heard("other", &line(0, 0, "8080"));
        assert!(take("other").frames.is_empty());
        heard("abc", &format!("{}\n{}\n", line(0, 0, "8080"), line(1, 0, "9090")));
        let taken = take("abc");
        assert_eq!(taken.frames.len(), 100);
        // The meter still sees the panel hearing after Follow took the frames.
        assert!(level("abc").is_some_and(|l| l > 0.0));
        assert!(!taken.broken && taken.since.is_some());
        // One line lost is held through; a panel that started again breaks the feed.
        heard("abc", &line(3, 0, "8080"));
        assert_eq!(take("abc").frames.len(), 100);
        heard("abc", &line(0, 0, "8080"));
        assert!(take("abc").broken);
        // Two listeners (Follow and the meter): it stays asked until both stop.
        start("abc");
        stop("abc");
        assert_eq!(ask("abc"), "EAR:1\n");
        stop("abc");
        assert_eq!(ask("abc"), "");
    }
}
