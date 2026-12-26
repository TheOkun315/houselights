//! Earlier versions of the show: which copies are kept, what differs in them, and reading one back.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use chrono::{Local, NaiveDateTime, TimeZone};
use serde::Serialize;

use crate::show::Show;

/// The newest copies are all kept,
const NEWEST: usize = 30;
/// and of each day the last one, for this many days on which there was one: a day of many restarts must not push out
/// last week's show.
const DAYS: usize = 60;

/// How a copy's file is named, by the Mac's clock.
pub const NAMED: &str = "show %Y-%m-%d %H.%M.%S%.3f.json";

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Version {
    pub file: String,
    /// When it was put aside, in milliseconds since 1970.
    pub at: i64,
    pub name: String,
    /// A copy of the open show. Another show's copy opens as a show of its own.
    pub same_show: bool,
    pub changed: Changes,
}

/// What is different from the open show: how many were added, removed or changed since.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Changes {
    pub lights: usize,
    /// By name, as in the version where it has them, else as now.
    pub scenes: Vec<String>,
    pub presets: usize,
    pub effects: usize,
    pub cues: usize,
    pub macros: usize,
    /// Anything else: the stage plan, groups, device types, MIDI, panels, set times and so on.
    pub other: bool,
}

/// When a copy with this file name was made; `None` for any other file.
fn made_at(file: &str) -> Option<NaiveDateTime> {
    NaiveDateTime::parse_from_str(file, NAMED).ok()
}

/// The copies' file names in `folder`, newest first.
fn files(folder: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(folder) else { return vec![] };
    let mut files: Vec<String> = entries.filter_map(|e| e.ok()?.file_name().into_string().ok()).filter(|f| made_at(f).is_some()).collect();
    files.sort_by(|a, b| b.cmp(a));
    files
}

/// Which of the copies (newest first) are not worth keeping any more.
pub fn to_drop(files: &[String]) -> Vec<&String> {
    let mut days = BTreeSet::new();
    files
        .iter()
        .enumerate()
        .filter(|(i, file)| {
            // The first of a day in this order is that day's last.
            let last_of_day = made_at(file).is_some_and(|at| days.insert(at.date())) && days.len() <= DAYS;
            *i >= NEWEST && !last_of_day
        })
        .map(|(_, file)| file)
        .collect()
}

/// Tidies the folder with copies. Files of any other name are left alone.
pub fn thin(folder: &Path) {
    for old in to_drop(&files(folder)) {
        let _ = fs::remove_file(folder.join(old));
    }
}

fn count<T: PartialEq>(then: &[T], now: &[T], id: impl Fn(&T) -> &str) -> usize {
    let find = |list: &[T], wanted: &str| list.iter().position(|x| id(x) == wanted);
    let gone_or_changed = then.iter().filter(|t| find(now, id(t)).is_none_or(|i| now[i] != **t)).count();
    gone_or_changed + now.iter().filter(|n| find(then, id(n)).is_none()).count()
}

/// Whether both hold the same things in another order: the list was rearranged.
fn moved<T: PartialEq>(then: &[T], now: &[T], id: impl Fn(&T) -> &str) -> bool {
    then != now && count(then, now, id) == 0
}

pub fn changes(then: &Show, now: &Show) -> Changes {
    let scenes = then
        .scenes
        .iter()
        .filter(|t| now.scenes.iter().find(|n| n.id == t.id) != Some(t))
        .chain(now.scenes.iter().filter(|n| !then.scenes.iter().any(|t| t.id == n.id)))
        .map(|s| s.name.clone())
        .collect();
    let rest = |s: &Show| Show { fixtures: vec![], scenes: vec![], presets: vec![], effects: vec![], cues: vec![], macros: vec![], web: Default::default(), ..s.clone() };
    Changes {
        lights: count(&then.fixtures, &now.fixtures, |x| &x.id),
        scenes,
        presets: count(&then.presets, &now.presets, |x| &x.id),
        effects: count(&then.effects, &now.effects, |x| &x.id),
        cues: count(&then.cues, &now.cues, |x| &x.id).max(usize::from(moved(&then.cues, &now.cues, |x| &x.id))),
        macros: count(&then.macros, &now.macros, |x| &x.id),
        other: rest(then) != rest(now)
            || moved(&then.scenes, &now.scenes, |x| &x.id)
            || moved(&then.fixtures, &now.fixtures, |x| &x.id)
            || moved(&then.presets, &now.presets, |x| &x.id)
            || moved(&then.effects, &now.effects, |x| &x.id)
            || moved(&then.macros, &now.macros, |x| &x.id),
    }
}

