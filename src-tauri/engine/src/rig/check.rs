//! Check the lights: one light after another breathes in white, and a person walking the room says whether it works.
//! It lies over the look and never changes it. Whatever starts, changes or stops a look ends it (see `Rig::perform`), so a
//! check that somebody forgot is never in the way of a service.
use super::*;
use serde::Deserialize;

/// Left alone for this long, the lights go back by themselves.
const LEFT_ALONE: Duration = Duration::from_secs(10 * 60);
/// One breath, in seconds. Down to a quarter: a light that goes out altogether could be a broken one.
const BREATH: f32 = 1.6;

/// What the person says, about the light they were looking at: `light` is its id, so a double tap cannot answer for the next one.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", tag = "say")]
pub enum CheckStep {
    /// From the first light.
    Start,
    Works { light: String },
    Broken { light: String },
    /// The light before this one again.
    Back { light: String },
    /// The lights go back to the look; what was found stays on the list.
    Stop,
    /// The list is not needed any more.
    Close,
}

/// For the window and phones.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Checked {
    /// The light that is on now. `None`: the check is over, finished or not.
    pub light: Option<String>,
    /// How many lights have been answered for, and how many there are.
    pub done: usize,
    pub of: usize,
    /// Ended by a scene or anything else that wanted the lights, so its list must not get in the way.
    pub taken: bool,
    /// Those that work, and those that do not.
    pub works: Vec<String>,
    pub broken: Vec<String>,
}

pub(super) struct Check {
    lights: Vec<String>,
    at: usize,
    broken: Vec<String>,
    on: bool,
    taken: bool,
    /// Another show had just been opened and nothing of this one was sent yet: the look on stage, to go back to.
    held: Option<Frames>,
    /// When this light's turn began: its breath starts at full.
    since: Instant,
}

impl Check {
    fn light(&self) -> Option<&str> {
        self.lights.get(self.at).filter(|_| self.on).map(String::as_str)
    }

    /// While another show's look waits to come back.
    pub(super) fn is_over_held(&self) -> bool {
        self.held.is_some()
    }

    fn go(&mut self, at: usize, now: Instant) {
        (self.at, self.since) = (at, now);
        self.on = at < self.lights.len();
    }
}

impl Rig {
    pub fn check(&mut self, step: &CheckStep, now: Instant) {
        if *step == CheckStep::Close {
            self.end_check(false);
            self.check = None;
            return;
        }
        if *step == CheckStep::Start {
            // Blackout and Panic stay what they are: the window says so and offers no Start.
            if self.checking() || self.blackout || self.panic_on || self.blackout_after_undo.is_some() { return; }
            let lights = self.lights_to_check();
            if lights.is_empty() { return; }
            let held = if self.live { None } else { self.held.take() };
            self.check = Some(Check { lights, at: 0, broken: vec![], on: true, taken: false, held, since: now });
            self.live = true;
            self.note("Check the lights: started");
            return;
        }
        if *step == CheckStep::Stop { return self.end_check(false); }
        let Some(check) = &mut self.check else { return };
        let here = |light: &String| check.light() == Some(light);
        match step {
            CheckStep::Works { light } if here(light) => {
                check.broken.retain(|b| b != light);
                check.go(check.at + 1, now);
            }
            CheckStep::Broken { light } if here(light) => {
                if !check.broken.contains(light) { check.broken.push(light.clone()); }
                check.go(check.at + 1, now);
            }
            CheckStep::Back { light } if here(light) => check.go(check.at.saturating_sub(1), now),
            _ => return,
        }
        if !check.on { self.check_over(); }
    }

    fn note(&self, line: impl Into<String>) {
        if !self.quiet { crate::journal::note(line); }
    }

    pub(super) fn checking(&self) -> bool {
        self.check.as_ref().is_some_and(|c| c.on)
    }

    /// The look comes back: this show's, or the one that was held on stage. What was found goes in the service log.
    fn check_over(&mut self) {
        let Some(check) = &mut self.check else { return };
        if let Some(held) = check.held.take() {
            self.held = Some(held);
            self.held_again = true;
            self.live = false;
        }
        let names: Vec<_> = self.show.fixtures.iter().filter(|f| check.broken.contains(&f.id)).map(|f| f.name.as_str()).collect();
        let broken = if names.is_empty() { "none".to_owned() } else { names.join(", ") };
        let line = format!("Check the lights: over after {} of {}, not working: {broken}", check.at, check.lights.len());
        self.note(line);
    }

