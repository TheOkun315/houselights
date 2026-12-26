//! Messages from the booth to a touch panel ("Parent needed in the nursery"): full screen there until somebody taps it.
//!
//! The panel is told with every heartbeat (`MSG:<number><tab><text>`, or `MSG:` when there is none), so a lost answer or
//! a panel that restarts changes nothing. A tap closes it on the panel at once, whatever the network does, and the panel
//! repeats `@seen=<number>` until HouseLights stops sending that message.
//!
//! Texts live only in memory: they may name a child, so they never go to the show's file or the service log.

use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::Serialize;

/// The first panel program that shows messages.
pub const MESSAGE_PROGRAM: u32 = 47;
/// Where a message for whoever sits at the Mac goes (from a phone): the top of HouseLights' window, in any letters.
pub const MAC: &str = "@mac";
/// Messages waiting at the Mac, at most: phones may write several before anybody looks.
const AT_THE_MAC: usize = 5;
/// What still reads from across a room on the 2.4" screen.
pub const MESSAGE_LENGTH: usize = 120;
/// The booth has noticed by then that a message was seen.
const SEEN_STAYS: Duration = Duration::from_secs(10 * 60);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum MessageState {
    /// The panel has not asked for it yet: unplugged, or out of reach.
    Waiting,
    /// The panel has it.
    Shown,
    /// Somebody tapped it.
    Seen,
    /// Seen at the Mac, and the answer is that somebody is on the way.
    Coming,
}

impl MessageState {
    /// Somebody has read it.
    pub fn read(self) -> bool {
        matches!(self, Self::Seen | Self::Coming)
    }
}

/// One message as the window lists it.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PanelMessage {
    pub number: u32,
    /// The panel's chip id, or `MAC`.
    pub panel: String,
    pub text: String,
    pub state: MessageState,
    /// When it got into that state, in Unix seconds.
    pub at: u64,
    /// When it was sent.
    pub sent: u64,
}

struct Kept {
    number: u32,
    message: PanelMessage,
    since: Instant,
}

/// At most one for each panel: a new one takes the old one's place.
static MESSAGES: Mutex<Vec<Kept>> = Mutex::new(Vec::new());

fn all() -> MutexGuard<'static, Vec<Kept>> {
    MESSAGES.lock().unwrap_or_else(|e| e.into_inner())
}

fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl Kept {
    fn now(&mut self, state: MessageState) {
        (self.message.state, self.message.at, self.since) = (state, unix_now(), Instant::now());
    }
}

/// The text as a panel can draw it: one line, without the quotes and dashes macOS puts in by itself. The Mac itself
/// (`any`) has every letter.
fn drawable(text: &str, any: bool) -> Result<String, String> {
    let mut plain = String::new();
    for c in text.chars() {
        match c {
            '\u{2018}' | '\u{2019}' => plain.push('\''),
            '\u{201C}' | '\u{201D}' => plain.push('"'),
            '\u{2013}' | '\u{2014}' => plain.push('-'),
            '\u{2026}' => plain.push_str("..."),
            c => plain.push(c),
        }
    }
    let plain = plain.replace(char::is_control, " ").split_whitespace().collect::<Vec<_>>().join(" ");
    if plain.is_empty() {
        return Err("Write a message first".into());
    }
    if plain.chars().count() > MESSAGE_LENGTH {
        return Err(format!("A message can have at most {MESSAGE_LENGTH} letters"));
    }
    // What the panel's fonts have (panel/firmware/tools/make_fonts.py).
    if !any && !plain.chars().all(|c| matches!(c, ' '..='~' | '\u{A1}'..='\u{AC}' | '\u{AE}'..='\u{FF}')) {
        return Err("Panels can only show the letters of English, Spanish and other Western European languages".into());
    }
    Ok(plain)
}

/// Puts `text` on the panel with this chip id, in place of an earlier message there.
pub fn send(panel: &str, text: &str) -> Result<(), String> {
    send_to(&[panel], text).map(|_| ())
}

/// The same `text` on each of these panels: on all of them, or on none when something is wrong with it. Each panel is
/// tapped, and taken back, on its own. Gives each panel's message number.
pub fn send_to(panels: &[impl AsRef<str>], text: &str) -> Result<Vec<u32>, String> {
    if panels.is_empty() || panels.iter().any(|panel| panel.as_ref().is_empty()) {
        return Err("This panel has not said its ID yet".into());
    }
    let text = drawable(text, panels.iter().all(|panel| panel.as_ref() == MAC))?;
    let mut messages = all();
    Ok(panels.iter().map(|panel| put(&mut messages, panel.as_ref(), text.clone())).collect())
}

