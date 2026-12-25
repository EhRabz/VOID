//! The input of an app that is open on the phone. The game has none of it meanwhile, as with the menu of F10, which goes before the phone's.
use std::sync::atomic::{AtomicBool, Ordering::*};
use std::sync::{Mutex, PoisonError};

use darner_input::pad;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::{HTCLIENT, SetCursor, WM_SETCURSOR};

use super::apps::{self, action};
use super::exe;
use super::surface::{self, ICON, Sheet, Watch};

const F12: u8 = 0x7b;
const ESCAPE: u8 = 0x1b;
/// The keys of a menu.
const KEYS: [(u8, u32); 7] = [
    (0x0d, action::CONFIRM),
    (0x08, action::BACK),
    (ESCAPE, action::BACK),
    (0x26, action::UP),
    (0x28, action::DOWN),
    (0x25, action::LEFT),
    (0x27, action::RIGHT),
];
/// ... and a pad's buttons, also as the player bound keys to them.
const BUTTONS: [(u32, u32); 6] = [
    (pad::A, action::CONFIRM),
    (pad::B, action::BACK),
    (pad::UP, action::UP),
    (pad::DOWN, action::DOWN),
    (pad::LEFT, action::LEFT),
    (pad::RIGHT, action::RIGHT),
];

struct Shown {
    watch: Watch,
    /// The menu as it was painted last.
    revision: Option<u64>,
}

static SHOWN: Mutex<Shown> = Mutex::new(Shown { watch: Watch::new(), revision: None });
/// An app was open in the frame before.
static WAS_OPEN: AtomicBool = AtomicBool::new(false);

/// An app is open: pads, keys and the mouse are its own.
pub(crate) fn holds() -> bool {
    apps::menu_open()
}

/// A program of this PC is open: the mouse moves its pointer, and stays in the game's window.
pub(crate) fn has_the_mouse() -> bool {
    exe::active() && !crate::panels::open()
}

/// The mouse went so far. True: it was the program's.
pub(crate) fn mouse_moved(dx: i32, dy: i32) -> bool {
    has_the_mouse() && exe::mouse_motion(dx, dy)
}

/// A message for the game's window. An answer: it was for a program on the phone.
pub(crate) fn message(window: HWND, message: u32, wparam: usize, lparam: isize) -> Option<isize> {
    if !has_the_mouse() {
        return None;
    }
    if message == WM_SETCURSOR && lparam as u16 == HTCLIENT as u16 {
        // (Its pointer is in the picture.)
        // SAFETY: a plain call on the window's thread.
        unsafe { SetCursor(std::ptr::null_mut()) };
        return Some(1);
    }
    exe::window_message(window, message, wparam, lparam).then_some(0)
}

/// Once a frame, before the game has any of its input. True: an app has it.
pub(crate) fn frame() -> bool {
    let open = apps::menu_open();
    if !open && !WAS_OPEN.load(Relaxed) {
        return false;
    }
    let mut shown = SHOWN.lock().unwrap_or_else(PoisonError::into_inner);
    WAS_OPEN.store(open, Relaxed);
    if open {
        shown.watch.look();
        // (The menu of F10 lies over it.)
        if !crate::panels::open() {
            match apps::open_exe() {
                Some((id, name, app)) => program(&id, &name, &app),
                None => menu(),
            }
        }
        if apps::open_exe().is_none() {
            exe::idle();
            shown.paint();
        } else {
            shown.revision = None;
        }
    }
    if !apps::menu_open() {
        exe::idle();
        shown.revision = None;
        shown.watch.ends();
        WAS_OPEN.store(false, Relaxed);
        tracing::info!("VOID phone: the app is closed; the input is the game's again");
    }
    open
}

fn menu() {
    if darner_input::is_down(F12) {
        apps::close_app();
        return;
    }
    let pads = darner_input::pad_map::over(darner_input::pads_now());
    let buttons = pads.buttons | darner_input::bound_buttons();
    let stick = [(pads.left_y > 0.5, action::UP), (pads.left_y < -0.5, action::DOWN), (pads.left_x < -0.5, action::LEFT), (pads.left_x > 0.5, action::RIGHT)];
    let held = BUTTONS
        .iter()
        .map(|&(bit, what)| (buttons & bit != 0, what))
        .chain(KEYS.iter().map(|&(vk, what)| (darner_input::is_down(vk), what)))
        .chain(stick)
        .fold(0, |all, (on, what)| if on { all | what } else { all });
    apps::input(held);
}

fn program(id: &str, name: &str, app: &apps::ExeApp) {
    let pads = darner_input::pad_map::over(darner_input::pads_now());
    let held = |bit| pads.buttons & bit != 0;
    let pad = exe::Pad {
        move_x: pads.left_x,
        move_y: pads.left_y,
        scroll: pads.right_y,
        click: held(pad::A),
        right_click: held(pad::X),
        enter: held(pad::Y),
        arrows: [pad::UP, pad::DOWN, pad::LEFT, pad::RIGHT].map(held),
        leave: held(pad::B) || darner_input::is_down(ESCAPE) || darner_input::is_down(F12),
    };
    if exe::drive(id, name, app, &pad) {
        apps::close_app();
    }
}

impl Shown {
    /// The menu that is open, if it is another than was painted.
    fn paint(&mut self) {
        let Some(menu) = apps::menu_snapshot() else { return };
        if self.revision == Some(menu.revision) {
            return;
        }
        self.revision = Some(menu.revision);
        surface::show_sheet(&Sheet {
            title: &menu.app_name,
            under: &menu.page_title,
            rows: menu.rows.iter().enumerate().map(|(i, row)| (row.clone(), i == menu.selected)).collect(),
            foot: menu.status.as_deref().unwrap_or("Select: arrows   Back: B or Backspace   F12: close"),
            icon: icon(&menu.icon_key),
            sideways: false,
        });
    }
}

/// The app's icon as the launcher put it beside the apps' file.
fn icon(key: &str) -> Option<Vec<u8>> {
    if key.len() != 64 || !key.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let file = super::runtime::apps_path().parent()?.join("icons").join(format!("{key}.rgba"));
    let bytes = ICON * ICON * 4;
    if std::fs::metadata(&file).ok()?.len() != bytes as u64 {
        return None;
    }
    std::fs::read(file).ok()
}
