# Sotto overview

[Русский](ru/overview.md)

Tray app for local dictation on the TinyASR `en-ru-uk` pack. Models download on first launch; recognition stays on-device afterward. The transcript is pasted into whichever window had focus when paste runs.

## Usage

1. Launch — tray icon; status window on first launch or on error.
2. **Push-to-talk** default **Ctrl+Shift+Space**: hold to record, release to stop and paste.
3. **Toggle** default **Ctrl+Option+Space** on macOS, **Ctrl+Alt+Space** on Windows/Linux: press to start, press again to stop and paste.
4. **Esc** during recording cancels without paste (global where the OS allows; on Wayland use tray cancel, focused settings, or `sotto --cancel`).
5. Recognition language and shortcuts live in settings; UI language is English or Russian.

## Windows and tray

- **Status** — phase (model load, recording, transcribing, pasting, error), partial text, notices (Wayland, local Esc, etc.).
- **Settings** — tabs: General (recognition and interface language, append space, sounds, overlay, autostart), Dictation (microphone with a level meter, test dictation), Shortcuts, Replacements; open logs folder.
- **Tray** — status, settings, recognition language submenu, toggle, cancel, paste last transcript, quit.

Tray glyph: template idle, teal while recording, red on error.

## Overlay

When enabled, a small click-through pill at the bottom of the screen during dictation: state dot, spectrum bars, last partial words, auto-language badge. On Wayland the overlay may be unavailable — tray carries state.

## Paste and clipboard

Committed text runs through configured replacements and optional trailing space. Paste targets the focused app; the previous clipboard snapshot restores unless the user copied something else during the settle delay (~500 ms). Failed injection leaves the transcript on the clipboard and shows an error.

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

Under app data `logs/` (button in settings). Entries carry microsecond timestamps and per-stage timings (microphone open, first partial, recognition finish, paste). Logs never contain audio; the final transcript text is logged for each dictation.

## Build and manual check

- [Windows / Linux build](platform-build.md)
- [Manual checklist (RU)](ru/manual-check.md) · [EN script](../scripts/manual-platform-check.sh)