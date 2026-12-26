//! Imports fixture files from the Open Fixture Library (open-fixture-library.org).
//!
//! One file can describe several modes. Each becomes its own device type.

use serde_json::{Map, Value};

use crate::profile::{Channel, Profile, Role};

/// One light from a file, with a device type for each of its modes.
#[derive(Debug)]
pub struct Light {
    pub manufacturer: String,
    pub name: String,
    pub short_name: String,
    /// Mode name and device type.
    pub modes: Vec<(String, Profile)>,
}

pub fn import(text: &str) -> Result<Vec<Profile>, String> {
    Ok(read(text, |_| None)?.modes.into_iter().map(|(_, profile)| profile).collect())
}

/// `manufacturer` looks up the proper name of a manufacturer key, such as "jb-systems".
pub fn read(text: &str, manufacturer: impl Fn(&str) -> Option<String>) -> Result<Light, String> {
    let file: Value = serde_json::from_str(text).map_err(|e| format!("Not a JSON file: {e}"))?;
    let modes = file["modes"].as_array().ok_or("Not an Open Fixture Library file: it has no modes")?;
    let name = file["name"].as_str().ok_or("Not an Open Fixture Library file: it has no name")?;
    let key = file["manufacturerKey"].as_str().unwrap_or_default();
    let manufacturer = match manufacturer(key) {
        Some(name) => name,
        None if key.is_empty() => "Imported".into(),
        None => title_case(key),
    };

    let mut light = Light {
        manufacturer: manufacturer.clone(),
        name: name.into(),
        short_name: file["shortName"].as_str().unwrap_or_default().into(),
        modes: vec![],
    };
    for mode in modes {
        let mode_name = mode["name"].as_str().unwrap_or("default");
        let mut id = format!("ofl-{}-{}-{}", slug(key), slug(name), slug(mode_name));
        // Some lights have modes such as "3-channel" and "3-channel+".
        while light.modes.iter().any(|(_, other)| other.id == id) {
            id.push_str("-b");
        }
        let profile = Profile {
            id,
            manufacturer: manufacturer.clone(),
            name: format!("{name} ({mode_name})"),
            channels: mode_channels(&file, mode)?,
        };
        profile.validate()?;
        light.modes.push((mode_name.into(), profile));
    }
    if light.modes.is_empty() { Err(format!("{name} has no modes")) } else { Ok(light) }
}

fn mode_channels(file: &Value, mode: &Value) -> Result<Vec<Channel>, String> {
    let empty = Map::new();
    let available = file["availableChannels"].as_object().unwrap_or(&empty);
    let templates = file["templateChannels"].as_object().unwrap_or(&empty);

    // Expand matrix blocks ("repeat these channels for every pixel") into plain channel names.
    let mut keys: Vec<Option<String>> = vec![];
    for entry in mode["channels"].as_array().ok_or("A mode has no channels")? {
        match entry {
            Value::String(key) => keys.push(Some(key.clone())),
            Value::Object(insert) => keys.extend(matrix_channels(file, insert)?),
            // Unused channels are written as null, but still take up an address.
            _ => keys.push(None),
        }
    }

    let mut channels: Vec<Channel> = vec![];
    for (i, key) in keys.iter().enumerate() {
        let found = key.as_ref().and_then(|key| {
            available
                .iter()
                .find_map(|(name, def)| resolve(name, def, key))
                .or_else(|| templates.iter().find_map(|(name, def)| resolve_template(name, def, key)))
        });
        let mut channel = found.unwrap_or_default();
        channel.name = key.clone().unwrap_or_else(|| format!("Unused {}", i + 1));
        channels.push(channel);
    }
    // A fine channel whose coarse half is not in this mode is just an ordinary channel.
    let names: Vec<String> = channels.iter().map(|c| c.name.clone()).collect();
    for channel in &mut channels {
        if channel.fine_of.as_ref().is_some_and(|coarse| !names.contains(coarse)) {
            channel.fine_of = None;
            channel.role = Role::Other;
        }
    }
    Ok(channels)
}

/// Matches `key` against a channel, or one of its fine aliases.
fn resolve(name: &str, definition: &Value, key: &str) -> Option<Channel> {
    let role = role(name, definition);
    if name == key {
        return Some(Channel { name: key.into(), role, default_value: default_value(definition), fine_of: None });
    }
    let fine = definition["fineChannelAliases"].as_array()?;
    // Only the first alias: a third byte (24-bit) is finer than anyone can see.
    (fine.first()?.as_str() == Some(key))
        .then(|| Channel { name: key.into(), role, default_value: 0, fine_of: Some(name.into()) })
}

