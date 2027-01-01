//! The web remote: a page that phones and tablets on the same network open in a browser to press
//! scene buttons, set the master and black out. It asks for the show's PIN first, and does nothing
//! else. Runs on the `web` thread and follows the show's web settings as they change, like OSC.

use std::collections::HashMap;
use std::io::Read;
use std::net::{IpAddr, Ipv4Addr, TcpListener};
use std::os::fd::AsRawFd;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::{Duration, Instant};

use serde::Serialize;
mod http;
use http::{Connection, Header, Method, Request, Response, Step};

use crate::Engine;
use crate::osc::Recorder;
use crate::rig::CheckStep;
use crate::show::{Action, Show, Target, WebSettings};

const PAGE: &str = include_str!("web_remote.html");
/// The app's icon, for the PIN screen, the browser tab and a phone's home screen (180 px, as iPhones use).
const ICON: &[u8] = include_bytes!("phone-icon.png");
/// For phones and computers that install the page as an app: full squares, and one with room for a round cut.
const ICON_192: &[u8] = include_bytes!("phone-icon-192.png");
const ICON_512: &[u8] = include_bytes!("phone-icon-512.png");
const ICON_ROUND: &[u8] = include_bytes!("phone-icon-round.png");
/// What makes the page an app of its own on a home screen, without the browser's bars.
const MANIFEST: &str = r##"{"name":"LightUsher","short_name":"LightUsher","id":"/","start_url":"/","scope":"/","display":"standalone","background_color":"#111317","theme_color":"#111317","icons":[{"src":"icon-192.png","sizes":"192x192","type":"image/png"},{"src":"icon-512.png","sizes":"512x512","type":"image/png"},{"src":"icon-round.png","sizes":"512x512","type":"image/png","purpose":"maskable"}]}"##;
/// Where the page's words in other languages go, in a `<script type="application/json">` element.
const TEXTS_MARKER: &str = "/*TEXTS*/{}";
/// The phone remote's words by language code, as JSON with no `<` in it, from the app's language packs. Empty: the
/// page's own English only.
static TEXTS: std::sync::RwLock<String> = std::sync::RwLock::new(String::new());

/// Gives the phone remote its words in other languages: JSON of language code to key to text, which must not contain
/// `<`. The page picks the phone's own language, else English.
pub fn set_phone_texts(json: String) {
    *TEXTS.write().unwrap_or_else(|e| e.into_inner()) = json.replace('<', "\\u003c");
}

/// What somebody with a phone says about a light during Check the lights.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Told {
    /// What it is, in plain words.
    About(String),
    /// Where its light falls on the plan.
    Lands(crate::show::Landing),
}

/// Puts that in the show: the light's id, and what was said.
type Describe = Arc<dyn Fn(&str, Told) -> Result<(), String> + Send + Sync>;
static DESCRIBE: std::sync::RwLock<Option<Describe>> = std::sync::RwLock::new(None);
/// The padlock on the Mac: phones then change nothing in the show either.
static EDITING_LOCKED: AtomicBool = AtomicBool::new(false);

/// How phones change what the show says of a light. The app gives this, because its undo and saving are not the engine's.
pub fn on_describe(change: impl Fn(&str, Told) -> Result<(), String> + Send + Sync + 'static) {
    *DESCRIBE.write().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(change));
}

pub fn set_editing_locked(locked: bool) {
    EDITING_LOCKED.store(locked, Ordering::Relaxed);
}

fn describer() -> Option<Describe> {
    if EDITING_LOCKED.load(Ordering::Relaxed) { return None; }
    DESCRIBE.read().unwrap_or_else(|e| e.into_inner()).clone()
}

/// What ProPresenter is showing (see [`set_pro_presenter`]).
static PRO_PRESENTER: std::sync::OnceLock<Box<dyn Fn() -> Option<String> + Send + Sync>> = std::sync::OnceLock::new();

/// Lets phones see what ProPresenter is showing: `None` while it is not connected.
pub fn set_pro_presenter(words: impl Fn() -> Option<String> + Send + Sync + 'static) {
    let _ = PRO_PRESENTER.set(Box::new(words));
}

/// The page, with the words from [`set_phone_texts`].
fn remote_page() -> String {
    let texts = TEXTS.read().unwrap_or_else(|e| e.into_inner());
    PAGE.replacen(TEXTS_MARKER, if texts.is_empty() { "{}" } else { &texts }, 1)
}
/// Wrong PINs from one device before it has to wait.
const ATTEMPTS: u32 = 5;
const LOCKOUT: Duration = Duration::from_secs(60);
/// Biggest request body read. An action is a few dozen bytes.
const BODY_LIMIT: u64 = 4096;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum WebState {
    Off,
    /// `addresses` are this Mac's network addresses, for typing into a phone.
    /// `name` is its name there (`something.local`), which stays when the address changes: for a phone's home screen.
    Listening { port: u16, addresses: Vec<String>, name: Option<String> },
    Failed { port: u16, reason: String },
}

pub struct WebRemote {
    state: Arc<Mutex<WebState>>,
    /// Touch panels on Wi-Fi, by address: when each last asked, and its program version and board.
    panels: Arc<Mutex<Seen>>,
}

/// A touch panel that talks to LightUsher over Wi-Fi.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WifiPanel {
    pub address: String,
    /// Since it last asked. A working panel asks every second.
    pub seconds: u64,
    /// Its program version and board, from version 9 on; its chip's id and its name from version 11; empty before.
    pub version: String,
    pub board: String,
    pub id: String,
    pub name: String,
    pub about: String,
    /// "house" or "booth" (version 13; house before).
    pub role: crate::show::PanelRole,
    /// It has room to take a program over Wi-Fi (says so from version 18).
    pub ota: bool,
    /// It has LightUsher's panel key, so LightUsher can update and set it up over Wi-Fi (says so from version 25).
    pub key: bool,
    /// Its Wi-Fi signal in dBm, as it last said (from version 41): about -50 strong, below -75 weak.
    pub signal: Option<i32>,
}

/// When each panel last asked, and what it said about itself: version, board, id, name, description, place.
type Seen = HashMap<IpAddr, (Instant, [String; 9])>;

/// A Wi-Fi panel quiet this long has missed many polls (it asks every second): worth a line in the service log.
const PANEL_QUIET: Duration = Duration::from_secs(20);

/// Writes Wi-Fi panels appearing, going quiet and answering again in the service log, every few seconds, for as long
/// as the web remote is there. Only reads the list, briefly.
fn watch_panels(panels: &std::sync::Weak<Mutex<Seen>>) {
    let (mut known, mut quiet) = (std::collections::HashSet::new(), std::collections::HashSet::new());
    while let Some(panels) = panels.upgrade() {
        let news = panel_news(&lock(&panels), &mut known, &mut quiet, Instant::now());
        drop(panels);
        news.into_iter().for_each(crate::journal::note);
        std::thread::sleep(Duration::from_secs(5));
    }
}

/// What changed since the last look: a panel new on Wi-Fi, one gone quiet, one answering again.
fn panel_news(seen: &Seen, known: &mut std::collections::HashSet<IpAddr>, quiet: &mut std::collections::HashSet<IpAddr>, now: Instant) -> Vec<String> {
    let mut news = vec![];
    for (address, (at, said)) in seen {
        let label = [&said[3], &said[2]].into_iter().find(|s| !s.is_empty()).map_or_else(|| address.to_string(), |s| s.clone());
        let silent = now.saturating_duration_since(*at) >= PANEL_QUIET;
        if known.insert(*address) && !silent {
            news.push(format!("Panel {label}: on Wi-Fi ({address}, program {})", said[0]));
        } else if silent && quiet.insert(*address) {
            news.push(format!("Panel {label}: NOT HEARD on Wi-Fi for {} s (fine if it is on USB now)", PANEL_QUIET.as_secs()));
        } else if !silent && quiet.remove(address) {
            news.push(format!("Panel {label}: answering on Wi-Fi again"));
        }
    }
    known.retain(|a| seen.contains_key(a));
    quiet.retain(|a| seen.contains_key(a));
    news
}

impl WebRemote {
    /// Serves until the engine is dropped. Incoming presses are written to the OSC screen's list.
    pub fn start(engine: &Arc<Engine>, recorder: Recorder) -> std::io::Result<Self> {
        let state = Arc::new(Mutex::new(WebState::Off));
        let panels = Arc::new(Mutex::new(HashMap::new()));
        std::thread::Builder::new().name("web".into()).spawn({
            let (engine, state, panels) = (Arc::downgrade(engine), state.clone(), panels.clone());
            move || serve(&engine, &state, &panels, &recorder)
        })?;
        std::thread::Builder::new().name("wifi-panels".into()).spawn({
            let panels = Arc::downgrade(&panels);
            move || watch_panels(&panels)
        })?;
        Ok(Self { state, panels })
    }

    /// Panels on Wi-Fi heard from in the last ten minutes, most recent first.
    pub fn wifi_panels(&self) -> Vec<WifiPanel> {
        let mut panels = lock(&self.panels);
        panels.retain(|_, (seen, _)| seen.elapsed() < Duration::from_secs(600));
        let mut list: Vec<WifiPanel> = panels
            .iter()
            .map(|(address, (seen, [version, board, id, name, about, role, ota, key, rssi]))| WifiPanel {
                address: address.to_string(),
                seconds: seen.elapsed().as_secs(),
                version: version.clone(),
                board: board.clone(),
                id: id.clone(),
                name: name.clone(),
                about: about.clone(),
                role: crate::show::PanelRole::from_word(role),
                ota: ota == "1",
                key: key == "1",
                signal: rssi.parse().ok().filter(|dbm| (-120..0).contains(dbm)),
            })
            .collect();
        list.sort_by_key(|p| p.seconds);
        list
    }

    pub fn state(&self) -> WebState {
        match lock(&self.state).clone() {
            // Asked each time, since the Mac can move to another network while running.
            WebState::Listening { port, .. } => WebState::Listening { port, addresses: addresses(), name: name() },
            other => other,
        }
    }
}

/// `Booth%20left` to `Booth left`. Bad escapes are kept as they are.
fn percent_decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = bytes.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
        let (byte, used) = match (bytes[i], hex) {
            (b'%', Some(b)) => (b, 3),
            (b'+', _) => (b' ', 1),
            (b, _) => (b, 1),
        };
        out.push(byte);
        i += used;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

/// The port to listen on, if the remote is on.
fn endpoint(settings: &WebSettings) -> Option<u16> {
    (settings.enabled && !settings.pin.is_empty()).then_some(settings.port)
}

/// Requests are read in full on the accepting thread, without waiting, and only then answered by a few workers. So a
/// phone or panel that stops halfway through sending holds up nothing but itself: the workers never wait on a client.
/// When all are busy and the queue is full, the answer is "busy" at once rather than a wait.
const WORKERS: usize = 4;
const QUEUE: usize = 16;
/// Connections still arriving, at most. Each device may have only `http::PER_DEVICE` of them.
const ARRIVING: usize = 64;
/// Connections about to be told "busy" that may finish sending first, and how long they have. Closing while a request is
/// still on its way breaks the connection, and the phone may then never see the answer. Any more are refused at once.
const REFUSING: usize = 8;
const REFUSE_WITHIN: Duration = Duration::from_millis(100);
/// New connections taken per round, so a flood of them cannot keep the requests already arriving from being read.
const ACCEPT_PER_ROUND: usize = 16;

