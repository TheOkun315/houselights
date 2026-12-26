//! One bounded HTTP request per connection. No keep-alive or transfer encodings.
//!
//! A request is read in full (headers and body) on the accepting thread, a little at a time and without ever waiting,
//! before a worker takes it. So a phone that stops halfway through sending holds up nothing but its own connection:
//! the workers only ever answer requests that have completely arrived.
use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpStream};
use std::sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}};
use std::time::{Duration, Instant};

pub(super) const DEADLINE: Duration = Duration::from_secs(5);
const IO_TIMEOUT: Duration = Duration::from_secs(2);
const HEADER_LIMIT: usize = 8192;
/// Phones and panels send their headers at once: a connection still sending them after this is dropped.
const HEADER_TIME: Duration = Duration::from_millis(1500);
/// A phone's press read later than this after it arrived is not acted on, and one the engine reaches after
/// `PHONE_DONE_BY` is dropped there: the phone gives up after 3 s, and acting later would change the lights after it
/// said "did not answer".
pub(super) const ACT_WITHIN: Duration = Duration::from_secs(1);
pub(super) const PHONE_DONE_BY: Duration = Duration::from_millis(2000);
/// The same for a panel, which gives up after 900 ms; its answer also waits 60 ms to show the new scene lit.
pub(super) const PANEL_ACT_WITHIN: Duration = Duration::from_millis(550);
pub(super) const PANEL_DONE_BY: Duration = crate::panel::PRESS_DONE_BY;
/// Connections one device may have open or waiting at once, so one device cannot hold every worker.
pub(super) const PER_DEVICE: usize = 3;
/// What a refused connection may still have sent is read and dropped, up to this much, so the refusal is not lost to
/// a reset.
const DRAIN_LIMIT: u64 = 4096;

/// Tests only: on this listening port, every connection counts as a device of its own, so one Mac can act like many
/// phones (macOS has only 127.0.0.1, and the server tells devices apart by address).
#[cfg(test)]
pub(super) static SEPARATE_DEVICES_ON: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(0);

/// The device a connection comes from, for the per-device limit.
pub(super) fn device(stream: &TcpStream, peer: SocketAddr) -> IpAddr {
    #[cfg(test)]
    if stream.local_addr().is_ok_and(|a| a.port() == SEPARATE_DEVICES_ON.load(Ordering::Relaxed)) {
        return IpAddr::V4(std::net::Ipv4Addr::from(0x0A00_0000 | u32::from(peer.port())));
    }
    #[cfg(not(test))]
    let _ = stream;
    peer.ip()
}

/// Open connections per device. Each connection counts itself in, and out when it is dropped.
pub(super) type Open = Arc<Mutex<HashMap<IpAddr, usize>>>;

struct Slot {
    open: Open,
    from: IpAddr,
}

impl Drop for Slot {
    fn drop(&mut self) {
        let mut open = self.open.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(count) = open.get_mut(&self.from) {
            *count -= 1;
            if *count == 0 {
                open.remove(&self.from);
            }
        }
    }
}

pub(super) struct Connection {
    stream: TcpStream,
    accepted: Instant,
    deadline: Instant,
    active: Arc<AtomicBool>,
    _slot: Option<Slot>,
    /// What has arrived so far.
    bytes: Vec<u8>,
    /// The request line and headers, once they are all in.
    head: Option<Head>,
    /// When the last bytes arrived.
    heard: Instant,
}

struct Head {
    method: Method,
    url: String,
    pin: Option<String>,
    length: usize,
    /// Where the body starts in `bytes`.
    end: usize,
}

/// How a connection's request is coming along.
pub(super) enum Step {
    /// Still arriving.
    Waiting,
    /// All in: hand it to a worker.
    Ready,
    /// Answered with an error, too slow, or gone: drop it.
    Gone,
}

impl Connection {
    /// `open` counts this connection against its device; `None` when it was already refused as busy.
    pub(super) fn new(stream: TcpStream, active: Arc<AtomicBool>, open: Option<&Open>) -> io::Result<Self> {
        // The request is gathered without waiting (see `gather`); answers are written blocking, with a timeout.
        stream.set_nonblocking(true)?;
        stream.set_write_timeout(Some(IO_TIMEOUT))?;
        let slot = match (open, stream.peer_addr()) {
            (Some(open), Ok(peer)) => {
                let from = device(&stream, peer);
                *open.lock().unwrap_or_else(|e| e.into_inner()).entry(from).or_default() += 1;
                Some(Slot { open: open.clone(), from })
            }
            _ => None,
        };
        let now = Instant::now();
        Ok(Self { stream, accepted: now, deadline: now + DEADLINE, active, _slot: slot, bytes: Vec::new(), head: None, heard: now })
    }

    pub(super) fn socket(&self) -> std::os::fd::RawFd {
        std::os::fd::AsRawFd::as_raw_fd(&self.stream)
    }

    /// How long ago it connected.
    pub(super) fn age(&self) -> Duration {
        self.accepted.elapsed()
    }

