//! Hubs on the same network that are not this LightUsher's yet, or no longer: somebody set them up with a phone, or they were another Mac's. The hub shows a
//! code for ten minutes when its button is pressed. With that code, and only then, LightUsher gives the hub its own key. See the top of hub/firmware/src/main.cpp.
//! And what the lights are called, which the hub keeps too, for its own page and for Home Assistant without LightUsher.

use super::*;

/// The first program with a page and a code.
pub(super) const PAGE_PROGRAM: u32 = 23;
const CLOSED: &str = "The hub shows no code now: press its button briefly, and type the new one";
/// A hub calls every five seconds.
const HEARD_WITHIN: Duration = Duration::from_secs(20);
const MOST: usize = 8;

pub(super) struct Stranger {
    name: String,
    address: String,
    at: Instant,
}

/// A hub called that LightUsher does not reach: not its own, or its own no longer.
pub(super) fn heard(state: &mut State, hub: &Hub, address: String) {
    let ours = state.kept.hubs.contains_key(&hub.id) && !state.refused.contains(&hub.id);
    if ours || hub.program.parse::<u32>().unwrap_or(0) < PAGE_PROGRAM || state.hubs.iter().any(|c| c.hub.id == hub.id) {
        state.strangers.remove(&hub.id);
        return;
    }
    state.strangers.retain(|_, s| s.at.elapsed() < HEARD_WITHIN);
    if state.strangers.len() < MOST || state.strangers.contains_key(&hub.id) {
        state.strangers.insert(hub.id.clone(), Stranger { name: hub.name.clone(), address, at: Instant::now() });
    }
}

pub(super) fn view(state: &State) -> Vec<AwayHub> {
    (state.strangers.iter())
        .filter(|(id, s)| s.at.elapsed() < HEARD_WITHIN && !state.hubs.iter().any(|c| c.hub.id == **id))
        .map(|(id, s)| AwayHub { id: id.clone(), name: s.name.clone() })
        .collect()
}

