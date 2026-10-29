//! Miftah desktop app: wires the Windows platform layer, settings, tray and UI
//! around the pure logic in `miftah-core`.

/// Starts Miftah and blocks until it exits.
///
/// # Panics
///
/// Panics if the Tauri runtime cannot start, for example when the `WebView2` runtime is missing.
pub fn run() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("Miftah failed to start");
}
