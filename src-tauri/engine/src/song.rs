//! A light show made from a song (Sam, 23 Dec 2026). The volunteer picks a song (MP3, FLAC, WAV, AIFF, Ogg or M4A),
//! the lights to use, one or more colours and the effects they like; LightUsher listens to the song once and writes
//! scenes and one macro that steps through them in time with it. Press the macro's button when the song starts.
//!
//! Listening: the song is decoded to mono, cut into 10 ms frames, and the loudness of each frame's sharp changes
//! (where drums and plucked notes start) gives an onset curve. Its strongest repeat between 60 and 180 beats a minute
//! is the tempo, and the offset that lands most beats on onsets places the beats. Bars of four beats are then sorted by
//! loudness into quiet, medium and loud, and runs of bars with the same loudness become the song's sections.
//!
//! Nothing here touches the lights or the DMX thread: it runs on a worker thread when asked, and the window adds what
//! it makes to the show like any other edit. Everything it makes can be changed or deleted afterwards.
use serde::{Deserialize, Serialize};

use crate::color;
use crate::profile::{Role, VIRTUAL_DIMMER};
use crate::show::{Action, Effect, EffectKind, Group, Look, Macro, Scene, Show, Step, Target, Values};

/// Frames per second of the loudness curves.
const FPS: f32 = 100.0;
/// Longest song read, in seconds (a whole live album would take long to read and make a huge macro).
const MAX_SECONDS: f32 = 20.0 * 60.0;
/// Shortest section, in bars: shorter runs join a neighbour, so the lights do not change every few seconds.
const MIN_BARS: usize = 4;
/// Within a long section the look changes every this many bars, so it does not sit still for minutes.
const PHRASE_BARS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Level {
    Quiet,
    Medium,
    Loud,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Section {
    /// Seconds from the start of the song.
    pub start: f32,
    pub end: f32,
    pub level: Level,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Analysis {
    pub seconds: f32,
    /// Beats a minute, rounded to a tenth.
    pub bpm: f32,
    /// Seconds of each beat.
    pub beats: Vec<f32>,
    pub sections: Vec<Section>,
}

/// What the volunteer chose in the window.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Choice {
    /// The song's name, for the macro, scenes and effects.
    pub name: String,
    /// Fixture ids.
    pub lights: Vec<String>,
    /// `#rrggbb`, one or more.
    pub colors: Vec<String>,
    pub effects: Vec<EffectKind>,
    /// A haze or fog machine to bring up in the bigger parts of the song, and how much (0 to 1).
    pub haze: Option<Haze>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Haze {
    /// Fixture id of the machine.
    pub light: String,
    /// Its most, 0 to 1, used in the loud parts; less in the others.
    pub amount: f32,
}

/// What the window adds to the show. Ids are made here, unique in `show`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Made {
    pub group: Group,
    pub effects: Vec<Effect>,
    pub scenes: Vec<Scene>,
    pub r#macro: Macro,
    pub analysis: Analysis,
}

// ---------------------------------------------------------------- reading the song

/// Decodes a song file to mono samples and its sample rate.
pub fn read(path: &std::path::Path) -> Result<(Vec<f32>, u32), String> {
    use symphonia::core::audio::SampleBuffer;
    use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
    use symphonia::core::errors::Error;
    use symphonia::core::formats::FormatOptions;
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::meta::MetadataOptions;
    use symphonia::core::probe::Hint;

    let file = std::fs::File::open(path).map_err(|e| format!("Couldn't open the song: {e}"))?;
    let stream = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(extension) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(extension);
    }
    let probed = symphonia::default::get_probe()
        .format(&hint, stream, &FormatOptions::default(), &MetadataOptions::default())
        .map_err(|_| "LightUsher can't read that kind of file. Use an MP3, FLAC, WAV, AIFF, Ogg or M4A song.".to_owned())?;
    let mut format = probed.format;
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or("The file has no sound in it.")?;
    let track_id = track.id;
    let rate = track.codec_params.sample_rate.ok_or("The file does not say its sample rate.")?;
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|_| "LightUsher can't decode that file's sound (it may be protected or an unusual format).".to_owned())?;
    let mut thinner = crate::input::Thinner::new(rate);
    let limit = (MAX_SECONDS * thinner.rate(rate) as f32) as usize;
    let mut mono = Vec::new();
    let mut buffer: Option<SampleBuffer<f32>> = None;
    loop {
        let packet = match format.next_packet() {
            Ok(packet) => packet,
            Err(Error::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(Error::ResetRequired) => break,
            Err(e) => return Err(format!("Reading the song stopped: {e}")),
        };
        if packet.track_id() != track_id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(decoded) => decoded,
            Err(Error::DecodeError(_)) => continue, // one damaged frame: skip it
            Err(e) => return Err(format!("Decoding the song stopped: {e}")),
        };
        let spec = *decoded.spec();
        let channels = spec.channels.count().max(1);
        let samples = buffer.get_or_insert_with(|| SampleBuffer::new(decoded.capacity() as u64, spec));
        if samples.capacity() < decoded.capacity() * channels {
            *samples = SampleBuffer::new(decoded.capacity() as u64, spec);
        }
        samples.copy_interleaved_ref(decoded);
        for frame in samples.samples().chunks(channels) {
            thinner.push(frame.iter().sum::<f32>() / channels as f32, &mut |x| mono.push(x));
        }
        if mono.len() >= limit {
            mono.truncate(limit);
            break;
        }
    }
    let rate = thinner.rate(rate);
    if mono.len() < rate as usize * 10 {
        return Err("The song is shorter than ten seconds.".into());
    }
    Ok((mono, rate))
}

