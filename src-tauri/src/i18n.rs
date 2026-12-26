//! Language packs: the menus, the quit alert, the Mac's own dialogs and the window's title in the language chosen in
//! HouseLights › Language, from the same files as the window (`src/lib/i18n/*.json`). This module loads and checks
//! every pack, the built-in ones and those in the Languages folder, and hands them to the window and the phone remote.
//!
//! The rules a pack's text must keep are the same as in `src/lib/i18n/pack.ts`. Errors and notices stay English here
//! (and in the logs and tests): the window translates them with the `msg.*` keys.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::RwLock;

use serde::Serialize;
use serde_json::Value;

/// The packs that come with HouseLights. English first: it is the source of every key.
const BUILT_IN: [&str; 10] = [
    include_str!("../../src/lib/i18n/en.json"),
    include_str!("../../src/lib/i18n/es.json"),
    include_str!("../../src/lib/i18n/pt-BR.json"),
    include_str!("../../src/lib/i18n/fr.json"),
    include_str!("../../src/lib/i18n/de.json"),
    include_str!("../../src/lib/i18n/ko.json"),
    include_str!("../../src/lib/i18n/zh-Hans.json"),
    include_str!("../../src/lib/i18n/id.json"),
    include_str!("../../src/lib/i18n/fil.json"),
    include_str!("../../src/lib/i18n/vi.json"),
];

/// Where a church can put a pack to try it before it is in a release, inside HouseLights' data folder.
pub const FOLDER: &str = "Languages";
/// A larger file, or more files, are not read: a pack is about 60 KB.
const MAX_FILE: u64 = 512 * 1024;
const MAX_FOLDER_PACKS: usize = 20;
const MAX_NAME: usize = 40;
const LENGTH_FACTOR: usize = 3;
const LENGTH_SLACK: usize = 30;
const PLURAL_FORMS: [&str; 6] = ["zero", "one", "two", "few", "many", "other"];

/// This Mac's choice, kept like the quit choice.
const CHOSEN_KEY: &str = "HouseLightsLanguage";

#[derive(Clone, Serialize)]
pub struct Pack {
    /// The language code for a built-in pack; `folder:` and the file's name for one from the Languages folder.
    pub id: String,
    pub code: String,
    pub name: String,
    /// From the Languages folder.
    pub folder: bool,
    pub strings: HashMap<String, String>,
}

pub struct Languages {
    english: HashMap<String, String>,
    packs: Vec<Pack>,
    chosen: RwLock<String>,
}

impl Languages {
    /// The built-in packs and those in `data/Languages`. A pack that cannot be read is left out, and an entry that
    /// breaks a rule is left out of its pack; both are said in the log.
    pub fn load(data: &Path) -> Self {
        let mut packs: Vec<Pack> = vec![];
        let english = match parse(BUILT_IN[0]) {
            Ok((code, name, strings)) => {
                let strings: HashMap<String, String> =
                    strings.into_iter().filter_map(|(k, v)| v.as_str().map(|s| (k, s.to_owned()))).collect();
                packs.push(Pack { id: code.clone(), code, name, folder: false, strings: strings.clone() });
                strings
            }
            Err(why) => {
                eprintln!("language: English could not be read: {why}");
                HashMap::new()
            }
        };
        for text in &BUILT_IN[1..] {
            match checked(text, &english) {
                Ok((pack, skipped)) => {
                    for (key, why) in skipped {
                        eprintln!("language: {} {key} left out: {why}", pack.code);
                    }
                    packs.push(Pack { id: pack.code.clone(), ..pack });
                }
                Err(why) => eprintln!("language: a built-in pack could not be read: {why}"),
            }
        }
        for (path, pack) in folder_packs(&data.join(FOLDER), &english) {
            match pack {
                Ok((pack, skipped)) => {
                    for (key, why) in &skipped {
                        eprintln!("language: {} {key} left out: {why}", path.display());
                    }
                    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                    packs.push(Pack { id: format!("folder:{stem}"), folder: true, ..pack });
                }
                Err(why) => eprintln!("language: {} left out: {why}", path.display()),
            }
        }
        let languages = Self { english, packs, chosen: RwLock::new(String::new()) };
        let chosen = saved().filter(|id| languages.packs.iter().any(|p| &p.id == id)).unwrap_or_else(|| languages.mac_default());
        *languages.chosen.write().unwrap_or_else(|e| e.into_inner()) = chosen;
        languages.tell_panels();
        languages
    }

