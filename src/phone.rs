//! The phone as Power's microphone and speaker, over the network. Off until `power phone pair`.
//!
//! TLS with a certificate made on this PC, which the phone pins by its fingerprint, and a 256-bit token:
//! both travel in the pairing code. Frames are [kind: u8][length: u32 BE][body].

use std::{
    io::{Read, Write},
    net::{IpAddr, TcpListener, TcpStream, UdpSocket},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc::{channel, sync_channel, Receiver, Sender, SyncSender, TryRecvError},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};

use rustls::{
    pki_types::{CertificateDer, PrivateKeyDer},
    ServerConfig, ServerConnection, StreamOwned,
};
use windows_sys::Win32::Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG};

use crate::log;

pub const PORT: u16 = 8176;

// From the phone.
const AUTH: u8 = 1;
const AUDIO: u8 = 2; // PCM16 little-endian, mono, 16 kHz
const SPEAKER: u8 = 3; // [1]: play Power's voice on the phone
const MIC: u8 = 4; // [1]: hear through the phone
const PING: u8 = 5;
// To the phone.
const OK: u8 = 1;
const VOICE: u8 = 2; // [rate: u32 BE][PCM16]
const FLUSH: u8 = 3;
const HEARD: u8 = 4;
const SAID: u8 = 5;
const STATE: u8 = 6;
const TINT: u8 = 7; // [red, green, blue]
const LANGUAGE: u8 = 8; // "id" or "en", for what the app writes

const LONGEST: usize = 64 * 1024;
/// A phone that says nothing for this long is gone; it pings every 3 s.
const QUIET: Duration = Duration::from_secs(10);
/// Frames waiting for a phone that does not take them.
const BACKLOG: usize = 256;
/// Unfinished handshakes at once.
const STRANGERS: usize = 4;

/// What is on its way to the connected phone.
static OUT: Mutex<Option<SyncSender<Vec<u8>>>> = Mutex::new(None);
/// The phone's microphone, until the ears take it.
static HEARING: Mutex<Option<Receiver<Vec<f32>>>> = Mutex::new(None);
static SPEAKING_THERE: AtomicBool = AtomicBool::new(false);
/// The phone's microphone was switched off and on again.
static UNMUTED: AtomicBool = AtomicBool::new(false);
/// The address of the connected phone. Another one waits until it is gone.
static HOLDER: Mutex<Option<IpAddr>> = Mutex::new(None);
/// A waiting phone has been logged: it tries again every 3 s.
static SAID_WAITING: AtomicBool = AtomicBool::new(false);
const IN_USE: &str = "another phone is connected";
/// The newest connection; older ones end.
static NEWEST: AtomicUsize = AtomicUsize::new(0);
static PENDING: AtomicUsize = AtomicUsize::new(0);
static LISTENING: AtomicBool = AtomicBool::new(false);

struct Pairing {
    cert: Vec<u8>,
    key: Vec<u8>,
    token: Vec<u8>,
}

fn folder() -> Result<PathBuf, String> {
    let local = std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA is not set")?;
    Ok(Path::new(&local).join(r"power\phone"))
}

pub fn is_paired() -> bool {
    folder().is_ok_and(|folder| load(&folder).is_some())
}

fn load(folder: &Path) -> Option<Pairing> {
    let read = |name| std::fs::read(folder.join(name)).ok();
    let pairing = Pairing { cert: read("cert.der")?, key: read("key.der")?, token: read("token")? };
    (pairing.token.len() == 32).then_some(pairing)
}

