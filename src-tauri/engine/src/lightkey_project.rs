//! Reads Lightkey's own project file (`.lightkeyproj`), read-only.
//!
//! Lightkey does not document this file. It is a macOS "keyed archive": a binary property list
//! holding a flat list of objects that point at each other by number. The layout below was worked
//! out from three real projects made with Lightkey 5.9.1 and 6.2.1, all of one church, so anything that does not fit is
//! reported, never guessed.
//!
//! What it brings over: device types (Lightkey stores the full channel list of each, so no
//! library lookup is needed), lights with addresses and stage places, cues as scenes, and
//! presets as scenes if wanted.

use std::collections::{BTreeMap, HashMap};
use std::io::Cursor;

use plist::{Dictionary, Value};
use serde::Serialize;

use crate::profile::{Channel, Profile, Role, VIRTUAL_DIMMER};
use crate::show::{Action, Fixture, Look, MAX_COPIES, MidiMapping, Place, Preset, Scene, Shape, StageObject, Values, stack};

/// Everything the window needs to show what was found and build a show from it.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    /// Lightkey version that saved it.
    pub version: String,
    pub profiles: Vec<Profile>,
    pub fixtures: Vec<Fixture>,
    /// One per Lightkey cue, in the order of Lightkey's control panel buttons.
    pub cues: Vec<Scene>,
    /// Lightkey presets, the building blocks of cues. The scenes use them.
    pub presets: Vec<Preset>,
    /// What is drawn on Lightkey's stage besides the lights, as boxes, seen from the front. The label is a word for the window to translate:
    /// guitar, keys, drums, singer, speaker, person, platform, or empty (a line).
    pub stage: Vec<StageObject>,
    /// MIDI notes that start cues in Lightkey, now pointing at the scenes.
    pub midi: Vec<MidiMapping>,
    /// Things that came over differently, or not at all.
    pub notes: Vec<String>,
}

/// How to turn a Lightkey setting into a value for one channel.
#[derive(Clone, Debug, PartialEq)]
enum Meaning {
    /// `component` as Lightkey names it (Red, CoolWhite, …). `segment` counts from 0 for lights
    /// with several sections, like a bar.
    Color { component: String, segment: usize },
    Intensity { low: u8, high: u8, segment: usize },
    Shutter { open: u8, closed: u8 },
    Nothing,
}

struct Kind {
    profile: Profile,
    meanings: Vec<Meaning>,
}

impl Kind {
    fn has_dimmer(&self) -> bool {
        self.meanings.iter().any(|m| matches!(m, Meaning::Intensity { .. }))
    }
}

