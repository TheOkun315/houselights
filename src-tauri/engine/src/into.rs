//! "Into other scenes": some lights, as they are now, into several scenes at once.
//!
//! Only where a scene uses the light and has it on: a light left out, or left off, was left so on purpose. What the
//! window lists and what is changed go by the same rule, [`shown`].

use serde::Serialize;

use crate::color::{self, Rgb};
use crate::profile::{Channel, Profile, Role, VIRTUAL_DIMMER};
use crate::show::{Look, Part, Show, Values, stack};

/// A scene that has at least one of the lights on, and what they show in it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct InScene {
    pub scene: String,
    /// The first light's.
    pub color: String,
    /// The darkest and the brightest of them, from 0 to 1.
    pub low: f32,
    pub high: f32,
}

struct Shown {
    rgb: Rgb,
    /// How bright the LEDs alone are: a colour light may be dimmed by its colours too.
    glow: f32,
    level: f32,
}

fn is_dimmer(role: Role) -> bool {
    matches!(role, Role::Dimmer | Role::Switch)
}

/// The channels of these kinds that `values` sets, without the fine halves.
fn set<'a>(profile: &'a Profile, values: &'a Values, wanted: fn(Role) -> bool) -> impl Iterator<Item = (&'a Channel, f32)> {
    profile.channels.iter().filter(move |c| c.fine_of.is_none() && wanted(c.role)).filter_map(|c| Some((c, f32::from(*values.get(&c.name)?))))
}

/// The light that these values make, or None when they leave it dark or say nothing about light.
fn shown(profile: &Profile, values: &Values) -> Option<Shown> {
    let relay = |role: Role, level: f32| if role != Role::Switch { level / 255.0 } else if level >= 128.0 { 1.0 } else { 0.0 };
    let dimmer = set(profile, values, is_dimmer).map(|(c, level)| relay(c.role, level))
        .chain(values.get(VIRTUAL_DIMMER).map(|v| f32::from(*v) / 255.0)).reduce(f32::max);
    let mut colors = set(profile, values, Role::is_color).map(|(c, level)| (c.role, level)).peekable();
    let (rgb, glow) = match (colors.peek().is_some(), dimmer) {
        (true, _) => color::appearance(colors),
        (false, Some(_)) => ([255.0; 3], 1.0),
        // Neither a colour nor a brightness: only haze and the like, which has none, counts as used.
        (false, None) => {
            let gives_light = profile.channels.iter().any(|c| c.role.is_color() || is_dimmer(c.role));
            let most = set(profile, values, |_| true).map(|(_, level)| level / 255.0).fold(0.0, f32::max);
            return (!gives_light && most > 0.0).then_some(Shown { rgb: [255.0; 3], glow: 1.0, level: most });
        }
    };
    let level = glow * dimmer.unwrap_or(1.0);
    (level > 0.0).then_some(Shown { rgb, glow, level })
}

/// Makes the channels of these kinds brighter or darker, with their fine halves. Relays stay as they are.
fn scale(profile: &Profile, values: &mut Values, wanted: fn(Role) -> bool, by: f32) {
    if (by - 1.0).abs() < 0.01 { return; }
    let channels: Vec<_> = set(profile, values, wanted).filter(|(c, _)| c.role != Role::Switch).map(|(c, level)| (c.name.clone(), level)).collect();
    for (name, level) in channels {
        let fine = profile.channels.iter().find(|c| c.fine_of.as_ref() == Some(&name)).map(|c| c.name.clone());
        let part = fine.as_ref().and_then(|f| values.get(f)).map_or(0.0, |v| f32::from(*v) / 256.0);
        let level = ((level + part) * by).clamp(0.0, 255.999);
        match fine {
            Some(fine) => {
                values.insert(name, level.floor() as u8);
                values.insert(fine, (level.fract() * 256.0) as u8);
            }
            None => { values.insert(name, level.round().min(255.0) as u8); }
        }
    }
    if wanted(Role::Dimmer) && let Some(level) = values.get_mut(VIRTUAL_DIMMER) {
        *level = (f32::from(*level) * by).round().clamp(0.0, 255.0) as u8;
    }
}

impl Show {
    fn profile_of(&self, fixture: &str) -> Option<Profile> {
        self.fixtures.iter().find(|f| f.id == fixture).and_then(|f| self.profile(&f.profile))
    }

