//! Programs of this PC on the in-game phone (App Maker's "PC program" apps).
//!
//! The program runs as its own process, as if started from Explorer. One
//! thread here starts it, finds its window, puts that window behind the
//! title's, takes its picture (`PrintWindow`) and hands it, scaled to the
//! phone, to `larp_gpu::overlay`, which copies it into the phone's own render
//! target. Nothing of the program is loaded into this process.
//!
//! Input goes the other way: the mouse and the pads move a pointer drawn on
//! the picture, and clicks, the wheel and keys are posted to the program's
//! window under it. Programs made with WPF, WinUI and for the Store take no
//! posted clicks; what a screen reader would do is done there (`access`). The
//! program never gets the focus, so the title keeps running and keeps its
//! sound. A program that reads the keyboard or mouse by itself (most games)
//! sees no input.
//!
//! An app may ask for its program sideways ([`Face::SIDEWAYS`]): it is then
//! as wide as the phone is high, and the character holds the phone sideways
//! meanwhile. Where the phone can't be held so, it is shown over the title's
//! picture in a window.
//!
//! Leaving the app keeps the program running, unless App Maker says to close
//! it; opening the app again shows it as it was.

use larp_core::phone_apps::ExeApp;
use larp_gpu::overlay::{self, PHONE_H, PHONE_W};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

/// Rows of the phone's picture left to its status bar and rounded corners.
const TOP: u32 = 44;
const BOTTOM: u32 = 24;

/// The picture a program goes into, and the part of it that is the program's:
/// all of its width, `area` rows from `top` on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Face {
    w: u32,
    h: u32,
    top: u32,
    area: u32,
}

impl Default for Face {
    fn default() -> Face {
        Face::UPRIGHT
    }
}

impl Face {
    /// The phone's own.
    const UPRIGHT: Face = Face {
        w: PHONE_W,
        h: PHONE_H,
        top: TOP,
        area: PHONE_H - TOP - BOTTOM,
    };
    /// The phone's turned by a quarter: the program has all of it, as it has a
    /// frame around it and no round corners.
    const SIDEWAYS: Face = Face {
        w: PHONE_H,
        h: PHONE_W,
        top: 0,
        area: PHONE_W,
    };

    const fn of(sideways: bool) -> Face {
        if sideways { Face::SIDEWAYS } else { Face::UPRIGHT }
    }

    fn sideways(self) -> bool {
        self == Face::SIDEWAYS
    }

    /// Where the pointer is when a program opens.
    fn middle(self) -> (f32, f32) {
        ((self.w / 2) as f32, (self.top + self.area / 3) as f32)
    }

    fn clamp(self, (x, y): (f32, f32)) -> (f32, f32) {
        (
            x.clamp(0.0, (self.w - 1) as f32),
            y.clamp(self.top as f32, (self.top + self.area - 1) as f32),
        )
    }
}

const BACK: [u8; 4] = [8, 8, 8, 255];

type Pixels = Vec<[u8; 4]>;

/// What the pads hold.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pad {
    pub move_x: f32,
    pub move_y: f32,
    pub scroll: f32,
    pub click: bool,
    pub right_click: bool,
    pub enter: bool,
    /// Up, down, left, right.
    pub arrows: [bool; 4],
    pub leave: bool,
}

impl Pad {
    /// Everything the pads and Escape press, as bits: edges are taken from it.
    fn held(&self) -> u32 {
        [
            self.click,
            self.right_click,
            self.enter,
            self.arrows[0],
            self.arrows[1],
            self.arrows[2],
            self.arrows[3],
            self.leave,
        ]
        .iter()
        .enumerate()
        .fold(0, |all, (i, &on)| all | u32::from(on) << i)
    }
}

const PAD_CLICK: u32 = 1 << 0;
const PAD_RIGHT: u32 = 1 << 1;
const PAD_ENTER: u32 = 1 << 2;
const PAD_LEAVE: u32 = 1 << 7;
/// The keys of bits 2 to 6 of [`Pad::held`]: Enter, up, down, left, right.
const PAD_KEYS: [u8; 5] = [0x0D, 0x26, 0x28, 0x25, 0x27];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Button {
    Left,
    Right,
    Middle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Edit {
    Copy,
    Cut,
    Paste,
    Undo,
    SelectAll,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Cmd {
    Wake,
    Button(Button, bool, (f32, f32)),
    Wheel(i32, (f32, f32)),
    Key(u8, bool),
    Text(u16),
    Edit(Edit),
}

/// What the input side keeps; the poll thread and the window's thread share it.
struct Input {
    app: String,
    face: Face,
    pointer: (f32, f32),
    /// Bits of [`Pad::held`]; what was held when the app opened counts only
    /// after it was let go.
    held: u32,
    ignore: u32,
    last: Option<Instant>,
    wheel: f32,
    /// Buttons and keys whose press went to the program: only their release
    /// does too. (The click or key that opened the app stays out of it.)
    buttons: u8,
    keys: [bool; 256],
}

static ACTIVE: AtomicBool = AtomicBool::new(false);
static FRAME: AtomicU64 = AtomicU64::new(0);
static TITLE_WINDOW: AtomicU64 = AtomicU64::new(0);
static INPUT: Mutex<Input> = Mutex::new(Input {
    app: String::new(),
    face: Face::UPRIGHT,
    pointer: (0.0, 0.0),
    held: 0,
    ignore: 0,
    last: None,
    wheel: 0.0,
    buttons: 0,
    keys: [false; 256],
});

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Whether a program is open on the phone and takes the input.
pub fn active() -> bool {
    ACTIVE.load(Ordering::Acquire) && larp_core::phone_apps::menu_open()
}

/// No program is open (any more).
pub fn idle() {
    if ACTIVE.swap(false, Ordering::AcqRel) {
        lock(&INPUT).app.clear();
        send(Cmd::Wake);
    }
}

/// The number of the last picture made; never `u64::MAX`.
pub fn frame() -> u64 {
    FRAME.load(Ordering::Acquire)
}

/// The picture for the screen: a sideways program's, or the phone's where the
/// phone itself takes none.
pub fn paint(width: u32, height: u32) -> Option<(u32, u32, Pixels)> {
    let (picture, sideways) = overlay::phone_picture_shown()?;
    let of = Face::of(sideways);
    if width >= of.w && height >= of.h {
        return Some((of.w, of.h, picture.to_vec()));
    }
    let (w, h) = (of.w / 2, of.h / 2);
    if width < w || height < h {
        return None;
    }
    let mut half = vec![BACK; (w * h) as usize];
    place(
        &mut half,
        w,
        (0, 0, w, h),
        (0, 0, w, h),
        &bytes_of(&picture),
        of.w as usize,
        of.h as usize,
        false,
        false,
    );
    Some((w, h, half))
}

fn bytes_of(pixels: &[[u8; 4]]) -> Vec<u8> {
    pixels.iter().flatten().copied().collect()
}

fn send(cmd: Cmd) {
    static TO: OnceLock<Option<Mutex<Sender<Cmd>>>> = OnceLock::new();
    let to = TO.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::Builder::new()
            .name("larp-phone-exe".into())
            .spawn(move || work::run(&rx))
            .inspect_err(|error| tracing::warn!(%error, "VOID phone: no thread for PC programs"))
            .ok()
            .map(|_| Mutex::new(tx))
    });
    if let Some(to) = to {
        let _ = lock(to).send(cmd);
    }
}

/// One poll of the pads while `app` is open. Returns whether to leave it.
pub fn drive(id: &str, name: &str, app: &ExeApp, pad: &Pad) -> bool {
    let held = pad.held();
    let mut out = Vec::new();
    let mut leave = false;
    {
        let mut i = lock(&INPUT);
        if i.app != id || !ACTIVE.load(Ordering::Acquire) {
            i.app = id.to_owned();
            i.face = Face::of(app.sideways);
            i.pointer = i.face.middle();
            i.held = 0;
            i.ignore = held;
            i.last = None;
            i.wheel = 0.0;
            i.buttons = 0;
            i.keys = [false; 256];
            tracing::info!(
                app = name,
                program = file_name(&app.path),
                "VOID phone: PC program opened"
            );
            ACTIVE.store(true, Ordering::Release);
            out.push(Cmd::Wake);
        } else if i.face != Face::of(app.sideways) {
            // Turned while it is open (a live push).
            i.face = Face::of(app.sideways);
            i.pointer = i.face.middle();
        }
        i.ignore &= held;
        let held = held & !i.ignore;
        let (pressed, released) = (held & !i.held, i.held & !held);
        i.held = held;
        // At most a tenth of a second at once: a stall does not throw the pointer.
        let now = Instant::now();
        let dt = i
            .last
            .replace(now)
            .map_or(0.0, |t| (now - t).as_secs_f32())
            .min(0.1);
        let (dx, dy) = stick(pad.move_x, pad.move_y);
        if dx != 0.0 || dy != 0.0 {
            i.pointer = i.face.clamp((i.pointer.0 + dx * dt, i.pointer.1 - dy * dt));
        }
        if pad.scroll.abs() > 0.2 {
            // Ten notches a second at full tilt.
            i.wheel += pad.scroll * 1200.0 * dt;
            let whole = (i.wheel / 120.0).trunc();
            if whole != 0.0 {
                i.wheel -= whole * 120.0;
                out.push(Cmd::Wheel(whole as i32 * 120, i.pointer));
            }
        } else {
            i.wheel = 0.0;
        }
        for (bit, button) in [(PAD_CLICK, Button::Left), (PAD_RIGHT, Button::Right)] {
            if (pressed | released) & bit != 0 {
                out.push(Cmd::Button(button, pressed & bit != 0, i.pointer));
            }
        }
        for (k, vk) in PAD_KEYS.into_iter().enumerate() {
            let bit = PAD_ENTER << k;
            if (pressed | released) & bit != 0 {
                out.push(Cmd::Key(vk, pressed & bit != 0));
            }
        }
        if pressed & PAD_LEAVE != 0 {
            leave = true;
        }
    }
    out.into_iter().for_each(send);
    leave
}

/// The pointer's speed in the phone's pixels a second: slow near the middle.
fn stick(x: f32, y: f32) -> (f32, f32) {
    const DEAD: f32 = 0.18;
    let len = (x * x + y * y).sqrt().min(1.0);
    if len <= DEAD {
        return (0.0, 0.0);
    }
    let speed = ((len - DEAD) / (1.0 - DEAD)).powi(2) * 900.0;
    (x / len * speed, y / len * speed)
}

/// Relative mouse motion. Returns whether a program took it.
pub fn mouse_motion(dx: i32, dy: i32) -> bool {
    if !active() {
        return false;
    }
    let mut i = lock(&INPUT);
    i.pointer = i.face.clamp((i.pointer.0 + dx as f32 * 0.7, i.pointer.1 + dy as f32 * 0.7));
    true
}

/// A message of the title's window. Returns whether a program took it.
#[cfg(windows)]
pub fn window_message(
    hwnd: windows_sys::Win32::Foundation::HWND,
    message: u32,
    wparam: usize,
    lparam: isize,
) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging as wm;
    if !active() {
        return false;
    }
    TITLE_WINDOW.store(hwnd as usize as u64, Ordering::Relaxed);
    let button = |button: Button, down: bool| {
        let bit = 1u8 << button as u8;
        let mut i = lock(&INPUT);
        if !down && i.buttons & bit == 0 {
            // Pressed before the program was open: play lets go of it.
            return false;
        }
        if down {
            i.buttons |= bit
        } else {
            i.buttons &= !bit
        }
        let at = i.pointer;
        drop(i);
        send(Cmd::Button(button, down, at));
        true
    };
    match message {
        wm::WM_LBUTTONDOWN | wm::WM_LBUTTONDBLCLK => button(Button::Left, true),
        wm::WM_LBUTTONUP => button(Button::Left, false),
        wm::WM_RBUTTONDOWN | wm::WM_RBUTTONDBLCLK => button(Button::Right, true),
        wm::WM_RBUTTONUP => button(Button::Right, false),
        wm::WM_MBUTTONDOWN | wm::WM_MBUTTONDBLCLK => button(Button::Middle, true),
        wm::WM_MBUTTONUP => button(Button::Middle, false),
        wm::WM_MOUSEWHEEL => {
            let at = lock(&INPUT).pointer;
            send(Cmd::Wheel(i32::from((wparam >> 16) as u16 as i16), at));
            true
        }
        // Escape and F12 leave the app (`drive`); F9 is the performance panel's.
        wm::WM_KEYDOWN if matches!(wparam, 0x1B | 0x78 | 0x7B) => true,
        wm::WM_KEYDOWN => {
            let (vk, again) = (wparam as u8, lparam & (1 << 30) != 0);
            {
                let mut i = lock(&INPUT);
                if again && !i.keys[usize::from(vk)] {
                    return true;
                }
                i.keys[usize::from(vk)] = true;
            }
            typed(vk, lparam).into_iter().for_each(send);
            true
        }
        wm::WM_KEYUP => {
            let vk = wparam as u8;
            if std::mem::replace(&mut lock(&INPUT).keys[usize::from(vk)], false) {
                send(Cmd::Key(vk, false));
                true
            } else {
                false
            }
        }
        wm::WM_CHAR | wm::WM_DEADCHAR => true,
        _ => false,
    }
}

/// What a key press sends. The program has no focus, so to it no Shift,
/// Ctrl or Caps Lock is ever down: text these change goes as characters, and
/// the usual editing shortcuts go as the messages they stand for.
#[cfg(windows)]
fn typed(vk: u8, lparam: isize) -> Vec<Cmd> {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardState, ToUnicode};
    let mut state = [0u8; 256];
    // SAFETY: room for the 256 keys.
    unsafe { GetKeyboardState(state.as_mut_ptr()) };
    let chars = |state: &[u8; 256]| {
        let mut out = [0u16; 8];
        // SAFETY: buffers of the sizes given. Flag 4: the keyboard's own
        // state (dead keys) is left alone.
        let n = unsafe {
            ToUnicode(
                u32::from(vk),
                (lparam >> 16) as u32 & 0xFF,
                state.as_ptr(),
                out.as_mut_ptr(),
                out.len() as i32,
                4,
            )
        };
        out[..n.clamp(0, 8) as usize].to_vec()
    };
    let down = |k: usize| state[k] & 0x80 != 0;
    let plain = chars(&[0; 256]);
    key_commands(vk, down(0x11) && !down(0x12), &plain, &chars(&state))
}

