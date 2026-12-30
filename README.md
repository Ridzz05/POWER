# Power

**English** | [Bahasa Indonesia](docs/i18n/README.id.md) | [Deutsch](docs/i18n/README.de.md) | [Español](docs/i18n/README.es.md) | [Français](docs/i18n/README.fr.md) | [Português (Brasil)](docs/i18n/README.pt-BR.md) | [Русский](docs/i18n/README.ru.md) | [العربية](docs/i18n/README.ar.md) | [हिन्दी](docs/i18n/README.hi.md) | [简体中文](docs/i18n/README.zh-CN.md) | [日本語](docs/i18n/README.ja.md) | [한국어](docs/i18n/README.ko.md)

[![Check](https://github.com/Ridzz05/POWER/actions/workflows/check.yml/badge.svg)](https://github.com/Ridzz05/POWER/actions/workflows/check.yml)
[![Rust 1.95+](https://img.shields.io/badge/Rust-1.95+-B7410E?logo=rust&logoColor=white)](https://www.rust-lang.org)
![Windows 11](https://img.shields.io/badge/Windows-11-0078D4)
[![whisper.cpp b5907](https://img.shields.io/badge/whisper.cpp-b5907-4B5563)](https://github.com/ggml-org/whisper.cpp)
[![llama.cpp](https://img.shields.io/badge/llama.cpp-optional-4B5563)](https://github.com/ggml-org/llama.cpp)
[![sherpa-onnx 1.13.8](https://img.shields.io/badge/sherpa--onnx-1.13.8-4B5563?logo=onnx&logoColor=white)](https://github.com/k2-fsa/sherpa-onnx)
![CUDA 12.4](https://img.shields.io/badge/CUDA-12.4-76B900?logo=nvidia&logoColor=white)

Power is a voice assistant for Windows 11, written in Rust. Say "hey Power" and it opens apps, folders and files,
searches the web, reads the screen, clicks, types, runs commands and sets reminders. It answers aloud in English,
Indonesian or Mandarin, with a holographic sphere on the desktop.

Speech recognition and speech synthesis run on your PC. The language model can run there too, or you can use any
provider with an OpenAI-compatible API.

https://github.com/user-attachments/assets/dcdf1373-a4c7-4b8d-9f5d-bca6776822bf

**Install** (Windows 11 with an NVIDIA GPU, and your own API key): paste this into PowerShell and press Enter.
[What it does](#one-line).

```powershell
irm https://raw.githubusercontent.com/Ridzz05/POWER/main/install.ps1 | iex
```

## Contents
- [What it can do](#what-it-can-do)
- [Requirements](#requirements)
- [Installation](#installation)
- [Configuration](#configuration)
- [Usage](#usage)
- [Phone app](#phone-app)
- [How it works](#how-it-works)
- [Safety and privacy](#safety-and-privacy)
- [Troubleshooting](#troubleshooting)
- [Development](#development)
- [Contributing](#contributing)
- [Team](#team)
- [License](#license)

## What it can do

| Area | Say, for example |
|------|------------------|
| Apps, folders and files | "Open Microsoft Word", "buka folder skripsi di drive D", "open the file budget 2026" |
| Browser and screen | "Search for train tickets", "click Sign in", "tutup tab YouTube" |
| Windows, volume and brightness | "Switch to Chrome", "set the volume to 50%", "redupkan layar", "take a screenshot" |
| Music, weather and questions | "Play the song Bohemian Rhapsody", "cuaca hari ini gimana?" |
| Quick answers | "What is 15% of 240?", "100 dolar berapa rupiah?", "what time is it in Tokyo?", "apa berita hari ini?" |
| Reminders, lists and notes | "Remind me at 7 pm to call the bank", "tambahkan susu ke daftar belanja", "what's on my agenda today?" |
| Power itself | "Change color to blue", "buka setting", "go to sleep" |

The [user guide](docs/GUIDE.md) describes each of these in full.

## Requirements
- Windows 11.
- [Rust](https://www.rust-lang.org/tools/install) 1.95 or later, only to build Power yourself.
- An NVIDIA GPU for the CUDA build of whisper.cpp. Power has been tested with a 6 GB GPU that speech recognition shares with
  a local language model.
- A language model that supports tool calls and images, on this PC or from a provider. A separate model can read
  the screen.

## Installation
### One line
In PowerShell:

```powershell
irm https://raw.githubusercontent.com/Ridzz05/POWER/main/install.ps1 | iex
```

[`install.ps1`](install.ps1) downloads the built program from this repository's releases into `%LOCALAPPDATA%\power` and
checks it, asks for your own API key and writes `.env` there, then runs `power setup` (below, about 1.4 GB, which asks
first), starts Power and sets it to start at every logon. It does not install the Pocket TTS voice; Supertonic speaks.
Run the same line again to update; `.env`, memory and settings stay. To remove Power, run
`& "$env:LOCALAPPDATA\power\power.exe" autostart off` and `stop`, then delete the `power`, `power-whisper` and `power-voice`
folders in `%LOCALAPPDATA%`.

A release for it is made by pushing a tag such as `pc-v0.1.0`.

### macOS (in progress)
Power compiles and its tests pass on Apple Silicon in CI, where `power setup` also installs speech, but it **has not been
run on a real Mac**. Opening apps, volume, typing, clicking and the sphere answer "not available". Talking to it is untried.

1. Install Apple's command line tools: `xcode-select --install`
2. Install [Rust](https://www.rust-lang.org/tools/install), then open a new terminal:
   ```sh
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   ```
3. Get the code:
   ```sh
   git clone https://github.com/Ridzz05/POWER.git
   cd POWER
   ```
4. Build and test:
   ```sh
   cargo test
   cargo build --release
   ```
5. Settings: `cp .env.example .env`, then open `.env` and put your own key after `POWER_API_KEY=`. Never commit or send it.
6. Ask:
   ```sh
   cargo run --release -- ask "what is 20 percent of 80"
   cargo run --release -- ask "what time is it"
   ```

If a step fails, open an [issue](https://github.com/Ridzz05/POWER/issues) with the command, the error, the Mac model and
the macOS version, without your key.

To try talking, also install [Homebrew](https://brew.sh), then get speech (about 750 MB; whisper.cpp is built on the Mac):

```sh
brew install cmake
cargo run --release -- setup
cargo run --release -- status
cargo run --release -- say "Hello, sir."
cargo run --release -- run
```

macOS asks for the microphone the first time; allow it for the terminal that runs Power.

### 1. Power
To build it yourself instead:

1. Clone this repository, copy `.env.example` to `.env` and fill in the [settings](#configuration).
2. Run `cargo run --release -- setup`. It lists what speech needs and is not there yet, with sizes and addresses, asks, and
   then downloads and checks it: whisper.cpp, a speech model, Smart Turn and the Supertonic voice, about 1.4 GB. With
   `setup --large` it takes the larger speech model.
3. Run `cargo run --release -- run`, then say "hey Power" and your request.

To start Power at every logon, run `cargo run --release -- autostart on`. This installs a copy in `%LOCALAPPDATA%\power`,
which still reads `.env` from the project folder, so keep that folder in place. Power looks for `.env` in the current folder,
then beside `power.exe`, then in the project folder, and keeps its own files where it finds it.

Sections 2 and 3 are for choosing the parts yourself.

### 2. Speech recognition
1. Download `whisper-bin-win-cuda-12.4.0-x64.zip` from whisper.cpp release
   [`b5907`](https://github.com/ggml-org/whisper.cpp/releases/tag/b5907) and unpack it to
   `%LOCALAPPDATA%\power-whisper\bin`.
2. Put one of these [Whisper models](https://huggingface.co/ggerganov/whisper.cpp/tree/main) in
   `%LOCALAPPDATA%\power-whisper\models`. If both are there, Power uses the larger one.

   | Model | GPU memory | Correct commands: Indonesian | English |
   |-------|-----------:|-----------:|--------:|
   | `ggml-large-v3-turbo-q5_0.bin` | 0.9 GB | 89 of 108 | 56 of 60 |
   | `ggml-large-v3-q5_0.bin` | 1.7 GB | 96 of 108 | 59 of 60 |

   The commands were short, spoken by synthetic voices, with echo and noise added.
3. Optional: put [`smart-turn-v3.2-cpu.onnx`](https://huggingface.co/pipecat-ai/smart-turn-v3) (8 MB, BSD 2-clause) in the
   same `models` folder. With it, Power hears whether a sentence was finished and waits when you pause to think.

### 3. Voice
Power uses the first voice it finds:
1. Supertonic 3, the only one of the three set up for Indonesian. Unpack
   `sherpa-onnx-supertonic-3-tts-int8-2026-05-11` (sherpa-onnx release
   [`tts-models`](https://github.com/k2-fsa/sherpa-onnx/releases/tag/tts-models)) to `%LOCALAPPDATA%\power-voice`.
2. [Pocket TTS](https://github.com/kyutai-labs/pocket-tts) (`alba`). Unpack the Windows release (v4.0.1) to a folder under
   `%LOCALAPPDATA%\power-voice\pocket`. The first run downloads the model from Hugging Face.
3. The built-in Windows voice, which needs no setup.

With `POWER_VOICE` set, English stays with that Pocket TTS voice and Supertonic speaks only Indonesian. Mandarin has
a [voice of its own](docs/GUIDE.md#mandarin).

## Configuration
Power reads these settings from `.env`:

| Setting | Purpose |
|---------|---------|
| `POWER_API_BASE` | Address of the OpenAI-compatible API |
| `POWER_API_KEY` | Key for that API; any value, such as `local`, for a model on this PC |
| `POWER_MODEL` | Model name |
| `POWER_VISION_MODEL` | Optional: a different model to read the screen |
| `POWER_LANGUAGE` | Optional: `id` for Indonesian or `zh` for Mandarin, as well as English |
| `POWER_SERVER` | Optional: the command that starts a model server on this PC |
| `POWER_FOLLOW_UP` | Optional: seconds after a reply in which no wake phrase is needed; default 30, `0` to always need it. Also set by voice ("set the follow-up to 45 seconds", "durasi follow up 1 menit", at most 5 minutes), which is kept in `settings.json` and wins over this |
| `POWER_VOICE` | Optional: another Pocket TTS voice, such as `george`, `paul` or `charles`; else `alba` |
| `POWER_MIC` | Optional: part of a microphone's name, such as `AudioRelay`; else the Windows default |
| `POWER_CITY` | Optional: your city for the weather; else the one you told Power you live in |
| `POWER_SEARCH_KEY` | Optional: a [Tavily](https://tavily.com) key, for answers from the web without opening the browser |
| `POWER_LOG_IGNORED` | Optional: `1` also writes speech that was not meant for Power to `power.log`, to find out why it was ignored |
| `POWER_TALK_KEY` | Optional: a key to hold while you talk, such as `ctrl+space` or `f9`; what you say then needs no wake phrase |

### Running the language model locally
Set `POWER_SERVER` to a `llama-server` command, as shown in `.env.example`, and point `POWER_API_BASE` at its port. Power
starts the server, stops it while asleep to free the memory, and stops it on exit. Reading the screen needs the model's
`--mmproj` file. This setup has been tested with Qwen3.5 4B (Q4_K_M) on a 6 GB GPU.

## Usage
The commands below assume `target\release` is on your `PATH`. Otherwise, replace `power` with `cargo run --release --`.

| Command | Description |
|---------|-------------|
| `power run` | Listen on the microphone |
| `power run --asleep` | Start hidden and wait for the wake phrase |
| `power stop` | Stop the running assistant |
| `power setup` or `setup --large` | Download what speech needs and is missing |
| `power status` | Tell what is installed, running or missing |
| `power settings` | Open the settings page |
| `power learn` | Learn the owner's voice from five sentences (downloads a 40 MB model the first time). After a restart, `power.log` tells how much each voice sounds like the owner's. **Nothing is refused by it yet**, and it is no lock: a recording or a clone passes. Only numbers are kept, on this PC, in `power-voice/owner.json` |
| `power learn off` | Forget the owner's voice |
| `power phone pair` or `off` | Show the phone pairing code, or withdraw it |
| `power autostart on` or `off` | Start at logon, or stop doing so. Without either word, tells which it is |
| `power chat` | Type requests |
| `power ask <request>` | Send one request |
| `power hear <file.wav>` | Treat a recording as the microphone (16-bit PCM) |
| `power score <folder>` | Tell how many recordings of your voice are heard word for word: each `name.wav` (16-bit PCM) needs a `name.txt` with what you said |
| `power say <text>` | Speak a sentence, to check the voice |

Say "hey Power", "hello Power" or "Peter", then your request. For 30 seconds after a reply you can go on without the wake
phrase. To interrupt a reply, say "stop" or "hey Power". "Go to sleep" hides Power until you call it again.

With `POWER_LANGUAGE=id`, Power also understands Indonesian ("Hai Power, buka YouTube") and answers in the language you used.

Say "open your settings", or run `power settings`, to change the size, the colours, the captions, the language of the
labels and whether Power starts at logon. See the [user guide](docs/GUIDE.md) for everything else.

## Phone app
The Android app in `phone/` (Android 10 or later) makes your phone Power's microphone and, if you like, its speaker.
Everything still runs on the PC.

1. Install the APK from the latest [release](../../releases).
2. On the PC, allow Power in the Windows firewall and say "show the QR code" ("buka QR").
3. In the app, scan the code, then talk to Power as you would at the desk.

One phone or tablet is linked at a time:

| What happens | Result |
|---|---|
| A device connects while none is linked | Its microphone is heard instead of the PC's, and Power's voice plays there if its speaker is on |
| A second device connects, or is newly paired | It waits and keeps trying ("cannot reach the PC"); the linked one is not disturbed |
| The linked device disconnects, or says nothing for 10 s | A waiting device takes over, else the PC's microphone and speakers are used again |
| To move to another device | Disconnect the linked one first |
| To stop Power hearing at all | `power stop` on the PC: disconnecting a phone does not mute the PC |

Anyone with the code can talk to your PC, so do not share it. The [user guide](docs/GUIDE.md#phone) covers use away from home,
how to withdraw a code and how the link is protected.

## How it works
Power is one Windows program, `power.exe`. It starts two helper servers on this PC: whisper.cpp for speech recognition and, if
you run the language model locally, llama.cpp.

```mermaid
flowchart TD
    mic["Microphone or phone app"] -->|"speech"| whisper["whisper.cpp: speech to text"]
    whisper -->|"wake phrase, held key or follow-up"| rules["Rules for simple commands"]
    rules -->|"recognised"| tools["Tools"]
    rules -->|"exact answer, such as a sum"| voice["Voice, captions and hologram"]
    rules -->|"anything else"| model["Language model, on this PC or at a provider"]
    model -->|"tool call"| tools
    tools -->|"result"| model
    tools -->|"at once, or after your yes if risky"| windows["Windows: apps, files, screen, mouse, keyboard"]
    model -->|"answer"| voice
```

1. **Listening.** Power splits the sound into utterances and ends one after 0.6 seconds of silence. With the Smart Turn
   model, it also judges by the voice whether you have finished.
2. **Recognition.** whisper.cpp turns the utterance into text and tells Indonesian from English. Without a wake phrase, and
   outside the 30 seconds after a reply, Power ignores what it heard.
3. **Deciding.** Rules in the program recognise simple commands such as "scroll down" or "open Chrome" and run them at once.
   Everything else goes to the language model, which may call one tool after another before it answers.
4. **Acting.** Tools work through Windows itself. Before a risky action, Power asks and waits for a "yes".
5. **Answering.** The reply is spoken while it is still being made, and the hologram shows it as captions. Power keeps listening
   for "stop" and "hey Power" meanwhile.

### What it uses in Windows

| Task | Windows component |
|------|-------------------|
| Hear and speak | The default microphone and speaker, through WASAPI |
| Find and press buttons, links and tabs | UI Automation, the accessibility tree that screen readers use |
| Read the screen | A GDI screenshot, sent to the vision model; Power's own window is left out of it |
| Click and type elsewhere | `SendInput`, once you have stopped using the mouse and keyboard |
| Open apps and files | The Start menu's list of apps and the Windows shell |
| Run commands | PowerShell, after a "yes" |
| Show the hologram | A transparent layered window that stays on top |
| Start at logon | The `Run` key of the current user in the registry |
| End its servers | A job object, so that they stop with Power even after a crash |

### Local ports

| Port | Used for | Reachable from |
|-----:|----------|----------------|
| 8176 | Phone app, over TLS; only after pairing is turned on | The network |
| 8177 | `power stop`, and keeping a second Power from starting | This PC |
| 8178 | whisper.cpp | This PC |
| 8179 | Settings page | This PC |
| 8188 | Pocket TTS, if that voice is used | This PC |

A local language model uses the port you set in `POWER_SERVER`.

## Safety and privacy
Installed apps, folders and web pages open without confirmation. Power asks for a "yes" before it:
- runs a command;
- opens a desktop shortcut, a terminal or a file that can run;
- types in a terminal;
- presses Enter or pastes in a terminal, or in a Claude or Tern window;
- presses Enter anywhere else except the address bar or a search box, unless you asked for it, because it may send a message;
- clicks something that sends, deletes or spends;
- empties one of your lists.

Bypass mode, which you turn on and off by voice, skips these questions for ten minutes; it then ends by itself, and it is off at every start. Nothing is done on the strength of what was read from a web page, or from the screen, when you only asked a question. What the screen work draws on is in [docs/REFERENCES.md](docs/REFERENCES.md).

Screenshots and the memory go to the language model you configure. With a hosted provider, they leave your PC. The
names of songs go to YouTube, the city to Open-Meteo, the currencies to convert to Frankfurter, and questions for the web to
Google, or to Tavily with a key. Headlines are read from Antara or BBC News.
Speech is recognised on this PC, unless you set `POWER_STT=groq`: then what the microphone picks up goes to Groq.

| File | Contents |
|------|----------|
| `memory.md` | Lasting facts about you, one per line, at most 2500 characters. Edit or delete lines freely. The previous version is `memory.md.bak`. |
| `conversations/<date>.md` | What was said and done each day |
| `lists.md` | Your lists and notes; edit them freely |
| `reminders.json` | Reminders and timers that are still to come |
| `power.log` | What was said and done, with timings and errors. Past 1 MB, only the newest half is kept |

These files are plain text in the project folder and are excluded from Git, as is `.env`. Speech that was not meant for
Power is not written to them, unless you set `POWER_LOG_IGNORED`. Tell the people around you if you do.

## Troubleshooting

| Problem | What to try |
|---------|-------------|
| Power does not start, or something is missing | Run `power status`: a line marked with `!` says what to fix. `power setup` downloads missing speech files |
| Power mishears short commands | Use the larger Whisper model from [Installation](#2-speech-recognition), and check `POWER_MIC` |
| The GPU runs out of memory, or replies become slow | Remove `ggml-large-v3-q5_0.bin`, so that Power uses the smaller model |
| Power opens nothing, or the wrong thing | Look in `power.log` for what it heard and what it did |
| The phone does not connect | Allow Power in the Windows firewall, also for public networks if yours is one, and check that both are on the same network |
| A rebuilt Power behaves like the old one | Run `power stop`, then `power autostart on`, to update the installed copy |

If that does not help, open an [issue](../../issues) with the steps and the lines from `power.log`. Remove personal details first.

## Development
Before a commit, run `cargo fmt`, `cargo clippy --all-targets` and `cargo test`. GitHub runs the same checks on every push
and pull request, and builds the phone app. The design is described in `docs/superpowers/specs`.

To see how well a model picks its tools, stop Power and run `cargo test the_model_picks -- --ignored --nocapture`. It asks the
model in `.env` the requests of `src/brain/cases.txt` and carries nothing out. A new model should get at least nine in
ten right.

### Code layout
A module with parts of its own keeps them in a folder of the same name, for example `ears.rs` and `ears/`.

| Path in `src` | Contents |
|---|---|
| `main.rs`, `config.rs`, `log.rs`, `system.rs`, `status.rs`, `setup.rs` | Command line, `.env`, log file, processes and autostart, `power status`, `power setup` |
| `session.rs` | The hands-free loop: wake phrase, pauses, interruptions, sleep |
| `ears/` | Microphone, splitting speech into utterances, the end of a sentence, whisper.cpp, wake and stop phrases |
| `brain/` | The conversation, model calls, instructions, instant commands, finding things on the screen |
| `tools/`, `screen.rs` | What the model can do: open, search, click, type, run commands |
| `voice/` | Supertonic, Pocket TTS, playback |
| `widget/` | The hologram window, its drawing and its captions |
| `memory.rs`, `reminders.rs`, `lists.rs`, `briefing.rs`, `lang.rs` | Long-term memory, reminders and battery, lists and notes, the day at a glance, English and Indonesian |

To build the phone app, use JDK 17 to 25 and the Android SDK, and run `./gradlew assembleRelease` in `phone/`.

### Backlog
- Waking a sleeping PC.
- Echo cancellation where Windows has none. Most laptop microphones already have it from their driver.

## Contributing
Report problems and suggest changes in the [issues](../../issues). [CONTRIBUTING.md](CONTRIBUTING.md) tells how to report,
build and send a change.

The translations in `docs/i18n` cover installation and use. This English README takes precedence where they differ. They have
not been reviewed by native speakers yet, so corrections are welcome.

## Team
M. Rizki Algipari, Muhammad Ilham Fajri and Yonathan Rinfi.

## License
[Apache License 2.0 with the Commons Clause](LICENSE): use it, study it, change it and share it, at home or at
work, but do not sell it, or a service whose value comes mainly from it. Keep [NOTICE](NOTICE) and the licence
with every copy, under any name. This is source-available, not open source in the OSI sense.

The licence covers the code of this project only. whisper.cpp, llama.cpp, sherpa-onnx, the speech and language
models, the voices and the Rust libraries have their own licences; check them before passing them on. The
Pocket TTS voice `alba`, for one, is CC BY 4.0.
