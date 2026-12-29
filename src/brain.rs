//! Power's mind: one conversation with the model, and the tools it uses to answer.

mod about;
mod checks;
mod client;
mod instant;
mod prompts;
mod sight;

use std::{
    thread,
    time::{Duration, Instant},
};

use serde_json::{json, Value};

pub use self::instant::bypass_wanted;
use self::{
    checks::{
        asks_about_screen, asks_for_reminder, asks_to_cancel, claims_close, claims_look, has_more, needed, only_reading, promises_reminder,
        sets_reminder,
    },
    client::Client,
};
use crate::{briefing, config::Config, lang, lists, log, memory, reminders, screen, tools, widget};

const HISTORY_LIMIT: usize = 30;
/// Work inside an app takes a look, a click and a look again for every small thing.
const MAX_ROUNDS: usize = 30;
/// In tokens; three sentences are about 100, a long command 200.
const LONGEST_REPLY: usize = 400;
/// A page or app needs a moment before it can be seen or typed into.
const LOAD_TIME: Duration = Duration::from_millis(1500);
/// Where a request came from: it can be asked a question, or turn out to be unfinished.
pub trait Host {
    fn confirm(&mut self, question: &str) -> bool;
    /// Was bypass mode asked for in place of a yes or no? Asked once, then forgotten.
    fn took_bypass(&mut self) -> bool {
        false
    }
    fn abandon(&mut self) -> bool {
        false
    }
    /// The next step takes a few seconds: say so.
    fn hold_on(&mut self) {}
    /// The owner said stop while the task was under way.
    fn stopped(&mut self) -> bool {
        false
    }
}

/// Bypass mode ends by itself: the voice that switched it on is not checked, and it is easily forgotten.
const BYPASS_FOR: Duration = Duration::from_secs(600);

fn bypassing(since: Option<Instant>, now: Instant) -> bool {
    since.is_some_and(|since| now.duration_since(since) < BYPASS_FOR)
}

/// Who answers in bypass mode.
struct Yes;

impl Host for Yes {
    fn confirm(&mut self, question: &str) -> bool {
        log!("  bypass: yes to \"{question}\"");
        true
    }
}

pub struct Brain {
    client: Client,
    history: Vec<Value>,
    /// What was typed since the last Enter, and whether it went into the browser's address bar.
    typed: String,
    address_bar: bool,
    /// When the owner said to stop asking yes or no. Only spoken words switch it; `BYPASS_FOR` or a restart ends it.
    bypass: Option<Instant>,
    /// The last answer as it was spoken. The history also holds what tools reported.
    last_said: String,
}

impl Brain {
    pub fn new(config: Config) -> Self {
        Self {
            client: Client::new(config),
            history: Vec::new(),
            typed: String::new(),
            address_bar: false,
            bypass: None,
            last_said: String::new(),
        }
    }

    /// Get the model and the list of apps ready in the background, before they are needed.
    pub fn warm_up(&self) {
        tools::read_apps();
        self.client.warm_up();
    }

    /// Asleep: a model on this PC leaves the memory.
    pub fn rest(&self) {
        self.client.rest();
    }

    /// One request, including any tools it needs. None when the host abandoned it before
    /// anything was done; the history is then left as it was.
    pub fn ask(&mut self, text: &str, host: &mut dyn Host) -> Result<Option<String>, String> {
        let reply = self.answer(text, host);
        // A list asks its questions without a tool.
        self.heed_bypass(host);
        if let Ok(Some(said)) = &reply {
            self.last_said.clone_from(said);
        }
        reply
    }

    /// Something was said without being asked, such as a reminder.
    pub fn said(&mut self, text: &str) {
        self.last_said = text.into();
    }