/// A copy as it lies in the folder.
pub struct Copy {
    pub show: Show,
    /// The show file it was a copy of; `Some(None)`: the show had none yet. `None`: made before 0.34.1, which did not say.
    pub of: Option<Option<PathBuf>>,
}

impl Copy {
    /// Whether it is a copy of the open show. The file says so: "Easter", made from "Christmas" with Save As, has its
    /// lights and even its name inside, and going back must not put Christmas into Easter's file.
    pub fn is_of(&self, now: &Show, file: Option<&Path>) -> bool {
        match &self.of {
            Some(Some(of)) => Some(of.as_path()) == file,
            Some(None) | None => self.show.name == now.name && same_things(&self.show, now),
        }
    }

    /// What people call it: its file's name, as in the title bar.
    fn name(&self) -> String {
        let file = self.of.iter().flatten().next().and_then(|p| p.file_stem());
        file.map_or_else(|| self.show.name.clone(), |f| f.to_string_lossy().into_owned())
    }
}

/// At least one light or scene in common, unless either has none.
pub fn same_things(a: &Show, b: &Show) -> bool {
    let empty = |s: &Show| s.fixtures.is_empty() && s.scenes.is_empty();
    empty(a) || empty(b) || a.fixtures.iter().any(|x| b.fixtures.iter().any(|y| x.id == y.id)) || a.scenes.iter().any(|x| b.scenes.iter().any(|y| x.id == y.id))
}

/// The text of a copy: a show file that also says which file it was.
pub fn copy_of(show: &Show, file: Option<&Path>) -> String {
    let of = serde_json::to_string(&file).unwrap_or_else(|_| "null".into());
    show.to_json().replacen('{', &format!("{{\n  \"copyOf\": {of},"), 1)
}

/// The newest copy in the folder.
pub fn newest(folder: &Path) -> Option<Copy> {
    files(folder).first().and_then(|file| read(folder, file).ok())
}

/// The copies in `folder` that differ from the open show and from each other, newest first. Its phone remote settings do
/// not count: they are never brought back.
pub fn list(folder: &Path, now: &Show, open_file: Option<&Path>) -> Vec<Version> {
    let mut last = (now.clone(), true);
    let mut found = vec![];
    for file in files(folder) {
        let Ok(mut copy) = read(folder, &file) else { continue };
        copy.show.web = now.web.clone();
        let same_show = copy.is_of(now, open_file);
        if (copy.show == last.0 && same_show == last.1) || (same_show && copy.show == *now) {
            continue;
        }
        let Some(at) = made_at(&file).and_then(|at| Local.from_local_datetime(&at).earliest()) else { continue };
        found.push(Version {
            file,
            at: at.timestamp_millis(),
            name: copy.name(),
            same_show,
            changed: changes(&copy.show, now),
        });
        last = (copy.show, same_show);
    }
    found
}

