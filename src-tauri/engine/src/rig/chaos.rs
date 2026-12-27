//! Anything pressed in any order: thousands of steps from a made-up service, each run the same again from its number. No light may
//! jump, and Panic and Blackout always work.

use super::*;

/// Always the same numbers for the same seed.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 20) as usize % sides
    }

    fn one<'a, T>(&mut self, of: &'a [T]) -> &'a T {
        &of[self.roll(of.len())]
    }
}

/// The sample show, in which everything takes two seconds, so that a jump cannot be meant.
fn show() -> Show {
    let mut show: Show = serde_json::from_str(include_str!("../../../../examples/sample-service.json")).unwrap();
    for scene in &mut show.scenes {
        (scene.fade, scene.fade_out) = (2.0, None);
        scene.effects.clear();
    }
    show.cues.iter_mut().for_each(|cue| cue.fade = None);
    show.macros.clear();
    show.safe_look = Some(show.scenes[1].id.clone());
    show.tidy().unwrap();
    show
}

/// How much comes out of each light in each of its colours, 0 to 1. A light without colours counts its dimmer.
fn levels(rig: &Rig, now: Instant) -> BTreeMap<String, f32> {
    let mut levels = BTreeMap::new();
    for unit in &rig.units {
        let master = if !unit.follows_master { 1.0 } else if rig.blackout { 0.0 } else { rig.master.at(now) / 255.0 };
        let dimmer: f32 = unit.slots.iter().filter(|s| s.is_intensity()).map(|s| s.level.at(now) / 255.0).product();
        let colours = unit.slots.iter().filter(|s| s.role.is_emitter()).map(|s| (s.name.as_str(), s.level.at(now) / 255.0));
        for (name, colour) in colours.chain([("dimmer", 1.0)]) {
            levels.insert(format!("{} {name}", unit.id), master * dimmer * colour);
        }
    }
    levels
}

struct Run {
    rig: Rig,
    now: Instant,
    seen: BTreeMap<String, f32>,
    /// What was pressed, to tell what led to a jump.
    did: Vec<String>,
    seed: u64,
}

impl Run {
    fn tick(&mut self, times: usize) {
        const TICK: Duration = Duration::from_millis(25);
        for _ in 0..times {
            self.now += TICK;
            self.rig.advance(self.now);
            let is = levels(&self.rig, self.now);
            for (light, level) in &is {
                let was = self.seen.get(light).copied().unwrap_or(*level);
                let last = &self.did[self.did.len().saturating_sub(6)..];
                assert!(level.is_finite() && (level - was).abs() < MOST, "seed {}: {light} jumped from {was} to {level} after {last:#?}", self.seed);
            }
            self.seen = is;
        }
    }

    fn act(&mut self, action: Action, pressed: bool) {
        self.did.push(format!("{action:?} pressed: {pressed}"));
        let calm = !self.rig.panic_on();
        if pressed { self.rig.perform_pressed(&action, self.now) } else { self.rig.perform(&action, self.now) }
        // Panic comes at once, and is meant to.
        if calm && self.rig.panic_on() {
            self.seen = levels(&self.rig, self.now);
        }
    }
}

/// More than a colour, its dimmer and the master move in one tick, when each takes a second and a half or longer.
const MOST: f32 = 0.05;

#[test]
fn nothing_jumps_whatever_is_pressed() {
    // SEEDS=150 for a long look (about a minute).
    for seed in 1..=std::env::var("SEEDS").map_or(20, |n| n.parse().unwrap()) {
        let mut dice = Dice(0x9E37_79B9_7F4A_7C15_u64.wrapping_mul(seed));
        let show = Arc::new(show());
        let now = Instant::now();
        let mut run = Run { rig: Rig::new(show.clone(), now), now, seen: BTreeMap::new(), did: vec![], seed };
        run.act(Action::FireScene { scene: show.scenes[0].id.clone(), fade: None }, true);
        run.tick(100);
        for _ in 0..120 {
            let scene = dice.one(&show.scenes).id.clone();
            let pressed = dice.roll(4) > 0;
            match dice.roll(20) {
                0..=4 => run.act(Action::FireScene { scene, fade: None }, pressed),
                5 => run.act(Action::ToggleScene { scene, fade: None }, pressed),
                6 => run.act(Action::ReleaseScene { scene, fade: None }, pressed),
                7..=9 => run.act(Action::Go, pressed),
                10 => run.act(Action::Back, pressed),
                11 => run.act(Action::GoToCue { cue: dice.one(&show.cues).id.clone() }, pressed),
                12 => run.act(Action::LookBefore, pressed),
                13 => run.act(Action::SetMaster { level: Some(dice.roll(5) as f32 / 4.0), fade: 2.0 }, pressed),
                14 => run.act(Action::SetIntensity { target: dice.one(&[Target::All, Target::House]).clone(), level: Some(dice.roll(5) as f32 / 4.0), fade: 2.0 }, pressed),
                15 => run.act(Action::Panic, pressed),
                16 => {
                    let on = dice.roll(2) == 0;
                    run.did.push(format!("by hand: {on}"));
                    run.rig.set_by_hand(on, run.now);
                }
                17 => {
                    run.did.push("the show was edited".into());
                    run.rig.set_show(Arc::new((*show).clone()), run.now);
                }
                18 => {
                    let from = (dice.roll(3) > 0).then_some(scene);
                    run.did.push(format!("put a prepared look: {from:?}"));
                    let mut aside = OffStage::new(run.rig.stage_now(), from, run.now);
                    aside.rig.perform_pressed(&Action::FireScene { scene: dice.one(&show.scenes).id.clone(), fade: None }, run.now);
                    let prepared = aside.result();
                    run.rig.put(prepared, run.now);
                }
                19 if dice.roll(2) == 0 => run.act(Action::SafeLook, pressed),
                _ => run.act(Action::StopCues, pressed),
            }
            // Often again before the last one is done.
            let ticks = [1, 3, 20, 100][dice.roll(4)];
            run.tick(ticks);
        }

        // Whatever that has led to, these work.
        run.tick(100);
        let before = levels(&run.rig, run.now);
        run.rig.perform_pressed(&Action::Blackout { on: Some(true) }, run.now);
        let dark = run.rig.view(None, run.now);
        assert!(dark.blackout, "seed {seed}");
        let follows = |id: &str| show.fixtures.iter().any(|f| f.id == id && f.follows_master);
        assert!(dark.fixtures.iter().all(|(id, light)| light.brightness == 0.0 || !follows(id)), "seed {seed}: Blackout left a light on");
        run.rig.perform_pressed(&Action::Blackout { on: Some(false) }, run.now);
        assert_eq!(levels(&run.rig, run.now), before, "seed {seed}: back from Blackout");
        if !run.rig.panic_on() {
            run.act(Action::Panic, true);
        }
        run.tick(200);
        let lit = levels(&run.rig, run.now);
        for house in show.fixtures.iter().filter(|f| f.house) {
            let dimmer = lit[&format!("{} dimmer", house.id)];
            assert!(dimmer > 0.99, "seed {seed}: Panic left {} at {dimmer}", house.id);
        }
    }
}
