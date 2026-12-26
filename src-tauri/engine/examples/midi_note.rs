//! Sends one MIDI "note on" to a destination, as ProPresenter would:
//! `cargo run --example midi_note -- HouseLights 3 [channel]`
//! With `--source` instead of a destination name, it plays a MIDI source (as a network session
//! does) that HouseLights must find by itself, then sends the note from there.
use coremidi::{Client, Destinations, PacketBuffer};

fn main() {
    let mut args = std::env::args().skip(1);
    let name = args.next().expect("destination name");
    let note: u8 = args.next().expect("note").parse().unwrap();
    let channel: u8 = args.next().map_or(1, |c| c.parse().unwrap());
    if name == "--source" {
        let client = Client::new("HouseLights test").unwrap();
        let source = client.virtual_source("Test ProPresenter").unwrap();
        // HouseLights looks for new sources every 2 seconds.
        std::thread::sleep(std::time::Duration::from_secs(3));
        source.received(&PacketBuffer::new(0, &[0x90 | (channel - 1), note, 100])).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(300));
        return;
    }
    let destination = Destinations.into_iter().find(|d| d.display_name().as_deref() == Some(&name)).expect("no such destination");
    let client = Client::new("HouseLights test").unwrap();
    let port = client.output_port("out").unwrap();
    port.send(&destination, &PacketBuffer::new(0, &[0x90 | (channel - 1), note, 100])).unwrap();
    port.send(&destination, &PacketBuffer::new(0, &[0x80 | (channel - 1), note, 0])).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(200));
}
