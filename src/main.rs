mod brain;
mod config;
mod ears;
mod tools;
mod voice;

use std::{
    io::{self, BufRead, Write},
    path::Path,
    time::{Duration, Instant},
};

/// Follow-ups need no wake phrase for this long after Power answers.
const FOLLOW_UP: Duration = Duration::from_secs(30);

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
        Some("run") => listen(&mut brain, ears::Ears::microphone())?,
        Some("hear") => {
            let path = args.get(1).ok_or("usage: power hear <file.wav>")?;
            listen(&mut brain, ears::Ears::file(Path::new(path))?)?
        }
        _ => println!("usage: power run | power chat | power ask <request> | power hear <file.wav>"),
    }
    Ok(())
}

fn listen(brain: &mut brain::Brain, mut ears: ears::Ears) -> Result<(), String> {
    let mut whisper = ears::Whisper::start()?;
    let mut voice = voice::Voice::new();
    let mut follow_until: Option<Instant> = None;
    while let Some(audio) = ears.next(None) {
        // Judged by when the sentence began, not when it was done.
        let began = Instant::now() - Duration::from_secs_f32(audio.len() as f32 / ears::RATE as f32);
        let Some(text) = hear(&mut whisper, &audio) else { continue };
        let request = match ears::strip_wake(&text) {
            Some(rest) => rest,
            None if follow_until.is_some_and(|until| began < until) => text,
            None => {
                println!("ignored (no \"hey Power\"): {text}");
                continue;
            }
        };
        if request.is_empty() {
            voice.say("Yes?");
        } else {
            println!("you> {request}");
            let mut confirm = |question: &str| {
                voice.say(&format!("{question} Say yes or no."));
                ears.flush();
                let deadline = Instant::now() + Duration::from_secs(15);
                let answer = ears.next(Some(deadline)).and_then(|a| hear(&mut whisper, &a));
                println!("answer: {}", answer.as_deref().unwrap_or("(none)"));
                answer.is_some_and(|a| tools::is_yes(&ears::strip_wake(&a).unwrap_or(a)))
            };
            match brain.ask(&request, &mut confirm) {
                Ok(reply) => voice.say(&reply),
                Err(e) => {
                    eprintln!("error: {e}");
                    voice.say("Sorry, I could not reach my brain. Please try again.");
                }
            }
        }
        ears.flush();
        follow_until = Some(Instant::now() + FOLLOW_UP);
    }
    Ok(())
}

fn hear(whisper: &mut ears::Whisper, audio: &[f32]) -> Option<String> {
    let text = whisper.transcribe(audio).map_err(|e| eprintln!("error: {e}")).ok()?;
    (!ears::is_noise(&text)).then_some(text)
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
