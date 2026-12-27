//! MIDI input. CoreMIDI callbacks only update a bounded inbox; the MIDI worker dispatches actions.
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Condvar, Mutex, Weak};
use std::time::{Duration, Instant};

use core_foundation::runloop::{CFRunLoop, kCFRunLoopDefaultMode};
use coremidi::{Client, EventList, Properties, Protocol, Source, Sources};
use serde::Serialize;

use crate::Engine;
use crate::osc::Recorder;
use crate::show::{Action, MidiKind, Show};

pub const DESTINATION: &str = "LightUsher";
const DESTINATION_ID: &str = "destination";
const DUPLICATE_WINDOW: Duration = Duration::from_millis(50);
/// Without a message, the worker looks this often whether the settings or the devices changed.
const LOOK_EVERY: Duration = Duration::from_millis(500);

/// What came in, and a bell for the worker: it acts at once, and sleeps while nothing comes.
type Mailbox = Arc<(Mutex<Inbox>, Condvar)>;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MidiMessage {
    pub sequence: u64,
    pub kind: MidiKind,
    pub channel: u8,
    pub number: u8,
    pub value: u8,
    pub source: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MidiSource {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MidiState {
    pub enabled: bool,
    pub sources: Vec<MidiSource>,
    pub problem: Option<String>,
    pub last_message: Option<MidiMessage>,
}

// Bounded even if a controller sends faster than the worker can consume. CC levels are replaced,
// while rising edges are retained independently (including press/release within one worker tick).
struct Inbox {
    last: Option<MidiMessage>,
    levels: Vec<Option<MidiMessage>>,
    high: HashMap<(String, u8, u8), bool>,
    buttons: VecDeque<MidiMessage>,
    recent: VecDeque<(Instant, MidiKind, u8, u8, u8, String)>,
    off_sources: HashSet<String>,
}
struct Pending {
    message: MidiMessage,
    continuous: bool,
    button: bool,
}
impl Default for Inbox {
    fn default() -> Self {
        Self { last: None, levels: vec![None; 16 * 128], high: HashMap::new(), buttons: VecDeque::with_capacity(256), recent: VecDeque::new(), off_sources: HashSet::new() }
    }
}
impl Inbox {
    fn push(&mut self, message: MidiMessage) {
        self.push_at(message, Instant::now());
    }
    fn push_at(&mut self, mut message: MidiMessage, now: Instant) {
        if self.off_sources.contains(&message.source) {
            // Not heard, but a button's up or down still counts, so the first press after it is switched back on acts.
            if message.kind == MidiKind::Control {
                self.high.insert((message.source.clone(), message.channel, message.number), message.value > 64);
            }
            return;
        }
        message.sequence = self.last.as_ref().map_or(1, |m| m.sequence.wrapping_add(1));
        self.last = Some(message.clone());
        let pressed = if message.kind == MidiKind::Control {
            let index = usize::from(message.channel - 1) * 128 + usize::from(message.number);
            self.levels[index] = Some(message.clone());
            let high = message.value > 64;
            let old = self.high.insert((message.source.clone(), message.channel, message.number), high).unwrap_or(false);
            high && !old
        } else {
            message.value > 0
        };
        while self.recent.front().is_some_and(|(at, ..)| now.saturating_duration_since(*at) > DUPLICATE_WINDOW) {
            self.recent.pop_front();
        }
        let duplicate = pressed && self.recent.iter().any(|(_, kind, channel, number, value, source)|
            *kind == message.kind && *channel == message.channel && *number == message.number && *value == message.value && *source != message.source);
        if pressed && !duplicate {
            self.recent.push_back((now, message.kind, message.channel, message.number, message.value, message.source.clone()));
            if self.recent.len() > 256 { self.recent.pop_front(); }
        }
        if pressed && !duplicate && self.buttons.len() < 256 {
            self.buttons.push_back(message);
        }
    }
    fn drain(&mut self) -> Vec<Pending> {
        let mut pending: Vec<Pending> = self.levels.iter_mut().filter_map(Option::take)
            .map(|message| Pending { message, continuous: true, button: false }).collect();
        pending.extend(self.buttons.drain(..).map(|message| Pending { message, continuous: false, button: true }));
        // Age relative to the latest message also orders correctly when the sequence wraps.
        let latest = self.last.as_ref().map_or(0, |message| message.sequence);
        pending.sort_by_key(|item| std::cmp::Reverse(latest.wrapping_sub(item.message.sequence)));
        let mut ordered: Vec<Pending> = Vec::with_capacity(pending.len());
        for item in pending {
            if let Some(last) = ordered.last_mut()
                && last.message.sequence == item.message.sequence {
                last.continuous |= item.continuous;
                last.button |= item.button;
                continue;
            }
            ordered.push(item);
        }
        ordered
    }
    fn is_empty(&self) -> bool {
        self.buttons.is_empty() && self.levels.iter().all(Option::is_none)
    }
}

pub struct MidiInput {
    state: Arc<Mutex<MidiState>>,
    inbox: Mailbox,
}
impl MidiInput {
    pub fn start(engine: &Arc<Engine>, recorder: Recorder, name: String) -> std::io::Result<Self> {
        let state = Arc::new(Mutex::new(MidiState::default()));
        let inbox = Mailbox::default();
        std::thread::Builder::new().name("midi".into()).spawn({
            let (engine, state, inbox) = (Arc::downgrade(engine), state.clone(), inbox.clone());
            move || {
                if let Err(problem) = listen(&engine, &recorder, &state, &inbox, &name) {
                    lock(&state).problem = Some(problem);
                }
            }
        })?;
        Ok(Self { state, inbox })
    }
    pub fn state(&self) -> MidiState {
        let mut state = lock(&self.state).clone();
        state.last_message = lock(&self.inbox.0).last.clone();
        state
    }
}
fn lock<T>(value: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    value.lock().unwrap_or_else(|e| e.into_inner())
}

fn listen(engine: &Weak<Engine>, recorder: &Recorder, state: &Mutex<MidiState>, inbox: &Mailbox, name: &str) -> Result<(), String> {
    let failed = |what: &str, status: i32| format!("MIDI could not start ({what}, error {status})");
    let client = Client::new("LightUsher").map_err(|s| failed("client", s))?;
    let destination = client.virtual_destination_with_protocol(name, Protocol::Midi10, {
        let inbox = inbox.clone();
        move |events: &EventList| receive(&inbox, events, DESTINATION_ID)
    }).map_err(|s| failed("destination", s))?;
    let mut port = client.input_port_with_protocol("LightUsher in", Protocol::Midi10, {
        let inbox = inbox.clone();
        move |events: &EventList, source: &mut String| receive(&inbox, events, source)
    }).map_err(|s| failed("input", s))?;
    let mut connected = HashSet::new();
    let mut hands = HashSet::new();
    let mut discovery = Instant::now() - Duration::from_secs(2);
    loop {
        let Some(engine) = engine.upgrade() else { break };
        let show = engine.show();
        if discovery.elapsed() >= Duration::from_secs(2) {
            let mut names = vec![MidiSource { id: DESTINATION_ID.into(), name: format!("{DESTINATION} destination") }];
            let mut present = HashSet::new();
            hands.clear();
            for source in Sources {
                let name = source.display_name().unwrap_or_else(|| "MIDI".into());
                let Some(id) = source.unique_id() else { continue };
                present.insert(id);
                let source_id = format!("source:{id}");
                if pressed_by_hand(&source) { hands.insert(source_id.clone()); }
                if connected.contains(&id) || port.connect_source(&source, source_id.clone()).is_ok() {
                    connected.insert(id);
                    names.push(MidiSource { id: source_id, name });
                }
            }
            connected.retain(|id| present.contains(id));
            let mut current = lock(state);
            current.enabled = show.midi.enabled;
            current.sources = names;
            discovery = Instant::now();
        }
        let messages = {
            let mut input = lock(&inbox.0);
            input.off_sources = show.midi.off_sources.iter().cloned().collect();
            input.drain()
        };
        if show.midi.enabled {
            for pending in messages {
                if show.midi.off_sources.contains(&pending.message.source) { continue; }
                let actions = interpret_pending(&show, &pending);
                let by_hand = hands.contains(&pending.message.source);
                // The engine decides for itself, when it gets there; this is for the list.
                if !by_hand && engine.live().by_hand && !actions.is_empty() && !actions.iter().any(is_emergency) {
                    recorder.record("MIDI", describe(&pending.message), Err("Only by hand is on, so nothing was started".into()));
                } else if !actions.is_empty() {
                    let fold = crate::journal::fold_keys(&actions);
                    let result = actions.into_iter()
                        .try_for_each(|action| if by_hand || is_emergency(&action) { engine.perform(action) } else { engine.perform_unpressed(action) })
                        .map(|()| "Mapped MIDI action".into());
                    recorder.control("MIDI", describe(&pending.message), result, fold);
                } else if pending.button {
                    recorder.record("MIDI", describe(&pending.message), Err("No button mapping. Add it on the Remote screen".into()));
                }
            }
        }
        drop(engine);
        // CoreMIDI tells this thread through its run loop which devices came and went.
        unsafe { CFRunLoop::run_in_mode(kCFRunLoopDefaultMode, Duration::ZERO, false) };
        let input = lock(&inbox.0);
        if input.is_empty() {
            drop(inbox.1.wait_timeout(input, LOOK_EVERY));
        }
    }
    drop(destination);
    Ok(())
}
/// A keyboard or button box on USB or Bluetooth, by macOS's own drivers. Anything else may be a program such as ProPresenter:
/// on this Mac (no driver, or the IAC bus), over the network, or with a driver of its own.
fn pressed_by_hand(source: &Source) -> bool {
    source.get_property(&Properties::driver_owner()).is_ok_and(|driver: String| is_hardware(&driver))
}
fn is_hardware(driver: &str) -> bool {
    ["com.apple.AppleMIDIUSBDriver", "com.apple.AppleMIDIBluetoothDriver"].contains(&driver)
}
/// Done from anywhere, whatever is held.
fn is_emergency(action: &Action) -> bool {
    matches!(action, Action::Panic | Action::Blackout { .. })
}
fn describe(m: &MidiMessage) -> String {
    format!("MIDI {} {}, channel {}", if m.kind == MidiKind::Note { "note" } else { "control" }, m.number, m.channel)
}
fn receive((inbox, bell): &(Mutex<Inbox>, Condvar), events: &EventList, source: &str) {
    // Never wait on the engine in a CoreMIDI callback. The inbox lock is only ever held for a
    // moment, so waiting for it is safe, and a fader's last value is never lost.
    let mut inbox = lock(inbox);
    for packet in events.iter() {
        let words = packet.data();
        let mut i = 0;
        while i < words.len() {
            let word = words[i];
            if let Some(mut message) = decode(word) { message.source = source.into(); inbox.push(message); }
            // Skip whole UMP packets, so a payload word cannot masquerade as a note or CC.
            i += match word >> 28 { 3 | 4 | 8 | 9 | 10 => 2, 11 | 12 => 3, 5 | 13 | 14 | 15 => 4, _ => 1 };
        }
    }
    bell.notify_one();
}
fn decode(word: u32) -> Option<MidiMessage> {
    if word >> 28 != 2 { return None; }
    let status = (word >> 16) as u8;
    let kind = match status & 0xf0 { 0x90 | 0x80 => MidiKind::Note, 0xb0 => MidiKind::Control, _ => return None };
    Some(MidiMessage {
        sequence: 0, kind, channel: (status & 15) + 1, number: (word >> 8) as u8 & 127,
        value: if status & 0xf0 == 0x80 { 0 } else { word as u8 & 127 }, source: String::new(),
    })
}
fn interpret(show: &Show, message: &MidiMessage, continuous: bool) -> Vec<Action> {
    show.midi.mappings.iter().filter(|m| {
        m.kind == message.kind && m.note == message.number && m.channel.is_none_or(|c| c == message.channel)
    }).filter_map(|m| {
        let level_action = matches!(m.action, Action::SetMaster { .. } | Action::SetIntensity { .. } | Action::MoveFader { .. });
        if message.kind == MidiKind::Control {
            if level_action != continuous { return None; }
            let mut action = m.action.clone();
            match &mut action {
                Action::SetMaster { level, .. } | Action::SetIntensity { level, .. } | Action::MoveFader { level, .. } => *level = Some(f32::from(message.value) / 127.0),
                _ => {}
            }
            Some(action)
        } else if !continuous && message.value > 0 { Some(m.action.clone()) } else { None }
    }).collect()
}
fn interpret_pending(show: &Show, pending: &Pending) -> Vec<Action> {
    let mut actions = if pending.continuous { interpret(show, &pending.message, true) } else { Vec::new() };
    if pending.button { actions.extend(interpret(show, &pending.message, false)); }
    actions
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::show::{MidiMapping, Target};
    fn message(status: u8, number: u8, value: u8) -> MidiMessage {
        decode(0x2000_0000 | u32::from(status) << 16 | u32::from(number) << 8 | u32::from(value)).unwrap()
    }
    fn from(source: &str, status: u8, number: u8, value: u8) -> MidiMessage {
        MidiMessage { source: source.into(), ..message(status, number, value) }
    }
    fn presses(inbox: &mut Inbox) -> usize {
        inbox.drain().into_iter().filter(|p| p.button).count()
    }
    #[test]
    fn the_same_note_from_two_routes_acts_once() {
        let mut inbox = Inbox::default();
        let start = Instant::now();
        inbox.push_at(from("destination", 0x90, 3, 100), start);
        inbox.push_at(from("source:7", 0x90, 3, 100), start + Duration::from_millis(20));
        assert_eq!(presses(&mut inbox), 1, "ProPresenter on two routes: one press");
        inbox.push_at(from("source:7", 0x90, 3, 100), start + Duration::from_millis(200));
        inbox.push_at(from("destination", 0x90, 3, 100), start + Duration::from_millis(300));
        assert_eq!(presses(&mut inbox), 2, "100 ms or more apart: two presses");
        inbox.push_at(from("source:7", 0x90, 3, 100), start + Duration::from_millis(400));
        inbox.push_at(from("source:7", 0x90, 3, 100), start + Duration::from_millis(410));
        assert_eq!(presses(&mut inbox), 2, "the same source twice is two real presses");
    }
    #[test]
    fn a_program_is_no_hand() {
        assert!(is_hardware("com.apple.AppleMIDIUSBDriver") && is_hardware("com.apple.AppleMIDIBluetoothDriver"));
        assert!(!["", "com.apple.AppleMIDIIACDriver", "com.apple.AppleMIDINetworkDriver", "com.someone.virtual"].into_iter().any(is_hardware));
        assert!(is_emergency(&Action::Panic) && is_emergency(&Action::Blackout { on: None }) && !is_emergency(&Action::Go));
    }
    #[test]
    fn a_source_switched_off_is_not_heard() {
        let mut inbox = Inbox::default();
        inbox.off_sources.insert("source:9".into());
        inbox.push(from("source:9", 0x90, 3, 100));
        inbox.push(from("source:9", 0xb0, 7, 127));
        assert!(inbox.drain().is_empty() && inbox.last.is_none());
        inbox.push(from("destination", 0x90, 3, 100));
        assert_eq!(presses(&mut inbox), 1);
        // A CC button held down, switched off, let go while off, switched on and pressed again: that press acts.
        inbox.off_sources.clear();
        inbox.push(from("source:8", 0xb0, 9, 127));
        assert_eq!(presses(&mut inbox), 1);
        inbox.off_sources.insert("source:8".into());
        inbox.push(from("source:8", 0xb0, 9, 0));
        inbox.off_sources.clear();
        inbox.push(from("source:8", 0xb0, 9, 127));
        assert_eq!(presses(&mut inbox), 1);
        let show: Show = serde_json::from_str(r#"{"midi":{"enabled":true,"mappings":[]}}"#).unwrap();
        assert!(show.midi.off_sources.is_empty(), "older shows hear every source");
    }
    #[test]
    fn legacy_note_json_and_actions() {
        let mapping: MidiMapping = serde_json::from_str(r#"{"note":3,"channel":null,"action":{"do":"fireScene","scene":"w"}}"#).unwrap();
        assert_eq!(mapping.kind, MidiKind::Note);
        let mut show = Show::default();
        show.midi.mappings.push(mapping.clone());
        assert_eq!(interpret(&show, &message(0x96, 3, 100), false), vec![mapping.action]);
        assert!(interpret(&show, &message(0x90, 3, 0), false).is_empty());
        assert!(interpret(&show, &message(0x80, 3, 100), false).is_empty());
        assert!(interpret(&show, &message(0xb0, 3, 127), false).is_empty());
    }
    #[test]
    fn cc_levels_and_channel_matching() {
        for action in [Action::SetMaster { level: None, fade: 0.0 }, Action::SetIntensity { target: Target::Group("g".into()), level: None, fade: 0.0 }, Action::SetIntensity { target: Target::Fixture("f".into()), level: None, fade: 0.0 },
            Action::MoveFader { fader: "g".into(), level: None }] {
            let mut show = Show::default();
            show.midi.mappings.push(MidiMapping { kind: MidiKind::Control, note: 7, channel: Some(2), action: action.clone() });
            for value in [0, 64, 127] {
                let mut expected = action.clone();
                match &mut expected { Action::SetMaster { level, .. } | Action::SetIntensity { level, .. } | Action::MoveFader { level, .. } => *level = Some(f32::from(value) / 127.0), _ => unreachable!() }
                assert_eq!(interpret(&show, &message(0xb1, 7, value), true), vec![expected]);
            }
            assert!(interpret(&show, &message(0xb0, 7, 127), true).is_empty());
            assert!(interpret(&show, &message(0xb1, 7, 127), false).is_empty());
        }
    }
    #[test]
    fn coalesces_levels_but_keeps_press_edges() {
        let mut inbox = Inbox::default();
        for value in [0, 64, 65, 100, 127, 0, 127, 0] { inbox.push(message(0xb0, 7, value)); }
        inbox.push(message(0xb1, 7, 40));
        let pending = inbox.drain();
        assert_eq!(pending.iter().map(|p| (p.message.sequence, p.message.value, p.continuous, p.button)).collect::<Vec<_>>(),
            vec![(3, 65, false, true), (7, 127, false, true), (8, 0, true, false), (9, 40, true, false)]);
        assert!(inbox.drain().is_empty());
        assert_eq!(inbox.last.unwrap().sequence, 9);
    }
    #[test]
    fn interleaved_note_and_cc_keep_arrival_order() {
        let mut show = Show::default();
        let scene: MidiMapping = serde_json::from_str(r#"{"note":3,"channel":null,"action":{"do":"fireScene","scene":"s"}}"#).unwrap();
        let level = MidiMapping { kind: MidiKind::Control, note: 7, channel: None,
            action: Action::SetIntensity { target: Target::Fixture("f".into()), level: None, fade: 0.0 } };
        show.midi.mappings.extend([scene.clone(), level.clone()]);
        let mapped = |inbox: &mut Inbox| inbox.drain().iter().flat_map(|p| interpret_pending(&show, p)).collect::<Vec<_>>();
        let mut inbox = Inbox::default();
        inbox.push(message(0x90, 3, 127));
        inbox.push(message(0xb0, 7, 0));
        assert_eq!(mapped(&mut inbox), vec![scene.action.clone(), Action::SetIntensity {
            target: Target::Fixture("f".into()), level: Some(0.0), fade: 0.0 }]);
        inbox.push(message(0xb0, 7, 127));
        inbox.push(message(0x90, 3, 127));
        assert_eq!(mapped(&mut inbox), vec![Action::SetIntensity {
            target: Target::Fixture("f".into()), level: Some(1.0), fade: 0.0 }, scene.action]);
    }
    #[test]
    fn different_ccs_on_one_output_keep_arrival_order() {
        let mut show = Show::default();
        for number in [10, 2] {
            show.midi.mappings.push(MidiMapping { kind: MidiKind::Control, note: number, channel: None,
                action: Action::SetIntensity { target: Target::Fixture("f".into()), level: None, fade: 0.0 } });
        }
        let mut inbox = Inbox::default();
        inbox.push(message(0xb0, 10, 127));
        inbox.push(message(0xb0, 2, 0));
        assert_eq!(inbox.drain().iter().flat_map(|p| interpret_pending(&show, p)).collect::<Vec<_>>(),
            vec![Action::SetIntensity { target: Target::Fixture("f".into()), level: Some(1.0), fade: 0.0 },
                 Action::SetIntensity { target: Target::Fixture("f".into()), level: Some(0.0), fade: 0.0 }]);
    }
    #[test]
    fn final_cc_press_is_dispatched_once_and_inbox_stays_bounded() {
        let mut inbox = Inbox::default();
        for _ in 0..256 {
            inbox.push(message(0xb0, 7, 0));
            inbox.push(message(0xb0, 7, 127));
        }
        let pending = inbox.drain();
        assert_eq!(pending.iter().filter(|p| p.continuous).count(), 1);
        assert_eq!(pending.iter().filter(|p| p.button).count(), 256);
        assert_eq!(pending.len(), 256);
        assert!(pending.last().unwrap().continuous && pending.last().unwrap().button);
    }
    #[test]
    fn button_actions_and_bounded_inbox() {
        for action in [Action::Go, Action::Back, Action::Blackout { on: None }, Action::ToggleScene { scene: "s".into(), fade: None }] {
            let mut show = Show::default();
            show.midi.mappings.push(MidiMapping { kind: MidiKind::Control, note: 2, channel: None, action: action.clone() });
            assert_eq!(interpret(&show, &message(0xbf, 2, 127), false), vec![action]);
            assert!(interpret(&show, &message(0xbf, 2, 127), true).is_empty());
        }
        let mut inbox = Inbox::default();
        for _ in 0..1000 { inbox.push(message(0x90, 1, 127)); }
        assert_eq!(inbox.buttons.len(), 256);
        assert!(decode(0x4090_037f).is_none());
    }
}
