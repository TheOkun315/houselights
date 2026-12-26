//! Set times: "every week on this day at 9:30, start WALK IN". A thread of its own looks at the Mac's clock once a second and
//! hands what is due to the engine, the way ProPresenter's rules do.
//!
//! Only what falls due while HouseLights is running and awake is started. A time that went by while the Mac slept, or
//! before HouseLights was opened, is never made up for later: by then somebody may be running the lights by hand.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::{Duration, Instant};

use chrono::{DateTime, Datelike, Days, Local, NaiveDate, NaiveDateTime, NaiveTime, TimeDelta, TimeZone};
use serde::Serialize;

use crate::journal;
use crate::osc::Recorder;
use crate::show::{ClockSettings, ClockTime, Show};
use crate::Engine;

/// Later than this, a time was missed (the Mac slept) and is left alone.
const LATE: TimeDelta = TimeDelta::seconds(60);
/// Times missed longer ago than this are not even mentioned.
const MENTIONED: TimeDelta = TimeDelta::hours(12);
/// A clock put back by less than this (summer time ending, the network's time) does not start anything a second time.
const PUT_BACK: TimeDelta = TimeDelta::hours(2);

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClockState {
    pub next: Option<Next>,
}

/// What comes next, and when.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Next {
    /// Seconds since 1970.
    pub at: i64,
    /// Places in the show's list; several may have the same time.
    pub rows: Vec<usize>,
    /// Somebody pressed Skip.
    pub skipped: bool,
}

/// Moments somebody pressed Skip for, on the Mac or a phone.
static SKIPPED: Mutex<BTreeSet<i64>> = Mutex::new(BTreeSet::new());

/// Watches until the engine is dropped, and the show's times as they change.
pub fn start(engine: &Arc<Engine>, recorder: Recorder) -> std::io::Result<()> {
    let engine = Arc::downgrade(engine);
    std::thread::Builder::new().name("clock".into()).spawn(move || watch(&engine, &recorder))?;
    Ok(())
}

pub fn state(show: &Show) -> ClockState {
    let next = next(&show.clock, Local::now().naive_local());
    ClockState { next: next.map(|(at, rows)| Next { at: unix(at), rows, skipped: skipped().contains(&unix(at)) }) }
}

/// Leaves out what is due at this moment (`Next::at`), or puts it back. That one time only: next week it starts again.
pub fn skip(at: i64, skip: bool) {
    let mut skipped = skipped();
    let now = Local::now().timestamp();
    skipped.retain(|&old| old > now - 3600);
    // Nobody skips a hundred times: whoever asks for more is not a person.
    if skip { if skipped.len() < 100 { skipped.insert(at); } } else { skipped.remove(&at); }
}

fn skipped() -> MutexGuard<'static, BTreeSet<i64>> {
    SKIPPED.lock().unwrap_or_else(|e| e.into_inner())
}

fn watch(engine: &Weak<Engine>, recorder: &Recorder) {
    let mut last = Local::now().naive_local();
    loop {
        std::thread::sleep(Duration::from_secs(1));
        let Some(engine) = engine.upgrade() else { return };
        let now = Local::now().naive_local();
        look(&engine, recorder, &skipped().clone(), last, now);
        last = from(last, now);
    }
}

/// Where the next look starts from.
fn from(last: NaiveDateTime, now: NaiveDateTime) -> NaiveDateTime {
    if now < last && last - now < PUT_BACK { last } else { now }
}

/// Starts what fell due after `last`, up to and including `now`.
fn look(engine: &Engine, recorder: &Recorder, skipped: &BTreeSet<i64>, last: NaiveDateTime, now: NaiveDateTime) {
    let show = engine.show();
    for (row, at) in due(&show.clock, last, now) {
        let action = &show.clock.times[row].action;
        let words = journal::words(action, &show);
        let at_time = at.format("%H:%M").to_string();
        let result = if now - at > LATE {
            Err(format!("Missed, so nothing was started: the Mac was asleep or its clock was changed ({words})"))
        } else if skipped.contains(&unix(at)) {
            Ok(format!("Skipped, as asked ({words})"))
        } else {
            let ago = (now - at).to_std().unwrap_or_default();
            let due = Instant::now().checked_sub(ago).unwrap_or_else(Instant::now);
            recorder.change("Set time", at_time, engine.perform_by_itself(action.clone(), due, &words).map(|()| words));
            continue;
        };
        recorder.record("Set time", at_time, result);
    }
}

