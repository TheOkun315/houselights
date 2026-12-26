//! Enttec Open DMX USB and cheap cables that work like it: a bare FTDI serial chip. There is no
//! processor in them, so this side has to make the DMX signal itself, over and over.
//!
//! Sources: OLA (plugins/ftdidmx: 250000 baud, 8N2, no flow control, RTS cleared, 110 µs break,
//! 16 µs mark) and QLC+ (plugins/dmxusb/src/enttecdmxusbopen.cpp, same times).
//! UNTESTED on a real cable. QLC+ avoids macOS's own serial driver for these, so watch for flicker.

use std::io::{Error, ErrorKind, Result};
use std::time::{Duration, Instant};

use serialport::{DataBits, FlowControl, Parity, SerialPort, StopBits};

use crate::{Frame, UNIVERSE_SIZE};

const BAUD: u32 = 250_000;
/// Both may last up to a second in DMX512, so it does not matter that the Mac sleeps a bit longer.
const BREAK: Duration = Duration::from_micros(110);
const MARK: Duration = Duration::from_micros(16);
/// Start code and 512 levels, 11 bits each at 4 µs per bit.
const PACKET_TIME: Duration = Duration::from_micros((1 + UNIVERSE_SIZE as u64) * 44);
/// For bytes still on their way through USB and the chip after the Mac handed them over.
const MARGIN: Duration = Duration::from_millis(3);
/// The chip's own buffer, which the Mac cannot look into.
const CHIP_BUFFER_TIME: Duration = Duration::from_micros(256 * 44);
const STUCK_AFTER: Duration = Duration::from_secs(1);

/// What is needed from the serial port.
pub(crate) trait Wire {
    fn set_break(&mut self, on: bool) -> Result<()>;
    fn write(&mut self, bytes: &[u8]) -> Result<()>;
    /// Bytes the Mac has not handed over yet.
    fn waiting(&mut self) -> Result<u32>;
}

impl Wire for Box<dyn SerialPort> {
    fn set_break(&mut self, on: bool) -> Result<()> {
        Ok(if on { SerialPort::set_break(&**self) } else { SerialPort::clear_break(&**self) }?)
    }

    fn write(&mut self, bytes: &[u8]) -> Result<()> {
        crate::output::write_all(self.as_mut(), bytes)
    }

    fn waiting(&mut self) -> Result<u32> {
        Ok(self.bytes_to_write()?)
    }
}

pub(crate) fn open(path: &str) -> serialport::Result<OpenDmx<Box<dyn SerialPort>>> {
    // Pseudo-terminals (the simulated interface) reject any baud rate; 0 leaves it alone.
    let baud = if path.starts_with("/dev/ttys") { 0 } else { BAUD };
    let mut port = serialport::new(path, baud)
        .data_bits(DataBits::Eight)
        .stop_bits(StopBits::Two)
        .parity(Parity::None)
        .flow_control(FlowControl::None)
        .timeout(Duration::from_millis(100))
        .open()?;
    // Some cables use this line to switch the transmitter. Not every port has it.
    let _ = port.write_request_to_send(false);
    Ok(OpenDmx { wire: port, done: Instant::now() })
}

pub(crate) struct OpenDmx<W> {
    pub wire: W,
    /// When the last packet has left the cable.
    done: Instant,
}

impl<W: Wire> OpenDmx<W> {
    /// Waits until the last packet is out. Starting the next one earlier would cut it off.
    pub fn wait(&mut self) -> Result<()> {
        let started = Instant::now();
        sleep_until(self.done);
        while self.wire.waiting()? > 0 {
            if started.elapsed() > STUCK_AFTER {
                return Err(Error::new(ErrorKind::TimedOut, "The DMX cable does not accept data"));
            }
            std::thread::sleep(Duration::from_millis(1));
            self.done = Instant::now() + CHIP_BUFFER_TIME;
        }
        sleep_until(self.done);
        Ok(())
    }

    pub fn send(&mut self, frame: &Frame) -> Result<()> {
        let mut packet = [0; 1 + UNIVERSE_SIZE];
        packet[1..].copy_from_slice(frame);
        self.wire.set_break(true)?;
        std::thread::sleep(BREAK);
        self.wire.set_break(false)?;
        std::thread::sleep(MARK);
        self.wire.write(&packet)?;
        self.done = Instant::now() + PACKET_TIME + MARGIN;
        Ok(())
    }
}

fn sleep_until(time: Instant) {
    std::thread::sleep(time.saturating_duration_since(Instant::now()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Recorder {
        events: Vec<(Instant, String)>,
        waiting: u32,
    }

    impl Wire for Recorder {
        fn set_break(&mut self, on: bool) -> Result<()> {
            self.events.push((Instant::now(), format!("break {on}")));
            Ok(())
        }

        fn write(&mut self, bytes: &[u8]) -> Result<()> {
            self.events.push((Instant::now(), format!("{} bytes from {:?}", bytes.len(), &bytes[..3])));
            Ok(())
        }

        fn waiting(&mut self) -> Result<u32> {
            self.waiting = self.waiting.saturating_sub(1);
            Ok(self.waiting)
        }
    }

    #[test]
    fn every_packet_gets_a_break_and_is_never_cut_off() {
        let mut frame = [0; UNIVERSE_SIZE];
        frame[..2].copy_from_slice(&[7, 9]);
        let mut open = OpenDmx { wire: Recorder::default(), done: Instant::now() };
        for _ in 0..2 {
            open.wait().unwrap();
            open.send(&frame).unwrap();
        }
        let (times, names): (Vec<_>, Vec<_>) = open.wire.events.into_iter().unzip();
        let packet = ["break true", "break false", "513 bytes from [0, 7, 9]"];
        assert_eq!(names, [packet, packet].concat());
        // DMX512 minimums for a transmitter: 92 µs break, 12 µs mark.
        assert!(times[1] - times[0] >= Duration::from_micros(92));
        assert!(times[2] - times[1] >= Duration::from_micros(12));
        assert!(times[3] - times[2] >= PACKET_TIME);
    }

    #[test]
    fn a_slow_mac_delays_the_next_break() {
        let wire = Recorder { waiting: 4, ..Default::default() };
        let mut open = OpenDmx { wire, done: Instant::now() };
        let started = Instant::now();
        open.wait().unwrap();
        assert!(started.elapsed() >= CHIP_BUFFER_TIME);
    }
}