/// Template channels are written like "Red $pixelKey" and used as "Red 1".
fn resolve_template(name: &str, definition: &Value, key: &str) -> Option<Channel> {
    let (before, after) = name.split_once("$pixelKey")?;
    let pixel = key.strip_prefix(before)?.strip_suffix(after);
    if let Some(pixel) = pixel {
        return resolve(&name.replace("$pixelKey", pixel), definition, key);
    }
    let alias = definition["fineChannelAliases"][0].as_str()?;
    let (before, after) = alias.split_once("$pixelKey")?;
    let pixel = key.strip_prefix(before)?.strip_suffix(after)?;
    Some(Channel {
        name: key.into(),
        role: role(name, definition),
        default_value: 0,
        fine_of: Some(name.replace("$pixelKey", pixel)),
    })
}

fn matrix_channels(file: &Value, insert: &Map<String, Value>) -> Result<Vec<Option<String>>, String> {
    let pixels: Vec<String> = match insert.get("repeatFor") {
        Some(Value::Array(list)) => list.iter().filter_map(|v| v.as_str().map(String::from)).collect(),
        Some(Value::String(order)) => matrix_pixels(&file["matrix"], order),
        _ => vec![],
    };
    if pixels.is_empty() {
        return Err("This fixture has a pixel layout that HouseLights cannot read".into());
    }
    let templates: Vec<Option<&str>> = insert
        .get("templateChannels")
        .and_then(Value::as_array)
        .ok_or("A pixel block has no channels")?
        .iter()
        .map(Value::as_str)
        .collect();
    let fill = |t: &Option<&str>, pixel: &String| t.map(|t| t.replace("$pixelKey", pixel));
    Ok(if insert.get("channelOrder").and_then(Value::as_str) == Some("perChannel") {
        templates.iter().flat_map(|t| pixels.iter().map(move |p| fill(t, p))).collect()
    } else {
        pixels.iter().flat_map(|p| templates.iter().map(move |t| fill(t, p))).collect()
    })
}

fn matrix_pixels(matrix: &Value, order: &str) -> Vec<String> {
    if order == "eachPixelGroup" {
        return matrix["pixelGroups"].as_object().map(|g| g.keys().cloned().collect()).unwrap_or_default();
    }
    // Named pixels, or numbered by size. Each is (x, y, z, name).
    let mut pixels: Vec<(usize, usize, usize, String)> = vec![];
    if let Some(levels) = matrix["pixelKeys"].as_array() {
        for (z, rows) in levels.iter().enumerate() {
            for (y, row) in rows.as_array().into_iter().flatten().enumerate() {
                for (x, key) in row.as_array().into_iter().flatten().enumerate() {
                    if let Some(key) = key.as_str() {
                        pixels.push((x, y, z, key.into()));
                    }
                }
            }
        }
    } else if let Some(count) = matrix["pixelCount"].as_array() {
        let size = |i: usize| count.get(i).and_then(Value::as_u64).unwrap_or(1).min(512) as usize;
        let used = (0..3).filter(|&i| size(i) > 1).count();
        for z in 0..size(2) {
            for y in 0..size(1) {
                for x in 0..size(0) {
                    if pixels.len() >= crate::UNIVERSE_SIZE {
                        return vec![];
                    }
                    let key = if used <= 1 {
                        (x + y + z + 1).to_string()
                    } else if size(2) == 1 {
                        format!("({}, {})", x + 1, y + 1)
                    } else {
                        format!("({}, {}, {})", x + 1, y + 1, z + 1)
                    };
                    pixels.push((x, y, z, key));
                }
            }
        }
    }
    match order {
        "eachPixelABC" => pixels.sort_by_key(|p| natural(&p.3)),
        // "eachPixelXYZ" means x changes fastest, then y, then z.
        "eachPixelXYZ" => pixels.sort_by_key(|p| (p.2, p.1, p.0)),
        "eachPixelXZY" => pixels.sort_by_key(|p| (p.1, p.2, p.0)),
        "eachPixelYXZ" => pixels.sort_by_key(|p| (p.2, p.0, p.1)),
        "eachPixelYZX" => pixels.sort_by_key(|p| (p.0, p.2, p.1)),
        "eachPixelZXY" => pixels.sort_by_key(|p| (p.1, p.0, p.2)),
        "eachPixelZYX" => pixels.sort_by_key(|p| (p.0, p.1, p.2)),
        _ => return vec![],
    }
    pixels.into_iter().map(|p| p.3).collect()
}

