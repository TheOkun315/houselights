//! Another model in a light's place: a broken light replaced, or the same one set to another mode. The light keeps its name,
//! its place on the plan and in groups, and what every scene and preset says about it is translated to the new channels.

use std::collections::BTreeSet;

use serde::Serialize;

use crate::color;
use crate::profile::{Channel, Profile, Role, VIRTUAL_DIMMER};
use crate::show::{Scene, Show, Values};

/// What came of it, to say in the window.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Retyped {
    /// How many scenes and presets were translated.
    pub scenes: usize,
    pub presets: usize,
    /// Channels of the old model whose settings could not come along, such as a gobo wheel: each model numbers its own.
    pub lost: Vec<String>,
}

impl Show {
    /// These lights are now of the type `to`.
    pub fn retype(&mut self, fixtures: &[String], to: &Profile) -> Result<Retyped, String> {
        to.validate()?;
        if self.profile(&to.id).is_none() {
            self.profiles.push(to.clone());
        }
        // The one the show has under that id: its lights use it already.
        let to = self.profile(&to.id).ok_or("This device type cannot be used")?;
        let (mut lost, mut scenes, mut presets) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
        for id in fixtures {
            let Some(at) = self.fixtures.iter().position(|f| f.id == *id) else { continue };
            let Some(from) = self.profile(&self.fixtures[at].profile) else { continue };
            if from.id == to.id { continue; }
            // Each scene as a whole, with what its presets give it: a colour in one and the brightness in another may
            // have to share one channel on the new light.
            let wanted: Vec<Option<Values>> = self.scenes.iter()
                .map(|scene| self.look_of(scene).get(id).map(|values| translate(values, &from, &to, &mut lost))).collect();
            self.fixtures[at].profile = to.id.clone();
            for preset in &mut self.presets {
                if let Some(values) = preset.look.get_mut(id) {
                    *values = translate(values, &from, &to, &mut lost);
                    presets.insert(preset.id.clone());
                }
                preset.look.retain(|_, values| !values.is_empty());
            }
            let own: Vec<Values> = self.scenes.iter()
                .map(|scene| scene.look.get(id).map(|values| translate(values, &from, &to, &mut lost)).unwrap_or_default()).collect();
            for (i, (wanted, own)) in wanted.into_iter().zip(own).enumerate() {
                let Some(wanted) = wanted else { continue };
                let given = self.look_of(&Scene { presets: self.scenes[i].presets.clone(), ..Default::default() }).remove(id).unwrap_or_default();
                // What the scene set itself, and wherever its presets alone would now give something else.
                let beyond: Values = wanted.into_iter().filter(|(name, value)| own.contains_key(name) || given.get(name) != Some(value)).collect();
                let scene = &mut self.scenes[i];
                if beyond.is_empty() { scene.look.remove(id); } else { scene.look.insert(id.clone(), beyond); }
                scenes.insert(scene.id.clone());
            }
        }
        Ok(Retyped { scenes: scenes.len(), presets: presets.len(), lost: lost.into_iter().collect() })
    }
}

/// The channels of a role, without the fine halves. A bar has several of the same: one for each section.
fn of(profile: &Profile, role: Role) -> Vec<&Channel> {
    profile.channels.iter().filter(|c| c.role == role && c.fine_of.is_none()).collect()
}

fn color_roles(profile: &Profile) -> Vec<Role> {
    let mut roles: Vec<Role> = vec![];
    for channel in profile.channels.iter().filter(|c| c.fine_of.is_none() && c.role.is_color()) {
        if !roles.contains(&channel.role) { roles.push(channel.role); }
    }
    roles
}

fn fine_of<'a>(profile: &'a Profile, coarse: &str) -> Option<&'a Channel> {
    profile.channels.iter().find(|c| c.fine_of.as_deref() == Some(coarse))
}

/// The same light, perhaps in another channel mode: names end with the mode in brackets.
fn same_model(a: &Profile, b: &Profile) -> bool {
    let model = |p: &Profile| p.name.split('(').next().unwrap_or_default().trim().to_lowercase();
    a.manufacturer == b.manufacturer && a.manufacturer != "Generic" && !model(a).is_empty() && model(a) == model(b)
}

