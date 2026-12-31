//! Home Assistant building lights, independent of the show and its DMX threads.
//!
//! One worker polls REST; the calling thread only validates and queues bounded work.
//! Only explicitly selected light/switch entities can be controlled. Never retry a
//! service call: after a timeout its outcome is unknown. A fresh poll tells the truth.

use std::collections::BTreeMap;
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::net::IpAddr;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::{
    Mutex, OnceLock,
    mpsc::{self, Receiver, SyncSender},
};
use std::time::{Duration, Instant};

use reqwest::{
    Url,
    blocking::Client,
    header::{AUTHORIZATION, CONTENT_TYPE, HeaderValue},
    redirect::Policy,
};
use serde::{Deserialize, Serialize};

const POLL: Duration = Duration::from_secs(3);
/// A name like homeassistant.local can take five seconds to be found, the first time.
const TIMEOUT: Duration = Duration::from_secs(7);
/// An order that waited longer than this behind something else is dropped: nobody expects it any more.
const STALE: Duration = Duration::from_secs(3);
const FRESH: Duration = Duration::from_secs(12);
const MAX_BODY: u64 = 2 * 1024 * 1024;
const MAX_ENTITIES: usize = 1024;
pub(crate) const MAX_SELECTED: usize = 128;
/// `ha:light.hall`, beside the hubs' own `00158D0001A2B3C4:1`. The same after another address or a new access token.
const PREFIX: &str = "ha:";
const SECRET_FILE: &str = "credentials.json";
const ADDRESS: &str = "Give Home Assistant's address in the building, such as http://homeassistant.local:8123, or one that begins with https";
const NOT_REACHED: &str = "Home Assistant is not reached";
const BUSY: &str = "Home Assistant is still busy with the last order. Try again";
const STORAGE: &str = "The access token could not be saved on this Mac";

/// For the window, several times a second: the lights to choose from are asked for apart, see lights(). Never the token.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub status: Status,
    pub address: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    #[default]
    NotConfigured,
    Connecting,
    Connected,
    NotReached,
    SignInRefused,
    InvalidReply,
    PrivateFileError,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Light {
    pub id: String,
    pub name: String,
    /// None means unavailable or unknown, never a guessed off state.
    pub on: Option<bool>,
}

// Deliberately neither Debug nor publicly serializable. This is the ONLY persisted
// record containing the token, under a private directory, never in building.json.
#[derive(Serialize, Deserialize)]
struct Credentials {
    address: String,
    token: String,
}

#[derive(Default)]
struct Shared {
    view: View,
    lights: Vec<Light>,
    fresh: Option<Instant>,
    /// Counts the changes of connection asked for. The worker, which does them in the same order, counts them too, and says nothing about an earlier one.
    connection: u64,
}

struct Bridge {
    tx: SyncSender<Job>,
    shared: std::sync::Arc<Mutex<Shared>>,
}

enum Job {
    Folder(PathBuf),
    Connect {
        address: String,
        token: String,
    },
    Disconnect,
    Set {
        ids: Vec<String>,
        on: bool,
        issued: Instant,
    },
}

static BRIDGE: OnceLock<Result<Bridge, ()>> = OnceLock::new();

fn bridge() -> Result<&'static Bridge, String> {
    BRIDGE
        .get_or_init(|| {
            let (tx, rx) = mpsc::sync_channel(8);
            let shared = std::sync::Arc::new(Mutex::new(Shared::default()));
            let view = shared.clone();
            std::thread::Builder::new()
                .name("home-assistant".into())
                .spawn(move || worker(rx, view))
                .map_err(|_| ())?;
            Ok(Bridge { tx, shared })
        })
        .as_ref()
        .map_err(|_| NOT_REACHED.into())
}

/// Another connection, or none. From this moment the lights of the one before cannot be asked for, although the worker may still be busy with it.
fn change(job: Job) -> Result<(), String> {
    let bridge = bridge()?;
    let mut shared = bridge.shared.lock().unwrap_or_else(|e| e.into_inner());
    let status = if matches!(job, Job::Connect { .. }) { Status::Connecting } else { shared.view.status };
    bridge.tx.try_send(job).map_err(|_| BUSY)?;
    shared.view.status = status;
    shared.connection += 1;
    shared.fresh = None;
    shared.lights.clear();
    Ok(())
}

