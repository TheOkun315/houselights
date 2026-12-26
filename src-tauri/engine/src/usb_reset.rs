//! Brings back a 4" panel whose USB has stopped answering.
//!
//! Seen on 24 December 2026: after HouseLights restarted, the ESP32-S3's own USB answered nothing at all any more, not
//! even its serial number, while its program ran on over Wi-Fi. macOS still listed it, so it looked like a board without
//! a program, and the only way out was to pull the cable. A reset of that one USB port from the Mac brought it back in
//! 0.3 seconds, without restarting the panel.
//!
//! So a silent board is asked the most basic USB question there is. Only when even that has no answer is it reset. A
//! board that answers is working, whatever program it runs, and is left alone.
//!
//! Such a board still takes data, it only says nothing back. So the DMX output, which only sends, needs none of this.

use core_foundation_sys::base::{CFRelease, CFTypeRef, kCFAllocatorDefault};
use core_foundation_sys::dictionary::CFMutableDictionaryRef;
use core_foundation_sys::string::{CFStringCreateWithCString, CFStringGetCString, CFStringRef, kCFStringEncodingUTF8};
use core_foundation_sys::uuid::{CFUUIDBytes, CFUUIDCreateFromUUIDBytes, CFUUIDRef};
use std::ffi::{CStr, c_char, c_void};
use std::time::{Duration, Instant};

/// The USB chip inside the ESP32-S3, the only one this has been seen with.
pub const ESP32_USB: (u16, u16) = (0x303A, 0x1001);
/// How long a board may take to come back after its reset.
const BACK_WITHIN: Duration = Duration::from_secs(4);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Usb {
    /// It answers: its USB works, so the silence has another reason.
    Answers,
    /// It had stopped answering, and answers again after a reset.
    Revived,
    /// Not such a board, unplugged, or not to be helped.
    NoHelp,
}

type Object = u32;
type Result32 = i32;

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IOServiceMatching(name: *const c_char) -> CFMutableDictionaryRef;
    fn IOServiceGetMatchingServices(port: u32, matching: CFMutableDictionaryRef, found: *mut Object) -> Result32;
    fn IOIteratorNext(iterator: Object) -> Object;
    fn IOObjectRelease(object: Object) -> Result32;
    fn IOObjectConformsTo(object: Object, class: *const c_char) -> u8;
    fn IORegistryEntryGetParentEntry(entry: Object, plane: *const c_char, parent: *mut Object) -> Result32;
    fn IORegistryEntryCreateCFProperty(entry: Object, key: CFStringRef, allocator: *const c_void, options: u32) -> CFTypeRef;
    fn IOCreatePlugInInterfaceForService(service: Object, kind: CFUUIDRef, interface: CFUUIDRef, plugin: *mut *mut *const Unknown, score: *mut i32) -> Result32;
    fn IODestroyPlugInInterface(plugin: *mut *const Unknown) -> Result32;
}

/// The start of every such interface (CFPlugInCOM.h).
#[repr(C)]
struct Unknown {
    reserved: *const c_void,
    query: unsafe extern "C" fn(*mut c_void, CFUUIDBytes, *mut *mut c_void) -> i32,
    add: unsafe extern "C" fn(*mut c_void) -> u32,
    release: unsafe extern "C" fn(*mut c_void) -> u32,
}

/// IOUSBDeviceInterface187 (IOUSBLib.h), as far as it is used here.
#[repr(C)]
struct Device {
    unknown: Unknown,
    _async: [*const c_void; 4],
    _open: *const c_void,
    close: unsafe extern "C" fn(*mut c_void) -> Result32,
    _class: [*const c_void; 3],
    vendor: unsafe extern "C" fn(*mut c_void, *mut u16) -> Result32,
    product: unsafe extern "C" fn(*mut c_void, *mut u16) -> Result32,
    _more: [*const c_void; 14],
    open_seize: unsafe extern "C" fn(*mut c_void) -> Result32,
    request: unsafe extern "C" fn(*mut c_void, *mut Request) -> Result32,
    _rest: [*const c_void; 6],
    re_enumerate: unsafe extern "C" fn(*mut c_void, u32) -> Result32,
}

/// IOUSBDevRequestTO (USB.h).
#[repr(C)]
struct Request {
    kind: u8,
    request: u8,
    value: u16,
    index: u16,
    length: u16,
    data: *mut c_void,
    done: u32,
    no_data_timeout: u32,
    completion_timeout: u32,
}

