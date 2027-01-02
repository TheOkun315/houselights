//! A report for whoever helps from somewhere else (LightUsher > Save a Report…): one zip with the service logs, how
//! everything is connected, the show, and what macOS wrote if LightUsher ever crashed. It is only saved, never sent.
//!
//! Left out: the phone remote's PIN, Wi-Fi names, the words of messages, and the Mac user's name in paths.

use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use serde_json::Value;
use zip::write::SimpleFileOptions;

use crate::show::Show;

/// Days of service logs, newest first, and how much of the end of one.
const LOGS: usize = 14;
const LOG_LIMIT: u64 = 2 * 1024 * 1024;
const CRASHES: usize = 3;

const ABOUT: &str = "\
A report from LightUsher, for whoever helps to find out what went wrong.

report.json    the LightUsher and macOS versions, and how the lights, panels, phones and ProPresenter are connected
show.json      the show that is open
logs/          what happened in the last days LightUsher was used, with the time
crashes/       what macOS wrote if LightUsher ever crashed (not there if it did not)

Left out: the phone remote's PIN, Wi-Fi names and passwords, the words of messages and of the note for the
next volunteer, where the building is, and the name of the person logged in to the Mac. Still in it: the names used in the show, and addresses on the building's own network.
";

pub struct Report<'a> {
    /// The app's version, the Mac and so on: goes at the top of `report.json`.
    pub about: Value,
    /// The status the window gets.
    pub status: Value,
    pub show: &'a Show,
    pub logs: &'a Path,
    /// ~/Library/Logs/DiagnosticReports.
    pub crashes: &'a Path,
    pub home: &'a Path,
}

/// Writes the zip at `to`: beside it first, so that a full disk never leaves half a file there.
pub fn write(to: &Path, report: &Report) -> io::Result<()> {
    let mut part = to.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    let done = fill(&part, report).and_then(|()| fs::rename(&part, to));
    if done.is_err() {
        let _ = fs::remove_file(&part);
    }
    done
}

fn fill(file: &Path, report: &Report) -> io::Result<()> {
    let mut zip = zip::ZipWriter::new(File::create(file)?);
    let mut add = |name: &str, text: &str| -> io::Result<()> {
        zip.start_file(name, SimpleFileOptions::default()).map_err(io::Error::other)?;
        zip.write_all(text.as_bytes())
    };
    let home = report.home.to_string_lossy();
    add("Read me.txt", ABOUT)?;
    let mut status = report.status.clone();
    without_private(&mut status);
    let all = serde_json::json!({ "about": report.about, "status": status });
    add("report.json", &without_home(&serde_json::to_string_pretty(&all)?, &home))?;
    let mut show = report.show.clone();
    show.web.pin.clear();
    show.web.message_pin.clear();
    // Without a PIN it could not be on; report.json tells how it was.
    show.web.enabled = false;
    add("show.json", &without_home(&serde_json::to_string_pretty(&show)?, &home))?;
    for path in newest(report.logs, LOGS, |name| name.ends_with(".log")) {
        add(&format!("logs/{}", name_of(&path)), &without_notes(&without_home(&end_of(&path)?, &home)))?;
    }
    for path in newest(report.crashes, CRASHES, |name| (name.starts_with("LightUsher") || name.to_lowercase().starts_with("houselights")) && name.ends_with(".ips")) {
        add(&format!("crashes/{}", name_of(&path)), &without_home(&end_of(&path)?, &home))?;
    }
    zip.finish().map_err(io::Error::other)?.sync_all()
}

fn name_of(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

/// The last files by name (both kinds have the date in it), none when the folder is not there.
fn newest(folder: &Path, most: usize, wanted: impl Fn(&str) -> bool) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| wanted(&name_of(p))).collect();
    found.sort();
    found.drain(..found.len().saturating_sub(most));
    found
}