fn put(messages: &mut Vec<Kept>, panel: &str, text: String) -> u32 {
    // Never a number from before HouseLights last started: a panel remembers the last one it closed.
    let newest = messages.iter().map(|m| m.number).max().unwrap_or(0);
    let number = (unix_now() as u32).max(newest.wrapping_add(1));
    if panel == MAC {
        // A panel shows one at a time; at the Mac nobody's message pushes out another that nobody has read.
        while messages.iter().filter(|m| m.message.panel == MAC).count() >= AT_THE_MAC {
            let oldest = messages.iter().position(|m| m.message.panel == MAC && m.message.state.read());
            let oldest = oldest.or_else(|| messages.iter().position(|m| m.message.panel == MAC));
            messages.remove(oldest.unwrap());
        }
    } else {
        messages.retain(|m| !m.message.panel.eq_ignore_ascii_case(panel));
    }
    let message = PanelMessage { number, panel: panel.into(), text, state: MessageState::Waiting, at: unix_now(), sent: unix_now() };
    messages.push(Kept { number, message, since: Instant::now() });
    number
}

/// The panels a phone may choose from: those that answer now, by chip id and name. The app says so as it goes.
static IN_REACH: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());

pub fn set_in_reach(panels: Vec<(String, String)>) {
    *IN_REACH.lock().unwrap_or_else(|e| e.into_inner()) = panels;
}

