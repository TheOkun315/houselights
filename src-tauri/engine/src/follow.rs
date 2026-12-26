//! Follow the band (Sam, 23 Dec 2026): during a rehearsal or a service, HouseLights listens through a microphone or
//! sound input and keeps the tempo (Tap's) on what the band is playing, so effects that follow the tempo and song
//! macros that count beats keep time with them.
//!
//! Every half second it looks at the last eight seconds of sound for the strongest beat within 15% of the song's own
//! tempo (the one a song's macro or a tap set; not where following has taken it, so a busy passage cannot drag it up
//! step by step to double time), and moves the tempo towards it by at most 3%. When the
//! music is quiet or has no clear beat (an intro, a prayer, a pause) it changes nothing: the tempo holds. It only
//! ever asks the engine to set a tempo, through the same queue as the Tap button, from its own thread; it never waits
//! on the lights or holds them up.
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::show::Action;
use crate::Engine;

/// Frames a second of the loudness curves.
const FPS: f32 = 100.0;
/// Seconds of sound looked at for each estimate.
const WINDOW: f32 = 8.0;
/// How far from the song's own tempo the band may be heard (a band rarely strays further; double time is far outside).
const RANGE: f32 = 1.15;
/// The most the tempo moves in one step (every half second).
const STEP: f32 = 0.03;

/// The listening, without the microphone: sound in, a tempo out when the beat is clear. Kept apart so that tests can
/// feed it recorded songs.
pub struct FollowCore {
    hop: usize,
    frame: Vec<f32>,
    previous: f32,
    /// Loudness of each frame's sharp changes and of the frame itself, the last WINDOW seconds.
    sharp: VecDeque<f32>,
    loud: VecDeque<f32>,
    /// Below this average loudness there is nothing to follow.
    quiet: f32,
    /// How much stronger than an ordinary tempo's repeat the best one must be to count as a clear beat.
    clear: f32,
}

impl FollowCore {
    pub fn new(rate: u32) -> Self {
        let hop = ((rate as f32 / FPS).round() as usize).max(1);
        Self { hop, frame: vec![], previous: 0.0, sharp: VecDeque::new(), loud: VecDeque::new(), quiet: 1e-5, clear: 1.4 }
    }

    /// For a 4" panel's ear (frames, not samples). Its microphone is quiet: music from a room's speakers can sit only a
    /// few decibels above the room, so loudness cannot tell music from quiet. The beat can: a room with a television on
    /// low never repeated more than 2.5 times as strongly as an ordinary tempo, a clear beat 4 to 15 times. So a beat
    /// counts from 3 times, at any loudness; weaker moments hold the tempo.
    pub fn for_panel() -> Self {
        Self { quiet: 0.0, clear: 3.0, ..Self::new(crate::ear::FPS as u32 * 100) }
    }

    /// Mono samples, as they come.
    pub fn push(&mut self, samples: impl IntoIterator<Item = f32>) {
        let keep = (WINDOW * FPS) as usize;
        for x in samples {
            self.frame.push(x);
            if self.frame.len() == self.hop {
                let (mut energy, mut change) = (0.0f32, 0.0f32);
                for &s in &self.frame {
                    energy += s * s;
                    change += (s - self.previous) * (s - self.previous);
                    self.previous = s;
                }
                self.frame.clear();
                self.sharp.push_back(change / self.hop as f32);
                self.loud.push_back(energy / self.hop as f32);
                if self.sharp.len() > keep {
                    self.sharp.pop_front();
                    self.loud.pop_front();
                }
            }
        }
    }

    /// Frames worked out elsewhere (a touch panel's ear): (sharpness, loudness) per hundredth of a second.
    pub fn push_frames(&mut self, frames: &[(f32, f32)]) {
        let keep = (WINDOW * FPS) as usize;
        for &(sharp, loud) in frames {
            self.sharp.push_back(sharp);
            self.loud.push_back(loud);
            if self.sharp.len() > keep {
                self.sharp.pop_front();
                self.loud.pop_front();
            }
        }
    }