fn serve(engine: &Weak<Engine>, state: &Mutex<WebState>, panels: &Arc<Mutex<Seen>>, recorder: &Recorder) {
    let mut server: Option<TcpListener> = None;
    let mut active = Arc::new(AtomicBool::new(true));
    let mut bound = None;
    let guard = Arc::new(Mutex::new(Guard::default()));
    let open: http::Open = Arc::default();
    let mut failures = 0u32;
    let mut arriving: Vec<Connection> = Vec::new();
    let mut refusing: Vec<Connection> = Vec::new();
    let (hand_over, queue) = std::sync::mpsc::sync_channel::<Connection>(QUEUE);
    let queue = Arc::new(Mutex::new(queue));
    for n in 0..WORKERS {
        let (engine, queue, guard, panels, recorder) = (engine.clone(), queue.clone(), guard.clone(), panels.clone(), recorder.clone());
        let worker = move || {
            loop {
                // The queue's lock is let go at the end of this statement, before the request is answered. Ends when
                // `serve` returns and drops `hand_over`.
                let Ok(request) = lock(&queue).recv() else { return };
                let Ok(request) = request.request() else { continue };
                let Some(engine) = engine.upgrade() else { return };
                respond(request, &engine, &guard, &panels, &recorder);
            }
        };
        if let Err(e) = std::thread::Builder::new().name(format!("web-{n}")).spawn(worker) {
            *lock(state) = WebState::Failed { port: 0, reason: format!("Could not start: {e}") };
            return;
        }
    }
    loop {
        let wanted = match engine.upgrade() {
            Some(engine) => endpoint(&engine.show().web),
            None => {
                active.store(false, Ordering::Relaxed);
                return;
            }
        };
        if wanted != bound || (wanted.is_some() && server.is_none()) {
            // Close the old one first: the port may be the same.
            active.store(false, Ordering::Relaxed);
            drop(server.take());
            active = Arc::new(AtomicBool::new(true));
            bound = wanted;
            *lock(state) = match wanted {
                None => WebState::Off,
                Some(port) => match TcpListener::bind((crate::network::everywhere(), port)).and_then(|listener| {
                    listener.set_nonblocking(true)?;
                    Ok(listener)
                }) {
                    Ok(new) => {
                        let port = new.local_addr().map_or(port, |address| address.port());
                        server = Some(new);
                        WebState::Listening { port, addresses: vec![], name: None }
                    }
                    Err(e) if e.to_string().contains("in use") => {
                        WebState::Failed { port, reason: "Another app is already using this port".into() }
                    }
                    Err(e) => WebState::Failed { port, reason: e.to_string() },
                },
            };
        }
        let Some(listener) = &server else {
            arriving.clear();
            refusing.clear();
            std::thread::sleep(Duration::from_millis(500));
            continue;
        };
        let mut moved = false;
        // Take the connections waiting to be accepted, a round's worth at a time.
        for _ in 0..ACCEPT_PER_ROUND {
            match listener.accept() {
                Ok((stream, peer)) => {
                    failures = 0;
                    moved = true;
                    // One device with too many connections open gets "busy" at once, so it cannot crowd out others.
                    let crowded = arriving.len() >= ARRIVING
                        || lock(&open).get(&http::device(&stream, peer)).is_some_and(|n| *n >= http::PER_DEVICE);
                    if crowded {
                        match Connection::new(stream, active.clone(), None) {
                            Ok(connection) if refusing.len() < REFUSING => refusing.push(connection),
                            Ok(connection) => connection.busy(),
                            Err(_) => {}
                        }
                    } else if let Ok(connection) = Connection::new(stream, active.clone(), Some(&open)) {
                        arriving.push(connection);
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                // A client that connected and left before being accepted: nothing to do.
                Err(e) if matches!(e.kind(), std::io::ErrorKind::ConnectionAborted | std::io::ErrorKind::ConnectionReset | std::io::ErrorKind::Interrupted) => {}
                Err(_) => {
                    // Out of file descriptors or the like: wait and keep the listener (and every request in progress).
                    // Only a listener that keeps failing for about 10 s is opened again.
                    failures += 1;
                    std::thread::sleep(Duration::from_millis(50));
                    if failures >= 200 {
                        failures = 0;
                        active.store(false, Ordering::Relaxed);
                        server = None;
                    }
                    break;
                }
            }
        }
        // Read what has arrived on each; hand complete requests to the workers.
        let mut i = 0;
        while i < arriving.len() {
            match arriving[i].gather() {
                Step::Waiting => i += 1,
                Step::Gone => {
                    arriving.swap_remove(i);
                    moved = true;
                }
                Step::Ready => {
                    moved = true;
                    if let Err(std::sync::mpsc::TrySendError::Full(connection)) = hand_over.try_send(arriving.swap_remove(i)) {
                        connection.busy();
                    }
                }
            }
        }
        let mut i = 0;
        while i < refusing.len() {
            match refusing[i].gather() {
                Step::Waiting if refusing[i].age() < REFUSE_WITHIN => i += 1,
                Step::Gone => drop(refusing.swap_remove(i)),
                Step::Waiting | Step::Ready => refusing.swap_remove(i).busy(),
            }
        }
        if !moved && let Some(listener) = &server {
            wait_for_more(listener, arriving.iter().chain(&refusing));
        }
    }
}

/// Sleeps until someone connects or sends more, or for a moment: then it is time to look whether the settings changed
/// or a slow connection has had its time.
fn wait_for_more<'a>(listener: &TcpListener, arriving: impl Iterator<Item = &'a Connection>) {
    let sockets = std::iter::once(listener.as_raw_fd()).chain(arriving.map(Connection::socket));
    let mut sockets: Vec<libc::pollfd> = sockets.map(|fd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 }).collect();
    let most = if sockets.len() == 1 { 250 } else { 50 };
    // SAFETY: the pointer and count are those of a list that outlives the call, and its sockets stay open meanwhile.
    let answer = unsafe { libc::poll(sockets.as_mut_ptr(), sockets.len() as libc::nfds_t, most) };
    if answer < 0 {
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Counts wrong PINs per device, so that guessing a 4-digit PIN takes days rather than seconds.
#[derive(Default)]
struct Guard {
    misses: HashMap<IpAddr, (u32, Instant)>,
}

impl Guard {
    fn locked(&mut self, from: IpAddr, now: Instant) -> bool {
        self.misses.retain(|_, (_, last)| now.duration_since(*last) < LOCKOUT);
        self.misses.get(&from).is_some_and(|(count, _)| *count >= ATTEMPTS)
    }

    fn miss(&mut self, from: IpAddr, now: Instant) {
        let entry = self.misses.entry(from).or_insert((0, now));
        *entry = (entry.0 + 1, now);
    }

    fn pass(&mut self, from: IpAddr) {
        self.misses.remove(&from);
    }
}

/// What the page shows.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    name: String,
    scenes: Vec<Button>,
    active: Vec<String>,
    /// 0 to 1.
    master: f32,
    blackout: bool,
    /// Panic's look is on (house lights full): shown, never offered, on phones.
    panic: bool,
    /// The lights' interface came loose: what is pressed does not reach them now.
    lost: bool,
    /// The example service is open: nothing that is pressed reaches the stage.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    example: bool,
    /// The look before the last press can be gone back to.
    before: bool,
    /// The safe look, when one is chosen: its scene's name, and whether it is on.
    #[serde(skip_serializing_if = "Option::is_none")]
    safe: Option<Safe>,
    /// How bright the house lights are set, 0 to 1, when the show has any (then the page shows their fader).
    #[serde(skip_serializing_if = "Option::is_none")]
    house: Option<f32>,
    /// The other faders on Live, folded away on the page until they are asked for.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    faders: Vec<Fader>,
    /// The tempo, when the show has effects or macros that follow it (then the page shows Tap).
    #[serde(skip_serializing_if = "Option::is_none")]
    tempo: Option<f32>,
    /// Song macros (made by "From a song…"), which a phone may start and stop, and those playing now.
    songs: Vec<Button>,
    playing: Vec<String>,
    /// What changes the lights by itself: the next set time, when the show has any, and ProPresenter, when it is followed.
    #[serde(skip_serializing_if = "Option::is_none")]
    clock: Option<Coming>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pro_presenter: Option<Followed>,
    /// "Only by hand", when the show has something that changes the lights by itself.
    #[serde(skip_serializing_if = "Option::is_none")]
    by_hand: Option<bool>,
    /// Where the cue list is, when phones may run it.
    #[serde(skip_serializing_if = "Option::is_none")]
    cues: Option<CueList>,
    /// For messages to touch panels, when phones may send them.
    #[serde(skip_serializing_if = "Option::is_none")]
    messages: Option<Messages>,
    /// Check the lights, started on the Mac: the light that is on now, or how it ended.
    #[serde(skip_serializing_if = "Option::is_none")]
    check: Option<CheckNow>,
}

#[derive(serde::Deserialize)]
struct Described {
    light: String,
    about: String,
}

/// Where a phone tapped on the plan.
#[derive(serde::Deserialize)]
struct Tapped {
    light: String,
    x: f32,
    y: f32,
}

#[derive(Debug, PartialEq, Serialize)]
struct CheckNow {
    /// The light's id, its name and what it is. Empty: every light has been answered for.
    light: String,
    name: String,
    about: String,
    /// The phone may change what it is, and say where it lands.
    describe: bool,
    /// The plan to tap on, while it may.
    #[serde(skip_serializing_if = "Option::is_none")]
    plan: Option<CheckPlan>,
    done: usize,
    of: usize,
    /// Names of those that do not work.
    broken: Vec<String>,
}

/// Parts of the plan's width and height.
#[derive(Debug, PartialEq, Serialize)]
struct CheckPlan {
    /// Every place the light is drawn.
    at: Vec<(f32, f32)>,
    lands: Option<(f32, f32, f32)>,
    /// What is drawn there: label, left, top, width, height.
    drawn: Vec<(String, f32, f32, f32, f32)>,
    /// Where the other lights land, for finding one's way.
    others: Vec<(f32, f32)>,
}

/// Only while it runs, or once it got to the end: one that a scene ended is over for phones.
fn check_now(show: &Show, check: Option<&crate::rig::Checked>) -> Option<CheckNow> {
    let check = check.filter(|c| c.light.is_some() || c.done == c.of)?;
    let light = check.light.as_ref().and_then(|id| show.fixtures.iter().find(|f| f.id == *id));
    Some(CheckNow {
        light: check.light.clone().unwrap_or_default(),
        name: light.map(|f| f.name.clone()).unwrap_or_default(),
        about: light.map(|f| f.description.clone()).unwrap_or_default(),
        describe: describer().is_some(),
        plan: light.filter(|_| describer().is_some()).map(|f| CheckPlan {
            at: std::iter::once((f.x, f.y)).chain(f.copies.iter().map(|p| (p.x, p.y))).collect(),
            lands: f.lands.map(|l| (l.x, l.y, l.size)),
            drawn: show.stage.iter().map(|o| (o.label.clone(), o.x, o.y, o.width, o.height)).collect(),
            others: show.fixtures.iter().filter(|o| o.id != f.id).filter_map(|o| o.lands.map(|l| (l.x, l.y))).collect(),
        }),
        done: check.done,
        of: check.of,
        broken: show.fixtures.iter().filter(|f| check.broken.contains(&f.id)).map(|f| f.name.clone()).collect(),
    })
}

#[derive(Debug, PartialEq, Serialize)]
struct Messages {
    /// The panels that answer now: chip id and name.
    panels: Vec<(String, String)>,
    /// Number, panel, state and when it was sent, never the words.
    list: Vec<(u32, String, crate::messages::MessageState, u64)>,
}

fn messages(show: &Show) -> Option<Messages> {
    show.web.messages.then(|| Messages { panels: crate::messages::in_reach(), list: crate::messages::states() })
}

/// What a phone with the PIN for messages only gets: nothing about the lights.
#[derive(Serialize)]
struct MessagePage<'a> {
    name: &'a str,
    messages: Option<Messages>,
}

/// A phone's message to panels, or its own ones to take back.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[derive(Default)]
struct Message {
    panels: Vec<String>,
    text: String,
    take_back: Vec<u32>,
}

#[derive(Serialize)]
struct Sent {
    sent: Vec<u32>,
}

#[derive(Debug, PartialEq, Serialize)]
struct CueList {
    /// The current cue's id and name, once one has started.
    at: Option<String>,
    now: String,
    /// What GO starts: nothing at the end of the list.
    next: Option<NextCue>,
    /// There is a cue before the current one.
    back: bool,
    /// Some cue has a note: then the page keeps room for one.
    notes: bool,
}

#[derive(Debug, PartialEq, Serialize)]
struct NextCue {
    id: String,
    name: String,
    note: String,
}

/// Where the cue list is with `current` running, for phones that may run it.
fn cue_list(show: &Show, current: Option<&str>) -> Option<CueList> {
    if !show.web.cues || show.cues.is_empty() {
        return None;
    }
    // A cue with no name is called by its number, as in the cue list on the Mac.
    let name = |i: usize| Some(show.cues.get(i)?.name.trim()).map(|n| if n.is_empty() { format!("Cue {}", i + 1) } else { n.to_owned() });
    let at = current.and_then(|id| show.cues.iter().position(|c| c.id == id));
    let after = at.map_or(0, |i| i + 1);
    Some(CueList {
        at: at.map(|i| show.cues[i].id.clone()),
        now: at.and_then(name).unwrap_or_default(),
        next: show.cues.get(after).map(|c| NextCue { id: c.id.clone(), name: name(after).unwrap_or_default(), note: c.note.clone() }),
        back: at.is_some_and(|i| i > 0),
        notes: show.cues.iter().any(|c| !c.note.trim().is_empty()),
    })
}

/// GO or Back on a phone, with the cue it saw running: two people who press GO for the same cue must not skip one.
#[derive(serde::Deserialize)]
struct StepCue {
    at: Option<String>,
    back: bool,
}

/// What such a press does, if the list is still where the phone saw it. GO names its cue, so that a second GO that comes
/// in at the same moment starts the same one.
fn step_cue(show: &Show, current: Option<&str>, wanted: &StepCue) -> Result<Action, (u16, &'static str)> {
    let list = cue_list(show, current).ok_or((403, "The web remote cannot do that"))?;
    if list.at != wanted.at {
        return Err((503, "The cue list has moved on; look again"));
    }
    match (wanted.back, list.next) {
        (true, _) if list.back => Ok(Action::BackFrom { cue: list.at.unwrap_or_default() }),
        (false, Some(next)) => Ok(Action::GoToCue { cue: next.id }),
        _ => Err((503, "There is no cue that way")),
    }
}

#[derive(Serialize)]
struct Coming {
    /// Seconds since 1970. `None`: nothing is coming up.
    at: Option<i64>,
    what: String,
    skipped: bool,
}

#[derive(Serialize)]
struct Followed {
    connected: bool,
    showing: String,
}

