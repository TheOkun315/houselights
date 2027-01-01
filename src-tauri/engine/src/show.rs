//! The show file: everything the user sets up. Saved as readable JSON.

use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::UNIVERSE_SIZE;
use crate::profile::{Profile, Role, VIRTUAL_DIMMER, generic_profiles};

/// Values by channel name.
pub type Values = BTreeMap<String, u8>;
/// Values by fixture id, then channel name. Names instead of DMX addresses, so that re-addressing
/// a fixture never breaks a scene.
pub type Look = BTreeMap<String, Values>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Show {
    /// Version of this file layout.
    pub format: u32,
    pub name: String,
    /// Imported and custom device types. The generic ones are built in.
    pub profiles: Vec<Profile>,
    pub fixtures: Vec<Fixture>,
    pub groups: Vec<Group>,
    /// The faders on Live beside the house lights' own: groups, and `STAGE`. Not chosen yet: see `Show::live_faders`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub faders: Option<Vec<String>>,
    /// The scene of the button beside GO for when something goes wrong: see `Action::SafeLook`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub safe_look: Option<String>,
    /// Scenes and macros without a button in the service view, the window's simple screen for volunteers. What is left out is
    /// kept, not what is shown, so that a new scene is there without anybody thinking of it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub service_hidden: Vec<String>,
    /// Building blocks that scenes are made of.
    pub presets: Vec<Preset>,
    #[serde(default)]
    pub effects: Vec<Effect>,
    /// Effects never flash more than three times a second, for people with photosensitive epilepsy.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub gentle_flashing: bool,
    /// Only in the file of the example service: see `Show::is_example`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub example: bool,
    pub scenes: Vec<Scene>,
    pub cues: Vec<Cue>,
    pub macros: Vec<Macro>,
    pub stage: Vec<StageObject>,
    /// What is drawn in the view from the front. `y` counts from the top there too.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub front: Vec<StageObject>,
    pub osc: OscSettings,
    pub midi: MidiSettings,
    pub pro_presenter: ProPresenterSettings,
    pub clock: ClockSettings,
    pub web: WebSettings,
    pub panel: PanelSettings,
}

pub const FORMAT: u32 = 1;
/// Among `Show::faders`: every light that is not a house light.
pub const STAGE: &str = "@stage";
/// Written first in every saved show, so a show file says what made it, with the version that saved it. LightUsher was
/// called HouseLights until 0.73.1, and shows keep that mark so that those versions still open them. `NAME` counts too.
/// Shows saved before 0.15.1 have no mark and still open.
pub const APP: &str = "HouseLights";
const NAME: &str = "LightUsher";
pub const DESCRIPTION_LENGTH: usize = 80;

impl Default for Show {
    fn default() -> Self {
        Self {
            format: FORMAT,
            name: "My show".into(),
            profiles: vec![],
            fixtures: vec![],
            groups: vec![],
            faders: None,
            safe_look: None,
            service_hidden: vec![],
            presets: vec![],
            effects: vec![],
            gentle_flashing: false,
            example: false,
            scenes: vec![],
            cues: vec![],
            macros: vec![],
            stage: vec![],
            front: vec![],
            osc: OscSettings::default(),
            midi: MidiSettings::default(),
            pro_presenter: ProPresenterSettings::default(),
            clock: ClockSettings::default(),
            web: WebSettings::default(),
            panel: PanelSettings::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Fixture {
    pub id: String,
    pub name: String,
    /// What the light does, in plain words ("Pulpit wash"), since names often come from an old
    /// numbering. At most `DESCRIPTION_LENGTH` characters.
    pub description: String,
    /// Id of its device type.
    pub profile: String,
    /// First DMX channel, 1 to 512. 0 means not patched.
    pub address: u16,
    #[serde(skip_serializing_if = "is_first_universe")]
    pub universe: u8,
    /// Position on the stage plan, 0 to 1 from the top left.
    pub x: f32,
    pub y: f32,
    /// Obeys the master dimmer and blackout.
    pub follows_master: bool,
    /// Part of the house lights that Panic brings up.
    pub house: bool,
    /// Broken or flickering: kept dark whatever is started, until this is unticked (see `Rig::output`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub out_of_order: bool,
    /// The brightest it ever gets, in percent, for one that glares: everything it does is scaled to it.
    #[serde(skip_serializing_if = "is_unlimited")]
    pub limit: u8,
    /// How it is drawn on the stage plan.
    pub shape: Shape,
    /// Drawn standing up rather than lying across the stage. Only changes bars and strips.
    pub upright: bool,
    /// For `Shape::Dots`: a grid of dots, to show the area a light covers (a house light over the seats).
    pub dots: Dots,
    /// More places on the stage plan where this same light is drawn (a house light that covers several areas). Only
    /// for the plan: it is still one light, and every copy shows its colour. At most `MAX_COPIES`.
    pub copies: Vec<Place>,
    /// How high it hangs, for the view from the front: 0 is the floor, 1 the top of the picture. None: nobody has said (29 Dec 2026).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub high: Option<f32>,
    /// Where its light falls on the stage plan, when somebody has said so: no light can tell where it points (28 Dec 2026).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lands: Option<Landing>,
}

/// A pool of light on the stage plan: its middle, 0 to 1 from the top left, and how far it reaches from there, as a part of the
/// plan's width. Only for the plan; nothing in what is sent changes.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Landing {
    pub x: f32,
    pub y: f32,
    pub size: f32,
}

impl Default for Landing {
    fn default() -> Self { Self { x: 0.5, y: 0.5, size: Self::USUAL } }
}

impl Landing {
    pub const USUAL: f32 = 0.07;

    /// On the plan, and of a size that can be seen and taken hold of.
    pub fn tidied(self) -> Self {
        let inside = |v: f32, or: f32, least: f32, most: f32| if v.is_finite() { v.clamp(least, most) } else { or };
        Self { x: inside(self.x, 0.5, 0.0, 1.0), y: inside(self.y, 0.5, 0.0, 1.0), size: inside(self.size, Self::USUAL, 0.02, 0.5) }
    }
}

fn is_unlimited(limit: &u8) -> bool { *limit >= 100 }
fn is_first_universe(universe: &u8) -> bool { *universe == 1 }
impl Default for Fixture {
    fn default() -> Self {
        Self { id: String::new(), name: String::new(), description: String::new(), profile: String::new(),
            address: 0, universe: 1, x: 0.0, y: 0.0, follows_master: false, house: false,
            out_of_order: false, limit: 100, shape: Shape::default(), upright: false, dots: Dots::default(), copies: Vec::new(), high: None, lands: None }
    }
}

/// A spot on the stage plan, 0 to 1 from the top left.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Place {
    pub x: f32,
    pub y: f32,
    /// As `Fixture::high`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub high: Option<f32>,
}

/// With the light itself 100 places; `MOST_PLACES` in src/lib/again.ts.
pub const MAX_COPIES: usize = 99;

/// How many dots a light drawn as `Shape::Dots` has, across and down. 1 to 16 each.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Dots {
    pub across: u8,
    pub down: u8,
}

impl Default for Dots {
    fn default() -> Self {
        Self { across: 4, down: 2 }
    }
}

/// What a light looks like on the stage plan. It changes nothing in what is sent.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Shape {
    /// A PAR.
    #[default]
    Round,
    /// A smaller can, or a downlight.
    Small,
    Bar,
    Strip,
    MovingHead,
    /// A profile spot (ellipsoidal).
    Spot,
    /// A grid of dots, all lit together: the area a light covers (see `Fixture::dots`).
    Dots,
}

