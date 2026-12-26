//! A stand-in for ProPresenter's network: answers like it, for the tests and for trying HouseLights without it
//! (`cargo run --example stand_in_propresenter`). Written from the published description and what other programs that
//! use it have found; it is not ProPresenter.
#![allow(dead_code)]

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

#[derive(Clone, Debug)]
pub enum Item {
    Header(&'static str),
    /// A song or talk: its name in the playlist, its own name, its library, its groups (name, slides as label and
    /// words), and the order its groups play in (their places; empty for as they stand).
    Slides { item: &'static str, name: &'static str, library: &'static str, groups: Vec<(&'static str, Vec<(&'static str, &'static str)>)>, order: Vec<usize> },
    Media(&'static str),
}

/// Ways in which versions differ.
#[derive(Clone, Debug, Default)]
pub struct Quirks {
    /// The names of the first published version: `playlist/current`, `presentation`.
    pub first_names: bool,
    /// No clock among the topics.
    pub no_clock: bool,
    /// Slides, groups and items come without their ids, and nothing is said about arrangements.
    pub no_ids: bool,
    /// Every message arrives cut into small bits.
    pub bits: bool,
    /// The playlist's own list is refused this many times first, as by a ProPresenter that is still busy.
    pub busy: usize,
    /// The presentation on is refused this many times first.
    pub unready: usize,
    /// "The presentation on" is still the one before.
    pub behind: bool,
    /// Every question takes this long, in milliseconds.
    pub slow: u64,
}

#[derive(Clone, Debug, Default)]
pub struct Stage {
    pub playlist: Vec<Item>,
    /// The item on, and its slide in the order it plays.
    pub on: Option<(usize, usize)>,
    /// The item with a slide on before that.
    pub before: Option<usize>,
    /// The playlist's item last pressed: stays when something is opened from the library.
    pub cued: Option<usize>,
    pub quirks: Quirks,
}

pub struct StandIn {
    pub port: u16,
    stage: Arc<Mutex<Stage>>,
    /// Goes up to close the connections there are.
    round: Arc<AtomicU64>,
    away: Arc<AtomicBool>,
    pub asked: Arc<Mutex<Vec<String>>>,
}

fn id(kind: &str, n: usize) -> String {
    format!("{kind}-{n:04}")
}

impl Stage {
    fn show(&mut self, item: usize, slide: usize) {
        if let Some((now, _)) = self.on && now != item {
            self.before = Some(now);
        }
        self.on = Some((item, slide));
    }

    fn slides(&self, item: usize) -> Vec<(usize, usize, &'static str, &'static str, &'static str)> {
        let Some(Item::Slides { groups, order, .. }) = self.playlist.get(item) else { return vec![] };
        let order: Vec<usize> = if order.is_empty() { (0..groups.len()).collect() } else { order.clone() };
        order.iter().flat_map(|g| groups[*g].1.iter().enumerate().map(move |(s, (label, words))| (*g, s, groups[*g].0, *label, *words))).collect()
    }

    fn presentation_id(&self, item: usize) -> Value {
        let Some(Item::Slides { name, .. }) = self.playlist.get(item) else { return Value::Null };
        json!({"uuid": id("presentation", item), "name": name, "index": 0})
    }

    fn slide_index(&self) -> Value {
        let on = self.on.map_or(Value::Null, |(item, slide)| json!({"index": slide, "presentation_id": self.presentation_id(item)}));
        if self.quirks.first_names { json!({"presentation": on, "announcements": null}) } else { json!({"presentation_index": on}) }
    }

    fn slide(&self) -> Value {
        let on = self.on.and_then(|(item, slide)| self.slides(item).get(slide).map(|s| (item, *s)));
        let Some((item, (group, slide, _, _, words))) = on else { return json!({"current": {"text": "", "notes": "", "uuid": ""}, "next": null}) };
        let uuid = if self.quirks.no_ids { "another-id".to_owned() } else { format!("slide-{item}-{group}-{slide}") };
        // Its lines are broken in another way here than in the presentation's own answer.
        json!({"current": {"text": words.replace('\n', "\r"), "notes": "", "uuid": uuid}, "next": {"text": "", "notes": "", "uuid": ""}})
    }

