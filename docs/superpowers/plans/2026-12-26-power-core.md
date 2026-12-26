# Power Core Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: superpowers:executing-plans (inline, owner chose no pauses).

**Goal:** A terminal assistant in Rust: hear "hey Power", act, answer aloud, show a floating character.

**Architecture:** One binary. `whisper-server` runs as a child process; the model is reached over an OpenAI-compatible API; the character is a layered window on its own thread.

**Tech Stack:** Rust, ureq, serde_json, cpal, tts, windows-sys, sysinfo, png.

**Spec:** `docs/superpowers/specs/2026-12-26-power-core-design.md`

## Global Constraints
- Rust only in program code. English only. Nothing named Ultron.
- Model access is zrouter (`https://api.zrouter.dev/v1`), not Nara Router or 9router.
- `.env` is never committed or printed.
- Running a command (or anything that executes code) needs a spoken or typed "yes".

## Review Focus
- "Open" aimed at a script or program must ask first.
- Anything but a clear "yes" refuses a risky action.
- Power's own voice and Whisper's silence fillers must not become requests.
- A failed model call must leave the conversation usable.
- "Power" said in ordinary talk ("the power is out") must not wake it.

## Tasks
- [ ] **1. Terminal, brain, tools** (`config.rs`, `brain.rs`, `tools.rs`, `main.rs`). `power chat` takes typed requests; `power ask "<text>"` does one. Tests: `needs_confirmation`, `is_yes`, `trim_history`. Commit.
- [ ] **2. Ears and voice** (`ears.rs`, `voice.rs`). `power run`; `power hear <wav>` feeds a file through the same pipeline. Tests: `strip_wake`, `is_noise`, `Segmenter`, `resample`. Commit.
- [ ] **3. Character** (`widget.rs`, `assets/character/{idle,listening,thinking,speaking}/*.png`). Frames rendered in Blender by a throwaway script that is not committed. Test: frames load with equal size. Commit.
