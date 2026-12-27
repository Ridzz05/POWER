//! Windows housekeeping: one Power at a time, no orphaned servers, start at logon.

use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    os::windows::io::AsRawHandle,
    path::PathBuf,
    process::{Child, Command, Stdio},
    ptr::null,
    sync::OnceLock,
    thread,
    time::Duration,
};

use windows_sys::Win32::System::Threading::{GetCurrentProcess, SetPriorityClass, NORMAL_PRIORITY_CLASS};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};

use crate::{log, widget};

/// Held while Power runs; anyone connecting asks it to stop.
const PORT: u16 = 8177;
const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

/// Start a server that Power ends with itself.
pub fn start_server(command: &mut Command) -> Result<Child, String> {
    let child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("cannot start {}: {e}", command.get_program().display()))?;
    tie(&child);
    Ok(child)
}

/// Wait until a server that was just started answers on its port.
pub fn wait_for_port(name: &str, server: &mut Child, port: u16) -> Result<(), String> {
    for _ in 0..120 {
        thread::sleep(Duration::from_millis(500));
        if !matches!(server.try_wait(), Ok(None)) {
            return Err(format!("{name} stopped at once; is port {port} taken?"));
        }
        if TcpStream::connect(("127.0.0.1", port)).is_ok() {
            return Ok(());
        }
    }
    Err(format!("{name} did not come up within 60 s"))
}

/// Text the way Windows takes it: UTF-16, ending in a zero.
pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// Kill a server we started when Power goes, however it goes. Apps opened for the owner are not tied.
fn tie(child: &Child) {
    static JOB: OnceLock<usize> = OnceLock::new();
    unsafe {
        let job = *JOB.get_or_init(|| {
            let job = CreateJobObjectW(null(), null());
            let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            SetInformationJobObject(job, JobObjectExtendedLimitInformation, &limits as *const _ as _, size_of_val(&limits) as u32);
            job as usize
        });
        AssignProcessToJobObject(job as _, child.as_raw_handle() as _);
    }
}

/// Fails when another Power is listening. `power stop` ends this one.
pub fn only_one() -> Result<(), String> {
    let listener = TcpListener::bind(("127.0.0.1", PORT)).map_err(|_| "Power is already running; end it with: power stop")?;
    // Started by a low-priority program, Power and the servers it starts would inherit that, and the voice stutters.
    unsafe { SetPriorityClass(GetCurrentProcess(), NORMAL_PRIORITY_CLASS) };
    thread::spawn(move || {
        // Only the word itself: a bare connection, or a browser's request, is not an order.
        for mut caller in listener.incoming().flatten() {
            let mut word = [0; 4];
            let _ = caller.set_read_timeout(Some(Duration::from_secs(1)));
            if caller.read_exact(&mut word).is_ok() && &word == b"stop" {
                log!("asked to stop");
                widget::awake(false);
                thread::sleep(Duration::from_millis(900)); // time to sink
                std::process::exit(0);
            }
        }
    });
    Ok(())
}

pub fn stop() -> Result<(), String> {
    TcpStream::connect(("127.0.0.1", PORT)).and_then(|mut s| s.write_all(b"stop")).map_err(|_| "Power is not running".into())
}

/// Start hidden and asleep at logon, from a copy that a rebuild does not touch.
pub fn autostart(on: bool) -> Result<(), String> {
    let local = std::env::var("LOCALAPPDATA").map_err(|_| "LOCALAPPDATA is not set")?;
    let exe = PathBuf::from(local).join(r"power\power.exe");
    let mut reg = Command::new("reg");
    if on {
        let fail = |e: std::io::Error| format!("cannot install {}: {e} (is it running? power stop)", exe.display());
        std::fs::create_dir_all(exe.parent().ok_or("no folder")?).map_err(fail)?;
        let current = std::env::current_exe().map_err(fail)?;
        std::fs::copy(&current, &exe).map_err(fail)?;
        // The voice's libraries are loaded from beside the program.
        for file in current.parent().ok_or("no folder")?.read_dir().map_err(fail)?.flatten() {
            if file.path().extension().is_some_and(|e| e == "dll") {
                std::fs::copy(file.path(), exe.with_file_name(file.file_name())).map_err(fail)?;
            }
        }
        // A headless console: no window, and the speech servers inherit it.
        let line = format!("conhost.exe --headless \"{}\" run --asleep", exe.display());
        reg.args(["add", RUN_KEY, "/v", "Power", "/t", "REG_SZ", "/d", &line, "/f"]);
    } else {
        reg.args(["delete", RUN_KEY, "/v", "Power", "/f"]);
    }
    let done = reg.stdout(Stdio::null()).status().map_err(|e| e.to_string())?;
    done.success().then_some(()).ok_or("the registry was not changed".into())
}