    /// Forgets what it heard (after the sound stopped coming).
    pub fn clear(&mut self) {
        self.frame.clear();
        self.sharp.clear();
        self.loud.clear();
    }

    /// The tempo the band is playing, within RANGE of the song's own tempo `around`, when the beat is clear.
    pub fn tempo(&self, around: f32) -> Option<f32> {
        self.tempo_between((around / RANGE).max(40.0), (around * RANGE).min(240.0))
    }

    /// The clearest tempo between `slowest` and `fastest`, when the beat is clear.
    pub fn tempo_between(&self, slowest: f32, fastest: f32) -> Option<f32> {
        self.clearest(slowest, fastest).map(|(bpm, _)| bpm)
    }

    /// The clearest tempo between `slowest` and `fastest` and how strongly it repeats, when the beat is clear.
    pub fn clearest(&self, slowest: f32, fastest: f32) -> Option<(f32, f32)> {
        let n = self.sharp.len();
        if (n as f32) < WINDOW * FPS * 0.5 {
            return None; // not enough heard yet
        }
        // Quiet: nothing to follow (the loudest moments of a song are far above this).
        let loud = self.loud.iter().sum::<f32>() / n as f32;
        if loud < self.quiet || loud == 0.0 {
            return None;
        }
        let log: Vec<f32> = self.sharp.iter().map(|e| (e + 1e-10).ln()).collect();
        let mut onset: Vec<f32> = (0..n).map(|i| if i == 0 { 0.0 } else { (log[i] - log[i - 1]).max(0.0) }).collect();
        let mean = onset.iter().sum::<f32>() / n as f32;
        for o in &mut onset {
            *o = (*o - mean).max(0.0);
        }
        let score = |lag: usize| -> f32 {
            if lag == 0 || lag >= n {
                return 0.0;
            }
            onset.iter().zip(&onset[lag..]).map(|(a, b)| a * b).sum::<f32>() / (n - lag) as f32
        };
        let lag_of = |bpm: f32| 60.0 * FPS / bpm;
        let (shortest, longest) = (lag_of(fastest).floor() as usize, lag_of(slowest).ceil() as usize);
        // How strong a repeat has to be: well above the average over all ordinary tempos.
        let all: Vec<f32> = (lag_of(200.0) as usize..=lag_of(50.0) as usize).map(score).collect();
        let typical = all.iter().sum::<f32>() / all.len().max(1) as f32;
        let mut best: Option<(f32, f32)> = None;
        for lag in shortest.max(2)..=longest {
            let s = score(lag);
            if best.is_none_or(|(b, _)| s > b) {
                let (a, c) = (score(lag - 1), score(lag + 1));
                let shift = if a - 2.0 * s + c < 0.0 { 0.5 * (a - c) / (a - 2.0 * s + c) } else { 0.0 };
                best = Some((s, lag as f32 + shift.clamp(-0.5, 0.5)));
            }
        }
        let (strength, lag) = best?;
        // A best at the edge of the range that keeps rising past it is a beat outside the range (in a medley, the next
        // song's), not one in it: following it would pull the tempo to the edge.
        let at = lag.round() as usize;
        if score(at - 1) > strength || score(at + 1) > strength {
            return None;
        }
        (typical > 0.0 && strength > typical * self.clear).then(|| (60.0 * FPS / lag, strength))
    }
}

/// Notices the band moving on to a song at another tempo (a medley, no stop between songs): while the song's own beat
/// is no longer clear, a clear tempo well away from it heard steadily for STEADY checks. Double and half a tempo count
/// as the same tempo. It only tells; changing songs stays with whoever runs the lights (press the next song's macro).
#[derive(Default)]
pub struct Elsewhere {
    last: Option<f32>,
    steady: u32,
    /// Once told, it stays told until the song's own beat is back for a while (or the follower starts afresh).
    told: Option<f32>,
    clear: u32,
}

/// Half-second checks a new tempo has to hold for: four seconds.
const STEADY: u32 = 8;

