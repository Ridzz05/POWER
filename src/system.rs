//! Windows housekeeping: one Power at a time, no orphaned servers, start at logon.

use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::Duration,
};

#[cfg(windows)]
use std::{
    os::windows::io::AsRawHandle,
    ptr::{null, null_mut},
    sync::OnceLock,
};
#[cfg(windows)]
use windows_sys::Win32::Foundation::ERROR_FILE_NOT_FOUND;
#[cfg(windows)]
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};
#[cfg(windows)]
use windows_sys::Win32::System::Registry::{RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_ANY};
#[cfg(windows)]
use windows_sys::Win32::System::Threading::{GetCurrentProcess, SetPriorityClass, NORMAL_PRIORITY_CLASS};

use crate::{log, widget};

/// Held while Power runs; anyone connecting asks it to stop.
pub const PORT: u16 = 8177;
#[cfg(windows)]
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
#[cfg(windows)]
const APPROVED_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
#[cfg(windows)]
const RUN_NAME: &str = "Power";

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

#[cfg(windows)]
/// Text the way Windows takes it: UTF-16, ending in a zero.
pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

#[cfg(windows)]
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
    #[cfg(windows)]
    unsafe {
        SetPriorityClass(GetCurrentProcess(), NORMAL_PRIORITY_CLASS)
    };
    #[cfg(unix)]
    unix::end_on_signals();
    thread::spawn(move || {
        // Only the word itself: a bare connection, or a browser's request, is not an order.
        for mut caller in listener.incoming().flatten() {
            let mut word = [0; 4];
            let _ = caller.set_read_timeout(Some(Duration::from_secs(1)));
            if caller.read_exact(&mut word).is_ok() && &word == b"stop" {
                log!("asked to stop");
                widget::awake(false);
                thread::sleep(Duration::from_millis(900)); // time to sink
                #[cfg(unix)]
                unix::end_servers();
                std::process::exit(0);
            }
        }
    });
    Ok(())
}

pub fn stop() -> Result<(), String> {
    TcpStream::connect(("127.0.0.1", PORT)).and_then(|mut s| s.write_all(b"stop")).map_err(|_| "Power is not running".into())
}

#[cfg(windows)]
/// A headless console: no window, and the speech servers inherit it.
fn logon_line(exe: &Path) -> String {
    format!("conhost.exe --headless \"{}\" run --asleep", exe.display())
}

#[cfg(windows)]
/// Start hidden and asleep at logon, from a copy that a rebuild does not touch.
pub fn autostart(on: bool) -> Result<(), String> {
    if !on {
        return forget(RUN_KEY);
    }
    let local = std::env::var("LOCALAPPDATA").map_err(|_| "LOCALAPPDATA is not set")?;
    let exe = PathBuf::from(local).join(r"power\power.exe");
    let fail = |e: std::io::Error| format!("cannot install {}: {e} (is it running? power stop)", exe.display());
    let current = std::env::current_exe().map_err(fail)?;
    // The installed copy itself is what runs when this is asked for on the settings page.
    if !current.to_string_lossy().eq_ignore_ascii_case(&exe.to_string_lossy()) {
        std::fs::create_dir_all(exe.parent().ok_or("no folder")?).map_err(fail)?;
        std::fs::copy(&current, &exe).map_err(fail)?;
        // The voice's libraries are loaded from beside the program.
        for file in current.parent().ok_or("no folder")?.read_dir().map_err(fail)?.flatten() {
            if file.path().extension().is_some_and(|e| e == "dll") {
                std::fs::copy(file.path(), exe.with_file_name(file.file_name())).map_err(fail)?;
            }
        }
    }
    let line = wide(&logon_line(&exe));
    let (key, name) = (wide(RUN_KEY), wide(RUN_NAME));
    let status =
        unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), REG_SZ, line.as_ptr() as _, line.len() as u32 * 2) };
    if status != 0 {
        return Err(format!("the registry was not changed (error {status})"));
    }
    forget(APPROVED_KEY) // where Task Manager may have switched it off
}

#[cfg(windows)]
fn forget(key: &str) -> Result<(), String> {
    match unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide(RUN_NAME).as_ptr()) } {
        0 | ERROR_FILE_NOT_FOUND => Ok(()),
        status => Err(format!("the registry was not changed (error {status})")),
    }
}

#[cfg(windows)]
/// Whether Windows starts Power at logon. Task Manager's switch is another value, beside the first.
pub fn starts_at_logon() -> bool {
    let first_byte = |key: &str| unsafe {
        let (mut data, mut size) = ([0u8; 2048], 2048);
        let status = RegGetValueW(
            HKEY_CURRENT_USER,
            wide(key).as_ptr(),
            wide(RUN_NAME).as_ptr(),
            RRF_RT_ANY,
            null_mut(),
            data.as_mut_ptr() as _,
            &mut size,
        );
        (status == 0).then_some(data[0])
    };
    // An odd number there means switched off.
    first_byte(RUN_KEY).is_some() && first_byte(APPROVED_KEY).is_none_or(|state| state % 2 == 0)
}

/// What Windows does and this system does not yet: said, never passed off as done.
#[cfg(not(windows))]
pub fn unavailable() -> String {
    crate::lang::pick("That is not available on this system yet, sir.", "Itu belum bisa di sistem ini, Tuan.").into()
}

#[cfg(unix)]
mod unix;
#[cfg(unix)]
use unix::tie;

#[cfg(unix)]
pub fn autostart(_on: bool) -> Result<(), String> {
    Err(unavailable())
}

#[cfg(unix)]
pub fn starts_at_logon() -> bool {
    false
}
