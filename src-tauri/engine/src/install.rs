//! Puts the panel program on a board plugged in by USB, from inside LightUsher, so a new panel needs no Terminal.
//! Only ever called for a device with a panel's USB ID, on the user's request, and it checks the chip before writing.

use std::time::Duration;

use espflash::connection::{Connection, ResetAfterOperation, ResetBeforeOperation};
use espflash::flasher::Flasher;
use espflash::target::{Chip, ProgressCallbacks};
use serialport::{SerialPortType, UsbPortInfo};

/// The panel programs LightUsher carries (from panel/prebuilt): whole images for a new board, and the program alone
/// for an update that keeps the panel's buttons, Wi-Fi and settings.
const FULL_ES3C40P: &[u8] = include_bytes!("../../../panel/prebuilt/es3c40p.bin");
const FULL_CYD28: &[u8] = include_bytes!("../../../panel/prebuilt/cyd28.bin");
const FULL_CYD28_ILI9341: &[u8] = include_bytes!("../../../panel/prebuilt/cyd28-ili9341.bin");
const UPDATE_CYD28: &[u8] = include_bytes!("../../../panel/prebuilt/cyd28-update.bin");
const UPDATE_CYD28_ILI9341: &[u8] = include_bytes!("../../../panel/prebuilt/cyd28-ili9341-update.bin");
const FULL_CYD24: &[u8] = include_bytes!("../../../panel/prebuilt/cyd24.bin");
const UPDATE_CYD24: &[u8] = include_bytes!("../../../panel/prebuilt/cyd24-update.bin");
const FULL_E32R40T: &[u8] = include_bytes!("../../../panel/prebuilt/e32r40t.bin");
const UPDATE_E32R40T: &[u8] = include_bytes!("../../../panel/prebuilt/e32r40t-update.bin");
const UPDATE_ES3C40P: &[u8] = include_bytes!("../../../panel/prebuilt/es3c40p-update.bin");
/// Says which half of the memory to start; written with an update in case one over Wi-Fi moved it.
const BOOT_APP0: &[u8] = include_bytes!("../../../panel/prebuilt/boot_app0.bin");
/// The 2.8" board's memory layout since version 18: two program slots, so it can be updated over Wi-Fi. The saved
/// settings sit where they did in the old layout, so an update over USB changes it over and keeps them.
const LAYOUT_CYD28: &[u8] = include_bytes!("../../../panel/prebuilt/cyd28-partitions.bin");
const LAYOUT_CYD28_ILI9341: &[u8] = include_bytes!("../../../panel/prebuilt/cyd28-ili9341-partitions.bin");
const LAYOUT_CYD24: &[u8] = include_bytes!("../../../panel/prebuilt/cyd24-partitions.bin");
const LAYOUT_E32R40T: &[u8] = include_bytes!("../../../panel/prebuilt/e32r40t-partitions.bin");

/// What a hub needs before its program (`hub/`, the XIAO ESP32-C5), from 0x2000 to 0x10000: the loader, the memory layout and the start note.
/// The hub's own memory lies after its programs, and is never written here: a hub whose program is put on again keeps its lights.
const START_HUB: &[u8] = include_bytes!("../../../hub/prebuilt/xiao-start.bin");
/// The same for an ESP32-C6 "Super Mini", from 0.
const START_C6MINI: &[u8] = include_bytes!("../../../hub/prebuilt/c6mini-start.bin");
/// The same for the board that does a hub's Wi-Fi: an ESP32 (from 0x1000) or an ESP32-C3 (from 0).
const START_FRONT_ESP32: &[u8] = include_bytes!("../../../hub/prebuilt/front-esp32-start.bin");
const START_FRONT_C3: &[u8] = include_bytes!("../../../hub/prebuilt/front-c3-start.bin");
const HUB_FLASH: u32 = 8 * 1024 * 1024;

/// The boards LightUsher has a panel program for, by the name each panel reports.
const BOARDS: [&str; 5] = ["es3c40p", "cyd28", "cyd28-ili9341", "cyd24", "e32r40t"];