/// Whether two tempos are within `by` (0.04 = 4%) of each other, counting double and half as the same.
pub fn same_tempo(a: f32, b: f32, by: f32) -> bool {
    let octaves = (a / b).log2();
    (octaves - octaves.round()).abs() < (1.0 + by).log2()
}

/// A tempo doubled or halved into 75 to 150 beats a minute, where most songs are counted.
pub fn counted(mut bpm: f32) -> f32 {
    while bpm >= 150.0 {
        bpm /= 2.0;
    }
    while bpm > 0.0 && bpm < 75.0 {
        bpm *= 2.0;
    }
    bpm
}

impl Elsewhere {
    /// `wide`: the clearest tempo anywhere; `still_clear`: whether the song's own beat is still heard.
    pub fn check(&mut self, wide: Option<f32>, still_clear: bool, anchor: f32) -> Option<f32> {
        if still_clear {
            self.clear += 1;
            if self.clear >= STEADY / 2 {
                *self = Self::default();
            }
            return self.told;
        }
        self.clear = 0;
        // A moment with no clear beat anywhere neither counts nor starts again.
        if let Some(t) = wide.filter(|&t| !same_tempo(t, anchor, RANGE - 1.0)).map(counted) {
            match self.last {
                Some(last) if same_tempo(t, last, 0.04) => {
                    self.steady += 1;
                    self.last = Some(last * 0.8 + t * 0.2);
                }
                _ => {
                    self.steady = 1;
                    self.last = Some(t);
                }
            }
            if self.steady >= STEADY {
                self.told = self.last;
            }
        }
        self.told
    }
}

/// What one half-second check makes of what was heard: the tempo to step towards, and whether the band seems to have
/// moved on to another song. Shared by the follower and its tests.
#[derive(Default)]
pub struct Judge {
    pub elsewhere: Elsewhere,
    /// A tempo well away from the current one, and how many checks running it has been heard.
    far: Option<(f32, u32)>,
}

/// A heard tempo further than this from the current one has to be heard three checks running before it is followed:
/// while one song turns into the next, the window briefly holds both and can show a tempo that is neither.
const NEAR: f32 = 0.06;

impl Judge {
    pub fn check(&mut self, core: &FollowCore, anchor: f32, current: f32) -> (Option<f32>, Option<f32>) {
        let own = core.clearest((anchor / RANGE).max(40.0), (anchor * RANGE).min(240.0));
        let wide = core.clearest(60.0, 200.0);
        // The song's own beat counts only while it is about as strong as the clearest beat anywhere.
        let own = own.filter(|&(bpm, strength)| wide.is_none_or(|(w, ws)| same_tempo(w, bpm, 0.04) || strength >= ws * 0.7));
        let follow = match own {
            Some((bpm, _)) if (bpm / current - 1.0).abs() <= NEAR => {
                self.far = None;
                Some(bpm)
            }
            Some((bpm, _)) => {
                let seen = match self.far {
                    Some((was, n)) if same_tempo(was, bpm, 0.03) && (was / bpm - 1.0).abs() < 0.03 => n + 1,
                    _ => 1,
                };
                self.far = Some((bpm, seen));
                (seen >= 3).then_some(bpm)
            }
            None => {
                self.far = None;
                None
            }
        };
        let told = self.elsewhere.check(wide.map(|(bpm, _)| bpm), own.is_some(), anchor);
        (follow, told)
    }
}

/// The tempo after one step towards what was heard: at most STEP of the way, so a misheard bar cannot jolt it.
pub fn step_towards(current: f32, heard: f32) -> f32 {
    let most = current * STEP;
    current + (heard - current).clamp(-most, most)
}

/// What the window shows while following.
#[derive(Clone, Debug, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Following {
    /// The tempo last heard clearly, if any yet.
    pub heard: Option<f32>,
    /// Whether the beat is clear right now (else the tempo is holding).
    pub locked: bool,
    /// Loudness now, 0 to 1.
    pub level: f32,
    pub problem: Option<String>,
    /// A steady tempo well away from the song's own: the band may have moved on to the next song.
    pub elsewhere: Option<f32>,
}