    fn answer(&mut self, text: &str, host: &mut dyn Host) -> Result<Option<String>, String> {
        // Only from the owner's own words: the model has no tool for these two.
        if let Some(on) = instant::bypass_wanted(text) {
            return Ok(Some(self.set_bypass(on)));
        }
        if let Some(seconds) = instant::follow_up_wanted(text) {
            return Ok(Some(set_follow_up(seconds)));
        }
        let knew = memory::read();
        memory::note_home(text);
        let known = self.known(text, host).or_else(|| memory::asked_to_remember(text).then(|| self.remember(text, &knew)));
        if let Some(said) = known {
            let said = said.strip_prefix("Failed: ").unwrap_or(&said).to_string();
            self.history.push(json!({"role": "user", "content": text}));
            self.history.push(json!({"role": "assistant", "content": said}));
            trim_history(&mut self.history, HISTORY_LIMIT);
            return Ok(Some(said));
        }
        forget_old_results(&mut self.history);
        let before = self.history.len();
        self.history.push(asked(text));
        self.look_first(text, host);
        let reply = self.converse(host);
        if !matches!(reply, Ok(Some(_))) {
            undo(&mut self.history, before);
        }
        // A reminder is not a lasting fact, unless it was one after all and could not be set.
        let reminded = self.history[before..].windows(2).any(|m| {
            m[0]["tool_calls"].to_string().contains("remind") && !m[1]["content"].as_str().unwrap_or_default().starts_with("Failed")
        });
        trim_history(&mut self.history, HISTORY_LIMIT);
        let reminded = reminded || ["ingatkan", "remind me"].iter().any(|w| text.to_lowercase().contains(w));
        if matches!(reply, Ok(Some(_))) && !reminded {
            // Only the owner's own words: what was read off the screen must not become a memory.
            // The review pushes this conversation out of a local model's cache; reading it all again would delay the next answer.
            let again = self.client.local().then(|| {
                let mut body = self.body();
                body["messages"].as_array_mut().unwrap().push(json!({"role": "user", "content": "-"}));
                body["max_tokens"] = json!(1);
                body
            });
            self.client.learn(text, again);
        }
        reply
    }

    fn set_bypass(&mut self, on: bool) -> String {
        self.bypass = on.then(Instant::now);
        log!("  bypass mode {}", if on { "on" } else { "off" });
        match on {
            true => lang::pick(
                "Bypass mode is on for ten minutes, sir. Until then I will not ask before I act.",
                "Mode bypass aktif selama 10 menit, Tuan. Selama itu saya tidak akan bertanya ya atau tidak.",
            ),
            false => {
                lang::pick("Back to normal, sir. I will ask first again.", "Kembali ke mode awal, Tuan. Saya akan bertanya dulu lagi.")
            }
        }
        .into()
    }

    /// Said as the tool puts it, without the model: at once, and with the right numbers.
    fn known(&mut self, text: &str, host: &mut dyn Host) -> Option<String> {
        briefing::wanted(text)
            .then(briefing::today)
            .or_else(|| reminders::snooze(text))
            .or_else(|| reminders::asked(text))
            .or_else(|| said_last(text, &self.last_said))
            .or_else(|| about::abilities(text))
            .or_else(|| tools::browser_asked(text))
            .or_else(|| tools::answer(text))
            .or_else(|| Some(self.tool("weather", &tools::weather_wanted(text)?, true, host)))
            .or_else(|| {
                let wish = lists::wanted(text)?;
                log!("  [list {wish:?}]");
                Some(lists::carry_out(&wish, &mut |question| host.confirm(question)).unwrap_or_else(|why| why))
            })
    }

    /// A small local model may make up what is on the screen or how the PC is doing. So it is told first.
    /// Any model: a plain question about the screen is looked at first, which saves asking the model twice.
    fn look_first(&mut self, text: &str, host: &mut dyn Host) {
        let Some(name) = needed(text).filter(|_| self.client.local() || asks_about_screen(text)) else { return };
        let args = if name == "system_status" { json!({}) } else { json!({"question": text}) };
        let seen = self.tool(name, &args, true, host);
        self.history.push(json!({"role": "assistant", "content": "", "tool_calls": [
            {"id": "first", "type": "function", "function": {"name": name, "arguments": args.to_string()}}]}));
        self.history.push(json!({"role": "tool", "tool_call_id": "first", "content": seen}));
    }

    /// Saved first and answered after, so that it never claims to remember what it did not keep.
    fn remember(&self, text: &str, knew: &str) -> String {
        // Only the owner's own words: what was read off the screen must not become a memory.
        let earlier = self.history.iter().rev().filter(|m| m["role"] == "user").take(3).filter_map(|m| m["content"].as_str());
        let mut earlier: Vec<String> = earlier.map(|said| said.split("\n(").next().unwrap_or_default().to_string()).collect();
        earlier.reverse();
        let saved = self.client.remember(text, &earlier);
        if saved.is_some() || memory::read() != knew {
            let fact = saved.unwrap_or_default();
            let fact = fact.split("; ").filter_map(|c| c.strip_prefix("+ ")).collect::<Vec<_>>().join("; ");
            return match lang::indonesian() {
                true => "Sudah saya simpan di memori, Tuan.".into(),
                false if fact.is_empty() => "Saved to memory, sir.".into(),
                false => format!("Saved to memory, sir: {fact}."),
            };
        }
        lang::pick(
            "I saved nothing new, sir. If I do not know it yet, say it in one sentence, starting with remember that.",
            "Tidak ada yang baru saya simpan, Tuan. Kalau saya belum tahu, sebutkan faktanya dalam satu kalimat, diawali kata ingat.",
        )
        .into()
    }