/// Sorts "2" before "10".
fn natural(text: &str) -> (u64, String) {
    (text.parse().unwrap_or(u64::MAX), text.to_string())
}

fn role(name: &str, definition: &Value) -> Role {
    let single = std::slice::from_ref(&definition["capability"]);
    let capabilities = definition["capabilities"].as_array().map_or(single, Vec::as_slice);
    let kind = |c: &Value| c["type"].as_str().unwrap_or_default().to_string();
    // "No function" ranges say nothing about the channel. Anything else mixed in with a colour or
    // dimmer range means the channel also does something besides brightness, which must not be
    // faded or scaled by the master.
    let mut useful = capabilities.iter().filter(|c| kind(c) != "NoFunction");
    let Some(first) = useful.next() else { return Role::Other };
    let wanted = kind(first);
    let uniform = useful.all(|c| kind(c) == wanted);
    match wanted.as_str() {
        "Intensity" if uniform => Role::Dimmer,
        "ColorIntensity" if uniform => match first["color"].as_str().unwrap_or_default() {
            "Red" => Role::Red,
            "Green" => Role::Green,
            "Blue" => Role::Blue,
            "White" => Role::White,
            "Warm White" => Role::WarmWhite,
            "Cold White" => Role::ColdWhite,
            "Amber" => Role::Amber,
            "Lime" => Role::Lime,
            "UV" => Role::Uv,
            "Cyan" => Role::Cyan,
            "Magenta" => Role::Magenta,
            "Yellow" => Role::Yellow,
            _ => Role::Other,
        },
        // A haze or fog machine's output; its fan or blower (a "Speed" channel named so).
        "Fog" | "FogOutput" if capabilities.iter().all(|c| matches!(kind(c).as_str(), "Fog" | "FogOutput" | "NoFunction")) => Role::Fog,
        "Speed" if uniform && ["fan", "blower", "ventilator"].iter().any(|w| name.to_lowercase().contains(w)) => Role::Fan,
        "Pan" if uniform => Role::Pan,
        "Tilt" if uniform => Role::Tilt,
        "Focus" if uniform => Role::Focus,
        "Zoom" if uniform => Role::Zoom,
        "ShutterStrobe" | "StrobeSpeed" => Role::Strobe,
        "ColorPreset" => Role::ColorWheel,
        "WheelSlot" | "WheelRotation" | "WheelShake" | "WheelSlotRotation" => {
            // Files leave the wheel out when it has the same name as the channel.
            let wheel = first["wheel"].as_str().unwrap_or(name).to_lowercase();
            if wheel.contains("color") || wheel.contains("colour") { Role::ColorWheel } else { Role::Gobo }
        }
        _ => Role::Other,
    }
}

/// Where the channel should sit when idle. A shutter that is shut at 0 would leave the fixture
/// dark however far its dimmer is raised, so such channels start in their "open" range.
fn default_value(definition: &Value) -> u8 {
    let explicit = match &definition["defaultValue"] {
        Value::Number(n) => n.as_f64().map(|n| scale(n, definition)),
        Value::String(s) => s.trim_end_matches('%').parse::<f64>().ok().map(|p| (p.clamp(0.0, 100.0) * 255.0 / 100.0).round() as u8),
        _ => None,
    };
    let Some(capabilities) = definition["capabilities"].as_array() else { return explicit.unwrap_or(0) };
    let range = |c: &Value| {
        let end = |i: usize| c["dmxRange"][i].as_f64().map(|n| scale(n, definition));
        Some((end(0)?, end(1)?))
    };
    let current = explicit.unwrap_or(0);
    let shut = capabilities.iter().any(|c| {
        c["shutterEffect"].as_str() == Some("Closed") && range(c).is_some_and(|(a, b)| (a..=b).contains(&current))
    });
    if !shut {
        return current;
    }
    let open = capabilities.iter().find(|c| c["shutterEffect"].as_str() == Some("Open"));
    open.and_then(range).map_or(current, |(a, _)| a)
}