/// Following the band through a sound input (a microphone, or Dante from the sound desk), until dropped.
pub struct Follower {
    state: Arc<Mutex<Following>>,
    stop: std::sync::mpsc::Sender<()>,
    thread: Option<std::thread::JoinHandle<()>>,
    /// The Mac's sound input; none when listening through a touch panel's ear.
    _capture: Option<crate::input::Capture>,
    panel: Option<String>,
}

impl Follower {
    pub fn start(engine: Arc<Engine>, input: Option<&str>) -> Result<Self, String> {
        let state = Arc::new(Mutex::new(Following::default()));
        let core = Arc::new(Mutex::new(None::<FollowCore>));
        let level = Arc::new(Mutex::new(0.0f32));
        // When sound last came: an input unplugged mid-song must not keep "hearing" its last eight seconds (review 8).
        let last = Arc::new(Mutex::new(std::time::Instant::now()));
        let (into, loud, problems, heard_at) = (core.clone(), level.clone(), state.clone(), last.clone());
        let panel = crate::ear::panel_of(input).map(str::to_owned);
        if let Some(id) = &panel {
            // A touch panel's ear sends frames already worked out; the analysis thread takes them every half second.
            crate::ear::start(id);
            *core.lock().unwrap_or_else(|e| e.into_inner()) = Some(FollowCore::for_panel());
        }
        let capture = if panel.is_some() {
            None
        } else {
            Some(crate::input::Capture::start(
            input,
            move |rate| {
                let mut thinner = crate::input::Thinner::new(rate);
                *into.lock().unwrap_or_else(|e| e.into_inner()) = Some(FollowCore::new(thinner.rate(rate)));
                move |mono: &[f32], _| {
                    let rms = (mono.iter().map(|x| x * x).sum::<f32>() / mono.len().max(1) as f32).sqrt();
                    *loud.lock().unwrap_or_else(|e| e.into_inner()) = rms.min(1.0);
                    *heard_at.lock().unwrap_or_else(|e| e.into_inner()) = std::time::Instant::now();
                    let mut thinned = Vec::with_capacity(mono.len() / thinner.factor + 1);
                    for &x in mono {
                        thinner.push(x, &mut |y| thinned.push(y));
                    }
                    if let Some(core) = into.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
                        core.push(thinned);
                    }
                }
            },
            move |problem| problems.lock().unwrap_or_else(|e| e.into_inner()).problem = Some(problem),
        )?)
        };
        let (stop, stopped) = std::sync::mpsc::channel::<()>();
        let ear = panel.clone();
        let began = std::time::Instant::now();
        let shared = state.clone();
        let thread = std::thread::Builder::new()
            .name("follow-the-band".into())
            .spawn(move || {
                // Every half second: a tempo heard clearly moves the engine's tempo a step towards it. The song's own
                // tempo is the one in the engine when following starts, and again whenever something else sets it (a
                // song's macro, a tap); the band is only looked for near it.
                let mut anchor = engine.live().tempo;
                let mut ours: Option<f32> = None;
                let mut judge = Judge::default();
                while stopped.recv_timeout(Duration::from_millis(500)) == Err(std::sync::mpsc::RecvTimeoutError::Timeout) {
                    if let Some(id) = &ear {
                        let taken = crate::ear::take(id);
                        if let Some(c) = core.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
                            if taken.broken {
                                c.clear();
                            }
                            c.push_frames(&taken.frames);
                        }
                        if !taken.frames.is_empty() {
                            *last.lock().unwrap_or_else(|e| e.into_inner()) = std::time::Instant::now();
                            let recent = &taken.frames[taken.frames.len().saturating_sub(10)..];
                            let loudness = recent.iter().map(|f| f.1).sum::<f32>() / recent.len() as f32;
                            *level.lock().unwrap_or_else(|e| e.into_inner()) = loudness.sqrt().min(1.0);
                        }
                        let quiet_for = taken.since.unwrap_or(began.elapsed());
                        shared.lock().unwrap_or_else(|e| e.into_inner()).problem = (quiet_for > Duration::from_secs(5))
                            .then(|| "The touch panel is not sending what it hears. Is it on, connected and on program 40 or later?".into());
                    }
                    let current = engine.live().tempo;
                    if ours.is_none_or(|set| (set - current).abs() > 0.05) {
                        if (anchor - current).abs() > 0.05 {
                            judge = Judge::default(); // the next song was pressed (or tapped): it is the song now
                        }
                        anchor = current;
                    }
                    // No sound for over a second (the input was unplugged or failed): hold, and start the window afresh.
                    let silent = last.lock().unwrap_or_else(|e| e.into_inner()).elapsed() > Duration::from_secs(1);
                    if silent {
                        if let Some(c) = core.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
                            c.clear();
                        }
                    }
                    let (heard, moved_on) = if silent {
                        (None, judge.elsewhere.check(None, false, anchor))
                    } else {
                        let core = core.lock().unwrap_or_else(|e| e.into_inner());
                        core.as_ref().map_or((None, None), |c| judge.check(c, anchor, current))
                    };
                    {
                        let mut s = shared.lock().unwrap_or_else(|e| e.into_inner());
                        s.level = *level.lock().unwrap_or_else(|e| e.into_inner());
                        s.locked = heard.is_some();
                        s.elsewhere = moved_on;
                        if heard.is_some() {
                            s.heard = heard;
                        }
                    }
                    if let Some(heard) = heard {
                        let next = step_towards(current, heard);
                        if (next - current).abs() >= 0.3 && engine.perform_unpressed(Action::SetTempo { bpm: next }).is_ok() {
                            ours = Some(next);
                        }
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Self { state, stop, thread: Some(thread), _capture: capture, panel })
    }

