//! A note from one volunteer to the next ("Wash 3 flickers, leave it out"): on Live until somebody ticks it off. Kept on this
//! Mac and not in the show, since next week's service may be another show.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use houselights_engine::{journal, report::{NOTE_DONE, NOTE_LEFT}, store::write};
use serde::{Deserialize, Serialize};

const LONGEST: usize = 600;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Note {
    pub text: String,
    /// Seconds since 1970.
    pub at: i64,
}

pub struct Handover {
    path: PathBuf,
    note: Mutex<Option<Note>>,
}

impl Handover {
    pub fn new(folder: &Path) -> Self {
        let path = folder.join("note.json");
        let note = std::fs::read_to_string(&path).ok().and_then(|text| serde_json::from_str(&text).ok());
        Self { path, note: Mutex::new(note) }
    }

    fn lock(&self) -> MutexGuard<'_, Option<Note>> {
        self.note.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn note(&self) -> Option<Note> {
        self.lock().clone()
    }

    /// Leaves this note in place of the one there. An empty one is done with; its words stay in the service log.
    pub fn leave(&self, text: &str, at: i64) -> Result<(), String> {
        let text: String = text.trim().chars().take(LONGEST).collect();
        let note = (!text.is_empty()).then_some(Note { text, at });
        let mut kept = self.lock();
        let saved = match &note {
            Some(note) => write(&self.path, &serde_json::to_string(note).map_err(|e| e.to_string())?),
            None if self.path.exists() => std::fs::remove_file(&self.path),
            None => Ok(()),
        };
        saved.map_err(|e| format!("Could not save the note: {e}"))?;
        // On one line, whatever was typed: a report leaves these lines' words out.
        let line = |note: &Note| note.text.split_whitespace().collect::<Vec<_>>().join(" ");
        match (&note, &*kept) {
            (Some(new), _) => journal::note(format!("{NOTE_LEFT}{}", line(new))),
            (None, Some(old)) => journal::note(format!("{NOTE_DONE}{}", line(old))),
            (None, None) => {}
        }
        *kept = note;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_stays_over_a_restart_until_it_is_done() {
        let folder = std::env::temp_dir().join(format!("houselights-handover-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let handover = Handover::new(&folder);
        assert_eq!(handover.note(), None);
        handover.leave("  Wash 3 flickers  ", 5).unwrap();
        let kept = Some(Note { text: "Wash 3 flickers".into(), at: 5 });
        assert_eq!((handover.note(), Handover::new(&folder).note()), (kept.clone(), kept));
        handover.leave(" ", 6).unwrap();
        assert_eq!((handover.note(), Handover::new(&folder).note()), (None, None));
        handover.leave("", 7).unwrap();
        handover.leave(&"é".repeat(LONGEST + 50), 8).unwrap();
        assert_eq!(handover.note().unwrap().text.chars().count(), LONGEST);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
