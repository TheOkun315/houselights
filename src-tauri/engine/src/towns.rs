//! "Parker, Colorado" instead of coordinates: where the building is, for sunrise and sunset. From a list in the app
//! (scripts/towns.ts makes it, from GeoNames), so that it needs no internet and nobody hears what was looked for.

use std::collections::HashMap;
use std::io::Read;

use serde::Serialize;

/// Unpacked for each search, some hundredths of a second, rather than held in memory for something that is set once.
const TOWNS: &[u8] = include_bytes!("../assets/towns.zip");
const MOST: usize = 8;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Town {
    pub name: String,
    /// The state or province; empty where there is none.
    pub region: String,
    /// "US"
    pub country: String,
    /// In hundredths of a degree, as in `hubs::Place`.
    pub north: i32,
    pub east: i32,
}

/// What can be meant by a text in `plain` letters (place.ts): the beginning of a town's name, and perhaps its state or country after it.
/// Towns called exactly that come first, then larger ones before smaller ones.
pub fn find(text: &str) -> Result<Vec<Town>, String> {
    let words: Vec<&str> = text.split_whitespace().take(8).collect();
    if words.is_empty() {
        return Ok(Vec::new());
    }
    // "parker south dakota" is the town Parker South Dakota, or Parker South in a state with Dakota, or Parker in South Dakota.
    let splits: Vec<(String, &[&str])> = (1..=words.len()).rev().map(|n| (words[..n].join(" "), &words[n..])).collect();
    let bad = |_| "The list of towns could not be read".to_owned();
    let mut list = String::new();
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(TOWNS)).map_err(|e| bad(e.to_string()))?;
    zip.by_index(0).map_err(|e| bad(e.to_string()))?.read_to_string(&mut list).map_err(|e| bad(e.to_string()))?;

    let (mut countries, mut regions) = (HashMap::new(), HashMap::new());
    let mut found: Vec<([bool; 4], Town)> = Vec::new();
    for line in list.lines() {
        let mut fields = line.split('\t');
        let mut next = || fields.next().unwrap_or_default();
        let code = next();
        if code == "C" {
            countries.insert(next(), next());
            continue;
        }
        if code == "R" {
            regions.insert(next(), (next(), next()));
            continue;
        }
        let (name, north, east, names) = (next(), next(), next(), next());
        let best = splits.iter().filter_map(|(town, rest)| {
            let (other, called) = names.split('|').enumerate().find(|(_, called)| called.starts_with(town.as_str()))?;
            // With more words after it the town's name is complete, unless they are all of it: "salt lake ut" is fine too.
            if !rest.is_empty() && called.as_bytes().get(town.len()).is_some_and(|next| *next != b' ') {
                return None;
            }
            let country = countries.get(code.split('.').next()?).copied().unwrap_or_default();
            let region = regions.get(code).map_or("", |(_, words)| *words);
            let place = || region.split(' ').chain(country.split(' '));
            rest.iter().all(|word| place().any(|w| w.starts_with(word))).then(|| {
                let whole = names.split('|').any(|called| called == town);
                // False sorts first. Last, a town of which only a part was typed before a state: "ciudad de me" is Ciudad de México first.
                [!rest.is_empty() && !whole, other > 0 && !whole, !whole, !rest.iter().all(|word| place().any(|w| w == *word))]
            })
        });
        if let Some(rank) = best.min() {
            let region = regions.get(code).map_or("", |(name, _)| *name);
            let country = code.split('.').next().unwrap_or_default();
            let (Ok(north), Ok(east)) = (north.parse(), east.parse()) else { continue };
            found.push((rank, Town { name: name.into(), region: region.into(), country: country.into(), north, east }));
        }
    }
    found.sort_by_key(|(rank, _)| *rank); // stable: the largest stay first
    Ok(found.into_iter().take(MOST).map(|(_, town)| town).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn first(text: &str) -> String {
        find(text).unwrap().first().map_or("-".into(), |t| format!("{}, {}, {}", t.name, t.region, t.country))
    }

    #[test]
    fn towns_are_found_as_people_write_them() {
        let wanted = [
            ("parker", "Parker, Colorado, US"),
            ("parker co", "Parker, Colorado, US"),
            ("parker colorado", "Parker, Colorado, US"),
            ("parker south dakota", "Parker, South Dakota, US"),
            ("parker az", "Parker, Arizona, US"),
            ("parker colo", "Parker, Colorado, US"),
            ("colorado springs", "Colorado Springs, Colorado, US"),
            ("colorado spr", "Colorado Springs, Colorado, US"),
            ("saint louis", "St. Louis, Missouri, US"),
            ("st louis mo", "St. Louis, Missouri, US"),
            ("new york", "New York City, New York, US"),
            ("new york ny usa", "New York City, New York, US"),
            ("washington dc", "Washington, District of Columbia, US"),
            ("paris", "Paris, Île-de-France, FR"),
            ("paris tx", "Paris, Texas, US"),
            ("london", "London, England, GB"),
            ("london uk", "London, England, GB"),
            ("london ontario", "London, Ontario, CA"),
            ("calgary ab", "Calgary, Alberta, CA"),
            ("ciudad de mexico", "Mexico City, Mexico City, MX"),
            ("ciudad de me", "Mexico City, Mexico City, MX"),
            ("salt lake ut", "Salt Lake City, Utah, US"),
            ("munchen", "Munich, Bavaria, DE"),
            ("munich alemania", "Munich, Bavaria, DE"),
            ("서울", "Seoul, Seoul, KR"),
            ("zzzzz", "-"),
            ("", "-"),
        ];
        let wrong: Vec<_> = wanted.iter().map(|(text, town)| (text, town, first(text))).filter(|(_, town, got)| **town != *got).collect();
        assert!(wrong.is_empty(), "{wrong:#?}");
        let parker = &find("parker").unwrap()[0];
        assert_eq!((parker.north, parker.east), (3952, -10476));
        assert_eq!(find("san").unwrap().len(), MOST);
    }
}