    /// A simple command done at once. None when it needs the model; Some(Err) when it failed.
    pub fn instant(&mut self, text: &str, host: &mut dyn Host) -> Option<Result<(), String>> {
        // "Mas." after "which colour?" is a colour.
        let asked = self.history.last().is_some_and(|m| m["content"].as_str().is_some_and(|said| said.contains(tools::which_colour())));
        let colour =
            instant::parse(&format!("ganti warna {text}")).filter(|(name, args)| asked && *name == "appearance" && args["change"] != "");
        let (name, args) = colour.or_else(|| instant::parse(text))?;
        let result = self.tool(name, &args, true, host);
        // The model still needs to know what happened, for "do that again".
        self.history.push(json!({"role": "user", "content": text}));
        self.history.push(json!({"role": "assistant", "content": result.clone()}));
        trim_history(&mut self.history, HISTORY_LIMIT);
        Some(match result.strip_prefix("Failed: ") {
            Some(why) => Err(why.to_string()),
            None => Ok(()),
        })
    }

    fn heed_bypass(&mut self, host: &mut dyn Host) {
        if host.took_bypass() {
            self.bypass = Some(Instant::now());
            log!("  bypass mode on");
        }
    }

    /// `asked`: the owner asked for exactly this, in so many words.
    fn tool(&mut self, name: &str, args: &Value, asked: bool, host: &mut dyn Host) -> String {
        log!("  [{name} {args}]");
        let started = Instant::now();
        let mut yes = Yes;
        let host: &mut dyn Host = if bypassing(self.bypass, started) { &mut yes } else { host };
        let key = if name == "press_key" { args["key"].as_str().unwrap_or_default().trim() } else { "" };
        // Enter may send a message or submit a form. In the address bar it only opens a page.
        // In a search box Enter only looks something up. Not asked of the real screen in tests.
        let submits = key == "enter" && !asked && !self.address_bar && (cfg!(test) || !screen::in_search_box());
        let result = match name {
            _ if submits && !host.confirm(&enter_question(&self.typed)) => Err(tools::refused()),
            "look" => sight::look(&self.client, args["question"].as_str().unwrap_or_default()),
            "look_up" => self.look_up(args["question"].as_str().unwrap_or_default(), host),
            "click" | "double_click" => {
                let twice = name == "double_click";
                sight::click(&self.client, args["target"].as_str().unwrap_or_default(), twice, twice && !asked, host)
            }
            _ => Ok(tools::run(name, args, &mut |question| host.confirm(question))),
        };
        let result = result.unwrap_or_else(|e| format!("Failed: {e}"));
        match name {
            "type_text" => self.typed += args["text"].as_str().unwrap_or_default(),
            "look" => {}
            _ => {
                self.address_bar = key == "address_bar" && !result.starts_with("Failed");
                self.typed.clear();
            }
        }
        // What is on the screen may be private, and the log is a file that stays.
        let kept = match name {
            "look" if !result.starts_with("Failed") => "(screen described)".into(),
            _ => result.chars().take(200).collect::<String>(),
        };
        log!("  -> {kept} ({:.1} s)", started.elapsed().as_secs_f32());
        self.heed_bypass(host);
        result
    }

    /// Facts from the web as text. Without a search key, the results are opened and read off the screen.
    fn look_up(&self, question: &str, host: &mut dyn Host) -> Result<String, String> {
        let query = question.to_string();
        let search = thread::spawn(move || -> Result<Option<String>, String> {
            let found = tools::search(&query);
            if found.is_none() {
                tools::run("web_search", &json!({"query": query}), &mut |_| false);
                thread::sleep(LOAD_TIME);
                if !tools::show_browser() {
                    return Err(
                        "the results are open in the browser, behind the window the owner is using, so they could not be read".into()
                    );
                }
            }
            Ok(found)
        });
        host.hold_on();
        match search.join().unwrap_or(Ok(None))? {
            Some(found) => Ok(found),
            None => sight::look(&self.client, &format!("The web search results answer this: {question}")),
        }
    }

