//! Prepare off stage: Stage's controls work on a copy of the look, so that a scene can be made or mended during a service
//! without anybody seeing it. The copy is worked out on the caller's thread and never reaches the lights; the lights'
//! own thread only hears of it when it is put on stage. Scenes, cues, ProPresenter, panels and phones go on as always.

use std::collections::BTreeMap;
use std::time::Instant;

use serde::{Deserialize, Serialize};

use crate::engine::{lock, Command, Engine, BUSY};
use crate::rig::{FixtureView, OffStage};
use crate::show::Look;

/// From the window.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase")]
pub enum OffStageStep {
    /// From the stage as it is now, with this scene started on it. Again: from the beginning.
    Start { scene: Option<String> },
    /// The lights fade to the prepared look.
    Put,
    Close,
    /// Only to see it.
    Look,
}

/// What is being prepared, if anything. Its number goes up whenever that begins, ends or starts over. A change by hand and a
/// recording say which one they were meant for, so a fader still on its way when Close is pressed cannot reach the lights.
#[derive(Default)]
pub(crate) struct Aside {
    pub number: u64,
    pub prepared: Option<OffStage>,
}

impl Aside {
    pub fn is(&mut self, prepared: Option<OffStage>) {
        self.number += 1;
        self.prepared = prepared;
    }
}

/// For the window: the prepared look, None when Stage works on the lights.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct OffStageView {
    pub number: u64,
    pub lights: Option<BTreeMap<String, FixtureView>>,
}

impl Engine {
    /// Does it, and gives the prepared look as it is afterwards. `aside` stays locked from the first look at the stage to the
    /// end, so opening another show or a second window comes before or after, never in between.
    pub fn off_stage(&self, step: OffStageStep) -> Result<OffStageView, String> {
        let mut aside = lock(&self.aside);
        match step {
            OffStageStep::Start { scene } => {
                let now = self.stage_now()?;
                aside.is(Some(OffStage::new(now, scene, Instant::now())));
            }
            OffStageStep::Put => if let Some(prepared) = &aside.prepared {
                self.send(Command::Put(prepared.result())).then_some(()).ok_or(BUSY)?;
                aside.is(None);
            },
            OffStageStep::Close => if aside.prepared.is_some() { aside.is(None) },
            OffStageStep::Look => {}
        }
        drop(aside);
        Ok(self.off_stage_view())
    }

    pub fn off_stage_view(&self) -> OffStageView {
        let aside = lock(&self.aside);
        OffStageView { number: aside.number, lights: aside.prepared.as_ref().map(|p| p.view(Instant::now())) }
    }

    /// What a scene or preset records: the prepared look, else the one on stage. `number`: what the person was looking at.
    pub fn look_to_record(&self, number: u64) -> Result<Look, String> {
        let aside = lock(&self.aside);
        if aside.number != number {
            return Err(BUSY.into());
        }
        if let Some(prepared) = &aside.prepared {
            return Ok(prepared.rig.look());
        }
        drop(aside);
        Ok(self.saved()?.look)
    }
}

#[cfg(test)]
mod tests {
    use std::net::Ipv4Addr;
    use std::sync::Arc;
    use std::time::Duration;

    use super::*;
    use crate::show::{Action, Scene, Show};
    use crate::OutputSelection;

    #[test]
    fn stage_controls_change_the_prepared_look_and_everything_else_the_lights() {
        let demo = include_str!("../../../examples/demo-church.json");
        let show: Show = serde_json::from_str(demo).unwrap();
        let scenes: Vec<&Scene> = show.scenes.iter().filter(|s| !s.look.is_empty() || !s.presets.is_empty()).collect();
        let (first, second) = (scenes[0].id.clone(), scenes[1].id.clone());
        // A light that has a colour of its own.
        let light = show.fixtures.iter().find(|f| show.profile(&f.profile).is_some_and(|p| p.channels.iter().any(|c| c.role == crate::profile::Role::Red))).unwrap().id.clone();
        let output = OutputSelection::ArtNet { address: Ipv4Addr::LOCALHOST, universe: 0 };
        let engine = Engine::start(output, Arc::new(show.clone()), None).unwrap();
        let fire = |scene: &str| engine.perform(Action::FireScene { scene: scene.into(), fade: Some(0.0) }).unwrap();
        fire(&first);
        let stage = engine.saved().unwrap();
        let start = |scene: Option<&String>| engine.off_stage(OffStageStep::Start { scene: scene.cloned() }).unwrap();
        assert_eq!(engine.off_stage(OffStageStep::Look).unwrap(), OffStageView { number: 0, lights: None });
        assert_eq!(engine.off_stage(OffStageStep::Put).unwrap().number, 0, "nothing to put");

        let n = start(None).number;
        engine.set_color(vec![light.clone()], "#00ff00", n).unwrap();
        engine.set_values(light.clone(), [("Dimmer".to_owned(), 255)].into(), n).unwrap();
        let prepared = engine.look_to_record(n).unwrap();
        assert_ne!(prepared[&light], stage.look[&light]);
        // Meant for the lights, a moment before: neither one nor the other.
        engine.set_color(vec![light.clone()], "#ff00ff", 0).unwrap();
        assert!(engine.look_to_record(0).is_err());
        assert_eq!(engine.look_to_record(n).unwrap(), prepared);
        assert_eq!(engine.saved().unwrap(), stage, "the lights know nothing of it");
        // The service goes on, and so does an edit of the show.
        fire(&second);
        let mut edited = show.clone();
        edited.name = "Edited".into();
        engine.set_show(Arc::new(edited)).unwrap();
        assert_eq!(engine.look_to_record(n).unwrap(), prepared);

        let done = engine.off_stage(OffStageStep::Put).unwrap();
        assert!(done.number > n && done.lights.is_none());
        let now = engine.saved().unwrap();
        assert_eq!(now.look[&light], prepared[&light]);
        assert_eq!(engine.look_to_record(done.number).unwrap(), now.look, "from here on Stage changes the lights again");
        std::thread::sleep(Duration::from_millis(900));
        engine.perform(Action::LookBefore).unwrap();
        let back = engine.saved().unwrap();
        assert_ne!(back.look, now.look);

        // Closed: gone, and a fader that was still on its way reaches nothing.
        let n = start(Some(&first)).number;
        let closed = engine.off_stage(OffStageStep::Close).unwrap();
        assert_eq!(closed.lights, None);
        engine.set_color(vec![light.clone()], "#ff00ff", n).unwrap();
        assert_eq!(engine.saved().unwrap(), back);
        engine.set_color(vec![light.clone()], "#ff00ff", closed.number).unwrap();
        assert_ne!(engine.saved().unwrap(), back);
        // Another show: gone too, its lights may be others.
        let n = start(Some(&first)).number;
        engine.replace_show(Arc::new(show)).unwrap();
        let after = engine.off_stage_view();
        assert!(after.number > n && after.lights.is_none());
    }
}
