//! Enttec DMX USB Pro messages, as used by the DMXking ultraDMX MAX.
//!
//! Source: Enttec "DMX USB Pro API" v1.44.
//!
//! ```text
//! 7E | label | data length LSB | data length MSB | data (0-600 bytes) | E7
//! ```
//!
//! We only ever send label 6. The spec says DMX output STOPS when the widget receives any
//! request except label 6 or label 3, so do not add serial number or device name queries to a
//! port that may be running lights.

use crate::{Frame, UNIVERSE_SIZE};

pub const START_OF_MESSAGE: u8 = 0x7E;
pub const END_OF_MESSAGE: u8 = 0xE7;
/// "Output Only Send DMX Packet Request".
pub const LABEL_SEND_DMX: u8 = 6;
/// Largest data length the spec allows.
pub const MAX_DATA: usize = 600;
/// DMX start code for ordinary level data.
const START_CODE: u8 = 0;
const HEADER: usize = 4;

/// Bytes on the wire for one full universe.
pub const DMX_MESSAGE_SIZE: usize = HEADER + 1 + UNIVERSE_SIZE + 1;

/// Wraps a universe in a "send DMX" message.
pub fn encode_dmx(frame: &Frame) -> [u8; DMX_MESSAGE_SIZE] {
    let mut out = [0; DMX_MESSAGE_SIZE];
    let [lsb, msb] = ((UNIVERSE_SIZE + 1) as u16).to_le_bytes();
    out[..HEADER].copy_from_slice(&[START_OF_MESSAGE, LABEL_SEND_DMX, lsb, msb]);
    out[HEADER] = START_CODE;
    out[HEADER + 1..HEADER + 1 + UNIVERSE_SIZE].copy_from_slice(frame);
    out[DMX_MESSAGE_SIZE - 1] = END_OF_MESSAGE;
    out
}

/// Reassembles messages from a byte stream. Used by the simulated interface.
#[derive(Default)]
pub struct Decoder {
    buffer: Vec<u8>,
    /// Bytes thrown away while looking for a valid message. Stays 0 on a clean link.
    pub skipped: usize,
}

impl Decoder {
    pub fn push(&mut self, bytes: &[u8]) {
        self.buffer.extend_from_slice(bytes);
    }

    /// The next complete message as `(label, data)`.
    pub fn next_message(&mut self) -> Option<(u8, Vec<u8>)> {
        loop {
            let start = self.buffer.iter().position(|&b| b == START_OF_MESSAGE);
            self.skip(start.unwrap_or(self.buffer.len()));
            if self.buffer.len() < HEADER {
                return None;
            }
            let length = u16::from_le_bytes([self.buffer[2], self.buffer[3]]) as usize;
            if length > MAX_DATA {
                self.skip(1);
                continue;
            }
            let end = HEADER + length;
            if self.buffer.len() <= end {
                return None;
            }
            if self.buffer[end] != END_OF_MESSAGE {
                self.skip(1);
                continue;
            }
            let message = (self.buffer[1], self.buffer[HEADER..end].to_vec());
            self.buffer.drain(..=end);
            return Some(message);
        }
    }

    fn skip(&mut self, count: usize) {
        self.buffer.drain(..count);
        self.skipped += count;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dmx_message_matches_the_enttec_spec() {
        let mut frame = [0; UNIVERSE_SIZE];
        frame[0] = 0xAA;
        frame[511] = 0x55;
        let message = encode_dmx(&frame);
        assert_eq!(message.len(), 518);
        // 513 data bytes = 0x0201, least significant byte first, then start code 0, then channel 1.
        assert_eq!(message[..6], [0x7E, 0x06, 0x01, 0x02, 0x00, 0xAA]);
        assert_eq!(message[516..], [0x55, 0xE7]);
    }

    #[test]
    fn decoder_handles_split_messages_noise_and_delimiters_inside_data() {
        let mut frame = [START_OF_MESSAGE; UNIVERSE_SIZE];
        frame[100] = END_OF_MESSAGE;
        let mut decoder = Decoder::default();
        decoder.push(&[1, 2, 3]);
        for chunk in encode_dmx(&frame).chunks(7) {
            assert!(decoder.next_message().is_none());
            decoder.push(chunk);
        }
        let (label, data) = decoder.next_message().unwrap();
        assert_eq!((label, data.len()), (LABEL_SEND_DMX, 513));
        assert_eq!(data[1..], frame);
        assert_eq!(decoder.skipped, 3);
    }
}
