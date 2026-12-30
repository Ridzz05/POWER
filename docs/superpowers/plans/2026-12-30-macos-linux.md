# Power on macOS and Linux Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Power runs natively on an Apple Silicon Mac (M4 first), then on Linux, with Windows unchanged.

**Architecture:** One crate. A module that talks to the system gets a per-system file with the same public functions, chosen by
`#[cfg_attr(target_os = "...", path = "...")]`; the brain, the parsers, the phone link and the settings page stay shared.
What a system cannot do yet returns `Err("... is not available on this system yet")`, never a silent success.

**Tech Stack:** Rust 1.95, cpal, sherpa-onnx (shared), whisper.cpp `whisper-server`, Pocket TTS, `core-graphics` (macOS input only).

**Spec:** the owner's request of 2026-12-30: run natively on Linux and macOS, to be tried on a friend's M4 Mac. There is no
design document.

## Global Constraints
- Windows behaviour and tests do not change. CI stays green on Windows after every task.
- Speech recognition and speech synthesis stay on the computer. Spoken tests are in English.
- Anything that executes code still needs the owner's "yes", on every system.
- No keys, personal data, `memory.md` or logs in commits.

## Review Focus
1. "Open terminal", iTerm, a `.command`, `.sh` or `.app` file on macOS: asks first, as PowerShell does on Windows (Task 4).
2. Typing or Enter while Terminal or a coding agent is in front: refused or asked, not sent (Task 4).
3. A permission macOS has not given (Microphone, Accessibility, Screen Recording): said by name, not reported as done (Tasks 3, 4).
4. Power is killed: `whisper-server` and `pocket-tts` do not stay running and holding their ports (Task 2).
5. `.env` or the data folder has a space in its path (`Application Support`): everything still starts (Task 2).

## Stages
| Stage | What works at the end | Needs the Mac |
|---|---|---|
| Tasks 1, 2 | It compiles and its tests pass on macOS and Linux | no, CI does it |
| Task 3 | Talk to Power on the M4: it hears, thinks and answers | yes |
| Task 4 | Apps, files, volume, screenshot, typing and clicking | yes |
| Task 5 | Start at login and one-line install | yes |
| Task 6 | The same on Linux | a Linux PC |

Not in this plan: the sphere and captions on screen (Win32 and OpenGL; a plan of its own), reading a window's controls by
name (macOS Accessibility tree), and volume of one app. Until then `look` uses a screenshot and the vision model.

## Before Task 3, ask the friend
- Mac model, memory in GB, macOS version, free disk (speech needs about 2 GB).
- Homebrew installed, and that they are willing to grant Microphone, Accessibility and Screen Recording.
- Their own API key. Do not send ours.

---

### Task 1: Compile on macOS and Linux

**Files:**
- Modify: `Cargo.toml` (`windows`, `windows-sys` move to `[target.'cfg(windows)'.dependencies]`)
- Modify: `src/main.rs` (DPI call under `#[cfg(windows)]`), `.github/workflows/check.yml`
- Create, as stubs where there is nothing portable: `src/screen/unix.rs`, `src/widget/headless.rs`, `src/system/unix.rs`,
  `src/tools/device_unix.rs`, `src/tools/launch_unix.rs`, `src/ears/key_unix.rs`

**Interfaces:**
- Produces: each stub file has the same `pub fn` signatures as its Windows module.

- [ ] **Step 1:** Add to `check.yml` a matrix job on `macos-14` (Apple Silicon) and `ubuntu-latest` running
  `cargo test --locked`. Ubuntu first installs `libasound2-dev libspeechd-dev clang pkg-config`.
- [ ] **Step 2:** Push to a branch `mac-linux`. Expected: both new jobs FAIL on Windows imports.
- [ ] **Step 3:** Add the per-system files and `cfg` gates until both compile. Replace `BCryptGenRandom` and `BCryptHash` in
  `src/phone.rs` and `src/panel.rs` with `ring::rand::SystemRandom` and `ring::digest::SHA1_FOR_LEGACY_USE_ONLY` on every
  system, and `GetLocalTime` in `src/log.rs` and `src/reminders.rs` with a `now()` that uses `libc::localtime_r` on Unix.
- [ ] **Step 4:** `cargo test --locked` passes on all three. Tests of Windows paths and programs are `#[cfg(windows)]`.
- [ ] **Step 5:** Commit: `build: compile on macOS and Linux`.

### Task 2: Folders and child processes

**Files:** Modify: `src/config.rs`, `src/ears/whisper.rs`, `src/voice/pocket.rs`, `src/system/unix.rs`

**Interfaces:**
- Produces: `config::local() -> Result<PathBuf, String>` gives `%LOCALAPPDATA%`, `~/Library/Application Support`, or
  `$XDG_DATA_HOME` (else `~/.local/share`). `whisper::files(dir) -> (PathBuf, PathBuf)` gives on Unix the `whisper-server`
  found in `PATH`, and the model under `dir/models`.