/// The program alone for a board, as sent over Wi-Fi.
pub(crate) fn update_program(board: &str) -> Option<&'static [u8]> {
    match board {
        "es3c40p" => Some(UPDATE_ES3C40P),
        "cyd28" => Some(UPDATE_CYD28),
        "cyd28-ili9341" => Some(UPDATE_CYD28_ILI9341),
        "cyd24" => Some(UPDATE_CYD24),
        "e32r40t" => Some(UPDATE_E32R40T),
        _ => None,
    }
}

/// Which program, for which board.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Program {
    /// A new board: the whole image, which also clears whatever was on it. `board` picks among the ESP32 boards
    /// ("cyd28", "cyd28-ili9341", "cyd24" or "e32r40t"); an ESP32-S3 always gets the ES3C40P's 4" program.
    Fresh { board: &'static str },
    /// A board that already runs the panel program: the program alone, keeping its settings.
    Update { board: &'static str },
    /// The program of a building hub, on a new board or over an older one; an ESP32-C3, which can only be a hub's Wi-Fi board, gets that one's.
    Hub,
    /// The program of the board that does a hub's Wi-Fi.
    HubWifi,
}

impl Program {
    pub fn for_board(board: &str) -> Option<Self> {
        BOARDS.into_iter().find(|b| *b == board).map(|board| Program::Update { board })
    }

    /// A new board's program, by the board's name; anything unknown is the usual 2.8".
    pub fn fresh(board: &str) -> Self {
        Program::Fresh { board: BOARDS.into_iter().find(|b| *b == board && *b != "es3c40p").unwrap_or("cyd28") }
    }

    /// What to write, as pieces each written in a connection of its own: espflash restarts the board after each piece
    /// (found 21 Dec, when an update hung after its first piece). The 2.8" board's memory layout (at 0x8000) comes
    /// first and on its own; the saved settings right after it must not be touched.
    fn pieces(self, chip: Chip) -> Result<Vec<(u32, Vec<u8>)>, String> {
        let mut pieces = vec![];
        if chip == Chip::Esp32 {
            match self {
                Program::Update { board: "cyd28" } => pieces.push((0x8000, LAYOUT_CYD28.to_vec())),
                Program::Update { board: "cyd28-ili9341" } => pieces.push((0x8000, LAYOUT_CYD28_ILI9341.to_vec())),
                Program::Update { board: "cyd24" } => pieces.push((0x8000, LAYOUT_CYD24.to_vec())),
                Program::Update { board: "e32r40t" } => pieces.push((0x8000, LAYOUT_E32R40T.to_vec())),
                _ => {}
            }
        }
        pieces.push(self.image(chip)?);
        Ok(pieces)
    }

    /// The rest as one piece: an update's start note (at 0xe000, 0x2000 long) and its program (at 0x10000) sit side
    /// by side, so they go together.
    fn image(self, chip: Chip) -> Result<(u32, Vec<u8>), String> {
        let parts = self.parts(chip)?;
        let start = parts[0].0;
        let mut image = Vec::new();
        for (address, data) in parts {
            image.resize((address - start) as usize, 0xFF);
            image.extend_from_slice(data);
        }
        Ok((start, image))
    }

    fn parts(self, chip: Chip) -> Result<Vec<(u32, &'static [u8])>, String> {
        let s3 = chip == Chip::Esp32s3;
        // All boards with their own USB look alike until they are asked: each is sent to where it belongs.
        let wrong = || match (self, chip) {
            (Program::Hub, _) => Err("This is not a hub's board: a hub needs a XIAO ESP32-C5 or an ESP32-C6. If it is a touch panel, set it up under Touch panels".into()),
            (Program::HubWifi, _) => Err("This board cannot do a hub's Wi-Fi: that takes an ordinary ESP32 or an ESP32-C3".into()),
            (_, Chip::Esp32c5 | Chip::Esp32c6) => Err("This is a hub's board, not a touch panel. Set it up under Zigbee hubs".into()),
            _ => Err(format!("This board has an {chip} chip, which is not what that program is for")),
        };
        Ok(match self {
            Program::Hub if chip == Chip::Esp32c5 => vec![(0x2000, START_HUB), (0x10000, crate::hubs::UPDATE_XIAO)],
            Program::Hub if chip == Chip::Esp32c6 => vec![(0, START_C6MINI), (0x10000, crate::hubs::UPDATE_C6MINI)],
            Program::Hub | Program::HubWifi if chip == Chip::Esp32c3 => vec![(0, START_FRONT_C3), (0x10000, crate::hubs::UPDATE_FRONT_C3)],
            Program::HubWifi if chip == Chip::Esp32 => vec![(0x1000, START_FRONT_ESP32), (0x10000, crate::hubs::UPDATE_FRONT_ESP32)],
            Program::Fresh { .. } if s3 => vec![(0, FULL_ES3C40P)],
            Program::Fresh { board } if chip == Chip::Esp32 => vec![(0, match board {
                "cyd28-ili9341" => FULL_CYD28_ILI9341,
                "cyd24" => FULL_CYD24,
                "e32r40t" => FULL_E32R40T,
                _ => FULL_CYD28,
            })],
            Program::Update { board: "es3c40p" } if s3 => vec![(0xe000, BOOT_APP0), (0x10000, UPDATE_ES3C40P)],
            Program::Update { board: "cyd28" } if chip == Chip::Esp32 => vec![(0xe000, BOOT_APP0), (0x10000, UPDATE_CYD28)],
            Program::Update { board: "cyd28-ili9341" } if chip == Chip::Esp32 => vec![(0xe000, BOOT_APP0), (0x10000, UPDATE_CYD28_ILI9341)],
            Program::Update { board: "cyd24" } if chip == Chip::Esp32 => vec![(0xe000, BOOT_APP0), (0x10000, UPDATE_CYD24)],
            Program::Update { board: "e32r40t" } if chip == Chip::Esp32 => vec![(0xe000, BOOT_APP0), (0x10000, UPDATE_E32R40T)],
            _ => return wrong(),
        })
    }
}

/// Reports progress to `report` as a percentage of all the pieces' bytes.
struct Progress<'a> {
    report: &'a mut dyn FnMut(u8),
    /// Bytes of the pieces already written, this piece's bytes, and all the pieces' bytes.
    done_before: usize,
    size: usize,
    total: usize,
    /// The flasher counts in its own steps (blocks, not bytes): how many this piece has.
    steps: usize,
}

