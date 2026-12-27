//! Menu bar, the status icon that stays when the window is closed, and quitting.

use std::sync::Arc;

use houselights_engine::Engine;
use houselights_engine::show::Action;
use tauri::menu::{AboutMetadata, CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::TrayIconBuilder;
use tauri::{ActivationPolicy, App, AppHandle, Emitter, Manager, Wry};

use crate::document::Document;
use crate::files::ShowFiles;
use crate::guides::GUIDES;
use crate::i18n::Languages;

/// The keys of the Edit menu's own items; anything else macOS puts in it (Writing Tools, AutoFill, Emoji & Symbols) is
/// taken out.
const EDIT_ITEMS: [&str; 6] = ["menu.undo", "menu.redo", "menu.cut", "menu.copy", "menu.paste", "menu.selectAll"];

/// The Edit menu's own items as they read now, in English and in the chosen language.
static EDIT_TITLES: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

fn remember_edit_titles(app: &AppHandle) {
    let languages = app.state::<Languages>();
    let mut titles: Vec<String> = ["Undo", "Redo", "Cut", "Copy", "Paste", "Select All"].map(String::from).to_vec();
    titles.extend(EDIT_ITEMS.iter().map(|key| languages.t(key)));
    *EDIT_TITLES.lock().unwrap_or_else(|e| e.into_inner()) = titles;
}

/// A menu item's words from the chosen language pack. `&` is doubled: menus read a single one as a shortcut letter.
fn label(app: &AppHandle, key: &str) -> String {
    app.state::<Languages>().t(key).replace('&', "&&")
}

/// macOS adds Writing Tools and AutoFill to the Edit menu while the app runs, with no setting to stop it. So the menu
/// is tidied now, and again each time macOS adds an item to it (its "did add item" notice).
fn keep_edit_menu_plain(edit_title: &str) {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSMenu, NSMenuDidAddItemNotification};
    use objc2_foundation::{NSNotification, NSNotificationCenter, NSOperationQueue};
    use std::ptr::NonNull;

    let Some(mtm) = MainThreadMarker::new() else { return };
    let Some(main) = NSApplication::sharedApplication(mtm).mainMenu() else { return };
    let edit = (0..main.numberOfItems())
        .filter_map(|i| main.itemAtIndex(i)?.submenu())
        .find(|menu| menu.title().to_string().starts_with(edit_title));
    let Some(edit) = edit else { return };

    fn tidy(menu: &NSMenu) {
        let mut i = menu.numberOfItems();
        while i > 0 {
            i -= 1;
            let Some(item) = menu.itemAtIndex(i) else { continue };
            let title = item.title().to_string();
            let ours = EDIT_TITLES.lock().unwrap_or_else(|e| e.into_inner()).contains(&title);
            // A line is kept only between two kept items.
            let lonely_line = item.isSeparatorItem()
                && (i == 0 || i == menu.numberOfItems() - 1 || menu.itemAtIndex(i - 1).is_some_and(|before| before.isSeparatorItem()));
            if (!ours && !item.isSeparatorItem()) || lonely_line {
                menu.removeItemAtIndex(i);
            }
        }
        // Lines left at the end once the items after them went.
        while menu.numberOfItems() > 0 && menu.itemAtIndex(menu.numberOfItems() - 1).is_some_and(|last| last.isSeparatorItem()) {
            menu.removeItemAtIndex(menu.numberOfItems() - 1);
        }
    }

    tidy(&edit);
    let watched = edit.clone();
    let block = block2::RcBlock::new(move |_: NonNull<NSNotification>| tidy(&watched));
    // SAFETY: the object is the Edit menu; given the main queue, the block runs on the main thread, a moment after
    // macOS has finished adding its items (removing them while it is still adding could upset it); the observer
    // is kept for the life of the app.
    let observer = unsafe {
        NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
            Some(NSMenuDidAddItemNotification),
            Some(&edit),
            Some(&NSOperationQueue::mainQueue()),
            &block,
        )
    };
    std::mem::forget(observer);
}

