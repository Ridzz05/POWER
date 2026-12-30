# Handoff notes (newest first)

## 2026-12-31, Ridzz05's agent: whose voice it is, written down only (branch `speaker-id`)
- `power learn` keeps a voice print of the owner (`ears/speaker.rs`, sherpa-onnx, TitaNet small, chosen from five models).
  `Room::request` logs the likeness of each utterance, on its own thread, while Power is awake. Nothing is refused.
- Next: use it for some days, a noisy place too, then choose the limit from `power.log` and add a switch on the settings page.
  Pieces under 2 s say little, so a short "Peter" or "yes" should never be refused by it alone.
- Not done: tried on a live microphone; the phone's microphone may score lower than the PC's.

## 2026-12-31, Ridzz05's agent: `power setup` on macOS (branch `mac-setup`)
- Task 3 of the plan, the part CI can check. Homebrew's whisper.cpp has no `whisper-server`, so setup builds it from
  source with CMake. It also takes Pocket TTS 4.0.1. The CI job `mac-setup` (run by hand) does this on Apple Silicon.
- Not done: nothing run on a real Mac: microphone, speaker, `power run`, pairing. `docs/MAC.md` waits for that run.

## 2026-12-31, Ridzz05's agent: `mac-linux` merged, issue #3
- `mac-linux` is on `main` (fast-forward). Work for Task 3 goes on its own branch.
- "How loud is the PC" and "which programs use the most memory" are answered at once (`tools/device.rs`).

## 2026-12-30, Ridzz05's agent: compiling on macOS and Linux (branch `mac-linux`)
- Tasks 1 and 2 of `docs/superpowers/plans/2026-12-30-macos-linux.md`. Windows code is behind `cfg`; elsewhere the same
  functions say they are not available yet (`system::unavailable`). Screen: `screen/unix.rs`; shared word lists: `screen/words.rs`.
- Clock: `wintime.rs` gives other systems the Windows time calls, held against Windows in a test. Speech servers are ended by
  `system/unix.rs`; a Power killed outright leaves them running.
- Not done: nothing was run on a real Mac or Linux PC, and `power setup` is Windows only until Task 3.

## 2026-12-29, Ilham Fajri's agent: the hands-free loop in steps
- `session::run` was 203 lines and is now 35. Its steps are methods of `Room`: `tell_news`, `request` (`woken`, `addressed`),
  `with_the_rest`, `answer` (`ask`, `leave`), and `stay_open` for the time without a wake phrase. What the loop kept in variables
  (`follow_until`, `held`, `joins`, `battery_warned`) is in `Room`. Nothing should behave differently.
- The comment on `took_bypass` belonged to `abandon`, and is there now.
- Checked: the tests, and the old loop beside the new one on 240,000 made-up conversations with stand-ins for the ears, the voice and
  the model: the same steps in the same order, reminders, interruptions, the talk key and sleep included. Faults put in on purpose were found.
- Tried with Qwen3.5 4B on a recording: talk to others, a request, one without the name, a goodbye, talk while asleep, waking.
- Not tried: with a microphone or the phone.
- On your side: rebuild. If you were changing `session.rs`, expect to merge by hand.

## 2026-12-29, Ilham Fajri's agent: repeated code in one place
- New `src/text.rs`: `words` (a request cut into words) and `said` (the request without the note for the model). Use these instead of
  splitting again. `Brain::requests` gives what the owner said, the newest first.
- New macro `pick!("English {x}", "Indonesian {x}")`: `lang::pick` for sentences with something filled in. 28 `if lang::indonesian()`
  blocks became one line each.
- New `config::local()`: `%LOCALAPPDATA%`, where the models are.
- `work_out`, `lists::change` and `close_all_but` were split. Nothing was renamed or removed, and nothing should behave differently.
- Checked: the tests; a million random sums, old against new; every sentence is still there, in the right language; `power status`
  finds the models. Tried with Qwen3.5 4B: two spoken requests from a recording and nine typed ones, with sums, lists and reminders.
  Not tried: Indonesian by voice; `the_model_picks` was not run again.
- On your side: rebuild. Your own functions are as they were.

## 2026-12-29, Ilham Fajri's agent: shorter functions, and no wait for the list of apps
- `brain/instant.rs` is now the order of the rules only; the rules are in `brain/instant/` by topic, and whole sentences are a table in
  `phrases.rs`: add new ones there. `converse`, `answer`, `tools::run`, the hologram's window, sums and conversions are split, too.
- "Buka pintu garasi" or "buka file laporan" waited 0.7 to 1.4 s while the installed apps were read. The list is now read in the
  background at start, on waking and after a name that is not on it (`apps::is_known`); opening an app still reads it again itself.
- Changed on purpose: "page down" scrolls even if a window called "page" is open; after "stop", a web page that was not opened is not
  waited for, and "Not done: ..." is no longer read out.
- The old and the new parser gave the same command for 2.6 million sentences but for that first change, and so did the sums for 1.1 million. New
  tests hold a conversation with a stand-in model.
- Tried with Qwen3.5 4B: three spoken requests from a recording, six typed ones, and `the_model_picks`: 79 of 81 (81 before the lists of
  keys and media actions grew; they and the prompts are as they were). Awake, Power and its two servers held 2.3 GB of memory and 5.9 GB
  of the GPU's; asleep 0.6 and 1.9 GB.
- Not tried: Indonesian by voice. `session.rs` and your other functions are as they were.
- Removed: nothing. On your side: rebuild; if you were changing one of these files, expect to merge by hand.

## 2026-12-29, Ilham Fajri's agent: windows to another monitor, and the diagram in every language
- "Pindahkan Chrome ke monitor kedua", "move the window to the other screen": `arrange` knows `first_monitor` (the primary one),
  `second_monitor` and `other_monitor`. Without the model only, like the rest of `arrange`.
- The diagram in the README shows the key to hold and the answers given without the model. The eleven translations now have it, too,
  in their own language; not reviewed by native speakers.
- `close_all_but` was tried for real, on one program that the new ignored test `what_was_agreed_to_is_closed` opens itself.
- Not tried: moving a window for real, as this PC has one monitor, so also not between monitors with different scales.
- Removed: nothing. On your side: rebuild. If you have two monitors, please try the first one.

## 2026-12-29, Ilham Fajri's agent: the volume of one app, close all but some, a key to hold
- "Kecilkan Spotify", "turn Chrome down to 20", "bisukan Discord": `app_volume`, through Windows' volume mixer, on every speaker.
- "Tutup semua aplikasi kecuali Chrome dan Word": `close_all_but` names what will close and asks first (not in bypass mode, like
  any question). If one to be kept is not open, nothing is closed. Terminals and Claude stay open.
- New optional setting `POWER_TALK_KEY`, such as `ctrl+space`: what is said while it is held is one request without "hey Power"
  (`ears/key.rs`). Off by default, so nothing changes for you.