    fn presentation(&self, item: usize) -> Value {
        let Some(Item::Slides { name, library, groups, order, .. }) = self.playlist.get(item) else { return json!({}) };
        let ids = !self.quirks.no_ids;
        let list: Vec<Value> = groups.iter().enumerate().map(|(g, (name, slides))| {
            let slides: Vec<Value> = slides.iter().enumerate().map(|(s, (label, words))| {
                let mut slide = json!({"enabled": true, "notes": "", "text": words, "label": label, "color": null});
                if ids { slide["uuid"] = json!(format!("slide-{item}-{g}-{s}")); }
                slide
            }).collect();
            let mut group = json!({"name": name, "color": null, "slides": slides});
            if ids { group["uuid"] = json!(id("group", g)); }
            group
        }).collect();
        let mut value = json!({
            "id": self.presentation_id(item), "groups": list, "has_timeline": false, "destination": "presentation",
            "presentation_path": format!("/Users/someone/Documents/ProPresenter/Libraries/{library}/{name}.pro"),
        });
        if ids && !order.is_empty() {
            value["arrangements"] = json!([
                {"id": {"uuid": "arrangement-empty", "name": "Master", "index": 0}, "groups": []},
                {"id": {"uuid": "arrangement-service", "name": "Service", "index": 1}, "groups": order.iter().map(|g| id("group", *g)).collect::<Vec<_>>()},
            ]);
            value["current_arrangement"] = json!("arrangement-empty");
        }
        json!({"presentation": value})
    }

    fn name_of(&self, item: usize) -> &'static str {
        match &self.playlist[item] {
            Item::Header(name) | Item::Media(name) => name,
            Item::Slides { item, .. } => item,
        }
    }

    fn cued(&self) -> Value {
        let on = self.cued.map(|item| {
            let id = json!({"uuid": if self.quirks.no_ids { String::new() } else { id("item", item) }, "name": self.name_of(item), "index": item});
            if self.quirks.first_names {
                return id;
            }
            let mut on = json!({"playlist": {"uuid": "playlist-0001", "name": "This week", "index": 0}, "item": id});
            if !self.quirks.no_ids {
                let arranged = matches!(&self.playlist[item], Item::Slides { order, .. } if !order.is_empty());
                on["playlist_item"] = json!({"presentation_info": {"presentation_uuid": crate_id(item)}});
                if arranged { on["playlist_item"]["presentation_info"]["arrangement_uuid"] = json!("arrangement-service"); }
            }
            on
        });
        if self.quirks.first_names {
            // The item alone, without its playlist.
            return on.unwrap_or(json!({"uuid": "", "name": "", "index": 0}));
        }
        json!({"presentation": on, "announcements": null})
    }

    fn list(&self) -> Value {
        let items: Vec<Value> = (0..self.playlist.len()).map(|i| {
            let kind = match &self.playlist[i] { Item::Header(_) => "header", Item::Slides { .. } => "presentation", Item::Media(_) => "media" };
            let uuid = if kind == "header" || self.quirks.no_ids { String::new() } else { id("item", i) };
            let mut item = json!({"id": {"uuid": uuid, "name": self.name_of(i), "index": i}, "type": kind, "is_hidden": false, "is_pco": false});
            if kind == "presentation" && !self.quirks.no_ids { item["presentation_info"] = json!({"presentation_uuid": crate_id(i)}); }
            item
        }).collect();
        json!({"id": {"uuid": "playlist-0001", "name": "This week", "index": 0}, "items": items})
    }

    fn answer(&self, topic: &str) -> Option<Value> {
        let playlist = if self.quirks.first_names { "playlist/current" } else { "playlist/active" };
        Some(match topic {
            "presentation/slide_index" => self.slide_index(),
            "status/slide" => self.slide(),
            "presentation/active" => match (self.on, self.before) {
                (_, Some(before)) if self.quirks.behind => self.presentation(before),
                (Some((item, _)), _) => self.presentation(item),
                _ => json!({}),
            },
            "timer/system_time" if !self.quirks.no_clock => json!(1_766_600_000),
            "playlist/playlist-0001" => self.list(),
            "playlist/focused" => json!({"playlist": {"uuid": "playlist-0001", "name": "This week", "index": 0}, "item": null}),
            "groups" => json!([{"id": {"uuid": "g1", "name": "Chorus", "index": 0}, "color": null}, {"id": {"uuid": "g2", "name": "Blank", "index": 1}, "color": null}]),
            "libraries" => json!([{"uuid": "l1", "name": "Songs", "index": 0}, {"uuid": "l2", "name": "Talks", "index": 1}]),
            _ if topic == playlist => self.cued(),
            // By its own id.
            _ => {
                let item = (0..self.playlist.len()).find(|i| topic == format!("presentation/{}", crate_id(*i)))?;
                Some(self.presentation(item)).filter(|p| p["presentation"].is_object())?
            }
        })
    }
}

