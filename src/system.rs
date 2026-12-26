//! Windows housekeeping: one Dude at a time, no orphaned servers, start at logon.

use std::{
    io::Write,
    net::{TcpListener, TcpStream},
    os::windows::io::AsRawHandle,
    path::PathBuf,
    process::{Child, Command, Stdio},
    ptr::null,
    sync::OnceLock,
    thread,
    time::Duration,
};

use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};

use crate::{log, widget};

/// Held while Dude runs; anyone connecting asks it to stop.
const PORT: u16 = 8177;
const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

/// Kill a server we started when Dude goes, however it goes. Apps opened for the owner are not tied.
pub fn tie(child: &Child) {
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

/// Fails when another Dude is listening. `dude stop` ends this one.
pub fn only_one() -> Result<(), String> {
    let listener = TcpListener::bind(("127.0.0.1", PORT)).map_err(|_| "Dude is already running; end it with: dude stop")?;
    thread::spawn(move || {
        if listener.accept().is_ok() {
            log!("asked to stop");
            widget::awake(false);
            thread::sleep(Duration::from_millis(900)); // time to sink
            std::process::exit(0);
        }
    });
    Ok(())
}

pub fn stop() -> Result<(), String> {
    TcpStream::connect(("127.0.0.1", PORT))
        .and_then(|mut s| s.write_all(b"stop"))
        .map_err(|_| "Dude is not running".into())
}

/// Start hidden and asleep at logon, from a copy that a rebuild does not touch.
pub fn autostart(on: bool) -> Result<(), String> {
    let local = std::env::var("LOCALAPPDATA").map_err(|_| "LOCALAPPDATA is not set")?;
    let exe = PathBuf::from(local).join(r"dude\dude.exe");
    let mut reg = Command::new("reg");
    if on {
        let fail = |e: std::io::Error| format!("cannot install {}: {e} (is it running? dude stop)", exe.display());
        std::fs::create_dir_all(exe.parent().ok_or("no folder")?).map_err(fail)?;
        std::fs::copy(std::env::current_exe().map_err(fail)?, &exe).map_err(fail)?;
        // A headless console: no window, and the speech servers inherit it.
        let line = format!("conhost.exe --headless \"{}\" run --asleep", exe.display());
        reg.args(["add", RUN_KEY, "/v", "Dude", "/t", "REG_SZ", "/d", &line, "/f"]);
    } else {
        reg.args(["delete", RUN_KEY, "/v", "Dude", "/f"]);
    }
    let done = reg.stdout(Stdio::null()).status().map_err(|e| e.to_string())?;
    done.success().then_some(()).ok_or("the registry was not changed".into())
}
