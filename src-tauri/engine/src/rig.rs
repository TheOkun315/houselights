//! Lighting state: every fixture's levels, fades, scenes, cues and macros. Pure logic. Time is
//! passed in, so tests can run an hour of fades in a millisecond.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::color::{self, Rgb};
use crate::profile::{Role, VIRTUAL_DIMMER};
use crate::show::{Action, EffectKind, Look, Scene, Show, Target, Values, STAGE};
use crate::effects;
use crate::{Frame, Frames, MAX_UNIVERSES, UNIVERSE_SIZE};

mod check;
mod offstage;
use check::Check;
pub use check::{CheckStep, Checked};
pub(crate) use offstage::{OffStage, Prepared, StageNow};

/// A value on its way from one level to another.
#[derive(Clone, Copy, Debug)]
struct Fade {
    from: f32,
    to: f32,
    start: Instant,
    length: Duration,
}

impl Fade {
    fn still(value: f32, now: Instant) -> Self {
        Self { from: value, to: value, start: now, length: Duration::ZERO }
    }

    fn at(&self, now: Instant) -> f32 {
        if now < self.start {
            return self.from;
        }
        let elapsed = now.saturating_duration_since(self.start);
        if elapsed >= self.length {
            return self.to;
        }
        self.from + (self.to - self.from) * elapsed.as_secs_f32() / self.length.as_secs_f32()
    }

    fn go(&mut self, to: f32, length: Duration, now: Instant) {
        *self = Self { from: self.at(now), to, start: now, length };
    }

    /// Stays as it is for a while, then jumps.
    fn jump_after(&mut self, wait: Duration, to: f32, now: Instant) {
        *self = Self { from: self.at(now), to, start: now + wait, length: Duration::ZERO };
    }
}

/// One controllable value of a fixture: a channel, a 16-bit pair, or the virtual dimmer.
struct Slot {
    name: String,
    role: Role,
    /// Place in the universe, from 0.
    address: Option<usize>,
    /// Name and place of the fine half. Its value is the fraction of `level`.
    fine: Option<(String, Option<usize>)>,
    level: Fade,
    /// Scene that last set it.
    owner: Option<String>,
    /// Its device type's value when nothing has set it.
    rest: f32,
}

impl Unit {
    /// A light on its way out changes its colour and position once it is dark (`jump_after`). When its dimmer was changed again
    /// meanwhile, that moment has moved; and when it comes up after all, the change fades along with it instead.
    fn keep_changes_unseen(&mut self, now: Instant) {
        let waits = |slot: &Slot| !slot.is_intensity() && slot.level.start > now && slot.level.length.is_zero();
        if !self.slots.iter().any(waits) {
            return;
        }
        let dimmers = || self.slots.iter().filter(|s| s.role == Role::Dimmer);
        let end = dimmers().map(|s| s.level.start + s.level.length).max().unwrap_or(now);
        let goes_out = dimmers().all(|s| s.level.to < 0.5);
        for slot in self.slots.iter_mut().filter(|s| waits(s)) {
            if goes_out {
                slot.level.start = end.max(now);
            } else {
                let fade = if slot.role.jumps() { Duration::ZERO } else { end.saturating_duration_since(now) };
                slot.level.go(slot.level.to, fade, now);
            }
        }
    }
}

impl Slot {
    /// Controls how bright the fixture is, rather than how it looks.
    fn is_intensity(&self) -> bool {
        matches!(self.role, Role::Dimmer | Role::Switch)
    }
}

struct Unit {
    universe: usize,
    id: String,
    slots: Vec<Slot>,
    roles: Vec<Role>,
    virtual_dimmer: bool,
    follows_master: bool,
    house: bool,
    out_of_order: bool,
    /// 0 to 1, see `Fixture::limit`.
    limit: f32,
}

impl Unit {
    /// These values turn all of its dimmers down to zero.
    fn goes_out_with(&self, values: &Values) -> bool {
        let mut dimmers = self.slots.iter().filter(|s| s.role == Role::Dimmer).peekable();
        dimmers.peek().is_some()
            && dimmers.all(|s| values.get(&s.name).map_or(s.level.to < 0.5, |&v| v == 0))
    }

    /// A colour light with every colour down: no light comes out, whatever its dimmer says.
    fn has_no_color(&self) -> bool {
        let mut colors = self.slots.iter().filter(|s| s.role.is_emitter()).peekable();
        colors.peek().is_some() && colors.all(|s| s.level.to < 0.5)
    }

    /// How bright it is set, 0 to 1. `None` for one that has nothing to dim.
    fn set_to(&self) -> Option<f32> {
        let level = self.slots.iter().filter(|s| s.is_intensity()).map(|s| s.level.to / 255.0).reduce(f32::max)?;
        Some(if self.has_no_color() { 0.0 } else { level })
    }

    fn is_dark(&self, now: Instant) -> bool {
        let mut dimmers = self.slots.iter().filter(|s| s.role == Role::Dimmer).peekable();
        dimmers.peek().is_some() && dimmers.all(|s| s.level.at(now) < 0.5)
    }
}

struct EffectVoice {
    scene: String,
    weight: Fade,
}

struct EffectRun {
    id: String,
    start: Instant,
    voices: Vec<EffectVoice>,
}

impl EffectRun {
    fn weight(&self, now: Instant) -> f32 {
        self.voices.iter().map(|v| v.weight.at(now)).fold(0.0, f32::max)
    }
}

/// A look as it stands, where its fades are going, with who set what: enough to go back to it.
#[derive(Clone, PartialEq)]
struct Stand {
    /// By fixture id and channel name, as for Panic: an edit of the show in between cannot send a level to another light.
    lights: BTreeMap<(String, String), (Option<String>, f32)>,
    /// Running effects, with the scenes that run them.
    effects: Vec<(String, String)>,
    cue: Option<String>,
}

struct Run {
    id: String,
    step: usize,
    due: Instant,
    /// The tempo `due` was worked out at, so a wait in beats can be re-timed when the tempo changes.
    tempo: f32,
}

/// A static recovery look; timed sequences are not resumed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Saved {
    pub patch: Option<BTreeMap<String, serde_json::Value>>,
    pub held: bool,
    pub look: Look,
    /// Which scene set each value.
    pub owners: BTreeMap<String, BTreeMap<String, String>>,
    pub master: f32,
    pub blackout: bool,
    pub cue: Option<String>,
}

impl Default for Saved {
    fn default() -> Self {
        Self { patch: None, held: true, look: Look::new(), owners: BTreeMap::new(), master: 1.0, blackout: false, cue: None }
    }
}

impl Saved {
    pub(crate) fn patch_for(show: &Show) -> BTreeMap<String, serde_json::Value> {
        show.fixtures.iter().map(|f| (f.id.clone(), serde_json::json!({
            "profile": f.profile, "definition": show.profile(&f.profile),
            "address": f.address, "universe": f.universe, "followsMaster": f.follows_master
        }))).collect()
    }

    pub(crate) fn matches(&self, show: &Show) -> bool {
        self.patch.as_ref() == Some(&Self::patch_for(show))
            && (self.held || (self.look.len() == show.fixtures.len()
                && show.fixtures.iter().all(|f| self.look.contains_key(&f.id))))
    }
}

/// A running macro: steps done (the next one is `done + 1`), of how many, and seconds until the next.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MacroProgress {
    pub id: String,
    pub done: usize,
    pub steps: usize,
    #[serde(serialize_with = "in_seconds")]
    pub next_in: f32,
}

/// For the window, which counts down in whole seconds: so that it hears of it once a second, not at every look.
fn in_seconds<S: serde::Serializer>(left: &f32, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_f32(left.ceil())
}

fn maybe_in_seconds<S: serde::Serializer>(left: &Option<f32>, serializer: S) -> Result<S::Ok, S::Error> {
    left.map(f32::ceil).serialize(serializer)
}

/// What the screen shows.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Live {
    /// False until something sets a level. Nothing is sent before that.
    pub live: bool,
    /// Every channel, of the first universe and of all: only Monitor shows them, so the window gets them apart.
    #[serde(skip)]
    pub frame: Vec<u8>,
    #[serde(skip)]
    pub frames: Vec<Vec<u8>>,
    pub universe_tests: Vec<BTreeMap<usize, u8>>,
    pub fixtures: BTreeMap<String, FixtureView>,
    pub master: f32,
    pub blackout: bool,
    /// Panic's look is on: from Panic until something changes the look (a scene, a cue, a macro, blackout, the
    /// master). Shown like Blackout, so everyone can see the house lights are up because of Panic.
    pub panic: bool,
    /// Nothing changes the look by itself: see [`Rig::set_by_hand`].
    pub by_hand: bool,
    /// The safe look is on, until somebody starts something else.
    pub safe: bool,
    /// How bright the house lights are set (0 to 1, the brightest of them, before master and blackout), for their
    /// fader: where a fade is going, so the fader does not crawl. `None` without lights marked as house lights.
    pub house: Option<f32>,
    /// The faders on Live beside it (`Show::live_faders`), each with how bright its lights are set in the same way. Without
    /// those that have nothing to dim.
    pub faders: Vec<(String, f32)>,
    pub scenes: Vec<String>,
    pub macros: Vec<String>,
    /// Where each running macro is (in the order of `macros`): what the Live screen shows on its button.
    pub macro_progress: Vec<MacroProgress>,
    pub effects: Vec<String>,
    pub cue: Option<String>,
    /// The scenes that were on in the look before the last press (maybe none), if it can be gone back to.
    pub before: Option<Vec<String>>,
    /// Seconds until the next cue follows by itself, while one is due.
    #[serde(serialize_with = "maybe_in_seconds")]
    pub follow_in: Option<f32>,
    /// Channels held by the DMX monitor's test control.
    pub tests: BTreeMap<usize, u8>,
    /// Beats a minute, for effects that follow the tempo.
    pub tempo: f32,
    /// Check the lights: while it runs, and its list until that is closed.
    pub check: Option<Checked>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FixtureView {
    pub values: Values,
    pub color: String,
    /// 0 to 1, including master and blackout.
    pub brightness: f32,
}

