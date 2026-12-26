//! Reads the fixture list that Lightkey exports (Fixture Manager > Export), as CSV or TSV.
//!
//! Also the plain spreadsheet reader: loose column titles, any order, CSV, TSV or semicolons.
//! Lightkey project files are handled separately by `lightkey_project`.

#[cfg(test)]
use crate::import::channel_counts;
#[cfg(test)]
use crate::import::suggest;
use crate::import::words;
pub use crate::import::{Import, Kind, Patched};
use crate::library::Library;

#[derive(Default)]
struct Columns {
    universe: Option<usize>,
    address: Option<usize>,
    manufacturer: Option<usize>,
    model: Option<usize>,
    mode: Option<usize>,
    name: Option<usize>,
    x: Option<usize>,
    y: Option<usize>,
}

pub fn read(file: &[u8], library: &Library) -> Result<Import, String> {
    let text = decode(file);
    let header = text.lines().next().unwrap_or_default();
    let delimiter = ['\t', ';', ','].into_iter().max_by_key(|d| header.matches(*d).count()).unwrap_or(',');
    let mut rows = rows(&text, delimiter).into_iter().enumerate();
    let titles = rows.next().map(|(_, titles)| titles).unwrap_or_default();
    let columns = columns(&titles);
    if columns.address.is_none() || columns.model.is_none() {
        return Err("This patch list needs a title line with at least Address and Model. Optional columns: \
            Name, Universe, Manufacturer, Mode, X and Y"
            .into());
    }

    let mut import = Import::default();
    for (i, row) in rows {
        let cell = |column: Option<usize>| column.and_then(|c| row.get(c)).map_or("", |v| v.trim());
        if row.iter().all(|v| v.trim().is_empty()) {
            continue;
        }
        let Some((universe, address)) = address(cell(columns.universe), cell(columns.address)) else {
            import.skipped.push(format!(
                "Line {}: \"{}\" is not a valid patch: use universe 1–4 and address 1–512",
                i + 1,
                cell(columns.address)
            ));
            continue;
        };
        let (manufacturer, model, mode) = (cell(columns.manufacturer), cell(columns.model), cell(columns.mode));
        if model.is_empty() {
            import.skipped.push(format!("Line {}: no model given", i + 1));
            continue;
        }
        let kind = import.kind(library, manufacturer, model, mode, None);
        let name = match cell(columns.name) {
            "" => format!("{model} {address}"),
            name => name.into(),
        };
        let position = number(cell(columns.x)).zip(number(cell(columns.y)));
        import.lights.push(Patched { name, universe, address, kind, position });
    }
    import.fit_positions();
    import.finish()
}

/// Lightkey offers several text encodings. UTF-8 is its default.
pub(crate) fn decode(file: &[u8]) -> String {
    let wide = |bytes: &[u8], join: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = bytes.as_chunks().0.iter().map(|b| join(*b)).collect();
        String::from_utf16_lossy(&units)
    };
    match file {
        [0xFF, 0xFE, rest @ ..] => wide(rest, u16::from_le_bytes),
        [0xFE, 0xFF, rest @ ..] => wide(rest, u16::from_be_bytes),
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        _ => String::from_utf8_lossy(file).into_owned(),
    }
}

/// Splits into rows of cells. Quoted cells may contain delimiters, line breaks and "" for a quote.
fn rows(text: &str, delimiter: char) -> Vec<Vec<String>> {
    let (mut rows, mut row, mut cell, mut quoted) = (vec![], vec![], String::new(), false);
    let mut letters = text.chars().peekable();
    while let Some(c) = letters.next() {
        match c {
            '"' if quoted && letters.peek() == Some(&'"') => {
                letters.next();
                cell.push('"');
            }
            '"' if quoted => quoted = false,
            '"' if cell.is_empty() => quoted = true,
            c if quoted => cell.push(c),
            c if c == delimiter => row.push(std::mem::take(&mut cell)),
            '\r' if letters.peek() == Some(&'\n') => {}
            '\n' | '\r' => {
                row.push(std::mem::take(&mut cell));
                rows.push(std::mem::take(&mut row));
            }
            c => cell.push(c),
        }
    }
    row.push(cell);
    rows.push(row);
    rows
}

fn columns(titles: &[String]) -> Columns {
    let mut found = Columns::default();
    for (i, title) in titles.iter().enumerate() {
        let words = words(title);
        let has = |word: &str| words.iter().any(|w| w == word);
        let target = if has("x") {
            &mut found.x
        } else if has("y") {
            &mut found.y
        } else if has("address") || has("patch") {
            // Also "Universe and address" in one column.
            &mut found.address
        } else if has("universe") {
            &mut found.universe
        } else if has("model") || has("profile") || has("type") || title.trim().eq_ignore_ascii_case("fixture") {
            // Also "Manufacturer and model" in one column.
            &mut found.model
        } else if has("manufacturer") || has("maker") || has("brand") {
            &mut found.manufacturer
        } else if has("mode") {
            &mut found.mode
        } else if has("name") || has("label") {
            &mut found.name
        } else {
            continue;
        };
        target.get_or_insert(i);
    }
    found
}

/// Accepts "12", and universe and address together as in "1.012", "1/12" or "U1 A12".
fn address(universe: &str, address: &str) -> Option<(u32, u16)> {
    let number = |text: &str| text.trim().parse::<u32>().ok();
    let explicit = if let Some((u, a)) = address.split_once(['.', '/']) {
        Some((number(u)?, number(a)?))
    } else if let Some(rest) = address.strip_prefix('U').or_else(|| address.strip_prefix('u')) {
        let (u, a) = rest.split_once(['A', 'a'])?;
        Some((number(u)?, number(a)?))
    } else {
        None
    };
    let (universe, address) = match explicit {
        Some(patch) => patch,
        None => (if universe.is_empty() { 1 } else { number(universe)? }, number(address)?),
    };
    crate::import::patch(universe, address, None).ok()
}

