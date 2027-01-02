//! Everything the UI can ask for. Commands that change the show return the new one.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use houselights_engine::midi::{MidiInput, MidiState};
use houselights_engine::osc::{LogEntry, OscServer, OscState};
use houselights_engine::panel::{PanelInfo, Panels};
use houselights_engine::propresenter::{Names, Plan, ProPresenterLink, ProPresenterState};
use houselights_engine::web::{WebRemote, WebState};
use houselights_engine::ports::{self, Port};
use houselights_engine::profile::{Profile, VIRTUAL_DIMMER, generic_profiles};
use houselights_engine::show::{Action, Part, Preset, Scene, Show, Values};
use houselights_engine::store::{Autosave, Store, write};
use houselights_engine::library::{Index, LibraryStore};
use houselights_engine::{Engine, OutputSelection, NetworkSelection, Status, import, lightkey_project, ofl};
use serde::{Deserialize, Serialize};
use tauri::ipc::Invoke;
use tauri::{AppHandle, Emitter, Manager, State, Wry};
use tauri_plugin_dialog::{DialogExt, FileDialogBuilder, FilePath, MessageDialogButtons, MessageDialogKind, MessageDialogResult};

use crate::Folder;
use crate::handover::{Handover, Note};
use crate::i18n::Languages;
use crate::files::{FileInfo, ShowFiles};
use crate::document::Document;

type Shown = Result<Arc<Show>, String>;

