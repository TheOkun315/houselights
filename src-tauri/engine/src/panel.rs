//! Touch panels (the "Cheap Yellow Display" boards) plugged into this Mac by USB. LightUsher
//! speaks the panel program's own line protocol, which the separate panel helper also speaks:
//!
//! ```text
//! panel -> Mac   HELLO:houselights-panel:<version>:<board>:<layout hash>  every second (before program 36,
//!                HELLO:lightkey-panel:..., still accepted)
//!                BTN:<id>                                               a tap
//! Mac -> panel   LAYOUT, S<tab>..., B<tab>..., END:<hash>               the buttons, when the hashes differ
//!                ARM:<id>                                             program 36: tap again within 3 seconds
//!                ACK:<id> | ERR:<id>:<reason>                           the answer to a tap
//!                HB:1, STATE:<id>:<0|1>                                 every second: which buttons are lit
//!                TIME:<unix seconds>:<UTC offset seconds>               every second: for the lock screen's clock
//!                LANG:<en|es>                                            every second: the panel's words (program 37)
//!                LEVEL:@house:<0-100>                                   every second: how the house lights are set
//!                                                                        (program 46); its sheet sends @house=<level>
//!                MSG:<number><tab><text> | MSG:                         every second: a message from the booth, full screen
//!                                                                        until tapped (program 47); see messages.rs
//!                FIND:1                                                  once: flash "Here" for a few seconds, so
//!                                                                        the panel can be found (program 43)
//! ```
//!
//! Program 36 adds reserved @blackout and @panic buttons before the show's scenes. Blackout-on
//! and Panic need two taps on the same panel within 3 seconds; Blackout-off needs one. Blackout
//! is lit while on, Panic never is, and scene buttons are lit while their scene is on. Nothing is sent to a device until it has said hello, and only the two
//! panels' USB chips are ever opened: USB DMX interfaces are serial devices too.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{ErrorKind, Read, Write};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, Weak};
use std::time::{Duration, Instant};

use serde::Serialize;
use serialport::SerialPortType;

use crate::osc::Recorder;
use crate::rig::Live;
use crate::show::{Action, PANEL_FADER, PanelRole, STAGE, Scene, Show, Target};
use crate::{Engine, OutputSelection};

/// USB ids of the panels' serial chips.
const PANEL_CHIPS: [((u16, u16), &str); 2] = [((0x1A86, 0x7523), "2.8-inch panel"), ((0x303A, 0x1001), "4-inch panel")];
/// How a panel introduces itself: program 36 and later, and before that (still accepted).
const HELLO: &str = "HELLO:houselights-panel:";
const OLD_HELLO: &str = "HELLO:lightkey-panel:";
/// A device that says nothing for this long is not a panel. A panel needs about 2 s to start.
const HELLO_TIMEOUT: Duration = Duration::from_secs(6);
/// A panel says hello every second.
const PANEL_LOST: Duration = Duration::from_secs(10);
const NOT_A_PANEL_PAUSE: Duration = Duration::from_secs(60);
/// A chip without a program starts over every second or two, and a board with its own USB drops off it each time
/// (ESP32-C3, 1 Jan 2027: it never stayed for the 6 s of silence above, so it was never offered a program).
const EMPTY_LOST: Duration = Duration::from_secs(5);
const EMPTY_PAUSE: Duration = Duration::from_secs(15);
/// After a failed open, for example while the panel helper holds the panel.
const BUSY_PAUSE: Duration = Duration::from_secs(5);
const RESEND_LAYOUT: Duration = Duration::from_secs(3);
/// What the panel program accepts.
const MAX_LAYOUT: usize = 15999;
const LEGACY_BUTTONS: usize = 12;
const LABEL_LENGTH: usize = 40;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PanelInfo {
    pub device: String,
    /// "2.8-inch panel" or "4-inch panel".
    pub kind: String,
    /// The panel program's own name for its board, and its version.
    pub board: String,
    pub version: String,
    /// What the panel says about its Wi-Fi (program version 4): off, joining, ok, no-house,
    /// wrong-pin or locked, then its address and network. None from older programs.
    pub wifi: Option<PanelWifi>,
    /// Its chip's MAC address, and the name and description kept in the panel (program version 11); empty before.
    pub id: String,
    pub name: String,
    pub about: String,
    /// Where it is, which chooses its buttons ("house" or "booth", program version 13; house before).
    pub role: PanelRole,
    /// It has room to take a program over Wi-Fi (it says so from version 18).
    pub ota: bool,
}

/// The longest panel name and description, as the panel program keeps them.
pub const PANEL_NAME_LENGTH: usize = 24;
pub const PANEL_ABOUT_LENGTH: usize = 60;

/// A name or description made safe for the panel: printable, one line, cut to `most` bytes at a whole letter.
fn tidy_text(text: &str, most: usize) -> String {
    let mut out = String::new();
    for c in text.trim().chars().filter(|c| !c.is_control()) {
        if out.len() + c.len_utf8() > most {
            break;
        }
        out.push(c);
    }
    out
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PanelWifi {
    pub state: String,
    pub address: String,
    pub network: String,
}

#[derive(Clone, Copy)]
enum Slot {
    Busy,
    RetryAt(Instant),
}

#[derive(Default)]
struct Shared {
    connected: Vec<PanelInfo>,
    slots: HashMap<String, Slot>,
    /// Lines waiting to be sent to a panel, by device.
    outbox: HashMap<String, String>,
    /// Plugged-in boards with a panel's USB chip that did not say hello: new boards without the panel program.
    blank: HashMap<String, &'static str>,
    /// Those of them whose chip says that it has no program.
    empty: HashMap<String, EmptyBoard>,
    /// Boards that do a hub's Wi-Fi (hub/front), plugged in here by themselves or with their hub.
    wifi_boards: BTreeMap<String, WifiBoard>,
    /// Program installs over USB, by device: running, or how they ended.
    installs: HashMap<String, InstallState>,
    /// Panels heard from over USB, by chip id (the MAC address, hex), with their names: a board that goes quiet on
    /// USB is then recognised rather than taken for a new one.
    known: HashMap<String, String>,
}

/// A board with a panel's USB chip that does not run the panel program (yet).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BlankBoard {
    pub device: String,
    pub kind: String,
    /// Its chip id (from the USB serial number, hex without colons), when the USB chip gives one.
    pub id: String,
    /// Set when this is a panel LightUsher has talked to before: its name, or "" if it had none. Then it is not new,
    /// its USB connection is stuck, and unplugging it fixes that.
    pub known: Option<String>,
    /// Set when this is a building hub that was set up from here: its name.
    pub hub: Option<String>,
    /// Its chip, as in "esp32c3", when it has no program and said so.
    pub chip: Option<String>,
}

/// A board on USB that does a hub's Wi-Fi, by what it says of itself.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WifiBoard {
    pub device: String,
    pub program: u32,
    /// Its wires to a hub work.
    pub has_hub: bool,
    /// LightUsher has a newer program for it.
    pub can_update: bool,
}

/// A program install over USB: how far it is, and how it ended.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallState {
    pub percent: u8,
    pub done: bool,
    pub error: Option<String>,
    /// Installed, but the panel did not answer afterwards: its USB connection needs unplugging and plugging in.
    pub silent: bool,
}

/// Whether a USB chip is one the panels use.
pub fn is_panel_chip(vid: u16, pid: u16) -> bool {
    PANEL_CHIPS.iter().any(|(ids, _)| *ids == (vid, pid))
}

/// Whether LightUsher is writing a program to this device right now: then nothing else may open it.
fn installing(shared: &Mutex<Shared>, device: &str) -> bool {
    lock(shared).installs.get(device).is_some_and(|i| !i.done)
}

pub struct Panels {
    shared: Arc<Mutex<Shared>>,
}

impl Panels {
    /// Looks for panels every second until the engine is dropped. Presses are written to the
    /// Remote screen's list of incoming messages.
    pub fn start(engine: &Arc<Engine>, recorder: Recorder) -> std::io::Result<Self> {
        let shared = Arc::new(Mutex::new(Shared::default()));
        std::thread::Builder::new().name("panels".into()).spawn({
            let (engine, shared) = (Arc::downgrade(engine), shared.clone());
            move || scan(&engine, &shared, &recorder)
        })?;
        Ok(Self { shared })
    }

    pub fn connected(&self) -> Vec<PanelInfo> {
        lock(&self.shared).connected.clone()
    }

    /// Boards plugged in that look like panels but do not run the panel program.
    pub fn blank_boards(&self) -> Vec<BlankBoard> {
        let state = lock(&self.shared);
        // The window asks several times a second, and listing what is on USB is work: only when there is such a board.
        if state.blank.is_empty() {
            return vec![];
        }
        let ids = usb_ids();
        let mut list: Vec<BlankBoard> = state
            .blank
            .iter()
            .map(|(device, kind)| {
                let empty = state.empty.get(device);
                let id = ids.get(device).cloned().or_else(|| empty.map(|e| e.id.clone())).unwrap_or_default();
                let known = (!id.is_empty()).then(|| state.known.get(&id).cloned()).flatten();
                let hub = (!id.is_empty()).then(|| crate::hubs::known_board(&id)).flatten();
                BlankBoard { device: device.clone(), kind: (*kind).into(), id, known, hub, chip: empty.map(|e| e.chip.clone()) }
            })
            .collect();
        list.sort_by(|a, b| a.device.cmp(&b.device));
        list
    }

    pub fn wifi_boards(&self) -> Vec<WifiBoard> {
        lock(&self.shared).wifi_boards.values().cloned().collect()
    }

    /// Program installs over USB that are running or have ended, by device.
    pub fn installs(&self) -> HashMap<String, InstallState> {
        lock(&self.shared).installs.clone()
    }

