//! The example files in examples/import/ (made by scripts/make-import-examples.py) import the tutorial church's seven
//! lights the same way from a spreadsheet, a QLC+ project and an MVR file: names, addresses, device types and places.

use houselights_engine::import::{Import, read};
use houselights_engine::library::Library;

fn library() -> Library {
    Library { date: String::new(), lights: vec![], skipped: vec![] }
}

fn check(found: &Import, what: &str) {
    let names: Vec<&str> = found.lights.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(names, ["Front left", "Front right", "Back left", "Back right", "Pulpit", "Piano", "House"], "{what}");
    let addresses: Vec<(u32, u16)> = found.lights.iter().map(|l| (l.universe, l.address)).collect();
    assert_eq!(addresses, [(1, 1), (1, 6), (1, 11), (1, 15), (1, 19), (1, 20), (1, 21)], "{what}");
    assert!(found.skipped.is_empty(), "{what}: {:?}", found.skipped);
    // Every kind is one of the built-in generic types, so nothing has to be picked by hand.
    let suggestions: Vec<Option<&str>> = found.lights.iter().map(|l| found.kinds[l.kind].suggestion.as_deref()).collect();
    assert_eq!(
        suggestions,
        [Some("generic-drgbw"), Some("generic-drgbw"), Some("generic-rgbw"), Some("generic-rgbw"),
         Some("generic-dimmer"), Some("generic-dimmer"), Some("generic-dimmer")],
        "{what}"
    );
    // Places on the plan: the left lights left of the right ones, the back lights above the front ones, the house
    // light at the bottom (nearest the seats).
    let place = |name: &str| found.lights.iter().find(|l| l.name == name).unwrap().position.unwrap_or_else(|| panic!("{what}: {name} has no place"));
    assert!(place("Front left").0 < place("Front right").0, "{what}");
    assert!(place("Back left").1 < place("Front left").1, "{what}");
    assert!(place("House").1 > place("Front right").1, "{what}");
}

#[test]
fn the_spreadsheet_example_imports_the_tutorial_lights() {
    let (source, found) = read(include_bytes!("../../../examples/import/tutorial-church.csv"), "csv", &library()).unwrap();
    assert_eq!(source, "a spreadsheet or Lightkey fixture list");
    check(&found, "csv");
}

#[test]
fn the_qlc_example_imports_the_tutorial_lights() {
    let (source, found) = read(include_bytes!("../../../examples/import/tutorial-church.qxw"), "qxw", &library()).unwrap();
    assert_eq!(source, "a QLC+ workspace");
    check(&found, "qxw");
}

#[test]
fn the_mvr_example_imports_the_tutorial_lights() {
    let (source, found) = read(include_bytes!("../../../examples/import/tutorial-church.mvr"), "mvr", &library()).unwrap();
    assert_eq!(source, "an MVR rig");
    check(&found, "mvr");
}
