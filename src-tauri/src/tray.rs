//! The tray icon is Miftah's home while the window is closed (F2, F7).

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Wry};

use crate::i18n::{self, Lang};
use crate::window;

const ID: &str = "main";
const OPEN: &str = "open";
const QUIT: &str = "quit";

fn menu(app: &AppHandle, lang: Lang) -> tauri::Result<Menu<Wry>> {
    Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, OPEN, i18n::text(lang, "tray.open"), true, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, QUIT, i18n::text(lang, "tray.quit"), true, None::<&str>)?,
        ],
    )
}

pub fn create(app: &AppHandle, lang: Lang) -> tauri::Result<()> {
    let mut builder = TrayIconBuilder::with_id(ID)
        .menu(&menu(app, lang)?)
        .show_menu_on_left_click(false)
        .tooltip(i18n::text(lang, "app.name"))
        .on_menu_event(|app, event| match event.id().as_ref() {
            OPEN => window::show(app),
            QUIT => app.exit(0),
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

/// Re-labels the tray after a language change.
pub fn relabel(app: &AppHandle, lang: Lang) {
    if let Some(tray) = app.tray_by_id(ID) {
        if let Ok(menu) = menu(app, lang) {
            let _ = tray.set_menu(Some(menu));
        }
        let _ = tray.set_tooltip(Some(i18n::text(lang, "app.name")));
    }
}
