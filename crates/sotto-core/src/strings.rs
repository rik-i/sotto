//! The single string catalog for every UI string in the app.
//!
//! Each entry has an English and a Russian string. English is the default and the
//! fallback: a key missing from the Russian table at runtime returns the English string,
//! and the catalog test fails so the missing translation is fixed in the source.

use std::collections::BTreeMap;

use crate::settings::UiLanguage;

/// English strings: the source table that defines every key.
pub const EN: &[(&str, &str)] = &[
    ("app.name", "Sotto"),
    ("tray.show_status", "Show status window"),
    ("tray.settings", "Settings"),
    ("tray.quit", "Quit"),
    ("tray.language", "Language"),
    ("tray.start", "Start dictation"),
    ("tray.stop", "Stop and paste"),
    ("tray.quick.overlay", "Overlay"),
    ("tray.quick.sound", "Sound cues"),
    ("tray.quick.autostart", "Launch at login"),
    ("tray.quick.ui_language", "Interface language"),
    ("tray.open_settings", "Open settings…"),
    ("tray.open_logs", "Logs folder"),
    ("tray.cancel", "Cancel recording"),
    ("tray.paste_last", "Paste last transcript"),
    ("status.title", "Sotto Status"),
    ("status.state.idle", "Idle"),
    ("status.state.recording", "Recording"),
    ("status.state.recording.ptt", "Recording (push-to-talk)"),
    ("status.state.recording.toggle", "Recording (toggle)"),
    ("status.state.transcribing", "Transcribing"),
    ("status.state.pasting", "Pasting"),
    ("status.state.downloading", "Downloading models"),
    ("status.state.verifying", "Verifying models"),
    ("status.state.loading", "Loading models"),
    ("status.state.error", "Error"),
    ("status.language", "Language"),
    ("status.partial", "Partial text"),
    ("status.partial.empty", "No partial text yet"),
    ("status.error", "Error"),
    (
        "status.error.paste_skipped",
        "Paste skipped: a Sotto window is focused. The transcript is on the clipboard.",
    ),
    (
        "status.error.paste_left_clipboard",
        "Paste injection failed. The transcript is on the clipboard.",
    ),
    (
        "status.error.accessibility",
        "Accessibility permission is required for paste and global Escape. Open System Settings to grant it.",
    ),
    ("status.error.clipboard_write", "Could not write the clipboard."),
    (
        "status.error.linux_no_xclip",
        "Install xclip or xsel on PATH to paste on X11 (transcript is on the clipboard).",
    ),
    (
        "status.error.wayland_no_paste_tools",
        "Install wtype, ydotool, or wl-copy+wl-paste+wtype for Wayland paste (transcript on clipboard).",
    ),
    ("status.accessibility", "Accessibility"),
    ("status.accessibility.granted", "Granted"),
    ("status.accessibility.denied", "Not granted — paste and global Esc need it"),
    ("status.open_accessibility_settings", "Open Accessibility Settings"),
    (
        "status.notice.macos_accessibility",
        "Grant Accessibility for global shortcuts, paste, and Escape (System Settings → Privacy → Accessibility).",
    ),
    (
        "status.notice.macos_option_space",
        "Toggle is Option+Space — macOS may use that for input switching. Disable it in Keyboard → Keyboard Shortcuts → Input Sources, or pick another toggle shortcut.",
    ),
    (
        "status.error.mic_disconnected",
        "The microphone stopped during recording.",
    ),
    (
        "status.error.mic_denied",
        "Microphone access is denied. Open System Settings to grant it.",
    ),
    ("status.error.mic_missing", "No microphone is available."),
    (
        "status.error.mic_unavailable",
        "The microphone could not be opened.",
    ),
    ("status.microphone", "Microphone"),
    (
        "status.microphone.denied",
        "Not granted — recording needs it",
    ),
    ("status.open_microphone_settings", "Open Microphone Settings"),
    (
        "status.error.model_download",
        "Model download failed.",
    ),
    (
        "status.error.model_verify",
        "Model verification failed.",
    ),
    ("status.error.model_load", "The recognizer failed to load."),
    ("status.error.model_io", "Could not read or write model files."),
    (
        "status.error.shortcut_not_registered",
        "A shortcut could not be registered.",
    ),
    ("settings.title", "Sotto Settings"),
    ("settings.language", "Recognition language"),
    ("settings.ui_language", "Interface language"),
    ("ui_language.en", "English"),
    ("ui_language.ru", "Russian"),
    ("theme.system", "System"),
    ("theme.light", "Light"),
    ("theme.dark", "Dark"),
    ("settings.theme", "Appearance"),
    ("settings.github", "GitHub"),
    ("settings.open_github", "Open on GitHub"),
    ("settings.append_space", "Add a space after each dictation"),
    ("settings.sound_feedback", "Play sounds when recording starts and stops"),
    ("settings.overlay_enabled", "Show the recording overlay"),
    ("settings.input_device", "Microphone"),
    ("settings.input_device.default", "System default"),
    ("settings.input_device.refresh", "Refresh"),
    ("settings.section.appearance", "Language and appearance"),
    ("settings.section.behavior", "Behavior"),
    ("settings.section.app", "Application"),
    ("settings.updates", "Updates"),
    ("settings.updates.check", "Check for updates"),
    ("settings.updates.checking", "Checking for updates…"),
    ("settings.updates.up_to_date", "You have the latest version."),
    ("settings.updates.available", "New version available:"),
    ("settings.updates.install", "Download and install"),
    ("settings.updates.downloading", "Downloading update…"),
    ("settings.updates.installing", "Installing update…"),
    ("settings.updates.restart", "Restart to finish the update"),
    ("settings.updates.ready", "The update is installed. Restart Sotto."),
    ("settings.updates.installed", "Update installed. Sotto will restart."),
    ("settings.updates.check_failed", "Could not check for updates."),
    ("settings.updates.failed", "Could not install the update."),
    ("settings.updates.downloading_percent", "Downloading update… {percent}%"),
    ("settings.updates.error.network", "Could not reach the update server. Check your internet connection."),
    ("settings.updates.error.signature", "The update failed signature verification, so it was not installed."),
    ("settings.updates.error.permission", "Could not install the update: administrator rights are required."),
    ("settings.updates.error.other", "Could not install the update."),
    ("settings.updates.manual", "Download manually"),
    ("settings.log_transcript", "Write dictation text to the log"),
    ("settings.paste_tools.x11", "Paste requires xclip or xsel. Install one: sudo apt install xclip"),
    ("settings.paste_tools.wayland", "Paste requires wtype or ydotool. Without them the text stays in the clipboard — install one of these tools."),
    ("settings.log_transcript.hint", "When off, only text length is logged. Logs rotate automatically."),
    ("settings.reset", "Reset settings"),
    ("settings.reset.button", "Reset"),
    ("settings.reset.confirm", "Click again to confirm"),
    ("settings.reset.confirm_short", "Sure?"),
    (
        "settings.input_device.fallback",
        "The selected microphone is unavailable; using the system default.",
    ),
    (
        "settings.shortcut.equals_other",
        "This shortcut is the same as the other one.",
    ),
    (
        "settings.shortcut.invalid",
        "That key combination cannot be used as a shortcut.",
    ),
    (
        "settings.shortcut.capture_inactive",
        "Shortcut capture is not active.",
    ),
    (
        "status.error.modifier_ptt_unavailable",
        "Modifier-only push-to-talk is not available.",
    ),
    ("settings.tab.general", "General"),
    ("settings.tab.dictation", "Dictation"),
    ("settings.tab.test", "Test"),
    ("settings.tab.shortcuts", "Shortcuts"),
    ("settings.shortcuts", "Shortcuts"),
    ("settings.shortcut.ptt", "Push-to-talk"),
    ("settings.shortcut.toggle", "Toggle"),
    ("settings.shortcut.capture", "Press a key combination…"),
    ("settings.shortcut.change", "Change"),
    ("settings.save", "Save"),
    ("settings.saved", "Settings saved."),
    ("settings.autostart", "Start Sotto at login"),
    ("settings.logs", "Logs"),
    ("settings.open_logs", "Open folder"),
    ("settings.test_dictation.title", "Test dictation"),
    (
        "settings.test_dictation.hint",
        "Records from the microphone and transcribes here — no global shortcuts or paste. Uses the recognition language above.",
    ),
    ("settings.test_dictation.field", "Transcript"),
    ("settings.test_dictation.start", "Start test recording"),
    ("settings.test_dictation.stop", "Stop and transcribe"),
    (
        "settings.test_dictation.busy",
        "Stop the main dictation session first (tray or shortcut).",
    ),
    (
        "settings.test_dictation.already_recording",
        "A test recording is already in progress.",
    ),
    (
        "settings.test_dictation.not_recording",
        "No test recording is in progress.",
    ),
    ("settings.test_dictation.no_models", "Models are not loaded yet."),
    ("settings.test_dictation.failed", "Test dictation failed."),
    (
        "settings.test_dictation.recording",
        "Recording… click Stop when done, then speak clearly.",
    ),
    ("settings.language.downloading", "Downloading pack"),
    ("settings.language.download_size", "{done} of {total} MB"),
    (
        "settings.language.download_hint",
        "The language switches once the pack is downloaded and verified.",
    ),
    (
        "settings.language.download_failed",
        "Could not download the language pack.",
    ),
    (
        "status.error.pack_missing",
        "{language} — the language pack is not installed. Download it: Settings → General → Recognition language.",
    ),
    ("notification.error.title", "Sotto"),
    (
        "status.wayland.hotkeys",
        "Wayland: global shortcuts may be unavailable. Bind `sotto --toggle` and `sotto --cancel` in your desktop shortcut settings, or use a portal with GlobalShortcuts.",
    ),
    ("status.escape.local_only", "Escape cancels recording only while this settings window is focused until Accessibility is granted."),
    ("status.settings", "Settings"),
    ("status.retry", "Retry"),
    ("status.quit", "Quit"),
    ("language.en", "English"),
    ("language.ru", "Russian"),
    ("language.uk", "Ukrainian"),
    ("language.es", "Spanish"),
    ("language.it", "Italian"),
    ("language.pt", "Portuguese"),
    ("language.uz-Latn", "Uzbek (Latin)"),
    ("language.uz-Latin-Russian", "Uzbek (Mixed)"),
    ("language.uz-Cyrl", "Uzbek (Cyrillic)"),
    ("language.fa", "Persian"),
    ("language.km", "Khmer"),
    ("language.ar", "Arabic"),
    ("language.ar-EG", "Arabic (Egyptian)"),
    ("language.ar-Levantine", "Arabic (Levantine)"),
    ("language.ar-Gulf", "Arabic (Gulf)"),
    ("language.ar-IQ", "Arabic (Iraqi)"),
    ("language.ar-MA", "Arabic (Moroccan)"),
    ("language.ar-DZ", "Arabic (Algerian)"),
    ("language.ar-TN", "Arabic (Tunisian)"),
    ("language.ar-LY", "Arabic (Libyan)"),
    ("language.ar-SD", "Arabic (Sudanese)"),
    ("language.ar-YE", "Arabic (Yemeni)"),
    ("language.ar-MR", "Arabic (Mauritanian)"),
    ("language.id", "Indonesian"),
    ("language.ms", "Malay"),
    ("language.fr", "French"),
    ("language.de", "German"),
    ("language.zh-Hans", "Chinese (Simplified)"),
    ("language.zh-Hant", "Chinese (Traditional)"),
    ("language.tr", "Turkish"),
    ("language.az", "Azerbaijani"),
    ("language.hi", "Hindi"),
    ("language.hi-Deva", "Hindi (Devanagari)"),
    ("language.mr", "Marathi"),
    ("language.mr-Deva", "Marathi (Devanagari)"),
    ("language.ur", "Urdu"),
    ("language.pl", "Polish"),
    ("language.cs", "Czech"),
    ("language.sk", "Slovak"),
    ("language.bg", "Bulgarian"),
    ("language.sr", "Serbian"),
    ("language.sr_latn", "Serbian (Latin)"),
    ("language.hr", "Croatian"),
    ("language.bs", "Bosnian"),
    ("language.sl", "Slovenian"),
    ("language.mk", "Macedonian"),
    ("language.ko", "Korean"),
    ("language.vi", "Vietnamese"),
    ("language.nl", "Dutch"),
    ("language.sv", "Swedish"),
    ("language.no-Bokmål", "Norwegian (Bokmål)"),
    ("language.no-Nynorsk", "Norwegian (Nynorsk)"),
    ("language.da", "Danish"),
    ("language.is", "Icelandic"),
    ("language.af", "Afrikaans"),
    ("language.ja", "Japanese"),
    ("language.ja-Hira", "Japanese (Hiragana)"),
    ("language.ja-Kana", "Japanese (Katakana)"),
    ("language.he", "Hebrew"),
    ("language.kk", "Kazakh"),
    ("language.ky", "Kyrgyz"),
    ("language.th", "Thai"),
    ("language.lo", "Lao"),
    ("language.my", "Burmese"),
    ("language.gu", "Gujarati"),
    ("language.pa", "Punjabi"),
    ("language.si", "Sinhala"),
    ("language.or", "Odia"),
    ("language.as", "Assamese"),
    ("language.ta", "Tamil"),
    ("language.te", "Telugu"),
    ("language.kn", "Kannada"),
    ("language.ml", "Malayalam"),
    ("language.hu", "Hungarian"),
    ("language.fi", "Finnish"),
    ("language.et", "Estonian"),
    ("language.ro", "Romanian"),
    ("language.sq", "Albanian"),
    ("language.el", "Greek"),
    ("language.ka", "Georgian"),
    ("language.hy", "Armenian"),
    ("language.yue", "Cantonese"),
    ("language.lt", "Lithuanian"),
    ("language.lv", "Latvian"),
    ("language.ku-Kurmanji", "Kurdish (Kurmanji)"),
    ("language.ku-Sorani", "Kurdish (Sorani)"),
    ("language.tt", "Tatar"),
    ("language.ba", "Bashkir"),
    ("language.mn", "Mongolian"),
    ("language.tg", "Tajik"),
    ("language.tk", "Turkmen"),
    ("language.am", "Amharic"),
    ("language.be", "Belarusian"),
    ("language.bn", "Bengali"),
    ("language.auto", "Automatic detection"),
    ("language.recent", "Recent"),
    ("language.recent_empty", "No recent languages"),
    ("language.all", "All languages"),
    ("language.installed", "Installed"),
    ("language.other", "Other languages"),
    ("language.other_empty", "All languages are installed"),
    ("language.download_cancel", "Cancel download"),
];

