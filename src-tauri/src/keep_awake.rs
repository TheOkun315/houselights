//! Stops macOS from slowing the app down (App Nap, timer coalescing) or putting the Mac to
//! sleep while HouseLights is open. The display may still sleep.

use objc2_foundation::{NSActivityOptions, NSProcessInfo, NSString};

pub fn begin() {
    let options = NSActivityOptions::UserInitiated | NSActivityOptions::LatencyCritical;
    let reason = NSString::from_str("Sending DMX to stage lights");
    let activity = NSProcessInfo::processInfo().beginActivityWithOptions_reason(options, &reason);
    // The activity ends when this token is released, so keep it for the life of the app.
    std::mem::forget(activity);
}
