# Power

A personal voice assistant for Windows, written in Rust, run from the terminal.

## Run
1. Copy `.env.example` to `.env` and set `POWER_API_KEY` (zrouter.dev), or `POWER_SERVER` for a model on this PC.
2. `cargo run --release -- run`, then say "hey Power" and your request.

Follow-ups need no wake phrase for 30 seconds. If you carry on talking before Power has acted, it
joins both parts. Talk over it to cut it off. Simple commands
("scroll down", "open Chrome", "click ...", "search for ...") run at once without the model. It can
look at the screen, click, type and press keys; screenshots go to the model provider. What happened
is written to `power.log`; talk that was not meant for Power is not. Running a command, opening
anything that can execute code, or pressing Enter outside the address bar (it may send a message)
needs a spoken "yes". Ctrl+C quits.

With `POWER_LANGUAGE=id` Power also understands Indonesian ("Hai Power, buka YouTube") and answers in
the language it was spoken to.

The hologram rests in a corner, where it can be dragged. It opens while Power listens, thinks or
speaks, with captions, the time and the PC's load; clicks then pass through it.

| Command | Does |
|---------|------|
| `power run` | Listen on the microphone |
| `power chat` | Type requests |
| `power ask <request>` | One request |
| `power hear <file.wav>` | Treat a recording as the microphone (16-bit PCM) |
| `power say <text>` | Speak a sentence, to check the voice |

## Needs
whisper.cpp (release `b5907`, CUDA 12.4) unpacked to `%LOCALAPPDATA%\power-whisper\bin`, and
`ggml-large-v3-turbo-q5_0.bin` in `%LOCALAPPDATA%\power-whisper\models`.

The first voice found is used:
1. Supertonic 3, the only one that speaks Indonesian: `sherpa-onnx-supertonic-3-tts-int8-2026-05-11`
   (sherpa-onnx release `tts-models`) unpacked to `%LOCALAPPDATA%\power-voice`.
2. [Pocket TTS](https://github.com/kyutai-labs/pocket-tts) (`alba`): the Windows release (v4.0.1) unpacked to
   a folder under `%LOCALAPPDATA%\power-voice\pocket`. The first run downloads the model from Hugging Face.
3. The built-in Windows voice.

## Backlog
- Phone app and phone-to-PC link; waking a sleeping PC.
- Echo cancellation, so interrupting works with loud speakers.
- Test transcription with recordings of the owner's own voice.