fn due(settings: &ClockSettings, last: NaiveDateTime, now: NaiveDateTime) -> Vec<(usize, NaiveDateTime)> {
    if !settings.enabled || now <= last {
        return vec![];
    }
    let last = last.max(now - MENTIONED);
    let mut due: Vec<_> = [last.date(), now.date()]
        .into_iter()
        .take(if last.date() == now.date() { 1 } else { 2 })
        .flat_map(|day| settings.times.iter().enumerate().filter_map(move |(row, t)| Some((row, on_day(t, day)?))))
        .filter(|&(_, at)| last < at && at <= now)
        .collect();
    due.sort_by_key(|&(row, at)| (at, row));
    due
}

fn next(settings: &ClockSettings, now: NaiveDateTime) -> Option<(NaiveDateTime, Vec<usize>)> {
    if !settings.enabled {
        return None;
    }
    let coming = |t: &ClockTime| match &t.date {
        Some(date) => on_day(t, date.parse().ok()?).filter(|&at| at > now),
        None => (0..=7).find_map(|ahead| on_day(t, now.date() + Days::new(ahead)).filter(|&at| at > now)),
    };
    let all: Vec<_> = settings.times.iter().enumerate().filter_map(|(row, t)| Some((row, coming(t)?))).collect();
    let first = all.iter().map(|&(_, at)| at).min()?;
    Some((first, all.into_iter().filter(|&(_, at)| at == first).map(|(row, _)| row).collect()))
}

/// When this one is due on `day`, if it is.
fn on_day(time: &ClockTime, day: NaiveDate) -> Option<NaiveDateTime> {
    let this_day = match &time.date {
        Some(date) => date.parse() == Ok(day),
        None => time.days.contains(&(day.weekday().number_from_monday() as u8)),
    };
    this_day.then(|| parse(&time.at)).flatten().map(|at| day.and_time(at))
}

/// "09:30".
pub(crate) fn parse(at: &str) -> Option<NaiveTime> {
    NaiveTime::parse_from_str(at, "%H:%M").ok()
}

