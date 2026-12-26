//! MVR patch and plan positions, read directly from the zip without extracting files.
//! UNTESTED with real MVR exports. GDTF supplies identity/footprint hints, never a new device profile.

use crate::{
    import::{Import, Patched, patch},
    import_xml::{self, MAX_XML, Node},
    library::Library,
};
use std::{
    collections::HashMap,
    io::{Cursor, Read},
};

type Archive<'a> = zip::ZipArchive<Cursor<&'a [u8]>>;

pub fn read(bytes: &[u8], library: &Library) -> Result<Import, String> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| "This is not a readable MVR zip file")?;
    let xml = member(&mut archive, "GeneralSceneDescription.xml")?;
    let root = import_xml::read(&xml)?;
    if root.name != "GeneralSceneDescription" {
        return Err("This file has no MVR scene description".into());
    }
    let layers = root.child("Scene").and_then(|n| n.child("Layers")).ok_or("This MVR file has no scene layers")?;
    let mut import = Import::default();
    let mut metadata = HashMap::new();
    for layer in layers.named("Layer") {
        walk(layer, Ok((Transform::identity(), false)), &mut archive, &mut metadata, library, &mut import);
    }
    import.fit_positions();
    import.finish()
}

fn member(archive: &mut Archive<'_>, name: &str) -> Result<Vec<u8>, String> {
    let file = archive.by_name(name).map_err(|_| format!("The archive is missing {name}"))?;
    if file.size() > MAX_XML as u64 {
        return Err(format!("{name} is too large to import (limit 16 MB)"));
    }
    let mut bytes = Vec::new();
    file.take(MAX_XML as u64 + 1).read_to_end(&mut bytes).map_err(|_| format!("The archive is damaged at {name}"))?;
    if bytes.len() > MAX_XML {
        return Err(format!("{name} is too large to import (limit 16 MB)"));
    }
    Ok(bytes)
}

#[derive(Clone)]
struct Info {
    manufacturer: String,
    model: String,
    channels: Option<usize>,
}

fn gdtf(archive: &mut Archive<'_>, spec: &str, mode: &str) -> Option<Info> {
    let name = if spec.to_ascii_lowercase().ends_with(".gdtf") { spec.to_string() } else { format!("{spec}.gdtf") };
    let bytes = member(archive, &name).ok()?;
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes.as_slice())).ok()?;
    let xml = member(&mut zip, "description.xml").ok()?;
    let root = import_xml::read(&xml).ok()?;
    if root.name != "GDTF" {
        return None;
    }
    let fixture = root.child("FixtureType")?;
    let channels = fixture
        .child("DMXModes")
        .and_then(|modes| modes.named("DMXMode").find(|m| m.attr("Name") == mode))
        .and_then(|mode| mode.child("DMXChannels"))
        .and_then(footprint);
    Some(Info { manufacturer: fixture.attr("Manufacturer").into(), model: fixture.attr("Name").into(), channels })
}

/// Offsets include fine channels and holes. Do not guess at multiple breaks or overwritten geometry.
fn footprint(channels: &Node) -> Option<usize> {
    let mut high = 0;
    for channel in channels.named("DMXChannel") {
        if !matches!(channel.attr("DMXBreak"), "" | "1") {
            return None;
        }
        let offset = channel.attr("Offset");
        if offset == "None" {
            continue;
        }
        for offset in offset.split(',') {
            let offset: usize = offset.trim().parse().ok()?;
            if offset == 0 {
                return None;
            }
            high = high.max(offset);
        }
    }
    (high > 0).then_some(high)
}

fn fallback(spec: &str) -> (String, String) {
    let name = spec.rsplit(['/', '\\']).next().unwrap_or(spec);
    let stem = if name.to_ascii_lowercase().ends_with(".gdtf") { &name[..name.len() - 5] } else { name };
    stem.split_once('@').map_or_else(|| (String::new(), stem.into()), |(maker, model)| (maker.into(), model.into()))
}