/// Called with the same application-data folder as hubs::use_folder, never a show.
/// Disk and network I/O take place on the worker. inspect view() for the outcome.
pub(crate) fn use_folder(folder: &Path) {
    let _ = change(Job::Folder(folder.to_owned()));
}

/// Accept a user-entered origin (no URL path, password, query or fragment) and token.
/// Acceptance means queued, not signed in; view().status reports the result.
pub fn connect(address: &str, token: &str) -> Result<(), String> {
    let address = endpoint(address)?.to_string();
    check_token(token)?;
    change(Job::Connect {
        address,
        token: token.into(),
    })
}

/// Delete the private credentials and stop controlling this connection. Selected
/// building lights stay in their rooms, not reached, until removed with hubs::forget.
pub fn disconnect() -> Result<(), String> {
    change(Job::Disconnect)
}

fn shared() -> Option<std::sync::MutexGuard<'static, Shared>> {
    let bridge = BRIDGE.get()?.as_ref().ok()?;
    Some(bridge.shared.lock().unwrap_or_else(|e| e.into_inner()))
}

impl Shared {
    fn status(&self) -> Status {
        let stale = !self.fresh.is_some_and(|at| at.elapsed() <= FRESH);
        if self.view.status == Status::Connected && stale { Status::NotReached } else { self.view.status }
    }
}

pub fn view() -> View {
    shared().map_or_else(View::default, |shared| View { status: shared.status(), address: shared.view.address.clone() })
}

/// Everything there that LightUsher could switch; empty while it is not reached.
pub fn lights() -> Vec<Light> {
    shared().filter(|shared| shared.status() == Status::Connected).map_or_else(Vec::new, |shared| shared.lights.clone())
}

/// Of these, the ones Home Assistant has now, and whether they are on. None: it does not know either.
pub(crate) fn states<'a>(ids: impl Iterator<Item = &'a String>) -> BTreeMap<String, Option<bool>> {
    let Some(shared) = shared().filter(|shared| shared.status() == Status::Connected) else { return BTreeMap::new() };
    ids.filter_map(|id| shared.lights.iter().find(|l| l.id == *id).map(|l| (id.clone(), l.on))).collect()
}

/// Its name on a touch panel: small letters, digits and `_`, at most 24.
pub(crate) fn short(id: &str) -> String {
    use sha2::{Digest, Sha256};
    let sum: String = Sha256::digest(id).iter().take(11).map(|b| format!("{b:02x}")).collect();
    format!("h_{sum}")
}

/// Add only IDs from the latest list. Existing user names/rooms are preserved.
/// Removing a choice uses hubs::forget, just like removing a Zigbee light.
pub fn add(ids: &[String]) -> Result<(), String> {
    if view().status != Status::Connected {
        return Err(NOT_REACHED.into());
    }
    let current = lights();
    if ids.len() > MAX_SELECTED {
        return Err("LightUsher takes at most 128 lights from Home Assistant".into());
    }
    let lights: Option<Vec<_>> = ids
        .iter()
        .map(|id| current.iter().find(|l| l.id == *id).cloned())
        .collect();
    crate::hubs::ha_add(&lights.ok_or("One of these lights is no longer in Home Assistant. Choose again")?)
}

pub(crate) fn is_id(id: &str) -> bool {
    id.strip_prefix(PREFIX).is_some_and(|entity| entity_domain(entity).is_some())
}

