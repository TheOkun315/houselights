//! The example service: a made-up church. Its lights are nobody's, so while it is open nothing is sent, whoever presses: the outputs
//! repeat the last look of the show before it (see `Rig::cross` and the engine's render loop).

use std::sync::OnceLock;

use crate::show::Show;

pub const EXAMPLE: &str = include_str!("../../../examples/sample-service.json");

impl Show {
    /// Marked so in its file, and only so: a real church's lights may well be where the example has them (the one it was made after has
    /// exactly those, and must never be taken for it). It stops being the example once most of its lights have been moved, or
    /// most of the lights are others, by a church that begins from it.
    pub fn is_example(&self) -> bool {
        if !self.example { return false; }
        static LIGHTS: OnceLock<Vec<(String, u8, u16)>> = OnceLock::new();
        let lights = LIGHTS.get_or_init(|| {
            Show::parse(EXAMPLE).map(|show| show.fixtures.into_iter().map(|f| (f.id, f.universe, f.address)).collect()).unwrap_or_default()
        });
        let there = lights.iter().filter(|(id, universe, address)| {
            self.fixtures.iter().any(|f| f.id == *id && (f.universe, f.address) == (*universe, *address))
        });
        let there = there.count();
        there * 2 > lights.len() && there * 2 > self.fixtures.len()
    }
}
