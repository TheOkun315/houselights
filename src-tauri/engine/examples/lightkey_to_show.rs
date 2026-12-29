//! Makes a LightUsher show from a Lightkey project, as Patch > Import from Lightkey does:
//! `cargo run --example lightkey_to_show -- Christmas.lightkeyproj Christmas.json`
use houselights_engine::{lightkey_project, show::Show};

fn main() {
    let mut args = std::env::args().skip(1);
    let (from, to) = (args.next().expect("a .lightkeyproj file"), args.next().expect("a .json file to write"));
    let project = lightkey_project::read(&std::fs::read(&from).unwrap()).unwrap();
    let name = std::path::Path::new(&from).file_stem().unwrap().to_string_lossy().into_owned();
    let mut show = Show {
        name,
        profiles: project.profiles,
        fixtures: project.fixtures,
        presets: project.presets,
        scenes: project.cues,
        stage: project.stage,
        ..Show::default()
    };
    show.midi.mappings = project.midi;
    let text = show.to_json();
    Show::parse(&text).unwrap();
    std::fs::write(to, text).unwrap();
}
