# Power

[![Rust 1.95+](https://img.shields.io/badge/Rust-1.95+-B7410E?logo=rust&logoColor=white)](https://www.rust-lang.org)
![Windows 11](https://img.shields.io/badge/Windows-11-0078D4)
[![whisper.cpp b5907](https://img.shields.io/badge/whisper.cpp-b5907-4B5563)](https://github.com/ggml-org/whisper.cpp)
[![llama.cpp](https://img.shields.io/badge/llama.cpp-optional-4B5563)](https://github.com/ggml-org/llama.cpp)
[![sherpa-onnx 1.13.8](https://img.shields.io/badge/sherpa--onnx-1.13.8-4B5563?logo=onnx&logoColor=white)](https://github.com/k2-fsa/sherpa-onnx)
![CUDA 12.4](https://img.shields.io/badge/CUDA-12.4-76B900?logo=nvidia&logoColor=white)

Power is a voice assistant for Windows, written in Rust. Say "hey Power" and it can open apps, search the web,
read the screen, click, type, run commands and set reminders. It answers aloud in English or Indonesian, with a
holographic sphere on the desktop.

Speech recognition and speech synthesis run on your PC. The language model can run there too, or you can use
any provider with an OpenAI-compatible API.

## Requirements
- Windows 11 and Rust 1.95 or later.
- whisper.cpp, release `b5907` for CUDA 12.4, unpacked to `%LOCALAPPDATA%\power-whisper\bin`.
- `ggml-large-v3-turbo-q5_0.bin` in `%LOCALAPPDATA%\power-whisper\models`.
- Optional, in the same folder: [`smart-turn-v3.2-cpu.onnx`](https://huggingface.co/pipecat-ai/smart-turn-v3) (8 MB,
  BSD 2-clause). With it Power hears whether a sentence was finished, and waits when you pause to think.
- A language model that supports tool calls and images. A separate model can read the screen.

Power uses the first voice it finds (with `POWER_VOICE` set, English stays with that Pocket TTS voice and
Supertonic speaks only Indonesian):
1. Supertonic 3, the only one of the three set up for Indonesian. Unpack
   `sherpa-onnx-supertonic-3-tts-int8-2026-05-11` (sherpa-onnx release `tts-models`) to `%LOCALAPPDATA%\power-voice`.
2. [Pocket TTS](https://github.com/kyutai-labs/pocket-tts) (`alba`). Unpack the Windows release (v4.0.1) to a
   folder under `%LOCALAPPDATA%\power-voice\pocket`. The first run downloads the model from Hugging Face.
3. The built-in Windows voice, which needs no setup.

## Getting started
1. Copy `.env.example` to `.env` and fill in the settings below.
2. Run `cargo run --release -- run`.
3. Say "hey Power" and your request.

| Setting | Purpose |
|---------|---------|
| `POWER_API_BASE` | Address of the OpenAI-compatible API |
| `POWER_API_KEY` | Key for that API; any value, such as `local`, for a model on this PC |
| `POWER_MODEL` | Model name |
| `POWER_VISION_MODEL` | Optional: a different model to read the screen |
| `POWER_LANGUAGE` | Optional: `id` for Indonesian or `zh` for Mandarin, as well as English |
| `POWER_SERVER` | Optional: the command that starts a model server on this PC |
| `POWER_FOLLOW_UP` | Optional: seconds after a reply in which no wake phrase is needed; default 30, `0` to always need it |
| `POWER_VOICE` | Optional: another Pocket TTS voice, such as `george`, `paul` or `charles`; else `alba` |
| `POWER_MIC` | Optional: part of a microphone's name, such as `AudioRelay`; else the Windows default |
| `POWER_CITY` | Optional: your city for the weather; else the one you told Power you live in |
| `POWER_SEARCH_KEY` | Optional: a [Tavily](https://tavily.com) key, for answers from the web without opening the browser |

### Running the model locally
Set `POWER_SERVER` to a `llama-server` command, as shown in `.env.example`, and point `POWER_API_BASE` at its
port. Power starts the server, stops it while asleep to free the memory, and stops it on exit. Reading the screen needs the model's `--mmproj` file.
This setup has been tested with Qwen3.5 4B (Q4_K_M) on a 6 GB GPU, which speech recognition shares.

## Usage
The commands below assume `target\release` is on your `PATH`. Otherwise, replace `power` with
`cargo run --release --`.

| Command | Description |
|---------|-------------|
| `power run` | Listen on the microphone |
| `power run --asleep` | Start hidden and wait for the wake phrase |
| `power stop` | Stop the running assistant |
| `power phone pair` or `off` | Show the phone pairing code, or withdraw it |
| `power autostart on` or `off` | Start at logon, or stop doing so |
| `power chat` | Type requests |
| `power ask <request>` | Send one request |
| `power hear <file.wav>` | Treat a recording as the microphone (16-bit PCM) |
| `power say <text>` | Speak a sentence, to check the voice |

Follow-ups need no wake phrase for 30 seconds. A sentence that stops at "and" or a comma, or that sounds unfinished
(with the Smart Turn model), is given two more seconds. If you carry on talking before Power has acted, it treats both
parts as one request. To interrupt a reply, say "stop" or "hey Power". Simple commands such as "scroll down",
"open Chrome" and "search for ..." run at once, without the language model.

With `POWER_LANGUAGE=id`, Power also understands Indonesian ("Hai Power, buka YouTube") and answers in the
language you used.

The hologram rests in a corner and can be dragged, also while open: rest the pointer on the orb, then drag. While Power listens, thinks or speaks, it opens to show
captions, the time and the PC's load, and clicks pass through it.

Say "change color to blue" (gold, blue, red, green, purple or white) or "make the orb smaller" or "bigger",
or in Indonesian "ganti warna ke biru" (emas, biru, merah, hijau, ungu, putih) or "perkecil orbnya".
The choice is kept in `settings.json`.

Say "open your settings", or run `power settings`, for a page with sliders for the resting orb, the open orb
and the caption text, the colours, captions on or off, the QR code for the phone, and a switch between English and
Indonesian. The switch also changes the hologram's labels and the phone app, at once; it starts as `POWER_LANGUAGE` says,
and the conversation still follows the language you speak. The page listens on `127.0.0.1:8179` only, so no other
machine can reach it, and needs a token made at each start.

"Peter" also calls it, with or without "hey": "Peter, open YouTube".

With `POWER_LANGUAGE=zh`, Power also understands Mandarin ("嘿 Power，打开记事本") and answers in the language you
used. Its Mandarin voice is Melo: unpack `vits-melo-tts-zh_en` (sherpa-onnx release `tts-models`) to
`%LOCALAPPDATA%\power-voice`. Say "停" to interrupt and "再见" to send it to sleep.

### Songs, weather and questions
- "Play the song Bohemian Rhapsody" or "putar lagu Kangen" pauses what is playing and starts the first video YouTube
  finds. If YouTube's page cannot be read, its results are opened instead.
- "Will it rain in Surabaya tomorrow?" or "cuaca hari ini gimana?" is answered with the forecast, up to seven days
  ahead. For your own city, say once where you live, or set `POWER_CITY`. Weather data by
  [Open-Meteo.com](https://open-meteo.com/) (CC BY 4.0, free for non-commercial use).
- "Who won the last Ballon d'Or?" or "berapa harga emas hari ini?" is looked up on the web. Without
  `POWER_SEARCH_KEY`, Power opens Google and reads the results off the screen, which takes longer.

### Reminders and battery
"Remind me at 7 pm to call the bank", "set a timer for ten minutes", "what reminders do I have?" and "cancel the
timer" all work, as do their Indonesian equivalents ("ingatkan saya besok jam 7 pagi untuk rapat"). Power
announces a reminder when it is due, even while asleep. If it was not running at the time, it does so at the next
start and says when the reminder was for.

Reminders repeat every day, every workday or every week: "remind me every Monday at 9 about the meeting", "ingatkan
saya minum obat setiap hari jam 7 pagi". Other rhythms, such as every 30 minutes, are refused.

On battery power, it warns you at 20% and again at 10%.

### Sleep and autostart
"Goodbye", "go to sleep" or "shut down" hides the hologram, as do "sampai nanti", "tidur dulu" and "matikan
dirimu". Say "hey Power" or "hello there" to bring it back. The program keeps running while asleep; `power stop`
or Ctrl+C ends it.

`power autostart on` installs a copy in `%LOCALAPPDATA%\power` and starts it asleep at logon. The copy still
reads `.env` from this project folder, so keep the folder in place. After a rebuild, run `power stop` and
`power autostart on` again to update the copy.

## Speed and manners on the desktop

- A click on something with its own label ("click Sign in") uses Windows' accessibility tree and needs no vision
  model. Anything else is found on a picture of the screen, as before.
- Buttons, links, tabs and check boxes found that way are pressed without your mouse: Power's own pointer, in its
  colour, shows where. Other things are still clicked with the mouse.
- Power waits while you are using the mouse or keyboard, and gives up after a few seconds.
- Enter in a search box needs no "yes". Anywhere else Power still asks before it submits.
- "Close Google Chrome" closes the app as its own close button would, without a command or a "yes". Terminals and
  Claude's window are never closed this way.
- "Off" sends it to sleep in any form that means Power: "turn off", "Peter, off", "switch off now". Say
  "hey Power" to wake it; `power stop` ends the program.
- `app-notes.md`, beside `.env`, holds your notes for single apps; only the notes of the app in front are sent.
  A heading is part of the window's title or program name:

  ```
  ## tern
  Never press Enter here.
  ```

## Phone

The Android app in `phone/` (Android 10 or later) makes your phone Power's microphone and, if you like, its
speaker. Everything still runs on the PC.

1. Install the APK from the latest [release](../../releases).
2. On the PC, say "show the QR code" ("buka QR"), or press the button on the settings page. `power phone pair` shows it in
   a terminal. Allow Power in the Windows firewall.
3. In the app, scan the code, then talk: "hey Power", as at the desk.

The phone and the PC must reach each other: the same Wi-Fi, or a VPN such as [Tailscale](https://tailscale.com)
on both when you are away. With Tailscale running, open the QR code again and rescan. Do not forward
port 8176 on your router.

While the phone's microphone is on, the PC's is not heard. The link is TLS to a certificate the pairing code
pins, with a 256-bit token. Anyone with the code can talk to your PC, so do not share it; `power phone off`
withdraws it, and `pair` then makes a new one. Questions Power asks before risky actions are asked of the phone too.

To build the app: JDK 17 to 25 and the Android SDK, then `./gradlew assembleRelease` in `phone/`.

## Safety
Installed apps, folders and web pages open without confirmation. "Open the projects folder", "buka folder skripsi di drive D"
or "buka folder src di folder project" finds a folder by name on every fixed drive; "browser" means the default browser.
"Buka PDF skripsi bab 2", "open the file budget 2026" or "buka file foto wisuda di folder keluarga" finds a document,
picture, video or archive by name, in your own folders first; of several that fit, the newest. Power asks for a "yes" before it:
- runs a command;
- opens a terminal or a file that can run;
- types in a terminal;
- presses Enter or pastes in a terminal, or in a Claude or Tern window;
- presses Enter anywhere else except the address bar, unless you asked for it, because it may send a message;
- clicks something that sends, deletes or spends.

## Privacy
Screenshots and the memory go to the language model you configure. With a hosted provider, they leave your PC.
The names of songs go to YouTube, the city to Open-Meteo, and questions for the web to Google, or to Tavily with a key.

| File | Contents |
|------|----------|
| `memory.md` | Lasting facts about you, one per line, at most 2500 characters. Edit or delete lines freely. The previous version is `memory.md.bak`. |
| `conversations/<date>.md` | What was said and done each day |
| `reminders.json` | Reminders and timers that are still to come |
| `power.log` | The same, with timings and errors |

These files are plain text in the project folder and are excluded from Git, as is `.env`. Speech that was not
meant for Power is not written to them.

## Development
Run the tests with `cargo test`. The design is described in `docs/superpowers/specs`.

### Code layout
A module with parts of its own keeps them in a folder of the same name, for example `ears.rs` and `ears/`.

| Path in `src` | Contents |
|---|---|
| `main.rs`, `config.rs`, `log.rs`, `system.rs` | Command line, `.env`, log file, processes and autostart |
| `session.rs` | The hands-free loop: wake phrase, pauses, interruptions, sleep |
| `ears/` | Microphone, splitting speech into utterances, the end of a sentence, whisper.cpp, wake and stop phrases |
| `brain/` | The conversation, model calls, instructions, instant commands, finding things on the screen |
| `tools/`, `screen.rs` | What the model can do: open, search, click, type, run commands |
| `voice/` | Supertonic, Pocket TTS, playback |
| `widget/` | The hologram window, its drawing and its captions |
| `memory.rs`, `reminders.rs`, `lang.rs` | Long-term memory, reminders and battery, English and Indonesian |

Before a commit, run `cargo fmt`, `cargo clippy --all-targets` and `cargo test`.

To see how well a model picks its tools, stop Power and run
`cargo test the_model_picks -- --ignored --nocapture`. It asks the model in `.env` the requests of
`src/brain/cases.txt` and carries nothing out. A new model should get at least nine in ten right.

### Backlog
- Phone app and phone-to-PC link; waking a sleeping PC.
- Echo cancellation where Windows has none. Most laptop microphones already have it from their driver.
- Test transcription with recordings of the owner's own voice.

## The team
M. Rizki Algipari, Muhammad Ilham Fajri and Yonathan Rinfi.

## License
[Apache License 2.0 with the Commons Clause](LICENSE): use it, study it, change it and share it, at home or at
work, but do not sell it, or a service whose value comes mainly from it. Keep [NOTICE](NOTICE) and the licence
with every copy, under any name. This is source-available, not open source in the OSI sense.

The licence covers the code of this project only. whisper.cpp, llama.cpp, sherpa-onnx, the speech and language
models, the voices and the Rust libraries have their own licences; check them before passing them on. The
Pocket TTS voice `alba`, for one, is CC BY 4.0.