/// People sit under the house lights, so their fader never makes them jump: all the way up or down takes at least this
/// many seconds, however fast it is moved, and a smaller step its share. (Panic is separate: always at once.)
const HOUSE_ALL_THE_WAY: f32 = 1.5;

/// Going back to the look before takes this long, in seconds: long enough not to startle, short enough to fix a mistake.
/// The safe look comes up in its scene's own time, and never slower than this.
const SAFE_FADE: f32 = 2.0;
const BEFORE_FADE: f32 = 2.0;
/// Pressing it a second time goes forward again, but not this soon: that is a finger that bounced.
const BEFORE_TWICE_WITHIN: Duration = Duration::from_millis(800);

/// How soon after Panic a second press can undo it (sooner, it is taken as a hurried double click).
const PANIC_UNDO_AFTER: Duration = Duration::from_secs(2);

pub struct Rig {
    pub(crate) show: Arc<Show>,
    units: Vec<Unit>,
    master: Fade,
    blackout: bool,
    panic_on: bool,
    /// The look Panic replaced, for undoing it: master, blackout, and each light it set (fixture id, channel name,
    /// owner, level). By name, not place, so an edit of the show in between cannot send a level to another light
    /// (review 12).
    before_panic: Option<(f32, bool, Vec<(String, String, Option<String>, f32)>)>,
    /// Undoing Panic back to Blackout: the master fades to zero, and at this time Blackout comes on and the master
    /// goes back to this level, so the room never drops dark at a tap (review 12).
    blackout_after_undo: Option<(Instant, f32)>,
    /// When Panic last came on: a second press within PANIC_UNDO_AFTER is a double click in a hurry, not an undo.
    panic_at: Option<Instant>,
    /// The look before the last scene, cue or macro that somebody started, and when it was last gone back to.
    before: Option<Stand>,
    before_at: Option<Instant>,
    cue: Option<String>,
    follow: Option<Instant>,
    /// Nothing starts by itself: no set time, no rule for ProPresenter, no cue that follows. Not kept over a restart.
    by_hand: bool,
    safe_on: bool,
    /// "Only by hand" is on because of the safe look, and ends with it.
    safe_holds: bool,
    /// When that was turned on and off last.
    by_hand_from: Option<Instant>,
    by_hand_until: Option<Instant>,
    /// Scenes started since the last frame, for the list of what a service used. Not those of a running macro: a song's light
    /// show starts dozens.
    started: Vec<crate::started::Start>,
    runs: Vec<Run>,
    effects: Vec<EffectRun>,
    /// Counts panics, so one fired by a macro stops the other macros too.
    panics: u32,
    tests: BTreeMap<usize, u8>,
    /// Check the lights, over the look.
    check: Option<Check>,
    /// The look on stage when another show was opened, and whether it is sent again: after a check of the lights.
    held: Option<Frames>,
    held_again: bool,
    /// The example is open: what is rendered is for the window only.
    pub(crate) made_up: bool,
    /// Master and Blackout of the show before the example, for the one after it.
    outside: Option<(f32, bool)>,
    /// A copy that nobody's lights follow: says nothing in the service log.
    pub(crate) quiet: bool,
    live: bool,
    /// Beats a minute, for effects that follow the tempo, and the recent taps that set it.
    tempo: f32,
    taps: Vec<Instant>,
    /// How the lights of a fader that was pulled all the way down stood to each other, for when it goes up again.
    /// Forgotten when anything else changes the look.
    balance: BTreeMap<String, Vec<f32>>,
}

impl Rig {
    pub fn new(show: Arc<Show>, now: Instant) -> Self {
        let mut rig = Self {
            show: show.clone(),
            units: vec![],
            master: Fade::still(255.0, now),
            blackout: false,
            panic_on: false,
            before_panic: None,
            blackout_after_undo: None,
            panic_at: None,
            before: None,
            before_at: None,
            cue: None,
            follow: None,
            by_hand: false,
            safe_on: false,
            safe_holds: false,
            by_hand_from: None,
            by_hand_until: None,
            started: vec![],
            runs: vec![],
            effects: vec![],
            tempo: 120.0,
            taps: vec![],
            balance: BTreeMap::new(),
            panics: 0,
            tests: BTreeMap::new(),
            check: None,
            held: None,
            held_again: false,
            made_up: false,
            outside: None,
            quiet: false,
            live: false,
        };
        rig.set_show(show, now);
        rig
    }

    /// Into the example or out of it. Nothing of the example is sent, so the stage keeps the look it had, and Master and Blackout with it.
    /// Out of it, nothing is sent until something is done, by an edit too: the first press sends this show's look.
    fn cross(&mut self, made_up: bool, now: Instant) {
        if made_up == self.made_up { return; }
        self.hand_changes_look(now);
        if made_up {
            if let Some(frames) = self.render_all(now) { self.held = Some(frames); }
            // Where a running fade is now: that is what the stage keeps.
            self.outside = Some((self.master.at(now), self.blackout));
        } else {
            let (master, blackout) = self.outside.take().unwrap_or((255.0, false));
            (self.master, self.blackout) = (Fade::still(master, now), blackout);
            self.live = false;
            self.before = None;
            self.check = None;
            self.follow = None;
            self.tests.clear();
            self.effects.clear();
            self.runs.clear();
        }
        self.held_again = false;
        self.made_up = made_up;
    }

    /// Switches to an edited show. Fixtures that are still there keep their levels and fades.
    pub fn set_show(&mut self, show: Arc<Show>, now: Instant) {
        let balanced: Vec<_> = self.balance.keys().map(|fader| (fader.clone(), self.fader_slots(fader))).collect();
        self.cross(show.is_example(), now);
        if self.show.safe_look != show.safe_look { self.end_safe(now); }
        let mut old = std::mem::take(&mut self.units);
        for fixture in &show.fixtures {
            let Some(profile) = show.profile(&fixture.profile) else { continue };
            let previous = old.iter().position(|u| u.id == fixture.id).map(|i| old.swap_remove(i));
            let place = |name: &str| {
                let offset = profile.channels.iter().position(|c| c.name == name)?;
                let address = usize::from(fixture.address).checked_sub(1)? + offset;
                (address < UNIVERSE_SIZE).then_some(address)
            };
            let mut slots: Vec<Slot> = profile
                .channels
                .iter()
                .filter(|c| c.fine_of.is_none())
                .map(|c| {
                    let fine = profile.channels.iter().find(|f| f.fine_of.as_ref() == Some(&c.name));
                    Slot {
                        name: c.name.clone(),
                        role: c.role,
                        address: place(&c.name),
                        fine: fine.map(|f| (f.name.clone(), place(&f.name))),
                        level: Fade::still(c.default_value.into(), now),
                        owner: None,
                        rest: c.default_value.into(),
                    }
                })
                .collect();
            let virtual_dimmer = profile.needs_virtual_dimmer();
            if virtual_dimmer {
                slots.push(Slot {
                    name: VIRTUAL_DIMMER.into(),
                    role: Role::Dimmer,
                    address: None,
                    fine: None,
                    level: Fade::still(0.0, now),
                    owner: None,
                    rest: 0.0,
                });
                // So that raising the dimmer of a fresh fixture gives light.
                slots.iter_mut().filter(|s| s.role.is_emitter() && s.role != Role::Uv).for_each(|s| {
                    s.level = Fade::still(255.0, now);
                });
            }
            // Another model in its place (see `Show::retype`): what it shows now, on the new one's channels.
            let before = self.show.fixtures.iter().find(|f| f.id == fixture.id && f.profile != fixture.profile).and_then(|f| self.show.profile(&f.profile));
            if let (Some(before), Some(unit)) = (&before, &previous) {
                let look = crate::retype::translate(&values(unit, |s| s.level.to), before, &profile, &mut Default::default());
                let owner = unit.slots.iter().find_map(|s| s.owner.clone()).filter(|id| show.scenes.iter().any(|s| s.id == *id));
                for slot in &mut slots {
                    let Some(level) = look.get(&slot.name) else { continue };
                    let fine = slot.fine.as_ref().and_then(|(name, _)| look.get(name)).copied().unwrap_or(0);
                    slot.level = Fade::still(f32::from(*level) + f32::from(fine) / 256.0, now);
                    slot.owner = owner.clone();
                }
            }
            for slot in slots.iter_mut().filter(|_| before.is_none()) {
                let kept = previous.iter().flat_map(|u| &u.slots).find(|s| s.name == slot.name);
                if let Some(kept) = kept {
                    slot.level = kept.level;
                    slot.owner = kept.owner.clone().filter(|id| show.scenes.iter().any(|s| s.id == *id));
                }
            }
            self.units.push(Unit {
                universe: usize::from(fixture.universe.saturating_sub(1)).min(MAX_UNIVERSES - 1),
                id: fixture.id.clone(),
                roles: slots.iter().map(|s| s.role).collect(),
                slots,
                virtual_dimmer,
                follows_master: fixture.follows_master,
                house: fixture.house,
                out_of_order: fixture.out_of_order,
                limit: f32::from(fixture.limit.clamp(1, 100)) / 100.0,
            });
        }
        let kept = |id: &str| show.cues.iter().any(|c| c.id == id);
        if let Some(gone) = self.cue.take_if(|id| !kept(id)) {
            self.follow = None;
            // Taken out of the list while it was on: the place in the list stays, so GO goes on with the cue that came
            // after it and does not start the service again from the top.
            let before = self.show.cues.iter().take_while(|c| c.id != gone).filter(|c| kept(&c.id)).last();
            self.cue = before.map(|c| c.id.clone());
        }
        self.tend_check(now);
        self.runs.retain(|r| show.macros.iter().any(|m| m.id == r.id));
        self.effects.retain_mut(|run| {
            if !show.effects.iter().any(|e| e.id == run.id) { return false; }
            run.voices.retain(|v| show.scenes.iter().any(|s| s.id == v.scene && s.effects.contains(&run.id)));
            !run.voices.is_empty()
        });
        let by_itself = self.show.changes_by_itself();
        self.show = show;
        for (fader, slots) in balanced {
            if self.fader_slots(&fader) != slots { self.balance.remove(&fader); }
        }
        // A set time added, or the last one taken out, while the safe look is on.
        match (by_itself, self.show.changes_by_itself()) {
            (false, true) => self.hold_for_safe(now),
            (true, false) if self.safe_holds => self.set_by_hand(false, now),
            _ => {}
        }
    }

