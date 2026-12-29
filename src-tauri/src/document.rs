//! The show being edited, with undo.

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use houselights_engine::Engine;
use houselights_engine::show::{Fixture, Landing, Show};
use houselights_engine::versions::{Changes, changes};
use houselights_engine::web::Told;

const UNDO_STEPS: usize = 100;
/// Until the window surely knows what a phone wrote, and is not still sending the show from before.
const WINDOW_KNOWS: Duration = Duration::from_secs(2);

/// What a phone said about a light, and what was there. Nothing before: nowhere it was said to land.
struct Note {
    light: String,
    before: Option<Told>,
    now: Told,
    at: Instant,
}

/// Puts it in the show's light and gives back what was there.
fn take(fixture: &mut Fixture, told: Told) -> Option<Told> {
    match told {
        Told::About(words) => Some(Told::About(std::mem::replace(&mut fixture.description, words))),
        Told::Lands(landing) => fixture.lands.replace(landing).map(Told::Lands),
    }
}

pub struct Document {
    engine: Arc<Engine>,
    history: Mutex<History>,
}

struct History {
    past: Vec<Arc<Show>>,
    future: Vec<Arc<Show>>,
    notice: Option<String>,
    /// From phones, of the last moments.
    notes: Vec<Note>,
}

impl Document {
    pub fn new(engine: Arc<Engine>, notice: Option<String>) -> Self {
        Self { engine, history: Mutex::new(History { past: vec![], future: vec![], notice, notes: vec![] }) }
    }

    fn history(&self) -> MutexGuard<'_, History> {
        self.history.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn show(&self) -> Arc<Show> {
        self.engine.show()
    }

    /// Message from starting up, given once.
    pub fn take_notice(&self) -> Option<String> {
        self.history().notice.take()
    }

    /// Checks an edited show and makes it current.
    pub fn replace(&self, mut show: Show) -> Result<Arc<Show>, String> {
        let mut history = self.history();
        // The window may have begun this change before it heard from the phone.
        history.notes.retain(|n| n.at.elapsed() < WINDOW_KNOWS);
        for note in &history.notes {
            let Some(f) = show.fixtures.iter_mut().find(|f| f.id == note.light) else { continue };
            match (&note.now, &note.before) {
                (Told::About(now), Some(Told::About(before))) if f.description == *before => f.description = now.clone(),
                // The window may have changed its size meanwhile: that is kept, at the place the phone tapped.
                (Told::Lands(now), before) => {
                    let place = |l: &Landing| (l.x, l.y);
                    let was = match before { Some(Told::Lands(l)) => Some(place(l)), _ => None };
                    if f.lands.as_ref().map(place) == was {
                        f.lands = Some(Landing { size: f.lands.map_or(now.size, |l| l.size), ..*now });
                    }
                }
                _ => {}
            }
        }
        self.put_with(history, show, false).map(|(show, _)| show)
    }

    /// A phone says what a light is or where it lands, during Check the lights. Undo takes it back like any other change.
    pub fn describe(&self, light: &str, told: Told) -> Result<(), String> {
        let mut history = self.history();
        let mut show = (*self.show()).clone();
        let fixture = show.fixtures.iter_mut().find(|f| f.id == light).ok_or("That light is not in the show")?;
        let before = take(fixture, told.clone());
        history.notes.retain(|n| n.at.elapsed() < WINDOW_KNOWS);
        let note = Note { light: light.into(), before, now: told, at: Instant::now() };
        // Noted before the window can send the show from before this again.
        history.notes.push(note);
        if let Err(error) = self.put_with(history, show, false) {
            self.history().notes.pop();
            return Err(error);
        }
        Ok(())
    }

    /// Puts another show (new, opened or imported) in place of the current one. The lights keep their look
    /// until something is done, since the new show's lights may be different ones.
    pub fn open(&self, show: Show) -> Result<Arc<Show>, String> {
        self.put(show, true).map(|(show, _)| show)
    }

