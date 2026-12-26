//! What ProPresenter's answers mean: the names that go with what it is showing.
//!
//! Its published description leaves things out and changed between versions, so every part of an answer may be missing.

use std::time::{Duration, Instant};

use core_foundation::base::TCFType;
use core_foundation::string::CFString;
use core_foundation_sys::string::{
    CFStringCreateMutableCopy, CFStringFold, kCFCompareCaseInsensitive, kCFCompareDiacriticInsensitive, kCFCompareWidthInsensitive,
};
use serde::Serialize;
use serde_json::Value;

use crate::show::{ProPresenterHow, ProPresenterKind, ProPresenterRule};

/// The names that go with what ProPresenter is showing. Empty where there is none, or it did not say.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Showing {
    pub playlist: String,
    /// The nearest header above the item in the playlist.
    pub header: String,
    /// The playlist's item: its name there, which may differ from the presentation's.
    pub item: String,
    pub presentation: String,
    pub library: String,
    pub group: String,
    pub label: String,
}

/// The place of the rule that fits best: the kind closest to the slide first (its label, its group, the item, the
/// header, the library), then "is" before "starts with" before "contains", then the longer text, then the earlier rule.
pub fn best(rules: &[ProPresenterRule], showing: &Showing) -> Option<usize> {
    rules.iter().enumerate().filter(|(_, r)| fits(r, showing))
        .min_by_key(|(i, r)| (r.kind, r.how, std::cmp::Reverse(r.text.trim().chars().count()), *i))
        .map(|(i, _)| i)
}

fn fits(rule: &ProPresenterRule, showing: &Showing) -> bool {
    let wanted = fold(&rule.text);
    if wanted.is_empty() {
        return false;
    }
    let fits = |name: &str| {
        let name = fold(name);
        match rule.how {
            // Chorus also takes Chorus 2: songs number their groups.
            ProPresenterHow::Is => name == wanted || (rule.kind == ProPresenterKind::Group && without_number(&name) == wanted),
            ProPresenterHow::Starts => name.starts_with(&wanted),
            ProPresenterHow::Contains => name.contains(&wanted),
        }
    };
    match rule.kind {
        ProPresenterKind::Label => fits(&showing.label),
        ProPresenterKind::Group => fits(&showing.group),
        ProPresenterKind::Item => fits(&showing.item) || fits(&showing.presentation),
        ProPresenterKind::Header => fits(&showing.header),
        ProPresenterKind::Library => fits(&showing.library),
    }
}

fn without_number(name: &str) -> &str {
    name.trim_end_matches(|c: char| c.is_numeric()).trim_end()
}

/// Without capitals, accents and extra spaces, so "ADORACIÓN " fits "Adoracion". macOS does the folding, for every
/// language's letters.
pub fn fold(text: &str) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let how = kCFCompareCaseInsensitive | kCFCompareDiacriticInsensitive | kCFCompareWidthInsensitive;
    let original = CFString::new(&text);
    // SAFETY: the copy is ours alone and not null (checked), and is released by the CFString that wraps it.
    unsafe {
        let copy = CFStringCreateMutableCopy(std::ptr::null(), 0, original.as_concrete_TypeRef());
        if copy.is_null() {
            return text.to_lowercase();
        }
        CFStringFold(copy, how, std::ptr::null());
        CFString::wrap_under_create_rule(copy.cast_const()).to_string()
    }
}

/// Something with a name in ProPresenter: `{"uuid", "name", "index"}`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Named {
    pub uuid: String,
    pub name: String,
    pub index: Option<usize>,
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

fn index(value: &Value) -> Option<usize> {
    value.as_u64().and_then(|n| usize::try_from(n).ok())
}

