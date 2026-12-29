//! Sound coming in: a microphone, an audio interface, or Dante (23 Dec 2026). Dante needs nothing of its own here:
//! Audinate's Dante Virtual Soundcard (software) or a Dante AVIO USB adapter makes Dante channels appear on the Mac as
//! an ordinary sound input, often with many channels of which the sound team routes only a few (a stereo band mix).
//! So every input is mixed down to the channels that actually carry sound, ignoring the silent ones.
//!
//! The input runs on its own thread (the audio system's), never the DMX thread, and nothing it hears is written to
//! disk.
use std::sync::mpsc::{channel, Sender};
use std::thread::JoinHandle;

/// The Mac's sound inputs, the default one first.
pub fn inputs() -> Vec<String> {
    use cpal::traits::{DeviceTrait, HostTrait};
    let host = cpal::default_host();
    let default = host.default_input_device().and_then(|d| d.name().ok());
    let mut names: Vec<String> = host.input_devices().map(|devices| devices.filter_map(|d| d.name().ok()).collect()).unwrap_or_default();
    names.sort_by_key(|n| Some(n) != default.as_ref());
    names.dedup();
    names
}

/// Mixes interleaved channels down to one, using only the channels that carry sound: each channel's loudness is
/// followed over about a second, and those within 40 dB of the loudest are averaged. On a stereo microphone that is
/// both; on a 64-channel Dante Virtual Soundcard it is the two the band mix was routed to.
pub(crate) struct Mixer {
    loudness: Vec<f32>,
}

impl Mixer {
    pub(crate) fn new(channels: usize) -> Self {
        Self { loudness: vec![0.0; channels.max(1)] }
    }

    pub(crate) fn mix(&mut self, data: &[f32]) -> Vec<f32> {
        let channels = self.loudness.len();
        let frames = data.len() / channels;
        if frames == 0 {
            return vec![];
        }
        for (c, loudness) in self.loudness.iter_mut().enumerate() {
            let energy = data.iter().skip(c).step_by(channels).map(|x| x * x).sum::<f32>() / frames as f32;
            // Rises at once, falls over about a second, so a channel going quiet for a beat still counts.
            *loudness = if energy > *loudness { energy } else { *loudness * 0.95 + energy * 0.05 };
        }
        let loudest = self.loudness.iter().copied().fold(0.0f32, f32::max);
        let used: Vec<usize> = (0..channels).filter(|&c| self.loudness[c] >= loudest * 1e-4 && self.loudness[c] > 0.0).collect();
        if used.is_empty() {
            return vec![0.0; frames];
        }
        data.chunks(channels).map(|frame| used.iter().map(|&c| frame[c]).sum::<f32>() / used.len() as f32).collect()
    }

    /// How many channels carry sound now, for the window.
    pub(crate) fn used(&self) -> usize {
        let loudest = self.loudness.iter().copied().fold(0.0f32, f32::max);
        self.loudness.iter().filter(|&&l| l > 0.0 && l >= loudest * 1e-4).count()
    }
}

/// The rate songs are listened at: enough for beats and loudness, a quarter of the memory of a 96 kHz input.
pub const ANALYSIS_RATE: u32 = 22_050;

/// Averages every `factor` samples into one, so a fast input is listened to at about ANALYSIS_RATE (review 8: a 20-minute
/// song at 192 kHz would otherwise take nearly a gigabyte).
pub struct Thinner {
    pub factor: usize,
    sum: f32,
    count: usize,
}

impl Thinner {
    pub fn new(rate: u32) -> Self {
        Self { factor: (rate / ANALYSIS_RATE).max(1) as usize, sum: 0.0, count: 0 }
    }

    pub fn rate(&self, rate: u32) -> u32 {
        rate / self.factor as u32
    }

    pub fn push(&mut self, x: f32, out: &mut impl FnMut(f32)) {
        self.sum += x;
        self.count += 1;
        if self.count == self.factor {
            out(self.sum / self.factor as f32);
            self.sum = 0.0;
            self.count = 0;
        }
    }
}

/// Sound coming in from a named input (or the default one), handed on as mono to `on_sound`, until dropped.
pub(crate) struct Capture {
    pub(crate) channels: usize,
    stop: Sender<()>,
    thread: Option<JoinHandle<()>>,
}