    /// The scenes that have one of these lights on, in the show's order.
    pub fn scenes_using(&self, fixtures: &[String]) -> Vec<InScene> {
        let lights: Vec<_> = fixtures.iter().filter_map(|id| Some((id, self.profile_of(id)?))).collect();
        self.scenes.iter().filter_map(|scene| {
            let look = self.look_of(scene);
            let lit: Vec<Shown> = lights.iter().filter_map(|(id, profile)| shown(profile, look.get(*id)?)).collect();
            let [r, g, b] = lit.first()?.rgb.map(|v| v.round().clamp(0.0, 255.0) as u8);
            Some(InScene {
                scene: scene.id.clone(),
                color: format!("#{r:02x}{g:02x}{b:02x}"),
                low: lit.iter().map(|l| l.level).fold(1.0, f32::min),
                high: lit.iter().map(|l| l.level).fold(0.0, f32::max),
            })
        }).collect()
    }

    /// Puts the lights of `now` into these scenes, only what `parts` says of them. Presets stay as they are: a scene keeps
    /// on top of them what they do not give. Returns how many scenes changed.
    pub fn put_into(&mut self, scenes: &[String], now: &Look, parts: &[Part]) -> usize {
        let (bright, colored) = (parts.contains(&Part::Intensity), parts.contains(&Part::Color));
        let wanted = self.only(now.clone(), parts);
        let lights: Vec<_> = now.iter().filter_map(|(id, all)| Some((id, all, wanted.get(id)?, self.profile_of(id)?))).collect();
        let mut changed = 0;
        for i in 0..self.scenes.len() {
            if !scenes.contains(&self.scenes[i].id) { continue; }
            let mut full = self.look_of(&self.scenes[i]);
            for (id, all, wanted, profile) in &lights {
                let Some(had) = full.get_mut(*id) else { continue };
                let Some(then) = shown(profile, had) else { continue };
                let mut values = (*wanted).clone();
                // How bright a light is lies in its dimmer and in its LEDs. Taking over one of the two must not change the
                // other: a colour alone keeps the scene's brightness, a brightness alone comes out as it is now.
                let glow = color::appearance(set(profile, all, Role::is_color).map(|(c, level)| (c.role, level))).1;
                let has_color = set(profile, all, Role::is_color).next().is_some() && set(profile, had, Role::is_color).next().is_some();
                if has_color && colored && !bright {
                    // Black LEDs have no colour to take over.
                    if glow <= 0.0 { continue; }
                    scale(profile, &mut values, Role::is_emitter, then.glow / glow);
                } else if has_color && bright && !colored {
                    scale(profile, &mut values, is_dimmer, glow / then.glow);
                }
                had.extend(values);
            }
            let own = self.beyond(&self.scenes[i].presets, full);
            let scene = &mut self.scenes[i];
            // The same value in a preset and in the scene itself is no change.
            let before = stack(&self.presets, scene);
            let old = std::mem::replace(&mut scene.look, own);
            if stack(&self.presets, scene) == before { scene.look = old; } else { changed += 1; }
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::show::{Fixture, Preset, Scene};

    fn set(values: &[(&str, u8)]) -> Values {
        values.iter().map(|(name, value)| ((*name).to_owned(), *value)).collect()
    }

    fn show(profile: &str, looks: &[&[(&str, u8)]]) -> Show {
        let light = |id: &str| Fixture { id: id.into(), name: id.into(), profile: profile.into(), ..Default::default() };
        let scenes = looks.iter().enumerate().map(|(i, values)| Scene { id: i.to_string(), name: i.to_string(), look: [("a".to_owned(), set(values))].into(), ..Default::default() }).collect();
        Show { fixtures: vec![light("a"), light("b")], scenes, ..Default::default() }
    }

    fn all(show: &Show) -> Vec<String> {
        show.scenes.iter().map(|s| s.id.clone()).collect()
    }

    fn put(show: &mut Show, now: &[(&str, u8)], parts: &[Part]) -> (usize, Vec<Values>) {
        let changed = show.put_into(&all(show), &[("a".to_owned(), set(now))].into(), parts);
        (changed, show.scenes.iter().map(|s| show.look_of(s).remove("a").unwrap_or_default()).collect())
    }

    #[test]
    fn a_scene_keeps_what_was_not_asked_for() {
        let mut show = show("generic-dimmer", &[&[("Dimmer", 200)], &[], &[("Dimmer", 0)], &[("Dimmer", 200)]]);
        show.presets = vec![Preset { id: "full".into(), name: "full".into(), look: [("a".to_owned(), set(&[("Dimmer", 255)]))].into(), ..Default::default() }];
        show.scenes[0].look.insert("b".into(), set(&[("Dimmer", 90)]));
        show.scenes[1].look.clear();
        show.scenes[1].presets = vec!["full".into()];
        let lights = ["a".to_owned(), "b".to_owned()];
        let listed: Vec<_> = show.scenes_using(&lights).into_iter().map(|s| (s.scene, (s.low * 255.0).round(), (s.high * 255.0).round())).collect();
        assert_eq!(listed, [("0".to_owned(), 90.0, 200.0), ("1".to_owned(), 255.0, 255.0), ("3".to_owned(), 200.0, 200.0)], "not where they are off");

        let first: Vec<String> = all(&show)[..3].to_vec();
        let now: Look = [("a".to_owned(), set(&[("Dimmer", 150)]))].into();
        assert_eq!(show.put_into(&first, &now, &[Part::Intensity]), 2);
        let level = |show: &Show, i: usize| show.look_of(&show.scenes[i])["a"]["Dimmer"];
        assert_eq!([0, 1, 2, 3].map(|i| level(&show, i)), [150, 150, 0, 200], "off stays off, and the last was not asked for");
        assert_eq!(show.scenes[0].look["b"]["Dimmer"], 90);
        assert_eq!((show.scenes[1].presets.len(), show.presets[0].look["a"]["Dimmer"]), (1, 255), "it keeps its preset, and the preset its value");
        assert_eq!(show.put_into(&first, &now, &[Part::Intensity]), 0, "nothing new the second time");
        show.put_into(&first, &[("a".to_owned(), set(&[("Dimmer", 255)]))].into(), &[Part::Intensity]);
        assert!(show.scenes[1].look.is_empty(), "what the preset says already is left to it");
    }

    #[test]
    fn dark_is_dark_however_a_light_is_made_dark() {
        let dark: [(&str, &[(&str, u8)]); 5] = [
            ("generic-rgb", &[("Red", 0), ("Green", 0), ("Blue", 0)]),
            ("generic-rgb", &[("Red", 255), ("Green", 0), ("Blue", 0), (VIRTUAL_DIMMER, 0)]),
            ("generic-drgb", &[("Red", 0), ("Green", 0), ("Blue", 0), ("Dimmer", 255)]),
            ("generic-switch", &[("Switch", 100)]),
            ("generic-hazer", &[("Haze", 0), ("Fan", 0)]),
        ];
        for (profile, values) in dark {
            let mut show = show(profile, &[values]);
            assert!(show.profile(profile).is_some(), "{profile}");
            assert_eq!(show.scenes_using(&all(&show)), [], "{profile} {values:?}");
            assert!(show.scenes_using(&["a".into()]).is_empty(), "{profile} {values:?}");
            let everything = [Part::Intensity, Part::Color, Part::Position, Part::Other];
            let bright: Vec<_> = values.iter().map(|(name, _)| (*name, 255)).collect();
            assert_eq!(put(&mut show, &bright, &everything), (0, vec![set(values)]), "{profile}");
        }
        assert_eq!(show("generic-hazer", &[&[("Haze", 51)]]).scenes_using(&["a".into()]).len(), 1);
    }

    #[test]
    fn a_colour_alone_keeps_the_brightness_and_a_brightness_alone_the_colour() {
        // The scene is a dim red by its LEDs, the light now a full blue.
        let mut colored = show("generic-rgb", &[&[("Red", 128), ("Green", 0), ("Blue", 0), (VIRTUAL_DIMMER, 255)]]);
        let now = [("Red", 0), ("Green", 0), ("Blue", 255), (VIRTUAL_DIMMER, 100)];
        assert_eq!(put(&mut colored, &now, &[Part::Color]), (1, vec![set(&[("Red", 0), ("Green", 0), ("Blue", 128), (VIRTUAL_DIMMER, 255)])]));
        let mut brighter = show("generic-drgb", &[&[("Red", 128), ("Green", 0), ("Blue", 0), ("Dimmer", 255)]]);
        assert_eq!(put(&mut brighter, &[("Red", 0), ("Green", 0), ("Blue", 255), ("Dimmer", 100)], &[Part::Intensity]).1[0]["Dimmer"], 199, "the same light as now");
        // Both together are just taken.
        let mut both = show("generic-rgb", &[&[("Red", 128), ("Green", 0), ("Blue", 0), (VIRTUAL_DIMMER, 255)]]);
        assert_eq!(put(&mut both, &now, &[Part::Color, Part::Intensity]), (1, vec![set(&now)]));
        // Black now: no colour to give.
        let mut kept = show("generic-rgb", &[&[("Red", 128), ("Green", 0), ("Blue", 0)]]);
        assert_eq!(put(&mut kept, &[("Red", 0), ("Green", 0), ("Blue", 0)], &[Part::Color]).0, 0);
    }
}