    /// Puts the panel program on the board at `device` over USB, in the background: a whole new program on a board
    /// without one, or an update that keeps a panel's settings. Not during a service: the panel is off meanwhile.
    pub fn install(&self, device: &str, program: crate::install::Program) -> Result<(), String> {
        if !plugged_in().iter().any(|(d, _)| d == device) && !lock(&self.shared).empty.contains_key(device) {
            return Err("That board is not plugged in, or is not a panel".into());
        }
        if installing(&self.shared, device) {
            return Err("Already installing on that board".into());
        }
        lock(&self.shared).installs.insert(device.into(), InstallState { percent: 0, done: false, error: None, silent: false });
        let (shared, device) = (self.shared.clone(), device.to_owned());
        std::thread::Builder::new()
            .name(format!("install {device}"))
            .spawn(move || {
                // Wait for the panel's own connection to let go of the port.
                for _ in 0..50 {
                    if !matches!(lock(&shared).slots.get(&device), Some(Slot::Busy)) {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
                let result = crate::install::install(&device, program, &mut |percent| {
                    if let Some(state) = lock(&shared).installs.get_mut(&device) {
                        state.percent = percent;
                    }
                });
                let mut state = lock(&shared);
                if let Some(install) = state.installs.get_mut(&device) {
                    (install.done, install.error) = (true, result.err());
                }
                state.blank.remove(&device);
                state.empty.remove(&device);
                // Look again once it has restarted.
                state.slots.insert(device, Slot::RetryAt(Instant::now() + Duration::from_secs(2)));
            })
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Gives a connected panel the Wi-Fi network and how to reach LightUsher; an empty network
    /// turns its Wi-Fi off. Needs panel program version 4.
    pub fn set_wifi(&self, device: &str, network: &str, password: &str, host: &str, port: u16, pin: &str) -> Result<(), String> {
        let fields = [network, password, host, pin];
        if fields.iter().any(|f| f.contains(['\t', '\n', '\r'])) {
            return Err("The network name and password cannot contain tabs or line breaks".into());
        }
        let mut state = lock(&self.shared);
        let panel = state.connected.iter().find(|p| p.device == device).ok_or("That panel is no longer connected")?;
        if panel.version.parse::<u32>().unwrap_or(0) < 4 {
            return Err("This panel's program is too old for Wi-Fi. Flash it with panel/flash.sh".into());
        }
        state.outbox.entry(device.into()).or_default().push_str(&format!("NET:{network}\t{password}\t{host}\t{port}\t{pin}\n"));
        Ok(())
    }

    /// Sets a panel's lock PIN (4 digits) and turns its lock on, or turns the lock off with "". Over USB, so a PIN
    /// changed on the panel without telling anyone can be reset. Needs program version 11.
    pub fn set_lock_pin(&self, device: &str, pin: &str) -> Result<(), String> {
        check_lock_pin(pin)?;
        let mut state = lock(&self.shared);
        let panel = state.connected.iter().find(|p| p.device == device).ok_or("That panel is no longer connected")?;
        if panel.version.parse::<u32>().unwrap_or(0) < 11 {
            return Err("This panel's program is too old for that. Update it first".into());
        }
        state.outbox.entry(device.into()).or_default().push_str(&format!("LOCKPIN:{pin}\n"));
        Ok(())
    }

    /// The web remote's PIN is changing: tells every panel on USB (version 11 and later) the new one, so it keeps
    /// working over Wi-Fi. Returns how many were told.
    pub fn new_web_pin(&self, pin: &str) -> usize {
        let mut state = lock(&self.shared);
        let devices: Vec<String> =
            state.connected.iter().filter(|p| p.version.parse::<u32>().unwrap_or(0) >= 11).map(|p| p.device.clone()).collect();
        for device in &devices {
            state.outbox.entry(device.clone()).or_default().push_str(&format!("WEBPIN:{pin}\n"));
        }
        devices.len()
    }

    /// Gives a panel on USB its name, description and place, kept in the panel. Needs program version 11; the place,
    /// version 13.
    pub fn set_about(&self, device: &str, name: &str, about: &str, role: PanelRole) -> Result<(), String> {
        let mut state = lock(&self.shared);
        let panel = state.connected.iter().find(|p| p.device == device).ok_or("That panel is no longer connected")?;
        if panel.version.parse::<u32>().unwrap_or(0) < 11 {
            return Err("This panel's program is too old for a name. Update it first".into());
        }
        let (name, about) = (tidy_text(name, PANEL_NAME_LENGTH), tidy_text(about, PANEL_ABOUT_LENGTH));
        state.outbox.entry(device.into()).or_default().push_str(&format!("NAME:{name}\t{about}\t{}\n", role.word()));
        Ok(())
    }

    /// "Find this panel": the panel on USB at `device` flashes "Here" full screen for a few seconds, so someone can
    /// tell which panel on the wall is which. Needs program [`FIND_PROGRAM`].
    pub fn find(&self, device: &str) -> Result<(), String> {
        find_over_usb(&self.shared, device)
    }
}

/// The first panel program that flashes its screen when LightUsher asks (`FIND:1`).
pub const FIND_PROGRAM: u32 = 43;
const FIND_LINE: &str = "FIND:1\n";
/// A panel on Wi-Fi asked to flash that does not ask LightUsher within this long is not told later, when nobody is
/// looking for it any more.
const FIND_WAITS: Duration = Duration::from_secs(10);

fn find_over_usb(shared: &Mutex<Shared>, device: &str) -> Result<(), String> {
    let mut state = lock(shared);
    let panel = state.connected.iter().find(|p| p.device == device).ok_or("That panel is no longer connected")?;
    if panel.version.parse::<u32>().unwrap_or(0) < FIND_PROGRAM {
        return Err("This panel's program is too old to flash its screen. Update it first".into());
    }
    let outbox = state.outbox.entry(device.into()).or_default();
    // Two clicks before the next write flash it once, from the start.
    if !outbox.contains(FIND_LINE) {
        outbox.push_str(FIND_LINE);
    }
    Ok(())
}

/// Panels on Wi-Fi asked to flash, by chip id: told once, in the answer to their next poll.
static FINDS: std::sync::LazyLock<Mutex<HashMap<String, Instant>>> = std::sync::LazyLock::new(Mutex::default);

/// "Find this panel" for a panel on Wi-Fi, by its chip id: it flashes when it next asks (within a second).
pub fn find_over_wifi(id: &str) -> Result<(), String> {
    if id.is_empty() {
        return Err("This panel has not said its ID yet".into());
    }
    let mut finds = lock(&FINDS);
    finds.retain(|_, at| at.elapsed() < FIND_WAITS);
    finds.insert(id.to_owned(), Instant::now());
    Ok(())
}

/// What a panel on Wi-Fi with chip id `id` is told about flashing: `FIND:1` once after [`find_over_wifi`], else nothing.
pub(crate) fn find_line(id: &str) -> &'static str {
    if id.is_empty() {
        return "";
    }
    match lock(&FINDS).remove(id) {
        Some(at) if at.elapsed() < FIND_WAITS => FIND_LINE,
        _ => "",
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

/// The USB serial number of each serial device, as a chip id (hex, no colons, capitals): the panels' USB chips give
/// their MAC address there.
fn usb_ids() -> HashMap<String, String> {
    let Ok(ports) = crate::ports::serial_ports() else { return HashMap::new() };
    ports
        .into_iter()
        .filter_map(|p| match p.port_type {
            SerialPortType::UsbPort(usb) => {
                let id: String = usb.serial_number?.chars().filter(char::is_ascii_hexdigit).collect::<String>().to_uppercase();
                (id.len() == 12).then_some((p.port_name, id))
            }
            _ => None,
        })
        .collect()
}

/// Panels plugged in now: device path and kind.
fn plugged_in() -> Vec<(String, &'static str)> {
    let Ok(ports) = crate::ports::serial_ports() else { return vec![] };
    ports
        .into_iter()
        // macOS lists each device twice. Opening the /dev/tty one can block, /dev/cu never does.
        .filter(|p| p.port_name.starts_with("/dev/cu."))
        .filter_map(|p| match p.port_type {
            SerialPortType::UsbPort(usb) => {
                let kind = PANEL_CHIPS.iter().find(|(ids, _)| *ids == (usb.vid, usb.pid))?.1;
                Some((p.port_name, kind))
            }
            _ => None,
        })
        .collect()
}

fn scan(engine: &Weak<Engine>, shared: &Arc<Mutex<Shared>>, recorder: &Recorder) {
    loop {
        let Some(strong) = engine.upgrade() else { return };
        let enabled = strong.show().panel.enabled;
        // A device chosen by hand as the DMX output is never a panel.
        let output = match strong.status().selection {
            OutputSelection::Port { path } | OutputSelection::OpenDmx { path } => Some(path),
            _ => None,
        };
        drop(strong);
        let found = if enabled { plugged_in() } else { vec![] };
        let now = Instant::now();
        let mut state = lock(shared);
        for (device, board) in state.empty.iter_mut() {
            if found.iter().any(|(d, _)| d == device) {
                board.seen = now;
            }
        }
        state.empty.retain(|_, board| enabled && now - board.seen < EMPTY_LOST);
        // Unplugged: start fresh next time. An empty board is only between two starts.
        let Shared { slots, blank, empty, .. } = &mut *state;
        slots.retain(|device, slot| matches!(slot, Slot::Busy) || empty.contains_key(device) || found.iter().any(|(d, _)| d == device));
        blank.retain(|device, _| empty.contains_key(device) || found.iter().any(|(d, _)| d == device));
        state.wifi_boards.retain(|device, _| found.iter().any(|(d, _)| d == device));
        for (device, kind) in found {
            if output.as_deref() == Some(device.as_str()) || state.installs.get(&device).is_some_and(|i| !i.done) {
                continue;
            }
            match state.slots.get(&device) {
                Some(Slot::Busy) => continue,
                Some(Slot::RetryAt(at)) if *at > now => continue,
                _ => {}
            }
            state.slots.insert(device.clone(), Slot::Busy);
            let (engine, shared, recorder) = (engine.clone(), shared.clone(), recorder.clone());
            let spawned = std::thread::Builder::new().name(format!("panel {device}")).spawn(move || {
                let pause = match open(&device) {
                    Ok(mut port) => match talk(&mut port, &device, kind, &engine, &shared, &recorder) {
                        Ended::NotAPanel => 'silent: {
                            // The 4" board's own USB can stop answering while its program runs on: then a reset helps.
                            drop(port);
                            if crate::usb_reset::revive(&device, crate::usb_reset::ESP32_USB) == crate::usb_reset::Usb::Revived {
                                recorder.record(&format!("Panel ({kind})"), "USB had stopped answering".into(), Ok(format!("Reset it ({device})")));
                                break 'silent Duration::from_secs(1);
                            }
                            let mut state = lock(&shared);
                            // Just installed: the program is there, the USB connection is what is stuck.
                            match state.installs.get_mut(&device).filter(|i| i.done && i.error.is_none()) {
                                Some(install) => install.silent = true,
                                None => {
                                    state.blank.insert(device.clone(), kind);
                                }
                            }
                            NOT_A_PANEL_PAUSE
                        }
                        Ended::Empty(chip) => {
                            let id = usb_ids().remove(&device).unwrap_or_default();
                            let mut state = lock(&shared);
                            state.blank.insert(device.clone(), kind);
                            state.empty.insert(device.clone(), EmptyBoard { chip, id, seen: Instant::now() });
                            EMPTY_PAUSE
                        }
                        Ended::Hub(hello) => {
                            // Never a blank panel, so no panel program is offered for it.
                            lock(&shared).blank.remove(&device);
                            crate::hubs::talk(&mut port, &device, &hello, || {
                                engine.upgrade().is_some_and(|engine| engine.show().panel.enabled) && !installing(&shared, &device)
                            });
                            Duration::from_secs(1)
                        }
                        Ended::WifiBoard(hello) => {
                            lock(&shared).blank.remove(&device);
                            watch_wifi_board(&mut port, &device, &hello, &shared, || {
                                engine.upgrade().is_some_and(|engine| engine.show().panel.enabled) && !installing(&shared, &device)
                            });
                            lock(&shared).wifi_boards.remove(&device);
                            Duration::from_secs(1)
                        }
                        Ended::Lost | Ended::Off => Duration::from_secs(1),
                    },
                    Err(_) => BUSY_PAUSE,
                };
                lock(&shared).slots.insert(device, Slot::RetryAt(Instant::now() + pause));
            });
            if spawned.is_err() {
                state.slots.clear();
            }
        }
        drop(state);
        std::thread::sleep(Duration::from_secs(1));
    }
}

fn open(device: &str) -> serialport::Result<Box<dyn serialport::SerialPort>> {
    // Pseudo-terminals (the simulated panel in tests) reject any baud rate; 0 leaves it alone.
    let baud = if device.starts_with("/dev/ttys") { 0 } else { 115_200 };
    let mut port = serialport::new(device, baud).timeout(Duration::from_millis(200)).open()?;
    // macOS raises both control lines, and they can hold a board in reset, so both go down. RTS first: RTS alone means "start again" to these boards,
    // and a hub that starts again may hear nothing for minutes (31 Dec 2026).
    let _ = port.write_request_to_send(false);
    let _ = port.write_data_terminal_ready(false);
    Ok(port)
}

/// What a chip's own loader says while it starts: which chip it is, and that it found no program.
#[derive(Default)]
struct Loader {
    chip: String,
    empty: bool,
}

impl Loader {
    /// The lines run into each other where the board started over, so this looks inside them.
    fn hear(&mut self, line: &str) {
        if let Some((_, rest)) = line.rsplit_once("ESP-ROM:") {
            let chip: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
            // Cut short where the connection dropped: not a name yet.
            if rest.len() > chip.len() {
                self.chip = chip;
            }
        } else if line.starts_with("ets ") {
            self.chip = "esp32".into();
        }
        self.empty |= line.contains("invalid header");
    }
}

/// A board whose chip has no program, for as long as it keeps coming back.
struct EmptyBoard {
    chip: String,
    id: String,
    seen: Instant,
}

#[derive(Debug, PartialEq)]
enum Ended {
    NotAPanel,
    /// Its chip has no program and says so: the chip's name, as in "esp32c3".
    Empty(String),
    /// A building hub (`hub/`), with its first line: an ESP32-C5 has the same USB id as the 4" panel.
    Hub(String),
    /// The board that does a hub's Wi-Fi, with its first line.
    WifiBoard(String),
    Lost,
    /// Turned off in the settings, or LightUsher is closing.
    Off,
}

/// `HELLO:houselights-hub-wifi:<program>:<board>:<state>`; the first program said `wifi-half 1 <state>`.
fn read_wifi_board(line: &str) -> Option<(u32, bool)> {
    let (program, state) = match line.strip_prefix("HELLO:houselights-hub-wifi:") {
        Some(rest) => rest.split_once(':').and_then(|(program, rest)| Some((program, rest.split_once(':')?.1)))?,
        None => line.strip_prefix("wifi-half ")?.split_once(' ')?,
    };
    Some((program.parse().ok()?, state != "waits for the hub"))
}

/// Keeps the port open until the board is unplugged or `on` says no: opening it again and again could restart the board.
fn watch_wifi_board<P: Read>(port: &mut P, device: &str, hello: &str, shared: &Mutex<Shared>, on: impl Fn() -> bool) {
    let hear = |line: &str| {
        let Some((program, has_hub)) = read_wifi_board(line) else { return false };
        let board = WifiBoard { device: device.into(), program, has_hub, can_update: program < crate::hubs::FRONT_PROGRAM };
        let mut state = lock(shared);
        if let Some(install) = state.installs.get_mut(device).filter(|i| i.done) {
            install.silent = false;
        }
        state.wifi_boards.insert(device.into(), board);
        true
    };
    hear(hello);
    let (mut heard, mut pending, mut buffer) = (Instant::now(), Vec::new(), [0u8; 256]);
    while on() && heard.elapsed() < PANEL_LOST {
        match port.read(&mut buffer) {
            Ok(n) => pending.extend_from_slice(&buffer[..n]),
            Err(e) if matches!(e.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock | ErrorKind::Interrupted) => {}
            Err(_) => return,
        }
        while let Some(at) = pending.iter().position(|&b| b == b'\n') {
            let line: Vec<u8> = pending.drain(..=at).collect();
            if hear(String::from_utf8_lossy(&line).trim()) {
                heard = Instant::now();
            }
        }
        if pending.len() > 2000 {
            pending.clear();
        }
    }
}

/// Talks to one panel until it is unplugged or goes quiet.
fn talk<P: Read + Write>(
    port: &mut P,
    device: &str,
    kind: &str,
    engine: &Weak<Engine>,
    shared: &Mutex<Shared>,
    recorder: &Recorder,
) -> Ended {
    let opened = Instant::now();
    let mut heard: Option<Instant> = None;
    // Where the panel is, from its ABOUT line (version 13); house until it says.
    let mut role = PanelRole::House;
    let mut heard_version = 0;
    let mut layout_sent: Option<Instant> = None;
    let mut next_beat = Instant::now();
    let mut pending: Vec<u8> = vec![];
    let mut buffer = [0u8; 512];
    // Its own name once it says it (version 11), so taps from several panels can be told apart.
    // The USB chip only says which family; once the panel says hello, its board names it exactly (the 2.4", the 2.8"
    // and the 4" with an ESP32-32E share a chip).
    let mut kind = kind.to_owned();
    let mut from = format!("Panel ({kind})");
    let mut loader = Loader::default();
    let ended = 'talk: loop {
        match port.read(&mut buffer) {
            Ok(0) => {}
            Ok(n) => pending.extend_from_slice(&buffer[..n]),
            Err(e) if matches!(e.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock | ErrorKind::Interrupted) => {}
            Err(_) => break Ended::Lost,
        }
        let Some(engine) = engine.upgrade() else { break Ended::Off };
        let show = engine.show();
        if !show.panel.enabled || installing(shared, device) {
            break Ended::Off;
        }
        let now = Instant::now();
        let mut out = String::new();
        while let Some(at) = pending.iter().position(|&b| b == b'\n') {
            let line: Vec<u8> = pending.drain(..=at).collect();
            let line = String::from_utf8_lossy(&line).trim().to_owned();
            if heard.is_none() {
                loader.hear(&line);
                if loader.empty && !loader.chip.is_empty() {
                    break 'talk Ended::Empty(loader.chip);
                }
            }
            if heard.is_none() && line.starts_with(crate::hubs::HUB_HELLO) {
                break 'talk Ended::Hub(line);
            }
            if heard.is_none() && read_wifi_board(&line).is_some() {
                break 'talk Ended::WifiBoard(line);
            }
            if let Some(hello) = line.strip_prefix(HELLO).or_else(|| line.strip_prefix(OLD_HELLO)) {
                let mut parts = hello.split(':');
                let (version, board, hash) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""), parts.next().unwrap_or(""));
                if heard.is_none() {
                    if let Some(named) = board_kind(board) {
                        kind = named.into();
                        from = format!("Panel ({kind})");
                    }
                    let info = PanelInfo {
                        device: device.into(),
                        kind: kind.clone(),
                        board: board.into(),
                        version: version.into(),
                        wifi: None,
                        id: String::new(),
                        name: String::new(),
                        about: String::new(),
                        role: PanelRole::House,
                        ota: false,
                    };
                    let mut state = lock(shared);
                    state.connected.push(info);
                    state.blank.remove(device);
                    // Answering again after an install that went quiet: all is well.
                    if let Some(install) = state.installs.get_mut(device) {
                        install.silent = false;
                    }
                    drop(state);
                    recorder.record(&from, "Connected".into(), Ok(format!("{device}, program version {version}")));
                    // Plugged in by USB: the panel gets the web remote's PIN now, in case it changed while the
                    // panel was away (version 11 and later keep it for Wi-Fi).
                    if version.parse::<u32>().unwrap_or(0) >= 11 && !show.web.pin.is_empty() {
                        out += &format!("WEBPIN:{}\n", show.web.pin);
                    }
                    // And the panel key, which only travels over USB (version 25).
                    if let Some(key) = panel_key().filter(|_| version.parse::<u32>().unwrap_or(0) >= 25) {
                        out += &format!("KEY:{key}\n");
                    }
                }
                heard = Some(now);
                // Version 8 draws a colour strip on each button; older ones would refuse the longer lines.
                let program = version.parse::<u32>().unwrap_or(0);
                heard_version = program;
                let chip = lock(shared).connected.iter().find(|p| p.device == device).map(|p| p.id.clone()).unwrap_or_default();
                let (text, wanted) = layout_for(&chip, &show, program >= 8, role, program);
                // It says who it is right after this; a room panel must not show the show's buttons until then.
                let unknown = chip.is_empty() && program >= 11 && crate::hubs::any_room_panel() && now - opened < HELLO_TIMEOUT;
                if hash != wanted && !unknown && layout_sent.is_none_or(|at| now - at > RESEND_LAYOUT) {
                    layout_sent = Some(now);
                    out += &format!("LAYOUT\n{text}END:{wanted}\n");
                    next_beat = now + Duration::from_millis(500);
                }
            } else if let Some(wifi) = line.strip_prefix("WIFI:") {
                let mut parts = wifi.splitn(3, ':');
                let mut part = || parts.next().unwrap_or("").to_owned();
                let wifi = PanelWifi { state: part(), address: part(), network: part() };
                if let Some(panel) = lock(shared).connected.iter_mut().find(|p| p.device == device) {
                    panel.wifi = Some(wifi);
                }
            } else if let Some(about) = line.strip_prefix("ABOUT:") {
                let mut parts = about.splitn(6, '\t');
                let mut part = |most| tidy_text(parts.next().unwrap_or(""), most);
                let (id, name, about) = (part(12), part(PANEL_NAME_LENGTH), part(PANEL_ABOUT_LENGTH));
                // Version 13 says where it is; a change of place sends its other buttons straight away.
                let said = PanelRole::from_word(&part(8));
                let ota = part(8) == "ota";
                // Program 35: said once after the panel restarted itself, because its loop froze or it crashed.
                match part(20).as_str() {
                    "reset=task-wdt" => recorder.record(&from, "Panel restarted".into(), Err("It froze and restarted itself".into())),
                    "reset=panic" => recorder.record(&from, "Panel restarted".into(), Err("It crashed and restarted itself".into())),
                    _ => {}
                }
                if said != role {
                    (role, layout_sent) = (said, None);
                }
                if !name.is_empty() {
                    from = format!("{name} ({kind})");
                }
                let mut state = lock(shared);
                if !id.is_empty() {
                    state.known.insert(id.clone(), name.clone());
                }
                if let Some(panel) = state.connected.iter_mut().find(|p| p.device == device) {
                    (panel.id, panel.name, panel.about, panel.role, panel.ota) = (id, name, about, role, ota);
                }
            } else if line.starts_with("EAR:") {
                // A 4" panel's ear (program 40), while Follow or the Sound input meter listens through it.
                let chip = lock(shared).connected.iter().find(|p| p.device == device).map(|p| p.id.clone()).unwrap_or_default();
                crate::ear::heard(&chip, &line);
            } else if let (Some(id), Some(_)) = (line.strip_prefix("BTN:"), heard) {
                let chip = lock(shared).connected.iter().find(|p| p.device == device).map(|p| p.id.clone()).unwrap_or_default();
                let identity = panel_identity(&chip, device);
                let (answer, result) = press(&show, &engine, id, &identity, role, heard_version, Instant::now() + PRESS_DONE_BY);
                let label = label_for(&chip, &show, role, heard_version, id);
                tapped(&recorder, &from, &identity, &label, &answer, result);
                out += &answer;
                // Light the new scene soon, once the engine has taken the press.
                next_beat = now + Duration::from_millis(100);
            }
        }
        if pending.len() > 2000 {
            pending.clear();
        }
        match heard {
            // Say nothing until it has introduced itself.
            None if now - opened > HELLO_TIMEOUT => break Ended::NotAPanel,
            None => continue,
            Some(at) if now - at > PANEL_LOST => break Ended::Lost,
            Some(_) => {}
        }
        if let Some(lines) = lock(shared).outbox.remove(device) {
            out += &lines;
        }
        if now >= next_beat {
            next_beat = now + Duration::from_secs(1);
            let live = engine.live();
            out += "HB:1\n";
            let chip = lock(shared).connected.iter().find(|p| p.device == device).map(|p| p.id.clone()).unwrap_or_default();
            out += crate::ear::ask(&chip);
            out += &crate::messages::line(&chip, heard_version);
            if let Some(room) = crate::hubs::room_of(&chip) {
                out += &room_states(&room);
                out += &hub_line(heard_version);
            } else {
                let shown = panel_buttons(&show, role, heard_version);
                for button in &shown {
                    out += &format!("STATE:{}:{}\n", button.id, u8::from(button_lit(button, &live)));
                }
                out += &level_lines(&show, &live, &shown);
                out += &next_line(&show, &engine, role, heard_version);
            }
            out += &dim_line(&show, heard_version);
            out += &time_line();
        }
        if !out.is_empty() && port.write_all(out.as_bytes()).and_then(|()| port.flush()).is_err() {
            break Ended::Lost;
        }
    };
    if heard.is_some() {
        lock(shared).connected.retain(|p| p.device != device);
        recorder.record(&from, "Disconnected".into(), Ok(device.into()));
    }
    ended
}

