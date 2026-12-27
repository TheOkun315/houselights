use serde_json::json;

use super::api::{best, fold};
use super::stand_in::{Item, Quirks, StandIn, service};
use super::*;
use crate::OutputSelection;
use crate::osc::OscServer;
use crate::show::{Fixture, OscSettings, ProPresenterHow as How, ProPresenterKind as Kind, Scene, Values};

fn rule(kind: Kind, how: How, text: &str, scene: &str) -> ProPresenterRule {
    ProPresenterRule { kind, how, text: text.into(), action: fire(scene) }
}

fn fire(scene: &str) -> Action {
    Action::FireScene { scene: scene.into(), fade: Some(0.0) }
}

fn showing(header: &str, item: &str, group: &str, label: &str) -> Showing {
    Showing { header: header.into(), item: item.into(), presentation: item.into(), group: group.into(), label: label.into(), library: "Songs".into(), ..Default::default() }
}

/// A show with these rules. Its scenes are one at a time, but "chorus" adds to the others.
fn with(rules: &[ProPresenterRule]) -> Show {
    let scene = |id: &str| Scene { id: id.into(), name: id.to_uppercase(), solo: id != "chorus", ..Default::default() };
    Show {
        scenes: ["worship", "sermon", "blue", "chorus"].map(scene).into(),
        pro_presenter: ProPresenterSettings { rules: rules.to_vec(), ..Default::default() },
        ..Default::default()
    }
}

fn live(scenes: &[&str]) -> Live {
    Live { scenes: scenes.iter().map(|s| (*s).to_owned()).collect(), ..Default::default() }
}

#[test]
fn names_fit_without_capitals_accents_or_extra_spaces() {
    assert_eq!(fold("  ADORACIÓN   y Alabanza "), "adoracion y alabanza");
    assert_eq!(fold("Thờ phượng"), fold("THO PHUONG"));
    assert_eq!(fold("찬양 1"), "찬양 1");
    let rules = [rule(Kind::Header, How::Is, "adoracion", "worship")];
    assert_eq!(best(&rules, &showing("Adoración", "", "", "")), Some(0));
    assert_eq!(best(&rules, &showing("Adoración 2", "", "", "")), None, "is means the whole name");
    // Songs number their groups, so Chorus takes Chorus 2, but Verse 1 only itself.
    let rules = [rule(Kind::Group, How::Is, "Chorus", "a"), rule(Kind::Group, How::Is, "Verse 1", "b")];
    assert_eq!(best(&rules, &showing("", "", "CHORUS 2", "")), Some(0));
    assert_eq!(best(&rules, &showing("", "", "Verse 1", "")), Some(1));
    assert_eq!(best(&rules, &showing("", "", "Verse 2", "")), None);
    assert_eq!(best(&[rule(Kind::Header, How::Contains, "  ", "a")], &showing("x", "", "", "")), None, "a rule without words fits nothing");
}

#[test]
fn the_name_closest_to_the_slide_wins() {
    let rules = [
        rule(Kind::Library, How::Is, "Songs", "library"),
        rule(Kind::Header, How::Is, "Worship", "header"),
        rule(Kind::Item, How::Contains, "Song", "some song"),
        rule(Kind::Item, How::Contains, "Amazing Song", "that song"),
        rule(Kind::Item, How::Is, "Amazing Song (short)", "that very song"),
        rule(Kind::Group, How::Is, "Chorus", "group"),
        rule(Kind::Label, How::Is, "GO", "label"),
    ];
    let at = |s: &Showing| best(&rules, s).map(|i| match &rules[i].action { Action::FireScene { scene, .. } => scene.clone(), _ => String::new() });
    assert_eq!(at(&showing("Worship", "Amazing Song", "Chorus", "go")).as_deref(), Some("label"));
    assert_eq!(at(&showing("Worship", "Amazing Song", "Chorus", "")).as_deref(), Some("group"));
    assert_eq!(at(&showing("Worship", "Amazing Song", "Verse", "")).as_deref(), Some("that song"));
    assert_eq!(at(&showing("Worship", "Amazing Song (short)", "", "")).as_deref(), Some("that very song"));
    assert_eq!(at(&showing("Worship", "Another Song", "", "")).as_deref(), Some("some song"));
    assert_eq!(at(&showing("Worship", "Psalm", "", "")).as_deref(), Some("header"));
    assert_eq!(at(&showing("", "Psalm", "", "")).as_deref(), Some("library"));
}

