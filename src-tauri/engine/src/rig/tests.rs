use super::*;
use crate::show::{Cue, Fixture, Group, Macro, Preset, Scene, Step};

const SECOND: Duration = Duration::from_secs(1);

/// front: RGB at 1-3. spot: dimmer at 10. head: moving head at 20-29. All in group "g" except head.
fn show() -> Show {
    let fixture = |id: &str, profile: &str, address| Fixture {
        id: id.into(),
        name: id.into(),
        profile: format!("generic-{profile}"),
        address,
        follows_master: true,
        ..Default::default()
    };
    let scene = |id: &str, look: &[(&str, &[(&str, u8)])]| Scene {
        id: id.into(),
        name: id.into(),
        fade: 2.0,
        look: look
            .iter()
            .map(|(f, v)| (f.to_string(), v.iter().map(|(n, v)| (n.to_string(), *v)).collect()))
            .collect(),
        ..Default::default()
    };
    let red: &[(&str, u8)] = &[("Red", 255), ("Green", 0), ("Blue", 0), (VIRTUAL_DIMMER, 255)];
    let blue: &[(&str, u8)] = &[("Red", 0), ("Green", 0), ("Blue", 255), (VIRTUAL_DIMMER, 255)];
    let cue = |id: &str, scene: &str, follow| Cue { id: id.into(), scene: scene.into(), follow, ..Default::default() };
    let mut show = Show {
        fixtures: vec![fixture("front", "rgb", 1), fixture("spot", "dimmer", 10), fixture("head", "moving-head", 20)],
        groups: vec![Group { id: "g".into(), name: "g".into(), fixtures: vec!["front".into(), "spot".into()], ..Default::default() }],
        scenes: vec![
            scene("red", &[("front", red), ("spot", &[("Dimmer", 200)])]),
            scene("blue", &[("front", blue)]),
        ],
        cues: vec![cue("1", "red", None), cue("2", "blue", Some(3.0)), cue("3", "red", None)],
        ..Default::default()
    };
    show.tidy().unwrap();
    show
}

struct Bench {
    rig: Rig,
    now: Instant,
}

impl Bench {
    fn new(show: Show) -> Self {
        let now = Instant::now();
        Self { rig: Rig::new(Arc::new(show), now), now }
    }

    /// As a person pressing it (Live, a panel, a phone): what the engine does with a command.
    fn act(&mut self, action: Action) {
        self.rig.perform_pressed(&action, self.now);
    }

    fn fire(&mut self, scene: &str) {
        self.act(Action::FireScene { scene: scene.into(), fade: None });
    }

    /// Ticks like the real engine, then returns the frame.
    fn after(&mut self, time: Duration) -> Frame {
        let end = self.now + time;
        while self.now < end {
            self.now = (self.now + Duration::from_millis(25)).min(end);
            self.rig.advance(self.now);
        }
        self.rig.render(self.now).expect("not live")
    }

    fn active(&self) -> Vec<String> {
        self.rig.view(None, self.now).scenes
    }
}

#[test]
fn nothing_is_sent_before_the_first_action() {
    let bench = Bench::new(show());
    assert!(bench.rig.render(bench.now).is_none());
}

#[test]
fn scenes_crossfade() {
    let mut bench = Bench::new(show());
    bench.fire("red");
    // Colour is already there when the light comes up, so no other colour flashes by.
    assert_eq!(bench.after(SECOND)[..3], [128, 0, 0]);
    let full = bench.after(SECOND);
    assert_eq!((full[0], full[9]), (255, 200));

    bench.fire("blue");
    let half = bench.after(SECOND);
    assert_eq!((half[0], half[2], half[9]), (128, 128, 200));
    assert_eq!(bench.after(SECOND)[..3], [0, 0, 255]);
    // Blue took over the front light, but red still owns the spot.
    assert_eq!(bench.active(), ["red", "blue"]);
}

#[test]
fn scenes_play_their_presets_and_follow_changes_to_them() {
    let mut show = show();
    let red = show.scenes[0].look.clone();
    show.presets = vec![
        Preset { id: "colour".into(), look: red.into_iter().filter(|(f, _)| f == "front").collect(), ..Default::default() },
        Preset { id: "spot".into(), look: [("spot".into(), [("Dimmer".into(), 100)].into())].into(), ..Default::default() },
    ];
    show.scenes.push(Scene {
        id: "built".into(),
        presets: vec!["colour".into(), "spot".into()],
        look: [("spot".into(), [("Dimmer".into(), 150)].into())].into(),
        ..Default::default()
    });
    let mut bench = Bench::new(show.clone());
    bench.fire("built");
    // The scene's own value wins over its preset.
    assert_eq!(bench.after(SECOND)[..10], [255, 0, 0, 0, 0, 0, 0, 0, 0, 150]);
    assert_eq!(bench.active(), ["built"]);

    // Changing a preset changes the scene the next time it is fired.
    show.presets[0].look.get_mut("front").unwrap().extend([("Red".into(), 0), ("Blue".into(), 255)]);
    bench.rig.set_show(Arc::new(show), bench.now);
    bench.fire("built");
    assert_eq!(bench.after(SECOND)[..3], [0, 0, 255]);
}

