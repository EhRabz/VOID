//! The reflections' two lists of tiles, kept apart after global illumination leaves Ultra.
//!
//! The engine keeps two lists of the tiles of the picture that want reflections: one by texels of half the size, one by pixels. With global illumination
//! at Ultra one is enough, and its setup of the reflections ([`SETUP`]) puts the first list's buffers and views into the second's places. Below Ultra it
//! makes each list from what lies in its place, and in the second's lies the first's still. So from then on both were one buffer, the passes read each
//! other's tiles, and squares of 16 by 16 pixels had no reflection: black blocks on water, another pattern after every frame reset, until the next start.
//!
//! Here the second list has its own back before every setup, and before the end of the reflections ([`END`]), which would release the shared ones twice.
//!
//! From Tequila v1.0.0 (`tequila-pc`, `engine/ultra.rs`), which has it from VK v0.9.2 by man4red; GPL-3.0-or-later.
use std::sync::atomic::{AtomicUsize, Ordering::*};

use darner_loader::detour;

/// The setup of the reflections: at the start, and with every frame reset (`push rbp; push r15; push r14; push r13`).
const SETUP: (usize, [u8; 7]) = (0x01EE_A9E0, [0x55, 0x41, 0x57, 0x41, 0x56, 0x41, 0x55]);
/// Their end (`push r15; push r14; push r13`).
const END: (usize, [u8; 6]) = (0x0358_D170, [0x41, 0x57, 0x41, 0x56, 0x41, 0x55]);
static SETS_UP: AtomicUsize = AtomicUsize::new(0);
static ENDS: AtomicUsize = AtomicUsize::new(0);
static BASE: AtomicUsize = AtomicUsize::new(0);

/// One place for each of the three kinds of surface.
const KINDS: usize = 3;
type Places = [AtomicUsize; KINDS];
/// Where the lists' buffers and views are: the first list's, and the second's.
const BUFFERS: [usize; 2] = [0x0876_E680, 0x0876_E640];
const VIEWS: [usize; 2] = [0x0876_E6A0, 0x0876_E660];
/// The second list's own buffers and views while the first's lie in its places.
static OWN: [Places; 2] = [const { [const { AtomicUsize::new(0) }; KINDS] }; 2];

/// The first list's places, the second's, and what is kept for the second: of the buffers, and of the views.
type Lists<'a> = [(&'a Places, &'a Places, &'a Places); 2];

/// # Safety
/// The program of this build is mapped at `base`.
unsafe fn lists(base: usize) -> Lists<'static> {
    // SAFETY: by contract; places for addresses in the program's own data, `KINDS` of each.
    let places = |rva: usize| unsafe { &*((base + rva) as *const Places) };
    [(places(BUFFERS[0]), places(BUFFERS[1]), &OWN[0]), (places(VIEWS[0]), places(VIEWS[1]), &OWN[1])]
}

fn each<'a>(lists: &Lists<'a>) -> impl Iterator<Item = (&'a AtomicUsize, &'a AtomicUsize, &'a AtomicUsize)> {
    lists.iter().flat_map(|&(first, second, own)| first.iter().zip(second).zip(own).map(|((first, second), own)| (first, second, own)))
}

fn shared(first: &AtomicUsize, second: &AtomicUsize) -> bool {
    let object = second.load(Relaxed);
    object != 0 && object == first.load(Relaxed)
}

/// Where the second list has what is the first's it gets its own back, or nothing if it never had any (the engine makes it then). How many places.
fn apart(lists: &Lists) -> usize {
    let mut count = 0;
    for (first, second, own) in each(lists) {
        if shared(first, second) {
            second.store(own.swap(0, Relaxed), Relaxed);
            count += 1;
        }
    }
    count
}

/// Runs the engine's `setup` with the lists apart. What it takes from the second list's places to put the first's there is kept for the next time.
fn with_own(lists: &Lists, setup: impl FnOnce()) -> usize {
    let count = apart(lists);
    let mut before = [0; 2 * KINDS];
    for (was, (_, second, _)) in before.iter_mut().zip(each(lists)) {
        *was = second.load(Relaxed);
    }
    setup();
    for (was, (first, second, own)) in before.into_iter().zip(each(lists)) {
        if was != 0 && shared(first, second) {
            own.store(was, Relaxed);
        }
    }
    count
}

