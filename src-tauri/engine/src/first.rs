//! Live › Make first scenes…: a small set of scenes for an ordinary service, made from the lights in Patch, for a church that has
//! none yet. They are ordinary scenes: everything in them can be changed afterwards. Nothing here touches the lights.

use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::color::{self, Rgb};
use crate::profile::Role;
use crate::rig::{FixtureView, Rig};
use crate::show::{Cue, Fixture, Scene, Show};
use crate::song::light_values;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Moment {
    WalkIn,
    Worship,
    Prayer,
    Message,
    WalkOut,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Wanted {
    pub moment: Moment,
    /// In the language of the window.
    pub name: String,
}

#[derive(Debug, Serialize)]
pub struct Made {
    /// In the order they were asked for.
    pub scenes: Vec<Scene>,
    /// What each leaves on stage, from dark.
    pub looks: Vec<BTreeMap<String, FixtureView>>,
    /// The lights taken for whoever speaks: as given, or a guess.
    pub speaker: Vec<String>,
    /// Every stage light that could be one of them: not a haze machine or a switched sign.
    pub stage: Vec<String>,
}

/// A colour and how bright, 0 to 1.
type Light = (Rgb, f32);

struct Recipe {
    id: &'static str,
    button: &'static str,
    fade: f32,
    house: f32,
    speaker: Light,
    /// Lights that can make colours take these in turn, from left to right.
    colors: &'static [Rgb],
    color_level: f32,
    /// Stage lights without colours that are not the speaker's.
    plain: f32,
}

const WARM: Rgb = [255.0, 214.0, 170.0];

impl Moment {
    fn recipe(self) -> Recipe {
        match self {
            Moment::WalkIn => Recipe { id: "walk-in", button: "#ffb84d", fade: 4.0, house: 0.7, speaker: (WARM, 0.5), colors: &[[255.0, 150.0, 50.0]], color_level: 0.55, plain: 0.4 },
            Moment::Worship => Recipe { id: "worship", button: "#5b8cff", fade: 3.0, house: 0.2, speaker: (WARM, 0.65), colors: &[[20.0, 60.0, 255.0], [200.0, 20.0, 200.0]], color_level: 0.85, plain: 0.35 },
            Moment::Prayer => Recipe { id: "prayer", button: "#a97bff", fade: 5.0, house: 0.3, speaker: (WARM, 0.6), colors: &[[90.0, 50.0, 255.0]], color_level: 0.35, plain: 0.2 },
            Moment::Message => Recipe { id: "message", button: "#4ccb8a", fade: 3.0, house: 0.6, speaker: (WARM, 1.0), colors: &[[60.0, 90.0, 255.0]], color_level: 0.25, plain: 0.6 },
            Moment::WalkOut => Recipe { id: "walk-out", button: "#ff7b54", fade: 6.0, house: 1.0, speaker: (WARM, 0.7), colors: &[[255.0, 200.0, 140.0]], color_level: 0.9, plain: 0.8 },
        }
    }
}

fn makes_color(show: &Show, light: &Fixture) -> bool {
    show.profile(&light.profile).is_some_and(|p| {
        let has = |role| p.channels.iter().any(|c| c.role == role);
        [Role::Red, Role::Green, Role::Blue].into_iter().all(has) || [Role::Cyan, Role::Magenta, Role::Yellow].into_iter().all(has)
    })
}

/// By what they are called, in the window's bigger languages; else the stage lights without colours, which mostly are the front
/// ones. Empty when nothing says so: better asked than guessed.
fn guess_speaker(show: &Show) -> Vec<String> {
    const WORDS: [&str; 16] = ["pulpit", "speaker", "pastor", "preach", "lectern", "podium", "front", "púlpito", "predica", "orador", "frontal", "kanzel", "redner", "chaire", "orateur", "강단"];
    let named = |text: &str| {
        let text = text.to_lowercase();
        WORDS.iter().any(|w| text.contains(w))
    };
    // Kept in Patch, but not hanging there any more.
    let spare = |f: &Fixture| [&f.name, &f.description].iter().any(|t| ["not in use", "unused", "spare"].iter().any(|w| t.to_lowercase().contains(w)));
    let stage = || show.fixtures.iter().filter(|f| !f.house && !spare(f) && lights_up(show, f));
    let by_name: Vec<String> = stage()
        .filter(|f| named(&f.name) || named(&f.description) || show.groups.iter().any(|g| named(&g.name) && g.fixtures.contains(&f.id)))
        .map(|f| f.id.clone())
        .collect();
    if !by_name.is_empty() { return by_name; }
    let plain: Vec<String> = stage().filter(|f| !makes_color(show, f)).map(|f| f.id.clone()).collect();
    if plain.len() < stage().count() { plain } else { vec![] }
}

/// Can give light to see by: not a haze machine, a switched socket, or a light with nothing but UV or lime.
fn lights_up(show: &Show, light: &Fixture) -> bool {
    let colors: Vec<Role> = show.profile(&light.profile).iter().flat_map(|p| p.channels.iter().map(|c| c.role)).filter(|r| r.is_color()).collect();
    (colors.is_empty() || color::mix(WARM, &colors).into_iter().any(|(_, value)| value > 0.0)) && light_values(show, light, WARM, 1.0).is_some()
}

pub fn make(show: &Show, wanted: &[Wanted], speaker: Option<Vec<String>>) -> Made {
    let speaker = speaker.unwrap_or_else(|| guess_speaker(show));
    let mut taken: HashSet<String> = show.scenes.iter().map(|s| s.id.clone()).collect();
    let mut colored: Vec<&Fixture> = show.fixtures.iter().filter(|f| !f.house && !speaker.contains(&f.id) && makes_color(show, f)).collect();
    colored.sort_by(|a, b| a.x.total_cmp(&b.x));
    let scenes: Vec<Scene> = wanted
        .iter()
        .map(|one| {
            let recipe = one.moment.recipe();
            // Without any light for them, whoever speaks stands in the light of the whole stage; in the other scenes every second
            // light that makes colours stays plain, so that nobody stands in nothing but blue.
            let nobody = !show.fixtures.iter().any(|f| speaker.contains(&f.id));
            let everywhere = nobody && one.moment == Moment::Message;
            let look = show.fixtures.iter().filter(|f| lights_up(show, f)).filter_map(|f| {
                let (rgb, level) = if f.house { (WARM, recipe.house) }
                    else if speaker.contains(&f.id) || everywhere { recipe.speaker }
                    else if let Some(at) = colored.iter().position(|c| c.id == f.id) { if nobody && at % 2 == 0 { recipe.speaker } else { (recipe.colors[at % recipe.colors.len()], recipe.color_level) } }
                    else { (WARM, recipe.plain) };
                Some((f.id.clone(), light_values(show, f, rgb, level)?))
            }).collect();
            let id = (1..).map(|n| if n == 1 { recipe.id.to_owned() } else { format!("{}-{n}", recipe.id) }).find(|id| !taken.contains(id)).unwrap_or_default();
            taken.insert(id.clone());
            Scene { id, name: one.name.clone(), color: recipe.button.into(), fade: recipe.fade, solo: true, look, ..Default::default() }
        })
        .collect();
    let mut trial = show.clone();
    trial.cues = scenes.iter().map(|s| Cue { id: s.id.clone(), scene: s.id.clone(), ..Default::default() }).collect();
    trial.scenes = scenes.clone();
    let stage = show.fixtures.iter().filter(|f| !f.house && lights_up(show, f)).map(|f| f.id.clone()).collect();
    Made { stage, looks: Rig::walk(Arc::new(trial), true), scenes, speaker }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Moment; 5] = [Moment::WalkIn, Moment::Worship, Moment::Prayer, Moment::Message, Moment::WalkOut];

    fn all() -> Vec<Wanted> {
        ALL.iter().map(|&moment| Wanted { moment, name: format!("{moment:?}") }).collect()
    }

    fn church() -> Show {
        let light = |id: &str, profile: &str, x: f32, house: bool| Fixture { id: id.into(), name: id.into(), profile: profile.into(), x, house, ..Default::default() };
        let mut show = Show {
            fixtures: vec![light("wash-1", "generic-rgbw", 0.2, false), light("wash-2", "generic-rgbw", 0.8, false), light("can", "generic-dimmer", 0.5, false),
                light("hall", "generic-dimmer", 0.5, true), light("hazer", "generic-hazer", 0.9, false)],
            ..Default::default()
        };
        for (n, f) in show.fixtures.iter_mut().enumerate() { f.address = n as u16 * 10 + 1; }
        for f in &show.fixtures { assert!(show.profile(&f.profile).is_some(), "{}", f.profile); }
        show
    }

    #[test]
    fn a_first_set_lights_whoever_speaks_and_sets_the_house_for_each_moment() {
        let mut show = church();
        let made = make(&show, &all(), None);
        assert_eq!(made.speaker, ["can"]);
        assert_eq!(made.stage, ["wash-1", "wash-2", "can"]);
        assert_eq!(made.scenes.len(), 5);
        let bright = |i: usize, id: &str| made.looks[i][id].brightness;
        for i in 0..5 {
            assert!(bright(i, "can") > 0.3, "the speaker is never in the dark: {i}");
            assert!(!made.scenes[i].look.contains_key("hazer"), "a haze machine stays as it is");
        }
        assert!(bright(3, "can") > 0.99 && bright(1, "hall") < bright(3, "hall") && bright(4, "hall") > 0.99);
        // Two colours in worship, one next to the other.
        assert_ne!(made.looks[1]["wash-1"].color, made.looks[1]["wash-2"].color);
        // They are what a show can hold, as they are.
        show.scenes = made.scenes.clone();
        let before = show.clone();
        show.tidy().unwrap();
        assert_eq!(show.scenes, before.scenes);
        // A second set never takes the place of the first.
        let again = make(&show, &all(), None);
        assert!(again.scenes.iter().all(|s| !show.scenes.iter().any(|old| old.id == s.id)));
    }

    #[test]
    fn the_speakers_lights_are_found_by_name_and_asked_for_when_nothing_says_so() {
        let mut show = church();
        show.fixtures[0].description = "Pulpit wash".into();
        assert_eq!(make(&show, &all(), None).speaker, ["wash-1"]);
        assert_eq!(make(&show, &all(), Some(vec!["wash-2".into()])).speaker, ["wash-2"]);
        // One that is not in use any more is not taken for theirs.
        show.fixtures[0].description = "Pulpit wash, not in use".into();
        assert_eq!(make(&show, &all(), None).speaker, ["can"]);
        // Only colour lights, called nothing in particular: the message lights the whole stage.
        let mut show = church();
        show.fixtures.truncate(2);
        let made = make(&show, &all(), None);
        assert!(made.speaker.is_empty());
        assert!(made.looks[3].values().all(|l| l.brightness > 0.9));
        // In the others one of the two stays plain, so nobody stands in nothing but blue.
        assert_eq!(made.scenes[2].look["wash-1"], light_values(&show, &show.fixtures[0], WARM, 0.6).unwrap());
        assert_ne!(made.scenes[2].look["wash-1"], made.scenes[2].look["wash-2"]);
        // A light with nothing but UV is nobody's, and stays as it is.
        let mut uv = show.profile("generic-rgbw").unwrap().clone();
        uv.id = "uv".into();
        uv.channels.retain(|c| c.role == Role::Red);
        uv.channels[0].role = Role::Uv;
        show.profiles.push(uv);
        show.fixtures[0].profile = "uv".into();
        show.fixtures[0].name = "Pulpit".into();
        let made = make(&show, &all(), None);
        assert_eq!((made.stage, made.speaker), (vec!["wash-2".to_owned()], vec![]));
        assert!(made.scenes.iter().all(|s| !s.look.contains_key("wash-1")));
        // No lights at all is no reason to fall over.
        assert_eq!(make(&Show::default(), &all(), None).scenes.len(), 5);
    }
}