impl ProgressCallbacks for Progress<'_> {
    fn init(&mut self, _addr: u32, total: usize) {
        self.steps = total.max(1);
    }
    fn update(&mut self, current: usize) {
        // Before 0.16.5 `current` (steps) was compared with bytes, so a USB install showed 0% until it was done.
        (self.report)(percent(self.done_before, self.size, current, self.steps, self.total));
    }
    fn verifying(&mut self) {}
    fn finish(&mut self, _skipped: bool) {}
}

/// The whole install's percentage, from the pieces before, this piece's share and its steps so far. Never 100 until
/// the board has restarted.
fn percent(done_before: usize, size: usize, current: usize, steps: usize, total: usize) -> u8 {
    let this = size as u64 * current.min(steps) as u64 / steps.max(1) as u64;
    (((done_before as u64 + this) * 100) / total.max(1) as u64).min(99) as u8
}

/// Writes `program` to the board at `device`, then restarts it. `report` gets the percentage done.
pub fn install(device: &str, program: Program, report: &mut dyn FnMut(u8)) -> Result<(), String> {
    let mut flasher = connect_soon(device)?;
    let chip = flasher.chip();
    let pieces = program.pieces(chip)?;
    if chip == Chip::Esp32c5 && flasher.flash_detect().ok().flatten().is_some_and(|room| room.size() < HUB_FLASH) {
        return Err("This board has too little memory: a hub needs a XIAO ESP32-C5, which has 8 MB".into());
    }
    let total = pieces.iter().map(|(_, data)| data.len()).sum();
    let mut done = 0;
    for (n, (address, data)) in pieces.iter().enumerate() {
        if n > 0 {
            // The board restarted after the last piece: close the port, let it start, then talk to it again.
            drop(flasher);
            std::thread::sleep(Duration::from_millis(1500));
            flasher = connect(device)?;
        }
        let mut progress = Progress { report: &mut *report, done_before: done, size: data.len(), total, steps: 1 };
        flasher.write_bin_to_flash(*address, data, &mut progress).map_err(|e| format!("Writing stopped: {e}"))?;
        done += data.len();
    }
    flasher.connection().reset_after(true, chip).map_err(|e| format!("Written, but the board did not restart: {e}. Unplug it and plug it in again."))?;
    report(100);
    Ok(())
}