pub fn read(file: &[u8]) -> Result<Project, String> {
    let root = Value::from_reader(Cursor::new(file)).map_err(|_| not_a_project())?;
    let archive = Archive::new(&root).ok_or_else(not_a_project)?;
    let top = archive.top().ok_or_else(not_a_project)?;
    let mut project = Project { version: archive.text(top.get("appVersion")).unwrap_or_default(), ..Default::default() };

    // Device types, by Lightkey's id. Only the modes in use become LightUsher device types.
    let profiles: HashMap<String, &Dictionary> = archive
        .list(top.get("fixtureProfiles"))
        .into_iter()
        .filter_map(|p| Some((archive.uuid(p.get("UUID"))?, p)))
        .collect();
    let mut kinds: BTreeMap<(String, i64), Kind> = BTreeMap::new();

    let universes = archive.list(top.get("universes"));
    if universes.len() > crate::MAX_UNIVERSES {
        project.notes.push(format!(
            "The project has {} universes. LightUsher controls four, so only lights in the first four came over.",
            universes.len()
        ));
    }
    if universes.is_empty() {
        return Err("This Lightkey project has no lights in it".into());
    };

    // Lights, by Lightkey's id, to LightUsher fixture id.
    let mut ids: HashMap<String, String> = HashMap::new();
    let mut shared = vec![];
    for (index, universe) in universes.iter().take(crate::MAX_UNIVERSES).enumerate() {
    for light in archive.list(universe.get("fixtures")) {
        let (Some(uuid), Some(profile_uuid)) = (archive.uuid(light.get("UUID")), archive.uuid(light.get("fixtureProfileUUID")))
        else {
            continue;
        };
        let name = archive.text(light.get("shortName")).filter(|n| !n.trim().is_empty()).unwrap_or_else(|| "Light".into());
        let mode = archive.int(light.get("personalityIndex")).unwrap_or(0);
        let key = (profile_uuid.clone(), mode);
        if !kinds.contains_key(&key) {
            let Some(kind) = profiles.get(&profile_uuid).and_then(|p| kind(&archive, p, &profile_uuid, mode)) else {
                project.notes.push(format!("{name}: its device type could not be read, so it was left out."));
                continue;
            };
            kinds.insert(key.clone(), kind);
        }
        let address = archive.int(light.get("address")).map_or(0, |a| a + 1);
        if archive.int(light.get("instanceCount")).unwrap_or(1) > 1 {
            shared.push(name.clone());
        }
        let id = format!("lk-{}", &uuid[..8]);
        ids.insert(uuid, id.clone());
        project.fixtures.push(Fixture {
            id,
            name,
            description: String::new(),
            profile: kinds[&key].profile.id.clone(),
            universe: index as u8 + 1,
            address: u16::try_from(address).ok().filter(|a| (1..=512).contains(a)).unwrap_or(0),
            x: 0.5,
            y: 0.5,
            follows_master: !archive.bool(light.get("ignoresMasterIntensity")),
            house: false,
            out_of_order: false,
            limit: 100,
            shape: Shape::guess(&kinds[&key].profile.name),
            upright: false,
            dots: Default::default(),
            copies: Vec::new(),
            high: None,
            lands: None,
        });
    }
    }
    project.stage = place(&archive, &top, &ids, &mut project.fixtures);
    // Those drawn in every place they stand need no word.
    shared.retain(|name| project.fixtures.iter().any(|f| f.name == *name && f.copies.is_empty()));
    if !shared.is_empty() {
        project.notes.push(format!(
            "{} each stand for more than one light on the same address in Lightkey. LightUsher shows each as one.",
            join(&shared)
        ));
    }

    // What kind each fixture is, for working out channel values.
    let kind_of: HashMap<String, &Kind> = project
        .fixtures
        .iter()
        .filter_map(|f| Some((f.id.clone(), kinds.values().find(|k| k.profile.id == f.profile)?)))
        .collect();

    // Presets, by Lightkey's id: name, folder and what they set.
    let mut presets: HashMap<String, (String, Option<String>, Look)> = HashMap::new();
    let mut order = vec![];
    collect_presets(&archive, archive.get(top.get("rootPresetGroup")), None, &mut |dict, folder| {
        let (Some(uuid), Some(name)) = (archive.uuid(dict.get("UUID")), archive.text(dict.get("name"))) else {
            return;
        };
        let look = archive.data(dict.get("fpStore")).map(|store| look(store, &ids, &kind_of)).unwrap_or_default();
        order.push(uuid.clone());
        presets.insert(uuid, (name, folder, look));
    });
    // Presets that belong to one cue only ("ad hoc") are stored inside the cue, not in a folder.
    for cue in archive.objects_of("LXCue") {
        for preset in archive.list(cue.get("presets")) {
            if let Some(uuid) = archive.uuid(preset.get("UUID")) {
                presets.entry(uuid).or_insert_with(|| {
                    let name = archive.text(preset.get("name")).unwrap_or_default();
                    let look = archive.data(preset.get("fpStore")).map(|s| look(s, &ids, &kind_of)).unwrap_or_default();
                    (name, None, look)
                });
            }
        }
    }

    // Cues, ordered like the control panel buttons: by row, then left to right.
    let buttons = control_panel(&archive);
    // Each cue with the place and colour of its button.
    type Placed<'a> = (&'a Dictionary, Option<(f64, f64)>, Option<String>);
    let mut cues: Vec<Placed> = archive
        .objects_of("LXCue")
        .into_iter()
        .map(|cue| {
            let uuid = archive.uuid(cue.get("UUID"));
            let button = uuid.as_ref().and_then(|u| buttons.get(u));
            (cue, button.map(|b| b.0), button.and_then(|b| b.1.clone()))
        })
        .collect();
    cues.sort_by(|a, b| {
        let key = |p: &Option<(f64, f64)>| p.map_or((f64::MAX, f64::MAX), |(x, y)| (y, x));
        key(&a.1).partial_cmp(&key(&b.1)).unwrap_or(std::cmp::Ordering::Equal)
    });
    // Presets first, so that the scenes can use them. Presets in one folder share a colour.
    let mut folders: Vec<&Option<String>> = vec![];
    for uuid in &order {
        let (name, folder, look) = &presets[uuid];
        if is_ad_hoc(name) || look.is_empty() {
            continue;
        }
        if !folders.contains(&folder) {
            folders.push(folder);
        }
        let shade = PRESET_COLORS[folders.iter().position(|f| *f == folder).unwrap_or(0) % PRESET_COLORS.len()];
        project.presets.push(Preset {
            id: preset_id(uuid),
            name: match folder {
                Some(folder) => format!("{name} ({folder})"),
                None => name.clone(),
            },
            color: shade.into(),
            look: look.clone(),
        });
    }

    tell_apart(&mut project.presets);

    let mut overlaps = vec![];
    // Lightkey cue id to scene id, for the MIDI notes.
    let mut scene_of: HashMap<String, String> = HashMap::new();
    for (cue, _, color) in cues {
        let Some(uuid) = archive.uuid(cue.get("UUID")) else { continue };
        let name = archive.text(cue.get("name")).unwrap_or_else(|| "Cue".into());
        // Where two presets of a cue set the same light, the one lower in Lightkey's preset palette is on top, whatever their
        // order in the cue; what was set in the cue itself is on top of them all. Lightkey's guide does not say so. It is what the
        // cues of three real projects need for every preset in them to show (28 Dec 2026: with the cue's own order the green of
        // SERMON never came through; with that order turned round, others did not). LightUsher's later preset wins, so: sorted.
        // UNTESTED beside Lightkey itself, so a note names each cue it matters for.
        let mut used = vec![];
        let mut own = Look::new();
        let mut parts: Vec<String> = archive.list(cue.get("presets")).iter().filter_map(|p| archive.uuid(p.get("UUID"))).collect();
        parts.sort_by_key(|uuid| order.iter().position(|o| o == uuid));
        for uuid in parts {
            let Some((name, _, look)) = presets.get(&uuid) else { continue };
            if !is_ad_hoc(name) && !look.is_empty() {
                used.push(preset_id(&uuid));
            } else if is_ad_hoc(name) {
                for (fixture, values) in look {
                    own.entry(fixture.clone()).or_default().extend(values.clone());
                }
            }
        }
        let fade_in = archive.real(cue.get("fadeInDuration")).or_else(|| archive.real(cue.get("fadeDuration")));
        let scene = Scene {
            id: format!("lk-cue-{}", &uuid[..8]),
            name: name.clone(),
            color: color.as_deref().map_or("#9aa3ad", button_color).into(),
            fade: fade_in.unwrap_or(0.5).max(0.0) as f32,
            fade_out: archive.real(cue.get("fadeOutDuration")).map(|f| f.max(0.0) as f32),
            // Buttons on Lightkey's control panel that touch each other turn each other off.
            solo: true,
            presets: used,
            effects: vec![],
            look: own,
        };
        if let Some((top, under)) = overlap(&project.presets, &scene) {
            overlaps.push(format!(
                "In {name}, {top} is on top of {under} where both set the same lights. If it looks different from Lightkey, change it in the scene."
            ));
        }
        let result = stack(&project.presets, &scene);
        if let Some(same) = project.cues.iter().find(|s| s.name == name && stack(&project.presets, s) == result) {
            project.notes.push(format!("{name} is in Lightkey twice with the same lights. It came over once."));
            scene_of.insert(uuid, same.id.clone());
            continue;
        }
        let taken = project.cues.iter().filter(|s| s.name == name).count();
        scene_of.insert(uuid, scene.id.clone());
        project.cues.push(Scene { name: if taken > 0 { format!("{name} {}", taken + 1) } else { name }, ..scene });
    }

    project.notes.append(&mut overlaps);
    project.midi = midi_notes(&archive, &scene_of);
    if !project.midi.is_empty() {
        let name = |id: &str| project.cues.iter().find(|s| s.id == id).map_or("?", |s| s.name.as_str());
        let list: Vec<String> = project
            .midi
            .iter()
            .filter_map(|m| match &m.action {
                Action::FireScene { scene, .. } => Some(format!("note {} for {}", m.note, name(scene))),
                _ => None,
            })
            .collect();
        project.notes.push(format!(
            "MIDI notes came over too, so ProPresenter can start the scenes as it starts Lightkey's cues: {}.",
            list.join(", ")
        ));
    }
    project.profiles = kinds.into_values().map(|k| k.profile).collect();
    if project.fixtures.is_empty() {
        return Err("No lights could be read from this Lightkey project".into());
    }
    Ok(project)
}

fn not_a_project() -> String {
    "This is not a Lightkey project that LightUsher can read".into()
}

