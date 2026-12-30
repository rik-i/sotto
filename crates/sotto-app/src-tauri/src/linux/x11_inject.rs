use std::process::Command;

pub fn send_shift_insert() -> Result<bool, String> {
    let status = Command::new("xdotool")
        .args(["key", "shift+Insert"])
        .status()
        .map_err(|e| format!("xdotool: {e}"))?;
    Ok(status.success())
}