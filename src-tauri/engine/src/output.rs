//! The `dmx-output` thread: owns the DMX interface, sends the newest frame, reconnects.

use std::io::ErrorKind;
use std::net::Ipv4Addr;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serialport::{ClearBuffer, SerialPort};

use crate::network::{self, Format, Sender};
use crate::open_dmx::{self, OpenDmx};
use crate::protocol::encode_dmx;
use crate::{Frames, ports};
#[cfg(test)]
use crate::Frame;

const RETRY_EVERY: Duration = Duration::from_secs(1);
/// If the render thread ever stopped, keep repeating the last frame this often.
const REPEAT_AFTER: Duration = Duration::from_millis(250);
/// How long the interface may refuse data before we treat it as gone.
const STUCK_AFTER: Duration = Duration::from_secs(1);
/// The interface is virtual serial: the Enttec spec calls the baud rate "a dummy value".
const BAUD: u32 = 115_200;

/// Which interface to use.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "camelCase")]
pub enum OutputSelection {
    /// The first recognised DMX interface.
    #[default]
    Auto,
    /// This port, whatever it is. Speaks the Enttec USB Pro format, like the DMXking.
    Port { path: String },
    /// A cable without a processor, see `open_dmx`. Never chosen automatically, because it looks
    /// just like any other serial cable.
    OpenDmx { path: String },
    ArtNet { address: Ipv4Addr, universe: u16 },
    /// Multicast without an address.
    Sacn { address: Option<Ipv4Addr>, universe: u16 },
}

/// The mirror deliberately cannot select a USB interface.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "camelCase")]
pub enum NetworkSelection {
    ArtNet { address: Ipv4Addr, universe: u16 },
    Sacn { address: Option<Ipv4Addr>, universe: u16 },
}

impl From<NetworkSelection> for OutputSelection {
    fn from(value: NetworkSelection) -> Self {
        match value {
            NetworkSelection::ArtNet { address, universe } => Self::ArtNet { address, universe },
            NetworkSelection::Sacn { address, universe } => Self::Sacn { address, universe },
        }
    }
}