#[test]
fn a_scene_pressed_by_hand_holds_until_another_rule_fits() {
    let rules = [rule(Kind::Header, How::Is, "Worship", "worship"), rule(Kind::Header, How::Is, "Message", "sermon")];
    let show = with(&rules);
    let mut memory = Memory::default();
    let slide = |n| Some(("p".to_owned(), n));
    // Already on screen when LightUsher starts: only noted.
    assert_eq!(memory.moved(&show, &showing("Worship", "A", "", ""), slide(0), &live(&[]), false).1, Step::Noted(0));
    assert_eq!(memory.moved(&show, &showing("Worship", "A", "", ""), slide(1), &live(&["blue"]), true).1, Step::Stay);
    assert_eq!(memory.moved(&show, &showing("Worship", "B", "", ""), slide(0), &live(&["blue"]), true).1, Step::Stay, "the same rule: the scene pressed by hand holds");
    assert_eq!(memory.moved(&show, &showing("Message", "Talk", "", ""), slide(0), &live(&["blue"]), true).1, Step::Do(1));
    // Something no rule fits leaves the lights alone, and coming back does not start the scene again.
    assert_eq!(memory.moved(&show, &showing("", "Notice", "", ""), slide(0), &live(&["sermon"]), true).1, Step::Stay);
    assert_eq!(memory.moved(&show, &showing("Message", "Talk", "", ""), slide(4), &live(&["sermon", "spot"]), true).1, Step::Already(1));
    // Unless someone stopped it.
    memory.moved(&show, &showing("", "Notice", "", ""), slide(0), &live(&["blue"]), true).1;
    assert_eq!(memory.moved(&show, &showing("Message", "Talk", "", ""), slide(4), &live(&["blue"]), true).1, Step::Do(1));
}

#[test]
fn a_scene_that_was_partly_taken_over_by_another_rule_starts_again() {
    // The chorus's scene sets only the back lights, so WORSHIP still counts as on when the verse comes back.
    let rules = [rule(Kind::Group, How::Is, "Chorus", "chorus"), rule(Kind::Header, How::Is, "Worship", "worship")];
    let show = with(&rules);
    let mut memory = Memory::default();
    assert_eq!(memory.moved(&show, &showing("Worship", "A", "Verse", ""), None, &live(&[]), true).1, Step::Do(1));
    assert_eq!(memory.moved(&show, &showing("Worship", "A", "Chorus", ""), None, &live(&["worship"]), true).1, Step::Do(0));
    assert_eq!(memory.moved(&show, &showing("Worship", "A", "Verse", ""), None, &live(&["worship", "chorus"]), true).1, Step::Do(1));
}

#[test]
fn a_label_acts_on_every_new_slide_that_has_it() {
    let rules = [ProPresenterRule { kind: Kind::Label, how: How::Is, text: "GO".into(), action: Action::Go }];
    let show = with(&rules);
    let mut memory = Memory::default();
    let mut on = |slide, label: &str| memory.moved(&show, &showing("", "A", "", label), Some(("p".into(), slide)), &live(&[]), true).1;
    assert_eq!(on(1, "go"), Step::Do(0));
    assert_eq!(on(1, "go"), Step::Stay, "still the same slide");
    assert_eq!(on(2, "go"), Step::Do(0));
    assert_eq!(on(3, ""), Step::Stay);
    assert_eq!(on(4, "GO "), Step::Do(0));
}

#[test]
fn nothing_ends_a_panic() {
    let rules = [rule(Kind::Header, How::Is, "Worship", "worship"), rule(Kind::Header, How::Is, "Message", "sermon")];
    let show = with(&rules);
    let mut memory = Memory::default();
    memory.moved(&show, &showing("Worship", "A", "", ""), None, &live(&[]), true).1;
    let panic = Live { panic: true, ..live(&["worship"]) };
    assert_eq!(memory.moved(&show, &showing("Message", "B", "", ""), None, &panic, true).1, Step::Held(1, "Panic is on, so nothing was started"));
    assert_eq!(memory.moved(&show, &showing("Message", "B", "", ""), None, &live(&["worship"]), true).1, Step::Stay, "nor starts something when it ends");
    assert_eq!(memory.moved(&show, &showing("Worship", "C", "", ""), None, &live(&["blue"]), true).1, Step::Do(0));
    // The same for "Only by hand".
    let by_hand = Live { by_hand: true, ..live(&["worship"]) };
    assert!(matches!(memory.moved(&show, &showing("Message", "B", "", ""), None, &by_hand, true), (None, Step::Held(1, why)) if why.contains("Only by hand")));
    assert_eq!(memory.moved(&show, &showing("Message", "B", "", ""), None, &live(&["worship"]), true).1, Step::Stay);
}

#[test]
fn a_scene_added_for_the_chorus_goes_out_with_it() {
    let rules = [rule(Kind::Group, How::Is, "Chorus", "chorus"), rule(Kind::Item, How::Is, "Talk", "sermon")];
    let show = with(&rules);
    let mut memory = Memory::default();
    let mut on = |item: &str, group: &str, scenes: &[&str]| memory.moved(&show, &showing("", item, group, ""), None, &live(scenes), true);
    assert_eq!(on("Song", "Chorus", &["blue"]), (None, Step::Do(0)));
    // No rule fits the verse, so only the chorus's scene goes; the one pressed by hand stays.
    assert_eq!(on("Song", "Verse", &["blue", "chorus"]), (Some("chorus".into()), Step::Stay));
    assert_eq!(on("Song", "Chorus", &["blue"]), (None, Step::Do(0)));
    // Stopped by hand meanwhile: nothing left to stop.
    assert_eq!(on("Song", "Verse", &["blue"]), (None, Step::Stay));
    // Already on by hand before the chorus: not ours to stop.
    assert_eq!(on("Song", "Chorus", &["blue", "chorus"]), (None, Step::Already(0)));
    assert_eq!(on("Talk", "", &["blue", "chorus"]), (None, Step::Do(1)));
    // One at a time: the next scene replaces it, and without a rule it stays.
    assert_eq!(on("Notice", "", &["sermon"]), (None, Step::Stay));
    assert_eq!(on("Song", "Chorus", &["sermon"]), (None, Step::Do(0)));
    assert_eq!(on("Talk", "", &["sermon", "chorus"]), (Some("chorus".into()), Step::Do(1)));
}

