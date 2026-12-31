use tauri::{AppHandle, LogicalPosition, Monitor, WebviewWindow};

pub fn position_overlay(app: &AppHandle, window: &WebviewWindow) -> tauri::Result<()> {
    let monitor = target_monitor(app, window)?;
    let scale = monitor.scale_factor();
    let work = monitor.work_area();
    let win = window.outer_size()?.to_logical::<f64>(scale);
    let work_x = work.position.x as f64 / scale;
    let work_y = work.position.y as f64 / scale;
    let work_w = work.size.width as f64 / scale;
    let work_h = work.size.height as f64 / scale;
    let x = work_x + (work_w - win.width) / 2.0;
    let y = work_y + work_h - win.height - 12.0;
    window.set_position(tauri::Position::Logical(LogicalPosition::new(x, y)))?;
    Ok(())
}

fn target_monitor(app: &AppHandle, window: &WebviewWindow) -> tauri::Result<Monitor> {
    if let Some((x, y)) = focused_window_point()
        && let Some(monitor) = app.monitor_from_point(x, y)?
    {
        return Ok(monitor);
    }
    if let Ok(cursor) = app.cursor_position()
        && let Some(monitor) = app.monitor_from_point(cursor.x, cursor.y)?
    {
        return Ok(monitor);
    }
    window
        .current_monitor()?
        .or(window.primary_monitor()?)
        .ok_or(tauri::Error::InvalidWindowHandle)
}

fn focused_window_point() -> Option<(f64, f64)> {
    #[cfg(target_os = "macos")]
    {
        crate::macos::focused_screen::focused_window_center()
    }
    #[cfg(target_os = "windows")]
    {
        crate::windows::focused_screen::focused_window_center()
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        crate::linux::focused_screen::focused_window_center()
    }
}