/// [`wifi_lines`] for the panel with this chip id: a room panel gets its room's lights and nothing of the show.
pub(crate) fn lines_for(chip: &str, show: &Show, engine: &Engine, hash: &str, strips: bool, role: PanelRole, program: u32) -> String {
    let Some(room) = crate::hubs::room_of(chip) else { return wifi_lines(show, engine, hash, strips, role, program) };
    let (text, wanted) = layout_for(chip, show, strips, role, program);
    let layout = if hash == wanted { String::new() } else { format!("LAYOUT\n{text}END:{wanted}\n") };
    layout + "HB:1\n" + &room_states(&room) + &hub_line(program) + &dim_line(show, program) + &time_line()
}

/// What a panel on Wi-Fi gets when it asks (`GET /api/panel`): its buttons when its `hash` is not
/// the current one, then the same heartbeat and lit buttons as over USB.
pub(crate) fn wifi_lines(show: &Show, engine: &Engine, hash: &str, strips: bool, role: PanelRole, program: u32) -> String {
    let (text, wanted) = layout(show, strips, role, program);
    let mut out = if hash == wanted { String::new() } else { format!("LAYOUT\n{text}END:{wanted}\n") };
    out += "HB:1\n";
    let live = engine.live();
    let shown = panel_buttons(show, role, program);
    for button in &shown {
        out += &format!("STATE:{}:{}\n", button.id, u8::from(button_lit(button, &live)));
    }
    out + &level_lines(show, &live, &shown) + &next_line(show, engine, role, program) + &dim_line(show, program) + &time_line()
}

/// Whether a panel with a light sensor dims in a dark room (program 42; the panel's own default is on).
fn dim_line(show: &Show, program: u32) -> String {
    if program < 42 { String::new() } else { format!("DIM:{}\n", u8::from(show.panel.dim)) }
}

/// For a panel with a GO button (program 41): the cue GO starts next and its note, shown in the panel's top bar so
/// GO can be pressed without looking at the Mac. `NEXT:<name>\t<note>`, or `NEXT:` at the end of the list.
fn next_line(show: &Show, engine: &Engine, role: PanelRole, program: u32) -> String {
    if program < 41 || !panel_buttons(show, role, program).iter().any(|b| b.id == "@go") {
        return String::new();
    }
    // Short enough for the panel's top bar and its line buffers, whatever an imported show holds (review 11).
    let clean = |text: &str, most: usize| text.chars().map(|c| if c.is_control() { ' ' } else { c }).take(most).collect::<String>();
    let live = engine.live();
    let at = live.cue.as_ref().and_then(|id| show.cues.iter().position(|c| &c.id == id)).map_or(0, |i| i + 1);
    match show.cues.get(at) {
        // A cue with no name is called by its number, as in the cue list: an empty name means the end of the list.
        Some(cue) if cue.name.trim().is_empty() => format!("NEXT:Cue {}\t{}\n", at + 1, clean(&cue.note, 80)),
        Some(cue) => format!("NEXT:{}\t{}\n", clean(cue.name.trim(), 40), clean(&cue.note, 80)),
        None => "NEXT:\n".into(),
    }
}

/// The panel program LightUsher carries, for updating 4" panels over Wi-Fi. Must match VERSION in the panel's
/// main.cpp (a test checks), and panel/prebuilt/es3c40p-update.bin must be that build.
pub const PANEL_PROGRAM: u32 = 54;
/// Whether a panel can be updated over Wi-Fi to the program LightUsher carries. The 4" board can from version 9;
/// the 2.8" once an update over USB gave it two program slots, which it then says (`ota`, version 18).
pub fn can_update(board: &str, version: &str, ota: bool) -> bool {
    let older = version.parse::<u32>().is_ok_and(|v| v < PANEL_PROGRAM);
    let room = match board {
        "es3c40p" => version.parse::<u32>().is_ok_and(|v| v >= 9),
        "cyd28" | "cyd28-ili9341" | "cyd24" | "e32r40t" => ota,
        _ => false,
    };
    older && room
}

/// Tells the panel at `address`, over Wi-Fi with the `old` web remote PIN, that the PIN is now `new` (version 11).
pub fn new_web_pin_over_wifi(address: &str, old: &str, new: &str) -> Result<(), String> {
    if new.is_empty() || !new.bytes().all(|b| b.is_ascii_digit()) {
        return Err("The PIN is 4 to 8 digits".into());
    }
    if crate::show::easy_pin(new) {
        return Err(crate::show::EASY_PIN.into());
    }
    post(address, 80, "/settings", old, "application/x-www-form-urlencoded", format!("housePin={new}").as_bytes()).map(|_| ())
}

fn check_lock_pin(pin: &str) -> Result<(), String> {
    if !pin.is_empty() && !(pin.len() == 4 && pin.bytes().all(|b| b.is_ascii_digit())) {
        return Err("A panel's lock PIN is 4 digits".into());
    }
    if crate::show::easy_pin(pin) {
        return Err(crate::show::EASY_PIN.into());
    }
    Ok(())
}

/// The same as `Panels::set_lock_pin`, over Wi-Fi through the panel's settings page (program version 7 and later).
pub fn set_lock_pin_over_wifi(address: &str, pin: &str, lock_pin: &str) -> Result<(), String> {
    check_lock_pin(lock_pin)?;
    post(address, 80, "/settings", pin, "application/x-www-form-urlencoded", format!("lockPin={lock_pin}").as_bytes()).map(|_| ())
}

/// Gives the panel at `address` its name and description over Wi-Fi, through its settings page, with the web
/// remote's PIN (program version 11).
pub fn set_about_over_wifi(address: &str, pin: &str, name: &str, about: &str, role: PanelRole) -> Result<(), String> {
    let encode = |text: &str| {
        text.bytes()
            .map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") })
            .collect::<String>()
    };
    let body = format!(
        "name={}&about={}&role={}",
        encode(&tidy_text(name, PANEL_NAME_LENGTH)),
        encode(&tidy_text(about, PANEL_ABOUT_LENGTH)),
        role.word()
    );
    post(address, 80, "/settings", pin, "application/x-www-form-urlencoded", body.as_bytes()).map(|_| ())
}

/// Moves the panel at `address` to another Wi-Fi network, over its current one (`POST /wifi` with the web remote's PIN
/// and proof of the panel key; program version 26 and later accept it from the church network). The panel answers,
/// then leaves this network for the new one; if it cannot join within two minutes it opens its own setup network.
pub fn change_wifi_over_wifi(address: &str, pin: &str, network: &str, password: &str) -> Result<(), String> {
    if network.trim().is_empty() || network.len() > 32 {
        return Err("The network's name must be 1 to 32 bytes".into());
    }
    if !password.is_empty() && !(8..=63).contains(&password.len()) {
        return Err("A Wi-Fi password is 8 to 63 characters (or empty for an open network)".into());
    }
    let encode = |text: &str| {
        text.bytes()
            .map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") })
            .collect::<String>()
    };
    let body = format!("network={}&password={}", encode(network), encode(password));
    post(address, 80, "/wifi", pin, "application/x-www-form-urlencoded", body.as_bytes()).map(|_| ())
}

/// Sends the panel at `address` the new program over Wi-Fi (`POST /update`, with the web remote's PIN, which the panel
/// got with its Wi-Fi settings). The panel checks it, restarts into it, and keeps its buttons and settings. Takes
/// about half a minute; the panel keeps the old program if anything goes wrong.
pub fn update_over_wifi(address: &str, pin: &str, board: &str) -> Result<(), String> {
    let program = crate::install::update_program(board).ok_or("LightUsher has no program for that board")?;
    send_program(address, 80, pin, program)
}

fn send_program(address: &str, port: u16, pin: &str, program: &[u8]) -> Result<(), String> {
    post(address, port, "/update", pin, "application/octet-stream", program)
        .map(|_| ())
        .map_err(|e| if e.is_empty() { "The panel did not say whether the update worked. If it restarted, it did.".into() } else { e })
}

/// A change to a panel over Wi-Fi. From program version 25 the panel wants proof of the panel key: ask it for a
/// challenge and answer it. Older panels have no `/challenge` and need none.
fn post(address: &str, port: u16, path: &str, pin: &str, kind: &str, body: &[u8]) -> Result<String, String> {
    post_with(panel_key(), address, port, path, pin, kind, body)
}

fn post_with(key: Option<&str>, address: &str, port: u16, path: &str, pin: &str, kind: &str, body: &[u8]) -> Result<String, String> {
    let proof = key.and_then(|key| {
        let challenge = request("GET", address, port, "/challenge", pin, None, "text/plain", b"").ok()?;
        is_key(&challenge).then(|| hmac_hex(key.as_bytes(), challenge.as_bytes()))
    });
    request("POST", address, port, path, pin, proof.as_deref(), kind, body)
}

