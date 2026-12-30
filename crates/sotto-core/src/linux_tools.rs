use std::path::PathBuf;
use std::process::Command;

fn path_has(binary: &str) -> bool {
    let Some(path) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&path).any(|dir| dir.join(binary).is_file())
}

pub enum X11ClipboardTool {
    Xclip,
    Xsel,
}

impl X11ClipboardTool {
    pub fn detect() -> Option<X11ClipboardTool> {
        if path_has("xclip") {
            Some(X11ClipboardTool::Xclip)
        } else if path_has("xsel") {
            Some(X11ClipboardTool::Xsel)
        } else {
            None
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            X11ClipboardTool::Xclip => "xclip",
            X11ClipboardTool::Xsel => "xsel",
        }
    }
}

pub enum WaylandPasteTool {
    Wtype,
    Ydotool,
    WlClipboard,
}

impl WaylandPasteTool {
    pub fn ordered_chain() -> Vec<WaylandPasteTool> {
        let mut out = Vec::new();
        if path_has("wtype") {
            out.push(WaylandPasteTool::Wtype);
        }
        if path_has("ydotool") {
            out.push(WaylandPasteTool::Ydotool);
        }
        if path_has("wl-copy") && path_has("wl-paste") && path_has("wtype") {
            out.push(WaylandPasteTool::WlClipboard);
        }
        out
    }
}

pub fn run_capture(cmd: &str, args: &[&str]) -> Result<Vec<u8>, String> {
    let output = Command::new(cmd)
        .args(args)
        .output()
        .map_err(|e| format!("{cmd}: {e}"))?;
    if !output.status.success() {
        return Err(format!("{cmd} exited with {}", output.status));
    }
    Ok(output.stdout)
}

pub fn run_write_stdin(cmd: &str, args: &[&str], data: &str) -> Result<(), String> {
    use std::io::Write;
    use std::process::Stdio;
    let mut child = Command::new(cmd)
        .args(args)
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{cmd}: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(data.as_bytes())
            .map_err(|e| format!("{cmd} stdin: {e}"))?;
    }
    let status = child.wait().map_err(|e| format!("{cmd}: {e}"))?;
    if !status.success() {
        return Err(format!("{cmd} exited with {status}"));
    }
    Ok(())
}

pub fn which_path(binary: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).find_map(|dir| {
        let full = dir.join(binary);
        full.is_file().then_some(full)
    })
}