pub fn handler() -> impl Fn(Invoke) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        start,
        languages,
        save_show,
        undo,
        redo,
        record_scene,
        record_preset,
        record_into,
        scenes_using,
        new_show,
        open_example,
        open_show,
        save_show_file,
        save_show_as,
        open_recent,
        earlier_versions,
        go_back_to,
        open_cue_sheet,
        keep_changes,
        leave_device,
        check_update,
        install_update,
        replace_show,
        import_fixtures,
        library,
        update_library,
        library_profile,
        read_import,
        perform,
        practise,
        open_service_log,
        past_days,
        leave_note,
        save_report,
        pro_presenter_names,
        pro_presenter_plan,
        clock_skip,
        only_by_hand,
        set_values,
        set_color,
        test_channel,
        clear_tests,
        check_lights,
        editing_locked,
        ready_notice,
        retype,
        off_stage,
        preview,
        walk_cues,
        first_scenes,
        show_channels,
        list_ports,
        select_output,
        select_mirror,
        osc_log,
        panel_wifi,
        panel_wifi_saved,
        panel_wifi_same,
        panel_wifi_forget,
        panel_wifi_over_wifi,
        song_listen,
        song_listen_link,
        song_inputs,
        song_listen_start,
        song_listen_progress,
        song_listen_stop,
        song_listen_cancel,
        follow_start,
        meter_start,
        meter_level,
        service_check,
        meter_stop,
        follow_stop,
        follow_state,
        song_make,
        update_panel,
        panel_about,
        panel_lock_pin,
        panel_find,
        panel_message,
        panel_message_clear,
        message_seen_here,
        rooms_set,
        rooms_pair,
        rooms_describe,
        rooms_forget,
        rooms_times,
        rooms_place,
        find_town,
        rooms_skip,
        hub_wifi,
        hub_wifi_same,
        hub_name,
        hub_main,
        hub_take_place,
        hub_forget,
        hub_join,
        hub_update,
        hub_install,
        ha_connect,
        ha_disconnect,
        ha_lights,
        ha_add,
        ha_copy_code,
        open_help,
        choose_language,
        mac_settings,
        set_mac_settings,
        panel_room,
        panels_new_pin,
        install_panel,
        clear_osc_log,
    ]
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Start {
    show: Arc<Show>,
    generic_profiles: Vec<Profile>,
    virtual_dimmer: &'static str,
    notice: Option<String>,
    status: AppStatus,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppStatus {
    output: Status,
    practising: bool,
    /// The example service is open, not a church's own show.
    example: bool,
    osc: OscState,
    /// What changed the lights last without a press on this Mac.
    last_change: Option<LogEntry>,
    midi: MidiState,
    pro_presenter: ProPresenterState,
    clock: houselights_engine::clock::ClockState,
    web: WebState,
    panels: Vec<PanelInfo>,
    wifi_panels: Vec<houselights_engine::web::WifiPanel>,
    /// The panel program version LightUsher carries for updates over Wi-Fi.
    panel_program: u32,
    /// Boards on USB that look like panels but have no panel program, and program installs over USB.
    blank_boards: Vec<houselights_engine::panel::BlankBoard>,
    wifi_boards: Vec<houselights_engine::panel::WifiBoard>,
    installs: std::collections::HashMap<String, houselights_engine::panel::InstallState>,
    file: FileInfo,
    save_error: Option<String>,
    /// Messages on touch panels, and whether somebody has seen them.
    messages: Vec<houselights_engine::messages::PanelMessage>,
    /// From one volunteer to the next.
    handover: Option<Note>,
    /// Messages from phones to whoever sits here, until **Seen** is pressed.
    here: Vec<houselights_engine::messages::PanelMessage>,
    /// The building's ordinary lights and the hubs that reach them.
    building: houselights_engine::hubs::Building,
}

impl AppStatus {
    pub fn file_name(&self) -> &str {
        &self.file.name
    }

    /// The panels that answer now and can show a message, for the phones that may send one.
    pub fn tell_phones(&self) {
        use houselights_engine::messages::{set_in_reach, MAC, MESSAGE_PROGRAM};
        let usb = self.panels.iter().map(|p| (&p.id, &p.name, &p.version, &p.kind));
        let wifi = self.wifi_panels.iter().filter(|p| p.seconds < 5).map(|p| (&p.id, &p.name, &p.version, &p.address));
        let mut found: Vec<(String, String)> = vec![];
        for (id, name, version, unnamed) in usb.chain(wifi) {
            if !id.is_empty() && version.parse::<u32>().is_ok_and(|v| v >= MESSAGE_PROGRAM) && !found.iter().any(|(known, _)| known == id) {
                found.push((id.clone(), if name.is_empty() { unnamed } else { name }.clone()));
            }
        }
        found.sort_by_key(|(id, name)| (name.to_lowercase(), id.clone()));
        // Phones call it "The Mac" in their own language.
        found.insert(0, (MAC.into(), String::new()));
        set_in_reach(found);
    }

    pub fn messages_here(&self) -> usize {
        self.here.len()
    }

    pub fn file_edited(&self) -> bool {
        self.file.edited
    }

    /// Without what counts on by itself: to tell whether something happened.
    pub fn without_counters(mut self) -> Self {
        self.output = self.output.without_counters();
        for panel in &mut self.wifi_panels {
            // Whether a panel still asks does count.
            panel.seconds = panel.seconds.min(5) / 5;
        }
        self
    }
}

/// Monitor is open: the window needs every channel's level too.
pub static SHOWING_CHANNELS: AtomicBool = AtomicBool::new(false);

#[tauri::command]
fn show_channels(on: bool) {
    SHOWING_CHANNELS.store(on, Ordering::Relaxed);
}

pub fn status_of(app: &AppHandle) -> AppStatus {
    use houselights_engine::messages;
    let (here, messages): (Vec<_>, Vec<_>) = messages::list().into_iter().partition(|m| m.panel == messages::MAC);
    AppStatus {
        output: app.state::<Arc<Engine>>().status(),
        practising: app.state::<Arc<Engine>>().practising(),
        example: app.state::<Arc<Engine>>().show().is_example(),
        osc: app.state::<OscServer>().state(),
        last_change: app.state::<OscServer>().last_change(),
        midi: app.state::<MidiInput>().state(),
        pro_presenter: app.state::<ProPresenterLink>().state(&app.state::<Arc<Engine>>().show()),
        clock: houselights_engine::clock::state(&app.state::<Arc<Engine>>().show()),
        web: app.state::<WebRemote>().state(),
        panels: app.state::<Panels>().connected(),
        wifi_panels: app.state::<WebRemote>().wifi_panels(),
        panel_program: houselights_engine::panel::PANEL_PROGRAM,
        blank_boards: app.state::<Panels>().blank_boards(),
        wifi_boards: app.state::<Panels>().wifi_boards(),
        installs: app.state::<Panels>().installs(),
        file: app.state::<ShowFiles>().info(&app.state::<Document>().show()),
        save_error: app.state::<Autosave>().error(),
        messages,
        handover: app.state::<Handover>().note(),
        here: here.into_iter().filter(|m| !m.state.read()).collect(),
        building: houselights_engine::hubs::building(),
    }
}

#[tauri::command]
fn start(app: AppHandle, document: State<Document>) -> Start {
    Start {
        show: document.show(),
        generic_profiles: generic_profiles(),
        virtual_dimmer: VIRTUAL_DIMMER,
        notice: document.take_notice(),
        status: status_of(&app),
    }
}

/// Every language pack, checked, and the one this Mac uses (LightUsher › Settings…).
#[tauri::command]
fn languages(languages: State<Languages>) -> serde_json::Value {
    languages.for_window()
}

#[tauri::command]
fn choose_language(app: AppHandle, id: String) {
    crate::menus::choose_language(&app, &id);
}

/// What LightUsher does on this Mac, whatever show is open (LightUsher › Settings…).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MacSettings {
    on_quit: crate::menus::OnQuit,
    /// None where macOS cannot do that.
    at_login: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MacSettingsChange {
    on_quit: Option<crate::menus::OnQuit>,
    at_login: Option<bool>,
}

#[tauri::command]
fn mac_settings() -> MacSettings {
    MacSettings { on_quit: crate::menus::OnQuit::saved(), at_login: crate::login::state().map(|state| state == crate::login::Login::On) }
}

#[tauri::command]
fn set_mac_settings(app: AppHandle, to: MacSettingsChange) -> Result<MacSettings, String> {
    if let Some(choice) = to.on_quit {
        choice.save();
    }
    if let Some(on) = to.at_login {
        crate::menus::open_at_login(&app, on)?;
    }
    Ok(mac_settings())
}

/// Words for the Mac's own dialogs, in the chosen language.
fn words(app: &AppHandle, key: &str) -> String {
    app.state::<Languages>().t(key)
}

#[tauri::command]
fn save_show(document: State<Document>, show: Show) -> Shown {
    document.replace(show)
}

/// The show after Undo or Redo, and what that changed. `None`: there was nothing to undo or redo.
type Travelled = Result<(Arc<Show>, Option<houselights_engine::versions::Changes>), String>;

#[tauri::command]
fn undo(document: State<Document>) -> Travelled {
    document.undo()
}

#[tauri::command]
fn redo(document: State<Document>) -> Travelled {
    document.redo()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Recording {
    /// Existing scene to overwrite, or a new id.
    id: String,
    name: String,
    color: String,
    fade: f32,
    fade_out: Option<f32>,
    solo: bool,
    fixtures: Vec<String>,
}

/// Stores how the given fixtures look right now, on stage or in the look that is being prepared off it (`aside`, see the
/// engine's offstage.rs: which of them the person was looking at). A scene built from presets keeps them, and
/// stores only where it differs from them.
#[tauri::command]
fn record_scene(engine: State<Arc<Engine>>, document: State<Document>, recording: Recording, aside: u64) -> Shown {
    let mut look = engine.desk().look_to_record(aside)?;
    look.retain(|fixture, _| recording.fixtures.contains(fixture));
    if look.is_empty() {
        return Err("Set some lights first, then record them as a scene".into());
    }
    let show = document.show();
    let presets = show.scenes.iter().find(|s| s.id == recording.id).map(|s| s.presets.clone()).unwrap_or_default();
    let look = show.beyond(&presets, look);
    let Recording { id, name, color, fade, fade_out, solo, .. } = recording;
    let scene = Scene {
        effects: show.scenes.iter().find(|s| s.id == id).map(|s| s.effects.clone()).unwrap_or_default(),
        id, name, color, fade, fade_out, solo, presets, look,
    };
    document.edit(|show| match show.scenes.iter_mut().find(|s| s.id == scene.id) {
        Some(existing) => *existing = scene,
        None => show.scenes.push(scene),
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PresetRecording {
    /// Existing preset to overwrite, or a new id.
    id: String,
    name: String,
    color: String,
    fixtures: Vec<String>,
    parts: Vec<Part>,
}

#[derive(Deserialize)]
struct SeveralScenes {
    scenes: Vec<String>,
    fixtures: Vec<String>,
    parts: Vec<Part>,
}

/// Puts the chosen kinds of channel of the given fixtures, as they are right now, into several scenes at once. Also says
/// how many of them changed.
#[tauri::command]
fn record_into(engine: State<Arc<Engine>>, document: State<Document>, recording: SeveralScenes, aside: u64) -> Result<(Arc<Show>, usize), String> {
    let mut look = engine.desk().look_to_record(aside)?;
    look.retain(|fixture, _| recording.fixtures.contains(fixture));
    let mut changed = 0;
    let show = document.edit(|show| changed = show.put_into(&recording.scenes, &look, &recording.parts))?;
    Ok((show, changed))
}

/// The scenes that have one of these lights on, with what it shows there.
#[tauri::command]
fn scenes_using(document: State<Document>, fixtures: Vec<String>) -> Vec<houselights_engine::into::InScene> {
    document.show().scenes_using(&fixtures)
}

/// Stores the chosen kinds of channel of the given fixtures, as they are right now.
#[tauri::command]
fn record_preset(engine: State<Arc<Engine>>, document: State<Document>, recording: PresetRecording, aside: u64) -> Shown {
    let mut look = engine.desk().look_to_record(aside)?;
    look.retain(|fixture, _| recording.fixtures.contains(fixture));
    if look.is_empty() {
        return Err("Set some lights first, then save them as a preset".into());
    }
    let look = document.show().only(look, &recording.parts);
    if look.is_empty() {
        return Err("These lights have none of the chosen kinds of channel".into());
    }
    let PresetRecording { id, name, color, .. } = recording;
    let preset = Preset { id, name, color, look };
    document.edit(|show| match show.presets.iter_mut().find(|p| p.id == preset.id) {
        Some(existing) => *existing = preset,
        None => show.presets.push(preset),
    })
}

fn file_dialog(app: &AppHandle) -> FileDialogBuilder<Wry> {
    let dialog = app.dialog().file();
    // Tests start in their own folder. Otherwise macOS opens the last one used.
    match crate::override_for(crate::FOLDER_OVERRIDE) {
        Some(folder) => dialog.set_directory(folder),
        None => dialog,
    }
}

fn json_dialog(app: &AppHandle) -> FileDialogBuilder<Wry> {
    file_dialog(app).add_filter("JSON", &["json"])
}

fn read(file: FilePath) -> Result<String, String> {
    let path = file.into_path().map_err(|e| e.to_string())?;
    std::fs::read_to_string(&path).map_err(|e| format!("Could not read {}: {e}", path.display()))
}

/// Keeps a dated copy of the current show before another one takes its place.
fn back_up(folder: &Folder, document: &Document) -> Result<(), String> {
    let store = Store::new(folder.0.clone());
    store.back_up(&document.show()).map_err(|e| format!("Could not back up the current show: {e}"))
}

#[tauri::command]
fn new_show(app: AppHandle, document: State<Document>, folder: State<Folder>, files: State<ShowFiles>) -> Shown {
    back_up(&folder, &document)?;
    let show = document.open(Show::default())?;
    files.forget(show.clone());
    crate::menus::refresh_recent(&app);
    Ok(show)
}

/// The example, to look around in. Without a file of its own, so Save asks where to put it.

#[tauri::command]
fn open_example(app: AppHandle, document: State<Document>, folder: State<Folder>, files: State<ShowFiles>) -> Shown {
    let example = Show::parse(houselights_engine::example::EXAMPLE)?;
    back_up(&folder, &document)?;
    let show = document.open(example)?;
    files.forget(show.clone());
    crate::menus::refresh_recent(&app);
    Ok(show)
}

// File dialogs block, so these commands are async to stay off the main thread.
#[tauri::command]
async fn open_show(app: AppHandle) -> Result<Option<Arc<Show>>, String> {
    let Some(file) = json_dialog(&app).set_title(words(&app, "dialog.openShow")).blocking_pick_file() else { return Ok(None) };
    let path = file.into_path().map_err(|e| e.to_string())?;
    open_path(&app, &path).map(Some)
}

#[tauri::command]
async fn open_recent(app: AppHandle, path: String) -> Shown {
    let path = std::path::PathBuf::from(path);
    let opened = open_path(&app, &path);
    if opened.is_err() {
        app.state::<ShowFiles>().drop_recent(&path);
        crate::menus::refresh_recent(&app);
    }
    opened
}

fn open_path(app: &AppHandle, path: &std::path::Path) -> Shown {
    let text = std::fs::read_to_string(path).map_err(|e| format!("Could not open {}: {e}", path.display()))?;
    // Any JSON would otherwise open as an empty show.
    Show::looks_like_show(&text)?;
    let show = Show::parse(&text)?;
    let document = app.state::<Document>();
    back_up(&app.state::<Folder>(), &document)?;
    let as_saved = Arc::new(show.clone());
    let (show, note) = document.open_noting(show)?;
    // When opening had to change the show (an easy PIN), the file still holds the old one: it shows as edited.
    app.state::<ShowFiles>().belongs_to(path, if note.is_some() { as_saved } else { show.clone() });
    crate::menus::refresh_recent(app);
    if let Some(note) = note {
        let _ = app.emit("notice", note);
    }
    Ok(show)
}

/// Saves into the show's own file, or asks for one when it has none. False when cancelled.
#[tauri::command]
async fn save_show_file(app: AppHandle) -> Result<bool, String> {
    match app.state::<ShowFiles>().path() {
        Some(path) => write_show(&app, &path),
        None => save_as(&app),
    }
}

#[tauri::command]
async fn save_show_as(app: AppHandle) -> Result<bool, String> {
    save_as(&app)
}

fn save_as(app: &AppHandle) -> Result<bool, String> {
    let show = app.state::<Document>().show();
    let current = app.state::<ShowFiles>().path();
    let name = match &current {
        Some(path) => format!("{}.json", crate::files::name_of(path)),
        None => format!("{}.json", show.name.replace(['/', ':'], "-")),
    };
    let mut dialog = json_dialog(app).set_title(words(app, "dialog.saveShowAs")).set_file_name(name);
    if let Some(folder) = current.as_deref().and_then(|p| p.parent()) {
        dialog = dialog.set_directory(folder);
    }
    let Some(file) = dialog.blocking_save_file() else { return Ok(false) };
    let path = file.into_path().map_err(|e| e.to_string())?;
    write_show(app, &path)
}

fn write_show(app: &AppHandle, path: &std::path::Path) -> Result<bool, String> {
    let show = app.state::<Document>().show();
    write(path, &show.to_json()).map_err(|e| format!("Could not save {}: {e}", path.display()))?;
    app.state::<ShowFiles>().belongs_to(path, show);
    crate::menus::refresh_recent(app);
    Ok(true)
}

/// Before another show takes this one's place: offers to save changes. False means stay.
#[tauri::command]
async fn keep_changes(app: AppHandle) -> Result<bool, String> {
    let info = app.state::<ShowFiles>().info(&app.state::<Document>().show());
    if !info.edited {
        return Ok(true);
    }
    let languages = app.state::<Languages>();
    let (save, dont_save) = (languages.t("dialog.save"), languages.t("dialog.dontSave"));
    let answer = app
        .dialog()
        .message(languages.t("dialog.saveChangesText"))
        .title(languages.tf("dialog.saveChangesTitle", &[("name", &info.name)]))
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::YesNoCancelCustom(save.clone(), dont_save.clone(), languages.t("dialog.cancel")))
        .blocking_show_with_result();
    // The buttons' words are compared in the language they were shown in.
    match answer {
        MessageDialogResult::Yes => save_show_file(app).await,
        MessageDialogResult::Custom(label) if label == save => save_show_file(app).await,
        MessageDialogResult::No => Ok(true),
        MessageDialogResult::Custom(label) if label == dont_save => Ok(true),
        _ => Ok(false),
    }
}

/// A newer LightUsher, if the update folder has one. The updater checks its signature before installing it.
#[derive(Serialize)]
pub struct UpdateInfo {
    version: String,
    notes: String,
}

#[tauri::command]
async fn check_update(app: AppHandle) -> Result<Option<UpdateInfo>, String> {
    use tauri_plugin_updater::UpdaterExt;
    let update = app.updater().map_err(|e| e.to_string())?.check().await.map_err(|e| e.to_string())?;
    Ok(update.map(|u| UpdateInfo { version: u.version.clone(), notes: u.body.clone().unwrap_or_default() }))
}

/// Only when someone presses Install: downloads the update, checks its signature, saves the show, puts the new app in
/// place and restarts LightUsher. Never by itself, so never in the middle of a service.
#[tauri::command]
async fn install_update(app: AppHandle) -> Result<(), String> {
    use tauri_plugin_updater::UpdaterExt;
    let update = app.updater().map_err(|e| e.to_string())?.check().await.map_err(|e| e.to_string())?;
    let Some(update) = update else { return Err("There is no newer version now".into()) };
    app.state::<Autosave>().save_now_checked()?;
    update.download_and_install(|_, _| {}, || {}).await.map_err(|e| format!("The update did not install: {e}"))?;
    app.state::<Autosave>().save_now_checked()?;
    app.restart()
}

/// Asks before the Devices screen puts aside a device design that has not been saved. The web view has no confirm().
#[tauri::command]
async fn leave_device(app: AppHandle, name: String) -> bool {
    let languages = app.state::<Languages>();
    let leave = languages.t("dialog.leaveUnsaved");
    let answer = app
        .dialog()
        .message(languages.t("dialog.leaveText"))
        .title(languages.tf("dialog.leaveTitle", &[("name", &name)]))
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::OkCancelCustom(leave.clone(), languages.t("dialog.cancel")))
        .blocking_show_with_result();
    matches!(answer, MessageDialogResult::Ok) || matches!(answer, MessageDialogResult::Custom(ref l) if *l == leave)
}

/// Puts a show made in the window (from a Lightkey project) in place of the current one.
#[tauri::command]
fn replace_show(app: AppHandle, document: State<Document>, folder: State<Folder>, files: State<ShowFiles>, show: Show) -> Shown {
    back_up(&folder, &document)?;
    let show = document.open(show)?;
    // A new show, not yet in a file of its own.
    files.forget(Arc::new(Show::default()));
    crate::menus::refresh_recent(&app);
    Ok(show)
}


/// Earlier versions of the show, newest first, with what differs from now (File > Earlier Versions…).
#[tauri::command]
async fn earlier_versions(app: AppHandle) -> Vec<houselights_engine::versions::Version> {
    let store = Store::new(app.state::<Folder>().0.clone());
    houselights_engine::versions::list(&store.backups(), &app.state::<Document>().show(), app.state::<ShowFiles>().path().as_deref())
}

/// Puts one of them back. The show as it is now is kept as a version too. A copy of another show opens as a show of
/// its own, with no file yet, so that Save cannot write it over this one's.
#[tauri::command]
async fn go_back_to(app: AppHandle, file: String) -> Shown {
    let (document, folder) = (app.state::<Document>(), app.state::<Folder>());
    let copy = houselights_engine::versions::read(&Store::new(folder.0.clone()).backups(), &file)?;
    back_up(&folder, &document)?;
    houselights_engine::journal::note(format!("Earlier version: {file}"));
    if copy.is_of(&document.show(), app.state::<ShowFiles>().path().as_deref()) {
        return document.go_back(copy.show);
    }
    let mut show = copy.show;
    show.web = document.show().web.clone();
    let show = document.open(show)?;
    app.state::<ShowFiles>().forget(Arc::new(Show::default()));
    crate::menus::refresh_recent(&app);
    Ok(show)
}

/// Imports Open Fixture Library files. Importing one again updates it.
#[tauri::command]
async fn import_fixtures(app: AppHandle) -> Result<Option<Arc<Show>>, String> {
    let title = words(&app, "dialog.importFixtures");
    let Some(files) = json_dialog(&app).set_title(title).blocking_pick_files() else { return Ok(None) };
    let mut imported = vec![];
    for file in files {
        let name = file.to_string();
        let name = name.rsplit('/').next().unwrap_or_default().to_string();
        imported.extend(ofl::import(&read(file)?).map_err(|e| format!("{name}: {e}"))?);
    }
    app.state::<Document>()
        .edit(|show| {
            show.profiles.retain(|p| imported.iter().all(|new| new.id != p.id));
            show.profiles.extend(imported);
        })
        .map(Some)
}

/// The Open Fixture Library, for searching.
#[tauri::command]
async fn library(app: AppHandle) -> Result<Index, String> {
    Ok(app.state::<LibraryStore>().get()?.index())
}

/// Downloads the latest one.
#[tauri::command]
async fn update_library(app: AppHandle) -> Result<Index, String> {
    Ok(app.state::<LibraryStore>().update()?.index())
}

#[tauri::command]
async fn library_profile(app: AppHandle, id: String) -> Result<Profile, String> {
    let library = app.state::<LibraryStore>().get()?;
    library.profile(&id).cloned().ok_or("This light is no longer in the library. Search for it again".into())
}

/// A song chosen for "Light show from a song", and what LightUsher heard in it.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct SongHeard {
    name: String,
    analysis: houselights_engine::song::Analysis,
}

/// Asks for a song and listens to it, off the main thread (a few seconds at most). Nothing is changed yet.
#[tauri::command]
async fn song_listen(app: AppHandle) -> Result<Option<SongHeard>, String> {
    let dialog = file_dialog(&app).set_title(words(&app, "song.pick"));
    let Some(file) = dialog.add_filter(words(&app, "song.filter"), &["mp3", "m4a", "aac", "flac", "wav", "aif", "aiff", "ogg"]).blocking_pick_file()
    else {
        return Ok(None);
    };
    let path = file.into_path().map_err(|e| e.to_string())?;
    let name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    // Track numbers like "01 " are left off the name.
    let name = name.trim_start_matches(|c: char| c.is_ascii_digit() || c == ' ' || c == '-' || c == '.').trim().to_owned();
    let analysis = tauri::async_runtime::spawn_blocking(move || {
        let (samples, rate) = houselights_engine::song::read(&path)?;
        Ok::<_, String>(houselights_engine::song::analyse(&samples, rate))
    })
    .await
    .map_err(|e| e.to_string())??;
    Ok(Some(SongHeard { name, analysis }))
}

/// The same as `song_listen`, for a song on the web: a link straight to an audio file (not a page, and not a video
/// site, whose terms forbid taking the sound out). macOS's own curl fetches it into a temporary file, with no shell,
/// http(s) only, at most 200 MB and two minutes; LightUsher listens to it and deletes it. Only the analysis is kept.
#[tauri::command]
async fn song_listen_link(link: String) -> Result<SongHeard, String> {
    let link = link.trim().to_owned();
    let lower = link.to_ascii_lowercase();
    if !(lower.starts_with("https://") || lower.starts_with("http://")) || link.chars().any(char::is_whitespace) {
        return Err("That isn't a web link. It should start with https://".into());
    }
    let host = lower.split("://").nth(1).unwrap_or("").split(['/', '?', '#']).next().unwrap_or("").to_owned();
    if ["youtube.com", "youtu.be", "music.youtube.com", "spotify.com", "music.apple.com", "soundcloud.com"]
        .iter()
        .any(|site| host == *site || host.ends_with(&format!(".{site}")))
    {
        return Err("LightUsher can't take the sound out of a streaming site (their terms forbid it). Play it in your browser and use Listen instead.".into());
    }
    // The file's name from the link, without its folder, query or extension, for the show's name.
    let last = link.split(['?', '#']).next().unwrap_or("").rsplit('/').next().unwrap_or("").to_owned();
    let extension = last.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).filter(|e| e.len() <= 5).unwrap_or_default();
    let name = last.rsplit_once('.').map_or(last.as_str(), |(stem, _)| stem).replace("%20", " ").replace(['_', '+'], " ");
    tauri::async_runtime::spawn_blocking(move || {
        // A file of its own for each fetch, made new (review 8: two fetches at once shared one name).
        static FETCHES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let unique = format!(
            "houselights-song-{}-{}-{}.{}",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos()),
            FETCHES.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            if extension.chars().all(|c| c.is_ascii_alphanumeric()) && !extension.is_empty() { extension.as_str() } else { "audio" }
        );
        let file = std::env::temp_dir().join(unique);
        std::fs::OpenOptions::new().write(true).create_new(true).open(&file).map_err(|e| format!("Couldn't fetch the song: {e}"))?;
        let fetched = std::process::Command::new("/usr/bin/curl")
            .args(["--fail", "--silent", "--show-error", "--location", "--max-redirs", "5", "--proto", "=https,http", "--proto-redir", "=https,http"])
            .args(["--max-filesize", "209715200", "--max-time", "120", "--output"])
            .arg(&file)
            .arg("--")
            .arg(&link)
            .output()
            .map_err(|e| format!("Couldn't fetch the song: {e}"))?;
        if !fetched.status.success() {
            let _ = std::fs::remove_file(&file);
            let why = String::from_utf8_lossy(&fetched.stderr).trim().trim_start_matches("curl: ").to_owned();
            return Err(format!("Couldn't fetch the song: {why}"));
        }
        let heard = houselights_engine::song::read(&file).map(|(samples, rate)| houselights_engine::song::analyse(&samples, rate));
        let _ = std::fs::remove_file(&file);
        let analysis = heard.map_err(|e| {
            if e.starts_with("LightUsher can't read") { "That link isn't an audio file (it may be a web page). Use a link that ends in .mp3, .m4a, .wav or similar.".to_owned() } else { e }
        })?;
        Ok(SongHeard { name: name.trim().to_owned(), analysis })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// A song being heard through a sound input ("Listen"), between Start and Stop, and a count of starts and cancels: a
/// start that finishes after a cancel (the dialog was closed while macOS was asking for the microphone) is dropped
/// instead of listening on unseen (review 8).
#[derive(Default)]
pub struct SongListening(pub std::sync::Mutex<(u64, Option<houselights_engine::song::Listening>)>);

/// The Mac's sound inputs, the default first.
#[tauri::command]
async fn song_inputs() -> Vec<String> {
    tauri::async_runtime::spawn_blocking(houselights_engine::song::inputs).await.unwrap_or_default()
}

/// Starts listening on `input` (or the default one). The first time, macOS asks whether LightUsher may use the
/// microphone.
#[tauri::command]
async fn song_listen_start(listening: State<'_, SongListening>, input: Option<String>) -> Result<(), String> {
    let ticket = {
        let mut state = listening.0.lock().unwrap_or_else(|e| e.into_inner());
        state.0 += 1;
        state.1 = None;
        state.0
    };
    let started = tauri::async_runtime::spawn_blocking(move || houselights_engine::song::Listening::start(input.as_deref()))
        .await
        .map_err(|e| e.to_string())??;
    let mut state = listening.0.lock().unwrap_or_else(|e| e.into_inner());
    if state.0 != ticket {
        drop(state);
        // Cancelled (or started again) while starting: stop it, off this thread.
        tauri::async_runtime::spawn_blocking(move || drop(started));
        return Err("Listening was cancelled.".into());
    }
    state.1 = Some(started);
    Ok(())
}

/// Seconds heard and the loudness now (0 to 1), for the window's timer and meter.
#[tauri::command]
fn song_listen_progress(listening: State<SongListening>) -> Option<(f32, f32)> {
    listening.0.lock().unwrap_or_else(|e| e.into_inner()).1.as_ref().map(|l| l.progress())
}

/// Stops listening and listens to what was heard (the silence before and after is left off).
#[tauri::command]
async fn song_listen_stop(listening: State<'_, SongListening>) -> Result<SongHeard, String> {
    let Some(heard) = listening.0.lock().unwrap_or_else(|e| e.into_inner()).1.take() else { return Err("Not listening.".into()) };
    tauri::async_runtime::spawn_blocking(move || {
        let (samples, rate) = heard.finish()?;
        Ok(SongHeard { name: String::new(), analysis: houselights_engine::song::analyse(&samples, rate) })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Stops listening and forgets what was heard.
#[tauri::command]
fn song_listen_cancel(listening: State<SongListening>) {
    let stopped = {
        let mut state = listening.0.lock().unwrap_or_else(|e| e.into_inner());
        state.0 += 1;
        state.1.take()
    };
    // Stopping waits for the sound thread: not on the main thread.
    tauri::async_runtime::spawn_blocking(move || drop(stopped));
}

/// The level of the sound input being tried in Remote › Sound input, while its meter is on.
#[derive(Default)]
pub struct InputMeter(pub std::sync::Mutex<Option<houselights_engine::input::Meter>>);

/// Starts the meter on `input` (or the default one).
#[tauri::command]
async fn meter_start(meter: State<'_, InputMeter>, input: Option<String>) -> Result<(), String> {
    let started = tauri::async_runtime::spawn_blocking(move || houselights_engine::input::Meter::start(input.as_deref()))
        .await
        .map_err(|e| e.to_string())??;
    let old = meter.0.lock().unwrap_or_else(|e| e.into_inner()).replace(started);
    tauri::async_runtime::spawn_blocking(move || drop(old));
    Ok(())
}

/// What only the Mac can tell for **Ready for service?** (as `scripts/ready-for-service.sh`): it only looks. Each is
/// None when macOS could not be asked, so a failed check never reads as a good one (review 10).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ServiceCheck {
    /// The other lighting app is open (only one app can use the DMXking).
    other_app: Option<bool>,
    /// Its helper olad is still running after it quit.
    olad: Option<bool>,
    /// The separate panel helper is installed and may take the USB panels.
    panel_helper: Option<bool>,
    /// On the charger; None on a Mac without a battery or when macOS did not say.
    on_power: Option<bool>,
    /// Whole GB free where the show is kept: a full disk cannot save.
    free_gb: Option<u64>,
    /// Opens at login (LightUsher > Open at Login). None where macOS cannot do that.
    at_login: Option<bool>,
    /// A desktop Mac starts again by itself after a power cut. None on a MacBook, which has a battery and no such setting.
    auto_restart: Option<bool>,
}

/// "autorestart" in `pmset -g custom`: whether the Mac starts again after a power cut.
fn auto_restart(text: &str) -> Option<bool> {
    text.lines().filter_map(|line| line.trim().strip_prefix("autorestart")).find_map(|value| match value.trim() {
        "1" => Some(true),
        "0" => Some(false),
        _ => None,
    })
}

/// Whole GB free, from what `df -Pk` answers.
fn free_gb(answer: &str) -> Option<u64> {
    let kilobytes: u64 = answer.lines().nth(1)?.split_whitespace().nth(3)?.parse().ok()?;
    Some(kilobytes / (1 << 20))
}

#[tauri::command]
async fn service_check(app: AppHandle) -> ServiceCheck {
    let folder = app.path().home_dir().unwrap_or_else(|_| "/".into());
    tauri::async_runtime::spawn_blocking(move || {
        let output = |program: &str, args: &[&str]| {
            std::process::Command::new(program).args(args).output().ok().map(|o| (o.status.code(), String::from_utf8_lossy(&o.stdout).into_owned()))
        };
        // pgrep: 0 found, 1 none found, anything else an error.
        let running = |name: &str| match output("/usr/bin/pgrep", &["-xq", name]) {
            Some((Some(0), _)) => Some(true),
            Some((Some(1), _)) => Some(false),
            _ => None,
        };
        let helper = output("/bin/launchctl", &["list"]).filter(|(code, _)| *code == Some(0)).map(|(_, text)| text.contains("lightkeypanel"));
        let power = output("/usr/bin/pmset", &["-g", "batt"]).map(|(_, text)| text);
        ServiceCheck {
            // Any of them open is a yes; one that could not be asked about is no "no".
            other_app: ["Lightkey", "qlcplus"].map(running).into_iter().reduce(|a, b| if a == Some(true) || b == Some(true) { Some(true) } else { a.and(b) }).flatten(),
            olad: running("olad"),
            panel_helper: helper,
            on_power: power.filter(|text| text.contains("InternalBattery") || text.contains("AC Power") || text.contains("Battery Power"))
                .map(|text| text.contains("AC Power")),
            free_gb: folder.to_str().and_then(|f| output("/bin/df", &["-Pk", f])).and_then(|(_, text)| free_gb(&text)),
            at_login: crate::login::state().map(|state| state == crate::login::Login::On),
            auto_restart: output("/usr/bin/pmset", &["-g", "custom"]).and_then(|(_, text)| auto_restart(&text)),
        }
    })
    .await
    .unwrap_or(ServiceCheck { other_app: None, olad: None, panel_helper: None, on_power: None, free_gb: None, at_login: None, auto_restart: None })
}

/// Loudness now (0 to 1), channels carrying sound, and all the input's channels; None when the meter is off.
#[tauri::command]
fn meter_level(meter: State<InputMeter>) -> Option<(f32, usize, usize)> {
    meter.0.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|m| m.level())
}

#[tauri::command]
async fn meter_stop(meter: State<'_, InputMeter>) -> Result<(), String> {
    let old = meter.0.lock().unwrap_or_else(|e| e.into_inner()).take();
    tauri::async_runtime::spawn_blocking(move || drop(old)).await.map_err(|e| e.to_string())
}

/// Following the band's tempo through a sound input (Follow), while it is on.
#[derive(Default)]
pub struct FollowingBand(pub std::sync::Mutex<Option<houselights_engine::follow::Follower>>);

/// Starts following the band on `input` (or the default one); the first time, macOS asks for the microphone.
#[tauri::command]
async fn follow_start(engine: State<'_, Arc<Engine>>, following: State<'_, FollowingBand>, input: Option<String>) -> Result<(), String> {
    let engine = engine.inner().clone();
    let follower = tauri::async_runtime::spawn_blocking(move || houselights_engine::follow::Follower::start(engine, input.as_deref()))
        .await
        .map_err(|e| e.to_string())??;
    *following.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(follower);
    Ok(())
}

/// Stops following; the tempo stays where it is.
#[tauri::command]
async fn follow_stop(following: State<'_, FollowingBand>) -> Result<(), String> {
    let follower = following.0.lock().unwrap_or_else(|e| e.into_inner()).take();
    // Dropping it waits for its thread (at most half a second): not on the main thread.
    tauri::async_runtime::spawn_blocking(move || drop(follower)).await.map_err(|e| e.to_string())
}

/// What following hears, or None when it is off.
#[tauri::command]
fn follow_state(following: State<FollowingBand>) -> Option<houselights_engine::follow::Following> {
    following.0.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|f| f.state())
}

/// Scenes, effects, a group and a macro for a song, from the volunteer's choices. The window adds them to the show.
#[tauri::command]
fn song_make(
    engine: State<Arc<Engine>>,
    analysis: houselights_engine::song::Analysis,
    choice: houselights_engine::song::Choice,
) -> Result<houselights_engine::song::Made, String> {
    houselights_engine::song::make(&engine.show(), analysis, &choice)
}

/// Reads a patch or a Lightkey project. The UI applies it only after review.
#[tauri::command]
async fn read_import(app: AppHandle) -> Result<Option<ImportFile>, String> {
    let dialog = file_dialog(&app).set_title(words(&app, "dialog.importLights"));
    let Some(file) = dialog.add_filter(words(&app, "dialog.importFilter"), &["json", "csv", "tsv", "txt", "qxw", "mvr", "lightkeyproj"]).blocking_pick_file()
    else {
        return Ok(None);
    };
    let path = file.into_path().map_err(|e| e.to_string())?;
    // Only read. The source file is never written to.
    let bytes = std::fs::read(&path).map_err(|e| format!("Could not read {}: {e}", path.display()))?;
    let extension = path.extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase();
    if extension == "json" {
        let name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let text = String::from_utf8(bytes).map_err(|_| format!("{} is not a LightUsher show.", path.display()))?;
        Show::looks_like_show(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut show = Show::parse(&text).map_err(|e| format!("{} is not a LightUsher show: {e}", path.display()))?;
        // Another show's phone PIN, OSC, MIDI input and panel settings never come along: they belong to its own Mac.
        show.web = Default::default();
        show.osc = Default::default();
        show.panel = Default::default();
        return Ok(Some(ImportFile::Show { name, show: Box::new(show) }));
    }
    if extension == "lightkeyproj" {
        let name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        return lightkey_project::read(&bytes).map(|project| Some(ImportFile::Project { name, project }));
    }
    import::read(&bytes, &extension, &*app.state::<LibraryStore>().get()?)
        .map(|(source, list)| Some(ImportFile::List { source, list }))
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum ImportFile {
    List { source: &'static str, list: import::Import },
    Project { name: String, project: lightkey_project::Project },
    Show { name: String, show: Box<Show> },
}

#[tauri::command]
fn perform(engine: State<Arc<Engine>>, action: Action) -> Result<(), String> {
    let words = format!("Mac: {}", houselights_engine::journal::words(&action, &engine.show()));
    let fold = houselights_engine::journal::fold_key(&action);
    let done = engine.press(action);
    // The service log is about the lights.
    if done == Ok(false) { return Ok(()); }
    let line = if let Err(e) = &done { format!("{words} REFUSED: {e}") } else { words };
    match fold {
        Some(key) => houselights_engine::journal::note_folded(line, format!("Mac {key}")),
        None => houselights_engine::journal::note(line),
    }
    done.map(|_| ())
}

/// Practice: this window's presses go to a copy without an output, until it is ended.
#[tauri::command(async)]
fn practise(engine: State<Arc<Engine>>, on: bool) -> Result<(), String> {
    // Nothing of the example is sent as it is.
    if on && engine.show().is_example() { return Ok(()); }
    engine.practise(on)?;
    houselights_engine::journal::note(format!("Mac: Practice {}", if on { "on" } else { "off" }));
    Ok(())
}

/// Where the service log is kept (one file a day).
pub struct LogFolder(pub std::path::PathBuf);

/// Nothing changes the lights by itself while this is on.
#[tauri::command(async)]
fn only_by_hand(engine: State<Arc<Engine>>, on: bool) -> Result<(), String> {
    engine.only_by_hand(on)?;
    if engine.practising() { engine.desk().only_by_hand(on)?; }
    houselights_engine::journal::note(format!("Mac: Only by hand {}", if on { "on" } else { "off" }));
    Ok(())
}

/// Leaves out what is due at this moment, that one time only, or puts it back.
#[tauri::command]
fn clock_skip(at: i64, skip: bool) {
    houselights_engine::clock::skip(at, skip);
}

/// Names from ProPresenter to make rules with: headers, items, groups, labels, libraries. Waits for its answers.
#[tauri::command(async)]
fn pro_presenter_names(link: State<ProPresenterLink>) -> Result<Names, String> {
    link.names()
}

/// What ProPresenter's playlist would start, row by row. Only looks.
#[tauri::command(async)]
fn pro_presenter_plan(engine: State<Arc<Engine>>, link: State<ProPresenterLink>) -> Result<Plan, String> {
    link.plan(&engine.show())
}

/// A note for whoever runs the lights next. An empty one takes it away.
#[tauri::command(async)]
fn leave_note(handover: State<Handover>, text: String) -> Result<(), String> {
    handover.leave(&text, std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_secs() as i64))
}

/// What the last days started, for **Cues from a past service…**.
#[tauri::command(async)]
fn past_days(folder: State<LogFolder>) -> Vec<houselights_engine::started::Day> {
    houselights_engine::journal::flush(std::time::Duration::from_millis(300));
    houselights_engine::started::days(&folder.0)
}

/// Opens today's service log (or its folder, before anything is written today) in the Mac's own viewer.
#[tauri::command(async)]
fn open_service_log(folder: State<LogFolder>) -> Result<(), String> {
    houselights_engine::journal::flush(std::time::Duration::from_millis(300));
    let today = houselights_engine::journal::today(&folder.0);
    let target = if today.exists() { today } else { folder.0.clone() };
    std::fs::create_dir_all(&folder.0).map_err(|e| e.to_string())?;
    std::process::Command::new("/usr/bin/open").arg(&target).spawn().map(|_| ()).map_err(|e| format!("Could not open the log: {e}"))
}

/// The cue sheet the window made of the open show (File > Cue Sheet…), in the Mac's browser, where it can be printed.
#[tauri::command(async)]
fn open_cue_sheet(folder: State<Folder>, html: String) -> Result<(), String> {
    let file = folder.0.join("Cue sheet.html");
    write(&file, &html).map_err(|e| format!("Could not write the cue sheet: {e}"))?;
    std::process::Command::new("/usr/bin/open").arg(&file).spawn().map(|_| ()).map_err(|e| format!("Could not open the cue sheet: {e}"))
}

/// LightUsher > Save a Report…: asks where, saves it there and shows it in the Finder. False when cancelled.
#[tauri::command]
pub async fn save_report(app: AppHandle) -> Result<bool, String> {
    let today = houselights_engine::journal::today(std::path::Path::new(""));
    let name = format!("LightUsher report {}.zip", today.file_stem().unwrap_or_default().to_string_lossy());
    let dialog = file_dialog(&app).add_filter("ZIP", &["zip"]).set_title(words(&app, "dialog.saveReport")).set_file_name(name);
    let Some(file) = dialog.blocking_save_file() else { return Ok(false) };
    let to = file.into_path().map_err(|e| e.to_string())?;
    houselights_engine::journal::flush(std::time::Duration::from_millis(300));
    let home = app.path().home_dir().map_err(|e| e.to_string())?;
    let ask = |program: &str, args: &[&str]| std::process::Command::new(program).args(args).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned()).unwrap_or_default();
    let memory = ask("/usr/sbin/sysctl", &["-n", "hw.memsize"]).parse::<u64>().map_or(0, |bytes| bytes >> 30);
    let about = serde_json::json!({
        "houseLights": app.package_info().version.to_string(),
        "macOS": ask("/usr/bin/sw_vers", &["-productVersion"]),
        "mac": ask("/usr/sbin/sysctl", &["-n", "hw.model"]),
        "memoryGB": memory,
        "language": app.state::<Languages>().chosen(),
        "saved": ask("/bin/date", &["+%Y-%m-%d %H:%M:%S %z"]),
        "readyForService": service_check(app.clone()).await,
    });
    let show = app.state::<Document>().show();
    let report = houselights_engine::report::Report {
        about,
        status: serde_json::to_value(status_of(&app)).map_err(|e| e.to_string())?,
        show: &show,
        logs: &app.state::<LogFolder>().0,
        crashes: &home.join("Library/Logs/DiagnosticReports"),
        home: &home,
    };
    houselights_engine::report::write(&to, &report).map_err(|e| format!("Could not save the report: {e}"))?;
    let _ = std::process::Command::new("/usr/bin/open").arg("-R").arg(&to).spawn();
    Ok(true)
}

#[tauri::command]
fn set_values(engine: State<Arc<Engine>>, fixtures: Vec<String>, values: Values, aside: u64) -> Result<(), String> {
    for fixture in fixtures {
        engine.desk().set_values(fixture, values.clone(), aside)?;
    }
    Ok(())
}

#[tauri::command]
fn set_color(engine: State<Arc<Engine>>, fixtures: Vec<String>, color: String, aside: u64) -> Result<(), String> {
    engine.desk().set_color(fixtures, &color, aside)
}

#[tauri::command]
fn test_channel(engine: State<Arc<Engine>>, channel: u16, level: Option<u8>, universe: Option<u8>) -> Result<(), String> {
    let desk = if level.is_some() { engine.desk_to_change()? } else { engine.desk() };
    desk.test_channel_universe(universe.unwrap_or(1), channel, level)
}

#[tauri::command]
fn clear_tests(engine: State<Arc<Engine>>) -> Result<(), String> {
    engine.desk().clear_tests()
}

/// What a scene or cue would leave on stage, for the stage picture on Live while the pointer rests on its button.
#[tauri::command]
async fn preview(engine: State<'_, Arc<Engine>>, action: Action) -> Result<std::collections::BTreeMap<String, houselights_engine::rig::FixtureView>, String> {
    engine.desk().preview(&action)
}

/// Walk through the cues: what each one leaves on stage, in order, from a dark stage. The lights are not asked and not changed.
#[tauri::command]
async fn walk_cues(app: AppHandle, still: bool) -> Vec<std::collections::BTreeMap<String, houselights_engine::rig::FixtureView>> {
    houselights_engine::rig::Rig::walk(app.state::<Document>().show(), still)
}

/// Live > Make first scenes…: a set of scenes made from the lights in Patch, to look at. The window puts them in the show.
#[tauri::command]
async fn first_scenes(app: AppHandle, wanted: Vec<houselights_engine::first::Wanted>, speaker: Option<Vec<String>>) -> houselights_engine::first::Made {
    houselights_engine::first::make(&app.state::<Document>().show(), &wanted, speaker)
}

/// Prepare off stage: Stage's controls change a copy of the look until it is put on stage or closed.
#[tauri::command]
async fn off_stage(engine: State<'_, Arc<Engine>>, step: houselights_engine::OffStageStep) -> Result<houselights_engine::OffStageView, String> {
    let desk = if step == houselights_engine::OffStageStep::Put { engine.desk_to_change()? } else { engine.desk() };
    desk.off_stage(step)
}

/// Another model in the place of these lights (see the engine's retype.rs): their scenes and presets come along.
#[tauri::command]
fn retype(document: State<Document>, fixtures: Vec<String>, profile: houselights_engine::profile::Profile) -> Result<(Arc<Show>, houselights_engine::retype::Retyped), String> {
    let mut done = Ok(Default::default());
    let show = document.edit(|show| done = show.retype(&fixtures, &profile))?;
    Ok((show, done?))
}

/// How many things the check before a service found that nobody has put right or dismissed, for beside the menu bar icon.
pub static TO_LOOK_AT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// The window's check before a service ran by itself (`first`), or what it found has changed.
#[tauri::command]
fn ready_notice(app: AppHandle, count: usize, first: bool) {
    TO_LOOK_AT.store(count, std::sync::atomic::Ordering::Relaxed);
    if !first { return; }
    houselights_engine::journal::note(if count == 0 { "Ready for service? Looked by itself: all good".to_owned() } else { format!("Ready for service? Looked by itself: {count} to look at") });
    // The Dock icon jumps once when another app is in front.
    if let Some(window) = app.get_webview_window("main").filter(|_| count > 0) {
        let _ = window.request_user_attention(Some(tauri::UserAttentionType::Informational));
    }
}

/// Check the lights: one after another, over the look (see the engine's rig/check.rs).
#[tauri::command]
fn check_lights(engine: State<Arc<Engine>>, step: houselights_engine::CheckStep) -> Result<(), String> {
    let desk = if step == houselights_engine::CheckStep::Start { engine.desk_to_change()? } else { engine.desk() };
    desk.check(step)
}

/// The padlock, which the window keeps: phones ask here.
#[tauri::command]
fn editing_locked(locked: bool) {
    houselights_engine::web::set_editing_locked(locked);
}

#[tauri::command]
async fn list_ports() -> Result<Vec<Port>, String> {
    ports::list()
}

/// Remembered for next time.
#[tauri::command]
fn select_output(app: AppHandle, engine: State<Arc<Engine>>, folder: State<Folder>, selection: OutputSelection) -> Result<(), String> {
    engine.select_output(selection.clone());
    // Shown at once rather than with the next regular update.
    let _ = app.emit("status", status_of(&app));
    let text = serde_json::to_string_pretty(&engine.output_config()).map_err(|e| e.to_string())?;
    write(&folder.output_file(), &text).map_err(|e| format!("Could not remember the interface: {e}"))
}

#[tauri::command]
fn select_mirror(app: AppHandle, engine: State<Arc<Engine>>, folder: State<Folder>, selection: Option<NetworkSelection>) -> Result<(), String> {
    engine.select_mirror(selection).map_err(|e| format!("Could not start the second output: {e}"))?;
    let _ = app.emit("status", status_of(&app));
    let text = serde_json::to_string_pretty(&engine.output_config()).map_err(|e| e.to_string())?;
    write(&folder.output_file(), &text).map_err(|e| format!("Could not remember the outputs: {e}"))
}

#[tauri::command]
fn osc_log(osc: State<OscServer>) -> Vec<LogEntry> {
    osc.log()
}

#[tauri::command]
fn clear_osc_log(osc: State<OscServer>) {
    osc.clear_log();
}

/// Names a panel and describes it: over USB when `device` is given, else over Wi-Fi at `address` with the web
/// remote's PIN. The panel keeps both (program version 11).
#[tauri::command]
async fn panel_about(
    engine: State<'_, Arc<Engine>>,
    panels: State<'_, Panels>,
    device: Option<String>,
    address: Option<String>,
    name: String,
    about: String,
    role: houselights_engine::show::PanelRole,
) -> Result<(), String> {
    if let Some(device) = device {
        return panels.set_about(&device, &name, &about, role);
    }
    let address = address.ok_or("Which panel?")?;
    let pin = engine.show().web.pin.clone();
    tauri::async_runtime::spawn_blocking(move || houselights_engine::panel::set_about_over_wifi(&address, &pin, &name, &about, role))
        .await
        .map_err(|e| e.to_string())?
}

/// Moves a panel that is on Wi-Fi to another network, over Wi-Fi, without unplugging it from the wall.
#[tauri::command]
async fn panel_wifi_over_wifi(engine: State<'_, Arc<Engine>>, address: String, network: String, password: String) -> Result<(), String> {
    let pin = engine.show().web.pin.clone();
    // The name exactly as typed: a network can have spaces at its ends (review 8).
    tauri::async_runtime::spawn_blocking(move || houselights_engine::panel::change_wifi_over_wifi(&address, &pin, &network, &password))
        .await
        .map_err(|e| e.to_string())?
}

/// Sets a panel's lock PIN and turns its lock on, or turns it off with "": over USB when `device` is given, else
/// over Wi-Fi at `address` with the web remote's PIN.
#[tauri::command]
async fn panel_lock_pin(
    engine: State<'_, Arc<Engine>>,
    panels: State<'_, Panels>,
    device: Option<String>,
    address: Option<String>,
    pin: String,
) -> Result<(), String> {
    if let Some(device) = device {
        return panels.set_lock_pin(&device, &pin);
    }
    let address = address.ok_or("Which panel?")?;
    let web_pin = engine.show().web.pin.clone();
    tauri::async_runtime::spawn_blocking(move || houselights_engine::panel::set_lock_pin_over_wifi(&address, &web_pin, &pin))
        .await
        .map_err(|e| e.to_string())?
}

/// "Find this panel": that panel flashes "Here" full screen for a few seconds, over USB when `device` is given, else
/// over Wi-Fi to the panel with chip id `id`, at its next poll. Needs panel program 43.
#[tauri::command]
fn panel_find(panels: State<Panels>, web: State<WebRemote>, device: Option<String>, id: Option<String>) -> Result<(), String> {
    use houselights_engine::panel::FIND_PROGRAM;
    if let Some(device) = device {
        return panels.find(&device);
    }
    let id = id.filter(|id| !id.is_empty()).ok_or("This panel has not said its ID yet")?;
    let panel = web.wifi_panels().into_iter().find(|w| w.id == id && w.seconds < 10).ok_or("That panel is not answering over Wi-Fi")?;
    if panel.version.parse::<u32>().unwrap_or(0) < FIND_PROGRAM {
        return Err("This panel's program is too old to flash its screen. Update it first".into());
    }
    houselights_engine::panel::find_over_wifi(&id)
}

/// Fills these touch panels' screens with a message, until somebody at each of them taps it.
#[tauri::command]
fn panel_message(ids: Vec<String>, text: String) -> Result<(), String> {
    houselights_engine::messages::send_to(&ids, &text).map(|_| ())
}

/// Whoever sits at the Mac has read a phone's message.
#[tauri::command]
fn message_seen_here(number: u32, coming: bool) {
    houselights_engine::messages::seen_here(number, coming);
}

/// Takes the message off that panel, or off the list once it was seen.
#[tauri::command]
fn panel_message_clear(id: String) {
    houselights_engine::messages::clear(&id);
}

/// Turns building lights on or off, through a hub.
#[tauri::command]
fn rooms_set(ids: Vec<String>, on: bool) -> Result<(), String> {
    houselights_engine::hubs::set(&ids, on)
}

/// Lets new wall switches in for two minutes, or stops that.
#[tauri::command]
fn rooms_pair(on: bool) -> Result<(), String> {
    houselights_engine::hubs::pair(on)
}

#[tauri::command]
async fn rooms_describe(id: String, name: Option<String>, room: Option<String>) -> Result<(), String> {
    houselights_engine::hubs::describe(&id, name.as_deref(), room.as_deref())
}

#[tauri::command]
async fn rooms_forget(id: String) -> Result<(), String> {
    houselights_engine::hubs::forget(&id)
}

/// Home Assistant, which switches lights of its own. That it was reached shows in the building's status.
#[tauri::command]
fn ha_connect(address: String, token: String) -> Result<(), String> {
    houselights_engine::ha::connect(&address, &token)
}

#[tauri::command]
fn ha_disconnect() -> Result<(), String> {
    houselights_engine::ha::disconnect()
}

/// The lights and switches it has, to choose from.
#[tauri::command]
fn ha_lights() -> Vec<houselights_engine::ha::Light> {
    houselights_engine::ha::lights()
}

#[tauri::command]
async fn ha_add(ids: Vec<String>) -> Result<(), String> {
    houselights_engine::ha::add(&ids)
}

/// The "?" in the top bar: the help at the page of this screen.
#[tauri::command]
async fn open_help(app: AppHandle, topic: String) -> Result<(), String> {
    crate::help::open(&app, &topic)
}

/// The other way round: what LightUsher's add-on in Home Assistant is given goes on the clipboard, and not through the window.
#[tauri::command]
async fn ha_copy_code() -> Result<(), String> {
    use std::io::Write;
    let code = houselights_engine::hubs::for_home_assistant()?;
    let copy = || {
        let mut board = std::process::Command::new("/usr/bin/pbcopy").stdin(std::process::Stdio::piped()).spawn()?;
        board.stdin.take().map_or(Ok(()), |mut to| to.write_all(code.as_bytes()))?;
        board.wait().map(|done| done.success())
    };
    match copy() {
        Ok(true) => Ok(()),
        _ => Err("It could not be copied".into()),
    }
}

/// What the building's rooms do at set times, all of them at once. The main hub does it by itself.
#[tauri::command]
async fn rooms_times(times: Vec<houselights_engine::hubs::RoomTime>) -> Result<(), String> {
    houselights_engine::hubs::set_times(times)
}

/// Where the building is, in degrees north and east, for sunrise and sunset, and the town that was picked.
#[tauri::command]
async fn rooms_place(north: f64, east: f64, name: String) -> Result<(), String> {
    houselights_engine::hubs::set_place(north, east, &name)
}

/// The towns that what was typed can mean, in `plain` letters (place.ts). From a list in the app, so it needs no internet.
#[tauri::command]
async fn find_town(text: String) -> Result<Vec<houselights_engine::towns::Town>, String> {
    houselights_engine::towns::find(&text)
}

/// Leaves out what is set for this one moment, or not after all.
#[tauri::command]
fn rooms_skip(at: i64, skip: bool) -> Result<(), String> {
    houselights_engine::hubs::skip_time(at, skip)
}

/// Puts the building hub on USB on a Wi-Fi network, after which it needs no cable to this Mac. An empty network turns its Wi-Fi
/// off. Kept, when asked, as the panels' own Wi-Fi is.
#[tauri::command(async)]
fn hub_wifi(folder: State<crate::Folder>, id: String, network: String, password: String, remember: bool) -> Result<(), String> {
    houselights_engine::hubs::set_wifi(&id, &network, &password)?;
    if remember && !network.is_empty() {
        if let Err(e) = saved_wifi::keep(&folder.0, &network, &password) {
            eprintln!("Could not keep the panels' Wi-Fi in the Keychain: {e}");
        }
    }
    Ok(())
}

/// Puts the building hub on USB on the Wi-Fi network kept for the panels.
#[tauri::command(async)]
fn hub_wifi_same(folder: State<crate::Folder>, id: String) -> Result<(), String> {
    let (network, password) = saved_wifi::read(&folder.0).ok_or("No Wi-Fi is kept for the panels yet")?;
    houselights_engine::hubs::set_wifi(&id, &network, &password)
}

#[tauri::command]
async fn hub_name(id: String, name: String) -> Result<(), String> {
    houselights_engine::hubs::name_hub(&id, &name)
}

/// Makes a hub the building's main one, or a helper of the main one.
#[tauri::command]
fn hub_main(id: String, main: bool) -> Result<(), String> {
    houselights_engine::hubs::set_main(&id, main)
}

/// Makes this hub the main one of the network as it is, in the place of the old main hub.
#[tauri::command]
async fn hub_take_place(id: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || houselights_engine::hubs::take_place(&id)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn hub_join(id: String, code: String) -> Result<(), String> {
    houselights_engine::hubs::join(&id, &code)
}

#[tauri::command]
async fn hub_forget(id: String) -> Result<(), String> {
    houselights_engine::hubs::forget_hub(&id)
}

/// Puts the hub program on a new board on USB: a XIAO ESP32-C5, which is checked before anything is written.
#[tauri::command]
fn hub_install(panels: State<Panels>, device: String, wifi: bool) -> Result<(), String> {
    use houselights_engine::install::Program;
    panels.install(&device, if wifi { Program::HubWifi } else { Program::Hub })
}

/// Puts the hub program LightUsher carries on a hub, over the cable when it hangs on one, else over Wi-Fi.
#[tauri::command]
async fn hub_update(panels: State<'_, Panels>, id: String) -> Result<(), String> {
    if let Some(device) = houselights_engine::hubs::update_port(&id) {
        // The board that does its Wi-Fi first: once the hub restarts, nobody can reach that one for a while.
        tauri::async_runtime::spawn_blocking(move || houselights_engine::hubs::update_front(&id)).await.map_err(|e| e.to_string())??;
        return panels.install(&device, houselights_engine::install::Program::Hub);
    }
    tauri::async_runtime::spawn_blocking(move || houselights_engine::hubs::update(&id)).await.map_err(|e| e.to_string())?
}

/// Makes the touch panel with chip id `id` control one room of the building, or the show again.
#[tauri::command]
async fn panel_room(id: String, room: Option<String>) -> Result<(), String> {
    houselights_engine::hubs::set_panel_room(&id, room.as_deref())
}

/// Before the web remote's PIN changes from `old` to `new`: gives every panel LightUsher knows the new one, over USB
/// or over Wi-Fi with the old one, so none of them is shut out. Says what happened, for the Remote screen.
#[tauri::command]
async fn panels_new_pin(panels: State<'_, Panels>, web: State<'_, WebRemote>, old: String, new: String) -> Result<String, String> {
    // Checked before any panel hears of it.
    if houselights_engine::show::easy_pin(&new) {
        return Err(houselights_engine::show::EASY_PIN.into());
    }
    let by_usb = panels.new_web_pin(&new);
    let usb: Vec<String> = panels.connected().iter().filter_map(|p| p.wifi.as_ref().map(|w| w.address.clone())).collect();
    // Panels on Wi-Fi are let in with the old PIN; with none (it was cleared), only USB can tell them.
    let wifi: Vec<String> = web
        .wifi_panels()
        .into_iter()
        .filter(|w| !old.is_empty() && w.version.parse::<u32>().unwrap_or(0) >= 11 && !usb.contains(&w.address))
        .map(|w| w.address)
        .collect();
    let results = tauri::async_runtime::spawn_blocking(move || {
        wifi.iter().map(|a| (a.clone(), houselights_engine::panel::new_web_pin_over_wifi(a, &old, &new))).collect::<Vec<_>>()
    })
    .await
    .map_err(|e| e.to_string())?;
    let told = by_usb + results.iter().filter(|(_, r)| r.is_ok()).count();
    let missed: Vec<String> = results.into_iter().filter_map(|(a, r)| r.err().map(|e| format!("{a}: {e}"))).collect();
    let mut note = format!("{told} panel{} got the new PIN.", if told == 1 { "" } else { "s" });
    if !missed.is_empty() {
        note += &format!(" Not reached: {}. Plug those in by USB and set up their Wi-Fi again.", missed.join("; "));
    }
    Ok(note)
}

/// Puts the panel program on a board plugged in by USB: `fresh` for a new board (whole image; `board` picks the 2.8"
/// boards' other display chip, "cyd28-ili9341", the 2.4" board, "cyd24", or the 4" ESP32-32E one, "e32r40t"), else an update of the panel there that
/// keeps its settings.
#[tauri::command]
fn install_panel(panels: State<Panels>, device: String, fresh: bool, board: Option<String>) -> Result<(), String> {
    use houselights_engine::install::Program;
    let program = if fresh {
        Program::fresh(board.as_deref().unwrap_or("cyd28"))
    } else {
        // Its own board's program, or another one named (a panel whose screen stayed dark: the wrong program for its
        // board, such as the 2.8" program on a 2.4" board). Its settings are kept either way.
        let board = match board {
            Some(board) => board,
            None => panels.connected().into_iter().find(|p| p.device == device).map(|p| p.board).ok_or("That panel is not connected")?,
        };
        Program::for_board(&board).ok_or("LightUsher has no program for that board")?
    };
    panels.install(&device, program)
}

/// Puts the panel program LightUsher carries on the 4" panel at `address`, over Wi-Fi, with the web remote's PIN.
#[tauri::command]
async fn update_panel(engine: State<'_, Arc<Engine>>, address: String, board: String) -> Result<(), String> {
    let pin = engine.show().web.pin.clone();
    if pin.is_empty() {
        return Err("Choose a PIN for the web remote first: the panel checks it".into());
    }
    tauri::async_runtime::spawn_blocking(move || houselights_engine::panel::update_over_wifi(&address, &pin, &board))
        .await
        .map_err(|e| e.to_string())?
}

/// Sends a touch panel on USB the Wi-Fi network, and this Mac's address, web remote port and PIN.
/// An empty network turns the panel's Wi-Fi off.
#[tauri::command(async)]
fn panel_wifi(engine: State<Arc<Engine>>, panels: State<Panels>, folder: State<crate::Folder>, device: String, network: String, password: String, remember: Option<bool>) -> Result<(), String> {
    send_wifi(&engine, &panels, &device, &network, &password)?;
    // Kept for the next panel (Same Wi-Fi as the other panels), in this Mac's Keychain only: never in the show file.
    // The panel has its settings by now, so a Keychain that says no is not a failed setup: it is only not kept, and
    // the window asks the Keychain what it holds rather than assuming (review 12).
    if remember.unwrap_or(false) && !network.is_empty() {
        if let Err(e) = saved_wifi::keep(&folder.0, &network, &password) {
            eprintln!("Could not keep the panels' Wi-Fi in the Keychain: {e}");
        }
    }
    Ok(())
}

/// The panels' Wi-Fi network kept for them, by name only: the password never goes to the window. The name is kept in
/// a file beside the show, so opening Remote never reads the Keychain: macOS asks for the Mac's password whenever a
/// new build of an app without an Apple developer ID reads a Keychain item, and Sam was asked after every update
/// (24 Dec). Only Same Wi-Fi reads the password. Before this, only the Keychain had the name: read it once for that.
#[tauri::command(async)]
fn panel_wifi_saved(folder: State<crate::Folder>) -> Option<String> {
    if let Some(name) = saved_wifi::name(&folder.0) {
        return (!name.is_empty()).then_some(name);
    }
    // With nothing kept there the Keychain does not ask, so asking it again next time costs nothing.
    saved_wifi::read(&folder.0).map(|(network, _)| network)
}

/// Gives a panel on USB the Wi-Fi network kept in the Keychain.
#[tauri::command(async)]
fn panel_wifi_same(engine: State<Arc<Engine>>, panels: State<Panels>, folder: State<crate::Folder>, device: String) -> Result<(), String> {
    let (network, password) = saved_wifi::read(&folder.0).ok_or("No Wi-Fi is kept for the panels yet")?;
    send_wifi(&engine, &panels, &device, &network, &password)
}

#[tauri::command(async)]
fn panel_wifi_forget(folder: State<crate::Folder>) -> Result<(), String> {
    saved_wifi::forget(&folder.0)
}

/// The panels' Wi-Fi in the login Keychain, as one item: "HouseLights panel Wi-Fi" holding the network's name, a
/// newline and its password. Asked for only when a panel is plugged in and someone presses Same Wi-Fi.
//
// Every command that reads or writes it is `command(async)`, off the window's own thread: macOS may stop the call to ask
// for the Mac's password, and until 0.19.25 that froze the whole window, Blackout and Panic with it, until answered.
mod saved_wifi {
    use std::path::Path;
    use std::sync::{Mutex, PoisonError};

    const SERVICE: &str = "HouseLights panel Wi-Fi";
    const ACCOUNT: &str = "panels";
    /// The kept network's name (not its password), or empty when none is kept: missing means not known yet.
    const NAME_FILE: &str = "panel-wifi-name.txt";

    /// Held from the question to the Keychain until the name beside the show says the same: while macOS asks for the
    /// Mac's password, a Forget or another network must not come between them (review 13).
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

    pub fn name(folder: &Path) -> Option<String> {
        std::fs::read_to_string(folder.join(NAME_FILE)).ok().map(|s| s.trim_end_matches('\n').to_owned())
    }

    fn set_name(folder: &Path, network: &str) {
        if let Err(e) = super::write(&folder.join(NAME_FILE), network) {
            eprintln!("Could not note the name of the panels' Wi-Fi: {e}");
        }
    }

    pub fn keep(folder: &Path, network: &str, password: &str) -> Result<(), String> {
        let _one = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
        save(network, password)?;
        set_name(folder, network);
        Ok(())
    }

    /// The network and its password. Nothing while macOS is still asking about it: opening Remote again does not bring
    /// up a second question.
    pub fn read(folder: &Path) -> Option<(String, String)> {
        let _one = ONE_AT_A_TIME.try_lock().ok()?;
        let kept = load()?;
        set_name(folder, &kept.0);
        Some(kept)
    }

    pub fn forget(folder: &Path) -> Result<(), String> {
        let _one = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
        remove()?;
        set_name(folder, "");
        Ok(())
    }

    #[cfg(target_os = "macos")]
    fn save(network: &str, password: &str) -> Result<(), String> {
        let item = format!("{network}\n{password}");
        security_framework::passwords::set_generic_password(SERVICE, ACCOUNT, item.as_bytes()).map_err(|e| format!("The Keychain did not keep it: {e}"))
    }

    #[cfg(target_os = "macos")]
    fn load() -> Option<(String, String)> {
        let bytes = security_framework::passwords::get_generic_password(SERVICE, ACCOUNT).ok()?;
        let text = String::from_utf8(bytes).ok()?;
        let (network, password) = text.split_once('\n')?;
        (!network.is_empty()).then(|| (network.to_owned(), password.to_owned()))
    }

    #[cfg(target_os = "macos")]
    fn remove() -> Result<(), String> {
        match security_framework::passwords::delete_generic_password(SERVICE, ACCOUNT) {
            Ok(()) => Ok(()),
            Err(e) if e.code() == -25300 => Ok(()), // errSecItemNotFound: nothing was kept
            Err(e) => Err(e.to_string()),
        }
    }

    /// `cargo test -- --ignored keeps_and_forgets`: writes a made-up network to the login Keychain, reads it back and
    /// removes it (it replaces a Wi-Fi kept there, so not run by default).
    #[cfg(all(test, target_os = "macos"))]
    #[test]
    #[ignore]
    fn keeps_and_forgets_the_panels_wifi() {
        save("Test network", "made-up-pass\nwith a line").unwrap();
        assert_eq!(load(), Some(("Test network".into(), "made-up-pass\nwith a line".into())));
        remove().unwrap();
        assert_eq!(load(), None);
        remove().unwrap(); // nothing kept: still fine
    }

    #[cfg(not(target_os = "macos"))]
    fn save(_: &str, _: &str) -> Result<(), String> {
        Ok(())
    }
    #[cfg(not(target_os = "macos"))]
    fn load() -> Option<(String, String)> {
        None
    }
    #[cfg(not(target_os = "macos"))]
    fn remove() -> Result<(), String> {
        Ok(())
    }
}

fn send_wifi(engine: &Arc<Engine>, panels: &Panels, device: &str, network: &str, password: &str) -> Result<(), String> {
    let show = engine.show();
    let host = houselights_engine::web::addresses().into_iter().next().unwrap_or_default();
    if !network.is_empty() && (!show.web.enabled || host.is_empty()) {
        return Err("Turn on the web remote first, with a PIN, while this Mac is on the network".into());
    }
    panels.set_wifi(device, network, password, &host, show.web.port, &show.web.pin)
}

#[cfg(test)]
mod tests {
    #[test]
    fn free_space_is_read_from_df() {
        let answer = "Filesystem   1024-blocks      Used Available Capacity  Mounted on\n/dev/disk3s5   971298980 568245600 372221864    61%    /System/Volumes/Data\n";
        assert_eq!(super::free_gb(answer), Some(354));
        assert_eq!(super::free_gb("/dev/disk3s5 1 2 1048575 9% /\n"), None, "one line is no answer");
        assert_eq!(super::free_gb("header\n/dev/disk3s5 1 2 1048575 9% /\n"), Some(0));
        assert_eq!(super::free_gb(""), None);
        // A MacBook does not list it; its longer namesake is another setting.
        assert_eq!(super::auto_restart("Battery Power:\n sleep 1\nAC Power:\n sleep 1\n"), None);
        assert_eq!(super::auto_restart("AC Power:\n autorestartatconnect 1\n autorestart          0\n"), Some(false));
        assert_eq!(super::auto_restart(" autorestart 1\n"), Some(true));
    }
}
