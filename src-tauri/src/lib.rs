//! The Mac app around the engine: window, menus, files and the commands the UI calls.
//! Lighting logic belongs in `engine/`, which keeps running whatever happens to the window.

mod commands;
mod document;
mod files;
mod guides;
mod handover;
mod help;
mod i18n;
#[cfg(target_os = "macos")]
mod keep_awake;
mod login;
mod menus;
mod panel_helper;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use houselights_engine::library::LibraryStore;
use houselights_engine::midi::MidiInput;
use houselights_engine::osc::OscServer;
use houselights_engine::panel::Panels;
use houselights_engine::propresenter::ProPresenterLink;
use houselights_engine::web::WebRemote;
use houselights_engine::store::{Autosave, Store};
use houselights_engine::{Engine, OutputSelection, OutputConfig};
use serde::Serialize;
use tauri::{App, AppHandle, Emitter, Manager, RunEvent, WindowEvent};

use document::Document;

/// For testing: use this serial port, and keep files in this folder.
const PORT_OVERRIDE: &str = "HOUSELIGHTS_PORT";
const FOLDER_OVERRIDE: &str = "HOUSELIGHTS_DATA";
/// For testing next to a running copy: another MIDI destination name.
const MIDI_OVERRIDE: &str = "HOUSELIGHTS_MIDI_NAME";

/// Files in the app's data folder, besides the ones [`Store`] looks after.
pub(crate) struct Folder(pub(crate) PathBuf);

impl Folder {
    fn output_file(&self) -> PathBuf {
        self.0.join("output.json")
    }
}

pub fn run() {
    #[cfg(target_os = "macos")]
    keep_awake::begin();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        // The window comes back at the size and place it was left at. Not hidden, though: closing only hides it.
        .plugin(
            tauri_plugin_window_state::Builder::new()
                .with_state_flags(tauri_plugin_window_state::StateFlags::all() - tauri_plugin_window_state::StateFlags::VISIBLE)
                .build(),
        )
        .invoke_handler(commands::handler())
        .setup(|app| start(app))
        .on_menu_event(|app, event| menus::handle(app, event.id().as_ref()))
        .on_window_event(|window, event| {
            // Closing the window only hides it. The lights carry on.
            // The help just closes.
            if window.label() == "main"
                && let WindowEvent::CloseRequested { api, .. } = event
            {
                api.prevent_close();
                menus::hide_window(window.app_handle());
            }
        })
        .build(tauri::generate_context!())
        .expect("could not start LightUsher")
        .run(|app, event| match event {
            // Clicking the Dock icon, or opening the app again, brings the window back.
            RunEvent::Reopen { .. } => menus::show_window(app),
            // Only our own quit command passes an exit code.
            RunEvent::ExitRequested { code: None, api, .. } => api.prevent_exit(),
            RunEvent::Exit => {
                app.state::<Autosave>().save_now();
                if let Some(helper) = app.try_state::<Arc<panel_helper::Helper>>() { helper.quit(); }
                houselights_engine::journal::note("LightUsher quit");
                houselights_engine::journal::flush(Duration::from_millis(300));
            }
            _ => {}
        });
}

