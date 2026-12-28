//! Makes sure that the game ends on Linux with Wayland.
//!
//! Godot 4.8 has a thread that listens to the desktop. When the game ends, it is told so by a message. Sometimes the main
//! thread reads that message first. Then both wait for each other for ever: the window is gone, but the game stays in memory,
//! and does not start again if it should. See <https://github.com/godotengine/godot/issues/123059>. Once Godot has
//! corrected this, this file can go.

use std::ffi::{OsStr, OsString};
use std::fs;
use std::net::Shutdown;
use std::os::fd::BorrowedFd;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::thread;
use std::time::Duration;

/// How often to look at the main thread, and how many times in a row it must have done nothing.
const LOOK: Duration = Duration::from_millis(500);
const IDLE: u32 = 6;

/// Call it when the game ends, before the engine closes the window.
pub fn watch() {
    let desktop = std::env::var_os("WAYLAND_DISPLAY").unwrap_or_else(|| OsString::from("wayland-0"));
    thread::spawn(move || {
        let mut before = worked();
        let mut idle = 0;
        while idle < IDLE {
            thread::sleep(LOOK);
            let now = worked();
            idle = if now == before { idle + 1 } else { 0 };
            before = now;
        }
        stop_listening(&desktop);
    });
}

/// How long the main thread has worked so far, in units of the system.
fn worked() -> Option<u64> {
    let stat = fs::read_to_string(format!("/proc/self/task/{}/stat", std::process::id())).ok()?;
    // What comes before the last bracket is the name of the program.
    let mut times = stat.rsplit_once(')')?.1.split_whitespace().skip(11);
    let mut next = || times.next()?.parse::<u64>().ok();
    Some(next()? + next()?)
}

/// Closes the lines to a desktop of this name, which wakes whoever waits for its messages.
fn stop_listening(desktop: &OsStr) {
    // It may be given with its folder.
    let name = Path::new(desktop).file_name();
    let Ok(open) = fs::read_dir("/proc/self/fd") else { return };
    let numbers: Vec<i32> =
        open.flatten().filter_map(|file| file.file_name().to_str()?.parse().ok()).collect();
    for number in numbers {
        // SAFETY: it is only copied, which fails if somebody has closed it meanwhile. If it is another file by now, the check
        // below tells.
        let Ok(copy) = unsafe { BorrowedFd::borrow_raw(number) }.try_clone_to_owned() else { continue };
        let line = UnixStream::from(copy);
        let is_desktop =
            line.peer_addr().is_ok_and(|to| to.as_pathname().is_some_and(|path| path.file_name() == name));
        if is_desktop {
            // Nothing to do if it is closed already.
            let _ = line.shutdown(Shutdown::Both);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    use std::os::unix::net::UnixListener;

    #[test]
    fn whoever_listens_to_the_desktop_wakes_up() {
        let folder = std::env::temp_dir().join(format!("picsim-leaving-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let ways = ["wayland-of-a-test", "something-else"]
            .map(|name| UnixListener::bind(folder.join(name)).unwrap());
        let [mut desktop, mut other] = ways
            .each_ref()
            .map(|way| UnixStream::connect(way.local_addr().unwrap().as_pathname().unwrap()).unwrap());
        other.set_read_timeout(Some(Duration::from_millis(200))).unwrap();
        let listens = thread::spawn(move || desktop.read(&mut [0; 8]).unwrap());
        stop_listening(OsStr::new("wayland-of-a-test"));
        assert_eq!(listens.join().unwrap(), 0);
        assert!(other.read(&mut [0; 8]).is_err(), "other lines must stay open");
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn the_work_of_the_main_thread_is_known() {
        assert!(worked().is_some());
    }
}
