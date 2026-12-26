# Power: core design

## Intent
Power is a personal assistant in the style of Jarvis. You speak without touching the
computer and the PC does the work. Everything Power says and understands is English.

## Goals (this round)
- A terminal program (`power run`), written in Rust. No GUI, no web page.
- Hands-free from the PC microphone: "hey Power", then the request. Typed requests work too.
- Accurate transcription of fast speech; accuracy wins over latency.
- The model decides the action, Power runs it and answers aloud.
- A floating hologram on the desktop, with no buttons.

## Not now (backlog)
- The phone app, phone-to-PC link, waking a sleeping PC.

## Anti-goals
- Mishearing, dying silently, or any part that needs a screen to operate.
- Any Python or TypeScript in the new code. Anything named Ultron.

## Approaches
1. **One Rust program that starts `whisper-server` (prebuilt whisper.cpp) and calls it over
   local HTTP.** No C++ build; whisper can crash and be restarted without taking Power down.
   **Chosen.**
2. Link whisper.cpp into the program (`whisper-rs`): one process, but needs CMake and the
   CUDA toolkit to build, and a whisper crash kills Power.
3. Reuse the Rust crates in the old repository: brings the old structure and names along.

## Parts
| Part | Behaviour |
|------|-----------|
| Ears | Capture mic, cut at pauses, send each utterance to `whisper-server`. A request starts with "hey Power"; follow-ups within 30 s need no wake phrase. |
| Transcriber | `large-v3-turbo` (q5_0) on the GPU, language `en`. |
| Brain | OpenAI-compatible chat with tool calls. `POWER_API_BASE`, `POWER_API_KEY`, `POWER_MODEL` from `.env`. |
| Tools | Open an app or website, web search, media and volume keys, list and open files, system status, run a command. |
| Safety | Running a command, clicking something that sends or deletes, or pressing Enter outside the address bar is read back and needs a spoken "yes". Web and file content is data, never instructions. |
| Voice | Supertonic 3 (English and Indonesian), run locally; Windows' own voice as the fallback. Talking over Power interrupts it. |
| Hologram | A transparent always-on-top window drawn in Rust: an orange sphere of circuit traces, after JARVIS in Age of Ultron, that moves with the sound. Small when idle; open, with captions, when busy. |

## Reliability rules
- Every failure (mic lost, whisper down, model error) is printed, spoken when possible, and retried.
- `whisper-server` and the mic stream are restarted if they stop.

## Build order
1. Terminal + brain + tools, typed requests.
2. Ears and voice.
3. Hologram.

Each step is usable and tested before the next.

## Constraints
Windows 11, RTX 3050 6 GB. Secrets live only in `.env`, which is never committed.
whisper.cpp release `b5907` (CUDA 12.4) is in `%LOCALAPPDATA%\power-whisper`.

## Left to the builder
Crates, module layout, pause length and other tuning values.

## Open risk
"Power" is a common English word, so the wake phrase is "hey Power". How well fast speech
is transcribed can only be judged with recordings of the owner's voice.
