//! The speech servers must not outlive Power, or they keep their ports. Windows has job objects for that; here Power
//! keeps their numbers and ends them when it is stopped.
// shortcut: a Power that is killed outright (SIGKILL) leaves them running; start a watcher process if that happens.

use std::{
    process::Child,
    sync::atomic::{AtomicI32, Ordering},
};

/// Room for more servers than Power starts.
static SERVERS: [AtomicI32; 8] = [const { AtomicI32::new(0) }; 8];

pub fn tie(child: &Child) {
    let id = child.id() as i32;
    // A free place, or that of a server that is gone.
    let free = |place: &&AtomicI32| {
        let held = place.load(Ordering::SeqCst);
        held == 0 || unsafe { libc::kill(held, 0) } != 0
    };
    if let Some(place) = SERVERS.iter().find(free) {
        place.store(id, Ordering::SeqCst);
    }
}

pub fn end_servers() {
    for place in &SERVERS {
        let id = place.swap(0, Ordering::SeqCst);
        if id > 0 {
            unsafe { libc::kill(id, libc::SIGTERM) };
        }
    }
}

extern "C" fn leave(_signal: libc::c_int) {
    end_servers(); // only atomics and `kill`, which a signal handler may use
    unsafe { libc::_exit(0) };
}

pub fn end_on_signals() {
    for signal in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP] {
        unsafe { libc::signal(signal, leave as *const () as libc::sighandler_t) };
    }
}

#[cfg(test)]
mod tests {
    use std::process::Command;

    #[test]
    fn a_server_ends_with_power() {
        let mut server = crate::system::start_server(Command::new("sleep").arg("60")).unwrap();
        super::end_servers();
        assert!(!server.wait().unwrap().success());
    }
}
