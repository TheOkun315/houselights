//! Following ProPresenter: what it shows starts scenes, with no MIDI notes on the slides.
//!
//! ProPresenter (7.9.2 and later) answers over its own network once Settings › Network › Enable Network is on.
//! LightUsher only ever reads from it. One thread, `propresenter`, does all the waiting: it subscribes to changes,
//! works out the names that go with what is showing (the slide's label and group, the playlist item, the header above
//! it, the library), and hands the best-fitting rule's action to the engine's queue like any other remote. If
//! ProPresenter is slow, closed or unplugged, the lights stay as they are.
//!
//! When it acts:
//! * only when ProPresenter moves to something that another rule fits, so a scene pressed by hand holds until then
//!   (a rule for a slide's label acts on every new slide that has it, as a MIDI note on the slide would);
//! * what is already showing when LightUsher starts, or when following is turned on, is only noted: starting
//!   LightUsher again during a service must not change the lights;
//! * a scene that adds to the others (without "Only one at a time") goes out again when its rule no longer fits: one
//!   started for the chorus does not stay on into the talk. Unless someone turned it off meanwhile: then it is theirs;
//! * changing the rules never changes the lights by itself. A new rule for what is showing counts from the next slide
//!   on, and the line on Live offers to start its scene at once;
//! * after a lost connection it catches up, unless someone changed the lights meanwhile;
//! * never while Panic or "Only by hand" is on.
//!
//! UNTESTED with a real ProPresenter: written from its published description (openapi.propresenter.com) and what other
//! programs that use it have found, and tried against `propresenter/stand_in.rs`.

use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::Value;

use crate::Engine;
use crate::journal;
use crate::osc::Recorder;
use crate::rig::Live;
use crate::show::{Action, ProPresenterKind, ProPresenterRule, ProPresenterSettings, Show};

mod api;
mod http;
#[cfg(test)]
mod stand_in;

#[cfg(test)]
mod tests;

pub use api::Showing;
use api::{Deck, Place, Playlist, Presentation};
use http::{Address, Answer, Failure};

/// ProPresenter sends a change as several messages: wait this long after the last one before working it out.
const SETTLE: Duration = Duration::from_millis(120);
/// But no longer than this after the first.
const SETTLE_MOST: Duration = Duration::from_millis(500);
/// Every wait is this short at most, to notice changed settings and the app closing.
const TICK: Duration = Duration::from_millis(100);
/// Its clock comes every second. This long without anything, ask whether it is still there.
const QUIET: Duration = Duration::from_secs(6);
const ANSWER: Duration = Duration::from_secs(3);
/// Between tries to reach it.
const AGAIN: Duration = if cfg!(test) { Duration::from_millis(200) } else { Duration::from_secs(3) };
/// Looking through this Mac's programs for its port takes some work, so not at every try.
const LOOK_AGAIN: Duration = Duration::from_secs(10);
/// Labels and groups edited while a presentation is on are read again, but not at every slide, and without keeping the
/// slide's scene waiting for long.
const READ_AGAIN: Duration = Duration::from_secs(20);
const A_LOOK: Duration = Duration::from_millis(300);
/// All the questions of a new connection together.
const OPENING: Duration = Duration::from_secs(6);
/// While an answer is missing, nothing is started yet, so that a header's scene does not flash by before the chorus's.
/// But after this long it goes by what there is.
const WHOLE_WITHIN: Duration = Duration::from_secs(1);
/// How often in a row to look again soon for what is missing. After that, at the next slide.
const LOOKS: u8 = 4;
/// The most a refusal of four topics may say.
const MOST_REFUSED: usize = 64 << 10;

const NOT_OPEN: &str = "ProPresenter is not open on this Mac";
const NETWORK_OFF: &str = "ProPresenter is open, but its network does not answer. In ProPresenter, turn on Enable Network under Settings › Network (version 7.9.2 or later).";
const TOO_OLD: &str = "This version of ProPresenter cannot be followed. It needs 7.9.2 or later.";
const STOPPED: &str = "It stopped answering";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Link {
    #[default]
    Off,
    Looking,
    Connected,
    /// Not reached; `problem` says why. Tries again by itself.
    Failed,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProPresenterState {
    pub link: Link,
    pub problem: Option<String>,
    /// "ProPresenter 7.16.2", as it names itself.
    pub version: String,
    /// "127.0.0.1:50001".
    pub address: String,
    pub showing: Showing,
    /// The place in the show's list of the rule that fits what is showing.
    pub rule: Option<usize>,
}

/// One row of a playlist.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Row {
    pub name: String,
    pub header: bool,
}

/// Names to choose from when making a rule.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Names {
    pub playlist: String,
    /// The playlist's rows as they stand, headers and items, to make cues from.
    pub order: Vec<Row>,
    pub headers: Vec<String>,
    pub items: Vec<String>,
    pub groups: Vec<String>,
    pub labels: Vec<String>,
    pub libraries: Vec<String>,
}