// ---------------------------------------------------------------- listening as it plays

/// The Mac's sound inputs, the default one first (see `input`).
pub fn inputs() -> Vec<String> {
    crate::input::inputs()
}

/// A song being heard through a sound input, for "Listen" (Sam, 23 Dec): the volunteer plays it from anywhere (a
/// browser, a phone, the band, or Dante from the sound desk) and LightUsher keeps the samples in memory only until it
/// has listened to them. Never written to disk.
pub struct Listening {
    heard: std::sync::Arc<std::sync::Mutex<Heard>>,
    capture: Option<crate::input::Capture>,
}

#[derive(Default)]
struct Heard {
    samples: Vec<f32>,
    /// Samples a second, after thinning.
    rate: u32,
    /// Loudness of the last moment, 0 to 1, for the level meter.
    level: f32,
    problem: Option<String>,
}

impl Listening {
    /// Starts listening on the named input, or the Mac's default one.
    pub fn start(device: Option<&str>) -> Result<Self, String> {
        if crate::ear::panel_of(device).is_some() {
            return Err("A touch panel's microphone can follow the band, but cannot record a song: choose the Mac's microphone or another input under Remote › Sound input.".into());
        }
        let heard = std::sync::Arc::new(std::sync::Mutex::new(Heard::default()));
        let (into, problems) = (heard.clone(), heard.clone());
        let capture = crate::input::Capture::start(
            device,
            move |rate| {
                // Thinned to about 22 kHz as it comes, and never more than MAX_SECONDS of it.
                let mut thinner = crate::input::Thinner::new(rate);
                let kept_rate = thinner.rate(rate);
                let limit = (MAX_SECONDS * kept_rate as f32) as usize;
                into.lock().unwrap_or_else(|e| e.into_inner()).rate = kept_rate;
                move |mono: &[f32], _| {
                    let mut heard = into.lock().unwrap_or_else(|e| e.into_inner());
                    for &x in mono {
                        if heard.samples.len() >= limit {
                            break;
                        }
                        thinner.push(x, &mut |y| heard.samples.push(y));
                    }
                    heard.level = (mono.iter().map(|x| x * x).sum::<f32>() / mono.len().max(1) as f32).sqrt().min(1.0);
                }
            },
            move |problem| problems.lock().unwrap_or_else(|e| e.into_inner()).problem = Some(problem),
        )?;
        Ok(Self { heard, capture: Some(capture) })
    }

    /// Seconds heard so far and the loudness now (0 to 1).
    pub fn progress(&self) -> (f32, f32) {
        let heard = self.heard.lock().unwrap_or_else(|e| e.into_inner());
        (heard.samples.len() as f32 / heard.rate.max(1) as f32, heard.level)
    }

    /// Stops listening and gives the song, with the silence before and after it trimmed off (so the macro starts
    /// with the music, whenever "Listen" was pressed).
    pub fn finish(mut self) -> Result<(Vec<f32>, u32), String> {
        drop(self.capture.take());
        let mut heard = self.heard.lock().unwrap_or_else(|e| e.into_inner());
        let rate = heard.rate;
        if let Some(problem) = heard.problem.take() {
            if heard.samples.is_empty() {
                return Err(format!("Listening stopped: {problem}"));
            }
        }
        let samples = trim_silence(std::mem::take(&mut heard.samples), rate);
        if samples.len() < rate as usize * 10 {
            return Err("LightUsher heard less than ten seconds of music. Play the song from the start, then press Stop when it ends.".into());
        }
        Ok((samples, rate))
    }
}

/// The song without the quiet before it starts and after it ends: anything 30 dB below its loudest moments.
fn trim_silence(samples: Vec<f32>, rate: u32) -> Vec<f32> {
    let window = (rate as usize / 20).max(1); // 50 ms
    let energies: Vec<f32> = samples.chunks(window).map(|w| w.iter().map(|x| x * x).sum::<f32>() / w.len() as f32).collect();
    let mut sorted = energies.clone();
    sorted.sort_by(f32::total_cmp);
    let loud = sorted.get(sorted.len() * 95 / 100).copied().unwrap_or(0.0);
    let threshold = loud * 0.001;
    let (Some(first), Some(last)) = (energies.iter().position(|&e| e > threshold), energies.iter().rposition(|&e| e > threshold)) else {
        return samples;
    };
    let start = first * window;
    let end = ((last + 1) * window).min(samples.len());
    samples[start..end].to_vec()
}