fn key_commands(vk: u8, ctrl: bool, plain: &[u16], now: &[u16]) -> Vec<Cmd> {
    if matches!(vk, 0x10 | 0x11 | 0x12 | 0x14 | 0x5B | 0x5C | 0xA0..=0xA5) {
        return Vec::new();
    }
    if ctrl {
        let edit = match vk {
            b'C' => Edit::Copy,
            b'X' => Edit::Cut,
            b'V' => Edit::Paste,
            b'Z' => Edit::Undo,
            b'A' => Edit::SelectAll,
            _ => return Vec::new(),
        };
        return vec![Cmd::Edit(edit)];
    }
    let is_text = |text: &[u16]| !text.is_empty() && text.iter().all(|&c| c >= 0x20 && c != 0x7F);
    if is_text(now) && now != plain {
        return now.iter().map(|&c| Cmd::Text(c)).collect();
    }
    vec![Cmd::Key(vk, true)]
}

fn file_name(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

// ---------------------------------------------------------------------------
// Pictures
// ---------------------------------------------------------------------------

/// Where a window of `size` goes in the picture: x, y, width, height. `at` is
/// its corner from the main window's, `scale` the main window's. One too
/// large is made smaller, and one past an edge is moved in: the program
/// thinks it has a whole screen for its dialogs.
fn fit(
    face: Face,
    size: (u32, u32),
    at: (i32, i32),
    scale: f32,
    origin: (f32, f32),
) -> (u32, u32, u32, u32) {
    let scale = scale
        .min(face.w as f32 / size.0 as f32)
        .min(face.area as f32 / size.1 as f32);
    let w = ((size.0 as f32 * scale).round() as u32).clamp(1, face.w);
    let h = ((size.1 as f32 * scale).round() as u32).clamp(1, face.area);
    let x = (origin.0 + at.0 as f32 * scale)
        .round()
        .clamp(0.0, (face.w - w) as f32) as u32;
    let y = (origin.1 + at.1 as f32 * scale)
        .round()
        .clamp(face.top as f32, (face.top + face.area - h) as f32) as u32;
    (x, y, w, h)
}

/// The main window's scale and corner: as large as fits, in the middle.
fn fit_main(face: Face, size: (u32, u32)) -> (f32, (f32, f32)) {
    let scale = (face.w as f32 / size.0 as f32).min(face.area as f32 / size.1 as f32);
    let left = (face.w as f32 - size.0 as f32 * scale) / 2.0;
    let top = face.top as f32 + (face.area as f32 - size.1 as f32 * scale) / 2.0;
    (scale, (left.max(0.0), top.max(face.top as f32)))
}

/// For each pixel `to` a side has, the source pixels it covers and their
/// share (of 256): the mean when smaller, a blend of two when larger.
fn shares(from: usize, to: usize) -> Vec<(usize, Vec<u32>)> {
    let ratio = from as f32 / to as f32;
    (0..to)
        .map(|i| {
            let (start, end) = if ratio >= 1.0 {
                (i as f32 * ratio, (i + 1) as f32 * ratio)
            } else {
                let middle = (i as f32 + 0.5) * ratio;
                (middle - 0.5, middle + 0.5)
            };
            let (start, end) = (start.max(0.0), end.min(from as f32));
            let first = (start.floor() as usize).min(from - 1);
            let last = (end.ceil() as usize).clamp(first + 1, from);
            let span = (end - start).max(1e-6);
            let mut part: Vec<u32> = (first..last)
                .map(|p| {
                    let cover = (end.min((p + 1) as f32) - start.max(p as f32)).max(0.0);
                    (cover / span * 256.0).round() as u32
                })
                .collect();
            // Rounding is made up on the largest, so that flat colour stays as it is.
            let sum: u32 = part.iter().sum();
            if let Some(most) = part.iter_mut().max() {
                *most = (*most + 256).saturating_sub(sum);
            }
            (first, part)
        })
        .collect()
}

/// Draws `source` (4 bytes a pixel; `bgr`: as Windows has them) scaled into
/// the rectangle `to` of `canvas`, within `clip` (both x, y, width, height);
/// with `over`, by its alpha, which its colours were multiplied by.
#[allow(clippy::too_many_arguments)]
fn place(
    canvas: &mut [[u8; 4]],
    canvas_w: u32,
    to: (u32, u32, u32, u32),
    clip: (u32, u32, u32, u32),
    source: &[u8],
    sw: usize,
    sh: usize,
    bgr: bool,
    over: bool,
) {
    let (x, y, w, h) = to;
    if sw == 0 || sh == 0 || w == 0 || h == 0 || source.len() < sw * sh * 4 {
        return;
    }
    let order = if bgr { [2, 1, 0, 3] } else { [0, 1, 2, 3] };
    let (columns, rows) = (shares(sw, w as usize), shares(sh, h as usize));
    // Each source row is made narrow once; a row of the picture uses the last few.
    let mut narrow: std::collections::VecDeque<(usize, Vec<[u32; 4]>)> = Default::default();
    for (dy, (first, part)) in rows.iter().enumerate() {
        let py = y + dy as u32;
        while narrow.front().is_some_and(|(r, _)| r < first) {
            narrow.pop_front();
        }
        for r in *first..first + part.len() {
            if narrow.back().is_some_and(|(have, _)| *have >= r) {
                continue;
            }
            let line = &source[r * sw * 4..(r + 1) * sw * 4];
            let made = columns
                .iter()
                .map(|(c, part)| {
                    let mut sum = [0u32; 4];
                    for (k, &s) in part.iter().enumerate() {
                        let p = &line[(c + k) * 4..(c + k) * 4 + 4];
                        for (out, &o) in sum.iter_mut().zip(&order) {
                            *out += u32::from(p[o]) * s;
                        }
                    }
                    sum
                })
                .collect();
            narrow.push_back((r, made));
        }
        if py < clip.1 || py >= clip.1 + clip.3 {
            continue;
        }
        for dx in 0..w {
            let px = x + dx;
            if px < clip.0 || px >= clip.0 + clip.2 {
                continue;
            }
            let mut sum = [0u32; 4];
            for ((_, line), &s) in narrow.iter().zip(part) {
                for (out, v) in sum.iter_mut().zip(line[dx as usize]) {
                    *out += v * s;
                }
            }
            let new = sum.map(|v| ((v + 0x8000) >> 16).min(255));
            let old = &mut canvas[(py * canvas_w + px) as usize];
            let through = if over { 255 - new[3] } else { 0 };
            for (old, new) in old.iter_mut().zip(&new[..3]) {
                *old = (new + u32::from(*old) * through / 255).min(255) as u8;
            }
        }
    }
}

/// The pointer: `#` its edge, `.` its inside.
const POINTER: [&str; 19] = [
    "#",
    "##",
    "#.#",
    "#..#",
    "#...#",
    "#....#",
    "#.....#",
    "#......#",
    "#.......#",
    "#........#",
    "#.........#",
    "#..........#",
    "#......#####",
    "#...#..#",
    "#..##..#",
    "#.#  #..#",
    "##   #..#",
    "#     #..#",
    "       ##",
];

fn draw_pointer(canvas: &mut [[u8; 4]], face: Face, (x, y): (f32, f32)) {
    let (left, top) = (x as usize, y as usize);
    // One and a half times its size: the phone is small on the screen.
    for dy in 0..POINTER.len() * 3 / 2 {
        let row = POINTER[dy * 2 / 3].as_bytes();
        for dx in 0..row.len() * 3 / 2 {
            let colour = match row[dx * 2 / 3] {
                b'#' => [0, 0, 0, 255],
                b'.' => [255, 255, 255, 255],
                _ => continue,
            };
            let (px, py) = (left + dx, top + dy);
            if px < face.w as usize && py < face.h as usize {
                canvas[py * face.w as usize + px] = colour;
            }
        }
    }
}

fn publish(face: Face, pixels: Pixels) {
    overlay::show_native_phone_pixels(Arc::new(pixels), face.sideways());
    FRAME.fetch_add(1, Ordering::AcqRel);
}

/// Text in place of the program's picture.
fn say(face: Face, title: &str, lines: &[&str]) {
    use overlay::{Band, Panel, Row, Span, Tone};
    let row = |band, text: &str, tone| Row {
        band,
        spans: vec![Span {
            column: 0,
            text: text.into(),
            tone,
        }],
    };
    let mut rows = vec![
        row(Band::Title, title, Tone::Heading),
        Row {
            band: Band::Rule,
            spans: vec![],
        },
    ];
    rows.extend(lines.iter().map(|l| row(Band::Plain, l, Tone::Text)));
    rows.push(Row {
        band: Band::Rule,
        spans: vec![],
    });
    rows.push(row(
        Band::Plain,
        "Esc, F12 or B: back to the phone",
        Tone::Dim,
    ));
    overlay::show_native_phone(Panel { columns: 46, rows }, None, face.sideways());
    FRAME.fetch_add(1, Ordering::AcqRel);
}

#[cfg(not(windows))]
mod work {
    pub(super) fn run(rx: &super::Receiver<super::Cmd>) {
        while rx.recv().is_ok() {}
    }
}

// ---------------------------------------------------------------------------
// The program and its windows. Everything below runs on one thread, so a
// program that hangs holds up its own picture and nothing else.
// ---------------------------------------------------------------------------

#[cfg(windows)]
mod work {
    use super::*;
    use std::collections::{HashMap, HashSet};
    use std::ffi::c_void;
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, HANDLE, HWND, POINT, RECT};
    use windows_sys::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
    use windows_sys::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, ClientToScreen, CreateCompatibleDC, CreateDIBSection,
        DIB_RGB_COLORS, DeleteDC, DeleteObject, EnumDisplayMonitors, GdiFlush, GetMonitorInfoW,
        HBITMAP, HDC, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITORINFO, MapWindowPoints,
        MonitorFromWindow, SelectObject,
    };
    use windows_sys::Win32::Storage::Xps::PrintWindow;
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOBOBJECT_BASIC_PROCESS_ID_LIST,
        JobObjectBasicProcessIdList, QueryInformationJobObject,
    };
    use windows_sys::Win32::System::Threading as th;
    use windows_sys::Win32::UI::HiDpi::{
        DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForMonitor, GetWindowDpiAwarenessContext,
        MDT_EFFECTIVE_DPI, SetThreadDpiAwarenessContext,
    };
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetDoubleClickTime, INPUT, INPUT_MOUSE, MAPVK_VK_TO_VSC_EX, MapVirtualKeyW, SendInput,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging as wm;

    /// Between two looks at the pointer; a picture is taken at every other one.
    const TICK: Duration = Duration::from_millis(16);
    const NO_WINDOW: Duration = Duration::from_secs(30);
    /// How long a program that was running before may take to give a new
    /// window of its own before the one it has is shown.
    const OWN_WINDOW_FIRST: Duration = Duration::from_secs(3);
    const LAYERS: usize = 6;

    struct Handle(HANDLE);
    impl Drop for Handle {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: ours, closed once.
                unsafe { CloseHandle(self.0) };
            }
        }
    }

    /// A program started from the phone, open on it or left running.
    struct Program {
        app: ExeApp,
        job: Handle,
        process: Handle,
        started: Instant,
        /// The windows there were before it started.
        before: Arc<HashSet<isize>>,
        main: isize,
        placed: isize,
        /// Placed in front, on another screen than the title's (`stage`).
        staged: bool,
        /// Windows that were there when it was, or were put in front since.
        raised: HashSet<isize>,
        /// When it was placed, until its size was seen to once more.
        settle: Option<Instant>,
        lost: Option<Instant>,
    }
    impl Drop for Program {
        fn drop(&mut self) {
            hide::unwatch(self.job.0 as isize);
        }
    }

    /// A window's picture, kept to take the next one into.
    struct Surface {
        dc: HDC,
        bitmap: HBITMAP,
        old: *mut c_void,
        bits: *mut u8,
        size: (u32, u32),
        last: Vec<u8>,
    }
    impl Drop for Surface {
        fn drop(&mut self) {
            // SAFETY: made together in `new`, on this thread.
            unsafe {
                SelectObject(self.dc, self.old);
                DeleteObject(self.bitmap);
                DeleteDC(self.dc);
            }
        }
    }
    impl Surface {
        fn new(size: (u32, u32)) -> Option<Surface> {
            // SAFETY: plain GDI calls; every failure is checked.
            unsafe {
                let dc = CreateCompatibleDC(std::ptr::null_mut());
                if dc.is_null() {
                    return None;
                }
                let mut info: BITMAPINFO = std::mem::zeroed();
                info.bmiHeader = BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: size.0 as i32,
                    biHeight: -(size.1 as i32),
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    ..std::mem::zeroed()
                };
                let mut bits = std::ptr::null_mut();
                let bitmap = CreateDIBSection(
                    dc,
                    &info,
                    DIB_RGB_COLORS,
                    &mut bits,
                    std::ptr::null_mut(),
                    0,
                );
                if bitmap.is_null() || bits.is_null() {
                    DeleteDC(dc);
                    return None;
                }
                let old = SelectObject(dc, bitmap);
                Some(Surface {
                    dc,
                    bitmap,
                    old,
                    bits: bits.cast(),
                    size,
                    last: Vec::new(),
                })
            }
        }

        /// Takes `hwnd`'s picture; whether it is another than the last one.
        fn take(&mut self, hwnd: HWND) -> bool {
            const CLIENT_ONLY: u32 = 1;
            const FULL_CONTENT: u32 = 2;
            let _as = AsWindow::of(hwnd as isize);
            // SAFETY: a DC of ours; the bitmap has `size` pixels of 4 bytes.
            unsafe {
                if PrintWindow(hwnd, self.dc, CLIENT_ONLY | FULL_CONTENT) == 0 {
                    return false;
                }
                GdiFlush();
                let now =
                    std::slice::from_raw_parts(self.bits, (self.size.0 * self.size.1 * 4) as usize);
                if self.last == now {
                    return false;
                }
                self.last.clear();
                self.last.extend_from_slice(now);
            }
            true
        }
    }

    /// A window of the program in the picture, the main one first.
    struct Layer {
        hwnd: isize,
        at: (u32, u32, u32, u32),
        /// Its client area's size in the program's own pixels.
        size: (u32, u32),
    }

    #[derive(Default)]
    struct View {
        face: Face,
        surfaces: HashMap<isize, Surface>,
        layers: Vec<Layer>,
        /// The picture without the pointer.
        base: Pixels,
        shown: Option<(f32, f32)>,
        /// The window that got the last press: it gets the release too.
        grab: Option<isize>,
        buttons: usize,
        last_click: Option<(Instant, isize, (f32, f32))>,
        focus: isize,
        said: String,
        /// When a button, key or wheel was last passed on.
        last_input: Option<Instant>,
        access: access::Access,
    }

    impl View {
        fn say(&mut self, title: &str, lines: &[&str]) {
            let all = format!("{title}\n{}", lines.join("\n"));
            if self.said != all {
                self.said = all;
                self.base.clear();
                self.shown = None;
                self.layers.clear();
                say(self.face, title, lines);
            }
        }
    }

    fn hwnd(h: isize) -> HWND {
        h as HWND
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }

    /// While held, sizes and points are as the program itself has them: one
    /// that Windows enlarges by itself counts, and paints, its own pixels.
    struct AsWindow;
    impl AsWindow {
        fn of(h: isize) -> AsWindow {
            // SAFETY: this thread's own setting; none is set for a window that is gone.
            unsafe { SetThreadDpiAwarenessContext(GetWindowDpiAwarenessContext(hwnd(h))) };
            AsWindow
        }
    }
    impl Drop for AsWindow {
        fn drop(&mut self) {
            // SAFETY: as it was.
            unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        }
    }

    // --- processes ---------------------------------------------------------

    /// The full path of a process's program, in small letters.
    fn image_of(pid: u32) -> Option<String> {
        // SAFETY: the handle is closed; the buffer's length is given.
        unsafe {
            let process = Handle(th::OpenProcess(
                th::PROCESS_QUERY_LIMITED_INFORMATION,
                0,
                pid,
            ));
            if process.0.is_null() {
                return None;
            }
            let mut path = [0u16; 1024];
            let mut len = path.len() as u32;
            (th::QueryFullProcessImageNameW(process.0, 0, path.as_mut_ptr(), &mut len) != 0)
                .then(|| String::from_utf16_lossy(&path[..len as usize]).to_lowercase())
        }
    }

    /// The environment without what VOID set for itself.
    fn environment() -> Vec<u16> {
        use std::os::windows::ffi::OsStrExt;
        let ours = |name: &str| {
            let name = name.to_ascii_uppercase();
            ["VOID_", "LARP_", "RUST_"]
                .iter()
                .any(|p| name.starts_with(p))
        };
        let mut block: Vec<u16> = Vec::new();
        for (name, value) in std::env::vars_os().filter(|(name, _)| !ours(&name.to_string_lossy()))
        {
            block.extend(name.encode_wide());
            block.push(u16::from(b'='));
            block.extend(value.encode_wide());
            block.push(0);
        }
        // Web views in other programs are Chromium too (`command_line`).
        const WEB_VIEW: &str = "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS";
        if std::env::var_os(WEB_VIEW).is_none() {
            block.extend(format!("{WEB_VIEW}={KEEP_DRAWING}").encode_utf16());
            block.push(0);
        }
        block.push(0);
        block.push(0);
        block
    }

    /// Has Chromium draw windows that are covered.
    const KEEP_DRAWING: &str =
        "--disable-features=CalculateNativeWinOcclusion --disable-backgrounding-occluded-windows";

    /// Browsers and Electron programs stop drawing a window that is covered,
    /// as it is behind the title: this tells them not to.
    fn chromium(path: &std::path::Path) -> bool {
        const MARK: &str = "chrome_100_percent.pak";
        let Some(dir) = path.parent() else {
            return false;
        };
        dir.join(MARK).is_file()
            || std::fs::read_dir(dir).is_ok_and(|all| {
                all.flatten()
                    .take(64)
                    .any(|e| e.path().join(MARK).is_file())
            })
    }

    fn command_line(app: &ExeApp) -> String {
        let mut line = format!("\"{}\"", app.path);
        if chromium(std::path::Path::new(&app.path)) {
            line.push(' ');
            line.push_str(KEEP_DRAWING);
        }
        if !app.args.is_empty() {
            line.push(' ');
            line.push_str(&app.args);
        }
        line
    }

    fn start(app: &ExeApp) -> Result<Program, String> {
        if !std::path::Path::new(&app.path).is_file() {
            return Err("The program is not there any more".into());
        }
        let before = Arc::new(handles());
        // From its first window on, none is seen anywhere but on the phone.
        hide::start();
        let (path, mut line) = (wide(&app.path), wide(&command_line(app)));
        let dir = std::path::Path::new(&app.path)
            .parent()
            .map(|d| wide(&d.to_string_lossy()));
        let environment = environment();
        // SAFETY: strings end in 0 and outlive the calls; handles are kept or closed.
        unsafe {
            let mut startup: th::STARTUPINFOW = std::mem::zeroed();
            startup.cb = size_of::<th::STARTUPINFOW>() as u32;
            startup.dwFlags = th::STARTF_USESHOWWINDOW | th::STARTF_FORCEOFFFEEDBACK;
            startup.wShowWindow = wm::SW_SHOWNOACTIVATE as u16;
            let mut made: th::PROCESS_INFORMATION = std::mem::zeroed();
            // Not in the job VOID may be in, where that job lets go of it.
            for flags in [th::CREATE_BREAKAWAY_FROM_JOB, 0] {
                if th::CreateProcessW(
                    path.as_ptr(),
                    line.as_mut_ptr(),
                    std::ptr::null(),
                    std::ptr::null(),
                    0,
                    flags | th::CREATE_SUSPENDED | th::CREATE_UNICODE_ENVIRONMENT,
                    environment.as_ptr().cast(),
                    dir.as_ref().map_or(std::ptr::null(), |d| d.as_ptr()),
                    &startup,
                    &mut made,
                ) != 0
                {
                    break;
                }
                let error = GetLastError();
                if error == 5 && flags != 0 {
                    continue;
                }
                return Err(match error {
                    740 => "It needs administrator rights; the phone can't open it".into(),
                    5 => "Windows did not let VOID open it".into(),
                    193 | 216 => "It is not a program this Windows can run".into(),
                    e => format!("Windows error {e} when opening it"),
                });
            }
            // The job only counts the processes the program starts in turn;
            // it ends none of them.
            let job = Handle(CreateJobObjectW(std::ptr::null(), std::ptr::null()));
            if job.0.is_null() || AssignProcessToJobObject(job.0, made.hProcess) == 0 {
                tracing::warn!(
                    error = GetLastError(),
                    "VOID phone: program runs without a job; only its first process is followed"
                );
            }
            hide::watch(hide::Watch::new(
                app,
                job.0 as isize,
                made.dwProcessId,
                &before,
            ));
            th::ResumeThread(made.hThread);
            CloseHandle(made.hThread);
            Ok(Program {
                app: app.clone(),
                job,
                process: Handle(made.hProcess),
                started: Instant::now(),
                before,
                main: 0,
                placed: 0,
                staged: false,
                raised: HashSet::new(),
                settle: None,
                lost: None,
            })
        }
    }

    impl Program {
        fn pids(&self) -> HashSet<u32> {
            // SAFETY: a process handle of ours.
            pids_of(self.job.0, unsafe { th::GetProcessId(self.process.0) })
        }

        fn ended(&self) -> Option<u32> {
            // SAFETY: a process handle of ours.
            unsafe {
                if th::WaitForSingleObject(self.process.0, 0) != 0 {
                    return None;
                }
                let mut code = 0;
                th::GetExitCodeProcess(self.process.0, &mut code);
                Some(code)
            }
        }
    }

    /// The processes in `job`, and `first`.
    fn pids_of(job: HANDLE, first: u32) -> HashSet<u32> {
        #[repr(C)]
        struct List {
            head: JOBOBJECT_BASIC_PROCESS_ID_LIST,
            more: [usize; 255],
        }
        let mut out = HashSet::new();
        // SAFETY: the size of the buffer is given; the ids follow each
        // other from the header's array on.
        unsafe {
            out.insert(first);
            let mut list: List = std::mem::zeroed();
            if !job.is_null() {
                QueryInformationJobObject(
                    job,
                    JobObjectBasicProcessIdList,
                    (&raw mut list).cast(),
                    size_of::<List>() as u32,
                    std::ptr::null_mut(),
                );
                let first = (&raw const list.head.ProcessIdList).cast::<usize>();
                for i in 0..(list.head.NumberOfProcessIdsInList as usize).min(256) {
                    out.insert(first.add(i).read() as u32);
                }
            }
        }
        out.remove(&0);
        out
    }

    // --- windows -----------------------------------------------------------

    #[derive(Clone)]
    struct Window {
        hwnd: isize,
        pid: u32,
        owned: bool,
        tool: bool,
        titled: bool,
        /// The client area on the screen.
        client: RECT,
    }

    fn client(h: HWND) -> Option<RECT> {
        let mut r = RECT::default();
        let mut p = POINT::default();
        // SAFETY: out parameters; a window gone by now gives an error.
        unsafe {
            if wm::GetClientRect(h, &mut r) == 0 || ClientToScreen(h, &mut p) == 0 {
                return None;
            }
        }
        Some(RECT {
            left: p.x,
            top: p.y,
            right: p.x + r.right,
            bottom: p.y + r.bottom,
        })
    }

    fn size(r: &RECT) -> (u32, u32) {
        (
            (r.right - r.left).max(0) as u32,
            (r.bottom - r.top).max(0) as u32,
        )
    }

    /// Every window there is, hidden ones too: one may show only later.
    fn handles() -> HashSet<isize> {
        unsafe extern "system" fn each(h: HWND, all: isize) -> i32 {
            // SAFETY: `all` is the set below, for the time of the call.
            unsafe { (*(all as *mut HashSet<isize>)).insert(h as isize) };
            1
        }
        let mut all: HashSet<isize> = HashSet::new();
        // SAFETY: the callback runs within this call.
        unsafe { wm::EnumWindows(Some(each), (&raw mut all) as isize) };
        all
    }

    /// The windows that show, the one in front first; none of VOID's.
    fn windows() -> Vec<Window> {
        unsafe extern "system" fn each(h: HWND, all: isize) -> i32 {
            // SAFETY: `all` is the vector below, for the time of the call.
            unsafe {
                let all = &mut *(all as *mut Vec<Window>);
                if wm::IsWindowVisible(h) == 0 {
                    return 1;
                }
                let mut pid = 0;
                wm::GetWindowThreadProcessId(h, &mut pid);
                if pid == 0 || pid == th::GetCurrentProcessId() {
                    return 1;
                }
                let mut cloaked = 0u32;
                DwmGetWindowAttribute(h, DWMWA_CLOAKED as u32, (&raw mut cloaked).cast(), 4);
                if cloaked != 0 {
                    return 1;
                }
                if let Some(client) = client(h) {
                    all.push(Window {
                        hwnd: h as isize,
                        pid,
                        owned: !wm::GetWindow(h, wm::GW_OWNER).is_null(),
                        tool: hide::made_as(h as isize)
                            .unwrap_or_else(|| wm::GetWindowLongPtrW(h, wm::GWL_EXSTYLE))
                            as u32
                            & wm::WS_EX_TOOLWINDOW
                            != 0,
                        titled: wm::GetWindowTextLengthW(h) > 0,
                        client,
                    });
                }
            }
            1
        }
        let mut all: Vec<Window> = Vec::new();
        // SAFETY: the callback runs within this call.
        unsafe { wm::EnumWindows(Some(each), (&raw mut all) as isize) };
        all
    }

    /// The windows that are `program`'s: of its processes; else, where it
    /// handed over to one that ran before (one copy at a time, or a stub of
    /// Windows' for a Store app), of that.
    fn own_windows(program: &Program) -> Vec<Window> {
        let all = windows();
        let pids = program.pids();
        let own: Vec<Window> = all
            .iter()
            .filter(|w| pids.contains(&w.pid))
            .cloned()
            .collect();
        if own.iter().any(is_main) {
            return own;
        }
        // It runs in a process that is not its alone: one of Windows' has the
        // windows of all Store apps, and a browser has the user's others. Only
        // its window counts, with the menus and dialogs of that.
        let mut main_pid = 0;
        // SAFETY: any window value may be asked about; an out parameter of ours.
        let there = program.main != 0
            && unsafe { wm::GetWindowThreadProcessId(hwnd(program.main), &mut main_pid) } != 0;
        if there {
            return all
                .into_iter()
                .filter(|w| {
                    // SAFETY: any window value may be asked about.
                    let root = unsafe { wm::GetAncestor(hwnd(w.hwnd), wm::GA_ROOTOWNER) } as isize;
                    let frame = class_of(w.hwnd) == STORE_FRAME;
                    goes_with(
                        w,
                        (program.main, main_pid),
                        root,
                        program.before.contains(&w.hwnd),
                        frame,
                    )
                })
                .collect();
        }
        // It had a window and closed it: it may open another, but no window
        // the user had before becomes the program's.
        let had_one = program.main != 0 || program.started.elapsed() < OWN_WINDOW_FIRST;
        let file = File::of(&program.app.path);
        let mut images: HashMap<u32, Option<String>> = HashMap::new();
        all.into_iter()
            .filter(|w| {
                let image = images.entry(w.pid).or_insert_with(|| image_of(w.pid));
                let Some(image) = image.as_deref() else {
                    return false;
                };
                let new = !program.before.contains(&w.hwnd);
                if new {
                    file.hands_over_to(image) && (image == file.path || program.main == 0)
                } else {
                    image == file.path && !had_one
                }
            })
            .collect()
    }

    /// What is known of a program by its file.
    #[derive(Clone)]
    struct File {
        path: String,
        stem: String,
        of_windows: bool,
    }
    impl File {
        fn of(path: &str) -> File {
            let path = path.to_lowercase().replace('/', "\\");
            let stem = file_name(&path).trim_end_matches(".exe").to_owned();
            let of_windows = std::env::var("SystemRoot")
                .is_ok_and(|r| path.starts_with(&format!("{}\\", r.to_lowercase())));
            File {
                path,
                stem,
                of_windows,
            }
        }

        /// Whether the program may show its window in a process of `image`:
        /// another copy of it, or for a stub of Windows' the Store app.
        fn hands_over_to(&self, image: &str) -> bool {
            image == self.path
                || self.of_windows
                    && (file_name(image).trim_end_matches(".exe") == self.stem
                        || file_name(image) == "applicationframehost.exe")
        }
    }

    /// The class of Windows' own menus.
    const MENU: &str = "#32768";

    /// The class of the windows Store apps are shown in.
    const STORE_FRAME: &str = "ApplicationFrameWindow";

    /// Whether `w` goes with the window `main` (and its process) of a program
    /// that shares its process: `root` is the window `w` belongs to in the end.
    fn goes_with(w: &Window, main: (isize, u32), root: isize, before: bool, frame: bool) -> bool {
        w.hwnd == main.0
            || !frame
                && (root == main.0 || root == w.hwnd && w.pid == main.1 && !before && !w.titled)
    }

    fn is_main(w: &Window) -> bool {
        let (width, height) = size(&w.client);
        !w.owned && !w.tool && width >= 32 && height >= 32
    }

    /// The title's window: where messages came from it, else our largest.
    fn title_window() -> HWND {
        let known = TITLE_WINDOW.load(Ordering::Relaxed) as isize;
        // SAFETY: any window value may be asked about.
        if known != 0 && unsafe { wm::IsWindow(hwnd(known)) } != 0 {
            return hwnd(known);
        }
        unsafe extern "system" fn each(h: HWND, best: isize) -> i32 {
            // SAFETY: `best` is the pair below, for the time of the call.
            unsafe {
                let best = &mut *(best as *mut (isize, u64));
                let mut pid = 0;
                wm::GetWindowThreadProcessId(h, &mut pid);
                let mut r = RECT::default();
                if pid == th::GetCurrentProcessId()
                    && wm::IsWindowVisible(h) != 0
                    && wm::GetWindowRect(h, &mut r) != 0
                {
                    let (w, high) = size(&r);
                    let area = u64::from(w) * u64::from(high);
                    if area > best.1 {
                        *best = (h as isize, area);
                    }
                }
            }
            1
        }
        let mut best = (0isize, 0u64);
        // SAFETY: the callback runs within this call.
        unsafe { wm::EnumWindows(Some(each), (&raw mut best) as isize) };
        if best.0 != 0 {
            TITLE_WINDOW.store(best.0 as usize as u64, Ordering::Relaxed);
        }
        hwnd(best.0)
    }

    /// Where the program's window can be in front of all others: on a screen
    /// the title is not on. Chromium stops drawing a window that others cover
    /// (it goes by their places, so a transparent one draws where nothing
    /// covers it), and a browser that ran before was not told otherwise
    /// (`KEEP_DRAWING`). `must`: over the title too, where that has the only
    /// screen.
    fn stage(title: HWND, must: bool) -> Option<(HMONITOR, RECT)> {
        unsafe extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, all: isize) -> i32 {
            // SAFETY: `all` is the list below, for the time of the call.
            unsafe {
                let mut info: MONITORINFO = std::mem::zeroed();
                info.cbSize = size_of::<MONITORINFO>() as u32;
                if GetMonitorInfoW(m, &mut info) != 0 {
                    (*(all as *mut Vec<(HMONITOR, RECT)>)).push((m, info.rcWork));
                }
            }
            1
        }
        let mut all: Vec<(HMONITOR, RECT)> = Vec::new();
        // SAFETY: the callback runs within this call.
        unsafe {
            EnumDisplayMonitors(
                std::ptr::null_mut(),
                std::ptr::null(),
                Some(each),
                (&raw mut all) as isize,
            )
        };
        if title.is_null() {
            return None;
        }
        // SAFETY: any window value may be asked about.
        let titles = unsafe { MonitorFromWindow(title, MONITOR_DEFAULTTONEAREST) };
        let area = |r: &RECT| u64::from(size(r).0) * u64::from(size(r).1);
        let other = all
            .iter()
            .filter(|(m, _)| *m != titles)
            .max_by_key(|(_, r)| area(r));
        other.or_else(|| all.iter().find(|_| must)).copied()
    }

    /// Hides the program's window everywhere but on the phone, puts it where
    /// it goes on drawing (`stage`) or behind the title, and gives it the
    /// phone's shape where it can change size.
    fn put(program: &mut Program, w: &Window) {
        let h = hwnd(w.hwnd);
        let first = program.placed != w.hwnd;
        if first {
            hide::hide(w.hwnd, !program.before.contains(&w.hwnd), false);
        }
        // SAFETY: calls on a window that may go at any time: they fail then.
        unsafe {
            if wm::IsZoomed(h) != 0 || wm::IsIconic(h) != 0 {
                let mut now: wm::WINDOWPLACEMENT = std::mem::zeroed();
                now.length = size_of::<wm::WINDOWPLACEMENT>() as u32;
                wm::GetWindowPlacement(h, &mut now);
                now.showCmd = wm::SW_SHOWNOACTIVATE as u32;
                now.flags = 0;
                wm::SetWindowPlacement(h, &now);
            }
            let mut flags = wm::SWP_NOACTIVATE | wm::SWP_ASYNCWINDOWPOS;
            let (mut x, mut y, mut width, mut height) = (0, 0, 0, 0);
            let title = title_window();
            let mut over = RECT::default();
            let there = !title.is_null() && wm::GetWindowRect(title, &mut over) != 0;
            // (One that can't be hidden goes behind the title.)
            let stage = if hide::keep(w.hwnd) {
                stage(title, class_of(w.hwnd).starts_with("Chrome_WidgetWin_"))
            } else {
                None
            };
            let (mut after, mut dpi) = (wm::HWND_BOTTOM, 0);
            if let Some((screen, area)) = stage {
                (x, y) = (area.left, area.top);
                (after, dpi) = (wm::HWND_TOPMOST, dpi_of(screen));
            } else if there {
                // (Sent to the bottom from here, some windows stay in front.)
                (x, y) = (over.left.max(-30000), over.top.max(-30000));
                (after, dpi) = (title, screen_dpi(title));
            } else {
                flags |= wm::SWP_NOMOVE;
            }
            program.staged = stage.is_some();
            let style = wm::GetWindowLongPtrW(h, wm::GWL_STYLE) as u32;
            let (mut outer, mut inner) = (RECT::default(), RECT::default());
            if style & wm::WS_THICKFRAME != 0
                && wm::GetWindowRect(h, &mut outer) != 0
                && wm::GetClientRect(h, &mut inner) != 0
            {
                let wanted =
                    wanted_size(&program.app, if dpi != 0 { dpi } else { screen_dpi(h) });
                let ((ow, oh), (iw, ih)) = (size(&outer), size(&inner));
                width = (wanted.0 + ow.saturating_sub(iw)) as i32;
                height = (wanted.1 + oh.saturating_sub(ih)) as i32;
            } else {
                flags |= wm::SWP_NOSIZE;
            }
            if wm::SetWindowPos(h, after, x, y, width, height, flags) == 0 {
                tracing::warn!(
                    error = GetLastError(),
                    "VOID phone: the program's window can't be placed (does it run as administrator?)"
                );
            }
        }
        // A window that came from a screen of another scale sizes itself anew
        // as it arrives: it is asked once more.
        program.settle = first.then(Instant::now);
        program.placed = w.hwnd;
    }

    /// The scale of the screen `h` is on. (The window's own says 96 for a
    /// program Windows enlarges by itself, though it is enlarged all the same.)
    fn screen_dpi(h: HWND) -> u32 {
        // SAFETY: any window value may be asked about.
        dpi_of(unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) })
    }

    fn dpi_of(screen: HMONITOR) -> u32 {
        let (mut x, mut y) = (0, 0);
        // SAFETY: out parameters of ours.
        unsafe { GetDpiForMonitor(screen, MDT_EFFECTIVE_DPI, &mut x, &mut y) };
        x.max(96)
    }

    /// The client size a window gets: the picture's area at the app's zoom.
    fn wanted_size(app: &ExeApp, dpi: u32) -> (u32, u32) {
        let (face, zoom) = (Face::of(app.sideways), app.zoom);
        let scale = |v: u32| {
            (f64::from(v) * 100.0 / f64::from(zoom.max(1)) * f64::from(dpi.max(96)) / 96.0).round()
                as u32
        };
        (scale(face.w), scale(face.area))
    }

    /// Sends windows of the program that came up over the title behind it.
    fn keep_behind(all: &[Window]) {
        let title = title_window();
        if title.is_null() {
            return;
        }
        // SAFETY: walks the windows from the title's on to the front.
        unsafe {
            let mut above = HashSet::new();
            let mut h = title;
            while above.len() < 512 {
                h = wm::GetWindow(h, wm::GW_HWNDPREV);
                if h.is_null() || !above.insert(h as isize) {
                    break;
                }
            }
            if !all.iter().any(|w| above.contains(&w.hwnd)) {
                return;
            }
            // All of them, the front one first: they keep their order.
            let mut after = title;
            for w in all {
                let flags = wm::SWP_NOACTIVATE
                    | wm::SWP_ASYNCWINDOWPOS
                    | wm::SWP_NOMOVE
                    | wm::SWP_NOSIZE
                    | wm::SWP_NOOWNERZORDER;
                wm::SetWindowPos(hwnd(w.hwnd), after, 0, 0, 0, 0, flags);
                after = hwnd(w.hwnd);
            }
        }
    }

    /// Puts what the program opened since (menus) in front of its window,
    /// which is in front of all others itself (`stage`).
    fn raise(program: &mut Program, main: &Window, all: &[Window]) {
        // SAFETY: calls on a window that may go at any time: they fail then.
        unsafe {
            if wm::GetWindowLongPtrW(hwnd(main.hwnd), wm::GWL_EXSTYLE) as u32 & wm::WS_EX_TOPMOST
                == 0
            {
                let flags =
                    wm::SWP_NOACTIVATE | wm::SWP_ASYNCWINDOWPOS | wm::SWP_NOMOVE | wm::SWP_NOSIZE;
                wm::SetWindowPos(hwnd(main.hwnd), wm::HWND_TOPMOST, 0, 0, 0, 0, flags);
            }
        }
        for w in all.iter().rev().filter(|w| w.hwnd != main.hwnd) {
            if program.raised.insert(w.hwnd) {
                let flags = wm::SWP_NOACTIVATE
                    | wm::SWP_ASYNCWINDOWPOS
                    | wm::SWP_NOMOVE
                    | wm::SWP_NOSIZE
                    | wm::SWP_NOOWNERZORDER;
                // SAFETY: a call on a window that may go at any time: it fails then.
                unsafe { wm::SetWindowPos(hwnd(w.hwnd), wm::HWND_TOPMOST, 0, 0, 0, 0, flags) };
            }
        }
        // (Handles are used anew, a menu's every time.)
        program.raised.retain(|h| all.iter().any(|w| w.hwnd == *h));
    }

    /// Gives the title the focus back where the program took it by starting,
    /// or for a click or key of the phone's. (At any other time the user went
    /// to the program's window.)
    fn keep_focus(view: &View, program: &Program) {
        let title = title_window();
        let ours = view
            .last_input
            .is_some_and(|t| t.elapsed() < Duration::from_secs(2));
        if title.is_null() {
            return;
        }
        // SAFETY: plain window calls.
        unsafe {
            let front = wm::GetForegroundWindow();
            let mut pid = 0;
            wm::GetWindowThreadProcessId(front, &mut pid);
            // (Nobody goes to a window that is not seen.)
            if hide::made_as(front as isize).is_some()
                || (ours || program.started.elapsed() < Duration::from_secs(10))
                    && program.pids().contains(&pid)
            {
                wm::SetForegroundWindow(title);
                if wm::GetForegroundWindow() == front {
                    // Refused: Windows allows it to who had the last input.
                    // That can be a mouse that did not move.
                    let mut none: INPUT = std::mem::zeroed();
                    none.r#type = INPUT_MOUSE;
                    SendInput(1, &none, size_of::<INPUT>() as i32);
                    wm::SetForegroundWindow(title);
                }
            }
        }
    }

    // --- hiding ---

    /// The program's windows are on the phone alone: everywhere else they are
    /// fully transparent, let clicks through, and are in neither the taskbar
    /// nor Alt+Tab. (Not cloaked, minimized or off the screens: then many stop
    /// drawing. Pictures of a window do not have its transparency.)
    ///
    /// What was hidden is written to `hidden-windows.txt` beside the App
    /// Maker's registry. When the title is gone, whatever way, the launcher
    /// closes these windows or gives them back (`phone_windows.rs` there).
    mod hide {
        use super::*;
        use windows::Win32::Foundation::HWND as Hwnd;
        use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};

        const OURS: isize =
            (wm::WS_EX_LAYERED | wm::WS_EX_TRANSPARENT | wm::WS_EX_TOOLWINDOW) as isize;

        /// A hidden window as it was.
        #[derive(Clone)]
        struct Was {
            pid: u32,
            ex: isize,
            /// Colour key, alpha and flags, where it was layered.
            layer: Option<(u32, u8, u32)>,
            place: Option<wm::WINDOWPLACEMENT>,
            /// Opened for the phone; else it was the user's before.
            own: bool,
            /// Taken for the program's before its window was found.
            guess: bool,
        }

        /// A program whose new windows are hidden as they are made.
        pub(super) struct Watch {
            job: isize,
            first: u32,
            file: File,
            before: Arc<HashSet<isize>>,
            /// Until its window is known (or it was let go).
            since: Option<Instant>,
            main: (isize, u32),
        }
        impl Watch {
            pub(super) fn new(
                app: &ExeApp,
                job: isize,
                first: u32,
                before: &Arc<HashSet<isize>>,
            ) -> Watch {
                Watch {
                    job,
                    first,
                    file: File::of(&app.path),
                    before: Arc::clone(before),
                    since: Some(Instant::now()),
                    main: (0, 0),
                }
            }
        }

        static HIDDEN: Mutex<Option<HashMap<isize, Was>>> = Mutex::new(None);
        static WATCHED: Mutex<Vec<Watch>> = Mutex::new(Vec::new());

        fn with<T>(f: impl FnOnce(&mut HashMap<isize, Was>) -> T) -> T {
            f(lock(&HIDDEN).get_or_insert_default())
        }

        pub(super) fn watch(w: Watch) {
            lock(&WATCHED).push(w);
        }

        pub(super) fn unwatch(job: isize) {
            lock(&WATCHED).retain(|w| w.job != job);
        }

        /// The user has the program's window back: it is not hidden again as
        /// it is shown.
        pub(super) fn let_go(job: isize) {
            if let Some(w) = lock(&WATCHED).iter_mut().find(|w| w.job == job) {
                (w.main, w.since) = ((0, 0), None);
            }
        }

        /// The extended style a hidden window had before.
        pub(super) fn made_as(h: isize) -> Option<isize> {
            with(|all| all.get(&h).map(|w| w.ex))
        }

        /// The program's window is known: what else was hidden for it, and is
        /// not its, is given back.
        pub(super) fn found(job: isize, main: isize, pid: u32, own: &HashSet<isize>) {
            if let Some(w) = lock(&WATCHED).iter_mut().find(|w| w.job == job) {
                (w.main, w.since) = ((main, pid), None);
            }
            let guessed: Vec<isize> = with(|all| {
                all.iter()
                    .filter(|(_, w)| w.guess)
                    .map(|(h, _)| *h)
                    .collect()
            });
            for h in guessed {
                // SAFETY: any window value may be asked about.
                if own.contains(&h)
                    || unsafe { wm::GetAncestor(hwnd(h), wm::GA_ROOTOWNER) } as isize == main
                {
                    with(|all| {
                        if let Some(w) = all.get_mut(&h) {
                            w.guess = false;
                        }
                    });
                    save();
                } else {
                    show(h);
                }
            }
        }

        /// Hides `h`. Styles are set by messages to its thread, so no lock is
        /// held meanwhile.
        pub(super) fn hide(h: isize, own: bool, guess: bool) {
            let win = hwnd(h);
            // SAFETY: calls on a window that may go at any time: they fail then.
            unsafe {
                let mut pid = 0;
                if wm::GetWindowThreadProcessId(win, &mut pid) == 0 {
                    return;
                }
                if !with(|all| all.contains_key(&h)) {
                    let ex = wm::GetWindowLongPtrW(win, wm::GWL_EXSTYLE);
                    let mut place: wm::WINDOWPLACEMENT = std::mem::zeroed();
                    place.length = size_of::<wm::WINDOWPLACEMENT>() as u32;
                    let place =
                        (!own && wm::GetWindowPlacement(win, &mut place) != 0).then_some(place);
                    with(|all| {
                        all.insert(
                            h,
                            Was {
                                pid,
                                ex,
                                layer: layer(win),
                                place,
                                own,
                                guess,
                            },
                        );
                    });
                    // At once: it may be about to be drawn.
                    keep_or_cover(h);
                    save();
                    if wm::IsWindowVisible(win) != 0 {
                        taskbar(h);
                    }
                }
            }
            keep_or_cover(h);
        }

        /// The layer `win` was given as a whole. None too for one that paints
        /// its own transparency: that can't be changed from outside.
        fn layer(win: HWND) -> Option<(u32, u8, u32)> {
            let (mut key, mut alpha, mut flags) = (0, 0, 0);
            // SAFETY: out parameters of ours.
            (unsafe { wm::GetLayeredWindowAttributes(win, &mut key, &mut alpha, &mut flags) } != 0)
                .then_some((key, alpha, flags))
        }

        /// Hides `h` again where the program undid a part of it. Not every
        /// window lets itself be made transparent: WPF takes that back at
        /// once, and some paint their own transparency. False then.
        pub(super) fn keep(h: isize) -> bool {
            if made_as(h).is_none() {
                return true;
            }
            let win = hwnd(h);
            // SAFETY: calls on a window that may go at any time: they fail then.
            unsafe {
                let mut ex = wm::GetWindowLongPtrW(win, wm::GWL_EXSTYLE);
                let mut paints_its_own =
                    ex & wm::WS_EX_LAYERED as isize != 0 && layer(win).is_none();
                if paints_its_own && class_of(h) == MENU {
                    // Only while Windows fades the menu in.
                    ex &= !(wm::WS_EX_LAYERED as isize);
                    wm::SetWindowLongPtrW(win, wm::GWL_EXSTYLE, ex);
                    paints_its_own = false;
                }
                let want = (ex | OURS) & !(wm::WS_EX_APPWINDOW as isize);
                if ex != want {
                    wm::SetWindowLongPtrW(win, wm::GWL_EXSTYLE, want);
                }
                if !paints_its_own
                    && layer(win)
                        .is_none_or(|(_, alpha, flags)| alpha != 0 || flags & wm::LWA_ALPHA == 0)
                {
                    return wm::SetLayeredWindowAttributes(win, 0, 0, wm::LWA_ALPHA) != 0;
                }
                !paints_its_own
            }
        }

        /// Hides `h`, or puts it behind the title where it can't be hidden.
        fn keep_or_cover(h: isize) {
            let win = hwnd(h);
            // SAFETY: calls on a window that may go at any time: they fail then.
            unsafe {
                if keep(h) || !wm::GetWindow(win, wm::GW_OWNER).is_null() {
                    return;
                }
                let title = title_window();
                let mut over = RECT::default();
                if !title.is_null() && wm::GetWindowRect(title, &mut over) != 0 {
                    let flags = wm::SWP_NOACTIVATE | wm::SWP_NOSIZE | wm::SWP_ASYNCWINDOWPOS;
                    wm::SetWindowPos(
                        win,
                        title,
                        over.left.max(-30000),
                        over.top.max(-30000),
                        0,
                        0,
                        flags,
                    );
                }
            }
        }

        /// Gives `h` back as it was.
        pub(super) fn show(h: isize) {
            let Some(was) = with(|all| all.remove(&h)) else {
                return;
            };
            let win = hwnd(h);
            // SAFETY: calls on a window that may go at any time: they fail then.
            unsafe {
                let seen = wm::IsWindowVisible(win) != 0;
                // Shown anew, it gets its place in the taskbar again.
                if seen {
                    wm::ShowWindow(win, wm::SW_HIDE);
                }
                match was.layer {
                    Some((key, alpha, flags)) => {
                        wm::SetLayeredWindowAttributes(win, key, alpha, flags)
                    }
                    None => wm::SetLayeredWindowAttributes(win, 0, 255, wm::LWA_ALPHA),
                };
                wm::SetWindowLongPtrW(win, wm::GWL_EXSTYLE, was.ex);
                let front = if was.ex & wm::WS_EX_TOPMOST as isize != 0 {
                    wm::HWND_TOPMOST
                } else {
                    wm::HWND_NOTOPMOST
                };
                wm::SetWindowPos(
                    win,
                    front,
                    0,
                    0,
                    0,
                    0,
                    wm::SWP_NOACTIVATE | wm::SWP_NOMOVE | wm::SWP_NOSIZE,
                );
                if let Some(mut place) = was.place {
                    if place.showCmd == wm::SW_SHOWNORMAL as u32 {
                        place.showCmd = wm::SW_SHOWNOACTIVATE as u32;
                    } else if place.showCmd == wm::SW_SHOWMINIMIZED as u32 {
                        place.showCmd = wm::SW_SHOWMINNOACTIVE as u32;
                    }
                    wm::SetWindowPlacement(win, &place);
                } else if seen {
                    wm::ShowWindow(win, wm::SW_SHOWNOACTIVATE);
                }
            }
            save();
        }

        /// Takes `h` off the taskbar.
        fn taskbar(h: isize) {
            use windows::Win32::System::Com::{
                CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
            };
            use windows::Win32::UI::Shell::{ITaskbarList, TaskbarList};
            // SAFETY: COM on this thread, for as long as it lives.
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                if let Ok(bar) =
                    CoCreateInstance::<_, ITaskbarList>(&TaskbarList, None, CLSCTX_INPROC_SERVER)
                {
                    let _ = bar.HrInit();
                    let _ = bar.DeleteTab(Hwnd(h as *mut c_void));
                }
            }
        }

        /// One line a window; read by the launcher's `phone_windows.rs`.
        fn save() {
            let file = std::env::var_os("VOID_APPS_PATH")
                .map(std::path::PathBuf::from)
                .and_then(|p| p.parent().map(|d| d.join("hidden-windows.txt")));
            let Some(file) = file else { return };
            let text: String = with(|all| {
                // SAFETY: any window value may be asked about.
                all.retain(|&h, _| unsafe { wm::IsWindow(hwnd(h)) } != 0);
                all.iter()
                    .map(|(h, w)| {
                        let (key, alpha, flags) = w.layer.unwrap_or((0, 255, wm::LWA_ALPHA));
                        let (show, r) = w
                            .place
                            .map_or((0, RECT::default()), |p| (p.showCmd, p.rcNormalPosition));
                        let own = u8::from(w.own && !w.guess);
                        format!(
                            "{h} {} {} {own} {key} {alpha} {flags} {show} {} {} {} {}\n",
                            w.pid, w.ex, r.left, r.top, r.right, r.bottom
                        )
                    })
                    .collect()
            });
            let done = if text.is_empty() {
                std::fs::remove_file(&file)
            } else {
                std::fs::write(&file, text)
            };
            if let Err(error) = done
                && error.kind() != std::io::ErrorKind::NotFound
            {
                tracing::warn!(%error, "VOID phone: hidden windows not noted for the launcher");
            }
        }

        /// Starts to hear of new windows.
        pub(super) fn start() {
            static ONCE: OnceLock<()> = OnceLock::new();
            ONCE.get_or_init(|| {
                let (tx, ready) = std::sync::mpsc::channel();
                let made = std::thread::Builder::new().name("larp-phone-hide".into()).spawn(move || {
                    const CREATE: u32 = 0x8000;
                    const SHOW: u32 = 0x8002;
                    const UNCLOAKED: u32 = 0x8018;
                    // Told on this thread, not in the program; not of our own windows.
                    const FLAGS: u32 = 0x0002;
                    // SAFETY: this thread's own setting, and hooks that live as long as it.
                    unsafe {
                        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
                        let new = SetWinEventHook(CREATE, SHOW, None, Some(event), 0, 0, FLAGS);
                        let uncloaked = SetWinEventHook(UNCLOAKED, UNCLOAKED, None, Some(event), 0, 0, FLAGS);
                        if new.is_invalid() || uncloaked.is_invalid() {
                            tracing::warn!("VOID phone: not told of new windows; they may be seen for a moment");
                        }
                        let _ = tx.send(());
                        let mut m: wm::MSG = std::mem::zeroed();
                        while wm::GetMessageW(&mut m, std::ptr::null_mut(), 0, 0) > 0 {
                            wm::DispatchMessageW(&m);
                        }
                    }
                });
                if made.is_ok() {
                    let _ = ready.recv_timeout(Duration::from_secs(1));
                }
            });
        }

        unsafe extern "system" fn event(
            _: HWINEVENTHOOK,
            _: u32,
            win: Hwnd,
            object: i32,
            child: i32,
            _: u32,
            _: u32,
        ) {
            if object == 0 && child == 0 && !win.is_invalid() {
                new_window(win.0 as isize);
            }
        }

        fn new_window(h: isize) {
            if made_as(h).is_some() {
                return keep_or_cover(h);
            }
            let win = hwnd(h);
            let mut pid = 0;
            // SAFETY: questions about a window that may be gone.
            let root = unsafe {
                if wm::GetAncestor(win, wm::GA_PARENT) != wm::GetDesktopWindow()
                    || wm::GetWindowThreadProcessId(win, &mut pid) == 0
                {
                    return;
                }
                wm::GetAncestor(win, wm::GA_ROOTOWNER) as isize
            };
            // Whether it is a program's, and whether that is a guess.
            let whose = {
                let all = lock(&WATCHED);
                all.iter().find_map(|w| {
                    if pids_of(w.job as HANDLE, w.first).contains(&pid)
                        || w.main.0 != 0 && root == w.main.0
                    {
                        return Some(false);
                    }
                    let open =
                        w.since.is_some_and(|t| t.elapsed() < NO_WINDOW) && !w.before.contains(&h);
                    (open && image_of(pid).is_some_and(|i| w.file.hands_over_to(&i)))
                        .then_some(true)
                })
            };
            if let Some(guess) = whose
                && !matches!(&*class_of(h), "IME" | "MSCTFIME UI")
            {
                hide(h, true, guess);
            }
        }
    }

    // --- pictures ----------------------------------------------------------

    /// Takes the pictures of the program's windows; makes the one shown anew
    /// where one changed.
    fn take(view: &mut View, main: &Window, all: &[Window]) {
        let main_size = size(&main.client);
        if main_size.0 == 0 || main_size.1 == 0 || main_size.0 > 8192 || main_size.1 > 8192 {
            return;
        }
        let face = view.face;
        let (scale, origin) = fit_main(face, main_size);
        // The main window, then those in front of it, the front one last.
        let front = all.iter().position(|w| w.hwnd == main.hwnd).unwrap_or(0);
        let mut order = vec![main];
        order.extend(all[..front].iter().rev().filter(|w| {
            let (width, height) = size(&w.client);
            (w.owned || w.pid == main.pid)
                && width > 1
                && height > 1
                && width <= 8192
                && height <= 8192
        }));
        order.truncate(LAYERS);
        let layers: Vec<Layer> = order
            .iter()
            .map(|w| {
                let at = (
                    w.client.left - main.client.left,
                    w.client.top - main.client.top,
                );
                let own = {
                    let _as = AsWindow::of(w.hwnd);
                    client(hwnd(w.hwnd)).map_or((0, 0), |r| size(&r))
                };
                Layer {
                    hwnd: w.hwnd,
                    at: fit(face, size(&w.client), at, scale, origin),
                    size: own,
                }
            })
            .filter(|l| l.size.0 > 0 && l.size.1 > 0)
            .collect();
        let mut changed = view.base.is_empty()
            || layers.len() != view.layers.len()
            || layers
                .iter()
                .zip(&view.layers)
                .any(|(a, b)| (a.hwnd, a.at, a.size) != (b.hwnd, b.at, b.size));
        view.surfaces
            .retain(|h, s| layers.iter().any(|l| l.hwnd == *h && l.size == s.size));
        for l in &layers {
            // SAFETY: any window value may be asked about.
            if unsafe { wm::IsHungAppWindow(hwnd(l.hwnd)) } != 0 {
                continue;
            }
            if let std::collections::hash_map::Entry::Vacant(e) = view.surfaces.entry(l.hwnd) {
                let Some(new) = Surface::new(l.size) else {
                    continue;
                };
                e.insert(new);
            }
            if let Some(s) = view.surfaces.get_mut(&l.hwnd) {
                changed |= s.take(hwnd(l.hwnd));
            }
        }
        view.layers = layers;
        if !changed {
            return;
        }
        let mut base = std::mem::take(&mut view.base);
        base.clear();
        base.resize((face.w * face.h) as usize, BACK);
        for (k, l) in view.layers.iter().enumerate() {
            if let Some(s) = view.surfaces.get(&l.hwnd) {
                // Shadows and round corners of what is in front; a plain
                // window has no alpha at all.
                let over = k > 0 && s.last.iter().skip(3).step_by(4).any(|&a| a != 0);
                place(
                    &mut base,
                    face.w,
                    l.at,
                    (0, face.top, face.w, face.area),
                    &s.last,
                    l.size.0 as usize,
                    l.size.1 as usize,
                    true,
                    over,
                );
            }
        }
        view.base = base;
        view.shown = None;
        view.said.clear();
    }

    // --- input -------------------------------------------------------------

    /// The point of the picture in the client area of the window there.
    fn at(view: &View, (x, y): (f32, f32)) -> Option<(isize, POINT)> {
        let inside = |l: &&Layer| {
            let (lx, ly, w, h) = l.at;
            x >= lx as f32 && y >= ly as f32 && x < (lx + w) as f32 && y < (ly + h) as f32
        };
        let l = view.layers.iter().rev().find(inside)?;
        let part = |v: f32, from: u32, len: u32, size: u32| {
            ((v - from as f32) * size as f32 / len as f32) as i32
        };
        Some((
            l.hwnd,
            POINT {
                x: part(x, l.at.0, l.at.2, l.size.0),
                y: part(y, l.at.1, l.at.3, l.size.1),
            },
        ))
    }

    /// The control of `top` at `p`, and `p` in it.
    fn control(top: isize, mut p: POINT) -> (isize, POINT) {
        let mut h = hwnd(top);
        // SAFETY: window calls on values that may be gone: they fail then.
        unsafe {
            for _ in 0..32 {
                let child = child_at(h, p);
                if child.is_null() {
                    break;
                }
                MapWindowPoints(h, child, &mut p, 1);
                h = child;
            }
        }
        (h as isize, p)
    }

    /// The front child of `h` at `p` that takes clicks. (Windows' own search
    /// finds nothing in a window that is hidden as ours are. It also stops at
    /// a frame around controls, which are its brothers.)
    fn child_at(h: HWND, p: POINT) -> HWND {
        let at = on_screen(h as isize, p);
        // SAFETY: window calls on values that may be gone: they fail then.
        unsafe {
            let mut child = wm::GetWindow(h, wm::GW_CHILD);
            for _ in 0..4096 {
                if child.is_null() {
                    break;
                }
                let style = wm::GetWindowLongPtrW(child, wm::GWL_STYLE) as u32;
                let ex = wm::GetWindowLongPtrW(child, wm::GWL_EXSTYLE) as u32;
                let mut r = RECT::default();
                if style & (wm::WS_VISIBLE | wm::WS_DISABLED) == wm::WS_VISIBLE
                    && ex & wm::WS_EX_TRANSPARENT == 0
                    && wm::GetWindowRect(child, &mut r) != 0
                    && (r.left..r.right).contains(&at.x)
                    && (r.top..r.bottom).contains(&at.y)
                    && !is_group_box(child)
                {
                    return child;
                }
                child = wm::GetWindow(child, wm::GW_HWNDNEXT);
            }
        }
        std::ptr::null_mut()
    }

    fn is_group_box(h: HWND) -> bool {
        class_of(h as isize).eq_ignore_ascii_case("button")
            // SAFETY: any window value may be asked about.
            && unsafe { wm::GetWindowLongPtrW(h, wm::GWL_STYLE) } & 0xF == 7
    }

    /// `p` of the client area of `h`, in its own pixels, in the screen's.
    fn as_screen(h: isize, p: POINT) -> (i32, i32) {
        let own = {
            let _as = AsWindow::of(h);
            client(hwnd(h)).map(|r| size(&r))
        };
        match (own, client(hwnd(h))) {
            (Some((w, high)), Some(r)) if w > 0 && high > 0 => {
                let real = size(&r);
                (
                    r.left + (p.x as i64 * real.0 as i64 / w as i64) as i32,
                    r.top + (p.y as i64 * real.1 as i64 / high as i64) as i32,
                )
            }
            _ => (p.x, p.y),
        }
    }

    fn post(h: isize, message: u32, wparam: usize, lparam: isize) {
        // SAFETY: posting to a window that is gone fails.
        unsafe { wm::PostMessageW(hwnd(h), message, wparam, lparam) };
    }

    fn pair(p: POINT) -> isize {
        ((p.y as u16 as u32) << 16 | u32::from(p.x as u16)) as isize
    }

    fn on_screen(h: isize, mut p: POINT) -> POINT {
        // SAFETY: an out parameter of ours.
        unsafe { ClientToScreen(hwnd(h), &mut p) };
        p
    }

    /// A menu follows points of the screen, wherever its message goes.
    fn point_for(top: isize, h: isize, p: POINT) -> isize {
        let menu = class_of(top) == "#32768";
        pair(if menu { on_screen(h, p) } else { p })
    }

    fn mouse(view: &mut View, to: (f32, f32), button: Option<(Button, bool)>) {
        let Some((top, p)) = at(view, to) else { return };
        if access::needed(top) {
            if let Some((Button::Left, false)) = button {
                view.access.go(top, access::Do::Click(as_screen(top, p)));
            }
            return;
        }
        let _as = AsWindow::of(top);
        let (h, p) = match view.grab {
            // SAFETY: any window value may be asked about.
            Some(grab) if unsafe { wm::IsWindow(hwnd(grab)) } != 0 => {
                let mut screen = on_screen(top, p);
                // SAFETY: from the screen to a window; an out parameter of ours.
                unsafe { MapWindowPoints(std::ptr::null_mut(), hwnd(grab), &mut screen, 1) };
                (grab, screen)
            }
            _ => control(top, p),
        };
        let bit = |b: Button| match b {
            Button::Left => 0x01,
            Button::Right => 0x02,
            Button::Middle => 0x10,
        };
        let point = point_for(top, h, p);
        let Some((b, down)) = button else {
            post(h, wm::WM_MOUSEMOVE, view.buttons, point);
            return;
        };
        if down {
            view.buttons |= bit(b);
            view.grab = Some(h);
            view.focus = h;
        } else {
            view.buttons &= !bit(b);
            if view.buttons == 0 {
                view.grab = None;
            }
        }
        let double = down && b == Button::Left && {
            let now = Instant::now();
            // SAFETY: plain questions about a window's class and the system.
            let (within, takes) = unsafe {
                (
                    Duration::from_millis(GetDoubleClickTime().into()),
                    wm::GetClassLongPtrW(hwnd(h), wm::GCL_STYLE) as u32 & wm::CS_DBLCLKS != 0,
                )
            };
            let twice = takes
                && view.last_click.is_some_and(|(t, on, (x, y))| {
                    now - t <= within && on == h && (x - to.0).abs() < 8.0 && (y - to.1).abs() < 8.0
                });
            view.last_click = (!twice).then_some((now, h, to));
            twice
        };
        let message = match (b, down) {
            (Button::Left, true) if double => wm::WM_LBUTTONDBLCLK,
            (Button::Left, true) => wm::WM_LBUTTONDOWN,
            (Button::Left, false) => wm::WM_LBUTTONUP,
            (Button::Right, true) => wm::WM_RBUTTONDOWN,
            (Button::Right, false) => wm::WM_RBUTTONUP,
            (Button::Middle, true) => wm::WM_MBUTTONDOWN,
            (Button::Middle, false) => wm::WM_MBUTTONUP,
        };
        if down {
            post(h, wm::WM_MOUSEMOVE, view.buttons & !bit(b), point);
        }
        post(h, message, view.buttons, point);
    }

    /// The window that has the keys, as the program sees it.
    fn focus(view: &View, main: isize) -> isize {
        let of = |h: isize| {
            // SAFETY: the structure's size is given.
            unsafe {
                let mut info: wm::GUITHREADINFO = std::mem::zeroed();
                info.cbSize = size_of::<wm::GUITHREADINFO>() as u32;
                let thread = wm::GetWindowThreadProcessId(hwnd(h), std::ptr::null_mut());
                (thread != 0 && wm::GetGUIThreadInfo(thread, &mut info) != 0).then_some(info)
            }
        };
        let front = view.layers.last().map_or(main, |l| l.hwnd);
        let info = of(front).or_else(|| of(main));
        if let Some(menu) = info
            .as_ref()
            .map(|i| i.hwndMenuOwner)
            .filter(|h| !h.is_null())
        {
            return menu as isize;
        }
        if let Some(focus) = info.map(|i| i.hwndFocus).filter(|h| !h.is_null()) {
            return focus as isize;
        }
        // SAFETY: any window value may be asked about.
        if view.focus != 0 && unsafe { wm::IsWindow(hwnd(view.focus)) } != 0 {
            view.focus
        } else {
            front
        }
    }

    fn input(view: &mut View, program: &Program, cmd: Cmd) {
        if view.layers.is_empty() {
            return;
        }
        if !matches!(cmd, Cmd::Wake) {
            view.last_input = Some(Instant::now());
        }
        // WPF has no keys either while another program is in front.
        let front = view.layers.last().map_or(0, |l| l.hwnd);
        if access::is_wpf(front) {
            let text = match cmd {
                Cmd::Text(c) => Some(access::Do::Type(c)),
                Cmd::Key(vk, true) => access::text_of(vk).map(access::Do::Type),
                Cmd::Edit(Edit::Paste) => Some(access::Do::Paste),
                Cmd::Key(..) | Cmd::Edit(_) => None,
                _ => Some(access::Do::Nothing),
            };
            match text {
                Some(access::Do::Nothing) => {}
                Some(text) => return view.access.go(front, text),
                None => return,
            }
        }
        match cmd {
            Cmd::Wake => {}
            Cmd::Button(b, down, at) => mouse(view, at, Some((b, down))),
            Cmd::Wheel(delta, to) => {
                if let Some((top, p)) = at(view, to) {
                    if access::needed(top) {
                        view.access
                            .go(top, access::Do::Scroll(as_screen(top, p), delta));
                        return;
                    }
                    let in_its_pixels = AsWindow::of(top);
                    let inner = p;
                    let (h, p) = control(top, p);
                    if class_of(top).starts_with("Chrome_WidgetWin_") {
                        // Chromium drops a wheel's turn where another window
                        // covers it, as the title always does.
                        drop(in_its_pixels);
                        view.access
                            .go(top, access::Do::Scroll(as_screen(top, inner), delta));
                        return;
                    }
                    let wparam = ((delta as i16 as u16 as usize) << 16) | view.buttons;
                    post(h, wm::WM_MOUSEWHEEL, wparam, pair(on_screen(h, p)));
                }
            }
            Cmd::Key(vk, down) => {
                // SAFETY: a table lookup.
                let scan = unsafe { MapVirtualKeyW(vk.into(), MAPVK_VK_TO_VSC_EX) };
                let extended = scan >> 8 != 0 || matches!(vk, 0x21..=0x28 | 0x2D | 0x2E);
                let mut lparam = 1 | (scan & 0xFF) << 16 | u32::from(extended) << 24;
                if !down {
                    lparam |= 3 << 30;
                }
                let message = if down { wm::WM_KEYDOWN } else { wm::WM_KEYUP };
                post(
                    focus(view, program.main),
                    message,
                    vk.into(),
                    lparam as i32 as isize,
                );
            }
            Cmd::Text(c) => post(focus(view, program.main), wm::WM_CHAR, c.into(), 1),
            Cmd::Edit(edit) => {
                const EM_SETSEL: u32 = 0xB1;
                let (message, wparam, lparam) = match edit {
                    Edit::Copy => (wm::WM_COPY, 0, 0),
                    Edit::Cut => (wm::WM_CUT, 0, 0),
                    Edit::Paste => (wm::WM_PASTE, 0, 0),
                    Edit::Undo => (wm::WM_UNDO, 0, 0),
                    Edit::SelectAll => (EM_SETSEL, 0, -1),
                };
                post(focus(view, program.main), message, wparam, lparam);
            }
        }
    }

    fn class_of(h: isize) -> String {
        let mut name = [0u16; 64];
        // SAFETY: the buffer's length is given.
        let n = unsafe { wm::GetClassNameW(hwnd(h), name.as_mut_ptr(), name.len() as i32) };
        String::from_utf16_lossy(&name[..n.max(0) as usize])
    }

    /// Programs that take no posted clicks, worked as a screen reader does:
    /// the control under the pointer is found and told what to do (UI
    /// Automation). On a thread of its own: a control may answer only once
    /// the dialog it opened is closed.
    mod access {
        use super::*;
        use std::sync::atomic::AtomicBool;
        use windows::Win32::Foundation::HWND as Hwnd;
        use windows::Win32::System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
        };
        use windows::Win32::UI::Accessibility as ui;
        use windows::core::{BSTR, Interface, Result};

        #[derive(Clone, Copy, Debug)]
        pub(super) enum Do {
            Nothing,
            Click((i32, i32)),
            Scroll((i32, i32), i32),
            Type(u16),
            Paste,
        }

        #[derive(Default)]
        pub(super) struct Access {
            to: Option<(Sender<(isize, Do)>, Arc<AtomicBool>, Instant)>,
        }

        impl Access {
            pub(super) fn go(&mut self, top: isize, what: Do) {
                // One still at work after a while waits for a dialog: leave
                // it there and go on with another.
                let stuck = self.to.as_ref().is_some_and(|(_, busy, since)| {
                    busy.load(Ordering::Acquire) && since.elapsed() > Duration::from_millis(700)
                });
                if stuck {
                    self.to = None;
                }
                if self.to.is_none() {
                    let (tx, rx) = std::sync::mpsc::channel();
                    let busy = Arc::new(AtomicBool::new(false));
                    let mine = Arc::clone(&busy);
                    let made = std::thread::Builder::new()
                        .name("larp-phone-access".into())
                        .spawn(move || serve(&rx, &mine));
                    if made.is_err() {
                        return;
                    }
                    self.to = Some((tx, busy, Instant::now()));
                }
                if let Some((tx, busy, since)) = &mut self.to {
                    if !busy.swap(true, Ordering::AcqRel) {
                        *since = Instant::now();
                    }
                    let _ = tx.send((top, what));
                }
            }
        }

        pub(super) fn is_wpf(h: isize) -> bool {
            class_of(h).starts_with("HwndWrapper[")
        }

        pub(super) fn needed(h: isize) -> bool {
            let class = class_of(h);
            class.starts_with("HwndWrapper[")
                || matches!(
                    &*class,
                    STORE_FRAME
                        | "Windows.UI.Core.CoreWindow"
                        | "WinUIDesktopWin32WindowClass"
                        | "Xaml_WindowedPopupClass"
                )
        }

        /// What a key types without Shift, for a text that takes no keys.
        pub(super) fn text_of(vk: u8) -> Option<u16> {
            use windows_sys::Win32::UI::Input::KeyboardAndMouse::ToUnicode;
            if vk == 0x08 {
                return Some(8);
            }
            let mut out = [0u16; 8];
            // SAFETY: buffers of the sizes given; flag 4 leaves dead keys alone.
            let n = unsafe {
                ToUnicode(
                    vk.into(),
                    MapVirtualKeyW(vk.into(), 0),
                    [0u8; 256].as_ptr(),
                    out.as_mut_ptr(),
                    8,
                    4,
                )
            };
            (n == 1 && out[0] >= 0x20 && out[0] != 0x7F).then_some(out[0])
        }

        fn serve(rx: &Receiver<(isize, Do)>, busy: &AtomicBool) {
            // SAFETY: this thread's own set-up, for as long as it lives.
            let made: Result<ui::IUIAutomation> = unsafe {
                SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                CoCreateInstance(&ui::CUIAutomation8, None, CLSCTX_INPROC_SERVER)
            };
            let all = match made {
                Ok(all) => all,
                Err(error) => {
                    tracing::warn!(%error, "VOID phone: no UI Automation; this program takes no clicks");
                    return;
                }
            };
            if let Ok(all) = all.cast::<ui::IUIAutomation2>() {
                // SAFETY: a setting of ours. A program that hangs is given up on.
                unsafe {
                    let _ = all.SetConnectionTimeout(1500);
                    // Setting the focus must not bring the program to the front.
                    let _ = all.SetAutoSetFocus(false);
                }
            }
            let mut text: Option<ui::IUIAutomationValuePattern> = None;
            while let Ok((top, what)) = rx.recv() {
                busy.store(true, Ordering::Release);
                // SAFETY: COM calls on interfaces that are held.
                if let Err(error) = unsafe { act(&all, top, what, &mut text) } {
                    tracing::debug!(%error, "VOID phone: a control did not answer");
                }
                busy.store(false, Ordering::Release);
            }
        }

        /// The elements under `p`, from the window in, the front one last.
        unsafe fn under(
            all: &ui::IUIAutomation,
            top: isize,
            p: POINT,
            want: &mut dyn FnMut(&ui::IUIAutomationElement) -> bool,
        ) -> Result<bool> {
            // SAFETY: as of the caller.
            unsafe {
                let ask = all.CreateCacheRequest()?;
                ask.AddProperty(ui::UIA_BoundingRectanglePropertyId)?;
                ask.AddProperty(ui::UIA_IsOffscreenPropertyId)?;
                let any = all.CreateTrueCondition()?;
                let root = all.ElementFromHandle(Hwnd(top as *mut c_void))?;
                let mut left = 1500u32;
                walk(&root, &any, &ask, p, want, &mut left, 0)
            }
        }

        /// Deepest first: the innermost element that does what is wanted.
        unsafe fn walk(
            at: &ui::IUIAutomationElement,
            any: &ui::IUIAutomationCondition,
            ask: &ui::IUIAutomationCacheRequest,
            p: POINT,
            want: &mut dyn FnMut(&ui::IUIAutomationElement) -> bool,
            left: &mut u32,
            depth: u32,
        ) -> Result<bool> {
            // SAFETY: as of the caller.
            unsafe {
                if depth < 100
                    && let Ok(inner) = at.FindAllBuildCache(ui::TreeScope_Children, any, ask)
                {
                    for k in (0..inner.Length()?).rev() {
                        let Ok(e) = inner.GetElement(k) else { continue };
                        let Ok(r) = e.CachedBoundingRectangle() else {
                            continue;
                        };
                        if p.x < r.left
                            || p.x >= r.right
                            || p.y < r.top
                            || p.y >= r.bottom
                            || e.CachedIsOffscreen().is_ok_and(|o| o.as_bool())
                        {
                            continue;
                        }
                        if *left == 0 {
                            return Ok(false);
                        }
                        *left -= 1;
                        if walk(&e, any, ask, p, want, left, depth + 1)? {
                            return Ok(true);
                        }
                    }
                }
                Ok(depth > 0 && want(at))
            }
        }

        unsafe fn pattern<T: Interface>(
            e: &ui::IUIAutomationElement,
            id: ui::UIA_PATTERN_ID,
        ) -> Option<T> {
            // SAFETY: as of the caller; the type is asked for.
            unsafe { e.GetCurrentPatternAs(id).ok() }
        }

        unsafe fn act(
            all: &ui::IUIAutomation,
            top: isize,
            what: Do,
            text: &mut Option<ui::IUIAutomationValuePattern>,
        ) -> Result<()> {
            // SAFETY: as of the caller.
            unsafe {
                match what {
                    Do::Nothing => {}
                    Do::Click(p) => {
                        *text = None;
                        under(all, top, POINT { x: p.0, y: p.1 }, &mut |e| click(e, text))?;
                    }
                    Do::Scroll(p, delta) => {
                        let mut notches = delta / 120;
                        if notches == 0 {
                            notches = delta.signum();
                        }
                        let chromium = class_of(top).starts_with("Chrome_WidgetWin_");
                        let mut turn = |e: &ui::IUIAutomationElement| {
                            let Some(scroll) = pattern::<ui::IUIAutomationScrollPattern>(
                                e,
                                ui::UIA_ScrollPatternId,
                            ) else {
                                return false;
                            };
                            if !scroll
                                .CurrentVerticallyScrollable()
                                .is_ok_and(|s| s.as_bool())
                            {
                                return false;
                            }
                            if chromium {
                                // Its steps run into each other: go to the place
                                // itself, an eighth of what is seen a notch.
                                let (Ok(now), Ok(seen)) = (
                                    scroll.CurrentVerticalScrollPercent(),
                                    scroll.CurrentVerticalViewSize(),
                                ) else {
                                    return false;
                                };
                                let by =
                                    f64::from(-notches) * 12.5 * seen / (100.0 - seen).max(0.01);
                                let _ = scroll.SetScrollPercent(
                                    ui::UIA_ScrollPatternNoScroll,
                                    (now + by).clamp(0.0, 100.0),
                                );
                                return true;
                            }
                            let step = if delta > 0 {
                                ui::ScrollAmount_SmallDecrement
                            } else {
                                ui::ScrollAmount_SmallIncrement
                            };
                            for _ in 0..notches.unsigned_abs().min(10) * 3 {
                                let _ = scroll.Scroll(ui::ScrollAmount_NoAmount, step);
                            }
                            true
                        };
                        let p = POINT { x: p.0, y: p.1 };
                        if !under(all, top, p, &mut turn)? && chromium {
                            // It tells of its page only once it was asked.
                            std::thread::sleep(Duration::from_millis(200));
                            under(all, top, p, &mut turn)?;
                        }
                    }
                    Do::Type(c) => {
                        if let Some(text) = text {
                            let mut now: Vec<u16> = text.CurrentValue()?.to_vec();
                            if c == 8 {
                                // A pair of units is one character.
                                if now.pop().is_some_and(|c| (0xDC00..0xE000).contains(&c)) {
                                    now.pop();
                                }
                            } else {
                                now.push(c);
                            }
                            text.SetValue(&BSTR::from_wide(&now))?;
                        }
                    }
                    Do::Paste => {
                        if let (Some(text), Some(more)) = (text, clipboard()) {
                            let mut now: Vec<u16> = text.CurrentValue()?.to_vec();
                            now.extend(more);
                            text.SetValue(&BSTR::from_wide(&now))?;
                        }
                    }
                }
            }
            Ok(())
        }

        /// Does what a click on `e` would; whether `e` takes clicks.
        unsafe fn click(
            e: &ui::IUIAutomationElement,
            text: &mut Option<ui::IUIAutomationValuePattern>,
        ) -> bool {
            // SAFETY: as of the caller.
            unsafe {
                if !e.CurrentIsEnabled().is_ok_and(|on| on.as_bool()) {
                    return false;
                }
                if let Some(value) =
                    pattern::<ui::IUIAutomationValuePattern>(e, ui::UIA_ValuePatternId)
                    && !value.CurrentIsReadOnly().is_ok_and(|r| r.as_bool())
                    && e.CurrentControlType().is_ok_and(|t| {
                        t == ui::UIA_EditControlTypeId || t == ui::UIA_DocumentControlTypeId
                    })
                {
                    *text = Some(value);
                    return true;
                }
                if let Some(x) =
                    pattern::<ui::IUIAutomationInvokePattern>(e, ui::UIA_InvokePatternId)
                {
                    return x.Invoke().is_ok();
                }
                if let Some(x) =
                    pattern::<ui::IUIAutomationTogglePattern>(e, ui::UIA_TogglePatternId)
                {
                    return x.Toggle().is_ok();
                }
                if let Some(x) = pattern::<ui::IUIAutomationExpandCollapsePattern>(
                    e,
                    ui::UIA_ExpandCollapsePatternId,
                ) {
                    let state = x.CurrentExpandCollapseState();
                    if state
                        .as_ref()
                        .is_ok_and(|s| *s != ui::ExpandCollapseState_LeafNode)
                    {
                        return if state.is_ok_and(|s| s == ui::ExpandCollapseState_Expanded) {
                            x.Collapse()
                        } else {
                            x.Expand()
                        }
                        .is_ok();
                    }
                }
                if let Some(x) = pattern::<ui::IUIAutomationSelectionItemPattern>(
                    e,
                    ui::UIA_SelectionItemPatternId,
                ) {
                    return x.Select().is_ok();
                }
                false
            }
        }

        /// The clipboard's text.
        fn clipboard() -> Option<Vec<u16>> {
            use windows_sys::Win32::System::DataExchange::{
                CloseClipboard, GetClipboardData, OpenClipboard,
            };
            use windows_sys::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
            const UNICODE_TEXT: u32 = 13;
            // SAFETY: the data is read within its size while it is locked.
            unsafe {
                if OpenClipboard(std::ptr::null_mut()) == 0 {
                    return None;
                }
                let data = GetClipboardData(UNICODE_TEXT);
                let mut out = None;
                if !data.is_null() {
                    let from = GlobalLock(data).cast::<u16>();
                    if !from.is_null() {
                        let all =
                            std::slice::from_raw_parts(from, (GlobalSize(data) / 2).min(65536));
                        out = Some(all.iter().copied().take_while(|&c| c != 0).collect());
                        GlobalUnlock(data);
                    }
                }
                CloseClipboard();
                out
            }
        }
    }

    // --- the thread --------------------------------------------------------

    /// The phone left the program: it goes on by itself, or is asked to close.
    fn leave(view: &mut View, program: &mut Program) {
        let to = lock(&INPUT).pointer;
        for (bit, b) in [
            (0x01, Button::Left),
            (0x02, Button::Right),
            (0x10, Button::Middle),
        ] {
            if view.buttons & bit != 0 {
                mouse(view, to, Some((b, false)));
            }
        }
        program.placed = 0;
        program.settle = None;
        if program.before.contains(&program.main) {
            // It was the user's before: back as it was.
            hide::let_go(program.job.0 as isize);
            hide::show(program.main);
        } else if program.app.close_on_leave && program.main != 0 {
            post(program.main, wm::WM_CLOSE, 0, 0);
        }
    }

    enum Next {
        Go,
        /// The program is gone: the phone goes back to its home screen.
        Gone,
    }

    /// One look at the program: its windows, their place and picture.
    fn look(view: &mut View, program: &mut Program, name: &str) -> Next {
        let all = own_windows(program);
        let main = all
            .iter()
            .find(|w| w.hwnd == program.main && is_main(w))
            .or_else(|| {
                all.iter().filter(|w| is_main(w)).max_by_key(|w| {
                    let (width, height) = size(&w.client);
                    (
                        !program.before.contains(&w.hwnd),
                        w.titled,
                        u64::from(width) * u64::from(height),
                    )
                })
            })
            .cloned();
        let Some(main) = main else {
            // SAFETY: any window value may be asked about.
            let hidden = program.main != 0 && unsafe { wm::IsWindow(hwnd(program.main)) } != 0;
            let since = *program.lost.get_or_insert_with(Instant::now);
            if hidden {
                if unsafe { wm::IsIconic(hwnd(program.main)) } == 0
                    && since.elapsed() > Duration::from_secs(2)
                {
                    view.say(
                        name,
                        &[
                            "The program hid its window.",
                            "Leave the app and open it again to start over.",
                        ],
                    );
                }
                return Next::Go;
            }
            if program.main != 0 {
                return if since.elapsed() > Duration::from_millis(1500) {
                    Next::Gone
                } else {
                    Next::Go
                };
            }
            let waited = program.started.elapsed();
            match program.ended() {
                Some(code) if waited > Duration::from_secs(8) && program.pids().len() <= 1 => {
                    let code = format!("It ended with code {code:#x}.");
                    view.say(
                        name,
                        &["The program closed without opening a window.", &code],
                    );
                }
                _ if waited > NO_WINDOW => view.say(
                    name,
                    &[
                        "The program runs, but shows no window.",
                        "The phone can only show programs with one.",
                    ],
                ),
                _ => view.say(name, &["Starting..."]),
            }
            return Next::Go;
        };
        program.lost = None;
        program.main = main.hwnd;
        if program.placed != main.hwnd {
            put(program, &main);
            program.raised = all.iter().map(|w| w.hwnd).collect();
            hide::found(
                program.job.0 as isize,
                main.hwnd,
                main.pid,
                &all.iter().map(|w| w.hwnd).collect(),
            );
        } else if program
            .settle
            .is_some_and(|t| t.elapsed() > Duration::from_millis(500))
        {
            put(program, &main);
        }
        for w in &all {
            hide::keep(w.hwnd);
        }
        if program.staged {
            raise(program, &main, &all);
        } else {
            keep_behind(&all);
        }
        keep_focus(view, program);
        take(view, &main, &all);
        Next::Go
    }

    fn show(view: &mut View) {
        if view.base.is_empty() {
            return;
        }
        let pointer = lock(&INPUT).pointer;
        if view.shown == Some(pointer) {
            return;
        }
        let moved = view.shown.replace(pointer).is_some();
        let mut picture = view.base.clone();
        draw_pointer(&mut picture, view.face, pointer);
        publish(view.face, picture);
        if moved {
            mouse(view, pointer, None);
        }
    }

    pub(super) fn run(rx: &Receiver<Cmd>) {
        // SAFETY: this thread's own setting: sizes are the screen's pixels.
        unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        let mut programs: Vec<Program> = Vec::new();
        let mut open: Option<(String, usize)> = None;
        let mut view = View::default();
        let mut failed: Option<(String, ExeApp, String)> = None;
        let mut turn = 0u32;
        let mut locked: Option<Instant> = None;
        let mut due = Instant::now();
        loop {
            let now = if ACTIVE.load(Ordering::Acquire) {
                larp_core::phone_apps::open_exe()
            } else {
                None
            };
            // The same program, only shown another way (a live push): it stays.
            if let (Some((id, k)), Some((new, _, exe))) = (&open, &now)
                && id == new
                && programs[*k].app != *exe
                && same_program(&programs[*k].app, exe)
            {
                programs[*k].app = exe.clone();
                programs[*k].placed = 0;
                view = View::default();
            }
            // Another app, another program for it, or none: leave this one.
            let same = match (&open, &now) {
                (Some((id, k)), Some((new, _, exe))) => id == new && programs[*k].app == *exe,
                (None, None) => true,
                _ => false,
            };
            if !same && let Some((_, k)) = open.take() {
                leave(&mut view, &mut programs[k]);
                view = View::default();
                programs.retain(|p| {
                    // SAFETY: any window value may be asked about.
                    p.ended().is_none() || p.main != 0 && unsafe { wm::IsWindow(hwnd(p.main)) } != 0
                });
            }
            let Some((id, name, exe)) = now else {
                // `drive` starts over, and wakes this thread, when one opens.
                ACTIVE.store(false, Ordering::Release);
                failed = None;
                unlock(&mut locked);
                view = View::default();
                // Nothing to do until an app opens.
                if rx.recv().is_err() {
                    return;
                }
                continue;
            };
            view.face = Face::of(exe.sideways);
            if open.is_none()
                && failed
                    .as_ref()
                    .is_none_or(|(at, app, _)| *at != id || *app != exe)
            {
                let k = programs.iter().position(|p| same_program(&p.app, &exe)).filter(|&k| {
                    let p = &programs[k];
                    // SAFETY: any window value may be asked about.
                    p.main != 0 && unsafe { wm::IsWindow(hwnd(p.main)) } != 0
                        || p.main == 0 && p.ended().is_none()
                });
                failed = None;
                match k {
                    Some(k) => {
                        programs[k].app = exe.clone();
                        open = Some((id.clone(), k));
                    }
                    None => {
                        programs.retain(|p| !same_program(&p.app, &exe));
                        view.say(&name, &["Starting..."]);
                        // While the title is in front, no program may take its place.
                        // SAFETY: undone by `unlock`.
                        if unsafe { wm::LockSetForegroundWindow(wm::LSFW_LOCK) } != 0 {
                            locked = Some(Instant::now());
                        }
                        match start(&exe) {
                            Ok(p) => {
                                programs.push(p);
                                open = Some((id.clone(), programs.len() - 1));
                            }
                            Err(why) => {
                                tracing::warn!(program = file_name(&exe.path), %why, "VOID phone: PC program did not start");
                                unlock(&mut locked);
                                failed = Some((id.clone(), exe.clone(), why));
                            }
                        }
                    }
                }
            }
            if locked.is_some_and(|t| t.elapsed() > Duration::from_secs(8)) {
                unlock(&mut locked);
            }
            if let Some((_, _, why)) = &failed {
                view.say(&name, &[why]);
            }
            if let Some((_, k)) = open {
                if turn.is_multiple_of(2)
                    && matches!(look(&mut view, &mut programs[k], &name), Next::Gone)
                {
                    tracing::info!(app = %name, "VOID phone: the program closed; back to the phone");
                    programs.remove(k);
                    open = None;
                    view = View::default();
                    larp_core::phone_apps::close_app();
                    continue;
                }
                show(&mut view);
            }
            turn = turn.wrapping_add(1);
            // Input goes out as it comes; the next look is due at the tick.
            // (Ticks are counted from each other: waits end late, by up to a
            // whole one.)
            due = (due + TICK).max(Instant::now() + Duration::from_millis(4));
            loop {
                match rx.recv_timeout(due.saturating_duration_since(Instant::now())) {
                    Ok(cmd) => {
                        if let Some((_, k)) = open {
                            input(&mut view, &programs[k], cmd);
                        }
                    }
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => break,
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
                }
            }
        }
    }

    /// Whether both start the same program; how it is shown may differ.
    fn same_program(a: &ExeApp, b: &ExeApp) -> bool {
        (&a.path, &a.args) == (&b.path, &b.args)
    }

    fn unlock(locked: &mut Option<Instant>) {
        if locked.take().is_some() {
            // SAFETY: undoes this process's own lock.
            unsafe { wm::LockSetForegroundWindow(wm::LSFW_UNLOCK) };
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn the_window_is_asked_for_at_the_zoom_and_the_screens_scale() {
            let app = |zoom, sideways| ExeApp {
                path: r"C:\a\b.exe".into(),
                args: String::new(),
                zoom,
                close_on_leave: false,
                sideways,
            };
            assert_eq!(wanted_size(&app(100, false), 96), (512, 956));
            assert_eq!(wanted_size(&app(200, false), 96), (256, 478));
            assert_eq!(wanted_size(&app(100, false), 192), (1024, 1912));
            assert_eq!(wanted_size(&app(100, true), 96), (1024, 512));
            assert_eq!(wanted_size(&app(200, true), 144), (768, 384));
            assert!(same_program(&app(100, false), &app(200, true)));
        }

        #[test]
        fn a_program_hands_over_only_to_itself_or_its_store_app() {
            let chrome = File::of("C:/Program Files/Google/Chrome/Application/Chrome.exe");
            assert!(chrome.hands_over_to(r"c:\program files\google\chrome\application\chrome.exe"));
            assert!(!chrome.hands_over_to(r"c:\other\chrome.exe"));
            assert!(!chrome.hands_over_to(r"c:\windows\system32\applicationframehost.exe"));
            let windows = std::env::var("SystemRoot").unwrap();
            let calc = File::of(&format!(r"{windows}\System32\calc.exe"));
            assert!(calc.hands_over_to(r"c:\program files\windowsapps\calculator\calc.exe"));
            assert!(calc.hands_over_to(r"c:\windows\system32\applicationframehost.exe"));
            assert!(!calc.hands_over_to(r"c:\windows\explorer.exe"));
        }

        #[test]
        fn only_its_own_windows_go_with_a_program_in_a_shared_process() {
            let w = |hwnd, pid, titled| Window {
                hwnd,
                pid,
                owned: false,
                tool: false,
                titled,
                client: RECT::default(),
            };
            let main = (10, 1);
            assert!(
                goes_with(&w(10, 1, true), main, 10, false, true),
                "the window itself"
            );
            assert!(
                goes_with(&w(11, 1, true), main, 10, false, false),
                "a dialog of it"
            );
            assert!(
                goes_with(&w(12, 1, false), main, 12, false, false),
                "a new menu"
            );
            assert!(
                !goes_with(&w(13, 1, true), main, 13, false, true),
                "another Store app opened later"
            );
            assert!(
                !goes_with(&w(14, 1, false), main, 14, false, true),
                "the same before it has a title"
            );
            assert!(
                !goes_with(&w(15, 1, true), main, 15, true, false),
                "the user's other browser window"
            );
            assert!(
                !goes_with(&w(17, 1, false), main, 15, false, false),
                "a menu of the user's other browser window"
            );
            assert!(
                !goes_with(&w(16, 2, false), main, 16, false, false),
                "another program"
            );
        }

        #[test]
        fn the_environment_has_none_of_voids_own() {
            let text = String::from_utf16_lossy(&environment()).to_uppercase();
            assert!(!text.split('\0').any(|v| v.starts_with("RUST_")
                || v.starts_with("VOID_")
                || v.starts_with("LARP_")));
            assert!(text.contains("SYSTEMROOT="));
            assert!(text.ends_with("\0\0"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scaling_keeps_flat_colour_and_the_means() {
        for (from, to) in [
            (700, 512),
            (400, 512),
            (512, 512),
            (3, 2),
            (1, 5),
            (4000, 7),
        ] {
            for (first, part) in shares(from, to) {
                assert_eq!(part.iter().sum::<u32>(), 256, "{from} to {to}");
                assert!(first + part.len() <= from);
            }
        }
        let source: Vec<u8> = [10u8, 20, 30, 0].repeat(9 * 5);
        let mut canvas = vec![BACK; 64];
        place(
            &mut canvas,
            8,
            (1, 1, 4, 6),
            (0, 0, 8, 8),
            &source,
            9,
            5,
            true,
            false,
        );
        assert_eq!(canvas[8 + 1], [30, 20, 10, 255]);
        assert_eq!(canvas[6 * 8 + 4], [30, 20, 10, 255]);
        assert_eq!(canvas[0], BACK);
        assert_eq!(canvas[8 + 5], BACK);
        let black_white: Vec<u8> = [[0u8; 4], [255; 4]].concat();
        let mut one = vec![BACK; 1];
        place(
            &mut one,
            1,
            (0, 0, 1, 1),
            (0, 0, 1, 1),
            &black_white,
            2,
            1,
            true,
            false,
        );
        assert_eq!(one[0][0], 128);
        // Half solid red over white.
        let mut one = vec![[255; 4]; 1];
        place(
            &mut one,
            1,
            (0, 0, 1, 1),
            (0, 0, 1, 1),
            &[0, 0, 128, 128],
            1,
            1,
            true,
            true,
        );
        assert_eq!(one[0], [255, 127, 127, 255]);
    }

    #[test]
    fn windows_fit_the_phone() {
        let face = Face::UPRIGHT;
        let (scale, origin) = fit_main(face, (1024, 512));
        assert_eq!(scale, 0.5);
        assert_eq!(
            fit(face, (1024, 512), (0, 0), scale, origin),
            (0, TOP + (956 - 256) / 2, 512, 256)
        );
        // A dialog past the edge is moved in; a larger one is made smaller.
        let (x, y, w, h) = fit(face, (400, 200), (900, -900), scale, origin);
        assert_eq!((x, y, w, h), (512 - 200, TOP, 200, 100));
        let (x, _, w, h) = fit(face, (4096, 1024), (0, 0), scale, origin);
        assert_eq!((x, w, h), (0, 512, 128));
    }

    #[test]
    fn windows_fill_the_sideways_picture() {
        let face = Face::SIDEWAYS;
        assert_eq!((face.w, face.h), (PHONE_H, PHONE_W));
        // All of it is the program's, down to the edges.
        let (scale, origin) = fit_main(face, (2048, 1024));
        assert_eq!(
            fit(face, (2048, 1024), (0, 0), scale, origin),
            (0, 0, 1024, 512)
        );
        // 16:9 leaves a little at the sides; an upright one stays upright.
        let (scale, origin) = fit_main(face, (1920, 1080));
        assert_eq!(
            fit(face, (1920, 1080), (0, 0), scale, origin),
            (57, 0, 910, 512)
        );
        let (scale, origin) = fit_main(face, (500, 1000));
        assert_eq!(
            fit(face, (500, 1000), (0, 0), scale, origin),
            (384, 0, 256, 512)
        );
        assert_eq!(face.clamp((-5.0, 5000.0)), (0.0, 511.0));
        assert_eq!(face.clamp((5000.0, -5.0)), (1023.0, 0.0));
        // The pointer is drawn where it is, and cut at the edges.
        let mut canvas = vec![BACK; (face.w * face.h) as usize];
        draw_pointer(&mut canvas, face, (900.0, 100.0));
        draw_pointer(&mut canvas, face, (1023.0, 511.0));
        assert_eq!(canvas[100 * 1024 + 900], [0, 0, 0, 255]);
        assert_eq!(canvas[511 * 1024 + 1023], [0, 0, 0, 255]);
        assert_eq!(canvas[101 * 1024], BACK, "nothing wraps to the next row");
    }

    #[test]
    fn keys_go_as_keys_or_as_the_text_they_make() {
        let c = |s: &str| s.encode_utf16().collect::<Vec<_>>();
        assert_eq!(
            key_commands(b'A', false, &c("a"), &c("a")),
            [Cmd::Key(b'A', true)]
        );
        assert_eq!(key_commands(b'A', false, &c("a"), &c("A")), [Cmd::Text(65)]);
        assert_eq!(key_commands(0x08, false, &[8], &[8]), [Cmd::Key(8, true)]);
        assert_eq!(
            key_commands(0x0D, false, &[13], &[13]),
            [Cmd::Key(13, true)]
        );
        assert_eq!(
            key_commands(b'V', true, &c("v"), &[0x16]),
            [Cmd::Edit(Edit::Paste)]
        );
        assert_eq!(key_commands(b'W', true, &c("w"), &[0x17]), []);
        assert_eq!(key_commands(0x10, false, &[], &[]), []);
    }

    #[test]
    fn the_stick_rests_and_speeds_up() {
        assert_eq!(stick(0.1, 0.1), (0.0, 0.0));
        assert!((stick(1.0, 0.0).0 - 900.0).abs() < 1.0);
        assert!(stick(0.0, 0.5).1 < 200.0);
        assert_eq!(
            Face::UPRIGHT.clamp((-5.0, 5000.0)),
            (0.0, (PHONE_H - BOTTOM - 1) as f32)
        );
    }
}
