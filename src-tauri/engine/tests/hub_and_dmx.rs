//! A building hub that floods, hangs or keeps dying never disturbs the stage lights: they go out on time all the while.
//! With the figures: cargo test --release --test hub_and_dmx -- --nocapture

mod common;

use std::io::{ErrorKind, Read, Write};
use std::net::UdpSocket;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use common::FakeInterface;
use houselights_engine::show::{Action, Show};
use houselights_engine::{Engine, OutputSelection, hubs};

const HELLO: &str = "HELLO:houselights-hub:19:A1B2C3D4E5F6:main:Hub";
const PHASE: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug)]
enum Hub {
    None,
    Calm,
    /// Says something new as fast as the cable takes it, half of it nonsense.
    Floods,
    /// Answers nothing, and what is sent to it does not go through for a second.
    Hangs,
    /// Goes away in the middle of a word and is back at once, again and again.
    Dies,
}

struct Cable {
    hub: Hub,
    said: u32,
}

impl Read for Cable {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        self.said += 1;
        let line = match self.hub {
            Hub::Floods if self.said % 2 == 0 => vec![(self.said % 251) as u8; 400],
            Hub::Floods => format!("\nLIGHT:{:016X}:1:{}\n{HELLO}\nLIGHTS:{}\n", self.said % 5000, if self.said % 4 < 2 { "on" } else { "off" }, self.said).into_bytes(),
            Hub::Dies if self.said > 1 => return Err(ErrorKind::BrokenPipe.into()),
            Hub::Dies => b"LIGHT:00158D00".to_vec(),
            Hub::None | Hub::Calm | Hub::Hangs => {
                std::thread::sleep(Duration::from_millis(50));
                if matches!(self.hub, Hub::Hangs) || self.said % 20 != 0 {
                    return Err(ErrorKind::TimedOut.into());
                }
                format!("{HELLO}\n").into_bytes()
            }
        };
        let count = line.len().min(buffer.len());
        buffer[..count].copy_from_slice(&line[..count]);
        Ok(count)
    }
}

impl Write for Cable {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if matches!(self.hub, Hub::Hangs) {
            std::thread::sleep(Duration::from_secs(1));
            return Err(ErrorKind::TimedOut.into());
        }
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_broken_hub_never_disturbs_the_stage_lights() {
    let folder = std::env::temp_dir().join(format!("houselights-hub-dmx-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    hubs::use_folder(&folder);
    houselights_engine::network::only_this_mac();
    hubs::find_wireless();
    let show = Show::parse(
        r##"{"fixtures": [{"id":"a","name":"A","profile":"generic-dimmer","address":5}],
            "effects": [{"id":"fx","name":"Pulse","color":"#ffffff","kind":"pulse","target":"all","speed":1.0,"spread":0.0,"depth":1.0}],
            "scenes": [{"id":"on","name":"On","fade":0,"look":{"a":{"Dimmer":240}},"effects":["fx"]}, {"id":"half","name":"Half","fade":0,"look":{"a":{"Dimmer":120}},"effects":["fx"]}]}"##,
    )
    .unwrap();
    let fake = FakeInterface::new();
    let engine = Arc::new(Engine::start(OutputSelection::Port { path: fake.path.clone() }, Arc::new(show), None).unwrap());
    engine.perform(Action::FireScene { scene: "on".into(), fade: None }).unwrap();

    // When each frame came, and whether the light had moved.
    let (told, frames) = mpsc::channel();
    std::thread::spawn(move || while let Some(frame) = fake.next_frame(Duration::from_secs(5)) {
        if told.send((Instant::now(), frame[4])).is_err() {
            return;
        }
    });
    std::thread::sleep(Duration::from_secs(1));

    let mut worst = vec![];
    for hub in [Hub::None, Hub::Calm, Hub::Floods, Hub::Hangs, Hub::Dies] {
        let on = Arc::new(AtomicBool::new(true));
        let plugged = on.clone();
        let cable = std::thread::spawn(move || {
            let mut times = 0u32;
            while plugged.load(Relaxed) {
                times += 1;
                if matches!(hub, Hub::None) {
                    std::thread::sleep(Duration::from_millis(20));
                } else {
                    hubs::talk(&mut Cable { hub, said: 0 }, "/dev/cu.test", HELLO, || plugged.load(Relaxed));
                }
            }
            times
        });
        // The network gets the same: calls from hubs that nobody knows.
        let plugged = on.clone();
        let calls = std::thread::spawn(move || {
            let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
            while plugged.load(Relaxed) && matches!(hub, Hub::Floods) {
                let _ = socket.send_to(HELLO.as_bytes(), ("127.0.0.1", 7703));
            }
        });
        while frames.try_recv().is_ok() {}
        let started = Instant::now();
        let (mut slowest_press, mut press) = (Duration::ZERO, 0);
        while started.elapsed() < PHASE {
            // What the window does all the time, and somebody pressing scenes.
            let _ = hubs::building();
            let before = Instant::now();
            engine.perform(Action::FireScene { scene: ["on", "half"][press % 2].into(), fade: None }).unwrap();
            slowest_press = slowest_press.max(before.elapsed());
            press += 1;
            std::thread::sleep(Duration::from_millis(100));
        }
        on.store(false, Relaxed);
        let came: Vec<_> = frames.try_iter().collect();
        let gap = came.windows(2).map(|two| two[1].0 - two[0].0).max().unwrap();
        let levels: std::collections::BTreeSet<u8> = came.iter().map(|(_, level)| *level).collect();
        println!("{hub:?}: {} frames, longest pause {:.1} ms, {} levels, slowest press {:.2} ms, connected {} times", came.len(), gap.as_secs_f32() * 1000.0, levels.len(),
            slowest_press.as_secs_f32() * 1000.0, cable.join().unwrap());
        calls.join().unwrap();
        assert!(levels.len() > 20, "{hub:?}: the light stood still");
        worst.push((gap, slowest_press));
    }
    // Generous, for a busy Mac that runs the other tests as well: LightUsher repeats an unchanged look every 250 ms anyway.
    for (gap, press) in worst {
        assert!(gap < Duration::from_millis(250) && press < Duration::from_millis(250), "{gap:?} {press:?}");
    }
    let _ = std::fs::remove_dir_all(&folder);
}
