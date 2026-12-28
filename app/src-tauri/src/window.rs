//! The main window.

use tauri::utils::config::WindowConfig;
use tauri::webview::NewWindowResponse;
use tauri::{AppHandle, Manager, Url, WebviewUrl, WebviewWindowBuilder};

pub(crate) const MAIN_WINDOW: &str = "main";

type BoxedError = Box<dyn std::error::Error>;

/// Opens the main window as `tauri.conf.json` describes it. It may only show the app's own pages
/// and never opens another window. In UI tests (feature `ui-bridge`) it stays hidden and blank:
/// a browser shows the UI instead.
pub(crate) fn create_main(app: &AppHandle) -> Result<(), BoxedError> {
    let mut config = main_config(app)?.clone();
    if cfg!(feature = "ui-bridge") {
        config.visible = false;
        config.url = WebviewUrl::External(Url::parse("about:blank")?);
    }
    let mut origins = vec![Url::parse(if cfg!(windows) {
        "http://tauri.localhost/"
    } else {
        "tauri://localhost/"
    })?];
    // Only a build that loads the dev server may show it; a bundled debug build must not.
    if tauri::is_dev() {
        origins.extend(app.config().build.dev_url.clone());
    }
    WebviewWindowBuilder::from_config(app, &config)?
        .on_navigation(move |url| navigation_allowed(url, &origins))
        .on_new_window(|_, _| NewWindowResponse::Deny)
        .build()?;
    Ok(())
}

fn main_config(app: &AppHandle) -> Result<&WindowConfig, BoxedError> {
    app.config()
        .app
        .windows
        .iter()
        .find(|window| window.label == MAIN_WINDOW)
        .ok_or_else(|| "tauri.conf.json has no main window".into())
}

/// Whether the window may navigate to `url`: one of `origins` (scheme, host and port all equal)
/// or a blank page.
fn navigation_allowed(url: &Url, origins: &[Url]) -> bool {
    url.as_str() == "about:blank"
        || origins.iter().any(|origin| {
            url.scheme() == origin.scheme()
                && url.host_str() == origin.host_str()
                && url.port_or_known_default() == origin.port_or_known_default()
        })
}

/// Brings the window to the front, for a second start of the app.
pub(crate) fn focus_main(app: &AppHandle) {
    let Some(window) = app.get_webview_window(MAIN_WINDOW) else {
        return;
    };
    // Nothing depends on it: at worst the user clicks the window.
    let _ = window.show();
    let _ = window.unminimize();
    let _ = window.set_focus();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_shows_only_the_apps_own_pages() {
        let origins = [Url::parse("tauri://localhost/").unwrap()];
        let allowed = |url: &str| navigation_allowed(&Url::parse(url).unwrap(), &origins);
        assert!(allowed("tauri://localhost/index.html"));
        assert!(allowed("about:blank"));
        assert!(!allowed("https://example.org/"));
        assert!(!allowed("http://localhost/"));
        assert!(!allowed("tauri://elsewhere/"));
    }
}