fn number(text: &str) -> Option<f32> {
    text.replace(',', ".").parse().ok().filter(|n: &f32| n.is_finite())
}

#[cfg(test)]
mod tests {
    use std::sync::LazyLock;

    use super::*;
    use crate::library::tests::built_in;

    static LIBRARY: LazyLock<Library> = LazyLock::new(built_in);

    fn import(text: &str) -> Import {
        read(text.as_bytes(), &LIBRARY).unwrap()
    }

    #[test]
    fn reads_separate_columns_and_finds_the_lights() {
        let import = import(
            "Universe,Address,Manufacturer,Model,Mode,Short Name,Position X,Position Y,Comments\n\
             1,10,Chauvet DJ,SlimPAR Pro H USB,7-Channel,F1,0,0,\"Front, left\"\n\
             1,17,Chauvet DJ,SlimPAR Pro H USB,7-Channel,F2,100,0,\n\
             2,1,Nobody,Mystery Light,,X1,100,50,\n",
        );
        let found: Vec<_> = import.lights.iter().map(|l| (l.name.as_str(), l.universe, l.address, l.kind)).collect();
        assert_eq!(found, [("F1", 1, 10, 0), ("F2", 1, 17, 0), ("X1", 2, 1, 1)]);
        let suggestion = import.kinds[0].suggestion.as_ref().expect("should be in the library");
        assert_eq!(LIBRARY.profile(suggestion).unwrap().channels.len(), 7);
        assert_eq!(import.kinds[1].suggestion, None);
        let (x, y) = import.lights[0].position.unwrap();
        assert!((x - 0.08).abs() < 0.001 && (y - 0.29).abs() < 0.001);
        assert_eq!(import.skipped, [""; 0]);
    }

    #[test]
    fn reads_joined_columns_tabs_and_other_encodings() {
        let text =
            "Short name\tUniverse and address\tManufacturer and model\r\nF1\t1.010\tChauvet DJ SlimPAR Pro H USB\r\n";
        let wide: Vec<u8> = [0xFEFFu16].into_iter().chain(text.encode_utf16()).flat_map(u16::to_le_bytes).collect();
        for file in [text.as_bytes().to_vec(), wide] {
            let import = read(&file, &LIBRARY).unwrap();
            assert_eq!((import.lights[0].universe, import.lights[0].address), (1, 10));
            assert_eq!(import.lights[0].position, None);
            // Which of the modes it is cannot be known, so nothing is assumed.
            assert_eq!(import.kinds[0].suggestion, None);
        }
    }

    #[test]
    fn reports_lines_it_cannot_use() {
        let import = import("Address;Model\n600;PAR\n;PAR\n5;\n7;PAR\n\n");
        assert_eq!(import.lights.len(), 1);
        assert_eq!(import.skipped.len(), 3);
        assert!(read(b"Song,Artist\nA,B\n", &LIBRARY).is_err());
        assert!(read(b"", &LIBRARY).is_err());
        assert!(read(b"Address,Model\n", &LIBRARY).is_err());
    }

    #[test]
    fn spreadsheet_columns_combined_addresses_and_partial_positions() {
        let found = import(
            "Y,Model,Name,Address,X,Manufacturer,Mode,Universe\n\
            0,Dimmer,Front,2.101,-100,Generic,1 channel,\n\
            100,RGB,Wash,2/201,100,Generic,3 channels,\n\
            ,Dimmer,No place,512,,Generic,1 channel,4\n\
            ,Dimmer,Wrong universe,1,,Generic,,5\n\
            ,Dimmer,Wrong address,513,,Generic,,1\n\
            ,Dimmer,Negative,-1,,Generic,,1\n\
            ,Dimmer,Bad universe,1,,Generic,,oops\n",
        );
        assert_eq!(found.lights.len(), 3);
        assert_eq!((found.lights[0].universe, found.lights[0].address), (2, 101));
        assert_eq!((found.lights[1].universe, found.lights[1].address), (2, 201));
        assert_eq!((found.lights[2].universe, found.lights[2].address), (4, 512));
        assert!(found.lights[0].position.unwrap().0 < found.lights[1].position.unwrap().0);
        assert_eq!(found.lights[2].position, None);
        assert_eq!(found.kinds[0].suggestion.as_deref(), Some("generic-dimmer"));
        assert_eq!(found.kinds[1].suggestion.as_deref(), Some("generic-rgb"));
        assert_eq!(found.skipped.len(), 4);
        assert!(found.skipped.iter().all(|s| s.contains("universe 1–4 and address 1–512")));
    }

    #[test]
    fn every_light_in_the_library_is_recognised_by_its_own_name() {
        let (mut right, mut wrong, mut unsure) = (0, 0, 0);
        for light in &LIBRARY.lights {
            for (mode, profile) in &light.modes {
                match suggest(&LIBRARY, &light.manufacturer, &light.name, mode) {
                    Some(id) if id == profile.id => right += 1,
                    Some(_) => wrong += 1,
                    None => unsure += 1,
                }
            }
        }
        println!("{right} right, {wrong} wrong, {unsure} unsure");
        assert!(wrong == 0 && unsure < 20);
    }

    #[test]
    fn understands_how_modes_are_written() {
        assert_eq!(channel_counts("7"), [7]);
        assert_eq!(channel_counts("7-Channel"), [7]);
        assert_eq!(channel_counts("7ch"), [7]);
        assert_eq!(channel_counts("Mode 2 (7 channels)"), [7]);
        assert!(channel_counts("Mode 2").is_empty());
    }
}
