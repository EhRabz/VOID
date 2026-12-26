//! How busy the processor is, for the performance panel (F9): all of it, and the one of its threads that has the most to do. Of the whole PC, as the
//! card's figure is: one question to Windows for each panel, and what changed in the last second.
use std::collections::VecDeque;
use std::ffi::c_void;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// In percent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Load {
    /// Of all threads together.
    pub(super) all: f64,
    /// Of the busiest one.
    pub(super) most: f64,
}

/// So long a time the figures are of.
const OVER: Duration = Duration::from_secs(1);
/// A look older than that is from when the panel was last shown.
const OLD: Duration = Duration::from_secs(3);
/// More threads than Windows tells of at once (it does so for one group of them).
const MOST: usize = 64;

/// What a thread of the processor did since the PC started, in units of 100 ns: nothing, and all in all.
type Times = [u64; 2];

struct Look {
    at: Instant,
    threads: Vec<Times>,
}

/// Windows' SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION. The time in the kernel has the idle time in it.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Said {
    idle: i64,
    kernel: i64,
    user: i64,
    more: [i64; 2],
    interrupts: u32,
}

#[link(name = "ntdll", kind = "raw-dylib")]
unsafe extern "system" {
    fn NtQuerySystemInformation(class: i32, to: *mut c_void, bytes: u32, written: *mut u32) -> i32;
}

fn threads() -> Option<Vec<Times>> {
    const EACH_PROCESSOR: i32 = 8;
    let (mut said, mut written) = ([Said::default(); MOST], 0);
    // SAFETY: a question about the system, with room for so many bytes of the answer.
    let status = unsafe { NtQuerySystemInformation(EACH_PROCESSOR, said.as_mut_ptr().cast(), size_of_val(&said) as u32, &mut written) };
    let count = written as usize / size_of::<Said>();
    (status >= 0 && count > 0).then(|| said.iter().take(count).map(|s| [s.idle as u64, (s.kernel + s.user) as u64]).collect())
}

/// Between two looks at the same threads. Nothing if no time went by.
fn between(before: &[Times], after: &[Times]) -> Option<Load> {
    let share = |idle: u64, whole: u64| (whole > 0).then(|| (100.0 * (1.0 - idle as f64 / whole as f64)).clamp(0.0, 100.0));
    let went = || before.iter().zip(after).map(|(b, a)| [a[0].saturating_sub(b[0]), a[1].saturating_sub(b[1])]);
    let [idle, whole] = went().fold([0; 2], |sum, t| [sum[0] + t[0], sum[1] + t[1]]);
    Some(Load { all: share(idle, whole)?, most: went().filter_map(|t| share(t[0], t[1])).fold(0.0, f64::max) })
}

/// The last second's. Nothing at the first question after a while: there is nothing to hold it against.
pub(super) fn load() -> Option<Load> {
    static LOOKS: Mutex<VecDeque<Look>> = Mutex::new(VecDeque::new());
    let now = Look { at: Instant::now(), threads: threads()? };
    let mut looks = LOOKS.lock().unwrap_or_else(PoisonError::into_inner);
    if looks.back().is_some_and(|last| now.at.saturating_duration_since(last.at) > OLD || last.threads.len() != now.threads.len()) {
        looks.clear();
    }
    while looks.get(1).is_some_and(|next| now.at.saturating_duration_since(next.at) >= OVER) {
        looks.pop_front();
    }
    let load = looks.front().and_then(|first| between(&first.threads, &now.threads));
    looks.push_back(now);
    load
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_busiest_thread_stands_out_of_all() {
        let before = [[100, 200], [0, 50], [7, 7], [0, 0]];
        // (Three quarters idle, all busy, idle, half idle; a thousand units each.)
        let after = [[850, 1200], [0, 1050], [1007, 1007], [500, 1000]];
        assert_eq!(between(&before, &after), Some(Load { all: 43.75, most: 100.0 }));
        assert_eq!(between(&before, &before), None);
    }

    #[test]
    fn windows_says_it_of_every_thread() {
        let first = threads().expect("Windows says it");
        assert!(!first.is_empty() && first.iter().all(|t| t[0] <= t[1]));
        std::thread::sleep(Duration::from_millis(200));
        let load = between(&first, &threads().unwrap()).expect("time went by");
        assert!((0.0..=100.0).contains(&load.all) && load.most >= load.all, "{load:?}");
    }
}
