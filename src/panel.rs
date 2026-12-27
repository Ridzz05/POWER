//! The settings page, on this PC only: http://127.0.0.1 with a token made at every start.
//! Nothing on it can read or change anything but how Power looks, its language, whether it starts at logon and the
//! phone's pairing code.

use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

use base64::Engine;
use serde_json::{json, Value};
use windows_sys::Win32::Security::Cryptography::{
    BCryptGenRandom, BCryptHash, BCRYPT_SHA1_ALG_HANDLE, BCRYPT_USE_SYSTEM_PREFERRED_RNG,
};

use crate::{lang, log, phone, system, widget};

const PORT: u16 = 8179;
const HOST: &str = "127.0.0.1:8179";
const PAGE: &str = include_str!("panel.html");
/// Goes into the page, so that it draws the same hologram as the desktop and the phone.
const SHADER: &str = include_str!("widget/shader/hologram.glsl");
const LONGEST_MESSAGE: usize = 1024;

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

fn missing() -> String {
    lang::pick("I have no settings page; is Power running?", "Halaman pengaturannya tidak ada, Tuan. Apakah Power sedang berjalan?").into()
}

/// Open the page of the running Power in the browser, with the phone's pairing code when `pair`.
pub fn open(pair: bool) -> Result<(), String> {
    let token = token_file().and_then(|f| std::fs::read_to_string(f).map_err(|e| e.to_string()));
    let token = token.map_err(|_| missing())?;
    if TcpStream::connect(("127.0.0.1", PORT)).is_err() {
        return Err(missing());
    }
    // After "#", so the token is never sent in a request line or a referrer.
    let target = format!("http://127.0.0.1:{PORT}/#{}{}", token.trim(), if pair { "-pair" } else { "" });
    let opened = crate::tools::run("open", &json!({ "target": target }), &mut |_| false);
    match opened.strip_prefix("Failed: ") {
        Some(why) => Err(why.to_string()),
        None => Ok(()),
    }
}

struct Request {
    path: String,
    host: String,
    origin: String,
    /// What a WebSocket is asked for with.
    key: String,
}

fn read(stream: &mut TcpStream) -> Option<Request> {
    let mut reader = BufReader::new(stream.take(8192));
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let path = line.strip_prefix("GET ")?.split_whitespace().next()?.to_string();
    let (mut host, mut origin, mut key) = (String::new(), String::new(), String::new());
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header).ok()? == 0 {
            return None;
        }
        let Some((name, value)) = header.trim_end().split_once(':') else { break };
        let value = value.trim().to_string();
        match name.to_ascii_lowercase().as_str() {
            "host" => host = value,
            "origin" => origin = value,
            "sec-websocket-key" => key = value,
            _ => {}
        }
    }
    Some(Request { path, host, origin, key })
}

fn language(look: widget::Look) -> &'static str {
    if look.indonesian() {
        "id"
    } else {
        "en"
    }
}

/// The pairing code as rows of dark (1) and light (0) squares. Power starts listening for the phone, if it did not yet.
fn pairing() -> Value {
    match phone::code() {
        Ok((_, picture)) => {
            phone::serve();
            let dark: Vec<u8> = picture.to_colors().iter().map(|c| c.select(b'1', b'0')).collect();
            json!({"pair": dark.chunks(picture.width()).map(String::from_utf8_lossy).collect::<Vec<_>>()})
        }
        Err(e) => {
            log!("error: no pairing code: {e}");
            json!({"pair": []})
        }
    }
}

/// The pages that are open now.
static PAGES: Mutex<Vec<Arc<Mutex<TcpStream>>>> = Mutex::new(Vec::new());