    /// The touch panels draw their own words in the chosen pack's language when their program has it.
    fn tell_panels(&self) {
        let chosen = self.chosen();
        let code = self.packs.iter().find(|p| p.id == chosen).map_or("en", |p| p.code.as_str());
        houselights_engine::panel::set_language(code);
    }

    /// The first of the Mac's preferred languages that HouseLights has built in, else English.
    fn mac_default(&self) -> String {
        let built_in: Vec<&Pack> = self.packs.iter().filter(|p| !p.folder).collect();
        let codes: Vec<&str> = built_in.iter().map(|p| p.code.as_str()).collect();
        mac_languages().iter().find_map(|wanted| closest(wanted, &codes)).map_or_else(|| "en".into(), |i| built_in[i].id.clone())
    }

    pub fn packs(&self) -> &[Pack] {
        &self.packs
    }

    pub fn chosen(&self) -> String {
        self.chosen.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Uses this pack from now on, and keeps the choice for this Mac. False when there is no such pack.
    pub fn choose(&self, id: &str) -> bool {
        if !self.packs.iter().any(|p| p.id == id) {
            return false;
        }
        *self.chosen.write().unwrap_or_else(|e| e.into_inner()) = id.to_owned();
        save(id);
        self.tell_panels();
        true
    }

    /// The chosen pack, then the built-in pack for its language (for one from the folder), then English.
    fn chain(&self) -> Vec<&Pack> {
        let chosen = self.chosen();
        let mut chain = vec![];
        if let Some(pack) = self.packs.iter().find(|p| p.id == chosen) {
            chain.push(pack);
            if pack.folder
                && let Some(built_in) = self.packs.iter().find(|p| !p.folder && p.code == pack.code)
            {
                chain.push(built_in);
            }
        }
        chain
    }

    /// The text for `key` in the chosen language, English when the pack has none.
    pub fn t(&self, key: &str) -> String {
        self.chain()
            .into_iter()
            .find_map(|p| p.strings.get(key))
            .or_else(|| self.english.get(key))
            .cloned()
            .unwrap_or_else(|| key.to_owned())
    }

    /// The text for `key` with its `{name}` placeholders filled.
    pub fn tf(&self, key: &str, values: &[(&str, &str)]) -> String {
        fill(&self.t(key), values)
    }

    /// What the window needs: every pack and the choice.
    pub fn for_window(&self) -> Value {
        serde_json::json!({ "chosen": self.chosen(), "packs": self.packs })
    }

    /// The phone remote's words, by language code: the `phone.*` and `msg.*` keys. Each code has the built-in pack,
    /// or a folder pack when no pack is built in for it; the pack chosen on this Mac takes its code's place, so that a
    /// pack being tried shows on the phones too. English is always there, as the fallback.
    pub fn for_phone(&self) -> String {
        let wanted = |key: &String| key.starts_with("phone.") || key.starts_with("msg.");
        let mut by_code: BTreeMap<String, HashMap<String, String>> = BTreeMap::new();
        let chosen = self.chosen();
        let place = |pack: &Pack, by_code: &mut BTreeMap<String, HashMap<String, String>>| {
            let entry = by_code.entry(pack.code.clone()).or_default();
            entry.extend(pack.strings.iter().filter(|(k, _)| wanted(k)).map(|(k, v)| (k.clone(), v.clone())));
        };
        for pack in self.packs.iter().filter(|p| !p.folder) {
            place(pack, &mut by_code);
        }
        for pack in self.packs.iter().filter(|p| p.folder && !self.packs.iter().any(|b| !b.folder && b.code == p.code)) {
            if !by_code.contains_key(&pack.code) || pack.id == chosen {
                place(pack, &mut by_code);
            }
        }
        if let Some(pack) = self.packs.iter().find(|p| p.id == chosen && p.folder) {
            place(pack, &mut by_code);
        }
        // Safe inside a <script> element: no "<" can end it early.
        serde_json::to_string(&by_code).unwrap_or_else(|_| "{}".into()).replace('<', "\\u003c")
    }
}

/// Which of `codes` to use for a language the Mac asks for: the same one, else without its region ("zh-Hans-US" is
/// zh-Hans), else the same language from another country ("pt-PT" gets pt-BR). Traditional Chinese does not get
/// Simplified. The phone page has the same rule in `closest` (`web_remote.html`); `scripts/i18n-check.ts` tries it.
fn closest(wanted: &str, codes: &[&str]) -> Option<usize> {
    let find = |code: &str| codes.iter().position(|c| c.eq_ignore_ascii_case(code));
    let wanted = wanted.to_ascii_lowercase().replace('_', "-");
    if let Some(same) = find(&wanted) {
        return Some(same);
    }
    let (language, rest) = wanted.split_once('-').unwrap_or((&wanted, ""));
    // Older names for the same languages.
    let language = match language {
        "tl" => "fil",
        "in" => "id",
        other => other,
    };
    if language == "zh" {
        let traditional = rest.split('-').any(|part| ["hant", "tw", "hk", "mo"].contains(&part));
        return find(if traditional { "zh-hant" } else { "zh-hans" });
    }
    let mut shorter = if rest.is_empty() { language.to_owned() } else { format!("{language}-{rest}") };
    loop {
        if let Some(same) = find(&shorter) {
            return Some(same);
        }
        let Some(at) = shorter.rfind('-') else { break };
        shorter.truncate(at);
    }
    codes.iter().position(|c| c.split('-').next().is_some_and(|primary| primary.eq_ignore_ascii_case(language)))
}

type Entries = serde_json::Map<String, Value>;
/// A checked pack, and each entry left out with why.
type Checked = Result<(Pack, Vec<(String, String)>), String>;

/// A pack file's code, name and entries, before its entries are checked.
fn parse(text: &str) -> Result<(String, String, Entries), String> {
    let value: Value = serde_json::from_str(text).map_err(|e| format!("not readable JSON: {e}"))?;
    let code = value.get("code").and_then(Value::as_str).unwrap_or_default();
    if !valid_code(code) {
        return Err("\"code\" must be a language code such as \"es\" or \"pt-BR\"".into());
    }
    let name = value.get("name").and_then(Value::as_str).unwrap_or_default().trim();
    if name.is_empty() || name.chars().count() > MAX_NAME || name.chars().any(control) {
        return Err(format!("\"name\" must be the language's own name, at most {MAX_NAME} characters"));
    }
    let Some(strings) = value.get("strings").and_then(Value::as_object) else {
        return Err("\"strings\" must be an object of key: text".into());
    };
    Ok((code.to_owned(), name.to_owned(), strings.clone()))
}

/// A pack with only the entries that keep the rules, and each one left out with why.
fn checked(text: &str, english: &HashMap<String, String>) -> Checked {
    let (code, name, entries) = parse(text)?;
    let mut strings = HashMap::new();
    let mut skipped = vec![];
    for (key, value) in entries {
        match problem_with(&key, &value, english) {
            Some(why) => skipped.push((key, why)),
            None => {
                strings.insert(key, value.as_str().unwrap_or_default().to_owned());
            }
        }
    }
    keep_choices_distinct(&mut strings, english, &mut skipped);
    Ok((Pack { id: code.clone(), code, name, folder: false, strings }, skipped))
}

fn folder_packs(folder: &Path, english: &HashMap<String, String>) -> Vec<(PathBuf, Checked)> {
    let Ok(entries) = std::fs::read_dir(folder) else { return vec![] };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("json")) && p.is_file())
        .collect();
    paths.sort();
    paths.truncate(MAX_FOLDER_PACKS);
    paths
        .into_iter()
        .map(|path| {
            let read = || -> Result<_, String> {
                let size = std::fs::metadata(&path).map_err(|e| e.to_string())?.len();
                if size > MAX_FILE {
                    return Err(format!("larger than {} KB", MAX_FILE / 1024));
                }
                checked(&std::fs::read_to_string(&path).map_err(|e| e.to_string())?, english)
            };
            let pack = read();
            (path, pack)
        })
        .collect()
}