/// Apple's own switches for two of the items macOS adds to an Edit menu, set before the menu is made.
fn quiet_edit_menu() {
    use objc2_foundation::{NSUserDefaults, ns_string};
    let defaults = NSUserDefaults::standardUserDefaults();
    defaults.setBool_forKey(true, ns_string!("NSDisabledDictationMenuItem"));
    defaults.setBool_forKey(true, ns_string!("NSDisabledCharacterPaletteMenuItem"));
}

/// What quitting does to the lights. Kept for this Mac in its user defaults, not in the show.
#[derive(Clone, Copy, PartialEq, Eq)]
enum OnQuit {
    /// Ask each time whether to black out first (the default).
    Ask,
    /// Black out, then quit.
    Blackout,
    /// Quit and leave the lights as they are: the interface holds the last look.
    LeaveOn,
}

const ON_QUIT_KEY: &str = "HouseLightsOnQuit";

impl OnQuit {
    /// Each choice, its menu id and the key of its words.
    const ALL: [(Self, &'static str, &'static str); 3] = [
        (Self::Ask, "onQuitAsk", "menu.onQuitAsk"),
        (Self::Blackout, "onQuitBlackout", "menu.onQuitBlackout"),
        (Self::LeaveOn, "onQuitLeaveOn", "menu.onQuitLeaveOn"),
    ];

    fn saved() -> Self {
        use objc2_foundation::{NSString, NSUserDefaults};
        match NSUserDefaults::standardUserDefaults().integerForKey(&NSString::from_str(ON_QUIT_KEY)) {
            1 => Self::Blackout,
            2 => Self::LeaveOn,
            _ => Self::Ask,
        }
    }

    fn save(self) {
        use objc2_foundation::{NSString, NSUserDefaults};
        let value = match self { Self::Ask => 0, Self::Blackout => 1, Self::LeaveOn => 2 };
        NSUserDefaults::standardUserDefaults().setInteger_forKey(value, &NSString::from_str(ON_QUIT_KEY));
    }
}

/// LightUsher > When Quitting, ticked to match the saved choice.
struct OnQuitMenu(Vec<(OnQuit, CheckMenuItem<Wry>)>);

fn tick_on_quit(app: &AppHandle) {
    let chosen = OnQuit::saved();
    for (choice, item) in &app.state::<OnQuitMenu>().0 {
        let _ = item.set_checked(*choice == chosen);
    }
}

/// LightUsher > Open at Login.
struct AtLogin(CheckMenuItem<Wry>);

/// Turns opening at login on or off. macOS decides, and may have been told otherwise in System Settings meanwhile, so the
/// tick always shows what it says.
fn toggle_at_login(app: &AppHandle) {
    use crate::login::{self, Login};
    let answer = login::set(login::state() != Some(Login::On));
    let _ = app.state::<AtLogin>().0.set_checked(answer == Ok(Login::On) || login::state() == Some(Login::On));
    let words = |key: &str| app.state::<Languages>().t(key);
    let say = |text: String| {
        show_window(app);
        let _ = app.emit("notice", text);
    };
    match answer {
        Ok(Login::NeedsApproval) => {
            say(words("menu.loginNeedsApproval"));
            login::open_settings();
        }
        Ok(now) => houselights_engine::journal::note(format!("Open at login: {}", if now == Login::On { "on" } else { "off" })),
        Err(reason) => say(app.state::<Languages>().tf("menu.loginFailed", &[("reason", &reason)])),
    }
}

/// A menu item with words, so that choosing another language can change them.
enum Labelled {
    Item(MenuItem<Wry>),
    Check(CheckMenuItem<Wry>),
    Sub(Submenu<Wry>),
    Predefined(PredefinedMenuItem<Wry>),
}

impl Labelled {
    fn set_text(&self, text: &str) {
        let _ = match self {
            Self::Item(item) => item.set_text(text),
            Self::Check(item) => item.set_text(text),
            Self::Sub(item) => item.set_text(text),
            Self::Predefined(item) => item.set_text(text),
        };
    }
}

