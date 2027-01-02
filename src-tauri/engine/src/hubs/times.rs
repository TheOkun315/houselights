//! Rooms at set times: "every evening at ten, the whole building off". Kept here, done by the main hub itself, because the Mac
//! is asleep or gone by then. LightUsher only tells the hub what is set, and shows what the hub says it will do.

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use chrono::{Datelike, Timelike};
use serde::{Deserialize, Serialize};

use super::{save, state, Connected, Kept, State, NO_HUB};

/// The first hub program that keeps times.
pub const TIMES_PROGRAM: u32 = 5;
/// The first that works out sunrise and sunset.
const SUN_PROGRAM: u32 = 7;
/// The most minutes before or after them that it takes.
const FROM_MOST: i32 = 120;
/// A little fewer than the hub has room for (TIMES_MOST in its main.cpp).
const TIMES_MOST: usize = 20;
/// The hub hears the time this often, and at once when it does not know it.
const SAY_CLOCK: Duration = Duration::from_secs(3600);
/// A hub that still has other times after being told is told again after this, not at every word: it writes them down.
const TELL_AGAIN: Duration = Duration::from_secs(60);

/// Longer than any town with its state and country.
const PLACE_NAME_MOST: usize = 120;

/// Every week on these days, a room or the whole building goes on or off.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RoomTime {
    /// "22:00". Not used at sunrise or sunset, and kept for when that is changed back.
    pub at: String,
    pub sun: Option<Sun>,
    /// So many minutes after sunrise or sunset, or before it when below 0.
    pub from: i32,
    /// 1 is Monday. None yet: it does nothing.
    pub days: Vec<u8>,
    /// None is the whole building, also lights that are added later.
    pub room: Option<String>,
    pub on: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Sun {
    Rise,
    Set,
}

/// Where the building is, in hundredths of a degree north and east: within a kilometre, a few seconds of a sunset.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub north: i32,
    pub east: i32,
}

/// The city this Mac's time zone is named after, until somebody says where the building is.
pub(super) fn guess() -> Option<Place> {
    guessed().as_ref().map(|(place, _)| *place)
}

/// What that city is called.
pub(super) fn guess_name() -> &'static str {
    guessed().as_ref().map_or("", |(_, name)| name)
}

fn guessed() -> &'static Option<(Place, String)> {
    static GUESS: std::sync::OnceLock<Option<(Place, String)>> = std::sync::OnceLock::new();
    GUESS.get_or_init(|| {
        let link = std::fs::read_link("/etc/localtime").ok()?;
        let zone = link.to_str()?.split_once("zoneinfo/")?.1.to_owned();
        let place = place_of(&std::fs::read_to_string("/usr/share/zoneinfo/zone.tab").ok()?, &zone)?;
        Some((place, zone.rsplit('/').next()?.replace('_', " ")))
    })
}

/// In lines of "US	+394421-1045903	America/Denver	...".
fn place_of(table: &str, zone: &str) -> Option<Place> {
    let place = table.lines().map(|line| line.split('\t').collect::<Vec<_>>()).find(|line| line.get(2) == Some(&zone))?[1];
    let (north, east) = place.split_at(place.rfind(['+', '-'])?);
    // Degrees, minutes and perhaps seconds.
    let hundredths = |text: &str, degrees: usize| {
        let part = |from: usize, to: usize| text.get(from..to).map_or(Some(0.0), |n| n.parse::<f64>().ok());
        let size = part(1, 1 + degrees)? + part(1 + degrees, 3 + degrees)? / 60.0 + part(3 + degrees, 5 + degrees)? / 3600.0;
        Some((size * if text.starts_with('-') { -100.0 } else { 100.0 }).round() as i32)
    };
    Some(Place { north: hundredths(north, 2)?, east: hundredths(east, 3)? })
}