/// One request to a panel's own web server. Ok: the answer's text. Err: what went wrong, or "" when it gave no answer.
#[allow(clippy::too_many_arguments)]
fn request(method: &str, address: &str, port: u16, path: &str, pin: &str, proof: Option<&str>, kind: &str, body: &[u8]) -> Result<String, String> {
    use std::net::{IpAddr, SocketAddr, TcpStream};
    let ip: IpAddr = address.parse().map_err(|_| format!("\"{address}\" is not a panel's address"))?;
    let mut stream = TcpStream::connect_timeout(&SocketAddr::new(ip, port), Duration::from_secs(4))
        .map_err(|e| format!("The panel at {address} did not answer: {e}"))?;
    let _ = stream.set_write_timeout(Some(Duration::from_secs(30)));
    let _ = stream.set_read_timeout(Some(Duration::from_secs(60)));
    let proof = proof.map(|p| format!("X-Key: {p}\r\n")).unwrap_or_default();
    let head = format!(
        "{method} {path} HTTP/1.1\r\nHost: {address}\r\nX-PIN: {pin}\r\n{proof}Content-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes()).and_then(|()| stream.write_all(body)).map_err(|e| format!("Sending to the panel stopped: {e}"))?;
    let mut answer = Vec::new();
    let _ = stream.take(2000).read_to_end(&mut answer);
    let answer = String::from_utf8_lossy(&answer);
    let status = answer.split_whitespace().nth(1).unwrap_or("");
    let body = answer.split("\r\n\r\n").nth(1).unwrap_or("").trim();
    match status {
        "200" => Ok(body.to_owned()),
        "" => Err(String::new()),
        _ => Err(if body.is_empty() { format!("The panel said no ({status})") } else { body.to_owned() }),
    }
}

/// LightUsher's panel key (program version 25): 32 hex digits, made once and kept in LightUsher's own folder (never in
/// a show file). Panels get it over USB only. Over Wi-Fi, a panel wants proof of it for program updates and for its lock
/// PIN, web PIN and place, so knowing the web remote's PIN (which phones know) is not enough. The proof is HMAC-SHA256
/// of a one-use challenge from the panel; the key itself never goes over Wi-Fi, so someone pretending to be a panel
/// cannot get it from LightUsher.
static PANEL_KEY: OnceLock<String> = OnceLock::new();

/// Loads the panel key from `folder`, making it the first time (from /dev/urandom; only this user can read the file).
pub fn use_panel_key(folder: &std::path::Path) -> Result<(), String> {
    use std::os::unix::fs::OpenOptionsExt;
    let file = folder.join("panel-key");
    let key = match std::fs::read_to_string(&file) {
        Ok(text) if is_key(text.trim()) => text.trim().to_owned(),
        _ => {
            let mut bytes = [0u8; 16];
            std::fs::File::open("/dev/urandom")
                .and_then(|mut random| random.read_exact(&mut bytes))
                .map_err(|e| format!("Could not make the panel key: {e}"))?;
            let key: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
            std::fs::create_dir_all(folder)
                .and_then(|()| std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&file))
                .and_then(|mut out| out.write_all(key.as_bytes()))
                .map_err(|e| format!("Could not keep the panel key: {e}"))?;
            key
        }
    };
    let _ = PANEL_KEY.set(key);
    Ok(())
}

fn is_key(text: &str) -> bool {
    text.len() == 32 && text.bytes().all(|b| b.is_ascii_hexdigit())
}

pub(crate) fn panel_key() -> Option<&'static str> {
    PANEL_KEY.get().map(String::as_str)
}

/// HMAC-SHA256 (RFC 2104) in lowercase hex.
pub(crate) fn hmac_hex(key: &[u8], text: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let mut block = [0u8; 64];
    if key.len() > block.len() {
        block[..32].copy_from_slice(&Sha256::digest(key));
    } else {
        block[..key.len()].copy_from_slice(key);
    }
    let pad = |with: u8| block.map(|b| b ^ with);
    let inner = Sha256::new().chain_update(pad(0x36)).chain_update(text).finalize();
    let outer = Sha256::new().chain_update(pad(0x5c)).chain_update(inner).finalize();
    outer.iter().map(|b| format!("{b:02x}")).collect()
}

/// The language the panels draw their own words in (program version 37): LightUsher's chosen language when a panel
/// program knows it, otherwise English. Older panels ignore the line.
static PANEL_LANGUAGE: std::sync::RwLock<&'static str> = std::sync::RwLock::new("en");

/// The languages the panel programs know.
pub const PANEL_LANGUAGES: [&str; 2] = ["en", "es"];

/// Tells the panels LightUsher's language, by its code ("es", "es-MX" and "ES" all mean Spanish).
pub fn set_language(code: &str) {
    *PANEL_LANGUAGE.write().unwrap_or_else(|e| e.into_inner()) = panel_language(code);
}

fn panel_language(code: &str) -> &'static str {
    let primary = code.split(['-', '_']).next().unwrap_or("").to_ascii_lowercase();
    PANEL_LANGUAGES.iter().find(|l| **l == primary).copied().unwrap_or("en")
}

fn panic_label(program: u32, language: &str) -> &'static str {
    if program >= 37 && language == "es" { "Pánico" } else { "Panic" }
}

pub fn language() -> &'static str {
    *PANEL_LANGUAGE.read().unwrap_or_else(|e| e.into_inner())
}

/// The Mac's clock for the panel's lock screen (program version 7): `TIME:<seconds since 1970, UTC>:<this Mac's
/// offset from UTC in seconds>`. Older panels ignore it.
fn time_line() -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let seconds = libc::time_t::try_from(now).unwrap_or(0);
    // SAFETY: localtime_r only writes into the tm it is given.
    let offset = unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&seconds, &mut tm).is_null() { 0 } else { tm.tm_gmtoff }
    };
    format!("TIME:{now}:{offset}\nLANG:{}\n", language())
}

/// What to call a panel, by the board it reports.
fn board_kind(board: &str) -> Option<&'static str> {
    match board {
        "es3c40p" | "e32r40t" => Some("4-inch panel"),
        "cyd28" | "cyd28-ili9341" => Some("2.8-inch panel"),
        "cyd24" => Some("2.4-inch panel"),
        _ => None,
    }
}

/// The tile for the house lights. A tap on it opens the panel's own sheet of levels, and a level there comes back as
/// `@house=<percent>` (program 46).
const HOUSE: &str = "@house";
/// What a panel sends when its message is tapped: `@seen=<number>` (program 47).
const SEEN: &str = "@seen=";

/// The tile of a fader on Live, as the panel knows it: a group's id may be long or hold what the protocol uses.
fn fader_tile(fader: &str) -> String {
    if fader == STAGE { STAGE.into() } else { format!("{PANEL_FADER}{:08x}", fnv1a(fader)) }
}

/// Every fader on Live with its tile. Two groups' ids can come to the same number: then neither has it, on Live or not, so that a panel with
/// the buttons of a moment ago never moves the lights of a group that is not on the tile (reviews 80 and 81).
fn fader_tiles(show: &Show) -> Vec<(&str, String)> {
    let own = |fader: &str| {
        let tile = fader_tile(fader);
        let shared = fader != STAGE && show.groups.iter().any(|g| g.id != fader && fader_tile(&g.id) == tile);
        // In front: the same ending on both would come to the same number again.
        if shared { fader_tile(&format!("shared {fader}")) } else { tile }
    };
    show.live_faders().into_iter().map(|fader| (fader, own(fader))).collect()
}

/// The button a tap is for, and the level asked for with it.
fn tile_level(id: &str) -> (&str, Option<f32>) {
    match id.split_once('=') {
        Some((tile, level)) if tile == HOUSE || tile == STAGE || tile.starts_with(PANEL_FADER) =>
            (tile, level.parse::<u8>().ok().filter(|l| *l <= 100).map(|l| f32::from(l) / 100.0)),
        _ => (id, None),
    }
}

/// Where the house lights and the faders of Live are set (where a fade is going), for a panel that shows their tiles.
fn level_lines(show: &Show, live: &Live, shown: &[Button]) -> String {
    let house = live.house.map(|level| (HOUSE.to_owned(), level));
    let faders = fader_tiles(show).into_iter()
        .filter_map(|(fader, tile)| Some((tile, live.faders.iter().find(|(f, _)| f == fader)?.1)));
    house.into_iter().chain(faders).filter(|(tile, _)| shown.iter().any(|b| b.id == *tile))
        .map(|(tile, level)| format!("LEVEL:{tile}:{}\n", (level * 100.0).round() as u8)).collect()
}

/// Both transports share the same deadline and confirmation table.
pub(crate) const PRESS_DONE_BY: Duration = Duration::from_millis(700);
const ARM_FOR: Duration = Duration::from_secs(3);
static ARMED: OnceLock<Mutex<Arming>> = OnceLock::new();

#[derive(Default)]
struct Arming(HashMap<String, (String, Instant)>);
impl Arming {
    fn confirm(&mut self, identity: &str, id: &str, blackout: bool, now: Instant) -> bool {
        self.0.retain(|_, (_, at)| now.saturating_duration_since(*at) < ARM_FOR);
        let previous = self.0.remove(identity);
        if id != "@panic" && (id != "@blackout" || blackout) { return true; }
        if previous.is_some_and(|(button, _)| button == id) { return true; }
        self.0.insert(identity.into(), (id.into(), now));
        false
    }
}

/// A second GO from the same panel this soon is taken as a finger that bounced, not a second cue: on a touch screen a
/// double tap is easy, and skipping a cue in a service is worse than pressing GO once more.
const GO_TWICE_WITHIN: Duration = Duration::from_secs(1);
static LAST_GO: OnceLock<Mutex<HashMap<String, Instant>>> = OnceLock::new();

pub(crate) fn panel_identity(chip: &str, fallback: &str) -> String {
    if chip.is_empty() { format!("link:{fallback}") } else { format!("chip:{}", chip.to_ascii_lowercase()) }
}

/// ACK means the engine completed the action; ARM means nothing has happened yet.
#[allow(clippy::too_many_arguments)]
pub(crate) fn press(show: &Show, engine: &Engine, id: &str, identity: &str, role: PanelRole, program: u32, deadline: Instant) -> (String, Result<String, String>) {
    // A message was tapped, not a button (see messages.rs). The panel may say so more than once.
    if let Some(number) = id.strip_prefix(SEEN) {
        crate::messages::seen(identity.strip_prefix("chip:").unwrap_or(""), number);
        return ("ACK:@seen\n".into(), Ok("Somebody has seen the message".into()));
    }
    if let Some(room) = crate::hubs::room_of(identity.strip_prefix("chip:").unwrap_or("")) {
        return room_press(show, &room, id, deadline);
    }
    let (id, level) = tile_level(id);
    let error = |reason: &str| (format!("ERR:{id}:{reason}\n"), Err(reason.to_owned()));
    if Instant::now() >= deadline || !show.panel.enabled {
        lock(ARMED.get_or_init(Mutex::default)).0.remove(identity);
        return error("Panel press expired or panels are off");
    }
    let matches: Vec<_> = panel_buttons(show, role, program).into_iter().filter(|b| b.id == id).collect();
    let [button] = matches.as_slice() else {
        lock(ARMED.get_or_init(Mutex::default)).0.remove(identity);
        return error(if matches.is_empty() { "Not in this show" } else { "Ambiguous button" });
    };
    let blackout = engine.live().blackout;
    if !lock(ARMED.get_or_init(Mutex::default)).confirm(identity, id, blackout, Instant::now()) {
        return (format!("ARM:{id}\n"), Ok(format!("{} armed: tap again within 3 seconds", button.label)));
    }
    let gone = || lock(LAST_GO.get_or_init(Mutex::default)).get(identity).copied();
    if id == "@go" && gone().is_some_and(|at| at.elapsed() < GO_TWICE_WITHIN) {
        return (format!("ACK:{id}\n"), Ok(GO_TWICE.into()));
    }
    let fader = fader_tiles(show).into_iter().find(|(_, tile)| tile == id).map(|(fader, _)| fader);
    let (action, message) = match id {
        "@blackout" => (Action::Blackout { on: Some(!blackout) }, if blackout { "Blackout off".into() } else { "Blackout on".into() }),
        "@panic" => (Action::Panic, if engine.live().panic { "Undo Panic".into() } else { "Panic".into() }),
        HOUSE => match level {
            Some(level) => (Action::SetIntensity { target: Target::House, level: Some(level), fade: 0.0 }, format!("{} {}%", button.label, (level * 100.0).round())),
            None => return error("No level"),
        },
        _ if fader.is_some() => match level {
            Some(level) => (Action::MoveFader { fader: fader.unwrap_or_default().into(), level: Some(level) }, format!("{} {}%", button.label, (level * 100.0).round())),
            None => return error("No level"),
        },
        // GO from the booth: the next cue, as GO on the Mac (one tap; only on panels where it was ticked).
        "@before" if engine.live().before.is_none() => return error("Nothing to go back to"),
        "@before" => (Action::LookBefore, "Look before".into()),
        "@safe" => (Action::SafeLook, format!("Safe look: {}", show.safe_scene().map_or("", |s| &s.name))),
        "@go" => (Action::Go, next_cue(show, engine).map_or_else(|| "GO (end of the list)".into(), |name| format!("GO {name}"))),
        _ => (Action::FireScene { scene: button.scene.clone(), fade: None }, format!("Start {}", button.label)),
    };
    match engine.perform_by(action, deadline) {
        Ok(()) => {
            if id == "@go" {
                let mut last = lock(LAST_GO.get_or_init(Mutex::default));
                last.retain(|_, at| at.elapsed() < GO_TWICE_WITHIN);
                last.insert(identity.to_owned(), Instant::now());
            }
            // Done, but nobody will see it: the panel says why, and the lights catch up when the cable is back.
            if engine.lights_lost() {
                let why = if language() == "es" { "Luces sin conexión" } else { "Lights not connected" };
                return (format!("ERR:{id}:{why}\n"), Ok(format!("{message} (the lights are not connected)")));
            }
            (format!("ACK:{id}\n"), Ok(message))
        }
        Err(reason) => error(&reason),
    }
}

const GO_TWICE: &str = "GO tapped twice: once is enough";

/// Into the list of what came in. Only what the engine took counts as a change of the stage lights: not
/// the first tap of two, a message somebody has seen or a room's lamp.
pub(crate) fn tapped(recorder: &Recorder, from: &str, identity: &str, label: &str, answer: &str, result: Result<String, String>) {
    let room = crate::hubs::room_of(identity.strip_prefix("chip:").unwrap_or("")).is_some();
    if answer.starts_with("ACK:") && result.as_deref() != Ok(GO_TWICE) && !answer.starts_with("ACK:@seen") && !room {
        recorder.change(from, format!("Tap {label}"), result);
    } else {
        recorder.record(from, format!("Tap {label}"), result);
    }
}

/// The name of the cue GO would start now.
fn next_cue(show: &Show, engine: &Engine) -> Option<String> {
    let live = engine.live();
    let at = live.cue.as_ref().and_then(|id| show.cues.iter().position(|c| &c.id == id)).map_or(0, |i| i + 1);
    show.cues.get(at).map(|c| c.name.clone())
}

pub(crate) fn button_label(show: &Show, role: PanelRole, program: u32, id: &str) -> String {
    if id.starts_with(SEEN) {
        return "message".into();
    }
    let (id, _) = tile_level(id);
    panel_buttons(show, role, program).into_iter().find(|b| b.id == id).map(|b| b.label).unwrap_or_else(|| id.into())
}

pub(crate) fn label_for(chip: &str, show: &Show, role: PanelRole, program: u32, id: &str) -> String {
    match crate::hubs::room_of(chip).filter(|_| !id.starts_with(SEEN)) {
        Some(room) => room_buttons(&room).into_iter().find(|b| b.button.id == id).map_or_else(|| id.into(), |b| format!("{room}: {}", b.button.label)),
        None => button_label(show, role, program, id),
    }
}

/// A button of a room panel, with the lights it turns on and off.
struct RoomButton {
    button: Button,
    lights: Vec<String>,
    lit: bool,
}

const ROOM_ALL: &str = "room_all";

