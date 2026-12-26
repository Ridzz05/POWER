mod brain;
mod captions;
mod config;
mod ears;
mod instant;
mod log;
mod memory;
mod orb;
mod screen;
mod session;
mod system;
mod tools;
mod voice;
mod widget;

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
    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::SetProcessDPIAware() };
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("stop") => return system::stop(),
        Some("autostart") => {
            return match args.get(1).map(String::as_str) {
                Some("on") => system::autostart(true),
                Some("off") => system::autostart(false),
                _ => Err("usage: dude autostart on|off".into()),
            }
        }
        _ => {}
    }
    let mut brain = brain::Brain::new(config::Config::load()?);
    match args.first().map(String::as_str) {
        Some("ask") => println!("{}", answer(&mut brain, &args[1..].join(" "))?),
        Some("chat") => loop {
            let Some(line) = prompt("you> ") else { break };
            if line.is_empty() {
                continue;
            }
            match answer(&mut brain, &line) {
                Ok(reply) => println!("dude> {reply}"),
                Err(e) => eprintln!("error: {e}"),
            }
        },
        Some("run") => {
            system::only_one()?;
            session::run(&mut brain, ears::Ears::microphone(), args.iter().any(|a| a == "--asleep"))?
        }
        Some("say") => {
            voice::Voice::new().say(&args[1..].join(" "), || false);
        }
        Some("hear") => {
            let path = args.get(1).ok_or("usage: power hear <file.wav>")?;
            session::run(&mut brain, ears::Ears::file(Path::new(path))?, false)?
        }
        _ => println!("usage: dude run [--asleep] | stop | autostart on|off | chat | ask <request> | hear <file.wav> | say <text>"),
    }
    Ok(())
}

/// A typed request, by the same route as a spoken one.
fn answer(brain: &mut brain::Brain, request: &str) -> Result<String, String> {
    match brain.instant(request, &mut Typed) {
        Some(done) => done.map(|said| said.unwrap_or_else(|| "Done.".into())),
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
        prompt(&format!("{question} (yes/no) ")).is_some_and(|a| tools::is_yes(&a))
    }
}