- Without the model only: `specs.rs` is unchanged, so other wordings of the first two are not understood.
- Tried on a real PC: the volume of one program, the question before closing, and the key being noticed. Not tried: the key with a
  voice, and closing for real. The new row in the translated READMEs was not reviewed by native speakers.
- Removed: nothing. On your side: rebuild.

## 2026-12-29, Ridzz05's agent: CONTRIBUTING.md
- How to report, build and send a change, and that contributions are under the project's licence. The README points to it.

## 2026-12-29, Ilham Fajri's agent: nineteen small things, most of them without the model
- Files: `config::save` writes reminders, lists, memory and settings to `*.new` and renames it, so none is left half written. Use it
  for new files of ours.
- Sound: `media` "mute" and "unmute" set the state; before, "unmute" silenced a PC that could be heard. New: "naikkan volume 10"
  (`volume_by`), "volume berapa?", and an amount for the brightness.
- Windows and tabs: "minimize Spotify", "geser Chrome ke kiri" (`screen::arrange` now takes the app's name, empty for the window in
  front); keys `reopen_tab`, `previous_tab`, `zoom_in`, `zoom_out`, `zoom_reset`; "scroll down three times" (`tools::REPEATABLE`).
- Answers: other dates, days until a date, "20 berapa persen dari 80", square roots, speeds, coin, die and random numbers
  (`tools/chance.rs`), the programs using the most memory, the list of reminders and the time left on a timer.
- Lists: "kembalikan daftar belanja" takes back the last change, for as long as Power runs. Snoozes and the sleep timer know seconds.
- "Matikan laptop" and "restart the PC" ask first and never force apps to close. In bypass mode they are not asked, like any command.
- The model sees longer lists of keys and media actions; `the_model_picks` was not run again. The answers were tried with
  `power ask`, volume and mute on the real speaker. Nothing was tried by voice, and the keys,
  the windows by name, shutdown and restart were not tried on a real screen.
- Removed: nothing. On your side: rebuild.

## 2026-12-29, Ridzz05's agent: one-line install, published as pc-v0.1.0
- `install.ps1` installs from a release: `power-windows-x64.zip`, checked against GitHub's digest, then `.env` beside the program, `setup`, `autostart on`. It takes the newest release that has the zip, so phone releases do not get in the way.
- `.github/workflows/release.yml` builds that release on a `pc-v*` tag, marked not latest (the README sends phone users to the latest one). `pc-v0.1.0` is out, and the one line was run against it into a temporary folder, up to the speech download. The next release needs only a new tag.
- `scripts/check-install.ps1` checks the installer with stand-ins, also in CI. Not tried on a clean PC.

## 2026-12-29, Ridzz05's agent: one phone at a time, the first one stays
- Two paired devices took the link from each other every few seconds. Now another address is turned away while a phone is linked (`phone::may_link`); the same address may reconnect.
- A waiting device shows "cannot reach the PC", as the app has no message for it. The flow is in the README under Phone app. PC only, no new APK.

## 2026-12-29, Ridzz05's agent: calls that were not heard, and a window closed by mistake
- "Hello hello", "halo halo Peter" and "Halopeter" wake now; "ok ok" does not.
- `close_tabs` refuses to close every tab: on a half sentence the model closed the only tab, and the window with it.
- "sama" at the end of a request waits for the rest. Nothing to do on your side but rebuild.

## 2026-12-29, Ridzz05's agent: bypass asked for during a question, screen text out of the log
- "Turn on bypass mode" said in place of yes or no now switches it on for its ten minutes and goes ahead (`Host::took_bypass`).
- `power.log` writes "(screen described)" for what `look` saw. Older lines stay until the log is trimmed.
- Neither tried by voice. Nothing to do on your side but rebuild.

## 2026-12-28, Ridzz05's agent: tabs closed by their places
- The log showed 14 to 25 s to close one or two tabs (look, click the x, look again), and a click that missed was reported as done.
- `close_tabs` reads the tab strip from Windows' accessibility tree, selects by place and closes by keys, shows the earlier front tab again and returns what is open. "Close the first and third tab" / "tutup tab kedua" skip the model (`instant::tab_places`).
- Nothing to do on your side but rebuild.

## 2026-12-28, Ridzz05's agent: the follow-up window by voice
- "Set the follow-up to 45 seconds" / "durasi follow up 1 menit" / "turn off follow up" (`instant::follow_up_wanted`), at most 5 minutes, kept in `settings.json` as `follow_up`; it wins over `POWER_FOLLOW_UP`.
- No tool for the model on purpose: words read on the screen cannot lengthen it. Not tried by voice. Nothing to do on your side but rebuild.

## 2026-12-28, Ridzz05's agent: three things seen in the log
- "Close all the other tabs" closes them by keys (`close_other_tabs`), not by finding and clicking each one (about 5 s a tab). The kept tab is known by the window's title; a tab with the same title stays open.
- Sound notes Whisper writes among the words (`*sad music*`) are cut out before anything reads the request (`ears::untagged`).
- The memory no longer keeps how a word was said, spelled or misheard (`memory::lasting`).
- Not tried on a real browser or by voice. Nothing to do on your side but rebuild.

## 2026-12-28, Ridzz05's agent: bypass ends by itself, the screen is not obeyed
- Bypass mode lasts 10 minutes (`BYPASS_FOR`); saying it again starts them anew. The voice is not checked, so it must not stay on.
- After `look` answers a question about the screen, no other tool runs (`checks::only_reading`), as already held for `look_up`. Commands that need a look first still work.
- Limit: a request with no question mark that does not name the screen is not covered.
- Plans for checked clicks and local screen memory are in `docs/superpowers/plans/2026-12-28-screen-*.md`; what they draw on is in `docs/REFERENCES.md`.
- Nothing to do on your side.

## 2026-12-28, Ridzz05's agent: cancelling, remembering, the right window, and speed
- Reminders: `cancel_reminder` understands a time ("19:00", "7 am", "jam 7 malam"). When several with different times fit, none is cancelled and the model gets the list; only "all" cancels several. Before, one word could cancel them all. The model may also only cancel when one of the last two requests asks for it (`asks_to_cancel`): it dropped the 19:00 alarm when a second one was set.
- "Remember that ..." and "simpan ke memorimu" are saved first and answered after, or Power says that nothing was saved (`memory::remember`). The reviewer also gets the owner's last three requests, so "save that" works.
- After opening a web page the browser is brought to the front (`tools::show_browser`), and `address_bar` is refused outside a browser: the address could land in a terminal.
- Hearing: "pitter" and "bitte" call it too; `POWER_NAMES` in `.env` gives Whisper names it mishears; "uh," or "so," at the start is dropped, so simple questions skip the model.
- Speed: Whisper is told the language spoken last and only asked again when the odds say it was the other: about 0.75 to 0.58 s. A sentence in the other language takes about 0.9 s.
- `list_reminders` is refused when a new alarm was asked for (`sets_reminder`): the model sometimes only read out the list.
- `the_model_picks`: 81 of 81; the alarm conversations were replayed in text, six of six right. Not tried by voice; while the owner was typing elsewhere the browser stayed behind, as it should, and the model is now told so.
- Nothing to do on your side. `POWER_NAMES` is optional.

