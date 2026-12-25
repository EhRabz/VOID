//! What the phone shows while an app of ours is open: one picture, which the renderer copies over the phone's own.
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::*};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use super::hold;
use crate::panels::Pane;

/// The size the game draws its phone in, whatever that of the screen.
pub(crate) const PHONE_W: u32 = 512;
pub(crate) const PHONE_H: u32 = 1024;
/// An app's icon: so many texels on each side.
pub(super) const ICON: usize = 128;
/// So long the phone may take no picture before it is shown on the screen instead.
const PATIENCE: Duration = Duration::from_millis(700);

/// Red, green, blue, and 255.
pub(crate) type Texels = Vec<[u8; 4]>;

/// ... and, where it is a sideways one, [`PHONE_H`] wide and [`PHONE_W`] high, the same as it lies on a phone that is held sideways.
static PICTURE: Mutex<Option<(Arc<Texels>, Option<Arc<Texels>>)>> = Mutex::new(None);
static COPIES: AtomicU64 = AtomicU64::new(0);
/// The picture lies over the screen.
static OVER: AtomicBool = AtomicBool::new(false);
static PANE: Mutex<Option<Lies>> = Mutex::new(None);

/// The picture over the screen, and what of it was painted last.
struct Lies {
    of: Arc<Texels>,
    screen: [u32; 2],
    pane: Arc<Pane>,
}

fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether the renderer is to put it on the phone itself.
pub(crate) fn on_the_phone() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| super::is("VOID_PHONE_NATIVE_SURFACE", "1"))
}

/// What the phone itself is to show. (Of a sideways program nothing, where the phone can't be held so.)
pub(crate) fn picture() -> Option<Arc<Texels>> {
    match lock(&PICTURE).as_ref()? {
        (of, None) => Some(of.clone()),
        (_, Some(turned)) => hold::takes_it().then(|| turned.clone()),
    }
}

/// The picture, and whether it is sideways.
pub(super) fn shown() -> Option<(Arc<Texels>, bool)> {
    lock(&PICTURE).as_ref().map(|(of, turned)| (of.clone(), turned.is_some()))
}

pub(crate) fn show(texels: Arc<Texels>, sideways: bool) {
    if texels.len() == (PHONE_W * PHONE_H) as usize {
        let turned = sideways.then(|| Arc::new(hold::turned(&texels, PHONE_H as usize, PHONE_W as usize)));
        *lock(&PICTURE) = Some((texels, turned));
    }
}

/// The renderer copied it.
pub(crate) fn copied() -> u64 {
    COPIES.fetch_add(1, Relaxed)
}

/// How often it did.
pub(crate) fn copies() -> u64 {
    COPIES.load(Relaxed)
}

/// Words in place of a program's picture, or a menu.
pub(crate) struct Sheet<'a> {
    pub(crate) title: &'a str,
    pub(crate) under: &'a str,
    /// Each with whether it is the chosen one.
    pub(crate) rows: Vec<(String, bool)>,
    pub(crate) foot: &'a str,
    /// [`ICON`] by [`ICON`] texels of four bytes.
    pub(crate) icon: Option<Vec<u8>>,
    pub(crate) sideways: bool,
}

pub(super) fn show_sheet(sheet: &Sheet) {
    match crate::panels::phone::paint(sheet) {
        Ok(texels) => show(Arc::new(texels), sheet.sideways),
        Err(why) => tracing::warn!("VOID phone: nothing to show: {why}"),
    }
}

/// Whether the phone takes what it is given: asked in every frame an app is open in.
pub(super) struct Watch {
    since: Option<(u64, Instant)>,
}

impl Watch {
    pub(super) const fn new() -> Watch {
        Watch { since: None }
    }

    fn waits(&mut self, copies: u64, now: Instant) -> bool {
        match self.since {
            Some((then, since)) if then == copies => now.duration_since(since) >= PATIENCE,
            _ => {
                self.since = Some((copies, now));
                false
            }
        }
    }

    /// An app is open.
    pub(super) fn look(&mut self) {
        let sideways = shown().is_some_and(|(_, sideways)| sideways);
        hold::want(sideways && on_the_phone());
        let takes = on_the_phone() && (!sideways || hold::takes_it());
        if !takes {
            // (The phone is asked for nothing meanwhile.)
            self.since = None;
        }
        let over = !takes || self.waits(COPIES.load(Relaxed), Instant::now());
        if OVER.swap(over, Relaxed) != over {
            let place = match (over, sideways) {
                (false, false) => "on the phone",
                (false, true) => "on the phone, sideways",
                (_, true) if !takes => "sideways, over the screen: the phone can't be held so",
                _ => "over the screen: the phone takes no picture",
            };
            tracing::info!("VOID phone: the app is shown {place}");
            if over && takes {
                crate::render::phone::explain();
            }
        }
    }

    /// None is any more.
    pub(super) fn ends(&mut self) {
        self.since = None;
        hold::want(false);
        OVER.store(false, Relaxed);
        *lock(&PICTURE) = None;
        *lock(&PANE) = None;
    }
}

