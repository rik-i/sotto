# Sotto

[Русский](README.ru.md)

Desktop dictation on TinyASR: press a shortcut, speak, and the transcript is pasted into
the focused window. Tray app built with Tauri 2 for macOS, Windows, and Linux; recognition
runs on-device after the models are downloaded on first launch.

- Two global shortcuts: **push-to-talk** (hold while speaking) and **toggle** (press to
  start, press again to stop); **Esc** cancels a recording.
- Recording overlay: a small click-through pill at the bottom of the screen with a state
  dot, FFT spectrum bars, the last partial words, and a language badge.
- Settings window with tabs: **General** (interface language, theme, append space, sounds,
  overlay, autostart), **Languages** (recognition language, language packs with download and
  delete buttons, progress with cancel), **Dictation** (microphone with a level meter and a
  test-dictation button), **Shortcuts**.
- Tray menu: status, settings, recognition-language submenu, toggle, cancel, paste last
  transcript, quit.
- Clipboard snapshot/restore around paste, sound cues, notifications, autostart, logs,
  single-instance CLI (`--toggle`, `--cancel`, `--paste-last`, `--autostart`).
- Recognition languages: any TinyASR language pack (94 language codes in all), or automatic
  detection; UI language: English or Russian.

Product overview: [docs/overview.md](docs/overview.md) · [docs/ru/overview.md](docs/ru/overview.md).

## Install

Releases: [github.com/rik-i/sotto/releases](https://github.com/rik-i/sotto/releases).

- **macOS (Apple Silicon):** open `*_aarch64.dmg`, drag **Sotto** to **Applications**, then run it from `/Applications/Sotto.app`.
- **Windows:** run `*-setup.exe` or install the `.msi` (recommended for in-app updates).

macOS builds are not notarized (no Apple Developer signing). After a browser download, Gatekeeper may say the app is “damaged”. Remove the download quarantine flag and launch:

```sh
xattr -cr /Applications/Sotto.app
```

Alternatively, right-click **Sotto.app** → **Open** → **Open** once.

## Workspace

- `crates/sotto-core` — headless core: language settings, the recognition seam (audio in,
  committed transcript out), the overlay spectrum, post-processing (optional trailing
  space), a minimal WAV reader, app data paths.
- `crates/sotto-app` — Tauri 2 desktop app: tray, global hotkeys, recording overlay,
  status and settings windows, paste, sounds. Frontend in `crates/sotto-app/ui`, Rust in
  `crates/sotto-app/src-tauri`.
- `crates/sotto-cli` — `sotto-dictate`, the dev entry point for the recognition seam
  (audio file + language → committed text).
- `fixtures/` — test audio and expected transcripts ([`fixtures/README.md`](fixtures/README.md), [RU](fixtures/README.ru.md)).

## TinyASR pin

Speech recognition uses the TinyASR library and models pinned to one mainline commit
(Apache-2.0), not the crates.io package:

- Repository: `https://github.com/dkaraush/tinyasr`
- Commit: `c2e03f26442ab2e4b9e14c3919a85eede2f86d84` (the `tinyasr` dependency in
  `Cargo.toml` uses this `rev`)
- Model files, raw URLs under
  `https://raw.githubusercontent.com/dkaraush/tinyasr/c2e03f26442ab2e4b9e14c3919a85eede2f86d84/models/`:

The app and `sotto-core` read the same table from [`models/manifest.json`](models/manifest.json).
`files` lists the core models downloaded on first launch; `packs` lists every other TinyASR
language pack (`*.tzf`) with its size and SHA-256.

| Core file | Unpacked size | Unpacked SHA-256 |
|------|---------------|------------------|
| `en-ru-uk.tzf` | 38257705 | `78ab8bfdf294829dcc804ec9403283bb9ce4e69483ea59812c49ea5934b7ee69` |
| `silero_vad.onnx` | 2204103 | `f6f4407b41e05e277e7f5cfd9b9ae957b1dfe763c6076a934734c0b448e09b31` |
| `tinylid.bin` | 4443098 | `fd4535843d26625a3267b5ca269e145007c62188da718672930bb409653e64bc` |

TinyASR mainline is Apache-2.0; the crates.io 0.1.0 package is GPL-3.0-or-later and is not
used.

## Models directory

The recognizer loads `en-ru-uk.tzf`, `silero_vad.onnx`, and (for automatic language)
`tinylid.bin` from the models directory: `$SOTTO_MODEL_DIR` when set, otherwise
`Sotto/models` inside the platform app data directory (`~/Library/Application Support` on
macOS, `~/.local/share` on Linux, `%APPDATA%` on Windows). The app downloads and verifies
these core files there on first launch.

The `en-ru-uk` pack is installed out of the box; the other language packs are downloaded
lazily when a language is chosen in Settings → Languages (or from the tray's Language
menu). Installed extra packs can be deleted from the same tab (not the core pack and not the
pack of the current recognition language); deleting a pack drops its cached models right away. Download progress is shown in Settings (and in the status window for
tray-initiated downloads); the language switches only after the pack is downloaded and
verified. A pack file counts as installed only when it is complete. Automatic detection uses
`tinylid.bin` across all catalog languages; if the detected language's pack is not
installed, Sotto shows a message pointing to the pack download instead of downloading it
automatically. Packs are cached in memory per pack once loaded. Even with an installed pack,
`en-ru-uk` remains the only pack present after a fresh install.

## Dev usage

```sh
# run the desktop app (needs the Tauri CLI: cargo install tauri-cli --version "^2")
cd crates/sotto-app/src-tauri && cargo tauri dev

# audio file + language → committed text
cargo run -p sotto-cli -- fixtures/ru_16k.wav --lang ru

# tests (fixture tests need the models directory above)
cargo test
```

The dev profile optimizes the `tinyasr` dependency (`[profile.dev.package.tinyasr]` in
`Cargo.toml`), so dictation latency in `cargo tauri dev` is close to a release build.

## Docs

| Topic | English | Русский |
|-------|---------|---------|
| Overview | [docs/overview.md](docs/overview.md) | [docs/ru/overview.md](docs/ru/overview.md) |
| Windows / Linux build | [docs/platform-build.md](docs/platform-build.md) | [docs/ru/platform-build.md](docs/ru/platform-build.md) |
| Manual smoke checklist | [scripts/manual-platform-check.sh](scripts/manual-platform-check.sh) | [docs/ru/manual-check.md](docs/ru/manual-check.md) |

## Roadmap

Work is tracked on the **[sotto project board](https://github.com/users/rik-i/projects/1)** and as
GitHub issues with the [`roadmap`](https://github.com/rik-i/sotto/issues?q=is%3Aissue+label%3Aroadmap)
label; the issues carry the acceptance checklists.

| Status | Tickets | GitHub |
|--------|---------|--------|
| **Done** | 01–23 — recognition seam through overlay, tray, notifications, autostart, logs, CLI, Windows, Linux/X11, Wayland, paste, i18n | [#1–#23](https://github.com/rik-i/sotto/issues?q=is%3Aissue+label%3Aroadmap) |
