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

Tauri 2 линкуется с WebKitGTK **4.1**, поэтому сборочная машина — Debian 12 (bookworm), Ubuntu 22.04+ или Astra Linux на их базе. Собирайте на самой старой поддерживаемой базе: бинарь, собранный на новой glibc, на старой не запустится.

```sh
# зависимости (Debian/Ubuntu и похожие)
sudo apt install build-essential curl wget file libssl-dev libgtk-3-dev \
  libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev \
  patchelf libasound2-dev xclip   # для paste нужен xclip или xsel

cd crates/sotto-app/src-tauri
export TAURI_SIGNING_PRIVATE_KEY="$(cat ../../../.updater/sotto-updater.key)"
export TAURI_SIGNING_PRIVATE_KEY_PASSWORD="<пароль ключа или пусто>"
cargo tauri build --bundles deb
```

Ключ подписи обязателен, потому что включён `createUpdaterArtifacts`; `--bundles deb` избавляет от AppImage/RPM-инструментов. Пакет появится в `target/release/bundle/deb/`. Плагин обновлений умеет ставить `.deb` (через `pkexec`, затем zenity/kdialog, затем `sudo`); если повышение прав недоступно, в настройках остаётся кнопка «Скачать вручную».

**Astra Linux:** для `.deb` нужен `libwebkit2gtk-4.1-0` на целевой машине. Astra на базе Debian 12 подходит; в Astra 1.7 (Debian 10) есть только WebKitGTK 4.0 — собирать там можно, только если пакет 4.1 есть в её репозиториях или бэкпортирован. Подробнее — [Сборка для Astra Linux 1.7](astra-build.md).

На **X11**: глобальные шорткаты через `global-hotkey`, paste через `xclip`/`xsel` и in-process XTest **Shift+Insert**, снимок/восстановление clipboard и primary selection. Голый **Escape** захватывается на время записи; при неудачном grab — Esc только в настройках. Autostart — `~/.config/autostart/*.desktop`.

## Linux / Wayland

Сборка та же, что на X11. Поведение в рантайме:

- Оверлей отключён (состояние в трее).
- Глобальный Esc не ловится — отмена через tray, настройки (в фокусе) или `sotto --cancel`.
- Paste: `wtype`, затем `ydotool`, затем `wl-copy` / `wl-paste` + Ctrl+V через `wtype`.
- Сначала **xdg-desktop-portal GlobalShortcuts** (`ashpd`); при успехе PTT/toggle из UI согласия портала. Если портал недоступен — в статусе подсказка привязать `sotto --toggle` и `sotto --cancel` в шорткатах рабочего стола.

## Ручная проверка

[Чеклист](manual-check.md) — тот же смысл, что [scripts/manual-platform-check.sh](../../scripts/manual-platform-check.sh), по платформам.