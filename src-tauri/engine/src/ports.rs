//! Finds DMX interfaces among the Mac's serial ports.

use serde::Serialize;
use serialport::{SerialPortInfo, SerialPortType, UsbPortInfo};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// DMXking ultraDMX MAX: an NXP microcontroller using macOS's built-in USB serial driver.
/// IDs from QLC+ (plugins/dmxusb/src/dmxinterface.h). UNTESTED on real hardware.
const ULTRADMX_MAX: (u16, u16) = (0x1FC9, 0x0094);
const FTDI: u16 = 0x0403;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Port {
    pub path: String,
    pub name: String,
    /// True when this is a known DMX interface. Only these are ever opened automatically:
    /// other serial devices (the CYD touch panel, for one) must not be sent DMX data.
    pub recognised: bool,
    /// Has the kind of chip that Open DMX cables use. Plain serial cables have it too, so it
    /// only narrows down the list to choose from.
    pub maybe_open_dmx: bool,
}

/// How long one look at the Mac's serial ports serves everyone.
const FRESH: Duration = Duration::from_millis(900);
static SEEN: Mutex<Option<(Instant, Vec<SerialPortInfo>)>> = Mutex::new(None);

/// The Mac's serial ports, at most a second old. macOS takes some work to list them, and the window, the panels and the
/// DMX output each want to know all the time: asked for by each of them, it was the dearest thing a resting app did.
pub fn serial_ports() -> Result<Vec<SerialPortInfo>, String> {
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, ports)) = seen.as_ref().filter(|(at, _)| at.elapsed() < FRESH) {
        return Ok(ports.clone());
    }
    let ports = serialport::available_ports().map_err(|e| e.to_string())?;
    *seen = Some((Instant::now(), ports.clone()));
    Ok(ports)
}

/// Every USB serial port, known DMX interfaces first.
pub fn list() -> Result<Vec<Port>, String> {
    let found = serial_ports()?;
    let mut ports: Vec<Port> = found
        .into_iter()
        // macOS lists each device twice. Opening the /dev/tty one can block, /dev/cu never does.
        .filter(|p| p.port_name.starts_with("/dev/cu."))
        .filter_map(|p| match p.port_type {
            SerialPortType::UsbPort(usb) => Some(describe(p.port_name, &usb)),
            _ => None,
        })
        .collect();
    ports.sort_by(|a, b| b.recognised.cmp(&a.recognised).then(a.path.cmp(&b.path)));
    Ok(ports)
}

fn describe(path: String, usb: &UsbPortInfo) -> Port {
    let product = usb.product.clone().unwrap_or_default();
    let is_max = (usb.vid, usb.pid) == ULTRADMX_MAX;
    // Older DMXking and Enttec units share a generic FTDI ID, so go by name for those.
    let upper = product.to_uppercase();
    let named = upper.contains("ULTRADMX") || upper.contains("DMX USB PRO");
    let name = match product.trim() {
        _ if is_max => "DMXking ultraDMX MAX".to_string(),
        "" => format!("USB device {:04x}:{:04x}", usb.vid, usb.pid),
        p => p.to_string(),
    };
    let recognised = is_max || named;
    Port { path, name, recognised, maybe_open_dmx: usb.vid == FTDI && !recognised }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn port(vid: u16, pid: u16, product: &str) -> Port {
        let usb = UsbPortInfo {
            vid,
            pid,
            serial_number: None,
            manufacturer: None,
            product: Some(product.into()),
        };
        describe("/dev/cu.test".into(), &usb)
    }

    fn recognised(vid: u16, pid: u16, product: &str) -> bool {
        port(vid, pid, product).recognised
    }

    #[test]
    fn touch_panels_are_not_offered_as_dmx_cables() {
        assert!(port(0x0403, 0x6001, "FT232R USB UART").maybe_open_dmx);
        assert!(!port(0x0403, 0x6001, "DMX USB PRO").maybe_open_dmx);
        assert!(!port(0x1A86, 0x7523, "USB Serial").maybe_open_dmx);
        assert!(!port(0x303A, 0x1001, "USB JTAG_serial debug unit").maybe_open_dmx);
    }

    #[test]
    fn only_dmx_interfaces_are_recognised() {
        assert!(recognised(0x1FC9, 0x0094, "anything"));
        assert!(recognised(0x0403, 0x6001, "DMX USB PRO"));
        assert!(recognised(0x0403, 0x6001, "ultraDMX Micro"));
        // The ESP32 board on the development Mac, and a plain USB serial cable.
        assert!(!recognised(0x303A, 0x1001, "USB JTAG_serial debug unit"));
        assert!(!recognised(0x0403, 0x6001, "FT232R USB UART"));
    }
}