#[test]
fn addresses_as_people_type_them() {
    let at = |host: &str, port| place(&ProPresenterSettings { host: host.into(), port, ..Default::default() });
    assert_eq!(at("", 0), (String::new(), None));
    assert_eq!(at(" localhost ", 50001), (String::new(), Some(50001)));
    assert_eq!(at("127.0.0.1:50001", 0), (String::new(), Some(50001)));
    assert_eq!(at("http://10.0.0.5:1025/v1", 0), ("10.0.0.5".into(), Some(1025)));
    assert_eq!(at("booth-mac.local", 50001), ("booth-mac.local".into(), Some(50001)));
    assert_eq!(at("10.0.0.5:1025", 50001), ("10.0.0.5".into(), Some(50001)), "the port typed for itself counts");
    assert_eq!(at("fe80::1", 50001), ("fe80::1".into(), Some(50001)));
    assert_eq!(at("10.0.0.5", 0), ("10.0.0.5".into(), None));
}

#[test]
fn ports_from_lsof() {
    assert_eq!(ports("p812\nf41\nn*:50001\nf42\nn127.0.0.1:59104\nf43\nn[::1]:50001\n"), [50001, 59104]);
    assert_eq!(ports(""), [0u16; 0]);
}

/// The names for a slide of the stand-in's service, as LightUsher reads them.
fn read(stand_in: &StandIn) -> Showing {
    let mut session = Session::open(http::addresses("localhost", stand_in.port).remove(0)).unwrap();
    while !session.wait().unwrap() {}
    session.deck.showing()
}

#[test]
fn a_song_played_in_an_arrangement_names_the_right_group() {
    let stand_in = StandIn::start(0, service()).unwrap();
    // Verse 1 (two slides), chorus, verse 2, chorus, blank.
    let groups = ["Verse 1", "Verse 1", "Chorus", "Verse 2", "Chorus", "Blank"];
    for quirks in [Quirks::default(), Quirks { no_ids: true, ..Default::default() }] {
        stand_in.stage().quirks = quirks.clone();
        for (slide, group) in groups.iter().enumerate() {
            stand_in.press(4, slide);
            let showing = read(&stand_in);
            // Without ids nothing says which arrangement plays, so the words on screen decide; the empty slide has none,
            // and its number is past the end of the song as it stands.
            let expected = if quirks.no_ids && *group == "Blank" { "" } else { group };
            assert_eq!(showing.group, expected, "slide {slide}, {quirks:?}");
            assert_eq!((showing.header.as_str(), showing.library.as_str(), showing.playlist.as_str()), ("Worship", "Songs", "This week"));
        }
    }
}

#[test]
fn what_is_on_when_the_playlist_and_the_slide_disagree() {
    let stand_in = StandIn::start(0, service()).unwrap();
    let mut session = Session::open(http::addresses("localhost", stand_in.port).remove(0)).unwrap();
    let mut next = |press: &dyn Fn()| {
        press();
        std::thread::sleep(Duration::from_millis(30));
        while !session.wait().unwrap() {}
        session.deck.showing()
    };
    // An item from Planning Center goes by another name than its presentation.
    let showing = next(&|| stand_in.press(5, 0));
    assert_eq!((showing.item.as_str(), showing.presentation.as_str(), showing.header.as_str()), ("Second Song [Key of A]", "Second Song", "Worship"));
    // A video of the playlist: the slide before it no longer counts, though ProPresenter still names it.
    let showing = next(&|| stand_in.press(2, 0));
    assert_eq!((showing.item.as_str(), showing.header.as_str(), showing.group.as_str()), ("Countdown.mp4", "Before the service", ""));
    let showing = next(&|| stand_in.press(7, 1));
    assert_eq!((showing.header.as_str(), showing.label.as_str(), showing.library.as_str()), ("Message", "LIGHTS UP", "Talks"));
}

#[test]
fn a_presentation_opened_from_the_library_has_no_header() {
    let now = Instant::now();
    let later = now + Duration::from_secs(30);
    let mut deck = Deck::default();
    let slide = |uuid: &str, name: &str| json!({"presentation_index": {"index": 0, "presentation_id": {"uuid": uuid, "name": name, "index": 0}}});
    let item = json!({"presentation": {"playlist": {"uuid": "p", "name": "Week", "index": 0}, "item": {"uuid": "i1", "name": "Song", "index": 1}}});
    let list = json!({"id": {"uuid": "p", "name": "Week", "index": 0}, "items": [
        {"id": {"uuid": "", "name": "Worship", "index": 0}, "type": "header"},
        {"id": {"uuid": "i1", "name": "Song", "index": 1}, "type": "presentation"}]});
    deck.take("presentation/slide_index", &slide("a", "Song"), now);
    deck.take("playlist/active", &item, now);
    deck.take("playlist", &list, now);
    assert_eq!(deck.showing().header, "Worship");
    // Half a minute later, a notice from the library: ProPresenter still names the playlist's last item.
    assert!(deck.take("presentation/slide_index", &slide("b", "Notice"), later));
    let showing = deck.showing();
    assert_eq!((showing.presentation.as_str(), showing.item.as_str(), showing.header.as_str()), ("Notice", "", ""));
    // Cleared: nothing on, and nothing to say about it.
    deck.take("presentation/slide_index", &json!({"presentation_index": null}), later);
    deck.take("playlist/active", &json!({"presentation": null, "announcements": null}), later);
    assert_eq!(deck.showing(), Showing::default());
    assert!(!deck.take("playlist/active", &json!({}), later), "the same again is nothing new");
}