/// As `connect`, for a board that may be between two starts: one without a program drops off USB every second or two.
fn connect_soon(device: &str) -> Result<Flasher, String> {
    let until = std::time::Instant::now() + Duration::from_secs(6);
    loop {
        match connect(device) {
            Err(_) if std::time::Instant::now() < until => std::thread::sleep(Duration::from_millis(100)),
            result => return result,
        }
    }
}

/// Opens the board at `device` and talks to its loader.
fn connect(device: &str) -> Result<Flasher, String> {
    let usb = serialport::available_ports()
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|p| p.port_name == device)
        .and_then(|p| match p.port_type {
            SerialPortType::UsbPort(usb) => Some(usb),
            _ => None,
        })
        .ok_or("The board was unplugged")?;
    if !crate::panel::is_panel_chip(usb.vid, usb.pid) {
        return Err("That is not a panel's USB chip".into());
    }
    let info = UsbPortInfo { vid: usb.vid, pid: usb.pid, serial_number: usb.serial_number, manufacturer: usb.manufacturer, product: usb.product };
    let port = serialport::new(device, 115_200)
        .timeout(Duration::from_secs(3))
        .open_native()
        .map_err(|e| format!("Could not open the board: {e}"))?;
    let connection = Connection::new(port, info, ResetAfterOperation::HardReset, ResetBeforeOperation::DefaultReset, 115_200);
    // The CH340 chip on the 2.8" board is only reliable at 115200; the 4" board's own USB is fast.
    let fast = (usb.vid, usb.pid) == (0x303A, 0x1001);
    Flasher::connect(connection, true, true, false, None, fast.then_some(921_600))
        .map_err(|e| format!("The board did not answer: {e}. Unplug it and plug it in again, then try once more."))
}

#[cfg(test)]
mod tests {
    #[test]
    fn progress_counts_the_flashers_steps_not_bytes() {
        // One piece of 1.5 MB written in 400 steps: halfway is 50%, not 0%.
        assert_eq!(super::percent(0, 1_500_000, 200, 400, 1_500_000), 50);
        // The second of two pieces, halfway through it.
        assert_eq!(super::percent(1_000, 1_000, 5, 10, 2_000), 75);
        assert_eq!(super::percent(0, 10, 10, 10, 10), 99, "100 only once the board restarted");
    }

    use super::*;