// ---------------------------------------------------------------- listening

/// Tempo, beats and sections of a song.
pub fn analyse(samples: &[f32], rate: u32) -> Analysis {
    let hop = ((rate as f32 / FPS).round() as usize).max(1);
    let frames = samples.len() / hop;
    let seconds = samples.len() as f32 / rate as f32;
    // Loudness of each frame, and of each frame's sharp changes (the difference between samples stresses attacks).
    let mut loud = Vec::with_capacity(frames);
    let mut sharp = Vec::with_capacity(frames);
    let mut previous = 0.0f32;
    for frame in samples.chunks_exact(hop) {
        let (mut energy, mut change) = (0.0f32, 0.0f32);
        for &x in frame {
            energy += x * x;
            change += (x - previous) * (x - previous);
            previous = x;
        }
        loud.push(energy / hop as f32);
        sharp.push(change / hop as f32);
    }
    // Onsets: where the sharp loudness rises, in a log scale so quiet and loud passages count alike.
    let log: Vec<f32> = sharp.iter().map(|e| (e + 1e-10).ln()).collect();
    let mut onset: Vec<f32> = (0..frames).map(|i| if i == 0 { 0.0 } else { (log[i] - log[i - 1]).max(0.0) }).collect();
    let mean = onset.iter().sum::<f32>() / onset.len().max(1) as f32;
    for o in &mut onset {
        *o = (*o - mean).max(0.0);
    }
    let period = tempo(&onset);
    let beats = place_beats(&onset, period, seconds);
    let bpm = (60.0 * FPS / period * 10.0).round() / 10.0;
    let sections = sections(&loud, &beats, seconds);
    Analysis { seconds, bpm, beats, sections }
}

/// Frames a beat lasts: the strongest repeat of the onsets between 60 and 180 beats a minute, leaning towards 120.
fn tempo(onset: &[f32]) -> f32 {
    let (shortest, longest) = ((60.0 * FPS / 180.0) as usize, (60.0 * FPS / 60.0) as usize);
    let score = |lag: usize| -> f32 {
        if lag >= onset.len() {
            return 0.0;
        }
        let sum: f32 = onset.iter().zip(&onset[lag..]).map(|(a, b)| a * b).sum();
        sum / (onset.len() - lag) as f32
    };
    let mut best = (0.0f32, 60.0 * FPS / 120.0);
    for lag in shortest..=longest {
        // A gentle preference for ordinary church tempos, so half and double tempo lose to the one people clap to.
        let weight = (-0.5 * ((lag as f32 / 50.0).log2() / 0.9).powi(2)).exp();
        let s = score(lag) * weight;
        if s > best.0 {
            // Between frames: the top of a parabola through the neighbours.
            let (a, b, c) = (score(lag - 1), score(lag), score(lag + 1));
            let shift = if a - 2.0 * b + c < 0.0 { 0.5 * (a - c) / (a - 2.0 * b + c) } else { 0.0 };
            best = (s, lag as f32 + shift.clamp(-0.5, 0.5));
        }
    }
    best.1
}

/// Beat times: the grid of `period` frames whose offset lands on the most onset.
fn place_beats(onset: &[f32], period: f32, seconds: f32) -> Vec<f32> {
    let mut best = (f32::MIN, 0.0f32);
    let steps = period.ceil() as usize;
    for step in 0..steps {
        let offset = step as f32;
        let mut sum = 0.0;
        let mut at = offset;
        while (at as usize) < onset.len() {
            sum += onset[at as usize];
            at += period;
        }
        if sum > best.0 {
            best = (sum, offset);
        }
    }
    let mut beats = vec![];
    let mut at = best.1;
    while at / FPS < seconds {
        beats.push(at / FPS);
        at += period;
    }
    beats
}