    fn converse(&mut self, host: &mut dyn Host) -> Result<Option<String>, String> {
        let begun = self.history.iter().rposition(|m| m["role"] == "user").unwrap_or_default();
        let mut done: Vec<(String, Value)> = Vec::new();
        for round in 0..MAX_ROUNDS {
            let message = self.next_message(begun)?;
            // Only before the first action: a half-done request is not thrown away.
            if round == 0 && host.abandon() {
                return Ok(None);
            }
            self.history.push(message.clone());
            let calls = message["tool_calls"].as_array().cloned().unwrap_or_default();
            if calls.is_empty() {
                let reply = message["content"].as_str().unwrap_or_default().trim().to_string();
                let reply = self.in_language(reply);
                let reply = if lang::indonesian() { lang::polish(&reply) } else { reply };
                // The history too: the model copies what it has said before.
                self.history.last_mut().unwrap()["content"] = json!(reply);
                return Ok(Some(reply));
            }
            // Nothing else was asked for: the tool's own sentence is the answer.
            let only = calls.len() == 1 && !has_more(&self.history);
            let mut stopped = false;
            for call in calls {
                let name = call["function"]["name"].as_str().unwrap_or_default();
                // Every call still gets an answer: the history is refused without one.
                stopped = stopped || host.stopped();
                let result = if stopped {
                    "Not done: the owner said stop.".into()
                } else {
                    self.carry_out(&call["function"], begun, &mut done, host)
                };
                let answer = Some(&result).filter(|result| only && !stopped && is_answer(name, result)).cloned();
                self.history.push(json!({"role": "tool", "tool_call_id": call["id"], "content": result}));
                if let Some(answer) = answer {
                    return Ok(Some(self.close_with(answer.strip_prefix("Failed: ").unwrap_or(&answer))));
                }
            }
            if stopped {
                return Ok(Some(self.close_with(lang::pick("Stopped, sir.", "Baik, Tuan, saya berhenti."))));
            }
        }
        // An answer, not an error: the history must keep what was already done.
        Ok(Some(self.close_with(lang::pick(
            "I stopped after too many steps, so check the screen.",
            "Langkahnya terlalu banyak, jadi saya berhenti dulu. Coba periksa layarnya, Tuan.",
        ))))
    }

    /// Power's own words end the exchange.
    fn close_with(&mut self, reply: &str) -> String {
        self.history.push(json!({"role": "assistant", "content": reply}));
        reply.into()
    }

    /// What the model says next. A small one may claim what it did not do: then it is made to do it, or Power owns up.
    fn next_message(&self, begun: usize) -> Result<Value, String> {
        let exchange = &self.history[begun..];
        let said = |message: &Value| message["content"].as_str().unwrap_or_default().to_string();
        let insist = |tool: &str, sorry: &str| -> Result<Value, String> {
            let message = self.complete(Some(tool))?;
            let idle = message["tool_calls"].as_array().is_none_or(Vec::is_empty);
            // Better than a promise that nothing will keep.
            Ok(if idle { json!({"role": "assistant", "content": sorry}) } else { message })
        };
        let mut message = self.complete(None)?;
        if promises_reminder(exchange, &said(&message)) {
            message = insist(
                "remind",
                lang::pick(
                    "I could not do that, sir. Please say the reminder once more, with the time.",
                    "Maaf, Tuan, itu belum berhasil. Tolong sebutkan lagi pengingatnya, beserta waktunya.",
                ),
            )?;
        }
        if claims_close(exchange, &said(&message)) {
            message = insist(
                "close_app",
                lang::pick(
                    "I did not close it, sir. Please say it once more.",
                    "Maaf, Tuan, itu belum saya tutup. Tolong ulangi sekali lagi.",
                ),
            )?;
        }
        Ok(match claims_look(exchange, &said(&message)) {
            Some(Some(to)) => json!({"role": "assistant", "content": "", "tool_calls": [{"id": "look", "type": "function",
                "function": {"name": "appearance", "arguments": json!({"change": to}).to_string()}}]}),
            Some(None) => json!({"role": "assistant", "content": tools::which_colour()}),
            None => message,
        })
    }

    /// One tool the model called for, unless there is a reason not to. `done`: what it called for before.
    fn carry_out(&mut self, function: &Value, begun: usize, done: &mut Vec<(String, Value)>, host: &mut dyn Host) -> String {
        let name = function["name"].as_str().unwrap_or_default();
        let mut args = serde_json::from_str(function["arguments"].as_str().unwrap_or("{}")).unwrap_or(Value::Null);
        let unkept = if name == "remind" && args.is_object() { self.correct_reminder(&mut args).err() } else { None };
        // Without a check the local model repeats a click that changed nothing until it runs out of steps.
        let repeated = matches!(name, "click" | "double_click" | "open" | "web_search" | "close_app")
            && done.iter().filter(|d| d.0 == name && d.1 == args).count() >= 2;
        done.push((name.to_string(), args.clone()));
        let refusal = if repeated {
            Some("done twice already and it did not help. Try something else, or tell the owner that it did not work.".into())
        } else {
            self.not_asked_for(name, begun).map(String::from).or(unkept)
        };
        if let Some(why) = refusal {
            return format!("Failed: {why}");
        }
        let mut result = self.tool(name, &args, false, host);
        if matches!(name, "open" | "web_search") && !result.starts_with("Failed") {
            thread::sleep(LOAD_TIME);
            if (name == "web_search" || result.starts_with("Opened http")) && !tools::show_browser() {
                result += " It is behind the window the owner is using, so you cannot look at it or click in it: tell them.";
            }
        }
        result
    }