fn unix(at: NaiveDateTime) -> i64 {
    // A time that the change to summer time leaves out has no moment of its own: an hour later has.
    let moment = |at: NaiveDateTime| Local.from_local_datetime(&at).earliest();
    moment(at).or_else(|| moment(at + TimeDelta::hours(1))).map_or(0, |m: DateTime<Local>| m.timestamp())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::osc::OscServer;
    use crate::show::{Action, Fixture, Scene};
    use crate::OutputSelection;

    fn when(text: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M:%S").unwrap()
    }

    fn scene(id: &str) -> Action {
        Action::FireScene { scene: id.into(), fade: None }
    }

    /// 27 December 2026 is day 7 of its week.
    fn times() -> ClockSettings {
        ClockSettings {
            enabled: true,
            times: vec![
                ClockTime { at: "09:30".into(), days: vec![7], date: None, action: scene("in") },
                ClockTime { at: "19:00".into(), days: vec![3, 7], date: None, action: scene("out") },
                ClockTime { at: "23:59".into(), days: vec![], date: Some("2026-12-31".into()), action: scene("out") },
                ClockTime { at: "09:30".into(), days: vec![7], date: None, action: scene("out") },
            ],
        }
    }

    #[test]
    fn each_time_is_due_once_on_its_day() {
        let mut settings = times();
        let rows = |s: &ClockSettings, last, now| due(s, when(last), when(now)).into_iter().map(|(row, _)| row).collect::<Vec<_>>();
        assert_eq!(rows(&settings, "2026-12-27 09:29:59", "2026-12-27 09:30:00"), [0, 3]);
        assert_eq!(rows(&settings, "2026-12-27 09:30:00", "2026-12-27 09:30:01"), [0; 0]);
        assert_eq!(rows(&settings, "2026-12-26 09:29:59", "2026-12-26 09:30:00"), [0; 0], "another day");
        assert_eq!(rows(&settings, "2026-12-31 23:58:59", "2027-01-01 00:00:00"), [2], "its date, seen just after midnight");
        assert_eq!(rows(&settings, "2027-12-31 23:58:59", "2028-01-01 00:00:00"), [0; 0], "one date is one year");
        assert_eq!(rows(&settings, "2026-12-27 08:00:00", "2026-12-27 19:30:00"), [0, 3, 1], "after a sleep, in order of time");
        // The clock is put back an hour just after it started something: not a second time. Put back a day: it was wrong.
        assert_eq!(from(when("2026-12-27 09:30:10"), when("2026-12-27 08:30:11")), when("2026-12-27 09:30:10"));
        assert_eq!(from(when("2026-12-28 09:30:10"), when("2026-12-27 09:00:00")), when("2026-12-27 09:00:00"));
        settings.enabled = false;
        assert!(rows(&settings, "2026-12-27 09:29:59", "2026-12-27 09:30:00").is_empty() && next(&settings, when("2026-12-27 09:00:00")).is_none());
    }

    #[test]
    fn the_next_one_is_known() {
        let settings = times();
        let coming = |now| next(&settings, when(now)).unwrap();
        assert_eq!(coming("2026-12-24 13:00:00"), (when("2026-12-27 09:30:00"), vec![0, 3]));
        assert_eq!(coming("2026-12-27 09:30:00"), (when("2026-12-27 19:00:00"), vec![1]));
        assert_eq!(coming("2026-12-30 19:00:00"), (when("2026-12-31 23:59:00"), vec![2]));
        assert_eq!(coming("2026-12-31 23:59:00"), (when("2027-01-03 09:30:00"), vec![0, 3]));
        let once = ClockSettings { times: vec![settings.times[2].clone()], ..settings.clone() };
        assert_eq!(next(&once, when("2027-01-01 00:00:00")), None);
        let weekly = ClockSettings { times: vec![settings.times[0].clone()], ..settings };
        assert_eq!(next(&weekly, when("2026-12-27 09:30:00")).unwrap().0, when("2027-01-03 09:30:00"), "a week on");
    }

    #[test]
    fn a_due_scene_starts_unless_skipped_missed_or_in_panic() {
        let show = Show {
            fixtures: vec![Fixture { id: "d".into(), profile: "generic-dimmer".into(), address: 1, ..Default::default() }],
            scenes: vec![Scene { id: "out".into(), name: "WALK OUT".into(), look: [("d".into(), [("Dimmer".into(), 200)].into())].into(), ..Default::default() }],
            clock: ClockSettings { times: times().times[1..3].to_vec(), enabled: true },
            ..Default::default()
        };
        let output = OutputSelection::ArtNet { address: std::net::Ipv4Addr::LOCALHOST, universe: 0 };
        let engine = Arc::new(Engine::start(output, Arc::new(show), None).unwrap());
        let osc = OscServer::start(&engine).unwrap();
        let recorder = osc.recorder();
        let on = || { std::thread::sleep(Duration::from_millis(120)); engine.live().scenes.clone() };
        let said = || osc.log().first().map(|e| (e.message.clone(), e.result.clone())).unwrap();
        let (before, now) = (when("2026-12-27 18:59:59"), when("2026-12-27 19:00:00"));

        look(&engine, &recorder, &BTreeSet::from([unix(now)]), before, now);
        assert!(on().is_empty() && said().1.contains("Skipped"), "{:?}", said());
        look(&engine, &recorder, &BTreeSet::new(), before, when("2026-12-27 19:02:00"));
        assert!(on().is_empty() && said().1.contains("Missed"), "{:?}", said());
        look(&engine, &recorder, &BTreeSet::new(), before, now);
        assert_eq!(on(), ["out"], "{:?}", said());
        assert_eq!(said().0, "19:00");
        engine.perform(Action::Panic).unwrap();
        on();
        look(&engine, &recorder, &BTreeSet::new(), before, now);
        assert!(engine.live().panic && said().1.contains("Panic is on"), "{:?}", said());

        engine.perform(Action::FireScene { scene: "out".into(), fade: Some(0.0) }).unwrap();
        engine.perform(Action::ReleaseScene { scene: "out".into(), fade: Some(0.0) }).unwrap();
        engine.only_by_hand(true).unwrap();
        look(&engine, &recorder, &BTreeSet::new(), before, now);
        assert!(on().is_empty() && said().1.contains("Only by hand is on"), "{:?}", said());
        engine.only_by_hand(false).unwrap();
        assert_eq!(osc.last_change().map(|e| e.result).as_deref(), Some("Start WALK OUT"), "what was refused is no change");

        // Skip is for one time, and can be taken back.
        let next = state(&engine.show()).next.unwrap();
        assert!(!next.skipped);
        skip(next.at, true);
        assert!(state(&engine.show()).next.unwrap().skipped);
        skip(next.at, false);
        assert!(!state(&engine.show()).next.unwrap().skipped);
    }
}