/// Sunrise or sunset of the day with this noon on the wall, in Unix seconds, as the hub works it out (sunAt in its main.cpp); None
/// when the sun does not rise or set that day.
fn sun_at(wall_noon: i64, place: Place, sun: Sun) -> Option<i64> {
    const NOON_2000: f64 = 10957.5;
    let (north, east) = ((f64::from(place.north) / 100.0).to_radians(), f64::from(place.east) / 36000.0);
    let noon = (wall_noon as f64 / 86400.0 - NOON_2000 + east).round() - east;
    let anomaly = (357.5291 + 0.98560028 * noon).to_radians();
    let along = anomaly + (1.9148 * anomaly.sin() + 0.02 * (2.0 * anomaly).sin() + 0.0003 * (3.0 * anomaly).sin() + 282.9372).to_radians();
    let middle = noon + 0.0053 * anomaly.sin() - 0.0069 * (2.0 * along).sin();
    let tilt = (along.sin() * 23.4397_f64.to_radians().sin()).asin();
    let half = ((-0.833_f64).to_radians().sin() - north.sin() * tilt.sin()) / (north.cos() * tilt.cos());
    let half = (-1.0..=1.0).contains(&half).then(|| half.acos() / std::f64::consts::TAU)?;
    let moment = middle + if sun == Sun::Rise { -half } else { half } + NOON_2000;
    Some((moment * 1440.0).round() as i64 * 60)
}

/// Today's sunrise and sunset there, to see whether the place is right.
pub(super) fn today(place: Place) -> Option<[i64; 2]> {
    let noon = chrono::Local::now().date_naive().and_hms_opt(12, 0, 0)?.and_local_timezone(chrono::Local).earliest()?.timestamp();
    Some([sun_at(noon, place, Sun::Rise)?, sun_at(noon, place, Sun::Set)?])
}

/// Where the building is, in degrees, and the town that was picked for it, if one was. The hub hears of the place with its next times.
pub fn set_place(north: f64, east: f64, name: &str) -> Result<(), String> {
    if !(north.abs() <= 90.0 && east.abs() <= 180.0) {
        return Err("That is no place on earth".into());
    }
    let mut state = state();
    let place = Some(Place { north: (north * 100.0).round() as i32, east: (east * 100.0).round() as i32 });
    let name: String = name.trim().chars().filter(|c| !c.is_control()).take(PLACE_NAME_MOST).collect();
    let old = (std::mem::replace(&mut state.kept.place, place), std::mem::replace(&mut state.kept.place_name, name.clone()));
    save_or(state, |kept| if kept.place == place && kept.place_name == name { (kept.place, kept.place_name) = old })
}

/// What the hub does by itself counts only once it is saved: the window says it failed, so no light may come on by it later.
fn save_or(changed: super::Locked, back: impl FnOnce(&mut Kept)) -> Result<(), String> {
    save(changed).inspect_err(|_| back(&mut state().kept))
}

/// What the main hub says of its set times: `TIMES:<label>:<knows the time>:<next>:<skipped>:<last ran>:<lights>:<missed>`.
/// Moments are in Unix seconds, 0 for none.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HubClock {
    /// It has the times that are set here, not older ones.
    pub told: bool,
    pub knows_time: bool,
    /// Its program knows sunrise and sunset. An older one is not told of those times.
    pub sun: bool,
    pub next: i64,
    /// Which of the set times that is, counted from 0.
    pub rows: Vec<usize>,
    pub skipped: i64,
    pub ran: i64,
    pub lights: usize,
    pub missed: usize,
}

/// What went to a hub, and when.
#[derive(Default)]
pub(super) struct Told {
    pub clock: Option<HubClock>,
    clock_at: Option<Instant>,
    times: Option<(String, Instant)>,
}

/// What the hub is told, one line for each time that would do something, and the place when one of them needs it.
fn lines(kept: &Kept, knows_sun: bool) -> (Vec<String>, String) {
    let place = kept.place.or_else(guess).filter(|_| knows_sun);
    let mut by_sun = false;
    let lines = (kept.times.iter())
        .filter_map(|time| {
            let at = match time.sun {
                None => crate::clock::parse(&time.at)?.format("%H%M").to_string(),
                Some(sun) => format!("{}{:+}", if sun == Sun::Rise { "rise" } else { "set" }, place.map(|_| time.from)?),
            };
            let days: String = (1..=7).filter(|day| time.days.contains(day)).map(|day| day.to_string()).collect();
            let which = match &time.room {
                None => "*".to_owned(),
                Some(room) => kept.lights.iter().filter(|(id, light)| super::is_light_id(id) && light.room == *room).map(|(id, _)| id.as_str()).collect::<Vec<_>>().join(","),
            };
            let on = if time.on { "on" } else { "off" };
            (!days.is_empty() && !which.is_empty()).then(|| {
                by_sun |= time.sun.is_some();
                format!("AT:{at}:{days}:{on}:{which}\n")
            })
        })
        .collect();
    let place = place.filter(|_| by_sun).map(|p| format!(":{}:{}", p.north, p.east));
    (lines, place.unwrap_or_default())
}