- [ ] **Step 1:** Tests: `data_folder_on_this_system` (ends with the folder above, a space kept);
  `a_server_ends_with_power` (start `sleep 60` with `system::start_server`, drop the guard, the process is gone).
- [ ] **Step 2:** Run them on CI. Expected: FAIL.
- [ ] **Step 3:** Implement. On Unix, put each server in Power's process group and kill it on exit and on SIGTERM/SIGINT.
  `pocket.rs` looks for `pocket-tts` without `.exe`; `panel.rs` and `phone.rs` use `config::local()`.
- [ ] **Step 4:** Tests pass. **Step 5:** Commit: `feat: data folders and speech servers on Unix`.

### Task 3: A conversation on the M4

**Files:** Modify: `src/setup.rs`, `src/status.rs`, `README.md`; Create: `docs/MAC.md`

**Interfaces:** Consumes: `config::local`, `whisper::files`. Produces: `power setup` on macOS.

- [ ] **Step 1:** Test `what_a_mac_downloads`: the list holds the same models as on Windows, the
  `pocket-tts-4.0.1-aarch64-apple-darwin.tar.gz` release with its SHA-256 from `SHA256SUMS`, and no CUDA zip.
- [ ] **Step 2:** Implement. whisper.cpp comes from `brew install whisper-cpp` (Metal); setup says so if it is missing.
- [ ] **Step 3:** On the Mac: check that `brew` gives a `whisper-server`; if not, build whisper.cpp with `-DWHISPER_METAL=ON`
  and record it in `docs/MAC.md`. Check the sherpa-onnx dylibs load from beside the program (rpath `@executable_path`).
- [ ] **Step 4:** On the Mac: `cargo build --release`, `power setup`, `power status`, `power say "Hello, sir."`,
  `power ask "what time is it"`, then `power run`: wake, ask, interrupt, goodbye. Note each time from `power.log`.
- [ ] **Step 5:** Pair the phone or tablet with the Mac. **Step 6:** Commit: `feat: Power talks on macOS`.

### Task 4: Doing things on macOS

**Files:** Modify: `src/tools/launch_unix.rs`, `src/tools/device_unix.rs`, `src/screen/unix.rs`, `src/tools/command.rs`,
`src/brain/prompts.rs`

**Interfaces:**
- Produces: `launch::open` uses `open` / `open -a`; volume and mute use `osascript`; `screen::capture` uses `screencapture`;
  `type_text`, `press`, `click_at` use `core-graphics`; `command::powershell`'s counterpart `shell(command)` runs `/bin/zsh -c`.

- [ ] **Step 1:** Tests: `terminals_and_scripts_ask_first` (`terminal`, `iterm`, `x.command`, `x.sh`, `x.app` all need a yes);
  `risky_words_on_a_mac` (`rm -rf`, `sudo`, `diskutil erase`); `a_missing_permission_is_named`.
- [ ] **Step 2:** Fail, then implement. The model is told it is on macOS and gets `shell`, not PowerShell.
- [ ] **Step 3:** On the Mac, by voice: open an app, open a folder, volume up by 10, screenshot, type in a note, close a tab,
  and ask for a terminal command and answer "no".
- [ ] **Step 4:** Commit: `feat: apps, sound, screen and keys on macOS`.

### Task 5: Start at login and install

**Files:** Modify: `src/system/unix.rs`, `.github/workflows/release.yml`; Create: `install.sh`

- [ ] **Step 1:** Test `the_login_entry_quotes_its_path` for the LaunchAgent plist (`~/Library/LaunchAgents/com.power.plist`,
  `run --asleep`).
- [ ] **Step 2:** `autostart(on)` and `starts_at_logon()`; the release adds `power-macos-arm64.tar.gz`, marked not latest.
- [ ] **Step 3:** `install.sh` mirrors `install.ps1`: check digest, ask for the key without echo, write `.env` mode 600.
- [ ] **Step 4:** Try on the Mac. The program is not signed: record what Gatekeeper asks in `docs/MAC.md`.
- [ ] **Step 5:** Commit: `feat: install and start Power on macOS`.

### Task 6: Linux

**Files:** Modify: the `unix.rs` files under `cfg(target_os = "linux")`, `install.sh`, `.github/workflows/release.yml`

- [ ] **Step 1:** Voice loop as Task 3, with `pocket-tts-4.0.1-x86_64-unknown-linux-gnu.tar.gz` and a built `whisper-server`.
- [ ] **Step 2:** `xdg-open`, `wpctl` for sound, a systemd user unit for login.
- [ ] **Step 3:** Typing, clicking and screenshots on X11 only; on Wayland say it is not available.
- [ ] **Step 4:** Test on one real Linux PC. **Step 5:** Commit: `feat: Power on Linux`.