    pub fn restore(&mut self, saved: &Saved, now: Instant) {
        if !saved.matches(&self.show) {
            self.live = false;
            return;
        }
        // Master and Blackout come back even when the look is held, so the first press after a restart cannot bring
        // up lights they were keeping down.
        self.master = Fade::still(saved.master.clamp(0.0, 1.0) * 255.0, now);
        self.blackout = saved.blackout;
        if saved.held {
            self.live = false;
            return;
        }
        for (fixture, values) in &saved.look {
            self.apply(fixture, values, Duration::ZERO, None, now);
        }
        for unit in &mut self.units {
            let Some(owners) = saved.owners.get(&unit.id) else { continue };
            for slot in &mut unit.slots {
                slot.owner = owners.get(&slot.name).cloned();
            }
        }
        self.cue = saved.cue.clone().filter(|id| self.show.cues.iter().any(|c| c.id == *id));
        self.live = !saved.look.is_empty();
    }

    pub fn saved(&self) -> Saved {
        // A check over another show's look leaves this one as unsent as it was.
        let live = self.live && !self.check.as_ref().is_some_and(|c| c.is_over_held());
        let owners = self.units.iter().filter_map(|u| {
            let owned: BTreeMap<_, _> =
                u.slots.iter().filter_map(|s| Some((s.name.clone(), s.owner.clone()?))).collect();
            (!owned.is_empty()).then(|| (u.id.clone(), owned))
        });
        Saved {
            patch: Some(Saved::patch_for(&self.show)),
            held: !live,
            look: if live { self.look() } else { Look::new() },
            owners: owners.collect(),
            // Mid-way through Panic's undo to Blackout, where it is going.
            master: self.blackout_after_undo.map_or(self.master.to, |(_, master)| master) / 255.0,
            blackout: self.blackout || self.blackout_after_undo.is_some(),
            cue: self.cue.clone(),
        }
    }

    /// The current look, with running fades counted as finished. This is what a scene records.
    pub fn look(&self) -> Look {
        self.units.iter().map(|u| (u.id.clone(), values(u, |s| s.level.to))).collect()
    }

    /// Sets channels by hand. Scenes keep their claim, so turning a scene off still works after
    /// someone adjusted one of its lights.
    pub fn set_values(&mut self, fixture: &str, values: &Values, now: Instant) {
        // A fader that was still on its way when another show was opened: its light is not in this one. Counting it would
        // end the hold, and send a show nobody has started.
        let known = |s: &Slot| values.contains_key(&s.name) || s.fine.as_ref().is_some_and(|(fine, _)| values.contains_key(fine));
        if !self.units.iter().any(|u| u.id == fixture && u.slots.iter().any(known)) { return; }
        self.hand_changes_look(now);
        self.apply(fixture, values, Duration::ZERO, None, now);
        self.live = true;
    }

    /// A light set by hand ends Panic's look, as a scene does: Panic again then brings the house lights up again,
    /// instead of undoing to a look from before the edit (review 12).
    fn hand_changes_look(&mut self, now: Instant) {
        self.balance.clear();
        self.finish_undo(now);
        self.end_check(true);
        self.panic_on = false;
        self.before_panic = None;
    }

    /// Ends a fade back to Blackout at once: Blackout on, the master back where it was.
    fn finish_undo(&mut self, now: Instant) {
        if let Some((_, master)) = self.blackout_after_undo.take() {
            self.blackout = true;
            self.master = Fade::still(master, now);
        }
    }

    pub fn set_test(&mut self, index: usize, level: Option<u8>) {
        if index >= UNIVERSE_SIZE * MAX_UNIVERSES { return; }
        match level {
            Some(level) => {
                self.end_check(true);
                self.tests.insert(index, level);
                self.live = true;
            }
            None => {
                self.tests.remove(&index);
            }
        }
    }

    pub fn set_test_universe(&mut self, universe: u8, index: usize, level: Option<u8>) {
        if (1..=MAX_UNIVERSES as u8).contains(&universe) && index < UNIVERSE_SIZE {
            self.set_test((universe as usize - 1) * UNIVERSE_SIZE + index, level);
        }
    }

    pub fn clear_tests(&mut self) {
        self.tests.clear();
    }

    /// Another show in place of this one (new, opened or imported), not an edit of it. Its lights may be
    /// different ones, so nothing is sent until something is done: the output keeps the look it had, as at start-up.
    pub fn replace_show(&mut self, show: Arc<Show>, now: Instant) {
        // Another show's lights: Panic there starts afresh rather than undoing this one's look (review 12).
        self.hand_changes_look(now);
        let was_live = self.live;
        // The example's look was never on stage.
        if let Some(frames) = self.render_all(now).filter(|_| !self.made_up) { self.held = Some(frames); }
        self.set_show(show, now);
        self.end_safe(now);
        self.before = None;
        self.check = None;
        self.held_again &= !was_live;
        self.live = false;
        self.tests.clear();
        self.effects.clear();
        self.runs.clear();
        self.follow = None;
    }