/// One row of the playlist, and the place of the rule that starts something when ProPresenter reaches it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Planned {
    pub name: String,
    pub header: bool,
    /// Always `None` for a header: nothing is shown until an item under it is.
    pub rule: Option<usize>,
}

/// What the rules would do with the playlist as it stands, row by row, without doing any of it.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Plan {
    pub playlist: String,
    pub rows: Vec<Planned>,
    /// Rules for a header or an item that no row has: a name typed differently, or left from another week.
    pub unused: Vec<usize>,
}

#[derive(Default)]
struct Shared {
    state: ProPresenterState,
    address: Option<Address>,
}

#[derive(Clone)]
pub struct ProPresenterLink {
    shared: Arc<Mutex<Shared>>,
}

impl ProPresenterLink {
    /// Follows until the engine is dropped, and the show's settings as they change.
    pub fn start(engine: &Arc<Engine>, recorder: Recorder) -> std::io::Result<Self> {
        let shared = Arc::new(Mutex::new(Shared::default()));
        std::thread::Builder::new().name("propresenter".into()).spawn({
            let (engine, shared) = (Arc::downgrade(engine), shared.clone());
            move || Follower { engine, recorder, shared, memory: Memory::default(), port: None, looked: None, said: None }.run()
        })?;
        Ok(Self { shared })
    }

    pub fn state(&self, show: &Show) -> ProPresenterState {
        let mut state = lock(&self.shared).state.clone();
        state.rule = api::best(&show.pro_presenter.rules, &state.showing);
        state
    }

    /// What is showing, the broadest name first, for one line: "Worship › Amazing Grace › Chorus". `None`: not connected.
    pub fn words(&self) -> Option<String> {
        let state = &lock(&self.shared).state;
        let s = &state.showing;
        let names = [&s.header, if s.item.is_empty() { &s.presentation } else { &s.item }, &s.group, &s.label];
        (state.link == Link::Connected)
            .then(|| names.iter().map(|n| n.trim()).filter(|n| !n.is_empty()).collect::<Vec<_>>().join(" › "))
    }

    /// Asks ProPresenter for names to make rules with. Waits for its answers, so not for the window's own thread.
    pub fn names(&self) -> Result<Names, String> {
        let address = lock(&self.shared).address.clone().ok_or("ProPresenter is not connected")?;
        Ok(names(&address))
    }

    /// Goes through ProPresenter's playlist with the show's rules, only to look. Waits for its answers, as `names` does.
    pub fn plan(&self, show: &Show) -> Result<Plan, String> {
        let address = lock(&self.shared).address.clone().ok_or("ProPresenter is not connected")?;
        let found = playlist(&address);
        Ok(found.map(|p| plan(&p, &show.pro_presenter.rules)).unwrap_or_default())
    }
}

/// The names of the slides' groups and labels, and the library, are not in the playlist: rules for those may still act.
fn plan(playlist: &Playlist, rules: &[ProPresenterRule]) -> Plan {
    let mut header = String::new();
    let mut fitting = vec![false; rules.len()];
    let rows = playlist.items.iter().map(|row| {
        let name = row.id.name.clone();
        if row.kind == "header" {
            header.clone_from(&name);
            return Planned { name, header: true, rule: None };
        }
        let showing = Showing { playlist: playlist.id.name.clone(), header: header.clone(), item: name.clone(), ..Default::default() };
        for (fits, rule) in fitting.iter_mut().zip(rules) {
            *fits |= api::best(std::slice::from_ref(rule), &showing).is_some();
        }
        Planned { name, header: false, rule: api::best(rules, &showing) }
    }).collect();
    let named = |rule: &ProPresenterRule| matches!(rule.kind, ProPresenterKind::Header | ProPresenterKind::Item) && !rule.text.trim().is_empty();
    let unused = (0..rules.len()).filter(|i| !fitting[*i] && named(&rules[*i])).collect();
    Plan { playlist: playlist.id.name.clone(), rows, unused }
}

/// The playlist that is playing, or else the one that is chosen in ProPresenter's window.
fn playlist(address: &Address) -> Option<Playlist> {
    let ask = |what: &str| http::get(address, &format!("/v1/{what}"), ANSWER).unwrap_or_default();
    let playing = api::named(&ask("playlist/active")["presentation"]["playlist"]);
    let playlist = playing.or_else(|| api::named(&ask("playlist/focused")["playlist"])).filter(|p| is_id(&p.uuid))?;
    Playlist::read(&ask(&format!("playlist/{}", playlist.uuid)))
}

fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(|e| e.into_inner())
}