/// Close the settings page wherever it is open; false when it is not.
pub fn close() -> bool {
    let mut pages = PAGES.lock().unwrap();
    pages.retain(|page| page.lock().unwrap().write_all(&frame(0x81, br#"{"close":true}"#)).is_ok());
    !pages.is_empty()
}

/// Status, content type and body for a request.
fn answer(request: &Request) -> (&'static str, &'static str, String) {
    // Another name pointing at this PC (DNS rebinding) is turned away.
    if request.host != HOST {
        ("403 Forbidden", "text/plain", "Forbidden".into())
    } else if request.path == "/" {
        ("200 OK", "text/html; charset=utf-8", PAGE.replace("@SHADER@", SHADER).replace("@LANG@", language(widget::look())))
    } else {
        ("404 Not Found", "text/plain", "Not found".into())
    }
}

/// The WebSocket the page asks for, when it is this page that asks.
fn upgrade(request: &Request) -> Option<String> {
    let ours = request.host == HOST && request.path == "/link" && request.origin.strip_prefix("http://") == Some(HOST);
    let key = format!("{}258EAFA5-E914-47DA-95CA-C5AB0DC85B11", request.key);
    let mut hash = [0u8; 20];
    // SHA-1 because the protocol says so; it protects nothing here.
    let status = unsafe {
        BCryptHash(BCRYPT_SHA1_ALG_HANDLE, std::ptr::null(), 0, key.as_ptr(), key.len() as u32, hash.as_mut_ptr(), hash.len() as u32)
    };
    (ours && !request.key.is_empty() && status == 0).then(|| base64::engine::general_purpose::STANDARD.encode(hash))
}

/// The next message from the page; None when it is gone or sends something it never would.
fn receive(from: &mut impl Read) -> Option<Vec<u8>> {
    loop {
        let mut head = [0u8; 2];
        from.read_exact(&mut head).ok()?;
        let length = match head[1] & 0x7f {
            126 => {
                let mut long = [0u8; 2];
                from.read_exact(&mut long).ok()?;
                u16::from_be_bytes(long) as usize
            }
            short => short as usize,
        };
        if head[1] & 0x80 == 0 || length > LONGEST_MESSAGE {
            return None; // a browser always masks
        }
        let mut mask = [0u8; 4];
        from.read_exact(&mut mask).ok()?;
        let mut body = vec![0; length];
        from.read_exact(&mut body).ok()?;
        body.iter_mut().zip(mask.iter().cycle()).for_each(|(b, m)| *b ^= m);
        match head[0] {
            0x81 => return Some(body),
            0x89 | 0x8a => {} // ping and pong: browsers send none that need an answer
            _ => return None,
        }
    }
}

fn frame(kind: u8, body: &[u8]) -> Vec<u8> {
    let mut frame = vec![kind];
    match body.len() {
        short @ 0..126 => frame.push(short as u8),
        long => {
            frame.push(126);
            frame.extend((long as u16).to_be_bytes());
        }
    }
    frame.extend(body);
    frame
}

/// One connection for as long as the page is open. A new request for every change would wait, now and then for
/// more than a second, while the browser looks for a proxy.
fn talk(mut stream: TcpStream, token: &str) -> Option<()> {
    if receive(&mut stream)? != token.as_bytes() {
        let _ = stream.write_all(&frame(0x88, &1008u16.to_be_bytes()));
        return None;
    }
    stream.set_read_timeout(None).ok()?;
    let _ = stream.set_nodelay(true);
    let page = Arc::new(Mutex::new(stream.try_clone().ok()?));
    let news = page.clone();
    PAGES.lock().unwrap().push(page.clone());
    thread::spawn(move || {
        let mut seen = None;
        loop {
            // Changes made by voice, too. Without any it says the same again, and notices when the page is gone.
            let (look, now) = widget::look_after(seen, Duration::from_secs(25));
            seen = Some(now);
            let mut body = look.json();
            body["limits"] =
                json!({"orb": [widget::ORB_RANGE.0, widget::ORB_RANGE.1], "text": [widget::TEXT_RANGE.0, widget::TEXT_RANGE.1]});
            body["language"] = language(look).into();
            body["autostart"] = system::starts_at_logon().into();
            body["colours"] = widget::TINTS.iter().map(|t| t.0).collect();
            if news.lock().unwrap().write_all(&frame(0x81, body.to_string().as_bytes())).is_err() {
                return;
            }
        }
    });
    let _ = answer_page(&mut stream, &page);
    PAGES.lock().unwrap().retain(|open| !Arc::ptr_eq(open, &page));
    stream.shutdown(std::net::Shutdown::Both).ok()
}

fn answer_page(stream: &mut TcpStream, page: &Mutex<TcpStream>) -> Option<()> {
    while let Some(message) = receive(stream) {
        let change: Value = serde_json::from_slice(&message).unwrap_or_default();
        if change.get("pair").is_some() {
            page.lock().unwrap().write_all(&frame(0x81, pairing().to_string().as_bytes())).ok()?;
            continue;
        }
        if let Some(on) = change["autostart"].as_bool() {
            if let Err(e) = system::autostart(on) {
                log!("error: autostart: {e}");
            }
            widget::tell_page(); // how it is now, also when that failed
            continue;
        }
        widget::apply(&change);
        if ["open", "text", "captions", "preview"].iter().any(|key| change.get(key).is_some()) {
            widget::preview();
        }
    }
    None
}

fn handle(mut stream: TcpStream, token: &str) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let Some(request) = read(&mut stream) else { return };
    if let Some(accept) = upgrade(&request) {
        let hello = format!(
            "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n"
        );
        if stream.write_all(hello.as_bytes()).is_ok() {
            talk(stream, token);
        }
        return;
    }
    let (status, kind, body) = answer(&request);
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\n\
         X-Frame-Options: DENY\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\n\
         Content-Security-Policy: default-src 'self' 'unsafe-inline'; connect-src ws://{HOST}; frame-ancestors 'none'\r\n\
         Connection: close\r\n\r\n{body}",
        body.len()
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_this_page_gets_in() {
        let request = |path: &str, host: &str, origin: &str| Request {
            path: path.into(),
            host: host.into(),
            origin: origin.into(),
            key: "dGhlIHNhbXBsZSBub25jZQ==".into(),
        };
        let page = answer(&request("/", HOST, ""));
        assert!(page.0 == "200 OK" && page.2.contains("//@ colour.frag") && !page.2.contains("@SHADER@") && !page.2.contains("@LANG@"));
        assert_eq!(answer(&request("/", "evil.example:8179", "")).0, "403 Forbidden");
        // The example from RFC 6455.
        assert_eq!(upgrade(&request("/link", HOST, "http://127.0.0.1:8179")).unwrap(), "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=");
        assert!(upgrade(&request("/link", HOST, "https://evil.example")).is_none());
        assert!(upgrade(&request("/link", "evil.example:8179", "http://127.0.0.1:8179")).is_none());
    }

    #[test]
    fn the_token_comes_first() {
        let masked = |text: &str| {
            let mut frame = vec![0x81, 0x80 | text.len() as u8, 1, 2, 3, 4];
            frame.extend(text.bytes().zip([1, 2, 3, 4].into_iter().cycle()).map(|(b, m)| b ^ m));
            frame
        };
        assert_eq!(receive(&mut &masked("hello")[..]).unwrap(), b"hello");
        assert!(receive(&mut &[0x81, 5, b'h', b'e', b'l', b'l', b'o'][..]).is_none(), "not masked");
        assert!(receive(&mut &[0x81, 0xff, 0, 0, 0, 0, 0, 0, 0, 1][..]).is_none(), "too long");
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = listener.local_addr().unwrap();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                talk(stream, "secret");
            }
        });
        let first = |token: &str| {
            let mut page = TcpStream::connect(at).unwrap();
            page.write_all(&masked(token)).unwrap();
            let mut kind = [0u8; 1];
            page.read_exact(&mut kind).unwrap();
            kind[0]
        };
        assert_eq!((first("guess"), first("secret")), (0x88, 0x81));
    }
}