/// Every menu item with words, and the key of its words.
struct MenuTexts(Vec<(&'static str, Labelled)>);

/// LightUsher > Language: each pack's id and its item, ticked for the chosen one.
struct LanguageMenu(Vec<(String, CheckMenuItem<Wry>)>);

/// A pack's name in the Language menu: in its own language, and marked when it comes from the Languages folder.
fn pack_label(app: &AppHandle, pack: &crate::i18n::Pack) -> String {
    let name = if pack.folder { app.state::<Languages>().tf("menu.languageFromFolder", &[("name", &pack.name)]) } else { pack.name.clone() };
    name.replace('&', "&&")
}

pub fn build(app: &App) -> tauri::Result<()> {
    let handle = app.handle();
    let texts: std::cell::RefCell<Vec<(&'static str, Labelled)>> = Default::default();
    let line = || PredefinedMenuItem::separator(app);
    let item = |id: &str, key: &'static str, keys: Option<&str>| -> tauri::Result<MenuItem<Wry>> {
        let made = MenuItem::with_id(app, id, label(handle, key), true, keys)?;
        texts.borrow_mut().push((key, Labelled::Item(made.clone())));
        Ok(made)
    };
    let chosen = OnQuit::saved();
    let on_quit_items = OnQuit::ALL
        .iter()
        .map(|(choice, id, key)| Ok((*choice, CheckMenuItem::with_id(app, *id, label(handle, key), true, *choice == chosen, None::<&str>)?)))
        .collect::<tauri::Result<Vec<_>>>()?;
    let when_quitting = Submenu::new(app, label(handle, "menu.whenQuitting"), true)?;
    for ((_, check), (_, _, key)) in on_quit_items.iter().zip(OnQuit::ALL) {
        when_quitting.append(check)?;
        texts.borrow_mut().push((key, Labelled::Check(check.clone())));
    }
    app.manage(OnQuitMenu(on_quit_items));

    let languages = app.state::<Languages>();
    let chosen_language = languages.chosen();
    let language_items = languages
        .packs()
        .iter()
        .map(|pack| {
            let check = CheckMenuItem::with_id(app, format!("language:{}", pack.id), pack_label(handle, pack), true, pack.id == chosen_language, None::<&str>)?;
            Ok((pack.id.clone(), check))
        })
        .collect::<tauri::Result<Vec<_>>>()?;
    let language = Submenu::new(app, label(handle, "menu.language"), true)?;
    for (_, check) in &language_items {
        language.append(check)?;
    }
    app.manage(LanguageMenu(language_items));

    let about = PredefinedMenuItem::about(app, Some(&label(handle, "menu.about")), Some(AboutMetadata {
        name: Some("LightUsher".into()),
        // "Beta" until version 1.0.
        version: Some({
            let version = &app.package_info().version;
            if version.major == 0 { languages.tf("menu.versionBeta", &[("version", &version.to_string())]) } else { version.to_string() }
        }),
        // Set once: the About window keeps the words of the language LightUsher started in.
        comments: Some(languages.t("menu.aboutComments")),
        credits: Some(languages.t("menu.aboutCredits")),
        copyright: Some("© 2026 Sam Okun".into()),
        icon: Some(tauri::include_image!("icons/icon.png")),
        ..Default::default()
    }))?;
    let hide = PredefinedMenuItem::hide(app, Some(&label(handle, "menu.hide")))?;
    let hide_others = PredefinedMenuItem::hide_others(app, Some(&label(handle, "menu.hideOthers")))?;
    let at_login = CheckMenuItem::with_id(app, "openAtLogin", label(handle, "menu.openAtLogin"), crate::login::state().is_some(), crate::login::state() == Some(crate::login::Login::On), None::<&str>)?;
    texts.borrow_mut().push(("menu.openAtLogin", Labelled::Check(at_login.clone())));
    let main = Submenu::with_items(
        app,
        "LightUsher",
        true,
        &[
            &about,
            &item("checkUpdates", "menu.checkUpdates", None)?,
            &item("saveReport", "menu.saveReport", None)?,
            &line()?,
            &hide,
            &hide_others,
            &line()?,
            &at_login,
            &when_quitting,
            &language,
            // Our own item: the standard one would quit without asking.
            &item("quit", "menu.quit", Some("Cmd+Q"))?,
        ],
    )?;
    let recent = Submenu::new(app, label(handle, "menu.openRecent"), true)?;
    app.manage(RecentMenu(recent.clone()));
    let close = PredefinedMenuItem::close_window(app, Some(&label(handle, "menu.closeWindow")))?;
    let file = Submenu::with_items(
        app,
        label(handle, "menu.file"),
        true,
        &[
            &item("new", "menu.new", Some("Cmd+N"))?,
            &item("open", "menu.open", Some("Cmd+O"))?,
            &recent,
            &line()?,
            &item("save", "menu.save", Some("Cmd+S"))?,
            &item("saveAs", "menu.saveAs", Some("Cmd+Shift+S"))?,
            &item("versions", "menu.versions", None)?,
            &line()?,
            &item("cueSheet", "menu.cueSheet", Some("Cmd+P"))?,
            &item("handover", "menu.handover", None)?,
            &line()?,
            &close,
        ],
    )?;
    quiet_edit_menu();
    remember_edit_titles(handle);
    let cut = PredefinedMenuItem::cut(app, Some(&label(handle, "menu.cut")))?;
    let copy = PredefinedMenuItem::copy(app, Some(&label(handle, "menu.copy")))?;
    let paste = PredefinedMenuItem::paste(app, Some(&label(handle, "menu.paste")))?;
    let select_all = PredefinedMenuItem::select_all(app, Some(&label(handle, "menu.selectAll")))?;
    let edit_title = languages.t("menu.edit");
    let edit = Submenu::with_items(
        app,
        // macOS fills any menu titled exactly "Edit" with Writing Tools, AutoFill (passwords, credit cards),
        // Start Dictation and Emoji & Symbols, none of which belong in a lighting app. A word joiner after the
        // title looks and reads the same, but is not that exact title.
        format!("{}\u{2060}", label(handle, "menu.edit")),
        true,
        &[
            &item("undo", "menu.undo", Some("Cmd+Z"))?,
            &item("redo", "menu.redo", Some("Cmd+Shift+Z"))?,
            &line()?,
            &cut,
            &copy,
            &paste,
            &select_all,
        ],
    )?;
    let minimize = PredefinedMenuItem::minimize(app, Some(&label(handle, "menu.minimize")))?;
    let fullscreen = PredefinedMenuItem::fullscreen(app, Some(&label(handle, "menu.fullscreen")))?;
    let window = Submenu::with_items(app, label(handle, "menu.window"), true, &[&item("service", "menu.service", None)?, &line()?, &minimize, &fullscreen])?;
    let help = Submenu::new(app, label(handle, "menu.help"), true)?;
    help.append(&item("example", "menu.example", None)?)?;
    help.append(&item("practice", "menu.practice", None)?)?;
    help.append(&line()?)?;
    for (id, text, _) in &GUIDES {
        help.append(&item(id, text, None)?)?;
    }
    app.set_menu(Menu::with_items(app, &[&main, &file, &edit, &window, &help])?)?;
    keep_edit_menu_plain(&edit_title);

    let status = Menu::with_items(
        app,
        &[
            &item("show", "menu.openWindow", None)?,
            &line()?,
            &item("blackout", "menu.blackout", None)?,
            &item("panic", "menu.panic", None)?,
            &line()?,
            &item("quit", "menu.quitAsk", None)?,
        ],
    )?;
    texts.borrow_mut().extend([
        ("menu.about", Labelled::Predefined(about)),
        ("menu.hide", Labelled::Predefined(hide)),
        ("menu.hideOthers", Labelled::Predefined(hide_others)),
        ("menu.whenQuitting", Labelled::Sub(when_quitting)),
        ("menu.language", Labelled::Sub(language)),
        ("menu.openRecent", Labelled::Sub(recent)),
        ("menu.file", Labelled::Sub(file)),
        ("menu.closeWindow", Labelled::Predefined(close)),
        ("menu.cut", Labelled::Predefined(cut)),
        ("menu.copy", Labelled::Predefined(copy)),
        ("menu.paste", Labelled::Predefined(paste)),
        ("menu.selectAll", Labelled::Predefined(select_all)),
        ("menu.edit", Labelled::Sub(edit)),
        ("menu.minimize", Labelled::Predefined(minimize)),
        ("menu.fullscreen", Labelled::Predefined(fullscreen)),
        ("menu.window", Labelled::Sub(window)),
        ("menu.help", Labelled::Sub(help)),
    ]);
    app.manage(AtLogin(at_login));
    app.manage(MenuTexts(texts.into_inner()));
    refresh_recent(handle);
    TrayIconBuilder::with_id("status")
        .icon_templated(tauri::include_image!("icons/tray.png"))
        .tooltip("LightUsher")
        .menu(&status)
        .build(app)?;
    Ok(())
}

/// Words beside the icon in the menu bar: the lights came loose, or a phone's message waits. Empty for none.
pub fn beside_icon(app: &AppHandle, words: &str) {
    if let Some(tray) = app.tray_by_id("status") {
        let _ = tray.set_title(Some(words));
    }
}

/// LightUsher > Language: uses the pack at once, in the menus, the window, the phone remote and the Mac's dialogs.
fn choose_language(app: &AppHandle, id: &str) {
    let languages = app.state::<Languages>();
    if !languages.choose(id) {
        return;
    }
    remember_edit_titles(app);
    for (key, item) in &app.state::<MenuTexts>().0 {
        let text = label(app, key);
        // The word joiner keeps macOS from filling the Edit menu, see `build`.
        item.set_text(&if *key == "menu.edit" { format!("{text}\u{2060}") } else { text });
    }
    let chosen = languages.chosen();
    for ((pack_id, check), pack) in app.state::<LanguageMenu>().0.iter().zip(languages.packs()) {
        let _ = check.set_checked(*pack_id == chosen);
        let _ = check.set_text(pack_label(app, pack));
    }
    refresh_recent(app);
    houselights_engine::web::set_phone_texts(languages.for_phone());
    let _ = app.emit("language", languages.for_window());
}

pub fn handle(app: &AppHandle, id: &str) {
    let perform = |action: Action| {
        let engine = app.state::<Arc<Engine>>();
        houselights_engine::journal::note(format!("Menu: {}", houselights_engine::journal::words(&action, &engine.show())));
        if let Err(error) = engine.perform(action) {
            eprintln!("menu action rejected: {error}");
        }
    };
    match id {
        "show" => show_window(app),
        "blackout" => perform(Action::Blackout { on: None }),
        "panic" => perform(Action::Panic),
        "quit" => ask_to_quit(app),
        _ if id.starts_with("guide:") => {
            if let Err(error) = crate::guides::open(app, id) {
                show_window(app);
                let _ = app.emit("notice", error);
            }
        }
        _ if id.starts_with("language:") => choose_language(app, &id["language:".len()..]),
        _ if OnQuit::ALL.iter().any(|(_, menu_id, _)| *menu_id == id) => {
            if let Some((choice, _, _)) = OnQuit::ALL.iter().find(|(_, menu_id, _)| *menu_id == id) {
                choice.save();
            }
            tick_on_quit(app);
        }
        "checkUpdates" => check_updates(app),
        "openAtLogin" => toggle_at_login(app),
        // Without the window's help: a report matters most when something is wrong.
        "saveReport" => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                if let Err(error) = crate::commands::save_report(app.clone()).await {
                    show_window(&app);
                    let _ = app.emit("notice", error);
                }
            });
        }
        "clearRecent" => {
            app.state::<ShowFiles>().clear_recent();
            refresh_recent(app);
        }
        // The UI handles these, because it may have a text field to undo in or unsaved input.
        "new" | "example" | "practice" | "open" | "save" | "saveAs" | "versions" | "cueSheet" | "handover" | "service" | "undo" | "redo" => {
            let _ = app.emit("menu", id);
        }
        _ if id.starts_with("recent:") => {
            let _ = app.emit("menu", id);
        }
        _ => {}
    }
}