/// One of the copies.
pub fn read(folder: &Path, file: &str) -> Result<Copy, String> {
    // Only a copy's own name, never a path to something else.
    if made_at(file).is_none() || file.contains(['/', '\\']) {
        return Err("That is not an earlier version".into());
    }
    let text = fs::read_to_string(folder.join(file)).map_err(|e| format!("Could not open {file}: {e}"))?;
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Mark {
        #[serde(default, deserialize_with = "given")]
        copy_of: Option<Option<PathBuf>>,
    }
    // `null` (no file yet) is not the same as not saying.
    fn given<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Option<Option<PathBuf>>, D::Error> {
        serde::Deserialize::deserialize(from).map(Some)
    }
    Ok(Copy { show: Show::parse(&text)?, of: serde_json::from_str::<Mark>(&text).ok().and_then(|m| m.copy_of) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::show::{Cue, Fixture, Scene, WebSettings};

    fn show(scenes: &[(&str, &str)]) -> Show {
        Show {
            name: "Service".into(),
            fixtures: vec![Fixture { id: "f".into(), name: "Front".into(), profile: "generic-dimmer".into(), address: 1, ..Default::default() }],
            scenes: scenes.iter().map(|(id, name)| Scene { id: (*id).into(), name: (*name).into(), ..Default::default() }).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn a_busy_day_does_not_push_out_last_week() {
        let mut names: Vec<String> = (0..50).map(|i| format!("show 2026-12-24 10.{i:02}.00.000.json")).collect();
        names.extend((1..=20).flat_map(|d| [format!("show 2026-12-{d:02} 09.00.00.000.json"), format!("show 2026-12-{d:02} 21.00.00.000.json")]));
        names.sort_by(|a, b| b.cmp(a));
        let dropped = to_drop(&names);
        let kept: Vec<&String> = names.iter().filter(|n| !dropped.contains(n)).collect();
        assert_eq!(kept.len(), 30 + 20);
        assert!(kept.iter().filter(|n| n.contains("2026-12-24")).count() == 30);
        assert!(kept.iter().filter(|n| !n.contains("2026-12-24")).all(|n| n.contains("21.00")), "the last of each day");
        // Many years of services: a bounded number.
        let years: Vec<String> = (0..500).rev().map(|i| (chrono::NaiveDate::from_ymd_opt(2026, 1, 1).unwrap() + chrono::Days::new(i)).format("show %Y-%m-%d 10.00.00.000.json").to_string()).collect();
        assert_eq!(years.len() - to_drop(&years).len(), DAYS);
    }

    #[test]
    fn lists_what_differs_and_reads_one_back() {
        let folder = std::env::temp_dir().join(format!("houselights-test-{}-versions", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        let put = |file: &str, s: &Show| fs::write(folder.join(file), s.to_json()).unwrap();
        let first = show(&[("w", "WORSHIP"), ("s", "SERMON")]);
        let mut second = first.clone();
        second.scenes[0].fade = 9.0;
        second.cues.push(Cue { id: "c".into(), name: "Start".into(), scene: "w".into(), ..Default::default() });
        let mut now = second.clone();
        now.scenes.remove(1);
        now.scenes.push(Scene { id: "p".into(), name: "PRAYER".into(), ..Default::default() });
        now.web = WebSettings { pin: "2468".into(), ..Default::default() };
        let mut other = show(&[]);
        other.name = "Christmas".into();
        put("show 2026-12-20 10.00.00.000.json", &first);
        put("show 2026-12-20 10.05.00.000.json", &first);
        put("show 2026-12-21 10.00.00.000.json", &second);
        put("show 2026-12-22 10.00.00.000.json", &other);
        // The same as now, but for the PIN.
        put("show 2026-12-23 10.00.00.000.json", &Show { web: WebSettings::default(), ..now.clone() });
        fs::write(folder.join("show 2026-12-23 11.00.00.000.json"), "{ half").unwrap();
        fs::write(folder.join("notes.json"), "{}").unwrap();

        let found = list(&folder, &now, None);
        assert_eq!(found.iter().map(|v| (v.file.as_str(), v.same_show)).collect::<Vec<_>>(), [
            ("show 2026-12-22 10.00.00.000.json", false),
            ("show 2026-12-21 10.00.00.000.json", true),
            ("show 2026-12-20 10.05.00.000.json", true),
        ]);
        assert_eq!(found[1].changed, Changes { scenes: vec!["SERMON".into(), "PRAYER".into()], ..Default::default() });
        assert_eq!(found[2].changed.scenes, ["WORSHIP", "SERMON", "PRAYER"]);
        assert_eq!(found[2].changed.cues, 1);
        assert!(found[0].changed.other, "another name");
        assert_eq!(read(&folder, &found[2].file).unwrap().show.scenes.len(), 2);
        for bad in ["notes.json", "../show.json", "../show 2026-12-20 10.00.00.000.json", "/etc/passwd"] {
            assert!(read(&folder, bad).is_err(), "{bad}");
        }
        thin(&folder);
        assert!(folder.join("notes.json").exists());
        let _ = fs::remove_dir_all(&folder);
    }

    /// What the window would list for a real folder, which is only read:
    /// `DATA="$HOME/Library/Application Support/com.houselights.desktop" cargo test --lib a_real_folder -- --ignored --nocapture`
    #[test]
    #[ignore = "needs DATA, a data folder"]
    fn a_real_folder() {
        let data = std::path::PathBuf::from(std::env::var("DATA").expect("DATA=…"));
        let now = Show::parse(&fs::read_to_string(data.join("show.json")).unwrap()).unwrap();
        let started = std::time::Instant::now();
        let store = crate::store::Store::new(data.clone());
        let found = list(&store.backups(), &now, store.file().as_deref());
        eprintln!("{} versions in {:?}", found.len(), started.elapsed());
        println!("VERSIONS {}", serde_json::to_string(&found).unwrap());
    }

    /// "Easter" was made from "Christmas" with Save As: the same name inside, the same lights.
    #[test]
    fn a_copy_belongs_to_its_file() {
        let folder = std::env::temp_dir().join(format!("houselights-test-{}-copy-of", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        let store = crate::store::Store::new(folder.clone());
        let opened = |path: Option<&str>| fs::write(folder.join("files.json"), serde_json::json!({ "path": path, "recent": [] }).to_string()).unwrap();
        let count = || files(&store.backups()).len();
        let put = |s: &Show| {
            std::thread::sleep(std::time::Duration::from_millis(3));
            store.back_up(s).unwrap();
        };
        let christmas = show(&[("w", "WORSHIP")]);
        put(&christmas);
        opened(Some("/shows/Christmas \"26\".json"));
        put(&christmas);
        put(&christmas);
        assert_eq!(count(), 2, "again only because it has a file now");
        opened(Some("/shows/Easter.json"));
        put(&christmas);
        let mut easter = christmas.clone();
        easter.scenes[0].fade = 7.0;
        put(&easter);
        assert_eq!(count(), 4);
        easter.scenes[0].fade = 8.0;

        let seen = |file: &str| list(&store.backups(), &easter, Some(Path::new(file))).into_iter().map(|v| (v.name, v.same_show)).collect::<Vec<_>>();
        let own = |name: &str, same| (name.to_owned(), same);
        // Newest first: two of Easter's own, Christmas, and the one from before there was any file.
        assert_eq!(seen("/shows/Easter.json"), [own("Easter", true), own("Easter", true), own("Christmas \"26\"", false), own("Service", true)]);
        assert_eq!(seen("/shows/Christmas \"26\".json"), [own("Easter", false), own("Easter", false), own("Christmas \"26\"", true)]);
        // A copy still opens as a show file.
        let text = fs::read_to_string(store.backups().join(&files(&store.backups())[0])).unwrap();
        assert!(Show::looks_like_show(&text).is_ok() && Show::parse(&text).unwrap().scenes[0].fade == 7.0, "{text}");
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_rearranged_list_counts_as_a_change() {
        let mut a = show(&[("w", "W")]);
        a.cues = ["a", "b"].map(|id| Cue { id: id.into(), scene: "w".into(), ..Default::default() }).into();
        let mut b = a.clone();
        b.cues.reverse();
        assert_eq!(changes(&a, &b), Changes { cues: 1, ..Default::default() });
    }
}
