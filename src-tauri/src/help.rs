//! Help > LightUsher Help: the tutorial, the guides and a page for each screen, with a search, in a window of its own. The pages are inside the
//! app (static/help, made by scripts/help.py), so they fit this version and need no internet.

use tauri::{AppHandle, Manager, Url, WebviewUrl, WebviewWindowBuilder};

use crate::i18n::Languages;

const WINDOW: &str = "help";

/// In English and Spanish; every other language gets the English pages. Only names of topics: the rest of an address is not taken along.
fn page(language: &str, version: &str, topic: &str) -> String {
    let file = if language.starts_with("es") { "es" } else { "index" };
    let topic: String = topic.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
    format!("help/{file}.html?v={version}#{topic}")
}

/// Opens it, or brings it to the front, at a topic; without one at the beginning.
pub fn open(app: &AppHandle, topic: &str) -> Result<(), String> {
    let languages = app.state::<Languages>();
    let page = page(&languages.chosen(), &app.package_info().version.to_string(), topic);
    let failed = |e: String| format!("Could not open the help: {e}");
    if let Some(window) = app.get_webview_window(WINDOW) {
        let now = window.url().map_err(|e| failed(e.to_string()))?;
        // Another language was chosen since it was opened: the same topic in that one.
        let other_language = !now.path().ends_with(page.split('?').next().unwrap_or_default());
        if !topic.is_empty() || other_language {
            let page = if topic.is_empty() { crate::help::page(&languages.chosen(), &app.package_info().version.to_string(), now.fragment().unwrap_or_default()) } else { page };
            let _ = window.set_title(&languages.t("help.menu"));
            let to = now.join(&format!("/{page}")).map_err(|e| failed(e.to_string()))?;
            window.navigate(to).map_err(|e| failed(e.to_string()))?;
        }
        let _ = window.unminimize();
        return window.set_focus().map_err(|e| failed(e.to_string()));
    }
    WebviewWindowBuilder::new(app, WINDOW, WebviewUrl::App(page.into()))
        .title(languages.t("help.menu"))
        .inner_size(980.0, 720.0)
        .min_inner_size(420.0, 400.0)
        .on_navigation(is_help)
        .build()
        .map(|_| ())
        .map_err(|e| failed(e.to_string()))
}

/// Nothing but the help is ever shown in its window.
fn is_help(url: &Url) -> bool {
    matches!((url.scheme(), url.host_str()), ("tauri", Some("localhost")) | ("http", Some("localhost" | "127.0.0.1"))) && url.path().starts_with("/help/")
}

/// Edit > Undo and Redo while the help window is in front: for what was typed in its search. False when another window is.
pub fn takes(app: &AppHandle, command: &str) -> bool {
    let Some(window) = app.get_webview_window(WINDOW).filter(|w| w.is_focused().unwrap_or(false)) else { return false };
    let _ = window.eval(if command == "undo" { "document.execCommand('undo')" } else { "document.execCommand('redo')" });
    true
}

pub fn close(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(WINDOW) {
        let _ = window.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_topic_opens_in_the_right_language_and_nothing_else_does() {
        assert_eq!(page("es", "1.2.3", "live"), "help/es.html?v=1.2.3#live");
        assert_eq!(page("ko", "1.2.3", "step-3"), "help/index.html?v=1.2.3#step-3");
        assert_eq!(page("en", "1.2.3", "../x?y#z"), "help/index.html?v=1.2.3#xyz");
        assert!(is_help(&"tauri://localhost/help/index.html#live".parse().unwrap()));
        for other in ["https://example.com/help/index.html", "tauri://localhost/index.html", "file:///help/index.html"] {
            assert!(!is_help(&other.parse().unwrap()), "{other}");
        }
    }

    /// Every screen's "?" has its page, in both languages.
    #[test]
    fn the_pages_are_there() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../static/help");
        for file in ["index.html", "es.html"] {
            let text = std::fs::read_to_string(folder.join(file)).unwrap();
            for topic in ["live", "stage", "building", "patch", "devices", "remote", "monitor", "service-view"] {
                assert!(text.contains(&format!("\"{topic}\"")), "{file} has no {topic}");
            }
        }
    }
}