/// LightUsher > Check for Updates…: the window's update dialog shows a newer version, or says this one is the newest
/// (in the window: a native alert from an app in the background can stay out of sight).
fn check_updates(app: &AppHandle) {
    use tauri_plugin_updater::UpdaterExt;
    show_window(app);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let found = match app.updater() {
            Ok(updater) => updater.check().await.map_err(|e| e.to_string()),
            Err(e) => Err(e.to_string()),
        };
        let answer = match found {
            Ok(Some(update)) => serde_json::json!({ "version": update.version, "notes": update.body.unwrap_or_default() }),
            Ok(None) => serde_json::json!({ "newest": app.package_info().version.to_string() }),
            Err(e) => serde_json::json!({ "error": e }),
        };
        let _ = app.emit("update", answer);
    });
}

/// File > Open Recent, rebuilt whenever the list changes.
pub struct RecentMenu(Submenu<Wry>);

pub fn refresh_recent(app: &AppHandle) {
    let (Some(menu), Some(files), Some(document)) =
        (app.try_state::<RecentMenu>(), app.try_state::<ShowFiles>(), app.try_state::<Document>())
    else {
        return;
    };
    let recent = files.info(&document.show()).recent;
    let menu = &menu.0;
    if let Ok(items) = menu.items() {
        for item in items {
            let _ = menu.remove(&item);
        }
    }
    for (i, file) in recent.iter().enumerate() {
        if let Ok(item) = MenuItem::with_id(app, format!("recent:{i}"), &file.name, true, None::<&str>) {
            let _ = menu.append(&item);
        }
    }
    if recent.is_empty() {
        if let Ok(item) = MenuItem::with_id(app, "noRecent", label(app, "menu.noRecent"), false, None::<&str>) {
            let _ = menu.append(&item);
        }
    } else {
        if let Ok(line) = PredefinedMenuItem::separator(app) {
            let _ = menu.append(&line);
        }
        if let Ok(item) = MenuItem::with_id(app, "clearRecent", label(app, "menu.clearRecent"), true, None::<&str>) {
            let _ = menu.append(&item);
        }
    }
}

