//! Shows on disk. Every write goes to a temporary file first, so a crash or power cut can never
//! leave half a show behind.

use std::fs::{self, File};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::Engine;
use crate::rig::Saved;
use crate::show::Show;

/// While LightUsher stays open, the show as it was is put aside before the first change after this long.
const ASIDE_EVERY: Duration = Duration::from_secs(30 * 60);

pub struct Store {
    folder: PathBuf,
}

pub struct Loaded {
    pub show: Show,
    pub saved: Option<Saved>,
    /// Something the user should know, such as a backup being used.
    pub notice: Option<String>,
}

/// Old or mismatched recovery files must leave output held.
fn belonging_to(saved: Option<Saved>, show: &Show) -> Option<Saved> {
    saved.filter(|s| s.matches(show))
}

impl Store {
    pub fn new(folder: PathBuf) -> Self {
        Self { folder }
    }

    fn show_file(&self) -> PathBuf {
        self.folder.join("show.json")
    }

    fn good_file(&self) -> PathBuf {
        self.folder.join("show.last-good.json")
    }

    fn state_file(&self) -> PathBuf {
        self.folder.join("state.json")
    }

    /// Never fails: falls back to the last good show, then to an empty one.
    pub fn load(&self) -> Loaded {
        let saved = fs::read_to_string(self.state_file()).ok().and_then(|t| serde_json::from_str(&t).ok());
        let problem = match read_show(&self.show_file()) {
            Ok(show) => {
                // It loads, so it becomes the copy to fall back on.
                let _ = write(&self.good_file(), &show.to_json());
                let _ = self.back_up(&show);
                let saved = belonging_to(saved, &show);
                return Loaded { show, saved, notice: None };
            }
            Err(Missing) if !self.good_file().exists() => {
                return Loaded { show: Show::default(), saved: None, notice: None };
            }
            Err(Missing) => "The show file was missing".to_string(),
            Err(Broken(reason)) => {
                let aside = self.folder.join(format!("show.damaged-{}.json", unix_time()));
                let _ = fs::rename(self.show_file(), &aside);
                format!("The show file was damaged ({reason}). It was kept as {}", aside.display())
            }
        };
        match read_show(&self.good_file()) {
            Ok(show) => Loaded { saved: belonging_to(saved, &show), show, notice: Some(format!("{problem}. Using the last good copy.")) },
            Err(_) => Loaded { show: Show::default(), saved: None, notice: Some(format!("{problem}. Starting with an empty show.")) },
        }
    }

    pub fn save_show(&self, show: &Show) -> io::Result<()> {
        write(&self.show_file(), &show.to_json())
    }

    pub fn save_state(&self, saved: &Saved) -> io::Result<()> {
        write(&self.state_file(), &serde_json::to_string_pretty(saved)?)
    }

    /// The folder with earlier versions of the show.
    pub fn backups(&self) -> PathBuf {
        self.folder.join("backups")
    }

    /// The file the open show was opened from or saved to, as `files.json` (the app's list) has it.
    pub fn file(&self) -> Option<PathBuf> {
        #[derive(serde::Deserialize)]
        struct Files {
            path: Option<PathBuf>,
        }
        serde_json::from_str::<Files>(&fs::read_to_string(self.folder.join("files.json")).ok()?).ok()?.path
    }

    /// Keeps a dated copy whenever the show differs from the newest one, or belongs to another file.
    pub fn back_up(&self, show: &Show) -> io::Result<()> {
        let folder = self.backups();
        fs::create_dir_all(&folder)?;
        let file = self.file();
        if crate::versions::newest(&folder).is_some_and(|copy| copy.show == *show && copy.of == Some(file.clone())) {
            return Ok(());
        }
        let name = chrono::Local::now().format(crate::versions::NAMED).to_string();
        write(&folder.join(name), &crate::versions::copy_of(show, file.as_deref()))?;
        crate::versions::thin(&folder);
        Ok(())
    }
}

enum ReadError {
    Missing,
    Broken(String),
}
use ReadError::{Broken, Missing};

fn read_show(path: &Path) -> Result<Show, ReadError> {
    match fs::read_to_string(path) {
        Ok(text) => Show::parse(&text).map_err(Broken),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Err(Missing),
        Err(e) => Err(Broken(e.to_string())),
    }
}

/// Replaces a file in one step.
pub fn write(path: &Path, contents: impl AsRef<[u8]>) -> io::Result<()> {
    write_as(path, contents, 0o666)
}

/// The same, for this user's eyes only.
pub fn write_private(path: &Path, contents: impl AsRef<[u8]>) -> io::Result<()> {
    write_as(path, contents, 0o600)
}

fn write_as(path: &Path, contents: impl AsRef<[u8]>, mode: u32) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let temporary = path.with_extension("tmp");
    let mut file = File::options().write(true).create(true).truncate(true).mode(mode).open(&temporary)?;
    file.write_all(contents.as_ref())?;
    file.sync_all()?;
    fs::rename(&temporary, path)
}

fn unix_time() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Saves the show and the current look in the background, on its own thread.
pub struct Autosave {
    inner: Arc<Inner>,
}

struct Inner {
    store: Store,
    engine: Weak<Engine>,
    written: Mutex<Written>,
}

struct Written {
    show: Arc<Show>,
    saved: Option<Saved>,
    error: Option<String>,
    /// When a copy was last put aside. A start has just made one.
    aside: Instant,
}