const fn uuid(b: [u8; 16]) -> CFUUIDBytes {
    CFUUIDBytes {
        byte0: b[0], byte1: b[1], byte2: b[2], byte3: b[3], byte4: b[4], byte5: b[5], byte6: b[6], byte7: b[7],
        byte8: b[8], byte9: b[9], byte10: b[10], byte11: b[11], byte12: b[12], byte13: b[13], byte14: b[14], byte15: b[15],
    }
}
/// kIOUSBDeviceUserClientTypeID, kIOCFPlugInInterfaceID and kIOUSBDeviceInterfaceID187.
const USER_CLIENT: CFUUIDBytes = uuid([0x9D, 0xC7, 0xB7, 0x80, 0x9E, 0xC0, 0x11, 0xD4, 0xA5, 0x4F, 0x00, 0x0A, 0x27, 0x05, 0x28, 0x61]);
const PLUGIN: CFUUIDBytes = uuid([0xC2, 0x44, 0xE8, 0x58, 0x10, 0x9C, 0x11, 0xD4, 0x91, 0xD4, 0x00, 0x50, 0xE4, 0xC6, 0x42, 0x6F]);
const DEVICE_187: CFUUIDBytes = uuid([0x3C, 0x9E, 0xE1, 0xEB, 0x24, 0x02, 0x11, 0xB2, 0x8E, 0x7E, 0x00, 0x0A, 0x27, 0x80, 0x1E, 0x86]);

/// An IOKit object, let go of when done.
struct Held(Object);

impl Drop for Held {
    fn drop(&mut self) {
        // SAFETY: made from a call that gave us our own reference.
        unsafe { IOObjectRelease(self.0) };
    }
}

/// The path of a serial device (`/dev/cu.…`) in the registry.
fn path_of(entry: &Held) -> Option<String> {
    // SAFETY: the key and value are ours to release, and the buffer's length is given.
    unsafe {
        let key = CFStringCreateWithCString(kCFAllocatorDefault, c"IOCalloutDevice".as_ptr(), kCFStringEncodingUTF8);
        let value = IORegistryEntryCreateCFProperty(entry.0, key, std::ptr::null(), 0);
        CFRelease(key.cast());
        if value.is_null() {
            return None;
        }
        let mut text = [0 as c_char; 256];
        let good = CFStringGetCString(value as CFStringRef, text.as_mut_ptr(), 256, kCFStringEncodingUTF8) != 0;
        CFRelease(value);
        good.then(|| CStr::from_ptr(text.as_ptr()).to_string_lossy().into_owned())
    }
}

/// The USB device behind a serial device.
fn usb_device(path: &str) -> Option<Held> {
    // SAFETY: IOServiceGetMatchingServices takes over the dictionary; every object goes into a `Held`.
    unsafe {
        let mut found = 0;
        if IOServiceGetMatchingServices(0, IOServiceMatching(c"IOSerialBSDClient".as_ptr()), &mut found) != 0 {
            return None;
        }
        let found = Held(found);
        loop {
            let next = IOIteratorNext(found.0);
            if next == 0 {
                return None;
            }
            let mut entry = Held(next);
            if path_of(&entry).as_deref() != Some(path) {
                continue;
            }
            while IOObjectConformsTo(entry.0, c"IOUSBHostDevice".as_ptr()) == 0 {
                let mut parent = 0;
                if IORegistryEntryGetParentEntry(entry.0, c"IOService".as_ptr(), &mut parent) != 0 {
                    return None;
                }
                entry = Held(parent);
            }
            return Some(entry);
        }
    }
}

/// Does `work` with the USB device behind `path`.
fn with_device<T>(path: &str, work: impl FnOnce(*mut *const Device) -> T) -> Option<T> {
    let service = usb_device(path)?;
    // SAFETY: as Apple's own examples do it: a plug-in for the service, asked for its device interface, both released.
    unsafe {
        let (kind, interface) = (CFUUIDCreateFromUUIDBytes(kCFAllocatorDefault, USER_CLIENT), CFUUIDCreateFromUUIDBytes(kCFAllocatorDefault, PLUGIN));
        let (mut plugin, mut score) = (std::ptr::null_mut(), 0);
        let made = IOCreatePlugInInterfaceForService(service.0, kind, interface, &mut plugin, &mut score);
        CFRelease(kind.cast());
        CFRelease(interface.cast());
        if made != 0 || plugin.is_null() {
            return None;
        }
        let mut device: *mut c_void = std::ptr::null_mut();
        let asked = ((**plugin).query)(plugin.cast(), DEVICE_187, &mut device);
        IODestroyPlugInInterface(plugin);
        if asked != 0 || device.is_null() {
            return None;
        }
        let device = device.cast::<*const Device>();
        let done = work(device);
        ((**device).unknown.release)(device.cast());
        Some(done)
    }
}

