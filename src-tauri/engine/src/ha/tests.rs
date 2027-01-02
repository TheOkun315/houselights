use super::*;
use std::net::{TcpListener, TcpStream};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::thread::{self, JoinHandle};

const TOKEN: &str = "fake-only-token-never-a-real-credential";

struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("lightusher-ha-{}", random_name().unwrap()));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[derive(Clone)]
enum Reply {
    Normal,
    Refused,
    Broken,
    HugeLength,
    HugeBody,
    Redirect(String),
    Gone,
    Hang,
    Slow,
    Echo,
}
struct FakeState {
    reply: Reply,
    on: bool,
    removed: bool,
    unavailable: bool,
    calls: Vec<(String, String)>,
    authenticated: usize,
}
struct Fake {
    address: String,
    state: Arc<Mutex<FakeState>>,
    stop: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}
impl Fake {
    fn new() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = format!("http://{}/", listener.local_addr().unwrap());
        let state = Arc::new(Mutex::new(FakeState {
            reply: Reply::Normal,
            on: false,
            removed: false,
            unavailable: false,
            calls: vec![],
            authenticated: 0,
        }));
        let stop = Arc::new(AtomicBool::new(false));
        let (server_state, server_stop) = (state.clone(), stop.clone());
        let join = thread::spawn(move || {
            while !server_stop.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((mut socket, _)) => {
                        // On macOS it takes over the listener's "do not wait", and hung up when the question came a moment later.
                        socket.set_nonblocking(false).unwrap();
                        socket
                            .set_read_timeout(Some(Duration::from_secs(1)))
                            .unwrap();
                        socket
                            .set_write_timeout(Some(Duration::from_secs(1)))
                            .unwrap();
                        serve(&mut socket, &server_state, &server_stop);
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5))
                    }
                    Err(_) => break,
                }
            }
        });
        Self {
            address,
            state,
            stop,
            join: Some(join),
        }
    }
    fn credentials(&self) -> Credentials {
        Credentials {
            address: self.address.clone(),
            token: TOKEN.into(),
        }
    }
    fn reply(&self, reply: Reply) {
        self.state.lock().unwrap().reply = reply;
    }
}
impl Drop for Fake {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(join) = self.join.take() {
            join.join().unwrap();
        }
    }
}
fn serve(socket: &mut TcpStream, shared: &Mutex<FakeState>, stop: &AtomicBool) {
    let mut bytes = vec![];
    let mut one = [0];
    while !bytes.ends_with(b"\r\n\r\n") {
        if bytes.len() > 16_384 || socket.read_exact(&mut one).is_err() {
            return;
        }
        bytes.push(one[0]);
    }
    let header = String::from_utf8_lossy(&bytes);
    let first = header.lines().next().unwrap_or("").to_owned();
    let count = header
        .lines()
        .find_map(|line| {
            line.to_lowercase()
                .strip_prefix("content-length: ")
                .and_then(|n| n.parse::<usize>().ok())
        })
        .unwrap_or(0);
    if count > 16_384 {
        return;
    }
    let mut body = vec![0; count];
    if socket.read_exact(&mut body).is_err() {
        return;
    }
    let body = String::from_utf8(body).unwrap();
    let mut state = shared.lock().unwrap();
    if header
        .lines()
        .any(|line| line.eq_ignore_ascii_case(&format!("authorization: Bearer {TOKEN}")))
    {
        state.authenticated += 1;
    }
    state.calls.push((first.clone(), body));
    if state.calls.len() > 100 {
        state.calls.remove(0);
    }
    let reply = state.reply.clone();
    if matches!(reply, Reply::Slow) {
        drop(state);
        thread::sleep(Duration::from_millis(700));
        state = shared.lock().unwrap();
    }
    let (status, content) = match reply {
        Reply::Refused => (401, format!("{{\"message\":\"{TOKEN}\"}}")),
        Reply::Broken => (200, "[broken".into()),
        Reply::HugeLength => {
            drop(state);
            let _ = write!(socket, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", MAX_BODY + 1);
            return;
        }
        Reply::HugeBody => (200, " ".repeat(MAX_BODY as usize + 1)),
        Reply::Redirect(ref address) => {
            drop(state);
            let _ = write!(socket, "HTTP/1.1 302 Found\r\nLocation: {address}api/states\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            return;
        }
        Reply::Gone => return,
        Reply::Hang => {
            drop(state);
            let start = Instant::now();
            while start.elapsed() < TIMEOUT * 2 && !stop.load(Ordering::Relaxed) { thread::sleep(Duration::from_millis(10)); }
            return;
        }
        Reply::Echo => (200, serde_json::json!([{"entity_id":"light.test", "state":"on", "attributes":{"friendly_name":TOKEN}}]).to_string()),
        Reply::Normal | Reply::Slow if first.starts_with("POST ") => {
            state.on = first.contains("/turn_on ");
            (200, "[]".into())
        }
        Reply::Normal | Reply::Slow => {
            let mut list = vec![
                serde_json::json!({"entity_id":"switch.porch", "state":"off", "attributes":{"friendly_name":"Porch"}}),
                serde_json::json!({"entity_id":"lock.door", "state":"locked"}),
                serde_json::json!({"entity_id":"light.ours", "state":"off", "attributes":{"friendly_name":"Ours", "lightusher":true}}),
                serde_json::json!({"entity_id":"light.bad/path", "state":"off"}),
                serde_json::json!({"entity_id":"script.all", "state":"off"}),
            ];
            if !state.removed {
                list.push(serde_json::json!({"entity_id":"light.hall", "state":if state.unavailable { "unavailable" } else if state.on { "on" } else { "off" }, "attributes":{"friendly_name":"Hall"}}));
            }
            (200, serde_json::to_string(&list).unwrap())
        }
    };
    drop(state);
    // HugeBody deliberately omits a length so the read-side cap is exercised too.
    let length = if matches!(reply, Reply::HugeBody) {
        String::new()
    } else {
        format!("Content-Length: {}\r\n", content.len())
    };
    let _ = write!(
        socket,
        "HTTP/1.1 {status} OK\r\nContent-Type: application/json\r\n{length}Connection: close\r\n\r\n{content}"
    );
}

#[track_caller]
fn wait(mut condition: impl FnMut() -> bool) {
    let start = Instant::now();
    while !condition() {
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "Home Assistant test condition timed out"
        );
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn ha_addresses_and_ids_are_strict() {
    for valid in [
        "http://192.168.1.20:8123",
        "http://10.0.0.1",
        "http://homeassistant.local:8123",
        "http://homeassistant:8123",
        "http://172.16.1.1",
        "http://[fd12::1]:8123",
        "https://ha.example.org",
    ] {
        assert!(endpoint(valid).is_ok(), "{valid}");
    }
    for invalid in [
        "http://8.8.8.8",
        "http://homeassistant.local.example.org",
        "http://172.32.0.1",
        "http://169.254.169.254",
        "http://[::ffff:192.168.1.2]",
        "http://[fe80::1]",
        "http://0.0.0.0",
        "ftp://10.0.0.1",
        "https://a:password@ha.example.org",
        "https://ha.example.org/api",
        "https://ha.example.org/?token=x",
        "https://ha.example.org/#x",
        "https://ha.example.org:0",
        "https://ha.example.org\\@10.0.0.1",
    ] {
        assert!(endpoint(invalid).is_err(), "{invalid}");
    }
    for invalid in [
        "lock.door",
        "light.all\nSET:x",
        "light.a,b",
        "light.a/b",
        "switch.",
        "switch.A",
        "script.x",
    ] {
        assert!(entity_domain(invalid).is_none());
    }
    assert!(is_id("ha:switch.porch"));
    assert!(!is_id("00158D0001A2B3C4:1"));
    assert!(!is_id("ha:bad:light.hall"));
    assert!(check_token("bad\r\nX: y").is_err());
}

#[test]
fn ha_credentials_are_private_atomic_and_not_debuggable() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let temp = Temp::new();
    let kept = Credentials {
        address: "http://192.168.1.20:8123/".into(),
        token: TOKEN.into(),
    };
    save(&temp.0, &kept).unwrap();
    let path = temp.0.join("home-assistant").join(SECRET_FILE);
    assert_eq!(path.metadata().unwrap().mode() & 0o777, 0o600);
    assert_eq!(
        path.parent().unwrap().metadata().unwrap().mode() & 0o777,
        0o700
    );
    assert!(load(&temp.0).unwrap().is_some());
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
    assert!(load(&temp.0).is_err());
    save(&temp.0, &kept).unwrap();
    assert!(load(&temp.0).unwrap().is_some());
    std::fs::rename(&path, path.with_extension("old")).unwrap();
    symlink(path.with_extension("old"), &path).unwrap();
    assert!(load(&temp.0).is_err());
    std::fs::remove_file(&path).unwrap();
    std::fs::hard_link(path.with_extension("old"), &path).unwrap();
    assert!(load(&temp.0).is_err());
    let bad_dir = Temp::new();
    symlink(
        temp.0.join("home-assistant"),
        bad_dir.0.join("home-assistant"),
    )
    .unwrap();
    assert!(load(&bad_dir.0).is_err());
    assert!(
        !serde_json::to_string(&View::default())
            .unwrap()
            .contains(TOKEN)
    );
}

#[test]
fn ha_refused_list_broken_huge_and_echoed_secret() {
    let fake = Fake::new();
    let client = client().unwrap();
    let kept = fake.credentials();
    let lights = list(&client, &kept).unwrap();
    assert_eq!(lights.len(), 2);
    assert!(
        lights
            .iter()
            .any(|l| l.name == "Hall" && l.on == Some(false))
    );
    assert_eq!(fake.state.lock().unwrap().authenticated, 1);
    for (reply, expected) in [
        (Reply::Refused, Status::SignInRefused),
        (Reply::Broken, Status::InvalidReply),
        (Reply::HugeLength, Status::InvalidReply),
        (Reply::HugeBody, Status::InvalidReply),
        (Reply::Echo, Status::InvalidReply),
        (Reply::Gone, Status::NotReached),
    ] {
        fake.reply(reply);
        assert_eq!(list(&client, &kept), Err(expected));
    }
}

#[test]
fn ha_redirect_never_receives_the_token() {
    let fake = Fake::new();
    let target = Fake::new();
    fake.reply(Reply::Redirect(target.address.clone()));
    assert_eq!(
        list(&client().unwrap(), &fake.credentials()),
        Err(Status::NotReached)
    );
    assert!(target.state.lock().unwrap().calls.is_empty());
}

#[test]
fn ha_hanging_server_has_a_short_deadline() {
    let fake = Fake::new();
    fake.reply(Reply::Hang);
    let start = Instant::now();
    assert_eq!(
        list(&client().unwrap(), &fake.credentials()),
        Err(Status::NotReached)
    );
    assert!(start.elapsed() < TIMEOUT + Duration::from_secs(1));
}

#[test]
fn ha_worker_switches_hears_others_recovers_and_keeps_removed_lights_unknown() {
    let _turn = crate::hubs::test_turn();
    crate::hubs::test_over();
    let fake = Fake::new();
    let temp = Temp::new();
    crate::hubs::use_folder(&temp.0);
    connect(&fake.address, TOKEN).unwrap();
    wait(|| view().status == Status::Connected);
    let choices = lights();
    assert!(!choices.iter().any(|l| l.name == "Ours"), "from our own hubs, so it is here already");
    let id = choices
        .iter()
        .find(|l| l.name == "Hall")
        .unwrap()
        .id
        .clone();
    assert!(
        crate::hubs::building().lights.is_empty(),
        "listing must not select lights"
    );
    add(std::slice::from_ref(&id)).unwrap();
    crate::hubs::describe(&id, Some("My hall"), Some("Hallway")).unwrap();
    assert_eq!(
        crate::hubs::building().lights[0].on,
        Some(false),
        "HA works without a Zigbee hub"
    );
    let unselected = choices
        .iter()
        .find(|l| l.name == "Porch")
        .unwrap()
        .id
        .clone();
    crate::hubs::set(&[unselected], true).unwrap();
    assert!(
        !fake
            .state
            .lock()
            .unwrap()
            .calls
            .iter()
            .any(|(path, _)| path.starts_with("POST "))
    );
    crate::hubs::set(std::slice::from_ref(&id), true).unwrap();
    wait(|| crate::hubs::building().lights[0].on == Some(true));
    {
        let state = fake.state.lock().unwrap();
        let call = state
            .calls
            .iter()
            .find(|(path, _)| path.starts_with("POST "))
            .unwrap();
        assert_eq!(call.0, "POST /api/services/light/turn_on HTTP/1.1");
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&call.1).unwrap(),
            serde_json::json!({"entity_id":["light.hall"]})
        );
    }
    fake.state.lock().unwrap().on = false; // A wall switch / other Home Assistant client.
    wait(|| crate::hubs::building().lights[0].on == Some(false));
    fake.reply(Reply::Gone);
    wait(|| view().status == Status::NotReached);
    assert_eq!(crate::hubs::building().lights[0].on, None);
    assert!(crate::hubs::set(std::slice::from_ref(&id), true).is_err());
    let calls_before = fake
        .state
        .lock()
        .unwrap()
        .calls
        .iter()
        .filter(|(p, _)| p.starts_with("POST "))
        .count();
    fake.reply(Reply::Normal);
    wait(|| view().status == Status::Connected);
    assert_eq!(
        fake.state
            .lock()
            .unwrap()
            .calls
            .iter()
            .filter(|(p, _)| p.starts_with("POST "))
            .count(),
        calls_before,
        "no command replay on recovery"
    );
    fake.state.lock().unwrap().unavailable = true;
    wait(|| crate::hubs::building().lights[0].on.is_none());
    // One lamp that is unplugged does not keep the others of its room from switching.
    let porch = "ha:switch.porch".to_owned();
    add(std::slice::from_ref(&porch)).unwrap();
    assert!(crate::hubs::set(&[id.clone(), porch.clone()], true).is_err(), "it is said");
    wait(|| fake.state.lock().unwrap().calls.iter().any(|(path, body)| path.contains("/switch/turn_on") && body.contains("switch.porch")));
    crate::hubs::forget(&porch).unwrap();
    fake.state.lock().unwrap().removed = true;
    wait(|| !lights().iter().any(|l| l.id == id));
    assert_eq!(crate::hubs::building().lights[0].on, None);
    assert_eq!(crate::hubs::building().lights[0].name, "My hall");
    assert!(crate::hubs::set(std::slice::from_ref(&id), true).is_err());
    let building_file = std::fs::read_to_string(temp.0.join("building.json")).unwrap();
    assert!(!building_file.contains(TOKEN));
    assert!(
        !serde_json::to_string(&crate::hubs::building())
            .unwrap()
            .contains(TOKEN)
    );
    // Startup restores the token and selection from separate files.
    crate::hubs::use_folder(&temp.0);
    fake.state.lock().unwrap().removed = false;
    fake.state.lock().unwrap().unavailable = false;
    wait(|| lights().iter().any(|l| l.id == id));
    assert_eq!(crate::hubs::building().lights[0].room, "Hallway");
    crate::hubs::forget(&id).unwrap();
    assert!(crate::hubs::building().lights.is_empty());
    disconnect().unwrap();
    wait(|| view().status == Status::NotConfigured);
    assert!(!temp.0.join("home-assistant").join(SECRET_FILE).exists());
    crate::hubs::test_over();
}

