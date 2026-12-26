//! The little HTTP this needs: short questions, and one answer that keeps coming.

use std::io::{ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

use serde_json::Value;

/// The most one answer, or one message of the long one, may hold. A long presentation is some hundred kilobytes.
const MOST: usize = 16 << 20;
const MOST_HEAD: usize = 64 << 10;
const CONNECT: Duration = Duration::from_secs(2);

#[derive(Clone, Debug, PartialEq)]
pub struct Address {
    /// As typed, for the Host line: an address or a computer's name.
    pub host: String,
    pub at: SocketAddr,
}

#[derive(Debug, PartialEq)]
pub enum Failure {
    /// No way there at all: another network, or macOS keeps HouseLights off this one.
    Unreachable,
    /// Nothing there, or it stopped answering.
    NoAnswer(String),
    /// It answered, but not with what was asked for: the status, and what it said.
    Refused(u16, String),
    /// It said something this cannot read.
    Unreadable(String),
}

/// Where a name or address leads, the older kind of address first: ProPresenter's network answers on it everywhere.
/// Waits on the network's name service, so only ever called on a thread of its own.
pub fn addresses(host: &str, port: u16) -> Vec<Address> {
    let mut found: Vec<SocketAddr> = (host, port).to_socket_addrs().map(Iterator::collect).unwrap_or_default();
    found.sort_by_key(|a| !a.is_ipv4());
    found.dedup();
    found.into_iter().map(|at| Address { host: host.to_owned(), at }).collect()
}

/// Asks for `/v1/status/slide` and the like, and reads the whole answer.
pub fn get(address: &Address, path: &str, within: Duration) -> Result<Value, Failure> {
    let until = Instant::now() + within;
    let mut answer = send(address, "GET", path, None, within)?;
    let mut text = Vec::new();
    while answer.read(&mut text, until.saturating_duration_since(Instant::now()))? {
        if text.len() > MOST {
            return Err(Failure::Unreadable("The answer is too long".into()));
        }
        if Instant::now() >= until {
            return Err(Failure::NoAnswer("It took too long".into()));
        }
    }
    if answer.status == 204 {
        return Ok(Value::Null);
    }
    if answer.status != 200 {
        return Err(Failure::Refused(answer.status, String::from_utf8_lossy(&text).into_owned()));
    }
    serde_json::from_slice(&text).map_err(|e| Failure::Unreadable(e.to_string()))
}

/// Asks for something, and reads the answer's first lines.
pub fn send(address: &Address, method: &str, path: &str, body: Option<&str>, within: Duration) -> Result<Answer, Failure> {
    let no_answer = |e: std::io::Error| Failure::NoAnswer(e.to_string());
    let until = Instant::now() + within;
    let mut stream = TcpStream::connect_timeout(&address.at, within.min(CONNECT)).map_err(not_connected)?;
    let _ = stream.set_nodelay(true);
    stream.set_write_timeout(Some(CONNECT)).map_err(no_answer)?;
    let body = body.unwrap_or_default();
    let host = if address.host.contains(':') { format!("[{}]", address.host) } else { address.host.clone() };
    let mut request = format!("{method} {path} HTTP/1.1\r\nHost: {host}:{}\r\nAccept: application/json\r\nConnection: close\r\n", address.at.port());
    if !body.is_empty() {
        request.push_str(&format!("Content-Type: application/json\r\nContent-Length: {}\r\n", body.len()));
    }
    request.push_str("\r\n");
    request.push_str(body);
    stream.write_all(request.as_bytes()).map_err(no_answer)?;

    let mut answer = Answer { stream, status: 0, raw: Vec::new(), framing: Framing::ToEnd };
    loop {
        if let Some(end) = answer.raw.windows(4).position(|w| w == b"\r\n\r\n") {
            let head = String::from_utf8_lossy(&answer.raw[..end]).into_owned();
            answer.raw.drain(..end + 4);
            (answer.status, answer.framing) = read_head(&head).ok_or_else(|| Failure::Unreadable("Not an HTTP answer".into()))?;
            return Ok(answer);
        }
        if answer.raw.len() > MOST_HEAD {
            return Err(Failure::Unreadable("Not an HTTP answer".into()));
        }
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(Failure::NoAnswer("It took too long".into()));
        }
        if answer.fill(left)? == Some(0) {
            return Err(Failure::NoAnswer("The connection closed".into()));
        }
    }
}

