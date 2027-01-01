//! Tells touch panels on Wi-Fi where this Mac is. A panel keeps the address it was set up with, but a router can give the
//! Mac another one; a panel that nobody answers then asks the whole network (panel/firmware/include/mac.h, program 49).
//!
//! The answer is worth something only with the panel key, and only for the address it comes from: nobody else on the
//! network can answer, or pass this Mac's answer on as their own, and be sent the web remote's PIN.

use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use crate::engine::Engine;

/// Where panels ask. The same number is in mac.h.
const PORT: u16 = 7704;
/// A panel is noted in the service log once in this time: one with an old PIN asks every ten seconds.
const NOTE_AGAIN: Duration = Duration::from_secs(3600);

/// Answers panels from a thread of its own, for as long as the engine is there.
pub fn start(engine: &Arc<Engine>) {
    let engine = Arc::downgrade(engine);
    let _ = std::thread::Builder::new().name("where is the Mac".into()).spawn(move || {
        while engine.strong_count() > 0 {
            match UdpSocket::bind((crate::network::everywhere(), PORT)) {
                Ok(socket) => serve(&socket, &engine, crate::panel::panel_key),
                // Another copy of LightUsher is still closing.
                Err(_) => std::thread::sleep(Duration::from_secs(10)),
            }
        }
    });
}

fn serve(socket: &UdpSocket, engine: &Weak<Engine>, key: impl Fn() -> Option<&'static str>) {
    let _ = socket.set_read_timeout(Some(Duration::from_secs(2)));
    let mut noted: HashMap<String, Instant> = HashMap::new();
    let mut buffer = [0u8; 120];
    loop {
        let asked = socket.recv_from(&mut buffer);
        let Some(engine) = engine.upgrade() else { return };
        let Ok((count, from)) = asked else {
            // Nobody asked; or the network changed under the socket, which must not turn this into a busy loop.
            if asked.is_err_and(|e| !matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut)) {
                std::thread::sleep(Duration::from_secs(1));
            }
            continue;
        };
        let Some((id, number)) = std::str::from_utf8(&buffer[..count]).ok().and_then(question) else { continue };
        let Some(key) = key() else { continue };
        let web = engine.show().web.clone();
        if !web.enabled || web.pin.is_empty() {
            continue;
        }
        let Some(here) = tell(from, key, number, web.port) else { continue };
        if noted.get(id).is_none_or(|at| at.elapsed() > NOTE_AGAIN) {
            if noted.len() >= 64 {
                noted.clear();
            }
            noted.insert(id.to_owned(), Instant::now());
            crate::journal::note(format!("Panel {id} at {} was looking for this Mac: told {here}", from.ip()));
        }
    }
}

/// `HOUSELIGHTS?:<panel id>:<32 hex digits>`, and nothing looser: this is what gets signed.
fn question(said: &str) -> Option<(&str, &str)> {
    let (id, number) = said.strip_prefix("HOUSELIGHTS?:")?.split_once(':')?;
    let hex = |text: &str, length| text.len() == length && text.bytes().all(|b| b.is_ascii_hexdigit());
    (hex(id, 12) && hex(number, 32)).then_some((id, number))
}

fn answer(key: &str, number: &str, here: IpAddr, port: u16) -> String {
    format!("HOUSELIGHTS:{port}:{}", crate::panel::hmac_hex(key.as_bytes(), format!("mac:{number}:{here}:{port}").as_bytes()))
}

/// Answers from the address this Mac has on the panel's network, which is the one the panel is told.
fn tell(panel: SocketAddr, key: &str, number: &str, port: u16) -> Option<IpAddr> {
    let socket = UdpSocket::bind((crate::network::side_of(panel.ip()), 0)).ok()?;
    socket.connect(panel).ok()?;
    let here = socket.local_addr().ok()?.ip();
    socket.send(answer(key, number, here, port).as_bytes()).ok()?;
    Some(here)
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "00112233445566778899aabbccddeeff";
    const NUMBER: &str = "0123456789abcdef0123456789abcdef";

    #[test]
    fn only_a_panels_question_is_signed() {
        let asked = format!("HOUSELIGHTS?:A1B2C3D4E5F6:{NUMBER}");
        assert_eq!(question(&asked), Some(("A1B2C3D4E5F6", NUMBER)));
        for wrong in ["", "HOUSELIGHTS?:A1B2C3D4E5F6", &asked[1..], &asked[..asked.len() - 1], &format!("{asked}0"), &format!("{asked}\n"),
            "HOUSELIGHTS?:A1B2C3D4E5F6:house:89abcdef0123456789abcdef012", "HOUSELIGHTS?::0123456789abcdef0123456789abcdef"]
        {
            assert_eq!(question(wrong), None, "{wrong}");
        }
    }

    /// The same numbers are in panel/tests/test_mac.py, so both sides sign the same text.
    #[test]
    fn the_answer_is_the_one_the_panel_expects() {
        let said = answer(KEY, NUMBER, "192.168.1.20".parse().unwrap(), 7701);
        assert_eq!(said, "HOUSELIGHTS:7701:0c0c2d8d7c45a6ceba21dd68522fbcb5a5bfbb24ce8bb4d73b3096626105729b");
    }

    #[test]
    fn a_panel_is_told_only_while_the_web_remote_is_on() {
        let output = crate::output::OutputSelection::ArtNet { address: std::net::Ipv4Addr::LOCALHOST, universe: 0 };
        let show = |enabled| {
            Arc::new(crate::show::Show {
                name: "Test".into(),
                web: crate::show::WebSettings { enabled, port: 7788, pin: "2468".into(), ..Default::default() },
                ..Default::default()
            })
        };
        let engine = Arc::new(Engine::start(output, show(false), None).unwrap());
        let socket = UdpSocket::bind(("127.0.0.1", 0)).unwrap();
        let to = socket.local_addr().unwrap();
        let weak = Arc::downgrade(&engine);
        let serving = std::thread::spawn(move || serve(&socket, &weak, || Some(KEY)));
        let panel = UdpSocket::bind(("127.0.0.1", 0)).unwrap();
        panel.set_read_timeout(Some(Duration::from_millis(300))).unwrap();
        let ask = || {
            panel.send_to(format!("HOUSELIGHTS?:A1B2C3D4E5F6:{NUMBER}").as_bytes(), to).unwrap();
            let mut buffer = [0u8; 120];
            panel.recv(&mut buffer).ok().map(|n| String::from_utf8_lossy(&buffer[..n]).into_owned())
        };
        assert_eq!(ask(), None, "the web remote is off");
        engine.set_show(show(true)).unwrap();
        assert_eq!(ask(), Some(answer(KEY, NUMBER, "127.0.0.1".parse().unwrap(), 7788)));
        drop(engine);
        serving.join().unwrap();
    }
}
