//! The tray icon is Miftah's home while the window is closed (F2, F7).

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

use crate::i18n::{self, Lang};
use crate::{AppState, shortcut, updates, window};

const ID: &str = "main";
const OPEN: &str = "open";
const PAUSE: &str = "pause";
const QUIT: &str = "quit";
const UPDATE: &str = "update";

/// Whether Miftah is turned off (FR-6.2).
fn paused(app: &AppHandle) -> bool {
    app.try_state::<AppState>()
        .is_some_and(|state| state.settings().paused)
}

fn menu(app: &AppHandle, lang: Lang) -> tauri::Result<Menu<Wry>> {
    let pause = if paused(app) {
        "tray.resume"
    } else {
        "tray.pause"
    };
    let menu = Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, OPEN, i18n::text(lang, "tray.open"), true, None::<&str>)?,
            &MenuItem::with_id(app, PAUSE, i18n::text(lang, pause), true, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, QUIT, i18n::text(lang, "tray.quit"), true, None::<&str>)?,
        ],
    )?;
    // A downloaded update offers itself at the top (S70).
    if updates::status(app).offers_restart() {
        let restart = i18n::text(lang, "tray.update");
        menu.prepend(&MenuItem::with_id(
            app,
            UPDATE,
            restart,
            true,
            None::<&str>,
        )?)?;
    }
    Ok(menu)
}

/// The tooltip says when Miftah is off.
fn tooltip(app: &AppHandle, lang: Lang) -> String {
    let key = if paused(app) {
        "tray.pausedTooltip"
    } else {
        "app.name"
    };
    i18n::text(lang, key)
}

/// Hides the tray icon before Miftah exits to update, so none is left behind (S70), and shows it
/// again if the installer failed to start (S71). The icon is kept, not created again: its menu
/// handler is registered app-wide, so a second icon would run every menu click twice. Waits for
/// the main thread, where the icon lives.
pub fn set_visible(app: &AppHandle, visible: bool) {
    if let Some(tray) = app.tray_by_id(ID) {
        let _ = tray.set_visible(visible);
    }
}

/// Creates the tray icon, once at startup.
pub fn create(app: &AppHandle, lang: Lang) -> tauri::Result<()> {
    let mut builder = TrayIconBuilder::with_id(ID)
        .menu(&menu(app, lang)?)
        .show_menu_on_left_click(false)
        .tooltip(tooltip(app, lang))
        .on_menu_event(|app, event| match event.id().as_ref() {
            OPEN => window::show(app),
            // A failed save changes nothing, and the menu keeps offering the same item.
            PAUSE => {
                let _ = shortcut::set_paused(app, !paused(app));
            }
            QUIT => app.exit(0),
            // Downloads and installs it, and exits; if a step fails, Miftah keeps running.
            UPDATE => updates::restart(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                window::show(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

/// Re-labels the tray after a language change, or Miftah being turned off or on.
pub fn relabel(app: &AppHandle, lang: Lang) {
    if let Some(tray) = app.tray_by_id(ID) {
        if let Ok(menu) = menu(app, lang) {
            let _ = tray.set_menu(Some(menu));
        }
        let _ = tray.set_tooltip(Some(tooltip(app, lang)));
    }
}