/// The room's lights, after one button for all of them when there are more than one. A room panel has nothing else: no
/// scene, no Blackout and no Panic.
fn room_buttons(room: &str) -> Vec<RoomButton> {
    let lights: Vec<_> = crate::hubs::building().lights.into_iter().filter(|l| l.room == room).collect();
    let make = |id: String, label: &str, lights: Vec<String>, lit: bool| {
        let label = clean(label, LABEL_LENGTH);
        RoomButton { button: Button { id, scene: String::new(), label, icon: "bulb", color: "FFD28A".into(), group: String::new(), send: String::new() }, lights, lit }
    };
    let spanish = language() == "es";
    let mut buttons = vec![];
    if lights.len() > 1 {
        let all = if spanish { "Todas las luces" } else { "All lights" };
        buttons.push(make(ROOM_ALL.into(), all, lights.iter().map(|l| l.id.clone()).collect(), lights.iter().any(|l| l.on == Some(true))));
    }
    for l in lights {
        let name = if !l.name.is_empty() { l.name.as_str() } else if spanish { "Luz" } else { "Light" };
        // Small letters, digits and `_`, at most 24, as the panel program wants its ids.
        // The panel takes `l_` for a hub's light, which it can switch without LightUsher; Home Assistant's it cannot.
        let id = if crate::ha::is_id(&l.id) { crate::ha::short(&l.id) } else { format!("l_{}", l.id.to_lowercase().replace(':', "_")) };
        buttons.push(make(id, name, vec![l.id.clone()], l.on == Some(true)));
    }
    buttons
}

fn room_states(room: &str) -> String {
    room_buttons(room).iter().map(|b| format!("STATE:{}:{}\n", b.button.id, u8::from(b.lit))).collect()
}

/// Where a room panel finds the hub by itself while LightUsher is closed (program 48).
fn hub_line(program: u32) -> String {
    crate::hubs::main_address().filter(|_| program >= 48).map_or_else(String::new, |address| format!("HUBAT:{address}\n"))
}

/// A tap on a room panel: off if any of the button's lights is on, else on.
fn room_press(show: &Show, room: &str, id: &str, deadline: Instant) -> (String, Result<String, String>) {
    let error = |reason: &str| (format!("ERR:{id}:{reason}\n"), Err(reason.to_owned()));
    if Instant::now() >= deadline || !show.panel.enabled {
        return error("Panel press expired or panels are off");
    }
    let Some(pressed) = room_buttons(room).into_iter().find(|b| b.button.id == id) else { return error("Not in this room") };
    match crate::hubs::set(&pressed.lights, !pressed.lit) {
        Ok(()) => (format!("ACK:{id}\n"), Ok(format!("{room}: {} {}", pressed.button.label, if pressed.lit { "off" } else { "on" }))),
        Err(reason) => error(&reason),
    }
}

fn button_lit(button: &Button, live: &Live) -> bool {
    match button.id.as_str() { "@blackout" => live.blackout, "@panic" => live.panic, "@safe" => live.safe, id if id.starts_with('@') => false, _ => live.scenes.contains(&button.scene) }
}

fn panel_buttons(show: &Show, role: PanelRole, program: u32) -> Vec<Button> {
    if program < 36 { return buttons(show, role).into_iter().take(panel_capacity(program)).collect(); }
    let selected = show.panel_button_ids(role);
    let mut result = Vec::new();
    // Program 37 draws its own words in Spanish too; Blackout is the same word in both.
    let panic = panic_label(program, language());
    let before = if language() == "es" { "Ambiente anterior" } else { "Look before" };
    let safe = if language() == "es" { "Ambiente seguro" } else { "Safe look" };
    let house = if language() == "es" { "Luces de la sala" } else { "House lights" };
    for (id, label, icon, color) in [("@blackout", "Blackout", "blackout", "8F3038"), ("@panic", panic, "stop", "FF5148"), ("@go", "GO", "play", "FFB84D"), ("@before", before, "contrast", "8FB7FF"), ("@safe", safe, "star", "7FD6A4"), (HOUSE, house, "bulb", "FFD28A")] {
        // The house lights' tile needs a sheet of levels in the panel, and lights to set.
        let there = (id != "@safe" || show.safe_look.is_some()) && (id != HOUSE || (program >= 46 && show.fixtures.iter().any(|f| f.house)));
        if selected.contains(&id) && there {
            result.push(Button { id: id.into(), scene: String::new(), label: label.into(), icon, color: color.into(), group: String::new(), send: String::new() });
        }
    }
    // The faders of Live have the same sheet, on a panel that can have more than one (program 52).
    for (fader, tile) in fader_tiles(show).into_iter().filter(|(f, _)| program >= 52 && selected.contains(&crate::show::panel_fader(f).as_str())) {
        let group = show.groups.iter().find(|g| g.id == fader).map(|g| clean(&g.name, LABEL_LENGTH));
        let stage = if language() == "es" { "Luces del escenario" } else { "Stage lights" };
        let (label, icon, color) = match group {
            Some(name) => { let icon = icon_for(&name); (name, if icon.is_empty() { "flare" } else { icon }, "C8B6FF") }
            None => (stage.into(), "spotlight", "8FE0C8"),
        };
        result.push(Button { id: tile, scene: String::new(), label, icon, color: color.into(), group: String::new(), send: String::new() });
    }
    result.extend(buttons(show, role).into_iter().filter(|b| selected.contains(&b.scene.as_str())));
    result.truncate(panel_capacity(program));
    result
}

/// One button on the panel.
#[derive(Clone, Debug, PartialEq)]
struct Button {
    id: String,
    /// Scene id. Empty for the placeholder of a show without scenes.
    scene: String,
    label: String,
    icon: &'static str,
    /// RRGGBB.
    color: String,
    group: String,
    /// What the panel itself would send over Wi-Fi: the other app's form of address for the same cue.
    send: String,
}

fn buttons(show: &Show, role: PanelRole) -> Vec<Button> {
    let mut list: Vec<Button> = vec![];
    let ids = button_ids(show);
    for scene in show.panel_scenes(role) {
        let id = ids.get(&scene.id).cloned().unwrap_or_else(|| button_id(&scene.id));
        list.push(Button {
            id,
            scene: scene.id.clone(),
            label: clean(&scene.name, LABEL_LENGTH),
            icon: icon_for(&scene.name),
            color: color(scene),
            group: if scene.solo { "scenes".into() } else { String::new() },
            send: format!("/live/selected/cue/{}/activate", osc_name(&clean(&scene.name, 200))),
        });
    }
    list
}

/// The panel's settings line and buttons, and its hash, as the panel program reads them. With `strips` (program
/// version 8) each button line ends with the colours its scene puts on stage: `RRGGBB:percent`, comma-separated.
fn panel_capacity(program: u32) -> usize { if program >= 32 { crate::show::PANEL_BUTTONS } else { LEGACY_BUTTONS } }

fn layout(show: &Show, strips: bool, role: PanelRole, program: u32) -> (String, String) {
    write_layout(show, &show.name, panel_buttons(show, role, program), "No scenes yet", strips, program)
}

/// The layout for the panel with this chip id: the show's, or its room's.
fn layout_for(chip: &str, show: &Show, strips: bool, role: PanelRole, program: u32) -> (String, String) {
    match crate::hubs::room_of(chip) {
        Some(room) => write_layout(show, &room, room_buttons(&room).into_iter().map(|b| b.button).collect(), "No lights yet", strips, program),
        None => layout(show, strips, role, program),
    }
}

/// `empty` is what the only button says when there is none.
fn write_layout(show: &Show, title: &str, mut list: Vec<Button>, empty: &str, strips: bool, program: u32) -> (String, String) {
    let title = clean(title, LABEL_LENGTH);
    let mut text = format!("S\t{}\t{}\t{title}\n", show.panel.brightness.clamp(1, 100), u8::from(show.panel.upside_down));
    if list.is_empty() {
        // The panel refuses a layout without buttons, and would keep showing the old show's.
        list.push(Button {
            id: "no_scenes".into(),
            scene: String::new(),
            label: empty.into(),
            icon: "",
            color: "8A93A0".into(),
            group: String::new(),
            send: String::new(),
        });
    }
    for b in list.into_iter().take(panel_capacity(program)) {
        let mut line = format!("B\t{}\t{}\t{}\t{}\t{}\t{}\t", b.id, b.label, b.icon, b.color, b.group, b.send);
        if strips {
            line += "\t";
            if let Some(scene) = show.scenes.iter().find(|s| s.id == b.scene) {
                let parts = crate::color::scene_colors(show, scene)
                    .into_iter()
                    .map(|(color, share)| format!("{}:{}", color.trim_start_matches('#'), ((share * 100.0).round() as u32).max(1)));
                line += &parts.collect::<Vec<_>>().join(",");
            }
        }
        line += "\n";
        if text.len() + line.len() > if program >= 32 { MAX_LAYOUT } else { 3500 } {
            break;
        }
        text += &line;
    }
    let hash = format!("{:08x}", fnv1a(&text));
    (text, hash)
}

/// The same hash as the panel program and the helper (FNV-1a).
fn fnv1a(text: &str) -> u32 {
    text.bytes().fold(2_166_136_261u32, |h, b| (h ^ u32::from(b)).wrapping_mul(16_777_619))
}

/// Small letters, digits and `_`, at most 24, as the panel program wants its ids.
fn button_id(scene: &str) -> String {
    let id: String = scene
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_lowercase() || c.is_ascii_digit() { c } else { '_' })
        .take(24)
        .collect();
    if id.is_empty() { "scene".into() } else { id }
}

/// Button ids for the whole show, the same whatever the panel role or scene order. A scene keeps its plain id
/// (as panels have always had it) unless another scene's plain id is the same, as long ids cut to 24 characters can
/// be; then each of those gets a short prefix and a hash of its full scene id.
fn button_ids(show: &Show) -> HashMap<String, String> {
    let mut scenes: Vec<&str> = show.scenes.iter().map(|s| s.id.as_str()).collect();
    scenes.sort_unstable();
    scenes.dedup();
    let mut counts: HashMap<String, usize> = HashMap::new();
    for scene in &scenes {
        *counts.entry(button_id(scene)).or_default() += 1;
    }
    let mut result = HashMap::new();
    let mut used = HashSet::new();
    for scene in &scenes {
        let plain = button_id(scene);
        if counts[&plain] == 1 {
            used.insert(plain.clone());
            result.insert((*scene).to_owned(), plain);
        }
    }
    for scene in scenes {
        if result.contains_key(scene) {
            continue;
        }
        let prefix: String = button_id(scene).chars().take(15).collect();
        let mut salt = 0u32;
        loop {
            let digest = if salt == 0 { fnv1a(scene) } else { fnv1a(&format!("{scene}#{salt}")) };
            let candidate = format!("{prefix}_{digest:08x}");
            if used.insert(candidate.clone()) {
                result.insert(scene.to_owned(), candidate);
                break;
            }
            salt += 1;
        }
    }
    result
}

/// One line of text without tabs, at most `length` characters.
fn clean(text: &str, length: usize) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(length).collect()
}

fn color(scene: &Scene) -> String {
    let hex = scene.color.trim_start_matches('#').to_uppercase();
    if hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit()) { hex } else { "8A93A0".into() }
}

/// A cue's name as written in an address: spaces become `_`, and characters OSC reserves `?`.
fn osc_name(name: &str) -> String {
    name.trim()
        .chars()
        .map(|c| match c {
            ' ' => '_',
            '#' | '*' | ',' | '/' | '?' | '[' | ']' | '{' | '}' => '?',
            c => c,
        })
        .collect()
}