    pub fn state(&self) -> Following {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

impl Drop for Follower {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        if let Some(id) = &self.panel {
            crate::ear::stop(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A click track at `bpm` with a hum, `seconds` long.
    fn clicks(bpm: f32, seconds: f32, rate: u32) -> Vec<f32> {
        let beat = (rate as f32 * 60.0 / bpm) as usize;
        let mut seed = 7u32;
        (0..(seconds * rate as f32) as usize)
            .map(|i| {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                let noise = (seed >> 9) as f32 / (1u32 << 23) as f32 - 0.5;
                let click = if i % beat < rate as usize / 50 { noise * 1.6 } else { 0.0 };
                0.5 * (click + (i as f32 * 0.05).sin() * 0.2)
            })
            .collect()
    }

    #[test]
    fn hears_a_band_playing_a_little_faster_or_slower() {
        for (band, around) in [(126.0, 120.0), (110.0, 120.0), (76.0, 72.0), (130.0, 120.0)] {
            let mut core = FollowCore::new(22050);
            core.push(clicks(band, 9.0, 22050));
            let heard = core.tempo(around).expect("a clear beat");
            assert!((heard - band).abs() < 1.5, "{band} heard as {heard}");
        }
    }

    #[test]
    fn silence_or_too_little_sound_changes_nothing() {
        let mut core = FollowCore::new(22050);
        core.push(clicks(120.0, 2.0, 22050));
        assert_eq!(core.tempo(120.0), None, "two seconds is too little");
        let mut quiet = FollowCore::new(22050);
        quiet.push(vec![0.0f32; 22050 * 9]);
        assert_eq!(quiet.tempo(120.0), None);
    }

    #[test]
    fn notices_the_band_moving_on_to_a_song_at_another_tempo() {
        let (rate, anchor) = (22050, 125.0);
        let mut core = FollowCore::new(rate);
        let mut elsewhere = Elsewhere::default();
        let mut told = None;
        let mut checks = 0;
        // Ten seconds of the song, then the band goes straight into one at 98.
        for (bpm, seconds) in [(125.0, 10.0), (98.0, 20.0)] {
            for chunk in clicks(bpm, seconds, rate).chunks(rate as usize / 2) {
                core.push(chunk.iter().copied());
                let said = elsewhere.check(core.tempo_between(60.0, 200.0), core.tempo(anchor).is_some(), anchor);
                if bpm == 125.0 {
                    assert_eq!(said, None, "still the same song");
                } else if told.is_none() {
                    checks += 1;
                    told = said;
                }
            }
        }
        let told = told.expect("noticed the new tempo");
        assert!((told - 98.0).abs() < 2.0, "heard {told}");
        assert!(checks <= 40, "took {checks} half seconds");
        // Double or half the song's tempo, or a little off it, is the same song; so is anything while its beat is clear.
        let mut same = Elsewhere::default();
        for heard in [62.5, 250.0, 131.0, 62.4, 124.0].repeat(10) {
            assert_eq!(same.check(Some(heard), false, anchor), None);
        }
        for heard in [83.0; 20] {
            assert_eq!(same.check(Some(heard), true, anchor), None);
        }
        // A new song heard at double, then single, then double its tempo is one tempo, said in 75 to 150.
        let mut flipping = Elsewhere::default();
        let said: Vec<_> = [200.0, 100.0, 199.0, 101.0].repeat(3).into_iter().map(|t| flipping.check(Some(t), false, anchor)).collect();
        assert!(said.last().unwrap().is_some_and(|t| (t - 100.0).abs() < 1.5), "{said:?}");
    }

    #[test]
    fn the_tempo_moves_a_little_at_a_time() {
        assert_eq!(step_towards(120.0, 200.0), 123.6);
        assert_eq!(step_towards(120.0, 119.0), 119.0);
        assert_eq!(step_towards(100.0, 50.0), 97.0);
    }

    /// `SONG=/path/to/medley.wav BPM=125 cargo test --release --lib follow_a_medley -- --ignored --nocapture`: says
    /// when the follower would tell of a new song, for a recording that goes from a song at BPM into another.
    /// Replays a panel's recorded `EAR:` lines through Follow, as the app does every half second: for each check, the
    /// time (s), the tempo Follow holds, whether it heard the song's beat, and the next song it noticed.
    fn replay_panel(lines: &str, anchor: f32) -> Vec<(f32, f32, bool, Option<f32>)> {
        let mut core = FollowCore::for_panel();
        let mut judge = Judge::default();
        let mut tempo = anchor;
        let mut out = vec![];
        for (n, line) in lines.lines().enumerate() {
            let (_, frames) = crate::ear::decode(line).expect("an ear line");
            core.push_frames(&frames);
            let (heard, told) = judge.check(&core, anchor, tempo);
            if let Some(heard) = heard {
                tempo = step_towards(tempo, heard);
            }
            out.push((n as f32 / 2.0 + 0.5, tempo, heard.is_some(), told));
        }
        out
    }

    /// Checks a panel's replayed medley (125 bpm, then 100 from about 62 s): Follow keeps 125 through the first song,
    /// hears its beat in at least `heard_at_least` of the checks, and never offers a wrong next song.
    fn holds_the_first_song(checks: &[(f32, f32, bool, Option<f32>)], heard_at_least: f32) {
        let first: Vec<_> = checks.iter().filter(|c| (10.0..62.0).contains(&c.0)).collect();
        assert!(first.iter().all(|c| (c.1 - 125.0).abs() < 1.5), "held 125: {first:?}");
        let heard = first.iter().filter(|c| c.2).count();
        assert!(heard as f32 >= heard_at_least * first.len() as f32, "heard the beat in only {heard} of {} checks", first.len());
        assert!(checks.iter().all(|c| c.3.is_none_or(|t| (t - 100.0).abs() < 3.0)), "no wrong next song: {checks:?}");
    }

    /// A 4" panel's ear on its own microphone (panel program 40, before the codec's clock order and +12 dB of 0.19.10):
    /// a medley from a laptop's speakers at half volume, only a few decibels above a television on low in the room.
    /// Follow still hears the 125 and keeps it, and does not wander while the beat is unclear (about 25 to 35 s).
    #[test]
    fn a_panel_ear_follows_a_quiet_song_in_the_room() {
        holds_the_first_song(&replay_panel(include_str!("../tests/data/panel-ear-medley.txt"), 125.0), 0.5);
    }

    /// The same medley louder (full volume, and the panel's clock first and +12 dB, as 0.19.10): Follow holds 125 and
    /// notices the band moving on to 100 after the change, not before.
    #[test]
    fn a_panel_ear_follows_a_medley_and_notices_the_next_song() {
        let checks = replay_panel(include_str!("../tests/data/panel-ear-medley-louder.txt"), 125.0);
        holds_the_first_song(&checks, 0.7);
        let noticed = checks.iter().find(|c| c.3.is_some()).expect("the next song noticed");
        assert!((62.0..80.0).contains(&noticed.0), "noticed at {} s", noticed.0);
    }

    /// The panel with no music: a quiet room, and a television on low. Neither is ever heard as a beat.
    #[test]
    fn a_panel_ear_hears_no_beat_in_the_room() {
        for room in [include_str!("../tests/data/panel-ear-quiet-room.txt"), include_str!("../tests/data/panel-ear-tv-room.txt")] {
            let checks = replay_panel(room, 125.0);
            assert!(checks.iter().all(|c| !c.2 && c.1 == 125.0 && c.3.is_none()), "{checks:?}");
        }
    }

    #[test]
    #[ignore]
    fn follow_a_medley() {
        let path = std::env::var("SONG").expect("set SONG");
        let anchor: f32 = std::env::var("BPM").expect("set BPM").parse().unwrap();
        let (samples, rate) = crate::song::read(std::path::Path::new(&path)).unwrap();
        let mut core = FollowCore::new(rate);
        let mut judge = Judge::default();
        let (mut was, mut tempo) = (None, anchor);
        for (n, chunk) in samples.chunks(rate as usize / 2).enumerate() {
            core.push(chunk.iter().copied());
            let (heard, told) = judge.check(&core, anchor, tempo);
            if let Some(heard) = heard {
                tempo = step_towards(tempo, heard);
            }
            let now = told.map(|t| t.round());
            if now != was || n % 10 == 0 {
                println!("{:>6.1} s  tempo {tempo:.1}  heard {heard:?}  next song: {now:?}", n as f32 / 2.0);
                was = now;
            }
        }
    }

    /// `SONG=/path/to/song.mp3 cargo test --release --lib follow_a_real_song -- --ignored --nocapture`: streams a
    /// song through the follower as if a band were playing it 5% slower than the recording's own tempo was set.
    #[test]
    #[ignore]
    fn follow_a_real_song() {
        let path = std::env::var("SONG").expect("set SONG");
        let (samples, rate) = crate::song::read(std::path::Path::new(&path)).unwrap();
        let recorded = crate::song::analyse(&samples, rate).bpm;
        // The macro set the song's tempo a little off (as if the band were 5% faster than it was set for).
        let anchor = recorded * 0.95;
        let mut tempo = anchor;
        let mut core = FollowCore::new(rate);
        let mut locked = 0;
        let mut judge = Judge::default();
        for (n, chunk) in samples.chunks(rate as usize / 2).enumerate() {
            core.push(chunk.iter().copied());
            let (heard, told) = judge.check(&core, anchor, tempo);
            if told.is_some() {
                println!("{:>5.0} s  said the band moved on to {told:?}", n as f32 / 2.0);
            }
            if let Some(heard) = heard {
                tempo = step_towards(tempo, heard);
                locked += 1;
            }
            if n % 20 == 0 {
                println!("{:>5.0} s  tempo {tempo:.1}", n as f32 / 2.0);
            }
        }
        println!("recorded {recorded} bpm, ended at {tempo:.1}, clear beat {locked} of {} half seconds", samples.len() / (rate as usize / 2));
    }
}