impl Autosave {
    /// `on_disk` is the show as loaded, so it is not written again until it changes.
    pub fn start(store: Store, engine: &Arc<Engine>, on_disk: Arc<Show>) -> io::Result<Self> {
        let written = Mutex::new(Written { show: on_disk, saved: None, error: None, aside: Instant::now() });
        let inner = Arc::new(Inner { store, engine: Arc::downgrade(engine), written });
        std::thread::Builder::new().name("autosave".into()).spawn({
            let inner = Arc::downgrade(&inner);
            move || {
                while let Some(inner) = inner.upgrade() {
                    let _ = inner.save();
                    drop(inner);
                    std::thread::sleep(Duration::from_secs(1));
                }
            }
        })?;
        Ok(Self { inner })
    }

    /// Saves now, for use before quitting.
    pub fn save_now(&self) {
        let _ = self.inner.save();
    }

    pub fn save_now_checked(&self) -> Result<(), String> {
        self.inner.save()
    }

    /// Why the last save failed, if it did.
    pub fn error(&self) -> Option<String> {
        self.inner.written.lock().unwrap_or_else(|e| e.into_inner()).error.clone()
    }
}

impl Inner {
    fn save(&self) -> Result<(), String> {
        let mut written = self.written.lock().unwrap_or_else(|e| e.into_inner());
        let result = (|| {
            let engine = self.engine.upgrade().ok_or("The lighting engine stopped")?;
            let (show, saved) = match engine.recovery_snapshot() {
                Ok(snapshot) => snapshot,
                Err(e) => {
                    // The show is still saved: on the next start a state that does not match it just stays held.
                    let show = engine.show();
                    if !Arc::ptr_eq(&show, &written.show) {
                        self.store.save_show(&show).map_err(|e| e.to_string())?;
                        written.show = show;
                    }
                    return Err(e);
                }
            };
            // Write the held marker first on replacement. A crash between writes either leaves
            // output held or a patch mismatch; an old show's look cannot be applied to a new patch.
            if written.saved.as_ref() != Some(&saved) {
                self.store.save_state(&saved).map_err(|e| e.to_string())?;
                written.saved = Some(saved);
            }
            if !Arc::ptr_eq(&show, &written.show) {
                // The show as it was before this round of changes, to go back to (File > Earlier Versions). Failing at
                // that must not keep the show itself from being saved.
                // Not when another show has just come in: that made its copy itself, and the files are the new show's now.
                if written.aside.elapsed() >= ASIDE_EVERY {
                    if crate::versions::same_things(&written.show, &show) {
                        let _ = self.store.back_up(&written.show);
                    }
                    written.aside = Instant::now();
                }
                self.store.save_show(&show).map_err(|e| e.to_string())?;
                written.show = show;
            }
            Ok(())
        })().map_err(|e: String| format!("Could not save: {e}"));
        written.error = result.as_ref().err().cloned();
        result
    }

}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("houselights-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    fn named(name: &str) -> Show {
        Show { name: name.into(), ..Default::default() }
    }

    #[test]
    fn starts_empty_then_remembers() {
        let store = Store::new(folder("remember"));
        let first = store.load();
        assert!(first.notice.is_none() && first.saved.is_none());
        store.save_show(&named("Sunday")).unwrap();
        assert_eq!(store.load().show.name, "Sunday");
    }

    #[test]
    fn recovery_state_left_by_another_show_is_not_restored() {
        let store = Store::new(folder("other-show"));
        let mut saved = Saved::default();
        saved.look.insert("old-light".into(), [("Dimmer".into(), 200)].into());
        store.save_state(&saved).unwrap();
        store.save_show(&named("New show")).unwrap();
        assert!(store.load().saved.is_none());
        // The show's own state is kept.
        let show = Show { fixtures: vec![crate::show::Fixture { id: "old-light".into(), name: "Old".into(), profile: "generic-dimmer".into(), address: 1, ..Default::default() }], ..named("Same") };
        saved.patch = Some(Saved::patch_for(&show));
        saved.held = false;
        store.save_state(&saved).unwrap();
        store.save_show(&show).unwrap();
        assert!(store.load().saved.is_some_and(|s| s.look.contains_key("old-light")));
    }

    #[test]
    fn a_damaged_show_falls_back_to_the_last_good_one_and_is_kept() {
        let folder = folder("damaged");
        let store = Store::new(folder.clone());
        store.save_show(&named("Good")).unwrap();
        store.load();
        fs::write(folder.join("show.json"), "{\"name\": \"half a fi").unwrap();
        let loaded = store.load();
        assert_eq!(loaded.show.name, "Good");
        assert!(loaded.notice.unwrap().contains("last good"));
        let kept = fs::read_dir(&folder).unwrap().any(|f| f.unwrap().file_name().to_string_lossy().contains("damaged"));
        assert!(kept);
        // And it keeps working after that.
        assert_eq!(store.load().show.name, "Good");
    }

    #[test]
    fn keeps_a_limited_number_of_different_backups() {
        let folder = folder("backups");
        let store = Store::new(folder.clone());
        for i in 0..35 {
            store.back_up(&named(&i.to_string())).unwrap();
            store.back_up(&named(&i.to_string())).unwrap();
            std::thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(fs::read_dir(folder.join("backups")).unwrap().count(), 30);
    }
}