fn walk(
    node: &Node,
    parent: Result<(Transform, bool), String>,
    archive: &mut Archive<'_>,
    metadata: &mut HashMap<(String, String), Option<Info>>,
    library: &Library,
    import: &mut Import,
) {
    let transform = parent.and_then(|(parent, has_position)| match node.child("Matrix") {
        Some(matrix) => Transform::parse(matrix.text.trim()).map(|local| (parent.compose(local), true)),
        None => Ok((parent, has_position)),
    });
    if node.name == "Fixture" {
        let spec = node.value("GDTFSpec");
        let mode = node.value("GDTFMode");
        let label = if !node.attr("name").is_empty() {
            node.attr("name").to_owned()
        } else if !node.value("FixtureID").is_empty() {
            format!("Light {}", node.value("FixtureID"))
        } else {
            "Unnamed MVR light".into()
        };
        let parsed = || -> Result<_, String> {
            let (transform, positioned) = transform.clone()?;
            let position = if positioned {
                let x = transform.0[3][0] as f32;
                let y = -transform.0[3][1] as f32; // MVR Y points up; the stage plan counts down.
                if !x.is_finite() || !y.is_finite() {
                    return Err("stage position is too large".into());
                }
                Some((x, y))
            } else {
                None
            };
            let (universe, address) = address(node)?;
            if spec.is_empty() {
                return Err("no GDTF device name was given".into());
            }
            Ok((position, universe, address))
        };
        match parsed() {
            Ok((position, universe, address)) => {
                let info = metadata.entry((spec.into(), mode.into())).or_insert_with(|| gdtf(archive, spec, mode));
                let (mut maker, mut model) = fallback(spec);
                let mut channels = None;
                if let Some(info) = info {
                    if !info.manufacturer.is_empty() {
                        maker.clone_from(&info.manufacturer);
                    }
                    if !info.model.is_empty() {
                        model.clone_from(&info.model);
                    }
                    channels = info.channels;
                }
                if model.is_empty() {
                    import.skipped.push(format!("{label}: no model was given"));
                } else {
                    match patch(universe, address, channels) {
                        Ok((universe, address)) => {
                            let kind = import.kind(library, &maker, &model, mode, channels);
                            import.lights.push(Patched { name: label, universe, address, kind, position });
                        }
                        Err(reason) => import.skipped.push(format!("{label}: {reason}")),
                    }
                }
            }
            Err(reason) => import.skipped.push(format!("{label}: {reason}")),
        }
    }
    if let Some(children) = node.child("ChildList") {
        for child in &children.children {
            if matches!(child.name.as_str(), "Fixture" | "GroupObject" | "SceneObject" | "Truss" | "Support") {
                walk(child, transform.clone(), archive, metadata, library, import);
            }
        }
    }
}

/// Absolute one-based DMX numbers, or explicit universe.address / universe/address text.
/// `break` identifies a device's DMX break, not its universe. We cannot represent multi-break lights.
fn address(fixture: &Node) -> Result<(u32, u32), String> {
    let addresses = fixture.child("Addresses").ok_or("no DMX address was given")?;
    let mut entries = addresses.named("Address");
    let address = entries.next().ok_or("no DMX address was given")?;
    if entries.next().is_some() {
        return Err("this light uses multiple DMX breaks; patch it by hand".into());
    }
    if !matches!(address.attr("break"), "" | "0" | "1") {
        return Err("this light uses an unsupported DMX break; patch it by hand".into());
    }
    let text = address.text.trim();
    if let Some((universe, channel)) = text.split_once(['.', '/']) {
        return Ok((
            universe.trim().parse().map_err(|_| "the universe is not a whole number")?,
            channel.trim().parse().map_err(|_| "the address is not a whole number")?,
        ));
    }
    let absolute: u32 = text.parse().map_err(|_| "the DMX address is not a whole number")?;
    let zero = absolute.checked_sub(1).ok_or("DMX addresses start at 1")?;
    Ok((zero / 512 + 1, zero % 512 + 1))
}

/// MVR lists three basis vectors followed by a translation, all in millimetres.
#[derive(Clone, Copy)]
struct Transform([[f64; 3]; 4]);

