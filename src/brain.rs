//! Power's mind: one conversation with the model, and the tools it uses to answer.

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

use self::{
    checks::{asks_about_screen, asks_for_reminder, claims_close, claims_look, has_more, needed, promises_reminder},
    client::Client,
};
use crate::{config::Config, lang, log, reminders, screen, tools};

const HISTORY_LIMIT: usize = 30;
/// Work inside an app takes a look, a click and a look again for every small thing.
const MAX_ROUNDS: usize = 30;
/// A page or app needs a moment before it can be seen or typed into.
const LOAD_TIME: Duration = Duration::from_millis(1500);
/// Where a request came from: it can be asked a question, or turn out to be unfinished.
pub trait Host {
    fn confirm(&mut self, question: &str) -> bool;
    fn abandon(&mut self) -> bool {
        false
    }
    /// The owner said stop while the task was under way.
    fn stopped(&mut self) -> bool {
        false
    }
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
    /// The owner said to stop asking yes or no. Only their own words switch it, and a restart ends it.
    bypass: bool,
}

impl Brain {
    pub fn new(config: Config) -> Self {
        Self { client: Client::new(config), history: Vec::new(), typed: String::new(), address_bar: false, bypass: false }
    }

    /// Get the model ready in the background, before it is needed.
    pub fn warm_up(&self) {
        self.client.warm_up();
    }

    /// Asleep: a model on this PC leaves the memory.
    pub fn rest(&self) {
        self.client.rest();
    }