/// Russian strings; must cover every key in [`EN`] (checked by a test).
pub const RU: &[(&str, &str)] = &[
    ("app.name", "Sotto"),
    ("tray.show_status", "Показать окно состояния"),
    ("tray.settings", "Настройки"),
    ("tray.quit", "Выйти"),
    ("tray.language", "Язык"),
    ("tray.start", "Начать диктовку"),
    ("tray.stop", "Остановить и вставить"),
    ("tray.quick.overlay", "Оверлей"),
    ("tray.quick.sound", "Звуковые сигналы"),
    ("tray.quick.autostart", "Автозапуск"),
    ("tray.quick.ui_language", "Язык интерфейса"),
    ("tray.open_settings", "Открыть настройки…"),
    ("tray.open_logs", "Папка логов"),
    ("tray.cancel", "Отменить запись"),
    ("tray.paste_last", "Вставить последний текст"),
    ("status.title", "Sotto — состояние"),
    ("status.state.idle", "Ожидание"),
    ("status.state.recording", "Запись"),
    ("status.state.recording.ptt", "Запись (удержание)"),
    ("status.state.recording.toggle", "Запись (переключатель)"),
    ("status.state.transcribing", "Распознавание"),
    ("status.state.pasting", "Вставка"),
    ("status.state.downloading", "Загрузка моделей"),
    ("status.state.verifying", "Проверка моделей"),
    ("status.state.loading", "Загрузка модели"),
    ("status.state.error", "Ошибка"),
    ("status.language", "Язык"),
    ("status.partial", "Распознанный текст"),
    ("status.partial.empty", "Текста пока нет"),
    ("status.error", "Ошибка"),
    (
        "status.error.paste_skipped",
        "Вставка пропущена: окно Sotto в фокусе. Текст на буфере обмена.",
    ),
    (
        "status.error.paste_left_clipboard",
        "Не удалось вставить. Текст остаётся в буфере обмена.",
    ),
    (
        "status.error.accessibility",
        "Нужен доступ Универсального доступа для вставки и глобального Esc. Выдайте его в «Системных настройках».",
    ),
    ("status.error.clipboard_write", "Не удалось записать буфер обмена."),
    (
        "status.error.linux_no_xclip",
        "Для вставки на X11 нужны xclip или xsel в PATH (текст на буфере обмена).",
    ),
    (
        "status.error.wayland_no_paste_tools",
        "Для Wayland установите wtype, ydotool или wl-copy+wl-paste+wtype (текст на буфере).",
    ),
    ("status.accessibility", "Универсальный доступ"),
    ("status.accessibility.granted", "Разрешено"),
    ("status.accessibility.denied", "Нет доступа — нужен для вставки и глобального Esc"),
    ("status.open_accessibility_settings", "Открыть настройки доступа"),
    (
        "status.notice.macos_accessibility",
        "Дайте «Универсальный доступ» для глобальных шорткатов, вставки и Esc (Конфиденциальность → Универсальный доступ).",
    ),
    (
        "status.notice.macos_option_space",
        "Toggle — Option+Space; macOS может перехватывать его для смены раскладки. Отключите в Клавиатура → Сочетания клавиш → Источники ввода или выберите другой toggle.",
    ),
    (
        "status.error.mic_disconnected",
        "Микрофон отключился во время записи.",
    ),
    (
        "status.error.mic_denied",
        "Нет доступа к микрофону. Выдайте его в «Системных настройках».",
    ),
    ("status.error.mic_missing", "Микрофон не найден."),
    (
        "status.error.mic_unavailable",
        "Не удалось открыть микрофон.",
    ),
    ("status.microphone", "Микрофон"),
    (
        "status.microphone.denied",
        "Нет доступа — нужен для записи",
    ),
    ("status.open_microphone_settings", "Открыть настройки микрофона"),
    (
        "status.error.model_download",
        "Не удалось скачать модели.",
    ),
    (
        "status.error.model_verify",
        "Проверка моделей не прошла.",
    ),
    ("status.error.model_load", "Не удалось загрузить распознаватель."),
    ("status.error.model_io", "Не удалось прочитать или записать файлы моделей."),
    (
        "status.error.shortcut_not_registered",
        "Не удалось зарегистрировать шорткат.",
    ),
    ("settings.title", "Настройки Sotto"),
    ("settings.language", "Язык распознавания"),
    ("settings.ui_language", "Язык интерфейса"),
    ("ui_language.en", "English"),
    ("ui_language.ru", "Русский"),
    ("theme.system", "Системная"),
    ("theme.light", "Светлая"),
    ("theme.dark", "Тёмная"),
    ("settings.theme", "Оформление"),
    ("settings.github", "GitHub"),
    ("settings.open_github", "Открыть на GitHub"),
    ("settings.append_space", "Добавлять пробел после диктовки"),
    ("settings.sound_feedback", "Звук при начале и конце записи"),
    ("settings.overlay_enabled", "Показывать оверлей при записи"),
    ("settings.input_device", "Микрофон"),
    ("settings.input_device.default", "Системный по умолчанию"),
    ("settings.input_device.refresh", "Обновить"),
    ("settings.section.appearance", "Язык и оформление"),
    ("settings.section.behavior", "Поведение"),
    ("settings.section.app", "Приложение"),
    ("settings.updates", "Обновления"),
    ("settings.updates.check", "Проверить обновления"),
    ("settings.updates.checking", "Проверка обновлений…"),
    ("settings.updates.up_to_date", "Установлена последняя версия."),
    ("settings.updates.available", "Доступна новая версия:"),
    ("settings.updates.install", "Скачать и установить"),
    ("settings.updates.downloading", "Загрузка обновления…"),
    ("settings.updates.installing", "Установка обновления…"),
    ("settings.updates.restart", "Перезапустить, чтобы завершить обновление"),
    ("settings.updates.ready", "Обновление установлено. Перезапустите Sotto."),
    ("settings.updates.installed", "Обновление установлено. Sotto перезапустится."),
    ("settings.updates.check_failed", "Не удалось проверить обновления."),
    ("settings.updates.failed", "Не удалось установить обновление."),
    ("settings.updates.downloading_percent", "Загрузка обновления… {percent}%"),
    ("settings.updates.error.network", "Не удалось связаться с сервером обновлений. Проверьте подключение к интернету."),
    ("settings.updates.error.signature", "Обновление не прошло проверку подписи и не установлено."),
    ("settings.updates.error.permission", "Не удалось установить обновление: нужны права администратора."),
    ("settings.updates.error.other", "Не удалось установить обновление."),
    ("settings.updates.manual", "Скачать вручную"),
    ("settings.log_transcript", "Записывать текст диктовки в лог"),
    ("settings.paste_tools.x11", "Для вставки нужен xclip или xsel. Установите: sudo apt install xclip"),
    ("settings.paste_tools.wayland", "Для вставки нужен wtype или ydotool. Без них текст остаётся в буфере обмена — установите один из этих инструментов."),
    ("settings.log_transcript.hint", "Если выключено, в лог пишутся только длина текста и язык. Логи ротируются автоматически."),
    ("settings.reset", "Сбросить настройки"),
    ("settings.reset.button", "Сбросить"),
    ("settings.reset.confirm", "Нажмите ещё раз для подтверждения"),
    ("settings.reset.confirm_short", "Точно?"),
    (
        "settings.input_device.fallback",
        "Выбранный микрофон недоступен; используется системный по умолчанию.",
    ),
    (
        "settings.shortcut.equals_other",
        "Этот шорткат совпадает со вторым.",
    ),
    (
        "settings.shortcut.invalid",
        "Это сочетание нельзя назначить шорткатом.",
    ),
    (
        "settings.shortcut.capture_inactive",
        "Захват шортката не активен.",
    ),
    (
        "status.error.modifier_ptt_unavailable",
        "Удержание одной клавиши-модификатора недоступно.",
    ),
    ("settings.tab.general", "Общие"),
    ("settings.tab.dictation", "Диктовка"),
    ("settings.tab.test", "Проверка"),
    ("settings.tab.shortcuts", "Клавиши"),
    ("settings.shortcuts", "Горячие клавиши"),
    ("settings.shortcut.ptt", "Удержание"),
    ("settings.shortcut.toggle", "Переключатель"),
    ("settings.shortcut.capture", "Нажмите сочетание клавиш…"),
    ("settings.shortcut.change", "Изменить"),
    ("settings.save", "Сохранить"),
    ("settings.saved", "Настройки сохранены."),
    ("settings.autostart", "Запускать Sotto при входе в систему"),
    ("settings.logs", "Логи"),
    ("settings.open_logs", "Открыть папку"),
    ("settings.test_dictation.title", "Проверка диктовки"),
    (
        "settings.test_dictation.hint",
        "Запись с микрофона и расшифровка в поле ниже — без глобальных шорткатов и вставки в другие приложения. Язык — как в «Язык распознавания» выше.",
    ),
    ("settings.test_dictation.field", "Текст"),
    ("settings.test_dictation.start", "Начать тестовую запись"),
    ("settings.test_dictation.stop", "Остановить и расшифровать"),
    (
        "settings.test_dictation.busy",
        "Сначала остановите основную диктовку (трей или шорткат).",
    ),
    (
        "settings.test_dictation.already_recording",
        "Тестовая запись уже идёт.",
    ),
    (
        "settings.test_dictation.not_recording",
        "Тестовая запись не запущена.",
    ),
    ("settings.test_dictation.no_models", "Модели ещё не загружены."),
    ("settings.test_dictation.failed", "Тестовая диктовка не удалась."),
    (
        "settings.test_dictation.recording",
        "Запись… нажмите «Остановить», когда закончите говорить.",
    ),
    ("settings.language.downloading", "Загрузка пакета"),
    ("settings.language.download_size", "{done} из {total} МБ"),
    (
        "settings.language.download_hint",
        "Язык переключится, когда пакет скачается и проверится.",
    ),
    (
        "settings.language.download_failed",
        "Не удалось скачать пакет языка.",
    ),
    (
        "status.error.pack_missing",
        "{language} — пакет языка не установлен. Докачайте его: Настройки → Общие → Язык распознавания.",
    ),
    ("notification.error.title", "Sotto"),
    (
        "status.wayland.hotkeys",
        "Wayland: глобальные шорткаты могут быть недоступны. Назначьте `sotto --toggle` и `sotto --cancel` в ярлыках рабочего стола или используйте портал GlobalShortcuts.",
    ),
    ("status.escape.local_only", "Esc отменяет запись только пока открыты настройки, пока не выдан доступ Универсального доступа."),
    ("status.settings", "Настройки"),
    ("status.retry", "Повторить"),
    ("status.quit", "Выйти"),
    ("language.en", "Английский"),
    ("language.ru", "Русский"),
    ("language.uk", "Украинский"),
    ("language.es", "Испанский"),
    ("language.it", "Итальянский"),
    ("language.pt", "Португальский"),
    ("language.uz-Latn", "Узбекский (латиница)"),
    ("language.uz-Latin-Russian", "Узбекский (смешанный)"),
    ("language.uz-Cyrl", "Узбекский (кириллица)"),
    ("language.fa", "Персидский"),
    ("language.km", "Кхмерский"),
    ("language.ar", "Арабский"),
    ("language.ar-EG", "Арабский (египетский)"),
    ("language.ar-Levantine", "Арабский (левантийский)"),
    ("language.ar-Gulf", "Арабский (заливный)"),
    ("language.ar-IQ", "Арабский (иракский)"),
    ("language.ar-MA", "Арабский (марокканский)"),
    ("language.ar-DZ", "Арабский (алжирский)"),
    ("language.ar-TN", "Арабский (тунисский)"),
    ("language.ar-LY", "Арабский (ливийский)"),
    ("language.ar-SD", "Арабский (суданский)"),
    ("language.ar-YE", "Арабский (йеменский)"),
    ("language.ar-MR", "Арабский (мавританский)"),
    ("language.id", "Индонезийский"),
    ("language.ms", "Малайский"),
    ("language.fr", "Французский"),
    ("language.de", "Немецкий"),
    ("language.zh-Hans", "Китайский (упрощённый)"),
    ("language.zh-Hant", "Китайский (традиционный)"),
    ("language.tr", "Турецкий"),
    ("language.az", "Азербайджанский"),
    ("language.hi", "Хинди"),
    ("language.hi-Deva", "Хинди (деванагари)"),
    ("language.mr", "Маратхи"),
    ("language.mr-Deva", "Маратхи (деванагари)"),
    ("language.ur", "Урду"),
    ("language.pl", "Польский"),
    ("language.cs", "Чешский"),
    ("language.sk", "Словацкий"),
    ("language.bg", "Болгарский"),
    ("language.sr", "Сербский"),
    ("language.sr_latn", "Сербский (латиница)"),
    ("language.hr", "Хорватский"),
    ("language.bs", "Боснийский"),
    ("language.sl", "Словенский"),
    ("language.mk", "Македонский"),
    ("language.ko", "Корейский"),
    ("language.vi", "Вьетнамский"),
    ("language.nl", "Нидерландский"),
    ("language.sv", "Шведский"),
    ("language.no-Bokmål", "Норвежский (букмол)"),
    ("language.no-Nynorsk", "Норвежский (нюнорск)"),
    ("language.da", "Датский"),
    ("language.is", "Исландский"),
    ("language.af", "Африкаанс"),
    ("language.ja", "Японский"),
    ("language.ja-Hira", "Японский (хирагана)"),
    ("language.ja-Kana", "Японский (катакана)"),
    ("language.he", "Иврит"),
    ("language.kk", "Казахский"),
    ("language.ky", "Киргизский"),
    ("language.th", "Тайский"),
    ("language.lo", "Лаосский"),
    ("language.my", "Бирманский"),
    ("language.gu", "Гуджарати"),
    ("language.pa", "Панджаби"),
    ("language.si", "Сингальский"),
    ("language.or", "Ория"),
    ("language.as", "Ассамский"),
    ("language.ta", "Тамильский"),
    ("language.te", "Телугу"),
    ("language.kn", "Каннада"),
    ("language.ml", "Малаялам"),
    ("language.hu", "Венгерский"),
    ("language.fi", "Финский"),
    ("language.et", "Эстонский"),
    ("language.ro", "Румынский"),
    ("language.sq", "Албанский"),
    ("language.el", "Греческий"),
    ("language.ka", "Грузинский"),
    ("language.hy", "Армянский"),
    ("language.yue", "Кантонский"),
    ("language.lt", "Литовский"),
    ("language.lv", "Латышский"),
    ("language.ku-Kurmanji", "Курдский (курманджи)"),
    ("language.ku-Sorani", "Курдский (сорани)"),
    ("language.tt", "Татарский"),
    ("language.ba", "Башкирский"),
    ("language.mn", "Монгольский"),
    ("language.tg", "Таджикский"),
    ("language.tk", "Туркменский"),
    ("language.am", "Амхарский"),
    ("language.be", "Белорусский"),
    ("language.bn", "Бенгальский"),
    ("language.auto", "Автоопределение"),
    ("language.recent", "Недавние"),
    ("language.recent_empty", "Пока нет недавних"),
    ("language.all", "Все языки"),
    ("language.installed", "Установленные"),
    ("language.other", "Другие языки"),
    ("language.other_empty", "Все языки установлены"),
    ("language.download_cancel", "Отменить загрузку"),
];