/// Both choices in output.json. Older files contained just the primary selection.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(from = "SavedOutputs")]
pub struct OutputConfig {
    pub primary: OutputSelection,
    pub mirror: Option<NetworkSelection>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum SavedOutputs {
    Current { primary: OutputSelection, #[serde(default)] mirror: Option<NetworkSelection> },
    Legacy(OutputSelection),
}

impl From<SavedOutputs> for OutputConfig {
    fn from(value: SavedOutputs) -> Self {
        match value {
            SavedOutputs::Current { primary, mirror } => Self { primary, mirror },
            SavedOutputs::Legacy(primary) => Self { primary, mirror: None },
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MirrorStatus {
    pub selection: NetworkSelection,
    pub connection: Connection,
    pub frames_sent: u64,
    pub rate: f32,
    pub worst_gap_ms: f32,
}

/// Control operations may join a worker, but never hold the frame mailbox while doing so.
/// The render thread only accesses `outbox`, never this control mutex.
pub(crate) struct Mirror {
    pub outbox: Arc<Outbox>,
    control: Mutex<Option<(NetworkSelection, std::thread::JoinHandle<()>)>>,
}

impl Mirror {
    pub fn new() -> Self {
        Self { outbox: Outbox::new(OutputSelection::Auto), control: Mutex::new(None) }
    }

    pub fn select(&self, selection: Option<NetworkSelection>) -> std::io::Result<()> {
        self.select_with(selection, run)
    }

    fn select_with(&self, selection: Option<NetworkSelection>, worker: impl FnOnce(&Outbox) + Send + 'static) -> std::io::Result<()> {
        let mut control = self.control.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, thread)) = control.take() {
            self.outbox.shut_down();
            let _ = thread.join();
        }
        if let Some(selection) = selection {
            {
                let mut shared = self.outbox.lock();
                shared.shutdown = false;
                shared.stats.frames_sent = 0;
                shared.stats.rate = 0.0;
                shared.stats.worst_gap_ms = 0.0;
            }
            self.outbox.select(selection.clone().into());
            let outbox = self.outbox.clone();
            let thread = std::thread::Builder::new().name("dmx-mirror".into()).spawn(move || worker(&outbox))?;
            *control = Some((selection, thread));
        }
        Ok(())
    }

    pub fn status(&self) -> Option<MirrorStatus> {
        let control = self.control.lock().unwrap_or_else(|e| e.into_inner());
        control.as_ref().map(|(selection, _)| {
            let stats = self.outbox.stats();
            MirrorStatus { selection: selection.clone(), connection: stats.connection,
                frames_sent: stats.frames_sent, rate: stats.rate, worst_gap_ms: stats.worst_gap_ms }
        })
    }
}

impl Drop for Mirror {
    fn drop(&mut self) {
        let _ = self.select(None);
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum Connection {
    /// No interface found yet. Still looking.
    Searching,
    Connected { path: String, name: String },
    /// Found, but could not be opened or stopped working. Still retrying.
    Failed { path: String, reason: String },
}

#[derive(Clone, Debug)]
pub(crate) struct OutputStats {
    pub connection: Connection,
    pub frames_sent: u64,
    /// Frames per second over the last second.
    pub rate: f32,
    /// Longest wait between two frames in the last second.
    pub worst_gap_ms: f32,
}

struct Shared {
    frame: Option<Frames>,
    sequence: u64,
    selection: OutputSelection,
    /// Goes up whenever the selection is set, so a port is reopened.
    selection_id: u64,
    shutdown: bool,
    stats: OutputStats,
    /// The last connection line in the service log, so a retry every second does not repeat it.
    noted: String,
    /// This selection has been connected, so being without it now means something came loose.
    had: bool,
    lost_at: Option<Instant>,
}

impl Shared {
    fn connection_is(&mut self, connection: Connection) {
        note_connection(self, &connection);
        if matches!(connection, Connection::Connected { .. }) {
            (self.had, self.lost_at) = (true, None);
        } else if self.had && self.lost_at.is_none() {
            self.lost_at = Some(Instant::now());
        }
        self.stats.connection = connection;
    }
}

/// Where the render thread leaves frames. Locks are only held to copy data, never during I/O.
pub(crate) struct Outbox {
    shared: Mutex<Shared>,
    changed: Condvar,
}

impl Outbox {
    pub fn new(selection: OutputSelection) -> Arc<Self> {
        Arc::new(Self {
            shared: Mutex::new(Shared {
                frame: None,
                sequence: 0,
                selection,
                selection_id: 0,
                shutdown: false,
                stats: OutputStats {
                    connection: Connection::Searching,
                    frames_sent: 0,
                    rate: 0.0,
                    worst_gap_ms: 0.0,
                },
                noted: String::new(),
                had: false,
                lost_at: None,
            }),
            changed: Condvar::new(),
        })
    }

    fn lock(&self) -> MutexGuard<'_, Shared> {
        // A panic elsewhere must not stop the lights: plain data is still usable.
        self.shared.lock().unwrap_or_else(|e| e.into_inner())
    }

    #[cfg(test)]
    pub fn publish(&self, frame: &Frame) {
        let mut frames = Frames::default();
        frames.levels[0] = *frame;
        frames.active[0] = true;
        self.publish_all(&frames);
    }

    pub fn publish_all(&self, frame: &Frames) {
        let mut shared = self.lock();
        shared.frame = Some(*frame);
        shared.sequence += 1;
        self.changed.notify_all();
    }

    /// Everything that is sent goes to zero.
    pub fn go_dark(&self) {
        // Nothing sent yet since the start: the lights may be on in any universe.
        let last = self.lock().frame.unwrap_or(Frames { active: [true; crate::MAX_UNIVERSES], ..Frames::default() });
        self.publish_all(&Frames { levels: Frames::default().levels, ..last });
    }

    #[cfg(test)]
    pub fn published(&self) -> Option<Frames> {
        self.lock().frame
    }

    pub fn select(&self, selection: OutputSelection) {
        let mut shared = self.lock();
        shared.selection = selection;
        shared.selection_id += 1;
        // Whatever was wrong with the last one no longer matters.
        shared.stats.connection = Connection::Searching;
        (shared.had, shared.lost_at) = (false, None);
        self.changed.notify_all();
    }

    pub fn shut_down(&self) {
        self.lock().shutdown = true;
        self.changed.notify_all();
    }

    pub fn is_shut_down(&self) -> bool {
        self.lock().shutdown
    }

    pub fn selection(&self) -> OutputSelection {
        self.lock().selection.clone()
    }

    pub fn stats(&self) -> OutputStats {
        self.lock().stats.clone()
    }

    fn set_connection(&self, connection: Connection) {
        let mut shared = self.lock();
        if !matches!(connection, Connection::Connected { .. }) {
            shared.stats.rate = 0.0;
            shared.stats.worst_gap_ms = 0.0;
        }
        shared.connection_is(connection);
    }

    #[cfg(test)]
    pub fn pretend_lost(&self) {
        self.lock().lost_at = Instant::now().checked_sub(Duration::from_secs(2));
    }

    /// How long the lights have been without the interface they had. `None`: it is there, or never was since it was
    /// chosen or LightUsher started (a Mac with no interface is not in trouble).
    pub fn lost_for(&self) -> Option<Duration> {
        self.lock().lost_at.map(|at| at.elapsed())
    }
}

/// The DMX output's changes in the service log: sending, lost, why it fails. Looking again after a failure is not
/// news, so a port that keeps failing writes its reason once, not every second.
fn note_connection(shared: &mut Shared, connection: &Connection) {
    let line = match connection {
        Connection::Searching if shared.noted.starts_with("DMX: cannot") => return,
        Connection::Searching => "DMX: looking for the interface".to_owned(),
        Connection::Connected { path, name } => format!("DMX: sending to {name} ({path})"),
        Connection::Failed { path, reason } => format!("DMX: cannot use {path}: {reason}"),
    };
    if line != shared.noted {
        crate::journal::note(line.clone());
        shared.noted = line;
    }
}

/// Runs until shutdown. Restarts itself after a bug rather than leaving the lights unattended.
pub(crate) fn run(outbox: &Outbox) {
    run_with(outbox, open);
}

fn run_with(outbox: &Outbox, open: impl Fn(&OutputSelection) -> Result<Opened, Connection>) {
    while !outbox.is_shut_down() {
        if catch_unwind(AssertUnwindSafe(|| connect_and_send(outbox, &open))).is_err() {
            eprintln!("dmx-output: recovered from a panic");
            std::thread::sleep(RETRY_EVERY);
        }
    }
}

fn connect_and_send(outbox: &Outbox, open: &impl Fn(&OutputSelection) -> Result<Opened, Connection>) {
    let (selection, selection_id) = {
        let shared = outbox.lock();
        (shared.selection.clone(), shared.selection_id)
    };
    match open(&selection) {
        Ok((mut link, path, name)) => {
            let connected = Connection::Connected { path: path.clone(), name };
            // On the network, only sending shows whether a problem is over.
            let problem = matches!(outbox.stats().connection, Connection::Failed { path: p, .. } if p == path);
            if !(problem && matches!(link, Link::Network(_))) {
                outbox.set_connection(connected.clone());
            }
            let result = send_frames(outbox, &mut link, connected, selection_id);
            link.discard_unsent();
            match result {
                Ok(()) => return,
                Err(e) => outbox.set_connection(Connection::Failed { path, reason: explain(&e.to_string()) }),
            }
        }
        Err(connection) => outbox.set_connection(connection),
    }
    // Wait before retrying, unless the user picks another port meanwhile.
    let _unused = outbox
        .changed
        .wait_timeout_while(outbox.lock(), RETRY_EVERY, |s| {
            !s.shutdown && s.selection_id == selection_id
        });
}

/// An open DMX interface.
enum Link {
    Pro(Box<dyn SerialPort>),
    OpenDmx(OpenDmx<Box<dyn SerialPort>>),
    Network(Sender),
    #[cfg(test)]
    Fake(std::sync::mpsc::Sender<Frame>),
}

impl Link {
    /// Returns once the next frame can go out, so that it can be picked as late as possible.
    fn wait(&mut self) -> std::io::Result<()> {
        match self {
            Self::OpenDmx(cable) => cable.wait(),
            Self::Pro(_) | Self::Network(_) => Ok(()),
            #[cfg(test)]
            Self::Fake(_) => Ok(()),
        }
    }

    fn send(&mut self, frames: &Frames) -> std::io::Result<()> {
        let frame = &frames.levels[0];
        match self {
            Self::Pro(port) => write_all(port.as_mut(), &encode_dmx(frame)),
            Self::OpenDmx(cable) => cable.send(frame),
            Self::Network(sender) => sender.send_all(frames),
            #[cfg(test)]
            Self::Fake(sender) => sender.send(*frame).map_err(std::io::Error::other),
        }
    }

    /// Closing a port waits for unsent bytes, so drop them first.
    fn discard_unsent(&self) {
        match self {
            Self::Pro(port) => drop(port.clear(ClearBuffer::Output)),
            Self::OpenDmx(cable) => drop(cable.wire.clear(ClearBuffer::Output)),
            Self::Network(_) => {}
            #[cfg(test)]
            Self::Fake(_) => {}
        }
    }
}

type Opened = (Link, String, String);

fn open(selection: &OutputSelection) -> Result<Opened, Connection> {
    match selection {
        OutputSelection::Auto | OutputSelection::Port { .. } => open_pro(selection),
        OutputSelection::OpenDmx { path } => match open_dmx::open(path) {
            Ok(cable) => Ok((Link::OpenDmx(cable), path.clone(), "Open DMX cable".into())),
            Err(e) => Err(Connection::Failed { path: path.clone(), reason: explain(&e.to_string()) }),
        },
        OutputSelection::ArtNet { address, universe } => {
            open_network(Format::ArtNet, Some(*address), *universe, network::ART_NET_UNIVERSES)
        }
        OutputSelection::Sacn { address, universe } => {
            open_network(Format::Sacn, *address, *universe, network::SACN_UNIVERSES)
        }
    }
}

fn open_network(
    format: Format,
    address: Option<Ipv4Addr>,
    universe: u16,
    allowed: std::ops::RangeInclusive<u16>,
) -> Result<Opened, Connection> {
    let path = address.map_or_else(|| "multicast".into(), |a| a.to_string());
    let name = match format {
        Format::ArtNet => format!("Art-Net universe {universe}"),
        Format::Sacn => format!("sACN universe {universe}"),
    };
    let failed = |reason| Connection::Failed { path: path.clone(), reason };
    if !allowed.contains(&universe) {
        return Err(failed(format!("The universe must be from {} to {}", allowed.start(), allowed.end())));
    }
    match Sender::new(format, address, universe) {
        Ok(sender) => Ok((Link::Network(sender), path, name)),
        Err(e) => Err(failed(explain(&e.to_string()))),
    }
}

fn open_pro(selection: &OutputSelection) -> Result<Opened, Connection> {
    let candidates: Vec<(String, String)> = match selection {
        OutputSelection::Port { path } => {
            let known = ports::list().unwrap_or_default().into_iter().find(|p| p.path == *path);
            vec![(path.clone(), known.map_or_else(|| path.clone(), |p| p.name))]
        }
        _ => ports::list()
            .unwrap_or_default()
            .into_iter()
            .filter(|p| p.recognised)
            .map(|p| (p.path, p.name))
            .collect(),
    };
    let mut failure = Connection::Searching;
    for (path, name) in candidates {
        // Pseudo-terminals (the simulated interface) reject any baud rate; 0 leaves it alone.
        let baud = if path.starts_with("/dev/ttys") { 0 } else { BAUD };
        match serialport::new(&path, baud).timeout(Duration::from_millis(100)).open() {
            Ok(port) => return Ok((Link::Pro(port), path, name)),
            Err(e) => failure = Connection::Failed { path, reason: explain(&e.to_string()) },
        }
    }
    Err(failure)
}

fn explain(error: &str) -> String {
    let text = error.to_lowercase();
    if text.contains("busy") {
        "Another app is using the interface. Quit it (the other lighting app?) and LightUsher will connect.".into()
    } else if text.contains("host is down") {
        "The DMX box does not answer. Check its address, its power and the network cable.".into()
    } else if text.contains("no route to host") || text.contains("unreachable") {
        "The DMX box cannot be reached. Check the network cable, and allow LightUsher under System Settings > Privacy & Security > Local Network.".into()
    } else {
        error.into()
    }
}

/// Sends frames until the selection changes or shutdown (`Ok`), or the port fails (`Err`).
fn send_frames(outbox: &Outbox, link: &mut Link, connected: Connection, selection_id: u64) -> std::io::Result<()> {
    let mut sent_sequence = None;
    let mut last_sent: Option<Instant> = None;
    let mut window = (Instant::now(), 0u32, Duration::ZERO);
    loop {
        link.wait()?;
        let frame = {
            let waiting = |s: &mut Shared| {
                !s.shutdown
                    && s.selection_id == selection_id
                    && (s.frame.is_none() || sent_sequence == Some(s.sequence))
            };
            let (shared, _) = outbox
                .changed
                .wait_timeout_while(outbox.lock(), REPEAT_AFTER, waiting)
                .unwrap_or_else(|e| e.into_inner());
            if shared.shutdown || shared.selection_id != selection_id {
                return Ok(());
            }
            sent_sequence = Some(shared.sequence);
            shared.frame
        };
        // Until something sets a level there is nothing to send, and the interface keeps
        // whatever look it already had.
        let Some(frame) = frame else { continue };

        link.send(&frame)?;

        let now = Instant::now();
        match last_sent.replace(now) {
            Some(last) => window.2 = window.2.max(now - last),
            None => window.0 = now,
        }
        window.1 += 1;
        let elapsed = now - window.0;
        let mut shared = outbox.lock();
        if shared.stats.connection != connected {
            shared.connection_is(connected.clone());
        }
        shared.stats.frames_sent += 1;
        // A first estimate from the second frame on: otherwise the window says "No frames lately" for the first second
        // after the first press, and after the cable was out, while frames are going out.
        if shared.stats.rate == 0.0 && window.1 > 1 && !elapsed.is_zero() {
            shared.stats.rate = (window.1 - 1) as f32 / elapsed.as_secs_f32();
        }
        if elapsed >= Duration::from_secs(1) {
            shared.stats.rate = window.1 as f32 / elapsed.as_secs_f32();
            shared.stats.worst_gap_ms = window.2.as_secs_f32() * 1000.0;
            window = (now, 0, Duration::ZERO);
        }
    }
}

/// Writes one whole message. A short stall continues the same message, because abandoning it
/// half way would make the interface misread the next one.
pub(crate) fn write_all(port: &mut dyn SerialPort, mut bytes: &[u8]) -> std::io::Result<()> {
    let started = Instant::now();
    while !bytes.is_empty() {
        match port.write(bytes) {
            Ok(0) => return Err(ErrorKind::WriteZero.into()),
            Ok(n) => bytes = &bytes[n..],
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(e) if e.kind() == ErrorKind::TimedOut && started.elapsed() < STUCK_AFTER => {}
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::{Receiver, channel};

    fn selection() -> NetworkSelection {
        NetworkSelection::ArtNet { address: Ipv4Addr::LOCALHOST, universe: 0 }
    }

    fn simulated(output: &Mirror) -> Receiver<Frame> {
        let (tx, rx) = channel();
        output.select_with(Some(selection()), move |outbox| {
            run_with(outbox, |_| Ok((Link::Fake(tx.clone()), "test".into(), "simulated".into())))
        }).unwrap();
        rx
    }

    #[test]
    fn both_outputs_hold_at_start_then_send_the_same_whole_frame() {
        let primary = Mirror::new();
        let mirror = Mirror::new();
        let first = simulated(&primary);
        let second = simulated(&mirror);
        assert!(first.recv_timeout(Duration::from_millis(300)).is_err());
        assert!(second.try_recv().is_err());
        let frame = std::array::from_fn(|i| (i % 256) as u8);
        primary.outbox.publish(&frame);
        mirror.outbox.publish(&frame);
        assert_eq!(first.recv_timeout(Duration::from_secs(1)).unwrap(), frame);
        assert_eq!(second.recv_timeout(Duration::from_secs(1)).unwrap(), frame);
        assert_eq!(first.recv_timeout(Duration::from_secs(1)).unwrap(), frame);
        assert_eq!(second.recv_timeout(Duration::from_secs(1)).unwrap(), frame);
        // A rate as soon as two are counted: until then the window says that no frames go out.
        for output in [&primary, &mirror] {
            let status = std::iter::repeat_with(|| output.status().unwrap()).take(1000).find(|s| {
                std::thread::sleep(Duration::from_millis(1));
                s.frames_sent >= 2
            });
            let status = status.expect("two frames were received, so two are counted");
            assert!(status.frames_sent > 2 || status.rate > 0.0, "{status:?}");
        }
    }

    #[test]
    fn an_interface_is_lost_only_after_it_was_there() {
        let outbox = Outbox::new(OutputSelection::Auto);
        let failed = || Connection::Failed { path: "test".into(), reason: "unplugged".into() };
        let connected = || Connection::Connected { path: "test".into(), name: "test".into() };
        outbox.set_connection(Connection::Searching);
        outbox.set_connection(failed());
        assert_eq!(outbox.lost_for(), None, "never there");
        outbox.set_connection(connected());
        assert_eq!(outbox.lost_for(), None);
        outbox.set_connection(failed());
        std::thread::sleep(Duration::from_millis(5));
        // Retrying does not start the time again.
        outbox.set_connection(Connection::Searching);
        outbox.set_connection(failed());
        assert!(outbox.lost_for().unwrap() >= Duration::from_millis(5));
        outbox.set_connection(connected());
        assert_eq!(outbox.lost_for(), None);
        outbox.set_connection(failed());
        outbox.select(OutputSelection::Auto);
        outbox.set_connection(Connection::Searching);
        assert_eq!(outbox.lost_for(), None, "chosen anew");
    }

    #[test]
    fn a_blocked_then_failed_open_does_not_delay_the_other_output() {
        // Test both directions. The gate deterministically keeps one worker inside open.
        for failed_is_mirror in [true, false] {
            let primary = Mirror::new();
            let mirror = Mirror::new();
            let (working, failed) = if failed_is_mirror { (&primary, &mirror) } else { (&mirror, &primary) };
            let received = simulated(working);
            let (entered_tx, entered) = channel();
            let (release, gate) = channel();
            let (failed_tx, failed_rx) = channel();
            failed.select_with(Some(selection()), move |outbox| {
                run_with(outbox, |_| {
                    let _ = entered_tx.send(());
                    // Bounded even if an assertion in the caller fails.
                    let _ = gate.recv_timeout(Duration::from_secs(2));
                    let _ = failed_tx.send(());
                    Err(Connection::Failed { path: "test".into(), reason: "simulated failure".into() })
                });
            }).unwrap();
            entered.recv_timeout(Duration::from_secs(1)).unwrap();
            for value in 1..=3 {
                let frame = [value; 512];
                primary.outbox.publish(&frame);
                mirror.outbox.publish(&frame);
                assert_eq!(received.recv_timeout(Duration::from_millis(200)).unwrap(), frame);
            }
            release.send(()).unwrap();
            failed_rx.recv_timeout(Duration::from_secs(1)).unwrap();
            working.outbox.publish(&[9; 512]);
            assert_eq!(received.recv_timeout(Duration::from_millis(200)).unwrap(), [9; 512]);
            assert_eq!(failed.outbox.stats().frames_sent, 0);
        }
    }

    #[test]
    fn turning_off_joins_the_worker_and_reenabling_sends_the_latest_look() {
        let mirror = Mirror::new();
        let received = simulated(&mirror);
        mirror.outbox.publish(&[17; 512]);
        assert_eq!(received.recv_timeout(Duration::from_secs(1)).unwrap(), [17; 512]);
        mirror.select(None).unwrap();
        assert!(mirror.status().is_none());
        assert!(mirror.outbox.is_shut_down());
        while received.try_recv().is_ok() {}
        mirror.outbox.publish(&[42; 512]);
        assert_eq!(received.recv_timeout(Duration::from_millis(300)), Err(std::sync::mpsc::RecvTimeoutError::Disconnected));
        let received = simulated(&mirror);
        assert_eq!(received.recv_timeout(Duration::from_secs(1)).unwrap(), [42; 512]);
    }

    #[test]
    fn saved_outputs_accept_the_old_format_and_round_trip_the_mirror() {
        for old in [r#"{"mode":"auto"}"#, r#"{"mode":"port","path":"test"}"#,
            r#"{"mode":"openDmx","path":"test"}"#,
            r#"{"mode":"artNet","address":"127.0.0.1","universe":0}"#,
            r#"{"mode":"sacn","address":null,"universe":1}"#] {
            let config: OutputConfig = serde_json::from_str(old).unwrap();
            assert_eq!(config.primary, serde_json::from_str::<OutputSelection>(old).unwrap());
            assert_eq!(config.mirror, None);
            let config = OutputConfig { mirror: Some(selection()), ..config };
            assert_eq!(serde_json::from_str::<OutputConfig>(&serde_json::to_string(&config).unwrap()).unwrap(), config);
        }
        assert!(serde_json::from_str::<OutputConfig>(r#"{"primary":{"mode":"auto"},"mirror":{"mode":"port","path":"test"}}"#).is_err());
    }
}