#[test]
fn a_slide_pressed_after_a_video_counts_again() {
    let now = Instant::now();
    let at = |seconds| now + Duration::from_secs(seconds);
    let mut deck = Deck::default();
    let slide = |n: usize| json!({"presentation_index": {"index": n, "presentation_id": {"uuid": "a", "name": "Song", "index": 0}}});
    let item = |id: &str, name: &str, n: usize| json!({"presentation": {"playlist": {"uuid": "p", "name": "Week", "index": 0}, "item": {"uuid": id, "name": name, "index": n}}});
    deck.take("playlist", &json!({"id": {"uuid": "p", "name": "Week", "index": 0}, "items": [
        {"id": {"uuid": "i1", "name": "Song", "index": 0}, "type": "presentation", "presentation_info": {"presentation_uuid": "a"}},
        {"id": {"uuid": "i2", "name": "Clip", "index": 1}, "type": "media"}]}), now);
    deck.take("presentation/slide_index", &slide(0), now);
    deck.take("playlist/active", &item("i1", "Song", 0), now);
    deck.take("playlist/active", &item("i2", "Clip", 1), at(60));
    assert_eq!((deck.showing().item.as_str(), deck.showing().presentation.as_str()), ("Clip", ""));
    // The song's next slide, though it is the presentation that was on before the video.
    deck.take("presentation/slide_index", &slide(1), at(90));
    assert_eq!((deck.showing().item.as_str(), deck.showing().presentation.as_str()), ("", "Song"));
}

#[test]
fn another_playlist_brings_its_own_headers() {
    let now = Instant::now();
    let mut deck = Deck::default();
    let item = |playlist: &str| json!({"presentation": {"playlist": {"uuid": playlist, "name": playlist, "index": 0}, "item": {"uuid": "", "name": "Welcome", "index": 1}}});
    let list = |playlist: &str, header: &str| json!({"id": {"uuid": playlist, "name": playlist, "index": 0}, "items": [
        {"id": {"uuid": "", "name": header, "index": 0}, "type": "header"},
        {"id": {"uuid": "", "name": "Welcome", "index": 1}, "type": "presentation"}]});
    deck.take("playlist/active", &item("morning"), now);
    deck.take("playlist", &list("morning", "Before the service"), now);
    assert_eq!(deck.showing().header, "Before the service");
    deck.take("playlist/active", &item("evening"), now);
    assert_eq!((deck.showing().item.as_str(), deck.showing().header.as_str()), ("Welcome", ""), "the morning's header says nothing about the evening");
    deck.take("playlist", &list("evening", "Welcome"), now);
    assert_eq!(deck.showing().header, "Welcome");
    // The same name twice, and neither an id nor a number: there is no telling which one is on.
    let twice = json!({"id": {"uuid": "evening", "name": "evening", "index": 0}, "items": [
        {"id": {"uuid": "", "name": "Start", "index": 0}, "type": "header"}, {"id": {"uuid": "", "name": "Clip", "index": 1}, "type": "media"},
        {"id": {"uuid": "", "name": "End", "index": 2}, "type": "header"}, {"id": {"uuid": "", "name": "Clip", "index": 3}, "type": "media"}]});
    deck.take("playlist", &twice, now);
    let clip = |index: Value| json!({"presentation": {"playlist": {"uuid": "evening", "name": "evening", "index": 0}, "item": {"uuid": "", "name": "Clip", "index": index}}});
    deck.take("playlist/active", &clip(Value::Null), now);
    assert_eq!((deck.showing().item.as_str(), deck.showing().header.as_str()), ("Clip", ""));
    deck.take("playlist/active", &clip(json!(3)), now);
    assert_eq!(deck.showing().header, "End");
}

#[test]
fn two_songs_with_the_same_name() {
    // The playlist has the song twice, in two versions, and "the presentation on" still answers with the one before.
    let stand_in = StandIn::start(0, service()).unwrap();
    {
        let mut stage = stand_in.stage();
        stage.quirks.behind = true;
        let Item::Slides { name, groups, .. } = &mut stage.playlist[5] else { panic!() };
        (*name, groups[0].0) = ("Amazing Song", "Intro");
    }
    stand_in.press(4, 0);
    let mut session = Session::open(http::addresses("localhost", stand_in.port).remove(0)).unwrap();
    while !session.wait().unwrap() {}
    assert_eq!(session.deck.showing().group, "Verse 1");
    stand_in.press(5, 0);
    std::thread::sleep(Duration::from_millis(30));
    while !session.wait().unwrap() {}
    let showing = session.deck.showing();
    assert_eq!((showing.presentation.as_str(), showing.group.as_str()), ("Amazing Song", "Intro"));
}

