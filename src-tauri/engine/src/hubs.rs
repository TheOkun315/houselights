//! The building's ordinary lights: wall switches that speak Zigbee, reached through a hub (an ESP32-C5, `hub/`).
//!
//! A hub is set up once on USB and then hangs anywhere, on Wi-Fi: LightUsher finds it, proves the panel key to it, and says
//! the same lines as over USB (`hub/firmware/src/main.cpp` lists them). A hub on both is spoken to over USB.
//!
//! Kept apart from the show on purpose: names and rooms are in `building.json`, and no
//! scene, Blackout, Panic or macro knows of them, so a song can never put somebody in the dark in a restroom. Each hub has
//! a thread of its own; nothing here waits for the DMX thread, or the other way round.
//!
//! What a light shows is what the light itself said, never what was asked for.
//!
//! UNTESTED with a real hub or switch: tried with a stand-in that speaks the same lines.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpStream, UdpSocket};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

mod join;
mod times;

pub use join::join;
pub use times::{set_place, set_times, skip as skip_time, HubClock, Place, RoomTime, TIMES_PROGRAM};

/// How a hub introduces itself, every second: `HELLO:houselights-hub:<program>:<chip>:<main|extra>:<name>`.
pub(crate) const HUB_HELLO: &str = "HELLO:houselights-hub:";
const HUB_LOST: Duration = Duration::from_secs(10);
/// The hub shows whether LightUsher is there, from this.
const SAY_HELLO: Duration = Duration::from_secs(2);
/// Now and then the whole list again, in case a line was lost.
const ASK_LIGHTS: Duration = Duration::from_secs(30);
/// A light that has not done what was asked by then is not answering.
const ANSWER_WITHIN: Duration = Duration::from_secs(5);
/// By then another hub is asked too.
const ASK_TOO: Duration = Duration::from_millis(2500);
/// For so long a hub goes on trying what it was asked.
const STILL_TRYING: Duration = Duration::from_secs(20);
pub const PAIR_SECONDS: u64 = 120;
pub const NAME_LENGTH: usize = 40;
/// Hubs on Wi-Fi answer here, and say every few seconds over UDP that they are there.
const WIFI_PORT: u16 = 7703;
/// The hub program LightUsher carries. Must match VERSION in the hub's main.cpp (a test checks), and
/// hub/prebuilt/xiao-update.bin must be that build.
pub const HUB_PROGRAM: u32 = 24;
/// The first program that proves the key over Wi-Fi as it is done here.
const WIFI_PROGRAM: u32 = 4;
pub(crate) static UPDATE_XIAO: &[u8] = include_bytes!("../../../hub/prebuilt/xiao-update.bin");
pub(crate) static UPDATE_C6MINI: &[u8] = include_bytes!("../../../hub/prebuilt/c6mini-update.bin");
/// The program for the board that does the Wi-Fi of a hub of two boards. Must match VERSION in hub/front/src/main.cpp.
pub(crate) const FRONT_PROGRAM: u32 = 4;
pub(crate) static UPDATE_FRONT_ESP32: &[u8] = include_bytes!("../../../hub/prebuilt/front-esp32-update.bin");
pub(crate) static UPDATE_FRONT_C3: &[u8] = include_bytes!("../../../hub/prebuilt/front-c3-update.bin");
/// An updated hub is back on Wi-Fi well within this.
const BACK_AGAIN: Duration = Duration::from_secs(90);
/// In bytes.
const HUB_NAME_LENGTH: usize = 20;
/// A hub that did not answer is tried again after this.
const DIAL_AGAIN: Duration = Duration::from_secs(5);
/// A switch may take this long to say it is there after the time for adding ran out.
const JOIN_GRACE: Duration = Duration::from_secs(15);
/// The first program that has a door for Home Assistant.
const HOME_PROGRAM: u32 = 19;
/// The first program that gives a copy of its place, and takes one.
const PLACE_PROGRAM: u32 = 16;
/// A copy older than this is made anew.
const HUB_SAID: &str = "The hub said: ";
const COPY_AGAIN: u64 = 24 * 60 * 60;

/// What a church gave a light, kept in `building.json`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Given {
    name: String,
    room: String,
}

/// A hub that was put on Wi-Fi from here, and where it was last.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct KnownHub {
    name: String,
    address: String,
    /// The main hub, which has every light.
    main: bool,
}

/// All of `building.json`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    lights: BTreeMap<String, Given>,
    /// Touch panels that control one room instead of the show, by chip id in capitals.
    panels: BTreeMap<String, String>,
    /// Lights taken off the list. A hub that was away then, or that knows them from its own table, may still speak of them.
    removed: BTreeSet<String>,
    /// Lights named here that the main hub has not repeated yet: it was away, and its older name for them does not count.
    renamed: BTreeSet<String>,
    /// Hubs on Wi-Fi, by chip id.
    hubs: BTreeMap<String, KnownHub>,
    /// What the main hub does by itself every week.
    times: Vec<RoomTime>,
    /// Where the building is, for sunrise and sunset.
    place: Option<Place>,
    /// The town that was picked for it, as it was shown; empty when its coordinates were typed.
    place_name: String,
    /// Main hubs whose place another one has. One that comes back is made a repeater: two with one address are one too many.
    replaced: BTreeSet<String>,
    /// The moment (Unix seconds) whose set times were left out last, below zero when they come after all: for a hub that was away when it was said.
    skip: i64,
}

/// The main hub's place on its network, for the day it breaks: with it another hub becomes the main one, and no light has to be added again.
/// Sealed by the hub with the hubs' key, because the network's own key is in it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct PlaceCopy {
    hub: String,
    /// In Unix seconds.
    at: u64,
    /// The lights there were.
    lights: Vec<String>,
    parts: Vec<String>,
}

/// What a hub says of its Wi-Fi: `WIFI:<board>\t<state>\t<address>\t<signal>\t<network>`.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HubWifi {
    /// off, joining, on, no-network or wrong-password.
    pub state: String,
    pub address: String,
    pub signal: Option<i32>,
    pub network: String,
}