/// By which LightUsher sees that the hub has these. "-" is none at all, as in a new hub.
fn label(lines: &[String], place: &str) -> String {
    use sha2::{Digest, Sha256};
    if lines.is_empty() {
        return "-".into();
    }
    Sha256::digest(lines.concat() + place).iter().take(8).map(|b| format!("{b:02x}")).collect()
}

/// This Mac's time zone as POSIX writes it, "MST7MDT,M3.2.0,M11.1.0": the last line of its zone file. When there is none, today's
/// distance from Greenwich, which is right until summer time changes.
fn zone() -> String {
    let file = std::fs::read("/etc/localtime").unwrap_or_default();
    let last = file.strip_suffix(b"\n").and_then(|rest| rest.rsplit(|&b| b == b'\n').next());
    let written = last.and_then(|line| std::str::from_utf8(line).ok()).filter(|line| (4..=60).contains(&line.len()) && line.chars().all(|c| c.is_ascii_graphic()));
    written.map_or_else(|| fixed_zone(chrono::Local::now().offset().local_minus_utc()), str::to_owned)
}

/// POSIX counts westward, the other way round.
fn fixed_zone(east: i32) -> String {
    let minutes = east.abs() / 60;
    format!("LOC{}{}:{:02}", if east > 0 { "-" } else { "" }, minutes / 60, minutes % 60)
}

/// The main hub says what it has. It is told the time, and the set times when it has others.
pub(super) fn hear(state: &mut State, device: &str, said: &str) {
    let mut parts = said.split(':');
    let has = parts.next().unwrap_or_default().to_owned();
    let mut number = || parts.next().and_then(|n| n.parse::<i64>().ok()).unwrap_or(0);
    let mut clock = HubClock { told: false, sun: false, rows: vec![], knows_time: number() == 1, next: number(), skipped: number(), ran: number(), lights: number() as usize, missed: number() as usize };
    clock.sun = state.hubs.iter().any(|c| c.device == device && c.hub.program.parse().is_ok_and(|p: u32| p >= SUN_PROGRAM));
    let (lines, place) = lines(&state.kept, clock.sun);
    let ours = label(&lines, &place);
    let kept = &state.kept;
    let Some(connected) = state.hubs.iter_mut().find(|c| c.device == device) else { return };
    let before = connected.told.clock.as_ref();
    clock.told = has == ours;
    if clock.ran > 0 && before.is_some_and(|b| b.ran != clock.ran) {
        crate::journal::note(format!("Building hub {}: did what was set for this time", connected.hub.name));
    }
    if clock.missed > 0 && before.is_some_and(|b| b.missed != clock.missed) {
        crate::journal::note(format!("Building hub {}: {} of {} lights did not answer at the set time", connected.hub.name, clock.missed, clock.lights));
    }
    if !clock.knows_time || connected.told.clock_at.is_none_or(|at| at.elapsed() > SAY_CLOCK) {
        connected.told.clock_at = Some(Instant::now());
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        connected.out.push(format!("CLOCK:{now}:{}\n", zone()));
    }
    // It was away when somebody left out what comes next, or took that back. What is over is nobody's business.
    let moment = kept.skip.abs();
    if moment > SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64) && (kept.skip > 0) != (clock.skipped == moment) {
        connected.out.push(format!("SKIP:{}\n", kept.skip.max(0)));
    }
    // A hub that was never set up here may have its times from another Mac. No times here must not take those away.
    let known = !lines.is_empty() || !kept.times.is_empty() || kept.hubs.contains_key(&connected.hub.id);
    let just_told = connected.told.times.as_ref().is_some_and(|(label, at)| *label == ours && at.elapsed() < TELL_AGAIN);
    if !clock.told && known && !just_told {
        connected.told.times = Some((ours.clone(), Instant::now()));
        connected.out.push(format!("TIMES:{ours}:{}{place}\n", lines.len()));
        connected.out.extend(lines);
    }
    connected.told.clock = Some(clock);
}