/// With its window closed the app lives in the menu bar only, out of ProPresenter's way.
pub fn hide_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
    }
    let _ = app.set_activation_policy(ActivationPolicy::Accessory);
}

pub fn show_window(app: &AppHandle) {
    let _ = app.set_activation_policy(ActivationPolicy::Regular);
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

/// Asks before quitting, on the Mac's own alert, which works even while the window is hidden. Unless this Mac has a
/// saved choice (LightUsher > When Quitting), it asks whether to black out first, with an "Always do this" box.
/// Return keeps LightUsher running, so a stray Cmd+Q and Return mid-service changes nothing.
fn ask_to_quit(app: &AppHandle) {
    let handle = app.clone();
    // Run after the menu event has been handled, not inside it.
    let _ = app.run_on_main_thread(move || {
        use objc2::MainThreadMarker;
        use objc2_app_kit::{NSAlert, NSAlertFirstButtonReturn, NSAlertSecondButtonReturn, NSAlertStyle, NSApplication, NSControlStateValueOn};
        use objc2_foundation::NSString;

        let Some(mtm) = MainThreadMarker::new() else { return };
        #[allow(deprecated)] // `activate` needs macOS 14; this works on every version the app supports.
        NSApplication::sharedApplication(mtm).activateIgnoringOtherApps(true);
        let alert = NSAlert::new(mtm);
        alert.setAlertStyle(NSAlertStyle::Warning);
        let saved = OnQuit::saved();
        let languages = handle.state::<Languages>();
        let text = |key: &str| NSString::from_str(&languages.t(key));
        // A panel cut off while its program goes in over USB does not start again by itself.
        let installing = handle.state::<houselights_engine::panel::Panels>().installs().values().any(|job| !job.done);
        let about = |key: &str| {
            let words = languages.t(key);
            NSString::from_str(&if installing { format!("{}\n\n{words}", languages.t("quit.panels")) } else { words })
        };
        let quit_with = match saved {
            OnQuit::Ask => {
                alert.setMessageText(&text("quit.askTitle"));
                alert.setInformativeText(&about("quit.askText"));
                alert.addButtonWithTitle(&text("quit.keepRunning"));
                alert.addButtonWithTitle(&text("quit.blackOutAndQuit"));
                alert.addButtonWithTitle(&text("quit.quitLightsStayOn"));
                alert.setShowsSuppressionButton(true);
                if let Some(always) = alert.suppressionButton() {
                    always.setTitle(&text("quit.always"));
                }
                let answer = alert.runModal();
                let choice = if answer == NSAlertFirstButtonReturn {
                    return;
                } else if answer == NSAlertSecondButtonReturn {
                    OnQuit::Blackout
                } else {
                    OnQuit::LeaveOn
                };
                if alert.suppressionButton().is_some_and(|always| always.state() == NSControlStateValueOn) {
                    choice.save();
                    tick_on_quit(&handle);
                }
                choice
            }
            saved => {
                alert.setMessageText(&text("quit.title"));
                alert.setInformativeText(&about(if saved == OnQuit::Blackout { "quit.textBlackout" } else { "quit.textLeaveOn" }));
                alert.addButtonWithTitle(&text("quit.keepRunning"));
                alert.addButtonWithTitle(&text(if saved == OnQuit::Blackout { "quit.blackOutAndQuit" } else { "quit.quit" }));
                if alert.runModal() != NSAlertSecondButtonReturn {
                    return;
                }
                saved
            }
        };
        quit(&handle, quit_with == OnQuit::Blackout);
    });
}

/// Quits, blacking out first if asked: the blackout is done by the engine and sent out before LightUsher closes, and
/// the interface then holds the dark look. If the blackout could not be done, LightUsher stays open and says so,
/// rather than leaving the lights on when someone asked for them off. Saves on the way out, see `RunEvent::Exit`.
fn quit(app: &AppHandle, blackout: bool) {
    if !blackout {
        app.exit(0);
        return;
    }
    let handle = app.clone();
    // Off the main thread: waiting here must not hold up the window or the menus.
    let _ = std::thread::Builder::new().name("blackout-then-quit".into()).spawn(move || {
        use std::time::{Duration, Instant};
        let engine = handle.state::<Arc<Engine>>();
        if let Err(error) = engine.perform_by(Action::Blackout { on: Some(true) }, Instant::now() + Duration::from_millis(500)) {
            eprintln!("blackout before quitting: {error}");
            could_not_black_out(&handle);
            return;
        }
        engine.go_dark();
        // Until the dark frame has gone out on every connected output (the interface and any second output): two
        // more frames from now, at 40 a second. An output that is not connected sends nothing and holds whatever it
        // last had, so it is not waited for. If a connected output stops sending, LightUsher stays open and says
        // so, rather than quitting with the lights on (review 7).
        let connected = |c: &houselights_engine::Connection| matches!(c, houselights_engine::Connection::Connected { .. });
        let start = engine.status();
        let primary = connected(&start.connection).then_some(start.frames_sent);
        let mirror = start.mirror.as_ref().filter(|m| connected(&m.connection)).map(|m| m.frames_sent);
        let until = Instant::now() + Duration::from_secs(1);
        loop {
            let now = engine.status();
            let primary_done = primary.is_none_or(|sent| now.frames_sent >= sent + 2);
            let mirror_done = mirror.is_none_or(|sent| now.mirror.as_ref().is_some_and(|m| m.frames_sent >= sent + 2));
            if engine.live().blackout && primary_done && mirror_done {
                break;
            }
            if Instant::now() >= until {
                eprintln!("blackout before quitting: the dark look was not confirmed sent within a second");
                could_not_black_out(&handle);
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        handle.exit(0);
    });
}

/// Black Out and Quit could not black out: LightUsher keeps running, and says so on the Mac's own alert.
fn could_not_black_out(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        use objc2::MainThreadMarker;
        use objc2_app_kit::{NSAlert, NSAlertStyle, NSApplication};
        use objc2_foundation::NSString;

        let Some(mtm) = MainThreadMarker::new() else { return };
        #[allow(deprecated)] // `activate` needs macOS 14; this works on every version the app supports.
        NSApplication::sharedApplication(mtm).activateIgnoringOtherApps(true);
        let languages = handle.state::<Languages>();
        let alert = NSAlert::new(mtm);
        alert.setAlertStyle(NSAlertStyle::Warning);
        alert.setMessageText(&NSString::from_str(&languages.t("quit.blackoutFailed")));
        alert.setInformativeText(&NSString::from_str(&languages.t("quit.blackoutFailedText")));
        alert.addButtonWithTitle(&NSString::from_str(&languages.t("quit.ok")));
        alert.runModal();
    });
}
