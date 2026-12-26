//! The whole engine against a simulated interface, over a real serial device file.

mod common;

use std::time::{Duration, Instant};

use common::FakeInterface;
use houselights_engine::network::{ART_NET_PORT, SACN_PORT};
use houselights_engine::{Connection, Engine, OutputSelection};

const SOON: Duration = Duration::from_secs(3);

fn start(selection: OutputSelection) -> Engine {
    Engine::start(selection, Default::default(), None).unwrap()
}

fn select(fake: &FakeInterface) -> OutputSelection {
    OutputSelection::Port { path: fake.path.clone() }
}

fn wait_for(what: &str, mut done: impl FnMut() -> bool) {
    let started = Instant::now();
    while !done() {
        assert!(started.elapsed() < SOON, "timed out waiting: {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn wait_for_level(fake: &FakeInterface, channel: usize, level: u8) {
    wait_for(&format!("channel {channel} at {level}"), || {
        fake.next_frame(SOON).expect("no DMX arriving")[channel - 1] == level
    });
}

fn connected(engine: &Engine) -> bool {
    matches!(engine.status().connection, Connection::Connected { .. })
}

#[test]
fn sends_nothing_until_a_level_is_set() {
    let fake = FakeInterface::new();
    let engine = start(select(&fake));
    wait_for("connection", || connected(&engine));
    assert!(fake.next_frame(Duration::from_millis(600)).is_none(), "would have blacked out the rig");
    assert!(!engine.live().live);

    engine.test_channel(1, Some(200)).unwrap();
    wait_for_level(&fake, 1, 200);
    wait_for("the engine to report it", || engine.live().live);
}

#[test]
fn channel_addresses_are_one_based_and_checked() {
    let fake = FakeInterface::new();
    let engine = start(select(&fake));
    assert!(engine.test_channel(0, Some(1)).is_err());
    assert!(engine.test_channel(513, Some(1)).is_err());
    engine.test_channel(512, Some(7)).unwrap();
    wait_for_level(&fake, 512, 7);
    wait_for("the monitor", || engine.live().frame[511] == 7);
}

#[test]
fn a_fast_fader_move_arrives_smoothly_and_in_order() {
    let fake = FakeInterface::new();
    let engine = start(select(&fake));
    for level in 0..=255 {
        engine.test_channel(1, Some(level)).unwrap();
        std::thread::sleep(Duration::from_millis(8)); // about 2 s, 125 moves a second
    }
    let mut seen = vec![];
    while seen.last() != Some(&255) {
        seen.push(fake.next_frame(SOON).expect("no DMX arriving")[0]);
    }
    assert!(seen.is_sorted(), "levels went backwards: {seen:?}");
    let biggest = seen.windows(2).map(|w| w[1] - w[0]).max().unwrap();
    assert!(biggest <= 12, "visible jump of {biggest}: {seen:?}");
}

#[test]
fn runs_at_forty_frames_a_second() {
    let fake = FakeInterface::new();
    let engine = start(select(&fake));
    engine.test_channel(1, Some(1)).unwrap();
    fake.next_frame(SOON).unwrap();
    let started = Instant::now();
    for _ in 0..120 {
        fake.next_frame(SOON).unwrap();
    }
    let rate = 120.0 / started.elapsed().as_secs_f32();
    assert!((38.0..42.0).contains(&rate), "{rate} frames/s");
}

#[test]
fn keeps_its_look_while_disconnected_and_resends_it() {
    let first = FakeInterface::new();
    let engine = start(select(&first));
    engine.test_channel(3, Some(99)).unwrap();
    wait_for_level(&first, 3, 99);

    engine.select_output(OutputSelection::Port { path: "/dev/cu.not-there".into() });
    wait_for("failure report", || matches!(engine.status().connection, Connection::Failed { .. }));
    // Changes made while unplugged still count.
    engine.test_channel(4, Some(50)).unwrap();

    let second = FakeInterface::new();
    engine.select_output(select(&second));
    wait_for_level(&second, 4, 50);
    assert_eq!(second.next_frame(SOON).unwrap()[..4], [0, 0, 99, 50]);
}

#[test]
fn a_stuck_interface_does_not_block_the_caller_or_the_renderer() {
    // A pseudo-terminal nobody reads: its buffer fills, and writes then stall.
    let (mut master, mut slave) = (0, 0);
    let null = std::ptr::null_mut();
    // SAFETY: plain openpty call; the descriptors stay open until the test process ends.
    let path = unsafe {
        assert_eq!(libc::openpty(&mut master, &mut slave, null, null.cast(), null.cast()), 0);
        std::ffi::CStr::from_ptr(libc::ttyname(slave)).to_str().unwrap().to_string()
    };
    let engine = start(OutputSelection::Port { path });
    engine.test_channel(1, Some(1)).unwrap();
    wait_for("the stall to be noticed", || {
        matches!(engine.status().connection, Connection::Failed { .. })
    });

    let started = Instant::now();
    engine.test_channel(1, Some(222)).unwrap();
    assert!(started.elapsed() < Duration::from_millis(5));
    wait_for("the renderer to carry on", || engine.live().frame[0] == 222);
    assert!(started.elapsed() < Duration::from_millis(200));
}

/// Frames per second over about two seconds, after checking that levels arrive.
fn rate_of(fake: &FakeInterface, selection: OutputSelection) -> f32 {
    let engine = start(selection);
    wait_for("connection", || connected(&engine));
    assert!(fake.next_frame(Duration::from_millis(300)).is_none(), "would have blacked out the rig");
    engine.test_channel(1, Some(200)).unwrap();
    engine.test_channel(512, Some(7)).unwrap();
    wait_for_level(fake, 512, 7);
    assert_eq!(fake.next_frame(SOON).unwrap()[..2], [200, 0]);
    let started = Instant::now();
    for _ in 0..70 {
        fake.next_frame(SOON).unwrap();
    }
    70.0 / started.elapsed().as_secs_f32()
}

#[test]
fn open_dmx_cables_get_a_steady_signal() {
    let fake = FakeInterface::open_dmx();
    let rate = rate_of(&fake, OutputSelection::OpenDmx { path: fake.path.clone() });
    // One packet takes 23 ms on the wire, so 40 a second does not fit with the pauses.
    assert!((28.0..39.0).contains(&rate), "{rate} frames/s");
}

#[test]
fn art_net_boxes_get_every_frame() {
    let fake = FakeInterface::network(ART_NET_PORT, 18);
    let rate = rate_of(&fake, OutputSelection::ArtNet { address: [127, 0, 0, 1].into(), universe: 0 });
    assert!((38.0..42.0).contains(&rate), "{rate} frames/s");
}

#[test]
fn sacn_boxes_get_every_frame() {
    let fake = FakeInterface::network(SACN_PORT, 126);
    let rate = rate_of(&fake, OutputSelection::Sacn { address: Some([127, 0, 0, 1].into()), universe: 1 });
    assert!((38.0..42.0).contains(&rate), "{rate} frames/s");
}

#[test]
fn switching_between_kinds_keeps_the_look() {
    let first = FakeInterface::new();
    let engine = start(select(&first));
    engine.test_channel(3, Some(99)).unwrap();
    wait_for_level(&first, 3, 99);
    let second = FakeInterface::open_dmx();
    engine.select_output(OutputSelection::OpenDmx { path: second.path.clone() });
    wait_for_level(&second, 3, 99);
    // A wrong universe is refused with a reason, and does not stick.
    engine.select_output(OutputSelection::Sacn { address: None, universe: 0 });
    wait_for("refusal", || matches!(engine.status().connection, Connection::Failed { .. }));
    engine.select_output(select(&first));
    wait_for("connection", || connected(&engine));
}