impl Shape {
    /// A guess from the name of the device type, which the user can change.
    pub fn guess(device: &str) -> Self {
        let device = device.to_lowercase();
        let has = |words: &[&str]| words.iter().any(|w| device.contains(w));
        if has(&["moving", "head", "beam"]) {
            Shape::MovingHead
        } else if has(&["strip", "tape", "pixel"]) {
            Shape::Strip
        } else if has(&["bar", "batten"]) {
            Shape::Bar
        } else if has(&["profile", "ellipsoidal", "leko", "source four"]) {
            Shape::Spot
        } else if has(&["can", "house", "downlight"]) {
            Shape::Small
        } else {
            Shape::Round
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Group {
    pub id: String,
    pub name: String,
    pub fixtures: Vec<String>,
    /// Should be lit in every cue, such as Speaker: the window points out the cues that leave it in the dark (0.81.0). Changes no light.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub keep_lit: bool,
}

/// Part of a look, like "Blue wash" or "Front at 80%", that any number of scenes can use. Changing
/// it changes every scene it is in.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Preset {
    pub id: String,
    pub name: String,
    /// `#rrggbb`, to tell presets apart on screen.
    pub color: String,
    /// Only these fixtures and channels.
    pub look: Look,
}

/// A reusable time-varying layer. Speed is seconds per cycle; spread and depth are 0..1.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Effect {
    pub id: String,
    pub name: String,
    pub color: String,
    pub kind: EffectKind,
    pub target: Target,
    pub speed: f32,
    pub spread: f32,
    pub depth: f32,
    /// Follows the tempo (tap tempo, 23 Dec): one cycle every this many beats, instead of `speed` seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beats: Option<f32>,
}

impl Default for Effect {
    fn default() -> Self {
        Self { id: String::new(), name: String::new(), color: "#ffb84d".into(),
            kind: EffectKind::Pulse, target: Target::All, speed: 4.0, spread: 0.0, depth: 0.5, beats: None }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EffectKind {
    Rainbow,
    Chase,
    #[default]
    Pulse,
    Flicker,
    Strobe,
    Circle,
}

/// Kinds of channel, for a preset that only sets some of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Part {
    Intensity,
    Color,
    Position,
    /// Strobe, gobo, zoom and the rest.
    Other,
}

impl Part {
    pub fn of(role: Role) -> Self {
        match role {
            Role::Dimmer | Role::Switch => Part::Intensity,
            Role::Pan | Role::Tilt => Part::Position,
            Role::Cyan | Role::Magenta | Role::Yellow | Role::ColorWheel => Part::Color,
            role if role.is_emitter() => Part::Color,
            _ => Part::Other,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Scene {
    pub id: String,
    pub name: String,
    /// Button colour, `#rrggbb`.
    pub color: String,
    /// Seconds to come on.
    pub fade: f32,
    /// Seconds for its lights to go out. When missing, they go out as fast as the next scene
    /// comes on, or in `fade` if the scene is just turned off.
    pub fade_out: Option<f32>,
    /// Turning it on turns off every other scene that has this set, like buttons that touch each
    /// other in the other app's live view.
    pub solo: bool,
    /// Preset ids. Where two set the same channel, the later one wins.
    pub presets: Vec<String>,
    #[serde(default)]
    pub effects: Vec<String>,
    /// The scene's own values, on top of its presets. Only the fixtures in its presets and in
    /// here are changed by the scene.
    pub look: Look,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Cue {
    pub id: String,
    pub name: String,
    pub scene: String,
    /// Seconds. Uses the scene's own fade when missing.
    pub fade: Option<f32>,
    /// Go to the next cue by itself this many seconds after this one starts.
    pub follow: Option<f32>,
    /// When to press GO for it, for whoever runs the lights ("after the welcome"), shown on Live under GO (0.19.6).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// Whoever should always be lit is meant to be in the dark here, for a video or a prayer (see `Group::keep_lit`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub dark_on_purpose: bool,
}

/// The longest cue note kept: one line under GO.
pub const CUE_NOTE_LENGTH: usize = 160;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Macro {
    pub id: String,
    pub name: String,
    pub color: String,
    /// Start again after the last step, until pressed again.
    pub repeat: bool,
    pub steps: Vec<Step>,
    /// Made by "From a song…" (0.19.1): pressing one song's macro ends another's, and Follow offers it as the next
    /// song. Only song macros, so a macro that merely sets a tempo never ends a song (review 9).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub song: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    /// Seconds to wait before doing it.
    #[serde(default)]
    pub wait: f32,
    /// Beats to wait instead, at the tempo of the moment (23 Dec): a song's macro counts in beats, so its changes move
    /// with the band when the tempo follows them (Tap, or Follow the band). `wait` still holds the seconds at the
    /// tempo it was made for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beats: Option<f32>,
    pub action: Action,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct StageObject {
    pub id: String,
    pub label: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// Everything a button, macro step or OSC message can do.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Action {
    FireScene { scene: String, #[serde(default)] fade: Option<f32> },
    ReleaseScene { scene: String, #[serde(default)] fade: Option<f32> },
    ToggleScene { scene: String, #[serde(default)] fade: Option<f32> },
    Go,
    Back,
    GoToCue { cue: String },
    /// Back on a phone, which says what cue it saw running: two at once must not go back two. Never in a show or a message.
    #[serde(skip)]
    BackFrom { cue: String },
    StopCues,
    /// The look from before the last scene, cue or macro somebody started. Again, and it goes back (0.27.0).
    LookBefore,
    /// `Show::safe_look`, whatever is on now: Blackout off, the master full, every other light but the house lights out. Until somebody
    /// starts something, nothing starts by itself (0.83.0).
    SafeLook,
    RunMacro { r#macro: String },
    /// Ends a running macro where it is; the lights stay as they are. Only from the window: no show, rule or message keeps one.
    StopMacro { r#macro: String },
    /// `level` is 0 to 1. When missing, it comes from the OSC message.
    SetMaster { #[serde(default)] level: Option<f32>, #[serde(default)] fade: f32 },
    /// Switches over when `on` is missing.
    Blackout { #[serde(default)] on: Option<bool> },
    Panic,
    SetIntensity { target: Target, #[serde(default)] level: Option<f32>, #[serde(default)] fade: f32 },
    /// A fader on Live: brings the brightest of its lights to `level` and the others along, so that their balance stays (0.77.0).
    /// `fader` is a group, or `STAGE`. `level` is missing when a MIDI or OSC message brings it.
    MoveFader { fader: String, #[serde(default)] level: Option<f32> },
    /// `color` is `#rrggbb`.
    SetColor { target: Target, color: String, #[serde(default)] fade: f32 },
    /// One tap of the beat (23 Dec). Two or more taps less than two seconds apart set the tempo; any tap also puts
    /// the beat of the effects that follow the tempo on that tap.
    TapTempo,
    /// Sets the tempo, in beats a minute (40 to 240).
    SetTempo { bpm: f32 },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Target {
    All,
    /// Every light ticked as a house light on Patch: the ones Panic brings up (0.21.0).
    House,
    Group(String),
    Fixture(String),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct OscSettings {
    pub enabled: bool,
    pub port: u16,
    /// Accept messages from other computers, not just this Mac.
    pub network: bool,
    pub mappings: Vec<Mapping>,
}

impl Default for OscSettings {
    fn default() -> Self {
        Self { enabled: true, port: 7700, network: false, mappings: vec![] }
    }
}

/// A page that phones and tablets on the same network can open to press scene buttons.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WebSettings {
    /// Off until turned on, since anyone on the network could reach it.
    pub enabled: bool,
    pub port: u16,
    /// 4 to 8 digits, asked for by the page before it does anything.
    pub pin: String,
    /// Phones may run the cue list too, with GO and Back (0.33.0). Off: they start scenes only.
    pub cues: bool,
    /// Phones may put messages on touch panels (0.42.0).
    pub messages: bool,
    /// Another PIN, for phones that may send messages and nothing else (0.44.0). Empty: none.
    pub message_pin: String,
}

impl Default for WebSettings {
    fn default() -> Self {
        Self { enabled: false, port: 7701, pin: String::new(), cues: false, messages: false, message_pin: String::new() }
    }
}

/// The touch panels (CYD) plugged into this Mac by USB.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PanelSettings {
    /// Off lets the separate panel helper have the panels instead.
    pub enabled: bool,
    /// Scene ids and reserved action ids, at most `PANEL_BUTTONS`. Empty selects Automatic.
    pub scenes: Vec<String>,
    /// Sound booth button ids. Empty selects Automatic (12 buttons including the two actions).
    pub booth: Vec<String>,
    /// Screen brightness, 1 to 100.
    pub brightness: u8,
    pub upside_down: bool,
    /// Panels with a light sensor (the 2.8") dim in a dark room, down to a third of `brightness` (program 42).
    pub dim: bool,
}

/// What a panel's screen holds.
pub const PANEL_BUTTONS: usize = 36;
/// Automatic house capacity, including actions on program 36+. The booth gets 12.
pub const HOUSE_BUTTONS: usize = 8;
pub const PANEL_ACTIONS: [&str; 2] = ["@blackout", "@panic"];
/// Panel buttons only there when ticked in Choose buttons, never in Automatic: GO, the look before, and the house lights'
/// levels (program 46). Until 0.22.0 also "@tap", the tempo: nobody taps along at a light switch during a service. Shows that
/// have it lose it when they are opened ([`Show::tidy`]); tapping stays in the window and on phones.
pub const OPTIONAL_PANEL_ACTIONS: [&str; 4] = ["@go", "@before", "@safe", "@house"];
/// The faders of Live as panel buttons (program 52), also only when ticked: `STAGE`, and a group's id after this.
pub const PANEL_FADER: &str = "@f.";

/// How a fader of Live is ticked in Choose buttons.
pub fn panel_fader(fader: &str) -> String {
    if fader == STAGE { STAGE.into() } else { format!("{PANEL_FADER}{fader}") }
}

/// Where a panel is, which chooses its buttons. Each panel keeps its own (panel program version 13); older ones are
/// house panels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PanelRole {
    #[default]
    House,
    Booth,
}

impl PanelRole {
    pub fn from_word(word: &str) -> Self {
        if word.eq_ignore_ascii_case("booth") { PanelRole::Booth } else { PanelRole::House }
    }
    pub fn word(self) -> &'static str {
        match self {
            PanelRole::House => "house",
            PanelRole::Booth => "booth",
        }
    }
}

impl Default for PanelSettings {
    fn default() -> Self {
        Self { enabled: true, scenes: vec![], booth: vec![], brightness: 60, upside_down: false, dim: true }
    }
}

impl Show {
    pub fn safe_scene(&self) -> Option<&Scene> {
        self.scenes.iter().find(|s| Some(&s.id) == self.safe_look.as_ref())
    }

    /// The faders on Live beside the house lights' own. Until somebody chooses: the stage, as soon as there are house lights
    /// to tell it from.
    pub fn live_faders(&self) -> Vec<&str> {
        match &self.faders {
            Some(chosen) => chosen.iter().map(String::as_str).collect(),
            None if self.fixtures.iter().any(|f| f.house) => vec![STAGE],
            None => vec![],
        }
    }

    /// Something here may change the lights without a press: a set time, ProPresenter, MIDI, a cue that follows.
    pub fn changes_by_itself(&self) -> bool {
        (self.clock.enabled && !self.clock.times.is_empty())
            || self.pro_presenter.enabled
            || (self.midi.enabled && !self.midi.mappings.is_empty())
            || self.cues.iter().any(|c| c.follow.is_some())
    }

    /// Reserved actions first, then scenes in show order. Unknown ids never become buttons.
    pub fn panel_button_ids(&self, role: PanelRole) -> Vec<&str> {
        let ticked = match role { PanelRole::House => &self.panel.scenes, PanelRole::Booth => &self.panel.booth };
        let most = if ticked.is_empty() { if role == PanelRole::House { HOUSE_BUTTONS } else { 12 } } else { PANEL_BUTTONS };
        PANEL_ACTIONS.into_iter().filter(|id| ticked.is_empty() || ticked.iter().any(|s| s == id))
            .chain(OPTIONAL_PANEL_ACTIONS.into_iter().filter(|id| ticked.iter().any(|s| s == id)))
            .chain(self.live_faders().into_iter().filter_map(|f| ticked.iter().find(|s| **s == panel_fader(f)).map(String::as_str)))
            .chain(self.scenes.iter().filter(|s| ticked.is_empty() || ticked.contains(&s.id)).map(|s| s.id.as_str()))
            .take(most).collect()
    }

    /// Legacy programs show scenes only, with their original Automatic capacity.
    /// Scenes remain in show order.
    pub fn panel_scenes(&self, role: PanelRole) -> Vec<&Scene> {
        let (ticked, most) = match role {
            PanelRole::House => (&self.panel.scenes, if self.panel.scenes.is_empty() { HOUSE_BUTTONS } else { PANEL_BUTTONS }),
            PanelRole::Booth => (&self.panel.booth, if self.panel.booth.is_empty() { 12 } else { PANEL_BUTTONS }),
        };
        let chosen = |s: &&Scene| ticked.is_empty() || ticked.contains(&s.id);
        self.scenes.iter().filter(chosen).take(most).collect()
    }
}

/// MIDI notes, from ProPresenter for example.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MidiSettings {
    pub enabled: bool,
    pub mappings: Vec<MidiMapping>,
    /// Source ids explicitly switched off. Missing ids remain on for older shows and new devices.
    pub off_sources: Vec<String>,
}

impl Default for MidiSettings {
    fn default() -> Self {
        Self { enabled: true, mappings: vec![], off_sources: vec![] }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MidiKind {
    #[default]
    Note,
    Control,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MidiMapping {
    #[serde(default)]
    pub kind: MidiKind,
    /// 0 to 127, as ProPresenter numbers them.
    pub note: u8,
    /// 1 to 16. Any channel when missing.
    #[serde(default)]
    pub channel: Option<u8>,
    pub action: Action,
}

/// Actions at set times (see `clock.rs`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ClockSettings {
    pub enabled: bool,
    pub times: Vec<ClockTime>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClockTime {
    /// "09:30", by the Mac's own clock.
    pub at: String,
    /// Every week on these days: 1 is Monday, 7 the last day of that week.
    #[serde(default)]
    pub days: Vec<u8>,
    /// Or once, on this date: "2026-12-24". The days are then left alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    pub action: Action,
}

/// Following ProPresenter over its own network (see `propresenter.rs`): what it shows starts scenes, with no MIDI notes
/// on the slides.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ProPresenterSettings {
    pub enabled: bool,
    /// Where ProPresenter runs: empty for this Mac, otherwise the other computer's address or name.
    pub host: String,
    /// The port ProPresenter shows under Settings › Network. 0 finds it, on this Mac.
    pub port: u16,
    pub rules: Vec<ProPresenterRule>,
}

/// "When ProPresenter shows this, do that": `header` `is` "Worship" starts WORSHIP.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProPresenterRule {
    #[serde(default)]
    pub kind: ProPresenterKind,
    #[serde(default)]
    pub how: ProPresenterHow,
    /// Compared without capitals, accents or spaces around it.
    pub text: String,
    pub action: Action,
}

/// Which name a rule looks at, the closest to the slide first: when rules of several kinds fit, the first of these wins.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ProPresenterKind {
    /// The label on the slide.
    Label,
    /// The slide's group: Verse, Chorus.
    Group,
    /// The playlist item, or the presentation.
    Item,
    /// The header above the item in the playlist.
    #[default]
    Header,
    /// The library the presentation is kept in.
    Library,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ProPresenterHow {
    #[default]
    Is,
    Starts,
    Contains,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Mapping {
    pub address: String,
    #[serde(default)]
    pub argument: Argument,
    pub action: Action,
}

/// Whether a newer LightUsher saved this show: it may hold a kind of button or target that this one does not know.
fn newer(text: &str) -> bool {
    let number = |version: &str| version.split('.').map(|n| n.parse::<u32>().ok()).collect::<Option<Vec<_>>>();
    serde_json::from_str::<serde_json::Value>(text).ok()
        .and_then(|show| number(show.get("appVersion")?.as_str()?))
        .is_some_and(|made| Some(made) > number(env!("CARGO_PKG_VERSION")))
}

/// What a number sent along with an OSC message means.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Argument {
    /// 0 is a button being let go, and is ignored.
    #[default]
    Button,
    /// Fade time in seconds.
    Fade,
    /// No meaning. Always act.
    Ignore,
}

impl Show {
    pub fn parse(text: &str) -> Result<Self, String> {
        const NEWER: &str = "This show was made with a newer version of LightUsher";
        let mut show: Show = serde_json::from_str(text)
            .map_err(|e| if newer(text) { NEWER.to_owned() } else { format!("Not a readable show file: {e}") })?;
        if show.format > FORMAT {
            return Err(NEWER.into());
        }
        show.format = FORMAT;
        show.tidy()?;
        Ok(show)
    }

    pub fn to_json(&self) -> String {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Marked<'a> {
            app: &'static str,
            app_version: &'static str,
            #[serde(flatten)]
            show: &'a Show,
        }
        serde_json::to_string_pretty(&Marked { app: APP, app_version: env!("CARGO_PKG_VERSION"), show: self })
            .expect("a show is always valid JSON")
    }

    /// Whether a JSON file is a LightUsher show: marked as one, or (saved before the mark existed) with a show's own
    /// fields. Every field of a show has a default, so without this any JSON file would open as an empty show.
    pub fn looks_like_show(text: &str) -> Result<(), String> {
        let value: serde_json::Value = serde_json::from_str(text).map_err(|_| "This file is not readable JSON.".to_owned())?;
        // Every saved show has its format and its list of lights, so a file without them is not a show, marked or not
        // (it would open as an empty show, and saving would empty the file).
        let complete = value.get("format").is_some_and(|f| f.is_u64()) && value.get("fixtures").is_some_and(|f| f.is_array());
        match value.get("app").and_then(|a| a.as_str()) {
            Some(APP | NAME) | None if complete => Ok(()),
            Some(APP | NAME) => Err("This LightUsher show file is incomplete: it has no lights list.".into()),
            Some(other) => Err(format!("This file was made by {}, not LightUsher.", other.chars().take(40).collect::<String>())),
            None => Err("This .json file is not a LightUsher show.".into()),
        }
    }

    /// What a scene sets: its presets in order, then its own values on top.
    pub fn look_of(&self, scene: &Scene) -> Look {
        stack(&self.presets, scene)
    }

    /// Keeps only the channels of these kinds.
    pub fn only(&self, mut look: Look, parts: &[Part]) -> Look {
        for (fixture, values) in &mut look {
            let profile = self.fixtures.iter().find(|f| f.id == *fixture).and_then(|f| self.profile(&f.profile));
            values.retain(|name, _| {
                let role = if name == VIRTUAL_DIMMER {
                    Some(Role::Dimmer)
                } else {
                    profile.as_ref().and_then(|p| {
                        let channel = p.channels.iter().find(|c| c.name == *name)?;
                        // A fine channel is the same kind as its coarse half.
                        let coarse = channel.fine_of.as_ref().and_then(|c| p.channels.iter().find(|x| x.name == *c));
                        Some(coarse.unwrap_or(channel).role)
                    })
                };
                parts.contains(&Part::of(role.unwrap_or_default()))
            });
        }
        look.retain(|_, values| !values.is_empty());
        look
    }

    /// Leaves out what these presets already set to the same value, so that a scene keeps
    /// following its presets where it does not differ from them.
    pub fn beyond(&self, presets: &[String], mut look: Look) -> Look {
        let base = self.look_of(&Scene { presets: presets.to_vec(), ..Default::default() });
        for (fixture, values) in &mut look {
            if let Some(given) = base.get(fixture) {
                values.retain(|name, value| given.get(name) != Some(value));
            }
        }
        look.retain(|_, values| !values.is_empty());
        look
    }

    pub fn profile(&self, id: &str) -> Option<Profile> {
        let own = self.profiles.iter().find(|p| p.id == id).cloned();
        own.or_else(|| generic_profiles().into_iter().find(|p| p.id == id))
    }

    /// Rejects broken shows, and removes references to things that no longer exist.
    pub fn tidy(&mut self) -> Result<(), String> {
        unique("device type", self.profiles.iter().map(|p| &p.id))?;
        unique("fixture", self.fixtures.iter().map(|f| &f.id))?;
        unique("group", self.groups.iter().map(|g| &g.id))?;
        unique("preset", self.presets.iter().map(|p| &p.id))?;
        unique("effect", self.effects.iter().map(|e| &e.id))?;
        unique("scene", self.scenes.iter().map(|s| &s.id))?;
        unique("cue", self.cues.iter().map(|c| &c.id))?;
        unique("macro", self.macros.iter().map(|m| &m.id))?;
        unique("stage object", self.stage.iter().map(|o| &o.id))?;
        unique("stage object", self.front.iter().map(|o| &o.id))?;
        for profile in &self.profiles {
            profile.validate()?;
        }
        for fixture in &mut self.fixtures {
            fixture.dots.across = fixture.dots.across.clamp(1, 16);
            fixture.dots.down = fixture.dots.down.clamp(1, 16);
            fixture.copies.truncate(MAX_COPIES);
            fixture.lands = fixture.lands.map(Landing::tidied);
            fixture.high = fixture.high.filter(|v| v.is_finite()).map(|v| v.clamp(0.0, 1.0));
            for place in &mut fixture.copies {
                let inside = |v: f32| if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.5 };
                (place.x, place.y) = (inside(place.x), inside(place.y));
                place.high = place.high.filter(|v| v.is_finite()).map(|v| v.clamp(0.0, 1.0));
            }
        }
        for fixture in &self.fixtures {
            if !(1..=crate::MAX_UNIVERSES as u8).contains(&fixture.universe) {
                return Err(format!("{}: universe must be 1 to {}", fixture.name, crate::MAX_UNIVERSES));
            }
            let Some(profile) = self.profile(&fixture.profile) else {
                return Err(format!("{} uses a device type that is not in this show", fixture.name));
            };
            if fixture.description.chars().count() > DESCRIPTION_LENGTH {
                return Err(format!("The description of {} is longer than {DESCRIPTION_LENGTH} characters", fixture.name));
            }
            let last = usize::from(fixture.address) + profile.channels.len() - 1;
            if fixture.address > 0 && last > UNIVERSE_SIZE {
                return Err(format!("{} does not fit: it would end at channel {last}", fixture.name));
            }
        }
        if self.osc.port == 0 {
            return Err("The OSC port must be 1 to 65535".into());
        }
        if self.web.port < 1024 {
            return Err("The web remote's port must be 1024 to 65535".into());
        }
        let pin = &self.web.pin;
        for pin in [pin, &self.web.message_pin] {
            if !pin.is_empty() && !((4..=8).contains(&pin.len()) && pin.chars().all(|c| c.is_ascii_digit())) {
                return Err("The PIN is 4 to 8 digits".into());
            }
        }
        if !pin.is_empty() && *pin == self.web.message_pin {
            return Err("The PIN for messages only has to differ from the PIN".into());
        }
        if self.web.enabled && pin.is_empty() {
            return Err("Choose a PIN before turning on the web remote".into());
        }
        if !(1..=100).contains(&self.panel.brightness) {
            return Err("The panel's brightness is 1 to 100".into());
        }
        if self.panel.scenes.len() > PANEL_BUTTONS || self.panel.booth.len() > PANEL_BUTTONS {
            return Err(format!("The touch panel holds {PANEL_BUTTONS} buttons at most"));
        }
        for m in &self.midi.mappings {
            if m.note > 127 || m.channel.is_some_and(|c| !(1..=16).contains(&c)) {
                return Err("MIDI notes are 0 to 127, channels 1 to 16".into());
            }
        }

        let fixtures: HashSet<String> = self.fixtures.iter().map(|f| f.id.clone()).collect();
        for group in &mut self.groups {
            group.fixtures.retain(|f| fixtures.contains(f));
        }
        for preset in &mut self.presets {
            preset.look.retain(|f, _| fixtures.contains(f));
        }
        for effect in &mut self.effects {
            effect.speed = crate::effects::period(effect, false);
            effect.beats = effect.beats.filter(|b| b.is_finite() && (0.25..=64.0).contains(b));
            effect.spread = crate::effects::unit(effect.spread);
            effect.depth = crate::effects::unit(effect.depth);
            if crate::color::parse(&effect.color).is_none() {
                effect.color = "#ffb84d".into();
            }
        }
        let effects: HashSet<String> = self.effects.iter().map(|e| e.id.clone()).collect();
        let presets: HashSet<String> = self.presets.iter().map(|p| p.id.clone()).collect();
        for scene in &mut self.scenes {
            scene.look.retain(|f, _| fixtures.contains(f));
            let mut seen = HashSet::new();
            scene.presets.retain(|p| presets.contains(p) && seen.insert(p.clone()));
            seen.clear();
            scene.effects.retain(|e| effects.contains(e) && seen.insert(e.clone()));
        }
        let scenes: HashSet<String> = self.scenes.iter().map(|s| s.id.clone()).collect();
        self.cues.retain(|c| scenes.contains(&c.scene));
        for cue in &mut self.cues {
            // One plain line: no control characters or line breaks, no spaces at the ends, not too long.
            let line: String = cue.note.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
            cue.note = line.trim().chars().take(CUE_NOTE_LENGTH).collect();
        }
        let mut seen = HashSet::new();
        // A fader's button stays ticked while its group exists, also when the fader is taken off Live for a while.
        let action = |id: &str| PANEL_ACTIONS.contains(&id) || OPTIONAL_PANEL_ACTIONS.contains(&id) || id == STAGE
            || id.strip_prefix(PANEL_FADER).is_some_and(|group| self.groups.iter().any(|g| g.id == group));
        self.panel.scenes.retain(|id| (action(id) || scenes.contains(id)) && seen.insert(id.clone()));
        let mut seen = HashSet::new();
        self.panel.booth.retain(|id| (action(id) || scenes.contains(id)) && seen.insert(id.clone()));

        self.safe_look.take_if(|id| !scenes.contains(id));
        let cues: HashSet<String> = self.cues.iter().map(|c| c.id.clone()).collect();
        let groups: HashSet<String> = self.groups.iter().map(|g| g.id.clone()).collect();
        let macros: HashSet<String> = self.macros.iter().map(|m| m.id.clone()).collect();
        let mut seen = HashSet::new();
        self.service_hidden.retain(|id| (scenes.contains(id) || macros.contains(id)) && seen.insert(id.clone()));
        if let Some(faders) = &mut self.faders {
            let mut seen = HashSet::new();
            faders.retain(|id| (id == STAGE || groups.contains(id)) && seen.insert(id.clone()));
        }
        let target_exists = |target: &Target| match target {
            Target::All | Target::House => true,
            Target::Group(id) => groups.contains(id),
            Target::Fixture(id) => fixtures.contains(id),
        };
        let exists = |action: &Action| match action {
            Action::FireScene { scene, .. }
            | Action::ReleaseScene { scene, .. }
            | Action::ToggleScene { scene, .. } => scenes.contains(scene),
            Action::GoToCue { cue } => cues.contains(cue),
            Action::RunMacro { r#macro } => macros.contains(r#macro),
            Action::StopMacro { .. } => false,
            Action::SetIntensity { target, .. } | Action::SetColor { target, .. } => target_exists(target),
            Action::MoveFader { fader, .. } => fader == STAGE || groups.contains(fader),
            _ => true,
        };
        for m in &mut self.macros {
            for step in &mut m.steps {
                step.beats = step.beats.filter(|b| b.is_finite() && (0.0..=100_000.0).contains(b));
            }
            // A macro that starts macros could run for ever, so that is not allowed.
            m.steps.retain(|s| exists(&s.action) && !matches!(s.action, Action::RunMacro { .. } | Action::SafeLook));
            // Song macros made before 0.19.1 have no mark: "From a song…" named them "… (song)" and began them by
            // setting the tempo.
            m.song |= m.name.ends_with(" (song)") && matches!(m.steps.first().map(|s| &s.action), Some(Action::SetTempo { .. }));
        }
        self.osc.mappings.retain(|m| exists(&m.action));
        self.midi.mappings.retain(|m| exists(&m.action));
        // The safe look stops what runs by itself, so nothing that does may start it.
        self.pro_presenter.rules.retain(|r| exists(&r.action) && r.action != Action::SafeLook);
        self.clock.times.retain(|t| exists(&t.action) && t.action != Action::SafeLook && crate::clock::parse(&t.at).is_some());
        for time in &mut self.clock.times {
            time.days.retain(|d| (1..=7).contains(d));
            time.days.sort_unstable();
            time.days.dedup();
        }
        Ok(())
    }
}

/// What a scene sets, given the presets it can use: its presets in order, then its own values.
/// A PIN that is quick to guess: the same digit over and over (0000), counting up or down (1234, 4321, 7890), or a
/// shorter run repeated (1212, 123123). Refused when a PIN is chosen; one already in use keeps working.
pub fn easy_pin(pin: &str) -> bool {
    let digits: Vec<i32> = pin.bytes().filter(u8::is_ascii_digit).map(|b| i32::from(b - b'0')).collect();
    if digits.len() < 2 || digits.len() != pin.len() {
        return false;
    }
    let steps: Vec<i32> = digits.windows(2).map(|w| (w[1] - w[0]).rem_euclid(10)).collect();
    let counting = steps.iter().all(|&s| s == 1) || steps.iter().all(|&s| s == 9);
    let repeated = (1..digits.len()).any(|unit| digits.len().is_multiple_of(unit) && digits.chunks(unit).all(|c| c == &digits[..unit]));
    counting || repeated
}

/// A show being opened whose phone PIN is easy to guess still opens: it takes the PIN this Mac already uses (which its
/// phones and panels know), or, if that is no good either, its phone remote is off until a new PIN is chosen. Says
/// what it did, for the window.
pub fn settle_opened_pin(opened: &mut WebSettings, current: &WebSettings) -> Option<String> {
    if opened.pin == current.pin || !easy_pin(&opened.pin) {
        return None;
    }
    Some(if !current.pin.is_empty() && !easy_pin(&current.pin) {
        opened.pin = current.pin.clone();
        "This show's phone remote PIN was too easy to guess, so it now uses the PIN this Mac already had (see \
         Remote › Phones and tablets). Save the show to keep it."
            .to_owned()
    } else {
        opened.pin = String::new();
        opened.enabled = false;
        "This show's phone remote PIN was too easy to guess, so the phone remote is off. Choose a new PIN under \
         Remote › Phones and tablets to turn it on."
            .to_owned()
    })
}

/// Why a newly chosen PIN is refused.
pub const EASY_PIN: &str = "That PIN is too easy to guess (like 1234, 4321, 0000 or 1212). Choose another";

pub fn stack(presets: &[Preset], scene: &Scene) -> Look {
    let mut look = Look::new();
    let used = scene.presets.iter().filter_map(|id| presets.iter().find(|p| p.id == *id));
    for part in used.map(|p| &p.look).chain([&scene.look]) {
        for (fixture, values) in part {
            look.entry(fixture.clone()).or_default().extend(values.iter().map(|(k, v)| (k.clone(), *v)));
        }
    }
    look
}

fn unique<'a>(what: &str, ids: impl Iterator<Item = &'a String>) -> Result<(), String> {
    let mut seen = HashSet::new();
    for id in ids {
        if id.is_empty() || !seen.insert(id) {
            return Err(format!("Two entries share the {what} id \"{id}\""));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_should_always_be_lit_is_saved_and_only_when_ticked() {
        let mut show = Show {
            groups: vec![Group { id: "g".into(), name: "Speaker".into(), ..Default::default() }],
            cues: vec![Cue { id: "1".into(), ..Default::default() }],
            ..Default::default()
        };
        // An older version finds the file as it knows it.
        let plain = serde_json::to_string(&show).unwrap();
        assert!(!plain.contains("keepLit") && !plain.contains("darkOnPurpose"));
        assert_eq!(serde_json::from_str::<Show>(&plain).unwrap(), show);
        show.groups[0].keep_lit = true;
        show.cues[0].dark_on_purpose = true;
        let text = serde_json::to_string(&show).unwrap();
        assert!(text.contains(r#""keepLit":true"#) && text.contains(r#""darkOnPurpose":true"#));
        assert_eq!(serde_json::from_str::<Show>(&text).unwrap(), show);
    }

    fn fixture(id: &str, address: u16) -> Fixture {
        Fixture { id: id.into(), name: id.into(), profile: "generic-rgb".into(), address, ..Default::default() }
    }

    #[test]
    fn a_cue_note_is_one_short_line_and_absent_when_empty() {
        let text = r##"{"name":"Service","scenes":[{"id":"w","name":"Worship"}],
            "cues":[{"id":"1","name":"Songs","scene":"w","note":"  After the welcome,\nwhen the band starts  "},
                    {"id":"2","name":"Again","scene":"w","note":"x"}]}"##;
        let mut show = Show::parse(text).unwrap();
        assert_eq!(show.cues[0].note, "After the welcome, when the band starts");
        show.cues[1].note = "y".repeat(500);
        show.tidy().unwrap();
        assert_eq!(show.cues[1].note.chars().count(), CUE_NOTE_LENGTH);
        show.cues[1].note.clear();
        let saved = show.to_json();
        assert_eq!(saved.matches("\"note\"").count(), 1, "only the cue with a note says so: {saved}");
    }

    #[test]
    fn survives_a_round_trip_and_fills_in_missing_parts() {
        let text = r##"{"name":"Sunday","fixtures":[{"id":"a","name":"A","profile":"generic-rgb","address":1}],
            "macros":[{"id":"m","name":"M","steps":[{"action":{"do":"setColor","target":{"group":"g"},"color":"#ff0000"}},
            {"wait":1.5,"action":{"do":"go"}},{"action":{"do":"setMaster","level":0.5}}]}],
            "groups":[{"id":"g","name":"G","fixtures":["a","gone"]}]}"##;
        let show = Show::parse(text).unwrap();
        assert_eq!(show.osc.port, 7700);
        assert_eq!(show.groups[0].fixtures, ["a"]);
        assert_eq!(show.macros[0].steps.len(), 3);
        assert_eq!(Show::parse(&show.to_json()).unwrap(), show);
    }

    #[test]
    fn a_light_drawn_in_several_places_stays_one_light_on_the_plan() {
        let text = r##"{"fixtures":[{"id":"a","name":"A","profile":"generic-rgb","address":1,
            "copies":[{"x":0.2,"y":0.3},{"x":7,"y":-1}]}]}"##;
        let show = Show::parse(text).unwrap();
        assert_eq!(show.fixtures.len(), 1);
        assert_eq!(show.fixtures[0].copies, [Place { x: 0.2, y: 0.3, high: None }, Place { x: 1.0, y: 0.0, high: None }]);
        assert_eq!(Show::parse(&show.to_json()).unwrap(), show);
    }

    #[test]
    fn a_light_drawn_as_dots_keeps_its_grid_within_bounds() {
        let text = r##"{"fixtures":[{"id":"a","name":"A","profile":"generic-rgb","address":1,"shape":"dots","dots":{"across":40,"down":0}},
            {"id":"b","name":"B","profile":"generic-rgb","address":4}]}"##;
        let show = Show::parse(text).unwrap();
        assert_eq!((show.fixtures[0].shape, show.fixtures[0].dots), (Shape::Dots, Dots { across: 16, down: 1 }));
        // An older show without dots gets the starting grid.
        assert_eq!(show.fixtures[1].dots, Dots { across: 4, down: 2 });
        assert_eq!(Show::parse(&show.to_json()).unwrap(), show);
    }

    #[test]
    fn the_last_tutorial_show_opens_without_a_pin() {
        let show = Show::parse(TUTORIAL[7]).unwrap();
        assert!(show.web.pin.is_empty() && !show.web.enabled);
        assert!(!show.cues.is_empty() && !show.macros.is_empty() && !show.fixtures.is_empty());
        assert!(show.cues.iter().all(|c| show.scenes.iter().any(|s| s.id == c.scene)));
        // Its lights are all on universe 1, and saving says nothing new about it.
        assert!(show.fixtures.iter().all(|f| f.universe == 1));
        assert!(!show.to_json().contains("\"universe\""));
    }

    #[test]
    fn a_show_with_an_easy_pin_still_opens() {
        let web = |pin: &str| WebSettings { enabled: true, port: 7701, pin: pin.into(), ..Default::default() };
        // Takes the PIN this Mac already uses.
        let mut opened = web("1234");
        assert!(settle_opened_pin(&mut opened, &web("8306")).is_some());
        assert_eq!((opened.pin.as_str(), opened.enabled), ("8306", true));
        // Nothing good to take: the phone remote is off until a PIN is chosen.
        let mut opened = web("0000");
        assert!(settle_opened_pin(&mut opened, &web("1111")).unwrap().contains("off"));
        assert_eq!((opened.pin.as_str(), opened.enabled), ("", false));
        // A good PIN, or the same one, is left alone.
        let mut opened = web("8306");
        assert!(settle_opened_pin(&mut opened, &web("1234")).is_none());
        assert_eq!(opened.pin, "8306");
        let mut opened = web("1234");
        assert!(settle_opened_pin(&mut opened, &web("1234")).is_none());
    }

    #[test]
    fn saved_shows_say_what_made_them() {
        let text = Show::default().to_json();
        assert!(text.starts_with("{\n  \"app\": \"HouseLights\",\n  \"appVersion\": "), "{text}");
        assert_eq!(Show::parse(&text).unwrap(), Show::default());
        assert!(Show::looks_like_show(&text).is_ok());
        // Older shows, without the mark, still count; other JSON files do not.
        assert!(Show::looks_like_show(r#"{"format": 1, "name": "Old", "fixtures": []}"#).is_ok());
        assert!(Show::looks_like_show(r#"{"name": "package", "version": "1.0.0"}"#).is_err());
        assert!(Show::looks_like_show(r#"{"app": "Other", "format": 1, "fixtures": []}"#).unwrap_err().contains("Other"));
        // By either name of the app.
        assert!(Show::looks_like_show(r#"{"app": "LightUsher", "format": 1, "fixtures": []}"#).is_ok());
        // Marked, but not a show: refused rather than opened empty.
        assert!(Show::looks_like_show(r#"{"app": "HouseLights"}"#).unwrap_err().contains("incomplete"));
        assert!(Show::looks_like_show(r#"{"format": 1, "fixtures": "no"}"#).is_err());
    }

    /// A button or target that this version does not know: a newer version's show says so, a damaged one does not.
    #[test]
    fn a_show_from_a_newer_version_says_so() {
        let made_by = |version: &str| {
            let mut show = serde_json::to_value(Show::default()).unwrap();
            show["appVersion"] = version.into();
            show["osc"]["mappings"] = serde_json::json!([{ "address": "/x", "action": { "do": "danceAlong" } }]);
            Show::parse(&show.to_string()).unwrap_err()
        };
        assert_eq!(made_by("99.0.0"), "This show was made with a newer version of LightUsher");
        for version in ["0.1.0", env!("CARGO_PKG_VERSION"), "soon", ""] {
            assert!(made_by(version).starts_with("Not a readable show file"), "{version}");
        }
    }

    /// The tutorial's shows (site/tutorial.html), written by scripts/tutorial-shows.py, in step order.
    const TUTORIAL: [&str; 8] = [
        include_str!("../../../examples/tutorial/01-lights.json"),
        include_str!("../../../examples/tutorial/02-stage.json"),
        include_str!("../../../examples/tutorial/03-groups.json"),
        include_str!("../../../examples/tutorial/04-presets.json"),
        include_str!("../../../examples/tutorial/05-scenes.json"),
        include_str!("../../../examples/tutorial/06-cues.json"),
        include_str!("../../../examples/tutorial/07-macro-effect.json"),
        include_str!("../../../examples/tutorial/08-service.json"),
    ];

    #[test]
    fn the_tutorial_shows_grow_a_step_at_a_time() {
        let ids = |v: &serde_json::Value, part: &str| -> Vec<String> {
            v[part].as_array().unwrap().iter().map(|x| x["id"].as_str().unwrap().to_owned()).collect()
        };
        let mut before: Option<(Show, serde_json::Value)> = None;
        for (step, text) in TUTORIAL.iter().enumerate() {
            let step = step + 1;
            // Marked like every show saved since 0.15.1.
            assert!(text.starts_with("{\n  \"app\": \"HouseLights\",\n  \"appVersion\": \""), "step {step}");
            Show::looks_like_show(text).unwrap();
            let show = Show::parse(text).unwrap();
            let json: serde_json::Value = serde_json::from_str(text).unwrap();
            assert!(show.name.starts_with(&format!("Tutorial {step}: ")), "{}", show.name);
            if let Some((old, old_json)) = &before {
                // Everything the step before had is still there: a reader can start from any step.
                for part in ["fixtures", "groups", "effects", "presets", "scenes", "cues", "macros", "stage"] {
                    let now = ids(&json, part);
                    for id in ids(old_json, part) {
                        assert!(now.contains(&id), "step {step} lost {part} {id}");
                    }
                }
                for f in &old.fixtures {
                    let same = show.fixtures.iter().find(|x| x.id == f.id).unwrap();
                    assert_eq!((same.profile.as_str(), same.address, same.house), (f.profile.as_str(), f.address, f.house), "{}", f.name);
                }
                for s in &old.scenes {
                    let same = show.scenes.iter().find(|x| x.id == s.id).unwrap();
                    assert_eq!(same.presets, s.presets, "{}", s.name);
                    assert!(s.effects.iter().all(|e| same.effects.contains(e)), "{}", s.name);
                }
                for (ticked, now) in [(&old.panel.scenes, &show.panel.scenes), (&old.panel.booth, &show.panel.booth)] {
                    assert!(ticked.iter().all(|id| now.contains(id)), "step {step}");
                }
            }
            // Written by hand, so every channel a preset sets must be one its light really has.
            for preset in &show.presets {
                for (fixture, values) in &preset.look {
                    let profile = show.profile(&show.fixtures.iter().find(|f| f.id == *fixture).unwrap().profile).unwrap();
                    for name in values.keys() {
                        let real = profile.channels.iter().any(|c| c.name == *name) || (name == VIRTUAL_DIMMER && profile.needs_virtual_dimmer());
                        assert!(real, "{}: {fixture} has no channel {name}", preset.name);
                    }
                }
            }
            // Each step adds its own lesson.
            let lesson = match step {
                1 => show.fixtures.len() >= 5 && show.fixtures.iter().any(|f| f.house),
                2 => !show.stage.is_empty() && show.fixtures.iter().any(|f| f.shape != Shape::Round),
                3 => !show.groups.is_empty(),
                4 => !show.presets.is_empty(),
                5 => !show.scenes.is_empty() && show.scenes.iter().all(|s| !s.presets.is_empty()),
                6 => !show.cues.is_empty() && show.cues.iter().any(|c| c.follow.is_some()),
                7 => !show.macros.is_empty() && !show.effects.is_empty() && show.scenes.iter().any(|s| !s.effects.is_empty()),
                _ => !show.panel.scenes.is_empty() && !show.panel.booth.is_empty(),
            };
            assert!(lesson, "step {step} does not teach its lesson");
            before = Some((show, json));
        }
    }

    #[test]
    fn the_example_shows_open_complete() {
        let examples = [include_str!("../../../examples/demo-church.json"), include_str!("../../../examples/sample-service.json")];
        for text in examples.into_iter().chain(TUTORIAL) {
            let show = Show::parse(text).unwrap();
            // Tidying removes broken references, so nothing may have disappeared.
            let same: serde_json::Value = serde_json::from_str(&show.to_json()).unwrap();
            let original: serde_json::Value = serde_json::from_str(text).unwrap();
            for part in ["fixtures", "groups", "effects", "presets", "scenes", "cues", "macros", "stage"] {
                let count = |v: &serde_json::Value| v[part].as_array().map_or(0, |a| a.len());
                assert_eq!(count(&same), count(&original), "{part}");
            }
            for scene in &show.scenes {
                let original = original["scenes"].as_array().unwrap().iter().find(|s| s["id"] == scene.id.as_str()).unwrap();
                assert_eq!(scene.presets.len(), original["presets"].as_array().map_or(0, |a| a.len()), "{}", scene.name);
                assert_eq!(scene.effects.len(), original["effects"].as_array().map_or(0, |a| a.len()), "{}", scene.name);
            }
            // Shipped with the app and shown on the download page: never a PIN.
            assert!(show.web.pin.is_empty() && !show.web.enabled);
        }
    }

    #[test]
    fn the_sample_service_shows_every_kind_of_thing() {
        let show = Show::parse(include_str!("../../../examples/sample-service.json")).unwrap();
        assert!(show.fixtures.iter().any(|f| f.house) && !show.fixtures.iter().all(|f| f.house));
        assert!(!show.stage.is_empty() && !show.groups.is_empty() && !show.effects.is_empty() && !show.presets.is_empty());
        assert!(show.cues.iter().any(|c| c.follow.is_some()) && show.macros.len() >= 2);
        assert!(show.scenes.iter().any(|s| s.presets.is_empty() && !s.effects.is_empty()));
    }

    #[test]
    fn guesses_a_shape_from_the_device_type() {
        assert_eq!(Shape::guess("ADJ Ultra Hex Bar 6 (18 ch)"), Shape::Bar);
        assert_eq!(Shape::guess("LED Strip RGB"), Shape::Strip);
        assert_eq!(Shape::guess("Mega Hex PAR (8 ch)"), Shape::Round);
        assert_eq!(Shape::guess("LED PARCan 177 RGBA (7 ch)"), Shape::Small);
        assert_eq!(Shape::guess("Generic House Lights (1 ch)"), Shape::Small);
        assert_eq!(Shape::guess("Moving head (simple)"), Shape::MovingHead);
        assert_eq!(Shape::guess("ETC Source Four 26°"), Shape::Spot);
        let show = Show::parse(r#"{"fixtures":[{"id":"a","name":"A","profile":"generic-rgb","address":1,"shape":"strip","upright":true}]}"#).unwrap();
        assert_eq!((show.fixtures[0].shape, show.fixtures[0].upright), (Shape::Strip, true));
    }

    #[test]
    fn rejects_what_cannot_work() {
        let show = |f: Vec<Fixture>| Show { fixtures: f, ..Default::default() };
        assert!(show(vec![fixture("a", 510)]).tidy().is_ok());
        assert!(show(vec![fixture("a", 511)]).tidy().unwrap_err().contains("513"));
        assert!(show(vec![fixture("a", 1), fixture("a", 9)]).tidy().is_err());
        assert!(Show::parse(r#"{"format":99}"#).unwrap_err().contains("newer"));
        assert!(Show::parse(r#"{"web":{"enabled":true}}"#).unwrap_err().contains("PIN"));
        assert!(Show::parse(r#"{"web":{"pin":"12a4"}}"#).is_err());
        assert!(Show::parse(r#"{"web":{"enabled":true,"pin":"2468"}}"#).is_ok());
        let described = |d: &str| show(vec![Fixture { description: d.into(), ..fixture("a", 1) }]).tidy();
        assert!(described(&"é".repeat(DESCRIPTION_LENGTH + 1)).is_err());
        assert!(described(&"é".repeat(DESCRIPTION_LENGTH)).is_ok());
    }

    #[test]
    fn a_scene_is_its_presets_with_its_own_values_on_top() {
        let look = |values: &[(&str, &str, u8)]| {
            let mut look = Look::new();
            for (f, c, v) in values {
                look.entry(f.to_string()).or_default().insert(c.to_string(), *v);
            }
            look
        };
        let preset = |id: &str, values| Preset { id: id.into(), look: look(values), ..Default::default() };
        let mut show = Show {
            fixtures: vec![fixture("a", 1), fixture("b", 4)],
            presets: vec![
                preset("blue", &[("a", "Blue", 255), ("a", "Red", 0), ("b", "Blue", 255)]),
                preset("red-b", &[("b", "Red", 200), ("b", "Blue", 0), ("gone", "Red", 1)]),
            ],
            scenes: vec![Scene {
                id: "s".into(),
                presets: vec!["blue".into(), "missing".into(), "red-b".into(), "blue".into()],
                look: look(&[("a", "Red", 9)]),
                ..Default::default()
            }],
            ..Default::default()
        };
        show.tidy().unwrap();
        assert_eq!(show.scenes[0].presets, ["blue", "red-b"]);
        assert!(!show.presets[1].look.contains_key("gone"));
        let expected = look(&[("a", "Blue", 255), ("a", "Red", 9), ("b", "Blue", 0), ("b", "Red", 200)]);
        assert_eq!(show.look_of(&show.scenes[0]), expected);

        // Recording over a scene keeps only what differs from its presets.
        let recorded = look(&[("a", "Blue", 255), ("a", "Red", 50), ("b", "Blue", 0), ("b", "Red", 200), ("b", "Green", 3)]);
        assert_eq!(show.beyond(&show.scenes[0].presets, recorded), look(&[("a", "Red", 50), ("b", "Green", 3)]));

        // Deleting a preset takes it out of its scenes.
        show.presets.remove(0);
        show.tidy().unwrap();
        assert_eq!(show.scenes[0].presets, ["red-b"]);
    }

    #[test]
    fn easy_pins_are_spotted() {
        for pin in ["1234", "4321", "0000", "1111", "7890", "0987", "1212", "123123", "12345678", "9999"] {
            assert!(easy_pin(pin), "{pin}");
        }
        for pin in ["2580", "1357", "4823", "1243", "90210", "5173"] {
            assert!(!easy_pin(pin), "{pin}");
        }
    }

    #[test]
    fn a_preset_can_hold_just_the_colour_or_just_the_brightness() {
        let mut show = Show { fixtures: vec![fixture("a", 1), fixture("d", 10)], ..Default::default() };
        show.fixtures[1].profile = "generic-dimmer".into();
        show.tidy().unwrap();
        let recorded: Look = [
            ("a".into(), [("Red".into(), 9), ("Green".into(), 8), ("Blue".into(), 7), (VIRTUAL_DIMMER.into(), 200)].into()),
            ("d".into(), [("Dimmer".into(), 100)].into()),
        ]
        .into();
        let colour = show.only(recorded.clone(), &[Part::Color]);
        assert_eq!(colour.keys().collect::<Vec<_>>(), ["a"]);
        assert_eq!(colour["a"].len(), 3);
        let brightness = show.only(recorded, &[Part::Intensity]);
        assert_eq!((brightness["a"][VIRTUAL_DIMMER], brightness["d"]["Dimmer"]), (200, 100));
        assert_eq!(brightness["a"].len(), 1);
    }

    #[test]
    fn panel_actions_default_order_selection_and_round_trip() {
        let mut show = Show { scenes: (0..40).map(|i| Scene { id: format!("s{i}"), ..Default::default() }).collect(), ..Default::default() };
        for (role, count) in [(PanelRole::House, 8), (PanelRole::Booth, 12)] {
            let ids = show.panel_button_ids(role);
            assert_eq!(ids.len(), count);
            assert_eq!(&ids[..3], ["@blackout", "@panic", "s0"]);
        }
        assert_eq!(Show::default().panel_button_ids(PanelRole::House), PANEL_ACTIONS);
        // GO only when ticked, never in Automatic, and right after the other actions. An older show's Tap goes.
        let mut ticked = Show::default();
        ticked.panel.scenes = vec!["@go".into(), "@tap".into(), "@panic".into()];
        ticked.panel.booth = vec!["@tap".into()];
        ticked.tidy().unwrap();
        assert_eq!(ticked.panel_button_ids(PanelRole::House), ["@panic", "@go"]);
        assert_eq!(ticked.panel_button_ids(PanelRole::Booth), PANEL_ACTIONS, "only Tap was ticked: back to Automatic");
        show.panel.scenes = vec!["s9".into(), "@panic".into(), "@unknown".into(), "s2".into(), "@blackout".into(), "@panic".into()];
        assert_eq!(show.panel_button_ids(PanelRole::House), ["@blackout", "@panic", "s2", "s9"]);
        show.tidy().unwrap();
        assert!(!show.panel.scenes.contains(&"@unknown".into()));
        let saved = serde_json::to_string(&show).unwrap();
        let mut loaded: Show = serde_json::from_str(&saved).unwrap();
        loaded.tidy().unwrap();
        assert_eq!(loaded.panel_button_ids(PanelRole::House), ["@blackout", "@panic", "s2", "s9"]);
        loaded.panel.scenes = vec!["@panic".into()];
        assert_eq!(loaded.panel_button_ids(PanelRole::House), ["@panic"]);
        loaded.panel.scenes = vec!["s9".into()];
        assert_eq!(loaded.panel_button_ids(PanelRole::House), ["s9"]);
        loaded.panel.scenes = PANEL_ACTIONS.iter().map(|id| (*id).into()).chain((0..34).map(|i| format!("s{i}"))).collect();
        assert_eq!(loaded.panel_button_ids(PanelRole::House).len(), PANEL_BUTTONS);
        loaded.tidy().unwrap();
    }

    #[test]
    fn panels_show_the_chosen_scenes_or_the_first_ones() {
        let scene = |id: &str| Scene { id: id.into(), name: id.into(), ..Default::default() };
        let mut show = Show { scenes: (0..15).map(|i| scene(&format!("s{i}"))).collect(), ..Default::default() };
        show.tidy().unwrap();
        // None ticked: the booth gets all it can hold, the house panels the first eight.
        assert_eq!(show.panel_scenes(PanelRole::Booth).len(), 12);
        assert_eq!(show.panel_scenes(PanelRole::House).len(), HOUSE_BUTTONS);
        show.panel.scenes = vec!["s9".into(), "gone".into(), "s2".into(), "s9".into()];
        show.tidy().unwrap();
        // In the show's order, without what no longer exists.
        let ids: Vec<&str> = show.panel_scenes(PanelRole::House).iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, ["s2", "s9"]);
        show.panel.brightness = 0;
        assert!(show.tidy().is_err());
    }

    #[test]
    fn deleting_a_scene_removes_everything_that_used_it() {
        let action = Action::FireScene { scene: "s".into(), fade: None };
        let mut show = Show {
            cues: vec![Cue { id: "c".into(), scene: "s".into(), ..Default::default() }],
            macros: vec![Macro { id: "m".into(), steps: vec![Step { wait: 0.0, beats: None, action: action.clone() }], ..Default::default() }],
            osc: OscSettings {
                mappings: vec![Mapping { address: "/a".into(), argument: Argument::Button, action: action.clone() }],
                ..Default::default()
            },
            pro_presenter: ProPresenterSettings {
                rules: vec![ProPresenterRule { kind: ProPresenterKind::Header, how: ProPresenterHow::Is, text: "Worship".into(), action: action.clone() }],
                ..Default::default()
            },
            clock: ClockSettings { enabled: true, times: vec![ClockTime { at: "09:30".into(), days: vec![7], date: None, action }] },
            ..Default::default()
        };
        show.tidy().unwrap();
        assert!(show.cues.is_empty() && show.macros[0].steps.is_empty() && show.osc.mappings.is_empty() && show.pro_presenter.rules.is_empty());
        assert!(show.clock.times.is_empty());
    }

    #[test]
    fn following_propresenter_is_off_until_someone_turns_it_on() {
        // A show from before 0.20 says nothing about it.
        let old = Show::parse(r#"{"format":1,"fixtures":[]}"#).unwrap();
        assert_eq!(old.pro_presenter, ProPresenterSettings::default());
        assert!(!old.pro_presenter.enabled);
        let text = r#"{"format":1,"fixtures":[],"scenes":[{"id":"w","name":"Worship"}],
            "proPresenter":{"enabled":true,"host":"10.0.0.5","port":50001,"rules":[
                {"text":"Worship","action":{"do":"fireScene","scene":"w"}},
                {"kind":"label","how":"starts","text":"Lights","action":{"do":"go"}}]}}"#;
        let show = Show::parse(text).unwrap();
        let settings = &show.pro_presenter;
        assert_eq!((settings.enabled, settings.host.as_str(), settings.port), (true, "10.0.0.5", 50001));
        // Without a kind it is a playlist header, by its whole name.
        assert_eq!((settings.rules[0].kind, settings.rules[0].how), (ProPresenterKind::Header, ProPresenterHow::Is));
        assert_eq!((settings.rules[1].kind, settings.rules[1].how), (ProPresenterKind::Label, ProPresenterHow::Starts));
        assert_eq!(Show::parse(&show.to_json()).unwrap(), show);
    }
}