/// A picture from the panel's set (its icons.png) for a few usual scene names. Most get none.
fn icon_for(name: &str) -> &'static str {
    let name = name.to_lowercase();
    const WORDS: [(&[&str], &str); 13] = [
        (&["black", "dark", "0%"], "blackout"),
        (&["house", "hall"], "bulb"),
        (&["walk"], "door"),
        (&["worship", "praise", "canto", "song", "sing", "choir"], "music"),
        (&["sermon", "preach", "word", "message"], "book"),
        (&["pray"], "pray"),
        (&["video", "movie", "screen"], "video"),
        (&["angel", "star"], "star"),
        (&["solo", "singer", "mic"], "mic"),
        (&["start", "begin"], "play"),
        (&["stage", "front", "spot"], "spotlight"),
        (&["piano", "keys"], "piano"),
        (&["slow", "all", "full"], "sun"),
    ];
    WORDS.iter().find(|(words, _)| words.iter().any(|w| name.contains(w))).map_or("", |(_, icon)| icon)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_wifi_move_checks_the_network_and_password_first() {
        // Refused before anything is sent: no panel is at this address.
        assert!(change_wifi_over_wifi("192.0.2.1", "4826", "", "password1").unwrap_err().contains("1 to 32"));
        assert!(change_wifi_over_wifi("192.0.2.1", "4826", &"n".repeat(33), "password1").unwrap_err().contains("1 to 32"));
        assert!(change_wifi_over_wifi("192.0.2.1", "4826", "Church", "short").unwrap_err().contains("8 to 63"));
    }

    #[test]
    fn an_empty_chip_is_known_by_what_its_loader_says() {
        // As an empty ESP32-C3 says it, cut and run together where it started over (1 Jan 2027).
        let mut loader = Loader::default();
        for line in ["invalid heaESP-ROM:esp32c3-api1-20210207", "Build:Feb  7 2021", "rst:0x7 (TG0WDT_SYS_RST),boot:0xd (SPI_FAST_FLASH_BOOT)"] {
            loader.hear(line);
            assert!(!loader.empty, "{line}");
        }
        loader.hear("invalid header: 0xffffffff");
        assert_eq!((loader.chip.as_str(), loader.empty), ("esp32c3", true));
        // An ordinary ESP32; and a board that does start.
        let mut loader = Loader::default();
        loader.hear("ets Jul 29 2019 12:21:46");
        loader.hear("invalid header: 0xffffffff");
        assert_eq!((loader.chip.as_str(), loader.empty), ("esp32", true));
        let mut loader = Loader::default();
        for line in ["ESP-ROM:esp32c6-20220919", "SPIWP:0xee", "entry 0x403cbf10", "HELLO:houselights-hub-wifi:3:c3:off"] {
            loader.hear(line);
        }
        assert_eq!((loader.chip.as_str(), loader.empty), ("esp32c6", false));
        // A name cut short is no name.
        let mut loader = Loader::default();
        loader.hear("ESP-ROM:esp32");
        assert_eq!(loader.chip, "");
    }

    #[test]
    fn panels_are_told_the_language_they_know() {
        assert_eq!(panel_language("es-MX"), "es");
        assert_eq!(panel_language("ES"), "es");
        assert_eq!(panel_language("fr"), "en");
        assert_eq!(panel_language(""), "en");
        assert!(time_line().contains("\nLANG:"));
        // Only program 37 knows Spanish, so older panels keep the English name with their English screens.
        assert_eq!(panic_label(37, "es"), "Pánico");
        assert_eq!(panic_label(36, "es"), "Panic");
        assert_eq!(panic_label(37, "en"), "Panic");
    }

    use super::*;
    use crate::osc::OscServer;
    use crate::show::{Fixture, OscSettings, Scene};
    use std::fs::File;
    use std::io::{BufRead, BufReader};
    use std::net::Ipv4Addr;
    use std::os::fd::{FromRawFd, OwnedFd};

    fn scene(id: &str, name: &str) -> Scene {
        Scene { id: id.into(), name: name.into(), color: "#5b8cff".into(), solo: true, ..Default::default() }
    }

    #[test]
    fn panel_actions_only_reach_program_36_and_use_live_blackout() {
        let mut show = Show { scenes: (0..40).map(|i| scene(&format!("s{i}"), &format!("Scene {i}"))).collect(), ..Default::default() };
        assert_eq!(panel_buttons(&show, PanelRole::House, 36).len(), 8);
        assert_eq!(panel_buttons(&show, PanelRole::Booth, 36).len(), 12);
        assert_eq!(panel_buttons(&show, PanelRole::House, 35).len(), 8);
        let list = panel_buttons(&show, PanelRole::House, 36);
        assert_eq!((&*list[0].id, &*list[1].id, &*list[2].scene), ("@blackout", "@panic", "s0"));
        let live = |blackout, panic, scenes: &[&str]| Live { blackout, panic, scenes: scenes.iter().map(|s| (*s).to_owned()).collect(), ..Default::default() };
        assert!(button_lit(&list[0], &live(true, false, &[])));
        assert!(!button_lit(&list[0], &live(false, false, &[])));
        assert!(!button_lit(&list[1], &live(true, false, &[""])));
        assert!(button_lit(&list[1], &live(false, true, &[])), "Panic is lit while its look is on");
        assert!(button_lit(&list[2], &live(false, false, &["s0"])));
        show.panel.scenes = vec!["@panic".into(), "s3".into(), "@unknown".into(), "@blackout".into()];
        for program in [0, 8, 31, 32, 35] {
            let old = panel_buttons(&show, PanelRole::House, program);
            assert_eq!(old.len(), 1);
            assert_eq!(old[0].scene, "s3");
            assert!(!layout(&show, true, PanelRole::House, program).0.contains('@'));
        }
        let (text, _) = layout(&show, true, PanelRole::House, 36);
        assert!(text.contains("B\t@blackout\tBlackout\tblackout\t8F3038"));
        assert!(text.contains("B\t@panic\tPanic\tstop\tFF5148"));
        assert!(!text.contains("@unknown"));
        show.panel.scenes = vec!["@panic".into()];
        assert!(panel_buttons(&show, PanelRole::House, 35).is_empty());
        assert_eq!(panel_buttons(&show, PanelRole::House, 36)[0].id, "@panic");
        show.panel.scenes = crate::show::PANEL_ACTIONS.iter().map(|s| (*s).into()).chain((0..34).map(|i| format!("s{i}"))).collect();
        assert_eq!(panel_buttons(&show, PanelRole::House, 36).len(), 36);
    }

    #[test]
    fn the_house_lights_tile_needs_program_46_and_house_lights() {
        let mut show = Show { scenes: vec![scene("s0", "Worship")], ..Default::default() };
        show.panel.scenes = vec!["s0".into(), HOUSE.into()];
        let ids = |show: &Show, program| panel_buttons(show, PanelRole::House, program).into_iter().map(|b| b.id).collect::<Vec<_>>();
        assert!(!ids(&show, 46).contains(&HOUSE.into()), "no house lights in the show");
        show.fixtures = vec![crate::show::Fixture { id: "h".into(), profile: "generic-dimmer".into(), address: 1, house: true, ..Default::default() }];
        assert!(!ids(&show, 45).contains(&HOUSE.into()), "the panel cannot draw its sheet");
        assert_eq!(ids(&show, 46)[0], HOUSE);
        show.panel.scenes.clear();
        assert!(!ids(&show, 46).contains(&HOUSE.into()), "never in Automatic");

        for (id, level) in [("@house=0", Some(0.0)), ("@house=75", Some(0.75)), ("@house=100", Some(1.0)), ("@house=101", None), ("@house=x", None), ("@house=", None), (HOUSE, None)] {
            assert_eq!(tile_level(id), (HOUSE, level), "{id}");
        }
        assert_eq!(tile_level("s0=1"), ("s0=1", None), "only the house lights take a level");

        show.panel.scenes = vec!["s0".into(), HOUSE.into()];
        let engine = Engine::start(OutputSelection::ArtNet { address: std::net::Ipv4Addr::LOCALHOST, universe: 0 }, Arc::new(show.clone()), None).unwrap();
        let tap = |id: &str| press(&show, &engine, id, "chip:t", PanelRole::House, 46, Instant::now() + Duration::from_secs(2));
        assert_eq!(tap("@house=50"), ("ACK:@house\n".into(), Ok("House lights 50%".into())));
        // Where they are going, not where the fade is (both transports give the engine a moment before they say it).
        let said = || wifi_lines(&show, &engine, "", true, PanelRole::House, 46);
        let until = Instant::now() + Duration::from_secs(2);
        while !said().contains("LEVEL:@house:50\n") && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(said().contains("LEVEL:@house:50\n"), "{}", said());
        assert_eq!(button_label(&show, PanelRole::House, 46, "@house=50"), "House lights", "for the service log");
        assert!(!wifi_lines(&show, &engine, "", true, PanelRole::House, 45).contains("LEVEL:"));
        for wrong in [HOUSE, "@house=101", "@house=x"] {
            assert_eq!(tap(wrong).0, "ERR:@house:No level\n", "{wrong}");
        }
        assert_eq!(engine.live().house, Some(0.5), "a tap that makes no sense changes nothing");
    }

    #[test]
    fn the_faders_of_live_are_tiles_from_program_52() {
        let light = |id: &str, address, house| crate::show::Fixture { id: id.into(), profile: "generic-dimmer".into(), address, house, ..Default::default() };
        let group = |id: &str, name: &str, lights: &[&str]| crate::show::Group { id: id.into(), name: name.into(), fixtures: lights.iter().map(|l| (*l).into()).collect(), ..Default::default() };
        let mut show = Show {
            fixtures: vec![light("h", 1, true), light("a", 2, false), light("b", 3, false)],
            groups: vec![group("sp:eak=er", "Speaker", &["a"]), group("pars", "PARs", &["a", "b"])],
            faders: Some(vec!["sp:eak=er".into(), STAGE.into()]),
            ..Default::default()
        };
        show.panel.scenes = vec![HOUSE.into(), STAGE.into(), "@f.sp:eak=er".into(), "@f.pars".into(), "@f.gone".into()];
        show.tidy().unwrap();
        assert_eq!(show.panel.scenes.len(), 4, "a button for a group that is gone goes too");
        let ids = |show: &Show, program| panel_buttons(show, PanelRole::House, program).into_iter().map(|b| b.id).collect::<Vec<_>>();
        let speaker = fader_tile("sp:eak=er");
        assert!(!speaker.contains([':', '=']), "{speaker}");
        assert_eq!(ids(&show, 51), [HOUSE]);
        assert_eq!(ids(&show, 52), [HOUSE.into(), speaker.clone(), STAGE.to_owned()], "PARs has no fader on Live");
        show.panel.scenes.clear();
        assert!(ids(&show, 52).iter().all(|id| crate::show::PANEL_ACTIONS.contains(&id.as_str())), "never in Automatic");

        show.panel.scenes = vec![HOUSE.into(), STAGE.into(), "@f.sp:eak=er".into(), "@f.pars".into()];
        let engine = Engine::start(OutputSelection::ArtNet { address: std::net::Ipv4Addr::LOCALHOST, universe: 0 }, Arc::new(show.clone()), None).unwrap();
        let tap = |id: &str| press(&show, &engine, id, "chip:f", PanelRole::House, 52, Instant::now() + Duration::from_secs(2));
        assert_eq!(tap("@stage=100"), ("ACK:@stage\n".into(), Ok("Stage lights 100%".into())));
        assert_eq!(tap(&format!("{speaker}=50")), (format!("ACK:{speaker}\n"), Ok("Speaker 50%".into())));
        let said = || wifi_lines(&show, &engine, "", true, PanelRole::House, 52);
        let until = Instant::now() + Duration::from_secs(2);
        while !said().contains(&format!("LEVEL:{speaker}:50\n")) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        let lines = said();
        assert!(lines.contains(&format!("LEVEL:{speaker}:50\n")) && lines.contains("LEVEL:@stage:100\n") && lines.contains("LEVEL:@house:0\n"), "{lines}");
        assert_eq!(tap("@stage").0, "ERR:@stage:No level\n");
        assert_eq!(tap(&format!("{}=50", fader_tile("pars"))).1, Err("Not in this show".into()), "not on Live");
        assert_eq!(button_label(&show, PanelRole::House, 52, &format!("{speaker}=50")), "Speaker", "for the service log");
    }

    #[test]
    fn two_groups_with_the_same_number_keep_their_own_lights() {
        // Found by the review: both come to d8779f9d.
        let (one, two) = ("g_1l5yzwt", "g_c0cqyt");
        assert_eq!(fader_tile(one), fader_tile(two));
        let group = |id: &str| crate::show::Group { id: id.into(), name: id.into(), ..Default::default() };
        let mut show = Show { groups: vec![group(one), group(two)], faders: Some(vec![one.into(), two.into()]), ..Default::default() };
        show.panel.scenes = vec![crate::show::panel_fader(two)];
        let shown = panel_buttons(&show, PanelRole::House, 53);
        let tiles: Vec<_> = fader_tiles(&show).into_iter().map(|(f, tile)| (f.to_owned(), tile)).collect();
        assert_eq!((shown.len(), shown[0].label.as_str(), &shown[0].id), (1, two, &tiles[1].1));
        assert_ne!(tiles[0].1, tiles[1].1);
        assert!(tiles.iter().all(|(_, tile)| *tile != fader_tile(one)));
        // The other one leaves Live: the tiles stay as they are, so a tap on its old button moves nothing.
        show.faders = Some(vec![two.into()]);
        assert_eq!(fader_tiles(&show), [(two, tiles[1].1.clone())]);
        let live = Live { faders: vec![(one.into(), 0.2), (two.into(), 0.7)], ..Default::default() };
        assert_eq!(level_lines(&show, &live, &shown), format!("LEVEL:{}:70\n", tiles[1].1));
    }

    #[test]
    fn panel_actions_confirm_only_same_button_same_panel_within_three_seconds() {
        let mut armed = Arming::default();
        let now = Instant::now();
        assert!(!armed.confirm("a", "@blackout", false, now));
        assert!(!armed.confirm("b", "@blackout", false, now));
        assert!(armed.confirm("a", "@blackout", false, now + Duration::from_millis(2999)));
        assert!(!armed.confirm("b", "@blackout", false, now + ARM_FOR));
        assert!(armed.confirm("b", "@blackout", false, now + ARM_FOR + Duration::from_millis(1)));
        assert!(armed.confirm("a", "@blackout", true, now)); // off is immediate
        assert!(!armed.confirm("a", "@panic", true, now));
        assert!(armed.confirm("a", "@panic", true, now + Duration::from_secs(1)));
        assert!(!armed.confirm("a", "@panic", false, now)); // confirmation is consumed
        assert!(!armed.confirm("a", "@blackout", false, now)); // another action replaces it
        assert!(!armed.confirm("a", "@panic", false, now));
        assert!(armed.confirm("a", "scene", false, now)); // scene tap cancels it
        assert!(!armed.confirm("a", "@panic", false, now));
        let usb = panel_identity("ABC123", "/dev/fake");
        let wifi = panel_identity("abc123", "192.0.2.1");
        assert_eq!(usb, wifi);
        assert!(!armed.confirm(&usb, "@panic", false, now));
        assert!(armed.confirm(&wifi, "@panic", false, now + Duration::from_secs(1)));
        assert_ne!(panel_identity("", "/dev/fake"), panel_identity("", "192.0.2.1"));
    }

    #[test]
    fn hashes_like_the_panel_program() {
        // Values from helper.py's fnv1a, which the panel program matches.
        assert_eq!(fnv1a(""), 2_166_136_261);
        assert_eq!(format!("{:08x}", fnv1a("S\t60\t0\tLighting\n")), format!("{:08x}", fnv1a("S\t60\t0\tLighting\n")));
        assert_eq!(fnv1a("a"), 0xe40c292c);
    }

    #[test]
    fn scenes_become_buttons_the_panel_accepts() {
        let show = Show {
            name: "Christmas\tEve".into(),
            scenes: vec![
                scene("lk-cue-bc531dbd", "BLACK OUT"),
                scene("lk-cue-bc531dbd-x", "Praise/Worship\tnow"),
                Scene { color: "red".into(), solo: false, ..scene("Cue 3", "Escena - Canto") },
            ],
            ..Default::default()
        };
        let list = buttons(&show, PanelRole::House);
        assert_eq!(list[0].id, button_ids(&show)["lk-cue-bc531dbd"]);
        assert_eq!(list[0].icon, "blackout");
        assert_eq!(list[1].label, "Praise/Worship now");
        assert_eq!(list[1].send, "/live/selected/cue/Praise?Worship_now/activate");
        assert_eq!(list[2].id, button_ids(&show)["Cue 3"]);
        assert_eq!((list[2].color.as_str(), list[2].group.as_str()), ("8A93A0", ""));
        assert!(list.iter().all(|b| b.id.len() <= 24 && b.id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')));

        let (text, hash) = layout(&show, false, PanelRole::House, 32);
        assert!(text.starts_with("S\t60\t0\tChristmas Eve\n"));
        assert_eq!(text.lines().count(), 4);
        // Every button line has the eight fields the panel program checks for.
        assert!(text.lines().skip(1).all(|l| l.split('\t').count() == 8));
        assert_eq!(hash, format!("{:08x}", fnv1a(&text)));

        // A show without scenes still gets a layout the panel takes.
        let (empty, _) = layout(&Show::default(), false, PanelRole::House, 32);
        assert!(empty.contains("No scenes yet"));

        // Version 8 gets a ninth field: the colours on stage. A scene that sets nothing has an empty one.
        let (with_strips, other) = layout(&show, true, PanelRole::House, 32);
        assert_ne!(other, hash);
        assert!(with_strips.lines().skip(1).all(|l| l.split('\t').count() == 9 && l.ends_with('\t')));
    }

    #[test]
    fn colliding_scene_prefixes_have_stable_global_ids() {
        let a = scene("long-scene-id-with-a-shared-prefix-house", "House");
        let b = scene("long-scene-id-with-a-shared-prefix-booth", "Booth");
        let mut show = Show { scenes: vec![a, b], ..Default::default() };
        show.panel.scenes = vec![show.scenes[0].id.clone()];
        show.panel.booth = vec![show.scenes[1].id.clone()];
        let house = buttons(&show, PanelRole::House);
        let booth = buttons(&show, PanelRole::Booth);
        assert_ne!(house[0].id, booth[0].id);
        assert_eq!(house[0].id, button_ids(&show)[&house[0].scene]);
        assert_eq!(booth[0].id, button_ids(&show)[&booth[0].scene]);
        show.scenes.reverse();
        assert_eq!(house[0].id, buttons(&show, PanelRole::House)[0].id);
        assert_eq!(booth[0].id, buttons(&show, PanelRole::Booth)[0].id);
        assert_ne!(layout(&show, false, PanelRole::House, 32).1, format!("{:08x}", fnv1a("")));
    }

    #[test]
    fn pages_are_sent_only_to_program_32_and_later() {
        let scenes = (0..36).map(|i| scene(&format!("scene_{i}"), &format!("Scene {i}"))).collect::<Vec<_>>();
        let mut show = Show { scenes, ..Default::default() };
        show.panel.scenes = show.scenes.iter().map(|s| s.id.clone()).collect();
        let (new, new_hash) = layout(&show, true, PanelRole::House, 32);
        let (old, old_hash) = layout(&show, true, PanelRole::House, 31);
        assert_eq!(new.lines().filter(|l| l.starts_with("B\t")).count(), 36);
        assert_eq!(old.lines().filter(|l| l.starts_with("B\t")).count(), 12);
        assert_ne!(new_hash, old_hash);
        assert_eq!(new_hash, format!("{:08x}", fnv1a(&new)));
        assert_eq!(old_hash, format!("{:08x}", fnv1a(&old)));
    }

    #[test]
    fn the_program_carried_is_the_panels_newest() {
        let main = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../panel/firmware/src/main.cpp")).unwrap();
        assert!(main.contains(&format!("VERSION = \"{PANEL_PROGRAM}\";")), "update PANEL_PROGRAM and the prebuilt file");
        // A real ESP32 program starts with this byte.
        assert_eq!(crate::install::update_program("cyd28").unwrap()[0], 0xE9);
        assert!(can_update("es3c40p", "9", false) == (PANEL_PROGRAM > 9));
        assert!(!can_update("es3c40p", "8", false) && !can_update("cyd28", "9", false));
        // A 2.8" board that says it has room, on an older program.
        assert!(can_update("cyd28-ili9341", "17", true) == (PANEL_PROGRAM > 17));
        // The 4" with an ESP32-32E: two program slots from its first program, and a 4" panel by name.
        assert_eq!(crate::install::update_program("e32r40t").unwrap()[0], 0xE9);
        assert!(can_update("e32r40t", "53", true) && !can_update("e32r40t", "53", false));
        assert_eq!(board_kind("e32r40t"), Some("4-inch panel"));
    }

    #[test]
    fn names_are_kept_short_and_on_one_line() {
        assert_eq!(tidy_text("  Booth left\t\n", PANEL_NAME_LENGTH), "Booth left");
        // Cut at a whole letter: "é" is two bytes.
        assert_eq!(tidy_text(&"é".repeat(20), PANEL_NAME_LENGTH).len(), 24);
        assert_eq!(tidy_text(&format!("a{}", "é".repeat(20)), PANEL_NAME_LENGTH).len(), 23);
    }

    #[test]
    fn sends_a_program_with_the_pin() {
        use std::net::TcpListener;
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let panel = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut got = Vec::new();
            let mut buf = [0u8; 4096];
            while !String::from_utf8_lossy(&got).contains("\r\n\r\nPROGRAM") {
                let n = stream.read(&mut buf).unwrap();
                got.extend_from_slice(&buf[..n]);
            }
            stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 19\r\n\r\nUpdated, restarting").unwrap();
            String::from_utf8_lossy(&got).into_owned()
        });
        send_program("127.0.0.1", port, "2468", b"PROGRAM").unwrap();
        let request = panel.join().unwrap();
        assert!(request.starts_with("POST /update ") && request.contains("X-PIN: 2468") && request.contains("Content-Length: 7"));
        assert!(send_program("not an address", port, "2468", b"x").is_err());
    }

    #[test]
    fn changes_over_wifi_prove_the_key_without_sending_it() {
        use std::net::TcpListener;
        let key = "0123456789abcdef0123456789abcdef";
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let panel = std::thread::spawn(move || {
            let mut heard = Vec::new();
            for answer in ["fedcba9876543210fedcba9876543210", "ok"] {
                let (mut stream, _) = listener.accept().unwrap();
                let mut got = Vec::new();
                let mut buf = [0u8; 4096];
                while !String::from_utf8_lossy(&got).contains("\r\n\r\n") {
                    let n = stream.read(&mut buf).unwrap();
                    got.extend_from_slice(&buf[..n]);
                }
                write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{answer}", answer.len()).unwrap();
                heard.push(String::from_utf8_lossy(&got).into_owned());
            }
            heard
        });
        post_with(Some(key), "127.0.0.1", port, "/settings", "2468", "text/plain", b"").unwrap();
        let heard = panel.join().unwrap();
        assert!(heard[0].starts_with("GET /challenge ") && heard[0].contains("X-PIN: 2468"));
        let proof = hmac_hex(key.as_bytes(), b"fedcba9876543210fedcba9876543210");
        assert!(heard[1].starts_with("POST /settings ") && heard[1].contains(&format!("X-Key: {proof}")));
        assert!(!heard.concat().contains(key));
    }

    #[test]
    fn hmac_matches_the_standard() {
        // RFC 4231, test case 2.
        assert_eq!(
            hmac_hex(b"Jefe", b"what do ya want for nothing?"),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
    }

    #[test]
    fn a_strip_says_which_colours_a_scene_puts_on_stage() {
        let rgbw = Show::default().profile("generic-rgbw").unwrap();
        let red = rgbw.channels.iter().find(|c| c.role == crate::profile::Role::Red).unwrap().name.clone();
        let mut lit = scene("w", "WORSHIP");
        lit.look.insert("a".into(), [(red, 255), (crate::profile::VIRTUAL_DIMMER.to_string(), 255)].into());
        let show = Show {
            fixtures: vec![crate::show::Fixture { id: "a".into(), profile: "generic-rgbw".into(), ..Default::default() }],
            scenes: vec![lit],
            ..Default::default()
        };
        let (text, _) = layout(&show, true, PanelRole::House, 32);
        assert!(text.lines().nth(1).unwrap().ends_with("\tff0000:100"), "{text}");
    }

    /// A simulated panel on a pseudo-terminal: LightUsher opens one end like a USB device.
    fn pseudo_terminal() -> (File, String) {
        let (mut main, mut other) = (0, 0);
        let mut name = [0 as libc::c_char; 128];
        // SAFETY: openpty fills in two open descriptors and the name of the second.
        let done = unsafe { libc::openpty(&mut main, &mut other, name.as_mut_ptr(), std::ptr::null_mut(), std::ptr::null_mut()) };
        assert_eq!(done, 0);
        // SAFETY: the descriptors are open and owned by nothing else.
        let (main, other) = unsafe { (OwnedFd::from_raw_fd(main), OwnedFd::from_raw_fd(other)) };
        // SAFETY: openpty wrote a terminated name.
        let path = unsafe { std::ffi::CStr::from_ptr(name.as_ptr()) }.to_string_lossy().into_owned();
        // Raw mode, so lines pass through unchanged.
        // SAFETY: a valid descriptor and termios struct.
        unsafe {
            let mut settings: libc::termios = std::mem::zeroed();
            libc::tcgetattr(std::os::fd::AsRawFd::as_raw_fd(&other), &mut settings);
            libc::cfmakeraw(&mut settings);
            libc::tcsetattr(std::os::fd::AsRawFd::as_raw_fd(&other), libc::TCSANOW, &settings);
        }
        std::mem::forget(other); // stays open, so the line does not hang up before LightUsher opens it
        (File::from(main), path)
    }

    #[test]
    fn a_panel_gets_the_shows_buttons_and_starts_scenes() {
        let show = Show {
            name: "Sunday".into(),
            fixtures: vec![Fixture { id: "d".into(), name: "D".into(), profile: "generic-dimmer".into(), address: 1, ..Default::default() }],
            scenes: vec![
                Scene { look: [("d".into(), [("Dimmer".into(), 200)].into())].into(), ..scene("worship", "WORSHIP") },
                scene("sermon", "SERMON"),
            ],
            osc: OscSettings { enabled: false, ..Default::default() },
            ..Default::default()
        };
        let output = OutputSelection::ArtNet { address: Ipv4Addr::LOCALHOST, universe: 0 };
        let engine = Arc::new(Engine::start(output, Arc::new(show.clone()), None).unwrap());
        let osc = OscServer::start(&engine).unwrap();
        let shared = Arc::new(Mutex::new(Shared::default()));
        let (panel, path) = pseudo_terminal();

        let talker = std::thread::spawn({
            let (weak, shared, recorder, path) = (Arc::downgrade(&engine), shared.clone(), osc.recorder(), path.clone());
            move || talk(&mut open(&path).unwrap(), &path, "4-inch panel", &weak, &shared, &recorder)
        });
        let mut to_house = panel.try_clone().unwrap();
        let mut from_house = BufReader::new(panel);
        let mut read_until = |wanted: &dyn Fn(&str) -> bool| -> Vec<String> {
            let mut lines = vec![];
            loop {
                let mut line = String::new();
                from_house.read_line(&mut line).unwrap();
                // Only the line break: button lines end in a tab that belongs to them.
                let line = line.trim_end_matches(['\n', '\r']).to_owned();
                let done = wanted(&line);
                lines.push(line);
                if done {
                    return lines;
                }
            }
        };

        // Nothing is sent before hello. Then the buttons come, because the panel's hash differs.
        writeln!(to_house, "HELLO:lightkey-panel:3:es3c40p:00000000").unwrap();
        let sent = read_until(&|l| l.starts_with("END:"));
        let (text, hash) = layout(&show, false, PanelRole::House, 32);
        assert_eq!(sent[0], "LAYOUT");
        assert_eq!(sent[1..sent.len() - 1].join("\n") + "\n", text);
        assert_eq!(sent.last().unwrap(), &format!("END:{hash}"));
        assert_eq!(shared.lock().unwrap().connected[0].board, "es3c40p");

        // A tap starts the scene, is answered, and the button lights up.
        writeln!(to_house, "HELLO:lightkey-panel:3:es3c40p:{hash}").unwrap();
        writeln!(to_house, "BTN:worship").unwrap();
        read_until(&|l| l == "ACK:worship");
        read_until(&|l| l == "STATE:worship:1");
        writeln!(to_house, "BTN:gone").unwrap();
        read_until(&|l| l == "ERR:gone:Not in this show");
        assert!(osc.log().iter().any(|e| e.from == "Panel (4-inch panel)" && e.message == "Tap WORSHIP"));

        // Program 36 uses the same confirmation path as Wi-Fi and acknowledges completed actions.
        writeln!(to_house, "HELLO:houselights-panel:36:es3c40p:{hash}").unwrap();
        writeln!(to_house, "ABOUT:usb-test-panel\tTest\t\thouse").unwrap();
        writeln!(to_house, "BTN:@blackout").unwrap();
        read_until(&|l| l == "ARM:@blackout");
        assert!(!engine.live().blackout);
        writeln!(to_house, "BTN:@blackout").unwrap();
        read_until(&|l| l == "ACK:@blackout");
        read_until(&|l| l == "STATE:@blackout:1");
        writeln!(to_house, "BTN:@blackout").unwrap();
        read_until(&|l| l == "ACK:@blackout");
        read_until(&|l| l == "STATE:@blackout:0");
        writeln!(to_house, "BTN:@panic").unwrap();
        read_until(&|l| l == "ARM:@panic");
        writeln!(to_house, "BTN:@panic").unwrap();
        read_until(&|l| l == "ACK:@panic");
        // Panic now lights while its look is on (program 44 breathes it red), until something changes the look.
        read_until(&|l| l == "STATE:@panic:1");

        // A 4" panel's ear over USB (program 40): asked in its heartbeat while listened to, and its lines are heard.
        crate::ear::start("usb-test-pan"); // a chip id is at most 12 characters
        writeln!(to_house, "HELLO:houselights-panel:40:es3c40p:{hash}").unwrap();
        read_until(&|l| l == "EAR:1");
        writeln!(to_house, "EAR:0:0:{}", "7070".repeat(50)).unwrap();
        let heard = (0..50).find_map(|_| {
            std::thread::sleep(Duration::from_millis(20));
            Some(crate::ear::take("usb-test-pan").frames.len()).filter(|&n| n > 0)
        });
        assert_eq!(heard, Some(50));
        crate::ear::stop("usb-test-pan");

        // Opening another show sends its buttons at the next hello (after the 3 s pause).
        let mut christmas = show.clone();
        christmas.name = "Christmas".into();
        christmas.scenes.retain(|s| s.id == "sermon");
        engine.set_show(Arc::new(christmas.clone())).unwrap();
        std::thread::sleep(RESEND_LAYOUT);
        writeln!(to_house, "HELLO:lightkey-panel:3:es3c40p:{hash}").unwrap();
        let sent = read_until(&|l| l.starts_with("END:"));
        let (text, new_hash) = layout(&christmas, false, PanelRole::House, 32);
        assert_ne!(new_hash, hash);
        assert_eq!(sent[sent.len() - 2], text.lines().last().unwrap());
        assert!(text.starts_with("S\t60\t0\tChristmas\n"));
        let hash = new_hash;

        // Turning the panels off lets go of it.
        let mut off = show.clone();
        off.panel.enabled = false;
        engine.set_show(Arc::new(off)).unwrap();
        writeln!(to_house, "HELLO:lightkey-panel:3:es3c40p:{hash}").unwrap();
        assert_eq!(talker.join().unwrap(), Ended::Off);
        assert!(shared.lock().unwrap().connected.is_empty());
    }

    #[test]
    fn find_this_panel_reaches_only_that_panel_once() {
        let show = Show { scenes: vec![scene("worship", "WORSHIP")], osc: OscSettings { enabled: false, ..Default::default() }, ..Default::default() };
        let output = OutputSelection::ArtNet { address: Ipv4Addr::LOCALHOST, universe: 0 };
        let engine = Arc::new(Engine::start(output, Arc::new(show.clone()), None).unwrap());
        let osc = OscServer::start(&engine).unwrap();
        let shared = Arc::new(Mutex::new(Shared::default()));
        let (_, hash) = layout(&show, false, PanelRole::House, FIND_PROGRAM);
        // Over USB, by device: two panels, one on program 43 and one too old for it.
        let panels: Vec<_> = [FIND_PROGRAM, 41]
            .into_iter()
            .map(|version| {
                let (mut panel, path) = pseudo_terminal();
                let talker = std::thread::spawn({
                    let (weak, shared, recorder, path) = (Arc::downgrade(&engine), shared.clone(), osc.recorder(), path.clone());
                    move || talk(&mut open(&path).unwrap(), &path, "4-inch panel", &weak, &shared, &recorder)
                });
                writeln!(panel, "HELLO:houselights-panel:{version}:es3c40p:{hash}").unwrap();
                (panel, path, talker)
            })
            .collect();
        let started = Instant::now();
        while lock(&shared).connected.len() < 2 && started.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(lock(&shared).connected.len(), 2);
        let (new, old) = (panels[0].1.clone(), panels[1].1.clone());
        assert!(find_over_usb(&shared, &old).unwrap_err().contains("too old"));
        assert!(find_over_usb(&shared, "/dev/nothing").is_err());
        find_over_usb(&shared, &new).unwrap();
        find_over_usb(&shared, &new).unwrap(); // a double click flashes it once
        // Everything each panel is sent, read as it comes (a pseudo-terminal holds little), until both are let go.
        let mut panels: Vec<_> = panels.into_iter().map(|(panel, _, talker)| (panel, Some(talker), String::new())).collect();
        for (panel, _, _) in &panels {
            // SAFETY: fcntl on an open descriptor: reads return WouldBlock instead of waiting.
            unsafe {
                let fd = std::os::fd::AsRawFd::as_raw_fd(panel);
                libc::fcntl(fd, libc::F_SETFL, libc::fcntl(fd, libc::F_GETFL) | libc::O_NONBLOCK);
            }
        }
        let drain = |panels: &mut Vec<(File, Option<std::thread::JoinHandle<Ended>>, String)>| {
            for (panel, _, sent) in panels.iter_mut() {
                let mut bytes = [0; 4096];
                while let Ok(n @ 1..) = panel.read(&mut bytes) {
                    sent.push_str(&String::from_utf8_lossy(&bytes[..n]));
                }
            }
        };
        // Two heartbeats, then the panels are turned off.
        let started = Instant::now();
        while started.elapsed() < Duration::from_millis(2500) {
            drain(&mut panels);
            std::thread::sleep(Duration::from_millis(20));
        }
        let mut off = show.clone();
        off.panel.enabled = false;
        engine.set_show(Arc::new(off)).unwrap();
        while panels.iter().any(|(_, talker, _)| talker.as_ref().is_some_and(|t| !t.is_finished())) {
            drain(&mut panels);
            std::thread::sleep(Duration::from_millis(20));
        }
        drain(&mut panels);
        let mut panels_found = vec![];
        for (_, talker, sent) in &mut panels {
            assert_eq!(talker.take().unwrap().join().unwrap(), Ended::Off);
            assert!(sent.matches("HB:1").count() >= 2, "{sent}");
            panels_found.push(sent.lines().filter(|l| *l == "FIND:1").count());
        }
        assert_eq!(panels_found, [1, 0]);

        // Over Wi-Fi, by chip id: told once, at that panel's next poll only.
        find_over_wifi("A1B2C3D4E5F6").unwrap();
        assert!(find_over_wifi("").is_err());
        assert_eq!(find_line("0A0B0C0D0E0F"), "");
        assert_eq!(find_line(""), "");
        assert_eq!(find_line("A1B2C3D4E5F6"), "FIND:1\n");
        assert_eq!(find_line("A1B2C3D4E5F6"), "");
    }

    #[test]
    fn go_on_a_booth_panel_steps_through_the_cues() {
        let show = Show {
            scenes: vec![scene("a", "A"), scene("b", "B")],
            cues: vec![
                crate::show::Cue { id: "1".into(), name: "Welcome".into(), scene: "a".into(), ..Default::default() },
                crate::show::Cue { id: "2".into(), name: "Songs".into(), scene: "b".into(), ..Default::default() },
            ],
            panel: crate::show::PanelSettings { booth: vec!["@go".into(), "a".into()], ..Default::default() },
            osc: OscSettings { enabled: false, ..Default::default() },
            ..Default::default()
        };
        let engine = Engine::start(OutputSelection::ArtNet { address: Ipv4Addr::LOCALHOST, universe: 0 }, Arc::new(show.clone()), None).unwrap();
        assert_eq!(panel_buttons(&show, PanelRole::Booth, 39)[0].label, "GO");
        // Program 41 shows the cue GO starts next, with its note, in the panel's top bar; older ones and house panels
        // without GO are not sent it.
        let mut noted = show.clone();
        noted.cues[0].note = "after the welcome".into();
        assert_eq!(next_line(&noted, &engine, PanelRole::Booth, 41), "NEXT:Welcome\tafter the welcome\n");
        assert_eq!(next_line(&noted, &engine, PanelRole::Booth, 40), "");
        assert_eq!(next_line(&noted, &engine, PanelRole::House, 41), "");
        // A long imported name is cut short; a cue with no name is called by its number, never "End of list".
        noted.cues[0].name = "W".repeat(500);
        assert_eq!(next_line(&noted, &engine, PanelRole::Booth, 41), format!("NEXT:{}\tafter the welcome\n", "W".repeat(40)));
        noted.cues[0].name = "  ".into();
        assert_eq!(next_line(&noted, &engine, PanelRole::Booth, 41), "NEXT:Cue 1\tafter the welcome\n");
        // Program 42 is told whether to dim in a dark room: on unless the show turns it off.
        assert_eq!(dim_line(&noted, 42), "DIM:1\n");
        noted.panel.dim = false;
        assert_eq!((dim_line(&noted, 42).as_str(), dim_line(&noted, 41).as_str()), ("DIM:0\n", ""));
        assert!(panel_buttons(&show, PanelRole::House, 39).iter().all(|b| b.id != "@go"), "only where it was ticked");
        for (n, (want, said)) in [("1", "GO Welcome"), ("2", "GO Songs")].into_iter().enumerate() {
            if n > 0 {
                // A bounced finger: a second GO from the same panel within a second starts nothing.
                let (answer, result) = press(&show, &engine, "@go", "chip:test", PanelRole::Booth, 39, Instant::now() + PRESS_DONE_BY);
                assert_eq!((answer.as_str(), result.as_deref()), ("ACK:@go\n", Ok("GO tapped twice: once is enough")));
                std::thread::sleep(Duration::from_millis(100));
                assert_eq!(engine.live().cue.as_deref(), Some("1"));
                std::thread::sleep(GO_TWICE_WITHIN);
            }
            let (answer, result) = press(&show, &engine, "@go", "chip:test", PanelRole::Booth, 39, Instant::now() + PRESS_DONE_BY);
            assert_eq!((answer.as_str(), result.as_deref()), ("ACK:@go\n", Ok(said)), "one tap is enough");
            // The live view catches up within a frame or two.
            let started = Instant::now();
            while engine.live().cue.as_deref() != Some(want) && started.elapsed() < Duration::from_secs(1) {
                std::thread::sleep(Duration::from_millis(10));
            }
            assert_eq!(engine.live().cue.as_deref(), Some(want));
        }
        // The look before, on the panels where it was ticked: from B back to A. Not lit, and refused with nothing to go back to.
        let with = Show { panel: crate::show::PanelSettings { booth: vec!["@before".into(), "a".into()], ..Default::default() }, ..show.clone() };
        assert!(panel_buttons(&show, PanelRole::Booth, 47).iter().all(|b| b.id != "@before"), "only where it was ticked");
        assert!(lines_for("", &with, &engine, "", true, PanelRole::Booth, 47).contains("B\t@before\tLook before\tcontrast\t8FB7FF"));
        let safe = Show { panel: crate::show::PanelSettings { booth: vec!["@safe".into(), "a".into()], ..Default::default() }, ..show.clone() };
        assert!(panel_buttons(&safe, PanelRole::Booth, 53).iter().all(|b| b.id != "@safe"), "none is chosen");
        let safe = Show { safe_look: Some("a".into()), ..safe };
        assert!(panel_buttons(&safe, PanelRole::Booth, 53).iter().any(|b| b.id == "@safe"));
        assert_eq!(press(&safe, &engine, "@safe", "chip:test", PanelRole::Booth, 53, Instant::now() + PRESS_DONE_BY).0, "ACK:@safe\n");
        let tap = |engine: &Engine| press(&with, engine, "@before", "chip:test", PanelRole::Booth, 47, Instant::now() + PRESS_DONE_BY);
        assert_eq!(tap(&engine), ("ACK:@before\n".into(), Ok("Look before".into())));
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!(engine.live().cue.as_deref(), Some("1"));
        let fresh = Engine::start(OutputSelection::ArtNet { address: Ipv4Addr::LOCALHOST, universe: 0 }, Arc::new(with.clone()), None).unwrap();
        assert_eq!(tap(&fresh).0, "ERR:@before:Nothing to go back to\n");
        // The lights' cable is out: the press is done, and the panel says why nobody sees it.
        engine.pretend_lost();
        let (answer, log) = press(&with, &engine, "a", "chip:test", PanelRole::Booth, 47, Instant::now() + PRESS_DONE_BY);
        assert_eq!(answer, "ERR:a:Lights not connected\n");
        assert!(log.unwrap().contains("not connected"));
    }

    /// Everything holds on to a scene's id. Only an OSC message that says the name has to be changed with it.
    #[test]
    fn a_renamed_scene_keeps_its_buttons() {
        let show = Show {
            fixtures: vec![Fixture { id: "d".into(), name: "D".into(), profile: "generic-dimmer".into(), address: 1, ..Default::default() }],
            scenes: vec![Scene { look: [("d".into(), [("Dimmer".into(), 200)].into())].into(), ..scene("scene-a1", "Worship") }],
            ..Default::default()
        };
        let mut renamed = show.clone();
        renamed.scenes[0].name = "Praise".into();
        let ((_, old), (text, new)) = (layout(&show, false, PanelRole::House, 48), layout(&renamed, false, PanelRole::House, 48));
        assert!(old != new && text.contains("\tPraise\t"), "the panel sees that its buttons changed, and gets them");
        let id = buttons(&show, PanelRole::House)[0].id.clone();
        let engine = Engine::start(OutputSelection::ArtNet { address: Ipv4Addr::LOCALHOST, universe: 0 }, Arc::new(renamed.clone()), None).unwrap();
        let (answer, _) = press(&renamed, &engine, &id, "chip:test", PanelRole::House, 48, Instant::now() + PRESS_DONE_BY);
        assert_eq!(answer, format!("ACK:{id}\n"), "a press on the old name, before the panel has the new one");
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!(engine.live().scenes, ["scene-a1"]);
    }

    #[test]
    fn a_room_panel_has_its_rooms_lights_and_nothing_of_the_show() {
        let _turn = crate::hubs::test_turn();
        let show = Arc::new(Show::default());
        let engine = Arc::new(Engine::start(OutputSelection::ArtNet { address: Ipv4Addr::LOCALHOST, universe: 0 }, show.clone(), None).unwrap());
        let (chip, one, two) = ("ROOM0PANEL01", "00158D0001A2B3C4:1", "00158D0001A2B3C4:2");
        crate::hubs::set_panel_room(chip, Some("Nursery")).unwrap();
        let lines = |hash: &str| lines_for(chip, &show, &engine, hash, true, PanelRole::House, 47);
        assert!(lines("").contains("No lights yet"));
        crate::hubs::test_light(one, "Ceiling", "Nursery", true);
        assert!(!lines("").contains(ROOM_ALL), "one light needs no button for all");
        crate::hubs::test_light(two, "Window", "Nursery", false);
        crate::hubs::test_light("00158D0001A2B3FF:1", "Hall", "Hallway", true);
        let said = lines("");
        assert!(said.contains("\tNursery\nB\troom_all\tAll lights\tbulb\t"), "{said}");
        assert!(said.contains("STATE:room_all:0"), "without a hub nobody knows: {said}");
        assert!(!said.contains('@') && !said.contains("Hall\t"), "{said}");
        let hash = said.lines().find_map(|l| l.strip_prefix("END:")).unwrap();
        assert!(lines(hash).starts_with("HB:1\n"));

        let tap = |id: &str| press(&show, &engine, id, &panel_identity(chip, ""), PanelRole::House, 47, Instant::now() + Duration::from_secs(2));
        assert!(tap(ROOM_ALL).0.starts_with("ERR:room_all:No building hub"));
        crate::hubs::test_hub();
        assert!(lines("").contains("STATE:room_all:1\nSTATE:l_00158d0001a2b3c4_1:1\nSTATE:l_00158d0001a2b3c4_2:0\n"));
        // Something is on: all off. Then all on, and one of them off again.
        assert_eq!(tap(ROOM_ALL), ("ACK:room_all\n".into(), Ok("Nursery: All lights off".into())));
        assert_eq!(crate::hubs::test_hub(), [format!("SET:{one}:off\n"), format!("SET:{two}:off\n")]);
        assert!(lines("").contains("STATE:room_all:0"));
        assert!(tap(ROOM_ALL).1.is_ok() && crate::hubs::test_hub().len() == 2);
        assert!(tap("l_00158d0001a2b3c4_1").1.is_ok());
        assert_eq!(crate::hubs::test_hub(), [format!("SET:{one}:off\n")]);
        assert!(lines("").contains("STATE:room_all:1\nSTATE:l_00158d0001a2b3c4_1:0\nSTATE:l_00158d0001a2b3c4_2:1\n"));
        // Nothing else is within its reach, but a message from the booth can still be closed.
        for id in ["@blackout", "@panic", "@house=100", "l_00158d0001a2b3ff_1"] {
            assert!(tap(id).0.starts_with("ERR:"), "{id}");
        }
        assert!(!engine.live().blackout && crate::hubs::test_hub().is_empty());
        assert_eq!(tap("@seen=1").0, "ACK:@seen\n");
        assert_eq!(label_for(chip, &show, PanelRole::House, 47, ROOM_ALL), "Nursery: All lights");
        crate::hubs::test_over();
    }

    #[test]
    fn a_building_hub_is_not_taken_for_a_panel() {
        let engine = Arc::new(
            Engine::start(OutputSelection::ArtNet { address: Ipv4Addr::LOCALHOST, universe: 0 }, Arc::new(Show::default()), None).unwrap(),
        );
        let osc = OscServer::start(&engine).unwrap();
        let shared = Mutex::new(Shared::default());
        let (mut device, path) = pseudo_terminal();
        let mut port = open(&path).unwrap();
        writeln!(device, "HELLO:houselights-hub:1:A1B2C3D4E5F6:main:Booth hub").unwrap();
        let ended = talk(&mut port, &path, "4-inch panel", &Arc::downgrade(&engine), &shared, &osc.recorder());
        assert_eq!(ended, Ended::Hub("HELLO:houselights-hub:1:A1B2C3D4E5F6:main:Booth hub".into()));
        // The board that does a hub's Wi-Fi is neither a panel nor a hub.
        assert_eq!(read_wifi_board("HELLO:houselights-hub-wifi:2:esp32:waits for the hub"), Some((2, false)));
        assert_eq!(read_wifi_board("HELLO:houselights-hub-wifi:2:esp32:on"), Some((2, true)));
        assert_eq!(read_wifi_board("wifi-half 1 waits for the hub"), Some((1, false)));
        assert_eq!(read_wifi_board("HELLO:houselights-hub:1:A1B2C3D4E5F6:main:Booth hub"), None);
        assert!(lock(&shared).connected.is_empty());
    }

    #[test]
    fn a_device_that_never_says_hello_is_left_alone() {
        let engine = Arc::new(
            Engine::start(OutputSelection::ArtNet { address: Ipv4Addr::LOCALHOST, universe: 0 }, Arc::new(Show::default()), None).unwrap(),
        );
        let osc = OscServer::start(&engine).unwrap();
        let shared = Mutex::new(Shared::default());
        let (mut device, path) = pseudo_terminal();
        let started = Instant::now();
        let ended = talk(&mut open(&path).unwrap(), &path, "2.8-inch panel", &Arc::downgrade(&engine), &shared, &osc.recorder());
        assert_eq!(ended, Ended::NotAPanel);
        assert!(started.elapsed() >= HELLO_TIMEOUT);
        // Not one byte was written to it.
        let mut waiting = 0;
        // SAFETY: FIONREAD on an open descriptor.
        unsafe { libc::ioctl(std::os::fd::AsRawFd::as_raw_fd(&device), libc::FIONREAD, &mut waiting) };
        assert_eq!(waiting, 0);
        let _ = device.flush();
    }
}

