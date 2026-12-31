# Аудио-фикстуры

[English](README.md)

Тестовое аудио для шва распознавания. Речевые файлы — моно 16-bit PCM WAV на 16, 44.1 и 48 kHz из одной записи на язык, чтобы тесты ресемплинга сравнивали одну и ту же фразу. Ожидаемые транскрипты и нормализованные формы — в `expected.json`.

| Язык | Текст | Источник | Автор / лицензия |
|------|-------|----------|------------------|
| ru | «Наше время почти истекло.» | Tatoeba #13817421, audio #1283981 (`https://tatoeba.org/en/audio/download/1283981`) | EugeneGS, Tatoeba; предложение CC BY 2.0 FR |
| en | "A rolling stone gathers no moss." | Wikimedia `File:En-us-a rolling stone gathers no moss.ogg` | Whoop whoop pull up, CC BY-SA 4.0 |

Производные файлы ресемплированы и сведены в mono через ffmpeg; это отмечено для атрибуции CC BY-SA 4.0.

`silence_16k.wav` — 2 с цифровой тишины; `near_silence_16k.wav` — 2 с тона 440 Hz на пике −46 dBFS (ниже порога near-silence −40 dBFS).

Для украинского аудио-фикстуры нет; `uk` покрыт тестами парсера настроек и resolver.