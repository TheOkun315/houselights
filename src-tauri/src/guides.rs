//! The Help menu: the volunteers' guides, inside the app, so that they are there when the printed ones are not.

use houselights_engine::store::write;
use tauri::{AppHandle, Manager};

use crate::{Folder, i18n::Languages};

/// Printed by scripts/print-docs.sh. In English and Spanish; every other language gets the English ones.
macro_rules! guide {
    ($name:literal) => {
        [($name, include_bytes!(concat!("../../docs/", $name, ".pdf")) as &[u8]), (concat!($name, "-es"), include_bytes!(concat!("../../docs/", $name, "-es.pdf")))]
    };
}

type Guide = [(&'static str, &'static [u8]); 2];

/// Menu id, menu text and the guide.
pub const GUIDES: [(&str, &str, Guide); 3] = [
    ("guide:card", "menu.boothCard", guide!("booth-card")),
    ("guide:volunteer", "menu.volunteerGuide", guide!("volunteer-guide")),
    ("guide:lightkey", "menu.backToLightkey", guide!("booth-card-lightkey")),
];

/// Opens it in the Mac's own PDF reader.
pub fn open(app: &AppHandle, id: &str) -> Result<(), String> {
    let Some((_, _, guide)) = GUIDES.iter().find(|(guide, _, _)| *guide == id) else { return Ok(()) };
    let (name, pdf) = guide[usize::from(app.state::<Languages>().chosen().starts_with("es"))];
    let file = app.state::<Folder>().0.join("Guides").join(format!("{name}.pdf"));
    let opened = write(&file, pdf).and_then(|()| std::process::Command::new("/usr/bin/open").arg(&file).spawn());
    opened.map(|_| ()).map_err(|e| format!("Could not open the guide: {e}"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_guide_is_there_in_both_languages() {
        for (_, text, guide) in super::GUIDES {
            assert!(guide.iter().all(|(_, pdf)| pdf.starts_with(b"%PDF") && pdf.len() > 50_000), "{text}");
        }
    }
}