#[test]
fn only_by_hand_stops_a_macro_but_runs_the_next() {
    let mut show = show();
    let step = |scene: &str, wait| Step { wait, beats: None, action: Action::FireScene { scene: scene.into(), fade: Some(0.0) } };
    show.macros = vec![Macro { id: "m".into(), name: "m".into(), steps: vec![step("red", 0.0), step("blue", 2.0)], ..Default::default() }];
    let mut bench = Bench::new(show);
    let run = || Action::RunMacro { r#macro: "m".into() };
    bench.act(run());
    assert_eq!(bench.after(SECOND)[..3], [255, 0, 0]);
    bench.rig.set_by_hand(true, bench.now);
    assert_eq!(bench.after(SECOND * 5)[..3], [255, 0, 0], "it stays as it was");
    bench.act(run());
    bench.rig.set_by_hand(true, bench.now);
    assert_eq!(bench.after(SECOND * 3)[..3], [0, 0, 255], "somebody pressed this one");
}

#[test]
fn a_colour_waits_until_the_light_is_really_dark() {
    let mut show = show();
    // Takes the front light out, and makes it blue for the next time.
    let out: Values = [("Red", 0), ("Green", 0), ("Blue", 255), (VIRTUAL_DIMMER, 0)].map(|(name, v)| (name.to_string(), v)).into();
    show.scenes.push(Scene { id: "out".into(), fade: 2.0, look: [("front".into(), out)].into(), ..Default::default() });
    let mut bench = Bench::new(show);
    let front = |level| Action::SetIntensity { target: Target::Fixture("front".into()), level: Some(level), fade: 2.0 };
    bench.fire("red");
    bench.after(SECOND * 3);
    // Faded out again half way: it is dark a second later, and not blue before that.
    bench.fire("out");
    bench.after(SECOND);
    bench.act(front(0.0));
    let frame = bench.after(SECOND + Duration::from_millis(100));
    assert!(frame[0] > 40 && frame[2] == 0, "{:?}", &frame[..3]);
    assert_eq!(bench.after(SECOND)[..3], [0, 0, 0]);
    // It comes up blue.
    bench.act(front(1.0));
    assert_eq!(bench.after(SECOND * 3)[..3], [0, 0, 255]);

    // Brought up again half way: the colour goes along with it.
    bench.fire("red");
    bench.after(SECOND * 3);
    bench.fire("out");
    bench.after(SECOND);
    bench.act(front(1.0));
    let mut last = bench.after(Duration::from_millis(25));
    for _ in 0..100 {
        let frame = bench.after(Duration::from_millis(25));
        assert!((0..3).all(|i| frame[i].abs_diff(last[i]) < 8), "{:?} to {:?}", &last[..3], &frame[..3]);
        last = frame;
    }
    assert_eq!(last[..3], [0, 0, 255]);
}

#[test]
fn interrupting_a_fade_starts_from_where_it_was() {
    let mut bench = Bench::new(show());
    bench.fire("red");
    bench.after(SECOND);
    bench.fire("blue");
    let next = bench.after(Duration::from_millis(25));
    assert!((125..=131).contains(&next[0]), "jumped to {}", next[0]);
}

#[test]
fn releasing_a_scene_leaves_other_scenes_alone() {
    let mut bench = Bench::new(show());
    bench.fire("red");
    bench.fire("blue");
    bench.after(SECOND * 2);
    bench.act(Action::ReleaseScene { scene: "red".into(), fade: Some(1.0) });
    let frame = bench.after(SECOND);
    assert_eq!((frame[2], frame[9]), (255, 0));
    bench.act(Action::ToggleScene { scene: "blue".into(), fade: Some(0.0) });
    assert_eq!(bench.after(SECOND)[2], 0);
    assert!(bench.active().is_empty());
}

#[test]
fn a_scene_can_be_turned_off_after_adjusting_it_by_hand() {
    let mut bench = Bench::new(show());
    bench.fire("red");
    bench.after(SECOND * 2);
    bench.rig.set_values("spot", &Values::from([("Dimmer".into(), 90)]), bench.now);
    assert_eq!(bench.after(SECOND)[9], 90);
    bench.act(Action::ReleaseScene { scene: "red".into(), fade: None });
    assert_eq!(bench.after(SECOND * 2)[9], 0);
}

#[test]
fn master_and_blackout_scale_light_but_never_position() {
    let mut bench = Bench::new(show());
    bench.fire("red");
    let values = Values::from([("Pan".into(), 10), ("Pan fine".into(), 77), ("Dimmer".into(), 255), ("Red".into(), 255)]);
    bench.rig.set_values("head", &values, bench.now);
    bench.act(Action::SetMaster { level: Some(0.5), fade: 0.0 });
    let frame = bench.after(SECOND * 2);
    assert_eq!((frame[0], frame[9], frame[23]), (128, 100, 128));
    // Only the dimmer is scaled, not the colour behind it.
    assert_eq!((frame[25], frame[19], frame[20]), (255, 10, 77));

    bench.act(Action::Blackout { on: None });
    let dark = bench.after(Duration::ZERO);
    assert_eq!((dark[0], dark[9], dark[23], dark[19]), (0, 0, 0, 10));
    bench.act(Action::Blackout { on: Some(false) });
    assert_eq!(bench.after(Duration::ZERO), frame);
}

#[test]
fn pan_fades_through_all_sixteen_bits() {
    let mut show = show();
    show.scenes[0].look = Look::from([("head".into(), Values::from([("Pan".into(), 200), ("Pan fine".into(), 128)]))]);
    let mut bench = Bench::new(show);
    bench.rig.set_values("head", &Values::from([("Pan".into(), 100), ("Dimmer".into(), 255)]), bench.now);
    bench.fire("red");
    let mut last = 0;
    for _ in 0..80 {
        let frame = bench.after(Duration::from_millis(25));
        let pan = u16::from_be_bytes([frame[19], frame[20]]);
        assert!(pan > last && (last == 0 || pan - last < 400), "{last} to {pan}");
        last = pan;
    }
    assert_eq!(last, 200 * 256 + 128);
}

#[test]
fn a_cue_taken_out_while_it_is_on_keeps_the_place_in_the_list() {
    let cue = |b: &Bench| b.rig.view(None, b.now).cue.unwrap_or_default();
    let without = |ids: &[&str]| {
        let mut edited = show();
        edited.cues.retain(|c| !ids.contains(&c.id.as_str()));
        Arc::new(edited)
    };
    let mut bench = Bench::new(show());
    bench.act(Action::Go);
    bench.act(Action::Go);
    // Its two-second fade is over, and the three seconds until the next one are not.
    let lit = bench.after(SECOND * 2);
    bench.rig.set_show(without(&["2"]), bench.now);
    assert_eq!(cue(&bench), "1");
    assert_eq!(bench.after(SECOND * 10), lit, "the lights stay, and nothing follows by itself");
    bench.act(Action::Go);
    assert_eq!(cue(&bench), "3", "on with the next one, not from the top");
    // Everything before it is gone too: the list starts with what came after.
    let mut bench = Bench::new(show());
    bench.act(Action::Go);
    bench.act(Action::Go);
    bench.rig.set_show(without(&["1", "2"]), bench.now);
    assert_eq!(cue(&bench), "");
    bench.act(Action::Go);
    assert_eq!(cue(&bench), "3");
}

#[test]
fn cues_go_back_and_follow() {
    let mut bench = Bench::new(show());
    let cue = |b: &Bench| b.rig.view(None, b.now).cue.unwrap_or_default();
    bench.act(Action::Back);
    assert_eq!(cue(&bench), "");
    bench.act(Action::Go);
    bench.act(Action::Go);
    assert_eq!(cue(&bench), "2");
    bench.after(SECOND * 2);
    assert_eq!(cue(&bench), "2");
    bench.after(SECOND * 2);
    assert_eq!(cue(&bench), "3", "cue 2 should move on after 3 s");
    bench.act(Action::Go);
    assert_eq!(cue(&bench), "3", "stay on the last cue");
    bench.act(Action::Back);
    bench.after(SECOND * 10);
    assert_eq!(cue(&bench), "2", "going back must not run off again");
    // Two phones press Back at once, both seeing cue 3: back one, not two.
    bench.act(Action::Go);
    bench.act(Action::BackFrom { cue: "3".into() });
    bench.act(Action::BackFrom { cue: "3".into() });
    assert_eq!(cue(&bench), "2");
}

fn with_macro(repeat: bool, steps: Vec<(f32, Action)>) -> Show {
    let steps = steps.into_iter().map(|(wait, action)| Step { wait, beats: None, action }).collect();
    Show { macros: vec![Macro { id: "m".into(), repeat, steps, ..Default::default() }], ..show() }
}

fn intensity(level: f32) -> Action {
    Action::SetIntensity { target: Target::Group("g".into()), level: Some(level), fade: 0.0 }
}

#[test]
fn macros_run_their_steps_in_order() {
    let color = Action::SetColor { target: Target::All, color: "#00ff00".into(), fade: 0.0 };
    let mut bench = Bench::new(with_macro(false, vec![(0.0, color), (0.0, intensity(1.0)), (1.0, intensity(0.2))]));
    bench.act(Action::RunMacro { r#macro: "m".into() });
    let frame = bench.after(Duration::from_millis(50));
    assert_eq!((frame[0], frame[1], frame[9]), (0, 255, 255));
    assert_eq!(bench.after(SECOND)[9], 51);
    assert!(bench.rig.view(None, bench.now).macros.is_empty());
}

#[test]
fn a_running_macro_can_be_stopped_and_the_lights_stay() {
    let mut show = with_macro(false, vec![(0.0, intensity(1.0)), (1.0, intensity(0.2))]);
    let other = Macro { id: "other".into(), ..show.macros[0].clone() };
    show.macros.push(other);
    let mut bench = Bench::new(show);
    bench.act(Action::RunMacro { r#macro: "m".into() });
    bench.act(Action::RunMacro { r#macro: "other".into() });
    assert_eq!(bench.after(Duration::from_millis(50))[9], 255);
    bench.act(Action::StopMacro { r#macro: "other".into() });
    assert_eq!(bench.rig.view(None, bench.now).macros, ["m"], "only that one");
    bench.act(Action::StopMacro { r#macro: "m".into() });
    bench.act(Action::StopMacro { r#macro: "gone".into() });
    assert_eq!(bench.after(SECOND * 3)[9], 255, "they stay as they were");
    assert!(bench.rig.view(None, bench.now).macros.is_empty());
}

#[test]
fn repeating_macros_loop_until_pressed_again_even_without_waits() {
    let mut bench = Bench::new(with_macro(true, vec![(0.5, intensity(1.0)), (0.5, intensity(0.0))]));
    bench.act(Action::RunMacro { r#macro: "m".into() });
    // Nothing is sent until the first step runs.
    assert!(bench.rig.render(bench.now).is_none());
    let mut changes = 0;
    let mut last = bench.after(Duration::from_millis(500))[9];
    for _ in 0..100 {
        let level = bench.after(Duration::from_millis(100))[9];
        changes += u32::from(level != last);
        last = level;
    }
    assert!((18..=20).contains(&changes), "{changes} changes in 10 s");
    bench.act(Action::RunMacro { r#macro: "m".into() });
    assert!(bench.rig.view(None, bench.now).macros.is_empty());

    let mut busy = Bench::new(with_macro(true, vec![(0.0, intensity(1.0))]));
    busy.act(Action::RunMacro { r#macro: "m".into() });
    busy.after(SECOND);
}

#[test]
fn panic_brings_up_house_lights_whatever_is_going_on() {
    let mut show = with_macro(true, vec![(0.1, intensity(0.0))]);
    show.fixtures[1].house = true;
    let mut bench = Bench::new(show);
    bench.fire("blue");
    bench.act(Action::RunMacro { r#macro: "m".into() });
    bench.act(Action::SetMaster { level: Some(0.0), fade: 0.0 });
    bench.act(Action::Blackout { on: Some(true) });
    bench.after(SECOND * 2);
    bench.act(Action::Panic);
    assert_eq!(bench.after(Duration::ZERO)[9], 255, "must be instant");
    assert_eq!(bench.after(SECOND * 5)[9], 255, "the macro must be stopped");

    // Nothing marked as house lights: everything comes on.
    let mut unmarked = Bench::new(super::tests::show());
    unmarked.act(Action::Panic);
    let frame = unmarked.after(Duration::ZERO);
    assert_eq!((frame[0], frame[9], frame[23]), (255, 255, 255));
}

/// The same show, with these lights out of order or not.
fn broken(bench: &mut Bench, lights: &[usize]) {
    let mut show = (*bench.rig.show).clone();
    for (i, fixture) in show.fixtures.iter_mut().enumerate() { fixture.out_of_order = lights.contains(&i); }
    bench.rig.set_show(Arc::new(show), bench.now);
}

#[test]
fn a_light_out_of_order_stays_dark_and_comes_back_as_the_look_has_it() {
    let mut show = show();
    show.fixtures[0].follows_master = false;
    let mut bench = Bench::new(show);
    bench.fire("blue");
    let whole = bench.after(SECOND * 5);
    assert!(whole[..3].iter().any(|&v| v > 0));
    let recorded = bench.rig.look();
    broken(&mut bench, &[0]);
    let dark = bench.after(Duration::ZERO);
    assert_eq!(dark[..3], [0, 0, 0], "at once, with or without Master");
    assert_eq!(dark[3..], whole[3..], "nothing else changes");
    bench.fire("blue");
    assert_eq!(bench.after(SECOND * 5)[..3], [0, 0, 0], "no scene brings it up");
    assert_eq!(bench.rig.look(), recorded, "a scene recorded meanwhile keeps what the light should do");
    let id = &bench.rig.show.fixtures[0].id;
    assert_eq!(bench.rig.view(None, bench.now).fixtures[id].brightness, 0.0, "the plan shows it dark");
    broken(&mut bench, &[]);
    assert_eq!(bench.after(Duration::ZERO), whole);
}

#[test]
fn panic_leaves_a_broken_light_dark_unless_there_is_no_other() {
    let mut bench = Bench::new(show());
    broken(&mut bench, &[0]);
    bench.act(Action::Panic);
    let frame = bench.after(Duration::ZERO);
    assert_eq!((frame[0], frame[9]), (0, 255));
    let mut only = show();
    only.fixtures[0].house = true;
    let mut bench = Bench::new(only);
    broken(&mut bench, &[0]);
    bench.act(Action::Panic);
    assert_eq!(bench.after(Duration::ZERO)[0], 255, "people need light");
}

fn house(level: f32, fade: f32) -> Action {
    Action::SetIntensity { target: Target::House, level: Some(level), fade }
}

#[test]
fn the_house_fader_moves_only_house_lights_and_never_jumps() {
    let mut show = show();
    show.fixtures[1].house = true;
    let mut bench = Bench::new(show);
    let shown = |bench: &Bench| bench.rig.view(None, bench.now).house;
    assert_eq!(shown(&bench), Some(0.0));
    bench.fire("red");
    bench.after(SECOND * 2);
    assert_eq!(shown(&bench), Some(200.0 / 255.0), "a scene's level shows on the fader");
    bench.act(house(1.0, 0.0));
    assert_eq!(shown(&bench), Some(1.0), "where it is going, at once");
    assert_eq!(bench.after(Duration::ZERO)[9], 200, "no jump");
    bench.after(SECOND);
    bench.act(house(0.0, 0.0));
    assert_eq!(bench.after(Duration::from_millis(750))[9], 128, "the whole way takes a second and a half");
    // Moved again on the way: from where it is, at the same pace.
    bench.act(house(1.0, 0.0));
    assert_eq!(bench.after(Duration::from_millis(375))[9], 191);
    let frame = bench.after(SECOND);
    assert_eq!((frame[0], frame[9]), (255, 255), "the stage light stays");
    assert_eq!(bench.active(), ["red"], "its scene stays on");
    // A longer fade is kept.
    bench.act(house(0.0, 4.0));
    assert_eq!(bench.after(SECOND * 2)[9], 128);
    // The scene again brings its own level back.
    bench.fire("red");
    assert_eq!(bench.after(SECOND * 2)[9], 200);

    // Without house lights there is no fader, and nothing takes over a held look.
    let mut none = Bench::new(super::tests::show());
    assert_eq!(shown(&none), None);
    none.act(house(1.0, 0.0));
    assert!(none.rig.render(none.now).is_none());
}

fn fader(fader: &str, level: f32) -> Action {
    Action::MoveFader { fader: fader.into(), level: Some(level) }
}

#[test]
fn a_fader_on_live_keeps_the_balance_of_its_lights() {
    let mut show = show();
    show.faders = Some(vec!["g".into()]);
    let mut bench = Bench::new(show);
    let shown = |bench: &Bench| bench.rig.view(None, bench.now).faders[0].1;
    bench.fire("red");
    bench.after(SECOND * 2);
    assert_eq!(shown(&bench), 1.0, "the brightest of its lights");
    bench.act(fader("g", 0.5));
    assert_eq!(shown(&bench), 0.5, "where it is going, at once");
    assert_eq!(bench.after(Duration::ZERO)[0], 255, "no jump");
    let frame = bench.after(SECOND * 2);
    assert_eq!((frame[0], frame[9]), (128, 100));
    assert_eq!(bench.active(), ["red"], "the scene stays on");
    // All the way down in small steps and up again: still the same balance.
    for level in [0.3, 0.01, 0.0, 0.0] { bench.act(fader("g", level)); }
    let frame = bench.after(SECOND * 2);
    assert_eq!((frame[0], frame[9]), (0, 0));
    for level in [0.01, 1.0] { bench.act(fader("g", level)); }
    let frame = bench.after(SECOND * 2);
    assert_eq!((frame[0], frame[9]), (255, 200));
    // Also when the show was edited meanwhile, but not when the fader got other lights.
    let mut edited = (*bench.rig.show).clone();
    edited.name = "Another name".into();
    bench.act(fader("g", 0.0));
    bench.rig.set_show(Arc::new(edited.clone()), bench.now);
    bench.act(fader("g", 1.0));
    let frame = bench.after(SECOND * 2);
    assert_eq!((frame[0], frame[9]), (255, 200));
    bench.act(fader("g", 0.0));
    edited.groups[0].fixtures.push("head".into());
    bench.rig.set_show(Arc::new(edited.clone()), bench.now);
    edited.groups[0].fixtures.pop();
    bench.rig.set_show(Arc::new(edited), bench.now);
    bench.act(fader("g", 1.0));
    let frame = bench.after(SECOND * 2);
    assert_eq!((frame[0], frame[9]), (255, 255));
    // Down, then something else, then up: the old balance is forgotten, and they come up together.
    bench.act(fader("g", 0.0));
    bench.act(Action::SetIntensity { target: Target::Group("g".into()), level: Some(0.0), fade: 0.0 });
    bench.after(SECOND * 2);
    bench.act(fader("g", 0.6));
    let frame = bench.after(SECOND * 2);
    assert_eq!((frame[0], frame[9]), (153, 153));
    // The scene brings its own levels back.
    bench.fire("red");
    let frame = bench.after(SECOND * 2);
    assert_eq!((frame[0], frame[9]), (255, 200));
    // What is not a level, or not a fader, does nothing.
    let mut still = Bench::new(super::tests::show());
    for wrong in [fader("g", f32::NAN), fader("gone", 1.0)] { still.act(wrong); }
    assert!(still.rig.render(still.now).is_none());
}

#[test]
fn the_stage_fader_moves_every_light_but_the_house_lights() {
    let mut show = show();
    assert!(show.live_faders().is_empty(), "without house lights there is nothing to tell the stage from");
    show.fixtures[1].house = true;
    assert_eq!(show.live_faders(), [crate::show::STAGE]);
    let mut bench = Bench::new(show.clone());
    bench.fire("red");
    bench.after(SECOND * 2);
    bench.act(fader(crate::show::STAGE, 0.0));
    let frame = bench.after(SECOND * 2);
    assert_eq!((frame[0], frame[9]), (0, 200));
    bench.act(house(0.0, 0.0));
    bench.act(fader(crate::show::STAGE, 1.0));
    let frame = bench.after(SECOND * 2);
    assert_eq!((frame[0], frame[9]), (255, 0));
    // Chosen away, it is gone; a group that is gone takes its fader along.
    show.faders = Some(vec!["gone".into(), "g".into(), "g".into()]);
    show.tidy().unwrap();
    assert_eq!(show.live_faders(), ["g"]);
    show.faders = Some(vec![]);
    assert!(show.live_faders().is_empty());
}

#[test]
fn a_relay_beside_dimmers_stays_on_until_the_fader_is_down() {
    let mut show = show();
    show.profiles.push(crate::profile::Profile {
        id: "relay".into(),
        channels: vec![crate::profile::Channel { name: "On".into(), role: Role::Switch, ..Default::default() }],
        ..Default::default()
    });
    show.fixtures.push(Fixture { id: "relay".into(), name: "relay".into(), profile: "relay".into(), address: 40, ..Default::default() });
    show.groups[0].fixtures = vec!["spot".into(), "relay".into()];
    show.groups.push(Group { id: "relays".into(), name: "relays".into(), fixtures: vec!["relay".into()], ..Default::default() });
    show.faders = Some(vec!["g".into(), "relays".into()]);
    let mut bench = Bench::new(show);
    bench.act(fader("g", 0.8));
    assert_eq!(bench.after(SECOND * 2)[39], 255);
    bench.act(fader("g", 0.1));
    let frame = bench.after(SECOND * 2);
    assert_eq!((frame[9], frame[39]), (26, 255));
    assert_eq!(bench.rig.view(None, bench.now).faders[0], ("g".to_owned(), 0.1), "the relay does not count");
    bench.act(fader("g", 0.0));
    assert_eq!(bench.after(SECOND * 2)[39], 0);
    // Among relays, over half is on.
    bench.act(fader("relays", 0.7));
    assert_eq!(bench.after(SECOND * 2)[39], 255);
    bench.act(fader("relays", 0.3));
    assert_eq!(bench.after(SECOND * 2)[39], 0);
}

#[test]
fn a_house_light_without_a_colour_comes_up_white() {
    let mut show = show();
    show.fixtures[0].house = true;
    let mut bench = Bench::new(show);
    // Blue keeps its colour.
    bench.fire("blue");
    bench.after(SECOND * 2);
    bench.act(house(0.4, 0.0));
    assert_eq!(bench.after(SECOND * 2)[..3], [0, 0, 102]);
    // With every colour down it is dark whatever its dimmer says, and the fader says so.
    bench.act(Action::SetColor { target: Target::House, color: "#000000".into(), fade: 0.0 });
    bench.after(SECOND);
    assert_eq!(bench.rig.view(None, bench.now).house, Some(0.0));
    bench.act(house(0.4, 0.0));
    let first = bench.after(Duration::from_millis(25));
    assert!(first[..3].iter().all(|&v| v < 10), "no flash: {:?}", &first[..3]);
    assert_eq!(bench.after(SECOND * 2)[..3], [102, 102, 102]);
}

#[test]
fn panic_shows_as_on_until_the_look_changes() {
    let mut bench = Bench::new(with_macro(true, vec![(0.0, intensity(1.0))]));
    let on = |bench: &Bench| bench.rig.view(None, bench.now).panic;
    assert!(!on(&bench));
    bench.act(Action::Panic);
    assert!(on(&bench), "on from the press");
    // Tapping the tempo or a scene that is not there leaves it on.
    for action in [Action::TapTempo, Action::FireScene { scene: "gone".into(), fade: None }, Action::RunMacro { r#macro: "gone".into() }] {
        bench.act(action);
        assert!(on(&bench));
    }
    // Panic again undoes it, but not in the first two seconds: that is a hurried double click.
    bench.act(Action::Panic);
    assert!(on(&bench), "a second press at once keeps it on");
    bench.after(SECOND * 2);
    bench.act(Action::Panic);
    assert!(!on(&bench));
    // Anything that changes the look ends it: a scene, GO, a macro, blackout, the master.
    for action in [
        Action::FireScene { scene: "blue".into(), fade: None },
        Action::Go,
        Action::RunMacro { r#macro: "m".into() },
        Action::Blackout { on: Some(true) },
        Action::SetMaster { level: Some(0.5), fade: 0.0 },
    ] {
        bench.act(Action::Panic);
        assert!(on(&bench));
        bench.act(action.clone());
        assert!(!on(&bench), "{action:?} ends Panic's look");
    }
}

#[test]
fn panic_again_fades_back_to_the_look_before() {
    let mut show = super::tests::show();
    show.fixtures[1].house = true;
    let mut bench = Bench::new(show);
    bench.fire("blue");
    bench.act(Action::SetMaster { level: Some(0.5), fade: 0.0 });
    let before = bench.after(SECOND * 2);
    bench.act(Action::Panic);
    let panicked = bench.after(Duration::ZERO);
    assert_eq!(panicked[9], 255, "house lights full");
    assert_ne!(panicked, before);
    bench.after(SECOND * 2);
    bench.act(Action::Panic);
    assert_ne!(bench.after(SECOND), before, "not at once: a slow fade");
    assert_eq!(bench.after(SECOND * 3), before, "back to the look before Panic");
    assert!(!bench.rig.view(None, bench.now).panic);
}

#[test]
fn panic_undone_back_to_blackout_fades_down_first() {
    let mut show = super::tests::show();
    show.fixtures[1].house = true;
    let mut bench = Bench::new(show);
    bench.fire("blue");
    bench.after(SECOND * 2);
    bench.act(Action::Blackout { on: Some(true) });
    let dark = bench.after(Duration::ZERO);
    bench.act(Action::Panic);
    assert_eq!(bench.after(SECOND * 2)[9], 255, "house lights full");
    bench.act(Action::Panic);
    let next = bench.after(Duration::from_millis(25));
    assert_ne!(next, dark, "not dark at a tap (review 12)");
    assert!(!bench.rig.view(None, bench.now).blackout);
    let lit = bench.after(SECOND);
    assert!(lit.iter().any(|&v| v > 0), "still fading");
    assert_eq!(bench.after(SECOND * 3), dark, "then Blackout, as before Panic");
    assert!(bench.rig.view(None, bench.now).blackout);
    // The master is back where it was, so Blackout off shows the look under it.
    bench.act(Action::Blackout { on: Some(false) });
    assert!(bench.after(Duration::ZERO).iter().any(|&v| v > 0));

    // Blackout off during the fade: lights back at the master's level, no Blackout later.
    bench.act(Action::Blackout { on: Some(true) });
    bench.act(Action::Panic);
    bench.after(SECOND * 2);
    bench.act(Action::Panic);
    bench.after(SECOND);
    bench.act(Action::Blackout { on: Some(false) });
    bench.after(SECOND * 4);
    assert!(!bench.rig.view(None, bench.now).blackout);
    assert!(bench.after(Duration::ZERO).iter().any(|&v| v > 0));
}

#[test]
fn a_light_set_by_hand_or_another_show_ends_panic() {
    let mut show = super::tests::show();
    show.fixtures[1].house = true;
    let mut bench = Bench::new(show.clone());
    bench.fire("blue");
    bench.after(SECOND * 2);
    bench.act(Action::Panic);
    bench.after(SECOND * 2);
    bench.rig.set_values("spot", &Values::from([("Dimmer".into(), 40)]), bench.now);
    assert!(!bench.rig.view(None, bench.now).panic, "a hand edit ends Panic's look");
    bench.act(Action::Panic);
    assert_eq!(bench.after(Duration::ZERO)[9], 255, "Panic again is a new Panic, not an undo");

    // Another show: Panic there is Panic, not an undo into lights that are not the same ones.
    bench.after(SECOND * 2);
    let mut other = show.clone();
    other.fixtures.reverse();
    bench.rig.replace_show(Arc::new(other), bench.now);
    assert!(!bench.rig.view(None, bench.now).panic);
}

#[test]
fn panic_undo_follows_lights_by_name_through_an_edit() {
    let mut show = super::tests::show();
    show.fixtures[1].house = true;
    let mut bench = Bench::new(show.clone());
    bench.fire("blue");
    let before = bench.after(SECOND * 2);
    bench.act(Action::Panic);
    bench.after(SECOND * 2);
    // An edit that moves the lights about in the list (same addresses).
    let mut edited = show.clone();
    edited.fixtures.reverse();
    bench.rig.set_show(Arc::new(edited), bench.now);
    bench.act(Action::Panic);
    assert_eq!(bench.after(SECOND * 4), before, "each light back to its own level");
}

#[test]
fn restoring_brings_back_the_same_frame_and_buttons() {
    let mut bench = Bench::new(show());
    bench.act(Action::Go);
    bench.act(Action::SetMaster { level: Some(0.7), fade: 0.0 });
    let before = bench.after(SECOND * 3);
    let text = serde_json::to_string(&bench.rig.saved()).unwrap();

    let mut again = Bench::new(show());
    again.rig.restore(&serde_json::from_str(&text).unwrap(), again.now);
    assert_eq!(again.after(Duration::ZERO), before);
    assert_eq!(again.active(), ["red"]);
    assert_eq!(again.rig.saved(), bench.rig.saved());
}

#[test]
fn editing_the_show_does_not_disturb_the_lights() {
    let mut bench = Bench::new(show());
    bench.fire("red");
    bench.after(SECOND);
    let mut edited = show();
    edited.fixtures.remove(2);
    edited.fixtures[1].address = 100;
    let before = bench.after(Duration::ZERO);
    bench.rig.set_show(Arc::new(edited), bench.now);
    let after = bench.after(Duration::ZERO);
    assert_eq!((after[0], after[99], after[9]), (before[0], before[9], 0));
    assert_eq!(bench.after(SECOND)[0], 255, "the fade should carry on");
}

#[test]
fn the_screen_shows_what_the_audience_sees() {
    let mut bench = Bench::new(show());
    bench.fire("red");
    bench.after(SECOND * 2);
    bench.act(Action::SetMaster { level: Some(0.5), fade: 0.0 });
    let view = bench.rig.view(None, bench.now);
    let front = &view.fixtures["front"];
    assert_eq!(front.color, "#ff0000");
    assert!((front.brightness - 0.5).abs() < 0.01);
    assert_eq!(view.fixtures["head"].brightness, 0.0);
}

#[test]
fn bad_numbers_are_harmless() {
    let mut bench = Bench::new(show());
    bench.act(Action::SetMaster { level: Some(f32::NAN), fade: f32::NAN });
    bench.act(Action::FireScene { scene: "red".into(), fade: Some(f32::INFINITY) });
    bench.act(Action::FireScene { scene: "red".into(), fade: Some(-5.0) });
    assert_eq!(bench.after(Duration::ZERO)[0], 255);
}

#[test]
fn solo_scenes_turn_each_other_off_completely() {
    let mut show = show();
    for scene in &mut show.scenes {
        scene.solo = true;
    }
    let mut bench = Bench::new(show);
    bench.fire("red");
    assert_eq!(bench.after(3 * SECOND)[9], 200);
    // Blue does not contain the spot, which must still go out, in blue's own fade time.
    bench.fire("blue");
    let half = bench.after(SECOND)[9];
    assert!((80..=120).contains(&half), "spot is at {half} halfway");
    let frame = bench.after(2 * SECOND);
    assert_eq!((frame[0], frame[2], frame[9]), (0, 255, 0));
    // Firing it again changes nothing.
    bench.fire("blue");
    assert_eq!(bench.after(SECOND)[2], 255);
}

#[test]
fn each_scene_has_its_own_fade_out() {
    for solo in [false, true] {
        let mut show = show();
        show.scenes[0].fade_out = Some(8.0);
        show.scenes[1].solo = solo;
        show.scenes[0].solo = solo;
        if !solo {
            // Recorded with all lights, so blue turns the spot off itself.
            show.scenes[1].look.insert("spot".into(), Values::from([("Dimmer".into(), 0)]));
        }
        let mut bench = Bench::new(show);
        bench.fire("red");
        assert_eq!(bench.after(2 * SECOND)[9], 200);

        // Blue comes on in its own 2 seconds, while red's spot takes red's 8 seconds to go out.
        bench.fire("blue");
        let frame = bench.after(2 * SECOND);
        assert_eq!((frame[0], frame[2], frame[9]), (0, 255, 150), "solo: {solo}");
        assert_eq!(bench.after(6 * SECOND)[9], 0);

        // Turning it off uses the same time, and a time given with the press wins.
        bench.fire("red");
        bench.after(2 * SECOND);
        bench.act(Action::ReleaseScene { scene: "red".into(), fade: None });
        assert_eq!(bench.after(4 * SECOND)[9], 100);
        bench.act(Action::FireScene { scene: "red".into(), fade: Some(0.0) });
        bench.act(Action::FireScene { scene: "blue".into(), fade: Some(1.0) });
        assert_eq!(bench.after(SECOND)[9], 0);
    }
}

#[test]
fn a_light_keeps_its_colour_while_it_goes_out() {
    let mut show = show();
    let dark = ["Red", "Green", "Blue", VIRTUAL_DIMMER].map(|n| (n.to_string(), if n == "Blue" { 255 } else { 0 }));
    show.scenes[1].look = Look::from([("front".into(), Values::from(dark))]);
    let mut bench = Bench::new(show);
    bench.fire("red");
    bench.after(2 * SECOND);
    bench.fire("blue");
    assert_eq!(bench.after(SECOND)[..3], [128, 0, 0]);
    // Called back halfway, it carries on from there.
    bench.fire("red");
    assert_eq!(bench.after(SECOND)[..3], [191, 0, 0]);
    bench.fire("blue");
    assert_eq!(bench.after(2 * SECOND)[..3], [0, 0, 0]);
    // The stored colour is in place once nobody can see it.
    bench.rig.set_values("front", &Values::from([(VIRTUAL_DIMMER.into(), 255)]), bench.now);
    assert_eq!(bench.after(SECOND)[..3], [0, 0, 255]);
}

#[test]
fn opening_another_show_holds_the_look_until_something_is_done() {
    let mut bench = Bench::new(show());
    bench.fire("red");
    bench.after(3 * SECOND);
    // A new, empty show: nothing is sent, so the output keeps repeating the last frame.
    bench.rig.replace_show(Arc::new(Show::default()), bench.now);
    assert!(bench.rig.render(bench.now).is_none());
    // A fader of the old show was still on its way.
    bench.rig.set_values("front", &[("Dimmer".to_owned(), 200)].into(), bench.now);
    assert!(bench.rig.render(bench.now).is_none());
    // Opening the same show again is held too, and the first press takes over from there.
    bench.rig.replace_show(Arc::new(show()), bench.now);
    assert!(bench.rig.render(bench.now).is_none());
    bench.fire("blue");
    assert_eq!(bench.after(3 * SECOND)[2], 255);
}

#[test]
fn actions_that_change_nothing_do_not_take_over_a_held_look() {
    let mut bench = Bench::new(Show { cues: vec![], ..show() });
    for action in [
        Action::Go,
        Action::Back,
        Action::StopCues,
        Action::GoToCue { cue: "nope".into() },
        Action::FireScene { scene: "nope".into(), fade: None },
        Action::ReleaseScene { scene: "red".into(), fade: None },
        Action::SetMaster { level: Some(0.5), fade: 0.0 },
        Action::Blackout { on: Some(false) },
        Action::RunMacro { r#macro: "nope".into() },
    ] {
        bench.act(action.clone());
        assert!(bench.rig.render(bench.now).is_none(), "{action:?} took over the output");
    }
    bench.fire("red");
    assert!(bench.rig.render(bench.now).is_some());
}

#[test]
fn the_screen_counts_down_to_a_cue_that_follows_and_stops_counting_when_stopped() {
    let mut bench = Bench::new(show());
    bench.act(Action::GoToCue { cue: "2".into() });
    let left = bench.rig.view(None, bench.now).follow_in.expect("cue 2 follows after 3 s");
    assert!((left - 3.0).abs() < 0.01, "{left}");
    bench.after(SECOND);
    let left = bench.rig.view(None, bench.now).follow_in.unwrap();
    assert!((left - 2.0).abs() < 0.05, "{left}");
    bench.act(Action::StopCues);
    assert_eq!(bench.rig.view(None, bench.now).follow_in, None);
}

// Effects use the same tick path and DMX frame as a live service.
fn effect_show(kind: EffectKind) -> Show {
    let mut show = show();
    show.effects.push(crate::show::Effect {
        id: "fx".into(), kind, speed: 4.0, depth: 1.0, ..Default::default()
    });
    show.scenes[0].fade = 0.0;
    show.scenes[0].effects = vec!["fx".into()];
    show.scenes[0].look.insert("head".into(), Values::from([
        ("Pan".into(), 128), ("Tilt".into(), 128), ("Dimmer".into(), 200),
        ("Red".into(), 255), ("Strobe".into(), 33),
    ]));
    show
}

#[test]
fn effects_only_change_their_channels_and_never_record_the_modulation() {
    for kind in [EffectKind::Rainbow, EffectKind::Chase, EffectKind::Pulse, EffectKind::Flicker,
        EffectKind::Strobe, EffectKind::Circle] {
        let mut plain = effect_show(kind);
        plain.scenes[0].effects.clear();
        let mut base = Bench::new(plain);
        base.fire("red");
        let expected = base.after(Duration::ZERO);
        let mut bench = Bench::new(effect_show(kind));
        bench.fire("red");
        let mut changed = false;
        for _ in 0..160 {
            let frame = bench.after(Duration::from_millis(25));
            for index in 0..UNIVERSE_SIZE {
                let allowed = match kind {
                    EffectKind::Rainbow => matches!(index, 0..=2 | 25..=27),
                    EffectKind::Circle => matches!(index, 19..=22),
                    _ => matches!(index, 0..=2 | 9 | 23),
                };
                if allowed {
                    changed |= frame[index] != expected[index];
                    if !matches!(kind, EffectKind::Rainbow | EffectKind::Circle) {
                        assert!(frame[index] <= expected[index], "{kind:?} raised channel {index}");
                    }
                } else {
                    assert_eq!(frame[index], expected[index], "{kind:?} changed channel {index}");
                }
            }
        }
        assert!(changed, "{kind:?} never changed output");
        assert_eq!(bench.rig.look(), base.rig.look());
    }
}

#[test]
fn zero_depth_is_inert_for_every_kind() {
    for kind in [EffectKind::Rainbow, EffectKind::Chase, EffectKind::Pulse, EffectKind::Flicker,
        EffectKind::Strobe, EffectKind::Circle] {
        let mut show = effect_show(kind);
        show.effects[0].depth = 0.0;
        let mut bench = Bench::new(show);
        bench.fire("red");
        let frame = bench.after(Duration::ZERO);
        for _ in 0..160 { assert_eq!(bench.after(Duration::from_millis(25)), frame); }
    }
}

#[test]
fn chase_follows_group_order_and_spread_zero_moves_together() {
    let mut show = effect_show(EffectKind::Chase);
    show.effects[0].target = Target::Group("g".into());
    show.effects[0].spread = 1.0;
    show.effects[0].speed = 3.0;
    // Deliberately different from fixture order.
    show.groups[0].fixtures = vec!["head".into(), "front".into(), "spot".into()];
    let mut bench = Bench::new(show.clone());
    bench.fire("red");
    let first = bench.after(Duration::ZERO);
    assert_eq!(first[23], 200);
    assert!(first[0] < 100 && first[9] < 100);
    assert_eq!(bench.after(SECOND)[0], 255);
    assert_eq!(bench.after(SECOND)[9], 200);
    show.effects[0].spread = 0.0;
    let mut together = Bench::new(show);
    together.fire("red");
    let frame = together.after(Duration::from_millis(1500));
    assert_eq!((frame[0], frame[9], frame[23]), (0, 0, 0));
}

#[test]
fn strobe_is_limited_to_ten_flashes_per_second_without_tidy() {
    for speed in [0.01, 0.0, -1.0] {
        let mut show = effect_show(EffectKind::Strobe);
        show.effects[0].speed = speed;
        let mut bench = Bench::new(show);
        bench.fire("red");
        let mut was_on = bench.after(Duration::ZERO)[9] > 0;
        let mut rises = Vec::new();
        for tick in 1..=400 {
            let on = bench.after(Duration::from_millis(25))[9] > 0;
            if on && !was_on { rises.push(tick); }
            was_on = on;
        }
        assert!((99..=100).contains(&rises.len()));
        assert!(rises.windows(2).all(|pair| pair[1] - pair[0] >= 4));
    }
}

#[test]
fn effects_fade_in_with_their_scene_and_go_out_with_it() {
    let mut show = effect_show(EffectKind::Pulse);
    show.scenes[0].fade = 2.0;
    show.scenes[0].fade_out = Some(2.0);
    let mut bench = Bench::new(show);
    // Pre-set the look so this test measures the effect envelope independently.
    let look = bench.rig.show.scenes[0].look.clone();
    for (id, values) in look { bench.rig.set_values(&id, &values, bench.now); }
    bench.fire("red");
    assert_eq!(bench.after(Duration::ZERO)[9], 200);
    assert_eq!(bench.after(SECOND)[9], 150); // half envelope, half pulse
    assert_eq!(bench.after(SECOND)[9], 0);
    bench.act(Action::ReleaseScene { scene: "red".into(), fade: None });
    assert!(!bench.active().contains(&"red".into()));
    // Released, the scene's lights go out in its fade-out time like any scene's, and its effect with them.
    assert_eq!(bench.after(SECOND * 3)[9], 0);
    assert!(bench.rig.view(None, bench.now).effects.is_empty());
}

#[test]
fn shared_effect_runs_once_and_release_keeps_the_next_scenes_look() {
    let mut show = effect_show(EffectKind::Pulse);
    show.scenes[1].fade = 0.0;
    show.scenes[1].effects = vec!["fx".into()];
    let mut bench = Bench::new(show);
    bench.fire("red");
    bench.after(SECOND);
    bench.fire("blue");
    assert_eq!(bench.after(Duration::ZERO)[9], 100); // no restart or double modulation
    assert_eq!(bench.rig.view(None, bench.now).effects, ["fx"]);
    bench.act(Action::ReleaseScene { scene: "red".into(), fade: Some(0.0) });
    assert_eq!(bench.after(Duration::ZERO)[2], 128);
    bench.act(Action::ReleaseScene { scene: "blue".into(), fade: Some(0.0) });
    assert_eq!(bench.after(Duration::ZERO)[..3], [0, 0, 0]); // released like any scene
    bench.fire("red"); // sole user starts again at phase zero
    assert_eq!(bench.after(Duration::ZERO)[9], 200);
}

#[test]
fn effects_obey_master_blackout_and_panic() {
    let mut bench = Bench::new(effect_show(EffectKind::Pulse));
    bench.fire("red");
    bench.act(Action::SetMaster { level: Some(0.5), fade: 0.0 });
    assert_eq!(bench.after(SECOND)[9], 50);
    bench.act(Action::Blackout { on: Some(true) });
    let dark = bench.after(Duration::ZERO);
    assert_eq!((dark[0], dark[9], dark[23]), (0, 0, 0));
    bench.act(Action::Panic);
    assert!(bench.rig.view(None, bench.now).effects.is_empty());
    let panic = bench.after(Duration::ZERO);
    assert_eq!(panic[9], 255);
    assert_eq!(bench.after(SECOND * 2), panic);
}

#[test]
fn flicker_is_deterministic_and_gentle() {
    let mut a = Bench::new(effect_show(EffectKind::Flicker));
    let mut b = Bench::new(effect_show(EffectKind::Flicker));
    a.fire("red"); b.fire("red");
    let mut previous = a.after(Duration::ZERO)[9];
    for _ in 0..160 {
        let frame = a.after(Duration::from_millis(25));
        assert_eq!(frame, b.after(Duration::from_millis(25)));
        assert!((90..=200).contains(&frame[9]));
        assert!(frame[9].abs_diff(previous) <= 17);
        previous = frame[9];
    }
}

#[test]
fn old_json_and_invalid_effect_parameters_are_harmless() {
    let old = Show::parse(r#"{"scenes":[{"id":"old"}]}"#).unwrap();
    assert!(old.effects.is_empty() && old.scenes[0].effects.is_empty());
    for odd in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -1.0, 0.0] {
        for kind in [EffectKind::Rainbow, EffectKind::Chase, EffectKind::Pulse,
            EffectKind::Flicker, EffectKind::Strobe, EffectKind::Circle] {
            let mut show = effect_show(kind);
            show.effects[0].speed = odd; show.effects[0].spread = odd; show.effects[0].depth = odd;
            let mut raw = Bench::new(show.clone());
            raw.fire("red"); raw.after(SECOND);
            show.scenes[0].effects.extend(["missing".into(), "fx".into()]);
            show.tidy().unwrap();
            assert!(show.effects[0].speed.is_finite() && show.effects[0].speed > 0.0);
            assert_eq!(show.effects[0].spread, 0.0);
            assert_eq!(show.effects[0].depth, 0.0);
            assert_eq!(show.scenes[0].effects, ["fx"]);
            assert_eq!(Show::parse(&show.to_json()).unwrap(), show);
        }
    }
}

#[test]
fn missing_or_empty_targets_do_nothing_and_effects_do_not_take_over_held_output() {
    for target in [Target::Group("gone".into()), Target::Fixture("gone".into()), Target::Group("empty".into())] {
        let mut show = effect_show(EffectKind::Rainbow);
        show.effects[0].target = target;
        show.groups.push(Group { id: "empty".into(), ..Default::default() });
        show.tidy().unwrap();
        let mut bench = Bench::new(show);
        bench.rig.advance(bench.now + SECOND);
        assert!(bench.rig.render(bench.now).is_none());
        bench.fire("red");
        let frame = bench.after(Duration::ZERO);
        assert_eq!(bench.after(SECOND), frame);
        bench.rig.replace_show(Arc::new(effect_show(EffectKind::Pulse)), bench.now);
        bench.rig.advance(bench.now + SECOND);
        assert!(bench.rig.render(bench.now).is_none());
        assert!(bench.rig.view(None, bench.now).effects.is_empty());
    }
}

#[test]
fn universes_are_isolated_and_tests_are_scoped() {
    let now = Instant::now();
    let mut show = show();
    show.fixtures.iter_mut().for_each(|f| f.universe = 2);
    let mut rig = Rig::new(Arc::new(show), now);
    rig.set_values("spot", &Values::from([("Dimmer".into(), 173)]), now);
    let frames = rig.render_all(now).unwrap();
    assert_eq!(frames.levels[0], [0; 512]);
    assert_eq!(frames.levels[1][9], 173);
    assert_eq!(frames.levels[2], [0; 512]);
    assert_eq!(frames.active, [true, true, false, false], "universe 1 always goes out");
    rig.set_test_universe(2, 9, Some(42));
    rig.set_test(9, Some(81));
    let frames = rig.render_all(now).unwrap();
    assert_eq!((frames.levels[0][9], frames.levels[1][9]), (81, 42));
    rig.set_test_universe(2, 9, None);
    assert_eq!(rig.render_all(now).unwrap().levels[1][9], 173);
}

#[test]
fn legacy_show_has_identical_serialization_and_first_frame() {
    let old = r#"{"fixtures":[{"id":"a","name":"A","profile":"generic-dimmer","address":1}]}"#;
    let show = Show::parse(old).unwrap();
    assert_eq!(show.fixtures[0].universe, 1);
    let saved = serde_json::to_string(&show).unwrap();
    assert!(!saved.contains("universe"));
    let mut explicitly_one = show.clone();
    explicitly_one.fixtures[0].universe = 1;
    assert_eq!(serde_json::to_string(&explicitly_one).unwrap(), saved);
    let now = Instant::now();
    let mut rig = Rig::new(Arc::new(show), now);
    rig.set_values("a", &Values::from([("Dimmer".into(), 91)]), now);
    let frames = rig.render_all(now).unwrap();
    let mut expected = [0; 512]; expected[0] = 91;
    assert_eq!(frames.levels[0], expected);
    assert_eq!(rig.render(now).unwrap(), expected);
    assert!(frames.levels[1..].iter().all(|f| *f == [0; 512]));
    for universe in [0, 5] {
        let mut invalid = explicitly_one.clone(); invalid.fixtures[0].universe = universe;
        assert!(invalid.tidy().is_err());
    }
    explicitly_one.fixtures[0].universe = 2;
    explicitly_one.fixtures[0].address = 513;
    assert!(explicitly_one.tidy().is_err());
}

#[test]
fn manual_scenes_cancel_follow_but_cues_schedule_it() {
    for action in [
        Action::FireScene { scene: "red".into(), fade: None },
        Action::ToggleScene { scene: "blue".into(), fade: None },
        Action::ReleaseScene { scene: "red".into(), fade: None },
    ] {
        let mut bench = Bench::new(show());
        bench.act(Action::GoToCue { cue: "2".into() });
        assert!(bench.rig.view(None, bench.now).follow_in.is_some());
        bench.act(action);
        assert!(bench.rig.view(None, bench.now).follow_in.is_none());
        bench.after(SECOND * 4);
        assert_eq!(bench.rig.saved().cue.as_deref(), Some("2"));
    }
    let mut bench = Bench::new(show());
    bench.act(Action::GoToCue { cue: "2".into() });
    bench.after(SECOND * 4);
    assert_eq!(bench.rig.saved().cue.as_deref(), Some("3"));
}

#[test]
fn a_macro_starting_a_scene_leaves_the_cue_countdown_alone() {
    let mut bench = Bench::new(with_macro(false, vec![(0.0, Action::FireScene { scene: "red".into(), fade: None })]));
    bench.act(Action::GoToCue { cue: "2".into() });
    bench.act(Action::RunMacro { r#macro: "m".into() });
    bench.after(SECOND);
    assert!(bench.rig.view(None, bench.now).follow_in.is_some(), "a macro step is not a person taking over");
    bench.after(SECOND * 4);
    assert_eq!(bench.rig.saved().cue.as_deref(), Some("3"));
}

#[test]
fn back_on_first_cue_stops_follow() {
    let mut show = show();
    show.cues[0].follow = Some(1.0);
    let mut bench = Bench::new(show);
    bench.act(Action::Go);
    bench.act(Action::Back);
    assert!(bench.rig.view(None, bench.now).follow_in.is_none());
    bench.after(SECOND * 2);
    assert_eq!(bench.rig.saved().cue.as_deref(), Some("1"));
}

#[test]
fn blackout_darkens_tests_and_replacement_clears_every_universe() {
    let mut bench = Bench::new(show());
    bench.rig.set_test_universe(1, 9, Some(255));
    bench.rig.set_test_universe(2, 511, Some(123));
    bench.act(Action::Blackout { on: Some(true) });
    let frames = bench.rig.render_all(bench.now).unwrap();
    assert_eq!(frames.levels[0][9], 0);
    assert_eq!(frames.levels[1][511], 0);
    bench.act(Action::Blackout { on: Some(false) });
    assert_eq!(bench.rig.render_all(bench.now).unwrap().levels[1][511], 123);
    bench.rig.replace_show(Arc::new(show()), bench.now);
    assert!(bench.rig.tests.is_empty());
    assert!(bench.rig.render(bench.now).is_none());
    bench.fire("red");
    assert_eq!(bench.rig.render_all(bench.now).unwrap().levels[1][511], 0);
}

#[test]
fn held_replacement_and_changed_patches_never_restore_output() {
    let mut bench = Bench::new(show());
    bench.fire("red");
    let old = bench.rig.saved();
    for change in 0..5 {
        let mut other = show();
        match change {
            0 => other.fixtures[0].address = 100,
            1 => other.fixtures[0].universe = 2,
            2 => other.fixtures[0].profile = "generic-dimmer".into(),
            3 => { let mut f = other.fixtures[0].clone(); f.id = "added".into(); f.address = 200; other.fixtures.push(f); },
            _ => { other.fixtures.pop(); },
        }
        let mut again = Bench::new(other.clone());
        again.rig.restore(&old, again.now);
        assert!(again.rig.render(again.now).is_none());
        bench.rig.replace_show(Arc::new(other.clone()), bench.now);
        let held: Saved = serde_json::from_str(&serde_json::to_string(&bench.rig.saved()).unwrap()).unwrap();
        assert!(held.held && held.look.is_empty());
        let mut restarted = Bench::new(other);
        restarted.rig.restore(&held, restarted.now);
        assert!(restarted.rig.render(restarted.now).is_none());
    }
}

#[test]
fn a_held_restart_keeps_master_and_blackout() {
    for blackout in [false, true] {
        let mut bench = Bench::new(show());
        bench.fire("red");
        bench.act(Action::SetMaster { level: Some(0.0), fade: 0.0 });
        bench.act(Action::Blackout { on: Some(blackout) });
        bench.rig.replace_show(Arc::new(show()), bench.now);
        let held: Saved = serde_json::from_str(&serde_json::to_string(&bench.rig.saved()).unwrap()).unwrap();
        assert!(held.held);
        let mut restarted = Bench::new(show());
        restarted.rig.restore(&held, restarted.now);
        assert!(restarted.rig.render(restarted.now).is_none(), "still held");
        restarted.fire("red");
        let mut before = Bench::new(show());
        before.act(Action::SetMaster { level: Some(0.0), fade: 0.0 });
        before.act(Action::Blackout { on: Some(blackout) });
        before.fire("red");
        assert_eq!(restarted.rig.render(restarted.now), before.rig.render(before.now), "the same as with no restart");
        assert_eq!(restarted.rig.saved().master, 0.0);
        assert_eq!(restarted.rig.saved().blackout, blackout);
    }
}

#[test]
fn taps_set_the_tempo_and_effects_on_beats_follow_it() {
    let mut show = effect_show(EffectKind::Pulse);
    show.effects[0].beats = Some(1.0);
    let mut bench = Bench::new(show);
    bench.fire("red");
    assert_eq!(bench.rig.view(None, bench.now).tempo, 120.0);
    // Four taps half a second apart: 120 beats a minute; then four 0.4 s apart: 150.
    for _ in 0..4 {
        bench.act(Action::TapTempo);
        bench.after(Duration::from_millis(500));
    }
    assert!((bench.rig.view(None, bench.now).tempo - 120.0).abs() < 0.5);
    bench.after(Duration::from_secs(3)); // a long pause starts a new count
    for _ in 0..4 {
        bench.act(Action::TapTempo);
        bench.after(Duration::from_millis(400));
    }
    let tempo = bench.rig.view(None, bench.now).tempo;
    assert!((tempo - 150.0).abs() < 0.5, "{tempo}");
    // At 150 a one-beat pulse lasts 0.4 s: the front light is at the same level a whole beat later.
    let a = bench.after(Duration::ZERO)[0];
    let b = bench.after(Duration::from_millis(400))[0];
    assert!((i16::from(a) - i16::from(b)).abs() <= 3, "{a} vs {b}");
}

#[test]
fn a_new_tempo_does_not_make_the_effects_jump() {
    let mut show = effect_show(EffectKind::Pulse);
    show.effects[0].beats = Some(4.0);
    let mut bench = Bench::new(show);
    bench.fire("red");
    let before = bench.after(Duration::from_millis(700))[0];
    bench.act(Action::SetTempo { bpm: 90.0 });
    let after = bench.after(Duration::ZERO)[0];
    assert!((i16::from(before) - i16::from(after)).abs() <= 2, "{before} jumped to {after}");
    // Out of range and nonsense tempos are kept in range or ignored.
    bench.act(Action::SetTempo { bpm: 1000.0 });
    assert_eq!(bench.rig.view(None, bench.now).tempo, 240.0);
    bench.act(Action::SetTempo { bpm: f32::NAN });
    assert_eq!(bench.rig.view(None, bench.now).tempo, 240.0);
}

#[test]
fn tapping_never_takes_over_a_held_look() {
    let mut bench = Bench::new(show());
    bench.act(Action::TapTempo);
    assert!(bench.rig.render(bench.now).is_none(), "a tap alone sends nothing");
}

#[test]
fn a_macro_counting_beats_stretches_with_the_tempo() {
    let mut show = show();
    show.scenes.iter_mut().for_each(|s| s.fade = 0.0);
    show.macros.push(Macro {
        id: "song".into(),
        steps: vec![
            Step { wait: 0.0, beats: None, action: Action::SetTempo { bpm: 120.0 } },
            Step { wait: 0.0, beats: None, action: Action::FireScene { scene: "red".into(), fade: None } },
            // Eight beats: 4 s at 120, but the band slows to 60 halfway, so 2 s + 4 s = 6 s.
            Step { wait: 4.0, beats: Some(8.0), action: Action::FireScene { scene: "blue".into(), fade: None } },
        ],
        ..Default::default()
    });
    show.tidy().unwrap();
    let mut bench = Bench::new(show);
    bench.act(Action::RunMacro { r#macro: "song".into() });
    bench.after(Duration::from_secs(2));
    bench.act(Action::SetTempo { bpm: 60.0 });
    bench.after(Duration::from_millis(3900));
    assert_eq!(bench.after(Duration::ZERO)[..3], [255, 0, 0], "still red at 5.9 s");
    assert_eq!(bench.after(Duration::from_millis(200))[..3], [0, 0, 255], "blue at 6.1 s");
}

#[test]
fn haze_stops_when_its_scene_is_released_and_on_panic() {
    let mut show = show();
    show.fixtures.push(Fixture { id: "hazer".into(), name: "hazer".into(), profile: "generic-hazer".into(), address: 40, ..Default::default() });
    show.scenes.push(Scene {
        id: "hazy".into(),
        name: "hazy".into(),
        look: [("hazer".to_string(), Values::from([("Haze".into(), 200), ("Fan".into(), 180)]))].into(),
        ..Default::default()
    });
    show.tidy().unwrap();
    let mut bench = Bench::new(show);
    bench.fire("hazy");
    assert_eq!(bench.after(Duration::ZERO)[39..41], [200, 180]);
    bench.act(Action::ReleaseScene { scene: "hazy".into(), fade: Some(0.0) });
    assert_eq!(bench.after(Duration::from_millis(50))[39..41], [0, 0], "the song's end turns the haze off");
    bench.fire("hazy");
    bench.after(Duration::ZERO);
    bench.act(Action::Panic);
    assert_eq!(bench.after(Duration::ZERO)[39..41], [0, 0], "Panic turns the haze off");
}

#[test]
fn a_tempo_set_by_one_macro_retimes_another_one_waiting_in_beats() {
    let mut show = show();
    show.scenes.iter_mut().for_each(|s| s.fade = 0.0);
    show.macros.push(Macro {
        id: "waiting".into(),
        steps: vec![
            Step { wait: 0.0, beats: None, action: Action::FireScene { scene: "red".into(), fade: None } },
            // Four beats: 2 s at 120; the other macro halves the tempo after 1 s, so 1 s + 2 s = 3 s.
            Step { wait: 2.0, beats: Some(4.0), action: Action::FireScene { scene: "blue".into(), fade: None } },
        ],
        ..Default::default()
    });
    show.macros.push(Macro {
        id: "slower".into(),
        steps: vec![Step { wait: 0.0, beats: None, action: Action::SetTempo { bpm: 60.0 } }],
        ..Default::default()
    });
    show.tidy().unwrap();
    let mut bench = Bench::new(show);
    bench.act(Action::RunMacro { r#macro: "waiting".into() });
    bench.after(Duration::from_secs(1));
    bench.act(Action::RunMacro { r#macro: "slower".into() });
    bench.after(Duration::from_millis(1900));
    assert_eq!(bench.after(Duration::ZERO)[..3], [255, 0, 0], "still red at 2.9 s");
    assert_eq!(bench.after(Duration::from_millis(200))[..3], [0, 0, 255], "blue at 3.1 s");
}

#[test]
fn the_next_song_in_a_medley_takes_over_from_the_last() {
    let mut show = show();
    show.scenes.iter_mut().for_each(|s| s.fade = 0.0);
    let song = |id: &str, beats: f32| Macro {
        id: id.into(),
        steps: vec![
            Step { wait: 0.0, beats: None, action: Action::SetTempo { bpm: 120.0 } },
            Step { wait: 0.0, beats: None, action: Action::FireScene { scene: "blue".into(), fade: None } },
            Step { wait: beats / 2.0, beats: Some(beats), action: Action::FireScene { scene: "red".into(), fade: None } },
        ],
        song: true,
        ..Default::default()
    };
    show.macros.push(song("first", 4.0));
    show.macros.push(song("second", 20.0));
    // A macro that only sets a tempo is not a song, and ends nothing (review 9).
    show.macros.push(Macro {
        id: "tempo".into(),
        steps: vec![Step { wait: 0.0, beats: None, action: Action::SetTempo { bpm: 120.0 } }],
        ..Default::default()
    });
    show.tidy().unwrap();
    let mut bench = Bench::new(show);
    bench.act(Action::RunMacro { r#macro: "first".into() });
    bench.after(Duration::from_millis(500));
    bench.act(Action::RunMacro { r#macro: "second".into() });
    // The first song would have gone to red at 2 s; it was stopped, so the second song's blue stays.
    assert_eq!(bench.after(Duration::from_secs(3))[..3], [0, 0, 255], "the second song holds the lights");
    bench.act(Action::RunMacro { r#macro: "tempo".into() });
    // The second song goes on to red at 10 s.
    assert_eq!(bench.after(Duration::from_secs(8))[..3], [255, 0, 0], "a tempo macro left the song running");
    // Pressing a running song stops it rather than starting it over.
    bench.act(Action::RunMacro { r#macro: "first".into() });
    assert!(bench.rig.view(None, bench.now).macros.contains(&"first".to_owned()));
    bench.act(Action::RunMacro { r#macro: "first".into() });
    assert!(!bench.rig.view(None, bench.now).macros.contains(&"first".to_owned()), "a song pressed again stops");
}

#[test]
fn the_look_before_comes_back_and_goes_again() {
    let mut bench = Bench::new(show());
    let before = |b: &Bench| b.rig.view(None, b.now).before;
    bench.act(Action::LookBefore);
    assert!(bench.rig.render(bench.now).is_none(), "nothing was on, so nothing is sent");
    bench.fire("red");
    assert_eq!(before(&bench), None, "there was no look before the first one");
    let red = bench.after(SECOND * 3);
    bench.fire("blue");
    let blue = bench.after(SECOND * 3);
    assert_ne!(red[..], blue[..]);
    // Pressing the same scene again and again keeps what was before it.
    for _ in 0..5 {
        bench.fire("blue");
        bench.after(SECOND);
    }
    assert_eq!(before(&bench), Some(vec!["red".to_owned()]));
    bench.act(Action::LookBefore);
    let half = bench.after(SECOND)[0];
    assert!(half > 20 && half < 235, "it fades: {half}");
    // A finger that bounced does not send it back again.
    assert_eq!(bench.after(SECOND * 2)[..], red[..]);
    assert_eq!(bench.active(), ["red"]);
    bench.act(Action::LookBefore);
    bench.act(Action::LookBefore);
    assert_eq!(bench.after(SECOND * 3)[..], blue[..]);

    // Turning a scene off can be taken back too, and a fader moved in between comes along.
    bench.act(Action::SetIntensity { target: Target::Fixture("spot".into()), level: Some(0.5), fade: 0.0 });
    let set = bench.after(SECOND);
    bench.act(Action::ReleaseScene { scene: "blue".into(), fade: None });
    bench.after(SECOND * 3);
    bench.act(Action::LookBefore);
    assert_eq!(bench.after(SECOND * 3)[..], set[..]);
}

#[test]
fn the_look_before_leaves_panic_blackout_and_the_master_alone() {
    let mut show = show();
    show.macros = vec![Macro { id: "m".into(), name: "m".into(), steps: vec![
        Step { wait: 0.0, beats: None, action: Action::FireScene { scene: "blue".into(), fade: Some(0.0) } },
        Step { wait: 2.0, beats: None, action: Action::FireScene { scene: "red".into(), fade: Some(0.0) } },
        Step { wait: 2.0, beats: None, action: Action::FireScene { scene: "blue".into(), fade: Some(0.0) } }], ..Default::default() }];
    let mut bench = Bench::new(show);
    bench.fire("red");
    let red = bench.after(SECOND * 3);
    // The look before a macro is the one from before all of it, and going back stops it.
    bench.act(Action::RunMacro { r#macro: "m".into() });
    bench.after(SECOND * 3);
    bench.act(Action::LookBefore);
    bench.after(SECOND * 3);
    assert_eq!(bench.after(SECOND * 3)[..], red[..]);
    assert!(bench.rig.view(None, bench.now).macros.is_empty());

    bench.fire("blue");
    bench.after(SECOND * 3);
    bench.act(Action::SetMaster { level: Some(0.5), fade: 0.0 });
    bench.act(Action::Blackout { on: Some(true) });
    bench.act(Action::LookBefore);
    bench.after(SECOND * 3);
    let live = bench.rig.view(None, bench.now);
    assert!(live.blackout && (live.master - 0.5).abs() < 0.01 && live.scenes == ["red"]);
    bench.act(Action::Panic);
    let full = bench.after(SECOND * 3);
    bench.act(Action::LookBefore);
    assert_eq!(bench.after(SECOND * 3)[..], full[..], "Panic has its own undo");
    assert!(bench.rig.view(None, bench.now).panic);
    // Another show's lights have no look before.
    let other = bench.rig.show.clone();
    bench.rig.replace_show(other, bench.now);
    assert_eq!(bench.rig.view(None, bench.now).before, None);
}

/// `show()` with "blue" as the safe look, a house light, haze and an effect that "red" runs.
fn safe_show() -> Show {
    let mut show = show();
    show.safe_look = Some("blue".into());
    show.fixtures.push(Fixture { id: "house".into(), name: "house".into(), profile: "generic-dimmer".into(), address: 40, house: true, follows_master: true, ..Default::default() });
    show.effects.push(crate::show::Effect { id: "fx".into(), kind: crate::show::EffectKind::Pulse, speed: 4.0, depth: 1.0, ..Default::default() });
    show.scenes[0].effects = vec!["fx".into()];
    show.tidy().unwrap();
    show
}

#[test]
fn the_safe_look_comes_up_from_anything() {
    let level = |target: &str, level| Action::SetIntensity { target: Target::Fixture(target.into()), level: Some(level), fade: 0.0 };
    // From dark, for comparison.
    let mut clean = Bench::new(safe_show());
    clean.act(level("house", 0.4));
    clean.act(Action::SafeLook);
    let safe = clean.after(SECOND * 3);
    assert_eq!((safe[2], safe[9], safe[39]), (255, 0, 102), "blue, the spot out, the house lights as they were");
    for wrong in [
        vec![Action::FireScene { scene: "red".into(), fade: None }],
        vec![Action::GoToCue { cue: "2".into() }],
        vec![Action::FireScene { scene: "red".into(), fade: None }, Action::Blackout { on: Some(true) }],
        vec![Action::FireScene { scene: "red".into(), fade: None }, Action::SetMaster { level: Some(0.0), fade: 0.0 }],
        vec![level("spot", 1.0), level("head", 1.0)],
    ] {
        let mut bench = Bench::new(safe_show());
        for action in &wrong { bench.act(action.clone()); }
        bench.act(level("house", 0.4));
        bench.after(SECOND * 2);
        bench.act(Action::SafeLook);
        let frame = bench.after(SECOND * 5);
        // The head's colour and position stay: nobody sees them, its dimmer is at zero.
        assert_eq!((&frame[..19], frame[39]), (&safe[..19], safe[39]), "{wrong:?}");
        let live = bench.rig.view(None, bench.now);
        assert!(live.safe && !live.blackout && live.master == 1.0 && live.effects.is_empty() && live.scenes == ["blue"], "{wrong:?}");
        assert_eq!(live.fixtures["head"].brightness, 0.0);
    }
    // Panic's house lights stay up: the safe look never darkens the room.
    let mut bench = Bench::new(safe_show());
    bench.fire("red");
    bench.act(Action::Panic);
    bench.after(SECOND);
    bench.act(Action::SafeLook);
    let frame = bench.after(SECOND * 3);
    assert_eq!((frame[2], frame[39]), (255, 255));
    assert!(!bench.rig.panic_on());
}

#[test]
fn the_safe_look_holds_until_somebody_starts_something() {
    let mut bench = Bench::new(safe_show());
    let state = |b: &Bench| { let live = b.rig.view(None, b.now); (live.safe, live.by_hand) };
    bench.act(Action::GoToCue { cue: "1".into() });
    bench.after(SECOND);
    let red = bench.rig.view(None, bench.now).scenes;
    bench.act(Action::SafeLook);
    bench.act(Action::SafeLook);
    assert_eq!(state(&bench), (true, true));
    // Setting it right by hand does not let ProPresenter go on.
    bench.act(Action::SetMaster { level: Some(0.8), fade: 0.0 });
    bench.act(Action::SetIntensity { target: Target::House, level: Some(1.0), fade: 0.0 });
    bench.act(Action::Blackout { on: Some(true) });
    bench.act(Action::Panic);
    assert_eq!(state(&bench), (true, true));
    // The next cue is the one after where the list was, and follows by itself again.
    bench.act(Action::Go);
    assert_eq!(state(&bench), (false, false));
    let live = bench.rig.view(None, bench.now);
    assert!(live.cue.as_deref() == Some("2") && live.follow_in.is_some());
    // And the look before is one press away, or one to let the rest go on.
    let mut bench = Bench::new(safe_show());
    bench.fire("red");
    bench.after(SECOND * 3);
    bench.act(Action::SafeLook);
    bench.after(SECOND * 3);
    bench.act(Action::LookBefore);
    assert_eq!((state(&bench), bench.active()), ((false, false), red));
    bench.after(SECOND * 3);
    bench.act(Action::SafeLook);
    bench.rig.set_by_hand(false, bench.now);
    assert_eq!(state(&bench), (true, false));
    // "Only by hand" that was on before stays on.
    bench.rig.set_by_hand(true, bench.now);
    bench.act(Action::SafeLook);
    bench.fire("red");
    assert_eq!(state(&bench), (false, true));
    // Edited meanwhile: nothing left that starts by itself, and then something again.
    bench.rig.set_by_hand(false, bench.now);
    bench.act(Action::SafeLook);
    let mut calm = safe_show();
    calm.cues.iter_mut().for_each(|c| c.follow = None);
    let calm = Arc::new(calm);
    bench.rig.set_show(calm.clone(), bench.now);
    assert_eq!(state(&bench), (true, false));
    bench.rig.set_show(Arc::new(safe_show()), bench.now);
    assert_eq!(state(&bench), (true, true));
    // Turned off by a person, another edit leaves it off. Turned on by a person, it stays.
    bench.rig.set_by_hand(false, bench.now);
    bench.rig.set_show(Arc::new(safe_show()), bench.now);
    assert_eq!(state(&bench), (true, false));
    bench.rig.set_by_hand(true, bench.now);
    bench.rig.set_show(calm, bench.now);
    assert_eq!(state(&bench), (true, true));
    // In a set time, a rule or a macro it is left out.
    let mut show = safe_show();
    show.macros.push(Macro { id: "m".into(), steps: vec![Step { wait: 0.0, beats: None, action: Action::SafeLook }], ..Default::default() });
    show.tidy().unwrap();
    assert!(show.macros[0].steps.is_empty());
    // None chosen, or its scene deleted: nothing happens, and what it held goes on.
    bench.rig.set_by_hand(false, bench.now);
    bench.act(Action::SafeLook);
    let mut show = safe_show();
    // The service view forgets what it left out, once that is gone; twice counts once.
    show.service_hidden = ["blue", "red", "red", "nothing"].map(String::from).to_vec();
    show.scenes.retain(|s| s.id != "blue");
    show.tidy().unwrap();
    assert_eq!(show.safe_look, None);
    assert_eq!(show.service_hidden, ["red"]);
    bench.rig.set_show(Arc::new(show), bench.now);
    assert_eq!(state(&bench), (false, false));
    bench.act(Action::SafeLook);
    assert_eq!(state(&bench), (false, false));
}

#[test]
fn a_preview_shows_what_a_press_would_leave_and_touches_nothing() {
    let mut bench = Bench::new(show());
    bench.fire("red");
    bench.act(Action::Blackout { on: Some(true) });
    let before = bench.after(SECOND * 3);
    let look = |bench: &Bench, action: Action| Rig::preview(bench.rig.show.clone(), &bench.rig.saved(), &action);
    let blue = look(&bench, Action::FireScene { scene: "blue".into(), fade: None });
    assert_eq!((blue["front"].color.as_str(), blue["front"].brightness), ("#0000ff", 1.0));
    assert_eq!(blue["spot"].brightness, 200.0 / 255.0, "what the scene does not set stays, as it will");
    assert_eq!(look(&bench, Action::GoToCue { cue: "2".into() })["front"].color, "#0000ff");
    assert_eq!(look(&bench, Action::ReleaseScene { scene: "red".into(), fade: None })["front"].brightness, 0.0);
    assert_eq!((bench.after(SECOND), bench.active()), (before, vec!["red".to_owned()]));
}

#[test]
fn a_walk_through_the_cues_ends_where_the_service_does() {
    let show = Arc::new(serde_json::from_str::<Show>(include_str!("../../../../examples/sample-service.json")).unwrap());
    let walk = Rig::walk(show.clone(), false);
    assert_eq!(walk.len(), show.cues.len());
    // The same as pressing GO each time, with every fade over. A cue that follows by itself is not counted twice.
    let now = Instant::now();
    let mut rig = Rig::new(show.clone(), now);
    let later = |i: usize| now + Duration::from_secs(1000 * i as u64);
    for (i, look) in walk.iter().enumerate() {
        rig.perform(&Action::Go, later(i));
        rig.perform(&Action::StopCues, later(i));
        for (id, light) in rig.view(None, later(i) + Duration::from_secs(900)).fixtures {
            assert_eq!((&look[&id].color, look[&id].brightness), (&light.color, light.brightness), "cue {}: {id}", i + 1);
        }
    }
    assert!(walk.iter().any(|look| look.values().any(|light| light.brightness > 0.5)));
    // Without the effects: what each light is set to. An effect only takes some of it away, and never lights a dark light.
    let still = Rig::walk(show.clone(), true);
    for (moving, still) in walk.iter().zip(&still) {
        assert!(moving.iter().all(|(id, light)| light.brightness <= still[id].brightness + 0.01));
    }
    let mut show = effect_show(EffectKind::Pulse);
    show.cues = vec![crate::show::Cue { id: "c".into(), scene: "red".into(), ..Default::default() }];
    let scene = show.scenes[0].look.keys().next().unwrap().clone();
    let still = Rig::walk(Arc::new(show.clone()), true)[0][&scene].brightness;
    show.effects.clear();
    show.scenes[0].effects.clear();
    assert_eq!(still, Rig::walk(Arc::new(show), false)[0][&scene].brightness);
    assert!(still > 0.5, "{still}");
}

#[test]
fn checking_the_lights_shows_one_at_a_time_and_leaves_the_look_alone() {
    let mut show = show();
    // Across the plan: the head, then the spot, then the front light one row lower.
    for (i, (x, y)) in [(0.1, 0.9), (0.6, 0.1), (0.2, 0.12)].into_iter().enumerate() {
        (show.fixtures[i].x, show.fixtures[i].y) = (x, y);
    }
    let mut bench = Bench::new(show);
    bench.fire("red");
    let look = bench.after(SECOND * 5);
    let recorded = bench.rig.look();
    let light = |bench: &Bench| bench.rig.view(None, bench.now).check.and_then(|c| c.light);
    let step = |bench: &mut Bench, step: CheckStep| bench.rig.check(&step, bench.now);

    step(&mut bench, CheckStep::Start);
    assert_eq!(light(&bench).as_deref(), Some("head"));
    let first = bench.after(Duration::ZERO);
    assert_eq!((first[0], first[9]), (0, 0), "the others are dark");
    step(&mut bench, CheckStep::Works { light: "head".into() });
    step(&mut bench, CheckStep::Works { light: "head".into() });
    assert_eq!(light(&bench).as_deref(), Some("spot"), "a double tap answers once");
    assert_eq!(bench.after(Duration::ZERO)[9], 255);
    assert_eq!(bench.rig.view(None, bench.now).fixtures["spot"].brightness, 1.0, "the plan shows it too");
    let low = bench.after(Duration::from_millis(800))[9];
    assert!((60..70).contains(&low), "it breathes, and never goes out: {low}");
    step(&mut bench, CheckStep::Broken { light: "spot".into() });
    assert_eq!(bench.after(Duration::ZERO)[..3], [255, 255, 255], "white, whatever colour the look has");
    step(&mut bench, CheckStep::Back { light: "front".into() });
    assert_eq!(light(&bench).as_deref(), Some("spot"));
    step(&mut bench, CheckStep::Broken { light: "spot".into() });
    step(&mut bench, CheckStep::Works { light: "front".into() });
    let done = Checked { light: None, done: 3, of: 3, taken: false, works: vec!["head".into(), "front".into()], broken: vec!["spot".into()] };
    assert_eq!(bench.rig.view(None, bench.now).check, Some(done));
    assert_eq!(bench.after(Duration::ZERO), look, "the look is back by itself");
    assert_eq!(bench.rig.look(), recorded);
    step(&mut bench, CheckStep::Close);
    assert_eq!(bench.rig.view(None, bench.now).check, None);
}

#[test]
fn a_check_gives_the_lights_back_to_whoever_wants_them() {
    let light = |bench: &Bench| bench.rig.view(None, bench.now).check.and_then(|c| c.light);
    let wants: [&dyn Fn(&mut Bench); 9] = [
        &|b| b.fire("blue"),
        &|b| b.act(Action::Go),
        &|b| b.act(Action::Panic),
        &|b| b.act(Action::Blackout { on: None }),
        &|b| b.act(Action::SetMaster { level: Some(0.5), fade: 0.0 }),
        &|b| b.rig.set_values("spot", &[("Dimmer".to_owned(), 9)].into(), b.now),
        &|b| b.act(Action::Blackout { on: Some(true) }),
        &|b| b.rig.set_test(9, Some(40)),
        &|b| { b.after(SECOND * 601); },
    ];
    for (i, want) in wants.into_iter().enumerate() {
        let mut bench = Bench::new(show());
        bench.fire("red");
        bench.after(SECOND * 3);
        bench.rig.check(&CheckStep::Start, bench.now);
        assert!(light(&bench).is_some());
        want(&mut bench);
        assert_eq!(light(&bench), None, "{i}");
        assert!(bench.rig.view(None, bench.now).check.is_some_and(|c| c.of == 3 && c.taken == (i < 8)), "what was found is kept {i}");
    }

    // House lights that are up stay up and can be moved, so that nobody walks in the dark.
    let mut show = show();
    show.fixtures[1].house = true;
    let mut bench = Bench::new(show);
    bench.act(house(0.4, 0.0));
    bench.after(SECOND * 3);
    bench.rig.check(&CheckStep::Start, bench.now);
    assert_eq!(light(&bench).as_deref(), Some("front"));
    assert_eq!(bench.after(Duration::ZERO)[9], 102);
    bench.act(house(0.6, 0.0));
    assert_eq!((bench.after(SECOND * 3)[9], light(&bench).as_deref()), (153, Some("front")));

    // A light taken out of the show meanwhile, and one that is out of order: it is shown, to see whether it is mended.
    let mut show = (*bench.rig.show).clone();
    show.fixtures.remove(0);
    show.fixtures[0].out_of_order = true;
    bench.rig.set_show(Arc::new(show), bench.now);
    assert_eq!(light(&bench).as_deref(), Some("spot"));
    assert_eq!(bench.after(Duration::ZERO)[9], 255);
    bench.rig.check(&CheckStep::Stop, bench.now);
    assert_eq!((bench.after(Duration::ZERO)[9], light(&bench)), (0, None));
}

#[test]
fn a_check_waits_for_blackout_and_panic_and_gives_way_to_a_cue_that_follows() {
    let light = |bench: &Bench| bench.rig.view(None, bench.now).check.and_then(|c| c.light);
    for action in [Action::Blackout { on: Some(true) }, Action::Panic] {
        let mut bench = Bench::new(show());
        bench.fire("red");
        bench.after(SECOND * 3);
        bench.act(action);
        let before = bench.after(SECOND);
        bench.rig.check(&CheckStep::Start, bench.now);
        assert_eq!((bench.after(SECOND), light(&bench)), (before, None));
    }

    // Cue 3 comes three seconds after cue 2.
    let mut bench = Bench::new(show());
    bench.act(Action::GoToCue { cue: "2".into() });
    bench.rig.check(&CheckStep::Start, bench.now);
    bench.after(SECOND * 2);
    assert!(light(&bench).is_some());
    let answered = light(&bench).unwrap();
    bench.rig.check(&CheckStep::Works { light: answered }, bench.now);
    let second = light(&bench);
    bench.rig.check(&CheckStep::Start, bench.now);
    assert_eq!(light(&bench), second, "Start while it runs starts nothing over");
    bench.after(SECOND * 4);
    assert_eq!(light(&bench), None);
    assert_eq!(bench.rig.view(None, bench.now).cue.as_deref(), Some("3"));

    // A channel held on Monitor makes way, and is held again afterwards.
    let mut bench = Bench::new(show());
    bench.fire("red");
    bench.rig.set_test(200, Some(77));
    bench.rig.check(&CheckStep::Start, bench.now);
    assert_eq!(bench.after(SECOND)[200], 0);
    bench.rig.check(&CheckStep::Stop, bench.now);
    assert_eq!(bench.after(SECOND)[200], 77);
}

#[test]
fn a_check_after_opening_another_show_brings_the_look_on_stage_back() {
    let mut bench = Bench::new(show());
    bench.fire("red");
    let stage = bench.after(SECOND * 3);
    let mut other = show();
    other.name = "Another".into();
    other.fixtures[1].house = true;
    let again = |bench: &mut Bench| {
        bench.rig.check(&CheckStep::Start, bench.now);
        let during = bench.after(Duration::ZERO);
        assert_ne!(during[..3], stage[..3]);
        assert_eq!(during[9], stage[9], "house lights stay as they are on stage");
        assert!(bench.rig.saved().held);
    };
    bench.rig.replace_show(Arc::new(other.clone()), bench.now);
    assert!(bench.rig.render(bench.now).is_none());
    again(&mut bench);
    // Stopped and closed before anything was sent in between.
    bench.rig.check(&CheckStep::Close, bench.now);
    assert_eq!(bench.after(SECOND), stage);
    assert!(!bench.rig.view(None, bench.now).live);
    // Once more, over yet another show, ended by a scene: that is what plays.
    bench.rig.replace_show(Arc::new(other), bench.now);
    again(&mut bench);
    bench.fire("blue");
    assert!(bench.rig.view(None, bench.now).live);
    assert_eq!(bench.after(SECOND * 3)[..3], [0, 0, 255]);
    bench.rig.replace_show(Arc::new(show()), bench.now);
    assert!(bench.rig.render(bench.now).is_none(), "nothing old is sent again");
}

#[test]
fn a_look_prepared_off_stage_shows_only_when_it_is_put_there() {
    let mut show = show();
    show.fixtures.iter_mut().find(|f| f.id == "spot").unwrap().house = true;
    let mut bench = Bench::new(show);
    bench.fire("red");
    let before = bench.after(SECOND * 5);
    let (red, spot) = (bench.rig.view(None, bench.now).fixtures["front"].clone(), bench.rig.look()["spot"].clone());

    let start = |bench: &Bench, scene: Option<&str>| OffStage::new(bench.rig.stage_now(), scene.map(Into::into), bench.now);
    let mut aside = start(&bench, None);
    assert_eq!(aside.view(bench.now)["front"], red, "it begins as the stage is");
    let mut aside_blue = start(&bench, Some("blue"));
    assert_eq!(aside_blue.view(bench.now)["front"].color, "#0000ff");
    aside.rig.set_fixture_color("front", color::parse("#00ff00").unwrap(), bench.now);
    assert_eq!(aside.view(bench.now)["front"].color, "#00ff00");
    assert_eq!((bench.after(SECOND), bench.active()), (before, vec!["red".to_owned()]), "the stage knows nothing of it");

    // Meanwhile the house lights are moved on the real stage: putting the look there leaves them.
    bench.act(Action::SetIntensity { target: Target::House, level: Some(0.2), fade: 0.0 });
    let moved = { bench.after(SECOND * 5); bench.rig.look()["spot"].clone() };
    assert_ne!(moved, spot);
    bench.act(Action::Blackout { on: Some(true) });
    bench.rig.take_started();
    bench.rig.put(aside.result(), bench.now);
    assert!(bench.rig.take_started().is_empty(), "made from the stage, not from a scene");
    bench.after(SECOND * 5);
    assert_eq!(bench.rig.view(None, bench.now).fixtures["front"].color, "#00ff00");
    assert_eq!(bench.rig.look()["spot"], moved);
    assert!(bench.rig.view(None, bench.now).blackout, "Blackout is the booth's");
    bench.act(Action::Blackout { on: Some(false) });
    bench.act(Action::LookBefore);
    bench.after(SECOND * 5);
    assert_eq!(bench.rig.view(None, bench.now).fixtures["front"].color, red.color, "and it can be taken back");

    // House lights that were changed off stage do come along.
    aside_blue.rig.set_values("spot", &spot.iter().map(|(name, _)| (name.clone(), 77)).collect(), bench.now);
    bench.rig.put(aside_blue.result(), bench.now);
    assert!(bench.rig.take_started().iter().map(|s| s.scene.as_str()).eq(["blue"]), "noted when it is on stage");
    bench.after(SECOND * 5);
    assert_eq!((bench.active(), bench.rig.look()["spot"].values().copied().max()), (vec!["red".to_owned(), "blue".to_owned()], Some(77)));
}

#[test]
fn putting_a_prepared_look_on_stage_keeps_effects_and_macros_going() {
    let mut show = effect_show(EffectKind::Pulse);
    show.macros = vec![Macro { id: "m".into(), name: "M".into(), steps: vec![
        Step { wait: 0.0, beats: None, action: Action::SetMaster { level: Some(1.0), fade: 0.0 } },
        Step { wait: 60.0, beats: None, action: Action::SetMaster { level: Some(0.5), fade: 0.0 } },
    ], ..Default::default() }];
    let mut bench = Bench::new(show);
    bench.fire("red");
    bench.act(Action::RunMacro { r#macro: "m".into() });
    bench.after(SECOND);
    let aside = OffStage::new(bench.rig.stage_now(), None, bench.now);
    assert_eq!(aside.rig.stand().effects, vec![("fx".to_owned(), "red".to_owned())]);
    bench.rig.put(aside.result(), bench.now);
    bench.after(SECOND * 5);
    assert_eq!((bench.rig.stand().effects.len(), bench.rig.runs.len()), (1, 1));
}

#[test]
fn a_gentle_show_never_flashes_more_than_three_times_a_second() {
    // (kind, beats): its own fastest time, and half beats at 200 a minute.
    for (kind, beats) in [(EffectKind::Strobe, None), (EffectKind::Strobe, Some(0.5)), (EffectKind::Pulse, None), (EffectKind::Chase, None), (EffectKind::Flicker, None)] {
        let mut show = effect_show(kind);
        show.gentle_flashing = true;
        (show.effects[0].speed, show.effects[0].beats, show.effects[0].spread) = (0.01, beats, 1.0);
        let mut bench = Bench::new(show);
        bench.act(Action::SetTempo { bpm: 200.0 });
        bench.fire("red");
        // Every light together: what the room sees.
        let mut levels = vec![];
        for _ in 0..400 { levels.push(bench.after(Duration::from_millis(25))[9]); }
        let mut turns = 0;
        let mut rising = false;
        for pair in levels.windows(2).filter(|p| p[0] != p[1]) {
            if pair[1] > pair[0] && !rising { turns += 1; }
            rising = pair[1] > pair[0];
        }
        // Thirty, and the one that was under way when the ten seconds began.
        assert!((5..=31).contains(&turns), "{kind:?}: {turns} flashes in ten seconds");
        if beats.is_some() { assert!((16..=17).contains(&turns), "half a beat at 200 is 0.15 s, doubled until it is slow enough: {turns}"); }
    }
}

#[test]
fn a_light_with_a_limit_never_gets_brighter_than_it() {
    let mut show = show();
    for f in &mut show.fixtures { f.limit = 50; f.house = f.id == "spot"; }
    let mut plain = show.clone();
    plain.fixtures.iter_mut().for_each(|f| f.limit = 100);
    let (mut half, mut full) = (Bench::new(show), Bench::new(plain));
    for bench in [&mut half, &mut full] {
        bench.fire("red");
        bench.rig.set_values("spot", &Values::from([("Dimmer".into(), 200)]), bench.now);
    }
    let (now, was) = (half.after(SECOND * 5), full.after(SECOND * 5));
    // The front light has no dimmer channel: its colour is dimmed. The spot has one.
    assert_eq!((was[0], was[9]), (255, 200));
    assert_eq!((now[0], now[9]), (128, 100));
    assert_eq!(half.rig.look(), full.rig.look(), "scenes are recorded without it");
    half.act(Action::Panic);
    assert_eq!(half.after(SECOND * 5)[9], 255, "Panic wants all the light there is");
}

#[test]
fn a_lit_light_stays_lit_when_its_model_changes() {
    let mut bench = Bench::new(show());
    bench.fire("red");
    bench.after(SECOND * 5);
    let mut edited = (*bench.rig.show).clone();
    let rgbw = crate::profile::generic_profiles().into_iter().find(|p| p.id == "generic-drgbw").expect("a built-in type");
    edited.retype(&["front".into()], &rgbw).unwrap();
    bench.rig.set_show(Arc::new(edited), bench.now);
    let view = bench.rig.view(None, bench.now).fixtures["front"].clone();
    assert_eq!((view.color.as_str(), view.brightness), ("#ff0000", 1.0));
    bench.act(Action::ReleaseScene { scene: "red".into(), fade: None });
    bench.after(SECOND * 9);
    assert_eq!(bench.rig.view(None, bench.now).fixtures["front"].brightness, 0.0, "and still goes out with its scene");
}

#[test]
fn only_by_hand_keeps_a_cue_from_following() {
    let mut show = show();
    let cue = |id: &str, scene: &str, follow| Cue { id: id.into(), scene: scene.into(), follow, ..Default::default() };
    show.cues = vec![cue("1", "red", Some(1.0)), cue("2", "blue", None)];
    let mut bench = Bench::new(show);
    let now = |bench: &Bench| { let live = bench.rig.view(None, bench.now); (live.cue, live.follow_in.is_some(), live.by_hand) };
    bench.rig.perform_pressed(&Action::Go, bench.now);
    assert_eq!(now(&bench), (Some("1".into()), true, false));
    bench.rig.set_by_hand(true, bench.now);
    bench.after(3 * SECOND);
    assert_eq!(now(&bench), (Some("1".into()), false, true));
    // Let go again: what was missed stays missed, and a cue started meanwhile does not follow either.
    bench.rig.perform_pressed(&Action::GoToCue { cue: "1".into() }, bench.now);
    bench.rig.set_by_hand(false, bench.now);
    bench.after(3 * SECOND);
    assert_eq!(now(&bench), (Some("1".into()), false, false));
    bench.rig.perform_pressed(&Action::GoToCue { cue: "1".into() }, bench.now);
    bench.after(3 * SECOND);
    assert_eq!(now(&bench), (Some("2".into()), false, false));
}

#[test]
fn what_was_started_is_noted_but_not_by_a_macro_or_twice() {
    let mut show = show();
    show.cues = vec![Cue { id: "1".into(), name: "Opening song".into(), scene: "red".into(), ..Default::default() }];
    let step = |scene: &str| crate::show::Step { wait: 0.0, beats: None, action: Action::FireScene { scene: scene.into(), fade: None } };
    show.macros = vec![Macro { id: "song".into(), steps: vec![step("red"), step("blue")], ..Default::default() }];
    let mut bench = Bench::new(show);
    bench.rig.perform_pressed(&Action::Go, bench.now);
    bench.rig.perform_pressed(&Action::RunMacro { r#macro: "song".into() }, bench.now);
    bench.after(SECOND);
    bench.fire("blue");
    let said: Vec<_> = bench.rig.take_started().into_iter().map(|s| (s.scene, s.name)).collect();
    assert_eq!(said.len(), 2, "{said:?}");
    assert_eq!((said[0].0.as_str(), said[0].1.as_str(), said[1].0.as_str()), ("red", "Opening song", "blue"));
    assert!(bench.rig.take_started().is_empty());
}