    /// As [`open`](Self::open), with a note for the window when the show had to be changed to open (an easy PIN).
    pub fn open_noting(&self, show: Show) -> Result<(Arc<Show>, Option<String>), String> {
        self.put(show, true)
    }

    fn put(&self, show: Show, whole: bool) -> Result<(Arc<Show>, Option<String>), String> {
        self.put_with(self.history(), show, whole)
    }

    fn put_with(&self, mut history: MutexGuard<'_, History>, mut show: Show, whole: bool) -> Result<(Arc<Show>, Option<String>), String> {
        show.tidy()?;
        let current = self.engine.show();
        let mut note = None;
        // Only a newly chosen PIN: one already in use keeps working.
        if show.web.pin != current.web.pin && houselights_engine::show::easy_pin(&show.web.pin) {
            if !whole {
                return Err(houselights_engine::show::EASY_PIN.into());
            }
            note = houselights_engine::show::settle_opened_pin(&mut show.web, &current.web);
        }
        if show.web.message_pin != current.web.message_pin && houselights_engine::show::easy_pin(&show.web.message_pin) {
            if !whole {
                return Err(houselights_engine::show::EASY_PIN.into());
            }
            // In a show being opened: nobody gets in with it until a better one is chosen.
            show.web.message_pin.clear();
        }
        if *current == show {
            return Ok((current, note));
        }
        let show = Arc::new(show);
        if whole {
            // Nothing of the example is sent anyway.
            if show.is_example() { self.engine.practise(false)?; }
            self.engine.replace_show(show.clone())?;
        } else {
            self.engine.set_show(show.clone())?;
        }
        history.future.clear();
        if whole {
            // Another show (opened, new or imported) starts its own history. Undoing back into the previous show
            // would move its levels onto this patch and leave Save pointing at this show's file. Opening backs the
            // previous show up first.
            history.past.clear();
            history.notes.clear();
        } else {
            history.past.push(current);
            if history.past.len() > UNDO_STEPS {
                history.past.remove(0);
            }
        }
        Ok((show, note))
    }

    /// Puts an earlier version of this show back. Undo returns from it, and the phone remote stays as it is: panels on
    /// Wi-Fi know its PIN.
    pub fn go_back(&self, mut show: Show) -> Result<Arc<Show>, String> {
        show.tidy()?;
        let mut history = self.history();
        let current = self.engine.show();
        show.web = current.web.clone();
        if *current == show {
            return Ok(current);
        }
        let show = Arc::new(show);
        self.set_or_hold(&current, &show)?;
        history.future.clear();
        history.past.push(current);
        if history.past.len() > UNDO_STEPS {
            history.past.remove(0);
        }
        Ok(show)
    }

    /// Adding or removing lights: hold the look rather than send new defaults.
    fn set_or_hold(&self, current: &Arc<Show>, show: &Arc<Show>) -> Result<(), String> {
        let ids = |s: &Show| s.fixtures.iter().map(|f| f.id.clone()).collect::<Vec<_>>();
        if ids(current) == ids(show) { self.engine.set_show(show.clone()) } else { self.engine.replace_show(show.clone()) }
    }

    /// Changes the current show. Held throughout, so that a change made at the same moment elsewhere is not lost.
    pub fn edit(&self, change: impl FnOnce(&mut Show)) -> Result<Arc<Show>, String> {
        let history = self.history();
        let mut show = (*self.show()).clone();
        change(&mut show);
        self.put_with(history, show, false).map(|(show, _)| show)
    }

    /// The show as it is afterwards, and what is different now. None: there was nothing to undo.
    pub fn undo(&self) -> Result<(Arc<Show>, Option<Changes>), String> {
        self.travel(|h| (&mut h.past, &mut h.future))
    }

    pub fn redo(&self) -> Result<(Arc<Show>, Option<Changes>), String> {
        self.travel(|h| (&mut h.future, &mut h.past))
    }

