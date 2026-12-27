//! The touch panel project for other lighting apps has a small helper that macOS keeps running (a LaunchAgent). Only one program can
//! hold a USB panel, so LightUsher stops that helper while it drives the panels itself, and starts it again when it quits or when
//! its own panels are turned off. The helper stays installed, and nothing is done on a Mac without one.

use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::time::{Duration, Instant};

use houselights_engine::{Engine, journal};

const LABEL: &str = "com.lightkeypanel.helper";
/// Something else may start it again meanwhile (its own installer, a login).
const LOOK_AGAIN: Duration = Duration::from_secs(20);

pub struct Helper {
    label: String,
    plist: PathBuf,
    /// There while we have it stopped, so that it is started again even if LightUsher ended without its goodbye.
    mark: PathBuf,
    /// Set for good when LightUsher quits: nothing may stop the helper after that.
    quitting: Mutex<bool>,
}

impl Helper {
    pub fn new(home: &Path, folder: &Path) -> Self {
        Self::of(LABEL, home, folder)
    }

    fn of(label: &str, home: &Path, folder: &Path) -> Self {
        Self {
            label: label.into(),
            plist: home.join(format!("Library/LaunchAgents/{label}.plist")),
            mark: folder.join("panel-helper-stopped"),
            quitting: Mutex::new(false),
        }
    }

    /// Follows the show's panel switch until the engine is gone.
    pub fn watch(self: &Arc<Self>, engine: &Arc<Engine>) -> std::io::Result<()> {
        let (helper, engine): (_, Weak<Engine>) = (self.clone(), Arc::downgrade(engine));
        std::thread::Builder::new().name("panel-helper".into()).spawn(move || {
            let mut last: Option<(bool, Instant)> = None;
            while let Some(ours) = engine.upgrade().map(|e| e.show().panel.enabled) {
                if last.is_none_or(|(was, at)| was != ours || at.elapsed() > LOOK_AGAIN) {
                    helper.tend(ours);
                    last = Some((ours, Instant::now()));
                }
                std::thread::sleep(Duration::from_secs(1));
            }
        })?;
        Ok(())
    }

    fn tend(&self, ours: bool) {
        let quitting = self.quitting.lock().unwrap_or_else(PoisonError::into_inner);
        if *quitting {
        } else if ours {
            self.stop();
        } else {
            self.start_again();
        }
    }

    /// LightUsher is quitting: the panels are the helper's again.
    pub fn quit(&self) {
        let mut quitting = self.quitting.lock().unwrap_or_else(PoisonError::into_inner);
        *quitting = true;
        self.start_again();
    }

    fn stop(&self) {
        if !self.plist.exists() || !self.loaded() { return; }
        // The mark first: a helper started once too often does no harm, one left stopped does.
        if std::fs::write(&self.mark, "").is_err() { return; }
        if self.launchctl(&["bootout", &format!("{}/{}", self.domain(), self.label)]) {
            journal::note("The panel helper for another lighting app is stopped while LightUsher has the panels");
        }
    }

    fn start_again(&self) {
        if !self.mark.exists() { return; }
        // Uninstalled meanwhile: nothing to start.
        if self.plist.exists() && !self.loaded() {
            let plist = self.plist.to_string_lossy().into_owned();
            // One that was stopped a moment ago can take a little to leave.
            let started = (0..4).any(|n| {
                if n > 0 { std::thread::sleep(Duration::from_millis(400)); }
                self.launchctl(&["bootstrap", &self.domain(), &plist])
            });
            if !started { return; }
            journal::note("The panel helper for another lighting app is started again");
        }
        let _ = std::fs::remove_file(&self.mark);
    }

    fn loaded(&self) -> bool {
        self.launchctl(&["list", &self.label])
    }

    /// `gui/501`: this person's own programs.
    fn domain(&self) -> String {
        format!("gui/{}", std::fs::metadata(&self.plist).map(|m| m.uid()).unwrap_or_default())
    }

    fn launchctl(&self, args: &[&str]) -> bool {
        Command::new("/bin/launchctl").args(args).output().is_ok_and(|o| o.status.success())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Uses a real LaunchAgent of its own (a `sleep`), and takes it away again.
    ///   cargo test -p houselights panel_helper -- --ignored
    #[test]
    #[ignore]
    fn the_helper_stops_and_starts_again_with_the_panels() {
        let home = PathBuf::from(std::env::var("HOME").unwrap());
        let folder = std::env::temp_dir().join(format!("panel-helper-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let helper = Helper::of("com.lightusher.test-helper", &home, &folder);
        helper.tend(true);
        assert!(!helper.mark.exists(), "nothing to do on a Mac without a helper");
        std::fs::write(&helper.plist, r#"<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict><key>Label</key><string>com.lightusher.test-helper</string>
            <key>ProgramArguments</key><array><string>/bin/sleep</string><string>300</string></array><key>RunAtLoad</key><true/><key>KeepAlive</key><true/></dict></plist>"#).unwrap();
        assert!(helper.launchctl(&["bootstrap", &helper.domain(), helper.plist.to_str().unwrap()]));
        let mut seen = vec![helper.loaded()];
        for step in [true, true, false, true] {
            helper.tend(step);
            seen.push(helper.loaded());
        }
        helper.quit();
        seen.push(helper.loaded());
        // Too late: LightUsher is on its way out.
        helper.tend(true);
        seen.push(helper.loaded());
        let marked = helper.mark.exists();
        helper.launchctl(&["bootout", &format!("{}/{}", helper.domain(), helper.label)]);
        std::fs::remove_file(&helper.plist).unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(seen, [true, false, false, true, false, true, true]);
        assert!(!marked);
    }
}