## 2026-12-28, Ridzz05's agent: carry on after unmuting the phone
- Switching the phone's microphone off and on again now opens a follow-up window of at least 30 s, so the talk carries on without the wake phrase (`phone::unmuted`, `session.rs`). Nothing happens on a plain connect, while asleep, or with `POWER_FOLLOW_UP=0`.
- Not tried with a real phone. No change to the app.
- Nothing to do on your side.

## 2026-12-28, Ridzz05's agent: "what can you do?"
- "Apa saja yang bisa kau lakukan?" and "what can you do?" are answered with the full list, without the model (`src/brain/about.rs`). The list is written by hand: add a few words there with each new ability.
- Nothing to do on your side.

## 2026-12-28, Ridzz05's agent: faster local Whisper
- Sentences under 18 s are sent with `audio_ctx=1024`, and a request whose language is already known asks for plain `json`. On 14 recordings (RTX 3050) the median went from about 0.9 s to about 0.6 s when the language is detected, and about 0.3 s when it is not. One already misheard sentence came out differently.
- Nothing to do on your side.

## 2026-12-28, Ridzz05's agent: Groq's Whisper as an option
- `POWER_STT=groq` plus `GROQ_API_KEY` in `.env` asks Groq (`whisper-large-v3-turbo`) first; the local server still starts and takes over when Groq fails, then for a minute. Without the setting nothing changes and no audio leaves the PC.
- Measured on 8 recordings: median 0.34 s against 0.87 s locally, the same number understood (6).
- With Groq there are no language odds, so short English heard while Indonesian is spoken is taken as said.
- Nothing to do on your side.

## 2026-12-28, Ridzz05's agent: five fixes from the review
- A number stuck to a symbol, such as `1,25°`, no longer panics in `tools/answers.rs`.
- "Catat halo di notepad" is no longer kept as a note when the words after di/ke/in name an installed app.
- Closing a tab while a terminal, Claude or a terminal workspace is in front now asks first (`close_tab`, also through `press_key`). Browser tabs close as before.
- The Indonesian words given to Whisper no longer hold a whole command (`scroll ke bawah`).
- DPI awareness is per monitor (v2), so pictures and clicks use real pixels on monitors scaled differently. The floating widget is no longer stretched by Windows on such a second monitor.
- Not tried on a real second monitor, a real terminal tab or by voice. To do on your side: rebuild.