/// The table for a language.
pub fn table(lang: UiLanguage) -> &'static [(&'static str, &'static str)] {
    match lang {
        UiLanguage::En => EN,
        UiLanguage::Ru => RU,
    }
}

/// Looks up a key in a language, falling back to English; `None` only if the key does
/// not exist in English either.
pub fn get(lang: UiLanguage, key: &str) -> Option<&'static str> {
    table(lang)
        .iter()
        .chain(EN.iter())
        .find(|(k, _)| *k == key)
        .map(|(_, v)| *v)
}

/// Looks up a key in a language; an unknown key returns the key itself so a missing
/// string is visible instead of blank.
pub fn text(lang: UiLanguage, key: &str) -> &str {
    get(lang, key).unwrap_or(key)
}

/// Every English key resolved for a language, for handing to the frontend in one map.
pub fn catalog(lang: UiLanguage) -> BTreeMap<String, String> {
    EN.iter()
        .map(|(key, _)| ((*key).to_owned(), text(lang, key).to_owned()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_exists_in_both_languages_and_no_string_is_empty() {
        for (key, value) in EN {
            assert!(!key.is_empty(), "empty key");
            assert!(!value.trim().is_empty(), "English string for {key:?} is empty");
            let ru = RU
                .iter()
                .find(|(k, _)| k == key)
                .unwrap_or_else(|| panic!("missing ru entry for {key:?}"));
            assert!(!ru.1.trim().is_empty(), "Russian string for {key:?} is empty");
        }
        for (key, _) in RU {
            assert!(
                EN.iter().any(|(k, _)| k == key),
                "ru entry {key:?} has no English source key"
            );
        }
    }

    #[test]
    fn keys_are_unique_in_each_table() {
        for table in [EN, RU] {
            let mut seen = std::collections::BTreeSet::new();
            for (key, _) in table {
                assert!(seen.insert(*key), "duplicate key {key:?}");
            }
        }
    }

    #[test]
    fn lookup_returns_the_language_string_and_falls_back_to_english() {
        assert_eq!(text(UiLanguage::En, "tray.quit"), "Quit");
        assert_eq!(text(UiLanguage::Ru, "tray.quit"), "Выйти");
        assert_eq!(get(UiLanguage::Ru, "no.such.key"), None);
        assert_eq!(text(UiLanguage::Ru, "no.such.key"), "no.such.key");
    }

    #[test]
    fn catalog_covers_every_english_key() {
        let ru = catalog(UiLanguage::Ru);
        assert_eq!(ru.len(), EN.len());
        assert_eq!(ru["tray.settings"], "Настройки");
        let en = catalog(UiLanguage::En);
        assert_eq!(en["tray.settings"], "Settings");
    }
}
