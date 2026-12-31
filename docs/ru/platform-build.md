# Сборка Sotto на Windows и Linux

[English](../platform-build.md)

Основная разработка — на macOS; релизные сборки для других ОС — из того же workspace.

## Windows

```powershell
rustup target add x86_64-pc-windows-msvc
cd crates/sotto-app/src-tauri
cargo tauri build --target x86_64-pc-windows-msvc
```

Шорткаты по умолчанию: **Ctrl+Shift+Space** (PTT), **Ctrl+Alt+Space** (toggle). Paste — **Ctrl+V** через `SendInput`. Esc во время записи — low-level hook, отдельных прав не нужно. Autostart — `tauri-plugin-autostart` (ключ `Run` в реестре), если включено в настройках.

**Ограничение:** процесс без elevation не вставляет в elevated-окна (UIPI); paste тихо не срабатывает.

## Linux / X11

```sh
# зависимости (Debian/Ubuntu и похожие)
sudo apt install libayatana-appindicator3-dev librsvg2-dev patchelf \
  libasound2-dev xclip   # для paste нужен xclip или xsel

cd crates/sotto-app/src-tauri
cargo tauri build
```

На **X11**: глобальные шорткаты через `global-hotkey`, paste через `xclip`/`xsel` и in-process XTest **Shift+Insert**, снимок/восстановление clipboard и primary selection. Голый **Escape** захватывается на время записи; при неудачном grab — Esc только в настройках. Autostart — `~/.config/autostart/*.desktop`.

## Linux / Wayland

Сборка та же, что на X11. Поведение в рантайме:

- Оверлей отключён (состояние в трее).
- Глобальный Esc не ловится — отмена через tray, настройки (в фокусе) или `sotto --cancel`.
- Paste: `wtype`, затем `ydotool`, затем `wl-copy` / `wl-paste` + Ctrl+V через `wtype`.
- Сначала **xdg-desktop-portal GlobalShortcuts** (`ashpd`); при успехе PTT/toggle из UI согласия портала. Если портал недоступен — в статусе подсказка привязать `sotto --toggle` и `sotto --cancel` в шорткатах рабочего стола.

## Ручная проверка

[Чеклист](manual-check.md) — тот же смысл, что [scripts/manual-platform-check.sh](../../scripts/manual-platform-check.sh), по платформам.