#[test]
fn a_presentation_edited_while_it_is_on() {
    let stand_in = StandIn::start(0, service()).unwrap();
    stand_in.press(4, 0);
    let mut session = Session::open(http::addresses("localhost", stand_in.port).remove(0)).unwrap();
    while !session.wait().unwrap() {}
    assert_eq!(session.deck.showing().group, "Verse 1");
    // Another slide at the end of the first verse. By its number it would be the chorus of the song as it was.
    {
        let mut stage = stand_in.stage();
        let Item::Slides { groups, .. } = &mut stage.playlist[4] else { panic!() };
        groups[0].1.push(("STROBE", "New line"));
    }
    stand_in.press(4, 2);
    std::thread::sleep(Duration::from_millis(30));
    while !session.wait().unwrap() {}
    let showing = session.deck.showing();
    assert_eq!((showing.group.as_str(), showing.label.as_str()), ("Verse 1", "STROBE"));

    // As long as it cannot be read again, it says nothing rather than something wrong.
    stand_in.stage().quirks.unready = usize::MAX;
    {
        let mut stage = stand_in.stage();
        let Item::Slides { groups, .. } = &mut stage.playlist[4] else { panic!() };
        groups[0].1.push(("", "Newer line"));
    }
    stand_in.press(4, 3);
    std::thread::sleep(Duration::from_millis(30));
    while !session.wait().unwrap() {}
    let showing = session.deck.showing();
    assert_eq!((showing.item.as_str(), showing.group.as_str(), showing.label.as_str()), ("Amazing Song", "", ""));
}

#[test]
fn a_refusal_without_end() {
    // Some other program on that port: it refuses, and goes on about it for ever.
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            use std::io::Write;
            let mut asked = [0u8; 2048];
            let _ = stream.read(&mut asked);
            if asked.starts_with(b"GET /version") {
                let about = r#"{"host_description": "Other", "api_version": "v1"}"#;
                let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{about}", about.len());
                continue;
            }
            let _ = write!(stream, "HTTP/1.1 400 No\r\nTransfer-Encoding: chunked\r\n\r\n");
            let piece = "x".repeat(4096);
            while write!(stream, "1000\r\n{piece}\r\n").is_ok() {}
        }
    });
    let started = Instant::now();
    let problem = Session::open(http::addresses("localhost", port).remove(0)).err().flatten();
    assert_eq!(problem.as_deref(), Some(TOO_OLD));
    assert!(started.elapsed() < Duration::from_secs(2), "it read on for {:?}", started.elapsed());
}

struct Rigged {
    engine: Arc<Engine>,
    osc: OscServer,
    link: ProPresenterLink,
}

impl Rigged {
    fn on(port: u16, rules: Vec<ProPresenterRule>) -> Self {
        let dimmer = |id: &str| Fixture { id: id.into(), name: id.into(), profile: "generic-dimmer".into(), address: 1, ..Default::default() };
        let scene = |id: &str, level: u8| Scene {
            id: id.into(), name: id.to_uppercase(), fade: 0.0, solo: true,
            look: [("a".to_owned(), Values::from([("Dimmer".to_owned(), level)]))].into(), ..Default::default()
        };
        let show = Show {
            fixtures: vec![dimmer("a")],
            scenes: vec![scene("worship", 200), scene("sermon", 120), scene("chorus", 255), scene("blue", 50)],
            osc: OscSettings { enabled: false, ..Default::default() },
            pro_presenter: ProPresenterSettings { enabled: true, port, rules, ..Default::default() },
            ..Default::default()
        };
        // Art-Net to this Mac only, so the test never touches a real interface.
        let output = OutputSelection::ArtNet { address: std::net::Ipv4Addr::LOCALHOST, universe: 0 };
        let engine = Arc::new(Engine::start(output, Arc::new(show), None).unwrap());
        let osc = OscServer::start(&engine).unwrap();
        let link = ProPresenterLink::start(&engine, osc.recorder()).unwrap();
        Self { engine, osc, link }
    }

    fn state(&self) -> ProPresenterState {
        self.link.state(&self.engine.show())
    }