fn list(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

pub fn named(value: &Value) -> Option<Named> {
    // Some answers wrap it: `{"id": {...}}`.
    let value = if value["id"].is_object() { &value["id"] } else { value };
    let named = Named { uuid: text(&value["uuid"]), name: text(&value["name"]), index: index(&value["index"]) };
    (!named.uuid.is_empty() || !named.name.is_empty()).then_some(named)
}

/// By id where both have one, else by name: two songs may share a name.
fn same(a: &Named, b: &Named) -> bool {
    if !a.uuid.is_empty() && !b.uuid.is_empty() {
        return a.uuid.eq_ignore_ascii_case(&b.uuid);
    }
    !a.name.is_empty() && fold(&a.name) == fold(&b.name)
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Presentation {
    pub id: Named,
    path: String,
    pub groups: Vec<Group>,
    /// Ways to play the groups: the arrangement's id, and its groups' ids in order.
    arrangements: Vec<(String, Vec<String>)>,
    /// The one chosen in the library.
    arrangement: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Group {
    uuid: String,
    pub name: String,
    pub slides: Vec<Slide>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Slide {
    uuid: String,
    pub label: String,
    /// Only its letters and digits, to find the slide on screen by its words. Never shown, logged or kept.
    words: String,
}

/// Letters and digits only: the two answers with a slide's words break its lines differently.
fn words(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).collect()
}

impl Presentation {
    /// From `presentation/active`, whose answer holds it under "presentation", or `presentation/{uuid}`.
    pub fn read(data: &Value) -> Option<Self> {
        let value = &data["presentation"];
        if !value.is_object() {
            return None;
        }
        let mut id = named(value)?;
        if id.name.is_empty() {
            id.name = text(&value["name"]);
        }
        let groups = list(&value["groups"]).iter().map(|g| Group {
            uuid: text(&g["uuid"]),
            name: text(&g["name"]),
            slides: list(&g["slides"]).iter()
                .map(|s| Slide { uuid: text(&s["uuid"]), label: text(&s["label"]), words: words(s["text"].as_str().unwrap_or_default()) })
                .collect(),
        }).collect();
        let arrangements = list(&value["arrangements"]).iter()
            .map(|a| (named(a).unwrap_or_default().uuid, list(&a["groups"]).iter().map(text).collect()))
            .collect();
        Some(Self { id, path: text(&value["presentation_path"]), groups, arrangements, arrangement: text(&value["current_arrangement"]) })
    }

    fn slides(&self) -> impl Iterator<Item = (&Group, &Slide)> {
        self.groups.iter().flat_map(|g| g.slides.iter().map(move |s| (g, s)))
    }

    /// The folder it is kept in, under ProPresenter's Libraries.
    fn library(&self) -> String {
        let parts: Vec<&str> = self.path.split(['/', '\\']).filter(|p| !p.is_empty()).collect();
        let folder = parts.iter().rposition(|p| p.eq_ignore_ascii_case("Libraries")).map(|i| i + 1).filter(|i| i + 1 < parts.len());
        folder.or(parts.len().checked_sub(2)).map(|i| parts[i].to_owned()).unwrap_or_default()
    }

    /// Its slides in the order ProPresenter counts them: the chosen arrangement's, or as they stand (Master).
    fn in_order(&self, chosen: Option<&str>) -> Vec<(&Group, &Slide)> {
        let arrangement = chosen.unwrap_or(&self.arrangement);
        let order = self.arrangements.iter().find(|(id, groups)| !id.is_empty() && id.eq_ignore_ascii_case(arrangement) && !groups.is_empty());
        let groups: Vec<&Group> = match order {
            Some((_, order)) => order.iter().filter_map(|id| self.groups.iter().find(|g| g.uuid.eq_ignore_ascii_case(id))).collect(),
            None => self.groups.iter().collect(),
        };
        groups.into_iter().flat_map(|g| g.slides.iter().map(move |s| (g, s))).collect()
    }
}

/// What is playing from a playlist.
#[derive(Clone, Debug, PartialEq)]
struct Cued {
    playlist: Option<Named>,
    item: Named,
    /// The arrangement chosen in the playlist: `Some("")` for Master, `None` when it did not say (before about version 21).
    arrangement: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Playlist {
    pub id: Named,
    pub items: Vec<Item>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    pub id: Named,
    /// presentation, placeholder, header, media, audio, livevideo.
    pub kind: String,
    /// The presentation's own id, where it says.
    presentation: String,
}

impl Playlist {
    pub fn read(data: &Value) -> Option<Self> {
        let id = named(data)?;
        let items = list(&data["items"]).iter().map(|i| Item {
            id: named(i).unwrap_or_default(),
            kind: text(&i["type"]),
            presentation: text(&i["presentation_info"]["presentation_uuid"]),
        }).collect();
        Some(Self { id, items })
    }

    /// Where an item stands: by its id, else by its number if the name agrees, else by a name only one item has.
    fn find(&self, item: &Named) -> Option<usize> {
        let by_id = || (!item.uuid.is_empty()).then(|| self.items.iter().position(|i| i.id.uuid.eq_ignore_ascii_case(&item.uuid))).flatten();
        let by_number = || item.index.filter(|n| self.items.get(*n).is_some_and(|i| i.id.name == item.name));
        let by_name = || {
            let mut named = (0..self.items.len()).filter(|i| self.items[*i].kind != "header" && self.items[*i].id.name == item.name);
            named.next().filter(|_| named.next().is_none())
        };
        by_id().or_else(by_number).or_else(by_name)
    }

    /// The nearest header above it.
    fn header(&self, at: usize) -> String {
        self.items[..at].iter().rev().find(|i| i.kind == "header").map(|i| i.id.name.clone()).unwrap_or_default()
    }
}

/// How close together a new item and a new presentation belong to the same press.
const TOGETHER: Duration = Duration::from_secs(2);

pub type Place = (Option<(String, usize)>, Option<Named>);

/// Everything ProPresenter has said about what is on.
#[derive(Clone, Debug, Default)]
pub struct Deck {
    /// The slide's number, counting from 0, and its presentation.
    slide: Option<(usize, Named)>,
    /// The id and words of the slide on screen.
    screen: Option<(String, String)>,
    cued: Option<Cued>,
    presentation: Option<Presentation>,
    playlist: Option<Playlist>,
    /// When the presentation and the playlist's item last changed: which of them was pressed last.
    slide_since: Option<Instant>,
    cued_since: Option<Instant>,
    /// When the slide last changed, also within its presentation.
    moved_since: Option<Instant>,
    /// Whether a slide on screen was ever found in its presentation by its id, or by its words. Not every version's
    /// answers agree with each other. Where they do, one that is not found means the presentation changed since it was
    /// read.
    ids_agree: bool,
    words_agree: bool,
}

impl Deck {
    /// Takes one answer or update. True if it says something new.
    pub fn take(&mut self, what: &str, data: &Value, now: Instant) -> bool {
        let new = self.keep(what, data, now);
        if new
            && let (Some((_, id)), Some((uuid, words)), Some(p)) = (&self.slide, &self.screen, &self.presentation)
            && same(&p.id, id)
        {
            self.ids_agree |= p.slides().any(|(_, s)| !uuid.is_empty() && s.uuid.eq_ignore_ascii_case(uuid));
            self.words_agree |= p.slides().any(|(_, s)| !words.is_empty() && s.words == *words);
        }
        new
    }

    fn keep(&mut self, what: &str, data: &Value, now: Instant) -> bool {
        match what {
            "presentation/slide_index" => {
                // The first published version called it "presentation".
                let value = if data["presentation_index"].is_object() { &data["presentation_index"] } else { &data["presentation"] };
                let slide = index(&value["index"]).zip(named(&value["presentation_id"]));
                if slide == self.slide {
                    return false;
                }
                if slide.as_ref().map(|(_, p)| &p.uuid) != self.slide.as_ref().map(|(_, p)| &p.uuid) {
                    self.slide_since = Some(now);
                }
                self.moved_since = Some(now);
                self.slide = slide;
            }
            "status/slide" => {
                let current = &data["current"];
                let screen = current.is_object().then(|| (text(&current["uuid"]), words(current["text"].as_str().unwrap_or_default())));
                if screen == self.screen {
                    return false;
                }
                self.screen = screen;
            }
            "playlist/active" | "playlist/current" => {
                let value = &data["presentation"];
                // The first published version gave the item alone.
                let item = if value["item"].is_object() { named(&value["item"]) } else if value.is_object() { None } else { named(data) };
                let chosen = &value["playlist_item"]["presentation_info"];
                let cued = item.map(|item| Cued {
                    playlist: named(&value["playlist"]),
                    item,
                    arrangement: chosen.is_object().then(|| text(&chosen["arrangement_uuid"])),
                });
                if cued == self.cued {
                    return false;
                }
                if cued.as_ref().map(|c| &c.item) != self.cued.as_ref().map(|c| &c.item) {
                    self.cued_since = Some(now);
                }
                // Another playlist: the headers of the one before say nothing about it.
                if let (Some(playing), Some(known)) = (cued.as_ref().and_then(|c| c.playlist.as_ref()), &self.playlist)
                    && !same(playing, &known.id)
                {
                    self.playlist = None;
                }
                self.cued = cued;
            }
            "presentation/active" | "presentation/current" => {
                let presentation = Presentation::read(data);
                if presentation == self.presentation {
                    return false;
                }
                self.presentation = presentation;
            }
            _ => {
                let playlist = Playlist::read(data);
                if playlist == self.playlist {
                    return false;
                }
                self.playlist = playlist;
            }
        }
        true
    }

    /// The presentation the slide is in, when what is known of it is about another one.
    pub fn missing_presentation(&self) -> Option<&Named> {
        let (_, id) = self.slide.as_ref()?;
        (!self.presentation.as_ref().is_some_and(|p| same(&p.id, id))).then_some(id)
    }

    /// The presentation was asked for by its id, or nothing better was to be had: take it as the slide's, though it
    /// goes by another id itself. Not every version may give the same one in every answer.
    pub fn adopt(&mut self, asked: bool) {
        if let (Some((_, id)), Some(p)) = (&self.slide, &mut self.presentation)
            && (asked || fold(&p.id.name) == fold(&id.name))
        {
            p.id.uuid.clone_from(&id.uuid);
        }
    }

    /// The slide on screen is not in what is known of its presentation: that was edited since.
    pub fn out_of_date(&self) -> bool {
        let (Some((uuid, words)), Some(p)) = (&self.screen, &self.presentation) else { return false };
        if p.slides().any(|(_, s)| (!uuid.is_empty() && s.uuid.eq_ignore_ascii_case(uuid)) || (!words.is_empty() && s.words == *words)) {
            return false;
        }
        (self.ids_agree && !uuid.is_empty()) || (self.words_agree && !words.is_empty())
    }

    /// The playlist's item that was pressed last.
    pub fn item(&self) -> Option<&Named> {
        self.cued.as_ref().map(|c| &c.item)
    }

    /// The playlist being played from.
    pub fn playlist(&self) -> Option<&Named> {
        self.cued.as_ref()?.playlist.as_ref()
    }

    /// The item that is on is in the playlist as it was last read.
    pub fn has_listed_item(&self) -> bool {
        self.item().zip(self.playlist.as_ref()).is_some_and(|(item, list)| list.find(item).is_some())
    }

    /// The slide on screen: its presentation and number. A slide's label acts again on each new one.
    pub fn slide(&self) -> Option<(String, usize)> {
        self.slide.as_ref().map(|(n, p)| (p.uuid.clone(), *n))
    }

    /// Where ProPresenter is: the slide, and the playlist's item. The same place can still turn out to have a header or
    /// a group that a slow answer had not named yet.
    pub fn place(&self) -> Place {
        (self.slide(), self.item().cloned())
    }

    pub fn showing(&self) -> Showing {
        let mut showing = Showing::default();
        let item = self.cued.as_ref().and_then(|c| self.playlist.as_ref().and_then(|p| p.find(&c.item).map(|at| (p, at))));
        let (from_slide, from_playlist) = self.parts(item.map(|(p, at)| &p.items[at]));
        if from_playlist && let Some(cued) = &self.cued {
            showing.item = cued.item.name.clone();
            showing.playlist = cued.playlist.as_ref().map(|p| p.name.clone()).unwrap_or_default();
            showing.header = item.map(|(p, at)| p.header(at)).unwrap_or_default();
        }
        if from_slide && let Some((_, id)) = &self.slide {
            showing.presentation = id.name.clone();
            if let Some(p) = self.presentation.as_ref().filter(|p| same(&p.id, id)) {
                showing.library = p.library();
                if showing.presentation.is_empty() {
                    showing.presentation = p.id.name.clone();
                }
                if let Some((group, slide)) = self.on_screen(p, from_playlist) {
                    showing.group = group.name.clone();
                    showing.label = slide.label.clone();
                }
            }
        }
        showing
    }

    /// Whether the slide and the playlist's item both count as on. ProPresenter keeps naming the last item after a
    /// presentation is opened from the library instead, and the last slide after a video is played from the playlist.
    fn parts(&self, listed: Option<&Item>) -> (bool, bool) {
        let (Some((_, slide)), Some(cued)) = (&self.slide, &self.cued) else {
            return (self.slide.is_some(), self.cued.is_some());
        };
        if listed.is_some_and(|i| matches!(i.kind.as_str(), "media" | "audio" | "livevideo")) {
            // A video or sound of the playlist: on since it was pressed, unless a slide came later.
            return if self.moved_since > self.cued_since { (true, false) } else { (false, true) };
        }
        if listed.is_some_and(|i| !i.presentation.is_empty() && i.presentation.eq_ignore_ascii_case(&slide.uuid))
            || fold(&cued.item.name) == fold(&slide.name)
        {
            return (true, true);
        }
        match (self.slide_since, self.cued_since) {
            (Some(slide), Some(cued)) if slide > cued + TOGETHER => (true, false),
            (Some(slide), Some(cued)) if cued > slide + TOGETHER => (false, true),
            // Pressed together: the item goes by another name than its presentation, as items from Planning Center do.
            _ => (true, true),
        }
    }

    /// The slide on screen, with its group. By its id; else by its number, if its words agree; else by its words alone,
    /// if every slide with them is in the same group with the same label (a chorus sung twice).
    fn on_screen<'a>(&'a self, p: &'a Presentation, from_playlist: bool) -> Option<(&'a Group, &'a Slide)> {
        let (number, _) = self.slide.as_ref()?;
        let chosen = self.cued.as_ref().filter(|_| from_playlist).and_then(|c| c.arrangement.as_deref());
        let counted = p.in_order(chosen).get(*number).copied();
        let Some((uuid, words)) = &self.screen else { return counted };
        if !uuid.is_empty() && let Some(found) = p.slides().find(|(_, s)| s.uuid.eq_ignore_ascii_case(uuid)) {
            return Some(found);
        }
        if !words.is_empty() && counted.is_some_and(|(_, s)| s.words == *words) {
            return counted;
        }
        // Ids that agree otherwise, but this one is not in the presentation: some other slide, whatever its number says.
        if self.ids_agree && !uuid.is_empty() {
            return None;
        }
        if words.is_empty() {
            return counted;
        }
        let mut alike = p.slides().filter(|(_, s)| s.words == *words);
        // Words that are nowhere in the presentation say nothing either way: some versions word the two differently.
        let Some(first) = alike.next() else { return counted };
        alike.all(|(g, s)| g.name == first.0.name && s.label == first.1.label).then_some(first)
    }
}
