//! Stand-ins for DMX interfaces that decode what the engine sends: pseudo-terminals for the USB
//! ones, a local socket for network boxes.
#![allow(dead_code)] // Not every test uses all of them.


use std::ffi::CStr;
use std::fs::File;
use std::io::Read;
use std::net::UdpSocket;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use houselights_engine::protocol::{Decoder, LABEL_SEND_DMX};

pub struct FakeInterface {
    pub path: String,
    frames: Receiver<Vec<u8>>,
    /// Kept open so the terminal survives the engine disconnecting.
    _slave: Option<OwnedFd>,
}

impl FakeInterface {
    pub fn new() -> Self {
        Self::terminal(read_frames)
    }

    /// A cable without a processor. A terminal cannot show the pauses between packets, so this
    /// relies on every packet being 513 bytes.
    pub fn open_dmx() -> Self {
        Self::terminal(|mut master, deliver| {
            let mut packet = [0; 513];
            while master.read_exact(&mut packet).is_ok() {
                assert_eq!(packet[0], 0, "packets out of step");
                if !deliver(packet[1..].to_vec()) {
                    return;
                }
            }
        })
    }

    /// A network box on this Mac. `levels` is where they start in a packet.
    pub fn network(port: u16, levels: usize) -> Self {
        let socket = UdpSocket::bind(("127.0.0.1", port)).expect("is something else using DMX over the network?");
        let (sender, frames) = channel();
        std::thread::spawn(move || {
            let mut packet = [0; 1500];
            while let Ok(length) = socket.recv(&mut packet) {
                assert_eq!(length, levels + 512);
                if sender.send(packet[levels..length].to_vec()).is_err() {
                    return;
                }
            }
        });
        Self { path: "127.0.0.1".into(), frames, _slave: None }
    }

    fn terminal(read: fn(File, &mut dyn FnMut(Vec<u8>) -> bool)) -> Self {
        let (mut master, mut slave) = (0, 0);
        // SAFETY: openpty fills in two descriptors that we take ownership of.
        let (master, slave) = unsafe {
            let null = std::ptr::null_mut();
            assert_eq!(libc::openpty(&mut master, &mut slave, null, null.cast(), null.cast()), 0);
            (File::from_raw_fd(master), OwnedFd::from_raw_fd(slave))
        };
        // SAFETY: the descriptor is open, and the name is copied before any other call.
        let path = unsafe { CStr::from_ptr(libc::ttyname(slave.as_raw_fd())) };
        let path = path.to_str().unwrap().to_string();

        let (sender, frames) = channel();
        std::thread::spawn(move || read(master, &mut |frame| sender.send(frame).is_ok()));
        Self { path, frames, _slave: Some(slave) }
    }

    /// The next frame's 512 levels.
    pub fn next_frame(&self, timeout: Duration) -> Option<Vec<u8>> {
        self.frames.recv_timeout(timeout).ok()
    }
}

fn read_frames(mut master: File, deliver: &mut dyn FnMut(Vec<u8>) -> bool) {
    let mut decoder = Decoder::default();
    let mut buffer = [0; 4096];
    while let Ok(n @ 1..) = master.read(&mut buffer) {
        decoder.push(&buffer[..n]);
        while let Some((label, data)) = decoder.next_message() {
            assert_eq!((label, data.len(), data[0]), (LABEL_SEND_DMX, 513, 0));
            assert_eq!(decoder.skipped, 0, "corrupt data on the wire");
            if !deliver(data[1..].to_vec()) {
                return;
            }
        }
    }
}