    /// Reads whatever has arrived, never waiting for more. Ready once the headers and the whole body are in. Headers
    /// must be complete within `HEADER_TIME`, the body within `DEADLINE`, with no pause longer than `IO_TIMEOUT`.
    pub(super) fn gather(&mut self) -> Step {
        if !self.active.load(Ordering::Relaxed) {
            return Step::Gone;
        }
        let most = HEADER_LIMIT + super::BODY_LIMIT as usize;
        let mut chunk = [0u8; 1024];
        let mut closed = false;
        while self.bytes.len() < most {
            let room = (most - self.bytes.len()).min(chunk.len());
            match self.stream.read(&mut chunk[..room]) {
                Ok(0) => {
                    closed = true;
                    break;
                }
                Ok(n) => {
                    self.bytes.extend_from_slice(&chunk[..n]);
                    self.heard = Instant::now();
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(_) => return Step::Gone,
            }
        }
        if self.head.is_none() {
            let end = self.bytes.windows(4).position(|w| w == b"\r\n\r\n").map(|at| at + 4);
            match end {
                Some(end) if end <= HEADER_LIMIT => match parse(&self.bytes[..end]) {
                    Ok((method, url, pin, length)) => self.head = Some(Head { method, url, pin, length, end }),
                    Err(status) => {
                        self.refuse(Response::from_string("Invalid request").with_status_code(status));
                        return Step::Gone;
                    }
                },
                _ if self.bytes.len() >= HEADER_LIMIT => {
                    self.refuse(Response::from_string("Headers too large").with_status_code(431));
                    return Step::Gone;
                }
                _ if closed || self.accepted.elapsed() > HEADER_TIME => return Step::Gone,
                _ => return Step::Waiting,
            }
        }
        let Some(head) = &self.head else { return Step::Gone };
        if self.bytes.len() - head.end >= head.length {
            // Answers are written blocking, with timeouts.
            return if self.stream.set_nonblocking(false).is_ok() { Step::Ready } else { Step::Gone };
        }
        let now = Instant::now();
        if closed || now >= self.deadline || now.duration_since(self.heard) > IO_TIMEOUT {
            return Step::Gone;
        }
        Step::Waiting
    }

    /// Answers at once with an error. Runs on the accepting thread, so it allows the write only a moment.
    fn refuse(&mut self, response: Response) {
        if self.stream.set_nonblocking(false).is_ok() {
            self.deadline = Instant::now() + Duration::from_millis(200);
            let _ = self.send(response);
        }
    }

    fn remaining(&self) -> io::Result<Duration> {
        if !self.active.load(Ordering::Relaxed) {
            return Err(io::Error::new(io::ErrorKind::Interrupted, "remote stopped"));
        }
        self.deadline.checked_duration_since(Instant::now()).filter(|d| !d.is_zero())
            .map(|d| d.min(IO_TIMEOUT))
            .ok_or_else(|| io::Error::new(io::ErrorKind::TimedOut, "request deadline"))
    }

    /// Refuses the connection at once. Runs on the accept thread, so it never waits: it drops only what the client has
    /// already sent, then answers.
    pub(super) fn busy(mut self) {
        if self.stream.set_nonblocking(true).is_ok() {
            let mut sink = [0u8; 512];
            let mut left = HEADER_LIMIT + DRAIN_LIMIT as usize;
            while left > 0 {
                match self.stream.read(&mut sink[..left.min(512)]) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => left -= n,
                }
            }
            let _ = self.stream.set_nonblocking(false);
        }
        // A refusal may not hold up the accepting thread: a short answer, or none.
        self.deadline = Instant::now() + Duration::from_millis(50);
        let _ = self.send(Response::from_string("Busy, try again").with_status_code(503));
    }