fn not_connected(e: std::io::Error) -> Failure {
    match e.kind() {
        ErrorKind::HostUnreachable | ErrorKind::NetworkUnreachable => Failure::Unreachable,
        _ => Failure::NoAnswer(e.to_string()),
    }
}

/// An answer, read bit by bit.
pub struct Answer {
    stream: TcpStream,
    pub status: u16,
    /// Received, not taken apart yet.
    raw: Vec<u8>,
    framing: Framing,
}

impl Answer {
    /// Adds what has come to `text`, waiting up to `wait` for something. False once the answer is complete.
    pub fn read(&mut self, text: &mut Vec<u8>, wait: Duration) -> Result<bool, Failure> {
        if self.framing.take(&mut self.raw, text).map_err(Failure::Unreadable)? {
            return Ok(false);
        }
        match self.fill(wait)? {
            // Closed: complete only if nothing said how long it would be.
            Some(0) if matches!(self.framing, Framing::ToEnd) => Ok(false),
            Some(0) => Err(Failure::NoAnswer("The connection closed".into())),
            _ => Ok(!self.framing.take(&mut self.raw, text).map_err(Failure::Unreadable)?),
        }
    }

    /// Bytes received: none for a closed connection, `None` when nothing came in time.
    fn fill(&mut self, wait: Duration) -> Result<Option<usize>, Failure> {
        let mut buffer = [0; 16 << 10];
        // A wait of nothing would mean for ever.
        let _ = self.stream.set_read_timeout(Some(wait.max(Duration::from_millis(1))));
        match self.stream.read(&mut buffer) {
            Ok(n) => {
                self.raw.extend_from_slice(&buffer[..n]);
                Ok(Some(n))
            }
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted) => Ok(None),
            Err(e) => Err(Failure::NoAnswer(e.to_string())),
        }
    }
}

/// How the end of an answer is known.
#[derive(Debug, PartialEq)]
enum Framing {
    /// In pieces, each after its size: bytes left of the piece being read, and whether its closing line is due.
    Pieces { left: usize, closing: bool },
    Length(usize),
    /// Until the connection closes.
    ToEnd,
}

impl Framing {
    /// Moves the answer's own bytes from `raw` to `text`. True once it is complete.
    fn take(&mut self, raw: &mut Vec<u8>, text: &mut Vec<u8>) -> Result<bool, String> {
        let mut used = 0;
        let complete = loop {
            let rest = &raw[used..];
            match self {
                Framing::ToEnd => {
                    text.extend_from_slice(rest);
                    used = raw.len();
                    break false;
                }
                Framing::Length(left) => {
                    let n = rest.len().min(*left);
                    text.extend_from_slice(&rest[..n]);
                    *left -= n;
                    used += n;
                    break *left == 0;
                }
                Framing::Pieces { left, closing } if *left > 0 => {
                    let n = rest.len().min(*left);
                    text.extend_from_slice(&rest[..n]);
                    *left -= n;
                    used += n;
                    *closing = true;
                    if *left > 0 {
                        break false;
                    }
                }
                Framing::Pieces { left, closing } => {
                    let Some(end) = rest.windows(2).position(|w| w == b"\r\n") else {
                        if rest.len() > 1024 {
                            return Err("A piece without its size".into());
                        }
                        break false;
                    };
                    let line = String::from_utf8_lossy(&rest[..end]).into_owned();
                    used += end + 2;
                    if *closing {
                        // The empty line after a piece.
                        *closing = false;
                        if !line.is_empty() {
                            return Err("A piece longer than its size".into());
                        }
                        continue;
                    }
                    let size = line.split(';').next().unwrap_or_default().trim();
                    *left = usize::from_str_radix(size, 16).map_err(|_| "A piece without its size".to_owned())?;
                    if *left > MOST {
                        return Err("The answer is too long".into());
                    }
                    if *left == 0 {
                        break true;
                    }
                }
            }
        };
        raw.drain(..used);
        Ok(complete)
    }
}

