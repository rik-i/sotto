# Sotto

Desktop dictation on TinyASR: press a shortcut, speak, and the transcript is pasted into
the focused window. Tauri 2 app for macOS, Windows, and Linux.

## Workspace

- `crates/sotto-core` — headless core: language settings, the recognition seam (audio in,
  committed transcript out), a minimal WAV reader, app data paths.
- `crates/sotto-cli` — `sotto-dictate`, the dev entry point for the recognition seam
  (audio file + language → committed text).
- `fixtures/` — test audio and expected transcripts (`fixtures/README.md`).

## TinyASR pin

Speech recognition uses the TinyASR library and models pinned to one mainline commit
(Apache-2.0), not the crates.io package:

- Repository: `https://github.com/dkaraush/tinyasr`
- Commit: `c2e03f26442ab2e4b9e14c3919a85eede2f86d84` (the `tinyasr` dependency in
  `Cargo.toml` uses this `rev`)
- Model files, raw URLs under
  `https://raw.githubusercontent.com/dkaraush/tinyasr/c2e03f26442ab2e4b9e14c3919a85eede2f86d84/models/`:

The app and `sotto-core` read the same table from [`models/manifest.json`](models/manifest.json).

| File | Unpacked size | Unpacked SHA-256 |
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
macOS, `~/.local/share` on Linux, `%APPDATA%` on Windows).

## Dev usage

```sh
# audio file + language → committed text
cargo run -p sotto-cli -- fixtures/ru_16k.wav --lang ru

# fixture tests (needs the models directory above)
cargo test
```

## Roadmap

Work is tracked on the **[sotto project board](https://github.com/users/rik-i/projects/1)** and as
GitHub issues with the [`roadmap`](https://github.com/rik-i/sotto/issues?q=is%3Aissue+label%3Aroadmap)
label. Ticket numbers match the implementation spec under `.scratch/dictation/` (not public in
the repo; issues carry the acceptance checklists).

| Status | Tickets | GitHub |
|--------|---------|--------|
| **Done** | 01–11 — recognition seam, settings, tray shell, models, macOS dictation loop, shortcuts, settings UI, mic picker, sound cues | [#13–#23](https://github.com/rik-i/sotto/issues?q=is%3Aissue+label%3Aroadmap+is%3Aclosed) |
| **Open** | 12–23 — overlay, tray menu, notifications, autostart, logs, CLI, Windows, Linux/X11, Wayland, paste pipeline, UI i18n, replacements | [#1–#12](https://github.com/rik-i/sotto/issues?q=is%3Aissue+label%3Aroadmap+is%3Aopen) |

Full product spec: `.scratch/dictation/spec.md` (local).
