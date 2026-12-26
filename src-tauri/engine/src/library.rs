//! The whole Open Fixture Library, searchable without internet.
//!
//! A copy is built into the app. A newer one is downloaded now and then and used instead, but only
//! once it has proved readable. Shows keep their own copy of every device type they use, so a new
//! library never changes lights that already work.

use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

use serde::Serialize;

use crate::ofl::{self, Light};
use crate::profile::Profile;

/// The library's official "download all" file.
const ADDRESS: &str = "https://open-fixture-library.org/download.ofl";
const BUILT_IN: &[u8] = include_bytes!("../assets/open-fixture-library.zip");
const CHECK_EVERY: Duration = Duration::from_secs(7 * 24 * 60 * 60);
/// Limits on what a download may contain. The real one is about 3 MB with 800 files.
const MAX_DOWNLOAD: u64 = 60_000_000;
const MAX_FILES: usize = 20_000;
const MAX_FILE: u64 = 5_000_000;

pub struct Library {
    /// Day it was made, such as "2026-12-20".
    pub date: String,
    pub lights: Vec<Light>,
    /// Files that could not be read.
    pub skipped: Vec<String>,
}

/// What the UI needs to search.
#[derive(Serialize)]
pub struct Index {
    date: String,
    lights: Vec<IndexLight>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct IndexLight {
    manufacturer: String,
    name: String,
    short_name: String,
    modes: Vec<IndexMode>,
}

#[derive(Serialize)]
struct IndexMode {
    /// Id of the device type.
    id: String,
    name: String,
    channels: usize,
}

impl Library {
    pub fn read(zip: &[u8]) -> Result<Self, String> {
        let unreadable = |e: zip::result::ZipError| format!("The fixture library could not be read: {e}");
        let mut zip = zip::ZipArchive::new(Cursor::new(zip)).map_err(unreadable)?;
        if zip.len() > MAX_FILES {
            return Err("The fixture library has far more files than expected".into());
        }
        let mut date = String::new();
        let mut makers = serde_json::Value::Null;
        let mut files = vec![];
        for i in 0..zip.len() {
            let file = zip.by_index(i).map_err(unreadable)?;
            let name = file.name().map_err(unreadable)?.to_string();
            if !name.ends_with(".json") {
                continue;
            }
            if let Some(day) = file.last_modified() {
                date = date.max(format!("{}-{:02}-{:02}", day.year(), day.month(), day.day()));
            }
            let mut text = String::new();
            if file.take(MAX_FILE).read_to_string(&mut text).is_err() {
                return Err(format!("The fixture library is damaged at {name}"));
            }
            if name == "manufacturers.json" {
                makers = serde_json::from_str(&text).unwrap_or_default();
            } else {
                files.push((name, text));
            }
        }

        let mut library = Self { date, lights: vec![], skipped: vec![] };
        for (name, text) in files {
            match ofl::read(&text, |key| makers[key]["name"].as_str().map(String::from)) {
                Ok(light) => library.lights.push(light),
                Err(e) => library.skipped.push(format!("{name}: {e}")),
            }
        }
        library.lights.sort_by_cached_key(|l| (l.manufacturer.to_lowercase(), l.name.to_lowercase()));
        Ok(library)
    }

    pub fn profile(&self, id: &str) -> Option<&Profile> {
        self.lights.iter().flat_map(|l| &l.modes).map(|(_, profile)| profile).find(|p| p.id == id)
    }

    pub fn index(&self) -> Index {
        let mode = |(name, p): &(String, Profile)| IndexMode { id: p.id.clone(), name: name.clone(), channels: p.channels.len() };
        let light = |l: &Light| IndexLight {
            manufacturer: l.manufacturer.clone(),
            name: l.name.clone(),
            short_name: l.short_name.clone(),
            modes: l.modes.iter().map(mode).collect(),
        };
        Index { date: self.date.clone(), lights: self.lights.iter().map(light).collect() }
    }
}

/// Finds the newest copy on this Mac, and fetches newer ones.
pub struct LibraryStore {
    file: PathBuf,
    current: Mutex<Option<Arc<Library>>>,
    /// Held during a download, so that two never run at once.
    updating: Mutex<()>,
}

impl LibraryStore {
    pub fn new(folder: &Path) -> Self {
        Self { file: folder.join("open-fixture-library.zip"), current: Mutex::default(), updating: Mutex::default() }
    }

