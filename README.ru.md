# Sotto

[English](README.md)

Локальная диктовка на TinyASR: жмёшь шорткат, говоришь — текст вставляется в окно, которое было в фокусе. Трей-приложение на Tauri 2 для macOS, Windows и Linux; распознавание идёт на устройстве после первой загрузки моделей.

- Два глобальных шортката: **удержание** (push-to-talk — держишь, пока говоришь) и **переключатель** (toggle — нажал, чтобы начать, нажал ещё раз, чтобы остановить); **Esc** отменяет запись.
- Оверлей записи: маленькая click-through «таблетка» внизу экрана — точка состояния, полоски FFT-спектра, последние слова частичного текста, бейдж языка.
- Окно настроек с вкладками: **Общие** (язык интерфейса, тема, пробел в конце, звуки, оверлей, автозапуск, папка логов), **Языки** (язык распознавания, пакеты языков со скачиванием и удалением, прогресс с отменой), **Диктовка** (микрофон с индикатором уровня и проверка диктовки), **Клавиши**.
- Меню в трее: статус, настройки, подменю языка распознавания, начать/остановить диктовку, отмена записи, вставить последний текст, выход.
- Буфер обмена с восстановлением после вставки, звуковые сигналы, уведомления, автозапуск, логи, CLI для одного экземпляра (`--toggle`, `--cancel`, `--paste-last`, `--autostart`).
- Языки распознавания: любой языковой пакет TinyASR (в каталоге 94 кода языков) или автоопределение; язык интерфейса: английский или русский.

Подробнее о поведении и ограничениях по платформам: [docs/ru/overview.md](docs/ru/overview.md). Сборка Windows/Linux: [docs/ru/platform-build.md](docs/ru/platform-build.md).

## Установка

Релизы: [github.com/rik-i/sotto/releases](https://github.com/rik-i/sotto/releases).

- **macOS (Apple Silicon):** открой `*_aarch64.dmg`, перетащи **Sotto** в **Программы**, запускай из `/Applications/Sotto.app`.
- **Windows:** `*-setup.exe` или `.msi` (удобнее для обновлений из приложения).

Сборки для macOS без notarization (нет Apple Developer). После скачивания из браузера macOS может писать, что приложение «повреждено». Сними quarantine и запусти:

```sh
xattr -cr /Applications/Sotto.app
```

Либо один раз: ПКМ по **Sotto.app** → **Открыть** → **Открыть**.

## Workspace

- `crates/sotto-core` — ядро без UI: настройки языка, шов распознавания (аудио → финальный текст), спектр оверлея, постобработка (пробел в конце), минимальный WAV-ридер, пути app data.
- `crates/sotto-app` — десктоп-приложение на Tauri 2: трей, глобальные шорткаты, оверлей записи, окна статуса и настроек, вставка, звуки. Фронтенд — `crates/sotto-app/ui`, Rust — `crates/sotto-app/src-tauri`.
- `crates/sotto-cli` — `sotto-dictate`, dev-вход в шов распознавания (файл + язык → текст).
- `fixtures/` — тестовое аудио и эталонные транскрипты ([fixtures/README.ru.md](fixtures/README.ru.md)).

## Закрепление TinyASR

Распознавание на mainline TinyASR с фиксированным коммитом (Apache-2.0), не пакет с crates.io:

- Репозиторий: `https://github.com/dkaraush/tinyasr`
- Коммит: `c2e03f26442ab2e4b9e14c3919a85eede2f86d84` (`rev` в `Cargo.toml`)
- Сырые URL моделей:
  `https://raw.githubusercontent.com/dkaraush/tinyasr/c2e03f26442ab2e4b9e14c3919a85eede2f86d84/models/`

Таблица для приложения и `sotto-core`: [`models/manifest.json`](models/manifest.json). В `files` — основные модели, которые качаются при первом запуске; в `packs` — все остальные языковые пакеты TinyASR (`*.tzf`) с размером и SHA-256.

| Основной файл | Размер после распаковки | SHA-256 после распаковки |
|------|-------------------------|---------------------------|
| `en-ru-uk.tzf` | 38257705 | `78ab8bfdf294829dcc804ec9403283bb9ce4e69483ea59812c49ea5934b7ee69` |
| `silero_vad.onnx` | 2204103 | `f6f4407b41e05e277e7f5cfd9b9ae957b1dfe763c6076a934734c0b448e09b31` |
| `tinylid.bin` | 4443098 | `fd4535843d26625a3267b5ca269e145007c62188da718672930bb409653e64bc` |

Mainline TinyASR — Apache-2.0; crates.io 0.1.0 — GPL-3.0-or-later, не используется.

## Каталог моделей

Recognizer грузит `en-ru-uk.tzf`, `silero_vad.onnx` и (для авто-языка) `tinylid.bin` из каталога моделей: `$SOTTO_MODEL_DIR` при заданной переменной, иначе `Sotto/models` в app data (`~/Library/Application Support` на macOS, `~/.local/share` на Linux, `%APPDATA%` на Windows). Эти основные файлы приложение скачивает и проверяет туда при первом запуске.

Пакет `en-ru-uk` установлен сразу; остальные языковые пакеты докачиваются лениво при выборе языка в «Настройки → Языки» (или в меню «Язык» в трее). Установленные пакеты, кроме основного и пакета текущего языка, можно удалить на той же вкладке — выгруженные из памяти модели освобождаются сразу. Прогресс загрузки показывается в настройках (а для загрузки из трея — в окне статуса); язык переключается только после того, как пакет скачан и проверен. Пакет считается установленным, только когда файл полный. Автоопределение использует `tinylid.bin` по всем языкам каталога; если пакет определённого языка не установлен, Sotto показывает сообщение с подсказкой докачать пакет, а не скачивает его сам. Загруженные пакеты кэшируются в памяти. После чистой установки на диске присутствует только `en-ru-uk`.

## Разработка

```sh
# запуск десктоп-приложения (нужен Tauri CLI: cargo install tauri-cli --version "^2")
cd crates/sotto-app/src-tauri && cargo tauri dev

# файл + язык → committed text
cargo run -p sotto-cli -- fixtures/ru_16k.wav --lang ru

# тесты (fixture-тестам нужен каталог моделей выше)
cargo test
```

В dev-профиле оптимизирована зависимость `tinyasr` (`[profile.dev.package.tinyasr]` в `Cargo.toml`), поэтому задержка диктовки в `cargo tauri dev` близка к release-сборке.

## Документация

| Тема | English | Русский |
|------|---------|---------|
| Обзор | [docs/overview.md](docs/overview.md) | [docs/ru/overview.md](docs/ru/overview.md) |
| Сборка Windows / Linux | [docs/platform-build.md](docs/platform-build.md) | [docs/ru/platform-build.md](docs/ru/platform-build.md) |
| Ручной чеклист | [scripts/manual-platform-check.sh](scripts/manual-platform-check.sh) | [docs/ru/manual-check.md](docs/ru/manual-check.md) |

## Roadmap

Доска **[sotto](https://github.com/users/rik-i/projects/1)** и issues с меткой [`roadmap`](https://github.com/rik-i/sotto/issues?q=is%3Aissue+label%3Aroadmap); приёмочные чеклисты — в самих issues.

| Статус | Тикеты | GitHub |
|--------|--------|--------|
| **Done** | 01–23 — от шва распознавания до overlay, трея, уведомлений, autostart, логов, CLI, Windows, Linux/X11, Wayland, paste, i18n | [#1–#23](https://github.com/rik-i/sotto/issues?q=is%3Aissue+label%3Aroadmap) |