/// "White 09B1", "White 2D14": Lightkey tells presets apart by an id and lets them share a name; in a list nobody can. So those that
/// share one get the start of their id behind it, which stays the same each time the project comes in (Sam's idea, 28 Dec 2026).
fn tell_apart(presets: &mut [Preset]) {
    let mut count: HashMap<String, usize> = HashMap::new();
    for preset in presets.iter() { *count.entry(preset.name.clone()).or_default() += 1; }
    let mut taken: std::collections::HashSet<String> = count.keys().cloned().collect();
    for preset in presets {
        if count[&preset.name] < 2 { continue; }
        let id = preset.id.rsplit('-').next().unwrap_or_default().to_uppercase();
        let fresh = (4..=id.len()).map(|n| format!("{} {}", preset.name, &id[..n])).find(|name| !taken.contains(name));
        if let Some(fresh) = fresh {
            taken.insert(fresh.clone());
            preset.name = fresh;
        }
    }
}

/// Two presets of a scene that want something different from the same light, where it shows: the one on top, and the one under it.
fn overlap(presets: &[Preset], scene: &Scene) -> Option<(String, String)> {
    let used: Vec<&Preset> = scene.presets.iter().filter_map(|id| presets.iter().find(|p| p.id == *id)).collect();
    let mut found: Option<(String, String)> = None;
    for (at, under) in used.iter().enumerate() {
        for top in &used[at + 1..] {
            let clash = under.look.iter().any(|(light, values)| {
                values.iter().any(|(channel, value)| {
                    let own = scene.look.get(light).is_some_and(|v| v.contains_key(channel));
                    !own && top.look.get(light).and_then(|v| v.get(channel)).is_some_and(|other| other != value)
                })
            });
            if clash { found = Some((top.name.clone(), under.name.clone())); }
        }
    }
    found
}

/// One colour per preset folder, in order.
const PRESET_COLORS: [&str; 8] = ["#5b8cff", "#ffb84d", "#4ccb8a", "#e665b5", "#3fc1d9", "#ff7b54", "#a97bff", "#b5cf4f"];

fn preset_id(uuid: &str) -> String {
    format!("lk-preset-{}", &uuid[..8])
}

fn is_ad_hoc(name: &str) -> bool {
    name.starts_with("#####")
}

