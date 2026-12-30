//! The language model: its server, when it runs on this PC, and the calls to it.

use std::{
    cell::RefCell,
    process::{Child, Command},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

use serde_json::{json, Value};

use super::prompts::SYSTEM;
use crate::{config::Config, log, memory, system, tools};

const HEDGE_AFTER: Duration = Duration::from_secs(4);
const TIMEOUT: Duration = Duration::from_secs(90);

pub struct Client {
    pub config: Config,
    agent: ureq::Agent,
    /// The model server on this PC, if one is configured. Not running while Power sleeps.
    server: RefCell<Option<Child>>,
}

impl Client {
    pub fn new(config: Config) -> Self {
        // The router's first answer after a quiet spell can take 40 s.
        let agent = ureq::Agent::config_builder().timeout_global(Some(TIMEOUT)).build().into();
        Self { config, agent, server: RefCell::new(None) }
    }

    /// Is the model on this PC?
    pub fn local(&self) -> bool {
        self.config.server.is_some()
    }

    /// Start the model server, unless it is running or there is none.
    fn start(&self) -> Result<(), String> {
        let running = self.server.borrow().is_some();
        if let (Some(line), false) = (&self.config.server, running) {
            self.server.replace(Some(serve(line)?));
        }
        Ok(())
    }

    /// Asleep: the model leaves the memory of the PC and of its graphics card.
    pub fn rest(&self) {
        if let Some(mut server) = self.server.take() {
            let _ = server.kill();
            let _ = server.wait();
        }
    }

    /// A model server on this PC refuses requests until its model is loaded.
    fn wait_for_server(&self) -> Result<(), String> {
        if !self.local() {
            return Ok(());
        }
        self.start()?;
        let started = Instant::now();
        while self.agent.get(&format!("{}/health", self.config.api_base)).call().is_err() {
            if self.server.borrow_mut().as_mut().is_none_or(|s| !matches!(s.try_wait(), Ok(None))) {
                self.server.take();
                return Err("the model server stopped; check POWER_SERVER in .env".into());
            }
            if started.elapsed() > TIMEOUT {
                return Err("the model server did not come up in time".into());
            }
            thread::sleep(Duration::from_millis(250));
        }
        Ok(())
    }

    /// Where requests go, and the key that is sent with them.
    fn address(&self) -> (String, String) {
        (format!("{}/chat/completions", self.config.api_base), format!("Bearer {}", self.config.api_key))
    }

    /// Load the model, or wake the router, in the background: the first answer is by far the slowest.
    pub fn warm_up(&self) {
        if let Err(e) = self.start() {
            log!("error: {e}");
        }
        let health = self.local().then(|| format!("{}/health", self.config.api_base));
        let agent = self.agent.clone();
        let (url, auth) = self.address();
        // The tools and the instructions are most of every request, and a local server keeps what it has read.
        let body = json!({"model": self.config.model, "max_tokens": 1, "thinking": {"type": "disabled"}, "tools": tools::specs(),
                          "messages": [{"role": "system", "content": SYSTEM}, {"role": "user", "content": "hi"}]});
        thread::spawn(move || {
            let started = Instant::now();
            while health.as_ref().is_some_and(|url| agent.get(url).call().is_err()) && started.elapsed() < TIMEOUT {
                thread::sleep(Duration::from_millis(250));
            }
            let _ = agent.post(&url).header("Authorization", &auth).send_json(&body);
        });
    }

    /// Let the model look for lasting facts in what the owner said, in the background.
    /// `then` is sent once that is done.
    pub fn learn(&self, said: &str, then: Option<Value>) {
        let (url, auth) = self.address();
        memory::learn(self.agent.clone(), url, auth, self.config.model.clone(), said.to_string(), then);
    }

    /// The same at once, for "remember this": what was saved, or None.
    pub fn remember(&self, said: &str, earlier: &[String]) -> Option<String> {
        let (url, auth) = self.address();
        memory::remember(&self.agent, &url, &auth, &self.config.model, said, earlier)
    }

    /// The model's message, from whichever of up to two requests answers first.
    pub fn post(&self, body: Value) -> Result<Value, String> {
        self.wait_for_server()?;
        // A server on this PC answers one request at a time: a second would only make both slower.
        let hedge_after = if self.local() { TIMEOUT } else { HEDGE_AFTER };
        let (url, auth) = self.address();
        let (answer, answers) = mpsc::channel();
        let send = || {
            let (agent, url, auth, body, answer) = (self.agent.clone(), url.clone(), auth.clone(), body.clone(), answer.clone());
            thread::spawn(move || {
                let reply =
                    agent.post(&url).header("Authorization", &auth).send_json(&body).and_then(|mut r| r.body_mut().read_json::<Value>());
                let _ = answer.send(reply);
            });
        };
        send();
        // A second request covers a slow or failed first one; whichever answers first wins.
        // Safe to repeat: nothing is done until a reply has been read.
        let (mut sent, mut failed) = (1, 0);
        let reply = loop {
            let patience = if sent == 1 { hedge_after } else { TIMEOUT };
            match answers.recv_timeout(patience) {
                Ok(Ok(reply)) => break reply,
                Ok(Err(e)) => {
                    failed += 1;
                    if failed == 2 {
                        return Err(format!("model call failed: {e}"));
                    }
                }
                Err(e) if sent == 2 => return Err(format!("model call failed: {e}")),
                Err(_) => {}
            }
            if sent == 1 {
                send();
                sent = 2;
            }
        };
        let choice = &reply["choices"][0];
        let mut message = choice["message"].clone();
        if choice["finish_reason"] == "length" && body["tools"].is_array() {
            // A long letter to type is cut in the middle, and useless; an answer that goes on and on is not.
            if message["tool_calls"].as_array().is_some_and(|calls| !calls.is_empty()) && body["max_tokens"].as_u64() < Some(LONGEST) {
                let mut body = body;
                body["max_tokens"] = json!(LONGEST);
                return self.post(body);
            }
            log!("  (the model did not stop writing)");
            message["content"] = json!(opening(message["content"].as_str().unwrap_or_default()));
        }
        match message {
            Value::Null => Err("the model sent no answer".into()),
            message => Ok(message),
        }
    }
}

/// For a tool call that did not fit, in tokens.
const LONGEST: u64 = 4000;

/// The first sentences of an answer that went on and on: it mostly repeats itself after those.
fn opening(text: &str) -> String {
    const ENOUGH: usize = 300;
    if text.chars().count() <= ENOUGH {
        return text.into();
    }
    let start: String = text.chars().take(ENOUGH).collect();
    let end = start.rfind(['.', '!', '?', '。']).or_else(|| start.rfind(',')).or_else(|| start.rfind(' ')).unwrap_or(start.len());
    format!("{}.", start[..end].trim_end())
}

impl Drop for Client {
    fn drop(&mut self) {
        self.rest();
    }
}

// shortcut: the program's own path cannot contain a space; split it properly if one ever does.
#[cfg(not(windows))]
fn serve(line: &str) -> Result<Child, String> {
    // `exec`, so that the shell becomes the server and ends with it; the shell reads the quotes.
    system::start_server(Command::new("sh").arg("-c").arg(format!("exec {}", line.trim())))
}

#[cfg(windows)]
fn serve(line: &str) -> Result<Child, String> {
    use std::os::windows::process::CommandExt;
    let (exe, args) = line.trim().split_once(' ').unwrap_or((line.trim(), ""));
    system::start_server(Command::new(exe).raw_arg(args))
}

#[cfg(test)]
mod tests {
    use super::opening;

    #[test]
    fn an_endless_answer_is_cut_at_a_sentence() {
        let endless = format!("A snake fell. {}", "Then it fell again, ".repeat(40));
        assert_eq!(opening(&endless), "A snake fell.");
        assert!(opening(&"lalu dia jatuh, ".repeat(40)).ends_with("jatuh."));
        assert_eq!(opening("Short"), "Short");
    }
}
