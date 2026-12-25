//! Programs on the in-game phone have their windows hidden everywhere else
//! (Classic's `larp-hle` `phone_exe.rs`, Native's `darner-pc` `phone/exe.rs`). The game notes them in
//! `apps/hidden-windows.txt`. Once it is gone, whatever way it went, the
//! windows opened for the phone are closed, and the user's own are given back.

use std::{fs, path::Path, sync::Mutex, time::Duration};

/// A window as it was before it was hidden.
#[derive(Clone, Debug, PartialEq)]
struct Hidden {
    window: isize,
    pid: u32,
    style: isize,
    /// Opened for the phone.
    own: bool,
    key: u32,
    alpha: u8,
    flags: u32,
    /// How it was shown (0: not known), and its place.
    show: u32,
    place: [i32; 4],
}

fn parse(text: &str) -> Vec<Hidden> {
    fn next<T: std::str::FromStr>(words: &mut std::str::SplitWhitespace) -> Option<T> {
        words.next()?.parse().ok()
    }
    fn line(line: &str) -> Option<Hidden> {
        let w = &mut line.split_whitespace();
        Some(Hidden {
            window: next(w)?,
            pid: next(w)?,
            style: next(w)?,
            own: next::<u8>(w)? != 0,
            key: next(w)?,
            alpha: next(w)?,
            flags: next(w)?,
            show: next(w)?,
            place: [next(w)?, next(w)?, next(w)?, next(w)?],
        })
    }
    text.lines().filter_map(line).collect()
}

/// Waits for the game to end, then sees to the windows.
pub(super) fn after(root: std::path::PathBuf, pid: u32) {
    std::thread::spawn(move || {
        if system::wait(pid) {
            give_back(&root);
        }
    });
}

