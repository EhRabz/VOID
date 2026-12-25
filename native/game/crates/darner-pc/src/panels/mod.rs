//! Panels of ours over the picture (`docs/PC_RENDER.md`, "Panels"): the player's settings (F10: [`f10`]) and how the game runs (F9: [`f9`]), both as VOID
//! 1.0.5 has them.
//!
//! A thread of its own has them. It hears the keys from the window, reads the pads, does what the player wants, and paints a panel anew when something
//! on it has changed. The renderer asks with every picture what lies over it: a look at one number as long as nothing does.
pub(crate) mod awards;
mod awards_glyphs;
pub(crate) mod building;
mod dfont;
mod f10;
mod f9;
mod notice;
mod page;
mod paint;
pub(crate) mod phone;
mod specs;
pub(crate) mod waiting;

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::*};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use darner_input::{Asked, mnk, pad};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{MAPVK_VSC_TO_VK_EX, MapVirtualKeyW};
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetClientRect, HTCLIENT, IDC_ARROW, LoadCursorW, SetCursor, WM_CHAR, WM_KEYDOWN, WM_KEYUP, WM_KILLFOCUS, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEWHEEL, WM_RBUTTONUP, WM_SETCURSOR, WM_SYSCHAR, WM_SYSKEYDOWN, WM_SYSKEYUP,
};

use crate::{screenshot, settings};
use crate::achievements::page::{self as awards_page, Go};
pub(crate) use f10::SET_HERE as set_by_rows;
use notice::Notices;
pub(crate) use notice::{brief, show as notice};
use page::Page;

/// A panel as it lies over a picture.
pub(crate) struct Pane {
    /// Its upper left corner in the picture.
    pub(crate) at: [u32; 2],
    pub(crate) size: [u32; 2],
    /// Row by row: blue in the lowest byte, green, red, and how much it covers. The colours are multiplied by that.
    pub(crate) texels: Vec<u32>,
}

/// The menu is open, or what closed it is still held.
static OPEN: AtomicBool = AtomicBool::new(false);
/// The size of the pictures the panels lie over: width, height.
static PICTURE: AtomicU64 = AtomicU64::new(0);
/// Something lies over them.
static ANY: AtomicBool = AtomicBool::new(false);
static PANES: Mutex<Vec<Arc<Pane>>> = Mutex::new(Vec::new());
static THREAD: OnceLock<Sender<Event>> = OnceLock::new();

/// What the thread hears of.
enum Event {
    /// The menu was opened or closed, F9's panel has another size, or the picture has another size.
    Changed,
    /// A key went down or up.
    Key { vk: u8, down: bool },
    /// A pad asks for the menu, or to have it closed.
    Menu,
    /// The window is no longer in front: no key is held any more as far as it hears.
    Away,
    /// The achievements' page is to be looked at again.
    Page,
}

fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

fn tell(event: Event) {
    if let Some(thread) = THREAD.get() {
        let _ = thread.send(event);
    }
}

/// Begins the thread that has the panels. Without it there are none, and the game runs as well.
pub fn install() {
    let (say, heard) = channel();
    match std::thread::Builder::new().name("pc-panels".into()).spawn(move || Panels::default().run(&heard)) {
        Ok(_) => _ = THREAD.set(say),
        Err(e) => tracing::warn!("panels: there are none: {e}"),
    }
    f9::begins();
    if f9::size() > 0 {
        tell(Event::Changed);
    }
    if let Some(why) = settings::trouble() {
        notice("Settings", why);
    }
}

/// What this PC is, in a line for the log.
pub(crate) fn pc() -> String {
    let mut memory = windows_sys::Win32::System::SystemInformation::MEMORYSTATUSEX { dwLength: 64, ..Default::default() };
    // SAFETY: a structure of the size it says.
    unsafe { windows_sys::Win32::System::SystemInformation::GlobalMemoryStatusEx(&mut memory) };
    let gib = |bytes: u64| bytes as f64 / f64::from(1 << 30);
    let windows = windows_build().map_or("?".into(), |build| build.to_string());
    let (all, free, kept) = (gib(memory.ullTotalPhys), gib(memory.ullAvailPhys), gib(memory.ullTotalPageFile));
    format!("{}; {all:.1} GiB of memory, {free:.1} free, {kept:.1} with the page file; Windows build {windows}", specs::line())
}

