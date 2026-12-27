//! The settings page, on this PC only: http://127.0.0.1 with a token made at every start.
//! Nothing on it can read or change anything but how the hologram looks.

use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    thread,
    time::Duration,
};

use serde_json::{json, Value};
use windows_sys::Win32::Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG};

use crate::{log, widget};

const PORT: u16 = 8179;
const PAGE: &str = include_str!("panel.html");
/// Goes into the page, so that it draws the same hologram as the desktop and the phone.
const SHADER: &str = include_str!("widget/shader/hologram.glsl");
const LONGEST_BODY: usize = 1024;

/// Where the running Power leaves its token, readable by this Windows user only.
fn token_file() -> Result<std::path::PathBuf, String> {
    let local = std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA is not set")?;
    Ok(std::path::Path::new(&local).join(r"power\panel.token"))
}

fn new_token() -> Option<String> {
    let mut bytes = [0u8; 24];
    let status = unsafe { BCryptGenRandom(std::ptr::null_mut(), bytes.as_mut_ptr(), bytes.len() as u32, BCRYPT_USE_SYSTEM_PREFERRED_RNG) };
    (status == 0).then(|| bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// Listen on the loopback address only; without it Power runs on, with no settings page.
pub fn serve() {
    let start = || -> Result<(), String> {
        let listener = TcpListener::bind(("127.0.0.1", PORT)).map_err(|e| e.to_string())?;
        let token = new_token().ok_or("no random numbers")?;
        let file = token_file()?;
        std::fs::create_dir_all(file.parent().ok_or("no folder")?).map_err(|e| e.to_string())?;
        std::fs::write(&file, &token).map_err(|e| e.to_string())?;
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let token = token.clone();
                thread::spawn(move || handle(stream, &token));
            }
        });
        Ok(())
    };
    if let Err(e) = start() {
        log!("error: no settings page: {e}");
    }
}

/// Open the page of the running Power in the browser.
pub fn open() -> Result<(), String> {
    let token = token_file().and_then(|f| std::fs::read_to_string(f).map_err(|e| e.to_string()));
    let token = token.map_err(|_| "I have no settings page; is Power running?")?;
    if TcpStream::connect(("127.0.0.1", PORT)).is_err() {
        return Err("I have no settings page; is Power running?".into());
    }
    // After "#", so the token is never sent in a request line or a referrer.
    let target = format!("http://127.0.0.1:{PORT}/#{}", token.trim());
    let opened = crate::tools::run("open", &json!({ "target": target }), &mut |_| false);
    match opened.strip_prefix("Failed: ") {
        Some(why) => Err(why.to_string()),
        None => Ok(()),
    }
}

struct Request {
    method: String,
    path: String,
    host: String,
    token: String,
    body: Vec<u8>,
}

fn read(stream: &mut TcpStream) -> Option<Request> {
    let mut reader = BufReader::new(stream.take(8192));
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let mut words = line.split_whitespace();
    let (method, path) = (words.next()?.to_string(), words.next()?.to_string());
    let (mut host, mut token, mut length) = (String::new(), String::new(), 0usize);
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header).ok()? == 0 {
            return None;
        }
        let Some((name, value)) = header.trim_end().split_once(':') else { break };
        let value = value.trim();
        match name.to_ascii_lowercase().as_str() {
            "host" => host = value.to_string(),
            "x-power-token" => token = value.to_string(),
            "content-length" => length = value.parse().ok()?,
            _ => {}
        }
    }
    if length > LONGEST_BODY {
        return None;
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).ok()?;
    Some(Request { method, path, host, token, body })
}

/// Status, content type and body for a request.
fn answer(request: &Request, token: &str) -> (&'static str, &'static str, String) {
    let refuse = ("403 Forbidden", "text/plain", "Forbidden".to_string());
    // Another name pointing at this PC (DNS rebinding) is turned away.
    if request.host != format!("127.0.0.1:{PORT}") {
        return refuse;
    }
    if request.method == "GET" && request.path == "/" {
        return ("200 OK", "text/html; charset=utf-8", PAGE.replace("@SHADER@", SHADER));
    }
    // A web page from elsewhere cannot send this header without being asked first, and is not.
    if request.token != token {
        return refuse;
    }
    let look = match (request.method.as_str(), request.path.as_str()) {
        ("GET", "/settings") => widget::look(),
        ("POST", "/settings") => {
            let change: Value = serde_json::from_slice(&request.body).unwrap_or_default();
            let look = widget::apply(&change);
            if change.get("open").is_some() || change.get("text").is_some() || change.get("captions").is_some() {
                widget::preview();
            }
            look
        }
        ("POST", "/preview") => {
            widget::preview();
            widget::look()
        }
        _ => return ("404 Not Found", "text/plain", "Not found".to_string()),
    };
    let mut body = look.json();
    body["limits"] = json!({"orb": [widget::ORB_RANGE.0, widget::ORB_RANGE.1], "text": [widget::TEXT_RANGE.0, widget::TEXT_RANGE.1]});
    body["colours"] = widget::TINTS.iter().map(|t| t.0).collect();
    ("200 OK", "application/json", body.to_string())
}

fn handle(mut stream: TcpStream, token: &str) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let Some(request) = read(&mut stream) else { return };
    let (status, kind, body) = answer(&request, token);
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\n\
         X-Frame-Options: DENY\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\n\
         Content-Security-Policy: default-src 'self' 'unsafe-inline'; frame-ancestors 'none'\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_this_page_with_its_token_gets_in() {
        let request = |path: &str, host: &str, token: &str| Request {
            method: "GET".into(),
            path: path.into(),
            host: host.into(),
            token: token.into(),
            body: Vec::new(),
        };
        let here = "127.0.0.1:8179";
        let page = answer(&request("/", here, ""), "secret");
        assert!(page.0 == "200 OK" && page.2.contains("//@ colour.frag") && !page.2.contains("@SHADER@"));
        assert_eq!(answer(&request("/settings", here, "secret"), "secret").0, "200 OK");
        assert_eq!(answer(&request("/settings", here, ""), "secret").0, "403 Forbidden");
        assert_eq!(answer(&request("/settings", here, "guess"), "secret").0, "403 Forbidden");
        assert_eq!(answer(&request("/", "evil.example:8179", ""), "secret").0, "403 Forbidden");
    }
}