/// A hub that was put on Wi-Fi and is not there now.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct AwayHub {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hub {
    pub id: String,
    pub name: String,
    /// It started the network, so it is the one that lets new switches in.
    pub main: bool,
    pub program: String,
    /// Spoken to over USB, else over Wi-Fi.
    pub usb: bool,
    /// None for a program that knows no Wi-Fi.
    pub wifi: Option<HubWifi>,
    /// LightUsher has a newer program for its board, and it can take one over Wi-Fi.
    pub can_update: bool,
    /// How many lights joined through it, once it has said.
    pub lights: Option<usize>,
    /// Another board does its Wi-Fi.
    pub two_boards: bool,
    /// An extra hub that knows the lights: whether it is standing in for the main hub, which it does not hear. None for any other hub.
    pub stands_in: Option<bool>,
    /// An extra hub that never got onto the lights' network. (Programs before 20 do not say.)
    pub not_joined: bool,
    /// It can become the main hub of the building's network as it is, with every light.
    pub can_take_place: bool,
    /// It has lights, and none of them has answered it since it connected.
    pub unanswered: bool,
    #[serde(skip)]
    board: String,
    /// The program and the kind of the board that does its Wi-Fi.
    #[serde(skip)]
    front: Option<(u32, String)>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomLight {
    /// The switch's address and which of its buttons: `00158D0001A2B3C4:1`.
    pub id: String,
    pub name: String,
    pub room: String,
    /// What it last said. None before that, or while no hub reaches it.
    pub on: Option<bool>,
    /// Asked for something and it has not answered in time.
    pub silent: bool,
    /// Whether what switches it is there: a hub, or Home Assistant for its own lights.
    pub reached: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Building {
    /// How it goes with Home Assistant, and where it is.
    pub home_assistant: crate::ha::View,
    pub hubs: Vec<Hub>,
    /// Hubs on Wi-Fi that do not answer now.
    pub away: Vec<AwayHub>,
    /// Hubs on the network that can be added with the code on their screen.
    pub strangers: Vec<AwayHub>,
    pub lights: Vec<RoomLight>,
    /// The room each room panel controls, by chip id.
    pub panels: BTreeMap<String, String>,
    /// New switches can join right now.
    pub pairing: bool,
    pub times: Vec<RoomTime>,
    /// What the main hub says of them; None when it is not there or its program keeps no times yet.
    pub clock: Option<HubClock>,
    /// Where the building is, or the city of this Mac's time zone, once a time goes by the sun.
    pub place: Option<Place>,
    /// The town it is in, when that is known.
    pub place_name: String,
    pub place_guessed: bool,
    /// Today's sunrise and sunset there, in Unix seconds.
    pub sun: Option<[i64; 2]>,
}

struct Connected {
    device: String,
    hub: Hub,
    /// Lines on their way to it.
    out: Vec<String>,
    told: times::Told,
    /// The lights this extra hub was told of since it connected.
    told_lights: Option<String>,
    names: join::Names,
    /// When it was last asked for a copy of its place, and what came of it so far.
    copy_asked: Option<Instant>,
    copy: Vec<String>,
    /// Its last words that began with OK or ERR.
    answers: Vec<String>,
    /// A light has told it how it is.
    answered: bool,
}

#[derive(Default)]
struct Heard {
    on: Option<bool>,
    asked: Option<(bool, Instant)>,
    /// When another hub was asked too, because it did not answer through the main one.
    also: Option<Instant>,
}

#[derive(Default)]
struct State {
    file: Option<PathBuf>,
    kept: Kept,
    heard: BTreeMap<String, Heard>,
    hubs: Vec<Connected>,
    pairing_until: Option<Instant>,
    /// Where a hub says it is, from its call on the network. Not believed before it has proven the key.
    calling: BTreeMap<String, String>,
    /// When each hub was last tried; none while somebody is at it.
    dialled: BTreeMap<String, Option<Instant>>,
    copy: Option<PlaceCopy>,
    /// Hubs on the network that are not this LightUsher's.
    strangers: BTreeMap<String, join::Stranger>,
    /// Ones that were, and have another key now.
    refused: std::collections::BTreeSet<String>,
}

impl Connected {
    fn new(device: &str, hub: Hub) -> Self {
        Connected { device: device.into(), hub, out: vec![], told: times::Told::default(), told_lights: None, names: join::Names::default(), copy_asked: None, copy: vec![], answers: vec![], answered: false }
    }
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

struct Locked(MutexGuard<'static, Option<State>>);

impl std::ops::Deref for Locked {
    type Target = State;
    fn deref(&self) -> &State {
        self.0.as_ref().expect("made in state()")
    }
}

impl std::ops::DerefMut for Locked {
    fn deref_mut(&mut self) -> &mut State {
        self.0.as_mut().expect("made in state()")
    }
}

fn state() -> Locked {
    let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    state.get_or_insert_with(State::default);
    Locked(state)
}

/// Reads the names and rooms in this folder. A file that cannot be read is put aside, never written over.
pub fn use_folder(folder: &std::path::Path) {
    let file = folder.join("building.json");
    let kept = match std::fs::read_to_string(&file) {
        Ok(text) => serde_json::from_str(&text).unwrap_or_else(|_| {
            let _ = std::fs::rename(&file, folder.join("building (not readable).json"));
            Kept::default()
        }),
        Err(_) => Kept::default(),
    };
    let copy = std::fs::read_to_string(folder.join(COPY_FILE)).ok().and_then(|text| serde_json::from_str(&text).ok());
    let mut state = state();
    (state.file, state.kept, state.copy) = (Some(file), kept, copy);
    drop(state);
    crate::ha::use_folder(folder);
}

const COPY_FILE: &str = "main-hub-copy.json";

/// Saves what is there now. The state is free while the disk works, so a slow one holds up nobody who only wants to look;
/// saves take turns, each with the newest list, so an older one never ends up on top.
fn save(changed: Locked) -> Result<(), String> {
    static SAVING: Mutex<()> = Mutex::new(());
    drop(changed);
    let _turn = SAVING.lock().unwrap_or_else(|e| e.into_inner());
    let (file, kept) = {
        let state = state();
        (state.file.clone(), state.kept.clone())
    };
    let Some(file) = file else { return Ok(()) };
    let text = serde_json::to_string_pretty(&kept).map_err(|e| e.to_string())?;
    crate::store::write(&file, &text).map_err(|e| format!("The rooms could not be saved: {e}"))
}

pub fn building() -> Building {
    let home_assistant = crate::ha::view();
    let state = state();
    let theirs = crate::ha::states(state.kept.lights.keys().filter(|id| crate::ha::is_id(id)));
    let reached = !state.hubs.is_empty();
    let mut lights: Vec<RoomLight> = state
        .kept
        .lights
        .iter()
        .map(|(id, given)| {
            let of_ha = crate::ha::is_id(id);
            let reached = if of_ha { theirs.contains_key(id) } else { reached };
            let heard = state.heard.get(id).filter(|_| reached);
            let on = if of_ha { theirs.get(id).copied().flatten() } else { heard.and_then(|h| h.on) };
            let silent = heard.and_then(|h| h.asked).is_some_and(|(want, at)| on != Some(want) && at.elapsed() > ANSWER_WITHIN);
            RoomLight { id: id.clone(), name: given.name.clone(), room: given.room.clone(), on, silent, reached }
        })
        .collect();
    lights.sort_by(|a, b| (a.room.to_lowercase(), a.name.to_lowercase(), &a.id).cmp(&(b.room.to_lowercase(), b.name.to_lowercase(), &b.id)));
    let by_sun = state.kept.times.iter().any(|time| time.sun.is_some());
    let place = by_sun.then(|| state.kept.place.or_else(times::guess)).flatten();
    Building {
        home_assistant,
        place,
        place_name: if state.kept.place.is_some() { state.kept.place_name.clone() } else if by_sun { times::guess_name().to_owned() } else { String::new() },
        place_guessed: by_sun && state.kept.place.is_none(),
        sun: place.and_then(times::today),
        // One that has just been plugged in is there twice for a moment, over USB and still over Wi-Fi: the window takes each hub once.
        hubs: (state.hubs.iter().filter(|c| c.hub.usb || !state.hubs.iter().any(|other| other.hub.usb && other.hub.id == c.hub.id)))
            .map(|c| Hub { can_take_place: can_take_place(&state, &c.hub), unanswered: !c.answered && c.hub.lights.is_some_and(|lights| lights > 0), ..c.hub.clone() })
            .collect(),
        away: (state.kept.hubs.iter())
            .filter(|(id, _)| !state.hubs.iter().any(|c| c.hub.id == **id) && !state.strangers.contains_key(*id))
            .map(|(id, hub)| AwayHub { id: id.clone(), name: hub.name.clone() })
            .collect(),
        strangers: join::view(&state),
        lights,
        panels: state.kept.panels.clone(),
        times: state.kept.times.clone(),
        clock: times::clock(&state.hubs, &state.kept),
        pairing: reached && state.pairing_until.is_some_and(|until| until > Instant::now()),
    }
}

const NO_HUB: &str = "No building hub is connected";

/// Turns these lights on or off. A room may have lights of a hub and of Home Assistant: when one of the two is not reached, the other still does its part.
pub fn set(ids: &[String], on: bool) -> Result<(), String> {
    let mut state = state();
    let (theirs, ours): (Vec<_>, Vec<_>) = ids.iter().filter(|id| state.kept.lights.contains_key(*id)).cloned().partition(|id| crate::ha::is_id(id));
    let no_hub = state.hubs.is_empty() && ids.iter().any(|id| is_light_id(id));
    if !no_hub && !ours.is_empty() {
        // One hub is enough, and two would only crowd the air. The main one let the lights in, so it is the surest to know them; without
        // it, one that stands in.
        let at = state.hubs.iter().position(|c| c.hub.main).or_else(|| state.hubs.iter().position(|c| c.hub.stands_in.is_some())).unwrap_or(0);
        for id in &ours {
            let heard = state.heard.entry(id.clone()).or_default();
            heard.asked = Some((on, Instant::now()));
            // Another hub that was asked just now may still be trying the opposite.
            let both = heard.also.is_some_and(|at| at.elapsed() < STILL_TRYING);
            if both {
                heard.also = Some(Instant::now());
            }
            for (i, hub) in state.hubs.iter_mut().enumerate() {
                if i == at || (both && hub.hub.stands_in.is_some()) {
                    hub.out.push(format!("SET:{id}:{}\n", if on { "on" } else { "off" }));
                }
            }
        }
    }
    if theirs.is_empty() {
        return if no_hub { Err(NO_HUB.into()) } else { Ok(()) };
    }
    let count = theirs.len();
    let sent = crate::ha::set(theirs, on);
    for id in sent.iter().flatten() {
        state.heard.entry(id.clone()).or_default().asked = Some((on, Instant::now()));
    }
    match sent {
        Err(e) if ours.is_empty() => Err(e),
        Ok(sent) if !no_hub && sent.len() == count => Ok(()),
        _ => Err("Not every light was reached. The others were switched".into()),
    }
}

pub(crate) fn ha_selected(id: &str) -> bool {
    crate::ha::is_id(id) && state().kept.lights.contains_key(id)
}

pub(crate) fn ha_add(lights: &[crate::ha::Light]) -> Result<(), String> {
    let mut state = state();
    let mut kept = state.kept.clone();
    for light in lights {
        kept.lights.entry(light.id.clone()).or_insert_with(|| Given { name: light.name.clone(), room: String::new() });
    }
    if kept.lights.keys().filter(|id| crate::ha::is_id(id)).count() > crate::ha::MAX_SELECTED {
        return Err("LightUsher takes at most 128 lights from Home Assistant".into());
    }
    state.kept = kept;
    save(state)
}

/// Lets new switches in for two minutes, or stops that.
pub fn pair(on: bool) -> Result<(), String> {
    let mut state = state();
    let Some(main) = state.hubs.iter_mut().find(|c| c.hub.main) else {
        return Err(if state.hubs.is_empty() { NO_HUB } else { "Only the main hub can add switches, and it is not connected" }.into());
    };
    main.out.push(format!("PAIR:{}\n", if on { PAIR_SECONDS } else { 0 }));
    state.pairing_until = on.then(|| Instant::now() + Duration::from_secs(PAIR_SECONDS));
    Ok(())
}

/// Gives a light a name or a room; None leaves that one as it is.
pub fn describe(id: &str, name: Option<&str>, room: Option<&str>) -> Result<(), String> {
    let mut state = state();
    if !call(&mut state, id, name, room) {
        return Err("That light is not there any more".into());
    }
    if is_light_id(id) {
        state.kept.renamed.insert(id.into());
    }
    save(state)
}

/// Names the light, and takes along what goes by its room. False when it is not there.
fn call(state: &mut State, id: &str, name: Option<&str>, room: Option<&str>) -> bool {
    let tidy = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(NAME_LENGTH).collect::<String>();
    let Some(given) = state.kept.lights.get_mut(id) else { return false };
    if let Some(name) = name {
        given.name = tidy(name);
    }
    if let Some(room) = room {
        let room = tidy(room);
        let old = std::mem::replace(&mut given.room, room.clone());
        // The last light has left a room: it was given another name, so its panels and set times go along.
        if !state.kept.lights.values().any(|light| light.room == old) {
            state.kept.panels.values_mut().filter(|there| **there == old).for_each(|there| *there = room.clone());
            state.kept.times.iter_mut().filter(|time| time.room.as_ref() == Some(&old)).for_each(|time| time.room = Some(room.clone()));
        }
    }
    true
}

/// Makes the touch panel with this chip id control one room, or the show again (None).
pub fn set_panel_room(chip: &str, room: Option<&str>) -> Result<(), String> {
    if chip.is_empty() {
        return Err("This panel has not said its ID yet".into());
    }
    let mut state = state();
    match room {
        Some(room) => state.kept.panels.insert(chip.to_uppercase(), room.into()),
        None => state.kept.panels.remove(&chip.to_uppercase()),
    };
    save(state)
}

/// The room this panel controls, when it is a room panel.
pub(crate) fn room_of(chip: &str) -> Option<String> {
    state().kept.panels.get(&chip.to_uppercase()).cloned()
}

/// Where the main hub is on the network, for room panels to ask while LightUsher is closed.
pub(crate) fn main_address() -> Option<String> {
    let state = state();
    let main = state.hubs.iter().find(|h| h.hub.main).map(|h| &h.hub);
    let said = main.and_then(|hub| hub.wifi.as_ref()).map(|wifi| wifi.address.clone());
    let kept = || main.map_or_else(|| state.kept.hubs.values().find(|known| known.main), |hub| state.kept.hubs.get(&hub.id)).map(|known| known.address.clone());
    let address = said.filter(|a| !a.is_empty()).or_else(kept)?;
    // Tests put a port behind it, which panels do not know.
    address.parse::<std::net::Ipv4Addr>().ok().map(|ip| ip.to_string())
}

/// Whether any panel is a room panel: only then does one have to say who it is before it gets buttons.
pub(crate) fn any_room_panel() -> bool {
    !state().kept.panels.is_empty()
}

/// Takes a light off the list, here and on the hub. A switch that is still in the network can be added again.
pub fn forget(id: &str) -> Result<(), String> {
    let mut state = state();
    state.kept.lights.remove(id);
    state.heard.remove(id);
    if is_light_id(id) {
        state.kept.removed.insert(id.into());
        state.hubs.iter_mut().for_each(|c| c.out.push(format!("FORGET:{id}\n")));
    }
    save(state)
}

/// The connected hub with this chip id.
fn hub_here<'a>(state: &'a mut State, id: &str) -> Result<&'a mut Connected, String> {
    state.hubs.iter_mut().find(|c| c.hub.id == id).ok_or_else(|| NOT_CONNECTED.into())
}

const NOT_CONNECTED: &str = "That hub is not connected";

/// Puts the hub on USB on this Wi-Fi network, with the key that lets LightUsher in there; an empty network turns its Wi-Fi
/// off again.
pub fn set_wifi(id: &str, network: &str, password: &str) -> Result<(), String> {
    if [network, password].iter().any(|f| f.contains(['\t', '\n', '\r'])) {
        return Err("The network name and password cannot contain tabs or line breaks".into());
    }
    if network.len() > 32 {
        return Err("The network's name must be 1 to 32 bytes".into());
    }
    if !network.is_empty() && !password.is_empty() && !(8..=63).contains(&password.len()) {
        return Err("A Wi-Fi password is 8 to 63 characters (or empty for an open network)".into());
    }
    let key = key().ok_or("LightUsher has no key for its hubs")?;
    let mut state = state();
    let connected = hub_here(&mut state, id)?;
    if !connected.hub.usb {
        return Err("Plug the hub into this Mac to change its Wi-Fi".into());
    }
    if connected.hub.program.parse::<u32>().unwrap_or(0) < WIFI_PROGRAM {
        return Err("This hub's program is too old for Wi-Fi".into());
    }
    connected.out.push(format!("NET:{network}\t{password}\t{key}\n"));
    connected.copy_asked = None; // it has the key now, to seal it with
    let name = connected.hub.name.clone();
    if network.is_empty() {
        state.kept.hubs.remove(id);
    } else {
        state.kept.hubs.insert(id.into(), KnownHub { name, ..KnownHub::default() });
    }
    save(state)
}

/// Gives a hub the name on its screen.
pub fn name_hub(id: &str, name: &str) -> Result<(), String> {
    let mut name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    // The hub counts bytes, and must not cut a letter in half.
    while name.len() > HUB_NAME_LENGTH {
        name.pop();
    }
    if name.is_empty() {
        return Err("A hub needs a name".into());
    }
    let mut state = state();
    hub_here(&mut state, id)?.out.push(format!("NAME:{name}\n"));
    if let Some(known) = state.kept.hubs.get_mut(id) {
        known.name = name;
    }
    save(state)
}

/// Makes a hub the one that starts the building's network, or a helper that joins it. It forgets its own network either way, so
/// a main hub with lights is only made a helper when another main hub is there to join.
pub fn set_main(id: &str, main: bool) -> Result<(), String> {
    let mut state = state();
    if hub_here(&mut state, id)?.hub.main == main {
        return Ok(());
    }
    // Not known yet counts as yes.
    if !main && hub_here(&mut state, id)?.hub.lights != Some(0) {
        return Err("This hub has lights, which it would forget. Remove them first, or make the other hub the repeater.".into());
    }
    // Unplugged for a moment is not gone: it would come back to a building split in two.
    let gone = |hub: &str| hub != id && !state.hubs.iter().any(|c| c.hub.id == hub);
    if let Some((_, known)) = state.kept.hubs.iter().find(|(hub, known)| main && known.main && gone(hub)) {
        return Err(format!("The main hub is {}, which does not answer. Plug it in again. If it is broken, take it off the list first: another main hub starts a new network, and every switch and bulb has to be added again", known.name));
    }
    let other = state.hubs.iter_mut().find(|c| c.hub.main && c.hub.id != id);
    match (main, other) {
        (true, Some(other)) => return Err(format!("{} is the main hub already, and a building has one", other.hub.name)),
        (false, None) => return Err("A repeater needs a main hub to join: connect that one first".into()),
        (false, Some(other)) => {
            other.out.push(format!("PAIR:{PAIR_SECONDS}\n"));
            state.pairing_until = Some(Instant::now() + Duration::from_secs(PAIR_SECONDS));
        }
        (true, None) => {}
    }
    hub_here(&mut state, id)?.out.push(format!("MAIN:{}\n", u8::from(main)));
    Ok(())
}

/// The other hubs that are the main one too, as far as is known: here, or away and on the list. A building has one (1 Jan 2027: two, and no way
/// to choose).
fn rivals(state: &State, id: &str) -> Vec<String> {
    let here = state.hubs.iter().filter(|c| c.hub.main).map(|c| &c.hub.id);
    let away = state.kept.hubs.iter().filter(|(hub, known)| known.main && !state.hubs.iter().any(|c| c.hub.id == **hub)).map(|(hub, _)| hub);
    let mut all: Vec<String> = here.chain(away).filter(|hub| *hub != id && !state.kept.replaced.contains(*hub)).cloned().collect();
    all.sort();
    all.dedup();
    all
}

/// Whether this hub could be the main one with the copy there is: a repeater, or a new board without lights. Or one of two main hubs with lights:
/// then it stays what it is, and the other one steps down.
fn can_take_place(state: &State, hub: &Hub) -> bool {
    if hub.main && hub.lights.is_some_and(|lights| lights > 0) {
        return gives_place(hub) && !rivals(state, &hub.id).is_empty();
    }
    let copy = state.copy.as_ref().filter(|copy| copy.hub != hub.id && !copy.parts.is_empty());
    copy.is_some() && gives_place(hub) && (!hub.main || hub.lights == Some(0)) && (hub.usb || on_wifi(hub))
}

fn gives_place(hub: &Hub) -> bool {
    hub.program.parse::<u32>().is_ok_and(|p| p >= PLACE_PROGRAM)
}

/// Tells this hub something and waits until it says `done`.
fn tell(id: &str, line: String, done: &str) -> Result<(), String> {
    {
        let mut state = state();
        let hub = hub_here(&mut state, id)?;
        hub.answers.clear();
        hub.out.push(line);
    }
    let started = Instant::now();
    while started.elapsed() < ANSWER_WITHIN {
        std::thread::sleep(Duration::from_millis(10));
        let mut state = state();
        let hub = hub_here(&mut state, id)?;
        if hub.answers.iter().any(|answer| answer.starts_with(done)) {
            return Ok(());
        }
        if let Some(why) = hub.answers.iter().find_map(|answer| answer.strip_prefix("ERR:")) {
            return Err(format!("{HUB_SAID}{why}"));
        }
    }
    Err("The hub did not answer".into())
}

/// Makes this hub the main one of the building's network as it is, in the place of the hub the copy is from. That one becomes a repeater, now or
/// when it is seen again. Takes a few seconds; until the last step nothing has changed.
pub fn take_place(id: &str) -> Result<(), String> {
    static TAKING: Mutex<()> = Mutex::new(());
    let _turn = TAKING.lock().unwrap_or_else(|e| e.into_inner());
    if state().hubs.iter().any(|c| c.hub.id == id && c.hub.main && c.hub.lights.is_some_and(|lights| lights > 0)) {
        return stay_main(id);
    }
    // From a main hub that still answers, one of this moment.
    let old = {
        let mut state = state();
        let hub = hub_here(&mut state, id)?.hub.clone();
        if !can_take_place(&state, &hub) {
            return Err("There is no copy of the main hub for this one yet".into());
        }
        let mut old = state.copy.as_ref().map(|copy| copy.hub.clone()).unwrap_or_default();
        // The copy may still be from the main hub before this one: what counts is the one that has the lights now.
        let is_main = |c: &Connected| c.hub.main && c.hub.id != id && gives_place(&c.hub);
        if !state.hubs.iter().any(|c| c.hub.id == old && is_main(c)) {
            if let Some(main) = state.hubs.iter().find(|c| is_main(c) && c.hub.lights.is_some_and(|lights| lights > 0)) {
                old = main.hub.id.clone();
            }
        }
        if let Some(main) = state.hubs.iter_mut().find(|c| c.hub.id == old && is_main(c)) {
            ask_copy(main);
        }
        old
    };
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(8) && state().hubs.iter().any(|c| c.hub.id == old && c.copy_asked.is_some_and(|at| at >= started - Duration::from_secs(1)) && !c.copy_done()) {
        std::thread::sleep(Duration::from_millis(50));
    }
    let parts = state().copy.as_ref().filter(|copy| copy.hub == old).map(|copy| copy.parts.clone()).unwrap_or_default();
    if parts.is_empty() {
        return Err("The main hub did not send its copy. Try again in a moment".into());
    }
    for (n, part) in parts.iter().enumerate() {
        tell(id, format!("TAKE:{part}\n"), if n + 1 == parts.len() { "OK:ready" } else { "OK:part" })?;
    }
    // From here on there is no way back but the same one: the old hub first, so that there are never two.
    let mut olds = rivals(&state(), id);
    olds.retain(|hub| *hub != old);
    olds.insert(0, old);
    for (n, old) in olds.iter().enumerate() {
        if state().hubs.iter().any(|c| c.hub.id == *old && c.hub.main) {
            match tell(old, "RETIRE\n".into(), "OK:restarting") {
                // Gone as soon as it was told: it restarts, and its answer was lost on the way. To stop here left a building without a main hub
                // (31 Dec 2026). Should it not have heard it, it is told again when it comes back: see step_down(). So is a second one.
                Err(why) if n == 0 && why != NOT_CONNECTED => return Err(why),
                _ => {}
            }
        }
    }
    // Saved before it happens: if this Mac stops right after, the old one is still told when it comes back.
    let before = {
        let mut state = state();
        let before = state.kept.replaced.clone();
        state.kept.replaced.remove(id);
        state.kept.replaced.extend(olds.iter().cloned());
        save(state)?;
        before
    };
    if let Err(why) = tell(id, "TAKE:now\n".into(), "OK:restarting") {
        // Only when the hub says no. One that does not answer may have done it.
        if why.starts_with(HUB_SAID) {
            let mut state = state();
            state.kept.replaced = before;
            save(state)?;
        }
        return Err(why);
    }
    let mut state = state();
    only_main(&mut state, id);
    let name = state.hubs.iter().find(|c| c.hub.id == id).map(|c| c.hub.name.clone()).unwrap_or_default();
    crate::journal::note(format!("Building hub {name}: is the main hub now"));
    save(state)
}

fn only_main(state: &mut State, id: &str) {
    for (hub, known) in state.kept.hubs.iter_mut() {
        known.main = hub == id;
    }
}

/// Of two main hubs this one stays, as it is. The others become repeaters, now or when they are seen again.
fn stay_main(id: &str) -> Result<(), String> {
    let others = {
        let mut state = state();
        let others = rivals(&state, id);
        if others.is_empty() {
            return Ok(());
        }
        // The lights go by the other one: to keep this one would leave them without a hub (1 Jan 2027, with the right one unplugged).
        if state.hubs.iter().any(|c| c.hub.id == id && !c.answered) {
            return Err("No light answers this hub. Plug in the other main hub and keep that one. If it is broken, take it off the list first".into());
        }
        if let Some(old) = state.hubs.iter().find(|c| others.contains(&c.hub.id) && !gives_place(&c.hub)) {
            return Err(format!("Update {} first: its program cannot step down yet", old.hub.name));
        }
        // Saved before they are told, as in take_place().
        state.kept.replaced.remove(id);
        state.kept.replaced.extend(others.iter().cloned());
        only_main(&mut state, id);
        let name = state.hubs.iter().find(|c| c.hub.id == id).map(|c| c.hub.name.clone()).unwrap_or_default();
        crate::journal::note(format!("Building hub {name}: stays the main hub, {} steps down", others.len()));
        save(state)?;
        others
    };
    for other in others {
        // One that is away, or whose answer was lost, is told when it comes back: see step_down().
        let _ = tell(&other, "RETIRE\n".into(), "OK:restarting");
    }
    Ok(())
}

fn ask_copy(connected: &mut Connected) {
    (connected.copy_asked, connected.copy) = (Some(Instant::now()), vec![]);
    connected.out.push("COPY\n".into());
}

impl Connected {
    /// Every part of the copy that was asked for is there.
    fn copy_done(&self) -> bool {
        self.copy.last().and_then(|part| part.split(':').next()).and_then(|n| n.split_once('/')).is_some_and(|(part, parts)| part == parts)
    }
}

/// Asks the main hub for a copy when there is none of today, or lights have come or gone since.
fn want_copy(state: &mut State, device: &str) {
    if state.pairing_until.is_some_and(|until| Instant::now() < until + JOIN_GRACE) {
        return;
    }
    let lights: Vec<String> = state.kept.lights.keys().filter(|id| is_light_id(id)).cloned().collect();
    let Some(at) = state.hubs.iter().position(|c| c.device == device) else { return };
    let hub = &state.hubs[at].hub;
    let fresh = state.copy.as_ref().is_some_and(|c| c.hub == hub.id && c.lights == lights && now().saturating_sub(c.at) < COPY_AGAIN);
    let asked = state.hubs[at].copy_asked.is_some_and(|at| at.elapsed() < Duration::from_secs(15)); // it says no while it settles into a new place
    // With two main hubs the copy stays the one it is: it is not to change with whoever spoke last.
    let of_another = state.copy.as_ref().is_some_and(|c| c.hub != hub.id && rivals(state, &hub.id).contains(&c.hub));
    if hub.main && gives_place(hub) && !lights.is_empty() && !fresh && !asked && !of_another {
        ask_copy(&mut state.hubs[at]);
    }
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// A part of the main hub's copy. With the last one it is kept, in a file only this user can read.
fn hear_copy(state: &mut State, device: &str, part: &str) {
    let lights = state.kept.lights.keys().filter(|id| is_light_id(id)).cloned().collect();
    let Some(connected) = state.hubs.iter_mut().find(|c| c.device == device) else { return };
    let number = part.split_once('/').and_then(|(n, _)| n.parse::<usize>().ok());
    if number != Some(connected.copy.len() + 1) || part.len() > 1100 || !part.bytes().all(|b| b.is_ascii_hexdigit() || b == b'/' || b == b':') {
        return;
    }
    connected.copy.push(part.to_owned());
    if !connected.copy_done() {
        return;
    }
    let copy = PlaceCopy { hub: connected.hub.id.clone(), at: now(), lights, parts: connected.copy.clone() };
    state.copy = Some(copy);
    // Not while the state is locked: a slow disk must hold up nobody. One after another, and always the newest.
    std::thread::spawn(|| {
        static SAVING: Mutex<()> = Mutex::new(());
        let _turn = SAVING.lock().unwrap_or_else(|e| e.into_inner());
        let (file, copy) = {
            let state = self::state();
            (state.file.as_ref().map(|file| file.with_file_name(COPY_FILE)), state.copy.clone())
        };
        if let (Some(file), Some(Ok(text))) = (file, copy.map(|copy| serde_json::to_string(&copy))) {
            if let Err(e) = crate::store::write_private(&file, &text) {
                crate::journal::note(format!("The copy of the main hub could not be saved: {e}"));
            }
        }
    });
}

/// For LightUsher's add-on in Home Assistant (hub/home-assistant): where the hubs are, what the lights are called, and a key that lets it switch
/// them and see how they are, and nothing else. Only what follows from the hubs' key is given away, never that one. Written in hex, to be pasted.
pub fn for_home_assistant() -> Result<String, String> {
    let key = key().ok_or("This Mac could not make the hubs' key")?;
    let state = state();
    if state.hubs.iter().any(|c| c.hub.program.parse().unwrap_or(0) < HOME_PROGRAM) {
        return Err("Update the hubs first: their program does not know Home Assistant yet".into());
    }
    let hubs: BTreeMap<&String, &String> = state.kept.hubs.iter().filter(|(_, hub)| !hub.address.is_empty()).map(|(id, hub)| (id, &hub.address)).collect();
    if hubs.is_empty() {
        return Err("Put a hub on Wi-Fi first".into());
    }
    let lights: BTreeMap<&String, [&str; 2]> = state.kept.lights.iter().filter(|(id, _)| is_light_id(id)).map(|(id, l)| (id, [l.name.as_str(), l.room.as_str()])).collect();
    let code = serde_json::json!({ "key": crate::panel::hmac_hex(key.as_bytes(), b"home-assistant"), "hubs": hubs, "lights": lights });
    Ok(format!("LightUsher-1-{}", code.to_string().bytes().map(|b| format!("{b:02x}")).collect::<String>()))
}

/// Takes a hub that is not there any more off the list. It is found again only after USB.
pub fn forget_hub(id: &str) -> Result<(), String> {
    let mut state = state();
    // Off the list it is still a main hub, if it was one. With another one in the building it steps down when it is seen again.
    if state.kept.hubs.get(id).is_some_and(|known| known.main) && !rivals(&state, id).is_empty() {
        state.kept.replaced.insert(id.into());
    }
    state.kept.hubs.remove(id);
    save(state)
}

fn read_wifi(line: &str) -> Option<(String, HubWifi)> {
    let mut parts = line.strip_prefix("WIFI:")?.splitn(5, '\t');
    let mut next = || parts.next().map(|part| part.chars().filter(|c| !c.is_control()).take(NAME_LENGTH).collect::<String>());
    let (board, state, address, signal, network) = (next()?, next()?, next()?, next()?, next()?);
    Some((board, HubWifi { state, address, signal: signal.parse().ok(), network }))
}

#[cfg(not(test))]
fn key() -> Option<&'static str> {
    crate::panel::panel_key()
}

#[cfg(test)]
fn key() -> Option<&'static str> {
    Some("00112233445566778899aabbccddeeff")
}