fn entity_domain(entity: &str) -> Option<&str> {
    let (domain, name) = entity.split_once('.')?;
    ((domain == "light" || domain == "switch")
        && !name.is_empty()
        && name.len() <= 200
        && name
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_'))
    .then_some(domain)
}

/// Which of them it could ask for: one that is unplugged does not keep the rest of its room from switching.
pub(crate) fn set(mut ids: Vec<String>, on: bool) -> Result<Vec<String>, String> {
    let bridge = bridge()?;
    // Seen and sent under one lock: what follows a change of connection in the queue was seen through the new one.
    let shared = bridge.shared.lock().unwrap_or_else(|e| e.into_inner());
    ids.retain(|id| shared.status() == Status::Connected && shared.lights.iter().any(|l| l.id == *id && l.on.is_some()));
    ids.truncate(MAX_SELECTED);
    if ids.is_empty() {
        return Err(NOT_REACHED.into());
    }
    bridge.tx.try_send(Job::Set { ids: ids.clone(), on, issued: Instant::now() }).map_err(|_| BUSY)?;
    Ok(ids)
}

fn check_token(token: &str) -> Result<(), String> {
    // JWTs and opaque bearer tokens: reject control characters and URL/config syntax.
    if token.is_empty()
        || token.len() > 4096
        || !token
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-._~+/=".contains(&c))
    {
        return Err("That is not an access token. Copy the whole of it from Home Assistant".into());
    }
    Ok(())
}

fn endpoint(address: &str) -> Result<Url, String> {
    if address.len() > 512
        || address.chars().any(|c| c.is_control() || c.is_whitespace())
        || address.contains('\\')
    {
        return Err(ADDRESS.into());
    }
    let url = Url::parse(address).map_err(|_| ADDRESS)?;
    if !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || url.path() != "/"
        || url.host_str().is_none()
        || url.port() == Some(0)
    {
        return Err(ADDRESS.into());
    }
    match url.scheme() {
        "https" => Ok(url),
        "http" => {
            // The access key goes over it in the open, so only within the building: a private address, or a name that
            // only a home network gives out, such as homeassistant.local.
            let host = url.host_str().unwrap_or("").trim_matches(['[', ']']);
            let private = match host.parse::<IpAddr>() {
                Ok(IpAddr::V4(ip)) => ip.is_private() || cfg!(test) && ip.is_loopback(),
                Ok(IpAddr::V6(ip)) => ip.segments()[0] & 0xfe00 == 0xfc00 || cfg!(test) && ip.is_loopback(),
                Err(_) => !host.contains('.') || [".local", ".lan", ".internal", ".home.arpa"].iter().any(|end| host.ends_with(end)),
            };
            if private {
                Ok(url)
            } else {
                Err(ADDRESS.into())
            }
        }
        _ => Err(ADDRESS.into()),
    }
}

fn private_dir(folder: &Path) -> Result<PathBuf, String> {
    let dir = folder.join("home-assistant");
    match std::fs::DirBuilder::new().mode(0o700).create(&dir) {
        Ok(()) => (),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => (),
        Err(_) => return Err(STORAGE.into()),
    }
    let meta = std::fs::symlink_metadata(&dir).map_err(|_| STORAGE)?;
    if !meta.is_dir() || meta.mode() & 0o777 != 0o700 || meta.uid() != unsafe { libc::geteuid() } {
        return Err(STORAGE.into());
    }
    Ok(dir)
}

fn load(folder: &Path) -> Result<Option<Credentials>, String> {
    if !folder.join("home-assistant").exists() {
        return Ok(None);  // most Macs: nothing is made for what is not used
    }
    let path = private_dir(folder)?.join(SECRET_FILE);
    let mut file = match OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
    {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(STORAGE.into()),
    };
    let meta = file.metadata().map_err(|_| STORAGE)?;
    if !meta.is_file()
        || meta.mode() & 0o777 != 0o600
        || meta.uid() != unsafe { libc::geteuid() }
        || meta.nlink() != 1
        || meta.len() > 8192
    {
        return Err(STORAGE.into());
    }
    let mut bytes = Vec::new();
    (&mut file)
        .take(8193)
        .read_to_end(&mut bytes)
        .map_err(|_| STORAGE)?;
    if bytes.len() > 8192 {
        return Err(STORAGE.into());
    }
    let kept: Credentials = serde_json::from_slice(&bytes).map_err(|_| STORAGE)?;
    endpoint(&kept.address).map_err(|_| STORAGE)?;
    check_token(&kept.token).map_err(|_| STORAGE)?;
    Ok(Some(kept))
}

fn random_name() -> Result<String, String> {
    let mut bytes = [0; 16];
    File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut bytes))
        .map_err(|_| STORAGE)?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

fn save(folder: &Path, kept: &Credentials) -> Result<(), String> {
    let dir = private_dir(folder)?;
    let temp = dir.join(format!(".new-{}", random_name()?));
    let result = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temp)
            .map_err(|_| STORAGE)?;
        let bytes = serde_json::to_vec(kept).map_err(|_| STORAGE)?;
        file.write_all(&bytes)
            .and_then(|_| file.sync_all())
            .map_err(|_| STORAGE)?;
        std::fs::rename(&temp, dir.join(SECRET_FILE)).map_err(|_| STORAGE)?;
        File::open(&dir)
            .and_then(|f| f.sync_all())
            .map_err(|_| STORAGE)?;
        Ok(())
    })();
    let _ = std::fs::remove_file(temp);
    result
}