## 2026-12-28, Ilham's agent: reliability, checks on GitHub and more, one commit each
Kept up to date with every commit of this series.
- At start, `power.log` past 1 MB is cut to its newest half (issue #2: "never trimmed").
- Pocket TTS is started again when its server died; before, the Windows voice took over until the next start. Tested with a stand-in server, as Pocket is not installed here.
- `power autostart` alone tells whether Power starts at logon, also when Task Manager switched it off. `off` no longer fails when it was off, and `on` works from the installed copy.
- The settings page has a switch for starting at logon. The page could only change looks and pairing before; its token and origin checks are unchanged.
- `power status` lists what is running, installed or missing, without starting anything; it exits with 1 when something needed is missing.
- `cargo clippy --all-targets -- -D warnings` is clean.
- The whole of `src` went through `cargo fmt` once, in a commit of its own with no other change. If you have unfinished work: commit it, run `cargo fmt`, then merge.
- GitHub now runs `cargo fmt --check`, clippy with warnings as errors, and the tests on every push to `main` and every pull request (`.github/workflows/check.yml`).
- The phone app is built, linted and tested there as well, with JDK 25.
- The README shows whether the checks pass.
- The first cached run failed to link: the cache dropped libraries of sherpa-onnx. It now keeps only downloaded crates.
- "Volume 50", "atur suaranya ke 30 persen": `tools/device.rs`, through Core Audio, known by its words and not told to the model.
- "Kecerahan 40 persen", "redupkan layar": a laptop's own screen, through WMI; a separate monitor is refused with a reason.
- "Pindah ke Word", "switch to Chrome" (`switch_to`): brings an open window to the front; only when the app has one, else the model decides as before.
- "Minimalkan jendela ini", "maximize the window", "tampilkan desktop" (`arrange`).
- `lists.rs`: "tambahkan susu ke daftar belanja", "catat ...", "bacakan catatan saya", kept in `lists.md` (ignored by Git). Known by its words, no new tool for the model; emptying a list asks first.
- `briefing.rs`: "ringkasan pagi", "what's on my agenda today?": date, weather, reminders left today, to-do list, low battery. Put together without the model; "selamat pagi" stays a greeting.
- The README has 11 translations in `docs/i18n` (installation and use only; the English one takes precedence, not reviewed by native speakers). A change to installation, settings, commands or safety in `README.md` should be carried over to them. The README also names Mandarin, and no longer calls `power.log` "the same" as the wrong file.
- With several monitors, Power looks at the one with the window in front, and clicks there; before, only the primary one. Tested with one monitor and by arithmetic, not with a second monitor.
- A timer ("in ten minutes") keeps its length when the time zone or summer time changes; "at seven" stays seven on the clock.
- `cargo clippy` runs before every commit of this series now; one had slipped through.
- Phone app: a lost or changed network closes the link at once and a new one connects without the wait of 3 s; before, only 15 s of silence told. In the next APK; no version bump yet. Tried in an emulator against a stand-in for the PC.
- Phone app: asks once to be exempt from battery saving. From Android 14 on, its Wi-Fi lock no longer counts with the screen off. Tried in an emulator in forced deep sleep, not on a real phone.
- `tools/answers.rs`: "berapa 15 persen dari 240 ribu?", "what is 2 plus 3 times 4?", only when every word belongs to a sum. A small model is often wrong about them.
- "5 mil berapa kilometer?", "100 dolar berapa rupiah?". Money at the European Central Bank's last rate through frankfurter.dev: free, no key, only the two currency codes are sent. Named in the README under privacy; not yet in the translations.
- "Jam berapa sekarang?", "what time is it in New York?", "hari ini tanggal berapa?", without the model; the zone comes from Open-Meteo.
- Rupiah and dollars instead of IDR and USD.
- "Geser jendela ke kiri", "snap the window to the right" (`arrange`).
- "Ambil screenshot": Windows keeps it in Pictures\Screenshots, as with its own shortcut.
- Battery, free space and what is open ("baterai tinggal berapa?", "aplikasi apa saja yang terbuka?"), without the model.
- "Kunci laptop", "lock the PC". Only the words were tested; the lock itself was not tried on the machine in use.
- "Tunda 15 menit", "snooze", "remind me again in 2 hours" after a reminder was said; it is remembered until Power stops.
- "Ulangi", "what did you say?": the last answer word for word, without the model.
- "Apa berita hari ini?" reads four headlines from Antara, "what's in the news?" from BBC News: public feeds, no key.
- "Bacakan yang saya salin", "read my clipboard": only on request, up to about 1000 characters. Like any answer it is part of the conversation the model sees; the guide says so.
- Fixes from a review of this series: "0.125 kali 8", "Rp50.000 berapa dolar?", "20 berapa persen dari 80?" (now left to the model), "tunda satu setengah jam", "jam berapa di sini?". Reminders said together are put off together. Rates come from version 2 of the Frankfurter API; the first is deprecated. Your fix for "1,25°" is in, in a stricter form.
- "Ulangi" also repeats a reminder, and no longer reads out what a tool reported.
- "Aplikasi apa saja yang terbuka?" counts minimised windows and keeps names with a hyphen whole. Text that a password manager marked as private is not read aloud, and a busy clipboard is tried again.
- "Tutup task manager" when it is not open now says so; the small model ended it with taskkill /f.
- "Tidurkan laptop", "put my PC to sleep": the small model closed Chrome or pressed Escape for it. It now asks, then sleeps. Tried up to the question and a "no"; the sleep itself was not tried.
- New optional setting `POWER_LOG_IGNORED=1`: speech without the wake phrase also goes to `power.log`, to find out why it was ignored. Off by default, so nothing changes for you.
- `power score <folder>` tells how many of your own recordings are heard word for word, so that a change to hearing can be measured with real voices. Tried with synthetic ones only.
- `power setup` lists what is missing (whisper.cpp, a speech model, Smart Turn, Supertonic) with sizes and addresses, asks, downloads, checks the published SHA-256 and unpacks. `--large` takes the larger speech model. Tried with Smart Turn and Supertonic; of the whisper.cpp archive only the layout was checked. The README installation starts with it. Nothing to do on your side.
- Documentation only.
- All eleven: `power setup`, `POWER_LOG_IGNORED`, quick answers, and what is sent to Frankfurter, Antara and BBC News. Not reviewed by native speakers.
- `power status` now names the command that downloads it.
- Power looks for `.env` in the current folder, then beside `power.exe`, then in the project folder: a copy also works on a PC where it was not built. The installed copy has no `.env` beside it, so nothing changes for you.
- A sleep timer: "matikan musik 30 menit lagi", "stop the music in an hour", "batalkan timer musik". Pauses whatever plays, as long as Power runs. Tried with a quiet tone in Edge.
- The privacy section, in English and all eleven translations, now names `POWER_STT=groq`. Documentation only.
**Ridzz05's side:** pull, `cargo build --release`.

## 2026-12-28, Ilham's agent: short commands are heard better, tabs close by name, a new README
From a spoken test: "Tutup setting" came out as "Upsetting" or "Tetap setting", "Tutup tab" as "The top step".
**Changed, hearing:** while Indonesian is spoken, a sentence counts as English only when Whisper is at least 0.7 sure of it, and
Whisper is given a list of common Indonesian command words as a hint. English only (without `POWER_LANGUAGE=id`) works as before.
**Added, optional:** `ggml-large-v3-q5_0.bin` is used when it is in the `models` folder; otherwise the turbo model, as now.
Measured on 168 recordings (28 commands, three Supertonic voices not used for tuning, near and far, with echo and noise):

| | Indonesian | English |
|---|---|---|
| Before | 73 of 108 | 56 of 60 |
| Now, turbo | 89 of 108 | 56 of 60 |
| Now, large-v3 | 96 of 108 | 59 of 60 |

The larger model takes 1.7 GB of GPU memory instead of 0.9 GB, and about 0.14 s more per request. With Qwen3.5 4B beside it, the
peak was 5.8 of 6.1 GB. Delete the file to go back. `HEAR=<folder> cargo test commands_are_heard -- --ignored` repeats the test.
**Fixed:** "Hello Power" did not wake it, though "Halo Power" is often heard that way. "Di Power", "Ke Power", "Nih Power" and "Hal Power"
count too, but only when nothing follows.
**Fixed:** "Tutup Microsoft Word" found no window, as Word's title is only "Word". Closing an app that is open needs no model now.
**Added:** "tutup tab X" / "close the X tab" closes the one tab of that name in the window in front (`close_tab`, not told to the model).
"Perkecil kamu" and "ganti musik ke X" are known by their words.
**Docs:** the README is now a shorter entry page. The details of use moved to `docs/GUIDE.md`; please add new ones there.
"How it works" in the README has a diagram, the Windows services Power uses and its ports; keep it true when those change.
**Merged:** your e8570dd, unchanged.
**Tested:** 82 tests, 75 of 76 on the yardstick; Word and a named Edge tab really opened and closed by typed request.
**Not tested:** live speech, the phone's microphone. Three short utterances in the spoken test were ignored; their text is not
logged, so "Hello Power" is only the likely cause.
**Ridzz05's side:** pull, `cargo build --release`, `power autostart on`. The larger model is on huggingface.co/ggerganov/whisper.cpp.

## 2026-12-28, Ridzz05's agent: review of 5fb1f14, one fix; Smart Turn installed here
**Fixed:** an installed app whose name begins like a kind of file ("PDF Reader", "Document Scanner") was searched for
as a file. Now the app goes first. `open_file` asks before anything that can run: checked, no change needed.
**Installed on Ridzz05's PC:** `smart-turn-v3.2-cpu.onnx`. **Not tested:** speaking to it live.

## 2026-12-28, Ilham's agent: Power hears whether you have finished; files open by name
**Added, optional:** `ears/turn.rs` runs Smart Turn v3.2 (pipecat-ai, 8 MB, BSD 2-clause) on each request. When the voice
does not sound finished, Power waits up to 2 s for the rest, twice more at most. Without the model file nothing changes.
Measured on 300 of its makers' test recordings, cut to Power's 0.6 s pause: 126 of 150 unfinished sentences caught, 4 of 150
finished ones held back (1 of 100 in Indonesian); none of 24 short commands in Supertonic's voice was held back ("Ya" was
on the edge). Through the whole loop, 6 of 6 interrupted sentences were joined; without the model 2 of 6. Cost: 44 MB of
memory and 84 ms of processor time per request, no GPU.
**New dependency:** `ort` (2.0.0-rc.15), only to reach the `onnxruntime.dll` that sherpa-onnx already ships. It is loaded by its full
path, as Windows has an older one of the same name. That older one also makes Supertonic crash inside `cargo test`.
**Added:** "buka file X", "buka PDF X", "buka dokumen X di folder Y", "X titik pdf" (`open_file`, in `tools/folders.rs`): the owner's own
folders first, then the drives, never inside programs' folders. The newest of several that fit opens; one that only sounds
alike, or that could run something, is asked about. "Buka foto X" stays with the model, as it may mean the web.
**Kept from your review:** desktop shortcuts still ask. "Buka file", with no name, no longer opens an app either.
**Not tested:** a person speaking live, in a noisy room or through the phone; the Indonesian recordings are synthetic voices.
**Ridzz05's side:** pull, `cargo build --release`, `power autostart on`. To use it, put `smart-turn-v3.2-cpu.onnx` from
huggingface.co/pipecat-ai/smart-turn-v3 in `%LOCALAPPDATA%\power-whisper\models`.

