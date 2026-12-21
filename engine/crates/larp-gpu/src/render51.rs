//! AY renderer. An upload epoch never crosses a queue signal. Texture
//! ranges only coexist inside the existing pending barrier window.
pub(crate) mod graph;
use crate::host::CopyRef;
use std::{
    cell::RefCell,
    path::Path,
    sync::{
        OnceLock,
        atomic::{AtomicU64, Ordering::Relaxed},
    },
};
use windows::core::Interface;

pub(crate) fn enabled() -> bool {
    static AY: OnceLock<bool> = OnceLock::new();
    *AY.get_or_init(|| std::env::var("VOID_RENDERER").as_deref() == Ok("ay"))
}

thread_local! { static GRAPH:RefCell<graph::Graph> = RefCell::default(); }
static EPOCHS: AtomicU64 = AtomicU64::new(0);
static INPUTS: AtomicU64 = AtomicU64::new(0);
static EMITTED: AtomicU64 = AtomicU64::new(0);
static SAVED: AtomicU64 = AtomicU64::new(0);
static LEGACY: AtomicU64 = AtomicU64::new(0);
static MERGES: AtomicU64 = AtomicU64::new(0);
static NARROW: AtomicU64 = AtomicU64::new(0);

pub(crate) fn uploads<'a>(copies: &[CopyRef<'a>]) -> Option<Vec<CopyRef<'a>>> {
    GRAPH.with_borrow_mut(|g| {
        let valid = g.plan(copies.iter().map(|c| graph::Upload {
            dst: c.to.as_raw() as usize,
            src: c.from.as_raw() as usize,
            at: c.at,
            offset: c.offset,
            len: c.len,
            class: c.class as usize,
        }));
        if !valid || g.spans.len() > copies.len() + copies.len() / 2 {
            LEGACY.fetch_add(1, Relaxed);
            return None;
        }
        let result = g
            .spans
            .iter()
            .map(|s| {
                let c = &copies[s.owner];
                CopyRef {
                    to: c.to,
                    from: c.from,
                    class: c.class,
                    at: s.at,
                    offset: s.offset,
                    len: s.len,
                }
            })
            .collect::<Vec<_>>();
        let before = copies.iter().fold(0u64, |n, r| n.saturating_add(r.len));
        let after = result.iter().fold(0u64, |n, r| n.saturating_add(r.len));
        EPOCHS.fetch_add(1, Relaxed);
        INPUTS.fetch_add(copies.len() as u64, Relaxed);
        EMITTED.fetch_add(result.len() as u64, Relaxed);
        SAVED.fetch_add(before.saturating_sub(after), Relaxed);
        Some(result)
    })
}

pub(crate) fn merged(n: usize) {
    if n > 0 {
        MERGES.fetch_add(n as u64, Relaxed);
    }
}
pub(crate) fn narrow() {
    NARROW.fetch_add(1, Relaxed);
}

static LOADED: AtomicU64 = AtomicU64::new(0);
static BOUND: AtomicU64 = AtomicU64::new(0);
static FALLBACK: AtomicU64 = AtomicU64::new(0);
fn bit(hash: &str) -> u64 {
    match hash {
        "191ecaed66eea3b1" => 1,
        "adc5c689b0552cc2" => 2,
        "89a622617919c92a" => 4,
        "d9fcb8a4425fc59b" => 8,
        "43fc2af1f70920f1" => 16,
        "64ea0f3428db6a24" => 32,
        "6539386abadf88c7" => 64,
        _ => 0,
    }
}
pub(crate) fn loaded(hash: &str, path: &Path) {
    let mask = bit(hash);
    if mask == 0 {
        return;
    }
    let mut parent = path.parent();
    if parent.and_then(Path::file_name) == Some("heap-2097152".as_ref()) {
        parent = parent.and_then(Path::parent);
    }
    let flag = if parent.and_then(Path::file_name) == Some("void51".as_ref()) {
        &LOADED
    } else {
        &FALLBACK
    };
    flag.fetch_or(mask, Relaxed);
}
#[inline]
pub(crate) fn bound(hash: &str, replaced: bool) {
    let mask = bit(hash);
    if mask != 0 {
        let flag = if replaced { &BOUND } else { &FALLBACK };
        if flag.load(Relaxed) & mask == 0 {
            flag.fetch_or(mask, Relaxed);
        }
    }
}
pub(crate) fn report() {
    if enabled() {
        tracing::info!(
            "VOID51_GRAPH epochs={} inputs={} emitted={} saved_bytes={} legacy={} merges={} narrowed={} loaded={} bound={} fallback={}",
            EPOCHS.load(Relaxed),
            INPUTS.load(Relaxed),
            EMITTED.load(Relaxed),
            SAVED.load(Relaxed),
            LEGACY.load(Relaxed),
            MERGES.load(Relaxed),
            NARROW.load(Relaxed),
            LOADED.load(Relaxed),
            BOUND.load(Relaxed),
            FALLBACK.load(Relaxed)
        );
    }
}
