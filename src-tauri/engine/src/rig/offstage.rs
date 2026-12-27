//! The look that is being prepared off stage (see `crate::offstage`): a rig of its own that nothing is sent from.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::{Fade, FixtureView, Rig, Saved, Stand};
use crate::show::{Action, Show};
use crate::started::Start;

/// Longer than any fade: what is shown and put on stage is where everything ends up.
const LATER: Duration = Duration::from_secs(24 * 3600);

pub(crate) struct OffStage {
    pub rig: Rig,
    /// As it was at the start.
    from: Stand,
}

/// A prepared look on its way to the stage.
pub(crate) struct Prepared(Stand, Option<Start>);

/// The stage as it is, to prepare a look from.
pub(crate) struct StageNow {
    show: Arc<Show>,
    saved: Saved,
    /// Not in `saved`: after a restart effects stay off.
    effects: Vec<(String, String)>,
}

impl OffStage {
    pub fn new(StageNow { show, saved, effects }: StageNow, scene: Option<String>, now: Instant) -> Self {
        let mut rig = Rig::new(show, now);
        rig.restore(&saved, now);
        rig.run_effects(effects, Duration::ZERO, now);
        // Neither has a say here: they would only hide what is being made.
        (rig.blackout, rig.master) = (false, Fade::still(255.0, now));
        let from = rig.stand();
        if let Some(scene) = scene {
            rig.perform(&Action::FireScene { scene, fade: None }, now);
        }
        Self { rig, from }
    }

    pub fn view(&self, now: Instant) -> BTreeMap<String, FixtureView> {
        self.rig.view(None, now + LATER).fixtures
    }

    /// The whole look. House lights only if they were changed here: somebody may have moved their fader meanwhile.
    pub fn result(&self) -> Prepared {
        let mut stand = self.rig.stand();
        let house: Vec<&str> = self.rig.units.iter().filter(|u| u.house).map(|u| u.id.as_str()).collect();
        stand.lights.retain(|place, to| !house.contains(&place.0.as_str()) || self.from.lights.get(place) != Some(to));
        // The scene it was made from, for the list of what a service used.
        Prepared(stand, self.rig.started.last().filter(|s| self.rig.is_active(&s.scene)).cloned())
    }
}

impl Rig {
    pub(crate) fn stage_now(&self) -> StageNow {
        StageNow { show: self.show.clone(), saved: self.saved(), effects: self.stand().effects }
    }

    /// Fades to a prepared look, as Look before does, and Look before then goes back to the one that was on. Master, Blackout
    /// and the place in the cue list stay. As with a scene pressed by hand, the cue list no longer goes on by itself, and a
    /// macro (a song's light show) does go on.
    pub(crate) fn put(&mut self, prepared: Prepared, now: Instant) {
        self.end_safe(now);
        self.hand_changes_look(now);
        self.started.extend(prepared.1.map(|s| Start::now(&s.scene, &s.name)));
        let was_live = std::mem::replace(&mut self.live, true);
        self.before = Some(Stand { cue: self.cue.clone(), ..prepared.0 });
        let runs = std::mem::take(&mut self.runs);
        self.go_before(now);
        self.runs = runs;
        if !was_live {
            self.before = None;
        }
    }
}