/// A connection over Wi-Fi. A closed one is an error here, not a reading of nothing, as a serial port has it.
struct Wireless {
    stream: TcpStream,
    /// The hub's question, good for this connection.
    challenge: String,
    hello: String,
}

impl Read for Wireless {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        match self.stream.read(buffer) {
            Ok(0) => Err(ErrorKind::UnexpectedEof.into()),
            result => result,
        }
    }
}

impl Write for Wireless {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.stream.write(bytes)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.stream.flush()
    }
}

impl Wireless {
    /// The next line that starts with one of these, within so long.
    fn line(&mut self, starts: &[&str], within: Duration) -> Option<String> {
        let (started, mut line, mut byte) = (Instant::now(), Vec::new(), [0u8; 1]);
        while started.elapsed() < within {
            match self.read(&mut byte) {
                Ok(_) if byte[0] == b'\n' => {
                    let text = String::from_utf8_lossy(&line).trim().to_owned();
                    if starts.iter().any(|start| text.starts_with(start)) {
                        return Some(text);
                    }
                    line.clear();
                }
                Ok(_) if line.len() < 400 => line.push(byte[0]),
                Ok(_) => return None,
                Err(e) if matches!(e.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock | ErrorKind::Interrupted) => {}
                Err(_) => return None,
            }
        }
        None
    }