/// The word on its times of the main hub, or of the one standing in; None without one, or when its program is too old.
pub(super) fn clock(hubs: &[Connected], kept: &Kept) -> Option<HubClock> {
    let mut clock = hubs.iter().find(|c| c.hub.main).or_else(|| hubs.iter().find(|c| c.hub.stands_in == Some(true))).and_then(|c| c.told.clock.clone())?;
    clock.rows = rows(kept, clock.next);
    Some(clock)
}

/// Which set times come at this moment.
fn rows(kept: &Kept, moment: i64) -> Vec<usize> {
    let Some(at) = chrono::DateTime::from_timestamp(moment, 0).filter(|_| moment > 0).map(|at| at.with_timezone(&chrono::Local)) else { return vec![] };
    let comes = |time: &RoomTime, within: i64| {
        // A room without lights: the hub is not told.
        if time.room.as_ref().is_some_and(|room| !kept.lights.iter().any(|(id, light)| super::is_light_id(id) && light.room == *room)) {
            return false;
        }
        let on = |day: chrono::NaiveDate| time.days.contains(&(day.weekday().number_from_monday() as u8));
        let Some(sun) = time.sun else { return on(at.date_naive()) && crate::clock::parse(&time.at).is_some_and(|t| (t.hour(), t.minute()) == (at.hour(), at.minute())) };
        let Some(place) = kept.place.or_else(guess) else { return false };
        // Two hours after sunset may be the next day.
        [-1, 0, 1].into_iter().filter_map(|n| at.date_naive().checked_add_signed(chrono::Duration::days(n))).any(|day| {
            let noon = day.and_hms_opt(12, 0, 0).and_then(|noon| noon.and_local_timezone(chrono::Local).earliest());
            on(day) && noon.and_then(|noon| sun_at(noon.timestamp(), place, sun)).is_some_and(|sun| (sun + i64::from(time.from) * 60 - moment).abs() <= within)
        })
    };
    let coming = |within| (0..kept.times.len()).filter(|&i| comes(&kept.times[i], within)).collect::<Vec<_>>();
    // The hub reckons the same, but may round a half minute the other way.
    let exactly = coming(0);
    if exactly.is_empty() { coming(60) } else { exactly }
}

/// Replaces all set times. The hub hears of them within seconds, or when it is back.
pub fn set_times(times: Vec<RoomTime>) -> Result<(), String> {
    if times.len() > TIMES_MOST {
        return Err(format!("There is room for {TIMES_MOST} set times"));
    }
    let mut state = state();
    let times: Vec<RoomTime> = times
        .into_iter()
        .map(|mut time| {
            time.days.retain(|day| (1..=7).contains(day));
            time.days.sort_unstable();
            time.days.dedup();
            time.from = time.from.clamp(-FROM_MOST, FROM_MOST);
            crate::clock::parse(&time.at).map(|_| time).ok_or("That is not a time of day")
        })
        .collect::<Result<_, _>>()?;
    let old = std::mem::replace(&mut state.kept.times, times.clone());
    save_or(state, |kept| if kept.times == times { kept.times = old })
}

