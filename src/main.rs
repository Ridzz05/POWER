//! Power, a voice assistant for Windows: the command line.

mod brain;
mod briefing;
mod config;
mod ears;
mod lang;
mod lists;
mod log;
mod memory;
mod panel;
mod phone;
mod reminders;
#[cfg_attr(not(windows), path = "screen/unix.rs")]
mod screen;
mod session;
mod setup;
mod status;
mod system;
mod text;
mod tools;
mod voice;
mod widget;
#[cfg(any(unix, test))]
mod wintime;

use std::{
    io::{self, BufRead, Write},
    path::Path,
};

fn main() {
    if let Err(e) = run() {
        log!("error: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    // Screen coordinates must be real pixels for clicks to land.
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let command = args.first().map(String::as_str);
    widget::restore(); // before anything changes one setting and saves them all
    match command {
        Some("stop") => return system::stop(),
        Some("status") => return status::show(),
        Some("setup") => return setup::run(args.iter().any(|a| a == "--large"), prompt),
        Some("settings") => return panel::open(false),
        Some("score") => {
            let folder = args.get(1).ok_or("usage: power score <folder with name.wav and name.txt>")?;
            config::Config::load()?; // for the languages
            return ears::score(Path::new(folder));
        }
        Some("phone") => {
            return match args.get(1).map(String::as_str) {
                Some("pair") => phone::pair(),
                Some("off") => phone::off(),
                _ => Err("usage: power phone pair|off".into()),
            }
        }
        Some("learn") => {
            return match args.get(1).map(String::as_str) {
                None => {
                    config::Config::load()?; // for POWER_MIC: the voice is learned on the microphone it will be heard on
                    ears::learn(ears::Ears::microphone())
                }
                Some("off") => ears::forget(),
                _ => Err("usage: power learn [off]".into()),
            };
        }
        Some("autostart") => {
            return match args.get(1).map(String::as_str) {
                Some("on") => system::autostart(true),
                Some("off") => system::autostart(false),
                None => {
                    println!("Power {} at logon", if system::starts_at_logon() { "starts" } else { "does not start" });
                    Ok(())
                }
                _ => Err("usage: power autostart [on|off]".into()),
            }
        }
        // Before the model server starts: a second one would take the memory of the first.
        Some("run") => {
            system::only_one()?;
            log::trim();
            panel::serve();
            phone::serve();
        }
        _ => {}
    }
    let asleep = args.iter().any(|a| a == "--asleep");
    let mut brain = brain::Brain::new(config::Config::load()?);
    if matches!(command, Some("run" | "hear" | "chat")) && !asleep {
        brain.warm_up(); // while the voice and the ears are loading
    }
    match command {
        Some("ask") => println!("{}", answer(&mut brain, &args[1..].join(" "))?),
        Some("chat") => {
            while let Some(line) = prompt("you> ") {
                if line.is_empty() {
                    continue;
                }
                match answer(&mut brain, &line) {
                    Ok(reply) => println!("power> {reply}"),
                    Err(e) => eprintln!("error: {e}"),
                }
            }
        }
        Some("run") => session::run(&mut brain, ears::Ears::microphone(), asleep)?,
        Some("say") => {
            let text = args[1..].join(" ");
            lang::follow(&text, None);
            voice::Voice::new().say(&text, || false);
        }
        Some("hear") => {
            let path = args.get(1).ok_or("usage: power hear <file.wav>")?;
            session::run(&mut brain, ears::Ears::file(Path::new(path))?, false)?
        }
        _ => println!(
            "usage: power run [--asleep] | setup [--large] | status | settings | stop | autostart on|off | phone pair|off | learn [off] | chat | ask <request> | hear <file.wav> | score <folder> | say <text>"
        ),
    }
    Ok(())
}

/// A typed request, by the same route as a spoken one.
fn answer(brain: &mut brain::Brain, request: &str) -> Result<String, String> {
    lang::follow(request, None);
    match brain.instant(request, &mut Typed) {
        Some(done) => done.map(|()| lang::pick("Done.", "Sudah.").into()),
        None => Ok(brain.ask(request, &mut Typed)?.unwrap_or_default()),
    }
}

fn prompt(label: &str) -> Option<String> {
    print!("{label}");
    io::stdout().flush().ok()?;
    let mut line = String::new();
    (io::stdin().lock().read_line(&mut line).ok()? > 0).then(|| line.trim().to_string())
}

/// The keyboard: questions are answered by typing.
struct Typed;

impl brain::Host for Typed {
    fn confirm(&mut self, question: &str) -> bool {
        prompt(&format!("{question} ({}) ", lang::pick("yes/no", "ya/tidak"))).is_some_and(|a| tools::is_yes(&a))
    }
}
