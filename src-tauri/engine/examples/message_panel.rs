//! Puts a message on a real touch panel with the real engine and web server, and says when somebody has seen it:
//! `cargo run --example message_panel -- <data folder> <chip id> "<text>" [<chip id> "<text>"...]`
//! With `all "<text>"` it goes to every panel that answers within eight seconds, as **All that are on** in the window.
//! It waits 40 seconds for a tap, or `WAIT=<seconds>`.
//! Quit HouseLights first: this answers the panels in its place, with the show (and PIN) in its data folder. No lights: it
//! sends Art-Net to this Mac only.
use std::sync::Arc;
use std::time::{Duration, Instant};

use houselights_engine::{messages, osc::OscServer, panel::Panels, store::Store, web::WebRemote, Engine, OutputSelection};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let show = Arc::new(Store::new(args[0].clone().into()).load().show);
    let output = OutputSelection::ArtNet { address: std::net::Ipv4Addr::LOCALHOST, universe: 0 };
    let engine = Arc::new(Engine::start(output, show, None).unwrap());
    let osc = OscServer::start(&engine).unwrap();
    let web = WebRemote::start(&engine, osc.recorder()).unwrap();
    let panels = Panels::start(&engine, osc.recorder()).unwrap();
    let mut to: Vec<String> = args[1..].chunks(2).map(|pair| pair[0].clone()).collect();
    if to == ["all"] {
        std::thread::sleep(Duration::from_secs(8));
        to = panels.connected().into_iter().map(|p| p.id).chain(web.wifi_panels().into_iter().filter(|p| p.seconds < 5).map(|p| p.id)).filter(|id| !id.is_empty()).collect();
        to.sort();
        to.dedup();
        println!("{} panels: {:?}", to.len(), messages::send_to(&to, &args[2]));
    } else {
        for pair in args[1..].chunks(2) {
            println!("{}: {:?}", pair[0], messages::send(&pair[0], &pair[1]));
        }
    }
    let take_back: Option<u64> = std::env::var("TAKE_BACK").ok().and_then(|t| t.parse().ok());
    let wait = std::env::var("WAIT").ok().and_then(|w| w.parse().ok()).unwrap_or(40);
    let (started, mut before) = (Instant::now(), vec![]);
    while started.elapsed() < Duration::from_secs(wait) {
        let now = messages::list();
        if now != before {
            for m in &now {
                println!("{:5.1} s  {} {:?}", started.elapsed().as_secs_f32(), m.panel, m.state);
            }
            before = now;
        }
        // TAKE_BACK=8: takes the messages back after that many seconds, as the button in the window does.
        if take_back.is_some_and(|after| started.elapsed().as_secs() >= after) {
            to.iter().for_each(|panel| messages::clear(panel));
            println!("{:5.1} s  taken back", started.elapsed().as_secs_f32());
            std::thread::sleep(Duration::from_secs(8));
            break;
        }
        if before.iter().all(|m| m.state == messages::MessageState::Seen) {
            std::thread::sleep(Duration::from_secs(3));
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}