fn override_for(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

fn start(app: &mut App) -> Result<(), Box<dyn std::error::Error>> {
    let (folder, logs) = match override_for(FOLDER_OVERRIDE) {
        Some(folder) => (PathBuf::from(&folder), PathBuf::from(folder).join("Logs")),
        None => (app.path().app_data_dir()?, app.path().home_dir()?.join("Library/Logs/HouseLights")),
    };
    // The service log, first, so it has everything from here on (see journal.rs).
    houselights_engine::journal::start(logs.clone());
    houselights_engine::journal::note(format!("LightUsher {} started", env!("CARGO_PKG_VERSION")));
    app.manage(commands::LogFolder(logs));
    app.manage(handover::Handover::new(&folder));
    houselights_engine::panel::use_panel_key(&folder)?;
    houselights_engine::hubs::use_folder(&folder);
    houselights_engine::hubs::find_wireless();
    let store = Store::new(folder.clone());
    let loaded = store.load();
    let folder = Folder(folder);
    let output = match override_for(PORT_OVERRIDE) {
        Some(path) => OutputConfig { primary: OutputSelection::Port { path }, mirror: None },
        None => std::fs::read_to_string(folder.output_file())
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default(),
    };

    let show = Arc::new(loaded.show);
    let engine = Arc::new(Engine::start_with_outputs(output, show.clone(), loaded.saved)?);
    let osc = OscServer::start(&engine)?;
    let midi_name = override_for(MIDI_OVERRIDE).unwrap_or_else(|| houselights_engine::midi::DESTINATION.into());
    app.manage(MidiInput::start(&engine, osc.recorder(), midi_name)?);
    let link = ProPresenterLink::start(&engine, osc.recorder())?;
    let followed = link.clone();
    houselights_engine::web::set_pro_presenter(move || followed.words());
    app.manage(link);
    houselights_engine::clock::start(&engine, osc.recorder())?;
    app.manage(WebRemote::start(&engine, osc.recorder())?);
    houselights_engine::whereis::start(&engine);
    // A second copy for testing leaves the Mac's helper to the first one.
    if override_for(FOLDER_OVERRIDE).is_none() {
        let helper = Arc::new(panel_helper::Helper::new(&app.path().home_dir()?, &folder.0));
        helper.watch(&engine)?;
        app.manage(helper);
    }
    app.manage(Panels::start(&engine, osc.recorder())?);
    app.manage(osc);
    app.manage(Autosave::start(store, &engine, show)?);
    app.manage(Document::new(engine.clone(), loaded.notice));
    // Check the lights: somebody with a phone says what a light is. The window hears it at once.
    let handle = app.handle().clone();
    houselights_engine::web::on_describe(move |light, told| {
        handle.state::<Document>().describe(light, told.clone())?;
        let _ = handle.emit("described", (light, told));
        Ok(())
    });
    app.manage(files::ShowFiles::load(&folder.0));
    app.manage(engine);
    app.manage(LibraryStore::new(&folder.0));
    app.manage(commands::SongListening::default());
    app.manage(commands::FollowingBand::default());
    app.manage(commands::InputMeter::default());
    let languages = i18n::Languages::load(&folder.0);
    houselights_engine::web::set_phone_texts(languages.for_phone());
    app.manage(languages);
    app.manage(folder);
    menus::build(app)?;

    // The first time, open over most of the screen; after that the window-state plugin brings back the last size.
    let remembered = app.path().app_config_dir().map(|d| d.join(tauri_plugin_window_state::DEFAULT_FILENAME).exists());
    if !remembered.unwrap_or(true)
        && let Some(window) = app.get_webview_window("main")
    {
        let _ = open_large(&window);
    }
    #[cfg(target_os = "macos")]
    if let Some(window) = app.get_webview_window("main") {
        watch_view(&window);
    }
    let handle = app.handle().clone();
    std::thread::Builder::new().name("library".into()).spawn(move || keep_library_fresh(&handle))?;
    let screen = app.handle().clone();
    std::thread::Builder::new().name("screen".into()).spawn(move || update_screen(&screen))?;
    let handle = app.handle().clone();
    std::thread::Builder::new().name("quit-on-signal".into()).spawn(move || quit_on_signal(&handle))?;
    Ok(())
}

/// Nine tenths of the screen the window is on (less the menu bar and Dock), at most 1600 x 1000, centred.
fn open_large(window: &tauri::WebviewWindow) -> tauri::Result<()> {
    let Some(monitor) = window.current_monitor()?.or(window.primary_monitor()?) else { return Ok(()) };
    let (area, scale) = (monitor.work_area(), monitor.scale_factor());
    let (width, height) = (f64::from(area.size.width) / scale, f64::from(area.size.height) / scale);
    window.set_size(tauri::LogicalSize::new((width * 0.9).clamp(900.0, 1600.0), (height * 0.9).clamp(600.0, 1000.0)))?;
    window.center()
}

static ASKED_TO_QUIT: AtomicBool = AtomicBool::new(false);

extern "C" fn asked_to_quit(_: libc::c_int) {
    ASKED_TO_QUIT.store(true, Ordering::SeqCst);
}

/// `kill` (SIGTERM) closes LightUsher properly, saving on the way out and without the "Quit?"
/// question, so that `scripts/install.sh` can update it. The lights hold their last look meanwhile.
fn quit_on_signal(app: &AppHandle) {
    // SAFETY: the handler only stores to an atomic, which is allowed in a signal handler.
    unsafe { libc::signal(libc::SIGTERM, asked_to_quit as *const () as libc::sighandler_t) };
    while !ASKED_TO_QUIT.load(Ordering::SeqCst) {
        std::thread::sleep(Duration::from_millis(200));
    }
    // Saves on the way out, see `RunEvent::Exit`.
    app.exit(0);
    // An open menu (the one in the menu bar) keeps the app from ending until somebody closes it (found 26 Dec).
    std::thread::sleep(Duration::from_secs(4));
    app.state::<Autosave>().save_now();
    if let Some(helper) = app.try_state::<Arc<panel_helper::Helper>>() { helper.quit(); }
    std::process::exit(0);
}

/// Fetches a new fixture library about once a week. Without internet it simply tries again later.
fn keep_library_fresh(app: &AppHandle) {
    let library = app.state::<LibraryStore>();
    // Not while everything is starting up.
    std::thread::sleep(Duration::from_secs(60));
    loop {
        if library.is_due() && library.update().is_ok() {
            let _ = app.emit("library", ());
        }
        std::thread::sleep(Duration::from_secs(60 * 60));
    }
}

/// Whether any of the window can be seen: not while it is closed, minimised, on another Space, or covered by another
/// app such as ProPresenter.
static IN_VIEW: AtomicBool = AtomicBool::new(true);

/// macOS says when that changes. Asking for it 20 times a second would wake the main thread as often.
#[cfg(target_os = "macos")]
fn watch_view(window: &tauri::WebviewWindow) {
    use objc2_app_kit::{NSWindow, NSWindowDidChangeOcclusionStateNotification, NSWindowOcclusionState};
    use objc2_foundation::{NSNotification, NSNotificationCenter};

    let Ok(pointer) = window.ns_window() else { return };
    // SAFETY: called on the main thread; the main window lives as long as the app (closing only hides it).
    let Some(window) = (unsafe { objc2::rc::Retained::retain(pointer.cast::<NSWindow>()) }) else { return };
    let watched = window.clone();
    let block = block2::RcBlock::new(move |_: std::ptr::NonNull<NSNotification>| {
        IN_VIEW.store(watched.occlusionState().contains(NSWindowOcclusionState::Visible), Ordering::Relaxed);
    });
    // SAFETY: the object is the window, whose notices come on the main thread; the observer is kept for the life of
    // the app.
    let observer = unsafe {
        NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
            Some(NSWindowDidChangeOcclusionStateNotification),
            Some(&window),
            None,
            &block,
        )
    };
    std::mem::forget(observer);
}

