mod brain;
mod config;
mod tools;

use std::io::{self, BufRead, Write};

fn main() {
    if let Err(e) = run() {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut brain = brain::Brain::new(config::Config::load()?);
    match args.first().map(String::as_str) {
        Some("ask") => println!("{}", brain.ask(&args[1..].join(" "), &mut confirm_typed)?),
        Some("chat") => loop {
            let Some(line) = prompt("you> ") else { break };
            if line.is_empty() {
                continue;
            }
            match brain.ask(&line, &mut confirm_typed) {
                Ok(reply) => println!("power> {reply}"),
                Err(e) => eprintln!("error: {e}"),
            }
        },
        _ => println!("usage: power chat | power ask <request>"),
    }
    Ok(())
}

fn prompt(label: &str) -> Option<String> {
    print!("{label}");
    io::stdout().flush().ok()?;
    let mut line = String::new();
    (io::stdin().lock().read_line(&mut line).ok()? > 0).then(|| line.trim().to_string())
}

fn confirm_typed(question: &str) -> bool {
    prompt(&format!("{question} (yes/no) ")).is_some_and(|a| tools::is_yes(&a))
}