fn end_of(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let start = file.metadata()?.len().saturating_sub(LOG_LIMIT);
    file.seek(SeekFrom::Start(start))?;
    let mut bytes = Vec::new();
    file.take(LOG_LIMIT).read_to_end(&mut bytes)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn without_home(text: &str, home: &str) -> String {
    if home.len() < 2 { text.to_owned() } else { text.replace(home, "~") }
}

/// How the service log says that a note for the next volunteer was left, or is done with. The note follows, on the same line.
pub const NOTE_LEFT: &str = "Note for the next volunteer: ";
pub const NOTE_DONE: &str = "Note done: ";

fn without_notes(log: &str) -> String {
    let line = |line: &str| {
        let note = [NOTE_LEFT, NOTE_DONE].iter().find_map(|start| line.find(start).map(|at| at + start.len()));
        note.map_or(line.to_owned(), |end| format!("{}(left out)\n", &line[..end]))
    };
    log.split_inclusive('\n').map(line).collect()
}

/// Takes out Wi-Fi names, the words of messages and notes, and where the building is, wherever they are.
fn without_private(value: &mut Value) {
    match value {
        Value::Object(fields) => {
            for (key, value) in fields.iter_mut() {
                match key.as_str() {
                    "messages" | "here" => *value = Value::from(value.as_array().map_or(0, Vec::len)),
                    "handover" if !value.is_null() => *value = "(left out)".into(),
                    // Sunrise and sunset would tell where, too.
                    "place" | "sun" if value.is_object() || value.is_array() => *value = "(left out)".into(),
                    "network" | "ssid" | "pin" | "password" | "placeName" if value.as_str().is_some_and(|text| !text.is_empty()) => *value = "(left out)".into(),
                    _ => without_private(value),
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(without_private),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_report_has_what_helps_and_nothing_private() {
        let folder = std::env::temp_dir().join(format!("houselights-report-{}", std::process::id()));
        let home = folder.join("Users/somebody");
        let (logs, crashes) = (home.join("logs"), home.join("crashes"));
        fs::create_dir_all(&logs).unwrap();
        fs::create_dir_all(&crashes).unwrap();
        for day in 1..=20 {
            fs::write(logs.join(format!("2026-12-{day:02}.log")), format!("09:00:00  Show opened {}/show.json, day {day}\n", home.display())).unwrap();
        }
        fs::write(logs.join("2026-12-21.log"), [vec![b'x'; 3 * 1024 * 1024], format!("\n09:00:00  {NOTE_LEFT}Mind the mat\n09:00:01  {NOTE_DONE}Mind the mat\nthe end").into_bytes()].concat()).unwrap();
        fs::write(crashes.join("LightUsher-2026-12-20-090000.ips"), "crashed").unwrap();
        fs::write(crashes.join("Mail-2026-12-20-090000.ips"), "somebody else's").unwrap();
        let mut show = Show::default();
        show.web.enabled = true;
        show.web.pin = "86421357".into();
        show.web.message_pin = "70529".into();
        let status = serde_json::json!({
            "panels": [{ "name": "Lobby", "wifi": { "state": "on", "network": "Office Wi-Fi", "address": "10.0.0.9" } }],
            "messages": [{ "text": "Come to the nursery" }],
            "here": [{ "text": "Come to the nursery door" }],
            "handover": { "text": "The key is under the mat", "at": 1 },
            "building": { "place": { "north": 3345, "east": -11207 }, "placeName": "Salem, Oregon", "sun": [1798295400, 1798331220], "times": [{ "sun": "set" }] },
            "file": { "path": format!("{}/Documents/Service.json", home.display()) },
        });
        let to = folder.join("Report.zip");
        write(&to, &Report { about: serde_json::json!({ "version": "9" }), status, show: &show, logs: &logs, crashes: &crashes, home: &home }).unwrap();

        let mut zip = zip::ZipArchive::new(File::open(&to).unwrap()).unwrap();
        let names: Vec<String> = zip.file_names().map(|name| name.unwrap().into_owned()).collect();
        assert_eq!(names.iter().filter(|n| n.starts_with("logs/")).count(), LOGS);
        assert!(names.contains(&"logs/2026-12-21.log".into()) && !names.contains(&"logs/2026-12-01.log".into()));
        assert_eq!(names.iter().filter(|n| n.starts_with("crashes/")).count(), 1, "only our own");
        let mut everything = String::new();
        for i in 0..zip.len() {
            zip.by_index(i).unwrap().read_to_string(&mut everything).unwrap();
        }
        for private in ["86421357", "70529", "Office Wi-Fi", "nursery", "the mat", "3345", "Salem", "1798295400", "somebody/", "somebody else"] {
            assert!(!everything.contains(private), "{private} is in the report");
        }
        for helps in ["Lobby", NOTE_DONE, "\"sun\": \"set\"", "10.0.0.9", "~/Documents/Service.json", "day 20", "the end", "crashed"] {
            assert!(everything.contains(helps), "{helps} is missing");
        }
        assert!(everything.len() < 3 * 1024 * 1024, "only the end of a long log");
        let mut text = String::new();
        zip.by_name("show.json").unwrap().read_to_string(&mut text).unwrap();
        assert!(serde_json::from_str::<Show>(&text).is_ok(), "the show opens");
        assert!(!folder.join("Report.zip.part").exists());

        // A folder that is not there: an error, and nothing left behind.
        let nowhere = folder.join("gone/Report.zip");
        assert!(write(&nowhere, &Report { about: Value::Null, status: Value::Null, show: &show, logs: &logs, crashes: &crashes, home: &home }).is_err());
        fs::remove_dir_all(&folder).unwrap();
    }

    /// `REPORT_TO=report.zip REPORT_SHOW=show.json cargo test --lib a_report_of_this_mac -- --ignored`: this Mac's own logs.
    #[test]
    #[ignore = "reads this Mac's own logs"]
    fn a_report_of_this_mac() {
        let home = PathBuf::from(std::env::var("HOME").unwrap());
        let show: Show = serde_json::from_str(&fs::read_to_string(std::env::var("REPORT_SHOW").unwrap()).unwrap()).unwrap();
        let (logs, crashes) = (home.join("Library/Logs/HouseLights"), home.join("Library/Logs/DiagnosticReports"));
        let to = PathBuf::from(std::env::var("REPORT_TO").unwrap());
        write(&to, &Report { about: Value::Null, status: Value::Null, show: &show, logs: &logs, crashes: &crashes, home: &home }).unwrap();
    }
}