/// Channels written with 16-bit values keep their high byte.
fn scale(value: f64, definition: &Value) -> u8 {
    let bits = match definition["dmxValueResolution"].as_str() {
        Some("8bit") => 8,
        Some("16bit") => 16,
        Some("24bit") => 24,
        _ => 8 * (1 + definition["fineChannelAliases"].as_array().map_or(0, Vec::len)),
    };
    // Files often give 8-bit numbers for 16-bit channels; those fit in a byte already.
    let shift = if value > 255.0 { bits - 8 } else { 0 };
    ((value as u64) >> shift).min(255) as u8
}

fn slug(text: &str) -> String {
    let words: Vec<String> = text
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(String::from)
        .collect();
    words.join("-")
}

fn title_case(key: &str) -> String {
    let words = key.split('-').map(|w| {
        let mut letters = w.chars();
        letters.next().map_or(String::new(), |c| c.to_uppercase().collect::<String>() + letters.as_str())
    });
    words.collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roles(profile: &Profile) -> Vec<Role> {
        profile.channels.iter().map(|c| c.role).collect()
    }

    #[test]
    fn imports_an_led_par_with_every_mode() {
        let modes = import(include_str!("../tests/ofl/slimpar-pro-h-usb.json")).unwrap();
        let counts: Vec<usize> = modes.iter().map(|m| m.channels.len()).collect();
        assert_eq!(counts, [6, 7, 12]);
        use Role::*;
        assert_eq!(roles(&modes[0]), [Red, Green, Blue, Amber, White, Uv]);
        assert_eq!(roles(&modes[1])[0], Dimmer);
    }

    #[test]
    fn imports_a_moving_head_with_fine_channels_and_an_open_shutter() {
        let modes = import(include_str!("../tests/ofl/auro-spot-300.json")).unwrap();
        let full = modes.last().unwrap();
        assert_eq!(full.channels.len(), 24);
        assert_eq!(full.channels[1].fine_of.as_deref(), Some("Pan"));
        assert_eq!(full.channels[0].default_value, 128);

        let head = &import(include_str!("../tests/ofl/intimidator-spot-260.json")).unwrap()[0];
        let role = |name: &str| head.channels.iter().find(|c| c.name == name).unwrap().role;
        assert_eq!(role("Color Wheel"), Role::ColorWheel);
        assert_eq!(role("Gobo Wheel"), Role::Gobo);
        assert_eq!(role("Dimmer"), Role::Dimmer);
        assert_eq!(head.channels.iter().find(|c| c.name == "Strobe").unwrap().default_value, 4);
    }

    #[test]
    fn a_hazer_has_haze_and_fan_channels() {
        let hazer = &import(include_str!("../tests/ofl/hurricane-haze-2d.json")).unwrap()[0];
        let role = |name: &str| hazer.channels.iter().find(|c| c.name == name).unwrap().role;
        assert_eq!(role("Haze Volume"), Role::Fog);
        assert_eq!(role("Blower Speed"), Role::Fan);
    }

    #[test]
    fn expands_pixel_fixtures() {
        let bar = &import(include_str!("../tests/ofl/led-kls-801.json")).unwrap()[0];
        assert_eq!(bar.channels.len(), 15, "{bar:#?}");
        let names: Vec<&str> = bar.channels[6..9].iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["Red 2", "Green 2", "Blue 2"]);
        assert_eq!(roles(bar)[6..9], [Role::Red, Role::Green, Role::Blue]);
    }

    #[test]
    fn a_closed_shutter_defaults_to_open() {
        let file = r#"{"name":"X","availableChannels":{"Shutter":{"capabilities":[
            {"dmxRange":[0,9],"type":"ShutterStrobe","shutterEffect":"Closed"},
            {"dmxRange":[10,20],"type":"ShutterStrobe","shutterEffect":"Open"}]}},
            "modes":[{"name":"1","channels":["Shutter",null]}]}"#;
        let profile = &import(file).unwrap()[0];
        assert_eq!(profile.channels[0].default_value, 10);
        assert_eq!(profile.channels[1].name, "Unused 2");
    }

    #[test]
    fn explains_files_it_cannot_use() {
        assert!(import("nonsense").unwrap_err().contains("JSON"));
        assert!(import("{}").unwrap_err().contains("Open Fixture Library"));
    }
}
