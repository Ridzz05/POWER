# Dude

A personal voice assistant for Windows, written in Rust, run from the terminal.

## Run
1. Copy `.env.example` to `.env` and set `POWER_API_KEY` (zrouter.dev).
2. `cargo run --release -- run`, then say "hey Dude" and your request.

Follow-ups need no wake phrase for 30 seconds. If you carry on talking before Dude has acted, it
joins both parts. Talk over it to cut it off. Simple commands
("scroll down", "open Chrome", "click ...", "search for ...") run at once without the model. It can
look at the screen, click, type and press keys; screenshots go to the model provider. What happened
is written to `dude.log`. Running a command, or opening anything that can
execute code, needs a spoken "yes". Drag the orb to move it, scroll the mouse wheel over it to resize it, right-click
it to change its colour; or say "make the orb smaller", "change your color to blue", "hide captions".
What you say and what Dude answers appear word by word above the orb, in its colour. The choices are
kept in `settings.json` (`size`, `colour` as a name or `#rrggbb`, `captions`). Ctrl+C quits.

| Command | Does |
|---------|------|
| `dude run` | Listen on the microphone |
| `dude chat` | Type requests |
| `dude ask <request>` | One request |
| `dude hear <file.wav>` | Treat a recording as the microphone (16-bit PCM) |
| `dude say <text>` | Speak a sentence, to check the voice |

While Dude looks at the screen or clicks, its orb and captions are hidden, so it never reads or clicks itself.

## What needs a "yes"
Installed apps and web pages open straight away. Dude asks first before: running a command; opening a
terminal or a file that can run; typing or pressing Enter in a terminal; pressing Enter or pasting in a Claude or Tern
window; and clicking things that send, delete or spend.

## Waking and sleeping
`dude autostart on` installs a copy to `%LOCALAPPDATA%\dude` and starts it at logon, hidden and asleep.
Say **"hello there"** and the orb surfaces. "Goodbye", "go to sleep" or "shut down" sinks it until the next "hello there".
Only `dude stop` ends the program. While Dude is talking, "stop" or "hey Dude" interrupts it. `dude autostart off` removes it from logon.
After a rebuild, run `dude stop` and `dude autostart on` again to update the installed copy.

The settings in `.env` keep their `POWER_` names.

## Memory and conversations
After each answer Dude reviews what you said and keeps lasting facts in `memory.md` (one a line, at most
2500 characters; the previous version is `memory.md.bak`). Edit or delete lines freely. The memory is sent
to the model provider with each request. `conversations/<date>.md` holds what was said and done each day.
Neither is committed.

## Needs
whisper.cpp (release `b5907`, CUDA 12.4) unpacked to `%LOCALAPPDATA%\power-whisper\bin`, and
`ggml-large-v3-turbo-q5_0.bin` in `%LOCALAPPDATA%\power-whisper\models`.

The voice is [Pocket TTS](https://github.com/kyutai-labs/pocket-tts) (`alba`), run locally: the Windows
release (v4.0.1) unpacked to a folder under `%LOCALAPPDATA%\power-voice\pocket`. The first run downloads
the model from Hugging Face. Without it, Dude uses the built-in Windows voice.

## Backlog
- Phone app and phone-to-PC link; waking a sleeping PC.
- Echo cancellation, so interrupting works with loud speakers.
- Test transcription with recordings of the owner's own voice.
- Character: `src/orb.rs` draws it; `cargo test every_state` writes a preview to `%TEMP%\power-orb.png`.
