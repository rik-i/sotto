# Building Sotto on Windows and Linux

macOS is the primary dev target; release builds for other desktops use the same workspace.

## Windows

```powershell
rustup target add x86_64-pc-windows-msvc
cd crates/sotto-app/src-tauri
cargo tauri build --target x86_64-pc-windows-msvc
```

The tray app uses `global-hotkey` with defaults **Ctrl+Shift+Space** (PTT) and **Ctrl+Alt+Space** (toggle). Paste sends **Ctrl+V** via `SendInput`. Esc during recording uses a low-level keyboard hook (no extra permission). Autostart is handled by `tauri-plugin-autostart` (registry `Run` key) when enabled in settings.

**Limitation:** an unelevated Sotto cannot inject into elevated (admin) windows (UIPI); paste fails silently.

## Linux / X11

```sh
# deps (Debian/Ubuntu-ish)
sudo apt install libayatana-appindicator3-dev librsvg2-dev patchelf \
  libasound2-dev libxdo-dev xclip   # xclip or xsel required for paste

cd crates/sotto-app/src-tauri
cargo tauri build
```

On **X11**, global hotkeys use `global-hotkey`, paste uses `xclip`/`xsel` + `xdotool key shift+Insert` (or `xdotool` must be on `PATH`), with clipboard and primary-selection snapshot/restore. Bare **Escape** is grabbed for the recording duration; grab failure falls back to settings-local Esc. Autostart writes `~/.config/autostart/*.desktop`.

## Linux / Wayland

Same build as X11. Runtime behavior differs:

- Overlay is disabled (tray carries state).
- Global Esc is not captured; cancel via tray, settings (focused), or `sotto --cancel`.
- Paste tries `wtype`, then `ydotool`, then `wl-copy`/`wl-paste` + `wtype` Ctrl+V.
- On Wayland the app tries **xdg-desktop-portal GlobalShortcuts** (`ashpd`) first; on success, PTT/toggle come from the portal consent UI. If the portal is unavailable, registration falls back to `global-hotkey` and the status notice points at `sotto --toggle` / `sotto --cancel` desktop bindings.

## Manual verification

See [scripts/manual-platform-check.sh](/Users/roman/Documents/rik/src/sotto/scripts/manual-platform-check.sh) — same checklist as macOS manual dictation checks, adapted per platform.