    fn send(&mut self, response: Response) -> io::Result<()> {
        let reason = match response.status {
            200 => "OK", 400 => "Bad Request", 401 => "Unauthorized", 403 => "Forbidden",
            404 => "Not Found", 411 => "Length Required", 413 => "Content Too Large",
            417 => "Expectation Failed", 429 => "Too Many Requests", 431 => "Request Header Fields Too Large",
            503 => "Service Unavailable", _ => "Error",
        };
        let mut bytes = format!("HTTP/1.1 {} {reason}\r\nContent-Length: {}\r\nConnection: close\r\n", response.status, response.body.len()).into_bytes();
        for (name, value) in response.headers {
            bytes.extend_from_slice(format!("{name}: {value}\r\n").as_bytes());
        }
        bytes.extend_from_slice(b"\r\n");
        bytes.extend_from_slice(&response.body);
        let mut rest = bytes.as_slice();
        while !rest.is_empty() {
            self.stream.set_write_timeout(Some(self.remaining()?))?;
            match self.stream.write(rest) {
                Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
                Ok(n) => rest = &rest[n..],
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }

    /// The gathered request, once `gather` said it is ready.
    pub(super) fn request(mut self) -> io::Result<Request> {
        let head = self.head.take().ok_or(io::ErrorKind::InvalidData)?;
        let body = self.bytes.get(head.end..head.end + head.length).ok_or(io::ErrorKind::InvalidData)?.to_vec();
        Ok(Request { connection: self, method: head.method, url: head.url, pin: head.pin, body: io::Cursor::new(body) })
    }
}

#[derive(Clone)]
pub(super) enum Method { Get, Post, Other }
pub(super) type Header = (String, String);
pub(super) struct Response { status: u16, headers: Vec<Header>, body: Vec<u8> }
impl Response {
    pub(super) fn from_string(body: impl Into<String>) -> Self { Self { status: 200, headers: vec![], body: body.into().into_bytes() } }
    /// A picture or other bytes.
    pub(super) fn from_data(body: &[u8]) -> Self { Self { status: 200, headers: vec![], body: body.to_vec() } }
    pub(super) fn with_status_code(mut self, status: u16) -> Self { self.status = status; self }
    pub(super) fn with_header(mut self, header: Header) -> Self { self.headers.push(header); self }
}

pub(super) struct Request {
    connection: Connection,
    method: Method,
    url: String,
    pub(super) pin: Option<String>,
    body: io::Cursor<Vec<u8>>,
}
impl Request {
    pub(super) fn remote_addr(&self) -> Option<SocketAddr> { self.connection.stream.peer_addr().ok() }
    pub(super) fn url(&self) -> &str { &self.url }
    pub(super) fn method(&self) -> &Method { &self.method }
    pub(super) fn as_reader(&mut self) -> &mut Self { self }
    /// When the request arrived at HouseLights.
    pub(super) fn accepted(&self) -> Instant { self.connection.accepted }
    pub(super) fn respond(mut self, response: Response) -> io::Result<()> {
        self.connection.send(response)
    }
}
impl Read for Request {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        // The whole body is already here; only a request past its deadline is refused.
        self.connection.remaining()?;
        self.body.read(bytes)
    }
}

fn token(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
}

fn parse(bytes: &[u8]) -> Result<(Method, String, Option<String>, usize), u16> {
    let text = std::str::from_utf8(bytes).map_err(|_| 400u16)?;
    let mut lines = text.split("\r\n");
    let parts: Vec<_> = lines.next().ok_or(400u16)?.split(' ').collect();
    if parts.len() != 3 || !token(parts[0]) || !parts[1].starts_with('/')
        || parts[1].bytes().any(|b| b.is_ascii_control()) || !matches!(parts[2], "HTTP/1.1" | "HTTP/1.0") {
        return Err(400);
    }
    let method = match parts[0] { "GET" => Method::Get, "POST" => Method::Post, _ => Method::Other };
    let mut pin = None;
    let mut length = None;
    for line in lines.take_while(|line| !line.is_empty()) {
        let (name, value) = line.split_once(':').ok_or(400u16)?;
        if !token(name) || value.bytes().any(|b| b.is_ascii_control() && b != b'\t') { return Err(400); }
        let value = value.trim_matches([' ', '\t']);
        if name.eq_ignore_ascii_case("transfer-encoding") { return Err(400); }
        // Our phone and panel clients never use the interim 100 response.
        if name.eq_ignore_ascii_case("expect") { return Err(417); }
        if name.eq_ignore_ascii_case("content-length") {
            if length.is_some() || value.is_empty() || !value.bytes().all(|b| b.is_ascii_digit()) { return Err(400); }
            length = Some(value.parse::<usize>().map_err(|_| 400u16)?);
        }
        if name.eq_ignore_ascii_case("x-pin") {
            if pin.is_some() { return Err(400); }
            pin = Some(value.to_owned());
        }
    }
    if matches!(method, Method::Post) && length.is_none() { return Err(411); }
    let length = length.unwrap_or(0);
    let cap = if parts[1].split('?').next() == Some("/api/panel/press") { 100 } else { super::BODY_LIMIT as usize };
    if length > cap { return Err(413); }
    Ok((method, parts[1].to_owned(), pin, length))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_only_unambiguous_bounded_framing() {
        let (_, path, pin, length) = parse(b"POST /api/do?q=1 HTTP/1.1\r\nx-pin: 2468\r\nContent-Length: 3\r\n\r\n").unwrap();
        assert_eq!((path.as_str(), pin.as_deref(), length), ("/api/do?q=1", Some("2468"), 3));
        for (headers, status) in [
            ("Content-Length: 1\r\nContent-Length: 1", 400),
            ("Content-Length: -1", 400),
            ("Transfer-Encoding: chunked", 400),
            ("Expect: 100-continue", 417),
            ("Host: test", 411),
            ("Content-Length: 4097", 413),
            ("X-PIN: 1\r\nX-PIN: 2\r\nContent-Length: 0", 400),
            ("Bad Header: value", 400),
        ] {
            let raw = format!("POST /api/do HTTP/1.1\r\n{headers}\r\n\r\n");
            assert_eq!(parse(raw.as_bytes()).err(), Some(status), "{headers}");
        }
        assert_eq!(parse(b"POST /api/panel/press HTTP/1.1\r\nContent-Length: 101\r\n\r\n").err(), Some(413));
    }
}