fn client() -> Result<Client, Status> {
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();  // fails when the app has done so already
    Client::builder()
        .no_proxy()
        .redirect(Policy::none())
        .connect_timeout(TIMEOUT)
        .timeout(TIMEOUT)
        .pool_max_idle_per_host(1)
        .pool_idle_timeout(Duration::from_secs(30))
        .build()
        .map_err(|_| Status::NotReached)
}

fn request(
    client: &Client,
    kept: &Credentials,
    path: &str,
    body: Option<String>,
) -> Result<Vec<u8>, Status> {
    let url = format!("{}{}", kept.address, path);
    let mut header = HeaderValue::from_str(&format!("Bearer {}", kept.token))
        .map_err(|_| Status::SignInRefused)?;
    header.set_sensitive(true);
    let request = if let Some(body) = body {
        client
            .post(url)
            .header(CONTENT_TYPE, "application/json")
            .body(body)
    } else {
        client.get(url)
    };
    let response = request
        .header(AUTHORIZATION, header)
        .send()
        .map_err(|_| Status::NotReached)?;
    match response.status().as_u16() {
        200 => (),
        401 | 403 => return Err(Status::SignInRefused),
        _ => return Err(Status::NotReached), // Never surface response/error text, even for a redirect.
    }
    if response.content_length().is_some_and(|n| n > MAX_BODY) {
        return Err(Status::InvalidReply);
    }
    let mut bytes = Vec::new();
    response
        .take(MAX_BODY + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Status::NotReached)?;
    if bytes.len() as u64 > MAX_BODY {
        return Err(Status::InvalidReply);
    }
    Ok(bytes)
}

#[derive(Deserialize)]
struct HaState {
    entity_id: String,
    state: String,
    #[serde(default)]
    attributes: Attributes,
}
#[derive(Default, Deserialize)]
struct Attributes {
    friendly_name: Option<String>,
    /// A light of our own hubs, which Home Assistant has from LightUsher's add-on: it is here already.
    #[serde(default)]
    lightusher: bool,
}

fn list(client: &Client, kept: &Credentials) -> Result<Vec<Light>, Status> {
    let bytes = request(client, kept, "api/states", None)?;
    let states: Vec<HaState> = serde_json::from_slice(&bytes).map_err(|_| Status::InvalidReply)?;
    let mut lights = BTreeMap::new();
    for state in states {
        if entity_domain(&state.entity_id).is_none() || state.attributes.lightusher {
            continue;
        }
        let name = state
            .attributes
            .friendly_name
            .unwrap_or_else(|| state.entity_id.clone());
        // A hostile endpoint must not echo the credential into a public view/file.
        if name.contains(&kept.token) || state.entity_id.contains(&kept.token) {
            return Err(Status::InvalidReply);
        }
        let id = format!("{PREFIX}{}", state.entity_id);
        let on = match state.state.as_str() {
            "on" => Some(true),
            "off" => Some(false),
            _ => None,
        };
        let name = name
            .chars()
            .filter(|c| !c.is_control())
            .take(crate::hubs::NAME_LENGTH)
            .collect();
        if lights.insert(id.clone(), Light { id, name, on }).is_some()
            || lights.len() > MAX_ENTITIES
        {
            return Err(Status::InvalidReply);
        }
    }
    Ok(lights.into_values().collect())
}

fn publish(shared: &Mutex<Shared>, connection: u64, status: Status, lights: Vec<Light>) {
    let mut shared = shared.lock().unwrap_or_else(|e| e.into_inner());
    if shared.connection != connection {
        return;  // somebody has asked for another one meanwhile, and that is next
    }
    (shared.view.status, shared.lights) = (status, lights);
    shared.fresh = (status == Status::Connected).then(Instant::now);
}

