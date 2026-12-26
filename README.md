# Power

A personal voice assistant for Windows, written in Rust, run from the terminal.

## Run
1. Copy `.env.example` to `.env` and set `POWER_API_KEY` (Nara Router).
2. `cargo run --release -- run`, then say "hey Power" and your request.

Follow-ups need no wake phrase for 30 seconds. If you carry on talking before Power has acted, it
joins both parts. Talk over it to cut it off. Simple commands
("scroll down", "open Chrome", "click ...", "search for ...") run at once without the model. It can
look at the screen, click, type and press keys; screenshots go to the model provider. What happened
is written to `power.log`. Running a command, or opening anything that can
execute code, needs a spoken "yes". Drag the character to move it. Ctrl+C quits.

| Command | Does |
|---------|------|
| `power run` | Listen on the microphone |
| `power chat` | Type requests |
| `power ask <request>` | One request |
| `power hear <file.wav>` | Treat a recording as the microphone (16-bit PCM) |

## Needs
whisper.cpp (release `b5907`, CUDA 12.4) unpacked to `%LOCALAPPDATA%\power-whisper\bin`, and
`ggml-large-v3-turbo-q5_0.bin` in `%LOCALAPPDATA%\power-whisper\models`.

## Backlog
- Phone app and phone-to-PC link; waking a sleeping PC.
- Echo cancellation, so interrupting works with loud speakers.
- Test transcription with recordings of the owner's own voice.
- The character's Blender file is `assets/character/power.blend`.