/// The Windows build (`CurrentBuildNumber`).
fn windows_build() -> Option<u32> {
    specs::registry_text(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", "CurrentBuildNumber")?.trim().parse().ok()
}

/// The menu or the achievements' page is open: pads, keys and the mouse are its own.
pub fn open() -> bool {
    OPEN.load(Relaxed) || awards_page::is_open()
}

/// Whether there is anybody to paint panels and to close them again.
pub(crate) fn there_are_any() -> bool {
    THREAD.get().is_some()
}

/// Opens the menu.
pub(crate) fn open_menu() {
    if there_are_any() {
        // (The thread opens it, as for the pad's combination.)
        if !OPEN.load(Relaxed) {
            tell(Event::Menu);
        }
    }
}

/// The achievements' page was opened, or shows something else.
pub(crate) fn page_changed() {
    tell(Event::Page);
}

/// F9's panel gets its next size.
fn next_figures() {
    f9::turn();
    tell(Event::Changed);
}

/// Does what the player asked with a pad.
pub(crate) fn asked(what: Asked) {
    match what {
        // (Without the thread nobody would close it again.)
        Asked::Menu if THREAD.get().is_some() => tell(Event::Menu),
        Asked::Figures => next_figures(),
        Asked::FirstPerson => settings::change_first_person(),
        Asked::Screenshot => screenshot::take(),
        Asked::Trainer(name) if crate::trainer::action_index(name).is_some() => {
            crate::trainer::action_index(name).into_iter().for_each(|i| notice::brief(&crate::trainer::rows::run(i)));
        }
        Asked::Menu | Asked::Trainer(_) => tracing::warn!("panels: {what:?} was asked for, which is not here"),
    }
}

/// What lies over a picture of this size.
pub(crate) fn over(size: [u32; 2]) -> Vec<Arc<Pane>> {
    let picture = u64::from(size[0]) << 32 | u64::from(size[1]);
    if PICTURE.load(Relaxed) != picture {
        PICTURE.store(picture, Relaxed);
        tell(Event::Changed);
    }
    let mut panes = if ANY.load(Acquire) { lock(&PANES).clone() } else { Vec::new() };
    // (An app the phone does not show itself lies under them.)
    if let Some(phone) = crate::phone::surface::over(size) {
        panes.insert(0, phone);
    }
    panes
}

/// The menu reads what the player chose in it. (`settings`: the file they are in, which has been read.)
pub fn load(settings: std::path::PathBuf) {
    f10::load(&settings);
}

/// A message for the game's window. True: it was for a panel, and Windows has nothing more to do with it.
pub(crate) fn message(message: u32, wparam: usize, lparam: isize) -> bool {
    const F9: usize = 0x78;
    const F10: usize = 0x79;
    const STILL_DOWN: isize = 1 << 30;
    if THREAD.get().is_none() {
        return false;
    }
    let again = lparam & STILL_DOWN != 0;
    let key = |down| tell(Event::Key { vk: which(wparam, lparam), down });
    // (While the menu waits for a key, any may be it.)
    let ours = !mnk::capturing_rebind();
    match message {
        WM_KEYDOWN | WM_SYSKEYDOWN if ours && wparam == F9 => {
            if !again {
                next_figures();
            }
            true
        }
        WM_KEYDOWN | WM_SYSKEYDOWN if ours && screenshot::is_key(wparam) => {
            if !again {
                screenshot::take();
            }
            true
        }
        WM_KEYDOWN | WM_SYSKEYDOWN if open() || wparam == F10 => {
            if !again {
                key(true);
            }
            true
        }
        WM_KEYUP | WM_SYSKEYUP if open() || matches!(wparam, F9 | F10) => {
            key(false);
            true
        }
        WM_CHAR | WM_SYSCHAR => open(),
        // (The game has its cursor hidden. The low half says what part of the window the mouse is over.)
        WM_SETCURSOR if open() && lparam as u16 == HTCLIENT as u16 => {
            // SAFETY: Windows' own arrow, on the window's thread.
            unsafe { SetCursor(LoadCursorW(std::ptr::null_mut(), IDC_ARROW)) };
            true
        }
        WM_KILLFOCUS => {
            tell(Event::Away);
            false
        }
        _ => false,
    }
}

/// The mouse over the game's window: its clicks and its wheel are the menu's while that is open. As in 1.0.5 a click counts when the button goes up
/// again, and the right button goes back.
pub(crate) fn pointer(window: HWND, message: u32, wparam: usize, lparam: isize) {
    static DOWN: AtomicBool = AtomicBool::new(false);
    // (While the menu waits for a key or a button of the mouse, a click is that button.)
    if !OPEN.load(Relaxed) || mnk::capturing_rebind() {
        DOWN.store(false, Relaxed);
        return;
    }
    match message {
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => DOWN.store(true, Relaxed),
        WM_LBUTTONUP if DOWN.swap(false, Relaxed) => {
            let mut inside = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            // SAFETY: a plain question about the window whose message this is.
            if unsafe { GetClientRect(window, &mut inside) } != 0 && inside.right > 0 && inside.bottom > 0 {
                let [x, y] = [lparam as u16 as i16, (lparam >> 16) as u16 as i16].map(f32::from);
                f10::mouse_click(x / inside.right as f32, y / inside.bottom as f32);
            }
        }
        WM_RBUTTONUP => f10::mouse_back(),
        WM_MOUSEWHEEL => f10::mouse_wheel((wparam >> 16) as u16 as i16),
        _ => {}
    }
}

/// The key that went down: of those there are two of, which one.
fn which(wparam: usize, lparam: isize) -> u8 {
    const EXTENDED: isize = 1 << 24;
    const SHIFT: usize = 0x10;
    const CONTROL: usize = 0x11;
    const ALT: usize = 0x12;
    let right = lparam & EXTENDED != 0;
    match wparam {
        // SAFETY: a plain question.
        SHIFT => match unsafe { MapVirtualKeyW((lparam >> 16 & 0xff) as u32, MAPVK_VSC_TO_VK_EX) } {
            0xa1 => 0xa1,
            _ => 0xa0,
        },
        CONTROL => 0xa2 + u8::from(right),
        ALT => 0xa4 + u8::from(right),
        other => other as u8,
    }
}

/// What the menu is asked by the keys that are held, as 1.0.5 has them.
fn wanted(keys: &[u8]) -> u32 {
    let of = |&vk: &u8| match vk {
        0x79 => f10::TOGGLE,
        0x26 => f10::UP,
        0x28 => f10::DOWN,
        0x25 => f10::LEFT,
        0x27 => f10::RIGHT,
        0x0d => f10::CONFIRM,
        0x1b => f10::BACK,
        0x21 | b'Q' => f10::PREV_PAGE,
        0x22 | 0x09 | b'E' => f10::NEXT_PAGE,
        b' ' => f10::RESET,
        b'F' => f10::RESET_ALL,
        _ => 0,
    };
    keys.iter().map(of).fold(0, |all, one| all | one)
}

/// ... and by a pad.
fn wanted_of_pad(now: &pad::PadState) -> u32 {
    let held = now.buttons;
    let far = |v: f32, less: u32, more: u32| match v {
        ..=-0.5 => less,
        0.5.. => more,
        _ => 0,
    };
    let of = [
        (pad::UP, f10::UP),
        (pad::DOWN, f10::DOWN),
        (pad::LEFT, f10::LEFT),
        (pad::RIGHT, f10::RIGHT),
        (pad::A, f10::CONFIRM),
        (pad::B, f10::BACK),
        (pad::X, f10::RESET),
        (pad::Y, f10::RESET_ALL),
        (pad::LEFT_SHOULDER, f10::PREV_PAGE),
        (pad::RIGHT_SHOULDER, f10::NEXT_PAGE),
    ];
    let buttons = of.iter().filter(|(button, _)| held & button != 0).fold(0, |all, (_, what)| all | what);
    buttons | far(now.left_y, f10::DOWN, f10::UP) | far(now.left_x, f10::LEFT, f10::RIGHT)
}

/// What a wish for the menu means on the achievements' page.
fn there(what: u32) -> Option<Go> {
    let of = [
        (f10::UP, Go::Up),
        (f10::DOWN, Go::Down),
        (f10::LEFT, Go::PageBefore),
        (f10::RIGHT, Go::PageAfter),
        (f10::CONFIRM, Go::Pin),
        (f10::BACK, Go::Back),
        (f10::PREV_PAGE, Go::TabBefore),
        (f10::NEXT_PAGE, Go::TabAfter),
    ];
    of.into_iter().find(|&(bit, _)| what & bit != 0).map(|(_, go)| go)
}

/// A picture's pixels (red, green, blue and how much each covers) as a panel: only the part in which there is something.
fn cut_out([width, height]: [u32; 2], texels: &[[u8; 4]]) -> Pane {
    let rows = || texels.chunks_exact(width.max(1) as usize);
    let there = |row: &[[u8; 4]]| row.iter().any(|p| p[3] != 0);
    let top = rows().position(there).unwrap_or(0);
    let bottom = rows().rposition(there).map_or(height as usize, |y| y + 1);
    let within = || rows().take(bottom).skip(top);
    let left = within().filter_map(|row| row.iter().position(|p| p[3] != 0)).min().unwrap_or(0);
    let right = within().filter_map(|row| row.iter().rposition(|p| p[3] != 0)).max().map_or(width as usize, |x| x + 1);
    let of = |&[r, g, b, a]: &[u8; 4]| {
        let part = |c: u8| ((u32::from(c) * u32::from(a) + 127) / 255) as u8;
        u32::from_be_bytes([a, part(r), part(g), part(b)])
    };
    let texels = within().flat_map(|row| row[left..right].iter().map(of)).collect();
    Pane { at: [left as u32, top as u32], size: [(right - left) as u32, (bottom - top) as u32], texels }
}

/// What the thread has.
#[derive(Default)]
struct Panels {
    /// The keys that are held, and the pad's buttons as they were.
    keys: Vec<u8>,
    pad: u32,
    /// What the menu was when it was painted last ([`f10::changes`]).
    menu: u64,
    /// The achievements' page as it was painted last.
    awards: Option<awards::HubView>,
    /// What the pad held there.
    held: u32,
    /// When a direction that is held on a pad counts again on that page.
    again: Option<Instant>,
    figures: f9::Panel,
    notices: Notices,
    /// The panels as they were painted last: the menu, the figures, a notice, the achievements' page.
    painted: [Option<Arc<Pane>>; 4],
    /// The size of the picture they were painted for.
    picture: [u32; 2],
    failed: bool,
}

impl Panels {
    /// How often the menu looks at pads and the mouse while it is open, and at pads that might open it.
    const OPEN: Duration = Duration::from_millis(10);
    const CLOSED: Duration = Duration::from_millis(50);

    fn run(mut self, heard: &Receiver<Event>) {
        loop {
            let look = if open() { Self::OPEN } else { Self::CLOSED };
            let next = self.figures.next().into_iter().chain(self.notices.until()).min();
            let wait = next.map_or(look, |next| next.saturating_duration_since(Instant::now()).min(look));
            let event = heard.recv_timeout(wait);
            let event = match event {
                Ok(event) => Some(event),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return,
            };
            self.turn(event, Instant::now());
        }
    }

    fn turn(&mut self, event: Option<Event>, now: Instant) {
        let packed = PICTURE.load(Relaxed);
        let picture = [(packed >> 32) as u32, packed as u32];
        let another = std::mem::replace(&mut self.picture, picture) != picture;
        let asked = matches!(event, Some(Event::Menu));
        let of_page = matches!(event, Some(Event::Page));
        let event_key = match event {
            Some(Event::Key { vk, down: true }) => Some((vk, self.keys.contains(&vk))),
            _ => None,
        };
        match event {
            Some(Event::Key { vk, down }) => {
                self.keys.retain(|&held| held != vk);
                if down {
                    self.keys.push(vk);
                }
            }
            Some(Event::Away) => self.keys.clear(),
            _ => {}
        }
        let figures = self.figures.turn(picture, another, now);
        if awards_page::is_open() && !OPEN.load(Relaxed) {
            self.ask_awards(event_key, now);
        } else {
            self.ask_menu(asked);
        }
        // (Its pictures come later than the page.)
        let awards = awards_page::shown();
        let awards_changed = awards != self.awards || (awards.is_some() && (another || of_page));
        self.awards = awards;
        let menu = f10::changes();
        let menu_changed = std::mem::replace(&mut self.menu, menu) != menu || another && open();
        // (Without a picture nobody would see it: it waits.)
        let notice_changed = picture[0] != 0 && (self.notices.turn(now) || another);
        if !menu_changed && !awards_changed && figures.is_none() && !notice_changed {
            return;
        }
        if let Some(pane) = figures {
            self.painted[1] = pane.map(Arc::new);
        }
        if picture[0] == 0 {
            return;
        }
        if menu_changed {
            let began = Instant::now();
            self.painted[0] = f10::painted(picture).map(Arc::new);
            tracing::debug!("panels: the menu is painted in {:.1} ms", began.elapsed().as_secs_f32() * 1000.0);
        }
        if awards_changed {
            self.painted[3] = self.awards.as_ref().and_then(|view| awards::paint(view, picture)).map(Arc::new);
        }
        if notice_changed {
            self.painted[2] = self.notices.page().and_then(|page| self.paint(&page));
        }
        let panes: Vec<_> = self.painted.iter().rev().flatten().cloned().collect();
        let any = !panes.is_empty();
        *lock(&PANES) = panes;
        ANY.store(any, Release);
    }

    /// The menu gets what is held, and does what comes of it.
    fn ask_menu(&mut self, by_pad: bool) {
        const ESCAPE: u8 = 0x1b;
        let pads = darner_input::pads_now();
        let new = pads.buttons & !self.pad;
        self.pad = pads.buttons;
        // (While a button of the controller waits for another, the pads and keys are nobody else's.)
        if darner_input::pad_map::listen(&pads, self.keys.contains(&ESCAPE) || !OPEN.load(Relaxed)) {
            return;
        }
        // (The combination of buttons for it never comes here: `darner_input` hears it, and keeps it from everyone else.)
        let of_pad = wanted_of_pad(&pads);
        let held = wanted(&self.keys) | of_pad | if by_pad { f10::TOGGLE } else { 0 };
        if !self.keys.is_empty() || new != 0 || by_pad {
            f10::from_pad(self.keys.is_empty());
        }
        let anything = !self.keys.is_empty() || pads.buttons != 0 || of_pad != 0;
        OPEN.store(f10::input_with_keys(held, anything, &self.keys), Relaxed);
    }

    /// The keys and pads on the achievements' page. `key`: one that went down, and whether it was down already.
    fn ask_awards(&mut self, key: Option<(u8, bool)>, now: Instant) {
        const AROUND: u32 = f10::UP | f10::DOWN | f10::LEFT | f10::RIGHT;
        if let Some((vk, again)) = key
            && let Some(what) = there(if vk == 0x08 { f10::BACK } else { wanted(&[vk]) })
            && (!again || wanted(&[vk]) & AROUND != 0)
        {
            awards_page::go(what, false);
        }
        let pads = darner_input::pads_now();
        let held = wanted_of_pad(&pads);
        // (What was held while the page opened was meant for the game.)
        let before = if self.awards.is_none() { held } else { self.held };
        self.held = held;
        self.pad = pads.buttons;
        let mut what = held & !before;
        if what & AROUND != 0 {
            self.again = Some(now + Duration::from_millis(350));
        } else if held & AROUND == 0 {
            self.again = None;
        } else if self.again.is_some_and(|at| now >= at) {
            self.again = Some(now + Duration::from_millis(90));
            what |= held & AROUND;
        }
        if let Some(what) = there(what) {
            awards_page::go(what, true);
        }
    }

    /// A notice for the picture as it is: in the middle, near the lower edge.
    fn paint(&mut self, page: &Page) -> Option<Arc<Pane>> {
        let [width, height] = self.picture.map(|n| n as f32);
        // Text is a little over a sixtieth of the picture high, and smaller where the panel would not fit.
        let em = (height / 64.0).min(0.94 * width / page.size[0]).min(0.94 * height / page.size[1]).max(6.0);
        match paint::paint(page, em) {
            Ok((size, texels)) => {
                let free = [0, 1].map(|i| self.picture[i].saturating_sub(size[i]));
                let margin = em.round() as u32;
                Some(Arc::new(Pane { at: [free[0] / 2, free[1].saturating_sub(4 * margin)], size, texels }))
            }
            Err(why) => {
                if !std::mem::replace(&mut self.failed, true) {
                    tracing::warn!("panels: {why}");
                }
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_and_pads_ask_the_menu() {
        assert_eq!((wanted(&[0x79]), wanted(&[0x26, 0x0d]), wanted(b"W")), (f10::TOGGLE, f10::UP | f10::CONFIRM, 0));
        const RIGHT: isize = 1 << 24;
        assert_eq!([which(0x11, 0), which(0x11, RIGHT), which(0x12, RIGHT), which(b'Q'.into(), RIGHT)], [0xa2, 0xa3, 0xa5, b'Q']);
        // (The left and the right one have places of their own on every keyboard.)
        assert_eq!([which(0x10, 0x2a << 16), which(0x10, 0x36 << 16)], [0xa0, 0xa1]);
        // Without the thread nobody would close it again.
        assert!(!message(WM_KEYDOWN, 0x79, 0) && !open());
        asked(Asked::Menu);
        assert!(!open());
    }

    #[test]
    fn a_panel_is_only_as_large_as_what_is_on_it() {
        let mut texels = vec![[0u8; 4]; 40];
        (texels[13], texels[22]) = ([255, 100, 0, 128], [1, 2, 3, 255]);
        let pane = cut_out([10, 4], &texels);
        assert_eq!((pane.at, pane.size), ([2, 1], [2, 2]));
        assert_eq!(pane.texels, [0, 0x8080_3200, 0xff01_0203, 0]);
    }

    #[test]
    fn a_pad_goes_through_the_menu() {
        let of = |buttons, left_x, left_y| wanted_of_pad(&pad::PadState { buttons, left_x, left_y, ..Default::default() });
        assert_eq!([of(pad::A, 0.0, 0.9), of(0, -0.7, 0.3)], [f10::CONFIRM | f10::UP, f10::LEFT]);
    }
}
