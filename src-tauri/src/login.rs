//! Opening HouseLights when the Mac starts (HouseLights > Open at Login), so that a Mac that restarted after a power cut
//! has its lights again without anybody at it. Through Apple's SMAppService, as System Settings › General › Login Items
//! shows it, where it can be turned off too. macOS keeps the choice; HouseLights only asks and tells.

use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject};
use objc2::msg_send;
use objc2_foundation::NSError;

#[link(name = "ServiceManagement", kind = "framework")]
unsafe extern "C" {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Login {
    Off,
    On,
    /// Asked for, but somebody turned it off in System Settings: only there can it be allowed again.
    NeedsApproval,
}

/// This app's own login item. `None` before macOS 13, which has no such thing.
fn item() -> Option<Retained<AnyObject>> {
    let class = AnyClass::get(c"SMAppService")?;
    // SAFETY: `+[SMAppService mainAppService]` takes nothing and gives an object.
    unsafe { msg_send![class, mainAppService] }
}

/// Whether HouseLights opens at login. `None` where macOS cannot do that.
pub fn state() -> Option<Login> {
    let item = item()?;
    // SAFETY: `-[SMAppService status]` is an NSInteger enum: 0 not registered, 1 enabled, 2 requires approval, 3 not found.
    let status: isize = unsafe { msg_send![&*item, status] };
    Some(match status {
        1 => Login::On,
        2 => Login::NeedsApproval,
        _ => Login::Off,
    })
}

/// Turns it on or off, and says how it is afterwards.
pub fn set(on: bool) -> Result<Login, String> {
    let item = item().ok_or("This macOS cannot open apps at login by itself")?;
    // SAFETY: both take only an NSError out parameter, which `_` makes a Result.
    let done: Result<(), Retained<NSError>> = unsafe {
        if on { msg_send![&*item, registerAndReturnError: _] } else { msg_send![&*item, unregisterAndReturnError: _] }
    };
    let now = state().unwrap_or(Login::Off);
    match done {
        Ok(()) => Ok(now),
        // Turned off in System Settings before: registering is refused, and that is what to tell.
        Err(_) if on && now == Login::NeedsApproval => Ok(now),
        Err(e) => Err(e.localizedDescription().to_string()),
    }
}

/// Opens System Settings at Login Items.
pub fn open_settings() {
    if let Some(class) = AnyClass::get(c"SMAppService") {
        // SAFETY: a class method that takes and gives nothing.
        unsafe { msg_send![class, openSystemSettingsLoginItems] }
    }
}

#[cfg(test)]
mod tests {
    /// Only looks: a test must not add itself to somebody's login items.
    #[test]
    fn the_state_can_be_read() {
        let item = super::item().expect("macOS 13 or later on the building Mac");
        for selector in [objc2::sel!(registerAndReturnError:), objc2::sel!(unregisterAndReturnError:)] {
            // SAFETY: every object answers this.
            assert!(unsafe { objc2::msg_send![&*item, respondsToSelector: selector] }, "{selector}");
        }
        assert_eq!(super::state(), Some(super::Login::Off), "a test program is no login item");
    }
}