/// What lies over a picture of this size: nothing as long as the phone itself shows the app.
pub(crate) fn over(screen: [u32; 2]) -> Option<Arc<Pane>> {
    if !OVER.load(Relaxed) {
        return None;
    }
    let (of, _) = shown()?;
    let mut last = lock(&PANE);
    if let Some(last) = last.as_ref().filter(|last| last.screen == screen && Arc::ptr_eq(&last.of, &of)) {
        return Some(last.pane.clone());
    }
    let (w, h, texels) = super::exe::paint(screen[0], screen[1])?;
    let pane = Arc::new(Pane {
        at: [screen[0] - w - (screen[0] - w) / 16, (screen[1] - h) / 2],
        size: [w, h],
        texels: texels.iter().map(|&[r, g, b, _]| 0xff00_0000 | u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b)).collect(),
    });
    *last = Some(Lies { of, screen, pane: pane.clone() });
    Some(pane)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_phone_that_takes_nothing_for_a_while_is_given_up_until_it_does() {
        let (mut watch, begin) = (Watch::new(), Instant::now());
        let at = |ms| begin + Duration::from_millis(ms);
        assert_eq!([(5, 0), (5, 699), (5, 700), (6, 800), (6, 1400), (6, 1500)].map(|(copies, ms)| watch.waits(copies, at(ms))), [false, false, true, false, false, true]);
    }

    #[test]
    fn a_sideways_program_is_over_the_screen_where_the_phone_cant_be_held_so() {
        let _one = crate::phone::target::ONE.lock().unwrap_or_else(PoisonError::into_inner);
        // SAFETY: as the test of the renderer sets it; nothing else reads it.
        unsafe { std::env::set_var("VOID_PHONE_NATIVE_SURFACE", "1") };
        hold::TAKES.set(Some(false));
        let mut watch = Watch::new();
        let texels: Arc<Texels> = Arc::new((0..PHONE_H * PHONE_W).map(|i| [(i % PHONE_H / 4) as u8, (i / PHONE_H / 2) as u8, 7, 255]).collect());
        show(texels.clone(), true);
        assert!(picture().is_none(), "the renderer has nothing to copy");
        watch.look();
        let pane = over([2560, 1440]).unwrap();
        assert_eq!((pane.size, pane.at), ([1024, 512], [2560 - 1024 - 96, 464]));
        assert_eq!(pane.texels[300 * 1024 + 800], 0xff00_0000 | 200 << 16 | 150 << 8 | 7, "upright, row by row");
        // A small screen has it at half its size.
        assert_eq!(over([1000, 720]).unwrap().size, [512, 256]);
        // Held sideways, the phone has it: the left of the picture is at its top, and the picture's upper side at its right.
        hold::TAKES.set(Some(true));
        watch.look();
        assert!(over([2560, 1440]).is_none());
        let on = picture().unwrap();
        let at = |x: u32, y: u32| on[(y * PHONE_W + x) as usize];
        assert_eq!((at(PHONE_W - 1, 0), at(0, 0), at(PHONE_W - 1, PHONE_H - 1)), ([0, 0, 7, 255], [0, 255, 7, 255], [255, 0, 7, 255]));
        hold::TAKES.set(None);
        show(texels, false);
        assert!(picture().is_some());
        watch.look();
        assert!(over([2560, 1440]).is_none(), "the phone has its time again");
        watch.ends();
        assert!(over([2560, 1440]).is_none() && shown().is_none());
    }

    #[test]
    fn a_sideways_sheet_is_wide() {
        let rows = vec![("Starting...".to_owned(), false)];
        let texels = crate::panels::phone::paint(&Sheet { title: "Program", under: "", rows, foot: "Back", icon: None, sideways: true }).unwrap();
        assert_eq!(texels.len(), (PHONE_W * PHONE_H) as usize);
        if let Ok(to) = std::env::var("VOID_TEST_PICTURE_WIDE") {
            let mut ppm = format!("P6 {PHONE_H} {PHONE_W} 255\n").into_bytes();
            ppm.extend(texels.iter().flat_map(|t| [t[0], t[1], t[2]]));
            std::fs::write(to, ppm).unwrap();
        }
        let bright = |xs: std::ops::Range<u32>| (0..PHONE_W).flat_map(|y| xs.clone().map(move |x| (x, y))).filter(|&(x, y)| texels[(y * PHONE_H + x) as usize][0] > 200).count();
        assert!(bright(400..624) > 100, "the title in the middle");
        assert_eq!(bright(0..100) + bright(924..1024), 0);
    }

    #[test]
    fn a_sheet_fills_the_phone() {
        let icon = [200, 40, 10, 255].repeat(ICON * ICON);
        let rows = (0..14).map(|i| (format!("Row {i}"), i == 7)).collect();
        let texels = crate::panels::phone::paint(&Sheet { title: "Garage", under: "Vehicles", rows, foot: "Back", icon: Some(icon), sideways: false }).unwrap();
        assert_eq!(texels.len(), (PHONE_W * PHONE_H) as usize);
        assert!(texels.iter().all(|t| t[3] == 255));
        let at = |x: u32, y: u32| texels[(y * PHONE_W + x) as usize];
        assert_eq!(at(PHONE_W / 2, 94), [200, 40, 10, 255], "the icon, red first");
        let bright = |ys: std::ops::Range<u32>| ys.flat_map(|y| (0..PHONE_W).map(move |x| (x, y))).filter(|&(x, y)| at(x, y)[0] > 200).count();
        assert!(bright(180..240) > 100, "the title");
        if let Ok(to) = std::env::var("VOID_TEST_PICTURE") {
            let mut ppm = format!("P6 {PHONE_W} {PHONE_H} 255\n").into_bytes();
            ppm.extend(texels.iter().flat_map(|t| [t[0], t[1], t[2]]));
            std::fs::write(to, ppm).unwrap();
        }
    }
}