fn create(folder: &Path) -> Result<Pairing, String> {
    let fail = |e: std::io::Error| format!("cannot save the pairing: {e}");
    let made = rcgen::generate_simple_self_signed(vec!["power".to_string()]).map_err(|e| e.to_string())?;
    let mut token = vec![0u8; 32];
    let status = unsafe { BCryptGenRandom(std::ptr::null_mut(), token.as_mut_ptr(), 32, BCRYPT_USE_SYSTEM_PREFERRED_RNG) };
    if status != 0 {
        return Err("no random numbers".into());
    }
    let pairing = Pairing { cert: made.cert.der().to_vec(), key: made.signing_key.serialize_der(), token };
    std::fs::create_dir_all(folder).map_err(fail)?;
    std::fs::write(folder.join("cert.der"), &pairing.cert).map_err(fail)?;
    std::fs::write(folder.join("key.der"), &pairing.key).map_err(fail)?;
    std::fs::write(folder.join("token"), &pairing.token).map_err(fail)?;
    Ok(pairing)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// This PC's addresses a phone can use: the home network's, then any VPN's such as Tailscale (100.64/10).
fn addresses() -> Vec<String> {
    let mut found = Vec::new();
    // Nothing is sent: this only asks which address would be used to leave the PC.
    if let Ok(socket) = UdpSocket::bind("0.0.0.0:0") {
        if socket.connect("192.0.2.1:9").is_ok() {
            found.extend(socket.local_addr().ok().map(|a| a.ip().to_string()));
        }
    }
    let networks = sysinfo::Networks::new_with_refreshed_list();
    for (_, network) in networks.iter().flat_map(|n| n.iter()) {
        for address in network.ip_networks() {
            if let IpAddr::V4(ip) = address.addr {
                let [first, second, ..] = ip.octets();
                if first == 100 && (64..128).contains(&second) && !found.contains(&ip.to_string()) {
                    found.push(ip.to_string());
                }
            }
        }
    }
    found
}

/// The code the phone scans, made the first time, also as a picture.
pub fn code() -> Result<(String, qrcode::QrCode), String> {
    let folder = folder()?;
    let pairing = match load(&folder) {
        Some(pairing) => pairing,
        None => create(&folder)?,
    };
    let fingerprint = ring::digest::digest(&ring::digest::SHA256, &pairing.cert);
    let hosts = addresses();
    if hosts.is_empty() {
        return Err("this PC has no network address".into());
    }
    let code = format!("power://pair?h={}&p={PORT}&f={}&t={}", hosts.join(","), hex(fingerprint.as_ref()), hex(&pairing.token));
    let picture = qrcode::QrCode::new(&code).map_err(|e| e.to_string())?;
    Ok((code, picture))
}

/// `power phone pair`: show the code in the terminal.
pub fn pair() -> Result<(), String> {
    let (code, picture) = code()?;
    use qrcode::render::unicode::Dense1x2;
    println!("{}", picture.render::<Dense1x2>().dark_color(Dense1x2::Light).light_color(Dense1x2::Dark).build());
    println!("Scan this with the Power app, or paste:\n{code}\n");
    println!("Anyone with this code can talk to your PC: do not share it. `power phone off` withdraws it.");
    println!("If Power is running, restart it: power stop, then power run. Allow it in the Windows firewall.");
    Ok(())
}

/// `power phone off`: forget the pairing; no phone can connect until the next `pair`.
pub fn off() -> Result<(), String> {
    let folder = folder()?;
    match std::fs::remove_dir_all(&folder) {
        Ok(()) => println!("The phone link is off. A phone connected now stays until: power stop"),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => println!("The phone link was already off."),
        Err(e) => return Err(format!("cannot remove {}: {e}", folder.display())),
    }
    Ok(())
}

/// Listen for the phone, if one was ever paired.
pub fn serve() {
    let Ok(folder) = folder() else { return };
    if load(&folder).is_none() {
        return;
    }
    if LISTENING.swap(true, Ordering::SeqCst) {
        return;
    }
    match TcpListener::bind(("0.0.0.0", PORT)) {
        Ok(listener) => {
            log!("waiting for the phone on port {PORT}");
            thread::spawn(move || listen(listener, folder));
        }
        Err(e) => {
            LISTENING.store(false, Ordering::SeqCst);
            log!("error: no phone link: {e}");
        }
    }
}

fn listen(listener: TcpListener, folder: PathBuf) {
    for socket in listener.incoming().flatten() {
        // Read each time, so `power phone off` refuses new connections at once.
        let Some(pairing) = load(&folder) else { continue };
        if PENDING.fetch_add(1, Ordering::SeqCst) >= STRANGERS {
            PENDING.fetch_sub(1, Ordering::SeqCst);
            continue;
        }
        thread::spawn(move || {
            let greeted = greet(socket, pairing);
            PENDING.fetch_sub(1, Ordering::SeqCst);
            match greeted {
                Ok(stream) => talk(stream),
                Err(e) if e == IN_USE && SAID_WAITING.swap(true, Ordering::SeqCst) => {}
                Err(e) => log!("a phone was turned away: {e}"),
            }
        });
    }
}

type Stream = StreamOwned<ServerConnection, TcpStream>;

/// The TLS handshake, then the token; nothing else is read from a stranger.
// `ring`: the alternative, aws-lc, needs CMake and NASM to build.
#[allow(deprecated)]
fn greet(socket: TcpStream, pairing: Pairing) -> Result<Stream, String> {
    let text = |e: std::io::Error| e.to_string();
    socket.set_read_timeout(Some(Duration::from_secs(5))).map_err(text)?;
    socket.set_write_timeout(Some(Duration::from_secs(5))).map_err(text)?;
    socket.set_nodelay(true).map_err(text)?;
    let key = PrivateKeyDer::try_from(pairing.key).map_err(|e| e.to_string())?;
    let config = ServerConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .with_safe_default_protocol_versions()
        .and_then(|c| c.with_no_client_auth().with_single_cert(vec![CertificateDer::from(pairing.cert)], key))
        .map_err(|e| e.to_string())?;
    let connection = ServerConnection::new(Arc::new(config)).map_err(|e| e.to_string())?;
    let mut stream = StreamOwned::new(connection, socket);
    let mut head = [0u8; 5];
    stream.read_exact(&mut head).map_err(text)?;
    if head != [AUTH, 0, 0, 0, 32] {
        return Err("not a Power phone".into());
    }
    let mut token = [0u8; 32];
    stream.read_exact(&mut token).map_err(text)?;
    // Every byte is compared, so the time taken tells nothing.
    if token.iter().zip(&pairing.token).fold(0, |wrong, (a, b)| wrong | (a ^ b)) != 0 {
        return Err("wrong token; pair the phone again".into());
    }
    // Two phones with the same code took the link from each other every few seconds.
    let from = stream.sock.peer_addr().map_err(text)?.ip();
    if !may_link(*HOLDER.lock().unwrap(), from) {
        return Err(IN_USE.into());
    }
    stream.write_all(&frame(OK, &[])).and_then(|()| stream.flush()).map_err(text)?;
    Ok(stream)
}

/// A free link, or the same phone come back, as after a restart of the app.
fn may_link(holder: Option<IpAddr>, from: IpAddr) -> bool {
    holder.is_none_or(|held| held == from)
}

fn talk(mut stream: Stream) {
    let me = NEWEST.fetch_add(1, Ordering::SeqCst) + 1;
    let (send, out) = sync_channel(BACKLOG);
    *OUT.lock().unwrap() = Some(send);
    *HOLDER.lock().unwrap() = stream.sock.peer_addr().ok().map(|a| a.ip());
    SAID_WAITING.store(false, Ordering::SeqCst);
    SPEAKING_THERE.store(false, Ordering::Relaxed);
    log!("phone connected");
    tint(crate::widget::orb_colour()); // the app wears the same colour
    language(crate::widget::look().indonesian());
    let why = exchange(&mut stream, &out, me);
    // A newer phone has taken over the globals; leave them to it.
    if NEWEST.load(Ordering::SeqCst) == me {
        *OUT.lock().unwrap() = None;
        *HOLDER.lock().unwrap() = None;
        SPEAKING_THERE.store(false, Ordering::Relaxed);
    }
    log!("phone disconnected: {why}");
}

fn exchange(stream: &mut Stream, out: &Receiver<Vec<u8>>, me: usize) -> String {
    if let Err(e) = stream.sock.set_read_timeout(Some(Duration::from_millis(20))) {
        return e.to_string();
    }
    let mut input = Vec::new();
    let mut buffer = [0u8; 8192];
    let mut mic: Option<Sender<Vec<f32>>> = None;
    let mut muted = false;
    let mut last = Instant::now();
    loop {
        match stream.read(&mut buffer) {
            Ok(0) => return "it hung up".into(),
            Ok(n) => {
                input.extend_from_slice(&buffer[..n]);
                last = Instant::now();
            }
            Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
            Err(e) => return e.to_string(),
        }
        loop {
            match take_frame(&mut input) {
                Ok(Some((kind, body))) => match kind {
                    AUDIO => {
                        if let Some(mic) = &mic {
                            let samples = body.as_chunks::<2>().0.iter().map(|p| i16::from_le_bytes(*p) as f32 / 32768.0);
                            let _ = mic.send(samples.collect());
                        }
                    }
                    MIC if body.first() == Some(&1) => {
                        let (send, receive) = channel();
                        mic = Some(send);
                        *HEARING.lock().unwrap() = Some(receive);
                        // Not when it merely connects: only after it was off.
                        if std::mem::take(&mut muted) {
                            UNMUTED.store(true, Ordering::Relaxed);
                        }
                    }
                    // Dropping the sender gives the ears the PC's microphone back.
                    MIC => (mic, muted) = (None, true),
                    SPEAKER => SPEAKING_THERE.store(body.first() == Some(&1), Ordering::Relaxed),
                    // Answered, so the phone knows this PC is still there.
                    PING => {
                        if let Err(e) = stream.write_all(&frame(OK, &[])) {
                            return e.to_string();
                        }
                    }
                    _ => return format!("unknown message {kind}"),
                },
                Ok(None) => break,
                Err(e) => return e,
            }
        }
        loop {
            match out.try_recv() {
                Ok(bytes) => {
                    if let Err(e) = stream.write_all(&bytes) {
                        return e.to_string();
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return "another phone connected".into(),
            }
        }
        if let Err(e) = stream.flush() {
            return e.to_string();
        }
        if NEWEST.load(Ordering::SeqCst) != me {
            return "another phone connected".into();
        }
        // A muted phone only pings, which a phone in the background may do late; nothing is waiting on its microphone.
        if last.elapsed() > if mic.is_some() { QUIET } else { QUIET * 3 } {
            return "it went quiet".into();
        }
    }
}

fn frame(kind: u8, body: &[u8]) -> Vec<u8> {
    let mut frame = Vec::with_capacity(body.len() + 5);
    frame.push(kind);
    frame.extend((body.len() as u32).to_be_bytes());
    frame.extend_from_slice(body);
    frame
}

/// The next whole frame at the front of `input`, if it has all arrived.
fn take_frame(input: &mut Vec<u8>) -> Result<Option<(u8, Vec<u8>)>, String> {
    if input.len() < 5 {
        return Ok(None);
    }
    let length = u32::from_be_bytes([input[1], input[2], input[3], input[4]]) as usize;
    if length > LONGEST {
        return Err("a message too long".into());
    }
    if input.len() < 5 + length {
        return Ok(None);
    }
    let kind = input[0];
    let body = input[5..5 + length].to_vec();
    input.drain(..5 + length);
    Ok(Some((kind, body)))
}

fn send(kind: u8, body: &[u8]) {
    if let Some(out) = OUT.lock().unwrap().as_ref() {
        // A phone too slow to keep up loses frames rather than stalling Power.
        let _ = out.try_send(frame(kind, body));
    }
}

/// The phone's microphone, once, when it has just been switched on.
pub fn new_mic() -> Option<Receiver<Vec<f32>>> {
    HEARING.lock().unwrap().take()
}

/// Has the phone's microphone been switched back on since the last look?
pub fn unmuted() -> bool {
    UNMUTED.swap(false, Ordering::Relaxed)
}

/// Is Power's voice to be played on the phone?
pub fn speaker() -> bool {
    SPEAKING_THERE.load(Ordering::Relaxed)
}

pub fn voice(samples: &[f32], rate: u32) {
    for part in samples.chunks(16_000) {
        let mut body = rate.to_be_bytes().to_vec();
        body.extend(part.iter().flat_map(|s| ((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()));
        send(VOICE, &body);
    }
}

/// Stop playing what was sent: Power was cut off.
pub fn flush() {
    send(FLUSH, &[]);
}

pub fn heard(text: &str) {
    send(HEARD, text.as_bytes());
}

pub fn said(text: &str) {
    send(SAID, text.as_bytes());
}

pub fn tint(colour: [u8; 3]) {
    send(TINT, &colour);
}

pub fn language(indonesian: bool) {
    send(LANGUAGE, if indonesian { b"id" } else { b"en" });
}

pub fn state(state: u8) {
    send(STATE, &[state]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustls::{pki_types::ServerName, ClientConfig, ClientConnection, RootCertStore};

    #[allow(deprecated)]
    fn client(port: u16, cert: &[u8], token: &[u8]) -> StreamOwned<ClientConnection, TcpStream> {
        let mut roots = RootCertStore::empty();
        roots.add(CertificateDer::from(cert.to_vec())).unwrap();
        let config = ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_root_certificates(roots)
            .with_no_client_auth();
        let connection = ClientConnection::new(Arc::new(config), ServerName::try_from("power").unwrap()).unwrap();
        let socket = TcpStream::connect(("127.0.0.1", port)).unwrap();
        socket.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let mut stream = StreamOwned::new(connection, socket);
        stream.write_all(&frame(AUTH, token)).unwrap();
        stream
    }

    fn read(stream: &mut StreamOwned<ClientConnection, TcpStream>) -> std::io::Result<(u8, Vec<u8>)> {
        let mut head = [0u8; 5];
        stream.read_exact(&mut head)?;
        let mut body = vec![0; u32::from_be_bytes([head[1], head[2], head[3], head[4]]) as usize];
        stream.read_exact(&mut body)?;
        Ok((head[0], body))
    }

    #[test]
    fn only_the_paired_phone_gets_in_and_is_heard() {
        let folder = std::env::temp_dir().join(format!("power-phone-test-{}", std::process::id()));
        let pairing = create(&folder).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let kept = folder.clone();
        thread::spawn(move || listen(listener, kept));

        assert!(read(&mut client(port, &pairing.cert, &[0; 32])).is_err(), "a wrong token got in");

        let mut phone = client(port, &pairing.cert, &pairing.token);
        assert_eq!(read(&mut phone).unwrap().0, OK);
        // Tests running beside this one also say things to "the phone"; those are passed over.
        let expect = |phone: &mut _, kind, body: &[u8]| while read(phone).unwrap() != (kind, body.to_vec()) {};
        while read(&mut phone).unwrap().0 != TINT {}
        expect(&mut phone, LANGUAGE, b"en");
        language(true);
        expect(&mut phone, LANGUAGE, b"id");
        phone.write_all(&frame(MIC, &[1])).unwrap();
        phone.write_all(&frame(AUDIO, &16_384i16.to_le_bytes())).unwrap();
        phone.write_all(&frame(SPEAKER, &[1])).unwrap();
        let mic = loop {
            if let Some(mic) = new_mic() {
                break mic;
            }
            thread::sleep(Duration::from_millis(10));
        };
        assert_eq!(mic.recv_timeout(Duration::from_secs(5)).unwrap(), [0.5]);
        while !speaker() {
            thread::sleep(Duration::from_millis(10));
        }
        phone.write_all(&frame(PING, &[])).unwrap();
        while read(&mut phone).unwrap().0 != OK {}
        said("Yes, sir?");
        expect(&mut phone, SAID, b"Yes, sir?");
        phone.write_all(&frame(MIC, &[0])).unwrap();
        assert!(mic.recv_timeout(Duration::from_secs(5)).is_err_and(|e| e == std::sync::mpsc::RecvTimeoutError::Disconnected));
        assert!(!unmuted(), "connecting is not unmuting");
        phone.write_all(&frame(MIC, &[1])).unwrap();
        while !unmuted() {
            thread::sleep(Duration::from_millis(10));
        }
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_second_phone_waits_for_the_first() {
        let (tab, other) = (IpAddr::from([10, 0, 0, 2]), IpAddr::from([10, 0, 0, 3]));
        assert!(may_link(None, tab) && may_link(Some(tab), tab));
        assert!(!may_link(Some(tab), other));
    }

    #[test]
    fn frames_arrive_in_pieces_and_cannot_be_huge() {
        let whole = frame(PING, b"abc");
        let mut input = whole[..6].to_vec();
        assert_eq!(take_frame(&mut input), Ok(None));
        input.extend_from_slice(&whole[6..]);
        assert_eq!(take_frame(&mut input), Ok(Some((PING, b"abc".to_vec()))));
        assert!(take_frame(&mut vec![AUDIO, 255, 255, 255, 255]).is_err());
    }
}