    #[test]
    fn programs_match_their_chips() {
        assert_eq!(Program::fresh("cyd28").parts(Chip::Esp32s3).unwrap()[0].1.len(), FULL_ES3C40P.len());
        assert!(Program::Update { board: "es3c40p" }.parts(Chip::Esp32).is_err());
        assert_eq!(Program::Update { board: "cyd28" }.parts(Chip::Esp32).unwrap()[1].0, 0x10000);
        assert!(Program::fresh("cyd28").parts(Chip::Esp32c3).is_err());
        assert_eq!(Program::fresh("cyd24"), Program::Fresh { board: "cyd24" });
        assert_eq!(Program::fresh("es3c40p"), Program::Fresh { board: "cyd28" });
        assert_eq!(Program::fresh("cyd24").parts(Chip::Esp32).unwrap()[0].1.len(), FULL_CYD24.len());
        assert_eq!(Program::for_board("cyd24"), Some(Program::Update { board: "cyd24" }));
        assert_eq!(Program::Update { board: "cyd24" }.pieces(Chip::Esp32).unwrap()[0].0, 0x8000);
        assert_eq!(Program::fresh("e32r40t").parts(Chip::Esp32).unwrap(), [(0, FULL_E32R40T)]);
        assert_eq!(Program::fresh("e32r40t").parts(Chip::Esp32s3).unwrap(), [(0, FULL_ES3C40P)], "the chip decides");
        assert_eq!(Program::for_board("e32r40t"), Some(Program::Update { board: "e32r40t" }));
        assert!(Program::Update { board: "e32r40t" }.parts(Chip::Esp32s3).is_err());
        let pieces = Program::Update { board: "e32r40t" }.pieces(Chip::Esp32).unwrap();
        assert_eq!(pieces.iter().map(|(a, _)| *a).collect::<Vec<_>>(), [0x8000, 0xe000]);
        assert_eq!(&pieces[1].1[0x2000..], UPDATE_E32R40T);
        // Each update fits one of the two program slots of the 4 MB boards (min_spiffs.csv).
        for data in [UPDATE_CYD28, UPDATE_CYD28_ILI9341, UPDATE_CYD24, UPDATE_E32R40T] {
            assert!(data.len() <= 0x1E0000);
        }
        assert_eq!(Program::for_board("cyd28-ili9341"), Some(Program::Update { board: "cyd28-ili9341" }));
        // An update is one piece: the start note, then the program at 0x10000.
        let (address, image) = Program::Update { board: "cyd28" }.image(Chip::Esp32).unwrap();
        assert_eq!((address, image.len()), (0xe000, 0x2000 + UPDATE_CYD28.len()));
        assert_eq!(&image[0x2000..0x2010], &UPDATE_CYD28[..16]);
        // On the 2.8" board an update first changes the memory layout over, on its own; not on the 4".
        let pieces = Program::Update { board: "cyd28" }.pieces(Chip::Esp32).unwrap();
        assert_eq!(pieces.iter().map(|(a, _)| *a).collect::<Vec<_>>(), [0x8000, 0xe000]);
        assert_eq!(Program::Update { board: "es3c40p" }.pieces(Chip::Esp32s3).unwrap().len(), 1);
        assert_eq!(Program::fresh("cyd28").pieces(Chip::Esp32).unwrap().len(), 1);
        // A hub's board gets the hub's program and nothing else does; its loader starts at 0x2000.
        let (address, image) = Program::Hub.image(Chip::Esp32c5).unwrap();
        assert_eq!((address, image[0], image[0x10000 - 0x2000]), (0x2000, 0xE9, 0xE9));
        assert_eq!(image.len(), 0x10000 - 0x2000 + crate::hubs::UPDATE_XIAO.len());
        assert!(address as usize + image.len() < 0x610000, "it stays clear of the hub's memory");
        assert_eq!(&image[0x8000 - 0x2000..][..2], &[0xAA, 0x50], "the memory layout");
        for (program, chip, from, size) in [(Program::Hub, Chip::Esp32c6, 0, crate::hubs::UPDATE_C6MINI.len()), (Program::HubWifi, Chip::Esp32, 0x1000, crate::hubs::UPDATE_FRONT_ESP32.len()), (Program::Hub, Chip::Esp32c3, 0, crate::hubs::UPDATE_FRONT_C3.len())] {
            let (address, image) = program.image(chip).unwrap();
            assert_eq!((address, image.len(), image[0], image[0x10000 - from as usize]), (from, 0x10000 - from as usize + size, 0xE9, 0xE9));
        }
        assert!(Program::Hub.parts(Chip::Esp32).is_err(), "it may be a touch panel");
        assert!(Program::HubWifi.parts(Chip::Esp32c5).is_err());
        assert!(Program::Hub.pieces(Chip::Esp32s3).unwrap_err().contains("Touch panels"));
        assert!(Program::fresh("cyd28").pieces(Chip::Esp32c5).unwrap_err().contains("Zigbee hubs"));
        // Every image is a real ESP32 one. The original ESP32 starts at 0x1000, the S3 at 0.
        for data in [FULL_ES3C40P, UPDATE_ES3C40P, UPDATE_CYD28, UPDATE_CYD28_ILI9341, UPDATE_E32R40T] {
            assert_eq!(data[0], 0xE9);
        }
        for data in [FULL_CYD28, FULL_CYD28_ILI9341, FULL_E32R40T] {
            assert_eq!(data[0x1000], 0xE9);
        }
    }
}