    fn until(&self, what: &str, done: impl Fn(&Self) -> bool) {
        let until = Instant::now() + Duration::from_secs(8);
        while !done(self) {
            assert!(Instant::now() < until, "{what}: {:?}, scenes {:?}, log {:?}", self.state(), self.engine.live().scenes, self.osc.log());
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// Connected, and past its first look at what is showing, which it only notes.
    fn connected(&self) {
        self.until("connected", |r| r.state().link == Link::Connected);
        std::thread::sleep(Duration::from_millis(300));
    }

    fn scenes(&self) -> Vec<String> {
        self.engine.live().scenes.clone()
    }

    fn light(&self, id: &str) -> f32 {
        self.engine.live().fixtures.get(id).map_or(0.0, |f| f.brightness)
    }

    fn change(&self, f: impl FnOnce(&mut Show)) {
        let mut show = (*self.engine.show()).clone();
        f(&mut show);
        self.engine.set_show(Arc::new(show)).unwrap();
    }
}

fn service_rules() -> Vec<ProPresenterRule> {
    vec![
        rule(Kind::Header, How::Is, "Worship", "worship"),
        rule(Kind::Header, How::Is, "Message", "sermon"),
        rule(Kind::Group, How::Is, "Chorus", "chorus"),
    ]
}

#[test]
fn a_service_runs_its_scenes() {
    // Every version it may meet, and messages cut into bits.
    for quirks in [
        Quirks::default(),
        Quirks { bits: true, ..Default::default() },
        Quirks { first_names: true, no_clock: true, ..Default::default() },
        Quirks { no_ids: true, ..Default::default() },
    ] {
        let stand_in = StandIn::start(0, service()).unwrap();
        stand_in.stage().quirks = quirks.clone();
        stand_in.press(4, 0);
        let rig = Rigged::on(stand_in.port, service_rules());
        rig.until("the slide", |r| !r.state().showing.presentation.is_empty());
        rig.connected();
        let state = rig.state();
        assert_eq!((state.version.as_str(), state.showing.group.as_str()), ("ProPresenter 21.4 (stand-in)", "Verse 1"));
        // The first published version gave only the item's name, not its playlist, so there are no headers with it.
        let headers = !quirks.first_names;
        assert_eq!(state.rule, headers.then_some(0));
        assert!(rig.scenes().is_empty(), "already showing at the start: {:?}", rig.scenes());
        stand_in.press(4, 2);
        rig.until("the chorus", |r| r.scenes() == ["chorus"]);
        stand_in.press(4, 3);
        rig.until("the verse on screen", |r| r.state().showing.group == "Verse 2");
        if headers {
            rig.until("the verse", |r| r.scenes() == ["worship"]);
            stand_in.press(7, 0);
            rig.until("the talk", |r| r.scenes() == ["sermon"]);
        }
        stand_in.press(9, 0);
        // Without headers nothing took over from the chorus, so it is on already.
        let said = if headers { "Start CHORUS" } else { "Already on (Start CHORUS)" };
        rig.until("a chorus with a number", |r| r.osc.log().iter().any(|l| l.from == "ProPresenter" && l.message == "Chorus 2 in Last Song" && l.result == said && l.ok));
        rig.until("the chorus again", |r| r.scenes() == ["chorus"]);
    }
}

#[test]
fn a_header_named_late_starts_nothing_either() {
    // The slide is on when LightUsher starts, but ProPresenter is still too busy to list the playlist.
    let stand_in = StandIn::start(0, service()).unwrap();
    stand_in.stage().quirks.busy = 2;
    stand_in.press(4, 0);
    let rig = Rigged::on(stand_in.port, service_rules());
    rig.until("the header", |r| r.state().rule == Some(0));
    std::thread::sleep(Duration::from_millis(200));
    assert!(rig.scenes().is_empty(), "already showing at the start: {:?}", rig.scenes());
    assert!(rig.osc.log().iter().any(|l| l.result.starts_with("Already showing")), "{:?}", rig.osc.log());
    // From the next move on it follows.
    stand_in.press(7, 0);
    rig.until("the talk", |r| r.scenes() == ["sermon"]);
}

#[test]
fn nothing_flashes_by_while_a_name_is_missing() {
    // The chorus is pressed first, and which group it is comes late: the header's scene does not start before it.
    let stand_in = StandIn::start(0, service()).unwrap();
    let rig = Rigged::on(stand_in.port, service_rules());
    rig.connected();
    stand_in.stage().quirks.unready = 3;
    stand_in.press(4, 2);
    rig.until("the chorus", |r| r.scenes() == ["chorus"]);
    let log = rig.osc.log();
    assert!(!log.iter().any(|l| l.result == "Start WORSHIP"), "{log:?}");
    // A name that never comes holds nothing up for long: the header's scene starts by itself.
    stand_in.stage().quirks.unready = usize::MAX;
    let pressed = Instant::now();
    stand_in.press(5, 2);
    rig.until("the header", |r| r.scenes() == ["worship"]);
    assert!(pressed.elapsed() < Duration::from_secs(2), "{:?}", pressed.elapsed());
}

#[test]
fn turned_off_while_an_answer_is_on_its_way() {
    let stand_in = StandIn::start(0, service()).unwrap();
    let rig = Rigged::on(stand_in.port, service_rules());
    rig.connected();
    stand_in.press(4, 0);
    rig.until("worship", |r| r.scenes() == ["worship"]);
    stand_in.stage().quirks.slow = 500;
    stand_in.press(7, 0);
    std::thread::sleep(Duration::from_millis(250));
    rig.change(|s| s.pro_presenter.enabled = false);
    rig.until("off", |r| r.state().link == Link::Off);
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(rig.scenes(), ["worship"], "{:?}", rig.osc.log());
}

#[test]
fn a_scene_started_again_by_hand_is_no_longer_its_own() {
    let stand_in = StandIn::start(0, service()).unwrap();
    let rig = Rigged::on(stand_in.port, vec![rule(Kind::Group, How::Is, "Chorus", "chorus")]);
    rig.change(|s| s.scenes[2].solo = false);
    rig.connected();
    stand_in.press(4, 2);
    rig.until("the chorus", |r| r.scenes() == ["chorus"]);
    std::thread::sleep(Duration::from_millis(250));
    // Off and on again by hand: from now on it is the operator's.
    rig.engine.perform(Action::ReleaseScene { scene: "chorus".into(), fade: Some(0.0) }).unwrap();
    rig.until("off", |r| r.scenes().is_empty());
    std::thread::sleep(Duration::from_millis(250));
    rig.engine.perform(fire("chorus")).unwrap();
    rig.until("on again", |r| r.scenes() == ["chorus"]);
    stand_in.press(4, 3);
    rig.until("the verse on screen", |r| r.state().showing.group == "Verse 2");
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(rig.scenes(), ["chorus"]);
}

#[test]
fn a_scene_added_for_the_chorus_leaves_without_a_blink() {
    let stand_in = StandIn::start(0, service()).unwrap();
    let own_time = |kind, text: &str, scene: &str| ProPresenterRule { kind, how: How::Is, text: text.into(), action: Action::FireScene { scene: scene.into(), fade: None } };
    let rig = Rigged::on(stand_in.port, vec![own_time(Kind::Header, "Worship", "worship"), own_time(Kind::Group, "Chorus", "chorus")]);
    rig.change(|s| {
        // The chorus adds a second light, and goes out at once; the verse comes back slowly.
        s.fixtures.push(Fixture { id: "b".into(), address: 2, ..s.fixtures[0].clone() });
        s.scenes[0].fade = 1.0;
        (s.scenes[2].solo, s.scenes[2].fade_out) = (false, Some(0.0));
        let look = s.scenes[2].look["a"].clone();
        s.scenes[2].look.insert("b".into(), look);
    });
    rig.connected();
    stand_in.press(4, 0);
    rig.until("the verse", |r| r.light("a") > 0.75);
    stand_in.press(4, 2);
    rig.until("the chorus", |r| r.light("a") == 1.0 && r.light("b") == 1.0);
    let lowest = std::cell::Cell::new(1.0f32);
    stand_in.press(4, 3);
    rig.until("the verse again", |r| {
        lowest.set(lowest.get().min(r.light("a")));
        r.light("b") == 0.0 && r.light("a") < 0.79
    });
    assert!(lowest.get() > 0.77, "the light both use blinked: down to {}", lowest.get());
    assert_eq!(rig.scenes(), ["worship"]);
}

#[test]
fn a_lost_connection_holds_the_lights_and_then_catches_up() {
    let stand_in = StandIn::start(0, service()).unwrap();
    let rig = Rigged::on(stand_in.port, service_rules());
    rig.connected();
    stand_in.press(4, 0);
    rig.until("worship", |r| r.scenes() == ["worship"]);
    stand_in.away(true);
    rig.until("lost", |r| r.state().link == Link::Failed);
    assert_eq!(rig.state().showing, Showing::default());
    assert_eq!(rig.scenes(), ["worship"], "the lights stay");
    // The talk began meanwhile.
    stand_in.press(7, 0);
    stand_in.away(false);
    rig.until("caught up", |r| r.scenes() == ["sermon"]);
    // Again, but someone chose a scene by hand meanwhile: that one stays.
    stand_in.away(true);
    rig.until("lost again", |r| r.state().link == Link::Failed);
    rig.engine.perform(fire("blue")).unwrap();
    rig.until("by hand", |r| r.scenes() == ["blue"]);
    stand_in.press(4, 0);
    stand_in.away(false);
    rig.until("connected again", |r| r.state().link == Link::Connected && r.state().rule == Some(0));
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(rig.scenes(), ["blue"]);
    // From the next rule on, it follows again.
    stand_in.press(7, 0);
    rig.until("following", |r| r.scenes() == ["sermon"]);
}

#[test]
fn turned_off_and_changed_rules() {
    let stand_in = StandIn::start(0, service()).unwrap();
    let rig = Rigged::on(stand_in.port, vec![]);
    stand_in.press(4, 0);
    rig.until("showing", |r| r.state().showing.header == "Worship");
    // A new rule for what is on: shown at once, but it only acts from the next slide on.
    rig.change(|s| s.pro_presenter.rules = service_rules());
    assert_eq!(rig.state().rule, Some(0));
    std::thread::sleep(Duration::from_millis(300));
    assert!(rig.scenes().is_empty());
    stand_in.press(4, 1);
    rig.until("the next slide", |r| r.scenes() == ["worship"]);
    rig.change(|s| s.pro_presenter.enabled = false);
    rig.until("off", |r| r.state().link == Link::Off);
    stand_in.press(7, 0);
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(rig.scenes(), ["worship"]);
    // On again: what is showing is only noted.
    rig.change(|s| s.pro_presenter.enabled = true);
    rig.until("on again", |r| r.state().rule == Some(1));
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(rig.scenes(), ["worship"]);
    stand_in.press(4, 0);
    rig.until("following again", |r| r.osc.log().iter().any(|l| l.result == "Start WORSHIP" && l.message.contains("under Worship")));
}

#[test]
fn says_why_it_cannot_connect() {
    // Nothing answers there.
    let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let rig = Rigged::on(free, vec![]);
    rig.until("failed", |r| r.state().link == Link::Failed);
    let problem = rig.state().problem.unwrap();
    assert!(problem == NOT_OPEN || problem.contains(&free.to_string()), "{problem}");
    // A place without a port.
    rig.change(|s| (s.pro_presenter.host, s.pro_presenter.port) = ("192.0.2.1".into(), 0));
    rig.until("needs a port", |r| r.state().problem.is_some_and(|p| p.starts_with("Type the port")));
}

#[test]
fn names_to_choose_from() {
    let stand_in = StandIn::start(0, service()).unwrap();
    let address = http::addresses("localhost", stand_in.port).remove(0);
    // Before anything is pressed: the playlist selected in ProPresenter.
    let names = super::names(&address);
    assert_eq!(names.playlist, "This week");
    assert_eq!(names.headers, ["Before the service", "Worship", "Message", "Closing"]);
    assert_eq!(names.order.len(), stand_in.stage().playlist.len(), "every row, in its place");
    assert_eq!((names.order[0].name.as_str(), names.order[0].header, names.order[1].header), ("Before the service", true, false));
    assert_eq!(names.items.len(), stand_in.stage().playlist.iter().filter(|i| !matches!(i, Item::Header(_))).count());
    assert_eq!((names.groups.as_slice(), names.libraries.as_slice()), (["Chorus".to_owned(), "Blank".into()].as_slice(), ["Songs".to_owned(), "Talks".into()].as_slice()));
    stand_in.press(7, 0);
    assert_eq!(super::names(&address).labels, ["LIGHTS UP"]);
}

#[test]
fn asks_little_while_nothing_changes() {
    let stand_in = StandIn::start(0, service()).unwrap();
    let rig = Rigged::on(stand_in.port, service_rules());
    rig.connected();
    stand_in.press(4, 0);
    rig.until("worship", |r| r.scenes() == ["worship"]);
    let asked = |s: &StandIn| s.asked.lock().unwrap().len();
    let before = asked(&stand_in);
    stand_in.press(4, 1);
    stand_in.press(4, 3);
    rig.until("moved on", |r| r.state().showing.group == "Verse 2");
    assert_eq!(asked(&stand_in), before, "slides of the same song: {:?}", stand_in.asked.lock().unwrap());
}

#[test]
fn cues_made_from_the_playlist_start_with_it() {
    use crate::show::Cue;
    let stand_in = StandIn::start(0, service()).unwrap();
    let address = http::addresses("localhost", stand_in.port).remove(0);
    // As "Cues from ProPresenter…" does: these rows, each with a cue and an exact rule for its name.
    let order = super::names(&address).order;
    let made = [(0, "blue"), (2, "sermon"), (3, "worship"), (5, "blue"), (6, "sermon"), (8, "worship")];
    let cues: Vec<Cue> = made.iter().map(|(row, scene)| Cue { id: format!("cue{row}"), name: order[*row].name.clone(), scene: (*scene).into(), ..Default::default() }).collect();
    let rules = made.iter().map(|(row, _)| {
        let kind = if order[*row].header { Kind::Header } else { Kind::Item };
        ProPresenterRule { kind, how: How::Is, text: order[*row].name.clone(), action: Action::GoToCue { cue: format!("cue{row}") } }
    }).collect();
    let rig = Rigged::on(stand_in.port, vec![]);
    rig.change(|show| (show.cues, show.pro_presenter.rules) = (cues, rules));
    rig.connected();
    assert_eq!(rig.engine.live().cue, None, "connecting starts nothing");
    let cue = |row: usize| rig.until(&format!("cue {row}"), |r| r.engine.live().cue == Some(format!("cue{row}")));
    stand_in.press(1, 0);
    cue(0);
    // A video has no slides, only its place in the playlist.
    stand_in.press(2, 0);
    cue(2);
    stand_in.press(4, 0);
    cue(3);
    stand_in.press(5, 0);
    cue(5);
    assert_eq!(rig.scenes(), ["blue"]);
    // GO by hand, a little early: the rest of that song does not take it back, and the talk finds its cue on already.
    rig.engine.perform(Action::Go).unwrap();
    cue(6);
    stand_in.press(5, 1);
    std::thread::sleep(Duration::from_millis(400));
    cue(6);
    stand_in.press(7, 0);
    std::thread::sleep(Duration::from_millis(400));
    cue(6);
    assert_eq!(rig.scenes(), ["sermon"]);
    stand_in.press(9, 0);
    cue(8);
    // Next week's list: rules to cues that are gone go with them.
    rig.change(|show| {
        show.cues.retain(|c| c.id == "cue3");
        show.tidy().unwrap();
    });
    assert_eq!(rig.engine.show().pro_presenter.rules.len(), 1);
}

#[test]
fn the_playlist_is_gone_through_without_starting_anything() {
    let stand_in = StandIn::start(0, service()).unwrap();
    let address = http::addresses("localhost", stand_in.port).remove(0);
    let rules = [
        rule(Kind::Header, How::Is, "worship", "worship"),
        rule(Kind::Item, How::Starts, "second song", "blue"),
        rule(Kind::Header, How::Is, "Mesage", "sermon"),
        rule(Kind::Group, How::Is, "Bridge", "chorus"),
        rule(Kind::Header, How::Contains, "ship", "blue"),
    ];
    let plan = super::plan(&super::playlist(&address).unwrap(), &rules);
    let does: Vec<_> = plan.rows.iter().map(|r| (r.name.as_str(), r.rule)).collect();
    assert_eq!(does, [
        ("Before the service", None), ("Welcome loop", None), ("Countdown.mp4", None),
        ("Worship", None), ("Amazing Song", Some(0)), ("Second Song [Key of A]", Some(1)),
        ("Message", None), ("The talk", None), ("Closing", None), ("Last Song", None),
    ]);
    assert_eq!(plan.playlist, "This week");
    // The misspelt one. Not the group, which is on the slides, nor the header rule that another one always goes before.
    assert_eq!(plan.unused, [2]);
}