/// Sees to the windows the last game left. Not while one runs. Returns when
/// done, also where another thread does it.
pub(super) fn give_back(root: &Path) {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let file = root.join("apps").join("hidden-windows.txt");
    let Ok(text) = fs::read_to_string(&file) else { return };
    let mut asked = Vec::new();
    for w in parse(&text).iter().filter(|w| system::hidden(w)) {
        if w.own && system::closes(w) {
            asked.push(w.clone());
        } else {
            system::show(w);
        }
    }
    // One that asks something first (unsaved work) has to be seen for that.
    for _ in 0..30 {
        asked.retain(system::hidden);
        if asked.is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    asked.iter().for_each(system::show);
    let _ = fs::remove_file(file);
}

#[cfg(not(windows))]
mod system {
    use super::Hidden;
    pub(super) fn wait(_: u32) -> bool {
        false
    }
    pub(super) fn hidden(_: &Hidden) -> bool {
        false
    }
    pub(super) fn closes(_: &Hidden) -> bool {
        false
    }
    pub(super) fn show(_: &Hidden) {}
}

#[cfg(windows)]
mod system {
    use super::Hidden;
    use std::ffi::c_void;

    type Handle = *mut c_void;

    #[repr(C)]
    #[derive(Default)]
    struct Placement {
        length: u32,
        flags: u32,
        show: u32,
        min: [i32; 2],
        max: [i32; 2],
        normal: [i32; 4],
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetWindowThreadProcessId(window: Handle, pid: *mut u32) -> u32;
        fn GetWindowLongPtrW(window: Handle, index: i32) -> isize;
        fn SetWindowLongPtrW(window: Handle, index: i32, value: isize) -> isize;
        fn SetLayeredWindowAttributes(window: Handle, key: u32, alpha: u8, flags: u32) -> i32;
        fn SetWindowPos(window: Handle, after: isize, x: i32, y: i32, w: i32, h: i32, flags: u32) -> i32;
        fn SetWindowPlacement(window: Handle, place: *const Placement) -> i32;
        fn ShowWindow(window: Handle, how: i32) -> i32;
        fn IsWindowVisible(window: Handle) -> i32;
        fn GetWindow(window: Handle, which: u32) -> Handle;
        fn SetThreadDpiAwarenessContext(context: isize) -> isize;
        fn PostMessageW(window: Handle, message: u32, w: usize, l: isize) -> i32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> Handle;
        fn WaitForSingleObject(object: Handle, ms: u32) -> u32;
        fn CloseHandle(object: Handle) -> i32;
    }

    const STYLE: i32 = -20;
    const TOOL: isize = 0x80;
    const TOPMOST: isize = 0x8;

    fn handle(w: &Hidden) -> Handle {
        w.window as Handle
    }

    /// Waits for the process to end.
    pub(super) fn wait(pid: u32) -> bool {
        // SAFETY: a handle of our own.
        unsafe {
            let process = OpenProcess(0x0010_0000, 0, pid);
            if process.is_null() {
                return false;
            }
            let ended = WaitForSingleObject(process, u32::MAX) == 0;
            CloseHandle(process);
            ended
        }
    }

    /// Whether it still is that window, and still as the phone left it.
    pub(super) fn hidden(w: &Hidden) -> bool {
        let mut pid = 0;
        // SAFETY: any window value may be asked about.
        unsafe {
            GetWindowThreadProcessId(handle(w), &mut pid) != 0
                && pid == w.pid
                && (GetWindowLongPtrW(handle(w), STYLE) & TOOL != 0 || w.style & TOOL != 0)
        }
    }

    /// Asks a window to close. Not those that go with another, or that the
    /// program keeps to itself.
    pub(super) fn closes(w: &Hidden) -> bool {
        const OWNER: u32 = 4;
        const CLOSE: u32 = 0x10;
        // SAFETY: calls on a window that may go at any time: they fail then.
        unsafe {
            IsWindowVisible(handle(w)) != 0
                && w.style & TOOL == 0
                && GetWindow(handle(w), OWNER).is_null()
                && PostMessageW(handle(w), CLOSE, 0, 0) != 0
        }
    }

    pub(super) fn show(w: &Hidden) {
        const HIDE: i32 = 0;
        const NORMAL: u32 = 1;
        const MINIMIZED: u32 = 2;
        const NORMAL_QUIET: u32 = 4;
        const MINIMIZED_QUIET: u32 = 7;
        const NOT_TOPMOST: isize = -2;
        // Places are in real pixels, as the game noted them.
        const PER_MONITOR_V2: isize = -4;
        // No size, no move, no activation.
        const STAY: u32 = 0x13;
        let h = handle(w);
        // SAFETY: calls on a window that may go at any time: they fail then.
        unsafe {
            let before = SetThreadDpiAwarenessContext(PER_MONITOR_V2);
            let seen = IsWindowVisible(h) != 0;
            // Shown anew, it gets its place in the taskbar again.
            if seen {
                ShowWindow(h, HIDE);
            }
            SetLayeredWindowAttributes(h, w.key, w.alpha, w.flags);
            SetWindowLongPtrW(h, STYLE, w.style);
            if w.style & TOPMOST == 0 {
                SetWindowPos(h, NOT_TOPMOST, 0, 0, 0, 0, STAY);
            }
            if w.show != 0 {
                let show = match w.show {
                    NORMAL => NORMAL_QUIET,
                    MINIMIZED => MINIMIZED_QUIET,
                    other => other,
                };
                let length = size_of::<Placement>() as u32;
                SetWindowPlacement(h, &Placement { length, show, normal: w.place, ..Default::default() });
            } else if seen {
                ShowWindow(h, NORMAL_QUIET as i32);
            }
            if before != 0 {
                SetThreadDpiAwarenessContext(before);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_games_notes_are_read() {
        // As `save` in larp-hle's phone_exe.rs writes them.
        let text = "595606 30520 256 1 0 255 2 0 0 0 0 0\n77 8 -5 0 9 128 3 2 -1920 174 10 900\nhalf 3 4\n\n5 6 7\n";
        let all = parse(text);
        assert_eq!(all.len(), 2);
        assert!(all[0].own && all[0].window == 595606 && all[0].pid == 30520 && all[0].style == 256);
        let user = Hidden { window: 77, pid: 8, style: -5, own: false, key: 9, alpha: 128, flags: 3, show: 2, place: [-1920, 174, 10, 900] };
        assert_eq!(all[1], user);
    }

    #[test]
    fn notes_of_windows_long_gone_are_dropped() {
        let root = std::env::temp_dir().join(format!("void-phone-windows-{}", std::process::id()));
        fs::create_dir_all(root.join("apps")).unwrap();
        let file = root.join("apps").join("hidden-windows.txt");
        fs::write(&file, "1 1 256 1 0 255 2 0 0 0 0 0\n").unwrap();
        give_back(&root);
        assert!(!file.exists());
        give_back(&root);
        fs::remove_dir_all(root).unwrap();
    }
}