fn join(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// Builds the LightUsher device type for one mode of a Lightkey device type.
fn kind(archive: &Archive, profile: &Dictionary, uuid: &str, mode: i64) -> Option<Kind> {
    let personality = *archive.list(profile.get("personalities")).get(usize::try_from(mode).ok()?)?;
    let footprint = usize::try_from(archive.int(personality.get("footprint"))?).ok().filter(|f| (1..=512).contains(f))?;

    // Each channel can have several capabilities, some only valid when another channel is set a
    // certain way. Light that can be mixed wins, then intensity, then the shutter.
    let mut best: Vec<Option<(u8, &Dictionary)>> = vec![None; footprint];
    for capability in archive.list(personality.get("capabilities")) {
        let Some(channel) = archive.int(capability.get("channel")).and_then(|c| usize::try_from(c).ok()) else { continue };
        if channel >= footprint {
            continue;
        }
        let rank = match archive.class(capability) {
            Some("LXColorComponentCapability") => 4,
            Some("LXIntensityCapability") => 3,
            Some("LXShutterStrobeCapability") => 2,
            _ => 1,
        };
        if best[channel].is_none_or(|(r, _)| rank > r) {
            best[channel] = Some((rank, capability));
        }
    }

    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut channels = vec![];
    let mut meanings = vec![];
    for (index, found) in best.into_iter().enumerate() {
        let (name, role, default_value, meaning) = match found {
            Some((_, capability)) => channel(archive, capability, &mut seen),
            None => (format!("Channel {}", index + 1), Role::Other, 0, Meaning::Nothing),
        };
        channels.push(Channel { name, role, default_value, fine_of: None });
        meanings.push(meaning);
    }
    // Sections of a bar repeat the same names: number them all, "Red 1", "Red 2" …
    for name in seen.into_iter().filter(|(_, n)| *n > 1).map(|(name, _)| name) {
        for (n, channel) in channels.iter_mut().filter(|c| c.name == name).enumerate() {
            channel.name = format!("{name} {}", n + 1);
        }
    }
    let mut taken = HashMap::new();
    for channel in &mut channels {
        let count = taken.entry(channel.name.clone()).or_insert(0);
        *count += 1;
        if *count > 1 || channel.name == VIRTUAL_DIMMER {
            channel.name = format!("{} ({})", channel.name, count);
        }
    }

    let model = archive.text(profile.get("name")).unwrap_or_else(|| "Light".into());
    let mode_name = archive.text(personality.get("customName")).filter(|n| !n.trim().is_empty());
    let profile = Profile {
        id: format!("lightkey-{}-{mode}", &uuid[..8]),
        manufacturer: archive.text(profile.get("manufacturer")).unwrap_or_else(|| "Lightkey".into()),
        name: format!("{model} ({})", mode_name.unwrap_or_else(|| format!("{footprint} ch"))),
        channels,
    };
    profile.validate().ok()?;
    Some(Kind { profile, meanings })
}

fn channel(archive: &Archive, capability: &Dictionary, seen: &mut HashMap<String, usize>) -> (String, Role, u8, Meaning) {
    let settings: Vec<(u8, u8, Option<&Dictionary>)> = archive
        .list_values(capability.get("settings"))
        .into_iter()
        .filter_map(|setting| {
            let setting = archive.dict(Some(setting))?;
            let range = archive.dict(setting.get("$0"))?;
            // Stored as signed bytes: -1 is 255.
            let byte = |key: &str| archive.int(range.get(key)).map(|v| v as u8);
            Some((byte("$0")?, byte("$1")?, archive.dict(setting.get("params"))))
        })
        .collect();
    let param = |key: &str| settings.iter().find_map(|(.., p)| archive.text(p.and_then(|p| archive.field(p, key))));
    let mut count = |name: &str| {
        let n = seen.entry(name.to_string()).or_insert(0);
        *n += 1;
        *n - 1
    };
    match archive.class(capability) {
        Some("LXColorComponentCapability") => {
            let component = param("componentName").unwrap_or_default();
            let (name, role) = component_role(&component);
            let segment = count(name);
            (name.into(), role, 0, Meaning::Color { component, segment })
        }
        Some("LXIntensityCapability") => {
            let (low, high) = settings.first().map_or((0, 255), |&(l, h, _)| (l, h));
            let segment = count("Dimmer");
            ("Dimmer".into(), Role::Dimmer, 0, Meaning::Intensity { low, high, segment })
        }
        Some("LXShutterStrobeCapability") => {
            count("Strobe");
            let start = |mode: i64| {
                settings.iter().find(|(.., p)| archive.int(p.and_then(|p| archive.field(p, "mode"))) == Some(mode)).map(|s| s.0)
            };
            // Mode 1 is an open shutter, mode 0 a closed one. Starting open, or the light could
            // stay dark whatever the scenes do.
            let open = start(1).unwrap_or(0);
            ("Strobe".into(), Role::Strobe, open, Meaning::Shutter { open, closed: start(0).unwrap_or(0) })
        }
        class => {
            let custom = archive.text(capability.get("customName")).filter(|n| !n.trim().is_empty());
            let name = custom.unwrap_or_else(|| match class {
                Some("LXModeCapability") => "Mode".into(),
                Some(c) if c.contains("Pan") => "Pan".into(),
                Some(c) if c.contains("Tilt") => "Tilt".into(),
                Some(c) if c.contains("Zoom") => "Zoom".into(),
                Some(c) if c.contains("Focus") => "Focus".into(),
                Some(c) if c.contains("Gobo") => "Gobo".into(),
                Some(c) if c.contains("ColorWheel") => "Colour wheel".into(),
                _ => "Effect".into(),
            });
            let role = match name.as_str() {
                "Pan" => Role::Pan,
                "Tilt" => Role::Tilt,
                "Zoom" => Role::Zoom,
                "Focus" => Role::Focus,
                "Gobo" => Role::Gobo,
                "Colour wheel" => Role::ColorWheel,
                _ => Role::Other,
            };
            count(&name);
            // The setting Lightkey marks as the normal one, such as "RGBA Color".
            let normal = settings.iter().find(|(.., p)| archive.bool(p.and_then(|p| archive.field(p, "default")))).map_or(0, |s| s.0);
            (name, role, normal, Meaning::Nothing)
        }
    }
}

fn component_role(component: &str) -> (&'static str, Role) {
    match component {
        "Red" => ("Red", Role::Red),
        "Green" => ("Green", Role::Green),
        "Blue" => ("Blue", Role::Blue),
        "White" => ("White", Role::White),
        "CoolWhite" | "ColdWhite" => ("Cold white", Role::ColdWhite),
        "WarmWhite" => ("Warm white", Role::WarmWhite),
        "Amber" => ("Amber", Role::Amber),
        "Ultraviolet" | "UV" => ("UV", Role::Uv),
        "Lime" => ("Lime", Role::Lime),
        "Cyan" => ("Cyan", Role::Cyan),
        "Magenta" => ("Magenta", Role::Magenta),
        "Yellow" => ("Yellow", Role::Yellow),
        _ => ("Colour", Role::Other),
    }
}

/// The key a preset uses for a colour component's level, such as `coolWhite`.
fn component_key(component: &str) -> String {
    let mut chars = component.chars();
    chars.next().map(|c| c.to_ascii_lowercase().to_string() + chars.as_str()).unwrap_or_default()
}

/// What one preset sets, by LightUsher fixture id.
fn look(store: &[u8], ids: &HashMap<String, String>, kinds: &HashMap<String, &Kind>) -> Look {
    let Ok(Value::Dictionary(store)) = Value::from_reader(Cursor::new(store)) else { return Look::new() };
    let Some(containers) = store.get("umbrellaContainers").and_then(Value::as_dictionary) else { return Look::new() };
    let mut look = Look::new();
    for (uuid, container) in containers {
        let uuid: String = uuid.chars().filter(char::is_ascii_hexdigit).collect::<String>().to_lowercase();
        let (Some(id), Some(container)) = (ids.get(&uuid), container.as_dictionary()) else { continue };
        let Some(kind) = kinds.get(id) else { continue };
        let values = values(kind, container);
        if !values.is_empty() {
            look.insert(id.clone(), values);
        }
    }
    look
}

fn values(kind: &Kind, container: &Dictionary) -> Values {
    let features: Vec<&str> =
        container.get("definedFeatures").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_string).collect();
    let has = |feature: &str| features.contains(&feature);
    let base = container.get("fixtureContainer").and_then(Value::as_dictionary);
    let mut segments: Vec<Dictionary> = container
        .get("segmentContainers")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_dictionary)
        .map(|segment| {
            let mut merged = base.cloned().unwrap_or_default();
            merged.extend(segment.clone());
            merged
        })
        .collect();
    if segments.is_empty() {
        segments.push(base.cloned().unwrap_or_default());
    }
    let segment = |n: usize| segments.get(n).or(segments.last()).expect("at least one");
    let real = |d: &Dictionary, key: &str| d.get(key).and_then(|v| v.as_real().or_else(|| v.as_signed_integer().map(|i| i as f64)));
    let intensity = |d: &Dictionary| real(d, "intensity").unwrap_or(0.0).clamp(0.0, 1.0);

    // Without a dimmer channel, LightUsher dims with its virtual dimmer. Each section's own
    // brightness is then mixed into its colour.
    let virtual_dimmer = !kind.has_dimmer() && kind.profile.needs_virtual_dimmer();
    let brightest = segments.iter().map(intensity).fold(0.0, f64::max);
    let mut values = Values::new();
    for (channel, meaning) in kind.profile.channels.iter().zip(&kind.meanings) {
        let value = match meaning {
            Meaning::Color { component, segment: n } if has("Color") => {
                let s = segment(*n);
                let level = match component.as_str() {
                    "Red" | "Green" | "Blue" => {
                        let rgb = s.get("color").and_then(|c| match c {
                            Value::Array(parts) => parts.first().and_then(Value::as_unsigned_integer),
                            other => other.as_unsigned_integer(),
                        });
                        let shift = match component.as_str() {
                            "Red" => 32,
                            "Green" => 16,
                            _ => 0,
                        };
                        // Three 16-bit parts, red first.
                        rgb.map_or(0.0, |rgb| ((rgb >> shift) & 0xffff) as f64 / 65535.0)
                    }
                    other => real(s, &component_key(other)).unwrap_or(0.0).clamp(0.0, 1.0),
                };
                let scale = if virtual_dimmer && has("Intensity") && brightest > 0.0 { intensity(s) / brightest } else { 1.0 };
                Some(level * scale)
            }
            Meaning::Intensity { low, high, segment: n } if has("Intensity") => {
                let i = intensity(segment(*n));
                Some((*low as f64 + i * (*high as f64 - *low as f64)) / 255.0)
            }
            Meaning::Shutter { open, closed } if has("Shutter") => {
                let is_open = segment(0).get("shutterState").and_then(Value::as_signed_integer) == Some(1);
                Some(if is_open { *open as f64 } else { *closed as f64 } / 255.0)
            }
            _ => None,
        };
        if let Some(value) = value {
            values.insert(channel.name.clone(), (value * 255.0).round().clamp(0.0, 255.0) as u8);
        }
    }
    if virtual_dimmer && has("Intensity") {
        values.insert(VIRTUAL_DIMMER.into(), (brightest * 255.0).round() as u8);
    }
    values
}

