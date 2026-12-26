//! What a service used: every scene somebody started (or a set time, ProPresenter, a cue), with its time, one small file a
//! day beside the service log (`2026-12-27.scenes.jsonl`). **Cues from a past service…** makes a cue list of it, so that a
//! service once run by hand can be run with GO the next time. Written by the log's own thread, kept as long as the log.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;

use serde::{Deserialize, Serialize};

pub(crate) const ENDING: &str = ".scenes.jsonl";
/// Far more than any day has; a program gone wild must not fill the disk.
const DAY_LIMIT: u64 = 512 * 1024;
const DAYS: usize = 14;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Start {
    /// Seconds since 1970.
    pub at: i64,
    pub scene: String,
    /// The cue's name, or the scene's when it was started by itself.
    pub name: String,
}

impl Start {
    pub(crate) fn now(scene: &str, name: &str) -> Self {
        Self { at: chrono::Utc::now().timestamp(), scene: scene.into(), name: name.into() }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Day {
    /// `2026-12-27`
    pub date: String,
    pub starts: Vec<Start>,
}

fn date(at: i64) -> String {
    chrono::DateTime::from_timestamp(at, 0).unwrap_or_default().with_timezone(&chrono::Local).format("%Y-%m-%d").to_string()
}

pub(crate) fn append(folder: &Path, start: &Start) {
    let path = folder.join(date(start.at) + ENDING);
    if fs::metadata(&path).is_ok_and(|m| m.len() >= DAY_LIMIT) {
        return;
    }
    if let (Ok(mut file), Ok(line)) = (OpenOptions::new().create(true).append(true).open(&path), serde_json::to_string(start)) {
        let _ = writeln!(file, "{line}");
    }
}

/// The latest days that have any, the newest first. A line that cannot be read, such as one cut short, is left out.
pub fn days(folder: &Path) -> Vec<Day> {
    let mut dates: Vec<String> = fs::read_dir(folder).into_iter().flatten().flatten()
        .filter_map(|e| e.file_name().to_str()?.strip_suffix(ENDING).map(Into::into)).collect();
    dates.sort_unstable_by(|a, b| b.cmp(a));
    dates.into_iter()
        .filter_map(|date| {
            let text = fs::read(folder.join(format!("{date}{ENDING}"))).ok()?;
            let starts: Vec<Start> = String::from_utf8_lossy(&text).lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
            (!starts.is_empty()).then_some(Day { date, starts })
        })
        .take(DAYS)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_is_read_back_and_broken_lines_are_left_out() {
        let folder = std::env::temp_dir().join(format!("houselights-started-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        let start = |at, name: &str| Start { at, scene: name.to_lowercase(), name: name.into() };
        let (first, second, next) = (start(1_798_400_000, "Walk in"), start(1_798_400_300, "Worship"), start(1_798_600_000, "Talk"));
        for s in [&first, &second, &next] {
            append(&folder, s);
        }
        OpenOptions::new().append(true).open(folder.join(date(first.at) + ENDING)).unwrap().write_all(b"{\"at\":17").unwrap();
        fs::write(folder.join("2026-12-27.log"), "09:00:00  Mac: GO").unwrap();
        assert_eq!(days(&folder), [Day { date: date(next.at), starts: vec![next] }, Day { date: date(first.at), starts: vec![first, second] }]);
        fs::remove_dir_all(&folder).unwrap();
    }
}
