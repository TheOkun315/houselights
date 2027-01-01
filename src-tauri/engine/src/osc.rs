//! Remote control over OSC (UDP): the `osc` thread, and what each message means.
//!
//! Three kinds of address work:
//! * the user's own mappings;
//! * `/lightusher/...` commands (`/houselights/...`, from before the app was renamed, too);
//! * the other lighting app's addresses, so a panel made for it only needs the new port number.

use std::collections::VecDeque;
use std::net::{Ipv4Addr, UdpSocket};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rosc::{OscMessage, OscPacket, OscType};
use serde::Serialize;

use crate::Engine;
use crate::show::{Action, Argument, OscSettings, Show, Target};

const LOG_LENGTH: usize = 200;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum OscState {
    Off,
    Listening { port: u16 },
    Failed { port: u16, reason: String },
}

#[derive(Clone, Debug, Serialize)]
pub struct LogEntry {
    /// Counts up, so the screen can tell entries apart.
    pub id: u64,
    /// Milliseconds since 1970.
    pub time: u64,
    pub from: String,
    pub message: String,
    pub result: String,
    /// The message made something happen.
    pub ok: bool,
}

struct Shared {
    state: OscState,
    log: VecDeque<LogEntry>,
    /// The newest entry that changed the lights: it stays when the list is cleared.
    changed: Option<LogEntry>,
    count: u64,
}

pub struct OscServer {
    shared: Arc<Mutex<Shared>>,
}

impl OscServer {
    /// Listens until the engine is dropped, following the show's OSC settings as they change.
    pub fn start(engine: &Arc<Engine>) -> std::io::Result<Self> {
        let shared = Arc::new(Mutex::new(Shared { state: OscState::Off, log: VecDeque::new(), changed: None, count: 0 }));
        std::thread::Builder::new().name("osc".into()).spawn({
            let (engine, shared) = (Arc::downgrade(engine), shared.clone());
            move || listen(&engine, &shared)
        })?;
        Ok(Self { shared })
    }

    pub fn state(&self) -> OscState {
        lock(&self.shared).state.clone()
    }

    /// Newest first.
    pub fn log(&self) -> Vec<LogEntry> {
        lock(&self.shared).log.iter().cloned().collect()
    }

    pub fn clear_log(&self) {
        lock(&self.shared).log.clear();
    }

    /// What changed the lights last without a press on this Mac: a phone, a panel, a set time, ProPresenter, MIDI, OSC.
    pub fn last_change(&self) -> Option<LogEntry> {
        lock(&self.shared).changed.clone()
    }

    /// Lets other inputs, such as MIDI, write to the same list of incoming messages.
    pub fn recorder(&self) -> Recorder {
        Recorder(self.shared.clone())
    }
}

#[derive(Clone)]
pub struct Recorder(Arc<Mutex<Shared>>);

impl Recorder {
    pub fn record(&self, from: &str, message: String, result: Result<String, String>) {
        record(&self.0, from, message, result);
    }

    /// For what changes the lights when it works: Live says what did so last.
    /// What a fader or a button on a controller did; `fold` when it is a run of small steps (`journal::fold_keys`).
    pub fn control(&self, from: &str, message: String, result: Result<String, String>, fold: Option<String>) {
        enter(&self.0, from, message, result, true, fold);
    }

    pub fn change(&self, from: &str, message: String, result: Result<String, String>) {
        change(&self.0, from, message, result);
    }
}

fn lock(shared: &Mutex<Shared>) -> MutexGuard<'_, Shared> {
    shared.lock().unwrap_or_else(|e| e.into_inner())
}

/// The settings that need a new socket when they change.
fn endpoint(settings: &OscSettings) -> Option<(u16, bool)> {
    settings.enabled.then_some((settings.port, settings.network))
}