/// Places the lights where they are on Lightkey's stage plan, spread over the LightUsher plan, and gives back what else is
/// drawn there, as boxes in the same places.
fn place(archive: &Archive, top: &Dictionary, ids: &HashMap<String, String>, fixtures: &mut [Fixture]) -> Vec<StageObject> {
    let mut points: HashMap<String, (f64, f64)> = HashMap::new();
    let mut more: HashMap<String, Vec<(f64, f64)>> = HashMap::new();
    let stages = archive.list(top.get("stages"));
    for item in stages.iter().flat_map(|s| archive.list(s.get("items"))) {
        if archive.class(item) != Some("LXFixtureStageItem") {
            continue;
        }
        let fixture = archive.dict(item.get("fixture"));
        let Some(id) = fixture.and_then(|f| archive.uuid(f.get("UUID"))).and_then(|u| ids.get(&u)) else { continue };
        if let Some(point) = archive.text(item.get("center")).and_then(|c| pair(&c)) {
            // One light can stand in several places: its first, and copies.
            if archive.int(item.get("instanceIndex")).unwrap_or(0) == 0 {
                points.insert(id.clone(), point);
            } else {
                more.entry(id.clone()).or_default().push(point);
            }
        }
    }
    if points.len() != fixtures.len() {
        // Some missing: lay them all out in rows rather than mixing two ways.
        let columns = (fixtures.len() as f32).sqrt().ceil().max(1.0) as usize;
        let rows = fixtures.len().div_ceil(columns);
        for (i, f) in fixtures.iter_mut().enumerate() {
            f.x = 0.1 + 0.8 * ((i % columns) as f32 + 0.5) / columns as f32;
            f.y = 0.15 + 0.7 * ((i / columns) as f32 + 0.5) / rows as f32;
        }
        return vec![];
    }
    let (xs, ys): (Vec<f64>, Vec<f64>) = points.values().chain(more.values().flatten()).copied().unzip();
    let span = |v: &[f64]| (v.iter().copied().fold(f64::MAX, f64::min), v.iter().copied().fold(f64::MIN, f64::max));
    let ((x0, x1), (y0, y1)) = (span(&xs), span(&ys));
    let size = (x1 - x0).max(y1 - y0).max(1.0);
    // Lightkey's plan has up as positive. LightUsher counts from the top.
    let put = |(x, y): (f64, f64)| ((0.5 + (x - (x0 + x1) / 2.0) / size * 0.85) as f32, (0.5 - (y - (y0 + y1) / 2.0) / size * 0.85) as f32);
    for f in fixtures {
        (f.x, f.y) = put(points[&f.id]);
        // Lightkey draws the stage from the front: up there is height. How far back a light hangs it does not know, so that view from
        // above starts out the same and is for the person to put right.
        f.high = Some(1.0 - f.y);
        f.copies = more.remove(&f.id).into_iter().flatten().take(MAX_COPIES).map(put).map(|(x, y)| Place { x, y, high: Some(1.0 - y) }).collect();
    }
    let mut drawn = vec![];
    for item in stages.iter().flat_map(|s| archive.list(s.get("items"))) {
        let Some(class) = archive.class(item).filter(|c| c.ends_with("CanvasItem")) else { continue };
        let (Some((x, y)), Some((width, height))) =
            (archive.text(item.get("center")).and_then(|c| pair(&c)), archive.text(item.get("unrotatedSize")).and_then(|c| pair(&c)))
        else {
            continue;
        };
        let art = archive.text(item.get("artworkIdentifier")).unwrap_or_default().to_lowercase();
        let label = match art.as_str() {
            a if a.contains("guitar") || a.contains("bass") => "guitar",
            a if a.contains("keyboard") || a.contains("piano") => "keys",
            a if a.contains("drum") => "drums",
            a if a.contains("singer") => "singer",
            a if a.contains("speaker") => "speaker",
            "" if class.contains("RoundRect") => "platform",
            "" => "",
            _ => "person",
        };
        // A line has no width of its own.
        let side = |v: f64| ((v / size * 0.85) as f32).clamp(0.006, 1.0);
        let ((x, y), width, height) = (put((x, y)), side(width), side(height));
        let (left, up) = ((x - width / 2.0).max(0.0), (y - height / 2.0).max(0.0));
        let (width, height) = ((x + width / 2.0).min(1.0) - left, (y + height / 2.0).min(1.0) - up);
        if width > 0.0 && height > 0.0 {
            drawn.push(StageObject { id: format!("lk-stage-{}", drawn.len() + 1), label: label.into(), x: left, y: up, width, height });
        }
    }
    drawn
}

/// "{-100, 117}" → (-100, 117)
fn pair(text: &str) -> Option<(f64, f64)> {
    let (x, y) = text.trim().trim_start_matches('{').trim_end_matches('}').split_once(',')?;
    Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
}

/// Control panel buttons, by cue id: their place and colour name.
fn control_panel(archive: &Archive) -> HashMap<String, ((f64, f64), Option<String>)> {
    let mut buttons = HashMap::new();
    for button in archive.objects_of("LXCpanButton") {
        let cue = archive.dict(button.get("cue")).and_then(|c| archive.uuid(c.get("UUID")));
        let rect = archive.text(button.get("rect"));
        let origin = rect.as_deref().and_then(|r| pair(r.trim_start_matches('{').split('}').next()?));
        if let (Some(cue), Some(origin)) = (cue, origin) {
            buttons.entry(cue).or_insert((origin, archive.text(button.get("colorName"))));
        }
    }
    buttons
}

fn button_color(name: &str) -> &'static str {
    match name {
        "Red" => "#f2555a",
        "Orange" => "#ff7b54",
        "Yellow" => "#ffb84d",
        "Green" => "#4ccb8a",
        "Turquoise" | "Teal" | "Cyan" => "#3fc1d9",
        "Blue" => "#5b8cff",
        "Indigo" => "#7a6cff",
        "Purple" | "Violet" => "#a97bff",
        "Pink" | "Magenta" => "#e665b5",
        _ => "#9aa3ad",
    }
}

