# Sotto overview

[Русский](ru/overview.md)

Tray app for local dictation on TinyASR language packs. The `en-ru-uk` pack and the VAD/LID models download on first launch; other language packs are downloaded on demand from Settings or the tray Language menu, and recognition stays on-device. The transcript is pasted into whichever window had focus when paste runs.

## Usage

1. Launch — tray icon; status window on first launch or on error.
2. **Push-to-talk** default **Ctrl+Shift+Space**: hold to record, release to stop and paste.
3. **Toggle** default **Ctrl+Option+Space** on macOS, **Ctrl+Alt+Space** on Windows/Linux: press to start, press again to stop and paste.
4. **Esc** during recording cancels without paste (global where the OS allows; on Wayland use tray cancel, focused settings, or `sotto --cancel`).
5. Recognition language (any catalog language or automatic detection) and shortcuts live in settings; UI language is English or Russian. Automatic detection uses TinyLID; if the detected language's pack is not installed, the status window explains how to download it and nothing is recognized.

## Windows and tray

- **Status** — phase (model load, recording, transcribing, pasting, error), partial text, notices (Wayland, local Esc, etc.).
- **Settings** — tabs: General (interface language, theme, append space, sounds, overlay, autostart, log transcript switch, logs/reset/GitHub buttons, updates with progress bar and manual download fallback), Languages (recognition language, language packs list with download/delete and cancellable progress), Dictation (microphone with a level meter, test dictation), Shortcuts. On macOS missing microphone/Accessibility permissions are shown in General with buttons to open System Settings; on Linux a missing `xclip`/`xsel` (or `wtype`/`ydotool`) is shown under the microphone selector.
- **Tray** — status, settings, recognition language submenu (Automatic detection, Recent, All languages; uninstalled packs are marked and downloaded on selection), toggle, cancel, paste last transcript, quit.

Tray glyph: teal at rest, amber while recording/transcribing/pasting, red on error.

## Overlay

When enabled, a small click-through pill at the bottom of the screen during dictation: state dot, spectrum bars, last partial words, auto-language badge. On Wayland the overlay may be unavailable — tray carries state.

## Paste and clipboard

Committed text gets an optional trailing space. Paste targets the focused app; the previous clipboard snapshot restores unless the user copied something else during the settle delay (~500 ms). Failed injection leaves the transcript on the clipboard and shows an error.

Paste is skipped when a Sotto settings window is focused; the transcript is still placed on the clipboard.

## CLI and single instance

A second launch with no args wakes the running instance and shows status. Arguments:

| Argument | Behavior |
|----------|----------|
| `--toggle` | Tray-like toggle; cold start runs the app and toggles after models load |
| `--cancel` | Cancel recording; no-op if no instance |
| `--paste-last` | Paste the last committed transcript again |
| `--autostart` | Login launch without auto-showing status unless error |

## Permissions and tooling (short)

| Platform | For full behavior |
|----------|-------------------|
| **macOS** | Microphone; Accessibility for paste and global Esc; notifications optional |
| **Windows** | Cannot paste into elevated windows (UIPI) from an unelevated process |
| **Linux X11** | `xclip` or `xsel`; in-process XTest for Shift+Insert |
| **Linux Wayland** | Portal GlobalShortcuts and/or desktop bindings for `sotto --toggle` / `--cancel`; paste via `wtype`, `ydotool`, or `wl-copy`+`wtype` |

## Autostart

Settings toggle: macOS login item (SMAppService), Windows registry Run, Linux `~/.config/autostart/*.desktop`.

## Logs

Under app data `logs/` (button in settings). Entries carry microsecond timestamps and per-stage timings (microphone open, first partial, recognition finish, paste). Logs never contain audio. The final transcript text is logged only while **Write dictation text to the log** is on (default); with it off only lengths and language are recorded. Logs rotate automatically: up to 5 files of 2 MB each.

## Updates

Settings → General → Updates checks the latest GitHub release, shows a progress bar while downloading, verifies the minisign signature and installs the update (NSIS on Windows, app bundle on macOS, `.deb` on Linux). Errors are localized by kind (network, signature, administrator rights); a **Download manually** button opens the release page as a fallback.

## Build and manual check

- [Windows / Linux build](platform-build.md)
- [Manual checklist (RU)](ru/manual-check.md) · [EN script](../scripts/manual-platform-check.sh)