fn crate_id(item: usize) -> String {
    id("presentation", item)
}

impl StandIn {
    /// Port 0 takes any that is free.
    pub fn start(port: u16, stage: Stage) -> std::io::Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", port))?;
        let this = Self {
            port: listener.local_addr()?.port(),
            stage: Arc::new(Mutex::new(stage)),
            round: Arc::default(),
            away: Arc::default(),
            asked: Arc::default(),
        };
        let (stage, round, away, asked) = (this.stage.clone(), this.round.clone(), this.away.clone(), this.asked.clone());
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                if away.load(Ordering::SeqCst) {
                    continue;
                }
                let (stage, round, asked) = (stage.clone(), round.clone(), asked.clone());
                std::thread::spawn(move || {
                    let _ = serve(stream, &stage, &round, &asked);
                });
            }
        });
        Ok(this)
    }

    pub fn stage(&self) -> MutexGuard<'_, Stage> {
        self.stage.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Presses a slide of a playlist item, or a video of the playlist.
    pub fn press(&self, item: usize, slide: usize) {
        let mut stage = self.stage();
        if matches!(stage.playlist[item], Item::Slides { .. }) {
            stage.show(item, slide);
        }
        stage.cued = Some(item);
    }

    /// Opens a presentation from the library: the playlist keeps naming the last item pressed there.
    pub fn press_in_library(&self, item: usize, slide: usize) {
        self.stage().show(item, slide);
    }

    /// The next slide, going on to the next item after the last.
    pub fn next(&self) {
        let (item, slide) = {
            let stage = self.stage();
            let (item, slide) = stage.on.unwrap_or((0, 0));
            if stage.on.is_some() && slide + 1 < stage.slides(item).len() {
                (item, slide + 1)
            } else {
                let next = (item + usize::from(stage.on.is_some())..stage.playlist.len()).find(|i| !stage.slides(*i).is_empty());
                (next.unwrap_or(item), if next.is_some() { 0 } else { slide })
            }
        };
        self.press(item, slide);
    }

    /// Closes every connection, and answers no new one while away.
    pub fn away(&self, away: bool) {
        self.away.store(away, Ordering::SeqCst);
        self.round.fetch_add(1, Ordering::SeqCst);
    }

    /// What is on, in words.
    pub fn words(&self) -> String {
        let stage = self.stage();
        let Some((item, slide)) = stage.on else { return "nothing".into() };
        let slides = stage.slides(item);
        slides.get(slide).map_or_else(|| stage.name_of(item).to_owned(), |s| format!("{} - {} - slide {}", stage.name_of(item), s.2, slide + 1))
    }
}