fn coming(show: &Show) -> Option<Coming> {
    if !show.clock.enabled || show.clock.times.is_empty() {
        return None;
    }
    let next = crate::clock::state(show).next;
    let named = |row: &usize| {
        let action = &show.clock.times.get(*row)?.action;
        let scene = match action {
            Action::FireScene { scene, .. } => show.scenes.iter().find(|s| s.id == *scene).map(|s| s.name.clone()),
            _ => None,
        };
        Some(scene.unwrap_or_else(|| crate::journal::words(action, show)))
    };
    Some(Coming {
        at: next.as_ref().map(|n| n.at),
        what: next.as_ref().map(|n| n.rows.iter().filter_map(named).collect::<Vec<_>>().join(", ")).unwrap_or_default(),
        skipped: next.is_some_and(|n| n.skipped),
    })
}

fn followed(show: &Show) -> Option<Followed> {
    let words = PRO_PRESENTER.get().filter(|_| show.pro_presenter.enabled)?();
    Some(Followed { connected: words.is_some(), showing: words.unwrap_or_default() })
}

/// Skip on a phone: leaves out what is due at `at`, or puts it back.
#[derive(serde::Deserialize)]
struct Skip {
    at: i64,
    skip: bool,
}

/// "Only by hand" on a phone.
#[derive(serde::Deserialize)]
struct ByHand {
    on: bool,
}

#[derive(Serialize)]
struct Safe {
    name: String,
    on: bool,
}

#[derive(Serialize)]
struct Fader {
    id: String,
    /// Empty for the stage's: the page says that in its own language.
    name: String,
    level: f32,
}

#[derive(Serialize)]
struct Button {
    id: String,
    name: String,
    color: String,
    /// What it puts on stage: colours with their shares, for a strip on the button.
    strip: Vec<(String, f32)>,
}

fn page(show: &Show, engine: &Engine) -> Page {
    let live = engine.live();
    Page {
        name: show.name.clone(),
        scenes: show
            .scenes
            .iter()
            .map(|s| Button {
                id: s.id.clone(),
                name: s.name.clone(),
                color: s.color.clone(),
                strip: crate::color::scene_colors(show, s),
            })
            .collect(),
        active: live.scenes.clone(),
        master: live.master,
        blackout: live.blackout,
        panic: live.panic,
        lost: engine.lights_lost(),
        example: show.is_example(),
        before: live.before.is_some() && !live.panic,
        safe: show.safe_scene().map(|s| Safe { name: s.name.clone(), on: live.safe }),
        house: live.house,
        faders: live.faders.iter().map(|(id, level)| Fader {
            id: id.clone(),
            name: show.groups.iter().find(|g| g.id == *id).map_or_else(String::new, |g| g.name.clone()),
            level: *level,
        }).collect(),
        tempo: follows_tempo(show).then_some(live.tempo),
        songs: show
            .macros
            .iter()
            .filter(|m| phone_song(m))
            .map(|m| Button { id: m.id.clone(), name: m.name.clone(), color: m.color.clone(), strip: vec![] })
            .collect(),
        playing: live.macros.iter().filter(|id| show.macros.iter().any(|m| phone_song(m) && &m.id == *id)).cloned().collect(),
        clock: coming(show),
        pro_presenter: followed(show),
        by_hand: (live.by_hand || show.changes_by_itself()).then_some(live.by_hand),
        cues: cue_list(show, live.cue.as_deref()),
        messages: messages(show),
        check: check_now(show, live.check.as_ref()),
    }
}

/// Whether anything in the show keeps time with the tempo (Tap): an effect counting beats, or a macro step that does.
fn follows_tempo(show: &Show) -> bool {
    show.effects.iter().any(|e| e.beats.is_some()) || show.macros.iter().any(|m| m.steps.iter().any(|s| s.beats.is_some()))
}

/// A song's macro a phone may start and stop: marked as a song, and every step something the phone could do itself
/// (scenes, master, blackout, the tempo). A show file can mark any macro as a song; one that would also panic, jump
/// cues, run other macros or set lights directly stays off phones (review 10).
fn phone_song(m: &crate::show::Macro) -> bool {
    m.song
        && m.steps.iter().all(|step| {
            matches!(
                step.action,
                Action::SetTempo { .. }
                    | Action::TapTempo
                    | Action::FireScene { .. }
                    | Action::ReleaseScene { .. }
                    | Action::ToggleScene { .. }
                    | Action::SetMaster { .. }
                    | Action::SetIntensity { target: Target::House, .. }
                    | Action::Blackout { .. }
            )
        })
}

