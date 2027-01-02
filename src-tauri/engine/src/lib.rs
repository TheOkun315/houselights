//! LightUsher DMX engine.
//!
//! Two threads, so that a stuck USB cable can never hold up the lighting maths:
//!
//! * `dmx-render` owns all lighting state, and works out a frame 40 times a second.
//! * `dmx-output` owns the DMX interface, sends the newest frame, and reconnects.
//!
//! Everyone else (UI, OSC) talks to it through [`Engine`], whose methods never wait
//! for either thread. Nothing in this crate knows about windows or Tauri.

pub mod clock;
pub mod color;
pub mod ear;
mod effects;
mod engine;
pub mod first;
pub mod follow;
pub mod ha;
pub mod hubs;
pub mod input;
pub mod into;
pub mod journal;
pub mod library;
pub mod import;
mod import_xml;
pub mod qlc;
pub mod mvr;
pub mod lightkey;
pub mod lightkey_project;
pub mod messages;
pub mod midi;
pub mod ofl;
mod offstage;
mod practice;
pub mod example;
pub mod osc;
pub mod install;
pub mod panel;
pub mod network;
mod open_dmx;
mod output;
pub mod ports;
pub mod profile;
pub mod propresenter;
pub mod protocol;
pub mod report;
pub mod retype;
pub mod rig;
pub mod show;
pub mod started;
pub mod song;
pub mod store;
pub mod towns;
pub mod usb_reset;
pub mod versions;
pub mod web;
pub mod whereis;

pub use engine::{Engine, Status};
pub use offstage::{OffStageStep, OffStageView};
pub use rig::CheckStep;
pub use output::{Connection, OutputSelection, NetworkSelection, OutputConfig, MirrorStatus};

/// Channels in one DMX universe.
pub const UNIVERSE_SIZE: usize = 512;
/// Frames per second. 40 is also the ultraDMX MAX's own default output rate.
pub const FRAME_RATE: u32 = 40;

/// Levels of one universe. Index 0 is DMX channel 1.
pub type Frame = [u8; UNIVERSE_SIZE];

/// Fixed storage for all supported universes; no frame allocation on the output path.
pub const MAX_UNIVERSES: usize = 4;
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frames {
    pub levels: [Frame; MAX_UNIVERSES],
    pub active: [bool; MAX_UNIVERSES],
}
impl Default for Frames {
    fn default() -> Self { Self {
        levels: [[0; UNIVERSE_SIZE]; MAX_UNIVERSES],
        // Universe 1 always goes out, as it did before there were several, even with nothing patched.
        active: [true, false, false, false],
    } }
}