    /// Everything that gives light and has an address: across the plan from the left, row by row from the top.
    fn lights_to_check(&self) -> Vec<String> {
        let gives_light = |id: &str| self.units.iter().any(|u| u.id == id && u.slots.iter().any(|s| s.role.is_light() && (s.address.is_some() || u.virtual_dimmer)));
        let mut lights: Vec<_> = self.show.fixtures.iter().filter(|f| f.address > 0 && gives_light(&f.id)).collect();
        let row = |y: f32| (y * 8.0).round() as i32;
        lights.sort_by(|a, b| row(a.y).cmp(&row(b.y)).then(a.x.total_cmp(&b.x)));
        lights.into_iter().map(|f| f.id.clone()).collect()
    }

    /// The lights go back to the look. `taken`: because somebody wants them for something else.
    pub(super) fn end_check(&mut self, taken: bool) {
        let Some(check) = self.check.as_mut().filter(|c| c.on) else { return };
        (check.on, check.taken) = (false, taken);
        self.check_over();
    }

    /// The show was edited, or nobody has answered for a long time.
    pub(super) fn tend_check(&mut self, now: Instant) {
        if self.check.as_ref().is_some_and(|c| c.on && now.saturating_duration_since(c.since) >= LEFT_ALONE) { self.end_check(false); }
        let Some(check) = &mut self.check else { return };
        if check.lights.iter().any(|id| !self.units.iter().any(|u| u.id == *id)) {
            // One was taken out of the show: this one's turn goes on, or the next one's begins.
            let before = check.lights[..check.at.min(check.lights.len())].iter().filter(|id| self.units.iter().any(|u| u.id == **id)).count();
            let there = |id: &String| self.units.iter().any(|u| u.id == *id);
            check.lights.retain(there);
            check.broken.retain(there);
            let on = check.on;
            check.go(before, now);
            check.on &= on;
            if on && !check.on { self.check_over(); }
        }
    }

    /// House lights stay as they are on stage, also when that is another show's look.
    pub(super) fn keep_held_house(&self, frames: &mut Frames) {
        let Some((check, held)) = self.check.as_ref().and_then(|c| Some((c, c.held.as_ref()?))) else { return };
        for unit in self.units.iter().filter(|u| u.house && check.light() != Some(&u.id)) {
            let fine = unit.slots.iter().filter_map(|s| s.fine.as_ref()?.1);
            for address in unit.slots.iter().filter_map(|s| s.address).chain(fine) {
                frames.levels[unit.universe][address] = held.levels[unit.universe][address];
            }
        }
    }

    pub(super) fn checked(&self) -> Option<Checked> {
        self.check.as_ref().map(|c| Checked {
            light: c.light().map(str::to_owned),
            done: c.at,
            taken: c.taken,
            of: c.lights.len(),
            works: c.lights[..c.at].iter().filter(|id| !c.broken.contains(id)).cloned().collect(),
            broken: c.broken.clone(),
        })
    }

    /// What the check makes of this light's levels (before its own dimmer counts, see `output`), and the master for it. `false`: the
    /// check leaves it alone. House lights that are up stay up, so that nobody walks in the dark.
    pub(super) fn show_check(&self, unit: &Unit, output: &mut [(&Slot, f32)], now: Instant) -> Option<f32> {
        let check = self.check.as_ref()?;
        let light = check.light()?;
        if light != unit.id {
            return if unit.house { None } else { Some(0.0) };
        }
        let turn = now.saturating_duration_since(check.since).as_secs_f32() / BREATH;
        let breath = 0.625 + 0.375 * (turn * std::f32::consts::TAU).cos();
        // White where it can, and an ultraviolet light in its only colour.
        let only_uv = !output.iter().any(|(s, _)| s.role.is_emitter() && s.role != Role::Uv);
        let dims = output.iter().any(|(s, _)| s.role == Role::Dimmer);
        for (slot, value) in output.iter_mut() {
            *value = match slot.role {
                Role::Dimmer => 255.0 * breath,
                Role::Switch => 255.0,
                Role::Uv if !only_uv => 0.0,
                role if role.is_emitter() => if dims { 255.0 } else { 255.0 * breath },
                Role::Cyan | Role::Magenta | Role::Yellow => 0.0,
                // Where it points, and haze, stay as they are. A strobe, a gobo or a colour wheel would look like a fault.
                Role::Pan | Role::Tilt | Role::Fog | Role::Fan => *value,
                _ => slot.rest,
            };
        }
        Some(1.0)
    }
}