/// What the page may do, in words for the list of incoming messages. Anything else is refused.
fn allowed(action: &Action, show: &Show) -> Option<String> {
    let scene = |id: &str| show.scenes.iter().find(|s| s.id == id).map(|s| s.name.clone());
    match action {
        // Tapping the beat is harmless: it only changes how fast tempo-following effects and macros run.
        Action::TapTempo if follows_tempo(show) => Some("Tap tempo".into()),
        // A song's macro, made only of what a phone may do anyway; other macros stay off phones.
        Action::RunMacro { r#macro } => show.macros.iter().find(|m| phone_song(m) && &m.id == r#macro).map(|m| format!("Song {}", m.name)),
        Action::LookBefore => Some("Look before".into()),
        Action::SafeLook => show.safe_scene().map(|s| format!("Safe look: {}", s.name)),
        Action::FireScene { scene: id, .. } => scene(id).map(|n| format!("Start {n}")),
        Action::ReleaseScene { scene: id, .. } => scene(id).map(|n| format!("Stop {n}")),
        Action::ToggleScene { scene: id, .. } => scene(id).map(|n| format!("Switch {n}")),
        Action::SetMaster { level: Some(level), .. } if level.is_finite() => Some(format!("Master {}%", (level.clamp(0.0, 1.0) * 100.0).round())),
        Action::SetIntensity { target: Target::House, level: Some(level), .. } if level.is_finite() => crate::osc::house_level(*level, show),
        // Only the faders that Live has.
        Action::MoveFader { fader, level: Some(level) } if level.is_finite() && show.live_faders().contains(&fader.as_str()) => Some(crate::journal::words(action, show)),
        Action::Blackout { on } => Some(match on {
            Some(true) => "Blackout on".into(),
            Some(false) => "Blackout off".into(),
            None => "Blackout".into(),
        }),
        _ => None,
    }
}

fn respond(mut request: Request, engine: &Engine, guard: &Mutex<Guard>, panels: &Mutex<Seen>, recorder: &Recorder) {
    let from = request.remote_addr().map_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED), |a| a.ip());
    let path = request.url().split('?').next().unwrap_or("").to_owned();
    let method = request.method().clone();
    let show = engine.show();

    if !path.starts_with("/api/") {
        let response = match (&method, path.as_str()) {
            (Method::Get, "/" | "/index.html") => Response::from_string(remote_page()).with_header(header("Content-Type", "text/html; charset=utf-8")),
            (Method::Get, "/icon.png" | "/favicon.ico" | "/apple-touch-icon.png") => Response::from_data(ICON).with_header(header("Content-Type", "image/png")),
            (Method::Get, "/icon-192.png") => Response::from_data(ICON_192).with_header(header("Content-Type", "image/png")),
            (Method::Get, "/icon-512.png") => Response::from_data(ICON_512).with_header(header("Content-Type", "image/png")),
            (Method::Get, "/icon-round.png") => Response::from_data(ICON_ROUND).with_header(header("Content-Type", "image/png")),
            (Method::Get, "/app.webmanifest") => Response::from_string(MANIFEST.to_owned()).with_header(header("Content-Type", "application/manifest+json")),
            _ => Response::from_string("Not found").with_status_code(404),
        };
        let _ = request.respond(response.with_header(header("Cache-Control", "no-store")));
        return;
    }

    let now = Instant::now();
    if lock(guard).locked(from, now) {
        return reply(request, 429, &Error { error: "Too many wrong PINs. Wait a minute, then try again." });
    }
    let given = request.pin.clone().unwrap_or_default();
    let full = !show.web.pin.is_empty() && given == show.web.pin;
    let only_messages = !full && show.web.messages && !show.web.message_pin.is_empty() && given == show.web.message_pin;
    if !full && !only_messages {
        let locked = {
            let mut guard = lock(guard);
            guard.miss(from, now);
            guard.locked(from, now)
        };
        if locked {
            crate::journal::note(format!("Web remote: {from} gave a wrong PIN too many times, kept out for a minute"));
        }
        return reply(request, 401, &Error { error: "Wrong PIN" });
    }
    lock(guard).pass(from);

    // That PIN reaches these two and nothing else, whatever is added below.
    if only_messages && !matches!((&method, path.as_str()), (Method::Get, "/api/state") | (Method::Post, "/api/message")) {
        return reply(request, 403, &Error { error: "This PIN is for messages only" });
    }

    match (&method, path.as_str()) {
        (Method::Get, "/api/state") if only_messages => reply(request, 200, &MessagePage { name: &show.name, messages: messages(&show) }),
        (Method::Get, "/api/state") => reply(request, 200, &page(&show, engine)),
        // Touch panels on Wi-Fi: the same lines as over USB (see panel.rs).
        (Method::Get, "/api/panel") => {
            let raw = |name: &str| request.url().split(['?', '&']).find_map(|p| p.strip_prefix(name)).unwrap_or("").to_owned();
            let field = |name: &str| raw(name).chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(24).collect::<String>();
            let said = |name: &str, most| percent_decoded(&raw(name)).chars().filter(|c| !c.is_control()).take(most).collect::<String>();
            let (name, about) = (said("name=", 24), said("about=", 60));
            lock(panels).insert(from, (Instant::now(), [field("v="), field("board="), field("id="), name, about, field("role="), field("ota="), field("key="), field("rssi=")]));
            let hash = request.url().split("hash=").nth(1).unwrap_or("").chars().take(8).collect::<String>();
            let strips = request.url().contains("strips=1");
            let role = crate::show::PanelRole::from_word(&raw("role="));
            let version = raw("v=").parse().unwrap_or(0);
            let lines = crate::panel::lines_for(&field("id="), &show, engine, &hash, strips, role, version)
                + crate::ear::ask(&field("id="))
                + &crate::messages::line(&field("id="), version)
                + crate::panel::find_line(&field("id="));
            text(request, lines);
        }
        // A 4" panel's ear (program 40): half a second of beat figures, never sound (see ear.rs).
        (Method::Post, "/api/panel/ear") => {
            let mut body = String::new();
            if request.as_reader().take(4096).read_to_string(&mut body).is_err() {
                return reply(request, 400, &Error { error: "Could not read the request" });
            }
            let seen = lock(panels).get(&from).filter(|(at, _)| at.elapsed() < Duration::from_secs(10)).map(|(_, said)| said[2].clone());
            let Some(id) = seen.filter(|id| !id.is_empty()) else {
                return text(request, String::new());
            };
            crate::ear::heard(&id, &body);
            text(request, crate::ear::ask(&id).to_owned());
        }
        (Method::Post, "/api/panel/press") => {
            let mut id = String::new();
            if request.as_reader().take(100).read_to_string(&mut id).is_err() {
                return reply(request, 400, &Error { error: "Could not read the request" });
            }
            if let Some((status, error)) = refused(&show, engine, request.accepted(), http::PANEL_ACT_WITHIN) {
                return reply(request, status, &Error { error });
            }
            // A press may only use this panel's role and supported program, learned from its poll.
            let seen = lock(panels).get(&from).filter(|(at, _)| at.elapsed() < Duration::from_secs(10)).cloned();
            let Some((_, said)) = seen else {
                return text(request, format!("ERR:{}:Panel must reconnect first\n", id.trim()));
            };
            let role = crate::show::PanelRole::from_word(&said[5]);
            let program = said[0].parse().unwrap_or(0);
            let identity = crate::panel::panel_identity(&said[2], &from.to_string());
            let (mut answer, result) = crate::panel::press(&show, engine, id.trim(), &identity, role, program, request.accepted() + http::PANEL_DONE_BY);
            let source = if said[3].is_empty() { format!("Panel on Wi-Fi {from}") } else { format!("{} (Wi-Fi)", said[3]) };
            let label = crate::panel::label_for(&said[2], &show, role, program, id.trim());
            crate::panel::tapped(&recorder, &source, &identity, &label, &answer, result);
            // Light state belongs to the tapping panel's role and program as well.
            std::thread::sleep(Duration::from_millis(60));
            answer += &crate::panel::lines_for(&said[2], &show, engine, "", false, role, program).lines().skip_while(|l| !l.starts_with("HB:")).map(|l| format!("{l}\n")).collect::<String>();
            text(request, answer);
        }
        (Method::Post, "/api/skip") => {
            let mut body = String::new();
            let read = request.as_reader().take(BODY_LIMIT).read_to_string(&mut body);
            let Some(wanted) = read.ok().and_then(|_| serde_json::from_str::<Skip>(&body).ok()) else {
                return reply(request, 400, &Error { error: "Could not read the request" });
            };
            if let Some((status, error)) = refused(&show, engine, request.accepted(), http::ACT_WITHIN) {
                return reply(request, status, &Error { error });
            }
            // Only what the phone was looking at: it may have started meanwhile, and the next one is another matter.
            let Some(next) = coming(&show).filter(|n| n.at == Some(wanted.at)) else {
                return reply(request, 503, &Error { error: "That time has passed" });
            };
            crate::clock::skip(wanted.at, wanted.skip);
            let said = format!("{} {} (set time)", if wanted.skip { "Skip" } else { "Do not skip" }, next.what);
            recorder.record(&format!("Web {from}"), said.clone(), Ok(said));
            reply(request, 200, &page(&show, engine))
        }
        (Method::Post, "/api/hand") => {
            let mut body = String::new();
            let read = request.as_reader().take(BODY_LIMIT).read_to_string(&mut body);
            let Some(wanted) = read.ok().and_then(|_| serde_json::from_str::<ByHand>(&body).ok()) else {
                return reply(request, 400, &Error { error: "Could not read the request" });
            };
            if let Some((status, error)) = refused(&show, engine, request.accepted(), http::ACT_WITHIN) {
                return reply(request, status, &Error { error });
            }
            let said = format!("Only by hand {}", if wanted.on { "on" } else { "off" });
            let done = engine.only_by_hand(wanted.on);
            recorder.record(&format!("Web {from}"), said.clone(), done.clone().map(|()| said));
            if done.is_err() {
                return reply(request, 503, &Error { error: "LightUsher is busy; try again" });
            }
            reply(request, 200, &page(&show, engine))
        }
        (Method::Post, "/api/message") => {
            let mut body = String::new();
            let read = request.as_reader().take(BODY_LIMIT).read_to_string(&mut body);
            let Some(wanted) = read.ok().and_then(|_| serde_json::from_str::<Message>(&body).ok()) else {
                return reply(request, 400, &Error { error: "Could not read the request" });
            };
            if let Some((status, error)) = refused(&show, engine, request.accepted(), http::ACT_WITHIN) {
                return reply(request, status, &Error { error });
            }
            let now = engine.show();
            if only_messages && now.web.message_pin != given {
                return reply(request, 401, &Error { error: "The web remote changed. Enter the PIN again." });
            }
            if !now.web.messages {
                return reply(request, 403, &Error { error: "The web remote cannot do that" });
            }
            if !wanted.take_back.is_empty() {
                crate::messages::take_back(&wanted.take_back);
                return reply(request, 200, &Sent { sent: vec![] });
            }
            let here = crate::messages::in_reach();
            let names: Vec<&str> = here.iter().filter(|(id, _)| wanted.panels.contains(id)).map(|(_, name)| if name.is_empty() { "the Mac" } else { name.as_str() }).collect();
            // Unlike the Mac, a phone reaches only panels that answer now, each once.
            let mut to = wanted.panels.clone();
            to.sort();
            to.dedup();
            if to.is_empty() || names.len() != to.len() {
                return reply(request, 503, &Error { error: "That panel is not answering now" });
            }
            match crate::messages::send_to(&to, &wanted.text) {
                Ok(sent) => {
                    // The words stay out of the log, as for messages from the Mac.
                    let said = format!("Message to {}", names.join(", "));
                    recorder.record(&format!("Web {from}"), said.clone(), Ok(said));
                    reply(request, 200, &Sent { sent })
                }
                Err(error) => reply(request, 400, &Error { error: &error }),
            }
        }
        (Method::Post, "/api/check") => {
            let mut body = String::new();
            let read = request.as_reader().take(BODY_LIMIT).read_to_string(&mut body);
            let Some(step) = read.ok().and_then(|_| serde_json::from_str::<CheckStep>(&body).ok()) else {
                return reply(request, 400, &Error { error: "Could not read the request" });
            };
            if let Some((status, error)) = refused(&show, engine, request.accepted(), http::ACT_WITHIN) {
                return reply(request, status, &Error { error });
            }
            // A phone answers for the light it was shown. Starting and closing are done on the Mac.
            let (light, answer) = match &step {
                CheckStep::Works { light } => (light, "works"),
                CheckStep::Broken { light } => (light, "does not work"),
                CheckStep::Back { light } => (light, "back from it"),
                _ => return reply(request, 403, &Error { error: "The web remote cannot do that" }),
            };
            if engine.live().check.as_ref().and_then(|c| c.light.as_ref()) != Some(light) {
                return reply(request, 503, &Error { error: "The check has moved on; look again" });
            }
            let name = show.fixtures.iter().find(|f| f.id == *light).map_or(light.as_str(), |f| f.name.as_str());
            let said = format!("Check the lights: {name}, {answer}");
            if let Err(error) = engine.check(step.clone()) {
                recorder.record(&format!("Web {from}"), said, Err(error));
                return reply(request, 503, &Error { error: "LightUsher is busy; try again" });
            }
            recorder.record(&format!("Web {from}"), said.clone(), Ok(said));
            reply(request, 200, &page(&show, engine))
        }
        // What a light is and where it lands, from whoever stands under it. Only while its check is there: also just after a scene ended it.
        (Method::Post, "/api/describe" | "/api/lands") => {
            let mut body = String::new();
            let read = request.as_reader().take(BODY_LIMIT).read_to_string(&mut body);
            let wanted = read.ok().and_then(|_| {
                if path == "/api/lands" {
                    let tap = serde_json::from_str::<Tapped>(&body).ok().filter(|t| t.x.is_finite() && t.y.is_finite())?;
                    return Some((tap.light, Told::Lands(crate::show::Landing { x: tap.x, y: tap.y, ..Default::default() }.tidied())));
                }
                let said = serde_json::from_str::<Described>(&body).ok()?;
                // On one line, as short as the show takes it.
                let words: String = said.about.split(|c: char| c.is_whitespace() || c.is_control()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
                    .chars().take(crate::show::DESCRIPTION_LENGTH).collect();
                Some((said.light, Told::About(words.trim().into())))
            });
            let Some((light, mut told)) = wanted else {
                return reply(request, 400, &Error { error: "Could not read the request" });
            };
            if let Some((status, error)) = refused(&show, engine, request.accepted(), http::ACT_WITHIN) {
                return reply(request, status, &Error { error });
            }
            let Some(describe) = describer().filter(|_| {
                // The light that is on, or one already answered for: what was typed may arrive a moment after the answer.
                engine.live().check.as_ref().is_some_and(|c| c.light.as_ref() == Some(&light) || c.works.contains(&light) || c.broken.contains(&light))
            }) else {
                return reply(request, 403, &Error { error: "The web remote cannot do that" });
            };
            let Some((name, before)) = engine.show().fixtures.iter().find(|f| f.id == light).map(|f| (f.name.clone(), f.lands)) else {
                return reply(request, 503, &Error { error: "The show just changed; try again" });
            };
            let said = match &mut told {
                Told::About(words) => format!("Check the lights: {name} is described as {words:?}"),
                Told::Lands(landing) => {
                    // A tap says where, not how big.
                    if let Some(before) = before { landing.size = before.size; }
                    format!("Check the lights: where {name} lands")
                }
            };
            if let Err(error) = describe(&light, told) {
                recorder.record(&format!("Web {from}"), said, Err(error));
                return reply(request, 503, &Error { error: "LightUsher is busy; try again" });
            }
            recorder.record(&format!("Web {from}"), said.clone(), Ok(said));
            reply(request, 200, &page(&engine.show(), engine))
        }
        (Method::Post, "/api/cue") => {
            let mut body = String::new();
            let read = request.as_reader().take(BODY_LIMIT).read_to_string(&mut body);
            let Some(wanted) = read.ok().and_then(|_| serde_json::from_str::<StepCue>(&body).ok()) else {
                return reply(request, 400, &Error { error: "Could not read the request" });
            };
            if let Some((status, error)) = refused(&show, engine, request.accepted(), http::ACT_WITHIN) {
                return reply(request, status, &Error { error });
            }
            // The open show, whatever was open when the phone was let in: its cues may just have been changed.
            let now = engine.show();
            let action = match step_cue(&now, engine.live().cue.as_deref(), &wanted) {
                Ok(action) => action,
                Err((status, error)) => return reply(request, status, &Error { error }),
            };
            let said = if wanted.back { "Back".to_owned() } else { format!("GO: {}", crate::journal::words(&action, &now).trim_start_matches("Go to ")) };
            if let Err(error) = engine.perform_by(action, request.accepted() + http::PHONE_DONE_BY) {
                recorder.record(&format!("Web {from}"), said, Err(error));
                return reply(request, 503, &Error { error: "LightUsher is busy; try again" });
            }
            recorder.change(&format!("Web {from}"), said.clone(), Ok(said));
            reply(request, 200, &page(&now, engine))
        }
        (Method::Post, "/api/do") => {
            let mut body = String::new();
            if request.as_reader().take(BODY_LIMIT).read_to_string(&mut body).is_err() {
                return reply(request, 400, &Error { error: "Could not read the request" });
            }
            let Ok(action) = serde_json::from_str::<Action>(&body) else {
                return reply(request, 400, &Error { error: "Not an action" });
            };
            let Some(said) = allowed(&action, &show) else {
                return reply(request, 403, &Error { error: "The web remote cannot do that" });
            };
            // Reading the body can take a while: act only if the remote is still on with the same PIN and show.
            if let Some((status, error)) = refused(&show, engine, request.accepted(), http::ACT_WITHIN) {
                return reply(request, status, &Error { error });
            }
            // Another show with the same name and scenes may have opened meanwhile: the engine acts on the open show,
            // so the press must still be allowed there (a song's id may be an ordinary macro in it; review 10).
            if allowed(&action, &engine.show()).as_ref() != Some(&said) {
                return reply(request, 503, &Error { error: "The show just changed; try again" });
            }
            if let Err(error) = engine.perform_by(action, request.accepted() + http::PHONE_DONE_BY) {
                recorder.record(&format!("Web {from}"), said, Err(error));
                return reply(request, 503, &Error { error: "LightUsher is busy; try again" });
            }
            recorder.change(&format!("Web {from}"), said.clone(), Ok(said));
            // The engine takes the action on its next tick; the page asks again shortly.
            reply(request, 200, &page(&show, engine))
        }
        _ => reply(request, 404, &Error { error: "Not found" }),
    }
}

/// Why a press must not be acted on now, if it must not: too late (the phone or panel has given up on it), the PIN
/// changed or the remote was turned off (401, so the phone asks for the PIN again), or the show changed while it was
/// read (503: the PIN is still right, so try again).
fn refused(checked: &Arc<Show>, engine: &Engine, accepted: Instant, within: Duration) -> Option<(u16, &'static str)> {
    if accepted.elapsed() > within {
        return Some((503, "LightUsher was busy and did not act on that; try again"));
    }
    if still_allowed(checked, engine) {
        return None;
    }
    let now = engine.show();
    if !now.web.enabled || now.web.pin.is_empty() || now.web.pin != checked.web.pin {
        Some((401, "The web remote changed. Enter the PIN again."))
    } else {
        Some((503, "The show just changed; try again"))
    }
}

/// The show the request was checked against is still the one running, with the remote on and the same PIN: a press
/// whose body arrived slowly never lands after the remote was turned off, its PIN changed or another show opened.
fn still_allowed(checked: &Arc<Show>, engine: &Engine) -> bool {
    let now = engine.show();
    Arc::ptr_eq(checked, &now) || (now.web.enabled && !now.web.pin.is_empty() && now.web.pin == checked.web.pin && now.name == checked.name && now.scenes == checked.scenes)
}

#[derive(Serialize)]
struct Error<'a> {
    error: &'a str,
}

fn reply(request: Request, status: u16, body: &impl Serialize) {
    let text = serde_json::to_string(body).unwrap_or_else(|_| "{}".into());
    let response = Response::from_string(text)
        .with_status_code(status)
        .with_header(header("Content-Type", "application/json"))
        .with_header(header("Cache-Control", "no-store"));
    let _ = request.respond(response);
}

fn text(request: Request, body: String) {
    let response = Response::from_string(body)
        .with_header(header("Content-Type", "text/plain; charset=utf-8"))
        .with_header(header("Cache-Control", "no-store"));
    let _ = request.respond(response);
}

fn header(name: &str, value: &str) -> Header {
    (name.to_owned(), value.to_owned())
}

/// This Mac's own name on the network, `something.local`. Asked for once.
fn name() -> Option<String> {
    static NAME: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    NAME.get_or_init(|| {
        let said = std::process::Command::new("/usr/sbin/scutil").args(["--get", "LocalHostName"]).output().ok()?;
        let name = String::from_utf8(said.stdout).ok()?.trim().to_lowercase();
        let good = !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
        good.then(|| format!("{name}.local"))
    }).clone()
}

/// This Mac's IPv4 addresses on its networks, without loopback and self-assigned ones.
pub fn addresses() -> Vec<String> {
    let mut list = vec![];
    let mut head: *mut libc::ifaddrs = std::ptr::null_mut();
    // SAFETY: getifaddrs fills `head` with a list that stays valid until freeifaddrs, and every
    // pointer is checked before it is read.
    unsafe {
        if libc::getifaddrs(&mut head) != 0 {
            return list;
        }
        let mut entry = head;
        while !entry.is_null() {
            let item = &*entry;
            let up = item.ifa_flags & libc::IFF_UP as u32 != 0 && item.ifa_flags & libc::IFF_LOOPBACK as u32 == 0;
            if up && !item.ifa_addr.is_null() && i32::from((*item.ifa_addr).sa_family) == libc::AF_INET {
                let address = &*(item.ifa_addr as *const libc::sockaddr_in);
                let ip = Ipv4Addr::from(u32::from_be(address.sin_addr.s_addr));
                if !ip.is_link_local() && !list.contains(&ip.to_string()) {
                    list.push(ip.to_string());
                }
            }
            entry = item.ifa_next;
        }
        libc::freeifaddrs(head);
    }
    list
}

