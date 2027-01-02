# Building Sotto on Windows and Linux

[Русский](ru/platform-build.md)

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

Tauri 2 links against WebKitGTK **4.1**, so the build host needs Debian 12 (bookworm) or Ubuntu 22.04+ (or an Astra Linux release based on them). Build on the oldest base you plan to support: a binary built on a newer glibc will not start on an older one.

```sh
# deps (Debian/Ubuntu-ish)
sudo apt install build-essential curl wget file libssl-dev libgtk-3-dev \
  libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev \
  patchelf libasound2-dev xclip   # xclip or xsel required for paste

cd crates/sotto-app/src-tauri
export TAURI_SIGNING_PRIVATE_KEY="$(cat ../../../.updater/sotto-updater.key)"
export TAURI_SIGNING_PRIVATE_KEY_PASSWORD="<key password or empty>"
cargo tauri build --bundles deb
```

The signing key is required because `createUpdaterArtifacts` is enabled; `--bundles deb` avoids AppImage/RPM tooling. The package lands in `target/release/bundle/deb/`. The updater plugin can install `.deb` updates (via `pkexec`, then zenity/kdialog, then `sudo`); if privilege escalation is blocked, the settings window offers **Download manually**.

**Astra Linux:** `.deb` requires `libwebkit2gtk-4.1-0` on the target. Astra on a Debian 12 base works; Astra 1.7 (Debian 10) has only WebKitGTK 4.0, so build there only if the 4.1 package is available in its repositories or backported. See [Building for Astra Linux 1.7](astra-build.md).

On **X11**, global hotkeys use `global-hotkey`, paste uses `xclip`/`xsel` plus in-process XTest Shift+Insert, with clipboard and primary-selection snapshot/restore. Bare **Escape** is grabbed for the recording duration; grab failure falls back to settings-local Esc. Autostart writes `~/.config/autostart/*.desktop`.

## Linux / Wayland

Same build as X11. Runtime behavior differs:

- Overlay is disabled (tray carries state).
- Global Esc is not captured; cancel via tray, settings (focused), or `sotto --cancel`.
- Paste tries `wtype`, then `ydotool`, then `wl-copy`/`wl-paste` + `wtype` Ctrl+V.
- On Wayland the app tries **xdg-desktop-portal GlobalShortcuts** (`ashpd`) first; on success, PTT/toggle come from the portal consent UI. If the portal is unavailable, the status notice points at `sotto --toggle` / `sotto --cancel` desktop bindings.

## Manual verification

See [scripts/manual-platform-check.sh](../scripts/manual-platform-check.sh) (or [docs/ru/manual-check.md](ru/manual-check.md)) — same checklist as macOS manual dictation checks, adapted per platform.