//! A stand-in for ProPresenter's network, to try HouseLights' ProPresenter link without ProPresenter:
//! `cargo run --example stand_in_propresenter -- 50001`, then in HouseLights: Remote › ProPresenter, port 50001.
//! Enter: the next slide. "4 2": the third slide of the fifth item (both count from 0). "away" and "back": the network
//! goes and comes back. "list": the playlist. "quit" ends it.
//!
//! Copied to a file called ProPresenter and run from there, HouseLights finds it by itself, as it finds the real one.
#[path = "../src/propresenter/stand_in.rs"]
mod stand_in;

use std::io::BufRead;

fn main() -> std::io::Result<()> {
    let port = std::env::args().nth(1).and_then(|p| p.parse().ok()).unwrap_or(50001);
    let show = stand_in::StandIn::start(port, stand_in::service())?;
    println!("Answering on port {}", show.port);
    for line in std::io::stdin().lock().lines() {
        let line = line?;
        let numbers: Vec<usize> = line.split_whitespace().filter_map(|w| w.parse().ok()).collect();
        match (line.trim(), numbers.as_slice()) {
            ("quit", _) => break,
            ("away", _) => show.away(true),
            ("back", _) => show.away(false),
            ("list", _) => show.stage().playlist.iter().enumerate().for_each(|(i, item)| println!("{i}: {item:?}")),
            ("", _) => show.next(),
            (_, [item, slide]) if *item < show.stage().playlist.len() => show.press(*item, *slide),
            _ => println!("Enter, \"item slide\", away, back, list or quit"),
        }
        println!("Showing {}", show.words());
    }
    Ok(())
}
