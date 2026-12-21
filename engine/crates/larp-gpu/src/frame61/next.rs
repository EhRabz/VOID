//! 6.2 diagnostics and command-boundary policy. Counts are cumulative.
//! Reason bits overlap. A packet counts only once toward the total pinned.
use super::{Mode, Op, mode};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
#[inline]
pub(crate) fn active() -> bool {
    matches!(mode(), Mode::Serial62 | Mode::Shadow62 | Mode::Adaptive62)
}
#[inline]
pub(crate) fn adaptive() -> bool {
    mode() == Mode::Adaptive62
}

#[repr(usize)]
#[derive(Clone, Copy)]
pub(crate) enum Reason {
    Setup,
    Repeat,
    Released,
    Write,
    Readback,
    OpenUse,
    HostCopy,
    HostRead,
    Callback,
    Range,
    Capacity,
    Query,
    Clear,
    Resolve,
    Foreign,
    Unknown,
    Graphics,
    Empty,
    Untracked,
    Overflow,
    Own,
    SplitBarrier,
}
const LABELS: [&str; 22] = [
    "setup",
    "repeat",
    "released",
    "write",
    "readback",
    "open_use",
    "host_copy",
    "host_read",
    "callback",
    "range",
    "capacity",
    "query",
    "clear",
    "resolve",
    "foreign",
    "unknown",
    "graphics",
    "empty",
    "untracked",
    "overflow",
    "own",
    "split_barrier",
];
static REASONS: [AtomicU64; LABELS.len()] = [const { AtomicU64::new(0) }; LABELS.len()];
pub(super) fn record_reasons(mut bits: u32, signal: bool, pinned: bool) {
    if signal {
        SIGNALS.fetch_add(1, Relaxed);
    }
    if !pinned {
        ELIGIBLE.fetch_add(1, Relaxed);
        return;
    }
    if bits == 0 {
        bits = 1 << (Reason::Unknown as usize);
    }
    while bits != 0 {
        REASONS[bits.trailing_zeros() as usize].fetch_add(1, Relaxed);
        bits &= bits - 1;
    }
}
static SHADOW_BOUND: AtomicU64 = AtomicU64::new(0);
static SHADOW_FALLBACK: AtomicU64 = AtomicU64::new(0);
pub(crate) fn shadow(replaced: bool) {
    (if replaced {
        &SHADOW_BOUND
    } else {
        &SHADOW_FALLBACK
    })
    .fetch_add(1, Relaxed);
}
static SIGNALS: AtomicU64 = AtomicU64::new(0);
static ELIGIBLE: AtomicU64 = AtomicU64::new(0);
static SPLITS: AtomicU64 = AtomicU64::new(0);
static GROUPS: AtomicU64 = AtomicU64::new(0);
static BINDINGS: AtomicU64 = AtomicU64::new(0);
static FUSED: AtomicU64 = AtomicU64::new(0);
static ELIDED: AtomicU64 = AtomicU64::new(0);
static MEMO: AtomicU64 = AtomicU64::new(0);
pub(crate) fn split() {
    SPLITS.fetch_add(1, Relaxed);
}
pub(crate) fn group() {
    GROUPS.fetch_add(1, Relaxed);
}
pub(crate) fn bound() {
    BINDINGS.fetch_add(1, Relaxed);
}
pub(crate) fn fused() {
    FUSED.fetch_add(1, Relaxed);
}
pub(crate) fn elided() {
    ELIDED.fetch_add(1, Relaxed);
}
pub(crate) fn memo() {
    MEMO.fetch_add(1, Relaxed);
}

// Isolate a direct dispatch prefix from an indirect dispatch that can
// install a private clamp budget. Never split *after* an indirect dispatch,
// since that would give the remaining commands a second budget.
// Refuse to divide an opaque sequence or separate a query from its result.
pub(super) fn boundary(runs: &[(Op, u32)], incoming: Op) -> bool {
    if runs.len() > 4096 {
        return false;
    }
    if runs
        .iter()
        .rev()
        .find(|(op, _)| *op != Op::Barrier)
        .is_none_or(|(op, _)| *op == incoming)
    {
        return false;
    }
    let mut dispatch = false;
    let mut clear = false;
    for &(op, _) in runs {
        match op {
            Op::Dispatch => dispatch = true,
            Op::Clear => clear = true,
            Op::Barrier => {}
            _ => return false,
        }
    }
    matches!(
        (dispatch, clear, incoming),
        (true, false, Op::Clear | Op::IndirectCompute)
            | (false, true, Op::Dispatch | Op::IndirectCompute)
    )
}

