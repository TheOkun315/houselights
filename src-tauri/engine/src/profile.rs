//! Device types: what each channel of a fixture does.

use serde::{Deserialize, Serialize};

/// Name of the extra "channel" given to colour fixtures that have no dimmer of their own.
pub const VIRTUAL_DIMMER: &str = "Virtual dimmer";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Role {
    Dimmer,
    Red,
    Green,
    Blue,
    White,
    WarmWhite,
    ColdWhite,
    Amber,
    Lime,
    Uv,
    Cyan,
    Magenta,
    Yellow,
    /// On or off, never in between (relays, power strips).
    Switch,
    Pan,
    Tilt,
    Focus,
    Zoom,
    Strobe,
    ColorWheel,
    Gobo,
    /// How much haze or fog a machine puts out (23 Dec). Not a light: Master and Blackout leave it alone.
    Fog,
    /// A haze or fog machine's fan, which spreads the haze.
    Fan,
    #[default]
    Other,
}

impl Role {
    /// Light that adds up: scaled by the dimmer, the master and blackout.
    pub fn is_emitter(self) -> bool {
        use Role::*;
        matches!(self, Red | Green | Blue | White | WarmWhite | ColdWhite | Amber | Lime | Uv)
    }

    /// Part of a colour: an LED, or a filter in front of a white lamp.
    pub fn is_color(self) -> bool {
        self.is_emitter() || matches!(self, Role::Cyan | Role::Magenta | Role::Yellow)
    }

    /// Makes light on its own, so releasing a scene should turn it off.
    pub fn is_light(self) -> bool {
        self.is_emitter() || matches!(self, Role::Dimmer | Role::Switch)
    }

    /// Values in between mean something else (a gobo, a strobe mode), so jump instead of fading.
    pub fn jumps(self) -> bool {
        use Role::*;
        matches!(self, Switch | Strobe | ColorWheel | Gobo | Other)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Channel {
    pub name: String,
    pub role: Role,
    /// Value when nothing else has set it.
    #[serde(rename = "default")]
    pub default_value: u8,
    /// Set when this channel is the fine half of a 16-bit pair: the name of the coarse channel.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fine_of: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Profile {
    pub id: String,
    pub manufacturer: String,
    pub name: String,
    pub channels: Vec<Channel>,
}

impl Profile {
    /// A colour fixture without a dimmer channel gets a software one.
    pub fn needs_virtual_dimmer(&self) -> bool {
        self.channels.iter().any(|c| c.role.is_emitter())
            && !self.channels.iter().any(|c| c.role == Role::Dimmer)
    }

    pub fn validate(&self) -> Result<(), String> {
        let label = &self.name;
        if self.name.trim().is_empty() {
            return Err("A device type needs a name".into());
        }
        if self.channels.is_empty() || self.channels.len() > crate::UNIVERSE_SIZE {
            return Err(format!("{label} needs between 1 and 512 channels"));
        }
        for (i, channel) in self.channels.iter().enumerate() {
            let name = channel.name.trim();
            if name.is_empty() || name == VIRTUAL_DIMMER {
                return Err(format!("{label}: channel {} needs a different name", i + 1));
            }
            if self.channels[..i].iter().any(|c| c.name == channel.name) {
                return Err(format!("{label}: two channels are called {name}"));
            }
            if let Some(coarse) = &channel.fine_of {
                let found = self.channels.iter().find(|c| c.name == *coarse);
                if found.is_none_or(|c| c.fine_of.is_some() || c.name == channel.name) {
                    return Err(format!("{label}: {name} refers to a missing channel, {coarse}"));
                }
            }
        }
        Ok(())
    }
}

/// The built-in device types.
pub fn generic_profiles() -> Vec<Profile> {
    use Role::*;
    let profile = |id: &str, name: &str, channels: &[(&str, Role)]| Profile {
        id: format!("generic-{id}"),
        manufacturer: "Generic".into(),
        name: name.into(),
        channels: channels
            .iter()
            .map(|&(name, role)| Channel {
                name: name.into(),
                role,
                default_value: if matches!(role, Pan | Tilt) { 128 } else { 0 },
                fine_of: None,
            })
            .collect(),
    };
    let rgb = [("Red", Red), ("Green", Green), ("Blue", Blue)];
    let with = |before: &[(&'static str, Role)], after: &[(&'static str, Role)]| {
        [before, &rgb[..], after].concat()
    };
    let dimmer = [("Dimmer", Dimmer)];
    let mut head = profile(
        "moving-head",
        "Moving head (simple)",
        &[
            ("Pan", Pan),
            ("Pan fine", Pan),
            ("Tilt", Tilt),
            ("Tilt fine", Tilt),
            ("Dimmer", Dimmer),
            ("Strobe", Strobe),
            ("Red", Red),
            ("Green", Green),
            ("Blue", Blue),
            ("White", White),
        ],
    );
    for (fine, coarse) in [(1, "Pan"), (3, "Tilt")] {
        head.channels[fine].fine_of = Some(coarse.into());
        head.channels[fine].default_value = 0;
    }
    vec![
        profile("dimmer", "Dimmer / bulb", &dimmer),
        profile("switch", "Switch", &[("Switch", Switch)]),
        profile("rgb", "RGB", &with(&[], &[])),
        profile("rgbw", "RGBW", &with(&[], &[("White", White)])),
        profile("rgbaw", "RGBAW", &with(&[], &[("Amber", Amber), ("White", White)])),
        profile("drgb", "Dimmer + RGB", &with(&dimmer, &[])),
        profile("drgbw", "Dimmer + RGBW", &with(&dimmer, &[("White", White)])),
        profile("drgbaw", "Dimmer + RGBAW", &with(&dimmer, &[("Amber", Amber), ("White", White)])),
        profile("tunable-white", "Warm + cold white", &[("Warm white", WarmWhite), ("Cold white", ColdWhite)]),
        profile("hazer", "Hazer (haze + fan)", &[("Haze", Fog), ("Fan", Fan)]),
        head,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_profiles_are_valid_and_unique() {
        let profiles = generic_profiles();
        for (i, p) in profiles.iter().enumerate() {
            p.validate().unwrap();
            assert!(profiles[..i].iter().all(|other| other.id != p.id));
        }
        let needs = |id: &str| profiles.iter().find(|p| p.id == id).unwrap().needs_virtual_dimmer();
        assert!(needs("generic-rgb") && !needs("generic-drgb") && !needs("generic-dimmer"));
    }
}