#[cfg(test)]
mod tests {
    use super::*;


    #[test]
    fn phones_run_the_cue_list_only_when_allowed_and_never_skip_a_cue() {
        let cue = |id: &str, name: &str| crate::show::Cue { id: id.into(), name: name.into(), scene: "s".into(), note: format!("note {id}"), ..Default::default() };
        let mut show = Show { cues: vec![cue("a", "Welcome"), cue("b", " "), cue("c", "Sermon")], ..Default::default() };
        let press = |at: Option<&str>, back| StepCue { at: at.map(Into::into), back };
        assert_eq!(cue_list(&show, None), None, "off until ticked");
        assert_eq!(step_cue(&show, None, &press(None, false)).unwrap_err().0, 403);
        show.web.cues = true;
        let list = cue_list(&show, None).unwrap();
        assert_eq!((list.at, list.now.as_str(), list.back), (None, "", false));
        assert_eq!(list.next, Some(NextCue { id: "a".into(), name: "Welcome".into(), note: "note a".into() }));
        let list = cue_list(&show, Some("a")).unwrap();
        assert_eq!((list.now.as_str(), list.next.unwrap().name.as_str(), list.back), ("Welcome", "Cue 2", false));
        let list = cue_list(&show, Some("c")).unwrap();
        assert_eq!((list.next, list.back, list.notes), (None, true, true));

        assert_eq!(step_cue(&show, Some("a"), &press(Some("a"), false)), Ok(Action::GoToCue { cue: "b".into() }));
        assert_eq!(step_cue(&show, Some("b"), &press(Some("a"), false)).unwrap_err().0, 503, "someone else was first");
        assert_eq!(step_cue(&show, Some("b"), &press(Some("b"), true)), Ok(Action::BackFrom { cue: "b".into() }));
        assert!(step_cue(&show, Some("a"), &press(Some("a"), true)).is_err(), "nothing before the first");
        assert!(step_cue(&show, Some("c"), &press(Some("c"), false)).is_err(), "the end of the list");
        assert_eq!(allowed(&Action::Go, &show), None, "only through its own door");
        assert_eq!(cue_list(&Show { web: show.web.clone(), ..Default::default() }, None), None, "a show without cues");
    }