/// Leaves out what is set for this one moment, or not after all.
pub fn skip(at: i64, skip: bool) -> Result<(), String> {
    // An extra hub that may have to stand in then leaves it out too.
    let keeps_times = |c: &Connected| c.hub.main || c.hub.stands_in.is_some();
    let mut state = state();
    if !state.hubs.iter().any(keeps_times) {
        return Err(NO_HUB.into());
    }
    let wanted = if skip { at } else { -at };
    let old = std::mem::replace(&mut state.kept.skip, wanted);
    save_or(state, |kept| if kept.skip == wanted { kept.skip = old })?;
    for connected in super::state().hubs.iter_mut().filter(|c| keeps_times(c)) {
        connected.out.push(format!("SKIP:{}\n", if skip { at } else { 0 }));
        // Asks at once whether it has it, so the window does not wait for the next round.
        connected.out.push("HELLO\n".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::{building, describe, hear as hear_line, test_hub, test_light, test_over, test_turn, use_folder};
    use super::*;

    fn time(at: &str, days: &[u8], room: Option<&str>, on: bool) -> RoomTime {
        RoomTime { at: at.into(), days: days.into(), room: room.map(Into::into), on, ..RoomTime::default() }
    }

    fn says(line: &str) -> Vec<String> {
        hear_line(&mut state(), "test", line);
        test_hub()
    }

    #[test]
    fn times_that_could_not_be_saved_do_not_count() {
        let _turn = test_turn();
        let folder = std::env::temp_dir().join(format!("houselights-unsaved-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        use_folder(&folder);
        let evening = vec![time("18:00", &[7], None, true)];
        set_times(evening.clone()).unwrap();
        set_place(33.0, -112.0, "").unwrap();
        // The folder is gone, and a file is in its place: nothing can be written there.
        std::fs::remove_file(folder.join("building.json")).unwrap();
        std::fs::remove_dir(&folder).unwrap();
        std::fs::write(&folder, "").unwrap();
        assert!(set_times(vec![time("03:00", &[], None, true)]).is_err() && set_place(1.0, 1.0, "").is_err());
        let kept = state().kept.clone();
        std::fs::remove_file(&folder).unwrap();
        assert_eq!((kept.times, kept.place), (evening, Some(Place { north: 3300, east: -11200 })));
    }

    #[test]
    fn the_hub_is_told_its_times_once_and_again_when_they_change() {
        let _turn = test_turn();
        let folder = std::env::temp_dir().join(format!("houselights-times-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        use_folder(&folder);
        test_hub();
        test_light("00158D0001A2B3C4:1", "Ceiling", "Nursery", true);
        test_light("00158D0001A2B3C4:2", "Wall", "Nursery", true);
        test_light("00158D0001A2B3C5:1", "", "Lobby", true);
        assert_eq!(building().clock, None, "an old program says nothing of times");

        // Another Mac's hub: nothing set here takes nothing away. It only gets the time, once.
        let asked = says("TIMES:abc:0:0:0:0:0:0");
        assert!(asked.len() == 1 && asked[0].starts_with("CLOCK:1") && asked[0].trim().ends_with(&zone()), "{asked:?}");
        assert!(says("TIMES:abc:1:0:0:0:0:0").is_empty());
        assert!(!building().clock.unwrap().told);

        assert!(set_times(vec![time("25:00", &[1], None, false)]).is_err());
        assert!(set_times(vec![RoomTime { at: "09:00".into(), ..RoomTime::default() }; TIMES_MOST + 1]).is_err());
        set_times(vec![
            time("22:00", &[7, 1, 1, 9], None, false),
            time("08:30", &[7], Some("Nursery"), true),
            time("09:00", &[], None, true),
            time("09:00", &[2], Some("Nobody's room"), true),
        ])
        .unwrap();
        let asked = says("TIMES:abc:1:0:0:0:0:0");
        assert_eq!(asked[1..], ["AT:2200:17:off:*\n", "AT:0830:7:on:00158D0001A2B3C4:1,00158D0001A2B3C4:2\n"], "only what would do something");
        let first = asked[0].strip_prefix("TIMES:").and_then(|l| l.strip_suffix(":2\n")).unwrap().to_owned();
        assert!(says("TIMES:abc:1:0:0:0:0:0").is_empty(), "not at every word");
        assert!(says(&format!("TIMES:{first}:1:1800000000:0:1799000000:3:1")).is_empty());
        let clock = building().clock.unwrap();
        assert_eq!(clock, HubClock { told: true, knows_time: true, sun: false, rows: vec![], next: 1_800_000_000, skipped: 0, ran: 1_799_000_000, lights: 3, missed: 1 });

        // The set times go along with a room's new name, and the hub hears of a light that moved in.
        describe("00158D0001A2B3C4:1", None, Some("Little ones")).unwrap();
        assert_eq!(building().times[1].room.as_deref(), Some("Nursery"), "one light is still there");
        assert_eq!(says(&format!("TIMES:{first}:1:0:0:0:0:0"))[2], "AT:0830:7:on:00158D0001A2B3C4:2\n");
        describe("00158D0001A2B3C4:2", None, Some("Little ones")).unwrap();
        assert_eq!(building().times[1].room.as_deref(), Some("Little ones"));
        assert_eq!(says(&format!("TIMES:{first}:1:0:0:0:0:0")).len(), 0, "as at first, so it has them");

        skip(1_800_000_000, true).unwrap();
        assert_eq!(test_hub(), ["SKIP:1800000000\n", "HELLO\n"]);
        skip(1_800_000_000, false).unwrap();
        assert_eq!(test_hub()[0], "SKIP:0\n");
        // A hub that was away hears of it when it is back, until it has it. Also after a restart of LightUsher.
        let far = 4_000_000_000_i64;
        let back = |skipped: i64| says(&format!("TIMES:{first}:1:{far}:{skipped}:0:0:0"));
        skip(far, true).unwrap();
        test_hub();
        use_folder(&folder);
        test_hub();
        back(0);
        assert_eq!(back(0), [format!("SKIP:{far}\n")]);
        assert!(back(far).is_empty());
        skip(far, false).unwrap();
        test_hub();
        assert_eq!(back(far), ["SKIP:0\n"]);
        assert!(back(0).is_empty() && back(1_700_000_000).is_empty(), "nor is another one taken back");
        skip(1_700_000_000, true).unwrap();
        test_hub();
        assert!(back(0).is_empty(), "long over");
        // They survive a restart; none at all is told too, by the Mac that set them.
        let times = building().times;
        assert_eq!(times[0].days, [1, 7]);
        use_folder(&folder);
        assert_eq!(building().times, times);
        std::fs::remove_dir_all(&folder).unwrap();
        test_over();
        assert!(skip(1, true).is_err());
    }

    #[test]
    fn the_hub_is_told_of_the_sun_and_where_the_building_is() {
        let _turn = test_turn();
        let folder = std::env::temp_dir().join(format!("houselights-sun-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        use_folder(&folder);
        test_hub();
        test_light("00158D0001A2B3C4:1", "Porch", "Outside", true);
        assert!(set_place(91.0, 0.0, "").is_err() && set_place(f64::NAN, 0.0, "").is_err());
        set_place(33.4484, -112.074, " Phoenix, Arizona ").unwrap();
        state().hubs[0].hub.program = "7".into();
        let by_sun = |sun, from| RoomTime { sun: Some(sun), from, ..time("22:00", &[1], None, true) };
        set_times(vec![by_sun(Sun::Set, -15), by_sun(Sun::Rise, 500), time("22:00", &[1], None, false), time("22:00", &[1], Some("Balcony"), true)]).unwrap();
        let asked = says("TIMES:abc:1:0:0:0:0:0");
        let first = asked.iter().find_map(|l| l.strip_prefix("TIMES:")).unwrap().to_owned();
        assert!(first.ends_with(":3:3345:-11207\n"), "{first}");
        assert_eq!(asked[asked.len() - 3..], ["AT:set-15:1:on:*\n", "AT:rise+120:1:on:*\n", "AT:2200:1:off:*\n"]);
        let label = first.split(':').next().unwrap().to_owned();
        assert!(says(&format!("TIMES:{label}:1:0:0:0:0:0")).is_empty() && building().clock.unwrap().told);
        // What comes next, by row: also on the day after, and not on another weekday.
        let noon = |day| chrono::NaiveDate::from_ymd_opt(2026, 12, day).unwrap().and_hms_opt(12, 0, 0).unwrap().and_local_timezone(chrono::Local).unwrap().timestamp();
        let place = Place { north: 3345, east: -11207 };
        let next = |moment: i64| rows(&state().kept, moment);
        assert_eq!(next(sun_at(noon(28), place, Sun::Set).unwrap() - 15 * 60), [0]);
        assert_eq!(next(sun_at(noon(28), place, Sun::Rise).unwrap() + 120 * 60), [1]);
        assert_eq!(next(sun_at(noon(29), place, Sun::Set).unwrap() - 15 * 60), [0; 0]);
        assert_eq!(next(noon(28) + 10 * 3600), [2]);
        // Another place is news for it; without the sun the place is not.
        assert_eq!(building().place_name, "Phoenix, Arizona");
        set_place(40.0, -112.0, "").unwrap();
        assert!(says(&format!("TIMES:{label}:1:0:0:0:0:0"))[0].ends_with(":3:4000:-11200\n"));
        // An older program is told only what it knows, rather than nothing at all.
        state().hubs[0].hub.program = "6".into();
        let asked = says(&format!("TIMES:{label}:1:0:0:0:0:0"));
        assert!(asked[0].ends_with(":1\n") && asked[1..] == ["AT:2200:1:off:*\n"], "{asked:?}");
        assert!(!building().clock.unwrap().sun);
        use_folder(&folder);
        assert_eq!((building().place, building().place_name.as_str()), (Some(Place { north: 4000, east: -11200 }), ""));
        std::fs::remove_dir_all(&folder).unwrap();
        test_over();
    }

    #[test]
    fn the_sun_is_where_noaa_says() {
        // Phoenix in winter, Fairbanks in June, and Samoa, whose clocks are on the other side of the date line.
        for (north, east, noon, rise, set) in [
            (3345, -11207, 1_798_311_600, 1_798_295_438, 1_798_331_242),
            (6484, -14772, 1_813_003_200, 1_812_970_925, 1_813_048_905),
            (-1383, -17177, 1_798_326_000, 1_798_304_374, 1_798_350_968),
        ] {
            let place = Place { north, east };
            let off = |sun, right: i64| (sun_at(noon, place, sun).unwrap() - right).abs();
            assert!(off(Sun::Rise, rise) < 180 && off(Sun::Set, set) < 180, "{place:?} {} {}", off(Sun::Rise, rise), off(Sun::Set, set));
        }
        assert_eq!(sun_at(1_813_003_200, Place { north: 7800, east: 1500 }, Sun::Set), None, "it does not set");
        let table = "# code\nUS\t+394421-1045903\tAmerica/Denver\tMountain\nIN\t+2232+08822\tAsia/Kolkata\n";
        assert_eq!(place_of(table, "America/Denver"), Some(Place { north: 3974, east: -10498 }));
        assert_eq!(place_of(table, "Asia/Kolkata"), Some(Place { north: 2253, east: 8837 }));
        assert_eq!(place_of(table, "Etc/UTC"), None);
    }

    #[test]
    fn zones_are_written_as_posix_does() {
        assert_eq!((fixed_zone(-7 * 3600), fixed_zone(20700), fixed_zone(0)), ("LOC7:00".into(), "LOC-5:45".into(), "LOC0:00".into()));
        assert!(!zone().contains(char::is_whitespace));
    }
}

#[cfg(test)]
mod ha_tests {
    use super::*;

    #[test]
    fn ha_ids_never_enter_room_times_even_in_mixed_rooms() {
        let ha = "ha:switch.porch".to_owned();
        let zigbee = "00158D0001A2B3C4:1";
        let mut kept = Kept::default();
        kept.lights.insert(ha.clone(), super::super::Given { name: "Porch".into(), room: "Outside".into() });
        kept.times.push(RoomTime { at: "22:00".into(), days: vec![1], room: Some("Outside".into()), ..RoomTime::default() });
        assert!(lines(&kept, false).0.is_empty(), "HA-only room has no hub schedule");
        kept.lights.insert(zigbee.into(), super::super::Given { name: "Hub porch".into(), room: "Outside".into() });
        assert_eq!(lines(&kept, false).0, [format!("AT:2200:1:off:{zigbee}\n")]);
        kept.times[0].room = None;
        assert_eq!(lines(&kept, false).0, ["AT:2200:1:off:*\n"]);
        assert!(!lines(&kept, false).0.concat().contains(&ha));
    }
}
