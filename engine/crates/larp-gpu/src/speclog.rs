//! VOID 1.0.3: which constants of the heaviest programs hold still.
//!
//! Only in the GPU pass run (`crate::cardzones::mrt77`). One frame in
//! [`EVERY`], each bind of a program in [`PROGRAMS`] has the constants its
//! stage can read (constant views its tables name, root constant views,
//! root constants) read from title memory. Kept per place: the values each
//! dword held, up to [`VALUES`] of them. Every [`REPORTS`]th report says
//! them and starts again, so loading does not count against play.
//!
//! The bytes are those at the bind. Constants a shader wrote may not be in
//! title memory: those samples are counted (`card=`) and not kept. Constants
//! a program picks from the view heap by an index it computes are not seen.
//! It measures only: nothing a draw or dispatch does depends on it.

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

/// One frame in this many is sampled.
const EVERY: u64 = 60;
/// Reports of [`crate::cardzones`] to one of these.
const REPORTS: u32 = 3;
/// Bytes of one view that are read, from its start.
const BYTES: usize = 4096;
/// Different values kept of a dword; with more it counts as changing.
const VALUES: usize = 3;
/// Places kept, samples of a place a frame, and different contents counted.
const PLACES: usize = 6000;
const SAMPLES: u32 = 256;
const SETS: usize = 256;

/// The 160 programs that took the most time in the x16 run of 2026-12-23
/// (18.0 of the 24.9 ms its programs took), in order.
const PROGRAMS: [&str; 160] = [
    "0908c3a85098c08c", "090efc0cef5eb988", "093c64546c55554e", "0a2ea81ca59d6510", "0a5ecfee6b79e13b",
    "0c028454b58543f0", "10efcf59eb60cca7", "117143a278e9a631", "11bbed94ee7a3243", "11f05e25425baf60",
    "17e736204a05a105", "18bbb989c875c8fb", "191ecaed66eea3b1", "19acd330dacc8f32", "1cd9bc634417a981",
    "1d4d2029c33ad76f", "1df91ec81a678fd0", "2561af9577c47289", "25ebc92075b62822", "27eda70a9b51b1b7",
    "29f7805ffefc2e63", "2af15279e972b948", "2bf91065944bcff4", "2c21eabe9e9c0bd4", "2d0cace65bc05bb2",
    "2dc364df5d3278b8", "2f03a2df10503cef", "2fe078146e7045ff", "3084ebdc38f9b9ec", "34fb51b8a0312e82",
    "36f04a4ed0ad1d9b", "38ad582f523fd7cf", "398971d1222d8f95", "39f0e9aeb156a61c", "3a79195f06d3ed85",
    "3b408d7e675fddc5", "3b471c122be79b3e", "3c5c65da75c5a0ad", "3d002bca51069e01", "3e6992c064c72c10",
    "41b1fbed3ee9b8ff", "43e24028d4a1faef", "43fc2af1f70920f1", "47ec43235084505f", "488b12f581b37bfc",
    "4a05640ec16718ad", "4b3d2c8f7a15e7a1", "4cde906781d9b043", "4e35b816f2f91d68", "4ee6e34d8e008c63",
    "53bf43a0abccda0e", "5460ce5f3b925eee", "55679a0547649d0b", "565cc0b38920b229", "573d1857e903fab5",
    "577248728544d74b", "5964b734c70b91eb", "59b1ba494f18c894", "5a51983c7d66607b", "5b6eed17c131f881",
    "5bd95fdec765c0d6", "5ed77e9e8f084dea", "6318f669e4f17d65", "64ea0f3428db6a24", "6539386abadf88c7",
    "6590393ed93ff071", "659fe9cae59dbd88", "660814153af43185", "6695d7f5e3f6d351", "674e860f9713b8ce",
    "68029c67dca01425", "6bb493a39685ddcc", "6d7fe7745ab9c6d8", "7115e46a79c78f98", "731a39171b568298",
    "73644c6a0b7b5b35", "74d016634e50b80e", "764ca63daec9c616", "792314eae4f7da77", "7affbd5bbaa830f3",
    "7bdefdfde461f6e3", "811d22a5c9d794db", "818a9a0ec6a53abb", "823fea5847ec6d4d", "82461328423747a6",
    "84cab312955c0693", "84fa3f0e36ec63f4", "867e520305f703b2", "8866d7d19733564c", "89a622617919c92a",
    "8bbcbda6008eaa37", "8c8f0165ddd5199d", "8cb27ccf2d50c606", "8dd8d739047fe557", "903776ba469c8bac",
    "9146291b38ea9ce1", "915ed81ea580a276", "93cbd0fbe56c13e3", "940c2635dc1312f4", "982f3cccd5c04294",
    "983a4ff5b7f5e8b6", "9938c251a313fe28", "9b330a4c15bc3e97", "9bfc2a16c35cb95b", "9f017d9011377efa",
    "a0f0a3c97bd2074d", "a25ed0e3d4d521ba", "a3d1a26ad0c8c2cd", "a53a7977fe762268", "a64f464c720ebaed",
    "a6a6702e5c2a8ba9", "a6e15c9b7799fbf5", "a9a0b814cd938ec0", "ab5455fc6abb804f", "adb3ace598f95ee2",
    "adc5c689b0552cc2", "b0e293b1b8fa5a77", "b1317a69b11072be", "b36c288fccc767b0", "b37565055f2f7d3b",
    "b3ba0ef9ee352720", "b7a81f5b96f4ca93", "b80cd30e37e3fa05", "b8f3f7979d6bbc50", "ba8d52f4ea1a1bac",
    "ba8d7e9186d13c60", "ba9865c71b8d1947", "bad01f53f53248e5", "c100f3c699648196", "c5310733d58458c8",
    "c5d4ff74b695d1f2", "c7e1d6e5307bc44f", "c89489afd89ee7f0", "c89f7bd38af4f529", "cb6adcc6da2613ff",
    "cf43bdbfc75c9296", "cf7a9d328289d2a8", "d3bf7d8dc468a3d7", "d42a2d8a9d2c954a", "d4f7cbbbf181e452",
    "d9fcb8a4425fc59b", "da22b2adfd4f76d3", "db875f50a166bd91", "ddff4833d895caf0", "df4b2c7798c14c90",
    "e59d263ea2af2987", "eae3498e6553afa8", "ec6e4c363cf9ef2b", "ee41ebc3eb3fbbdc", "ef05293f6107fc99",
    "f0c91b4d2578f5bf", "f186652ca89d233f", "f1eff11f31566a6e", "f22a76fcb967ee59", "f753697c1c03772b",
    "f841ad74ec6e7367", "fd08d25a8c755b78", "fd46520032208bed", "fe660f2d6d57de76", "ff2afa5e9a460ff0",
];

