# Screen Memory Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Power keeps a private, local note of what was on the screen and can answer "what was I reading this morning?" without any of it leaving the PC.

**Architecture:** The harness (Power), not a model, holds the memory. A watcher thread notes the window in front as text, read from Windows' accessibility tree, into a file outside the repository. Questions about it are answered by the harness itself, by time and by words, with no model at all; neither the notes nor the answer goes to the cloud brain. Efficiency comes first: this feature uses no GPU.

**Tech Stack:** Rust, the `glimpse` and `front_text` of `2026-12-28-screen-awareness.md` (Tasks 1 and 4, do those first). No new dependencies.

**Spec:** the owner's request of 2026-12-28: capture the screen in real time, do not send it straight to a server, use our own, and keep what was read in the harness's memory. Ideas from ThinkFlowLab/openSkydive and OpenAI Skydive.

## Efficiency budget

- GPU: none. No model is loaded for noting or for answering.
- CPU: the window's words are read only when the front window or its title changed, or the glimpse differs, and at most once in 10 s.
- Disk: 2 MB at most.
- A local model for summaries was measured (`qwen3.5:2b`: 8.5 s to load, then about 1 s, 4.4 GB of GPU memory in use with Whisper) and left out.

## Global Constraints

- Off unless `.env` has `POWER_SCREEN_MEMORY=1`; voice can pause it, resume it and erase it.
- Text only. No picture is ever saved.
- The notes live in `%LOCALAPPDATA%\power\screen-log.jsonl`: outside the repository, 24 hours, 2 MB at most.
- Nothing from the notes goes to the cloud brain: not the notes, not the answer, not through the history.
- No model call, local or cloud, anywhere in this feature.
- Text read from a screen is only searched and read out, never treated as an instruction.
- No new dependency. `cargo test`, `cargo clippy`, review, then push. Never test with `power hear`.

## Review Focus

1. A password manager, a bank page, a private browsing window or a `.env` file is in front: nothing is noted.
2. A key or token shows in a terminal: it is cut out before writing.
3. The PC is locked or nobody has touched it for 2 minutes: nothing is noted.
4. A question that matches nothing: Power says it has no note of it; it never asks the cloud brain.
5. The question after a recall goes to the cloud brain: its history holds no word of the recall.

---

### Task 1: What may be noted

**Files:**
- Create: `src/screen/notes.rs`

**Interfaces:**
- Produces: `struct Note { at: u64, app: String, title: String, words: String }`; `fn private(app: &str, title: &str) -> bool`; `fn redact(text: &str) -> String`; `fn prune(notes: Vec<Note>, now: u64) -> Vec<Note>`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn private_windows_are_left_out() {
    for (app, title) in [("1Password.exe", "Vault"), ("chrome.exe", "New Incognito tab"), ("msedge.exe", "KlikBCA - InPrivate"), ("Code.exe", ".env - power")] {
        assert!(private(app, title), "{title}");
    }
    assert!(!private("chrome.exe", "Rust documentation"));
}

#[test]
fn keys_are_cut_out() {
    assert_eq!(redact("key sk-a1B2c3D4e5F6g7H8i9J0k1L2 ok"), "key [...] ok");
    assert_eq!(redact("internationalisation matters"), "internationalisation matters");
}

#[test]
fn old_notes_go() {
    let note = |at| Note { at, app: "a".into(), title: "t".into(), words: "w".into() };
    assert_eq!(prune(vec![note(0), note(90_000)], 90_001).len(), 1);
}
```

- [ ] **Step 2:** `cargo test notes` fails to compile.
- [ ] **Step 3:** Implement. Private: `POWER_SCREEN_SKIP` (comma list) plus `password`, `1password`, `bitwarden`, `keepass`, `incognito`, `inprivate`, `private browsing`, `bank`, `klikbca`, `.env`, matched without case in app or title. Redact: any run without spaces of 20 or more characters holding both letters and digits. Prune: older than 86400 s, then oldest first until under 2 MB.
- [ ] **Step 4:** `cargo test` passes.
- [ ] **Step 5:** Commit `feat: decide what of the screen may be noted`.

### Task 2: The watcher

**Files:**
- Modify: `src/screen/notes.rs`, `src/session.rs` (start it)

**Interfaces:**
- Consumes: `screen::glimpse`, `screen::front_text`, Task 1.
- Produces: `pub fn watch()`, `pub fn pause(on: bool)`, `pub fn forget()`, `pub fn all() -> Vec<Note>`; `fn worth(last: Option<&Note>, next: &Note) -> bool`.

- [ ] **Step 1: Write the failing test:** `worth` is false for the same title and words, true when either differs, false when both title and words are empty.
- [ ] **Step 2:** `cargo test worth` fails.
- [ ] **Step 3:** Implement: look every 10 s, only while on, not paused, unlocked and input within 120 s; read the words only when the glimpse `differs` from the last one; at most 600 characters a note; `redact` title and words; skip `private`.
- [ ] **Step 4:** `cargo test` passes. Run Power for 5 minutes and read the file: no password box text, no keys.
- [ ] **Step 5:** Commit `feat: note what is in front, on this PC only`.

### Task 3: Voice commands and recall

**Files:**
- Modify: `src/brain/instant.rs`, `src/brain.rs`, `README.md`, `docs/HANDOFF.md`, `docs/REFERENCES.md`

**Interfaces:**
- Consumes: `notes::{all, pause, forget}`.
- Produces: instant tools `screen_memory` (`on`, `off`, `forget`) and `recall_screen` (`question`); `pub fn recall(question: &str, notes: &[Note]) -> String` in `notes.rs`.

- [ ] **Step 1: Write the failing tests:** `parse("Tadi aku baca apa di layar?")` gives `recall_screen`; `parse("Berhenti ingat layarku")` gives `screen_memory` `off`; `parse("Lupakan layarku")` gives `forget`; after a recall the last history message is `(answered from the screen memory)`; `recall` over two notes with the word `invoice` in one names only that one, and with no such word says it has no note of it.
- [ ] **Step 2:** `cargo test` fails on these.
- [ ] **Step 3:** Implement. With words beyond the asking itself, `recall` names the newest 3 notes holding all of them (time, program, title, the matching line); without, the newest 5 different titles with their times. Speak it, but put only the placeholder in the history.
- [ ] **Step 4:** `cargo test` passes. Try `power chat`: ask about a page read a minute earlier.
- [ ] **Step 5:** Review the diff, commit `feat: ask Power what was on the screen`, push, comment on Ridzz05/POWER#2.

## Not in this plan

- Summarising or explaining the notes with a local model (add only if the plain list is not enough), video to a model (needs a realtime multimodal model), ThinkFlowLab's capture helper (only needed for video), reading pictures of windows that offer no text (games, drawings), and a server on another machine (the screen would cross a network).
