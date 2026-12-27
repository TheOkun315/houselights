//! Shared patch import data, matching and stage placement.

use crate::{library::Library, ofl::Light};
use serde::Serialize;

/// Everything the UI needs to show what was found and ask about the rest.
#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Import {
    pub lights: Vec<Patched>,
    /// The kinds of light in the list. `Patched::kind` points into this.
    pub kinds: Vec<Kind>,
    /// Lines that could not be used, and why.
    pub skipped: Vec<String>,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Patched {
    pub name: String,
    pub universe: u32,
    pub address: u16,
    pub kind: usize,
    /// Place on the stage plan, 0 to 1. Missing when the source has no usable position.
    pub position: Option<(f32, f32)>,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Kind {
    pub manufacturer: String,
    pub model: String,
    pub mode: String,
    /// Device type in the library that this most likely is.
    pub suggestion: Option<String>,
}

impl Import {
    pub(crate) fn kind(
        &mut self,
        library: &Library,
        manufacturer: &str,
        model: &str,
        mode: &str,
        channels: Option<usize>,
    ) -> usize {
        let suggestion = suggest_count(library, manufacturer, model, mode, channels);
        let kind = Kind { manufacturer: manufacturer.into(), model: model.into(), mode: mode.into(), suggestion };
        if let Some(i) = self.kinds.iter().position(|k| k == &kind) {
            return i;
        }
        self.kinds.push(kind);
        self.kinds.len() - 1
    }

    /// Only position lights whose source supplies coordinates. Missing ones use the UI's usual layout.
    pub(crate) fn fit_positions(&mut self) {
        let places: Vec<_> = self.lights.iter().filter_map(|l| l.position).collect();
        let mut fitted = fit(&places).into_iter();
        for light in &mut self.lights {
            if light.position.is_some() {
                light.position = fitted.next();
            }
        }
    }

    pub(crate) fn finish(self) -> Result<Self, String> {
        if self.lights.is_empty() {
            Err(self.skipped.first().cloned().unwrap_or_else(|| "This file has no patched lights in it".into()))
        } else {
            Ok(self)
        }
    }
}

/// The list readers all enforce the same physical limits before offering an import.
pub(crate) fn patch(universe: u32, address: u32, channels: Option<usize>) -> Result<(u32, u16), String> {
    if !(1..=4).contains(&universe) {
        return Err(format!("universe {universe} is outside LightUsher's universes 1–4"));
    }
    if !(1..=512).contains(&address) {
        return Err(format!("address {address} is outside DMX addresses 1–512"));
    }
    if let Some(count) = channels
        && (count == 0 || count > (513 - address) as usize)
    {
        return Err(format!("{count} channels starting at {address} do not fit in one universe"));
    }
    Ok((universe, address as u16))
}

fn suggest_count(
    library: &Library,
    manufacturer: &str,
    model: &str,
    mode: &str,
    channels: Option<usize>,
) -> Option<String> {
    let matches_count =
        |id: &str| {
            channels.is_none_or(|count| {
                library.profile(id).map(|p| p.channels.len()).or_else(|| {
                    crate::profile::generic_profiles().iter().find(|p| p.id == id).map(|p| p.channels.len())
                }) == Some(count)
            })
        };
    suggest(library, manufacturer, model, mode).filter(|id| matches_count(id)).or_else(|| {
        channels
            .and_then(|count| suggest(library, manufacturer, model, &format!("{count} channels")))
            .filter(|id| matches_count(id))
    })
}

/// Dispatch list formats separately from Lightkey's full-project reader.
pub fn read(file: &[u8], extension: &str, library: &Library) -> Result<(&'static str, Import), String> {
    let extension = extension.to_ascii_lowercase();
    let detected = if extension == "txt" {
        let text = crate::lightkey::decode(file);
        if text.trim_start().starts_with('<') {
            "qxw"
        } else if file.starts_with(b"PK\x03\x04") {
            "mvr"
        } else {
            "csv"
        }
    } else {
        extension.as_str()
    };
    match detected {
        "csv" | "tsv" => {
            crate::lightkey::read(file, library).map(|list| ("a spreadsheet or Lightkey fixture list", list))
        }
        "qxw" => crate::qlc::read(file, library).map(|list| ("a QLC+ workspace", list)),
        "mvr" => crate::mvr::read(file, library).map(|list| ("an MVR rig", list)),
        _ => Err("Choose a CSV, TSV, TXT, QXW, MVR or Lightkey project file".into()),
    }
}

/// Scales positions in any unit to the stage plan, keeping a margin and the proportions.
pub(crate) fn fit(places: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let range = |get: fn(&(f32, f32)) -> f32| {
        places.iter().map(|p| get(p) as f64).fold((f64::MAX, f64::MIN), |(low, high), v| (low.min(v), high.max(v)))
    };
    let ((left, right), (top, bottom)) = (range(|p| p.0), range(|p| p.1));
    let size = (right - left).max(bottom - top).max(f64::EPSILON);
    let place = |v: f32, low: f64, high: f64| (0.5 + (v as f64 - (low + high) / 2.0) / size * 0.84) as f32;
    places.iter().map(|&(x, y)| (place(x, left, right), place(y, top, bottom))).collect()
}

/// Lower-case words and numbers: "SlimPAR Pro-H" is "slimpar", "pro", "h".
pub(crate) fn words(text: &str) -> Vec<String> {
    let lower = text.to_lowercase();
    lower.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect()
}

/// The device type this most likely is, or nothing when that would be a guess.
pub(crate) fn suggest(library: &Library, manufacturer: &str, model: &str, mode: &str) -> Option<String> {
    let joined = |text: &str| words(text).concat();
    if manufacturer.eq_ignore_ascii_case("Generic") {
        let id = match joined(model).as_str() {
            "dimmer" | "genericdimmer" | "dimmerbulb" => Some("generic-dimmer"),
            "rgb" | "genericrgb" => Some("generic-rgb"),
            "rgbw" | "genericrgbw" => Some("generic-rgbw"),
            "rgbaw" => Some("generic-rgbaw"),
            "dimmerrgb" => Some("generic-drgb"),
            "dimmerrgbw" => Some("generic-drgbw"),
            _ => None,
        };
        if let Some(id) = id {
            let count = crate::profile::generic_profiles().into_iter().find(|p| p.id == id)?.channels.len();
            let counts = channel_counts(mode);
            if counts.is_empty() || counts.contains(&count) {
                return Some(id.into());
            }
        }
    }
    let wanted = joined(&format!("{manufacturer} {model}"));
    let fits = |light: &&Light| {
        let (maker, name) = (joined(&light.manufacturer), joined(&light.name));
        // Makers are often shortened ("Chauvet" for "Chauvet DJ"), models are not.
        wanted.ends_with(&name) && {
            let given = &wanted[..wanted.len() - name.len()];
            given.is_empty() || maker.starts_with(given) || given.starts_with(&maker)
        }
    };
    let mut lights = library.lights.iter().filter(fits);
    let (Some(light), None) = (lights.next(), lights.next()) else { return None };

    let [(_, only)] = &light.modes[..] else {
        let wanted = joined(mode);
        let exact = light.modes.iter().find(|(name, _)| name == mode.trim());
        let loose = || light.modes.iter().find(|(name, _)| !wanted.is_empty() && joined(name) == wanted);
        if let Some((_, profile)) = exact.or_else(loose) {
            return Some(profile.id.clone());
        }
        // "7 channels", "7-Ch" or "Mode 2 (7 ch)": the only mode with that many channels.
        let counts: Vec<usize> = channel_counts(mode);
        let mut same = light.modes.iter().filter(|(_, p)| counts.contains(&p.channels.len()));
        return match (same.next(), same.next()) {
            (Some((_, profile)), None) => Some(profile.id.clone()),
            _ => None,
        };
    };
    Some(only.id.clone())
}

/// Numbers followed by "ch", "channel" or "channels", or the number if it is all there is.
pub(crate) fn channel_counts(mode: &str) -> Vec<usize> {
    let mut spaced = String::new();
    for c in mode.chars() {
        let last_is_digit = spaced.ends_with(|l: char| l.is_ascii_digit());
        if c.is_alphabetic() && last_is_digit {
            spaced.push(' ');
        }
        spaced.push(c);
    }
    let words = words(&spaced);
    if let [only] = &words[..] {
        return only.parse().into_iter().collect();
    }
    words.windows(2).filter(|w| w[1].starts_with("ch")).filter_map(|w| w[0].parse().ok()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dispatches_text_by_content_and_extensions_without_case() {
        let library = Library { date: String::new(), lights: vec![], skipped: vec![] };
        let csv = b"Model,Address\nDimmer,1\n";
        assert_eq!(read(csv, "CSV", &library).unwrap().1.lights.len(), 1);
        assert_eq!(read(csv, "txt", &library).unwrap().0, "a spreadsheet or Lightkey fixture list");
        let xml = b"\xef\xbb\xbf<?xml version=\"1.0\"?><Workspace><Engine><Fixture><ID>0</ID><Name>One</Name><Manufacturer>Generic</Manufacturer><Model>Dimmer</Model><Universe>0</Universe><Address>0</Address><Channels>1</Channels></Fixture></Engine></Workspace>";
        assert_eq!(read(xml, "TXT", &library).unwrap().0, "a QLC+ workspace");
        assert!(read(b"<Other/>", "txt", &library).unwrap_err().contains("QLC+"));
        assert!(read(csv, "unknown", &library).is_err());
    }

    #[test]
    fn fitting_large_and_single_positions_stays_finite() {
        assert_eq!(fit(&[(100., 200.)]), [(0.5, 0.5)]);
        for (x, y) in fit(&[(-f32::MAX, f32::MAX), (f32::MAX, -f32::MAX)]) {
            assert!((0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y));
        }
    }
}
