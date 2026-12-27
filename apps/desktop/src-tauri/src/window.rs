//! The window, which opens where the user left it.

use std::path::Path;

use tauri::{App, Result, WebviewWindow, WebviewWindowBuilder};
use tauri_plugin_window_state::{Builder, StateFlags};

pub fn open(app: &App, data: &Path) -> Result<()> {
    // The plugin has a folder of its own, which it leaves for a whole path.
    let file = data.join("window.json");
    let place = StateFlags::SIZE | StateFlags::POSITION | StateFlags::MAXIMIZED;
    let plugin = Builder::new().with_state_flags(place);
    let plugin = plugin.with_filename(file.to_string_lossy()).build();
    app.handle().plugin(plugin)?;
    let config = &app.config().app.windows[0];
    // Nobody should see it jump to its place. Whoever changes a document pastes from a menu too, and is not asked then
    // whether Fuku may do that.
    let window = WebviewWindowBuilder::from_config(app.handle(), config)?
        .enable_clipboard_access()
        .visible(false)
        .build()?;
    if !fits(&window).unwrap_or(true) {
        window.maximize()?;
    }
    window.show()?;
    window.set_focus()
}

/// Whether all of it is in sight. Small screens, or another one than the last time, have less room.
fn fits(window: &WebviewWindow) -> Result<bool> {
    let Some(monitor) = window.current_monitor()? else {
        return Ok(true);
    };
    let (size, room) = (window.outer_size()?, monitor.work_area().size);
    Ok(size.width <= room.width && size.height <= room.height)
}