/// One of the things the window is told, and what it was told last.
struct Feed {
    event: &'static str,
    last: String,
    at: Option<Instant>,
}

impl Feed {
    fn new(event: &'static str) -> Self {
        Self { event, last: String::new(), at: None }
    }

    /// Tells it at once when it is something new. Else, and while nobody can see the window, once a second: a page
    /// that missed one catches up. So a look that stands still costs next to nothing, which counts on a small Mac with
    /// ProPresenter beside it.
    fn tell(&mut self, app: &AppHandle, now: &impl Serialize) {
        self.tell_if(app, now, now);
    }

    /// The same for something with parts that alone are nothing new: `mark` is without them.
    fn tell_if(&mut self, app: &AppHandle, mark: &impl Serialize, now: &impl Serialize) {
        let due = self.at.is_none_or(|at| at.elapsed() >= Duration::from_secs(1));
        if !due && !IN_VIEW.load(Ordering::Relaxed) {
            return;
        }
        let Ok(mark) = serde_json::to_string(mark) else { return };
        if !due && mark == self.last {
            return;
        }
        let _ = app.emit(self.event, now);
        self.last = mark;
        self.at = Some(Instant::now());
    }
}

/// Tells the window what it displays.
fn update_screen(app: &AppHandle) {
    let mut tick = 0u32;
    let mut last_title = String::new();
    let (mut last_warning, mut last_waiting) = (String::new(), 0);
    let (mut live, mut channels, mut news) = (Feed::new("live"), Feed::new("channels"), Feed::new("status"));
    let mut aside = Feed::new("offStage");
    loop {
        tick = tick.wrapping_add(1);
        std::thread::sleep(Duration::from_millis(50));
        let engine = app.state::<Arc<Engine>>();
        // Panic from a phone, a panel or the menu bar.
        // It does not begin while Panic is on.
        if engine.live().panic && engine.practising() {
            engine.panic_ends_practice();
        }
        let desk = engine.desk();
        let now = desk.live();
        live.tell(app, &*now);
        aside.tell(app, &desk.off_stage_view());
        // Ten times a second: nobody reads numbers that change faster, and painting 512 of them is dear.
        if tick.is_multiple_of(2) && commands::SHOWING_CHANNELS.load(Ordering::Relaxed) {
            channels.tell(app, &now.frames);
        }
        if tick.is_multiple_of(if IN_VIEW.load(Ordering::Relaxed) { 5 } else { 20 }) {
            let status = commands::status_of(app);
            status.tell_phones();
            // The window's title names the show's file, and says when it has unsaved changes.
            let key = if status.file_edited() { "window.titleEdited" } else { "window.title" };
            let title = app.state::<i18n::Languages>().tf(key, &[("name", status.file_name())]);
            if title != last_title {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.set_title(&title);
                }
                last_title = title;
            }
            // Beside the icon in the menu bar, which can be seen when ProPresenter covers the window.
            let lost = app.state::<Arc<Engine>>().lights_lost();
            // A phone's message waits here: how many, never the words. They may name a child, and others see this screen.
            let waiting = status.messages_here();
            let warning = match (lost, waiting) {
                (true, _) => format!("\u{26A0}\u{FE0E} {}", app.state::<i18n::Languages>().t("header.lightsLost")),
                // What the check before a service found.
                (false, 0) => match commands::TO_LOOK_AT.load(Ordering::Relaxed) {
                    0 => String::new(),
                    n => format!("\u{26A0}\u{FE0E} {n}"),
                },
                (false, n) => format!("\u{2709}\u{FE0E} {n}"),
            };
            if warning != last_warning {
                menus::beside_icon(app, &warning);
                last_warning = warning;
            }
            if IN_VIEW.load(Ordering::Relaxed) {
                houselights_engine::messages::shown_here();
            }
            // The Dock icon jumps once when another app is in front.
            if waiting > last_waiting {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.request_user_attention(Some(tauri::UserAttentionType::Informational));
                }
            }
            last_waiting = waiting;
            news.tell_if(app, &status.clone().without_counters(), &status);
        }
    }
}