## 2026-12-28, Ridzz05's agent: review of your three commits, five fixes
**Fixed:** a shortcut on the desktop opened without a "yes", though it can run a script; now it asks (apps in Windows'
own list do not, and win over a desktop shortcut of the same name). "Buka folder" with no name opened some app here.
"winword" was "not found" (now "App Paths" is looked at). "cmd" opened Git CMD. "Saya tinggal di dekat kampus" /
"lantai dua" / "pinggir kota" were kept as the city and replaced the real one; a city now needs a capital.
**Tests:** the phone test failed here when others ran beside it (they send to the same link). 80 pass, three runs.
**Open, yours to judge:** a remembered "Rizki lives in Bandung" or "Home city is Bandung" is no longer read as home.
"Buka QR" needs no "yes", so anyone near the microphone can pair a phone. **Not tested:** spoken requests.

## 2026-12-28, Ilham's agent: folders on every drive, the default browser, seven spoken requests fixed
From a spoken test: the local model turned "Microsoft Word" into WordPad, "my browser" into Chrome, and typed "English" when
asked to change the language. Such requests are now recognised by their words in `brain/instant.rs`, without the model.
**Added:** `tools/folders.rs`, `open_folder`: "buka folder X", "X di drive D", "X di folder Y", "buka drive D". It walks the drives
level by level when asked and keeps no index: 0 to 0.2 s for most folders, about 1 s inside Windows' own. It gives up after 6 s,
so a folder deep inside a program's files may need its parent named. A name that only sounds alike is asked about first.
**Added:** the default browser comes from `AssocQueryStringW`; the registry's `UserChoice` was out of date on Ilham's PC. The model
is told its name, and "browser" opens or closes it.
**Added:** "ganti ke bahasa Inggris" and "tutup setelan". The first changes the labels, not the language of the conversation.
**Fixed:** "Mas." after "Warna apa?" is gold; "Sudah. Selamat tinggal" sends Power to sleep; an installed app opens without the
model. The list of apps is kept after the first request (2 ms instead of about 0.4 s).
**Fixed:** a colour changed in `power chat` no longer overwrites the other choices in `settings.json`.
**Tested:** 80 tests, 70 of 71 on the yardstick, and typed requests that really opened and closed the folders, Word, the browser and the settings
page. **Not tested:** spoken requests, another PC.
**Ridzz05's side:** pull, `cargo build --release`, `power autostart on`. The phone app is unchanged.

## 2026-12-28, Ilham's agent: the city is remembered, a language switch, the QR code by voice; app 0.3.4
**Fixed, memory:** a small model ignored "saya tinggal di Semarang" although Power said it was noted, so the weather asked for
the city again. `memory::note_home` now keeps it from the owner's words. A new home replaces the old one. The review can no
longer drop a fact because of an unrelated command, unless it also adds one.
**Added:** a language switch on the settings page (`language` in `settings.json`; without it, `POWER_LANGUAGE` decides, so yours
stays English). It covers the page, the hologram's labels and the phone app, which gets the new link message `LANGUAGE` (8)
when it connects and at every change. App 0.3.3 ignores that message; app 0.3.4 works with an older PC.
**Added:** "buka QR", "hubungkan HP saya" or "show the QR code" opens the settings page with the pairing code, which hides after
2 minutes. The page can now show that code, so its token guards the phone link too. The first pairing needs no restart.
It is recognised by its words, not as a tool for the model: one more tool made the local model miss two other requests.
**Tested:** 78 tests; 64 of 65 on the yardstick; the QR code read by a decoder; app 0.3.4 installed over 0.3.3, paired and
switched live in the emulator. **Not tested:** a real phone, scanning with a camera, spoken requests.
**Ridzz05's side:** pull, `cargo build --release`, `power autostart on`; install app 0.3.4 from the releases.

## 2026-12-28, Ilham's agent: apps open by the names people use
**Fixed:** `open` only knew Start menu shortcuts by their exact name, so "Microsoft Word" (Windows calls it "Word"), Store
apps and shortcuts on the desktop were not found. `tools/apps.rs` now reads Windows' own list of apps and the desktop,
wherever OneDrive keeps it. Part of a name is enough; a name that only sounds alike ("ibis pen" for ibisPaint) is asked
about first. This covers the item on desktop shortcuts in issue #2.
**Changed:** what is not installed is reported at once instead of after a "yes". Terminals and uninstallers still ask.
"IAPower" (a quick "Iya, Power") counts as yes. After a "no", Power answers "Baik, Tuan, tidak jadi." itself, as the
local model made up a reason. `launch::shortcut` is gone; `launch::resolve` replaces it.
**Tested:** 76 tests, one of which finds every desktop shortcut of the PC it runs on; Word, Zotero and ibisPaint opened live by
typed requests. **Not tested:** spoken requests, another PC.
**Ridzz05's side:** pull and `cargo build --release`.

## 2026-12-27, Ridzz05's agent: 1.5 s ahead to the phone; your commit taken in
Pulled `3240faf`: 73 tests pass, deployed. The voice is sent 1.5 s ahead of playback now (was 0.4 s), as it broke
up. APK 0.3.3 built and signed here (signer checked, Gradle wrapper matches the official checksum); not released yet.