extern "system" fn sets_up(settings: usize) {
    // SAFETY: the function whose place this took, with its own argument. It writes the places itself, and nothing is drawn meanwhile.
    let count = unsafe {
        let original: extern "system" fn(usize) = std::mem::transmute(SETS_UP.load(Acquire));
        with_own(&lists(BASE.load(Acquire)), || original(settings))
    };
    if count > 0 {
        tracing::info!("the engine: the reflections' second list of tiles has its own memory again ({count} places)");
    }
}

extern "system" fn ends() {
    // SAFETY: the function whose place this took: it has no arguments and answers nothing.
    unsafe {
        apart(&lists(BASE.load(Acquire)));
        std::mem::transmute::<usize, extern "system" fn()>(ENDS.load(Acquire))();
    }
}

/// # Safety
/// See [`super::install`].
pub(super) unsafe fn install(base: usize) {
    BASE.store(base, Release);
    // SAFETY: by contract; the bytes are compared, and ours take and give what the engine's do.
    let placed = unsafe {
        detour(base + END.0, &END.1, &[], ends as *const () as usize, &ENDS)
            .and_then(|()| detour(base + SETUP.0, &SETUP.1, &[], sets_up as *const () as usize, &SETS_UP))
    };
    match placed {
        Ok(()) => tracing::info!("the engine: the reflections' lists of tiles stay apart"),
        Err(why) => tracing::warn!("the engine: the reflections' lists of tiles: as the engine has them, blocks may show after global illumination leaves Ultra: {why}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two lists and what is kept, and a count for new objects.
    #[derive(Default)]
    struct Engine([[Places; 3]; 2], AtomicUsize);

    impl Engine {
        fn lists(&self) -> Lists<'_> {
            self.0.each_ref().map(|[first, second, own]| (first, second, own))
        }

        fn values(&self) -> [[[usize; KINDS]; 3]; 2] {
            self.0.each_ref().map(|list| list.each_ref().map(|places| places.each_ref().map(|v| v.load(Relaxed))))
        }

        /// As the engine does it: each list from what lies in its place, or anew; at Ultra the first's go into the second's places.
        fn sets_up(&self, ultra: bool) {
            for (first, second, _) in each(&self.lists()) {
                let make = |place: &AtomicUsize| {
                    if place.load(Relaxed) == 0 {
                        place.store(0x1000 + self.1.fetch_add(0x10, Relaxed), Relaxed);
                    }
                };
                make(first);
                if ultra { second.store(first.load(Relaxed), Relaxed) } else { make(second) }
            }
        }

        fn with_ours(&self, ultra: bool) -> usize {
            with_own(&self.lists(), || self.sets_up(ultra))
        }

        fn are_apart(&self) -> bool {
            each(&self.lists()).all(|(first, second, _)| second.load(Relaxed) != 0 && !shared(first, second))
        }
    }

    #[test]
    fn the_engine_alone_leaves_them_shared() {
        let engine = Engine::default();
        for ultra in [false, true, false] {
            engine.sets_up(ultra);
        }
        assert!(!engine.are_apart());
    }

    #[test]
    fn the_second_list_has_its_own_again_after_ultra() {
        let engine = Engine::default();
        assert_eq!(engine.with_ours(false), 0);
        let own = engine.values();
        assert!(engine.are_apart());
        for _ in 0..3 {
            assert_eq!(engine.with_ours(true), 0);
            let ultra = engine.values();
            for (now, was) in ultra.iter().zip(&own) {
                assert_eq!(*now, [was[0], was[0], was[1]]);
            }
            // Another reset at Ultra loses nothing.
            assert_eq!(engine.with_ours(true), 6);
            assert_eq!(engine.values(), ultra);
            assert_eq!(engine.with_ours(false), 6);
            assert_eq!(engine.values(), own);
        }
        assert_eq!(engine.1.load(Relaxed), 12 * 0x10, "nothing was made twice");
    }

    #[test]
    fn a_start_at_ultra_gets_a_second_list_below_it() {
        let engine = Engine::default();
        engine.with_ours(true);
        assert_eq!(engine.with_ours(false), 6);
        assert!(engine.are_apart());
    }

    #[test]
    fn the_end_finds_nothing_shared() {
        let engine = Engine::default();
        engine.with_ours(false);
        let own = engine.values();
        engine.with_ours(true);
        assert_eq!(apart(&engine.lists()), 6);
        assert_eq!(engine.values(), own);
        // With nothing kept the places are empty.
        let engine = Engine::default();
        engine.with_ours(true);
        apart(&engine.lists());
        assert!(engine.values().iter().all(|[first, second, own]| !first.contains(&0) && *second == [0; KINDS] && *own == [0; KINDS]));
    }
}