/// Lightkey's MIDI note triggers for cues. Any channel: Lightkey's own channel field did not match
/// the channel in its message type in the projects seen, so it is not relied on.
fn midi_notes(archive: &Archive, scene_of: &HashMap<String, String>) -> Vec<MidiMapping> {
    let mut found: Vec<MidiMapping> = vec![];
    for binding in archive.objects_of("LXBinding") {
        let trigger = archive.dict(binding.get("trigger"));
        let action = archive.dict(binding.get("action"));
        let params = action.and_then(|a| archive.dict(a.get("params")));
        let (Some(trigger), Some(params)) = (trigger, params) else { continue };
        if archive.class(trigger) != Some("LXMIDITrigger") {
            continue;
        }
        let Some(note) = archive.int(trigger.get("note")).and_then(|n| u8::try_from(n).ok()).filter(|n| *n <= 127) else {
            continue;
        };
        let id = archive.field(params, "cueUUID");
        let cue: String = archive.uuid(id).or_else(|| archive.text(id)).unwrap_or_default().chars().filter(char::is_ascii_hexdigit).collect();
        let Some(scene) = scene_of.get(&cue.to_lowercase()) else { continue };
        // Pressing a slide again should not turn the lights off, so the scene is turned on, not switched.
        let mapping = MidiMapping { kind: crate::show::MidiKind::Note, note, channel: None, action: Action::FireScene { scene: scene.clone(), fade: None } };
        if !found.contains(&mapping) {
            found.push(mapping);
        }
    }
    found
}

fn collect_presets<'a>(
    archive: &'a Archive,
    node: Option<&'a Dictionary>,
    folder: Option<String>,
    each: &mut impl FnMut(&'a Dictionary, Option<String>),
) {
    let Some(node) = node else { return };
    for child in archive.list(node.get("childNodes")) {
        match archive.class(child) {
            Some("LXPreset") => each(child, folder.clone()),
            Some(class) if class.contains("PresetGroup") => {
                collect_presets(archive, Some(child), archive.text(child.get("name")), each)
            }
            _ => {}
        }
    }
}

/// A keyed archive: objects that refer to each other by number.
struct Archive<'a> {
    objects: &'a [Value],
    top: &'a Dictionary,
}

impl<'a> Archive<'a> {
    fn new(root: &'a Value) -> Option<Self> {
        let root = root.as_dictionary()?;
        if root.get("$archiver").and_then(Value::as_string) != Some("NSKeyedArchiver") {
            return None;
        }
        Some(Self { objects: root.get("$objects")?.as_array()?, top: root.get("$top")?.as_dictionary()? })
    }

    fn top(&self) -> Option<Dictionary> {
        // The project's own fields sit directly in `$top`.
        self.top.get("universes").map(|_| self.top.clone())
    }