    /// The day and the rhythm as the owner said them, not as the model understood them.
    fn correct_reminder(&self, args: &mut Value) -> Result<(), String> {
        let mut said = self.history.iter().rev().filter(|m| m["role"] == "user").filter_map(|m| m["content"].as_str());
        let request = said.next().unwrap_or_default().split("\n(").next().unwrap_or_default();
        reminders::correct_day(args, request, said.next().unwrap_or_default());
        reminders::correct_repeat(args, request)
    }

    /// Why the model may not use this tool now: a small one does more than it was asked to.
    fn not_asked_for(&self, name: &str, begun: usize) -> Option<&'static str> {
        match name {
            _ if only_reading(&self.history[begun..], name) => {
                Some("the owner only asked a question. Answer it now from what was found, or say that it was not found.")
            }
            "cancel_reminder" if !self.lately(asks_to_cancel) => {
                Some("the owner did not ask to cancel anything; a new reminder does not replace another. Go on without this.")
            }
            "list_reminders" if sets_reminder(&self.last_request()) => {
                Some("this only lists them. The owner wants a new one: call remind.")
            }
            "remind" if !self.lately(asks_for_reminder) => Some("the owner asked for no reminder. Just answer what they said."),
            _ => None,
        }
    }

    /// A small model now and then answers in the other language. Then it is asked once more.
    fn in_language(&mut self, reply: String) -> String {
        let request =
            self.history.iter().rfind(|m| m["role"] == "user").and_then(|m| m["content"].as_str()).unwrap_or_default().to_string();
        if !lang::is_wrong(&reply, &request) {
            return reply;
        }
        log!("  (wrong language: {reply})");
        let ask = lang::say(
            "Say exactly that in English, and nothing else.",
            "Ucapkan persis itu dalam bahasa Indonesia, tanpa tambahan apa pun.",
            "请把刚才的话原样用中文说一遍，不要添加别的内容。",
        );
        self.history.push(json!({"role": "user", "content": ask}));
        let again = self.complete(None);
        self.history.pop();
        let again = again.ok().and_then(|m| Some(m["content"].as_str()?.trim().to_string()));
        again.filter(|a| !a.is_empty() && !lang::is_wrong(a, &request)).unwrap_or(reply)
    }

    fn last_request(&self) -> String {
        let said = self.history.iter().rfind(|m| m["role"] == "user").and_then(|m| m["content"].as_str()).unwrap_or_default();
        said.split("\n(").next().unwrap_or_default().to_string()
    }

    /// Whether one of the last two requests asks for that, as the time or the name may come second.
    /// "Selamat malam" is a greeting, not a reminder for tonight.
    fn lately(&self, asks: fn(&str) -> bool) -> bool {
        let said = self.history.iter().rev().filter(|m| m["role"] == "user").take(2).filter_map(|m| m["content"].as_str());
        said.into_iter().any(|text| asks(text.split("\n(").next().unwrap_or_default()))
    }

    /// The conversation as it is sent.
    fn body(&self) -> Value {
        let mut messages = vec![json!({"role": "system", "content": prompts::system()})];
        messages.extend(self.history.iter().cloned());
        // Thinking off: it more than doubled the wait for simple commands.
        // Now and then a small model does not stop writing; without a limit Power would be silent for minutes.
        json!({"model": self.client.config.model, "messages": messages, "tools": tools::specs(),
               "thinking": {"type": "disabled"}, "max_tokens": LONGEST_REPLY})
    }

    /// `force`: a tool with this in its name must be used.
    fn complete(&self, force: Option<&str>) -> Result<Value, String> {
        let mut body = self.body();
        // Earlier small talk leads the local model to promise in words what only a tool can do.
        // The time may have come in a second request, so the last two stay.
        if let Some(force) = force {
            let from = self
                .history
                .iter()
                .rposition(|m| m["role"] == "user")
                .map_or(0, |last| self.history[..last].iter().rposition(|m| m["role"] == "user").unwrap_or(last));
            body["messages"].as_array_mut().unwrap().drain(1..=from);
            // Made to choose among all the tools, the local model never stops writing.
            body["tools"].as_array_mut().unwrap().retain(|t| t["function"]["name"].as_str().is_some_and(|n| n.contains(force)));
            body["tool_choice"] = json!("required");
            let request = body["messages"].as_array_mut().unwrap().last_mut().unwrap();
            request["content"] =
                json!(format!("{}\n(Call the tool now, without any text.)", request["content"].as_str().unwrap_or_default()));
            body["max_tokens"] = json!(200);
        }
        self.client.post(body)
    }
}