fn read_head(head: &str) -> Option<(u16, Framing)> {
    let mut lines = head.split("\r\n");
    let status = lines.next()?.strip_prefix("HTTP/")?.split(' ').nth(1)?.parse().ok()?;
    let mut framing = Framing::ToEnd;
    for (name, value) in lines.filter_map(|l| l.split_once(':')) {
        match name.trim().to_ascii_lowercase().as_str() {
            "transfer-encoding" if value.to_ascii_lowercase().contains("chunked") => {
                framing = Framing::Pieces { left: 0, closing: false };
                break;
            }
            "content-length" => framing = Framing::Length(value.trim().parse().ok()?),
            _ => {}
        }
    }
    if status == 204 {
        framing = Framing::Length(0);
    }
    Some((status, framing))
}

/// Takes the whole JSON documents off the front of `text`, whatever stands between them (ProPresenter ends each with
/// empty lines), and leaves the start of the next one for later.
pub fn documents(text: &mut Vec<u8>) -> Result<Vec<Value>, Failure> {
    let mut found = vec![];
    let mut used = 0;
    let mut stream = serde_json::Deserializer::from_slice(text).into_iter::<Value>();
    loop {
        match stream.next() {
            Some(Ok(value)) => {
                found.push(value);
                used = stream.byte_offset();
            }
            Some(Err(e)) if e.is_eof() => break,
            Some(Err(e)) => return Err(Failure::Unreadable(e.to_string())),
            None => break,
        }
    }
    text.drain(..used);
    if text.len() > MOST {
        return Err(Failure::Unreadable("The answer is too long".into()));
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_in_pieces_is_put_together_wherever_it_is_cut() {
        let whole = b"5\r\nHello\r\n7;note=1\r\n, there\r\n0\r\n\r\n";
        for cut in 0..whole.len() {
            let mut framing = Framing::Pieces { left: 0, closing: false };
            let (mut raw, mut text) = (whole[..cut].to_vec(), vec![]);
            let early = framing.take(&mut raw, &mut text).unwrap();
            raw.extend_from_slice(&whole[cut..]);
            assert!(early || framing.take(&mut raw, &mut text).unwrap(), "cut at {cut}");
            assert_eq!(text, b"Hello, there", "cut at {cut}");
        }
        let mut framing = Framing::Pieces { left: 0, closing: false };
        assert!(framing.take(&mut b"not a size\r\n".to_vec(), &mut vec![]).is_err());
        assert!(framing.take(&mut b"FFFFFFFFFF\r\n".to_vec(), &mut vec![]).is_err(), "a size nobody sends");
    }

    #[test]
    fn no_way_there_is_not_the_same_as_no_answer() {
        // What macOS answers when Local Network is not allowed, and when nothing listens on that port.
        assert_eq!(not_connected(std::io::Error::from_raw_os_error(65)), Failure::Unreachable);
        assert!(matches!(not_connected(std::io::Error::from_raw_os_error(61)), Failure::NoAnswer(_)));
    }

    #[test]
    fn heads() {
        assert_eq!(read_head("HTTP/1.1 200 OK\r\ncontent-length: 12"), Some((200, Framing::Length(12))));
        assert_eq!(read_head("HTTP/1.1 200 OK\r\nTransfer-Encoding: Chunked"), Some((200, Framing::Pieces { left: 0, closing: false })));
        assert_eq!(read_head("HTTP/1.0 404 Not Found\r\nServer: x"), Some((404, Framing::ToEnd)));
        assert_eq!(read_head("HTTP/1.1 204 No Content"), Some((204, Framing::Length(0))));
        assert_eq!(read_head("SSH-2.0-OpenSSH"), None);
    }

    #[test]
    fn documents_come_off_one_by_one() {
        let mut text = b"{\"url\":\"a\"}\r\n\r\n{\"url\":\"b\"}{\"url\":\"\xc3".to_vec();
        let found = documents(&mut text).unwrap();
        assert_eq!(found.iter().map(|d| d["url"].as_str().unwrap()).collect::<Vec<_>>(), ["a", "b"]);
        // Cut in the middle of a letter: the rest comes later.
        text.extend_from_slice(b"\xa9\"}\r\n\r\n");
        assert_eq!(documents(&mut text).unwrap()[0]["url"], "é");
        assert!(documents(&mut text).unwrap().is_empty());
        assert!(documents(&mut b"<html>".to_vec()).is_err());
    }
}