fn mac(key: &[u8], text: &[u8]) -> Vec<u8> {
    unhex(&crate::panel::hmac_hex(key, text)).expect("our own hex")
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    (text.len() % 2 == 0 && text.is_ascii()).then(|| (0..text.len()).step_by(2).map(|i| u8::from_str_radix(&text[i..i + 2], 16).ok()).collect()).flatten()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// What both sides say once the code is proven: hidden, sealed and counted, so that nobody on the network reads it, changes it or says it again.
struct Session {
    key: Vec<u8>,
    said: u32,
    heard: u32,
}

impl Session {
    fn hide(&self, to: char, number: u32, text: &[u8]) -> Vec<u8> {
        let stream = |i: usize| mac(&self.key, format!("{to}:{number}:{i}").as_bytes());
        text.chunks(32).enumerate().flat_map(|(i, part)| part.iter().zip(stream(i)).map(|(a, b)| a ^ b).collect::<Vec<u8>>()).collect()
    }
    fn seal(&self, to: char, number: u32, hidden: &str) -> String {
        hex(&mac(&self.key, format!("seal:{to}:{number}:{hidden}").as_bytes()))[..32].to_owned()
    }
    fn say(&mut self, line: &str) -> String {
        let hidden = hex(&self.hide('p', self.said, line.as_bytes()));
        let seal = self.seal('p', self.said, &hidden);
        self.said += 1;
        format!("SEAL:{hidden}:{seal}\n")
    }
    fn read(&mut self, line: &str) -> Option<String> {
        let (hidden, seal) = line.strip_prefix("SEAL:")?.split_once(':')?;
        if seal != self.seal('h', self.heard, hidden) {
            return None;
        }
        let text = self.hide('h', self.heard, &unhex(hidden)?);
        self.heard += 1;
        String::from_utf8(text).ok()
    }
}

/// Makes the hub `id` this LightUsher's, with the code on its screen. Its lights stay, and what they are called there comes along.
pub fn join(id: &str, code: &str) -> Result<(), String> {
    let address = state().strangers.get(id).map(|s| s.address.clone()).ok_or("That hub is not heard on the network any more")?;
    let code: String = code.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_ascii_uppercase();
    if code.len() != 8 {
        return Err("The code on the hub's screen has 8 letters and digits".into());
    }
    let key = key().ok_or("LightUsher has no key for its hubs")?;
    let silent = || format!("The hub at {address} did not answer");
    let patience = Duration::from_secs(5);
    let mut hub = Wireless::call(id, &address)?;
    let mut secret = mac(code.as_bytes(), hub.challenge.as_bytes());
    for _ in 0..1000 {
        secret = mac(code.as_bytes(), &secret);
    }
    // A key for this one visit, so that what is said now stays hidden also from somebody who finds out the code later.
    let random = ring::rand::SystemRandom::new();
    let odd = |_| "This Mac could not make a key for the hub".to_owned();
    let mine = ring::agreement::EphemeralPrivateKey::generate(&ring::agreement::X25519, &random).map_err(odd)?;
    let half = hex(mine.compute_public_key().map_err(odd)?.as_ref());
    hub.write_all(format!("PAGE:{half}\n").as_bytes()).map_err(|_| silent())?;
    let door = hub.line(&["DOOR:", "ERR:"], patience).ok_or_else(silent)?;
    if door == "ERR:closed" {
        return Err(CLOSED.into());
    }
    let theirs = door.strip_prefix("DOOR:").and_then(unhex).ok_or_else(silent)?;
    let halves = format!("{half}:{}", hex(&theirs));
    let prove = |text: String| hex(&mac(&secret, text.as_bytes()));
    hub.write_all(format!("OPEN:{}\n", prove(format!("page:{halves}"))).as_bytes()).map_err(|_| silent())?;
    let answer = hub.line(&["OK:page:", "ERR:"], patience).ok_or_else(silent)?;
    if answer == "ERR:closed" {
        return Err(CLOSED.into());
    }
    if answer.strip_prefix("OK:page:") != Some(&prove(format!("house:{halves}"))) {
        return Err("That is not the code on the hub's screen".into());
    }
    let theirs = ring::agreement::UnparsedPublicKey::new(&ring::agreement::X25519, theirs);
    let key_now = ring::agreement::agree_ephemeral(mine, &theirs, |both| mac(&secret, format!("session:{}", hex(both)).as_bytes())).map_err(odd)?;
    let mut session = Session { key: key_now, said: 0, heard: 0 };
    hub.write_all(session.say(&format!("KEYS:{key}")).as_bytes()).map_err(|_| silent())?;
    // It may say other things first, such as what a light did; each of them counts.
    let started = Instant::now();
    loop {
        let line = (started.elapsed() < patience).then(|| hub.line(&["SEAL:"], patience)).flatten().ok_or_else(silent)?;
        let said = session.read(&line).ok_or_else(silent)?;
        if said.lines().any(|l| l == "OK:key") {
            break;
        }
        if let Some(no) = said.lines().find(|l| l.starts_with("ERR:")) {
            return Err(format!("The hub did not take LightUsher's key: {}", &no[4..]));
        }
    }
    let mut state = state();
    let (name, main) = read_hello(&hub.hello).map(|h| (h.name, h.main)).unwrap_or_default();
    state.strangers.remove(id);
    state.refused.remove(id);
    state.kept.replaced.remove(id);
    state.kept.hubs.insert(id.into(), KnownHub { name, address, main, ..KnownHub::default() });
    state.dialled.remove(id); // at once
    save(state)
}

/// What the lights are called, as far as the main hub and LightUsher have told each other since this connection began.
#[derive(Default)]
pub(super) struct Names {
    asked: bool,
    /// The hub has said all of its names.
    whole: bool,
    there: BTreeMap<String, (String, String)>,
}

/// With every HELLO of the main hub: asks what it calls the lights, and afterwards tells it what LightUsher calls them.
pub(super) fn tell_names(state: &mut State, device: &str) {
    let State { hubs, kept, .. } = state;
    let Some(c) = hubs.iter_mut().find(|c| c.device == device && c.hub.main && c.hub.program.parse::<u32>().unwrap_or(0) >= PAGE_PROGRAM) else { return };
    if !c.names.asked {
        c.names.asked = true;
        c.out.push("NAMES\n".into());
    }
    if !c.names.whole {
        return;
    }
    for (id, light) in kept.lights.iter().filter(|(id, _)| is_light_id(id)) {
        let ours = (light.name.clone(), light.room.clone());
        if c.names.there.get(id).cloned().unwrap_or_default() != ours {
            c.out.push(format!("CALL:{id}\t{}\t{}\n", ours.0, ours.1));
            c.names.there.insert(id.clone(), ours);
        }
    }
}

/// `CALLED:<light>\t<name>\t<room>`, or with nothing behind it: that was all of them. A name given on the hub's page counts here too. True: save it.
pub(super) fn hear_name(state: &mut State, device: &str, said: &str) -> bool {
    let Some(c) = state.hubs.iter_mut().find(|c| c.device == device && c.hub.main) else { return false };
    if said.is_empty() {
        c.names.whole = true;
        return false;
    }
    let mut parts = said.splitn(3, '\t');
    let (Some(id), Some(name), Some(room)) = (parts.next(), parts.next(), parts.next()) else { return false };
    let whole = c.names.whole;
    c.names.there.insert(id.into(), (name.into(), room.into()));
    // One that LightUsher took off its list does not come back for having a name.
    let unknown = !state.kept.lights.contains_key(id);
    if !is_light_id(id) || state.kept.removed.contains(id) || (unknown && name.is_empty() && room.is_empty()) {
        return false;
    }
    // Named here while the hub was away: that is the newer one, and tell_names() says it.
    if !whole && state.kept.renamed.contains(id) {
        return false;
    }
    let settled = state.kept.renamed.remove(id);
    let light = state.kept.lights.entry(id.into()).or_default();
    if (light.name.as_str(), light.room.as_str()) == (name, room) {
        return settled || unknown;
    }
    call(state, id, Some(name), Some(room))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn main_hub(names: bool) {
        let mut state = state();
        let mut c = Connected::new("wifi:AA", Hub { id: "AA".into(), main: true, program: PAGE_PROGRAM.to_string(), ..Hub::default() });
        c.names.asked = names;
        state.hubs.push(c);
    }

    #[test]
    fn names_go_both_ways() {
        let _turn = test_turn();
        let (a, b) = ("00158D0001A2B3C4:1", "00158D0001A2B3C5:1");
        main_hub(false);
        state().kept.lights.insert(a.into(), Given { name: "Lamp".into(), room: "Hall".into() });
        tell_names(&mut state(), "wifi:AA");
        assert_eq!(std::mem::take(&mut state().hubs[0].out), ["NAMES\n"], "first it asks");
        // The hub's page has given one a name that LightUsher does not know yet.
        assert!(hear_name(&mut state(), "wifi:AA", &format!("{b}\tPorche\tEntrada")));
        tell_names(&mut state(), "wifi:AA");
        assert!(state().hubs[0].out.is_empty(), "not before it has heard all of them");
        assert!(!hear_name(&mut state(), "wifi:AA", ""));
        tell_names(&mut state(), "wifi:AA");
        assert_eq!(std::mem::take(&mut state().hubs[0].out), [format!("CALL:{a}\tLamp\tHall\n")], "only what the hub does not have");
        let there = state().kept.lights[b].clone();
        assert_eq!((there.name.as_str(), there.room.as_str()), ("Porche", "Entrada"));
        // A new name on the page counts here, and is not told back.
        assert!(hear_name(&mut state(), "wifi:AA", &format!("{a}\tBig lamp\tHall")));
        tell_names(&mut state(), "wifi:AA");
        assert!(state().hubs[0].out.is_empty());
        assert_eq!(state().kept.lights[a].name, "Big lamp");
        // Taken away on the page: here too.
        assert!(hear_name(&mut state(), "wifi:AA", &format!("{a}\t\t")));
        tell_names(&mut state(), "wifi:AA");
        assert!(state().hubs[0].out.is_empty());
        assert_eq!(state().kept.lights[a].name, "");
        // Named here while the hub was away: what the hub still had does not win.
        state().hubs.clear();
        describe(a, Some("Newer"), Some("Hall")).unwrap();
        main_hub(true);
        assert!(!hear_name(&mut state(), "wifi:AA", &format!("{a}\tOlder\tHall")) && !hear_name(&mut state(), "wifi:AA", &format!("{b}\tPorche\tEntrada")));
        hear_name(&mut state(), "wifi:AA", "");
        tell_names(&mut state(), "wifi:AA");
        assert_eq!(std::mem::take(&mut state().hubs[0].out), [format!("CALL:{a}\tNewer\tHall\n")]);
        assert!(hear_name(&mut state(), "wifi:AA", &format!("{a}\tNewer\tHall")), "that settles it");
        assert!(state().kept.renamed.is_empty());
        state().kept.removed.insert(b.into());
        state().kept.lights.remove(b);
        assert!(!hear_name(&mut state(), "wifi:AA", &format!("{b}\tPorche\tEntrada")), "what was removed stays removed");
        test_over();
    }

    #[test]
    #[ignore = "needs hub/firmware/host/run.sh --build, and port 7703"]
    fn a_real_hub_program_is_added_with_its_code() {
        use std::io::BufRead;
        use std::process::{Command, Stdio};
        let _turn = test_turn();
        let folder = std::env::temp_dir().join(format!("hub-join-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let program = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../hub/firmware/.pio/host/hub");
        let mut hub = Command::new(program).current_dir(&folder).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let mut says = std::io::BufReader::new(hub.stdout.take().unwrap()).lines().map_while(Result::ok);
        let mut until = |start: &str| says.find(|l| l.starts_with(start)).unwrap();
        // It is on the Wi-Fi with another key, as when another Mac or nobody but a phone has set it up.
        let mut usb = hub.stdin.take().unwrap();
        usb.write_all(b"NET:Church\tlong enough\tffffffffffffffffffffffffffffffff\n").unwrap();
        until("WIFI:xiao\ton");
        usb.write_all(b"PAIR:60\n").unwrap();
        let light = until("LIGHT:").strip_prefix("LIGHT:").unwrap().rsplit_once(':').unwrap().0.to_owned();
        std::thread::sleep(Duration::from_millis(300));
        let id = read_hello(&until(HUB_HELLO)).unwrap().id;
        assert_eq!(Wireless::open(&id, "127.0.0.1").err().unwrap(), OTHER_KEY);
        heard(&mut state(), &Hub { id: id.clone(), name: "Hall".into(), program: PAGE_PROGRAM.to_string(), ..Hub::default() }, "127.0.0.1".into());
        assert!(join(&id, "ABCD-EFGH").unwrap_err().contains("shows no code"));
        usb.write_all(b"PAGE\n").unwrap();
        let code = until("CODE:")[5..].to_owned();
        assert!(join(&id, "ABCD-EFGH").unwrap_err().contains("not the code"));
        join(&id, &code.to_lowercase()).unwrap();
        assert!(view(&state()).is_empty());
        assert_eq!(state().kept.hubs[&id].address, "127.0.0.1");
        let mut ours = Wireless::open(&id, "127.0.0.1").unwrap();
        ours.write_all(format!("CALL:{light}\tLamp\tHall\nNAMES\n").as_bytes()).unwrap();
        assert_eq!(ours.line(&["CALLED:"], Duration::from_secs(3)).unwrap(), format!("CALLED:{light}\tLamp\tHall"), "its light is still there");
        hub.kill().unwrap();
        let _ = hub.wait();
        test_over();
    }

    #[test]
    fn only_hubs_that_are_not_ours_are_offered() {
        let _turn = test_turn();
        let hub = |id: &str, program: u32| Hub { id: id.into(), name: "Hall".into(), program: program.to_string(), ..Hub::default() };
        heard(&mut state(), &hub("OLD", PAGE_PROGRAM - 1), "10.0.0.5".into());
        assert!(view(&state()).is_empty(), "it has no code to show");
        heard(&mut state(), &hub("NEW", PAGE_PROGRAM), "10.0.0.6".into());
        assert_eq!(view(&state()), [AwayHub { id: "NEW".into(), name: "Hall".into() }]);
        assert!(join("NEW", "short").unwrap_err().contains("8 letters") && join("GONE", "ABCDEFGH").is_err());
        state().kept.hubs.insert("NEW".into(), KnownHub::default());
        heard(&mut state(), &hub("NEW", PAGE_PROGRAM), "10.0.0.6".into());
        assert!(view(&state()).is_empty(), "ours");
        state().refused.insert("NEW".into());
        heard(&mut state(), &hub("NEW", PAGE_PROGRAM), "10.0.0.6".into());
        assert_eq!(view(&state()).len(), 1, "it has another key now");
        test_over();
    }
}