    /// Connects to the hub `id` at `address`, which then has asked its question.
    fn call(id: &str, address: &str) -> Result<Self, String> {
        let silent = || format!("The hub at {address} did not answer");
        let place = place_of(address)?;
        let stream = TcpStream::connect_timeout(&place, Duration::from_secs(4)).map_err(|_| silent())?;
        let _ = stream.set_nodelay(true);
        let _ = stream.set_read_timeout(Some(Duration::from_millis(50)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));
        let mut hub = Wireless { stream, challenge: String::new(), hello: String::new() };
        let patience = Duration::from_secs(5);
        hub.hello = hub.line(&[HUB_HELLO], patience).ok_or_else(silent)?;
        if read_hello(&hub.hello).is_none_or(|there| there.id != id) {
            return Err(format!("Another hub is at {address}"));
        }
        let challenge = hub.line(&["CHALLENGE:"], patience).ok_or_else(silent)?;
        hub.challenge = challenge.trim_start_matches("CHALLENGE:").to_owned();
        Ok(hub)
    }

    /// Connects, and has both sides prove the key.
    fn open(id: &str, address: &str) -> Result<Self, String> {
        let silent = || format!("The hub at {address} did not answer");
        let key = key().ok_or("LightUsher has no key for its hubs")?;
        let (place, patience) = (place_of(address)?, Duration::from_secs(5));
        let mut hub = Self::call(id, address)?;
        let prove = |text: String| crate::panel::hmac_hex(key.as_bytes(), text.as_bytes());
        let own = own_digits()?;
        let said = format!("KEY:{}:{own}\n", prove(format!("hub:{}:{}", hub.challenge, place.ip())));
        hub.write_all(said.as_bytes()).map_err(|_| silent())?;
        let answer = hub.line(&["OK:key:", "ERR:"], patience).ok_or_else(silent)?;
        if answer.strip_prefix("OK:key:") != Some(&prove(format!("house:{own}"))) {
            return Err(OTHER_KEY.into());
        }
        Ok(hub)
    }
}

const OTHER_KEY: &str = "The hub has another key: add it again with the code on its screen, or plug it into this Mac and set up its Wi-Fi";

fn place_of(address: &str) -> Result<SocketAddr, String> {
    (address.parse()).or_else(|_| address.parse().map(|ip| SocketAddr::new(ip, WIFI_PORT))).map_err(|_| "The hub's address is not known yet".to_owned())
}

/// 32 hex digits that nobody knows.
fn own_digits() -> Result<String, String> {
    let mut own = [0u8; 16];
    std::fs::File::open("/dev/urandom").and_then(|mut random| random.read_exact(&mut own)).map_err(|e| e.to_string())?;
    Ok(own.iter().map(|b| format!("{b:02x}")).collect())
}

/// Puts the programs LightUsher carries on the hub `id`, over Wi-Fi: on each of its boards that has an older one. A board restarts
/// into it, and goes back to the old one by itself when nobody can reach it afterwards.
pub fn update(id: &str) -> Result<(), String> {
    update_front(id)?;
    let (board, older) = {
        let mut state = state();
        let hub = &hub_here(&mut state, id)?.hub;
        (hub.board.clone(), older_hub(hub))
    };
    if !older {
        return Ok(());
    }
    let program = program_for(&board).ok_or("LightUsher has no program for that board")?;
    send_program(id, &address_of(id), "UPDATE", program)
}

/// The board that does the Wi-Fi, when there is one with an older program. Waits until the hub can be reached through it again.
pub fn update_front(id: &str) -> Result<(), String> {
    let Some(program) = state().hubs.iter().find(|c| c.hub.id == id).and_then(|c| newer_front(&c.hub)) else { return Ok(()) };
    let address = address_of(id);
    send_program(id, &address, "FRONT", program)?;
    let started = Instant::now();
    while started.elapsed() < BACK_AGAIN {
        std::thread::sleep(Duration::from_secs(1));
        // Both ways, for the list has the hub again a little later than it can be reached, and what comes next asks the list.
        let there = state().hubs.iter().any(|c| c.hub.id == id && c.hub.front.as_ref().is_some_and(|(program, _)| *program == FRONT_PROGRAM));
        if there && Wireless::open(id, &address_of(id)).is_ok() {
            return Ok(());
        }
    }
    Err("The hub's Wi-Fi board took its new program, but the hub has not come back on Wi-Fi yet. Give it five minutes: the board goes back to its old program by itself".into())
}

fn address_of(id: &str) -> String {
    let state = state();
    let now = state.hubs.iter().find(|c| c.hub.id == id).and_then(|c| c.hub.wifi.as_ref()).map(|w| w.address.clone());
    now.filter(|a| !a.is_empty()).or_else(|| state.kept.hubs.get(id).map(|h| h.address.clone())).unwrap_or_default()
}

fn program_for(board: &str) -> Option<&'static [u8]> {
    match board {
        "xiao" => Some(UPDATE_XIAO),
        "c6mini" => Some(UPDATE_C6MINI),
        _ => None,
    }
}

fn newer_front(hub: &Hub) -> Option<&'static [u8]> {
    let (program, board) = hub.front.as_ref()?;
    let ours = match board.as_str() {
        "esp32" => UPDATE_FRONT_ESP32,
        "c3" => UPDATE_FRONT_C3,
        _ => return None,
    };
    (*program < FRONT_PROGRAM && on_wifi(hub)).then_some(ours)
}

/// `order`: UPDATE for the hub's own board, FRONT for the one that does its Wi-Fi.
fn send_program(id: &str, address: &str, order: &str, program: &[u8]) -> Result<(), String> {
    use sha2::{Digest, Sha256};
    let key = key().ok_or("LightUsher has no key for its hubs")?;
    let mut hub = Wireless::open(id, address)?;
    let sum: String = Sha256::digest(program).iter().map(|b| format!("{b:02x}")).collect();
    let proof = crate::panel::hmac_hex(key.as_bytes(), format!("{}:{}:{sum}", order.to_lowercase(), hub.challenge).as_bytes());
    let stopped = |e: std::io::Error| format!("Sending to the hub stopped: {e}");
    hub.write_all(format!("{order}:{}:{sum}:{proof}\n", program.len()).as_bytes()).map_err(stopped)?;
    // It clears room first, which takes a few seconds.
    let said = |line: Option<String>| match line {
        Some(line) if line.starts_with("OK:") => Ok(()),
        Some(line) => Err(format!("The hub kept its old program: {}", line.trim_start_matches("ERR:"))),
        None => Err("The hub did not say whether the update worked. It keeps its old program if it did not.".into()),
    };
    said(hub.line(&["OK:send", "ERR:"], Duration::from_secs(30)))?;
    hub.write_all(program).map_err(stopped)?;
    said(hub.line(&["OK:updated", "ERR:"], Duration::from_secs(30)))
}

/// Keeps LightUsher in touch with the building's hubs on Wi-Fi, from threads of their own, until the program ends.
pub fn find_wireless() {
    let _ = std::thread::Builder::new().name("building hubs".into()).spawn(|| {
        // Only for hubs that got a new address. When the port is taken, their last address still works.
        let calls = shared_port().ok();
        if let Some(calls) = &calls {
            let _ = calls.set_read_timeout(Some(Duration::from_secs(1)));
        }
        loop {
            match &calls {
                Some(calls) => hear_call(calls),
                None => std::thread::sleep(Duration::from_secs(1)),
            }
            dial_missing();
        }
    });
}

/// Home Assistant with LightUsher's add-on may be on this Mac too, and listens for the same calls: each of the two hears every one.
fn shared_port() -> std::io::Result<UdpSocket> {
    let socket = socket2::Socket::new(socket2::Domain::IPV4, socket2::Type::DGRAM, None)?;
    socket.set_reuse_port(true)?;
    socket.bind(&SocketAddr::from((crate::network::everywhere(), WIFI_PORT)).into())?;
    Ok(socket.into())
}

/// Waits up to a second for a hub to say on the network that it is there.
fn hear_call(calls: &UdpSocket) {
    let mut buffer = [0u8; 200];
    let Ok((count, from)) = calls.recv_from(&mut buffer) else { return };
    let line = String::from_utf8_lossy(&buffer[..count]);
    let Some(hub) = read_hello(line.trim()) else { return };
    let mut state = state();
    join::heard(&mut state, &hub, from.ip().to_string());
    if state.kept.hubs.contains_key(&hub.id) {
        state.calling.insert(hub.id, from.ip().to_string());
    }
}

/// Calls every hub that was put on Wi-Fi and is not connected.
fn dial_missing() {
    let mut now = state();
    let missing: Vec<(String, Vec<String>)> = (now.kept.hubs.iter())
        .filter(|(id, _)| !now.hubs.iter().any(|c| c.hub.id == **id))
        .filter(|(id, _)| now.dialled.get(*id).is_none_or(|at| at.is_some_and(|at| at.elapsed() > DIAL_AGAIN)))
        .map(|(id, known)| {
            let mut places: Vec<String> = now.calling.get(id).cloned().into_iter().chain([known.address.clone()]).filter(|a| !a.is_empty()).collect();
            places.dedup();
            (id.clone(), places)
        })
        .filter(|(_, places)| !places.is_empty())
        .collect();
    for (id, places) in missing {
        now.dialled.insert(id.clone(), None);
        let own = id.clone();
        let spawned = std::thread::Builder::new().name(format!("hub {id}")).spawn(move || {
            let mut refused = false;
            let reached = places.into_iter().find_map(|a| Wireless::open(&own, &a).map_err(|e| refused |= e == OTHER_KEY).ok().map(|hub| (a, hub)));
            if refused && reached.is_none() {
                state().refused.insert(own.clone());
            }
            if let Some((address, mut hub)) = reached {
                let mut now = state();
                now.refused.remove(&own);
                let main = read_hello(&hub.hello).is_some_and(|hello| hello.main && !now.kept.replaced.contains(&own));
                if let Some(known) = now.kept.hubs.get_mut(&own).filter(|known| known.address != address || known.main != main) {
                    (known.address, known.main) = (address, main);
                    if let Err(e) = save(now) {
                        crate::journal::note(e);
                    }
                } else {
                    drop(now);
                }
                let (device, hello) = (format!("wifi:{own}"), hub.hello.clone());
                // USB comes first, and a hub that was taken off the list is let go.
                talk(&mut hub, &device, &hello, || {
                    let state = state();
                    state.kept.hubs.contains_key(&own) && !state.hubs.iter().any(|c| c.hub.id == own && c.hub.usb)
                });
            }
            state().dialled.insert(own, Some(Instant::now()));
        });
        if spawned.is_err() {
            now.dialled.insert(id, Some(Instant::now()));
        }
    }
}

fn read_hello(line: &str) -> Option<Hub> {
    let mut parts = line.strip_prefix(HUB_HELLO)?.splitn(4, ':');
    let (program, id, role, name) = (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
    let name = name.chars().filter(|c| !c.is_control()).take(NAME_LENGTH).collect();
    if id.is_empty() || id.len() > 16 || !id.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return None;
    }
    Some(Hub { id: id.into(), name, main: role == "main", program: program.into(), ..Hub::default() })
}

fn on_wifi(hub: &Hub) -> bool {
    hub.wifi.as_ref().is_some_and(|w| w.state == "on")
}

fn older_hub(hub: &Hub) -> bool {
    hub.program.parse::<u32>().is_ok_and(|p| (WIFI_PROGRAM..HUB_PROGRAM).contains(&p)) && program_for(&hub.board).is_some()
}

/// Over USB (a repeater has no Wi-Fi), or over Wi-Fi.
fn can_update(hub: &Hub) -> bool {
    older_hub(hub) && (hub.usb || on_wifi(hub)) || newer_front(hub).is_some()
}

/// The port of a hub that is on USB and has an older program: it is updated there.
pub fn update_port(id: &str) -> Option<String> {
    state().hubs.iter().find(|c| c.hub.id == id && c.hub.usb && older_hub(&c.hub)).map(|c| c.device.clone())
}

/// What a hub's board is called when it is known here, by the number it has on USB.
pub(crate) fn known_board(chip: &str) -> Option<String> {
    state().kept.hubs.get(chip).map(|known| known.name.clone())
}

/// `00158D0001A2B3C4:1`, and nothing else: it goes into a file and back to the hub.
fn is_light_id(id: &str) -> bool {
    id.split_once(':').is_some_and(|(address, endpoint)| {
        address.len() == 16 && address.bytes().all(|b| b.is_ascii_hexdigit()) && endpoint.parse::<u8>().is_ok_and(|e| (1..=240).contains(&e))
    })
}

/// A main hub whose place another one has is told to be a repeater, and the new main one lets it in. True when that is done, and has to be saved.
fn step_down(state: &mut State, device: &str, hub: &Hub) -> bool {
    if !state.kept.replaced.contains(&hub.id) {
        return false;
    }
    if hub.main {
        if let Some(connected) = state.hubs.iter_mut().find(|c| c.device == device) {
            connected.out.push("RETIRE\n".into());
        }
        return false;
    }
    let Some(main) = state.hubs.iter_mut().find(|c| c.hub.main && c.hub.id != hub.id) else { return false };
    main.out.push(format!("PAIR:{PAIR_SECONDS}\n"));
    state.pairing_until = Some(Instant::now() + Duration::from_secs(PAIR_SECONDS));
    state.kept.replaced.remove(&hub.id)
}

