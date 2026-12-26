//! Prints what HouseLights reads from a Lightkey project: `cargo run --example lightkey_summary -- file.lightkeyproj`
fn main() {
    let path = std::env::args().nth(1).expect("give a .lightkeyproj file");
    let project = houselights_engine::lightkey_project::read(&std::fs::read(path).unwrap()).unwrap();
    println!("Lightkey {}", project.version);
    for p in &project.profiles {
        let names: Vec<&str> = p.channels.iter().map(|c| c.name.as_str()).collect();
        println!("type  {} | {} | {}", p.manufacturer, p.name, names.join(", "));
    }
    for f in &project.fixtures {
        println!("light {:>3} {:<10} {} at {:.2},{:.2}", f.address, f.name, f.profile, f.x, f.y);
    }
    for c in &project.cues {
        println!("cue   {:<20} in {} out {:?}, {} lights", c.name, c.fade, c.fade_out, c.look.len());
        println!("      presets {:?}", c.presets);
    }
    println!("presets {}", project.presets.len());
    for n in &project.notes {
        println!("note  {n}");
    }
}