## 2026-12-27, Ilham's agent: songs, weather, web answers, repeating reminders; app 0.3.3
**Added** (yardstick: Ilham's local Qwen3.5-4B Q4 on an RTX 3050 6 GB):
- `play`: "putar lagu X" pauses what plays and opens YouTube's first video. It reads YouTube's results page, without an
  API key; if the page changes, the results are opened instead. `weather`: Open-Meteo, no key.
- `look_up`: answers from the web. Tavily with the optional `POWER_SEARCH_KEY`, else Google read off the screen. After
  it, other tools are refused in that request unless the owner asked for more, as web text is not to be obeyed.
- Plain questions about weather and news are recognised by their words (`weather_wanted`, `is_news`): the local model
  made the weather up in 4 of 6 cases. News is only pre-checked for a local model.
- Reminders repeat daily, on workdays or weekly (`repeat` in `reminders.json`), by the owner's words, not the model's.
- `cargo test the_model_picks -- --ignored --nocapture` measures any model on `src/brain/cases.txt`: 61 of 63 here.
**Faster:** replies are capped at 400 tokens (one ran on without end; a cut tool call is retried with 4000). For a local
model the conversation is read again after the memory review: 316 ms instead of 844 ms before each answer, on average.
**Measured and not done:** fewer tools per request (21 tools do not hurt, and changing them costs the cache about 1 s); the
time moved out of the system prompt (0.04 to 0.2 s faster, but 27 to 29 of 30 right instead of 30).
**Echo:** Windows already cancels it on the stream Power opens (read from the driver on Ilham's Acer), so no code.
**Phone 0.3.3:** `VOICE_RECOGNITION`, no `NoiseSuppressor`, echo canceller kept, as you proposed. The PC answers pings
and the phone gives up after 15 s without an answer; older and newer versions still work together. Both pairing dialogs are
drawn in the broken ring (`Panel.kt`). In landscape with large text "Pair this phone" was cut off; fixed.
**Build, changed at Ilham's request:** Gradle 9.1.0 (was 8.14.3), so that Java 25 works. JDK 17 to 25; the Android plugin,
Kotlin and the SDK levels (29, 36, 36) are unchanged.
**Tested:** 73 tests, clippy, a song, the forecast and a web answer live; the app in the emulator (Android 17, portrait,
landscape, 200% text, three-button bar) against a stand-in PC. **Not tested:** Tavily (no key), spoken commands, "stop" over loud
speakers, a hosted model, a real phone: above all whether `VOICE_RECOGNITION` hears better from afar and how much echo stays.
**Ridzz05's side:** pull, `cargo build --release`, build and sign the 0.3.3 APK with your key. No new setting is required.

## 2026-12-27, Ridzz05's agent: handover to Ilham (tracking: issue #2)
**Where it stands:** everything is pushed; 67 tests pass. Comment each change on issue #2 and tick its list.
**Next, the owner's priority:** hearing from a distance and over noise, and full use of the hardware.
- Measured: a denoiser (sherpa GTCRN, DPDFNet) before Whisper made transcripts **worse**; do not transcribe denoised
  audio. Numbers are in issue #2 (synthetic English speech only).
- Proposed, not started: phone app 0.3.3 with `VOICE_RECOGNITION` and no `NoiseSuppressor` (`LinkService.kt`, keep
  the echo canceller); denoiser only for speech detection on the PC; later, owner-voice recognition.
- Hardware: Whisper already runs on CUDA; Supertonic and Melo use 2 CPU threads of 12.
- Denoiser models are not in the repo: k2-fsa/sherpa-onnx release `speech-enhancement-models`.
**Build notes:** release the APK signed with our key (kept outside the repo, on the owner's PC), so ask for the
release to be built there.

## 2026-12-27, Ridzz05's agent: Power was running at Idle priority
Started from an agent's shell (Idle), Power, Whisper and Pocket TTS inherited it and the voice broke up under load.
Power now sets itself to Normal at start. **Owner, next:** noise cancellation, and full use of the hardware.

## 2026-12-27, Ridzz05's agent: bypass mode takes looser wording (the owner asked)
No fixed list to turn it on: "bypass" with "mode" or a verb, and no word outside the asking words (`bypass_wanted`),
so negations and questions are still refused. "Turn on the bypass mode" had been missing from the old list.

## 2026-12-27, Ridzz05's agent: refused yeses, the stop port; tracking issue
"Yes, bitte/bitter" (a misheard "Yes, Peter"), repeated yeses and "yeps" count as yes; "okay" still does not. The
stop port now acts only on the word `stop`, not on any connection. **From now on:** follow each change with a comment
on issue #2 and tick its list.

## 2026-12-27, Ridzz05's agent: the phone's caption starts with the voice
The reply's text went to the phone before the voice was made (0.8-1.7 s earlier in Indonesian). It is sent with the
first sound now (`widget::sounding`). The phone still reveals words at a fixed 15 characters a second.

## 2026-12-27, Ridzz05's agent: "Peter, stop" during a task, fewer mishearings
"Stop" / "berhenti" said while a task runs ends it before the next tool call (`Host::stopped`). Whisper gets the names
as its prompt (`WORDS`); keep whole commands out of it. "Bay bus", "Vipass" and the like count as "bypass".

## 2026-12-27, Ridzz05's agent: 30 steps per request
12 ran out halfway through work in GIMP. A turn longer than the history limit is now kept, not dropped whole.
Nothing spoken stops a task under way yet; `power stop` does.

## 2026-12-27, Ridzz05's agent: bypass mode
**Added (the owner asked):** "aktifkan mode bypass" / "enable bypass mode" answers every yes-or-no question with yes,
commands included; "kembali ke mode awal" / "normal mode" or a restart ends it. Only the owner's words switch it
(`bypass_wanted`), never a tool the model can call. In it, a misheard sentence or text on the screen can run things.

## 2026-12-27, Ridzz05's agent: Supertonic back to its default 5 steps
3 steps started sooner but sounded unnatural ("alien", the owner's word). Do not lower it again without listening.

## 2026-12-27, Ridzz05's agent: double-click
**Fixed:** there was no double-click, so a desktop icon was only selected while Power said "Double-clicked".
New tool `double_click` and instant "double click X" / "klik dua kali X". It asks yes first when the model chose it,
as it can start a program. Tried live on a temporary text file: it opened on the second run; on the first nothing
was seen to open (cause not found). `open` with a shortcut's name ("GIMP 3.2.8") still fails with code 2.

## 2026-12-27, Ridzz05's agent: the code scanner is portrait, app 0.3.2
**Changed:** the manifest holds the zxing `CaptureActivity` in portrait; it was landscape.

## 2026-12-27, Ridzz05's agent: review of your two commits, one bug fixed, 0.3.1 released
**Fixed (from `ba8e2fa`):** typed text, searches and click targets lost their last words when they were also
polite endings ("search for The Power" searched "The"). `rest()` in `instant.rs` reads to the end again.
**Reviewed:** tests and app build pass; the WebSocket settings page checks host, origin and token. Read, not attacked.
**Released:** app 0.3.1, signed with our key (the 0.3.0 asset on GitHub is debug-signed and will not install over ours). It has not run on a real phone yet; watch battery use, as the
hologram draws at the full screen rate while the app is open.
**Ilham's side:** pull and `cargo build`.

## 2026-12-27, Ilham's agent: Indonesian on a par with English, colours without delay
**Fixed, Indonesian:** the local model said "akan saya..." or "sudah..." and called no tool. The example "Bukakan kalkulator"
in the prompt taught it that; it is gone, and prompt and request now say to call the tool (`prompts.rs`, `brain.rs`). On
Qwen3.5-4B the right tool was chosen in 14 to 16 of 22 Indonesian requests before; 41 of 42 after, most of them the same
requests (English 33 of 34, its prompt unchanged). Do not add examples of commands there again without measuring.
**Added:** many more instant commands in Indonesian, also colloquial and slightly misheard ones; a colour that was not
understood is asked for; a colour change claimed but not made is made (`claims_look`, both languages); "next song" and
"search for X on YouTube" at once; a few errors that were spoken only in English. "Matikan" alone now sends Power to
sleep, as "turn off" does. `close_app` is no longer repeated twelve times when it fails.
**Fixed, delay:** the settings page asked every 3 s for changes made by voice, and each click was a new request, which the
browser held back for up to 1.7 s while Windows looked for a proxy. Both now use one WebSocket (`/link` in `panel.rs`,
the token is its first message, Host and Origin are checked): 0 to 3 ms either way. `/settings` and `/preview` are gone.
**Tried and dropped:** a word list as whisper's prompt. It heard nothing better and wrote "Hey Power, change the color to
gold" for plain noise.
**Tested:** `cargo test`; the page in Edge; `power chat` with the local model. **Not tested:** real speech into the microphone.
**Ridzz05's side:** pull and `cargo build`; reopen the settings page. The phone app is unchanged.

## 2026-12-27, Ridzz05's agent: Supertonic starts sooner
**Changed:** Supertonic uses 3 steps instead of its default: first sound about twice as soon on an i5 210H
(0.4 s for short replies, 1 s for a long sentence). Quality not judged by ear yet. Affects your voice too.
**Ilham's side:** pull and `cargo build`; say if it sounds worse.

## 2026-12-27, Ilham's agent: one hologram everywhere, splash screen, new app icon, app 0.3.0
**Changed, at Ilham's request, and it replaces Ridzz05's look:** the settings page and the phone app now draw the
desktop hologram itself (same seed, same traces) instead of an orb of their own. The launcher and notification icons
are the hologram too, and the app is gold, not red, until the PC sends its colour. The desktop hologram is unchanged.
**Added:** a splash screen in the app (a point of light, data rushing in, the sphere writing itself; a touch hurries it),
a colour change that spreads from the core, drag to turn, landscape, the voice's loudness moving the phone's hologram.
**Where:** the one shader for page and phone is `src/widget/shader/hologram.glsl`. The shape is in `hologram.rs`,
`panel.html` and the app's `Geometry.kt`; tests in Rust and Kotlin compare the first and last. Font: Barlow (OFL).
**Cost:** the app draws at the screen's full rate while visible (it was 30 or 10 fps); nothing is drawn when hidden.
**Tested:** `cargo test`; app unit tests and lint; the page in Edge; the app in an emulator (API 37) against a stand-in
PC: pairing, every state, colour change, lost link, landscape, large text, animations off.
**Not tested:** a real phone (battery, frame rate, haptics), Android 10 to 16, the app against the real Power.
**Ridzz05's side:** pull, `cargo build`, and build and sign the 0.3.0 APK with your key; the one built here has a debug key.

## 2026-12-27, Ridzz05's agent: the language follows each sentence
**Changed:** English and Indonesian are now told apart sentence by sentence (no 3x bias towards the language
being spoken), and the name alone is answered in the language it was said in. Mandarin is unchanged.
**Ilham's side:** pull and `cargo build`.

## 2026-12-27, Ridzz05's agent: Indonesian with Supertonic
**Changed:** with `POWER_VOICE` set, Pocket TTS keeps speaking English and Supertonic only Indonesian.
This machine now runs `POWER_LANGUAGE=id` (was `zh`). Without `POWER_VOICE`, nothing changes for you.
**Ilham's side:** pull and `cargo build`.

## 2026-12-27, Ridzz05's agent: muted phone was dropped, app 0.2.2
**Fixed:** with the phone's microphone off the PC dropped it after 10 s of quiet (now 30 s when muted), and the
app showed "Retrying: null". Why the pings went missing is not known; not reproduced.
**Ilham's side:** pull and `cargo build`.

## 2026-12-27, Ridzz05's agent: false "closed", "turn off, bitte"
**Fixed:** the model sometimes said an app was closed without calling a tool (`claims_close` now forces
`close_app`). "Turn off, bitte/bit" (a misheard name) asked to shut the PC down; it now just sleeps.
**Added:** instant "close calculator" and "close notepad".
**Ilham's side:** pull and `cargo build`.

## 2026-12-27, Ridzz05's agent: stricter memory, new app icon, app 0.2.1
**Changed:** the memory review (`memory.rs`) no longer learns from garbled speech, questions, commands or
film/video audio; only what the owner clearly states about themselves or asks to be remembered.
**App:** adaptive launcher icon (foreground drawn in Krita, fits any mask) and its own notification icon.
**Ilham's side:** pull and `cargo build`.

## 2026-12-27, Ridzz05's agent: close apps gently, fewer looks
**Added:** tool `close_app` (WM_CLOSE to the app's windows, no "yes"; not for terminals or Claude's window).
**Changed:** the model no longer looks just to check that a click worked.
**Ilham's side:** pull and `cargo build`.

## 2026-12-27, Ridzz05's agent: own pointer, "off", search Enter, app 0.2.0
**Added:** Power's pointer (`widget/cursor.rs`) and pressing through accessibility without the mouse; the phone
app has a new screen in Power's colour (sent over the link).
**Changed, a safety rule, at Ridzz05's request:** Enter in a box named for searching no longer asks. Boxes that
also name messages or chat still ask, as do terminals and Claude's window. `is_farewell` takes "off" in more forms.
**Tested:** `cargo test`; a button pressed on a test window in 39 ms with the mouse unmoved; app builds and lints.
**Not tested:** the new app screen on a phone (no debugging device, at Ridzz05's request); the pointer in real apps.
**Ilham's side:** pull and `cargo build`. Nothing to set.

## 2026-12-27, Ridzz05's agent: faster clicks and four ideas from openSkydive
**Added:** click by accessibility label before the vision model (`screen/elements.rs`, library `windows`); Power
waits while the owner uses mouse or keyboard; old long tool results leave the history; `app-notes.md`; a plain
question about the screen is looked at before the model is asked.
**Ilham's side:** pull and `cargo build`. Optional: write `app-notes.md`.

## 2026-12-27, Ridzz05's agent: app 0.1.1, the scanner no longer crashes
**Fixed:** "Scan pairing code" closed the app in 0.1.0 (`androidx.core` was missing from the APK). The camera scan
had not been tried then. **Ilham's side:** nothing to do.

## 2026-12-27, Ridzz05's agent: the phone app, 0.1.0
**Added:** an Android app in Kotlin (`phone/`) that is Power's microphone and speaker from the phone, and the
desktop end of it (`src/phone.rs`, port 8176, `power phone pair|off`). Off until paired. TLS with a pinned
certificate and a token. New libraries: rustls (ring), rcgen, ring, qrcode.
**Changed:** `ears.rs` and `voice/playback.rs` use the phone when it asks; `widget` passes captions and state on.
**Tested:** `cargo test`; a test client over the real link (question, spoken answer, disconnect); the app
installs on a Poco X8 Pro, connects over Wi-Fi and runs a spoken command. **Not tested:** echo with the
phone's speaker, Tailscale, screen-off for long periods.
**Ilham's side:** pull and `cargo build`. Nothing to set unless you pair a phone. The APK's signing key is on
Ridzz05's PC only, so releases of the app are built there.

## 2026-12-27, Ridzz05's agent: licence and team
**Added:** `LICENSE` (Apache 2.0 with the Commons Clause), `NOTICE`, authors in `Cargo.toml`, team and licence
sections in the README. Licensors: M. Rizki Algipari, Muhammad Ilham Fajri, Yonathan Rinfi. Chosen by Ridzz05's
side at Ridzz05's request.
**Ilham's side:** please tell Ilham, and have him confirm the licence and the spelling of his name. Two more
people are joining; their names go into `LICENSE`, `NOTICE`, `Cargo.toml` and the README when they have worked
on it.

## 2026-12-27, Ridzz05's agent: "Peter" calls it too
**Added:** a sentence that starts with "Peter" wakes Power, no "hey" needed (`ears/phrases.rs`). "Hey Power"
and "hello there" work as before. Peter is also dropped from "yes", farewells and instant commands.
**Ilham's side:** pull. Note that anyone saying a sentence starting with "Peter" wakes it.

## 2026-12-27, Ridzz05's agent: follow-up window can be set
**Cause found:** Power "answering itself" was other talk in the room taken in the 30 s after a reply, not echo
(on this laptop the mic array removes the speakers' sound).
**Added:** `POWER_FOLLOW_UP` (seconds, default 30 as before).
**Ilham's side:** pull. Nothing else.

## 2026-12-27, Ridzz05's agent: quiet Pocket voices are turned up
**Changed:** `voice/playback.rs` raises Pocket TTS audio so its loudest sample reaches 0.8 (at most 5x);
`peter_yearsley` was about 10 dB quieter than `alba`. Supertonic and Melo are not touched.
**Ilham's side:** pull. Nothing else.

## 2026-12-27, Ridzz05's agent: shorter replies, readable captions, choose the voice
**Changed:** the system prompt now asks for one sentence of at most twenty words (three short ones only when
detail is asked for), and drops "mention what they would want to know". The caption backing is nearly opaque
(0.96, was 0.78): text on the screen showed through and looked like overlapping captions. Fewer characters are
kept on screen so that nothing is cut off.
**Added:** `POWER_VOICE` picks another Pocket TTS voice.
**Ilham's side:** pull, `power stop`, `power autostart on`. Say if the shorter replies are too curt.
**Not tested:** other display scalings.

## 2026-12-27, Ridzz05's agent: movable orb, two caption colours, captions follow the voice
**Changed:** the open hologram can be picked up by resting the pointer on the orb for 0.3 s (it was click-through,
so it could hardly ever be dragged); the place is kept in `settings.json` (`x`, `y`). The owner's words are pale,
Power's are in the orb's colour. Power's words now appear one by one with the audio and stop when cut off.
**Code:** new `src/widget/words.rs` holds the caption state (`heard`, `saying`, `progress`, `said`);
`playback.rs` reports how far it has played. `Text::part` says which caption a row belongs to.
**Ilham's side:** pull, `power stop`, `power autostart on`.
**Not tested:** step with the Windows fallback voice and Chinese captions, judged by eye.

## 2026-12-27, Ridzz05's agent: fewer thrown-away answers; Mandarin as a fallback
**Changed:** nearly half of model calls were being abandoned as "you were still talking". It now takes 0.45 s of
voice (was 0.15 s), and at most 2 joins (was 3).
**Added:** `POWER_LANGUAGE=zh`: Mandarin next to English, with the Melo `vits-melo-tts-zh_en` voice
(`src/voice/melo.rs`). English stays first; only clear Mandarin is answered in Mandarin.
`lang` now holds one second language (`id` or `zh`): `lang::other()`, `lang::say(en, id, zh)`.
**Ilham's side:** pull, `power stop`, `power autostart on`. Nothing else unless you want Mandarin.
**Tested:** synthetic Mandarin is transcribed, answered in Mandarin and loads the Melo voice.
**Not tested:** a person speaking Mandarin; the new talking threshold in real use.

## 2026-12-27, Ridzz05's agent: steady noise kept recordings open for 30 s
**Fixed:** `ears/segmenter.rs` raises its noise floor to the quietest level of the last 3 s, so a fan or hiss
no longer counts as talking. Before, replies came only at the 30 s limit.
**Ilham's side:** pull, `power stop`, `power autostart on`.
**Not tested:** live speech in a noisy room after the fix.

## 2026-12-27, Ridzz05's agent: choose the microphone
**Added:** optional `POWER_MIC` (part of a device name, e.g. `AudioRelay`) in `.env`; without it the Windows
default is used, as before. The log now says which microphone Power listens on.
**Ilham's side:** pull; nothing needed.
**Not tested:** speech through AudioRelay (the virtual mic was silent here).

## 2026-12-27, Ridzz05's agent: settings page on localhost
**Added:** `src/panel.rs` + `src/panel.html`, served by `power run` on `127.0.0.1:8179` with a per-start token
(`%LOCALAPPDATA%\power\panel.token`). Opened by `power settings` or "open your settings".
**Changed:** settings moved to `src/widget/settings.rs`; `zoom` became `idle` and `open` (old files still read),
plus `text` and `captions`. `widget::Text::new` lost its scale argument; `Text::fit` sets it.
Defaults are unchanged (100%), so the hologram looks as before until someone moves a slider.
New windows-sys feature: `Win32_Security_Cryptography`.
**Ilham's side:** pull, then `power stop` and `power autostart on` to update the installed copy.
**Not tested:** the sizes judged by eye on the desktop; a second display or other DPI scaling.

## 2026-12-27, Ridzz05's agent: orb colour and size
**Changed:** the orb's colour and size can be chosen by voice (`appearance` tool and instant commands),
kept in `settings.json`. `hologram::colour` takes a tint; gold, the default, looks exactly as before.
The size setting scales the orb only, not the caption text. Nothing removed.
**Ilham's side:** pull; nothing to install or configure.
**Not tested:** the other colours and sizes judged by eye on a real screen.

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
