//! QLC+ workspace patch and 2D monitor placement. Scenes and functions are not imported.
//! UNTESTED with real QLC+ workspace files.

use crate::{
    import::{Import, Patched, patch},
    import_xml::{self, Node},
    library::Library,
};
use std::collections::{HashMap, HashSet};

pub fn read(bytes: &[u8], library: &Library) -> Result<Import, String> {
    let root = import_xml::read(bytes)?;
    if root.name != "Workspace" {
        return Err("This is not a QLC+ workspace".into());
    }
    let engine = root.child("Engine").ok_or("This QLC+ workspace has no Engine or lights")?;
    let mut places = HashMap::new();
    // Monitor may be under Workspace or Engine, depending on the workspace version.
    for parent in [&root, engine] {
        if let Some(monitor) = parent.child("Monitor") {
            for item in monitor.named("MonFixItem") {
                let id = item.attr("ID").parse::<u32>();
                let x = item.attr("XPos").parse::<f32>();
                let y = item.attr("YPos").parse::<f32>();
                if let (Ok(id), Ok(x), Ok(y)) = (id, x, y)
                    && x.is_finite()
                    && y.is_finite()
                {
                    places.insert(id, (x, y));
                }
            }
        }
    }
    let mut import = Import::default();
    let mut ids = HashSet::new();
    for fixture in engine.named("Fixture") {
        let label = if fixture.value("Name").is_empty() {
            format!("Light {}", fixture.value("ID"))
        } else {
            fixture.value("Name").into()
        };
        let parsed = || -> Result<_, String> {
            let id = unsigned(fixture, "ID")?;
            if ids.contains(&id) {
                return Err("another light has the same QLC+ ID".into());
            }
            let universe = unsigned(fixture, "Universe")?.checked_add(1).ok_or("universe number is too large")?;
            let address = unsigned(fixture, "Address")?.checked_add(1).ok_or("address number is too large")?;
            let channels = unsigned(fixture, "Channels")? as usize;
            let (universe, address) = patch(universe, address, Some(channels))?;
            if fixture.value("Model").is_empty() {
                return Err("no model was given".into());
            }
            Ok((id, universe, address, channels))
        };
        match parsed() {
            Ok((id, universe, address, channels)) => {
                ids.insert(id);
                let kind = import.kind(
                    library,
                    fixture.value("Manufacturer"),
                    fixture.value("Model"),
                    fixture.value("Mode"),
                    Some(channels),
                );
                import.lights.push(Patched {
                    name: label,
                    universe,
                    address,
                    kind,
                    position: places.get(&id).copied(),
                });
            }
            Err(reason) => import.skipped.push(format!("{label}: {reason}")),
        }
    }
    import.fit_positions();
    import.finish()
}

fn unsigned(node: &Node, field: &str) -> Result<u32, String> {
    node.value(field).parse().map_err(|_| format!("{field} is missing or is not a whole number"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn library() -> Library {
        Library { date: String::new(), lights: vec![], skipped: vec![] }
    }

    #[test]
    fn universes_generics_positions_and_skips() {
        let fixture = |id, name, model, mode, universe, address, channels| {
            format!(
                "<Fixture><ID>{id}</ID><Name>{name}</Name><Manufacturer>Generic</Manufacturer><Model>{model}</Model><Mode>{mode}</Mode><Universe>{universe}</Universe><Address>{address}</Address><Channels>{channels}</Channels><Unknown/></Fixture>"
            )
        };
        let xml = format!(
            "<?xml version=\"1.0\"?><!DOCTYPE Workspace><Workspace xmlns=\"http://www.qlcplus.org/Workspace\"><Engine>{}{}{}{}{}{}<Function><Fixture><ID>99</ID></Fixture></Function></Engine><Monitor><MonFixItem ID=\"0\" XPos=\"-1000\" YPos=\"0\"/><MonFixItem ID=\"1\" XPos=\"1000\" YPos=\"500\"/></Monitor></Workspace>",
            fixture(0, "Front &amp; side", "Dimmer", "1 Channel", 0, 0, 1),
            fixture(1, "Wash", "RGB", "RGB", 1, 100, 3),
            fixture(2, "Too far", "Dimmer", "", 4, 0, 1),
            fixture(3, "Bad address", "Dimmer", "", 0, 512, 1),
            fixture(4, "Runs over", "RGB", "RGB", 0, 511, 3),
            fixture(5, "No place", "Unknown", "Unknown", 3, 511, 1)
        );
        let found = read(xml.as_bytes(), &library()).unwrap();
        assert_eq!(found.lights.len(), 3);
        assert_eq!(found.lights[0].name, "Front & side");
        assert_eq!((found.lights[1].universe, found.lights[1].address), (2, 101));
        assert_eq!(found.kinds[0].suggestion.as_deref(), Some("generic-dimmer"));
        assert_eq!(found.kinds[1].suggestion.as_deref(), Some("generic-rgb"));
        assert_eq!(found.kinds[2].suggestion, None);
        assert!(found.lights[0].position.unwrap().0 < found.lights[1].position.unwrap().0);
        assert!(found.lights[0].position.unwrap().1 < found.lights[1].position.unwrap().1);
        assert_eq!(found.lights[2].position, None);
        assert_eq!(found.skipped.len(), 3);
        assert!(found.skipped[0].contains("universes 1–4"));
        assert!(found.skipped[1].contains("addresses 1–512"));
        assert!(found.skipped[2].contains("do not fit"));
    }

    #[test]
    fn malformed_missing_and_duplicate_fields_do_not_guess() {
        assert!(read(b"<Workspace><Engine>", &library()).is_err());
        assert!(read(b"<Other/>", &library()).is_err());
        let f = "<Fixture><ID>1</ID><Name>Dimmer</Name><Manufacturer>Generic</Manufacturer><Model>Dimmer</Model><Channels>2</Channels><Universe>0</Universe><Address>0</Address></Fixture>";
        let xml = format!("<Workspace><Engine>{f}{f}<Fixture><Name>Missing</Name></Fixture></Engine></Workspace>");
        let found = read(xml.as_bytes(), &library()).unwrap();
        assert_eq!(found.lights.len(), 1);
        assert_eq!(found.kinds[0].suggestion, None, "a two-channel dimmer is not our one-channel generic dimmer");
        assert!(found.skipped[0].contains("same QLC+ ID"));
        assert!(found.skipped[1].contains("ID is missing"));
    }
}