    /// A scene pressed by a person (Live, a panel, a phone, MIDI, OSC), on, off or toggled, takes over from the cue
    /// list: any pending automatic advance is cancelled. A macro's own scene steps and the cue list's own firing go through `perform`
    /// and leave it alone.
    pub fn perform_pressed(&mut self, action: &Action, now: Instant) {
        if matches!(action, Action::FireScene { .. } | Action::ToggleScene { .. } | Action::ReleaseScene { .. }) {
            self.follow = None;
        }
        // Not faders, which send many small steps, nor what a macro or the cue list does by itself.
        let starts = matches!(action, Action::FireScene { .. } | Action::ToggleScene { .. } | Action::ReleaseScene { .. }
            | Action::Go | Action::Back | Action::BackFrom { .. } | Action::GoToCue { .. } | Action::RunMacro { .. } | Action::SafeLook);
        let stood = (starts && self.live).then(|| self.stand());
        self.perform(action, now);
        // What went wrong may be ProPresenter or a set time: it waits, unless "Only by hand" is on already and stays on.
        if matches!(action, Action::SafeLook) {
            self.hold_for_safe(now);
        }
        // The same scene pressed again changes nothing, so what was before it stays. A macro has not done anything yet.
        let started = matches!(action, Action::RunMacro { r#macro } if self.runs.iter().any(|r| r.id == *r#macro));
        if let Some(stood) = stood.filter(|stood| started || *stood != self.stand()) {
            self.before = Some(stood);
        }
    }

    pub(crate) fn take_started(&mut self) -> Vec<crate::started::Start> {
        std::mem::take(&mut self.started)
    }

    pub fn by_hand(&self) -> bool {
        self.by_hand
    }

    /// Whether it was on at that moment, the last time it was on.
    pub fn was_by_hand(&self, at: Instant) -> bool {
        self.by_hand_from.is_some_and(|from| from <= at) && self.by_hand_until.is_some_and(|until| at < until)
    }

    /// Turned on, a cue that was about to follow stays away, also after it is turned off again.
    pub fn set_by_hand(&mut self, on: bool, now: Instant) {
        if on != self.by_hand {
            *(if on { &mut self.by_hand_from } else { &mut self.by_hand_until }) = Some(now);
        }
        if on && !self.by_hand {
            // A macro would go on changing the lights. One that is pressed from now on does run.
            self.runs.clear();
        }
        self.by_hand = on;
        self.safe_holds = false;
        if on {
            self.follow = None;
        }
    }

    fn hold_for_safe(&mut self, now: Instant) {
        if self.safe_on && !self.by_hand && self.show.changes_by_itself() {
            self.set_by_hand(true, now);
            self.safe_holds = true;
        }
    }

    /// Something else was started: what the safe look held back may go on.
    fn end_safe(&mut self, now: Instant) {
        self.safe_on = false;
        if self.safe_holds {
            self.set_by_hand(false, now);
        }
    }

    /// The safe look: its scene alone, whatever is on now. House lights that are not in it stay as they are: it never darkens the room.
    fn safe_look(&mut self, now: Instant) {
        let show = self.show.clone();
        let Some(scene) = show.safe_scene() else { return };
        let fade = scene.fade.min(SAFE_FADE);
        let look = show.look_of(scene);
        // Also ends a macro that has this as a step, as Panic does.
        self.panics += 1;
        self.runs.clear();
        self.follow = None;
        self.tests.clear();
        self.blackout_after_undo = None;
        if self.blackout {
            // From dark, not from what was behind Blackout.
            self.blackout = false;
            self.master = Fade::still(0.0, now);
        }
        self.master.go(255.0, seconds(fade), now);
        for voice in self.effects.iter_mut().flat_map(|run| &mut run.voices).filter(|v| v.weight.to > 0.0) {
            voice.weight.go(0.0, seconds(fade), now);
        }
        for unit in &mut self.units {
            let values = look.get(&unit.id);
            // A scene that only colours a light leaves it as bright as it is.
            let goes_out = match values {
                Some(values) => unit.slots.iter().any(|s| s.is_intensity() && values.contains_key(&s.name)),
                None => !unit.house,
            };
            for slot in &mut unit.slots {
                slot.owner = None;
                let left = values.is_none_or(|values| !values.contains_key(&slot.name));
                if left && ((goes_out && slot.is_intensity()) || matches!(slot.role, Role::Fog | Role::Fan)) {
                    slot.level.go(0.0, length(slot.role, fade), now);
                }
            }
        }
        self.fire(&scene.id, Some(fade), now);
        self.safe_on = true;
    }

    pub fn panic_on(&self) -> bool {
        self.panic_on
    }

    fn stand(&self) -> Stand {
        Stand {
            lights: self.units.iter().flat_map(|u| u.slots.iter()
                .map(|s| ((u.id.clone(), s.name.clone()), (s.owner.clone(), s.level.to)))).collect(),
            effects: self.effects.iter().flat_map(|r| r.voices.iter().filter(|v| v.weight.to > 0.0)
                .map(|v| (r.id.clone(), v.scene.clone()))).collect(),
            cue: self.cue.clone(),
        }
    }

    /// The scenes that were on in the look before, for its button. `None`: there is nothing to go back to.
    fn before_scenes(&self) -> Option<Vec<String>> {
        let before = self.before.as_ref()?;
        let on = |id: &str| before.effects.iter().any(|(_, s)| s == id) || before.lights.values().any(|(owner, _)| owner.as_deref() == Some(id));
        Some(self.show.scenes.iter().filter(|s| on(&s.id)).map(|s| s.id.clone()).collect())
    }

    /// Can it be gone back to now? Not while Panic is on, which has its own undo: the room must not darken by surprise.
    fn can_go_before(&self, now: Instant) -> bool {
        self.before.is_some() && !self.panic_on
            && self.before_at.is_none_or(|at| now.saturating_duration_since(at) >= BEFORE_TWICE_WITHIN)
    }

    /// Swaps the look with the one before. Master and Blackout stay. Macros stop, or they would change it again.
    fn go_before(&mut self, now: Instant) {
        let stood = self.stand();
        let Some(before) = self.before.replace(stood) else { return };
        self.before_at = Some(now);
        self.follow = None;
        self.runs.clear();
        let show = self.show.clone();
        let scene = |id: &String| show.scenes.iter().any(|s| s.id == *id);
        for unit in &mut self.units {
            let to = |slot: &Slot| before.lights.get(&(unit.id.clone(), slot.name.clone())).cloned();
            // Colours and positions change unseen, as when a scene starts (see `apply`).
            let dark = unit.is_dark(now);
            let mut dimmers = unit.slots.iter().filter(|s| s.role == Role::Dimmer).peekable();
            let goes_out = !dark && dimmers.peek().is_some() && dimmers.all(|s| to(s).map_or(s.level.to, |(_, level)| level) < 0.5);
            let targets: Vec<_> = unit.slots.iter().map(to).collect();
            for (slot, target) in unit.slots.iter_mut().zip(targets) {
                let Some((owner, level)) = target else { continue };
                slot.owner = owner.filter(scene);
                if goes_out && !slot.is_intensity() {
                    slot.level.jump_after(seconds(BEFORE_FADE), level, now);
                } else {
                    let jump = slot.role.jumps() || (dark && slot.role != Role::Dimmer);
                    slot.level.go(level, if jump { Duration::ZERO } else { seconds(BEFORE_FADE) }, now);
                }
            }
        }
        for run in &mut self.effects {
            for voice in run.voices.iter_mut().filter(|v| v.weight.to > 0.0) {
                if !before.effects.iter().any(|(id, scene)| *id == run.id && *scene == voice.scene) {
                    voice.weight.go(0.0, seconds(BEFORE_FADE), now);
                }
            }
        }
        self.run_effects(before.effects, seconds(BEFORE_FADE), now);
        self.cue = before.cue.filter(|id| show.cues.iter().any(|c| c.id == *id));
    }

    /// Starts these effects, each for the scene that runs it, or keeps them going.
    fn run_effects(&mut self, effects: Vec<(String, String)>, fade: Duration, now: Instant) {
        let show = self.show.clone();
        for (id, by) in effects.into_iter().filter(|(id, by)| show.scenes.iter().any(|s| s.id == *by) && show.effects.iter().any(|e| e.id == *id)) {
            let at = self.effects.iter().position(|r| r.id == id).unwrap_or_else(|| {
                self.effects.push(EffectRun { id, start: now, voices: vec![] });
                self.effects.len() - 1
            });
            let voices = &mut self.effects[at].voices;
            let voice = voices.iter().position(|v| v.scene == by).unwrap_or_else(|| {
                voices.push(EffectVoice { scene: by, weight: Fade::still(0.0, now) });
                voices.len() - 1
            });
            voices[voice].weight.go(1.0, fade, now);
        }
    }

    pub fn perform(&mut self, action: &Action, now: Instant) {
        // Only an action that sets lights takes over the output. One that finds nothing to do (no next cue, a scene
        // that is not on) or only changes the master leaves a look that is being held alone; a macro's steps take
        // over when they run.
        let scene = |id: &str| self.show.scenes.iter().any(|s| s.id == id);
        let take_over = match action {
            Action::FireScene { scene: id, .. } => scene(id),
            Action::ReleaseScene { scene: id, .. } => self.is_active(id),
            Action::ToggleScene { scene: id, .. } => self.is_active(id) || scene(id),
            Action::Go => self.cue_after(1).is_some(),
            Action::Back => self.cue_after(-1).is_some(),
            Action::BackFrom { cue } => self.cue.as_ref() == Some(cue) && self.cue_after(-1).is_some(),
            Action::GoToCue { cue } => self.show.cues.iter().any(|c| c.id == *cue),
            Action::StopCues | Action::RunMacro { .. } | Action::StopMacro { .. } | Action::SetMaster { .. } => false,
            Action::Blackout { on } => on.unwrap_or(!self.blackout),
            Action::Panic => true,
            Action::LookBefore => self.can_go_before(now),
            Action::SafeLook => self.show.safe_scene().is_some(),
            Action::SetIntensity { target, level: Some(level), .. } => level.is_finite() && !self.targets(target).is_empty(),
            Action::SetIntensity { .. } => false,
            Action::MoveFader { fader, level } => level.is_some_and(f32::is_finite) && self.fader_level(fader).is_some(),
            Action::SetColor { target, color, .. } => color::parse(color).is_some() && !self.targets(target).is_empty(),
            Action::TapTempo | Action::SetTempo { .. } => false,
        };
        // Panic stays on until the look changes; pressing Panic again only presses it again (never darkens the room).
        let changes_look = match action {
            Action::Panic => false,
            Action::RunMacro { r#macro } => self.show.macros.iter().any(|m| m.id == *r#macro),
            Action::SetMaster { level: Some(level), .. } => level.is_finite(),
            _ => take_over,
        };
        // Somebody wants the lights: a check gives them back. Not for the house lights, which are there to see by meanwhile.
        if (changes_look && !matches!(action, Action::SetIntensity { target: Target::House, .. })) || matches!(action, Action::Panic) {
            self.end_check(true);
        }
        self.live |= take_over;
        // Not for faders, the master and Blackout, which may be part of setting it right, nor for Panic, which holds everything back too.
        if changes_look && matches!(action, Action::FireScene { .. } | Action::ReleaseScene { .. } | Action::ToggleScene { .. } | Action::Go | Action::Back
            | Action::BackFrom { .. } | Action::GoToCue { .. } | Action::RunMacro { .. } | Action::LookBefore) {
            self.end_safe(now);
        }
        if changes_look {
            self.panic_on = false;
            self.before_panic = None;
            if !matches!(action, Action::MoveFader { .. }) { self.balance.clear(); }
        }
        // While Panic's undo fades back to Blackout (it shows as off until then).
        if let Some((_, master)) = self.blackout_after_undo {
            match action {
                // The master set by hand takes over from the fade; Blackout stays off.
                Action::SetMaster { level: Some(level), .. } if level.is_finite() => self.blackout_after_undo = None,
                // Blackout off: the master comes back at once, as after any Blackout.
                Action::Blackout { on: Some(false) } => {
                    self.blackout_after_undo = None;
                    self.master = Fade::still(master, now);
                    return;
                }
                // The safe look goes up from wherever that fade is.
                Action::SafeLook if changes_look => self.blackout_after_undo = None,
                // Blackout on, or switched while it shows as off: on now.
                Action::Blackout { .. } => return self.finish_undo(now),
                // Anything else that changes the look first lands where the undo was going.
                _ if changes_look || matches!(action, Action::Panic) => self.finish_undo(now),
                _ => {}
            }
        }
        match action {
            Action::FireScene { scene, fade } => self.fire(scene, *fade, now),
            Action::ReleaseScene { scene, fade } => self.release(scene, *fade, now),
            Action::ToggleScene { scene, fade } => {
                if self.is_active(scene) {
                    self.release(scene, *fade, now);
                } else {
                    self.fire(scene, *fade, now);
                }
            }
            Action::Go => self.step_cue(1, now),
            Action::Back => self.step_cue(-1, now),
            Action::BackFrom { .. } if take_over => self.step_cue(-1, now),
            Action::BackFrom { .. } => {}
            Action::GoToCue { cue } => self.go_to_cue(cue, true, now),
            Action::StopCues => self.follow = None,
            Action::LookBefore if take_over => self.go_before(now),
            Action::LookBefore => {}
            Action::SafeLook => self.safe_look(now),
            Action::RunMacro { r#macro } => self.run_macro(r#macro, now),
            Action::StopMacro { r#macro } => self.runs.retain(|run| run.id != *r#macro),
            Action::SetMaster { level: Some(level), fade } if level.is_finite() => {
                self.master.go(level.clamp(0.0, 1.0) * 255.0, seconds(*fade), now);
            }
            Action::SetMaster { .. } => {}
            Action::Blackout { on } => self.blackout = on.unwrap_or(!self.blackout),
            // Panic again while its look is on undoes it (a panel asks for a second tap first), but not within two
            // seconds: someone clicking twice in an emergency keeps the house lights full.
            Action::Panic if self.panic_on && self.panic_at.is_some_and(|at| now.saturating_duration_since(at) < PANIC_UNDO_AFTER) => {}
            Action::Panic if self.panic_on => self.undo_panic(now),
            Action::Panic => self.panic(now),
            Action::SetIntensity { target, level: Some(level), fade } if level.is_finite() => {
                let to = level.clamp(0.0, 1.0) * 255.0;
                let house = *target == Target::House;
                for i in self.targets(target) {
                    let unit = &mut self.units[i];
                    // House lights are there to see by: with no colour set, they come up white.
                    let white = house && to > 0.0 && unit.has_no_color();
                    for slot in &mut unit.slots {
                        let to = match slot.role {
                            _ if slot.is_intensity() => to,
                            role if white && role.is_emitter() && role != Role::Uv => 255.0,
                            _ => continue,
                        };
                        let gentle = if house { (to - slot.level.at(now)).abs() / 255.0 * HOUSE_ALL_THE_WAY } else { 0.0 };
                        slot.level.go(to, length(slot.role, fade.max(gentle)), now);
                    }
                }
            }
            Action::SetIntensity { .. } => {}
            Action::MoveFader { fader, level: Some(level) } if level.is_finite() => self.move_fader(fader, level.clamp(0.0, 1.0) * 255.0, now),
            Action::MoveFader { .. } => {}
            Action::SetColor { target, color, fade } => {
                if let Some(rgb) = color::parse(color) {
                    for i in self.targets(target) {
                        self.set_color(i, rgb, seconds(*fade), now);
                    }
                }
            }
            Action::TapTempo => self.tap(now),
            Action::SetTempo { bpm } => self.set_tempo(*bpm, None, now),
        }
    }

    /// A tap of the beat. Taps less than two seconds apart (up to the last eight) give the tempo; every tap puts the
    /// beat of the tempo's effects on it.
    fn tap(&mut self, now: Instant) {
        if self.taps.last().is_some_and(|&last| now.saturating_duration_since(last) > Duration::from_secs(2)) {
            self.taps.clear();
        }
        self.taps.push(now);
        if self.taps.len() > 8 {
            self.taps.remove(0);
        }
        let bpm = match (self.taps.first(), self.taps.len()) {
            (Some(&first), n) if n >= 2 => 60.0 * (n - 1) as f32 / now.saturating_duration_since(first).as_secs_f32().max(0.001),
            _ => self.tempo,
        };
        self.set_tempo(bpm, Some(now), now);
    }

    /// Changes the tempo without a jump in the effects that follow it: each carries on from where it is, at the new
    /// speed. With `beat`, they start their cycle on that instant instead (a tap).
    fn set_tempo(&mut self, bpm: f32, beat: Option<Instant>, now: Instant) {
        if !bpm.is_finite() {
            return;
        }
        let bpm = bpm.clamp(*effects::TEMPO_RANGE.start(), *effects::TEMPO_RANGE.end());
        let show = self.show.clone();
        Self::retime(&mut self.runs, &show, bpm, now);
        for run in &mut self.effects {
            let Some(effect) = show.effects.iter().find(|e| e.id == run.id && e.beats.is_some()) else { continue };
            run.start = match beat {
                Some(at) => at,
                None => {
                    let (old, new) = (effects::period_at(effect, self.tempo, show.gentle_flashing), effects::period_at(effect, bpm, show.gentle_flashing));
                    let elapsed = now.saturating_duration_since(run.start).as_secs_f64() * f64::from(new / old);
                    now.checked_sub(Duration::from_secs_f64(elapsed)).unwrap_or(run.start)
                }
            };
        }
        self.tempo = bpm;
    }

    /// A macro step waiting in beats: what is left of its wait stretches or shrinks to the tempo `bpm`.
fn retime(runs: &mut [Run], show: &Show, bpm: f32, now: Instant) {
    for run in runs {
        if run.tempo == bpm {
            continue;
        }
        let counts_beats = show.macros.iter().find(|m| m.id == run.id).and_then(|m| m.steps.get(run.step)).is_some_and(|s| s.beats.is_some());
        if counts_beats && run.due > now && bpm > 0.0 && run.tempo > 0.0 {
            let left = run.due.saturating_duration_since(now).as_secs_f64() * f64::from(run.tempo) / f64::from(bpm);
            run.due = now + Duration::from_secs_f64(left);
        }
        run.tempo = bpm;
    }
}

/// Runs whatever is due: macro steps and cues that follow by themselves.
    pub fn advance(&mut self, now: Instant) {
        if self.blackout_after_undo.is_some_and(|(at, _)| at <= now) {
            self.finish_undo(now);
        }
        self.tend_check(now);
        self.units.iter_mut().for_each(|unit| unit.keep_changes_unseen(now));
        self.effects.retain_mut(|run| {
            run.voices.retain(|v| v.weight.to > 0.0 || v.weight.at(now) > 0.0);
            !run.voices.is_empty()
        });
        if self.follow.is_some_and(|due| due <= now) {
            self.follow = None;
            if self.cue_after(1).is_some() { self.end_check(true); }
            self.step_cue(1, now);
        }
        let show = self.show.clone();
        let mut runs = std::mem::take(&mut self.runs);
        let panics = self.panics;
        let started = self.started.len();
        runs.retain_mut(|run| {
            let Some(definition) = show.macros.iter().find(|m| m.id == run.id) else { return false };
            // At most one pass per tick, so a repeating macro without waits cannot hang the engine.
            for _ in 0..definition.steps.len() {
                if run.due > now {
                    break;
                }
                let Some(step) = definition.steps.get(run.step) else { return false };
                self.perform(&step.action, now);
                if self.panics != panics {
                    return false;
                }
                run.step += 1;
                if run.step == definition.steps.len() {
                    if !definition.repeat {
                        return false;
                    }
                    run.step = 0;
                }
                run.due += self.wait(&definition.steps[run.step]);
                run.tempo = self.tempo;
                // After the Mac slept, carry on from here instead of catching up.
                if now.saturating_duration_since(run.due) > Duration::from_secs(1) {
                    run.due = now;
                }
            }
            run.step < definition.steps.len()
        });
        self.started.truncate(started);
        // A step above may have changed the tempo (a song's macro starts by setting it) while these runs were out
        // of `self.runs`, where set_tempo looks: re-time their waits now (review 8).
        Self::retime(&mut runs, &show, self.tempo, now);
        self.runs = if self.panics == panics { runs } else { vec![] };
    }

    /// The frame to send now, or `None` if nothing has been set yet.
    pub fn render(&self, now: Instant) -> Option<Frame> {
        self.render_all(now).map(|frames| frames.levels[0])
    }

    /// What this press would leave on stage once its fade is over, worked out on a copy: nothing here reaches the lights.
    /// At full master and without Blackout, which would only hide what the press does.
    pub fn preview(show: Arc<Show>, saved: &Saved, action: &Action) -> BTreeMap<String, FixtureView> {
        let now = Instant::now();
        let mut rig = Rig::new(show, now);
        rig.restore(saved, now);
        rig.perform(action, now);
        (rig.blackout, rig.master) = (false, Fade::still(255.0, now));
        // Longer than any fade.
        rig.view(None, now + Duration::from_secs(24 * 3600)).fixtures
    }

    /// What each cue leaves on stage when the whole list is run from a dark stage, one after the other, once every fade is over.
    /// Nothing is sent.
    /// `still`: without the effects, which only take brightness away for a moment.
    pub fn walk(mut show: Arc<Show>, still: bool) -> Vec<BTreeMap<String, FixtureView>> {
        if still {
            let show = Arc::make_mut(&mut show);
            show.effects.clear();
            show.scenes.iter_mut().for_each(|scene| scene.effects.clear());
        }
        let mut now = Instant::now();
        let mut rig = Rig::new(show.clone(), now);
        let looks = show.cues.iter().map(|cue| {
            rig.perform(&Action::GoToCue { cue: cue.id.clone() }, now);
            now += Duration::from_secs(24 * 3600);
            rig.view(None, now).fixtures
        });
        looks.collect()
    }

    pub fn render_all(&self, now: Instant) -> Option<Frames> {
        if !self.live {
            // Nothing to send: the lights hold what they have. After a check they have to be given it again.
            return self.held.filter(|_| self.held_again);
        }
        let mut frames = Frames::default();
        for unit in &self.units {
            let frame = &mut frames.levels[unit.universe];
            for (slot, value) in self.output(unit, now).into_iter().take(unit.slots.len()) {
                let Some(address) = slot.address else { continue };
                frames.active[unit.universe] = true;
                match &slot.fine {
                    Some((_, Some(fine))) => {
                        let wide = (value * 256.0).round().clamp(0.0, 65535.0) as u16;
                        [frame[address], frame[*fine]] = wide.to_be_bytes();
                    }
                    _ => frame[address] = value.round().clamp(0.0, 255.0) as u8,
                }
            }
        }
        self.keep_held_house(&mut frames);
        // Channels held on Monitor come back after a check.
        for (&index, &level) in self.tests.iter().filter(|_| !self.checking()) {
            frames.levels[index / UNIVERSE_SIZE][index % UNIVERSE_SIZE] = if self.blackout { 0 } else { level };
            // Testing a channel sends its universe, patched or not.
            frames.active[index / UNIVERSE_SIZE] = true;
        }
        Some(frames)
    }

    pub fn view(&self, frame: Option<&Frame>, now: Instant) -> Live {
        let fixtures = self.units.iter().map(|unit| {
            let storage = self.output(unit, now);
            let output = &storage[..unit.slots.len()];
            let (color, light) = color::appearance(
                output.iter().filter(|(s, _)| !s.is_intensity()).map(|(s, v)| (s.role, *v)),
            );
            // A virtual dimmer is already part of the colour levels.
            let dimmer = output
                .iter()
                .filter(|(s, _)| s.is_intensity() && s.address.is_some())
                .map(|(_, v)| v / 255.0)
                .reduce(f32::max);
            let dimmer = if unit.virtual_dimmer { 1.0 } else { dimmer.unwrap_or(0.0) };
            // While dark, show the colour it is set to rather than the one it gives off.
            let color = if light > 0.0 { color } else {
                color::appearance(unit.slots.iter().map(|s| (s.role, s.level.at(now)))).0
            };
            let view = FixtureView {
                values: values(unit, |s| s.level.at(now)),
                color: color::format(color),
                brightness: (light * dimmer).min(1.0),
            };
            (unit.id.clone(), view)
        });
        Live {
            live: self.live,
            frame: frame.map_or_else(|| vec![0; UNIVERSE_SIZE], |f| f.to_vec()),
            frames: vec![],
            universe_tests: (0..MAX_UNIVERSES).map(|u| self.tests.iter()
                .filter(|(i, _)| **i / UNIVERSE_SIZE == u)
                .map(|(i, v)| (i % UNIVERSE_SIZE + 1, *v)).collect()).collect(),
            fixtures: fixtures.collect(),
            master: self.master.at(now) / 255.0,
            blackout: self.blackout,
            panic: self.panic_on,
            by_hand: self.by_hand,
            safe: self.safe_on,
            house: self.units.iter().filter(|u| u.house).filter_map(Unit::set_to).reduce(f32::max),
            faders: self.show.live_faders().into_iter().filter_map(|f| Some((f.to_owned(), self.fader_level(f)?))).collect(),
            scenes: self.show.scenes.iter().filter(|s| self.is_active(&s.id)).map(|s| s.id.clone()).collect(),
            macros: self.runs.iter().map(|r| r.id.clone()).collect(),
            macro_progress: self.runs.iter().map(|r| MacroProgress {
                id: r.id.clone(),
                done: r.step,
                steps: self.show.macros.iter().find(|m| m.id == r.id).map_or(0, |m| m.steps.len()),
                next_in: r.due.saturating_duration_since(now).as_secs_f32(),
            }).collect(),
            effects: self.effects.iter()
                .filter(|r| r.voices.iter().any(|v| v.weight.to > 0.0 || v.weight.at(now) > 0.0))
                .map(|r| r.id.clone()).collect(),
            cue: self.cue.clone(),
            before: self.before_scenes(),
            follow_in: self.follow.map(|due| due.saturating_duration_since(now).as_secs_f32()),
            tests: self.tests.iter().filter(|(i, _)| **i < UNIVERSE_SIZE).map(|(i, v)| (i + 1, *v)).collect(),
            tempo: self.tempo,
            check: self.checked(),
        }
    }

    pub fn view_all(&self, frames: Option<&Frames>, now: Instant) -> Live {
        let mut live = self.view(frames.map(|f| &f.levels[0]), now);
        live.frames = (0..MAX_UNIVERSES).map(|u| frames.map_or_else(|| vec![0; UNIVERSE_SIZE], |f| f.levels[u].to_vec())).collect();
        live
    }

    /// Panic is on and every light it brings up is out of order: then even a broken light is better than none.
    fn needed_for_panic(&self, unit: &Unit) -> bool {
        self.panic_on && self.lit_by_panic(unit) && self.units.iter().filter(|u| self.lit_by_panic(u)).all(|u| u.out_of_order)
    }

    fn lit_by_panic(&self, unit: &Unit) -> bool {
        unit.house || !self.units.iter().any(|u| u.house)
    }

    /// Final value of every slot, after dimmer, master and blackout.
    fn output<'a>(&self, unit: &'a Unit, now: Instant) -> [(&'a Slot, f32); UNIVERSE_SIZE + 1] {
        let master = match (unit.follows_master, self.blackout) {
            _ if unit.out_of_order && !self.needed_for_panic(unit) => 0.0,
            (false, _) => 1.0,
            (true, true) => 0.0,
            (true, false) => self.master.at(now) / 255.0,
        };
        // Panic wants all the light there is.
        let limit = if self.panic_on && self.lit_by_panic(unit) { 1.0 } else { unit.limit };
        let mut storage = [(&unit.slots[0], 0.0); UNIVERSE_SIZE + 1];
        let output = &mut storage[..unit.slots.len()];
        for (entry, slot) in output.iter_mut().zip(&unit.slots) { *entry = (slot, slot.level.at(now)); }
        // Layers never write Fade or owner: recording and releasing recover the original look.
        for run in &self.effects {
            let weight = run.weight(now);
            if weight <= 0.0 { continue; }
            let Some(effect) = self.show.effects.iter().find(|e| e.id == run.id) else { continue };
            let offset = match &effect.target {
                Target::All => self.units.iter().position(|u| u.id == unit.id)
                    .map(|i| i as f32 / self.units.len().max(1) as f32),
                Target::House => {
                    let house = || self.units.iter().filter(|u| u.house);
                    house().position(|u| u.id == unit.id).map(|i| i as f32 / house().count().max(1) as f32)
                }
                Target::Fixture(id) => (id == &unit.id).then_some(0.0),
                Target::Group(id) => self.show.groups.iter().find(|g| g.id == *id).and_then(|g| {
                    g.fixtures.iter().position(|id| id == &unit.id)
                        .map(|i| i as f32 / g.fixtures.len().max(1) as f32)
                }),
            };
            let Some(offset) = offset else { continue };
            let depth = effects::unit(effect.depth) * weight;
            if depth <= 0.0 { continue; }
            let phase = effects::phase(effect, self.tempo, self.show.gentle_flashing, now.saturating_duration_since(run.start).as_secs_f64(), offset);
            match effect.kind {
                EffectKind::Rainbow => {
                    color::mix_into(effects::rainbow(phase), &unit.roles, |role, target| {
                        for (slot, value) in output.iter_mut() {
                            if slot.role == role { *value += (target - *value) * depth; }
                        }
                    });
                }
                EffectKind::Circle => {
                    let angle = phase * std::f32::consts::TAU;
                    for (slot, value) in output.iter_mut() {
                        let offset = match slot.role {
                            Role::Pan => angle.cos(),
                            Role::Tilt => angle.sin(),
                            _ => continue,
                        };
                        *value = (*value + offset * depth * 127.5).clamp(0.0, 255.0);
                    }
                }
                kind => {
                    let scale = 1.0 - depth * (1.0 - effects::intensity(kind, phase));
                    for (slot, value) in output.iter_mut() {
                        if slot.role == Role::Dimmer { *value *= scale; }
                    }
                }
            }
        }
        let master = self.show_check(unit, output, now).unwrap_or(master);
        let virtual_level = if unit.virtual_dimmer {
            output.iter().find(|(s, _)| s.role == Role::Dimmer).map_or(0.0, |(_, v)| v / 255.0) * master * limit
        } else { 1.0 };
        for (slot, value) in output.iter_mut() {
            *value = match slot.role {
                Role::Dimmer => *value * master * limit,
                Role::Switch if master == 0.0 || value.round() < 128.0 => 0.0,
                Role::Switch => 255.0,
                role if role.is_emitter() => *value * virtual_level,
                _ => *value,
            };
        }
        storage
    }

    fn apply(&mut self, fixture: &str, values: &Values, fade: Duration, owner: Option<&str>, now: Instant) {
        let Some(unit) = self.units.iter_mut().find(|u| u.id == fixture) else { return };
        // Change colour and position unseen while the fixture is dark: before it fades up, or
        // after it has faded out.
        let dark = unit.is_dark(now);
        let goes_out = !dark && unit.goes_out_with(values);
        for slot in &mut unit.slots {
            let coarse = values.get(&slot.name).map(|&v| f32::from(v));
            let fine = slot.fine.as_ref().and_then(|(name, _)| values.get(name)).map(|&v| f32::from(v) / 256.0);
            let to = match (coarse, fine) {
                (None, None) => continue,
                (Some(coarse), fine) => coarse + fine.unwrap_or(0.0),
                (None, Some(fine)) => slot.level.to.floor() + fine,
            };
            if goes_out && !slot.is_intensity() {
                slot.level.jump_after(fade, to, now);
            } else {
                let jump = slot.role.jumps() || (dark && slot.role != Role::Dimmer);
                slot.level.go(to, if jump { Duration::ZERO } else { fade }, now);
            }
            if let Some(owner) = owner {
                slot.owner = Some(owner.into());
            }
        }
    }

    fn is_active(&self, scene: &str) -> bool {
        self.effects.iter().any(|r| r.voices.iter().any(|v| v.scene == scene && v.weight.to > 0.0))
            || self.units.iter().flat_map(|u| &u.slots).any(|s| s.owner.as_deref() == Some(scene))
    }

    fn fire(&mut self, id: &str, fade: Option<f32>, now: Instant) {
        let show = self.show.clone();
        let Some(scene) = show.scenes.iter().find(|s| s.id == id) else { return };
        // Bounded, for a rig nobody asks, such as a preview.
        if self.started.len() < 200 {
            self.started.push(crate::started::Start::now(&scene.id, &scene.name));
        }
        let fade_in = fade.unwrap_or(scene.fade);
        // A light goes out in the time of the scene that had it on. A time given with this press counts for all.
        let fade_out = |old: &Scene| fade.or(old.fade_out).unwrap_or(fade_in);
        for (fixture, values) in &show.look_of(scene) {
            let old = self.turned_off_by(fixture, values).filter(|old| *old != id);
            let old = old.and_then(|old| show.scenes.iter().find(|s| s.id == old));
            self.apply(fixture, values, seconds(old.map_or(fade_in, fade_out)), Some(id), now);
        }
        for id in &scene.effects {
            if !show.effects.iter().any(|e| e.id == *id) { continue; }
            let index = self.effects.iter().position(|r| r.id == *id);
            let run = if let Some(index) = index {
                &mut self.effects[index]
            } else {
                self.effects.push(EffectRun { id: id.clone(), start: now, voices: vec![] });
                self.effects.last_mut().expect("just inserted")
            };
            // Re-firing the sole user restarts phase; joining a shared effect leaves it continuous.
            if !run.voices.iter().any(|v| v.scene != scene.id && v.weight.to > 0.0) {
                run.start = now;
            }
            if let Some(voice) = run.voices.iter_mut().find(|v| v.scene == scene.id) {
                voice.weight.go(1.0, seconds(fade_in), now);
            } else {
                let mut weight = Fade::still(0.0, now);
                weight.go(1.0, seconds(fade_in), now);
                run.voices.push(EffectVoice { scene: scene.id.clone(), weight });
            }
        }
        if scene.solo {
            // Whatever this scene did not take over itself goes out along with the old one.
            for other in show.scenes.iter().filter(|s| s.solo && s.id != id) {
                self.release(&other.id, Some(fade_out(other)), now);
            }
        }
    }

    /// The scene that has this light on, if these values would turn it off.
    fn turned_off_by(&self, fixture: &str, values: &Values) -> Option<&str> {
        let unit = self.units.iter().find(|u| u.id == fixture && u.goes_out_with(values))?;
        unit.slots.iter().filter(|s| s.role == Role::Dimmer).find_map(|s| s.owner.as_deref())
    }

    /// Fades out the lights this scene still controls. Lights another scene took over stay as
    /// they are, and so do colours and positions, which nobody sees in the dark.
    fn release(&mut self, id: &str, fade: Option<f32>, now: Instant) {
        let scene = self.show.scenes.iter().find(|s| s.id == id);
        let fade = fade.or_else(|| scene.map(|s| s.fade_out.unwrap_or(s.fade))).unwrap_or(0.0);
        for run in &mut self.effects {
            for voice in run.voices.iter_mut().filter(|v| v.scene == id && v.weight.to > 0.0) {
                voice.weight.go(0.0, seconds(fade), now);
            }
        }
        for slot in self.units.iter_mut().flat_map(|u| &mut u.slots) {
            if slot.owner.as_deref() == Some(id) {
                slot.owner = None;
                // Haze and its fan stop with the scene too (review 8: a song's haze kept running after it ended).
                if slot.is_intensity() || matches!(slot.role, Role::Fog | Role::Fan) {
                    slot.level.go(0.0, length(slot.role, fade), now);
                }
            }
        }
    }

    /// The cue a step forward (1) or back (-1) goes to, if there is one.
    fn cue_after(&self, direction: isize) -> Option<usize> {
        let current = self.cue.as_ref().and_then(|id| self.show.cues.iter().position(|c| c.id == *id));
        let next = match current {
            Some(i) => i.checked_add_signed(direction),
            None => (direction > 0).then_some(0),
        };
        next.filter(|i| *i < self.show.cues.len())
    }

    fn step_cue(&mut self, direction: isize, now: Instant) {
        if direction < 0 { self.follow = None; }
        if let Some(cue) = self.cue_after(direction).and_then(|i| self.show.cues.get(i)) {
            let id = cue.id.clone();
            // Going back means something went wrong, so do not run off again by itself.
            self.go_to_cue(&id, direction > 0, now);
        }
    }

    fn go_to_cue(&mut self, id: &str, follow: bool, now: Instant) {
        let show = self.show.clone();
        let Some(cue) = show.cues.iter().find(|c| c.id == id) else { return };
        self.cue = Some(cue.id.clone());
        self.follow = cue.follow.filter(|_| follow && !self.by_hand).map(|wait| now + seconds(wait));
        self.fire(&cue.scene, cue.fade, now);
        if let Some(start) = self.started.last_mut().filter(|s| s.scene == cue.scene && !cue.name.is_empty()) {
            start.name.clone_from(&cue.name);
        }
    }

    /// How long a macro step waits: its beats at the tempo of the moment, or its seconds.
    fn wait(&self, step: &crate::show::Step) -> Duration {
        match step.beats {
            Some(beats) if beats.is_finite() && beats >= 0.0 => Duration::from_secs_f64(f64::from(beats) * 60.0 / f64::from(self.tempo.max(1.0))),
            _ => seconds(step.wait),
        }
    }

    fn run_macro(&mut self, id: &str, now: Instant) {
        let running = self.runs.iter().position(|r| r.id == id).map(|i| self.runs.remove(i)).is_some();
        let Some(definition) = self.show.macros.iter().find(|m| m.id == id) else { return };
        // Pressed while running: a repeating macro or a song's stops (a song never wants to start over mid-song);
        // any other starts again from its first step.
        if running && (definition.repeat || definition.song) {
            return;
        }
        // A song's macro ends any other song's: in a medley the next song is pressed while the last one is still
        // running, and two songs must not take turns with the lights. Only macros made as songs (review 9).
        if definition.song {
            let show = &self.show;
            self.runs.retain(|r| !show.macros.iter().any(|m| m.id == r.id && m.song));
        }
        if let Some(first) = definition.steps.first() {
            self.runs.push(Run { id: id.into(), step: 0, due: now + self.wait(first), tempo: self.tempo });
        }
    }

    /// House lights to full white, right now, whatever else is going on.
    fn panic(&mut self, now: Instant) {
        // What it replaces, so Panic can be undone (house lights, haze, master and blackout; stopped effects and
        // macros stay stopped).
        let any_house = self.units.iter().any(|u| u.house);
        let mut lights = vec![];
        for unit in &self.units {
            for slot in &unit.slots {
                if ((unit.house || !any_house) && slot.role.is_light()) || matches!(slot.role, Role::Fog | Role::Fan)
                    || ((unit.house || !any_house) && matches!(slot.role, Role::Uv | Role::Cyan | Role::Magenta | Role::Yellow)) {
                    lights.push((unit.id.clone(), slot.name.clone(), slot.owner.clone(), slot.level.at(now)));
                }
            }
        }
        self.before_panic = Some((self.master.at(now), self.blackout, lights));
        self.panics += 1;
        self.panic_on = true;
        self.panic_at = Some(now);
        self.effects.clear();
        self.runs.clear();
        self.follow = None;
        self.blackout = false;
        self.master = Fade::still(255.0, now);
        self.tests.clear();
        // Without any fixture marked as house lights, the button must still do something.
        let any_house = self.units.iter().any(|u| u.house);
        for slot in self.units.iter_mut().filter(|u| u.house || !any_house).flat_map(|u| &mut u.slots) {
            slot.owner = None;
            let to = match slot.role {
                Role::Uv | Role::Cyan | Role::Magenta | Role::Yellow => 0.0,
                role if role.is_light() => 255.0,
                _ => continue,
            };
            slot.level = Fade::still(to, now);
        }
        // Haze stops everywhere: Panic is for when people need to see.
        for slot in self.units.iter_mut().flat_map(|u| &mut u.slots).filter(|s| matches!(s.role, Role::Fog | Role::Fan)) {
            slot.owner = None;
            slot.level = Fade::still(0.0, now);
        }
    }

    /// Undoes Panic: the lights it set fade back over three seconds to where they were, with the master and blackout as
    /// they were. A slow fade, so the room does not drop dark at a tap.
    fn undo_panic(&mut self, now: Instant) {
        self.panic_on = false;
        let Some((master, blackout, lights)) = self.before_panic.take() else { return };
        let back = Duration::from_secs(3);
        if blackout {
            // Blackout cuts at once, so fade the master down to it instead and switch Blackout on at the end.
            self.master.go(0.0, back, now);
            self.blackout_after_undo = Some((now + back, master));
        } else {
            self.master.go(master, back, now);
        }
        for (id, name, owner, level) in lights {
            let unit = self.units.iter_mut().find(|u| u.id == id);
            if let Some(slot) = unit.and_then(|u| u.slots.iter_mut().find(|s| s.name == name)) {
                slot.owner = owner;
                slot.level.go(level, back, now);
            }
        }
    }

    fn fader_lights(&self, fader: &str) -> Vec<usize> {
        if fader == STAGE {
            return (0..self.units.len()).filter(|&i| !self.units[i].house).collect();
        }
        self.targets(&Target::Group(fader.to_owned()))
    }

    /// What its balance is about: the dimmers of its lights, in order.
    fn fader_slots(&self, fader: &str) -> Vec<(String, String)> {
        let units = self.fader_lights(fader).into_iter().map(|i| &self.units[i]);
        units.flat_map(|u| u.slots.iter().filter(|s| s.is_intensity()).map(|s| (u.id.clone(), s.name.clone()))).collect()
    }

    /// How bright a fader's lights are set, 0 to 1: the brightest of them. A relay only counts among relays: it is on or off
    /// whatever the dimmers beside it do.
    fn fader_level(&self, fader: &str) -> Option<f32> {
        let lights = self.fader_lights(fader);
        let units = || lights.iter().map(|&i| &self.units[i]);
        let dimmed = units().filter(|u| u.slots.iter().any(|s| s.role == Role::Dimmer)).filter_map(Unit::set_to).reduce(f32::max);
        dimmed.or_else(|| units().filter_map(Unit::set_to).reduce(f32::max))
    }

    /// Brings the brightest light to `to` (0 to 255) and the others along in proportion; from dark, all to the same. As gentle as the
    /// house lights' fader.
    fn move_fader(&mut self, fader: &str, to: f32, now: Instant) {
        let lights = self.fader_lights(fader);
        let Some(level) = self.fader_level(fader) else { return };
        let slots = |unit: &Unit| unit.slots.iter().filter(|s| s.is_intensity()).map(|s| s.level.to).collect::<Vec<_>>();
        let set: Vec<f32> = lights.iter().flat_map(|&i| slots(&self.units[i])).collect();
        let dimmers = lights.iter().any(|&i| self.units[i].slots.iter().any(|s| s.role == Role::Dimmer));
        let shares: Option<Vec<f32>> = if level > 0.0 {
            Some(set.iter().map(|v| (v / 255.0 / level).min(1.0)).collect())
        } else {
            self.balance.get(fader).filter(|b| b.len() == set.len()).cloned()
        };
        if to <= 0.0 {
            if let Some(shares) = &shares { self.balance.insert(fader.to_owned(), shares.clone()); }
        }
        let mut at = 0;
        for i in lights {
            let unit = &mut self.units[i];
            // Nothing to go by: as with the house lights, one without a colour comes up white.
            let white = shares.is_none() && to > 0.0 && unit.has_no_color();
            for slot in &mut unit.slots {
                let to = if slot.is_intensity() {
                    let share = shares.as_ref().map_or(1.0, |s| s[at]);
                    at += 1;
                    // Beside dimmers, a relay stays on until the fader is all the way down.
                    if slot.role == Role::Switch && dimmers && share > 0.0 && to > 0.0 { 255.0 } else { to * share }
                } else if white && slot.role.is_emitter() && slot.role != Role::Uv {
                    255.0
                } else {
                    continue;
                };
                let gentle = (to - slot.level.at(now)).abs() / 255.0 * HOUSE_ALL_THE_WAY;
                slot.level.go(to, length(slot.role, gentle), now);
            }
        }
    }

    fn targets(&self, target: &Target) -> Vec<usize> {
        let wanted = |unit: &Unit| match target {
            Target::All => true,
            Target::House => unit.house,
            Target::Fixture(wanted) => unit.id == *wanted,
            Target::Group(group) => {
                self.show.groups.iter().any(|g| g.id == *group && g.fixtures.contains(&unit.id))
            }
        };
        (0..self.units.len()).filter(|&i| wanted(&self.units[i])).collect()
    }

    pub fn set_fixture_color(&mut self, fixture: &str, rgb: Rgb, now: Instant) {
        if let Some(i) = self.units.iter().position(|u| u.id == fixture) {
            self.hand_changes_look(now);
            self.set_color(i, rgb, Duration::ZERO, now);
            self.live = true;
        }
    }

    fn set_color(&mut self, unit: usize, rgb: Rgb, fade: Duration, now: Instant) {
        let slots = &mut self.units[unit].slots;
        let roles: Vec<Role> = slots.iter().map(|s| s.role).collect();
        for (role, value) in color::mix(rgb, &roles) {
            for slot in slots.iter_mut().filter(|s| s.role == role) {
                slot.level.go(value, fade, now);
            }
        }
    }
}

fn values(unit: &Unit, level: impl Fn(&Slot) -> f32) -> Values {
    let mut values = Values::new();
    for slot in &unit.slots {
        let level = level(slot).clamp(0.0, 255.999);
        match &slot.fine {
            Some((fine, _)) => {
                values.insert(slot.name.clone(), level.floor() as u8);
                values.insert(fine.clone(), (level.fract() * 256.0) as u8);
            }
            None => {
                values.insert(slot.name.clone(), level.round().min(255.0) as u8);
            }
        }
    }
    values
}

/// Seconds typed by a person, made safe. An hour is plenty.
fn seconds(value: f32) -> Duration {
    Duration::from_secs_f32(if value.is_finite() { value.clamp(0.0, 3600.0) } else { 0.0 })
}

fn length(role: Role, fade: f32) -> Duration {
    if role.jumps() { Duration::ZERO } else { seconds(fade) }
}

#[cfg(test)]
mod chaos;
#[cfg(test)]
mod tests;