    /// Read on first use, which takes a moment.
    pub fn get(&self) -> Result<Arc<Library>, String> {
        let mut current = self.current.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(library) = &*current {
            return Ok(library.clone());
        }
        let built_in = Library::read(BUILT_IN)?;
        // After an app update, the built-in copy can be the newer one.
        let downloaded = fs::read(&self.file).ok().and_then(|zip| Library::read(&zip).ok());
        let newest = downloaded.filter(|d| d.date >= built_in.date).unwrap_or(built_in);
        Ok(current.insert(Arc::new(newest)).clone())
    }

    /// A week has passed since the last download, or there never was one.
    pub fn is_due(&self) -> bool {
        let age = |time: SystemTime| time.elapsed().unwrap_or_default();
        fs::metadata(&self.file).and_then(|m| m.modified()).map_or(true, |time| age(time) > CHECK_EVERY)
    }

    /// Downloads the latest library. On any problem the present one stays in use.
    pub fn update(&self) -> Result<Arc<Library>, String> {
        let _one_at_a_time = self.updating.lock().unwrap_or_else(PoisonError::into_inner);
        let partial = self.file.with_extension("download");
        let result = download(&partial).and_then(|()| self.accept(&partial));
        let _ = fs::remove_file(&partial);
        result
    }

    /// Switches to a downloaded file, if it holds up.
    fn accept(&self, downloaded: &Path) -> Result<Arc<Library>, String> {
        let zip = fs::read(downloaded).map_err(|e| format!("The download could not be read: {e}"))?;
        let library = Library::read(&zip)?;
        // Guards against a site that is half broken and serves only part of the library.
        let (new, old) = (library.lights.len(), self.get()?.lights.len());
        if new * 10 < old * 9 {
            return Err(format!("The download has only {new} lights instead of {old}, so it was not used"));
        }
        fs::rename(downloaded, &self.file).map_err(|e| format!("The fixture library could not be saved: {e}"))?;
        let library = Arc::new(library);
        *self.current.lock().unwrap_or_else(PoisonError::into_inner) = Some(library.clone());
        Ok(library)
    }
}

/// With the `curl` that is part of macOS, which follows the Mac's certificates and proxy settings.
fn download(to: &Path) -> Result<(), String> {
    if let Some(folder) = to.parent() {
        fs::create_dir_all(folder).map_err(|e| format!("The fixture library could not be saved: {e}"))?;
    }
    let result = Command::new("/usr/bin/curl")
        .args(["--fail", "--silent", "--show-error", "--location", "--proto", "=https", "--max-time", "180"])
        .args(["--user-agent", "HouseLights", "--max-filesize", &MAX_DOWNLOAD.to_string(), "--output"])
        .arg(to)
        .arg(ADDRESS)
        .output()
        .map_err(|e| format!("The download could not start: {e}"))?;
    if result.status.success() {
        return Ok(());
    }
    let reason = String::from_utf8_lossy(&result.stderr);
    Err(format!("The fixture library could not be downloaded. {}", reason.trim()))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn built_in() -> Library {
        Library::read(BUILT_IN).unwrap()
    }

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("houselights-library-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn reads_the_whole_library() {
        let library = built_in();
        for skipped in &library.skipped {
            println!("skipped {skipped}");
        }
        assert!(library.lights.len() > 640, "only {} lights", library.lights.len());
        assert!(library.skipped.len() < 10);
        assert!(library.date.starts_with("20"));
        let ids: std::collections::HashSet<_> = library.lights.iter().flat_map(|l| &l.modes).map(|(_, p)| &p.id).collect();
        let modes: usize = library.lights.iter().map(|l| l.modes.len()).sum();
        println!("{} lights, {modes} modes, {} ids", library.lights.len(), ids.len());
        assert_eq!(ids.len(), modes, "two modes share an id");
    }

    #[test]
    fn a_bad_download_is_refused() {
        let folder = folder("bad");
        let store = LibraryStore::new(&folder);
        let before = store.get().unwrap();
        let file = folder.join("x.download");
        fs::write(&file, b"<html>Sorry, we are down</html>").unwrap();
        assert!(store.accept(&file).is_err());
        fs::write(&file, &BUILT_IN[..BUILT_IN.len() / 2]).unwrap();
        assert!(store.accept(&file).is_err());
        assert!(Arc::ptr_eq(&before, &store.get().unwrap()));
        assert!(store.is_due());
    }

    #[test]
    fn a_good_download_is_kept() {
        let folder = folder("good");
        let store = LibraryStore::new(&folder);
        let file = folder.join("x.download");
        fs::write(&file, BUILT_IN).unwrap();
        store.accept(&file).unwrap();
        assert!(!store.is_due());
        assert!(LibraryStore::new(&folder).get().unwrap().lights.len() > 640);
    }
}