    /// Follows a reference.
    fn get(&self, value: Option<&'a Value>) -> Option<&'a Dictionary> {
        self.dict(value)
    }

    fn resolve(&self, value: Option<&'a Value>) -> Option<&'a Value> {
        match value? {
            Value::Uid(uid) => {
                let object = self.objects.get(usize::try_from(uid.get()).ok()?)?;
                (object.as_string() != Some("$null")).then_some(object)
            }
            other => Some(other),
        }
    }

    fn dict(&self, value: Option<&'a Value>) -> Option<&'a Dictionary> {
        self.resolve(value)?.as_dictionary()
    }

    /// A field of an archived dictionary, which keeps its keys and values in two lists.
    fn field(&self, dict: &'a Dictionary, key: &str) -> Option<&'a Value> {
        let (Some(keys), Some(values)) = (dict.get("NS.keys").and_then(Value::as_array), dict.get("NS.objects").and_then(Value::as_array))
        else {
            return dict.get(key);
        };
        keys.iter().position(|k| self.text(Some(k)).as_deref() == Some(key)).and_then(|i| values.get(i))
    }

    fn class(&self, dict: &'a Dictionary) -> Option<&'a str> {
        self.dict(dict.get("$class"))?.get("$classname")?.as_string()
    }

    fn list_values(&self, value: Option<&'a Value>) -> Vec<&'a Value> {
        let Some(dict) = self.dict(value) else { return vec![] };
        dict.get("NS.objects").and_then(Value::as_array).into_iter().flatten().filter_map(|v| self.resolve(Some(v))).collect()
    }

    fn list(&self, value: Option<&'a Value>) -> Vec<&'a Dictionary> {
        self.list_values(value).into_iter().filter_map(Value::as_dictionary).collect()
    }

    fn objects_of(&self, class: &str) -> Vec<&'a Dictionary> {
        self.objects.iter().filter_map(Value::as_dictionary).filter(|d| self.class(d) == Some(class)).collect()
    }

    fn text(&self, value: Option<&'a Value>) -> Option<String> {
        match self.resolve(value)? {
            Value::String(s) => Some(s.clone()),
            Value::Dictionary(d) => d.get("NS.string").and_then(Value::as_string).map(str::to_string),
            _ => None,
        }
    }

    fn uuid(&self, value: Option<&'a Value>) -> Option<String> {
        let bytes = self.dict(value)?.get("NS.uuidbytes")?.as_data()?;
        Some(bytes.iter().map(|b| format!("{b:02x}")).collect())
    }

    fn data(&self, value: Option<&'a Value>) -> Option<&'a [u8]> {
        match self.resolve(value)? {
            Value::Data(d) => Some(d),
            Value::Dictionary(d) => d.get("NS.data")?.as_data(),
            _ => None,
        }
    }

    fn int(&self, value: Option<&'a Value>) -> Option<i64> {
        let value = self.resolve(value)?;
        value.as_signed_integer().or_else(|| value.as_real().filter(|r| r.fract() == 0.0).map(|r| r as i64))
    }

    fn real(&self, value: Option<&'a Value>) -> Option<f64> {
        let value = self.resolve(value)?;
        value.as_real().or_else(|| value.as_signed_integer().map(|i| i as f64))
    }

    fn bool(&self, value: Option<&'a Value>) -> bool {
        self.resolve(value).and_then(Value::as_boolean).unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind(meanings: Vec<(&str, Role, Meaning)>) -> Kind {
        let channels = meanings.iter().map(|(n, r, _)| Channel { name: (*n).into(), role: *r, ..Default::default() }).collect();
        Kind {
            profile: Profile { id: "t".into(), manufacturer: "T".into(), name: "T".into(), channels },
            meanings: meanings.into_iter().map(|(.., m)| m).collect(),
        }
    }

    fn color(component: &str, segment: usize) -> Meaning {
        Meaning::Color { component: component.into(), segment }
    }

    fn container(features: &[&str], segments: Vec<Dictionary>) -> Dictionary {
        let mut d = Dictionary::new();
        d.insert("definedFeatures".into(), Value::Array(features.iter().map(|f| Value::String((*f).into())).collect()));
        d.insert("fixtureContainer".into(), Value::Dictionary(Dictionary::new()));
        d.insert("segmentContainers".into(), Value::Array(segments.into_iter().map(Value::Dictionary).collect()));
        d
    }

    fn segment(intensity: Option<f64>, rgb: Option<u64>, extra: &[(&str, f64)]) -> Dictionary {
        let mut d = Dictionary::new();
        if let Some(i) = intensity {
            d.insert("intensity".into(), Value::Real(i));
        }
        if let Some(c) = rgb {
            d.insert("color".into(), Value::Array(vec![Value::Integer(c.into())]));
        }
        for (k, v) in extra {
            d.insert((*k).into(), Value::Real(*v));
        }
        d
    }

    #[test]
    fn colour_is_three_16_bit_parts() {
        let par = kind(vec![
            ("Red", Role::Red, color("Red", 0)),
            ("Green", Role::Green, color("Green", 0)),
            ("Blue", Role::Blue, color("Blue", 0)),
            ("Amber", Role::Amber, color("Amber", 0)),
            ("Dimmer", Role::Dimmer, Meaning::Intensity { low: 0, high: 255, segment: 0 }),
        ]);
        // Light blue as Lightkey stores it.
        let c = container(&["Color", "Intensity"], vec![segment(Some(0.4), Some(0x8080_aaaa_ffff), &[("amber", 1.0)])]);
        let v = values(&par, &c);
        assert_eq!((v["Red"], v["Green"], v["Blue"], v["Amber"], v["Dimmer"]), (128, 170, 255, 255, 102));
    }

    #[test]
    fn only_what_the_preset_defines_is_set() {
        let par = kind(vec![
            ("Red", Role::Red, color("Red", 0)),
            ("Dimmer", Role::Dimmer, Meaning::Intensity { low: 0, high: 250, segment: 0 }),
            ("Strobe", Role::Strobe, Meaning::Shutter { open: 32, closed: 0 }),
        ]);
        let v = values(&par, &container(&["Intensity"], vec![segment(Some(1.0), None, &[])]));
        assert_eq!(v, Values::from([("Dimmer".into(), 250)]));
        // A missing intensity is zero, as in Lightkey's "0%" preset.
        let v = values(&par, &container(&["Intensity", "Shutter"], vec![Dictionary::new()]));
        assert_eq!((v["Dimmer"], v["Strobe"]), (0, 0));
        let mut open = Dictionary::new();
        open.insert("shutterState".into(), Value::Integer(1.into()));
        assert_eq!(values(&par, &container(&["Shutter"], vec![open]))["Strobe"], 32);
    }

    #[test]
    fn sections_without_a_dimmer_use_the_virtual_one() {
        let bar = kind(vec![
            ("Red 1", Role::Red, color("Red", 0)),
            ("Red 2", Role::Red, color("Red", 1)),
            ("Red 3", Role::Red, color("Red", 2)),
        ]);
        let red = Some(0xffff_0000_0000);
        let c = container(
            &["Color", "Intensity"],
            vec![segment(Some(0.5), red, &[]), segment(Some(0.25), red, &[]), segment(Some(0.5), red, &[])],
        );
        let v = values(&bar, &c);
        assert_eq!((v[VIRTUAL_DIMMER], v["Red 1"], v["Red 2"], v["Red 3"]), (128, 255, 128, 255));
        // One section given for a light with three: it applies to all.
        let v = values(&bar, &container(&["Color"], vec![segment(None, red, &[])]));
        assert_eq!((v["Red 1"], v["Red 3"]), (255, 255));
        assert!(!v.contains_key(VIRTUAL_DIMMER));
    }

    #[test]
    fn reads_positions_and_names() {
        assert_eq!(pair("{-100, 117}"), Some((-100.0, 117.0)));
        assert_eq!(pair("{{125, 31}, {120, 36}}".trim_start_matches('{').split('}').next().unwrap()), Some((125.0, 31.0)));
        assert_eq!(component_key("CoolWhite"), "coolWhite");
        assert_eq!(join(&["B3".into(), "B4".into(), "B5".into()]), "B3, B4 and B5");
    }

    #[test]
    fn imports_four_universes_and_warns_about_the_fifth() {
        fn dict(entries: Vec<(&str, Value)>) -> Value {
            Value::Dictionary(entries.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
        }
        fn list(items: Vec<Value>) -> Value { dict(vec![("NS.objects", Value::Array(items))]) }
        fn uuid(n: u8) -> Value { dict(vec![("NS.uuidbytes", Value::Data(vec![n; 16]))]) }
        let profile = dict(vec![("UUID", uuid(9)), ("personalities", list(vec![dict(vec![("footprint", Value::Integer(1.into()))])]))]);
        let universes = (1..=5).map(|n| dict(vec![("fixtures", list(vec![dict(vec![
            ("UUID", uuid(n)), ("fixtureProfileUUID", uuid(9)),
            ("shortName", Value::String(format!("Light {n}"))), ("address", Value::Integer(100.into()))
        ])]))])).collect();
        let root = dict(vec![
            ("$archiver", Value::String("NSKeyedArchiver".into())), ("$objects", Value::Array(vec![])),
            ("$top", dict(vec![("universes", list(universes)), ("fixtureProfiles", list(vec![profile]))]))
        ]);
        let mut bytes = Vec::new(); root.to_writer_binary(&mut bytes).unwrap();
        let project = read(&bytes).unwrap();
        assert_eq!(project.fixtures.iter().map(|f| (f.universe, f.address)).collect::<Vec<_>>(), [(1, 101), (2, 101), (3, 101), (4, 101)]);
        assert!(project.notes.iter().any(|n| n.contains("first four")));
    }

    #[test]
    fn refuses_other_files() {
        assert!(read(b"not a plist").is_err());
        let mut plain = Vec::new();
        Value::Dictionary(Dictionary::new()).to_writer_binary(&mut plain).unwrap();
        assert!(read(&plain).unwrap_err().contains("not a Lightkey project"));
    }

    /// Reads the church's own project when it is on this computer. It is kept out of Git.
    #[test]
    fn same_named_presets_can_be_told_apart() {
        let mut presets: Vec<Preset> = [("White", "09b113d2"), ("White", "2d14c4a5"), ("Red", "535c2d97"), ("White", "09b1ffff")]
            .map(|(name, id)| Preset { id: preset_id(id), name: name.into(), color: String::new(), look: Look::new() }).into();
        tell_apart(&mut presets);
        let names: Vec<&str> = presets.iter().map(|p| p.name.as_str()).collect();
        // Longer where the first four are the same.
        assert_eq!(names, ["White 09B1", "White 2D14", "Red", "White 09B1F"]);
    }

    #[test]
    fn a_note_names_presets_that_want_different_things_from_a_light() {
        let preset = |id: &str, red: u8| Preset {
            id: id.into(), name: id.into(), color: String::new(),
            look: [("a".to_owned(), [("Red".to_owned(), red)].into())].into(),
        };
        let presets = [preset("blue", 0), preset("green", 200), preset("also green", 200)];
        let mut scene = Scene { presets: vec!["blue".into(), "green".into()], ..Default::default() };
        assert_eq!(overlap(&presets, &scene), Some(("green".into(), "blue".into())));
        // What the cue sets itself is on top of both.
        scene.look = presets[0].look.clone();
        assert_eq!(overlap(&presets, &scene), None);
        scene = Scene { presets: vec!["green".into(), "also green".into()], ..Default::default() };
        assert_eq!(overlap(&presets, &scene), None);
    }

    /// The same church's project a week later (Lightkey 6.2.1). Its Sermon has two presets for the same eight lights.
    #[test]
    fn the_green_of_the_sermon_shows() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../reference/lightkey/Default 27 Dec.lightkeyproj");
        let Ok(file) = std::fs::read(path) else { return };
        let project = read(&file).unwrap();
        assert_eq!((project.cues.len(), project.presets.len()), (8, 40));
        let names: std::collections::HashSet<&str> = project.presets.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names.len(), 40, "every preset has a name of its own");
        let id = |n: &str| &project.fixtures.iter().find(|f| f.name == n).unwrap().id;
        let sermon = project.cues.iter().find(|c| c.name == "SERMON").unwrap();
        let look = stack(&project.presets, sermon);
        for light in ["P5", "P6", "P7", "P8", "P13", "P14"] {
            assert_eq!((look[id(light)]["Red"], look[id(light)]["Green"], look[id(light)]["Blue"]), (204, 255, 0), "{light}");
        }
        assert_eq!(look[id("P2")]["Blue"], 255, "the front stays white");
        assert_eq!(project.notes.iter().filter(|n| n.contains("is on top of")).count(), 1, "{:?}", project.notes);
        let labels: Vec<&str> = project.stage.iter().map(|o| o.label.as_str()).filter(|l| !l.is_empty()).collect();
        assert_eq!(labels, ["guitar", "platform", "keys", "singer", "drums", "guitar", "speaker", "singer", "guitar"]);
        assert_eq!(project.stage.len(), 16);
        assert!(project.stage.iter().all(|o| o.x >= 0.0 && o.y >= 0.0 && o.x + o.width <= 1.001 && o.y + o.height <= 1.001), "on the plan");
        let twice: Vec<&str> = project.fixtures.iter().filter(|f| f.copies.len() == 1).map(|f| f.name.as_str()).collect();
        assert_eq!(twice, ["B3", "B4", "B5", "B6"]);
        let high = |n: &str| project.fixtures.iter().find(|f| f.name == n).unwrap().high.unwrap();
        assert!(high("P2") > high("P5") && high("P5") > high("B1") && high("B1") > high("B7"), "the front row hangs highest, the house lights are drawn lowest");
    }

    #[test]
    fn reads_the_church_project() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../reference/lightkey/Default.lightkeyproj");
        let Ok(file) = std::fs::read(path) else { return };
        let project = read(&file).unwrap();
        assert_eq!(project.version, "5.9.1");
        assert_eq!(project.fixtures.len(), 32);
        assert_eq!(project.profiles.len(), 5);
        let names: Vec<&str> = project.cues.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["BLACK OUT", "WALK IN", "VIDEO", "WORSHIP", "SERMON", "WALK OUT", "HOUSE ON"]);
        let by_name = |n: &str| project.fixtures.iter().find(|f| f.name == n).unwrap();
        assert_eq!((by_name("B3").address, by_name("P2").address, by_name("P14").address), (1, 20, 200));
        for f in &project.fixtures {
            assert!((0.0..=1.0).contains(&f.x) && (0.0..=1.0).contains(&f.y), "{} off the plan", f.name);
        }
        // House lights at the back, the stage in front.
        assert!(by_name("B7").y > by_name("P2").y);
        let house = project.cues.iter().find(|c| c.name == "HOUSE ON").unwrap();
        let look_of = |scene: &Scene| stack(&project.presets, scene);
        assert_eq!(look_of(house)[&by_name("B7").id]["Dimmer"], 250);
        assert_eq!((house.fade, house.fade_out), (0.5, Some(0.5)));
        // The Mega Hex PAR must start with its shutter open.
        let hex = project.profiles.iter().find(|p| p.name.starts_with("Mega Hex PAR")).unwrap();
        assert_eq!(hex.channels.iter().find(|c| c.role == Role::Strobe).unwrap().default_value, 32);
        let bar = project.profiles.iter().find(|p| p.name.starts_with("Ultra Hex Bar 6")).unwrap();
        assert_eq!(bar.channels.len(), 18);
        assert_eq!(bar.channels[6].name, "Red 2");
        let shapes = |shape| project.fixtures.iter().filter(|f| f.shape == shape).count();
        assert_eq!((shapes(Shape::Bar), shapes(Shape::Strip)), (2, 0));
        assert!(shapes(Shape::Small) > 0 && shapes(Shape::Round) > 0);
        let blackout = project.cues.iter().find(|c| c.name == "BLACK OUT").unwrap();
        assert!(look_of(blackout).values().all(|v| v.iter().all(|(k, &l)| k == "Strobe" || l == 0)));
        assert_eq!(project.presets.len(), 27);
        // Cues are built from presets, which every scene can share.
        assert!(project.cues.iter().all(|c| c.presets.iter().all(|id| project.presets.iter().any(|p| p.id == *id))));
        assert!(project.cues.iter().filter(|c| !c.presets.is_empty()).count() >= 5);
        assert!(project.notes.iter().any(|n| n.contains("MIDI") && n.contains("note 4 for SERMON")), "{:?}", project.notes);
        let notes: Vec<u8> = project.midi.iter().map(|m| m.note).collect();
        assert_eq!(notes, [0, 1, 4, 5, 3]);
        let worship = project.cues.iter().find(|c| c.name == "WORSHIP").unwrap();
        // Note 3 points at the copy of WORSHIP that was left out, so it goes to the one kept.
        assert_eq!(project.midi[4].action, Action::FireScene { scene: worship.id.clone(), fade: None });
        for p in &project.profiles {
            p.validate().unwrap();
        }
    }
}