/// Preserve the native submission when the caller reuses any list or the
/// supplied ordering is not the detached recording order.
pub(crate) fn groups(
    order: &[usize],
    count: usize,
    mut end: impl FnMut(usize) -> bool,
) -> Vec<usize> {
    if count < 2 || count != order.len() || !order.iter().copied().eq(0..count) {
        return vec![];
    }
    let mut cuts = Vec::new();
    for i in 0..count - 1 {
        if end(i) {
            cuts.push(i + 1);
        }
        if cuts.len() > 8 {
            return Vec::new();
        }
    }
    cuts
}

#[cfg(not(test))]
pub(crate) fn report() {
    if !active() {
        return;
    }
    use std::fmt::Write;
    let mut reasons = String::new();
    for (label, n) in LABELS.iter().zip(REASONS.iter()) {
        let _ = write!(reasons, " pin_{label}={}", n.load(Relaxed));
    }
    tracing::info!(
        "VOID62_PLAN adaptive={} eligible={} completion_packets={} cuts={} extra_groups={} binds={} fused_binds={} skipped_clears={} memo_hits={} shadow_bound={} shadow_fallback={}{}",
        u8::from(adaptive()),
        ELIGIBLE.load(Relaxed),
        SIGNALS.load(Relaxed),
        SPLITS.load(Relaxed),
        GROUPS.load(Relaxed),
        BINDINGS.load(Relaxed),
        FUSED.load(Relaxed),
        ELIDED.load(Relaxed),
        MEMO.load(Relaxed),
        SHADOW_BOUND.load(Relaxed),
        SHADOW_FALLBACK.load(Relaxed),
        reasons
    );
}
#[cfg(test)]
pub(crate) fn report() {}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn never_cut_unknown_or_query_work() {
        assert!(boundary(&[(Op::Clear, 1), (Op::Barrier, 2)], Op::Dispatch));
        assert!(boundary(&[(Op::Dispatch, 4)], Op::Clear));
        assert!(boundary(
            &[(Op::Dispatch, 1), (Op::Barrier, 2)],
            Op::IndirectCompute
        ));
        assert!(!boundary(&[(Op::IndirectCompute, 1)], Op::Dispatch));
        for other in [
            Op::Query,
            Op::SplitBarrier,
            Op::Upscale,
            Op::Other,
            Op::IndirectCompute,
            Op::Copy,
        ] {
            assert!(!boundary(&[(Op::Clear, 1), (other, 1)], Op::Dispatch));
        }
        assert!(!boundary(&[(Op::Dispatch, 2)], Op::Dispatch));
    }
    #[test]
    fn never_drop_repeated_or_reordered_lists() {
        assert_eq!(groups(&[0, 1, 2, 3], 4, |i| i != 1), vec![1, 3]);
        assert!(groups(&[0, 0, 1], 2, |_| true).is_empty());
        assert!(groups(&[1, 0], 2, |_| true).is_empty());
        assert!(groups(&(0..12).collect::<Vec<_>>(), 12, |_| true).is_empty());
    }
}

// Low bits count draws since the last incompatible command. Other commands
// start a fresh span. A clear must match the *entire* stamp, including draws.
pub(crate) fn advance(stamp: u64, op: Op) -> u64 {
    match op {
        Op::Draw | Op::Mesh => stamp.wrapping_add(1),
        _ => (stamp & !0xffff_ffff).wrapping_add(1 << 32),
    }
}
pub(crate) fn same_pass(before: u64, now: u64) -> bool {
    (before >> 32) == (now >> 32) && now > before
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ClearKey {
    pub guest: usize,
    pub host: usize,
    pub view: [u32; 8],
    pub value: [u32; 4],
    pub depth: bool,
}
pub(crate) fn duplicate(previous: &mut Option<(u64, ClearKey)>, stamp: u64, key: ClearKey) -> bool {
    if previous
        .as_ref()
        .is_some_and(|(s, k)| *s == stamp && *k == key)
    {
        return true;
    }
    *previous = Some((advance(stamp, Op::Clear), key));
    false
}

#[cfg(test)]
#[test]
fn draw_barrier_and_view_changes_end_optimizations() {
    let key = |v| ClearKey {
        guest: 1,
        host: 2,
        view: [v; 8],
        value: [3; 4],
        depth: false,
    };
    let mut prev = None;
    assert!(!duplicate(&mut prev, 0, key(0)));
    let epoch = advance(0, Op::Clear);
    assert!(duplicate(&mut prev, epoch, key(0)));
    assert!(!duplicate(&mut prev, epoch, key(1)));
    let drawn = advance(advance(epoch, Op::Clear), Op::Draw);
    assert!(!duplicate(&mut prev, drawn, key(1)));
    assert!(same_pass(drawn, advance(drawn, Op::Draw)));
    for op in [
        Op::Clear,
        Op::Query,
        Op::Copy,
        Op::Barrier,
        Op::Upscale,
        Op::Dispatch,
        Op::Other,
    ] {
        assert!(!same_pass(drawn, advance(advance(drawn, op), Op::Draw)));
    }
}