/// Where a program's constants are named.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Place {
    pub(crate) program: usize,
    pub(crate) stage: &'static str,
    /// `t`: a table's view; `v`: a root view; `c`: root constants.
    pub(crate) kind: char,
    pub(crate) slot: u8,
    pub(crate) entry: u32,
}

#[derive(Clone, Copy, Default)]
struct Word {
    held: [u32; VALUES],
    /// How many of `held` are taken; more than [`VALUES`]: it changes.
    n: u8,
}

impl Word {
    fn add(&mut self, x: u32) {
        let n = usize::from(self.n);
        if n > VALUES || self.held[..n].contains(&x) {
            return;
        }
        if n < VALUES {
            self.held[n] = x;
        }
        self.n += 1;
    }

    fn text(&self) -> String {
        match usize::from(self.n) {
            0 => "?".to_owned(),
            n if n > VALUES => "-".to_owned(),
            n => self.held[..n].iter().map(|x| format!("{x:x}")).collect::<Vec<_>>().join("|"),
        }
    }
}

#[derive(Default)]
struct Seen {
    words: Vec<Word>,
    /// The least and the greatest size bound, in bytes.
    sizes: Option<(u32, u32)>,
    samples: u32,
    sets: HashSet<u64>,
    /// Samples not kept: memory the card writes, unreadable, over the most.
    card: u32,
    unread: u32,
    over: u32,
    /// The frame last sampled, and its samples.
    frame: (u64, u32),
}

#[derive(Default)]
struct Kept {
    places: HashMap<Place, Seen>,
    /// The views read in this frame, so that each is read once.
    frame: u64,
    read: HashSet<(Place, u64, u32)>,
    frames: u32,
    no_room: u64,
}

static KEPT: Mutex<Option<Kept>> = Mutex::new(None);
static CALLS: AtomicU32 = AtomicU32::new(0);

/// Whether the binds of this frame are sampled.
#[inline]
pub(crate) fn sampling() -> bool {
    crate::cardzones::mrt77() && crate::frame::current().is_multiple_of(EVERY)
}

/// The number of the program with this hash, if it is one of [`PROGRAMS`].
pub(crate) fn picked(hash: &str) -> Option<usize> {
    PROGRAMS.binary_search(&hash).ok()
}

fn mix(words: &[u32]) -> u64 {
    words.iter().fold(0xcbf2_9ce4_8422_2325, |h, &w| (h ^ u64::from(w)).wrapping_mul(0x0000_0100_0000_01b3))
}

/// Constants given in the root itself.
pub(crate) fn constants(place: Place, words: &[u32]) {
    let address = mix(words);
    if start(place, address, (words.len() * 4) as u32) {
        keep(place, (words.len() * 4) as u32, words);
    }
}

