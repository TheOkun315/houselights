//! From an OSC packet to DMX on the wire, and back again after a restart.

mod common;

use std::net::UdpSocket;
use std::sync::Arc;
use std::time::{Duration, Instant};

use common::FakeInterface;
use houselights_engine::osc::{OscServer, OscState};
use houselights_engine::show::Show;
use houselights_engine::store::{Autosave, Store};
use houselights_engine::{Engine, OutputSelection};

fn show(port: u16) -> Show {
    let text = r##"{
        "fixtures": [{"id":"house","name":"House","profile":"generic-dimmer","address":5,"followsMaster":true}],
        "scenes": [{"id":"full","name":"House Full","fade":0.2,"look":{"house":{"Dimmer":240}}}],
        "osc": {"port": PORT}
    }"##;
    Show::parse(&text.replace("PORT", &port.to_string())).unwrap()
}

fn free_port() -> u16 {
    houselights_engine::network::only_this_mac();
    UdpSocket::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}

fn wait_for(what: &str, mut done: impl FnMut() -> bool) {
    let started = Instant::now();
    while !done() {
        assert!(started.elapsed() < Duration::from_secs(4), "timed out waiting: {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn level(fake: &FakeInterface) -> u8 {
    fake.next_frame(Duration::from_secs(3)).expect("no DMX arriving")[4]
}

fn send(port: u16, address: &str) {
    let message = rosc::OscMessage { addr: address.into(), args: vec![] };
    let bytes = rosc::encoder::encode(&rosc::OscPacket::Message(message)).unwrap();
    UdpSocket::bind("127.0.0.1:0").unwrap().send_to(&bytes, ("127.0.0.1", port)).unwrap();
}

#[test]
fn an_osc_message_fires_a_scene_and_the_look_survives_a_restart() {
    let folder = std::env::temp_dir().join(format!("houselights-whole-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let port = free_port();
    {
        let fake = FakeInterface::new();
        let show = Arc::new(show(port));
        let output = OutputSelection::Port { path: fake.path.clone() };
        let engine = Arc::new(Engine::start(output, show.clone(), None).unwrap());
        let osc = OscServer::start(&engine).unwrap();
        wait_for("OSC", || osc.state() == OscState::Listening { port });
        send(port, "/live/selected/cue/House_Full/activate");
        wait_for("the scene", || level(&fake) == 240);
        assert!(osc.log()[0].ok && osc.log()[0].result.contains("House Full"));

        Store::new(folder.clone()).save_show(&show).unwrap();
        Autosave::start(Store::new(folder.clone()), &engine, show).unwrap().save_now();
    }

    let loaded = Store::new(folder.clone()).load();
    let fake = FakeInterface::new();
    let output = OutputSelection::Port { path: fake.path.clone() };
    let engine = Engine::start(output, Arc::new(loaded.show), loaded.saved).unwrap();
    assert_eq!(level(&fake), 240, "the very first frame must match, or the lights would blink");
    wait_for("the button", || engine.live().scenes == ["full"]);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn the_osc_port_can_change_while_running_and_a_busy_one_is_reported() {
    let busy = UdpSocket::bind("127.0.0.1:0").unwrap();
    let busy_port = busy.local_addr().unwrap().port();
    let engine = Arc::new(Engine::start(OutputSelection::Auto, Arc::new(show(busy_port)), None).unwrap());
    let osc = OscServer::start(&engine).unwrap();
    wait_for("the clash", || matches!(osc.state(), OscState::Failed { .. }));
    let port = free_port();
    engine.set_show(Arc::new(show(port))).unwrap();
    wait_for("the new port", || osc.state() == OscState::Listening { port });
}