    /// One request, including any tools it needs. None when the host abandoned it before
    /// anything was done; the history is then left as it was.
    pub fn ask(&mut self, text: &str, host: &mut dyn Host) -> Result<Option<String>, String> {
        if let Some(on) = instant::bypass_wanted(text) {
            self.bypass = on;
            log!("  bypass mode {}", if on { "on" } else { "off" });
            return Ok(Some(match on {
                true => lang::pick(
                    "Bypass mode is on, sir. I will no longer ask before I act.",
                    "Mode bypass aktif, Tuan. Saya tidak akan bertanya ya atau tidak lagi.",
                ),
                false => lang::pick("Back to normal, sir. I will ask first again.", "Kembali ke mode awal, Tuan. Saya akan bertanya dulu lagi."),
            }
            .into()));
        }
        forget_old_results(&mut self.history);
        let before = self.history.len();
        // Said with each request: after some turns in one language the model would stay in it.
        let language = if lang::both() {
            lang::say(
                "\n(Reply in English.)",
                // Without the second sentence the local model promises in words what it should do.
                "\n(Jawab dalam bahasa Indonesia. Kalau ini perintah, panggil alatnya sekarang.)",
                "\n(请用中文回答。)")
        } else {
            ""
        };
        self.history.push(json!({"role": "user", "content": format!("{}{language}", lang::plain_times(text))}));
        // A small local model may make up what is on the screen or how the PC is doing. So it is told first.
        // Any model: a plain question about the screen is looked at first, which saves asking the model twice.
        if let Some(name) = needed(text).filter(|_| self.client.local() || asks_about_screen(text)) {
            let args = if name == "look" { json!({"question": text}) } else { json!({}) };
            let seen = self.tool(name, &args, true, host);
            self.history.push(json!({"role": "assistant", "content": "", "tool_calls": [
                {"id": "first", "type": "function", "function": {"name": name, "arguments": args.to_string()}}]}));
            self.history.push(json!({"role": "tool", "tool_call_id": "first", "content": seen}));
        }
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
            self.client.learn(text);
        }
        reply
    }

    /// A simple command done at once. None when it needs the model; Some(Err) when it failed.
    pub fn instant(&mut self, text: &str, host: &mut dyn Host) -> Option<Result<(), String>> {
        let (name, args) = instant::parse(text)?;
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

    /// `asked`: the owner asked for exactly this, in so many words.
    fn tool(&mut self, name: &str, args: &Value, asked: bool, host: &mut dyn Host) -> String {
        log!("  [{name} {args}]");
        let started = Instant::now();
        let mut yes = Yes;
        let host: &mut dyn Host = if self.bypass { &mut yes } else { host };
        let key = if name == "press_key" { args["key"].as_str().unwrap_or_default().trim() } else { "" };
        // Enter may send a message or submit a form. In the address bar it only opens a page.
        // In a search box Enter only looks something up. Not asked of the real screen in tests.
        let submits = key == "enter" && !asked && !self.address_bar && (cfg!(test) || !screen::in_search_box());
        let result = match name {
            _ if submits && !host.confirm(&enter_question(&self.typed)) => Err(tools::refused()),
            "look" => sight::look(&self.client, args["question"].as_str().unwrap_or_default()),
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
        log!("  -> {} ({:.1} s)", result.chars().take(200).collect::<String>(), started.elapsed().as_secs_f32());
        result
    }

    fn converse(&mut self, host: &mut dyn Host) -> Result<Option<String>, String> {
        let begun = self.history.iter().rposition(|m| m["role"] == "user").unwrap_or_default();
        let mut done: Vec<(String, Value)> = Vec::new();
        for round in 0..MAX_ROUNDS {
            let mut message = self.complete(None)?;
            // A small model may promise a reminder and not set it.
            if promises_reminder(&self.history[begun..], message["content"].as_str().unwrap_or_default()) {
                message = self.complete(Some("remind"))?;
                if message["tool_calls"].as_array().is_none_or(Vec::is_empty) {
                    // Better than a promise that nothing will keep.
                    message = json!({"role": "assistant", "content": lang::pick(
                        "I could not do that, sir. Please say the reminder once more, with the time.",
                        "Maaf, Tuan, itu belum berhasil. Tolong sebutkan lagi pengingatnya, beserta waktunya.",
                    )});
                }
            }
            // Or say that an app is closed and leave it open.
            if claims_close(&self.history[begun..], message["content"].as_str().unwrap_or_default()) {
                message = self.complete(Some("close_app"))?;
                if message["tool_calls"].as_array().is_none_or(Vec::is_empty) {
                    message = json!({"role": "assistant", "content": lang::pick(
                        "I did not close it, sir. Please say it once more.",
                        "Maaf, Tuan, itu belum saya tutup. Tolong ulangi sekali lagi.",
                    )});
                }
            }
            // Or that its colour is changed.
            match claims_look(&self.history[begun..], message["content"].as_str().unwrap_or_default()) {
                Some(Some(to)) => {
                    message = json!({"role": "assistant", "content": "", "tool_calls": [{"id": "look", "type": "function",
                        "function": {"name": "appearance", "arguments": json!({"change": to}).to_string()}}]});
                }
                Some(None) => message = json!({"role": "assistant", "content": tools::which_colour()}),
                None => {}
            }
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
                let mut args = serde_json::from_str(call["function"]["arguments"].as_str().unwrap_or("{}")).unwrap_or(Value::Null);
                if name == "remind" && args.is_object() {
                    let mut said = self.history.iter().rev().filter(|m| m["role"] == "user").filter_map(|m| m["content"].as_str());
                    reminders::correct_day(&mut args, said.next().unwrap_or_default(), said.next().unwrap_or_default());
                }
                // Without a check the local model repeats a click that changed nothing until it runs out of steps.
                let repeated =
                    matches!(name, "click" | "double_click" | "open" | "web_search" | "close_app") && done.iter().filter(|d| d.0 == name && d.1 == args).count() >= 2;
                done.push((name.to_string(), args.clone()));
                // Every call still gets an answer: the history is refused without one.
                stopped = stopped || host.stopped();
                let result = if stopped {
                    "Not done: the owner said stop.".into()
                } else if repeated {
                    "Failed: done twice already and it did not help. Try something else, or tell the owner that it did not work.".into()
                } else if name == "remind" && !self.may_remind() {
                    "Failed: the owner asked for no reminder. Just answer what they said.".into()
                } else {
                    self.tool(name, &args, false, host)
                };
                if matches!(name, "open" | "web_search") && !result.starts_with("Failed") {
                    thread::sleep(LOAD_TIME);
                }
                let answer = (only && name.contains("remind") && !result.starts_with("Failed")).then(|| result.clone());
                self.history.push(json!({"role": "tool", "tool_call_id": call["id"], "content": result}));
                if let Some(answer) = answer {
                    self.history.push(json!({"role": "assistant", "content": answer}));
                    return Ok(Some(answer));
                }
            }
            if stopped {
                let reply = lang::pick("Stopped, sir.", "Baik, Tuan, saya berhenti.");
                self.history.push(json!({"role": "assistant", "content": reply}));
                return Ok(Some(reply.into()));
            }
        }
        // An answer, not an error: the history must keep what was already done.
        let gave_up = lang::pick(
            "I stopped after too many steps, so check the screen.",
            "Langkahnya terlalu banyak, jadi saya berhenti dulu. Coba periksa layarnya, Tuan.",
        );
        self.history.push(json!({"role": "assistant", "content": gave_up}));
        Ok(Some(gave_up.into()))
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

    /// "Selamat malam" is a greeting, not a reminder for tonight. The last two requests, as the time may come second.
    fn may_remind(&self) -> bool {
        let said = self.history.iter().rev().filter(|m| m["role"] == "user").take(2).filter_map(|m| m["content"].as_str());
        said.into_iter().any(|text| asks_for_reminder(text.split("\n(").next().unwrap_or_default()))
    }

    /// `force`: a tool with this in its name must be used.
    fn complete(&self, force: Option<&str>) -> Result<Value, String> {
        let mut messages = vec![json!({"role": "system", "content": prompts::system()})];
        // Earlier small talk leads the local model to promise in words what only a tool can do.
        // The time may have come in a second request, so the last two stay.
        let from = if force.is_some() {
            self.history
                .iter()
                .rposition(|m| m["role"] == "user")
                .map_or(0, |last| self.history[..last].iter().rposition(|m| m["role"] == "user").unwrap_or(last))
        } else {
            0
        };
        messages.extend(self.history[from..].iter().cloned());
        // Thinking off: it more than doubled the wait for simple commands.
        let mut body = json!({"model": self.client.config.model, "messages": messages, "tools": tools::specs(),
                              "thinking": {"type": "disabled"}});
        if let Some(force) = force {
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
    let cut = (from..history.len())
        .find(|&i| history[i]["role"] == "user")
        .or_else(|| history.iter().rposition(|m| m["role"] == "user"));
    history.drain(..cut.unwrap_or(history.len()));
}

#[cfg(test)]
mod tests {
    use super::*;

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

    struct No(Vec<String>);
    impl Host for No {
        fn confirm(&mut self, question: &str) -> bool {
            self.0.push(question.into());
            false
        }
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
