# Ручная проверка (Windows / Linux)

Скрипт-напоминание: [scripts/manual-platform-check.sh](../../scripts/manual-platform-check.sh). Прогоняй после `cargo tauri build` на целевой машине.

1. Запуск из трея; после загрузки моделей статус — idle.
2. PTT (**Ctrl+Shift+Space**): удержание, речь, отпускание → paste в сфокусированный редактор.
3. Toggle (**Ctrl+Alt+Space** / на macOS **Ctrl+Option+Space**): старт/стоп записи.
4. Esc во время записи — отмена без paste (глобально на Win/X11; на Wayland — локально или tray/CLI).
5. Настройки: сменить шорткат, сохранить, перезапуск — шорткат на месте.
6. Paste в другое приложение; буфер возвращается ~через 500 мс при успешной вставке.
7. Трей: toggle, отмена во время записи, paste last, quit.
8. CLI: второй экземпляр `sotto --toggle` / `--cancel` / `--paste-last`.
9. Linux X11: без `xclip`/`xsel` paste blocked, транскрипт в буфере.
10. Wayland: без оверлея; при необходимости notice про портал или CLI toggle.