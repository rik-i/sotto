# Audio fixtures

[Русский](README.ru.md)

Test audio for the recognition seam. All speech files are mono 16-bit PCM WAV at 16 kHz, 44.1 kHz, and 48 kHz, produced from one source recording per language so the resampling tests compare the same speech. Expected transcripts and normalized forms are in `expected.json`.

| Language | Text | Source | Author / license |
|----------|------|--------|------------------|
| ru | «Наше время почти истекло.» | Tatoeba sentence #13817421, audio #1283981 (`https://tatoeba.org/en/audio/download/1283981`) | Audio recorded by EugeneGS on Tatoeba; sentence CC BY 2.0 FR |
| en | "A rolling stone gathers no moss." | Wikimedia Commons `File:En-us-a rolling stone gathers no moss.ogg` | Whoop whoop pull up, CC BY-SA 4.0 |

Derived files were resampled and downmixed to mono with ffmpeg; these changes are noted for the CC BY-SA 4.0 attribution.

`silence_16k.wav` is 2 s of digital silence; `near_silence_16k.wav` is 2 s of a 440 Hz tone at −46 dBFS peak (below the −40 dBFS near-silence threshold).

Ukrainian has no audio fixture; `uk` is covered by language-setting parser and resolver tests only.
