//! Pretends to be a DMX interface, for testing without hardware.
//!
//! ```bash
//! npm run fake-interface
//! HOUSELIGHTS_PORT=<the path it prints> npm run app
//! ```
//!
//! Add `-- open-dmx`, `-- art-net` or `-- sacn` to stand in for one of those, and choose it in Monitor.

#[path = "../tests/common/mod.rs"]
mod common;

use std::time::{Duration, Instant};

use houselights_engine::network::{ART_NET_PORT, SACN_PORT};

fn main() {
    let kind = std::env::args().nth(1).unwrap_or_default();
    let fake = match kind.as_str() {
        "open-dmx" => common::FakeInterface::open_dmx(),
        "art-net" => common::FakeInterface::network(ART_NET_PORT, 18),
        "sacn" => common::FakeInterface::network(SACN_PORT, 126),
        _ => common::FakeInterface::new(),
    };
    println!("Simulated DMX interface {kind} at {}", fake.path);
    let (mut since, mut count, mut last) = (Instant::now(), 0, Vec::new());
    let mut previous = Instant::now();
    let mut worst = Duration::ZERO;
    loop {
        if let Some(frame) = fake.next_frame(Duration::from_millis(200)) {
            worst = worst.max(previous.elapsed());
            previous = Instant::now();
            count += 1;
            last = frame;
        }
        if since.elapsed() >= Duration::from_secs(1) {
            let lit: Vec<String> = last
                .iter()
                .enumerate()
                .filter(|(_, v)| **v > 0)
                .take(12)
                .map(|(i, v)| format!("{}={v}", i + 1))
                .collect();
            println!("{count} frames/s, worst gap {:.1} ms, lit: {}", worst.as_secs_f32() * 1000.0, lit.join(" "));
            (since, count, worst) = (Instant::now(), 0, Duration::ZERO);
        }
    }
}