fn valid_code(code: &str) -> bool {
    let mut parts = code.split('-');
    let first = parts.next().unwrap_or_default();
    (2..=3).contains(&first.len())
        && first.chars().all(|c| c.is_ascii_lowercase())
        && parts.all(|p| (2..=8).contains(&p.len()) && p.chars().all(|c| c.is_ascii_alphanumeric()))
}

/// A control character other than a line break.
/// A character that shows nothing: soft hyphen, zero-width and joiner characters, direction marks, byte-order mark.
fn invisible(c: char) -> bool {
    matches!(c, '\u{00AD}' | '\u{061C}' | '\u{180E}' | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{206F}' | '\u{FEFF}')
}

/// Direction overrides and isolates, which can reorder what is shown (a pack never needs them).
fn reorders(c: char) -> bool {
    matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

/// The choices of one question, which must not have the same words: the button pressed is known by its words
/// (review 7: Don't Save worded like Save would save).
const DISTINCT: &[&[&str]] = &[
    &["dialog.save", "dialog.dontSave", "dialog.cancel"],
    &["dialog.leaveUnsaved", "dialog.cancel"],
    &["quit.keepRunning", "quit.blackOutAndQuit", "quit.quitLightsStayOn"],
    &["quit.quit", "dialog.cancel"],
];

/// Leaves out the entries of a question whose choices would read the same, so they fall back to English.
fn keep_choices_distinct(strings: &mut HashMap<String, String>, english: &HashMap<String, String>, skipped: &mut Vec<(String, String)>) {
    for group in DISTINCT {
        let shown = |k: &str, s: &HashMap<String, String>| {
            s.get(k).or_else(|| english.get(k)).map(|t| t.trim().to_lowercase()).unwrap_or_default()
        };
        let words: Vec<String> = group.iter().map(|k| shown(k, strings)).collect();
        let clash = (0..words.len()).any(|i| (i + 1..words.len()).any(|j| words[i] == words[j]));
        if clash {
            for key in group.iter() {
                if strings.remove(*key).is_some() {
                    skipped.push(((*key).to_owned(), "the same words as another choice in the same question".into()));
                }
            }
        }
    }
}

fn control(c: char) -> bool {
    (c.is_control() && c != '\n' && c as u32 <= 0x7f) || (c as u32) < 0x20 && c != '\n'
}

/// The English key a pack's key is checked against: a plural form English lacks is checked against `.other`. A key is
/// plural when English has both `.one` and `.other`.
fn english_key_for(key: &str, english: &HashMap<String, String>) -> Option<String> {
    if english.contains_key(key) {
        return Some(key.to_owned());
    }
    let (base, form) = key.rsplit_once('.')?;
    let other = format!("{base}.other");
    (PLURAL_FORMS.contains(&form) && english.contains_key(&format!("{base}.one")) && english.contains_key(&other)).then_some(other)
}

/// Why one entry of a pack cannot be used, or None when it can.
fn problem_with(key: &str, value: &Value, english: &HashMap<String, String>) -> Option<String> {
    let Some(source) = english_key_for(key, english) else { return Some("not a key English has".into()) };
    let Some(text) = value.as_str() else { return Some("not text".into()) };
    if text.trim().is_empty() {
        return Some("empty".into());
    }
    if text.chars().any(control) {
        return Some("has a control character".into());
    }
    if text.chars().all(|c| c.is_whitespace() || invisible(c)) {
        return Some("has nothing visible".into());
    }
    if text.chars().any(reorders) {
        return Some("has a direction override".into());
    }
    let Some(have) = placeholders(text) else { return Some("has a { or } that is not a {placeholder}".into()) };
    let want = placeholders(&english[&source]).unwrap_or_default();
    if have != want {
        return Some(format!("placeholders {have:?}, English has {want:?}"));
    }
    if text.chars().count() > english[&source].chars().count() * LENGTH_FACTOR + LENGTH_SLACK {
        return Some("much longer than the English".into());
    }
    None
}

/// The names of a text's `{name}` placeholders, sorted, each once; None when a brace is not part of one.
fn placeholders(text: &str) -> Option<Vec<String>> {
    let mut names = vec![];
    let mut rest = text;
    while let Some(at) = rest.find(['{', '}']) {
        if rest[at..].starts_with('}') {
            return None;
        }
        let after = &rest[at + 1..];
        let end = after.find('}')?;
        let name = &after[..end];
        let mut chars = name.chars();
        if !chars.next().is_some_and(|c| c.is_ascii_alphabetic()) || !chars.all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return None;
        }
        names.push(name.to_owned());
        rest = &after[end + 1..];
    }
    names.sort();
    names.dedup();
    Some(names)
}

/// Puts values in a text's placeholders. A placeholder with no value is left as it is.
fn fill(text: &str, values: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('{') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        match after.find('}').map(|end| (&after[..end], end)).and_then(|(name, end)| values.iter().find(|(n, _)| *n == name).map(|(_, v)| (*v, end))) {
            Some((value, end)) => {
                out.push_str(value);
                rest = &after[end + 1..];
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(target_os = "macos")]
fn saved() -> Option<String> {
    use objc2_foundation::{NSString, NSUserDefaults};
    NSUserDefaults::standardUserDefaults().stringForKey(&NSString::from_str(CHOSEN_KEY)).map(|s| s.to_string()).filter(|s| !s.is_empty())
}

#[cfg(target_os = "macos")]
fn save(id: &str) {
    use objc2_foundation::{NSString, NSUserDefaults};
    // SAFETY: a string is a property-list object, which user defaults may hold.
    unsafe { NSUserDefaults::standardUserDefaults().setObject_forKey(Some(&NSString::from_str(id)), &NSString::from_str(CHOSEN_KEY)) };
}

#[cfg(target_os = "macos")]
fn mac_languages() -> Vec<String> {
    objc2_foundation::NSLocale::preferredLanguages().iter().map(|s| s.to_string()).collect()
}

#[cfg(not(target_os = "macos"))]
fn saved() -> Option<String> {
    None
}

#[cfg(not(target_os = "macos"))]
fn save(_: &str) {}

#[cfg(not(target_os = "macos"))]
fn mac_languages() -> Vec<String> {
    vec![]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn english() -> HashMap<String, String> {
        [("a.save", "Save"), ("a.lights.one", "{count} light"), ("a.lights.other", "{count} lights"), ("a.open", "Open {name}")]
            .into_iter()
            .map(|(k, v)| (k.to_owned(), v.to_owned()))
            .collect()
    }

    #[test]
    fn bad_entries_are_left_out_and_good_ones_kept() {
        let text = r#"{"code":"xx","name":"Test","strings":{
            "a.save":"Guardar","a.open":"Abrir {nombre}","a.lights.few":"{count} luces","a.nothing":"?",
            "a.lights.one":"<b>{count}</b> {count} luz {","a.lights.other":"x"}}"#;
        let (pack, skipped) = checked(text, &english()).unwrap();
        assert_eq!(pack.strings.get("a.save").map(String::as_str), Some("Guardar"));
        assert!(pack.strings.contains_key("a.lights.few"), "a plural form English lacks is checked against .other");
        let left: Vec<&str> = skipped.iter().map(|(k, _)| k.as_str()).collect();
        for key in ["a.open", "a.nothing", "a.lights.one", "a.lights.other"] {
            assert!(left.contains(&key), "{key} should be left out");
        }
    }

    /// `scripts/i18n-check.ts` reads `codes` and the table here, to try the phone page's rule with them.
    #[test]
    fn a_mac_gets_the_closest_language() {
        let codes = ["de", "en", "es", "fil", "fr", "id", "ko", "pt-BR", "vi", "zh-Hans"];
        for (wanted, got) in [
            ("es-US", Some("es")),
            ("zh-Hans-US", Some("zh-Hans")),
            ("zh-CN", Some("zh-Hans")),
            ("zh", Some("zh-Hans")),
            ("zh-Hant-TW", None),
            ("zh-HK", None),
            ("pt-PT", Some("pt-BR")),
            ("pt_BR", Some("pt-BR")),
            ("tl-PH", Some("fil")),
            ("in", Some("id")),
            ("fr-CA", Some("fr")),
            ("en-GB", Some("en")),
            ("ja-JP", None),
            ("", None),
        ] {
            assert_eq!(closest(wanted, &codes).map(|i| codes[i]), got, "{wanted}");
        }
        // A pack from the Languages folder for exactly what the Mac asks for comes first.
        assert_eq!(closest("zh-TW", &["zh-Hans", "zh-TW"]), Some(1));
        assert_eq!(closest("zh-HK", &["zh-Hans", "zh-Hant"]), Some(1));
    }

    #[test]
    fn whole_pack_refused_without_a_code_or_a_name() {
        assert!(checked(r#"{"code":"Spanish","name":"Español","strings":{}}"#, &english()).is_err());
        assert!(checked(r#"{"code":"es","name":"","strings":{}}"#, &english()).is_err());
        assert!(checked(r#"{"code":"es","name":"Español"}"#, &english()).is_err());
        assert!(checked(r#"{"code":"pt-BR","name":"Português","strings":{}}"#, &english()).is_ok());
    }

    #[test]
    fn invisible_or_reordering_words_are_left_out() {
        let text = r#"{"code":"xx","name":"Test","strings":{"a.save":"\u200b\u2060"}}"#;
        let (pack, skipped) = checked(text, &english()).unwrap();
        assert!(!pack.strings.contains_key("a.save") && skipped[0].1.contains("nothing visible"));
        let text = r#"{"code":"xx","name":"Test","strings":{"a.save":"\u202eevas"}}"#;
        assert!(checked(text, &english()).unwrap().1[0].1.contains("direction"));
    }

    #[test]
    fn choices_of_one_question_must_read_differently() {
        let mut english = english();
        for (k, v) in [("dialog.save", "Save"), ("dialog.dontSave", "Don't Save"), ("dialog.cancel", "Cancel")] {
            english.insert(k.into(), v.into());
        }
        let text = r#"{"code":"xx","name":"Test","strings":{"dialog.save":"Guardar","dialog.dontSave":"guardar","dialog.cancel":"Cancelar"}}"#;
        let (pack, skipped) = checked(text, &english).unwrap();
        assert!(!pack.strings.contains_key("dialog.save") && !pack.strings.contains_key("dialog.dontSave"), "both fall back to English");
        assert_eq!(skipped.len(), 3);
        let text = r#"{"code":"xx","name":"Test","strings":{"dialog.save":"Guardar","dialog.dontSave":"No guardar","dialog.cancel":"Cancelar"}}"#;
        assert_eq!(checked(text, &english).unwrap().0.strings.len(), 3);
    }

    #[test]
    fn placeholders_are_strict() {
        assert_eq!(placeholders("Open {name} and {name}"), Some(vec!["name".to_owned()]));
        assert_eq!(placeholders("{ name}"), None);
        assert_eq!(placeholders("a } b"), None);
        assert_eq!(placeholders("{1}"), None);
        assert_eq!(fill("Open {name}, {missing}", &[("name", "{x}")]), "Open {x}, {missing}");
    }

    #[test]
    fn built_in_packs_keep_the_rules() {
        let (_, _, entries) = parse(BUILT_IN[0]).unwrap();
        let english: HashMap<String, String> = entries.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap().to_owned())).collect();
        for (key, text) in &english {
            assert!(placeholders(text).is_some(), "English {key} has a stray brace");
        }
        for text in &BUILT_IN[1..] {
            let (pack, skipped) = checked(text, &english).unwrap();
            assert!(skipped.is_empty(), "{}: {skipped:?}", pack.code);
        }
    }

    #[test]
    fn the_phone_gets_english_and_no_way_out_of_its_script() {
        let languages = Languages {
            english: english(),
            packs: vec![Pack {
                id: "en".into(),
                code: "en".into(),
                name: "English".into(),
                folder: false,
                strings: [("phone.x".to_owned(), "</script>".to_owned()), ("a.save".to_owned(), "Save".to_owned())].into(),
            }],
            chosen: RwLock::new("en".into()),
        };
        let phone = languages.for_phone();
        assert!(!phone.contains('<'));
        assert!(phone.contains("phone.x") && !phone.contains("a.save"));
    }
}
