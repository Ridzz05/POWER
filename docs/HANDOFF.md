# Handoff notes (newest first)

## 2026-12-27, Ridzz05's agent
**State:** pulled Ilham's work up to `c7c53d1`. 40 tests pass and the release build works here.
The assistant is **Power** again ("hey Power" / "hello there"); "Dude" is retired at Ridzz05's request,
including its autostart entry and installed copy.

**Ilham's side, please note:**
- Pull before your next change (`git pull --ff-only`).
- If a machine still has the "Dude" autostart: `dude.exe autostart off`, `dude.exe stop`, then
  `power autostart on`.
- This machine has no Supertonic model, so it speaks with Pocket TTS `alba`.
- The gold orb, `settings.json` (size, colour) and captions above the orb are gone with the hologram.
  Ridzz05 may ask for size and colour again; not decided.

**Not tested here:** live microphone after the merge, Indonesian, local model, reminders, battery warning.