impl Transform {
    fn identity() -> Self {
        Self([[1., 0., 0.], [0., 1., 0.], [0., 0., 1.], [0., 0., 0.]])
    }
    fn parse(text: &str) -> Result<Self, String> {
        let values = text
            .split(['{', '}', ','])
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::parse::<f64>)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| "the stage matrix contains unreadable coordinates")?;
        if values.len() != 12 || values.iter().any(|v| !v.is_finite()) {
            return Err("the stage matrix needs 12 finite coordinates".into());
        }
        let mut result = Self::identity();
        for (row, values) in result.0.iter_mut().zip(values.as_chunks::<3>().0) {
            row.copy_from_slice(values);
        }
        Ok(result)
    }
    fn compose(self, local: Self) -> Self {
        let mut result = Self([[0.; 3]; 4]);
        for row in 0..4 {
            for axis in 0..3 {
                result.0[row][axis] = (0..3).map(|i| local.0[row][i] * self.0[i][axis]).sum::<f64>()
                    + if row == 3 { self.0[3][axis] } else { 0. };
            }
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn zipped(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, bytes) in files {
            zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }
    fn library() -> Library {
        Library { date: String::new(), lights: vec![], skipped: vec![] }
    }
    fn fixture(name: &str, spec: &str, address: &str, x: i32, y: i32) -> String {
        format!(
            "<Fixture name=\"{name}\"><FixtureID>7</FixtureID><GDTFSpec>{spec}</GDTFSpec><GDTFMode>Standard</GDTFMode><Addresses>{address}</Addresses><Matrix>{{1,0,0}}{{0,1,0}}{{0,0,1}}{{{x},{y},0}}</Matrix><Unknown/></Fixture>"
        )
    }

    #[test]
    fn nested_groups_addresses_missing_gdtf_and_positions() {
        let a = fixture("Left", "Wrong@Filename.gdtf", "<Address break=\"0\">1</Address>", -1000, 0);
        let b = fixture("Right", "Nobody@Mystery.gdtf", "<Address break=\"1\">2.101</Address>", 1000, 1000);
        let c = fixture("Absolute", "Generic@Dimmer.gdtf", "<Address>1025</Address>", 0, 0);
        let d = fixture("Fourth", "Generic@RGB.gdtf", "<Address>4/510</Address>", 0, 100);
        let xml = format!(
            "<GeneralSceneDescription><Scene><Layers><Layer><ChildList>{a}<GroupObject><ChildList><GroupObject><ChildList>{b}{c}{d}</ChildList></GroupObject></ChildList></GroupObject></ChildList></Layer></Layers></Scene></GeneralSceneDescription>"
        );
        let description = b"<GDTF><FixtureType Manufacturer=\"Generic\" Name=\"Dimmer\"><DMXModes><DMXMode Name=\"Standard\"><DMXChannels><DMXChannel Offset=\"1\" DMXBreak=\"1\"/></DMXChannels></DMXMode></DMXModes></FixtureType></GDTF>";
        let gdtf = zipped(&[("description.xml", description)]);
        let bytes = zipped(&[("GeneralSceneDescription.xml", xml.as_bytes()), ("Wrong@Filename.gdtf", &gdtf)]);
        let found = read(&bytes, &library()).unwrap();
        assert_eq!(found.lights.len(), 4);
        assert_eq!(crate::import::read(&bytes, "txt", &library()).unwrap().0, "an MVR rig");
        assert!(found.skipped.is_empty());
        assert_eq!((found.lights[1].universe, found.lights[1].address), (2, 101));
        assert_eq!((found.lights[2].universe, found.lights[2].address), (3, 1));
        assert_eq!((found.lights[3].universe, found.lights[3].address), (4, 510));
        assert_eq!(found.kinds[0].manufacturer, "Generic");
        assert_eq!(found.kinds[0].model, "Dimmer");
        assert_eq!(found.kinds[0].suggestion.as_deref(), Some("generic-dimmer"));
        assert_eq!(found.kinds[1].model, "Mystery");
        let left = found.lights[0].position.unwrap();
        let right = found.lights[1].position.unwrap();
        assert!(left.0 < right.0 && left.1 > right.1, "MVR Y must be flipped for the plan");
    }

    #[test]
    fn skipped_patches_and_footprint() {
        let mut fixtures = fixture("Good", "Generic@Dimmer.gdtf", "<Address>512</Address>", 0, 0);
        for (name, address) in [
            ("Too far", "<Address>2049</Address>"),
            ("Zero", "<Address>0</Address>"),
            ("Bad", "<Address>2.513</Address>"),
            ("Missing", ""),
            ("Many", "<Address break=\"1\">1</Address><Address break=\"2\">513</Address>"),
            ("Break", "<Address break=\"2\">1</Address>"),
        ] {
            fixtures.push_str(&fixture(name, "Generic@Dimmer.gdtf", address, 0, 0));
        }
        fixtures.push_str(&fixture("Overflow", "Generic@RGB.gdtf", "<Address>512</Address>", 0, 0));
        let description = b"<GDTF><FixtureType Manufacturer=\"Generic\" Name=\"RGB\"><DMXModes><DMXMode Name=\"Standard\"><DMXChannels><DMXChannel Offset=\"1,2\"/><DMXChannel Offset=\"3\"/></DMXChannels></DMXMode></DMXModes></FixtureType></GDTF>";
        let gdtf = zipped(&[("description.xml", description)]);
        let xml = format!(
            "<GeneralSceneDescription><Scene><Layers><Layer><ChildList>{fixtures}</ChildList></Layer></Layers></Scene></GeneralSceneDescription>"
        );
        let bytes = zipped(&[("GeneralSceneDescription.xml", xml.as_bytes()), ("Generic@RGB.gdtf", &gdtf)]);
        let found = read(&bytes, &library()).unwrap();
        assert_eq!(found.lights.len(), 1);
        assert_eq!(found.skipped.len(), 7);
        for phrase in [
            "universes 1–4",
            "start at 1",
            "addresses 1–512",
            "no DMX address",
            "multiple DMX breaks",
            "unsupported DMX break",
            "do not fit",
        ] {
            assert!(found.skipped.iter().any(|s| s.contains(phrase)), "{phrase}");
        }
    }

    #[test]
    fn ancestor_matrices_are_composed_and_bad_archives_rejected() {
        let rotated = Transform::parse("{0,1,0}{-1,0,0}{0,0,1}{100,200,0}").unwrap();
        let local = Transform::parse("{1,0,0}{0,1,0}{0,0,1}{10,20,0}").unwrap();
        assert_eq!(rotated.compose(local).0[3], [80., 210., 0.]);
        assert!(Transform::parse("{NaN,0,0}").is_err());
        assert!(read(b"not a zip", &library()).is_err());
        assert!(
            read(&zipped(&[("other.xml", b"<Other/>")]), &library())
                .unwrap_err()
                .contains("GeneralSceneDescription.xml")
        );
    }

    #[test]
    fn parent_transforms_and_bad_matrices_reach_the_fixture() {
        let fixed = fixture("Origin", "Generic@Dimmer.gdtf", "<Address>1</Address>", 0, 0);
        let moved = fixture("Moved", "Generic@Dimmer.gdtf", "<Address>2</Address>", 10, 20);
        let bad = fixture("Bad matrix", "Generic@Dimmer.gdtf", "<Address>3</Address>", 0, 0);
        let xml = format!(
            "<GeneralSceneDescription><Scene><Layers><Layer><ChildList>{fixed}<GroupObject><Matrix>{{0,1,0}}{{-1,0,0}}{{0,0,1}}{{100,200,0}}</Matrix><ChildList>{moved}</ChildList></GroupObject><GroupObject><Matrix>broken</Matrix><ChildList>{bad}</ChildList></GroupObject></ChildList></Layer></Layers></Scene></GeneralSceneDescription>"
        );
        let found = read(&zipped(&[("GeneralSceneDescription.xml", xml.as_bytes())]), &library()).unwrap();
        assert_eq!(found.lights.len(), 2);
        assert!(found.skipped[0].contains("Bad matrix: the stage matrix"));
        let origin = found.lights[0].position.unwrap();
        let moved = found.lights[1].position.unwrap();
        assert!(moved.0 > origin.0 && moved.1 < origin.1);
        let ratio = (moved.0 - origin.0) / (origin.1 - moved.1);
        assert!((ratio - 80. / 210.).abs() < 0.001);
    }
}
