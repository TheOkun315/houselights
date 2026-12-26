//! Practice: what is pressed in this Mac's window goes to a copy of the lights that has no output, so that somebody can learn or try
//! a service without anything happening on stage. The real lights go on as they were, on their own thread, which knows nothing of
//! this: phones, panels, set times, ProPresenter and MIDI still change them. Panic in the window is always the real one, and ends it.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use crate::engine::{lock, Engine};
use crate::show::Action;

/// After Panic has ended practice, a press meant for practice may still be on its way to the button, and would be the first thing to
/// happen on the real stage after a Panic.
const PRESSES_WAIT: Duration = Duration::from_secs(2);

/// For `Aside::number`: always higher than any before it, so the window takes the news of the one it has switched to, and a fader still
/// on its way for the other is dropped.
fn next_number() -> u64 {
    static TIMES: AtomicU64 = AtomicU64::new(1);
    TIMES.fetch_add(1, Ordering::Relaxed) << 32
}

impl Engine {
    pub fn practising(&self) -> bool {
        lock(&self.practice).is_some()
    }

    /// Begins from the look on stage, or ends it: the window is back at the real lights, and what was practised is gone.
    pub fn practise(&self, on: bool) -> Result<(), String> {
        if !on {
            // Its thread ends outside the lock.
            let mut aside = lock(&self.aside);
            let ended = lock(&self.practice).take();
            if ended.is_some() { aside.number = next_number(); }
            drop(aside);
            drop(ended);
            return Ok(());
        }
        // No other show comes in between: whoever changes it waits for this lock.
        let _still = self.hold_show();
        if self.practising() {
            return Ok(());
        }
        let live = self.live();
        if live.panic {
            return Err("Panic is on. End it first, then practise".into());
        }
        if live.check.is_some() || live.universe_tests.iter().any(|held| !held.is_empty()) {
            // The window would no longer show them, nor let them go.
            return Err("A channel is held on Monitor or the lights are being checked. End that first, then practise".into());
        }
        let (show, saved) = self.recovery_snapshot()?;
        let copy = Engine::without_output(show, &saved).map_err(|e| format!("Practice could not start: {e}"))?;
        if self.live().by_hand {
            copy.only_by_hand(true)?;
        }
        lock(&copy.aside).number = next_number();
        *lock(&self.practice) = Some(Arc::new(copy));
        Ok(())
    }

    /// What the window works on: the copy while practising, else the lights.
    pub fn desk(self: &Arc<Self>) -> Arc<Engine> {
        lock(&self.practice).clone().unwrap_or_else(|| self.clone())
    }

    /// A press in the window. True when it was for the real lights.
    pub fn press(self: &Arc<Self>, action: Action) -> Result<bool, String> {
        if action != Action::Panic {
            // Asked once: practice may end between two looks.
            let desk = self.desk_to_change()?;
            return desk.perform(action).map(|()| !desk.copy);
        }
        // The lights first.
        let done = self.perform(action);
        if self.practising() {
            self.panic_ends_practice();
        }
        done.map(|()| true)
    }

    /// As [`desk`](Self::desk), for what changes the lights at once.
    pub fn desk_to_change(self: &Arc<Self>) -> Result<Arc<Engine>, String> {
        let desk = self.desk();
        if !desk.copy && lock(&self.practice_over).is_some_and(|at| at.elapsed() < PRESSES_WAIT) {
            return Err("Panic ended practice, so this press was not done".into());
        }
        Ok(desk)
    }

    /// Panic was pressed, here or on a phone or panel: whoever sits here has to see the real stage.
    pub fn panic_ends_practice(&self) {
        *lock(&self.practice_over) = Some(Instant::now());
        let _ = self.practise(false);
    }