fn serve(stream: TcpStream, stage: &Mutex<Stage>, round: &AtomicU64, asked: &Mutex<Vec<String>>) -> std::io::Result<()> {
    let started = round.load(Ordering::SeqCst);
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let mut parts = line.split_whitespace();
    let (method, path) = (parts.next().unwrap_or_default().to_owned(), parts.next().unwrap_or_default().to_owned());
    let mut length = 0;
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header)? == 0 || header.trim().is_empty() {
            break;
        }
        if let Some((name, value)) = header.split_once(':') && name.eq_ignore_ascii_case("content-length") {
            length = value.trim().parse().unwrap_or(0);
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    asked.lock().unwrap_or_else(|e| e.into_inner()).push(format!("{method} {path}"));
    let look = || stage.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if path == "/version" {
        let about = json!({"name": "Stand-in", "platform": "mac", "os_version": "27.2", "host_description": "ProPresenter 21.4 (stand-in)", "api_version": "v1"});
        return reply(stream, 200, &about.to_string());
    }
    let topic = path.trim_start_matches("/v1/");
    if topic != "status/updates" {
        std::thread::sleep(Duration::from_millis(look().quirks.slow));
        {
            let mut stage = stage.lock().unwrap_or_else(|e| e.into_inner());
            let refuse = match topic {
                "playlist/playlist-0001" => Some(&mut stage.quirks.busy),
                _ if topic.starts_with("presentation/presentation-") || topic == "presentation/active" => Some(&mut stage.quirks.unready),
                _ => None,
            };
            if let Some(left) = refuse && *left > 0 {
                *left -= 1;
                return reply(stream, 503, "Busy");
            }
        }
        return match look().answer(topic) {
            Some(value) => reply(stream, 200, &value.to_string()),
            None => reply(stream, 404, "Not found"),
        };
    }
    let topics: Vec<String> = serde_json::from_slice(&body).unwrap_or_default();
    let unknown: Vec<String> = topics.iter().filter(|t| look().answer(t).is_none()).map(|t| format!("/v1/{t}")).collect();
    if !unknown.is_empty() {
        return reply(stream, 400, &json!(unknown).to_string());
    }
    let mut stream = stream;
    write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nTransfer-Encoding: chunked\r\n\r\n")?;
    let mut sent: Vec<Option<Value>> = topics.iter().map(|t| look().answer(t)).collect();
    let mut clock = Instant::now();
    loop {
        std::thread::sleep(Duration::from_millis(5));
        if round.load(Ordering::SeqCst) != started {
            return Ok(());
        }
        let stage = look();
        for (topic, sent) in topics.iter().zip(&mut sent) {
            let value = stage.answer(topic);
            let ticked = topic == "timer/system_time" && clock.elapsed() >= Duration::from_secs(1);
            if value == *sent && !ticked {
                continue;
            }
            if ticked {
                clock = Instant::now();
            }
            sent.clone_from(&value);
            let text = format!("{}\r\n\r\n", json!({"url": format!("/v1/{topic}"), "data": value}));
            let bits: Vec<&[u8]> = if stage.quirks.bits { text.as_bytes().chunks(7).collect() } else { vec![text.as_bytes()] };
            for bit in bits {
                write!(stream, "{:x}\r\n", bit.len())?;
                stream.write_all(bit)?;
                write!(stream, "\r\n")?;
                stream.flush()?;
            }
        }
    }
}

fn reply(mut stream: TcpStream, status: u16, body: &str) -> std::io::Result<()> {
    write!(stream, "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len())
}

/// A small service: worship under one header, the talk under another, and a video.
pub fn service() -> Stage {
    let song = vec![
        ("Verse 1", vec![("", "First line\nsecond line"), ("", "Third line")]),
        ("Chorus", vec![("", "Sing it\nout loud")]),
        ("Verse 2", vec![("", "Another verse")]),
        ("Blank", vec![("", "")]),
    ];
    Stage {
        playlist: vec![
            Item::Header("Before the service"),
            Item::Slides { item: "Welcome loop", name: "Welcome loop", library: "Announcements", groups: vec![("", vec![("", "Welcome"), ("", "Coffee after")])], order: vec![] },
            Item::Media("Countdown.mp4"),
            Item::Header("Worship"),
            // Plays verse, chorus, verse 2, chorus, blank.
            Item::Slides { item: "Amazing Song", name: "Amazing Song", library: "Songs", groups: song.clone(), order: vec![0, 1, 2, 1, 3] },
            Item::Slides { item: "Second Song [Key of A]", name: "Second Song", library: "Songs", groups: song, order: vec![] },
            Item::Header("Message"),
            Item::Slides { item: "The talk", name: "The talk", library: "Talks", groups: vec![("", vec![("", "Point one"), ("LIGHTS UP", "Point two"), ("LIGHTS UP", "Point three")])], order: vec![] },
            Item::Header("Closing"),
            Item::Slides { item: "Last Song", name: "Last Song", library: "Songs", groups: vec![("Chorus 2", vec![("", "The end")])], order: vec![] },
        ],
        ..Default::default()
    }
}