/// Runs of bars (four beats) with the same loudness.
fn sections(loud: &[f32], beats: &[f32], seconds: f32) -> Vec<Section> {
    let bar_starts: Vec<f32> = beats.iter().step_by(4).copied().collect();
    if bar_starts.len() < 2 {
        return vec![Section { start: 0.0, end: seconds, level: Level::Medium }];
    }
    let decibels: Vec<f32> = bar_starts
        .iter()
        .enumerate()
        .map(|(i, &start)| {
            let end = bar_starts.get(i + 1).copied().unwrap_or(seconds);
            let (a, b) = ((start * FPS) as usize, ((end * FPS) as usize).min(loud.len()));
            let slice = &loud[a.min(b)..b];
            let mean = slice.iter().sum::<f32>() / slice.len().max(1) as f32;
            10.0 * (mean + 1e-10).log10()
        })
        .collect();
    // Thirds of the song's own range of loudness, unless it hardly changes (then it is all one, medium). The range is
    // taken between its quietest and loudest tenths, so a silent start or a fade-out does not stretch it.
    let mut sorted = decibels.clone();
    sorted.sort_by(f32::total_cmp);
    let at = |q: f32| sorted[((sorted.len() - 1) as f32 * q).round() as usize];
    let (bottom, top) = (at(0.1), at(0.9));
    let (low, high) = (bottom + (top - bottom) / 3.0, bottom + 2.0 * (top - bottom) / 3.0);
    let level = |db: f32| {
        if high - low < 2.0 {
            Level::Medium
        } else if db <= low {
            Level::Quiet
        } else if db >= high {
            Level::Loud
        } else {
            Level::Medium
        }
    };
    // Smooth: a bar takes the most common level of itself and its neighbours.
    let raw: Vec<Level> = decibels.iter().map(|&d| level(d)).collect();
    let mut levels: Vec<Level> = (0..raw.len())
        .map(|i| {
            let window = &raw[i.saturating_sub(1)..(i + 2).min(raw.len())];
            let count = |l: Level| window.iter().filter(|&&x| x == l).count();
            *[Level::Quiet, Level::Medium, Level::Loud].iter().max_by_key(|&&l| (count(l), l == raw[i])).unwrap_or(&raw[i])
        })
        .collect();
    // Runs shorter than MIN_BARS join the longer neighbour.
    loop {
        let runs = runs(&levels);
        let Some((index, &(start, length, _))) = runs.iter().enumerate().filter(|(_, r)| r.1 < MIN_BARS).min_by_key(|(_, r)| r.1)
        else {
            break;
        };
        if runs.len() == 1 {
            break;
        }
        let before = index.checked_sub(1).map(|i| runs[i]);
        let after = runs.get(index + 1).copied();
        let into = match (before, after) {
            (Some(b), Some(a)) => if b.1 >= a.1 { b.2 } else { a.2 },
            (Some(b), None) => b.2,
            (None, Some(a)) => a.2,
            (None, None) => break,
        };
        for l in &mut levels[start..start + length] {
            *l = into;
        }
    }
    runs(&levels)
        .into_iter()
        .map(|(start, length, level)| Section {
            start: if start == 0 { 0.0 } else { bar_starts[start] },
            end: bar_starts.get(start + length).copied().unwrap_or(seconds),
            level,
        })
        .collect()
}

/// (first bar, bars, level) for each run of equal levels.
fn runs(levels: &[Level]) -> Vec<(usize, usize, Level)> {
    let mut out: Vec<(usize, usize, Level)> = vec![];
    for (i, &l) in levels.iter().enumerate() {
        match out.last_mut() {
            Some(run) if run.2 == l => run.1 += 1,
            _ => out.push((i, 1, l)),
        }
    }
    out
}

// ---------------------------------------------------------------- the show

