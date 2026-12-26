//! Makes real touch panels control a room of a pretend building, with the real engine and web server and a stand-in hub:
//! `cargo run --example room_panel -- <data folder> <seconds> <chip id>...`
//! Quit HouseLights first, and give it a copy of the data folder: it writes its rooms there. No lights: Art-Net to this Mac.
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::sync::Arc;
use std::time::{Duration, Instant};

use houselights_engine::{hubs, osc::OscServer, panel::Panels, store::Store, web::WebRemote, Engine, OutputSelection};

const LIGHTS: [(&str, &str, &str); 3] =
    [("00158D0001A2B3C4:1", "Ceiling", "Nursery"), ("00158D0001A2B3C4:2", "Window side", "Nursery"), ("00158D0001A2B3FF:1", "Hall", "Hallway")];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let folder = std::path::PathBuf::from(&args[0]);
    let seconds: u64 = args[1].parse().unwrap();
    let show = Arc::new(Store::new(folder.clone()).load().show);
    hubs::use_folder(&folder);
    let output = OutputSelection::ArtNet { address: std::net::Ipv4Addr::LOCALHOST, universe: 0 };
    let engine = Arc::new(Engine::start(output, show, None).unwrap());
    let osc = OscServer::start(&engine).unwrap();
    let _web = WebRemote::start(&engine, osc.recorder()).unwrap();
    let _panels = Panels::start(&engine, osc.recorder()).unwrap();

    let (mut ours, theirs) = UnixStream::pair().unwrap();
    ours.set_read_timeout(Some(Duration::from_millis(50))).unwrap();
    std::thread::spawn(move || hubs::talk(&mut ours, "stand-in", "HELLO:houselights-hub:1:A1B2C3D4E5F6:main:Stand-in", || true));
    let mut say = theirs.try_clone().unwrap();
    std::thread::spawn(move || loop {
        let _ = writeln!(say, "HELLO:houselights-hub:1:A1B2C3D4E5F6:main:Stand-in");
        std::thread::sleep(Duration::from_secs(1));
    });
    let started = Instant::now();
    let mut answer = theirs.try_clone().unwrap();
    std::thread::spawn(move || {
        let mut on = [true, false, false];
        for line in BufReader::new(theirs).lines().map_while(Result::ok) {
            if let Some(light) = line.strip_prefix("SET:") {
                println!("{:5.1} s  hub was asked: {light}", started.elapsed().as_secs_f32());
                std::thread::sleep(Duration::from_millis(150)); // about what a real switch takes
                let at = LIGHTS.iter().position(|(id, ..)| light.starts_with(id)).unwrap();
                on[at] = light.ends_with(":on");
            }
            if line == "LIGHTS" || line.starts_with("SET:") {
                for ((id, ..), on) in LIGHTS.iter().zip(on) {
                    let _ = writeln!(answer, "LIGHT:{id}:{}", if on { "on" } else { "off" });
                }
            }
        }
    });
    while hubs::building().lights.len() < LIGHTS.len() {
        std::thread::sleep(Duration::from_millis(50));
    }
    LIGHTS.iter().for_each(|(id, name, room)| hubs::describe(id, Some(name), Some(room)).unwrap());
    args[2..].iter().for_each(|chip| hubs::set_panel_room(chip, Some("Nursery")).unwrap());
    let mut seen = 0;
    while started.elapsed() < Duration::from_secs(seconds) {
        let log = osc.log();
        for entry in log.iter().filter(|e| e.id >= seen && e.message.starts_with("Tap")) {
            println!("{:5.1} s  {}: {} -> {}", started.elapsed().as_secs_f32(), entry.from, entry.message, entry.result);
        }
        seen = log.iter().map(|e| e.id + 1).max().unwrap_or(seen).max(seen);
        std::thread::sleep(Duration::from_millis(100));
    }
}