pub(crate) fn in_reach() -> Vec<(String, String)> {
    IN_REACH.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Each message's number, panel, state and when it was sent, without its words: they may name a child, and phones only
/// keep their own.
pub(crate) fn states() -> Vec<(u32, String, MessageState, u64)> {
    list();
    all().iter().map(|m| (m.number, m.message.panel.clone(), m.message.state, m.message.sent)).collect()
}

/// Takes these messages back, wherever they are: a phone knows only its own numbers.
pub(crate) fn take_back(numbers: &[u32]) {
    all().retain(|m| !numbers.contains(&m.number));
}

/// Takes the message off that panel, or off the list once it was seen.
pub fn clear(panel: &str) {
    all().retain(|m| !m.message.panel.eq_ignore_ascii_case(panel));
}

pub fn list() -> Vec<PanelMessage> {
    let mut messages = all();
    messages.retain(|m| !m.message.state.read() || m.since.elapsed() < SEEN_STAYS);
    messages.iter().map(|m| m.message.clone()).collect()
}

/// What the panel with this chip id is told with each heartbeat.
pub(crate) fn line(panel: &str, program: u32) -> String {
    if program < MESSAGE_PROGRAM || panel.is_empty() {
        return String::new();
    }
    let mut messages = all();
    match messages.iter_mut().find(|m| m.message.panel.eq_ignore_ascii_case(panel) && m.message.state != MessageState::Seen) {
        Some(kept) => {
            if kept.message.state == MessageState::Waiting {
                kept.now(MessageState::Shown);
            }
            format!("MSG:{}\t{}\n", kept.number, kept.message.text)
        }
        None => "MSG:\n".into(),
    }
}

/// Somebody tapped message `number` on the panel with this chip id. False when it was no longer there, which is fine:
/// the panel says so more than once, and the booth may have taken it back.
pub(crate) fn seen(panel: &str, number: &str) -> bool {
    let mut messages = all();
    let kept = messages.iter_mut().find(|m| m.message.panel.eq_ignore_ascii_case(panel) && m.number.to_string() == number);
    match kept {
        Some(kept) if kept.message.state != MessageState::Seen => {
            kept.now(MessageState::Seen);
            true
        }
        _ => false,
    }
}

/// The window shows what is waiting at the Mac.
pub fn shown_here() {
    for kept in all().iter_mut().filter(|m| m.message.panel == MAC && m.message.state == MessageState::Waiting) {
        kept.now(MessageState::Shown);
    }
}

/// Somebody at the Mac has read it, and may say that somebody is coming: the phone it came from shows that.
pub fn seen_here(number: u32, coming: bool) {
    let mut messages = all();
    if let Some(kept) = messages.iter_mut().find(|m| m.message.panel == MAC && m.number == number && !m.message.state.read()) {
        kept.now(if coming { MessageState::Coming } else { MessageState::Seen });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(panel: &str) -> Option<MessageState> {
        list().into_iter().find(|m| m.panel == panel).map(|m| m.state)
    }

    #[test]
    fn messages_wait_at_the_mac_side_by_side() {
        let here = || list().into_iter().filter(|m| m.panel == MAC).collect::<Vec<_>>();
        let first = send_to(&[MAC], "유아실로 와 주세요").unwrap()[0];
        assert!(send_to(&[MAC, "MSG0TEST0009"], "유아실").is_err(), "a panel could not draw it");
        let second = send_to(&[MAC], "Second").unwrap()[0];
        assert_eq!(here().iter().map(|m| (m.number, m.state)).collect::<Vec<_>>(), [(first, MessageState::Waiting), (second, MessageState::Waiting)]);
        shown_here();
        seen_here(second, true);
        seen_here(second, false);
        assert_eq!(here().iter().map(|m| m.state).collect::<Vec<_>>(), [MessageState::Shown, MessageState::Coming], "the first answer stands");
        // A full list lets go of what was read before what was not.
        for n in 0..4 {
            send_to(&[MAC], &format!("More {n}")).unwrap();
        }
        let list = here();
        assert!(list.len() == AT_THE_MAC && list[0].number == first && list.iter().all(|m| m.number != second));
        take_back(&list.iter().map(|m| m.number).collect::<Vec<_>>());
        assert!(here().is_empty());
    }

    #[test]
    fn a_message_stays_until_it_is_seen() {
        let (nursery, lobby) = ("MSG0TEST0001", "MSG0TEST0002");
        assert_eq!(line(nursery, 47), "MSG:\n");
        send(nursery, "  Parent needed\n in the  nursery ").unwrap();
        assert_eq!(state(nursery), Some(MessageState::Waiting));
        assert_eq!(line(nursery, 46), "", "an older panel would not know the line");
        assert_eq!(state(nursery), Some(MessageState::Waiting));
        let told = line(nursery, 47);
        let number = told.strip_prefix("MSG:").unwrap().strip_suffix("\tParent needed in the nursery\n").unwrap().to_owned();
        assert_eq!(state(nursery), Some(MessageState::Shown));
        assert_eq!(line(nursery, 47), told, "again with every heartbeat");
        assert_eq!(line(lobby, 47), "MSG:\n", "nobody else gets it");

        assert!(!seen(lobby, &number) && !seen(nursery, "1") && !seen(nursery, ""));
        assert!(seen(&nursery.to_lowercase(), &number));
        assert!(!seen(nursery, &number), "said again: fine, and nothing new");
        assert_eq!((state(nursery), line(nursery, 47).as_str()), (Some(MessageState::Seen), "MSG:\n"));

        // A new one has a new number, so the panel does not take it for the one it closed.
        send(nursery, "All clear").unwrap();
        assert!(!line(nursery, 47).contains(&number));
        clear(nursery);
        assert_eq!((state(nursery), line(nursery, 47).as_str()), (None, "MSG:\n"));
    }

    #[test]
    fn only_what_a_panel_can_draw() {
        assert_eq!(drawable("Lucía’s mom — “now”…", false).unwrap(), "Lucía's mom - \"now\"...");
        assert_eq!(drawable("two\tlines\nhere", false).unwrap(), "two lines here");
        for wrong in ["", " \n", "보호자", "Now 🙂", &"x".repeat(MESSAGE_LENGTH + 1)] {
            assert!(drawable(wrong, false).is_err(), "{wrong}");
        }
        assert!(drawable(&"ñ".repeat(MESSAGE_LENGTH), false).is_ok());
        assert!(send("", "Hello").is_err());
    }

    #[test]
    fn one_text_goes_to_several_panels_or_to_none() {
        let panels = ["AAAA00000001", "AAAA00000002", "AAAA00000003"];
        let mine = || list().into_iter().filter(|m| m.panel.starts_with("AAAA0000")).collect::<Vec<_>>();
        assert!(send_to(&["AAAA00000001", ""], "Come").is_err());
        assert!(send_to(&panels, "\u{4F60}").is_err());
        assert!(send_to(&[] as &[&str], "Come").is_err());
        assert!(mine().is_empty(), "nothing went anywhere");
        send_to(&panels, "Come").unwrap();
        let lines: Vec<String> = panels.iter().map(|p| line(p, MESSAGE_PROGRAM)).collect();
        assert!(lines.iter().all(|l| l.ends_with("\tCome\n")));
        let numbers: std::collections::HashSet<&str> = lines.iter().map(|l| &l[4..l.find('\t').unwrap()]).collect();
        assert_eq!(numbers.len(), 3, "each its own, so a tap on one closes only that one");
        assert!(seen(panels[1], lines[1][4..].split('\t').next().unwrap()));
        assert_eq!(mine().iter().filter(|m| m.state == MessageState::Seen).count(), 1);
        panels.iter().for_each(|p| clear(p));
        assert!(mine().is_empty());
    }
}