/// Scenes, effects, a group and a macro that follow the song, using only what the volunteer chose.
pub fn make(show: &Show, analysis: Analysis, choice: &Choice) -> Result<Made, String> {
    let lights: Vec<&crate::show::Fixture> =
        choice.lights.iter().filter_map(|id| show.fixtures.iter().find(|f| &f.id == id)).collect();
    if lights.is_empty() {
        return Err("Choose at least one light.".into());
    }
    let colors: Vec<color::Rgb> = choice.colors.iter().filter_map(|c| color::parse(c)).collect();
    if colors.is_empty() {
        return Err("Choose at least one colour.".into());
    }
    let name = {
        let n = choice.name.split_whitespace().collect::<Vec<_>>().join(" ");
        if n.is_empty() { "Song".to_owned() } else { n.chars().take(40).collect() }
    };
    let haze = match &choice.haze {
        Some(h) if h.amount > 0.0 => {
            let machine = show.fixtures.iter().find(|f| f.id == h.light).ok_or("The haze machine isn't in this show.")?;
            let profile = show.profile(&machine.profile).ok_or("The haze machine has no device type.")?;
            if !profile.channels.iter().any(|c| c.role == Role::Fog) {
                return Err(format!("{} has no channel marked Haze / fog (Devices).", machine.name));
            }
            Some((machine.id.clone(), profile, h.amount.clamp(0.0, 1.0)))
        }
        _ => None,
    };
    let lights: Vec<&crate::show::Fixture> = lights.into_iter().filter(|f| haze.as_ref().is_none_or(|h| h.0 != f.id)).collect();
    if lights.is_empty() {
        return Err("Choose at least one light besides the haze machine.".into());
    }
    let mut ids = Ids::new(show, &name);
    let group = Group { id: ids.next("lights"), name: format!("{name}: lights"), fixtures: lights.iter().map(|f| f.id.clone()).collect(), ..Default::default() };

    // Effects at the song's tempo, on the song's lights.
    let beat = 60.0 / analysis.bpm.max(1.0);
    let effects: Vec<Effect> = dedup(&choice.effects)
        .into_iter()
        .map(|kind| {
            let (beats, spread, depth) = match kind {
                EffectKind::Pulse => (2.0, 0.0, 0.6),
                EffectKind::Chase => (4.0, 1.0, 0.9),
                EffectKind::Rainbow => (32.0, 0.5, 1.0),
                EffectKind::Flicker => (4.0, 0.8, 0.4),
                EffectKind::Strobe => (0.5, 0.0, 1.0),
                EffectKind::Circle => (8.0, 0.5, 0.6),
            };
            Effect {
                id: ids.next(effect_word(kind)),
                name: format!("{name}: {}", effect_word(kind)),
                color: color::format(colors[0]),
                kind,
                target: Target::Group(group.id.clone()),
                // Strobe is kept at 10 flashes a second or slower by the engine as well.
                speed: (beats * beat).max(if kind == EffectKind::Strobe { 0.1 } else { 0.25 }),
                spread,
                depth,
                // They follow the tempo, which the macro sets to the song's; Tap on Live can nudge it.
                beats: Some(beats),
            }
        })
        .collect();

    // One look per section, and per phrase in a long section; equal looks share a scene.
    let mut scenes: Vec<Scene> = vec![];
    let mut keys: Vec<(Level, usize, Option<EffectKind>, bool)> = vec![];
    // The macro first sets the tempo to the song's, so the effects (which follow the tempo) keep time with it.
    // Its steps count in beats at that tempo, so the changes move with the band if the tempo follows them.
    let tempo = analysis.bpm.clamp(40.0, 240.0);
    let in_beats = |seconds: f32| Some((seconds.max(0.0) * tempo / 60.0 * 100.0).round() / 100.0);
    let mut steps: Vec<Step> = vec![Step { wait: 0.0, beats: None, action: Action::SetTempo { bpm: tempo } }];
    let mut last_start = 0.0f32;
    let mut look_number = 0usize;
    let bar = 4.0 * beat;
    for section in &analysis.sections {
        let mut start = section.start;
        while start < section.end - bar * 0.5 {
            let end = (start + PHRASE_BARS as f32 * bar).min(section.end);
            let end = if section.end - end < MIN_BARS as f32 * bar { section.end } else { end };
            let palette = look_number % colors.len();
            let effect = pick_effect(&effects, section.level, look_number);
            // Loud parts split the lights between two colours, when there are two.
            let split = section.level == Level::Loud && colors.len() > 1;
            let key = (section.level, palette, effect, split);
            let scene_index = match keys.iter().position(|k| *k == key) {
                Some(i) => i,
                None => {
                    let level = match section.level { Level::Quiet => 0.35, Level::Medium => 0.7, Level::Loud => 1.0 };
                    let mut look = Look::new();
                    for (n, light) in lights.iter().enumerate() {
                        let rgb = if split && n % 2 == 1 { colors[(palette + 1) % colors.len()] } else { colors[palette] };
                        if let Some(values) = light_values(show, light, rgb, level) {
                            look.insert(light.id.clone(), values);
                        }
                    }
                    // Haze: half in quiet parts, three quarters in medium ones, all of the chosen amount in loud ones.
                    if let Some((machine, profile, amount)) = &haze {
                        let share = match section.level { Level::Quiet => 0.5, Level::Medium => 0.75, Level::Loud => 1.0 };
                        let byte = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u8;
                        let mut values = Values::new();
                        for channel in profile.channels.iter().filter(|c| c.fine_of.is_none()) {
                            match channel.role {
                                Role::Fog => { values.insert(channel.name.clone(), byte(amount * share)); }
                                Role::Fan => { values.insert(channel.name.clone(), byte(0.4 + 0.6 * amount)); }
                                _ => {}
                            }
                        }
                        look.insert(machine.clone(), values);
                    }
                    let fade = match section.level { Level::Quiet => (2.0 * beat).min(3.0), Level::Medium => beat.min(1.0), Level::Loud => 0.1 };
                    let word = match section.level { Level::Quiet => "quiet", Level::Medium => "medium", Level::Loud => "loud" };
                    scenes.push(Scene {
                        id: ids.next(word),
                        name: format!("{name}: {word} {}", scenes.iter().filter(|s| s.name.contains(word)).count() + 1),
                        color: color::format(colors[palette]),
                        fade: round(fade),
                        fade_out: None,
                        solo: true,
                        presets: vec![],
                        effects: effect.and_then(|k| effects.iter().find(|e| e.kind == k)).map(|e| vec![e.id.clone()]).unwrap_or_default(),
                        look,
                    });
                    keys.push(key);
                    scenes.len() - 1
                }
            };
            let same_as_before = steps.iter().rev().find(|s| matches!(s.action, Action::FireScene { .. })).is_some_and(|s| matches!(&s.action, Action::FireScene { scene, .. } if *scene == scenes[scene_index].id));
            if !same_as_before {
                steps.push(Step { wait: round(start - last_start), beats: in_beats(start - last_start), action: Action::FireScene { scene: scenes[scene_index].id.clone(), fade: None } });
                last_start = start;
            }
            look_number += 1;
            start = end;
        }
    }
    if scenes.is_empty() {
        return Err("The song gave nothing to light.".into());
    }
    // At the end of the song the lights fade out.
    if let Some(Step { action: Action::FireScene { scene, .. }, .. }) = steps.iter().rev().find(|s| matches!(s.action, Action::FireScene { .. })) {
        let scene = scene.clone();
        steps.push(Step { wait: round(analysis.seconds - last_start), beats: in_beats(analysis.seconds - last_start), action: Action::ReleaseScene { scene, fade: Some(3.0) } });
    }
    let r#macro = Macro { id: ids.next("show"), name: format!("{name} (song)"), color: color::format(colors[0]), repeat: false, steps, song: true };
    Ok(Made { group, effects, scenes, r#macro, analysis })
}

fn round(seconds: f32) -> f32 {
    (seconds.max(0.0) * 100.0).round() / 100.0
}

fn dedup(kinds: &[EffectKind]) -> Vec<EffectKind> {
    let mut out = vec![];
    for &k in kinds {
        if !out.contains(&k) {
            out.push(k);
        }
    }
    out
}

fn effect_word(kind: EffectKind) -> &'static str {
    match kind {
        EffectKind::Rainbow => "rainbow",
        EffectKind::Chase => "chase",
        EffectKind::Pulse => "pulse",
        EffectKind::Flicker => "flicker",
        EffectKind::Strobe => "strobe",
        EffectKind::Circle => "circle",
    }
}

/// The effect for a look: gentle ones in quiet parts, lively ones in loud parts, strobe only in loud parts; the
/// chosen effects take turns. None when none of the chosen ones suits the part.
fn pick_effect(effects: &[Effect], level: Level, turn: usize) -> Option<EffectKind> {
    let suits = |k: EffectKind| match level {
        Level::Quiet => matches!(k, EffectKind::Pulse | EffectKind::Rainbow | EffectKind::Flicker),
        Level::Medium => !matches!(k, EffectKind::Strobe),
        Level::Loud => true,
    };
    let fitting: Vec<EffectKind> = effects.iter().map(|e| e.kind).filter(|&k| suits(k)).collect();
    if fitting.is_empty() {
        return None;
    }
    // Quiet parts are calmer: every other one has no effect at all.
    if level == Level::Quiet && turn % 2 == 1 {
        return None;
    }
    Some(fitting[turn % fitting.len()])
}

/// The channel values that give `light` this colour at this brightness (0 to 1). None for a light with neither.
pub(crate) fn light_values(show: &Show, light: &crate::show::Fixture, rgb: color::Rgb, level: f32) -> Option<Values> {
    let profile = show.profile(&light.profile)?;
    let roles: Vec<Role> = profile.channels.iter().map(|c| c.role).collect();
    let mut values = Values::new();
    let to_byte = |v: f32| v.round().clamp(0.0, 255.0) as u8;
    for (role, value) in color::mix(rgb, &roles) {
        for channel in profile.channels.iter().filter(|c| c.role == role && c.fine_of.is_none()) {
            values.insert(channel.name.clone(), to_byte(value));
        }
    }
    let dimmer = to_byte(level * 255.0);
    let mut has_dimmer = false;
    for channel in profile.channels.iter().filter(|c| c.role == Role::Dimmer && c.fine_of.is_none()) {
        values.insert(channel.name.clone(), dimmer);
        has_dimmer = true;
    }
    if !has_dimmer && profile.needs_virtual_dimmer() {
        values.insert(VIRTUAL_DIMMER.to_owned(), dimmer);
        has_dimmer = true;
    }
    (has_dimmer || !values.is_empty()).then_some(values)
}

/// Fresh ids for this song's parts, unique in the show.
struct Ids {
    taken: std::collections::HashSet<String>,
    stem: String,
}

impl Ids {
    fn new(show: &Show, name: &str) -> Self {
        let mut taken = std::collections::HashSet::new();
        taken.extend(show.fixtures.iter().map(|f| f.id.clone()));
        taken.extend(show.groups.iter().map(|g| g.id.clone()));
        taken.extend(show.presets.iter().map(|p| p.id.clone()));
        taken.extend(show.effects.iter().map(|e| e.id.clone()));
        taken.extend(show.scenes.iter().map(|s| s.id.clone()));
        taken.extend(show.macros.iter().map(|m| m.id.clone()));
        let slug: String = name
            .to_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect::<String>()
            .split('-')
            .filter(|w| !w.is_empty())
            .collect::<Vec<_>>()
            .join("-");
        let stem = if slug.is_empty() { "song".to_owned() } else { format!("song-{}", slug.chars().take(24).collect::<String>()) };
        Self { taken, stem }
    }

    fn next(&mut self, word: &str) -> String {
        (1..)
            .map(|n| format!("{}-{word}-{n}", self.stem))
            .find(|id| !self.taken.contains(id))
            .inspect(|id| {
                self.taken.insert(id.clone());
            })
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up song: a click track at `bpm`, quiet for `quiet` bars, then loud for `loud` bars, then quiet again.
    fn song(bpm: f32, quiet: usize, loud: usize, rate: u32) -> Vec<f32> {
        let beat = (rate as f32 * 60.0 / bpm) as usize;
        let bars = [(quiet, 0.05f32), (loud, 0.8), (quiet, 0.05)];
        let mut out = vec![];
        let mut seed = 1u32;
        for (count, gain) in bars {
            for _ in 0..count * 4 {
                for i in 0..beat {
                    seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    let noise = (seed >> 9) as f32 / (1u32 << 23) as f32 - 0.5;
                    // A short burst at each beat, over a steady hum.
                    let click = if i < rate as usize / 50 { noise * 2.0 } else { 0.0 };
                    let hum = (i as f32 * 0.05).sin() * 0.2;
                    out.push(gain * (click + hum));
                }
            }
        }
        out
    }

    /// `SONG=/path/to/song.mp3 cargo test --release --lib hear_a_real_song -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn hear_a_real_song() {
        let path = std::env::var("SONG").expect("set SONG to a song file");
        let started = std::time::Instant::now();
        let (samples, rate) = read(std::path::Path::new(&path)).unwrap();
        let read_in = started.elapsed();
        let analysis = analyse(&samples, rate);
        println!("{path}: {:.0} s at {rate} Hz, read in {read_in:.2?}, heard in {:.2?}", analysis.seconds, started.elapsed() - read_in);
        println!("  {} bpm, {} beats", analysis.bpm, analysis.beats.len());
        for s in &analysis.sections {
            println!("  {:>6.1}–{:>6.1} s  {:?}", s.start, s.end, s.level);
        }
        if std::env::var("DETAIL").is_ok() {
            // Loudness of each bar in dB, rounded, to see the song's range.
            let hop = (rate as f32 / FPS) as usize;
            let loud: Vec<f32> = samples.chunks_exact(hop).map(|f| f.iter().map(|x| x * x).sum::<f32>() / hop as f32).collect();
            let bars: Vec<i32> = analysis.beats.iter().step_by(4).collect::<Vec<_>>().windows(2).map(|w| {
                let (a, b) = ((w[0] * FPS) as usize, (w[1] * FPS) as usize);
                (10.0 * (loud[a..b].iter().sum::<f32>() / (b - a) as f32 + 1e-10).log10()).round() as i32
            }).collect();
            println!("  bar dB: {bars:?}");
        }
    }

    #[test]
    fn finds_the_tempo_of_a_click_track() {
        for bpm in [72.0, 100.0, 128.0, 150.0] {
            let found = analyse(&song(bpm, 8, 8, 22050), 22050).bpm;
            assert!((found - bpm).abs() < 1.5, "{bpm} bpm heard as {found}");
        }
    }

    #[test]
    fn quiet_and_loud_parts_become_sections() {
        let analysis = analyse(&song(120.0, 8, 12, 22050), 22050);
        let levels: Vec<Level> = analysis.sections.iter().map(|s| s.level).collect();
        assert_eq!(levels.first(), Some(&Level::Quiet), "{:?}", analysis.sections);
        assert!(levels.contains(&Level::Loud), "{:?}", analysis.sections);
        assert_eq!(levels.last(), Some(&Level::Quiet), "{:?}", analysis.sections);
        let loud = analysis.sections.iter().find(|s| s.level == Level::Loud).unwrap();
        // The loud part starts after 8 bars of 2 s.
        assert!((loud.start - 16.0).abs() < 2.1, "{:?}", analysis.sections);
    }

    #[test]
    fn the_show_uses_only_the_chosen_lights_colours_and_effects() {
        let show: Show = serde_json::from_str(include_str!("../../../examples/sample-service.json")).unwrap();
        let lights: Vec<String> = show.fixtures.iter().take(4).map(|f| f.id.clone()).collect();
        let choice = Choice {
            name: "Way Maker".into(),
            lights: lights.clone(),
            colors: vec!["#0040ff".into(), "#ffb020".into()],
            effects: vec![EffectKind::Pulse, EffectKind::Chase],
            haze: None,
        };
        let analysis = analyse(&song(120.0, 8, 12, 22050), 22050);
        let seconds = analysis.seconds;
        let made = make(&show, analysis, &choice).unwrap();
        assert_eq!(made.group.fixtures, lights);
        assert!(made.effects.iter().all(|e| matches!(e.kind, EffectKind::Pulse | EffectKind::Chase)));
        assert!(made.scenes.iter().all(|s| s.solo && s.look.keys().all(|k| lights.contains(k))));
        assert!(made.scenes.iter().any(|s| s.name.contains("quiet")) && made.scenes.iter().any(|s| s.name.contains("loud")));
        // The macro's waits add up to the song's length, and it ends by fading the last scene out.
        let total: f32 = made.r#macro.steps.iter().map(|s| s.wait).sum();
        assert!((total - seconds).abs() < 0.5, "{total} vs {seconds}");
        assert!(matches!(made.r#macro.steps.last().unwrap().action, Action::ReleaseScene { .. }));
        assert!(matches!(made.r#macro.steps[0].action, Action::SetTempo { bpm } if (bpm - 120.0).abs() < 2.0), "it starts at the song's tempo");
        assert!(made.effects.iter().all(|e| e.beats.is_some()), "its effects follow the tempo");
        assert!(made.r#macro.steps[1..].iter().all(|s| s.beats.is_some()), "its steps count in beats");
        let beats: f32 = made.r#macro.steps.iter().filter_map(|s| s.beats).sum();
        let bpm = match made.r#macro.steps[0].action { Action::SetTempo { bpm } => bpm, _ => unreachable!() };
        assert!((beats * 60.0 / bpm - seconds).abs() < 0.5, "{beats} beats at {bpm} is the song's length");
        // Every id is new in the show, and the result still makes a valid show.
        let mut with = show.clone();
        with.groups.push(made.group.clone());
        with.effects.extend(made.effects.clone());
        with.scenes.extend(made.scenes.clone());
        with.macros.push(made.r#macro.clone());
        assert!(with.tidy().is_ok());
        assert_eq!(with.scenes.len(), show.scenes.len() + made.scenes.len(), "tidy kept every new scene");
        assert_eq!(with.macros.last().unwrap().steps.len(), made.r#macro.steps.len(), "tidy kept every step");
    }

    #[test]
    fn a_haze_machine_rises_with_the_music() {
        let mut show: Show = serde_json::from_str(include_str!("../../../examples/sample-service.json")).unwrap();
        show.fixtures.push(crate::show::Fixture { id: "hazer".into(), name: "Hazer".into(), profile: "generic-hazer".into(), address: 500, ..Default::default() });
        let choice = Choice {
            name: "Haze test".into(),
            lights: vec![show.fixtures[0].id.clone(), "hazer".into()],
            colors: vec!["#ffffff".into()],
            haze: Some(Haze { light: "hazer".into(), amount: 0.8 }),
            ..Default::default()
        };
        let made = make(&show, analyse(&song(120.0, 8, 12, 22050), 22050), &choice).unwrap();
        assert_eq!(made.group.fixtures, vec![show.fixtures[0].id.clone()], "the machine is not one of the lights");
        let haze = |word: &str| made.scenes.iter().find(|s| s.name.contains(word)).unwrap().look["hazer"]["Haze"];
        assert_eq!(haze("loud"), 204);
        assert_eq!(haze("quiet"), 102);
        assert!(make(&show, analyse(&song(120.0, 4, 4, 22050), 22050), &Choice { haze: Some(Haze { light: show.fixtures[0].id.clone(), amount: 0.5 }), ..choice }).is_err(), "a light with no haze channel is refused");
    }

    #[test]
    fn silence_before_and_after_the_song_is_trimmed() {
        let rate = 22050;
        let mut samples = vec![0.0001f32; rate as usize * 3];
        samples.extend(song(120.0, 4, 4, rate));
        let music = samples.len() - rate as usize * 3;
        samples.extend(vec![0.0f32; rate as usize * 2]);
        let trimmed = trim_silence(samples, rate);
        assert!((trimmed.len() as i64 - music as i64).abs() < rate as i64 / 5, "{} vs {music}", trimmed.len());
    }

    #[test]
    fn nothing_is_made_without_lights_or_colours() {
        let show: Show = serde_json::from_str(include_str!("../../../examples/sample-service.json")).unwrap();
        let analysis = analyse(&song(120.0, 4, 4, 22050), 22050);
        assert!(make(&show, analysis.clone(), &Choice { colors: vec!["#ffffff".into()], ..Default::default() }).is_err());
        let light = show.fixtures[0].id.clone();
        assert!(make(&show, analysis, &Choice { lights: vec![light], colors: vec!["blue".into()], ..Default::default() }).is_err());
    }
}