    pub(crate) fn tell_practice(&self, change: impl FnOnce(&Engine) -> Result<(), String>) {
        let copy = lock(&self.practice).clone();
        if let Some(Err(e)) = copy.map(|copy| change(&copy)) {
            eprintln!("Practice did not follow the show: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::output::OutputSelection;
    use crate::show::Show;

    fn until(what: &str, done: impl Fn() -> bool) {
        let end = Instant::now() + Duration::from_secs(5);
        while !done() {
            assert!(Instant::now() < end, "{what}");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// To a port that is not there, so that a test never lights anything.
    fn engine() -> Arc<Engine> {
        let mut show = Show::parse(crate::example::EXAMPLE).unwrap();
        show.example = false;
        Arc::new(Engine::start(OutputSelection::Port { path: "/dev/not-there".into() }, Arc::new(show), None).unwrap())
    }

    fn fire(scene: &str) -> Action {
        Action::FireScene { scene: scene.into(), fade: Some(0.0) }
    }

    #[test]
    fn practice_leaves_the_lights_alone_and_the_rest_leaves_practice_alone() {
        let engine = engine();
        let scenes: Vec<String> = engine.show().scenes.iter().map(|s| s.id.clone()).collect();
        let [a, b, c] = [&scenes[1], &scenes[5], &scenes[8]];
        assert!(engine.press(fire(a)).unwrap());
        until("the first scene is on", || engine.live().scenes.contains(a));
        engine.practise(true).unwrap();
        let desk = engine.desk();
        assert!(!Arc::ptr_eq(&engine, &desk) && desk.live().scenes.contains(a), "it begins from the look on stage");
        // The window: only the copy.
        let before = engine.saved().unwrap();
        assert!(!engine.press(fire(b)).unwrap());
        assert!(!engine.press(Action::Blackout { on: Some(true) }).unwrap());
        until("practised", || desk.live().scenes.contains(b) && desk.live().blackout);
        let same = |x, y| assert_eq!(serde_json::to_value(x).unwrap(), serde_json::to_value(y).unwrap());
        same(before, engine.saved().unwrap());
        // A phone: only the lights.
        engine.perform_by(fire(c), Instant::now() + Duration::from_secs(2)).unwrap();
        until("the phone's scene is on stage", || engine.live().scenes.contains(c));
        assert!(!desk.live().scenes.contains(c) && !engine.live().blackout);
        // An edit reaches both; a fader for the one is not for the other.
        let mut show = (*engine.show()).clone();
        show.name = "Edited".into();
        engine.set_show(Arc::new(show)).unwrap();
        assert_eq!((engine.show().name.as_str(), desk.show().name.as_str()), ("Edited", "Edited"));
        let light = engine.show().fixtures[0].id.clone();
        let number = desk.off_stage_view().number;
        assert_ne!(number, engine.off_stage_view().number);
        let before = engine.saved().unwrap();
        engine.practise(false).unwrap();
        engine.desk().set_values(light, [("Dimmer".to_owned(), 9)].into(), number).unwrap();
        assert!(Arc::ptr_eq(&engine, &engine.desk()));
        same(before, engine.saved().unwrap());
    }

    #[test]
    fn panic_is_real_and_ends_practice() {
        let engine = engine();
        engine.practise(true).unwrap();
        engine.practise(true).unwrap();
        assert!(engine.press(Action::Panic).unwrap());
        until("Panic is on stage", || engine.live().panic);
        assert!(!engine.practising());
        // The next click was still meant for practice.
        let scene = engine.show().scenes[5].id.clone();
        assert!(engine.press(fire(&scene)).is_err() && engine.press(Action::Blackout { on: Some(true) }).is_err());
        *lock(&engine.practice_over) = Instant::now().checked_sub(PRESSES_WAIT);
        assert!(engine.practise(true).is_err() && !engine.practising(), "not while Panic is on");
        assert!(engine.press(fire(&scene)).unwrap());
    }

    #[test]
    fn a_held_channel_comes_first_and_the_window_follows_the_switch() {
        let engine = engine();
        engine.test_channel(3, Some(200)).unwrap();
        until("held", || !engine.live().tests.is_empty());
        assert!(engine.practise(true).is_err() && !engine.practising());
        engine.clear_tests().unwrap();
        until("let go", || engine.live().tests.is_empty());
        let before = engine.desk().off_stage_view().number;
        engine.practise(true).unwrap();
        let practising = engine.desk().off_stage_view().number;
        engine.practise(false).unwrap();
        assert!(before < practising && practising < engine.desk().off_stage_view().number);
    }

    #[test]
    fn another_show_is_there_for_both_and_nothing_is_sent() {
        let engine = engine();
        engine.practise(true).unwrap();
        let example = Arc::new(Show { name: "Other".into(), ..(*engine.show()).clone() });
        engine.replace_show(example).unwrap();
        let desk = engine.desk();
        let scene = desk.show().scenes[5].id.clone();
        engine.press(fire(&scene)).unwrap();
        until("practised", || desk.live().scenes.contains(&scene));
        assert_eq!(desk.show().name, "Other");
        assert!(!engine.live().live && engine.live().scenes.is_empty(), "the lights still wait for a press of their own");
    }
}