/// Both have a light.hall. What is asked for just after the change was seen in the first one, and is not for the second.
#[test]
fn ha_an_order_never_reaches_the_next_connection() {
    let _turn = crate::hubs::test_turn();
    crate::hubs::test_over();
    let (one, two) = (Fake::new(), Fake::new());
    let temp = Temp::new();
    crate::hubs::use_folder(&temp.0);
    connect(&one.address, TOKEN).unwrap();
    wait(|| view().status == Status::Connected);
    let id = "ha:light.hall".to_owned();
    add(std::slice::from_ref(&id)).unwrap();
    one.reply(Reply::Slow);
    let asked = |fake: &Fake| fake.state.lock().unwrap().calls.len();
    let before = asked(&one);
    wait(|| asked(&one) > before); // The worker is in the middle of asking the first one.
    connect(&two.address, TOKEN).unwrap();
    assert!(crate::hubs::set(std::slice::from_ref(&id), true).is_err());
    assert!(lights().is_empty());
    wait(|| view().status == Status::Connected);
    assert_eq!(view().address, two.address);
    thread::sleep(Duration::from_millis(300));
    for fake in [&one, &two] {
        assert!(!fake.state.lock().unwrap().calls.iter().any(|(path, _)| path.starts_with("POST ")));
    }
    crate::hubs::set(std::slice::from_ref(&id), true).unwrap();
    wait(|| two.state.lock().unwrap().on);
    crate::hubs::forget(&id).unwrap();
    disconnect().unwrap();
    wait(|| view().status == Status::NotConfigured);
    crate::hubs::test_over();
}