/// What was done about ProPresenter, across lost connections.
#[derive(Default)]
struct Memory {
    /// The rule that fitted last, whether or not it was acted on.
    rule: Option<ProPresenterRule>,
    slide: Option<(String, usize)>,
    /// The last action handed to the engine, or found already done.
    done: Option<Action>,
    /// A scene started for the last rule that adds to the others, so it goes out with it; and whether it was seen on.
    added: Option<(String, bool)>,
    /// How the lights stood when the connection was lost. `None`: not connected before, so only take note.
    left: Option<Look>,
    /// Where ProPresenter was at the first look of this connection, and whether that was acted on. The same goes for
    /// what a slow answer adds about that place later: a header named two seconds late starts nothing either.
    opening: Option<(Place, bool)>,
}

/// Enough of the lights' state to tell whether someone changed it.
#[derive(Clone, Debug, PartialEq)]
struct Look {
    scenes: Vec<String>,
    cue: Option<String>,
    blackout: bool,
    panic: bool,
}

impl Look {
    fn of(live: &Live) -> Self {
        Self { scenes: live.scenes.clone(), cue: live.cue.clone(), blackout: live.blackout, panic: live.panic }
    }
}

#[derive(Debug, PartialEq)]
enum Step {
    /// Nothing new, or no rule fits.
    Stay,
    /// Only taken note of.
    Noted(usize),
    /// Its scene is on already, and nothing else was started for ProPresenter since.
    Already(usize),
    /// Not while Panic or "Only by hand" is on, and not made up for afterwards.
    Held(usize, &'static str),
    Do(usize),
}

impl Memory {
    /// ProPresenter shows something else: the scene to stop, if any, and what to do then. Without `act`, this is only
    /// taken note of.
    fn moved(&mut self, show: &Show, showing: &Showing, slide: Option<(String, usize)>, live: &Live, act: bool) -> (Option<String>, Step) {
        let step = self.step(show, showing, slide, live, act);
        if !act {
            self.added = None;
        }
        if !act || live.panic || live.by_hand {
            return (None, step);
        }
        let starts = |rule: &Option<ProPresenterRule>, id: &str| matches!(rule, Some(ProPresenterRule { action: Action::FireScene { scene, .. }, .. }) if scene == id);
        let stop = self.added.take_if(|(scene, _)| !starts(&self.rule, scene)).map(|(scene, _)| scene).filter(|scene| live.scenes.contains(scene));
        if let (Step::Do(_), Some(ProPresenterRule { action: Action::FireScene { scene, .. }, .. })) = (&step, &self.rule)
            && !live.scenes.contains(scene)
            && show.scenes.iter().any(|s| s.id == *scene && !s.solo)
        {
            self.added = Some((scene.clone(), false));
        }
        (stop, step)
    }

    /// Someone turned off the scene it added: if it comes on again, that was not for ProPresenter.
    fn notice(&mut self, live: &Live) {
        self.added.take_if(|(scene, seen)| {
            let on = live.scenes.contains(scene);
            *seen |= on;
            *seen && !on
        });
    }

