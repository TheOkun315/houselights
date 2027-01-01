//! DMX over the network: Art-Net and sACN (E1.31).
//!
//! Sources: "Art-Net 4" specification, V1.4 revision dp (ArtDmx, pages 62 to 64), and for sACN two
//! independent implementations that agree on every byte: npm `sacn` 4.6.2 (src/packet.ts) and
//! crate `sacn` 0.12.0 (src/packet.rs). UNTESTED with a real box.

use std::io::{ErrorKind, Result};
use std::net::{IpAddr, Ipv4Addr, SocketAddrV4, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::{Frame, Frames, MAX_UNIVERSES, UNIVERSE_SIZE};

pub const ART_NET_PORT: u16 = 0x1936;
pub const SACN_PORT: u16 = 5568;
pub const ART_NET_UNIVERSES: std::ops::RangeInclusive<u16> = 0..=0x7FFF;
pub const SACN_UNIVERSES: std::ops::RangeInclusive<u16> = 1..=63999;

pub const ART_NET_SIZE: usize = 18 + UNIVERSE_SIZE;
pub const SACN_SIZE: usize = 126 + UNIVERSE_SIZE;

/// Tests only ever talk to this Mac. Listening to the network as well would make the macOS firewall ask about every new test program.
static ONLY_THIS_MAC: AtomicBool = AtomicBool::new(cfg!(test));

/// For tests outside this crate: called before anything listens.
#[doc(hidden)]
pub fn only_this_mac() {
    ONLY_THIS_MAC.store(true, Ordering::Relaxed);
}

/// Where to listen for phones, panels, hubs and OSC: on every network this Mac is on.
pub(crate) fn everywhere() -> Ipv4Addr {
    if ONLY_THIS_MAC.load(Ordering::Relaxed) { Ipv4Addr::LOCALHOST } else { Ipv4Addr::UNSPECIFIED }
}

/// Where to send from, to reach this address.
pub(crate) fn side_of(to: IpAddr) -> Ipv4Addr {
    if to.is_loopback() { Ipv4Addr::LOCALHOST } else { Ipv4Addr::UNSPECIFIED }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Format {
    ArtNet,
    Sacn,
}

pub(crate) struct Sender {
    socket: UdpSocket,
    to: SocketAddrV4,
    format: Format,
    universe: u16,
    sequence: [u8; MAX_UNIVERSES],
    /// Universes this output has sent. They keep going out (as zeros once nothing is patched there), so a receiver
    /// is never left holding a look nobody controls any more.
    driven: [bool; MAX_UNIVERSES],
    multicast: bool,
    sender: [u8; 16],
}

impl Sender {
    /// Without an address, sACN goes to the universe's own multicast group. Art-Net 4 does not
    /// allow sending DMX to everyone, so it always has one.
    pub fn new(format: Format, address: Option<Ipv4Addr>, universe: u16) -> Result<Self> {
        let [high, low] = universe.to_be_bytes();
        let (to, port) = (address.unwrap_or(Ipv4Addr::new(239, 255, high, low)), match format {
            Format::ArtNet => ART_NET_PORT,
            Format::Sacn => SACN_PORT,
        });
        // Art-Net sends from its own port too. If another program has it, boxes still listen.
        let own = if format == Format::ArtNet { ART_NET_PORT } else { 0 };
        let side = side_of(to.into());
        let socket = UdpSocket::bind((side, own)).or_else(|_| UdpSocket::bind((side, 0)))?;
        // A full network queue must not hold up the next frame.
        socket.set_nonblocking(true)?;
        Ok(Self { socket, to: SocketAddrV4::new(to, port), format, universe, sequence: [0; MAX_UNIVERSES], driven: [false; MAX_UNIVERSES], multicast: address.is_none(), sender: sender_id() })
    }

    pub fn send_all(&mut self, frames: &Frames) -> Result<()> {
        // Validate the whole batch before sending any universe.
        let mut used = frames.active;
        used.iter_mut().zip(self.driven).for_each(|(used, driven)| *used |= driven);
        let destinations = destinations(self.format, self.universe, &used)?;
        self.driven = used;
        for (index, universe) in destinations.into_iter().enumerate() {
            let Some(universe) = universe else { continue };
            self.sequence[index] = self.sequence[index].wrapping_add(1);
            let mut to = self.to;
            if self.multicast {
                let [high, low] = universe.to_be_bytes();
                to.set_ip(Ipv4Addr::new(239, 255, high, low));
            }
            let frame = &frames.levels[index];
            let sent = match self.format {
                Format::ArtNet => {
                    self.sequence[index] = self.sequence[index].max(1);
                    self.socket.send_to(&art_net(frame, universe, self.sequence[index]), to)
                }
                Format::Sacn => self.socket.send_to(&sacn(frame, universe, self.sequence[index], &self.sender), to),
            };
            match sent {
                Ok(_) => {},
                Err(e) if e.kind() == ErrorKind::WouldBlock || e.raw_os_error() == Some(libc::ENOBUFS) => {},
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }
}

/// Existing destination is the base, preserving saved output settings.
fn destinations(format: Format, base: u16, active: &[bool; MAX_UNIVERSES]) -> Result<[Option<u16>; MAX_UNIVERSES]> {
    let allowed = match format { Format::ArtNet => ART_NET_UNIVERSES, Format::Sacn => SACN_UNIVERSES };
    let mut out = [None; MAX_UNIVERSES];
    for (i, used) in active.iter().enumerate() {
        if *used {
            let universe = base.checked_add(i as u16).filter(|u| allowed.contains(u))
                .ok_or_else(|| std::io::Error::new(ErrorKind::InvalidInput, "The patched universes exceed the network universe range"))?;
            out[i] = Some(universe);
        }
    }
    Ok(out)
}

pub fn art_net(frame: &Frame, universe: u16, sequence: u8) -> [u8; ART_NET_SIZE] {
    let mut out = [0; ART_NET_SIZE];
    out[..8].copy_from_slice(b"Art-Net\0");
    out[8..10].copy_from_slice(&0x5000u16.to_le_bytes());
    out[10..12].copy_from_slice(&14u16.to_be_bytes());
    out[12] = sequence;
    // out[13]: physical input, 0.
    out[14..16].copy_from_slice(&universe.to_le_bytes());
    out[16..18].copy_from_slice(&(UNIVERSE_SIZE as u16).to_be_bytes());
    out[18..].copy_from_slice(frame);
    out
}

pub fn sacn(frame: &Frame, universe: u16, sequence: u8, sender: &[u8; 16]) -> [u8; SACN_SIZE] {
    let mut out = [0; SACN_SIZE];
    let mut put = |at: usize, bytes: &[u8]| out[at..at + bytes.len()].copy_from_slice(bytes);
    // Each layer starts with its own length, up to the end of the packet, marked with a 7.
    let length = |at: usize| (0x7000 | (SACN_SIZE - at) as u16).to_be_bytes();
    put(0, &[0x00, 0x10, 0x00, 0x00]);
    put(4, b"ASC-E1.17\0\0\0");
    put(16, &length(16));
    put(18, &4u32.to_be_bytes());
    put(22, sender);
    put(38, &length(38));
    put(40, &2u32.to_be_bytes());
    put(44, b"LightUsher");
    put(108, &[100]); // Priority: the standard's default.
    put(111, &[sequence]);
    // 112, options: never "stream terminated", which would tell lights to go dark when we stop.
    put(113, &universe.to_be_bytes());
    put(115, &length(115));
    put(117, &[0x02, 0xA1, 0, 0, 0, 1]);
    put(123, &(1 + UNIVERSE_SIZE as u16).to_be_bytes());
    // 125, start code: 0.
    put(126, frame);
    out
}

/// Tells this Mac apart from other senders. The same every time, so that a box sees a restarted
/// LightUsher as the same sender and not as a second one.
fn sender_id() -> [u8; 16] {
    let mut id = [0u8; 16];
    let wait = libc::timespec { tv_sec: 1, tv_nsec: 0 };
    // SAFETY: the buffer is 16 bytes, as the call requires. On failure it stays zero.
    unsafe { libc::gethostuuid(id.as_mut_ptr(), &wait) };
    // Scrambled, so that the Mac's own ID does not go out on the network.
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for round in 0..16 {
        for byte in id.iter().chain(b"HouseLights").chain(&[round as u8]) {
            hash = (hash ^ u64::from(*byte)).wrapping_mul(0x100_0000_01b3);
        }
        id[round] = (hash >> 32) as u8;
    }
    id[6] = id[6] & 0x0F | 0x80; // UUID version 8: made by our own rule.
    id[8] = id[8] & 0x3F | 0x80;
    id
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patched_universes_use_separate_packets_and_preserve_the_base() {
        let active = [true, true, false, true];
        assert_eq!(destinations(Format::Sacn, 1, &active).unwrap(), [Some(1), Some(2), None, Some(4)]);
        assert_eq!(destinations(Format::ArtNet, 0, &active).unwrap(), [Some(0), Some(1), None, Some(3)]);
        assert_eq!(destinations(Format::Sacn, 40, &active).unwrap(), [Some(40), Some(41), None, Some(43)]);
        assert!(destinations(Format::Sacn, 63999, &active).is_err());
        assert!(destinations(Format::ArtNet, 32767, &active).is_err());
        for i in 0..4 {
            let levels = [i as u8 + 10; 512];
            let art = art_net(&levels, i, 1);
            assert_eq!(&art[14..16], &i.to_le_bytes());
            assert_eq!(&art[18..], &levels);
            let sacn = sacn(&levels, i + 1, 1, &[0; 16]);
            assert_eq!(&sacn[113..115], &(i + 1).to_be_bytes());
            assert_eq!(&sacn[126..], &levels);
        }
    }

    #[test]
    fn a_universe_keeps_going_out_as_zeros_after_its_last_light_goes() {
        let listener = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        listener.set_read_timeout(Some(std::time::Duration::from_secs(1))).unwrap();
        let mut sender = Sender::new(Format::Sacn, Some(Ipv4Addr::LOCALHOST), 1).unwrap();
        sender.to = match listener.local_addr().unwrap() { std::net::SocketAddr::V4(a) => a, _ => unreachable!() };
        let mut frames = Frames::default();
        frames.active[1] = true;
        frames.levels[1][0] = 200;
        sender.send_all(&frames).unwrap();
        let received = |count: usize| -> Vec<(u16, u8)> {
            let mut buf = [0; SACN_SIZE];
            (0..count).map(|_| {
                listener.recv(&mut buf).unwrap();
                (u16::from_be_bytes([buf[113], buf[114]]), buf[126])
            }).collect()
        };
        assert_eq!(received(2), [(1, 0), (2, 200)]);
        // The last light left universe 2: it now goes out dark instead of stopping.
        sender.send_all(&Frames::default()).unwrap();
        assert_eq!(received(2), [(1, 0), (2, 0)]);
    }

    fn frame() -> Frame {
        let mut frame = [0; UNIVERSE_SIZE];
        (frame[0], frame[511]) = (0xAA, 0x55);
        frame
    }

    #[test]
    fn art_net_matches_the_specification() {
        let packet = art_net(&frame(), 0x0123, 7);
        assert_eq!(packet[..18], [b'A', b'r', b't', b'-', b'N', b'e', b't', 0, 0x00, 0x50, 0, 14, 7, 0, 0x23, 0x01, 0x02, 0x00]);
        assert_eq!((packet.len(), packet[18], packet[529]), (530, 0xAA, 0x55));
    }

    #[test]
    fn sacn_matches_other_implementations() {
        let packet = sacn(&frame(), 0x0102, 7, &[9; 16]);
        assert_eq!(packet.len(), 638);
        assert_eq!(packet[..22], *b"\x00\x10\x00\x00ASC-E1.17\0\0\0\x72\x6e\x00\x00\x00\x04");
        assert_eq!(packet[22..38], [9; 16]);
        assert_eq!(packet[38..55], *b"\x72\x58\x00\x00\x00\x02LightUsher\0");
        assert_eq!(packet[108..126], [100, 0, 0, 7, 0, 1, 2, 0x72, 0x0b, 2, 0xa1, 0, 0, 0, 1, 2, 1, 0]);
        assert_eq!((packet[126], packet[637]), (0xAA, 0x55));
    }

    #[test]
    fn the_sender_id_never_changes() {
        assert_eq!(sender_id(), sender_id());
        assert_ne!(sender_id(), [0; 16]);
    }
}
