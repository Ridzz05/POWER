//! The language model: its server, when it runs on this PC, and the calls to it.

use std::{
    cell::RefCell,
    os::windows::process::CommandExt,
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

    /// Load the model, or wake the router, in the background: the first answer is by far the slowest.
    pub fn warm_up(&self) {
        if let Err(e) = self.start() {
            log!("error: {e}");
        }
        let health = self.local().then(|| format!("{}/health", self.config.api_base));
        let agent = self.agent.clone();
        let url = format!("{}/chat/completions", self.config.api_base);
        let auth = format!("Bearer {}", self.config.api_key);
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
    pub fn learn(&self, said: &str) {
        memory::learn(
            self.agent.clone(),
            format!("{}/chat/completions", self.config.api_base),
            format!("Bearer {}", self.config.api_key),
            self.config.model.clone(),
            said.to_string(),
        );
    }

    /// The model's message, from whichever of up to two requests answers first.
    pub fn post(&self, body: Value) -> Result<Value, String> {
        self.wait_for_server()?;
        // A server on this PC answers one request at a time: a second would only make both slower.
        let hedge_after = if self.local() { TIMEOUT } else { HEDGE_AFTER };
        let url = format!("{}/chat/completions", self.config.api_base);
        let auth = format!("Bearer {}", self.config.api_key);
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
        match &reply["choices"][0]["message"] {
            Value::Null => Err("the model sent no answer".into()),
            message => Ok(message.clone()),
        }
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        self.rest();
    }
}

// shortcut: the program's own path cannot contain a space; split it properly if one ever does.
fn serve(line: &str) -> Result<Child, String> {
    let (exe, args) = line.trim().split_once(' ').unwrap_or((line.trim(), ""));
    system::start_server(Command::new(exe).raw_arg(args))
}