/// Whether what a tool reported can be said as it is. Told of a "no", a small model makes up a reason why it could not be done.
fn is_answer(name: &str, result: &str) -> bool {
    (name.contains("remind") || name == "weather") && !result.starts_with("Failed")
        || result.strip_prefix("Failed: ") == Some(tools::refused().as_str())
}

fn set_follow_up(asked: u64) -> String {
    let seconds = asked.min(widget::FOLLOW_UP_MOST);
    widget::apply(&json!({"follow_up": seconds}));
    log!("  follow-up window {seconds} s");
    let (count, unit, satuan) = match seconds % 60 {
        0 => (seconds / 60, if seconds == 60 { "minute" } else { "minutes" }, "menit"),
        _ => (seconds, "seconds", "detik"),
    };
    match seconds {
        0 => lang::pick("Very well, sir. Call my name each time from now on.", "Baik, Tuan. Mulai sekarang panggil nama saya setiap kali.")
            .into(),
        _ if lang::indonesian() => format!("Baik, Tuan. Setelah menjawab, saya menunggu {count} {satuan} tanpa perlu dipanggil."),
        _ => format!("Very well, sir. After I answer, you have {count} {unit} to go on without my name."),
    }
}

/// The request as the model gets it.
fn asked(text: &str) -> Value {
    // Said with each request: after some turns in one language the model would stay in it.
    let language = if lang::both() {
        lang::say(
            "\n(Reply in English.)",
            // Without the second sentence the local model promises in words what it should do.
            "\n(Jawab dalam bahasa Indonesia. Kalau ini perintah, panggil alatnya sekarang.)",
            "\n(请用中文回答。)",
        )
    } else {
        ""
    };
    json!({"role": "user", "content": format!("{}{language}", lang::plain_times(text))})
}

fn enter_question(typed: &str) -> String {
    match typed.trim() {
        "" if lang::indonesian() => "Boleh saya tekan Enter? Mungkin ada yang langsung terkirim.".into(),
        text if lang::indonesian() => format!("Boleh saya tekan Enter untuk mengirim: {text}?"),
        "" => "Should I press enter? It may send or submit something.".into(),
        text => format!("Should I press enter to submit: {text}?"),
    }
}

/// Forget a request that came to nothing. If tools already ran, keep them: forgetting would do them twice.
fn undo(history: &mut Vec<Value>, before: usize) {
    if history[before..].iter().any(|m| m["role"] == "tool") {
        history.push(json!({"role": "assistant", "content": "I was cut off here. The steps above were already carried out."}));
    } else {
        history.truncate(before);
    }
}

/// The screen has moved on: of the exchanges before the last one, keep what was said and done, not the long
/// things that were read. Every request would otherwise carry them all again.
fn forget_old_results(history: &mut [Value]) {
    let last = history.iter().rposition(|m| m["role"] == "user").unwrap_or_default();
    for message in &mut history[..last] {
        if message["role"] == "tool" && message["content"].as_str().is_some_and(|c| c.len() > 300) {
            message["content"] = json!("(An older result, left out. Use the tool again if it is needed.)");
        }
    }
}

/// Drop the oldest turns, cutting only before a user message so tool calls keep their results.
fn trim_history(history: &mut Vec<Value>, limit: usize) {
    if history.len() <= limit {
        return;
    }
    let from = history.len() - limit;
    // One long task may be more than the limit by itself: it is kept whole, so that "continue" knows what it was.
    let cut = (from..history.len()).find(|&i| history[i]["role"] == "user").or_else(|| history.iter().rposition(|m| m["role"] == "user"));
    history.drain(..cut.unwrap_or(history.len()));
}