fn listen(engine: &Weak<Engine>, shared: &Mutex<Shared>) {
    let mut socket: Option<UdpSocket> = None;
    let mut bound = None;
    let mut buffer = [0; 65536];
    loop {
        let wanted = match engine.upgrade() {
            Some(engine) => endpoint(&engine.show().osc),
            None => return,
        };
        if wanted != bound || (wanted.is_some() && socket.is_none()) {
            // Close the old socket first: the port may be the same.
            drop(socket.take());
            bound = wanted;
            let state = match wanted {
                None => OscState::Off,
                Some((port, network)) => match bind(port, network) {
                    Ok(new) => {
                        socket = Some(new);
                        OscState::Listening { port }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => {
                        OscState::Failed { port, reason: "Another app is already using this port".into() }
                    }
                    Err(e) => OscState::Failed { port, reason: e.to_string() },
                },
            };
            lock(shared).state = state;
        }
        let Some(open) = &socket else {
            std::thread::sleep(Duration::from_millis(500));
            continue;
        };
        match open.recv_from(&mut buffer) {
            Ok((size, from)) => {
                let Some(engine) = engine.upgrade() else { return };
                match rosc::decoder::decode_udp(&buffer[..size]) {
                    Ok((_, packet)) => handle(packet, &from.to_string(), &engine, shared),
                    Err(_) => record(shared, &from.to_string(), format!("{size} bytes"), Err("Not an OSC message".into())),
                }
            }
            Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
            // Bind again on the next round.
            Err(_) => {
                socket = None;
                std::thread::sleep(Duration::from_millis(500));
            }
        }
    }
}

fn bind(port: u16, network: bool) -> std::io::Result<UdpSocket> {
    let host = if network { crate::network::everywhere() } else { Ipv4Addr::LOCALHOST };
    let socket = UdpSocket::bind((host, port))?;
    socket.set_read_timeout(Some(Duration::from_millis(250)))?;
    Ok(socket)
}

fn handle(packet: OscPacket, from: &str, engine: &Engine, shared: &Mutex<Shared>) {
    match packet {
        OscPacket::Bundle(bundle) => bundle.content.into_iter().for_each(|p| handle(p, from, engine, shared)),
        OscPacket::Message(message) => {
            let (mut acts, mut fold) = (false, None);
            let result = interpret(&message, &engine.show()).and_then(|(actions, summary)| {
                // Letting go of a button does nothing.
                acts = !actions.is_empty();
                fold = crate::journal::fold_keys(&actions);
                for action in actions { engine.perform(action)?; }
                Ok(summary)
            });
            let args: Vec<String> = message.args.iter().map(describe).collect();
            enter(shared, from, format!("{} {}", message.addr, args.join(" ")).trim().into(), result, acts, fold);
        }
    }
}

fn change(shared: &Mutex<Shared>, from: &str, message: String, result: Result<String, String>) {
    enter(shared, from, message, result, true, None);
}

fn record(shared: &Mutex<Shared>, from: &str, message: String, result: Result<String, String>) {
    enter(shared, from, message, result, false, None);
}

fn enter(shared: &Mutex<Shared>, from: &str, message: String, result: Result<String, String>, changes: bool, fold: Option<String>) {
    let time = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
    let ok = result.is_ok();
    // The service log keeps them past this list's length and past a restart.
    let said = match &result {
        Ok(done) if done.is_empty() || *done == message => String::new(),
        Ok(done) => format!(" ({done})"),
        Err(why) => format!(" REFUSED: {why}"),
    };
    let line = format!("{from}: {message}{said}");
    // A fader being moved sends many: the service log keeps the last.
    let group = || message.rsplit_once(' ').map(|(name, _)| name).filter(|name| name.ends_with(" fader"));
    let named = || ["Master ", HOUSE_LEVEL].into_iter().find(|fader| message.starts_with(fader)).or_else(group).filter(|_| message.ends_with('%')).map(Into::into);
    match fold.or_else(named) {
        Some(fader) => crate::journal::note_folded(line, format!("{from} {fader}")),
        None => crate::journal::note(line),
    }
    let mut shared = lock(shared);
    shared.count += 1;
    let entry = LogEntry {
        id: shared.count,
        time,
        from: from.into(),
        message,
        result: result.unwrap_or_else(|e| e),
        ok,
    };
    if changes && ok {
        shared.changed = Some(entry.clone());
    }
    shared.log.push_front(entry);
    shared.log.truncate(LOG_LENGTH);
}

fn describe(value: &OscType) -> String {
    match value {
        OscType::String(s) => format!("\"{s}\""),
        OscType::Bool(b) => b.to_string(),
        other => number(other).map_or_else(|| "?".into(), |n| n.to_string()),
    }
}

fn number(value: &OscType) -> Option<f32> {
    let n = match value {
        OscType::Int(i) => *i as f32,
        OscType::Long(i) => *i as f32,
        OscType::Float(f) => *f,
        OscType::Double(d) => *d as f32,
        OscType::Bool(b) => f32::from(u8::from(*b)),
        OscType::String(s) => s.trim().parse().ok()?,
        _ => return None,
    };
    n.is_finite().then_some(n)
}

type Meaning = Result<(Vec<Action>, String), String>;

/// Works out what a message should do, with a line for the log. `Err` explains why it does nothing.
fn interpret(message: &OscMessage, show: &Show) -> Meaning {
    let value = message.args.first().and_then(number);
    let mapped: Vec<_> = show.osc.mappings.iter().filter(|m| m.address == message.addr).collect();
    if !mapped.is_empty() {
        let mut actions = vec![];
        for mapping in mapped {
            if let Some(action) = with_value(&mapping.action, mapping.argument, value)? {
                actions.push(action);
            }
        }
        let summary = if actions.is_empty() { "Button released".into() } else { "Mapped".into() };
        return Ok((actions, summary));
    }
    let parts: Vec<&str> = message.addr.split('/').skip(1).collect();
    match parts.as_slice() {
        ["lightusher" | "houselights", rest @ ..] => own_address(rest, value, show),
        ["live", .., "cue", name, verb] => named_cue(name, verb, value, show),
        ["live", rest @ ..] if !rest.contains(&"frame") => cue_list_address(rest, show),
        ["output", "master"] => master(value),
        ["output" | "palette" | "live", ..] => Err("LightUsher does not support this OSC message".into()),
        _ => Err("Nothing is mapped to this address".into()),
    }
}

/// Combines a mapping's action with the number that came along.
fn with_value(action: &Action, argument: Argument, value: Option<f32>) -> Result<Option<Action>, String> {
    let mut action = action.clone();
    match &mut action {
        // Faders. 0 is a level here, not a released button.
        Action::SetMaster { level: level @ None, .. } | Action::SetIntensity { level: level @ None, .. } | Action::MoveFader { level: level @ None, .. } => {
            *level = Some(value.ok_or("This address needs a number from 0 to 1")?);
            return Ok(Some(action));
        }
        _ if argument == Argument::Button && value == Some(0.0) => return Ok(None),
        Action::FireScene { fade, .. } | Action::ReleaseScene { fade, .. } | Action::ToggleScene { fade, .. }
            if argument == Argument::Fade && value.is_some() => *fade = value,
        _ => {}
    }
    Ok(Some(action))
}

const HOUSE_LEVEL: &str = "House lights ";

/// What moving the house lights' fader is called in the lists. `None` when the show has no house lights.
pub(crate) fn house_level(level: f32, show: &Show) -> Option<String> {
    show.fixtures.iter().any(|f| f.house).then(|| format!("{HOUSE_LEVEL}{}%", (level.clamp(0.0, 1.0) * 100.0).round()))
}

fn master(value: Option<f32>) -> Meaning {
    let level = value.ok_or("Needs a number from 0 to 1")?.clamp(0.0, 1.0);
    let action = Action::SetMaster { level: Some(level), fade: 0.0 };
    Ok((vec![action], format!("Master {}%", (level * 100.0).round())))
}

fn own_address(parts: &[&str], value: Option<f32>, show: &Show) -> Meaning {
    let released = value == Some(0.0);
    let (action, summary) = match parts {
        ["master"] => return master(value),
        ["house"] => {
            let level = value.ok_or("Needs a number from 0 to 1")?.clamp(0.0, 1.0);
            let action = Action::SetIntensity { target: Target::House, level: Some(level), fade: 0.0 };
            let said = house_level(level, show).ok_or("No light in this show is marked as a house light")?;
            return Ok((vec![action], said));
        }
        ["blackout"] => {
            let on = value.map(|v| v > 0.0);
            let text = on.map_or("Blackout switched", |on| if on { "Blackout on" } else { "Blackout off" });
            (Action::Blackout { on }, text)
        }
        ["scene", name] => return named_cue(name, "activate", value, show),
        ["scene", name, verb] => return named_cue(name, verb, value, show),
        ["go" | "back" | "panic" | "safe"] | ["macro", _] if released => return Ok((vec![], "Button released".into())),
        ["go"] => (Action::Go, "Go"),
        ["back"] => (Action::Back, "Back"),
        ["panic"] => (Action::Panic, "Panic"),
        ["safe"] if show.safe_look.is_none() => return Err("No safe look is chosen on Live".into()),
        ["safe"] => (Action::SafeLook, "Safe look"),
        ["macro", name] => {
            let found: Vec<_> = show.macros.iter().filter(|m| matches(name, &m.name)).collect();
            let Some(first) = found.first() else { return Err(format!("No macro is called {name}")) };
            let actions = found.iter().map(|m| Action::RunMacro { r#macro: m.id.clone() }).collect();
            return Ok((actions, format!("Macro: {}", first.name)));
        }
        _ => return Err("Unknown LightUsher address".into()),
    };
    Ok((vec![action], summary.into()))
}

/// A cue in such an address is our scene. The page and frame do not matter, since we have neither.
fn named_cue(name: &str, verb: &str, value: Option<f32>, show: &Show) -> Meaning {
    let fade = value;
    let action = |scene: String| match verb {
        "activate" => Some(Action::FireScene { scene, fade }),
        "deactivate" => Some(Action::ReleaseScene { scene, fade }),
        "toggle" => Some(Action::ToggleScene { scene, fade }),
        _ => None,
    };
    let scenes: Vec<_> = show.scenes.iter().filter(|s| matches(name, &s.name)).collect();
    let actions: Vec<_> = scenes.iter().filter_map(|s| action(s.id.clone())).collect();
    if !actions.is_empty() {
        let names: Vec<_> = scenes.iter().map(|s| s.name.as_str()).collect();
        let what = match verb {
            "activate" => "Scene on",
            "deactivate" => "Scene off",
            _ => "Scene switched",
        };
        return Ok((actions, format!("{what}: {}", names.join(", "))));
    }
    if !scenes.is_empty() {
        return Err(format!("LightUsher cannot {verb} a scene"));
    }
    let macros: Vec<_> = show.macros.iter().filter(|m| matches(name, &m.name)).collect();
    if verb == "activate" && !macros.is_empty() {
        let actions = macros.iter().map(|m| Action::RunMacro { r#macro: m.id.clone() }).collect();
        return Ok((actions, format!("Macro: {}", macros[0].name)));
    }
    Err(format!("No scene is called {name}"))
}

fn cue_list_address(parts: &[&str], show: &Show) -> Meaning {
    let action = match parts.last() {
        Some(&"nextCue") => Action::Go,
        Some(&"previousCue") => Action::Back,
        Some(&"stop") => Action::StopCues,
        Some(&"start") => match show.cues.first() {
            Some(cue) => Action::GoToCue { cue: cue.id.clone() },
            None => return Err("The cue list is empty".into()),
        },
        _ => return Err("LightUsher does not support this OSC message".into()),
    };
    Ok((vec![action], "Cue list".into()))
}

/// Compares a name from an address with a real one. Addresses have `_` for spaces and `?` for
/// characters OSC reserves, and may use `*` and `?` as wildcards.
fn matches(pattern: &str, name: &str) -> bool {
    let name: Vec<char> = name.chars().map(|c| if c == ' ' { '_' } else { c }).collect();
    let pattern: Vec<char> = pattern.chars().map(|c| if c == ' ' { '_' } else { c }).collect();
    let (mut p, mut n) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    while n < name.len() {
        if p < pattern.len() && pattern[p] == '*' {
            star = Some((p, n));
            p += 1;
        } else if p < pattern.len() && (pattern[p] == '?' || pattern[p] == name[n]) {
            (p, n) = (p + 1, n + 1);
        } else if let Some((at, from)) = star {
            (p, n) = (at + 1, from + 1);
            star = Some((at, from + 1));
        } else {
            return false;
        }
    }
    pattern[p..].iter().all(|&c| c == '*')
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::show::{Fixture, Macro, Mapping, Scene};

    fn show() -> Show {
        let scene = |id: &str, name: &str| Scene { id: id.into(), name: name.into(), ..Default::default() };
        let map = |address: &str, argument, action| Mapping { address: address.into(), argument, action };
        let fire = Action::FireScene { scene: "w".into(), fade: None };
        Show {
            scenes: vec![scene("full", "House Full"), scene("half", "House 50"), scene("w", "Walk-in"), scene("p", "Praise/Worship")],
            macros: vec![Macro { id: "m".into(), name: "Opening".into(), ..Default::default() }],
            osc: OscSettings {
                mappings: vec![
                    map("/button", Argument::Button, fire.clone()),
                    map("/timed", Argument::Fade, fire),
                    map("/fader", Argument::Button, Action::SetMaster { level: None, fade: 0.0 }),
                ],
                ..Default::default()
            },
            ..Default::default()
        }
    }

    fn actions(address: &str, args: &[f32]) -> Result<Vec<Action>, String> {
        let args = args.iter().map(|&f| OscType::Float(f)).collect();
        interpret(&OscMessage { addr: address.into(), args }, &show()).map(|m| m.0)
    }

    fn fire(scene: &str, fade: Option<f32>) -> Action {
        Action::FireScene { scene: scene.into(), fade }
    }

    #[test]
    fn understands_every_message_the_separate_panel_sends() {
        assert_eq!(actions("/live/selected/cue/House_Full/activate", &[]), Ok(vec![fire("full", None)]));
        assert_eq!(actions("/live/selected/cue/Walk-in/activate", &[2.5]), Ok(vec![fire("w", Some(2.5))]));
        assert_eq!(
            actions("/live/selected/cue/House_50/deactivate", &[]),
            Ok(vec![Action::ReleaseScene { scene: "half".into(), fade: None }])
        );
        assert_eq!(actions("/output/master", &[0.0]), Ok(vec![Action::SetMaster { level: Some(0.0), fade: 0.0 }]));
        assert_eq!(actions("/live/Main/cue/Praise?Worship/activate", &[]), Ok(vec![fire("p", None)]));
        assert_eq!(actions("/live/*/cue/House*/deactivate", &[]).unwrap().len(), 2);
        assert_eq!(actions("/live/nextCue", &[]), Ok(vec![Action::Go]));
        assert!(actions("/live/selected/cue/Sermon/activate", &[]).unwrap_err().contains("Sermon"));
    }

    /// The other app's style of panel addresses (a space written as `_`) find the starter show's scenes by name.
    #[test]
    fn the_starter_show_answers_cue_style_names() {
        let show = Show::parse(include_str!("../../../examples/church-start.json")).unwrap();
        for cue in [
            "BLACK_OUT", "Walk_in", "Worship", "Worship_soft", "Prayer", "HOUSE_ON", "All_lights_slow", "Sermon", "Video",
            "Response", "Communion", "Solo_song",
        ] {
            let message = OscMessage { addr: format!("/live/selected/cue/{cue}/activate"), args: vec![] };
            let (actions, _) = interpret(&message, &show).unwrap();
            let wanted = cue.to_lowercase();
            let [Action::FireScene { scene, .. }] = &actions[..] else { panic!("{cue} did {actions:?}") };
            let name = &show.scenes.iter().find(|s| s.id == *scene).unwrap().name;
            assert_eq!(name.to_lowercase().replace(' ', "_"), wanted);
        }
    }

    #[test]
    fn mappings_use_the_number_as_told() {
        assert_eq!(actions("/button", &[1.0]), Ok(vec![fire("w", None)]));
        assert_eq!(actions("/button", &[]), Ok(vec![fire("w", None)]));
        assert_eq!(actions("/button", &[0.0]), Ok(vec![]));
        assert_eq!(actions("/timed", &[0.0]), Ok(vec![fire("w", Some(0.0))]));
        assert_eq!(actions("/fader", &[0.0]), Ok(vec![Action::SetMaster { level: Some(0.0), fade: 0.0 }]));
        assert!(actions("/fader", &[]).is_err());
        assert!(actions("/unknown", &[]).is_err());
    }

    #[test]
    fn own_addresses() {
        assert_eq!(actions("/houselights/scene/Walk-in", &[]), Ok(vec![fire("w", None)]));
        assert_eq!(actions("/lightusher/scene/Walk-in", &[]), Ok(vec![fire("w", None)]));
        assert!(actions("/lightusher/safe", &[]).is_err(), "none is chosen");
        assert_eq!(actions("/houselights/blackout", &[0.0]), Ok(vec![Action::Blackout { on: Some(false) }]));
        assert_eq!(actions("/houselights/blackout", &[]), Ok(vec![Action::Blackout { on: None }]));
        assert_eq!(actions("/houselights/panic", &[0.0]), Ok(vec![]));
        assert!(actions("/houselights/house", &[0.5]).unwrap_err().contains("house light"), "none in this show");
        assert_eq!(actions("/houselights/macro/Opening", &[]), Ok(vec![Action::RunMacro { r#macro: "m".into() }]));
        let mut show = show();
        show.fixtures = vec![Fixture { id: "h".into(), house: true, ..Default::default() }];
        let house = |args: Vec<OscType>| interpret(&OscMessage { addr: "/houselights/house".into(), args }, &show);
        let to = |level| Action::SetIntensity { target: Target::House, level: Some(level), fade: 0.0 };
        assert_eq!(house(vec![OscType::Float(0.4)]), Ok((vec![to(0.4)], "House lights 40%".into())));
        assert_eq!(house(vec![OscType::Int(7)]), Ok((vec![to(1.0)], "House lights 100%".into())));
        assert!(house(vec![]).is_err());
    }
}