    fn travel(&self, pick: impl Fn(&mut History) -> (&mut Vec<Arc<Show>>, &mut Vec<Arc<Show>>)) -> Result<(Arc<Show>, Option<Changes>), String> {
        let mut history = self.history();
        let current = self.engine.show();
        let (from, to) = pick(&mut history);
        let Some(show) = from.last().cloned() else { return Ok((current, None)) };
        self.set_or_hold(&current, &show)?;
        from.pop();
        let changed = changes(&show, &current);
        to.push(current);
        // Undone is undone, also what a phone just wrote.
        history.notes.clear();
        Ok((show, Some(changed)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use houselights_engine::OutputSelection;
    use houselights_engine::show::{Fixture, Scene, WebSettings};

    #[test]
    fn going_back_keeps_the_phone_pin_and_undo_returns() {
        let light = |id: &str, address| Fixture { id: id.into(), name: id.into(), profile: "generic-dimmer".into(), address, ..Default::default() };
        let then = Show { scenes: vec![Scene { id: "w".into(), name: "WORSHIP".into(), ..Default::default() }], fixtures: vec![light("a", 1)], ..Default::default() };
        let mut now = then.clone();
        now.scenes.clear();
        now.fixtures.push(light("b", 2));
        now.web = WebSettings { enabled: false, pin: "2468".into(), ..Default::default() };
        // Art-Net to this Mac only, so the test never touches a real interface.
        let output = OutputSelection::ArtNet { address: std::net::Ipv4Addr::LOCALHOST, universe: 0 };
        let engine = Arc::new(Engine::start(output, Arc::new(now.clone()), None).unwrap());
        let document = Document::new(engine, None);
        let now = document.replace(now).unwrap();

        let back = document.go_back(then.clone()).unwrap();
        assert_eq!((back.scenes.len(), back.fixtures.len(), back.web.pin.as_str()), (1, 1, "2468"));
        assert_eq!(document.show(), back);
        assert_eq!(*document.go_back(then).unwrap(), *back, "already there");
        let (show, changed) = document.undo().unwrap();
        assert_eq!(*show, *now);
        // What was taken back, for the window to say.
        let changed = changed.unwrap();
        assert_eq!((changed.scenes, changed.lights), (vec!["WORSHIP".to_owned()], 1));
        assert!(document.undo().unwrap().1.is_none(), "nothing left");
        assert_eq!(*document.redo().unwrap().0, *back);
        assert!(document.redo().unwrap().1.is_none());

        // A phone says what a light is, while the window sends a change it began before that: both are kept.
        let mut stale = (*document.show()).clone();
        stale.fixtures[0].x = 0.25;
        document.describe("a", Told::About("Over the piano".into())).unwrap();
        assert!(document.describe("nobody", Told::About("x".into())).is_err());
        let kept = document.replace(stale).unwrap();
        assert_eq!((kept.fixtures[0].description.as_str(), kept.fixtures[0].x), ("Over the piano", 0.25));
        document.undo().unwrap();
        let (show, changed) = document.undo().unwrap();
        assert_eq!((show.fixtures[0].description.as_str(), changed.unwrap().lights), ("", 1));

        // And where it lands: a size the window changes in that moment goes with the phone's place, and a first tap is not lost either.
        let first = (*document.show()).clone();
        document.describe("a", Told::Lands(Landing { x: 0.2, y: 0.3, size: 0.07 })).unwrap();
        assert_eq!(document.replace(first).unwrap().fixtures[0].lands, Some(Landing { x: 0.2, y: 0.3, size: 0.07 }));
        let mut stale = (*document.show()).clone();
        stale.fixtures[0].lands.as_mut().unwrap().size = 0.1;
        document.describe("a", Told::Lands(Landing { x: 0.8, y: 0.4, size: 0.07 })).unwrap();
        assert_eq!(document.replace(stale).unwrap().fixtures[0].lands, Some(Landing { x: 0.8, y: 0.4, size: 0.1 }));
    }
}