fn is(device: *mut *const Device, chip: (u16, u16)) -> bool {
    let (mut vendor, mut product) = (0, 0);
    // SAFETY: a live device interface from `with_device`.
    unsafe { ((**device).vendor)(device.cast(), &mut vendor) == 0 && ((**device).product)(device.cast(), &mut product) == 0 && (vendor, product) == chip }
}

/// Asks for its status, which every USB device has to answer. Not what it is or is called: macOS remembers those and
/// answers for a board that is long gone silent (seen on 24 December).
fn answers(device: *mut *const Device) -> bool {
    let mut data = [0u8; 2];
    let mut request = Request {
        kind: 0x80,
        request: 0,
        value: 0,
        index: 0,
        length: 2,
        data: data.as_mut_ptr().cast(),
        done: 0,
        no_data_timeout: 500,
        completion_timeout: 500,
    };
    // SAFETY: the buffer outlives the request, which has ended when the call returns.
    unsafe { ((**device).request)(device.cast(), &mut request) == 0 && request.done == 2 }
}

fn reset(device: *mut *const Device) -> bool {
    // SAFETY: a live device interface; it is closed again whatever the reset says.
    unsafe {
        let opened = ((**device).open_seize)(device.cast()) == 0;
        let done = ((**device).re_enumerate)(device.cast(), 0) == 0;
        if opened {
            ((**device).close)(device.cast());
        }
        done
    }
}

/// Finds out why the board at `path` is silent, and resets its USB if that has stopped. Takes up to a few seconds, and
/// the serial device must be closed. Never touches a device with another chip than `chip`, nor one that answers.
pub fn revive(path: &str, chip: (u16, u16)) -> Usb {
    // Asked twice: one lost answer is not a stuck board.
    let look = || with_device(path, |device| is(device, chip).then(|| answers(device) || answers(device))).flatten();
    match look() {
        None => return Usb::NoHelp,
        Some(true) => return Usb::Answers,
        Some(false) => {}
    }
    if with_device(path, reset) != Some(true) {
        return Usb::NoHelp;
    }
    // macOS takes a moment to list it again.
    let reset_at = Instant::now();
    while reset_at.elapsed() < BACK_WITHIN {
        std::thread::sleep(Duration::from_millis(200));
        if look() == Some(true) {
            return Usb::Revived;
        }
    }
    Usb::NoHelp
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaves_everything_that_is_no_such_board_alone() {
        assert_eq!(revive("/dev/cu.no-such-device", ESP32_USB), Usb::NoHelp);
        assert_eq!(revive("/dev/cu.Bluetooth-Incoming-Port", ESP32_USB), Usb::NoHelp);
    }

    /// With a 4" panel plugged in: `PANEL=/dev/cu.usbmodem101 cargo test --lib real_board -- --ignored --nocapture`
    #[test]
    #[ignore = "needs a 4-inch panel on USB"]
    fn real_board() {
        let path = std::env::var("PANEL").expect("PANEL=/dev/cu.usbmodem…");
        assert_eq!(revive(&path, (0x1FC9, 0x0094)), Usb::NoHelp, "not a DMXking");
        assert_eq!(revive(&path, ESP32_USB), Usb::Answers);
        assert_eq!(with_device(&path, reset), Some(true));
        std::thread::sleep(Duration::from_secs(2));
        assert_eq!(revive(&path, ESP32_USB), Usb::Answers);
    }

    /// The same, for a board that has gone silent (ending programs that talk to it, over and over, brings that about).
    #[test]
    #[ignore = "needs a silent 4-inch panel on USB"]
    fn silent_board() {
        let path = std::env::var("PANEL").expect("PANEL=/dev/cu.usbmodem…");
        assert_eq!(revive(&path, ESP32_USB), Usb::Revived);
        assert_eq!(revive(&path, ESP32_USB), Usb::Answers);
    }

    #[test]
    fn the_interface_has_apples_layout() {
        // Places in IOUSBDeviceInterface187, counted in Apple's IOUSBLib.h (four pointers of IUnknown come first).
        let slot = std::mem::size_of::<usize>();
        assert_eq!(std::mem::offset_of!(Device, close), 9 * slot);
        assert_eq!(std::mem::offset_of!(Device, vendor), 13 * slot);
        assert_eq!(std::mem::offset_of!(Device, open_seize), 29 * slot);
        assert_eq!(std::mem::offset_of!(Device, request), 30 * slot);
        assert_eq!(std::mem::offset_of!(Device, re_enumerate), 37 * slot);
    }
}
