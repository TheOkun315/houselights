//! Which file the show belongs to, so that Save writes back to it, and the shows opened lately.
//! The show itself is still autosaved in the app's own folder all the time; this is only about
//! the user's show files. Kept in `files.json` in that folder.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use houselights_engine::show::Show;
use houselights_engine::store::write;
use serde::{Deserialize, Serialize};

const RECENT: usize = 10;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Remembered {
    path: Option<PathBuf>,
    recent: Vec<PathBuf>,
}

pub struct ShowFiles {
    list: PathBuf,
    state: Mutex<State>,
}

struct State {
    remembered: Remembered,
    /// The show as it is in its file, to tell whether it has been changed since.
    on_disk: Option<Arc<Show>>,
}

/// What the window shows about the file.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileInfo {
    pub path: Option<String>,
    /// The file's name without `.json`, or the show's name before it has a file.
    pub name: String,
    /// Changed since it was last opened or saved.
    pub edited: bool,
    pub recent: Vec<Recent>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Recent {
    pub path: String,
    pub name: String,
}

pub fn name_of(path: &Path) -> String {
    path.file_stem().map_or_else(|| path.display().to_string(), |s| s.to_string_lossy().into_owned())
}

impl ShowFiles {
    pub fn load(folder: &Path) -> Self {
        let list = folder.join("files.json");
        let remembered: Remembered =
            std::fs::read_to_string(&list).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let on_disk = remembered.path.as_deref().and_then(read).map(Arc::new);
        Self { list, state: Mutex::new(State { remembered, on_disk }) }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn path(&self) -> Option<PathBuf> {
        self.state().remembered.path.clone()
    }

    pub fn info(&self, current: &Show) -> FileInfo {
        let state = self.state();
        let path = state.remembered.path.as_deref();
        FileInfo {
            path: path.map(|p| p.display().to_string()),
            name: path.map_or_else(|| current.name.clone(), name_of),
            edited: state.on_disk.as_deref() != Some(current),
            recent: state
                .remembered
                .recent
                .iter()
                .map(|p| Recent { path: p.display().to_string(), name: name_of(p) })
                .collect(),
        }
    }

    /// The show now belongs to this file, which holds exactly `show`.
    pub fn belongs_to(&self, path: &Path, show: Arc<Show>) {
        let mut state = self.state();
        state.on_disk = Some(show);
        state.remembered.path = Some(path.to_path_buf());
        state.remembered.recent.retain(|p| p != path);
        state.remembered.recent.insert(0, path.to_path_buf());
        state.remembered.recent.truncate(RECENT);
        self.remember(&state);
    }

    /// A new show, without a file yet. Counts as unchanged until it is edited.
    pub fn forget(&self, show: Arc<Show>) {
        let mut state = self.state();
        state.on_disk = Some(show);
        state.remembered.path = None;
        self.remember(&state);
    }

    /// Takes a file that could not be opened off the list.
    pub fn drop_recent(&self, path: &Path) {
        let mut state = self.state();
        state.remembered.recent.retain(|p| p != path);
        self.remember(&state);
    }

    pub fn clear_recent(&self) {
        let mut state = self.state();
        let current = state.remembered.path.clone();
        state.remembered.recent.retain(|p| Some(p) == current.as_ref());
        self.remember(&state);
    }

    fn remember(&self, state: &State) {
        if let Ok(text) = serde_json::to_string_pretty(&state.remembered) {
            let _ = write(&self.list, &text);
        }
    }
}

fn read(path: &Path) -> Option<Show> {
    Show::parse(&std::fs::read_to_string(path).ok()?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembers_the_file_and_recent_ones() {
        let folder = std::env::temp_dir().join(format!("houselights-files-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let christmas = folder.join("Christmas.json");
        let show = Show { name: "Christmas".into(), ..Default::default() };
        std::fs::write(&christmas, show.to_json()).unwrap();

        let files = ShowFiles::load(&folder);
        assert_eq!(files.info(&show).name, "Christmas");
        assert!(files.info(&show).edited);
        files.belongs_to(&christmas, Arc::new(show.clone()));
        assert!(!files.info(&show).edited);
        let changed = Show { name: "Christmas Eve".into(), ..show.clone() };
        assert!(files.info(&changed).edited);

        // Opening HouseLights again knows the file, and compares with what is in it.
        let again = ShowFiles::load(&folder);
        let info = again.info(&show);
        assert_eq!((info.name.as_str(), info.edited, info.recent.len()), ("Christmas", false, 1));
        again.forget(Arc::new(Show::default()));
        assert!(!again.info(&Show::default()).edited);
        assert_eq!(again.info(&changed).name, "Christmas Eve");
        assert_eq!(again.info(&changed).recent[0].name, "Christmas");
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