/// Those of `all` that lie where number `at` of `count` does, along the light: a bar's eight reds are two for each of a
/// shorter bar's four, and all of them for a light with one.
fn along<T>(all: &[T], at: usize, count: usize) -> &[T] {
    let from = at * all.len() / count.max(1);
    let to = ((at + 1) * all.len()).div_ceil(count.max(1));
    &all[from..to.max(from + 1).min(all.len()).max(from)]
}

fn average(levels: impl Iterator<Item = f32>) -> Option<f32> {
    let (sum, count) = levels.fold((0.0, 0), |(sum, count), level| (sum + level, count + 1));
    (count > 0).then(|| sum / count as f32)
}

/// The same look for another model. Only what `values` sets: a preset that holds a colour goes on holding just a colour.
pub(crate) fn translate(values: &Values, from: &Profile, to: &Profile, lost: &mut BTreeSet<String>) -> Values {
    let mut out = Values::new();
    // Levels from 0 to 255, with the fine half as the fraction.
    let set = |c: &Channel| values.get(&c.name).map(|v| f32::from(*v) + fine_of(from, &c.name).and_then(|f| values.get(&f.name)).map_or(0.0, |f| f32::from(*f) / 256.0));
    let mut write = |name: &str, level: f32| {
        let level = level.clamp(0.0, 255.999);
        match fine_of(to, name) {
            Some(fine) => {
                out.insert(name.into(), level.floor() as u8);
                out.insert(fine.name.clone(), (level.fract() * 256.0) as u8);
            }
            None => { out.insert(name.into(), level.round().min(255.0) as u8); }
        }
    };

    let (old, new) = (color_roles(from), color_roles(to));
    let emits = |roles: &[Role]| roles.iter().any(|r| r.is_emitter());
    // The colour of this stretch of the old light and how bright its LEDs are, if the look sets it.
    let seen = |at: usize, count: usize| {
        let channels = |role: Role| of(from, role);
        let touched = old.iter().any(|r| along(&channels(*r), at, count).iter().any(|c| values.contains_key(&c.name)));
        touched.then(|| color::appearance(old.iter().filter_map(|r| {
            let level = average(along(&channels(*r), at, count).iter().map(|c| set(c).unwrap_or(c.default_value.into())))?;
            Some((*r, level))
        })))
    };

    // Brightness, for each dimmer or relay.
    let old_dimmers = [of(from, Role::Dimmer), of(from, Role::Switch)].concat();
    let dims: Vec<Option<f32>> = if from.needs_virtual_dimmer() {
        vec![values.get(VIRTUAL_DIMMER).map(|v| f32::from(*v))]
    } else {
        old_dimmers.iter().map(|c| set(c)).collect()
    };
    let new_dimmers = [of(to, Role::Dimmer), of(to, Role::Switch)].concat();
    let dimmer = |at: usize, count: usize| {
        let level = average(along(&dims, at, count).iter().filter_map(|d| *d))?;
        // Without LEDs of its own the new light has only the dimmer to show that the old one's were low.
        let glow = if emits(&old) && !emits(&new) { seen(at, count).map_or(1.0, |(_, glow)| glow) } else { 1.0 };
        Some(level * glow)
    };
    if to.needs_virtual_dimmer() {
        if let Some(level) = dimmer(0, 1) { write(VIRTUAL_DIMMER, level); }
    }
    for (i, channel) in new_dimmers.iter().enumerate() {
        let Some(level) = dimmer(i, new_dimmers.len()) else { continue };
        write(&channel.name, if channel.role != Role::Switch { level } else if level >= 128.0 { 255.0 } else { 0.0 });
    }

    // Colour. The same LEDs keep their very levels; others are mixed to look the same.
    let same = old.len() == new.len() && old.iter().all(|r| new.contains(r));
    // White LEDs alone cannot show a colour. Light is better than nearly none.
    let hues = [Role::Red, Role::Green, Role::Blue, Role::Cyan, Role::Magenta, Role::Yellow];
    let plain = !new.iter().any(|r| hues.contains(r));
    for role in &new {
        let channels = of(to, *role);
        for (i, channel) in channels.iter().enumerate() {
            let level = if old.is_empty() {
                // A plain lamp gave white light, and LEDs left alone would be dark.
                if dims.iter().all(Option::is_none) { continue; }
                color::mix([255.0; 3], &new).into_iter().find(|(r, _)| r == role).map(|(_, level)| level)
            } else {
                let Some((rgb, glow)) = seen(i, channels.len()) else { continue };
                // Ultraviolet is no colour that can be mixed.
                if same || *role == Role::Uv {
                    average(along(&of(from, *role), i, channels.len()).iter().map(|c| set(c).unwrap_or(c.default_value.into())))
                } else {
                    let glow = if role.is_emitter() { glow } else { 1.0 };
                    color::mix(if plain { [255.0; 3] } else { rgb }, &new).into_iter().find(|(r, _)| r == role).map(|(_, level)| level * glow)
                }
            };
            if let Some(level) = level { write(&channel.name, level); }
        }
    }

    for channel in to.channels.iter().filter(|c| c.fine_of.is_none()) {
        let candidates = of(from, channel.role);
        let source = match channel.role {
            Role::Pan | Role::Tilt | Role::Zoom | Role::Focus | Role::Fog | Role::Fan => {
                let nth = of(to, channel.role).iter().position(|c| c.name == channel.name).unwrap_or(0);
                candidates.get(nth).or(candidates.first())
            }
            // What these numbers mean differs from model to model, but not between two modes of the same light.
            Role::Strobe | Role::ColorWheel | Role::Gobo | Role::Other if same_model(from, to) => candidates.iter().find(|c| c.name == channel.name),
            _ => None,
        };
        if let Some(level) = source.and_then(|c| set(c)) { write(&channel.name, level); }
    }
    for channel in from.channels.iter().filter(|c| c.fine_of.is_none()) {
        let changed = values.get(&channel.name).is_some_and(|v| *v != channel.default_value);
        let kept = match channel.role {
            Role::Dimmer | Role::Switch => !new_dimmers.is_empty() || to.needs_virtual_dimmer(),
            role if role.is_color() => !new.is_empty(),
            Role::Strobe | Role::ColorWheel | Role::Gobo | Role::Other => same_model(from, to) && of(to, channel.role).iter().any(|c| c.name == channel.name),
            role => !of(to, role).is_empty(),
        };
        if changed && !kept { lost.insert(channel.name.clone()); }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::show::{Fixture, Preset, Scene};

    fn model(maker: &str, id: &str, channels: &[(&str, Role)]) -> Profile {
        Profile { id: id.into(), manufacturer: maker.into(), name: id.into(),
            channels: channels.iter().map(|(name, role)| Channel { name: (*name).into(), role: *role, ..Default::default() }).collect() }
    }

    fn set(values: &[(&str, u8)]) -> Values {
        values.iter().map(|(name, value)| ((*name).into(), *value)).collect()
    }

    fn into(values: &[(&str, u8)], from: &Profile, to: &Profile) -> (Values, Vec<String>) {
        let mut lost = BTreeSet::new();
        (translate(&set(values), from, to, &mut lost), lost.into_iter().collect())
    }

    const RGB: [(&str, Role); 3] = [("Red", Role::Red), ("Green", Role::Green), ("Blue", Role::Blue)];

    #[test]
    fn a_colour_looks_the_same_on_another_kind_of_light() {
        let par = model("A", "par", &[&[("Dim", Role::Dimmer)][..], &RGB, &[("Shutter", Role::Strobe)]].concat());
        let rgbw = model("B", "rgbw", &[&[("R", Role::Red), ("G", Role::Green), ("B", Role::Blue), ("W", Role::White)][..], &[("Master", Role::Dimmer), ("Strobe", Role::Strobe)]].concat());
        // White moves to the white LED; the strobe's number would mean something else there.
        assert_eq!(into(&[("Dim", 200), ("Red", 255), ("Green", 255), ("Blue", 255), ("Shutter", 90)], &par, &rgbw),
            (set(&[("Master", 200), ("R", 0), ("G", 0), ("B", 0), ("W", 255)]), vec!["Shutter".to_owned()]));
        // LEDs at half stay at half.
        assert_eq!(into(&[("Red", 128), ("Green", 0), ("Blue", 0)], &par, &rgbw).0, set(&[("R", 128), ("G", 0), ("B", 0), ("W", 0)]));
        // Only what was set: a preset of brightness stays one, and one of colour too.
        assert_eq!(into(&[("Dim", 90)], &par, &rgbw).0, set(&[("Master", 90)]));
        // To a light with no dimmer channel, and back.
        let plain = model("C", "plain", &RGB);
        let (there, _) = into(&[("Dim", 100), ("Red", 9), ("Green", 8), ("Blue", 7)], &par, &plain);
        assert_eq!(there, set(&[(VIRTUAL_DIMMER, 100), ("Red", 9), ("Green", 8), ("Blue", 7)]));
        let mut lost = BTreeSet::new();
        assert_eq!(translate(&there, &plain, &par, &mut lost), set(&[("Dim", 100), ("Red", 9), ("Green", 8), ("Blue", 7)]));
        // Filters instead of LEDs: full red is no cyan.
        let cmy = model("D", "cmy", &[("Dimmer", Role::Dimmer), ("C", Role::Cyan), ("M", Role::Magenta), ("Y", Role::Yellow)]);
        assert_eq!(into(&[("Dim", 255), ("Red", 255), ("Green", 0), ("Blue", 0)], &par, &cmy).0, set(&[("Dimmer", 255), ("C", 0), ("M", 255), ("Y", 255)]));
    }

    #[test]
    fn lamps_relays_bars_and_heads() {
        let lamp = model("A", "lamp", &[("Dimmer", Role::Dimmer)]);
        let relay = model("A", "relay", &[("On", Role::Switch)]);
        let par = model("B", "par", &[&[("Dim", Role::Dimmer)][..], &RGB].concat());
        assert_eq!(into(&[("Dimmer", 180)], &lamp, &par).0, set(&[("Dim", 180), ("Red", 255), ("Green", 255), ("Blue", 255)]), "a lamp's light is white");
        assert_eq!(into(&[("Dim", 255), ("Red", 128), ("Green", 0), ("Blue", 0)], &par, &lamp).0, set(&[("Dimmer", 128)]));
        assert_eq!(into(&[("Dim", 255), ("Red", 0), ("Green", 0), ("Blue", 0)], &par, &lamp).0, set(&[("Dimmer", 0)]), "black is dark");
        assert_eq!((into(&[("Dimmer", 100)], &lamp, &relay).0, into(&[("Dimmer", 200)], &lamp, &relay).0), (set(&[("On", 0)]), set(&[("On", 255)])));

        // Two sections to four, and to one that has a single colour.
        let two = model("C", "two", &[("R1", Role::Red), ("G1", Role::Green), ("R2", Role::Red), ("G2", Role::Green)]);
        let four = model("C", "four", &[("r1", Role::Red), ("g1", Role::Green), ("r2", Role::Red), ("g2", Role::Green), ("r3", Role::Red), ("g3", Role::Green), ("r4", Role::Red), ("g4", Role::Green)]);
        assert_eq!(into(&[("R1", 200), ("G1", 0), ("R2", 0), ("G2", 100)], &two, &four).0,
            set(&[("r1", 200), ("g1", 0), ("r2", 200), ("g2", 0), ("r3", 0), ("g3", 100), ("r4", 0), ("g4", 100)]));

        // One white for the whole bar, and a single light in the place of a bar: what all of it shows together.
        let bar = model("C", "bar", &[("R1", Role::Red), ("W1", Role::White), ("R2", Role::Red), ("W2", Role::White)]);
        let shared = model("C", "shared", &[("r1", Role::Red), ("r2", Role::Red), ("w", Role::White)]);
        assert_eq!(into(&[("R1", 200), ("W1", 255), ("R2", 0), ("W2", 0)], &bar, &shared).0, set(&[("r1", 200), ("r2", 0), ("w", 128)]));
        assert_eq!(into(&[("R1", 200)], &two, &four).0, set(&[("r1", 200), ("g1", 0), ("r2", 200), ("g2", 0)]), "a part of it stays a part");
        // Filters show how low the LEDs were only by the dimmer.
        let plain = model("D", "plain", &RGB);
        let cmy = model("D", "cmy", &[("Dimmer", Role::Dimmer), ("C", Role::Cyan), ("M", Role::Magenta), ("Y", Role::Yellow)]);
        assert_eq!(into(&[(VIRTUAL_DIMMER, 255), ("Red", 128), ("Green", 0), ("Blue", 0)], &plain, &cmy).0, set(&[("Dimmer", 128), ("C", 0), ("M", 255), ("Y", 255)]));
        let mut deep = model("D", "deep", &[("Int", Role::Dimmer), ("Int fine", Role::Dimmer)]);
        deep.channels[1].fine_of = Some("Int".into());
        let mut deeper = model("E", "deeper", &[("Level", Role::Dimmer), ("Level 2", Role::Dimmer)]);
        deeper.channels[1].fine_of = Some("Level".into());
        assert_eq!(into(&[("Int", 3), ("Int fine", 200)], &deep, &deeper).0, set(&[("Level", 3), ("Level 2", 200)]));

        let mut fine = model("D", "fine", &[("Pan", Role::Pan), ("Pan fine", Role::Pan), ("Gobo", Role::Gobo)]);
        fine.channels[1].fine_of = Some("Pan".into());
        fine.name = "Spot (16 ch)".into();
        let mut coarse = model("D", "coarse", &[("P", Role::Pan), ("Gobo", Role::Gobo)]);
        assert_eq!(into(&[("Gobo", 30)], &fine, &coarse), (Values::new(), vec!["Gobo".to_owned()]), "another light of the same maker");
        coarse.name = "Spot (8 ch)".into();
        assert_eq!(into(&[("Pan", 100), ("Pan fine", 77), ("Gobo", 30)], &fine, &coarse), (set(&[("P", 100), ("Gobo", 30)]), vec![]), "another mode of the same light");
        assert_eq!(into(&[("P", 100)], &coarse, &fine).0, set(&[("Pan", 100), ("Pan fine", 0)]));
    }

    #[test]
    fn scenes_and_presets_follow_the_light_and_others_stay() {
        let par = model("A", "par", &[&[("Dim", Role::Dimmer)][..], &RGB].concat());
        let new = model("B", "new", &[&RGB[..], &[("Master", Role::Dimmer)]].concat());
        let look = || crate::show::Look::from([("a".into(), set(&[("Dim", 50)])), ("b".into(), set(&[("Dim", 60)]))]);
        let mut show = Show {
            profiles: vec![par.clone()],
            fixtures: ["a", "b"].map(|id| Fixture { id: id.into(), name: id.into(), profile: "par".into(), address: 1, x: 0.3, ..Default::default() }).to_vec(),
            scenes: vec![Scene { id: "s".into(), name: "S".into(), look: look(), ..Default::default() }],
            presets: vec![Preset { id: "p".into(), name: "P".into(), look: look(), ..Default::default() }],
            ..Default::default()
        };
        let done = show.retype(&["a".into(), "gone".into()], &new).unwrap();
        assert_eq!(done, Retyped { scenes: 1, presets: 1, lost: vec![] });
        assert_eq!((show.fixtures[0].profile.as_str(), show.fixtures[0].x, show.fixtures[1].profile.as_str()), ("new", 0.3, "par"));
        for look in [&show.scenes[0].look, &show.presets[0].look] {
            assert_eq!((&look["a"], &look["b"]), (&set(&[("Master", 50)]), &set(&[("Dim", 60)])));
        }
        show.tidy().unwrap();
        assert_eq!(show.retype(&["a".into()], &new).unwrap(), Retyped::default(), "already that model");

        // Black in one preset, full in another: on a lamp, which has one channel for both, the scene has to say it is dark.
        let preset = |id: &str, values: &[(&str, u8)]| Preset { id: id.into(), name: id.into(), look: [("b".to_owned(), set(values))].into(), ..Default::default() };
        show.presets = vec![preset("black", &[("Red", 0), ("Green", 0), ("Blue", 0)]), preset("full", &[("Dim", 255)])];
        show.scenes = ["dark", "bright"].map(|id| Scene { id: id.into(), name: id.into(), presets: vec!["black".into(), "full".into()], ..Default::default() }).to_vec();
        show.scenes[1].presets.remove(0);
        let lamp = model("C", "lamp", &[("Dimmer", Role::Dimmer)]);
        show.retype(&["b".into()], &lamp).unwrap();
        assert_eq!((show.look_of(&show.scenes[0])["b"]["Dimmer"], show.look_of(&show.scenes[1])["b"]["Dimmer"]), (0, 255));
        assert!(show.scenes[1].look.is_empty(), "the preset still says it");
        assert!(show.retype(&["a".into()], &Profile::default()).is_err());
    }

    /// What a person sees of one light: its colour, times its dimmer.
    fn seen(show: &Show, values: &Values, fixture: &str) -> [f32; 3] {
        let mut show = show.clone();
        show.scenes = vec![Scene { id: "s".into(), name: "S".into(), look: [(fixture.to_owned(), values.clone())].into(), ..Default::default() }];
        show.presets.clear();
        show.cues.clear();
        let now = std::time::Instant::now();
        let mut rig = crate::rig::Rig::new(std::sync::Arc::new(show), now);
        rig.perform(&crate::show::Action::FireScene { scene: "s".into(), fade: Some(0.0) }, now);
        let view = &rig.view(None, now + std::time::Duration::from_secs(9)).fixtures[fixture];
        color::parse(&view.color).unwrap().map(|v| v * view.brightness)
    }

    #[test]
    fn every_built_in_type_shows_what_the_old_light_showed() {
        let show: Show = serde_json::from_str(include_str!("../../../examples/demo-church.json")).unwrap();
        let (mut tried, mut wrong) = (0, vec![]);
        for fixture in &show.fixtures {
            for to in crate::profile::generic_profiles() {
                let mut new = show.clone();
                new.retype(std::slice::from_ref(&fixture.id), &to).unwrap();
                new.clone().tidy().unwrap();
                let colors = color_roles(&to);
                if colors.is_empty() && !to.channels.iter().any(|c| c.role.is_light()) { continue; }
                for scene in &show.scenes {
                    let whole = Scene { look: show.look_of(scene), ..Default::default() };
                    let Some(values) = whole.look.get(&fixture.id) else { continue };
                    let after = new.scenes.iter().find(|s| s.id == scene.id).map(|s| new.look_of(s)).unwrap();
                    let (was, is) = (seen(&show, values, &fixture.id), seen(&new, after.get(&fixture.id).unwrap_or(&Values::new()), &fixture.id));
                    let bright = |c: [f32; 3]| c.into_iter().fold(0.0, f32::max);
                    // Another kind of LED is brighter or weaker, so only its colour has to match, and its brightness roughly.
                    let relay = !to.channels.iter().any(|c| c.role == Role::Dimmer) && to.channels.iter().any(|c| c.role == Role::Switch);
                    let near = if relay { (80.0..180.0).contains(&bright(was)) || (bright(was) >= 128.0) == (bright(is) >= 128.0) }
                        else if bright(was) < 1.0 { bright(is) < 1.0 }
                        else if !(0.6..=1.9).contains(&(bright(is) / bright(was))) { false }
                        else if !colors.contains(&Role::Red) || color_roles(&show.profile(&fixture.profile).unwrap()).is_empty() { true }
                        else { was.iter().zip(is).all(|(a, b)| (a / bright(was) - b / bright(is)).abs() < 0.1) };
                    tried += 1;
                    if !near { wrong.push(format!("{} → {}, {}: {was:?} → {is:?}", fixture.name, to.name, scene.name)); }
                }
            }
        }
        assert!(tried > 100, "{tried}");
        assert!(wrong.is_empty(), "{} of {tried} look different:\n{}", wrong.len(), wrong.iter().take(25).cloned().collect::<Vec<_>>().join("\n"));
    }
}