    fn step(&mut self, show: &Show, showing: &Showing, slide: Option<(String, usize)>, live: &Live, act: bool) -> Step {
        let rules = &show.pro_presenter.rules;
        let best = api::best(rules, showing);
        let rule = best.map(|i| rules[i].clone());
        let labelled = rule.as_ref().is_some_and(|r| r.kind == ProPresenterKind::Label) && slide != self.slide;
        let new = labelled || rule != self.rule;
        self.slide = slide;
        self.rule = rule;
        let (Some(at), Some(rule)) = (best, &self.rule) else { return Step::Stay };
        if !new {
            return Step::Stay;
        }
        let on = is_on(&rule.action, live);
        if !act {
            self.done = on.then(|| rule.action.clone());
            return Step::Noted(at);
        }
        if let Some(why) = crate::engine::held_back(live.panic, live.by_hand) {
            return Step::Held(at, why);
        }
        if on && self.done.as_ref() == Some(&rule.action) {
            return Step::Already(at);
        }
        self.done = Some(rule.action.clone());
        Step::Do(at)
    }
}

/// For actions that leave something on: whether it is on now.
fn is_on(action: &Action, live: &Live) -> bool {
    match action {
        Action::FireScene { scene, .. } => live.scenes.contains(scene),
        Action::GoToCue { cue } => live.cue.as_ref() == Some(cue),
        Action::RunMacro { r#macro } => live.macros.contains(r#macro),
        Action::Blackout { on: Some(on) } => live.blackout == *on,
        _ => false,
    }
}

struct Follower {
    engine: Weak<Engine>,
    recorder: Recorder,
    shared: Arc<Mutex<Shared>>,
    memory: Memory,
    /// Where it was found on this Mac last time.
    port: Option<u16>,
    looked: Option<Instant>,
    /// The connection's last line in the service log, to write each only once.
    said: Option<String>,
}

/// Why a connection ended.
enum End {
    /// The app is closing.
    Closing,
    /// Turned off, or another address was typed.
    Changed,
    Lost(String),
}

impl Follower {
    fn run(mut self) {
        let mut before: Option<ProPresenterSettings> = None;
        loop {
            let Some(settings) = self.settings() else { return };
            // Another place is another ProPresenter; turned off and on again starts afresh too.
            if before.as_ref().is_none_or(|b| !settings.enabled || (&b.host, b.port) != (&settings.host, settings.port)) {
                self.memory = Memory::default();
                (self.port, self.looked, self.said) = (None, None, None);
            }
            before = Some(settings.clone());
            if !settings.enabled {
                self.report(Link::Off, None);
                std::thread::sleep(TICK * 3);
                continue;
            }
            if lock(&self.shared).state.link != Link::Failed {
                self.report(Link::Looking, None);
            }
            let problem = match self.connect(&settings) {
                Ok(session) => match self.follow(session, &settings) {
                    End::Closing => return,
                    End::Changed => continue,
                    End::Lost(why) => why,
                },
                Err(why) => why,
            };
            self.say(&format!("ProPresenter: not connected ({problem})"));
            self.report(Link::Failed, Some(problem));
            if self.pause(AGAIN, &settings).is_none() {
                return;
            }
        }
    }

    fn settings(&self) -> Option<ProPresenterSettings> {
        Some(self.engine.upgrade()?.show().pro_presenter.clone())
    }

    /// Waits, but not past a change of the settings. `None` when the app is closing.
    fn pause(&self, time: Duration, settings: &ProPresenterSettings) -> Option<()> {
        let until = Instant::now() + time;
        while Instant::now() < until {
            let now = self.settings()?;
            if !same_place(&now, settings) {
                break;
            }
            std::thread::sleep(TICK);
        }
        Some(())
    }

    fn report(&self, link: Link, problem: Option<String>) {
        let mut shared = lock(&self.shared);
        shared.state = ProPresenterState { link, problem, ..Default::default() };
        shared.address = None;
    }

    /// One line in the service log for each change of the connection, not for each try.
    fn say(&mut self, text: &str) {
        if self.said.as_deref() != Some(text) {
            journal::note(text);
            self.said = Some(text.to_owned());
        }
    }

    fn connect(&mut self, settings: &ProPresenterSettings) -> Result<Session, String> {
        let (host, port) = place(settings);
        if !host.is_empty() {
            let port = port.ok_or("Type the port ProPresenter shows under Settings › Network")?;
            let found = http::addresses(&host, port);
            if found.is_empty() {
                return Err(format!("No computer called {host} was found on the network"));
            }
            return open_first(found, || format!("No answer from {host}, port {port}. Check both in ProPresenter under Settings › Network."));
        }
        if let Some(port) = port {
            return open_first(http::addresses("localhost", port), || {
                if is_running() { format!("ProPresenter does not answer on port {port}. Check it under Settings › Network.") } else { NOT_OPEN.into() }
            });
        }
        // Where it was last time, before looking through everything again.
        if let Some(port) = self.port
            && let Ok(session) = open_first(http::addresses("localhost", port), String::new)
        {
            return Ok(session);
        }
        if !is_running() {
            self.looked = None;
            return Err(NOT_OPEN.into());
        }
        if self.looked.is_some_and(|at| at.elapsed() < LOOK_AGAIN) {
            return Err(lock(&self.shared).state.problem.clone().unwrap_or_else(|| NETWORK_OFF.into()));
        }
        self.looked = Some(Instant::now());
        let mut problem = None;
        for port in ports_here() {
            match open_first(http::addresses("localhost", port), || NETWORK_OFF.into()) {
                Ok(session) => {
                    self.port = Some(port);
                    return Ok(session);
                }
                // It listens on other ports too, for its remote apps. Only a real answer says more than "off".
                Err(why) if why == TOO_OLD => problem = Some(why),
                Err(_) => {}
            }
        }
        Err(problem.unwrap_or_else(|| NETWORK_OFF.into()))
    }

    /// Follows until the connection ends.
    fn follow(&mut self, mut session: Session, settings: &ProPresenterSettings) -> End {
        {
            let mut shared = lock(&self.shared);
            shared.state = ProPresenterState {
                link: Link::Connected,
                version: session.version.clone(),
                address: session.address.at.to_string(),
                ..Default::default()
            };
            shared.address = Some(session.address.clone());
        }
        self.say(&format!("ProPresenter: connected, {} at {}", session.version, session.address.at));
        let mut first = true;
        let end = loop {
            let changed = session.wait();
            // Its questions can take seconds: nothing more is done for it once it was turned off meanwhile.
            let Some(engine) = self.engine.upgrade() else { return End::Closing };
            if !same_place(&engine.show().pro_presenter, settings) {
                return End::Changed;
            }
            if self.memory.added.is_some() {
                self.memory.notice(&engine.live());
            }
            match changed {
                Ok(true) => {}
                Ok(false) => continue,
                Err(why) => break End::Lost(why),
            }
            self.changed(&engine, &session.deck, first);
            first = false;
        };
        if let Some(engine) = self.engine.upgrade() {
            // Lost before anything was read: how the lights stood at the time before still counts.
            if !first {
                self.memory.left = Some(Look::of(&engine.live()));
            }
        }
        end
    }

    /// ProPresenter shows something else, or this is the first look at it.
    fn changed(&mut self, engine: &Engine, deck: &Deck, first: bool) {
        let showing = deck.showing();
        lock(&self.shared).state.showing = showing.clone();
        let (show, live) = (engine.show(), engine.live());
        let place = deck.place();
        if first {
            // Back after a lost connection: catch up, unless someone changed the lights meanwhile.
            let catch_up = self.memory.left.as_ref().is_some_and(|left| *left == Look::of(&live));
            self.memory.opening = Some((place.clone(), catch_up));
        }
        let act = match &self.memory.opening {
            Some((at, act)) if *at == place => *act,
            _ => {
                self.memory.opening = None;
                true
            }
        };
        let (stop, step) = self.memory.moved(&show, &showing, deck.slide(), &live, act);
        // The next scene takes over the lights it shares with the one that goes, as when pressed by hand, so none of
        // them blinks. Anything else, such as GO, may start that same scene again, so there it goes first.
        let takes_over = matches!(step, Step::Do(at) if matches!(show.pro_presenter.rules[at].action, Action::FireScene { .. }));
        if !takes_over {
            self.stop(engine, &show, &showing, stop.as_deref());
        }
        self.act(engine, &show, &showing, step);
        if takes_over {
            self.stop(engine, &show, &showing, stop.as_deref());
        }
    }

    fn stop(&self, engine: &Engine, show: &Show, showing: &Showing, scene: Option<&str>) {
        let Some(scene) = scene else { return };
        let action = Action::ReleaseScene { scene: scene.to_owned(), fade: None };
        let words = journal::words(&action, show);
        self.recorder.change("ProPresenter", on_screen(showing), engine.perform_by_itself(action, Instant::now(), &words).map(|()| words));
    }

    fn act(&mut self, engine: &Engine, show: &Show, showing: &Showing, step: Step) {
        let rules = &show.pro_presenter.rules;
        let acts = matches!(step, Step::Do(_));
        let (at, result) = match step {
            Step::Stay => return,
            Step::Noted(at) => (at, Ok(format!("Already showing, so nothing was started ({})", journal::words(&rules[at].action, show)))),
            Step::Already(at) => (at, Ok(format!("Already on ({})", journal::words(&rules[at].action, show)))),
            Step::Held(at, why) => (at, Err(format!("{why} ({})", journal::words(&rules[at].action, show)))),
            Step::Do(at) => {
                let words = journal::words(&rules[at].action, show);
                let done = engine.perform_by_itself(rules[at].action.clone(), Instant::now(), &words).map(|()| words);
                if done.is_err() {
                    // Not done, so the next slide tries again.
                    self.memory.rule = None;
                }
                (at, done)
            }
        };
        let said = describe(rules[at].kind, showing);
        if acts { self.recorder.change("ProPresenter", said, result) } else { self.recorder.record("ProPresenter", said, result) }
    }
}

fn item(showing: &Showing) -> &str {
    if showing.item.is_empty() { &showing.presentation } else { &showing.item }
}

/// What is showing, in a few words.
fn on_screen(showing: &Showing) -> String {
    match (showing.group.is_empty(), item(showing)) {
        (true, "") => "Nothing showing".into(),
        (true, item) => item.to_owned(),
        (false, item) => format!("{} in {item}", showing.group),
    }
}

/// The part of what is showing that the rule looked at, for the list of incoming messages.
fn describe(kind: ProPresenterKind, showing: &Showing) -> String {
    let item = item(showing);
    match kind {
        ProPresenterKind::Label => format!("Slide label {} in {item}", showing.label),
        ProPresenterKind::Group => format!("{} in {item}", showing.group),
        ProPresenterKind::Item => item.to_owned(),
        ProPresenterKind::Header => format!("{item}, under {}", showing.header),
        ProPresenterKind::Library => format!("{item}, from the library {}", showing.library),
    }
}

fn same_place(a: &ProPresenterSettings, b: &ProPresenterSettings) -> bool {
    a.enabled == b.enabled && a.host == b.host && a.port == b.port
}

/// The address as typed, forgiving about how: "http://10.0.0.5:50001/" is 10.0.0.5, port 50001. An empty name is this
/// Mac; no port means to find it.
fn place(settings: &ProPresenterSettings) -> (String, Option<u16>) {
    let typed = settings.host.trim();
    let typed = typed.split_once("://").map_or(typed, |(_, rest)| rest);
    let typed = typed.split('/').next().unwrap_or_default();
    let (host, port) = match typed.rsplit_once(':') {
        // More than one colon is an IPv6 address by itself.
        Some((host, port)) if !host.contains(':') => (host, port.parse().ok()),
        _ => (typed, None),
    };
    let port = (settings.port != 0).then_some(settings.port).or(port.filter(|p| *p != 0));
    let here = host.eq_ignore_ascii_case("localhost") || host == "127.0.0.1";
    (if here { String::new() } else { host.to_owned() }, port)
}

/// Whether ProPresenter is open on this Mac.
fn is_running() -> bool {
    // SAFETY: both calls write at most the size they are given into our own buffers, and return how much that was.
    unsafe {
        let count = libc::proc_listallpids(std::ptr::null_mut(), 0);
        let mut pids = vec![0i32; usize::try_from(count).unwrap_or(0) + 64];
        let count = libc::proc_listallpids(pids.as_mut_ptr().cast(), i32::try_from(pids.len() * 4).unwrap_or(0));
        pids.truncate(usize::try_from(count).unwrap_or(0));
        pids.into_iter().filter(|pid| *pid > 0).any(|pid| {
            let mut name = [0u8; 128];
            let n = libc::proc_name(pid, name.as_mut_ptr().cast(), 128);
            name[..usize::try_from(n).unwrap_or(0).min(128)].starts_with(b"ProPresenter")
        })
    }
}

/// The ports ProPresenter listens on, on this Mac.
fn ports_here() -> Vec<u16> {
    let child = Command::new("/usr/sbin/lsof")
        .args(["-nP", "-a", "-iTCP", "-sTCP:LISTEN", "-c", "ProPresenter", "-Fn"])
        .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn();
    let Ok(mut child) = child else { return vec![] };
    let until = Instant::now() + Duration::from_secs(5);
    while matches!(child.try_wait(), Ok(None)) {
        if Instant::now() >= until {
            let _ = child.kill();
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = child.wait();
    let mut text = String::new();
    if let Some(mut out) = child.stdout.take() {
        let _ = out.read_to_string(&mut text);
    }
    ports(&text)
}

/// From `lsof -Fn`: a line "n*:50001" for each.
fn ports(text: &str) -> Vec<u16> {
    let mut ports: Vec<u16> = text.lines().filter_map(|l| l.strip_prefix('n')?.rsplit_once(':')?.1.parse().ok()).collect();
    ports.sort_unstable();
    ports.dedup();
    ports
}

/// The first of these that answers as ProPresenter.
fn open_first(addresses: Vec<Address>, no_answer: impl Fn() -> String) -> Result<Session, String> {
    let mut problem = None;
    for address in addresses {
        match Session::open(address) {
            Ok(session) => return Ok(session),
            Err(why) => problem = why.or(problem),
        }
    }
    Err(problem.unwrap_or_else(no_answer))
}

/// One connection: a long answer that brings each change, and short questions beside it.
struct Session {
    address: Address,
    version: String,
    changes: Answer,
    text: Vec<u8>,
    deck: Deck,
    heard: Instant,
    /// Something new came: since when, and when it last did.
    news: Option<(Instant, Instant)>,
    /// Its clock was granted, so silence says something; and how often in a row it was silent.
    ticks: bool,
    silent: u8,
    /// When the presentation on screen was last read.
    read: Instant,
    /// The slide it was read again for, because that slide was not in it.
    reread: Option<(String, usize)>,
    /// How often in a row the presentation came back as another one, or the playlist not at all; and since when what is
    /// on has been waiting for that.
    misses: u8,
    waiting: Option<Instant>,
    /// The playlist and its item when the playlist was last read, and when that was.
    listed: Option<(Playing, Instant)>,
}

/// A playlist, and its item that is on.
type Playing = (Option<api::Named>, Option<api::Named>);

/// What to be told about, by today's name and the one it had in the first published version.
const TOPICS: [(&str, &str); 4] = [
    ("presentation/slide_index", "presentation/slide_index"),
    ("status/slide", "status/slide"),
    ("playlist/active", "playlist/current"),
    // Comes every second, so silence means it is gone.
    ("timer/system_time", "timer/system_time"),
];

impl Session {
    /// `Err(None)`: nothing answered there. `Err(Some(why))`: something did, but cannot be followed.
    fn open(address: Address) -> Result<Self, Option<String>> {
        let until = Instant::now() + OPENING;
        let version = match http::get(&address, "/version", ANSWER) {
            Ok(about) => {
                let name = about["host_description"].as_str().unwrap_or_default().trim();
                if name.is_empty() && !about["api_version"].is_string() {
                    return Err(None);
                }
                if name.is_empty() { "ProPresenter".to_owned() } else { name.to_owned() }
            }
            Err(Failure::Unreachable) => {
                return Err(Some(format!("{} cannot be reached. Check that both computers are on the same network, and allow LightUsher under System Settings > Privacy & Security > Local Network.", address.host)));
            }
            Err(_) => return Err(None),
        };
        let mut topics: Vec<&str> = TOPICS.iter().map(|(now, _)| *now).collect();
        let changes = loop {
            let wanted = Value::from(topics.clone()).to_string();
            let mut answer = http::send(&address, "POST", "/v1/status/updates", Some(&wanted), ANSWER).map_err(|_| Some(TOO_OLD.into()))?;
            if answer.status == 200 {
                break answer;
            }
            // It names the topics it does not know. Ask by the old name, and then without them.
            let refused = if answer.status == 400 { refused_topics(&mut answer) } else { vec![] };
            let mut better = vec![];
            for topic in &topics {
                let old = TOPICS.iter().find(|(now, _)| now == topic).map(|(_, old)| *old);
                match old {
                    _ if !refused.iter().any(|r| r == topic) => better.push(*topic),
                    Some(old) if old != *topic => better.push(old),
                    _ => {}
                }
            }
            if better == topics || !better.contains(&"presentation/slide_index") {
                return Err(Some(TOO_OLD.into()));
            }
            topics = better;
        };
        let now = Instant::now();
        let mut session = Self {
            address, version, changes, text: vec![], deck: Deck::default(), heard: now, news: None,
            ticks: topics.contains(&"timer/system_time"), silent: 0, read: now, reread: None, misses: 0, waiting: None, listed: None,
        };
        // The state now: the changes may start with it, or only with the next change. Without an answer, what is showing
        // already would look like something new later on, so then this is no connection yet.
        for topic in topics.iter().filter(|t| **t != "timer/system_time") {
            match session.ask(topic, until) {
                Ok(data) => _ = session.deck.take(topic, &data, now),
                Err(Failure::NoAnswer(_) | Failure::Unreachable) => return Err(Some(STOPPED.into())),
                Err(Failure::Refused(..) | Failure::Unreadable(_)) => {}
            }
        }
        session.news = Some((now, now - SETTLE));
        Ok(session)
    }

    fn ask(&self, what: &str, until: Instant) -> Result<Value, Failure> {
        let within = until.saturating_duration_since(Instant::now()).min(ANSWER);
        if within.is_zero() {
            return Err(Failure::NoAnswer("It took too long".into()));
        }
        http::get(&self.address, &format!("/v1/{what}"), within)
    }

    /// Waits a moment for changes. True once a change is complete and worked out.
    fn wait(&mut self) -> Result<bool, String> {
        let lost = || STOPPED.to_owned();
        let unreadable = |failure| match failure {
            Failure::Unreadable(reason) => format!("ProPresenter sent something LightUsher cannot read ({reason})"),
            _ => lost(),
        };
        // Something new is waiting to settle: look again as soon as it has.
        let tick = self.news.map_or(TICK, |(_, last)| (last + SETTLE).saturating_duration_since(Instant::now()).min(TICK));
        match self.changes.read(&mut self.text, tick) {
            Ok(true) => {}
            Ok(false) => return Err(lost()),
            Err(failure) => return Err(unreadable(failure)),
        }
        let now = Instant::now();
        for update in http::documents(&mut self.text).map_err(unreadable)? {
            (self.heard, self.silent) = (now, 0);
            let Some(topic) = update["url"].as_str() else { continue };
            let topic = topic.trim_start_matches('/');
            let topic = topic.strip_prefix("v1/").unwrap_or(topic);
            if topic != "timer/system_time" && TOPICS.iter().any(|(name, old)| *name == topic || *old == topic)
                && self.deck.take(topic, &update["data"], now)
            {
                self.news = Some((self.news.map_or(now, |(since, _)| since), now));
            }
        }
        if now.saturating_duration_since(self.heard) > QUIET {
            http::get(&self.address, "/version", ANSWER).map_err(|_| lost())?;
            (self.heard, self.silent) = (Instant::now(), self.silent.saturating_add(1));
            // It is there, but its clock no longer comes through this connection: make a new one.
            if self.ticks && self.silent >= 3 {
                return Err(lost());
            }
        }
        let Some((since, last)) = self.news else { return Ok(false) };
        if now.saturating_duration_since(last) < SETTLE && now.saturating_duration_since(since) < SETTLE_MOST {
            return Ok(false);
        }
        self.news = None;
        let begun = *self.waiting.get_or_insert(since);
        if !self.complete(now) && self.misses < LOOKS {
            // Not the right presentation, or no playlist: look again soon, a few times, and then at the next slide.
            let again = Instant::now();
            self.news = Some((again, again));
            if begun.elapsed() < WHOLE_WITHIN {
                return Ok(false);
            }
        }
        self.waiting = None;
        Ok(true)
    }

    /// Asks for what the changes do not say: the presentation's groups and labels, and the playlist's headers. True once
    /// it has both.
    fn complete(&mut self, now: Instant) -> bool {
        let started = Instant::now();
        let edited = self.deck.out_of_date() && self.reread != self.deck.slide();
        if edited {
            self.reread = self.deck.slide();
        }
        let needed = edited || self.deck.missing_presentation().is_some();
        if needed || now.saturating_duration_since(self.read) > READ_AGAIN {
            self.read = now;
            let until = started + if needed { ANSWER } else { A_LOOK };
            for topic in ["presentation/active", "presentation/current"] {
                if let Ok(data) = self.ask(topic, until) {
                    self.deck.take(topic, &data, now);
                    break;
                }
            }
            // It answered about another one, perhaps the one before: this one by its own id.
            if let Some(uuid) = self.deck.missing_presentation().map(|p| p.uuid.clone()) {
                let own = if is_id(&uuid) { self.ask(&format!("presentation/{uuid}"), until).ok() } else { None };
                let own = own.filter(|data| Presentation::read(data).is_some());
                if let Some(data) = &own {
                    self.deck.take("presentation/active", data, now);
                }
                self.deck.adopt(own.is_some());
            }
        }
        // Again now and then: a header may have been renamed, or an item moved under another.
        let playing = (self.deck.playlist().cloned(), self.deck.item().cloned());
        if !self.listed.as_ref().is_some_and(|(of, at)| *of == playing && now.saturating_duration_since(*at) < READ_AGAIN) {
            let uuid = self.deck.playlist().map(|p| p.uuid.clone()).filter(|u| is_id(u));
            let needed = !self.deck.has_listed_item();
            self.listed = Some((playing, now));
            if let Some(uuid) = uuid {
                match self.ask(&format!("playlist/{uuid}"), started + if needed { ANSWER } else { A_LOOK }) {
                    Ok(data) => _ = self.deck.take("playlist", &data, now),
                    Err(_) if needed => self.listed = None,
                    // The list from before still has the item.
                    Err(_) => {}
                }
            }
        }
        let whole = self.deck.missing_presentation().is_none() && self.listed.is_some();
        self.misses = if whole { 0 } else { self.misses.saturating_add(1) };
        whole
    }
}

/// Fit to go into an address: ids are letters, digits and dashes.
fn is_id(uuid: &str) -> bool {
    !uuid.is_empty() && uuid.len() <= 64 && uuid.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// The topics a refusal names: `["/v1/playlist/active"]`.
fn refused_topics(answer: &mut Answer) -> Vec<String> {
    let (mut text, until) = (vec![], Instant::now() + ANSWER);
    while Instant::now() < until && text.len() < MOST_REFUSED && answer.read(&mut text, TICK).unwrap_or(false) {}
    let named: Vec<String> = serde_json::from_slice(&text).unwrap_or_default();
    named.iter().map(|t| t.trim_start_matches('/')).map(|t| t.strip_prefix("v1/").unwrap_or(t).to_owned()).collect()
}

/// Names to choose from: of the playlist being played (else the one selected in ProPresenter), the presentation on
/// screen, and the libraries.
fn names(address: &Address) -> Names {
    let ask = |what: &str| http::get(address, &format!("/v1/{what}"), ANSWER).unwrap_or_default();
    let mut names = Names::default();
    let add = |list: &mut Vec<String>, name: &str| {
        let name = name.trim();
        if !name.is_empty() && !list.iter().any(|n| n == name) {
            list.push(name.to_owned());
        }
    };
    if let Some(playlist) = playlist(address) {
        names.playlist = playlist.id.name;
        names.order = playlist.items.iter().map(|item| Row { name: item.id.name.clone(), header: item.kind == "header" }).collect();
        for item in &playlist.items {
            add(if item.kind == "header" { &mut names.headers } else { &mut names.items }, &item.id.name);
        }
    }
    if let Some(presentation) = Presentation::read(&ask("presentation/active")) {
        for group in &presentation.groups {
            add(&mut names.groups, &group.name);
            group.slides.iter().for_each(|s| add(&mut names.labels, &s.label));
        }
    }
    // Every group ProPresenter knows, after those of the presentation.
    for group in ask("groups").as_array().into_iter().flatten().filter_map(api::named) {
        add(&mut names.groups, &group.name);
    }
    for library in ask("libraries").as_array().into_iter().flatten().filter_map(api::named) {
        add(&mut names.libraries, &library.name);
    }
    names
}