impl Capture {
    /// `make` is given the input's sample rate before any sound comes, and returns what gets the sound: mono samples
    /// and how many channels carry sound. `on_error` gets a problem the input reported.
    pub(crate) fn start<F: FnMut(&[f32], usize) + Send + 'static>(
        input: Option<&str>,
        make: impl FnOnce(u32) -> F + Send + 'static,
        on_error: impl FnMut(String) + Send + 'static,
    ) -> Result<Self, String> {
        use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
        let (stop, stopped) = channel::<()>();
        let (ready, started) = channel::<Result<usize, String>>();
        let input = input.map(str::to_owned);
        let thread = std::thread::Builder::new()
            .name("sound-input".into())
            .spawn(move || {
                let host = cpal::default_host();
                let found = match &input {
                    Some(name) => host.input_devices().ok().and_then(|mut d| d.find(|d| d.name().ok().as_deref() == Some(name))),
                    None => host.default_input_device(),
                };
                let Some(device) = found else {
                    let _ = ready.send(Err("No sound input found. Connect a microphone, or choose another input.".into()));
                    return;
                };
                let config = match device.default_input_config() {
                    Ok(c) => c,
                    Err(e) => {
                        let _ = ready.send(Err(format!("The sound input can't be used: {e}")));
                        return;
                    }
                };
                let rate = config.sample_rate().0;
                let channels = usize::from(config.channels()).max(1);
                let mut mixer = Mixer::new(channels);
                let mut on_sound = make(rate);
                let mut on_error = on_error;
                let errors = move |e: cpal::StreamError| on_error(e.to_string());
                let stream = match config.sample_format() {
                    cpal::SampleFormat::F32 => device.build_input_stream(
                        &config.into(),
                        move |data: &[f32], _: &cpal::InputCallbackInfo| {
                            let mono = mixer.mix(data);
                            on_sound(&mono, mixer.used());
                        },
                        errors,
                        None,
                    ),
                    cpal::SampleFormat::I16 => device.build_input_stream(
                        &config.into(),
                        move |data: &[i16], _: &cpal::InputCallbackInfo| {
                            let floats: Vec<f32> = data.iter().map(|&v| f32::from(v) / 32768.0).collect();
                            let mono = mixer.mix(&floats);
                            on_sound(&mono, mixer.used());
                        },
                        errors,
                        None,
                    ),
                    cpal::SampleFormat::I32 => device.build_input_stream(
                        &config.into(),
                        move |data: &[i32], _: &cpal::InputCallbackInfo| {
                            let floats: Vec<f32> = data.iter().map(|&v| v as f32 / 2_147_483_648.0).collect();
                            let mono = mixer.mix(&floats);
                            on_sound(&mono, mixer.used());
                        },
                        errors,
                        None,
                    ),
                    other => {
                        let _ = ready.send(Err(format!("The sound input gives {other:?} samples, which LightUsher can't read.")));
                        return;
                    }
                };
                let stream = match stream {
                    Ok(s) if s.play().is_ok() => s,
                    _ => {
                        let _ = ready.send(Err("Couldn't start listening. If macOS asked, allow LightUsher to use the microphone (System Settings › Privacy & Security › Microphone).".into()));
                        return;
                    }
                };
                let _ = ready.send(Ok(channels));
                let _ = stopped.recv();
                // Stopped outright, not only let go of: with cpal 0.15 something of a named input stayed behind and kept listening.
                let _ = stream.pause();
                drop(stream);
            })
            .map_err(|e| e.to_string())?;
        let channels = started.recv().map_err(|_| "Listening stopped before it began.".to_owned())??;
        Ok(Self { channels, stop, thread: Some(thread) })
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The level of an input, for the chooser's meter: loudness now (0 to 1) and how many channels carry sound.
pub struct Meter {
    level: std::sync::Arc<std::sync::Mutex<(f32, usize)>>,
    /// The Mac's sound input, or a touch panel's ear (its chip id).
    capture: Result<Capture, String>,
}

impl Meter {
    pub fn start(input: Option<&str>) -> Result<Self, String> {
        if let Some(id) = crate::ear::panel_of(input) {
            crate::ear::start(id);
            return Ok(Self { level: Default::default(), capture: Err(id.to_owned()) });
        }
        let level = std::sync::Arc::new(std::sync::Mutex::new((0.0f32, 0usize)));
        let into = level.clone();
        let capture = Capture::start(
            input,
            move |_rate| {
                move |mono: &[f32], used| {
                    let rms = (mono.iter().map(|x| x * x).sum::<f32>() / mono.len().max(1) as f32).sqrt();
                    *into.lock().unwrap_or_else(|e| e.into_inner()) = (rms.min(1.0), used);
                }
            },
            |_| {},
        )?;
        Ok(Self { level, capture: Ok(capture) })
    }

    /// Loudness now (0 to 1), channels carrying sound, and all the input's channels (a panel: one, when it sends).
    pub fn level(&self) -> (f32, usize, usize) {
        match &self.capture {
            Ok(capture) => {
                let (level, used) = *self.level.lock().unwrap_or_else(|e| e.into_inner());
                (level, used, capture.channels)
            }
            Err(panel) => {
                let level = crate::ear::level(panel);
                (level.unwrap_or(0.0), usize::from(level.is_some()), 1)
            }
        }
    }
}

impl Drop for Meter {
    fn drop(&mut self) {
        if let Err(panel) = &self.capture {
            crate::ear::stop(panel);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;


    /// With a real sound input: `cargo test … --lib the_microphone_lets_go -- --ignored`. Until 0.90.0 the sound library held on to
    /// itself, and the microphone stayed on after Stop until LightUsher quit (Sam, 29 Dec 2026).
    #[test]
    #[ignore = "opens this Mac's microphone for a moment"]
    fn the_microphone_lets_go() {
        // By name, as the window asks for it: the default input, not named, was never affected.
        let name = inputs().into_iter().next().expect("a sound input");
        for input in [None, Some(name.as_str()), Some(name.as_str())] {
            let held = std::sync::Arc::new(());
            let (sound, errors) = (held.clone(), held.clone());
            let capture = Capture::start(input, move |_| move |_: &[f32], _| { let _ = &sound; }, move |_| { let _ = &errors; }).expect("a sound input");
            std::thread::sleep(std::time::Duration::from_millis(300));
            assert_eq!(std::sync::Arc::strong_count(&held), 3, "listening");
            drop(capture);
            assert_eq!(std::sync::Arc::strong_count(&held), 1, "something of {input:?} is left");
        }
        if let Ok(asks) = std::env::var("HOUSELIGHTS_WHO_LISTENS") {
            let said = std::process::Command::new(asks).output().unwrap();
            let said = String::from_utf8_lossy(&said.stdout).into_owned();
            assert!(!said.contains(&format!("pid {} ", std::process::id())), "macOS still sees this program listening: {said}");
        }
    }

    #[test]
    fn a_band_mix_on_two_of_sixty_four_channels_is_heard_at_full_level() {
        let mut mixer = Mixer::new(64);
        // Channels 3 and 4 carry a tone; the rest a tiny noise floor.
        let mut data = vec![0.0f32; 64 * 480];
        for (i, frame) in data.chunks_mut(64).enumerate() {
            let tone = (i as f32 * 0.1).sin() * 0.5;
            frame[2] = tone;
            frame[3] = tone;
            for (c, x) in frame.iter_mut().enumerate() {
                if c != 2 && c != 3 {
                    *x = if i % 2 == 0 { 1e-6 } else { -1e-6 };
                }
            }
        }
        let mono = mixer.mix(&data);
        assert_eq!(mixer.used(), 2);
        let peak = mono.iter().copied().fold(0.0f32, f32::max);
        assert!(peak > 0.45, "not watered down by the silent channels: {peak}");
    }

    #[test]
    fn a_stereo_microphone_uses_both_channels() {
        let mut mixer = Mixer::new(2);
        let data: Vec<f32> = (0..960).map(|i| ((i / 2) as f32 * 0.2).sin() * if i % 2 == 0 { 0.3 } else { 0.25 }).collect();
        mixer.mix(&data);
        assert_eq!(mixer.used(), 2);
        assert!(Mixer::new(4).mix(&[0.0; 40]).iter().all(|&x| x == 0.0), "silence stays silence");
    }
}
