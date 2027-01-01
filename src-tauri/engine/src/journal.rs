//! The service log: one plain text file a day (`2026-12-27.log`) of what happened, to read after a service. Incoming
//! messages (ProPresenter, panels, phones, OSC), presses on the Mac, the DMX interface coming and going, shows opened,
//! and LightUsher starting and quitting, each with the time.
//!
//! Writing never holds anything up: lines go to a writer thread through a bounded queue, and a line that finds the
//! queue full is dropped (the DMX thread calls `note` too). Lines that repeat fast, such as a master slider being
//! dragged, are folded into the last one of the run. Files older than 60 days are removed; a day stops at 20 MB.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{sync_channel, Receiver, RecvTimeoutError, SyncSender};
use std::sync::OnceLock;
use std::time::Duration;

use crate::show::{Action, Show, Target};

const KEEP_DAYS: i64 = 60;
const DAY_LIMIT: u64 = 20 * 1024 * 1024;
/// A run of lines with the same fold key is written as its last line once it has been quiet this long.
const FOLD_QUIET: Duration = Duration::from_millis(800);

enum Line {
    Text { at: chrono::DateTime<chrono::Local>, text: String, fold: Option<String> },
    Started(crate::started::Start),
    Flush(SyncSender<()>),
}

static QUEUE: OnceLock<SyncSender<Line>> = OnceLock::new();

/// Starts writing to `folder` (made if needed). Only the first call counts; before it, notes go nowhere.
pub fn start(folder: PathBuf) {
    let (sender, receiver) = sync_channel(4096);
    if QUEUE.set(sender).is_err() {
        return;
    }
    let _ = std::thread::Builder::new().name("journal".into()).spawn(move || write(&folder, &receiver));
}

/// Adds a line, now. Never blocks.
pub fn note(text: impl Into<String>) {
    send(text.into(), None);
}

/// Adds a line that replaces the previous one while lines with the same `fold` keep coming (a slider dragged).
pub fn note_folded(text: impl Into<String>, fold: impl Into<String>) {
    send(text.into(), Some(fold.into()));
}

/// Adds a scene to the day's list of what was started (see [`crate::started`]). Never blocks.
pub(crate) fn started(start: crate::started::Start) {
    if let Some(queue) = QUEUE.get() {
        let _ = queue.try_send(Line::Started(start));
    }
}

fn send(text: String, fold: Option<String>) {
    if let Some(queue) = QUEUE.get() {
        let _ = queue.try_send(Line::Text { at: chrono::Local::now(), text, fold });
    }
}

/// Waits (at most `limit`) until every line so far is on disk: before quitting.
pub fn flush(limit: Duration) {
    let Some(queue) = QUEUE.get() else { return };
    let (done, wait) = sync_channel(1);
    if queue.try_send(Line::Flush(done)).is_ok() {
        let _ = wait.recv_timeout(limit);
    }
}

/// Today's file (it may not exist yet).
pub fn today(folder: &Path) -> PathBuf {
    folder.join(format!("{}.log", chrono::Local::now().format("%Y-%m-%d")))
}