/// One line from a hub. True when something has to be saved: a light is new.
fn hear(state: &mut State, device: &str, line: &str) -> bool {
    if let Some(mut hub) = read_hello(line) {
        let replaced = step_down(state, device, &hub);
        hub.main &= !state.kept.replaced.contains(&hub.id);
        if let Some(connected) = state.hubs.iter_mut().find(|c| c.device == device) {
            let old = std::mem::replace(&mut connected.hub, hub);
            let hub = &mut connected.hub;
            (hub.usb, hub.wifi, hub.board, hub.lights) = (old.usb, old.wifi, old.board, old.lights);
            (hub.two_boards, hub.front, hub.stands_in, hub.not_joined) = (old.two_boards, old.front, old.stands_in, old.not_joined);
            hub.can_update = can_update(hub);
        }
        want_copy(state, device);
        join::tell_names(state, device);
        return replaced;
    }
    if let Some(part) = line.strip_prefix("COPY:") {
        hear_copy(state, device, part);
        return false;
    }
    if line.starts_with("OK:") || line.starts_with("ERR:") {
        if let Some(connected) = state.hubs.iter_mut().find(|c| c.device == device) {
            connected.answers.truncate(20);
            connected.answers.push(line.into());
        }
        return false;
    }
    if let Some((program, board)) = line.strip_prefix("FRONT:").and_then(|said| said.split_once('\t')) {
        if let Some(connected) = state.hubs.iter_mut().find(|c| c.device == device) {
            let hub = &mut connected.hub;
            hub.front = program.parse().ok().map(|program| (program, board.to_owned()));
            hub.two_boards = hub.front.is_some();
            hub.can_update = can_update(hub);
        }
        return false;
    }
    if let Some(count) = line.strip_prefix("LIGHTS:") {
        if let Some(connected) = state.hubs.iter_mut().find(|c| c.device == device) {
            connected.hub.lights = count.parse().ok();
        }
        return false;
    }
    // An extra hub is told of every light, so that it can stand in for the main one, also with this Mac off.
    if let Some(said) = line.strip_prefix("STANDBY:") {
        let lights = state.kept.lights.keys().filter(|id| is_light_id(id)).map(String::as_str).collect::<Vec<_>>().join(",");
        if let Some(connected) = state.hubs.iter_mut().find(|c| c.device == device && !c.hub.main) {
            let stands_in = (said.split_once(':')).filter(|(knows, _)| *knows != "0").map(|(_, hears_main)| hears_main == "0");
            if stands_in == Some(true) && connected.hub.stands_in == Some(false) {
                crate::journal::note(format!("Building hub {}: does not hear the main hub, and stands in for it", connected.hub.name));
            }
            connected.hub.stands_in = stands_in;
            connected.hub.not_joined = said.ends_with(":2");
            if connected.told_lights.as_ref().unwrap_or(&String::new()) != &lights || (stands_in.is_none() && !lights.is_empty()) {
                connected.out.push(format!("KNOW:{lights}\n"));
                connected.told_lights = Some(lights);
            }
        }
        return false;
    }
    // Somebody held the hub's own button: what joins now was added on purpose, just as with the button in the window.
    if let Some(seconds) = line.strip_prefix("PAIRING:").and_then(|s| s.parse::<u64>().ok()) {
        if state.hubs.iter().any(|c| c.device == device && c.hub.main) {
            state.pairing_until = (seconds > 0).then(|| Instant::now() + Duration::from_secs(seconds.min(180)));
        }
        return false;
    }
    if let Some(said) = line.strip_prefix("CALLED:") {
        return join::hear_name(state, device, said);
    }
    if let Some(said) = line.strip_prefix("TIMES:") {
        times::hear(state, device, said);
        return false;
    }
    if let Some((board, wifi)) = read_wifi(line) {
        if let Some(connected) = state.hubs.iter_mut().find(|c| c.device == device) {
            let hub = &mut connected.hub;
            let address = wifi.address.clone();
            (hub.board, hub.wifi) = (board, Some(wifi));
            hub.can_update = can_update(hub);
            // Over USB it says where it will be, so it is found at once when it is unplugged and hung up.
            let id = hub.id.clone();
            if hub.usb && !address.is_empty() && state.kept.hubs.contains_key(&id) {
                state.calling.insert(id, address);
            }
        }
        return false;
    }
    let Some((id, said)) = line.strip_prefix("LIGHT:").and_then(|light| light.rsplit_once(':')) else { return false };
    if !is_light_id(id) {
        return false;
    }
    let adding = state.pairing_until.is_some_and(|until| Instant::now() < until + JOIN_GRACE);
    if state.kept.removed.contains(id) && !adding {
        if let Some(connected) = state.hubs.iter_mut().find(|c| c.device == device) {
            connected.out.push(format!("FORGET:{id}\n"));
        }
        return false;
    }
    state.kept.removed.remove(id);
    if let Some(connected) = state.hubs.iter_mut().find(|c| c.device == device) {
        connected.hub.lights = connected.hub.lights.max(Some(1));
    }
    let on = match said {
        "on" => Some(true),
        "off" => Some(false),
        _ => None,
    };
    if let Some(connected) = state.hubs.iter_mut().find(|c| c.device == device) {
        connected.answered |= on.is_some();
    }
    // A repeater asks no light how it is while the main hub is there, so what it lists may be long past. Its word counts for what it was asked to do.
    let main = state.hubs.iter().any(|c| c.hub.main);
    let past = main && state.hubs.iter().any(|c| c.device == device && !c.hub.main);
    let heard = state.heard.entry(id.into()).or_default();
    let helped = heard.also.is_some_and(|at| at.elapsed() < STILL_TRYING) && heard.asked.is_some_and(|(want, _)| on == Some(want));
    if on.is_some() && (!past || helped) {
        heard.on = on;
        heard.asked = heard.asked.filter(|(want, _)| on != Some(*want));
    }
    if state.kept.lights.contains_key(id) {
        return false;
    }
    state.kept.lights.insert(id.into(), Given::default());
    true
}

/// Talks to the hub on this port until it is unplugged, goes quiet or `on` says no. `hello` is its first line, which the
/// search for panels has read already: both have the same USB id.
pub fn talk<P: Read + Write>(port: &mut P, device: &str, hello: &str, on: impl Fn() -> bool) {
    let Some(mut hub) = read_hello(hello) else { return };
    hub.usb = !device.starts_with("wifi:");
    crate::journal::note(format!("Building hub {}: connected ({device})", hub.name));
    {
        let mut state = state();
        hub.main &= !state.kept.replaced.contains(&hub.id);
        state.hubs.retain(|c| c.device != device);
        let mut connected = Connected::new(device, hub.clone());
        // It started again while something was to join: that goes on.
        if let Some(rest) = state.pairing_until.filter(|_| hub.main).and_then(|until| until.checked_duration_since(Instant::now())) {
            connected.out.push(format!("PAIR:{}\n", rest.as_secs() + 1));
        }
        state.hubs.push(connected);
        // The main hub first: it is asked first.
        state.hubs.sort_by_key(|c| !c.hub.main);
    }
    let (mut heard, mut hello_at, mut list_at) = (Instant::now(), None::<Instant>, None::<Instant>);
    let mut pending: Vec<u8> = vec![];
    let mut buffer = [0u8; 512];
    while on() && heard.elapsed() < HUB_LOST {
        match port.read(&mut buffer) {
            Ok(n) => pending.extend_from_slice(&buffer[..n]),
            Err(e) if matches!(e.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock | ErrorKind::Interrupted) => {}
            Err(_) => break,
        }
        while let Some(at) = pending.iter().position(|&b| b == b'\n') {
            let line: Vec<u8> = pending.drain(..=at).collect();
            // Not trim(): the last fields of a line may be empty, and tabs stand between them.
            let line = String::from_utf8_lossy(&line).trim_end_matches(['\r', '\n']).to_owned();
            if line.starts_with(HUB_HELLO) {
                heard = Instant::now();
            }
            let mut state = state();
            if hear(&mut state, device, &line) {
                if let Err(e) = save(state) {
                    crate::journal::note(e);
                }
            }
        }
        if pending.len() > 4096 {
            pending.clear();
        }
        let mut out = String::new();
        if hello_at.is_none_or(|at| at.elapsed() > SAY_HELLO) {
            hello_at = Some(Instant::now());
            out += "HELLO\n";
        }
        if list_at.is_none_or(|at| at.elapsed() > ASK_LIGHTS) {
            list_at = Some(Instant::now());
            out += "LIGHTS\n";
        }
        let mut state = state();
        ask_too(&mut state);
        if let Some(connected) = state.hubs.iter_mut().find(|c| c.device == device) {
            connected.out.drain(..).for_each(|line| out += &line);
        }
        drop(state);
        if !out.is_empty() && port.write_all(out.as_bytes()).is_err() {
            break;
        }
    }
    state().hubs.retain(|c| c.device != device);
    crate::journal::note(format!("Building hub {}: gone", hub.name));
}

/// A light that did not answer through the main hub is asked through the others that know it. When the main one has been away for a while it finds
/// the way to a far light only after half a minute; a repeater near it is there all along (real hubs, 31 Dec 2026).
fn ask_too(state: &mut State) {
    let others = |c: &&mut Connected| !c.hub.main && c.hub.stands_in.is_some();
    if !state.hubs.iter().any(|c| c.hub.main) || state.hubs.iter_mut().find(others).is_none() {
        return;
    }
    for (id, heard) in state.heard.iter_mut().filter(|(id, _)| is_light_id(id)) {
        let Some((want, at)) = heard.asked.filter(|(want, at)| heard.on != Some(*want) && (ASK_TOO..ANSWER_WITHIN).contains(&at.elapsed())) else { continue };
        if heard.also.is_none_or(|also| also < at) {
            heard.also = Some(Instant::now());
            for hub in state.hubs.iter_mut().filter(others) {
                hub.out.push(format!("SET:{id}:{}\n", if want { "on" } else { "off" }));
            }
        }
    }
}

/// The building is one for the whole program, so tests that change it take turns.
#[cfg(test)]
pub(crate) fn test_turn() -> MutexGuard<'static, ()> {
    static TURN: Mutex<()> = Mutex::new(());
    TURN.lock().unwrap_or_else(|e| e.into_inner())
}

/// A light as a hub would have told of it.
#[cfg(test)]
pub(crate) fn test_light(id: &str, name: &str, room: &str, on: bool) {
    let mut state = state();
    state.kept.lights.insert(id.into(), Given { name: name.into(), room: room.into() });
    state.heard.insert(id.into(), Heard { on: Some(on), ..Heard::default() });
}

/// A hub that is there: what LightUsher asks it is returned by the next call, and it does all of it at once.
#[cfg(test)]
pub(crate) fn test_hub() -> Vec<String> {
    let mut state = state();
    if state.hubs.is_empty() {
        let hub = Hub { id: "TEST".into(), name: "Test".into(), main: true, program: "1".into(), ..Hub::default() };
        state.hubs.push(Connected::new("test", hub));
    }
    let asked = std::mem::take(&mut state.hubs[0].out);
    for line in &asked {
        if let Some(light) = line.trim().strip_prefix("SET:") {
            hear(&mut state, "test", &format!("LIGHT:{light}"));
        }
    }
    asked
}