    #[test]
    fn phones_may_tap_only_when_something_follows_the_tempo() {
        let mut show = Show::default();
        assert_eq!(allowed(&Action::TapTempo, &show), None);
        assert_eq!(allowed(&Action::LookBefore, &show).as_deref(), Some("Look before"));
        assert_eq!(allowed(&Action::SafeLook, &show), None, "none is chosen");
        let safe = Show { safe_look: Some("s".into()), scenes: vec![crate::show::Scene { id: "s".into(), name: "Speaker".into(), ..Default::default() }], ..show.clone() };
        assert_eq!(allowed(&Action::SafeLook, &safe).as_deref(), Some("Safe look: Speaker"));
        assert!(!follows_tempo(&show));
        show.effects.push(crate::show::Effect { id: "fx".into(), beats: Some(2.0), ..Default::default() });
        assert!(allowed(&Action::TapTempo, &show).is_some());
        assert_eq!(allowed(&Action::SetTempo { bpm: 200.0 }, &show), None, "only taps, never a tempo typed in");
    }
    #[test]
    fn the_page_carries_its_words_and_nothing_can_end_its_script() {
        assert!(PAGE.contains(TEXTS_MARKER), "the page needs the place for its words");
        set_phone_texts(r#"{"es":{"phone.open":"Abrir"}}"#.into());
        let page = remote_page();
        assert!(page.contains(r#"{"es":{"phone.open":"Abrir"}}"#) && !page.contains(TEXTS_MARKER));
        set_phone_texts(r#"{"es":{"phone.open":"</script><b>"}}"#.into());
        assert!(!remote_page().contains("</script><b>"));
        set_phone_texts(String::new());
        assert!(remote_page().contains(r#"<script id="texts" type="application/json">{}</script>"#));
    }
    use crate::OutputSelection;
    use crate::osc::OscServer;
    use crate::show::{Fixture, OscSettings, Scene};
    use std::io::Write;
    use std::net::TcpStream;

    #[test]
    fn locks_out_after_five_wrong_pins_for_a_minute() {
        let mut guard = Guard::default();
        let (phone, other) = ("192.168.1.20".parse().unwrap(), "192.168.1.21".parse().unwrap());
        let now = Instant::now();
        for _ in 0..ATTEMPTS {
            assert!(!guard.locked(phone, now));
            guard.miss(phone, now);
        }
        assert!(guard.locked(phone, now));
        assert!(!guard.locked(other, now));
        assert!(!guard.locked(phone, now + LOCKOUT));
    }

    #[test]
    fn wifi_panels_coming_and_going_are_noted() {
        let (mut known, mut quiet) = (std::collections::HashSet::new(), std::collections::HashSet::new());
        let now = Instant::now();
        let lobby: IpAddr = "192.168.1.30".parse().unwrap();
        let said = |name: &str| std::array::from_fn(|i| match i { 0 => "45".into(), 3 => name.into(), _ => String::new() });
        let mut seen = Seen::new();
        seen.insert(lobby, (now, said("Lobby")));
        assert_eq!(panel_news(&seen, &mut known, &mut quiet, now), ["Panel Lobby: on Wi-Fi (192.168.1.30, program 45)"]);
        assert!(panel_news(&seen, &mut known, &mut quiet, now + Duration::from_secs(5)).is_empty());
        let later = now + PANEL_QUIET;
        assert_eq!(panel_news(&seen, &mut known, &mut quiet, later), ["Panel Lobby: NOT HEARD on Wi-Fi for 20 s (fine if it is on USB now)"]);
        assert!(panel_news(&seen, &mut known, &mut quiet, later + Duration::from_secs(5)).is_empty(), "said once");
        seen.insert(lobby, (later, said("Lobby")));
        assert_eq!(panel_news(&seen, &mut known, &mut quiet, later), ["Panel Lobby: answering on Wi-Fi again"]);
        seen.clear();
        assert!(panel_news(&seen, &mut known, &mut quiet, later).is_empty() && known.is_empty());
    }

    #[test]
    fn only_scenes_faders_and_blackout_are_allowed() {
        let show = Show { scenes: vec![Scene { id: "w".into(), name: "WORSHIP".into(), ..Default::default() }], ..Default::default() };
        let fire = |id: &str| Action::ToggleScene { scene: id.into(), fade: None };
        assert_eq!(allowed(&fire("w"), &show).as_deref(), Some("Switch WORSHIP"));
        assert_eq!(allowed(&fire("gone"), &show), None);
        assert_eq!(allowed(&Action::SetMaster { level: Some(0.8), fade: 0.0 }, &show).as_deref(), Some("Master 80%"));
        assert_eq!(allowed(&Action::SetMaster { level: None, fade: 0.0 }, &show), None);
        assert_eq!(allowed(&Action::Panic, &show), None);
        assert_eq!(allowed(&Action::RunMacro { r#macro: "m".into() }, &show), None);
        // The house lights' fader, once the show has some; never another light.
        let level = |target, level| Action::SetIntensity { target, level, fade: 0.0 };
        assert_eq!(allowed(&level(Target::House, Some(0.4)), &show), None, "no house lights");
        let lit = Show { fixtures: vec![Fixture { id: "h".into(), house: true, ..Default::default() }], ..show.clone() };
        assert_eq!(allowed(&level(Target::House, Some(0.4)), &lit).as_deref(), Some("House lights 40%"));
        for other in [level(Target::House, None), level(Target::House, Some(f32::NAN)), level(Target::All, Some(0.4)), level(Target::Fixture("h".into()), Some(0.4))] {
            assert_eq!(allowed(&other, &lit), None, "{other:?}");
        }
        // The faders that are on Live, and no other group.
        let fader = |fader: &str, level| Action::MoveFader { fader: fader.into(), level: Some(level) };
        let group = |id: &str, name: &str| crate::show::Group { id: id.into(), name: name.into(), fixtures: vec!["h".into()], ..Default::default() };
        let faders = Show { groups: vec![group("s", "Speaker"), group("p", "PARs")], faders: Some(vec!["s".into()]), ..lit.clone() };
        assert_eq!(allowed(&fader("s", 0.4), &faders).as_deref(), Some("Speaker fader 40%"));
        for other in [fader("p", 0.4), fader("@stage", 0.4), fader("gone", 0.4), fader("s", f32::NAN)] {
            assert_eq!(allowed(&other, &faders), None, "{other:?}");
        }
        assert_eq!(allowed(&fader("@stage", 0.4), &lit).as_deref(), Some("Stage lights fader 40%"));
        let mut with_songs = show.clone();
        with_songs.macros = vec![
            crate::show::Macro { id: "m".into(), name: "Lights up".into(), ..Default::default() },
            crate::show::Macro { id: "s".into(), name: "Opening (song)".into(), song: true, ..Default::default() },
        ];
        assert_eq!(allowed(&Action::RunMacro { r#macro: "m".into() }, &with_songs), None, "only song macros");
        assert_eq!(allowed(&Action::RunMacro { r#macro: "s".into() }, &with_songs).as_deref(), Some("Song Opening (song)"));
        // A "song" that would also panic, jump cues or run another macro stays off phones, and off the page's list.
        let step = |action| crate::show::Step { wait: 0.0, beats: None, action };
        let song = |id: &str, steps| crate::show::Macro { id: id.into(), name: id.into(), song: true, steps, ..Default::default() };
        with_songs.macros = vec![
            song("fine", vec![step(Action::SetTempo { bpm: 120.0 }), step(fire("w")), step(Action::Blackout { on: Some(false) })]),
            song("panics", vec![step(Action::SetTempo { bpm: 120.0 }), step(Action::Panic)]),
            song("jumps", vec![step(Action::GoToCue { cue: "c".into() })]),
            song("nests", vec![step(Action::RunMacro { r#macro: "m".into() })]),
        ];
        assert!(allowed(&Action::RunMacro { r#macro: "fine".into() }, &with_songs).is_some());
        for unsafe_song in ["panics", "jumps", "nests"] {
            assert_eq!(allowed(&Action::RunMacro { r#macro: unsafe_song.into() }, &with_songs), None, "{unsafe_song}");
        }
        assert!(with_songs.macros.iter().filter(|m| phone_song(m)).map(|m| m.id.as_str()).eq(["fine"]));
    }

    /// Sends one request to the server and returns the status code and body.
    fn call(port: u16, method: &str, path: &str, pin: Option<&str>, body: &str) -> (u16, String) {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let pin = pin.map(|p| format!("X-PIN: {p}\r\n")).unwrap_or_default();
        write!(stream, "{method} {path} HTTP/1.1\r\nHost: test\r\n{pin}Content-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
        let mut text = String::new();
        stream.read_to_string(&mut text).unwrap();
        let status = text.split(' ').nth(1).unwrap().parse().unwrap();
        (status, text.split("\r\n\r\n").nth(1).unwrap_or("").to_owned())
    }

    /// `cargo test --lib serve_the_phone_page_for_a_look -- --ignored`: the phone page on port 47999 with PIN 2468 and
    /// the tutorial service show plus a song, for two minutes, to look at in a browser: in the second one Panic is on.
    /// `HOUSELIGHTS_LOOK_SHOW=examples/sample-service.json` (a full path) shows another show. Art-Net to this Mac only.
    #[test]
    #[ignore]
    fn serve_the_phone_page_for_a_look() {
        let other = std::env::var("HOUSELIGHTS_LOOK_SHOW").ok().map(|path| std::fs::read_to_string(path).unwrap());
        let mut show: Show = serde_json::from_str(other.as_deref().unwrap_or(include_str!("../../../examples/tutorial/08-service.json"))).unwrap();
        show.web = WebSettings { enabled: true, port: 47_999, pin: "2468".into(), cues: true, messages: true, message_pin: "80529".into() };
        crate::messages::set_in_reach([(crate::messages::MAC, ""), ("L", "Lobby"), ("N", "Nursery"), ("B", "Sound booth")].map(|(id, name)| (id.into(), name.into())).into());
        show.osc.enabled = false;
        let tutorial = other.is_none();
        show.macros.extend(tutorial.then(|| crate::show::Macro {
            id: "closing-song".into(),
            name: "Closing song (song)".into(),
            color: "#4a6cff".into(),
            song: true,
            steps: vec![
                crate::show::Step { wait: 0.0, beats: None, action: Action::SetTempo { bpm: 120.0 } },
                crate::show::Step { wait: 0.0, beats: None, action: Action::FireScene { scene: "scene-worship".into(), fade: None } },
                crate::show::Step { wait: 60.0, beats: Some(120.0), action: Action::FireScene { scene: "scene-prayer".into(), fade: None } },
            ],
            ..Default::default()
        }));
        show.tidy().unwrap();
        let output = OutputSelection::ArtNet { address: Ipv4Addr::LOCALHOST, universe: 0 };
        let engine = Arc::new(Engine::start(output, Arc::new(show), None).unwrap());
        let osc = OscServer::start(&engine).unwrap();
        let _web = WebRemote::start(&engine, osc.recorder()).unwrap();
        // With HOUSELIGHTS_LOOK_CHECK=1, Check the lights is on for the two minutes, and phones say what a light is.
        if std::env::var("HOUSELIGHTS_LOOK_CHECK").is_ok() {
            let desk = Arc::downgrade(&engine);
            on_describe(move |light, told| {
                let engine = desk.upgrade().ok_or("gone")?;
                let mut show = (*engine.show()).clone();
                let fixture = show.fixtures.iter_mut().find(|f| f.id == light).ok_or("no such light")?;
                match told {
                    Told::About(words) => fixture.description = words,
                    Told::Lands(landing) => fixture.lands = Some(landing),
                }
                engine.set_show(Arc::new(show))
            });
            engine.check(CheckStep::Start).unwrap();
            std::thread::sleep(Duration::from_secs(120));
            return;
        }
        std::thread::sleep(Duration::from_secs(60));
        engine.perform(Action::Panic).unwrap();
        std::thread::sleep(Duration::from_secs(60));
    }

    #[test]
    fn a_phone_presses_a_scene_with_the_pin() {
        // Art-Net to this Mac only, so the test never touches a real interface.
        let port = 47_000 + (std::process::id() % 2000) as u16;
        let show = Show {
            name: "Sunday".into(),
            fixtures: vec![Fixture { id: "d".into(), name: "D".into(), profile: "generic-dimmer".into(), address: 1, ..Default::default() }],
            scenes: vec![Scene {
                id: "w".into(),
                name: "WORSHIP".into(),
                color: "#5b8cff".into(),
                look: [("d".into(), [("Dimmer".into(), 200)].into())].into(),
                ..Default::default()
            }],
            osc: OscSettings { enabled: false, ..Default::default() },
            web: WebSettings { enabled: true, port, pin: "2468".into(), ..Default::default() },
            ..Default::default()
        };
        let output = OutputSelection::ArtNet { address: Ipv4Addr::LOCALHOST, universe: 0 };
        let engine = Arc::new(Engine::start(output, Arc::new(show), None).unwrap());
        let osc = OscServer::start(&engine).unwrap();
        let web = WebRemote::start(&engine, osc.recorder()).unwrap();
        let started = Instant::now();
        while !matches!(web.state(), WebState::Listening { .. }) {
            assert!(started.elapsed() < Duration::from_secs(5), "never listened: {:?}", web.state());
            std::thread::sleep(Duration::from_millis(50));
        }

        let (status, html) = call(port, "GET", "/", None, "");
        assert_eq!(status, 200);
        assert!(html.contains("<title>LightUsher remote</title>"));
        assert!(html[..4096].contains("<title>HouseLights"), "Android app 1.6 finds the Mac by these words");
        // The app's icon, for the PIN screen and a phone's home screen, needs no PIN.
        let mut icon = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(icon, "GET /icon.png HTTP/1.1\r\nHost: test\r\n\r\n").unwrap();
        let mut bytes = vec![];
        icon.read_to_end(&mut bytes).unwrap();
        assert!(bytes.starts_with(b"HTTP/1.1 200") && bytes.windows(4).any(|w| w == b"\x89PNG"), "the icon");
        assert_eq!(call(port, "GET", "/api/state", Some("1111"), "").0, 401);
        let (status, state) = call(port, "GET", "/api/state", Some("2468"), "");
        assert_eq!(status, 200);
        assert!(state.contains("\"name\":\"WORSHIP\"") && state.contains("\"active\":[]"), "{state}");
        assert!(state.contains("\"panic\":false,\"lost\":false,\"before\":false"), "{state}");

        let press = r#"{"do":"toggleScene","scene":"w","fade":null}"#;
        assert_eq!(call(port, "POST", "/api/do", Some("2468"), press).0, 200);
        assert_eq!(call(port, "POST", "/api/do", Some("2468"), r#"{"do":"panic"}"#).0, 403);
        std::thread::sleep(Duration::from_millis(200));
        let (_, state) = call(port, "GET", "/api/state", Some("2468"), "");
        assert!(state.contains("\"active\":[\"w\"]"), "{state}");
        assert!(osc.log().iter().any(|e| e.from.starts_with("Web ") && e.message == "Switch WORSHIP"));

        // Set times: the next one, and Skip for that moment only.
        assert!(!state.contains("\"clock\"") && !state.contains("proPresenter"), "only when set up: {state}");
        let mut timed = (*engine.show()).clone();
        timed.clock = crate::show::ClockSettings { enabled: true, times: vec![crate::show::ClockTime {
            at: "09:30".into(), days: (1..=7).collect(), date: None, action: Action::FireScene { scene: "w".into(), fade: None } }] };
        engine.set_show(Arc::new(timed.clone())).unwrap();
        let at = crate::clock::state(&timed).next.unwrap().at;
        let state = || call(port, "GET", "/api/state", Some("2468"), "").1;
        assert!(state().contains(&format!("\"clock\":{{\"at\":{at},\"what\":\"WORSHIP\",\"skipped\":false}}")), "{}", state());
        assert_eq!(call(port, "POST", "/api/skip", Some("1111"), &format!("{{\"at\":{at},\"skip\":true}}")).0, 401);
        assert_eq!(call(port, "POST", "/api/skip", Some("2468"), &format!("{{\"at\":{},\"skip\":true}}", at + 1)).0, 503);
        assert_eq!(call(port, "POST", "/api/skip", Some("2468"), &format!("{{\"at\":{at},\"skip\":true}}")).0, 200);
        assert!(state().contains("\"skipped\":true"));
        assert_eq!(call(port, "POST", "/api/skip", Some("2468"), &format!("{{\"at\":{at},\"skip\":false}}")).0, 200);
        assert!(state().contains("\"skipped\":false"));
        // Only by hand.
        assert!(state().contains("\"byHand\":false"));
        assert_eq!(call(port, "POST", "/api/hand", Some("1111"), r#"{"on":true}"#).0, 401);
        for on in [true, false] {
            assert_eq!(call(port, "POST", "/api/hand", Some("2468"), &format!("{{\"on\":{on}}}")).0, 200);
            std::thread::sleep(Duration::from_millis(100));
            assert!(engine.live().by_hand == on && state().contains(&format!("\"byHand\":{on}")));
        }

        // A touch panel on Wi-Fi gets its buttons, then only the lit ones, and can tap.
        let (status, lines) = call(port, "GET", "/api/panel?hash=0", Some("2468"), "");
        assert_eq!(status, 200);
        assert!(lines.starts_with("LAYOUT\nS\t60\t0\tSunday\n") && lines.contains("HB:1\nSTATE:w:1"), "{lines}");
        // The panel now shows in LightUsher as one on Wi-Fi.
        assert_eq!(web.wifi_panels().iter().map(|p| p.address.as_str()).collect::<Vec<_>>(), ["127.0.0.1"]);
        assert_eq!(web.wifi_panels()[0].signal, None, "an older panel says nothing about its signal");
        call(port, "GET", "/api/panel?hash=0&v=41&rssi=-71", Some("2468"), "");
        assert_eq!(web.wifi_panels()[0].signal, Some(-71), "program 41 says its Wi-Fi signal");
        call(port, "GET", "/api/panel?hash=0&v=41&rssi=40", Some("2468"), "");
        assert_eq!(web.wifi_panels()[0].signal, None, "a signal that cannot be is ignored");
        let hash = lines.lines().find_map(|l| l.strip_prefix("END:")).unwrap().to_owned();
        let (_, lines) = call(port, "GET", &format!("/api/panel?hash={hash}"), Some("2468"), "");
        assert!(lines.starts_with("HB:1\n"), "{lines}");
        let (_, lines) = call(port, "POST", "/api/panel/press", Some("2468"), "w");
        assert!(lines.starts_with("ACK:w\nHB:1\n"), "{lines}");
        assert_eq!(call(port, "GET", "/api/panel", Some("1"), "").0, 401);

        // Old programs never accept action ids. Program 36 must poll before pressing them.
        assert!(call(port, "POST", "/api/panel/press", Some("2468"), "@panic").1.starts_with("ERR:@panic:"));
        call(port, "GET", "/api/panel?v=36&id=wifi-test-panel&role=house", Some("2468"), "");
        let (_, lines) = call(port, "POST", "/api/panel/press", Some("2468"), "@blackout");
        assert!(lines.starts_with("ARM:@blackout\n") && lines.contains("STATE:@blackout:0"), "{lines}");
        let (_, lines) = call(port, "POST", "/api/panel/press", Some("2468"), "@blackout");
        assert!(lines.starts_with("ACK:@blackout\n") && lines.contains("STATE:@blackout:1"), "{lines}");
        let (_, lines) = call(port, "POST", "/api/panel/press", Some("2468"), "@blackout");
        assert!(lines.starts_with("ACK:@blackout\n") && lines.contains("STATE:@blackout:0"), "{lines}");
        assert!(call(port, "POST", "/api/panel/press", Some("2468"), "@panic").1.starts_with("ARM:@panic\n"));
        assert!(call(port, "POST", "/api/panel/press", Some("2468"), "@panic").1.starts_with("ACK:@panic\n"));
        // Phones show Panic while it is on (they cannot press it).
        assert!(call(port, "GET", "/api/state", Some("2468"), "").1.contains("\"panic\":true"));
        let mut chosen = (*engine.show()).clone();
        chosen.panel.scenes = vec!["@blackout".into()];
        chosen.panel.booth = vec!["@panic".into(), "w".into()];
        engine.set_show(Arc::new(chosen)).unwrap();
        assert!(call(port, "POST", "/api/panel/press", Some("2468"), "@panic").1.starts_with("ERR:@panic:"));
        assert!(call(port, "POST", "/api/panel/press", Some("2468"), "w").1.starts_with("ERR:w:"));
        call(port, "GET", "/api/panel?v=36&id=wifi-test-panel&role=booth", Some("2468"), "");
        let (_, lines) = call(port, "POST", "/api/panel/press", Some("2468"), "w");
        assert!(lines.starts_with("ACK:w\n") && lines.contains("STATE:w:1") && !lines.contains("STATE:@blackout:"), "{lines}");

        // A 4" panel's ear (program 40): asked only while listened to; its lines reach the ear store, keyed by its id.
        let ear_line = format!("EAR:0:2:{}", "8090".repeat(50));
        assert!(!call(port, "GET", "/api/panel?v=40&id=ear-test-panel", Some("2468"), "").1.contains("EAR:1"));
        crate::ear::start("ear-test-panel");
        assert!(call(port, "GET", "/api/panel?v=40&id=ear-test-panel", Some("2468"), "").1.contains("EAR:1\n"));
        let (status, lines) = call(port, "POST", "/api/panel/ear", Some("2468"), &ear_line);
        assert_eq!((status, lines.as_str()), (200, "EAR:1\n"));
        assert_eq!(crate::ear::take("ear-test-panel").frames.len(), 50);
        assert_eq!(call(port, "POST", "/api/panel/ear", Some("1"), &ear_line).0, 401);
        crate::ear::stop("ear-test-panel");
        assert_eq!(call(port, "POST", "/api/panel/ear", Some("2468"), &ear_line).1, "");

        // "Find this panel" (program 43): told once, in the poll of the panel with that chip id only.
        crate::panel::find_over_wifi("FIND0TEST001").unwrap();
        assert!(!call(port, "GET", "/api/panel?v=43&id=FIND0TEST002", Some("2468"), "").1.contains("FIND:"));
        assert!(call(port, "GET", "/api/panel?v=43&id=FIND0TEST001", Some("2468"), "").1.contains("FIND:1\n"));
        assert!(!call(port, "GET", "/api/panel?v=43&id=FIND0TEST001", Some("2468"), "").1.contains("FIND:"));

        // A message from the booth (program 47): in every poll of that panel only, until its tap has arrived.
        let poll = |id: &str| call(port, "GET", &format!("/api/panel?v=47&id={id}"), Some("2468"), "").1;
        crate::messages::send("WEB0MSG0TEST", "Parent needed").unwrap();
        assert!(poll("WEB0MSG0ELSE").contains("MSG:\n"));
        let told = poll("WEB0MSG0TEST");
        let number = told.split("MSG:").nth(1).unwrap().split('\t').next().unwrap().to_owned();
        assert!(told.contains("\tParent needed\n") && poll("WEB0MSG0TEST").contains(&number));
        assert!(call(port, "POST", "/api/panel/press", Some("2468"), &format!("@seen={number}")).1.starts_with("ACK:@seen\n"));
        assert!(poll("WEB0MSG0TEST").contains("MSG:\n"));
        crate::messages::clear("WEB0MSG0TEST");

        // A phone's message: only when phones may, only to panels that answer now, and its words come back to no phone.
        let send = |body: &str| call(port, "POST", "/api/message", Some("2468"), body);
        let wanted = r#"{"panels":["WEB0MSG0TEST"],"text":"Come to room 3"}"#;
        assert_eq!(send(wanted).0, 403);
        assert!(!call(port, "GET", "/api/state", Some("2468"), "").1.contains("\"messages\""));
        let mut allowed = (*engine.show()).clone();
        allowed.web.messages = true;
        engine.set_show(Arc::new(allowed)).unwrap();
        crate::messages::set_in_reach(vec![("WEB0MSG0TEST".into(), "Nursery".into())]);
        assert_eq!(call(port, "POST", "/api/message", Some("1111"), wanted).0, 401);
        assert_eq!(send(r#"{"panels":["WEB0MSG0TEST","SOMEWHERE"],"text":"Come"}"#).0, 503);
        assert_eq!(send(r#"{"panels":[],"text":"Come"}"#).0, 503);
        assert_eq!(send(r#"{"panels":["WEB0MSG0TEST"],"text":" "}"#).0, 400);
        assert_eq!(send("nonsense").0, 400);
        assert!(poll("WEB0MSG0TEST").contains("MSG:\n"), "none of those arrived");
        let (status, sent) = send(wanted);
        let number = sent.chars().filter(char::is_ascii_digit).collect::<String>();
        assert_eq!((status, sent.as_str()), (200, format!("{{\"sent\":[{number}]}}").as_str()));
        assert!(poll("WEB0MSG0TEST").contains(&format!("MSG:{number}\tCome to room 3\n")));
        let (_, state) = call(port, "GET", "/api/state", Some("2468"), "");
        assert!(state.contains("Nursery") && state.contains(&number) && state.contains("shown") && !state.contains("room 3"), "{state}");
        assert!(osc.log().iter().all(|l| !format!("{l:?}").contains("room 3")), "nor to the log");
        // The PIN for messages only: those, and nothing about the lights, whatever else is asked for.
        assert_eq!(call(port, "GET", "/api/state", Some("80529"), "").0, 401);
        let mut both = (*engine.show()).clone();
        both.web.message_pin = "80529".into();
        engine.set_show(Arc::new(both.clone())).unwrap();
        let (status, state) = call(port, "GET", "/api/state", Some("80529"), "");
        assert!(status == 200 && state.contains("Nursery") && !state.contains("WORSHIP") && !state.contains("master"), "{state}");
        for (method, path) in [("POST", "/api/do"), ("POST", "/api/cue"), ("POST", "/api/check"), ("POST", "/api/describe"), ("POST", "/api/lands"), ("POST", "/api/skip"), ("POST", "/api/hand"), ("GET", "/api/panel?v=47&id=WEB0MSG0TEST"), ("POST", "/api/panel/press"), ("POST", "/api/panel/ear")] {
            assert_eq!(call(port, method, path, Some("80529"), r#"{"do":"blackout","on":true}"#).0, 403, "{path}");
        }
        let (status, own) = call(port, "POST", "/api/message", Some("80529"), r#"{"panels":["WEB0MSG0TEST"],"text":"Come to room 3"}"#);
        assert_eq!(status, 200);
        let number = own.chars().filter(char::is_ascii_digit).collect::<String>();
        both.web.messages = false;
        engine.set_show(Arc::new(both.clone())).unwrap();
        assert_eq!(call(port, "GET", "/api/state", Some("80529"), "").0, 401, "nothing to do for it then");
        both.web.messages = true;
        engine.set_show(Arc::new(both)).unwrap();
        assert_eq!(send(r#"{"takeBack":[1]}"#).0, 200);
        assert!(poll("WEB0MSG0TEST").contains(&number), "somebody else's number changes nothing here");
        assert_eq!(send(&format!("{{\"takeBack\":[{number}]}}")).0, 200);
        assert!(poll("WEB0MSG0TEST").contains("MSG:\n"));

        // Check the lights: started on the Mac, answered on a phone, for the light it shows.
        let answer = |body: &str| { let said = call(port, "POST", "/api/check", Some("2468"), body); std::thread::sleep(Duration::from_millis(80)); said };
        let asked = || call(port, "GET", "/api/state", Some("2468"), "").1;
        assert!(!asked().contains("\"check\""));
        assert_eq!(answer(r#"{"say":"start"}"#).0, 403);
        engine.check(CheckStep::Start).unwrap();
        std::thread::sleep(Duration::from_millis(80));
        let first = engine.live().check.clone().and_then(|c| c.light).expect("a light to check");
        assert!(asked().contains(&format!("\"check\":{{\"light\":\"{first}\"")), "{}", asked());
        // Whoever stands under it says what it is.
        let describe = |light: &str, about: &str| call(port, "POST", "/api/describe", Some("2468"), &serde_json::json!({ "light": light, "about": about }).to_string());
        assert_eq!(describe(&first, "Pulpit").0, 403, "nobody to do it");
        assert!(asked().contains("\"describe\":false"));
        let desk = Arc::downgrade(&engine);
        on_describe(move |light, told| {
            let engine = desk.upgrade().ok_or("gone")?;
            let mut show = (*engine.show()).clone();
            let fixture = show.fixtures.iter_mut().find(|f| f.id == light).ok_or("no such light")?;
            match told {
                Told::About(words) => fixture.description = words,
                Told::Lands(landing) => fixture.lands = Some(landing),
            }
            engine.set_show(Arc::new(show))
        });
        assert_eq!(describe(&first, "  Over the piano,\nlights the\tpulpit ").0, 200);
        assert!(asked().contains("\"about\":\"Over the piano, lights the pulpit\",\"describe\":true"), "{}", asked());
        assert_eq!(describe("another", "x").0, 403, "only what this check has shown");
        // And where it lands, tapped on the plan.
        let tap = |light: &str, x: f32, y: f32| call(port, "POST", "/api/lands", Some("2468"), &serde_json::json!({ "light": light, "x": x, "y": y }).to_string());
        assert!(asked().contains("\"plan\":{\"at\":[["), "{}", asked());
        assert_eq!((tap(&first, 0.25, 3.0).0, tap("another", 0.1, 0.1).0), (200, 403));
        let landed = || engine.show().fixtures.iter().find(|f| f.id == first).and_then(|f| f.lands);
        assert_eq!(landed(), Some(crate::show::Landing { x: 0.25, y: 1.0, size: crate::show::Landing::USUAL }), "never off the plan");
        assert_eq!(call(port, "POST", "/api/lands", Some("2468"), "{}").0, 400);
        assert_eq!(describe(&first, &"é".repeat(200)).0, 200);
        assert_eq!(engine.show().fixtures.iter().find(|f| f.id == first).map(|f| f.description.chars().count()), Some(crate::show::DESCRIPTION_LENGTH));
        assert_eq!(engine.live().check.clone().and_then(|c| c.light), Some(first.clone()), "the check goes on");
        set_editing_locked(true);
        assert_eq!(describe(&first, "Pulpit").0, 403, "the padlock on the Mac");
        set_editing_locked(false);
        assert_eq!(answer(r#"{"say":"works","light":"another"}"#).0, 503);
        assert_eq!(answer(&format!("{{\"say\":\"broken\",\"light\":\"{first}\"}}")).0, 200);
        assert_eq!(answer(&format!("{{\"say\":\"broken\",\"light\":\"{first}\"}}")).0, 503, "a second tap does not answer for the next light");
        assert_eq!(engine.live().check.clone().map(|c| (c.done, c.broken)), Some((1, vec![first])));
        engine.check(CheckStep::Close).unwrap();
        std::thread::sleep(Duration::from_millis(80));
        assert!(!asked().contains("\"check\""));
        assert_eq!(describe("another", "x").0, 403, "only during a check");

        // The page can be put on a home screen.
        let (status, manifest) = call(port, "GET", "/app.webmanifest", None, "");
        assert!(status == 200 && serde_json::from_str::<serde_json::Value>(&manifest).unwrap()["icons"].as_array().unwrap().len() == 3);

        // A room panel gets its room's lights, and nothing of the show.
        let _turn = crate::hubs::test_turn();
        crate::hubs::set_panel_room("web0room0test", Some("Nursery")).unwrap();
        let room = poll("WEB0ROOM0TEST");
        assert!(room.contains("\tNursery\n") && !room.contains("@blackout") && !room.contains("STATE:w:"), "{room}");
        let pressed = call(port, "POST", "/api/panel/press", Some("2468"), "w").1;
        assert!(pressed.starts_with("ERR:w:Not in this room\n"), "a scene is out of its reach: {pressed}");
        crate::hubs::set_panel_room("WEB0ROOM0TEST", None).unwrap();
        assert!(poll("WEB0ROOM0TEST").contains("STATE:@blackout:"));
        drop(_turn);

        // A phone that stops halfway through sending holds up only itself: others are still answered at once.
        let mut stalled = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(stalled, "POST /api/do HTTP/1.1\r\nHost: test\r\nX-PIN: 2468\r\nContent-Length: 100\r\n\r\n{{\"do\"").unwrap();
        std::thread::sleep(Duration::from_millis(300));
        let asked = Instant::now();
        assert_eq!(call(port, "GET", "/api/state", Some("2468"), "").0, 200);
        assert!(asked.elapsed() < Duration::from_secs(2), "waited {:?} behind a stalled request", asked.elapsed());
        drop(stalled);

        // Five wrong PINs lock this device out, even with the right one.
        for _ in 0..ATTEMPTS {
            call(port, "GET", "/api/state", Some("0000"), "");
        }
        assert_eq!(call(port, "GET", "/api/state", Some("2468"), "").0, 429);
    }

    #[test]
    fn bounded_connections_recover_and_reject_overload() {
        let show = Show {
            fixtures: vec![Fixture { id: "d".into(), name: "D".into(), profile: "generic-dimmer".into(), address: 1, ..Default::default() }],
            scenes: vec![Scene {
                id: "w".into(),
                name: "WORSHIP".into(),
                look: [("d".into(), [("Dimmer".into(), 200)].into())].into(),
                ..Default::default()
            }],
            osc: OscSettings { enabled: false, ..Default::default() },
            web: WebSettings { enabled: true, port: 0, pin: "2468".into(), ..Default::default() },
            ..Default::default()
        };
        let engine = Arc::new(Engine::start(OutputSelection::ArtNet { address: Ipv4Addr::LOCALHOST, universe: 0 }, Arc::new(show), None).unwrap());
        let osc = OscServer::start(&engine).unwrap();
        let web = WebRemote::start(&engine, osc.recorder()).unwrap();
        let started = Instant::now();
        let port = loop {
            if let WebState::Listening { port, .. } = web.state() { break port; }
            assert!(started.elapsed() < Duration::from_secs(5), "{:?}", web.state());
            std::thread::sleep(Duration::from_millis(10));
        };
        let connect = || {
            let socket = TcpStream::connect(("127.0.0.1", port)).unwrap();
            socket.set_read_timeout(Some(Duration::from_secs(7))).unwrap();
            socket.set_write_timeout(Some(Duration::from_secs(1))).unwrap();
            socket
        };
        let receive = |socket: &mut TcpStream| {
            let mut answer = String::new();
            // An early rejection can close with unread input; TCP may report reset after the reply.
            let result = socket.read_to_string(&mut answer);
            assert!(result.is_ok() || result.as_ref().is_err_and(|e| e.kind() == std::io::ErrorKind::ConnectionReset), "{result:?}");
            answer
        };
        let partial = "POST /api/do HTTP/1.1\r\nX-PIN: 2468\r\nContent-Length: 100\r\n\r\n";
        // One device can hold only a few connections: past that it is told "busy" at once, so it cannot hold every
        // worker (the tests all come from 127.0.0.1, one device).
        let mut stalled = Vec::new();
        for _ in 0..http::PER_DEVICE {
            let mut socket = connect();
            socket.write_all(partial.as_bytes()).unwrap();
            socket.write_all(&[b' '; 50]).unwrap();
            stalled.push(socket);
        }
        std::thread::sleep(Duration::from_millis(150));
        let asked = Instant::now();
        assert_eq!(call(port, "POST", "/api/do", Some("2468"), r#"{"do":"toggleScene","scene":"w","fade":null}"#).0, 503);
        assert!(asked.elapsed() < Duration::from_secs(1), "refused at once, not queued");
        // Sent in many small pieces, as a phone on weak Wi-Fi would: the answer still gets there, every time.
        for _ in 0..30 {
            assert_eq!(call(port, "GET", "/api/state", Some("2468"), "").0, 503);
        }
        drop(stalled);
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(call(port, "POST", "/api/do", Some("2468"), r#"{"do":"toggleScene","scene":"w","fade":null}"#).0, 200);
        std::thread::sleep(Duration::from_millis(200));
        let (_, state) = call(port, "GET", "/api/state", Some("2468"), "");
        assert!(state.contains("\"active\":[\"w\"]"), "{state}");

        // Complete slowly, but comfortably inside both the idle and absolute limits.
        let mut slow = connect();
        let body = r#"{"do":"toggleScene","scene":"w","fade":null}"#;
        write!(slow, "POST /api/do HTTP/1.1\r\nX-PIN: 2468\r\nContent-Length: {}\r\n\r\n", body.len()).unwrap();
        for chunk in body.as_bytes().chunks(10) {
            slow.write_all(chunk).unwrap();
            std::thread::sleep(Duration::from_millis(150));
        }
        assert!(receive(&mut slow).starts_with("HTTP/1.1 200"));

        // Each byte beats the idle timeout, but cannot extend the absolute deadline.
        let mut trickle = connect();
        trickle.write_all(partial.as_bytes()).unwrap();
        let mut sender = trickle.try_clone().unwrap();
        let writer = std::thread::spawn(move || {
            for _ in 0..14 {
                if sender.write_all(b" ").is_err() { break; }
                std::thread::sleep(Duration::from_millis(500));
            }
        });
        let asked = Instant::now();
        let answer = receive(&mut trickle);
        assert!(!answer.starts_with("HTTP/1.1 200"));
        assert!(asked.elapsed() >= Duration::from_secs(4));
        assert!(asked.elapsed() < http::DEADLINE + Duration::from_secs(1));
        writer.join().unwrap();

        let mut large = connect();
        large.write_all(format!("GET / HTTP/1.1\r\nX-Large: {}\r\n\r\n", "x".repeat(8192)).as_bytes()).unwrap();
        assert!(receive(&mut large).starts_with("HTTP/1.1 431"));

        let mut busy = Vec::new();
        for _ in 0..WORKERS + QUEUE {
            let mut socket = connect();
            socket.write_all(partial.as_bytes()).unwrap();
            busy.push(socket);
            std::thread::sleep(Duration::from_millis(10));
        }
        for _ in 0..3 {
            let asked = Instant::now();
            let mut overflow = connect();
            assert!(receive(&mut overflow).starts_with("HTTP/1.1 503"));
            assert!(asked.elapsed() < Duration::from_secs(1));
        }
        drop(busy);
        drop(engine);
        let stopped = Instant::now();
        loop {
            if let Ok(listener) = TcpListener::bind((crate::network::everywhere(), port)) { drop(listener); break; }
            assert!(stopped.elapsed() < Duration::from_secs(3), "listener did not close");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// More stalled phones than there are workers still leave everyone else answered at once: requests are read in
    /// full before a worker takes them.
    #[test]
    fn stalled_phones_never_hold_the_workers() {
        let show = Show { web: WebSettings { enabled: true, port: 0, pin: "2468".into(), ..Default::default() }, osc: OscSettings { enabled: false, ..Default::default() }, ..Default::default() };
        let engine = Arc::new(Engine::start(OutputSelection::ArtNet { address: Ipv4Addr::LOCALHOST, universe: 0 }, Arc::new(show), None).unwrap());
        let osc = OscServer::start(&engine).unwrap();
        let web = WebRemote::start(&engine, osc.recorder()).unwrap();
        let started = Instant::now();
        let port = loop {
            if let WebState::Listening { port, .. } = web.state() { break port; }
            assert!(started.elapsed() < Duration::from_secs(5), "{:?}", web.state());
            std::thread::sleep(Duration::from_millis(10));
        };
        // Each connection counts as its own phone here, so the per-device limit does not refuse them.
        http::SEPARATE_DEVICES_ON.store(port, Ordering::Relaxed);
        let stalled: Vec<_> = (0..WORKERS * 3)
            .map(|i| {
                let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
                // Half the headers, or whole headers and half the body.
                let half = if i % 2 == 0 { "GET /api/state HTTP/1.1\r\nX-PI" } else { "POST /api/do HTTP/1.1\r\nX-PIN: 2468\r\nContent-Length: 50\r\n\r\n{\"do\"" };
                s.write_all(half.as_bytes()).unwrap();
                s
            })
            .collect();
        std::thread::sleep(Duration::from_millis(200));
        for _ in 0..5 {
            let asked = Instant::now();
            assert_eq!(call(port, "GET", "/api/state", Some("2468"), "").0, 200);
            assert!(asked.elapsed() < Duration::from_millis(500), "waited {:?} behind stalled phones", asked.elapsed());
        }
        drop(stalled);
    }

    /// How many phones, iPads and panels the remote copes with at once, and that the lights keep going meanwhile.
    /// Slow, so only on request: `cargo test -p houselights-engine --release load -- --ignored --nocapture`.
    /// Each simulated phone acts like the phone page: it asks what is lit, waits a second after the answer, and gives up
    /// after 3 s; one phone in five also presses a scene every 3 s. Four Wi-Fi panels ask once a second. A "stalled"
    /// phone holds the most connections one device may (3) open without finishing them, again and again.
    #[test]
    #[ignore]
    fn load_many_phones() {
        use std::net::UdpSocket;
        use std::sync::atomic::AtomicUsize;

        #[derive(Default)]
        struct Tally { ok: Vec<Duration>, busy: usize, failed: usize }
        impl Tally {
            fn line(&self, what: &str) -> String {
                let mut t = self.ok.clone();
                t.sort();
                let at = |q: f64| t.get(((t.len() as f64 - 1.0) * q).round() as usize).map_or(0.0, |d| d.as_secs_f64() * 1000.0);
                let total = t.len() + self.busy + self.failed;
                format!("{what:<8} {total:>6} sent  {:>6} ok  {:>4} busy  {:>4} no answer   typical {:>5.1} ms  95% {:>6.1} ms  slowest {:>6.1} ms",
                    t.len(), self.busy, self.failed, at(0.5), at(0.95), at(1.0))
            }
        }
        fn ask(port: u16, method: &str, path: &str, body: &str) -> Result<(u16, Duration), ()> {
            let started = Instant::now();
            let mut stream = TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, port).into(), Duration::from_secs(3)).map_err(|_| ())?;
            let left = || Duration::from_secs(3).saturating_sub(started.elapsed()).max(Duration::from_millis(1));
            stream.set_write_timeout(Some(left())).map_err(|_| ())?;
            write!(stream, "{method} {path} HTTP/1.1\r\nHost: test\r\nX-PIN: 1357\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).map_err(|_| ())?;
            stream.set_read_timeout(Some(left())).map_err(|_| ())?;
            let mut text = String::new();
            stream.read_to_string(&mut text).map_err(|_| ())?;
            let status = text.split(' ').nth(1).and_then(|s| s.parse().ok()).ok_or(())?;
            Ok((status, started.elapsed()))
        }

        // The sample show, with the remote on (test PIN) and the lights going out as sACN to this Mac only, where the
        // test listens to check the frames keep coming.
        let mut show = Show::parse(include_str!("../../../examples/sample-service.json")).unwrap();
        show.web = WebSettings { enabled: true, port: 0, pin: "1357".into(), ..Default::default() };
        show.osc.enabled = false;
        let scenes: Vec<String> = show.scenes.iter().map(|s| s.id.clone()).collect();
        let lights = UdpSocket::bind((Ipv4Addr::LOCALHOST, crate::network::SACN_PORT)).expect("sACN port free on this Mac");
        lights.set_read_timeout(Some(Duration::from_millis(200))).unwrap();
        let output = OutputSelection::Sacn { address: Some(Ipv4Addr::LOCALHOST), universe: 1 };
        let engine = Arc::new(Engine::start(output, Arc::new(show), None).unwrap());
        let osc = OscServer::start(&engine).unwrap();
        let web = WebRemote::start(&engine, osc.recorder()).unwrap();
        let started = Instant::now();
        let port = loop {
            if let WebState::Listening { port, .. } = web.state() { break port; }
            assert!(started.elapsed() < Duration::from_secs(5), "{:?}", web.state());
            std::thread::sleep(Duration::from_millis(10));
        };
        http::SEPARATE_DEVICES_ON.store(port, Ordering::Relaxed);

        let run_for = Duration::from_secs(15);
        let mut report = Vec::new();
        for (phones, stalled) in [(20, 0), (50, 0), (100, 0), (50, 1), (50, 2), (100, 2)] {
            let stop = Arc::new(AtomicBool::new(false));
            let polls = Arc::new(Mutex::new(Tally::default()));
            let presses = Arc::new(Mutex::new(Tally::default()));
            let panels = Arc::new(Mutex::new(Tally::default()));
            let held = Arc::new(AtomicUsize::new(0));
            let mut threads = Vec::new();
            let note = |tally: &Mutex<Tally>, result: Result<(u16, Duration), ()>| {
                let mut tally = lock(tally);
                match result {
                    Ok((200, took)) => tally.ok.push(took),
                    Ok((503, _)) => tally.busy += 1,
                    _ => tally.failed += 1,
                }
            };
            for n in 0..phones {
                let (stop, polls, presses, scenes) = (stop.clone(), polls.clone(), presses.clone(), scenes.clone());
                threads.push(std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis((n as u64 * 997) % 1000));
                    let presser = n % 5 == 0;
                    let mut next_press = Instant::now() + Duration::from_millis(500 + (n as u64 * 331) % 3000);
                    let mut pressed = 0;
                    while !stop.load(Ordering::Relaxed) {
                        note(&polls, ask(port, "GET", "/api/state", ""));
                        if presser && Instant::now() >= next_press {
                            let scene = &scenes[(n + pressed) % scenes.len()];
                            let body = format!(r#"{{"do":"toggleScene","scene":"{scene}","fade":null}}"#);
                            note(&presses, ask(port, "POST", "/api/do", &body));
                            pressed += 1;
                            next_press = Instant::now() + Duration::from_secs(3);
                        }
                        std::thread::sleep(Duration::from_secs(1));
                    }
                }));
            }
            for n in 0..4u64 {
                let (stop, panels) = (stop.clone(), panels.clone());
                threads.push(std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(n * 250));
                    let mut hash = "0".to_owned();
                    while !stop.load(Ordering::Relaxed) {
                        let started = Instant::now();
                        let result = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).ok().and_then(|mut s| {
                            s.set_read_timeout(Some(Duration::from_millis(900))).ok()?;
                            write!(s, "GET /api/panel?hash={hash} HTTP/1.1\r\nX-PIN: 1357\r\nContent-Length: 0\r\n\r\n").ok()?;
                            let mut text = String::new();
                            s.read_to_string(&mut text).ok()?;
                            if let Some(h) = text.lines().find_map(|l| l.strip_prefix("END:")) { hash = h.to_owned(); }
                            text.split(' ').nth(1)?.parse::<u16>().ok()
                        });
                        note(&panels, result.map(|status| (status, started.elapsed())).ok_or(()));
                        std::thread::sleep(Duration::from_secs(1));
                    }
                }));
            }
            // A stalled phone: three connections that send half a request and then nothing, each opened again as soon
            // as the server cuts it off.
            for _ in 0..stalled * http::PER_DEVICE {
                let (stop, held) = (stop.clone(), held.clone());
                threads.push(std::thread::spawn(move || {
                    while !stop.load(Ordering::Relaxed) {
                        let Ok(mut s) = TcpStream::connect((Ipv4Addr::LOCALHOST, port)) else { continue };
                        let _ = s.write_all(b"POST /api/do HTTP/1.1\r\nX-PIN: 1357\r\nContent-Length: 100\r\n\r\n{\"do\"");
                        let _ = s.set_read_timeout(Some(Duration::from_millis(200)));
                        held.fetch_add(1, Ordering::Relaxed);
                        let mut sink = [0u8; 256];
                        while !stop.load(Ordering::Relaxed) {
                            match s.read(&mut sink) {
                                Ok(0) => break,
                                Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
                                _ => break,
                            }
                        }
                    }
                }));
            }

            // Meanwhile, the gaps between light frames (40 a second, so 25 ms apart).
            let watched = Instant::now();
            let (mut frames, mut last, mut worst, mut universe) = (0usize, None::<Instant>, Duration::ZERO, None);
            let mut buf = [0u8; 700];
            while watched.elapsed() < run_for {
                let Ok(n) = lights.recv(&mut buf) else { continue };
                if n < 126 { continue }
                let this = u16::from_be_bytes([buf[113], buf[114]]);
                if *universe.get_or_insert(this) != this { continue }
                let now = Instant::now();
                if let Some(before) = last { worst = worst.max(now - before); }
                last = Some(now);
                frames += 1;
            }
            stop.store(true, Ordering::Relaxed);
            for thread in threads { thread.join().unwrap(); }
            let seconds = run_for.as_secs_f64();
            report.push(format!(
                "\n{phones} phones + 4 Wi-Fi panels{}:\n  {}\n  {}\n  {}\n  lights   {:.1} frames a second, longest gap {:.1} ms{}",
                if stalled > 0 { format!(" + {stalled} stalled phone{} ({} stalled connections opened)", if stalled > 1 { "s" } else { "" }, held.load(Ordering::Relaxed)) } else { String::new() },
                lock(&polls).line("asks"), lock(&presses).line("presses"), lock(&panels).line("panels"),
                frames as f64 / seconds, worst.as_secs_f64() * 1000.0,
                "",
            ));
            println!("{}", report.last().unwrap());
            for (what, tally) in [("asks", &polls), ("presses", &presses), ("panels", &panels)] {
                let tally = lock(tally);
                assert!(tally.busy + tally.failed <= tally.ok.len() / 100, "{what}: too many unanswered with {phones} phones and {stalled} stalled");
            }
            std::thread::sleep(Duration::from_secs(2));
        }
        http::SEPARATE_DEVICES_ON.store(0, Ordering::Relaxed);
    }

    #[test]
    fn reads_a_panels_name_from_its_address() {
        assert_eq!(percent_decoded("Booth%20left"), "Booth left");
        assert_eq!(percent_decoded("Caf%C3%A9+%zz"), "Café %zz");
    }

    #[test]
    fn finds_this_macs_addresses() {
        assert!(addresses().iter().all(|a| a.parse::<Ipv4Addr>().is_ok_and(|ip| !ip.is_loopback())));
    }
}