fn worker(rx: Receiver<Job>, shared: std::sync::Arc<Mutex<Shared>>) {
    let mut folder = None;
    let mut kept: Option<Credentials> = None;
    let mut client = None;
    let mut latest = Vec::<Light>::new();
    let mut next = Instant::now();
    let mut failures = 0u32;
    let mut connection = 0;
    loop {
        let delay = if kept.is_some() {
            next.saturating_duration_since(Instant::now())
        } else {
            Duration::from_secs(3600)
        };
        let job = rx.recv_timeout(delay);
        if matches!(job, Ok(Job::Folder(_) | Job::Connect { .. } | Job::Disconnect)) {
            connection += 1;
        }
        match job {
            Ok(Job::Folder(path)) => {
                // No network while holding either the building lock or view lock.
                kept = match load(&path) {
                    Ok(value) => {
                        publish(
                            &shared,
                            connection,
                            if value.is_some() {
                                Status::Connecting
                            } else {
                                Status::NotConfigured
                            },
                            vec![],
                        );
                        value
                    }
                    Err(_) => {
                        publish(&shared, connection, Status::PrivateFileError, vec![]);
                        None
                    }
                };
                folder = Some(path);
                latest.clear();
                next = Instant::now();
            }
            Ok(Job::Connect { address, token }) => {
                let result = (|| {
                    let folder = folder.as_ref().ok_or(STORAGE)?;
                    let value = Credentials {
                        address,
                        token,
                    };
                    save(folder, &value)?;
                    Ok::<_, String>(value)
                })();
                match result {
                    Ok(value) => {
                        kept = Some(value);
                        publish(&shared, connection, Status::Connecting, vec![]);
                    }
                    Err(_) => {
                        kept = None;
                        publish(&shared, connection, Status::PrivateFileError, vec![]);
                    }
                }
                latest.clear();
                next = Instant::now();
            }
            Ok(Job::Disconnect) => {
                kept = None;
                latest.clear();
                let result = folder
                    .as_ref()
                    .ok_or_else(|| STORAGE.to_owned())
                    .and_then(|f| private_dir(f))
                    .and_then(|dir| match std::fs::remove_file(dir.join(SECRET_FILE)) {
                        Ok(()) => Ok(()),
                        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                        Err(_) => Err(STORAGE.into()),
                    });
                publish(
                    &shared,
                    connection,
                    if result.is_ok() {
                        Status::NotConfigured
                    } else {
                        Status::PrivateFileError
                    },
                    vec![],
                );
            }
            Ok(Job::Set { ids, on, issued }) => {
                if issued.elapsed() > STALE {
                    continue;
                }
                if let (Some(kept), Some(client)) = (&kept, &client) {
                    // Recheck selection at dispatch: a forgotten light or old connection
                    // queued before a reconnect must never receive a late command.
                    let allowed: Vec<_> = ids
                        .iter()
                        .filter(|id| {
                            crate::hubs::ha_selected(id)
                                && latest.iter().any(|l| l.id == **id && l.on.is_some())
                        })
                        .collect();
                    for domain in ["light", "switch"] {
                        if issued.elapsed() > STALE {
                            break;
                        }
                        let entities: Vec<_> = allowed
                            .iter()
                            .filter_map(|id| id.strip_prefix(PREFIX))
                            .filter(|entity| entity_domain(entity) == Some(domain))
                            .collect();
                        if entities.is_empty() {
                            continue;
                        }
                        let body = serde_json::json!({ "entity_id": entities }).to_string();
                        let path = format!(
                            "api/services/{domain}/turn_{}",
                            if on { "on" } else { "off" }
                        );
                        if let Err(status) = request(client, kept, &path, Some(body)) {
                            latest.clear();
                            publish(&shared, connection, status, vec![]);
                            break;
                        }
                    }
                    next = Instant::now(); // A service result is not an authoritative state snapshot.
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => (),
        }
        shared.lock().unwrap_or_else(|e| e.into_inner()).view.address = kept.as_ref().map(|kept| kept.address.clone()).unwrap_or_default();
        if let Some(kept) = &kept {
            if Instant::now() < next {
                continue;
            }
            if client.is_none() {
                client = self::client().ok();
            }
            let result = client
                .as_ref()
                .ok_or(Status::NotReached)
                .and_then(|client| list(client, kept));
            match result {
                Ok(lights) => {
                    failures = 0;
                    latest = lights.clone();
                    publish(&shared, connection, Status::Connected, lights);
                    next = Instant::now() + POLL;
                }
                Err(status) => {
                    latest.clear();
                    publish(&shared, connection, status, vec![]);
                    failures = failures.saturating_add(1);
                    next = Instant::now() + Duration::from_secs((1u64 << failures.min(5)).min(30));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