fn write(folder: &Path, lines: &Receiver<Line>) {
    let _ = fs::create_dir_all(folder);
    tidy(folder);
    let mut held: Option<(chrono::DateTime<chrono::Local>, String, String)> = None;
    loop {
        let next = if held.is_some() { lines.recv_timeout(FOLD_QUIET) } else { lines.recv().map_err(|_| RecvTimeoutError::Disconnected) };
        match next {
            Ok(Line::Text { at, text, fold: Some(fold) }) => {
                if held.as_ref().is_some_and(|(_, _, key)| *key != fold) {
                    let (at, text, _) = held.take().unwrap();
                    append(folder, at, &text);
                }
                held = Some((at, text, fold));
            }
            Ok(Line::Text { at, text, fold: None }) => {
                if let Some((at, text, _)) = held.take() {
                    append(folder, at, &text);
                }
                append(folder, at, &text);
            }
            Ok(Line::Started(start)) => crate::started::append(folder, &start),
            Ok(Line::Flush(done)) => {
                if let Some((at, text, _)) = held.take() {
                    append(folder, at, &text);
                }
                let _ = done.try_send(());
            }
            Err(RecvTimeoutError::Timeout) => {
                if let Some((at, text, _)) = held.take() {
                    append(folder, at, &text);
                }
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn append(folder: &Path, at: chrono::DateTime<chrono::Local>, text: &str) {
    let path = folder.join(format!("{}.log", at.format("%Y-%m-%d")));
    if fs::metadata(&path).is_ok_and(|m| m.len() >= DAY_LIMIT) {
        return;
    }
    // One line each, whatever the text holds.
    let text: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(file, "{}  {text}", at.format("%H:%M:%S"));
    }
}

/// Removes day files older than KEEP_DAYS.
fn tidy(folder: &Path) {
    let Ok(entries) = fs::read_dir(folder) else { return };
    let oldest = chrono::Local::now().date_naive() - chrono::Duration::days(KEEP_DAYS);
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(day) = name.strip_suffix(".log").or_else(|| name.strip_suffix(crate::started::ENDING)).and_then(|d| chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()) else { continue };
        if day < oldest {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// An action in words, with the show's names: "Start WORSHIP", "GO", "Master 80%".
pub fn words(action: &Action, show: &Show) -> String {
    let scene = |id: &str| show.scenes.iter().find(|s| s.id == id).map_or_else(|| id.to_owned(), |s| s.name.clone());
    let target = |t: &Target| match t {
        Target::All => "all lights".to_owned(),
        Target::House => "House lights".to_owned(),
        Target::Group(id) => show.groups.iter().find(|g| g.id == *id).map_or_else(|| id.clone(), |g| g.name.clone()),
        Target::Fixture(id) => show.fixtures.iter().find(|f| f.id == *id).map_or_else(|| id.clone(), |f| f.name.clone()),
    };
    match action {
        Action::FireScene { scene: id, .. } => format!("Start {}", scene(id)),
        Action::ReleaseScene { scene: id, .. } => format!("Stop {}", scene(id)),
        Action::ToggleScene { scene: id, .. } => format!("Switch {}", scene(id)),
        Action::Go => "GO".into(),
        Action::Back | Action::BackFrom { .. } => "Back".into(),
        Action::GoToCue { cue } => {
            let name = show.cues.iter().position(|c| c.id == *cue).map(|i| {
                let c = &show.cues[i];
                if c.name.trim().is_empty() { format!("cue {}", i + 1) } else { c.name.clone() }
            });
            format!("Go to {}", name.unwrap_or_else(|| cue.clone()))
        }
        Action::StopCues => "Stop auto".into(),
        Action::LookBefore => "Look before".into(),
        Action::SafeLook => "Safe look".into(),
        Action::RunMacro { r#macro } | Action::StopMacro { r#macro } => {
            let name = show.macros.iter().find(|m| m.id == *r#macro).map_or(r#macro, |m| &m.name);
            format!("{} {name}", if matches!(action, Action::StopMacro { .. }) { "Stop macro" } else { "Macro" })
        }
        Action::SetMaster { level: Some(level), .. } => format!("Master {}%", (level.clamp(0.0, 1.0) * 100.0).round()),
        Action::SetMaster { level: None, .. } => "Master".into(),
        Action::Blackout { on: Some(true) } => "Blackout on".into(),
        Action::Blackout { on: Some(false) } => "Blackout off".into(),
        Action::Blackout { on: None } => "Blackout (switch)".into(),
        Action::Panic => "PANIC".into(),
        Action::SetIntensity { target: t, level, .. } => match level {
            Some(level) => format!("{} to {}%", target(t), (level.clamp(0.0, 1.0) * 100.0).round()),
            None => format!("{} brightness", target(t)),
        },
        Action::MoveFader { fader, level } => {
            let name = if fader == crate::show::STAGE { "Stage lights".to_owned() } else { target(&Target::Group(fader.clone())) };
            match level {
                Some(level) => format!("{name} fader {}%", (level.clamp(0.0, 1.0) * 100.0).round()),
                None => format!("{name} fader"),
            }
        }
        Action::SetColor { target: t, color, .. } => format!("{} to {color}", target(t)),
        Action::TapTempo => "Tap".into(),
        Action::SetTempo { bpm } => format!("Tempo {bpm}"),
    }
}

/// Folds a run of the same slider (master, a light's brightness), so dragging it writes one line.
pub fn fold_key(action: &Action) -> Option<String> {
    match action {
        Action::SetMaster { .. } => Some("master".into()),
        Action::SetIntensity { target, .. } => Some(format!("intensity {target:?}")),
        Action::MoveFader { fader, .. } => Some(format!("fader {fader}")),
        Action::SetColor { .. } => Some("color".into()),
        _ => None,
    }
}

/// The same for all that one message does, when it is nothing but that.
pub fn fold_keys(actions: &[Action]) -> Option<String> {
    let keys: Option<Vec<String>> = actions.iter().map(fold_key).collect();
    keys.filter(|k| !k.is_empty()).map(|k| k.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_a_day_file_folding_slider_runs() {
        let folder = std::env::temp_dir().join(format!("houselights-journal-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        // An old day goes; another file stays.
        fs::write(folder.join("2020-01-01.log"), "old").unwrap();
        fs::write(folder.join("notes.txt"), "mine").unwrap();
        let (sender, receiver) = sync_channel(64);
        let thread = std::thread::spawn({
            let folder = folder.clone();
            move || write(&folder, &receiver)
        });
        let at = chrono::Local::now();
        let text = |text: &str, fold: Option<&str>| Line::Text { at, text: text.into(), fold: fold.map(Into::into) };
        sender.send(text("Mac: Start WORSHIP", None)).unwrap();
        for level in [10, 40, 80] {
            sender.send(text(&format!("Mac: Master {level}%"), Some("Mac master"))).unwrap();
        }
        sender.send(text("Panel Lobby: PANIC\nnext", None)).unwrap();
        let (done, wait) = sync_channel(1);
        sender.send(Line::Flush(done)).unwrap();
        wait.recv_timeout(Duration::from_secs(5)).unwrap();
        drop(sender);
        thread.join().unwrap();
        let day = fs::read_to_string(folder.join(format!("{}.log", at.format("%Y-%m-%d")))).unwrap();
        let lines: Vec<_> = day.lines().map(|l| l.split_once("  ").unwrap().1).collect();
        assert_eq!(lines, ["Mac: Start WORSHIP", "Mac: Master 80%", "Panel Lobby: PANIC next"]);
        assert!(!folder.join("2020-01-01.log").exists() && folder.join("notes.txt").exists());
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn actions_in_the_shows_words() {
        let show = Show {
            scenes: vec![crate::show::Scene { id: "w".into(), name: "WORSHIP".into(), ..Default::default() }],
            ..Default::default()
        };
        assert_eq!(words(&Action::ToggleScene { scene: "w".into(), fade: None }, &show), "Switch WORSHIP");
        assert_eq!(words(&Action::SetMaster { level: Some(0.8), fade: 0.0 }, &show), "Master 80%");
        assert_eq!(words(&Action::Panic, &show), "PANIC");
    }
}