/// A constant view of `size` bytes at `address`.
pub(crate) fn view(place: Place, address: u64, size: u32) {
    let len = (size as usize).min(BYTES) & !3;
    if address == 0 || len == 0 || !start(place, address, size) {
        return;
    }
    // What a shader writes is not (or not yet) in title memory.
    let at = address as usize;
    if crate::regions::owned(at, len) || crate::host::flights_write(at, at + len) {
        lost(place, |s| s.card += 1);
        return;
    }
    let mut bytes = vec![0u8; len];
    if !crate::host::read_title(address as *const u8, &mut bytes) {
        lost(place, |s| s.unread += 1);
        return;
    }
    let words: Vec<u32> = bytes.chunks_exact(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
    keep(place, size, &words);
}

/// Whether this sample is to be read. (The lock is not held over the read.)
fn start(place: Place, address: u64, size: u32) -> bool {
    let frame = crate::frame::current();
    let mut held = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    let kept = held.get_or_insert_default();
    if kept.frame != frame {
        kept.frame = frame;
        kept.frames += 1;
        kept.read.clear();
    }
    if !kept.places.contains_key(&place) && kept.places.len() >= PLACES {
        kept.no_room += 1;
        return false;
    }
    if !kept.read.insert((place, address, size)) {
        return false;
    }
    let seen = kept.places.entry(place).or_default();
    if seen.frame.0 != frame {
        seen.frame = (frame, 0);
    }
    seen.frame.1 += 1;
    if seen.frame.1 > SAMPLES {
        seen.over += 1;
        return false;
    }
    true
}

fn lost(place: Place, f: impl FnOnce(&mut Seen)) {
    let mut held = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    f(held.get_or_insert_default().places.entry(place).or_default());
}

fn keep(place: Place, size: u32, words: &[u32]) {
    lost(place, |seen| {
        seen.samples += 1;
        seen.sizes = Some(seen.sizes.map_or((size, size), |(a, b)| (a.min(size), b.max(size))));
        if seen.sets.len() < SETS {
            seen.sets.insert(mix(words));
        }
        if seen.words.len() < words.len() {
            seen.words.resize(words.len(), Word::default());
        }
        for (w, &x) in seen.words.iter_mut().zip(words) {
            w.add(x);
        }
    });
}

/// The dwords' values, a run of one text as `text*count`.
fn runs(words: &[Word]) -> String {
    let mut out: Vec<(String, usize)> = Vec::new();
    for w in words {
        let text = w.text();
        match out.last_mut() {
            Some((last, n)) if *last == text => *n += 1,
            _ => out.push((text, 1)),
        }
    }
    out.iter().map(|(t, n)| if *n == 1 { t.clone() } else { format!("{t}*{n}") }).collect::<Vec<_>>().join(",")
}

/// At a report of the card's times: every [`REPORTS`]th says what was kept.
pub(crate) fn report() {
    if (CALLS.fetch_add(1, Relaxed) + 1) % REPORTS != 0 {
        return;
    }
    let Some(kept) = KEPT.lock().unwrap_or_else(|e| e.into_inner()).take() else {
        return;
    };
    let programs: HashSet<usize> = kept.places.keys().map(|p| p.program).collect();
    tracing::info!(
        "VOID103_TOTAL sampled_frames={} programs={} of {} places={} no_room={}",
        kept.frames,
        programs.len(),
        PROGRAMS.len(),
        kept.places.len(),
        kept.no_room
    );
    let mut places: Vec<(&Place, &Seen)> = kept.places.iter().collect();
    places.sort_by_key(|(p, _)| **p);
    for (p, s) in places {
        let (least, most) = s.sizes.unwrap_or((0, 0));
        tracing::info!(
            "VOID103_SPEC {} {} {}{}+{} samples={} sets={} size={least}..{most} card={} unread={} over={} v={}",
            PROGRAMS[p.program],
            p.stage,
            p.kind,
            p.slot,
            p.entry,
            s.samples,
            s.sets.len(),
            s.card,
            s.unread,
            s.over,
            runs(&s.words)
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programs_are_in_order_for_the_search() {
        assert!(PROGRAMS.is_sorted());
        assert_eq!(picked(PROGRAMS[77]), Some(77));
        assert_eq!(picked("0000000000000000"), None);
    }

    #[test]
    fn a_word_keeps_its_values_and_then_changes() {
        let mut w = Word::default();
        assert_eq!(w.text(), "?");
        for x in [5, 5, 0xff, 5] {
            w.add(x);
        }
        assert_eq!(w.text(), "5|ff");
        w.add(1);
        assert_eq!(w.text(), "5|ff|1");
        w.add(2);
        assert_eq!(w.text(), "-");
        w.add(3);
        assert_eq!(w.text(), "-");
    }

    #[test]
    fn runs_are_counted() {
        let mut a = Word::default();
        a.add(0);
        let mut b = Word::default();
        b.add(16);
        assert_eq!(runs(&[a, a, a, b]), "0*3,10");
    }
}