/// "Ulangi", "what did you say?": the last answer once more, word for word.
fn said_last(request: &str, last: &str) -> Option<String> {
    let text = request.to_lowercase().replace(['.', ',', '!', '?'], "").replace("power", "");
    let again = [
        "ulangi", "ulangi lagi", "coba ulangi", "tolong ulangi", "ulang", "ulangi jawabannya", "ulangi yang tadi", "apa tadi", "tadi apa",
        "tadi bilang apa", "kamu bilang apa", "bilang apa tadi", "say that again", "say it again", "repeat", "repeat that",
        "please repeat", "please repeat that", "can you repeat that", "what did you say", "come again", "what was that",
    ];
    if !again.contains(&text.trim()) {
        return None;
    }
    Some(if last.is_empty() {
        lang::pick("I have not said anything yet, sir.", "Saya belum mengatakan apa-apa, Tuan.").into()
    } else {
        last.into()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_answer_is_repeated_word_for_word() {
        assert_eq!(said_last("What did you say?", "At seven, sir.").as_deref(), Some("At seven, sir."));
        assert_eq!(said_last("Ulangi lagunya", "At seven, sir."), None);
        assert!(said_last("Ulangi.", "").is_some_and(|said| !said.is_empty()));
    }

    #[test]
    fn a_failure_forgets_the_request_but_not_what_was_done() {
        let m = |role: &str| json!({ "role": role });
        let mut idle = vec![m("user"), m("assistant"), m("user")];
        undo(&mut idle, 2);
        assert_eq!(idle.len(), 2);
        let mut busy = vec![m("user"), m("assistant"), m("tool")];
        undo(&mut busy, 0);
        assert_eq!(busy.len(), 4);
        assert_eq!(busy[3]["role"], "assistant");
    }

    #[test]
    fn a_long_task_is_not_trimmed_away() {
        let m = |role: &str| json!({ "role": role });
        let mut history = vec![m("user"), m("assistant"), m("user"), m("assistant"), m("tool"), m("assistant")];
        trim_history(&mut history, 2);
        assert_eq!(history.len(), 4);
        assert_eq!(history[0]["role"], "user");
    }

    /// The yardstick for any model: `cargo test the_model_picks -- --ignored --nocapture`, with the model set in `.env`.
    /// Nothing is carried out. Power itself must not be running.
    #[test]
    #[ignore = "asks the model in .env"]
    fn the_model_picks_the_right_tool() {
        let mut brain = Brain::new(Config::load().unwrap());
        let (mut right, mut slowest) = (0, Duration::ZERO);
        // The request, and the tools that would be right; "" for an answer in words.
        let cases = include_str!("brain/cases.txt").lines().filter_map(|l| l.split_once(" | "));
        let all = cases.clone().count();
        for (said, wanted) in cases {
            lang::follow(said, None);
            let begun = Instant::now();
            let (by, tool) = if let Some((name, args)) = instant::parse(said) {
                ("words", format!("{name} {args}"))
            } else if let Some(args) = tools::weather_wanted(said) {
                ("words", format!("weather {args}"))
            } else if tools::browser_asked(said).is_some() {
                ("words", "browser".into())
            } else if let Some(name) = needed(said) {
                ("words", name.to_string())
            } else {
                brain.history = vec![asked(said)];
                let message = brain.complete(None).unwrap();
                let call = &message["tool_calls"][0]["function"];
                let words = format!("- {}", message["content"].as_str().unwrap_or_default());
                ("model", call["name"].as_str().map_or(words, |name| format!("{name} {}", call["arguments"].as_str().unwrap_or_default())))
            };
            let name = tool.split(' ').next().unwrap_or_default().trim_matches('-');
            let good = if wanted.trim().is_empty() { name.is_empty() } else { wanted.split(' ').any(|w| w == name) };
            right += good as usize;
            slowest = slowest.max(begun.elapsed());
            println!(
                "{} {:>4} ms {by}  {said}  ->  {}",
                if good { "ok " } else { "BAD" },
                begun.elapsed().as_millis(),
                tool.chars().take(110).collect::<String>()
            );
        }
        println!("{right} of {all} right, the slowest took {:.1} s", slowest.as_secs_f32());
        assert!(right * 100 >= all * 90, "fewer than nine in ten");
    }

    struct No(Vec<String>);
    impl Host for No {
        fn confirm(&mut self, question: &str) -> bool {
            self.0.push(question.into());
            false
        }
    }

    /// A model on this PC that gives these messages, one for each request.
    fn scripted(replies: Vec<Value>) -> Brain {
        use std::io::{BufRead, BufReader, Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let api_base = format!("http://{}", listener.local_addr().unwrap());
        thread::spawn(move || {
            for message in replies {
                let (mut stream, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let (mut line, mut length) = (String::new(), 0);
                while reader.read_line(&mut line).unwrap() > 2 {
                    if let Some(n) = line.to_lowercase().strip_prefix("content-length:") {
                        length = n.trim().parse().unwrap();
                    }
                    line.clear();
                }
                reader.read_exact(&mut vec![0; length]).unwrap();
                let body = json!({"choices": [{"message": message}]}).to_string();
                write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
            }
        });
        Brain::new(Config { api_base, api_key: String::new(), model: String::new(), vision_model: String::new(), server: None })
    }

    fn says(words: &str) -> Value {
        json!({"role": "assistant", "content": words})
    }

    fn calls(name: &str, args: Value) -> Value {
        json!({"role": "assistant", "content": "", "tool_calls": [
            {"id": "1", "type": "function", "function": {"name": name, "arguments": args.to_string()}}]})
    }

    /// The answer, and what the tools reported.
    fn talk(request: &str, replies: Vec<Value>, host: &mut dyn Host) -> (Option<String>, Vec<String>) {
        let mut brain = scripted(replies);
        brain.history = vec![asked(request)];
        let answer = brain.converse(host).unwrap();
        let reported = brain.history.iter().filter(|m| m["role"] == "tool").map(|m| m["content"].as_str().unwrap().into()).collect();
        (answer, reported)
    }

    #[test]
    fn a_conversation_runs_its_tools_and_answers() {
        let mut no = No(Vec::new());
        assert_eq!(talk("Hello.", vec![says(" Good evening, sir. ")], &mut no), (Some("Good evening, sir.".into()), vec![]));
        // A promise without its tool is asked for once more, and then owned up to.
        let (answer, _) =
            talk("Remind me to call Budi at 7.", vec![says("I will remind you at 7, sir."), says("I have set it, sir.")], &mut no);
        assert_eq!(answer.unwrap(), "I could not do that, sir. Please say the reminder once more, with the time.");
        // What nobody asked for is not done.
        let (answer, reported) =
            talk("Hello there, my friend.", vec![calls("cancel_reminder", json!({"which": "all"})), says("Hello, sir.")], &mut no);
        assert_eq!(answer.unwrap(), "Hello, sir.");
        assert!(reported[0].starts_with("Failed: the owner did not ask to cancel anything"), "{reported:?}");
        // The same step does not help a third time.
        let again = || calls("close_app", json!({"app": "zzqqxx"}));
        let (_, reported) = talk("Close zzqqxx and say hello.", vec![again(), again(), again(), says("It is not open, sir.")], &mut no);
        assert!(!reported[1].contains("done twice") && reported[2].starts_with("Failed: done twice already"), "{reported:?}");
    }

    #[test]
    fn a_task_ends_when_told_to_stop_or_when_the_owner_goes_on() {
        struct Ends(bool);
        impl Host for Ends {
            fn confirm(&mut self, _: &str) -> bool {
                false
            }
            fn abandon(&mut self) -> bool {
                self.0
            }
            fn stopped(&mut self) -> bool {
                true
            }
        }
        let close = || vec![calls("close_app", json!({"app": "zzqqxx"}))];
        assert_eq!(talk("Close zzqqxx.", close(), &mut Ends(true)), (None, vec![]));
        let (answer, reported) = talk("Close zzqqxx.", close(), &mut Ends(false));
        assert_eq!((answer.as_deref(), reported), (Some("Stopped, sir."), vec!["Not done: the owner said stop.".into()]));
    }

    #[test]
    fn bypass_mode_ends_by_itself() {
        let now = Instant::now();
        assert!(bypassing(Some(now), now + BYPASS_FOR - Duration::from_secs(1)));
        assert!(!bypassing(Some(now), now + BYPASS_FOR));
        assert!(!bypassing(None, now));
    }

    #[test]
    fn enter_is_not_pressed_without_a_yes() {
        let config =
            Config { api_base: String::new(), api_key: String::new(), model: String::new(), vision_model: String::new(), server: None };
        let mut brain = Brain::new(config);
        brain.typed = "I quit".into();
        let mut host = No(Vec::new());
        // Padded on purpose: the tool trims its arguments, so the check must too.
        let result = brain.tool("press_key", &json!({"key": " enter "}), false, &mut host);
        assert!(result.starts_with("Failed"));
        assert_eq!(host.0, ["Should I press enter to submit: I quit?"]);
    }

    #[test]
    fn bypass_asked_for_instead_of_an_answer_is_taken() {
        struct Asked(bool);
        impl Host for Asked {
            fn confirm(&mut self, _: &str) -> bool {
                true
            }
            fn took_bypass(&mut self) -> bool {
                std::mem::take(&mut self.0)
            }
        }
        let config =
            Config { api_base: String::new(), api_key: String::new(), model: String::new(), vision_model: String::new(), server: None };
        let mut brain = Brain::new(config);
        brain.heed_bypass(&mut Asked(false));
        assert!(brain.bypass.is_none());
        brain.heed_bypass(&mut Asked(true));
        assert!(bypassing(brain.bypass, Instant::now()));
    }

    #[test]
    fn long_results_are_dropped_after_one_more_turn() {
        let long = "x".repeat(400);
        let tool = json!({"role": "tool", "content": long});
        let user = json!({"role": "user", "content": "q"});
        let mut history = vec![user.clone(), tool.clone(), user.clone(), tool.clone()];
        forget_old_results(&mut history);
        assert!(history[1]["content"].as_str().unwrap().starts_with("(An older"));
        assert_eq!(history[3], tool);
    }

    #[test]
    fn trimming_never_orphans_a_tool_result() {
        let m = |role: &str| json!({ "role": role });
        let mut h = vec![m("user"), m("assistant"), m("tool"), m("assistant"), m("user"), m("assistant")];
        trim_history(&mut h, 4);
        assert_eq!(h, vec![m("user"), m("assistant")]);
    }
}
