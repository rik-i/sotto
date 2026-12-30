use tauri::{LogicalPosition, WebviewWindow};

/// Bottom-center on the window's current monitor, inset from the bottom edge.
pub fn position_overlay_bottom_center(window: &WebviewWindow) -> tauri::Result<()> {
    let monitor = match window.current_monitor()? {
        Some(monitor) => monitor,
        None => window
            .primary_monitor()?
            .ok_or(tauri::Error::InvalidWindowHandle)?,
    };
    let scale = monitor.scale_factor();
    let mon_pos = monitor.position();
    let mon_size = monitor.size();
    let win = window
        .outer_size()?
        .to_logical::<f64>(scale);
    let x = mon_pos.x as f64 / scale + (mon_size.width as f64 / scale - win.width) / 2.0;
    let y = mon_pos.y as f64 / scale + mon_size.height as f64 / scale - win.height - 40.0;
    window.set_position(tauri::Position::Logical(LogicalPosition::new(x, y)))?;
    Ok(())
}