#[cfg(test)]
pub(crate) fn test_over() {
    *state() = State::default();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hub_lists_its_lights_and_they_say_what_they_do() {
        let _turn = test_turn();
        let folder = std::env::temp_dir().join(format!("houselights-building-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        use_folder(&folder);
        assert_eq!(building(), Building::default());
        assert_eq!(set(&["00158D0001A2B3C4:1".into()], true), Err(NO_HUB.into()));
        assert!(pair(true).is_err());

        // The stand-in: two sockets, a hub at the other end with a double switch.
        let (ours, theirs) = std::os::unix::net::UnixStream::pair().unwrap();
        ours.set_read_timeout(Some(Duration::from_millis(20))).unwrap();
        theirs.set_read_timeout(Some(Duration::from_millis(20))).unwrap();
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let reads_on = stop.clone();
        let talking = std::thread::spawn(move || {
            let mut port = ours;
            talk(&mut port, "/dev/test-hub", "HELLO:houselights-hub:1:A1B2C3D4E5F6:main:Booth: hub", || {
                !reads_on.load(std::sync::atomic::Ordering::Relaxed)
            });
        });
        let mut hub = theirs;
        let mut asked = String::new();
        let mut wait_for = |hub: &mut std::os::unix::net::UnixStream, line: &str| {
            let started = Instant::now();
            let mut buffer = [0u8; 512];
            while !asked.contains(line) {
                assert!(started.elapsed() < Duration::from_secs(5), "waiting for {line}, got {asked}");
                if let Ok(n) = hub.read(&mut buffer) {
                    asked += &String::from_utf8_lossy(&buffer[..n]);
                }
            }
            asked.clear();
        };
        let until = |what: &str, done: &dyn Fn(&Building) -> bool| {
            let started = Instant::now();
            while !done(&building()) {
                assert!(started.elapsed() < Duration::from_secs(5), "{what}: {:?}", building());
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        let (left, right) = ("00158D0001A2B3C4:1".to_owned(), "00158D0001A2B3C4:2".to_owned());
        wait_for(&mut hub, "LIGHTS\n");
        // Nonsense, and a light with an address nobody could have, change nothing.
        write!(hub, "LIGHT:../../x:1:on\nLIGHT:zz\nboot noise\nLIGHT:{left}:off\nLIGHT:{right}:?\nLIGHTS:2\n").unwrap();
        until("two lights", &|b| b.lights.len() == 2);
        assert_eq!((building().hubs[0].name.as_str(), building().hubs[0].main), ("Booth: hub", true));
        assert_eq!(building().lights.iter().map(|l| l.on).collect::<Vec<_>>(), [Some(false), None]);

        describe(&left, Some("  Ceiling "), None).unwrap();
        describe(&left, None, Some("Nursery")).unwrap();
        assert!(describe("00158D0001A2B3C4:9", Some("x"), None).is_err());
        let mut saved: Kept = serde_json::from_str(&std::fs::read_to_string(folder.join("building.json")).unwrap()).unwrap();
        assert_eq!(saved.lights.remove(&left).unwrap(), Given { name: "Ceiling".into(), room: "Nursery".into() });

        // Asked for is not the same as on: only the light's own answer counts.
        set(&[left.clone(), "not a light".into()], true).unwrap();
        wait_for(&mut hub, &format!("SET:{left}:on\n"));
        let light = |id: &str| building().lights.into_iter().find(|l| l.id == id).unwrap();
        assert_eq!(light(&left).on, Some(false));
        writeln!(hub, "LIGHT:{left}:on").unwrap();
        until("it is on", &|b| b.lights.iter().any(|l| l.id == left && l.on == Some(true) && !l.silent));
        // Somebody presses the switch on the wall.
        writeln!(hub, "LIGHT:{left}:off").unwrap();
        until("off by hand", &|b| b.lights.iter().any(|l| l.id == left && l.on == Some(false) && !l.silent));

        // A room panel goes along when its room gets another name, and stays when only one light moves out.
        set_panel_room("a1b2c3", Some("Nursery")).unwrap();
        describe(&right, None, Some("Nursery")).unwrap();
        describe(&right, None, Some("Hallway")).unwrap();
        assert_eq!(room_of("A1B2C3").as_deref(), Some("Nursery"));
        describe(&left, None, Some("Little ones")).unwrap();
        assert_eq!((room_of("A1b2C3").as_deref(), building().panels["A1B2C3"].as_str()), (Some("Little ones"), "Little ones"));
        set_panel_room("A1B2C3", None).unwrap();
        assert!(room_of("a1b2c3").is_none() && set_panel_room("", None).is_err());

        // Somebody holds the hub's own button: the window shows it, and holding it again stops it.
        writeln!(hub, "PAIRING:120").unwrap();
        until("adding, from the hub's own button", &|b| b.pairing);
        writeln!(hub, "PAIRING:0").unwrap();
        until("stopped there too", &|b| !b.pairing);

        pair(true).unwrap();
        wait_for(&mut hub, "PAIR:120\n");
        assert!(building().pairing);
        pair(false).unwrap();
        wait_for(&mut hub, "PAIR:0\n");
        assert!(!building().pairing);

        // Half of a double switch goes, then the other. A hub that still speaks of one is told again, and it stays away.
        forget(&right).unwrap();
        wait_for(&mut hub, &format!("FORGET:{right}\n"));
        assert_eq!(building().lights.len(), 1);
        forget(&left).unwrap();
        wait_for(&mut hub, &format!("FORGET:{left}\n"));
        writeln!(hub, "LIGHT:{left}:on").unwrap();
        wait_for(&mut hub, &format!("FORGET:{left}\n"));
        assert!(building().lights.is_empty());
        // Until somebody adds it again.
        pair(true).unwrap();
        writeln!(hub, "LIGHT:{left}:on").unwrap();
        until("back", &|b| b.lights.len() == 1);
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        talking.join().unwrap();
        // Without a hub nobody knows what the light does.
        assert!(building().hubs.is_empty() && light(&left).on.is_none());
        // A file that cannot be read is kept, not written over.
        std::fs::write(folder.join("building.json"), "{ broken").unwrap();
        use_folder(&folder);
        assert!(building().lights.is_empty() && folder.join("building (not readable).json").exists());
        std::fs::remove_dir_all(&folder).unwrap();
        test_over();
    }

    /// A hub on Wi-Fi as hub/firmware has it: asks for the key, then says and does what it would over USB. Stops after so many
    /// callers. Returns its address and, at the end, the lines and the program it got.
    fn stand_in(id: &'static str, key: &'static str, callers: usize) -> (String, std::thread::JoinHandle<(Vec<String>, Vec<u8>)>) {
        use sha2::{Digest, Sha256};
        use std::io::{BufRead, BufReader};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap().to_string();
        let place = address.clone();
        let prove = move |text: String| crate::panel::hmac_hex(key.as_bytes(), text.as_bytes());
        let thread = std::thread::spawn(move || {
            let (mut lines, mut program) = (vec![], vec![]);
            for _ in 0..callers {
                let (mut out, _) = listener.accept().unwrap();
                let mut read = BufReader::new(out.try_clone().unwrap());
                let challenge = "0123456789abcdef0123456789abcdef";
                write!(out, "HELLO:houselights-hub:{HUB_PROGRAM}:{id}:main:Hall\nCHALLENGE:{challenge}\n").unwrap();
                let mut line = String::new();
                // A caller who sees the wrong hub hangs up without a word.
                let _ = read.read_line(&mut line);
                let Some((proof, own)) = line.trim().strip_prefix("KEY:").and_then(|l| l.split_once(':')) else { continue };
                if proof != prove(format!("hub:{challenge}:127.0.0.1")) {
                    let _ = writeln!(out, "ERR:wrong key");
                    continue;
                }
                write!(out, "OK:key:{}\nWIFI:xiao\ton\t{place}\t-61\tChurch\nLIGHT:00158D0001A2B3C4:1:off\n", prove(format!("house:{own}"))).unwrap();
                loop {
                    line.clear();
                    if read.read_line(&mut line).unwrap_or(0) == 0 {
                        break;
                    }
                    let said = line.trim().to_owned();
                    if let Some(light) = said.strip_prefix("SET:") {
                        writeln!(out, "LIGHT:{light}").unwrap();
                    }
                    if said == "HELLO" {
                        writeln!(out, "HELLO:houselights-hub:{HUB_PROGRAM}:{id}:main:Hall").unwrap();
                    }
                    if let Some(rest) = said.strip_prefix("UPDATE:") {
                        let parts: Vec<&str> = rest.split(':').collect();
                        if parts[2] != prove(format!("update:{challenge}:{}", parts[1])) {
                            writeln!(out, "ERR:wrong key").unwrap();
                            continue;
                        }
                        writeln!(out, "OK:send").unwrap();
                        program = vec![0; parts[0].parse().unwrap()];
                        read.read_exact(&mut program).unwrap();
                        let sum: String = Sha256::digest(&program).iter().map(|b| format!("{b:02x}")).collect();
                        // A program that begins like this did not start: the hub says so.
                        let whole = sum == parts[1] && !program.starts_with(b"bad");
                        writeln!(out, "{}", if whole { "OK:updated" } else { "ERR:the program did not arrive whole" }).unwrap();
                    }
                    lines.push(said);
                }
            }
            (lines, program)
        });
        (address, thread)
    }

    #[test]
    fn a_hub_on_wifi_is_found_proves_the_key_and_takes_a_program() {
        let _turn = test_turn();
        let id = "A1B2C3D4E5F6";
        let light = "00158D0001A2B3C4:1".to_owned();
        let until = |what: &str, done: &dyn Fn(&Building) -> bool| {
            let started = Instant::now();
            while !done(&building()) {
                assert!(started.elapsed() < Duration::from_secs(5), "{what}: {:?}", building());
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        let know = |address: &str| {
            state().kept.hubs.insert(id.into(), KnownHub { name: "Hall".into(), address: address.into(), main: false });
        };

        // Put on Wi-Fi over USB: the network and the key go to the hub, and it is on the list before it answers there.
        test_hub();
        state().hubs[0].hub = Hub { id: id.into(), name: "Hall".into(), main: true, program: "1".into(), usb: true, ..Hub::default() };
        assert!(set_wifi(id, "Church", "long enough").unwrap_err().contains("too old"));
        state().hubs[0].hub.program = "4".into();
        assert!(set_wifi(id, "Church", "short").is_err() && set_wifi(id, "Two\nlines", "").is_err() && set_wifi("other", "Church", "").is_err());
        set_wifi(id, "Church", "long enough").unwrap();
        name_hub(id, "  Front   hall ").unwrap();
        assert_eq!(state().hubs[0].out, [format!("NET:Church\tlong enough\t{}\n", key().unwrap()), "NAME:Front hall\n".into()]);
        name_hub(id, "ÄÖÜäöüß Straße").unwrap();
        assert_eq!(state().hubs[0].out.pop().unwrap(), "NAME:ÄÖÜäöüß Stra\n");
        name_hub(id, "Front hall").unwrap();
        assert_eq!(building().away, [], "it is still on USB");
        // Unplugged: missing, and nobody to dial before it has said where it is.
        state().hubs.clear();
        assert_eq!(building().away, [AwayHub { id: id.into(), name: "Front hall".into() }]);
        dial_missing();
        assert!(state().dialled.is_empty());

        // Another key, and another hub at that address: neither is let in.
        let (address, thread) = stand_in(id, "ffffffffffffffffffffffffffffffff", 1);
        assert!(Wireless::open(id, &address).err().unwrap().contains("another key"));
        thread.join().unwrap();
        let (address, thread) = stand_in("0000AAAA0000", key().unwrap(), 1);
        assert!(Wireless::open(id, &address).err().unwrap().contains("Another hub"));
        thread.join().unwrap();

        // Its call says where it is now; the old address is given up for it once it has proven the key.
        let (address, thread) = stand_in(id, key().unwrap(), 2);
        know("127.0.0.1:9");
        state().calling.insert(id.into(), address.clone());
        dial_missing();
        until("connected", &|b| b.hubs.iter().any(|h| h.wifi.is_some()) && !b.lights.is_empty());
        let hub = building().hubs[0].clone();
        assert_eq!((hub.usb, hub.wifi.unwrap().signal, hub.can_update, state().kept.hubs[id].address.clone()), (false, Some(-61), false, address.clone()));
        assert!(building().away.is_empty() && state().kept.hubs[id].main);
        assert!(set_wifi(id, "Church", "long enough").unwrap_err().contains("Plug the hub"), "a password goes over USB only");
        set(&[light.clone()], true).unwrap();
        until("on", &|b| b.lights[0].on == Some(true));

        // A second connection brings the program; a damaged one is refused in words.
        let program: Vec<u8> = (0..300_000u32).map(|i| (i * 7 % 251) as u8).collect();
        let sent = std::thread::spawn({
            let (address, program) = (address.clone(), program.clone());
            move || send_program(id, &address, "UPDATE", &program)
        });
        // The stand-in serves one caller at a time: taking the hub off the list lets the first one go.
        forget_hub(id).unwrap();
        until("gone", &|b| b.hubs.is_empty());
        sent.join().unwrap().unwrap();
        let (lines, got) = thread.join().unwrap();
        assert!(got == program && lines.contains(&format!("SET:{light}:on")) && lines.iter().any(|l| l == "LIGHTS"));
        let (address, thread) = stand_in(id, key().unwrap(), 1);
        assert!(send_program(id, &address, "UPDATE", b"bad program").unwrap_err().contains("kept its old program"));
        thread.join().unwrap();
        test_over();
    }

    #[test]
    fn a_new_hub_says_its_wifi_is_off() {
        let off = HubWifi { state: "off".into(), ..HubWifi::default() };
        assert_eq!(read_wifi("WIFI:xiao\toff\t\t\t"), Some(("xiao".into(), off)));
        assert_eq!(read_wifi("WIFI:xiao\toff"), None);
        let on = read_wifi("WIFI:c5\ton\t10.0.0.7\t-61\tChurch\tupstairs").unwrap().1;
        assert_eq!((on.address.as_str(), on.signal, on.network.as_str()), ("10.0.0.7", Some(-61), "Churchupstairs"));
    }

    #[test]
    fn room_panels_are_told_where_the_main_hub_is() {
        let _turn = test_turn();
        assert_eq!(main_address(), None);
        state().kept.hubs.insert("AWAY".into(), KnownHub { name: "Hall".into(), address: "10.0.0.7".into(), main: false });
        assert_eq!(main_address(), None, "a helper may not have the room's lights");
        state().kept.hubs.get_mut("AWAY").unwrap().main = true;
        assert_eq!(main_address().as_deref(), Some("10.0.0.7"), "where it was last");
        test_hub();
        assert_eq!(main_address(), None, "the main hub is on USB, and was never on Wi-Fi");
        state().hubs[0].hub.wifi = Some(HubWifi { address: "10.0.0.8".into(), ..HubWifi::default() });
        assert_eq!(main_address().as_deref(), Some("10.0.0.8"));
        test_over();
    }

    #[test]
    fn a_hub_that_starts_again_goes_on_letting_in() {
        use std::os::unix::net::UnixStream;
        let _turn = test_turn();
        for (role, wanted) in [("main", true), ("extra", false)] {
            state().pairing_until = Some(Instant::now() + Duration::from_secs(90));
            let (mut here, there) = UnixStream::pair().unwrap();
            here.set_read_timeout(Some(Duration::from_millis(20))).unwrap();
            there.set_read_timeout(Some(Duration::from_millis(600))).unwrap();
            let end = Instant::now() + Duration::from_millis(500);
            let talks = std::thread::spawn(move || talk(&mut here, "test", &format!("HELLO:houselights-hub:{HUB_PROGRAM}:A1B2:{role}:Hall"), || Instant::now() < end));
            let mut said = String::new();
            let _ = std::io::Read::read_to_string(&mut &there, &mut said);
            talks.join().unwrap();
            assert_eq!(said.contains("PAIR:90\n"), wanted, "{said}");
            state().hubs.clear();
        }
        test_over();
    }

    /// The old main hub hangs up the moment it is told to step down, before its answer is through.
    #[test]
    fn a_hub_takes_the_place_though_the_old_one_is_gone_at_once() {
        use std::io::BufRead;
        use std::os::unix::net::UnixStream;
        let _turn = test_turn();
        let plug = |id: &'static str, role: &'static str| {
            let (mut here, there) = UnixStream::pair().unwrap();
            here.set_read_timeout(Some(Duration::from_millis(20))).unwrap();
            let end = Instant::now() + Duration::from_secs(4);
            let hello = format!("HELLO:houselights-hub:{HUB_PROGRAM}:{id}:{role}:{id}");
            (std::thread::spawn(move || talk(&mut here, id, &hello, || Instant::now() < end)), there)
        };
        let ((old, old_end), (new, new_end)) = (plug("OLD", "main"), plug("NEW", "extra"));
        let answers = std::thread::spawn(move || {
            let mut said = vec![];
            let mut back = new_end.try_clone().unwrap();
            for line in std::io::BufReader::new(new_end).lines().map_while(Result::ok) {
                let answer = if line == "TAKE:now" { "OK:restarting\n" } else { "OK:ready\n" };
                if line.starts_with("TAKE:") {
                    said.push(line);
                    back.write_all(answer.as_bytes()).unwrap();
                }
            }
            said
        });
        let steps_down = std::thread::spawn(move || {
            let mut back = old_end.try_clone().unwrap();
            for line in std::io::BufReader::new(old_end).lines().map_while(Result::ok) {
                match line.as_str() {
                    "COPY" => back.write_all(b"COPY:1/1:aa\n").unwrap(),
                    "RETIRE" => return back.shutdown(std::net::Shutdown::Both).unwrap(),
                    _ => {}
                }
            }
        });
        let started = Instant::now();
        while state().hubs.len() < 2 {
            assert!(started.elapsed() < Duration::from_secs(2));
            std::thread::sleep(Duration::from_millis(5));
        }
        state().copy = Some(PlaceCopy { hub: "OLD".into(), parts: vec!["1/1:aa".into()], ..PlaceCopy::default() });
        take_place("NEW").unwrap();
        assert!(state().kept.replaced.contains("OLD"), "told again should it come back as a main hub");
        steps_down.join().unwrap();
        old.join().unwrap();
        new.join().unwrap();
        assert_eq!(answers.join().unwrap(), ["TAKE:1/1:aa", "TAKE:now"]);
        test_over();
    }

    /// 1 Jan 2027: two main hubs that both knew the lights. Neither could be picked in the window, and a third that took the place sent only one away.
    #[test]
    fn of_two_main_hubs_only_one_stays() {
        use std::io::BufRead;
        use std::os::unix::net::UnixStream;
        let _turn = test_turn();
        // A hub that answers, and says at the end what it was told of that.
        let plug = |id: &'static str, role: &'static str| {
            let (mut here, there) = UnixStream::pair().unwrap();
            here.set_read_timeout(Some(Duration::from_millis(20))).unwrap();
            let end = Instant::now() + Duration::from_secs(3);
            let hello = format!("HELLO:houselights-hub:{HUB_PROGRAM}:{id}:{role}:{id}");
            std::thread::spawn(move || talk(&mut here, id, &hello, || Instant::now() < end));
            std::thread::spawn(move || {
                let (mut back, mut said) = (there.try_clone().unwrap(), vec![]);
                back.write_all(if role == "main" { &b"LIGHT:FFFFB40E060C0033:1:on\nLIGHTS:4\n"[..] } else { &b"LIGHTS:0\n"[..] }).unwrap();
                for line in std::io::BufReader::new(there).lines().map_while(Result::ok) {
                    let answer = match line.as_str() {
                        "COPY" => "COPY:1/1:aa\n",
                        "RETIRE" | "TAKE:now" => "OK:restarting\n",
                        line if line.starts_with("TAKE:") => "OK:ready\n",
                        _ => continue,
                    };
                    if line != "COPY" {
                        said.push(line);
                    }
                    let _ = back.write_all(answer.as_bytes());
                }
                said
            })
        };
        let here = |count: usize| {
            let started = Instant::now();
            while state().hubs.iter().filter(|c| c.hub.lights.is_some()).count() < count {
                assert!(started.elapsed() < Duration::from_secs(2));
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        let known = |main| KnownHub { name: "Hall".into(), address: String::new(), main };
        // One of the two is picked: it keeps its lights, the other one steps down, and so does one that is away.
        let (a, b) = (plug("AAAA", "main"), plug("BBBB", "main"));
        here(2);
        state().kept.hubs = [("AAAA", true), ("BBBB", true), ("AWAY", true), ("FAR", false)].map(|(id, main)| (id.into(), known(main))).into();
        assert!(building().hubs.iter().all(|h| h.can_take_place && !h.unanswered), "either may stay");
        // Not one that no light answers.
        state().hubs.iter_mut().for_each(|c| c.answered = false);
        assert!(take_place("AAAA").unwrap_err().contains("No light answers"));
        assert!(state().kept.replaced.is_empty() && building().hubs.iter().all(|h| h.unanswered));
        state().hubs.iter_mut().for_each(|c| c.answered = true);
        take_place("AAAA").unwrap();
        assert_eq!(state().kept.replaced.iter().collect::<Vec<_>>(), ["AWAY", "BBBB"]);
        assert_eq!(state().kept.hubs.iter().filter(|(_, hub)| hub.main).map(|(id, _)| id.as_str()).collect::<Vec<_>>(), ["AAAA"]);
        assert!(!building().hubs.iter().any(|h| h.id == "AAAA" && h.can_take_place), "nothing left to choose");
        assert_eq!((a.join().unwrap(), b.join().unwrap()), (vec![], vec!["RETIRE".to_owned()]));
        // A third one takes the place, with a copy that is from neither: both step down, and it gets the newest from one that is there.
        state().hubs.clear();
        state().kept.replaced.clear();
        state().kept.hubs.clear();
        let (a, b, c) = (plug("AAAA", "main"), plug("BBBB", "main"), plug("CCCC", "extra"));
        here(3);
        state().copy = Some(PlaceCopy { hub: "GONE".into(), parts: vec!["1/1:bb".into()], ..PlaceCopy::default() });
        take_place("CCCC").unwrap();
        assert_eq!((a.join().unwrap(), b.join().unwrap()), (vec!["RETIRE".to_owned()], vec!["RETIRE".to_owned()]));
        assert_eq!(c.join().unwrap(), ["TAKE:1/1:aa", "TAKE:now"]);
        assert!(["AAAA", "BBBB"].iter().all(|id| state().kept.replaced.contains(*id)));
        // Taken off the list while another one is the main hub: it steps down if it ever comes back. The only main hub does not.
        state().hubs.clear();
        state().kept.replaced.clear();
        state().kept.hubs = [("AAAA", true), ("BBBB", true)].map(|(id, main)| (id.into(), known(main))).into();
        forget_hub("AAAA").unwrap();
        forget_hub("BBBB").unwrap();
        assert_eq!(state().kept.replaced.iter().collect::<Vec<_>>(), ["AAAA"]);
        state().kept.replaced.clear();
        state().kept.lights.remove("FFFFB40E060C0033:1");
        state().copy = None;
        test_over();
    }

    #[test]
    fn a_building_has_one_main_hub_and_helpers_join_it() {
        let _turn = test_turn();
        test_hub();
        state().hubs[0].hub.lights = Some(0);
        assert!(set_main("TEST", false).unwrap_err().contains("main hub to join"), "the only main hub keeps its lights");
        let second = Hub { id: "SECOND".into(), name: "Office".into(), main: true, program: "2".into(), ..Hub::default() };
        state().hubs.push(Connected::new("wifi:SECOND", second));
        assert!(set_main("SECOND", false).is_err(), "it has not said how many lights it has");
        hear(&mut state(), "wifi:SECOND", "LIGHTS:2");
        assert!(set_main("SECOND", false).unwrap_err().contains("has lights"));
        hear(&mut state(), "wifi:SECOND", "LIGHTS:0");
        set_main("SECOND", false).unwrap();
        let asked: Vec<Vec<String>> = state().hubs.iter().map(|c| c.out.clone()).collect();
        assert_eq!(asked, [["PAIR:120\n"], ["MAIN:0\n"]]);
        assert!(building().pairing);
        state().hubs[1].hub.main = false;
        assert!(set_main("SECOND", true).unwrap_err().contains("Test is the main hub already"));
        // The main one is unplugged: it is still the main one, until somebody takes it off the list.
        state().hubs[0].hub.main = false;
        state().hubs[1].out.clear();
        state().kept.hubs.insert("GONE".into(), KnownHub { name: "Hall".into(), address: String::new(), main: true });
        assert!(set_main("SECOND", true).unwrap_err().contains("Hall, which does not answer"));
        assert!(state().hubs[1].out.is_empty());
        state().kept.hubs.remove("GONE");
        set_main("SECOND", true).unwrap();
        assert_eq!(state().hubs[1].out, ["MAIN:1\n"]);
        // Switches are asked through the main hub, whichever connected first.
        state().hubs[1].hub.main = true;
        state().hubs[1].out.clear();
        state().kept.lights.insert("00124b0001".into(), Given::default());
        set(&["00124b0001".into()], true).unwrap();
        assert_eq!(state().hubs[1].out, ["SET:00124b0001:on\n"]);
        state().kept.lights.remove("00124b0001");
        test_over();
    }

    #[test]
    fn an_extra_hub_learns_the_lights_and_stands_in() {
        let _turn = test_turn();
        test_hub();
        test_light("00158D0001A2B3C4:1", "Ceiling", "Lobby", false);
        test_light("00158D0001A2B3C5:1", "Lamp", "Lobby", false);
        let extra = Hub { id: "EXTRA".into(), name: "Second".into(), program: HUB_PROGRAM.to_string(), ..Hub::default() };
        state().hubs.push(Connected::new("wifi:EXTRA", extra));
        let say = |line: &str| {
            hear(&mut state(), "wifi:EXTRA", line);
            std::mem::take(&mut state().hubs[1].out)
        };
        let know = "KNOW:00158D0001A2B3C4:1,00158D0001A2B3C5:1\n";
        assert_eq!(say("STANDBY:0:1"), [know]);
        assert_eq!(state().hubs[1].hub.stands_in, None);
        assert_eq!(say("STANDBY:2:1"), Vec::<String>::new());
        assert_eq!(state().hubs[1].hub.stands_in, Some(false));
        say("STANDBY:2:2");
        assert!(state().hubs[1].hub.not_joined);
        assert_eq!(state().hubs[1].hub.stands_in, Some(false), "it stands in for nobody");
        say("STANDBY:2:1");
        assert!(!state().hubs[1].hub.not_joined);
        forget("00158D0001A2B3C5:1").unwrap();
        state().hubs[1].out.clear();
        assert_eq!(say("STANDBY:2:1"), ["KNOW:00158D0001A2B3C4:1\n"], "told again when they change");
        // The main one does it while it is there, then the other.
        set(&["00158D0001A2B3C4:1".into()], true).unwrap();
        assert!(state().hubs[1].out.is_empty());
        // It does not answer through the main one: the other is asked too, once, and then of every change while it may still be trying.
        let too = || {
            ask_too(&mut state());
            std::mem::take(&mut state().hubs[1].out)
        };
        assert!(too().is_empty(), "not at once");
        let late = |by: Duration| state().heard.get_mut("00158D0001A2B3C4:1").unwrap().asked.as_mut().unwrap().1 -= by;
        late(ASK_TOO);
        assert_eq!(too(), ["SET:00158D0001A2B3C4:1:on\n"]);
        assert!(too().is_empty());
        state().hubs[0].out.clear();
        set(&["00158D0001A2B3C4:1".into()], false).unwrap();
        assert_eq!(state().hubs.iter_mut().map(|c| std::mem::take(&mut c.out)).collect::<Vec<_>>(), [["SET:00158D0001A2B3C4:1:off\n"]; 2]);
        let is = || state().heard["00158D0001A2B3C4:1"].on;
        assert_eq!(is(), Some(false));
        hear(&mut state(), "wifi:EXTRA", "LIGHT:00158D0001A2B3C4:1:on");
        assert_eq!(is(), Some(false), "not what was asked, so an old word");
        set(&["00158D0001A2B3C4:1".into()], true).unwrap();
        hear(&mut state(), "wifi:EXTRA", "LIGHT:00158D0001A2B3C4:1:on");
        assert_eq!(is(), Some(true), "it helped");
        assert!(too().iter().all(|line| line.ends_with(":on\n")));
        assert!(too().is_empty(), "it has answered");
        hear(&mut state(), "wifi:EXTRA", "LIGHT:00158D0001A2B3C4:1:off");
        assert_eq!(is(), Some(true), "from its list");
        let cable = Hub { usb: true, ..state().hubs[1].hub.clone() };
        state().hubs.push(Connected::new("/dev/cu.extra", cable));
        assert_eq!(building().hubs.iter().map(|h| (h.id.as_str(), h.usb)).collect::<Vec<_>>(), [("TEST", false), ("EXTRA", true)], "each hub once");
        state().hubs.pop();
        state().hubs.remove(0);
        hear(&mut state(), "wifi:EXTRA", "STANDBY:1:0");
        assert_eq!(state().hubs[0].hub.stands_in, Some(true));
        set(&["00158D0001A2B3C4:1".into()], false).unwrap();
        assert_eq!(state().hubs[0].out, ["SET:00158D0001A2B3C4:1:off\n"]);
        test_over();
    }

    #[test]
    fn the_board_that_does_the_wifi_is_updated_too() {
        let _turn = test_turn();
        test_hub();
        state().hubs[0].hub = Hub { id: "A1B2".into(), main: true, program: HUB_PROGRAM.to_string(), usb: true, ..Hub::default() };
        let device = state().hubs[0].device.clone();
        let say = |line: &str| {
            hear(&mut state(), &device, line);
            building().hubs[0].clone()
        };
        assert!(!say("FRONT:1\tesp32").can_update, "no Wi-Fi, no way to it");
        let hub = say("WIFI:xiao\ton\t10.0.0.7\t-61\tChurch");
        assert!(hub.can_update && hub.two_boards && update_port("A1B2").is_none(), "the hub itself has its program");
        assert!(say(&format!("HELLO:houselights-hub:{HUB_PROGRAM}:A1B2:main:Hall")).can_update, "not forgotten with the next word");
        assert!(!say(&format!("FRONT:{FRONT_PROGRAM}\tesp32")).can_update && !say("FRONT:1\tunknown").can_update);
        assert!(!say("FRONT:\t").two_boards);
        say("HELLO:houselights-hub:11:A1B2:main:Hall");
        assert_eq!(update_port("A1B2"), Some(device.clone()));
        test_over();
    }

    #[test]
    fn the_hub_program_here_is_the_one_in_the_firmware() {
        let source = include_str!("../../../hub/firmware/src/main.cpp");
        assert!(source.contains(&format!("static const char *VERSION = \"{HUB_PROGRAM}\";")));
        assert!(source.contains(&format!("WIFI_PORT = {WIFI_PORT};")));
        // An ESP32 program, for the C5 (chip 23) or the C6 (chip 13), that knows its board and Wi-Fi.
        for (program, chip, board) in [(UPDATE_XIAO, 23, &b"xiao\0"[..]), (UPDATE_C6MINI, 13, b"c6mini\0")] {
            assert_eq!((program[0], u16::from_le_bytes([program[12], program[13]])), (0xE9, chip));
            for word in [b"CHALLENGE:", board] {
                assert!(program.windows(word.len()).any(|w| w == word));
            }
        }
        let front = include_str!("../../../hub/front/src/main.cpp");
        assert!(front.contains(&format!("static const char *VERSION = \"{FRONT_PROGRAM}\";")) && front.contains(&format!("PORT = {WIFI_PORT};")));
        for (program, chip, board) in [(UPDATE_FRONT_ESP32, 0, &b"esp32\0"[..]), (UPDATE_FRONT_C3, 5, b"c3\0")] {
            assert_eq!((program[0], u16::from_le_bytes([program[12], program[13]])), (0xE9, chip));
            assert!(program.windows(board.len()).any(|w| w == board));
        }
    }

    /// The hub's own program, running on this Mac with a made-up plug: set up over "USB", unplugged, found over Wi-Fi, updated.
    ///     bash hub/firmware/host/run.sh --build && cargo test --lib real_hub -- --ignored --nocapture
    #[test]
    #[ignore = "needs hub/firmware/host/run.sh --build, and port 7703"]
    fn a_real_hub_program_takes_the_place_of_another() {
        use std::os::fd::AsRawFd;
        use std::process::{Child, Command, Stdio};
        use std::sync::atomic::{AtomicBool, Ordering};
        struct Cable(Child);
        impl Read for Cable {
            fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
                match self.0.stdout.as_mut().unwrap().read(buffer) {
                    Ok(0) => Err(ErrorKind::UnexpectedEof.into()),
                    Err(e) => {
                        std::thread::sleep(Duration::from_millis(5));
                        Err(e)
                    }
                    read => read,
                }
            }
        }
        impl Write for Cable {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                self.0.stdin.as_mut().unwrap().write(bytes)
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        static PLUGGED: AtomicBool = AtomicBool::new(true);
        let _turn = test_turn();
        test_over();
        let folder = std::env::temp_dir().join(format!("houselights-two-hubs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        // A hub that starts again whenever it stops, as one does that has power.
        let plug_in = |which: &'static str, first_role: &'static str| {
            let place = folder.join(which);
            std::fs::create_dir_all(&place).unwrap();
            std::thread::spawn(move || {
                let mut role = first_role;
                while PLUGGED.load(Ordering::Relaxed) {
                    let mut command = Command::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../hub/firmware/.pio/host/hub"));
                    command.current_dir(&place).env("HUB_KEEP", "1").stdin(Stdio::piped()).stdout(Stdio::piped());
                    if which == "A1B2C3D4E5F7" {
                        command.env("HUB_OTHER", "1");
                    }
                    let hub = command.spawn().unwrap();
                    // SAFETY: a descriptor that `hub` keeps open.
                    unsafe { libc::fcntl(hub.stdout.as_ref().unwrap().as_raw_fd(), libc::F_SETFL, libc::O_NONBLOCK) };
                    let mut cable = Cable(hub);
                    talk(&mut cable, which, &format!("HELLO:houselights-hub:{HUB_PROGRAM}:{which}:{role}:{which}"), || PLUGGED.load(Ordering::Relaxed));
                    role = "extra";
                    let _ = cable.0.kill();
                    let _ = cable.0.wait();
                }
            })
        };
        use_folder(&folder);
        let until = |what: &str, done: &dyn Fn(&Building) -> bool| {
            let started = Instant::now();
            while !done(&building()) {
                assert!(started.elapsed() < Duration::from_secs(20), "{what}: {:#?}", building());
                std::thread::sleep(Duration::from_millis(10));
            }
            println!("{what} after {:.1} s", started.elapsed().as_secs_f32());
        };
        let is = |b: &Building, id: &str, main: bool| b.hubs.iter().any(|h| h.id == id && h.main == main && h.wifi.is_some());
        let (first, second) = ("A1B2C3D4E5F6", "A1B2C3D4E5F7");
        let hubs = [plug_in(first, "main"), plug_in(second, "main")];
        until("both are there", &|b| is(b, first, true) && is(b, second, true) && b.hubs.iter().all(|h| h.lights == Some(0)));
        for id in [first, second] {
            set_wifi(id, "Church", "long enough").unwrap();
        }
        pair(true).unwrap();
        until("the plugs joined", &|b| b.lights.len() == 2);
        let (main, spare) = if state().hubs.iter().any(|c| c.hub.id == first && c.hub.lights > Some(0)) { (first, second) } else { (second, first) };
        // A new board without lights may take the place at once; here it is a repeater first.
        set_main(spare, false).unwrap();
        until("one is a repeater", &|b| is(b, spare, false) && is(b, main, true));
        pair(false).unwrap();
        until("there is a copy", &|b| b.hubs.iter().any(|h| h.id == spare && h.can_take_place));
        for (from, to) in [(main, spare), (spare, main)] {
            until("it can", &|b| b.hubs.iter().any(|h| h.id == to && h.can_take_place && h.stands_in.is_some()));
            take_place(to).unwrap();
            until("they changed places", &|b| is(b, to, true) && is(b, from, false) && b.hubs.iter().any(|h| h.id == to && h.lights == Some(2)));
            until("the old one is let in", &|b| b.pairing);
            assert!(state().kept.replaced.is_empty());
            pair(false).unwrap();
            let light = building().lights[0].id.clone();
            for on in [true, false] {
                set(&[light.clone()], on).unwrap();
                until("a light answers", &|b| b.lights[0].on == Some(on));
            }
        }
        let copy = std::fs::metadata(folder.join(COPY_FILE)).unwrap();
        assert_eq!(std::os::unix::fs::PermissionsExt::mode(&copy.permissions()) & 0o777, 0o600);
        PLUGGED.store(false, Ordering::Relaxed);
        for hub in hubs {
            hub.join().unwrap();
        }
        test_over();
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    #[ignore = "needs hub/firmware/host/run.sh --build, and port 7703"]
    fn the_real_hub_program_goes_from_usb_to_wifi() {
        use std::os::fd::AsRawFd;
        use std::process::{Child, Command, Stdio};
        use std::sync::atomic::{AtomicBool, Ordering};
        struct Cable(Child);
        impl Read for Cable {
            fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
                let result = self.0.stdout.as_mut().unwrap().read(buffer);
                if result.is_err() {
                    std::thread::sleep(Duration::from_millis(10));
                }
                result
            }
        }
        impl Write for Cable {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                self.0.stdin.as_mut().unwrap().write(bytes)
            }
            fn flush(&mut self) -> std::io::Result<()> {
                self.0.stdin.as_mut().unwrap().flush()
            }
        }
        let _turn = test_turn();
        let until = |what: &str, done: &dyn Fn(&Building) -> bool| {
            let started = Instant::now();
            while !done(&building()) {
                assert!(started.elapsed() < Duration::from_secs(20), "{what}: {:?}", building());
                std::thread::sleep(Duration::from_millis(10));
            }
            println!("{what} after {:.1} s", started.elapsed().as_secs_f32());
        };
        let folder = std::env::temp_dir().join(format!("houselights-hub-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let program = concat!(env!("CARGO_MANIFEST_DIR"), "/../../hub/firmware/.pio/host/hub");
        let hub = Command::new(program).current_dir(&folder).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let out = hub.stdout.as_ref().unwrap().as_raw_fd();
        // SAFETY: a descriptor that `hub` keeps open.
        unsafe { libc::fcntl(out, libc::F_SETFL, libc::O_NONBLOCK) };
        static PLUGGED: AtomicBool = AtomicBool::new(true);
        let cable = std::thread::spawn(move || {
            let mut cable = Cable(hub);
            let id = "A1B2C3D4E5F6";
            talk(&mut cable, "/dev/cu.test", &format!("HELLO:houselights-hub:{HUB_PROGRAM}:{id}:main:Hub"), || PLUGGED.load(Ordering::Relaxed));
            cable.0
        });
        until("its Wi-Fi is off", &|b| b.hubs.iter().any(|h| h.wifi.as_ref().is_some_and(|w| w.state == "off")));
        let id = building().hubs[0].id.clone();
        set_wifi(&id, "Church", "wrong password").unwrap();
        until("wrong password", &|b| b.hubs[0].wifi.as_ref().unwrap().state == "wrong-password");
        set_wifi(&id, "Church", "long enough").unwrap();
        until("on Wi-Fi", &|b| b.hubs[0].wifi.as_ref().unwrap().state == "on");
        name_hub(&id, "Front hall").unwrap();
        pair(true).unwrap();
        until("the plug joined", &|b| !b.lights.is_empty() && b.hubs[0].name == "Front hall");
        let every_day = |at: &str| RoomTime { at: at.into(), days: (1..=7).collect(), on: true, ..RoomTime::default() };
        set_times(vec![every_day("22:00"), every_day("08:15")]).unwrap();
        until("it knows its times", &|b| b.clock.as_ref().is_some_and(|c| c.told && c.knows_time && c.next > 0));
        // It comes to the same sunset as this Mac does.
        let by_sun = |days: Vec<u8>, sun| RoomTime { sun: Some(sun), from: 30, days, ..every_day("22:00") };
        for sun in [times::Sun::Set, times::Sun::Rise] {
            set_times(vec![by_sun(vec![], sun), by_sun((1..=7).collect(), sun)]).unwrap();
            until("it knows the sun", &|b| b.clock.as_ref().is_some_and(|c| c.told && c.sun && c.rows == [1]));
        }
        set_times(vec![every_day("22:00"), every_day("08:15")]).unwrap();
        until("the clock again", &|b| b.clock.as_ref().is_some_and(|c| c.told && b.sun.is_none() && c.rows.len() == 1));
        let next = building().clock.unwrap().next;
        // It reckons in this Mac's own time zone.
        let next_here = chrono::DateTime::from_timestamp(next, 0).unwrap().with_timezone(&chrono::Local).format("%H:%M").to_string();
        assert!(["22:00", "08:15"].contains(&next_here.as_str()), "{next_here}");
        skip_time(next, true).unwrap();
        until("it leaves one out", &|b| b.clock.as_ref().is_some_and(|c| c.skipped == next));

        find_wireless();
        std::thread::sleep(Duration::from_secs(2));
        assert!(building().hubs[0].usb, "USB comes first");
        PLUGGED.store(false, Ordering::Relaxed);
        let mut hub = cable.join().unwrap();
        until("found on Wi-Fi", &|b| b.hubs.iter().any(|h| !h.usb));
        let light = building().lights[0].id.clone();
        for on in [true, false] {
            set(&[light.clone()], on).unwrap();
            until("the plug did it", &|b| b.lights[0].on == Some(on));
        }
        state().hubs[0].hub.board = "xiao".into();
        state().hubs[0].hub.program = "11".into();
        update(&id).unwrap();
        assert_eq!(hub.wait().unwrap().code(), Some(7), "it restarts");
        assert!(std::fs::read(folder.join("update.bin")).unwrap() == UPDATE_XIAO);
        until("missed", &|b| b.hubs.is_empty() && b.away.len() == 1);
        std::fs::remove_dir_all(&folder).unwrap();
        forget_hub(&id).unwrap();
        test_over();
    }
}

#[cfg(test)]
mod ha_tests;