/// HA_ADDRESS and the file HA_TOKEN_FILE: a Home Assistant with its `demo` lights.
#[test]
#[ignore = "needs a Home Assistant"]
fn ha_a_real_one_switches() {
    let _turn = crate::hubs::test_turn();
    crate::hubs::test_over();
    let temp = Temp::new();
    crate::hubs::use_folder(&temp.0);
    let token = std::fs::read_to_string(std::env::var("HA_TOKEN_FILE").unwrap()).unwrap();
    let address = std::env::var("HA_ADDRESS").unwrap();
    assert!(client().unwrap().get("https://lightusher.com/").send().unwrap().status().is_success(), "https works too");
    connect(&address, "not-the-token").unwrap();
    wait(|| view().status == Status::SignInRefused);
    connect(&address, token.trim()).unwrap();
    wait(|| view().status == Status::Connected);
    let there = lights();
    println!("{there:?}");
    let ids: Vec<_> = there.iter().map(|l| l.id.clone()).filter(|id| id.contains("bed_light") || id.contains("kitchen") || id.contains("switch.")).collect();
    add(&ids).unwrap();
    for on in [true, false, true] {
        let asked = Instant::now();
        crate::hubs::set(&ids, on).unwrap();
        wait(|| crate::hubs::building().lights.iter().all(|l| l.on == Some(on)));
        println!("{} lights {on} after {:?}", ids.len(), asked.elapsed());
        std::thread::sleep(Duration::from_millis(300));
    }
    disconnect().unwrap();
    wait(|| view().status == Status::NotConfigured);
    crate::hubs::test_over();
}
