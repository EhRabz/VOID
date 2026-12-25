//! Pure planning layer. One epoch is exactly one upload batch with no
//! intervening reads or fence signals. Sources are retained, immutable uploads.
//! No cross-epoch inference, no GPU virtual addresses as resource identities.

use crate::host::CopyRef;
use std::{cell::RefCell, collections::BinaryHeap};
use windows::core::Interface;

thread_local! { static GRAPH: RefCell<Graph> = RefCell::default(); }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Upload {
    pub dst: usize,
    pub src: usize,
    pub at: u64,
    pub offset: u64,
    pub len: u64,
    pub class: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Span {
    // Borrow the resources from this upload. The new range may include
    // adjacent bytes of another upload from the same retained resource.
    pub owner: usize,
    pub at: u64,
    pub offset: u64,
    pub len: u64,
}

#[derive(Default)]
pub(crate) struct Graph {
    inputs: Vec<Upload>,
    events: Vec<(usize, u64, usize)>,
    active: BinaryHeap<usize>,
    destinations: Vec<usize>,
    pub spans: Vec<Span>,
}

impl Graph {
    // A write owns a half-open range until a later write shadows it. Sweep
    // end points of all writes in resource/byte order. The largest original
    // ordinal covering each elementary interval is its sole visible version.
    // Runs never overlap, so no copy-after-copy barrier is required.
    pub fn plan(&mut self, writes: impl IntoIterator<Item = Upload>) -> bool {
        self.inputs.clear();
        self.events.clear();
        self.spans.clear();
        self.active.clear();
        self.destinations.clear();
        for w in writes {
            if w.dst == 0 || w.src == 0 || w.len == 0 || w.offset.checked_add(w.len).is_none() {
                return false;
            }
            let Some(end) = w.at.checked_add(w.len) else {
                return false;
            };
            self.events.push((w.dst, w.at, self.inputs.len()));
            self.events.push((w.dst, end, usize::MAX));
            self.inputs.push(w);
        }
        self.events.sort_unstable();
        for &(dst, _, _) in &self.events {
            if self.destinations.last() != Some(&dst) {
                self.destinations.push(dst);
            }
        }
        // A GPU-produced source would create a read-after-write edge. This
        // planner is only valid for immutable uploads. Fail closed on aliases.
        if self
            .inputs
            .iter()
            .any(|w| self.destinations.binary_search(&w.src).is_ok())
        {
            return false;
        }
        let mut last = 0;
        for pair in self.events.windows(2) {
            let (dst, at, id) = pair[0];
            let (next_dst, end, _) = pair[1];
            if dst != last {
                self.active.clear();
                last = dst;
            }
            if id != usize::MAX {
                self.active.push(id);
            }
            if dst != next_dst || at == end {
                continue;
            }
            while let Some(&i) = self.active.peek() {
                let w = self.inputs[i];
                if w.at + w.len <= at {
                    self.active.pop();
                    continue;
                }
                let offset = w.offset + (at - w.at);
                if let Some(prev) = self.spans.last_mut() {
                    let p = self.inputs[prev.owner];
                    if p.dst == dst
                        && p.src == w.src
                        && p.class == w.class
                        && prev.at + prev.len == at
                        && prev.offset + prev.len == offset
                    {
                        prev.len += end - at;
                        break;
                    }
                }
                self.spans.push(Span {
                    owner: i,
                    at,
                    offset,
                    len: end - at,
                });
                break;
            }
        }
        true
    }
}

pub(crate) fn uploads<'a>(copies: &[CopyRef<'a>]) -> Option<Vec<CopyRef<'a>>> {
    GRAPH.with_borrow_mut(|g| {
        let valid = g.plan(copies.iter().map(|c| Upload {
            dst: c.to.as_raw() as usize,
            src: c.from.as_raw() as usize,
            at: c.at,
            offset: c.offset,
            len: c.len,
            class: c.class as usize,
        }));
        if !valid || g.spans.len() > copies.len() + copies.len() / 2 {
            return None;
        }
        Some(
            g.spans
                .iter()
                .map(|s| {
                    let c = &copies[s.owner];
                    CopyRef { to: c.to, from: c.from, class: c.class, at: s.at, offset: s.offset, len: s.len }
                })
                .collect(),
        )
    })
}

// D3D12 enhanced texture range: a flat index (count zero), ALL, or
// a box in (mip, array slice, plane). Unknown encodings serialize.
pub(crate) type Range = [u32; 6];
fn valid(r: Range) -> bool {
    [0, 2, 4]
        .iter()
        .all(|&i| r[i + 1] != 0 && r[i].checked_add(r[i + 1]).is_some())
}
pub(crate) fn disjoint(a: Range, b: Range) -> bool {
    if a[1] == 0 || b[1] == 0 {
        return a[1] == 0 && b[1] == 0 && a[0] != u32::MAX && b[0] != u32::MAX && a[0] != b[0];
    }
    valid(a)
        && valid(b)
        && [0, 2, 4]
            .iter()
            .any(|&i| a[i] + a[i + 1] <= b[i] || b[i] + b[i + 1] <= a[i])
}

// Only unite adjacent boxes with identical extent in both other axes.
// Never bridge a hole or combine planes. Callers check resource and masks.
pub(crate) fn union(a: Range, b: Range) -> Option<Range> {
    if !valid(a) || !valid(b) {
        return None;
    }
    for i in [0, 2] {
        if (0..6).any(|k| k != i && k != i + 1 && a[k] != b[k]) {
            continue;
        }
        if a[i] + a[i + 1] == b[i] || b[i] + b[i + 1] == a[i] {
            let mut out = a;
            out[i] = a[i].min(b[i]);
            out[i + 1] = a[i + 1].checked_add(b[i + 1])?;
            return Some(out);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    fn w(dst: usize, src: usize, at: u64, offset: u64, len: u64) -> Upload {
        Upload {
            dst,
            src,
            at,
            offset,
            len,
            class: 0,
        }
    }
    #[test]
    fn middle_overwrite_and_exact_neighbors() {
        let mut g = Graph::default();
        assert!(g.plan([w(1, 9, 0, 11, 20), w(1, 8, 4, 0, 3), w(1, 8, 7, 3, 2)]));
        assert_eq!(
            g.spans,
            [
                Span {
                    owner: 0,
                    at: 0,
                    offset: 11,
                    len: 4
                },
                Span {
                    owner: 1,
                    at: 4,
                    offset: 0,
                    len: 5
                },
                Span {
                    owner: 0,
                    at: 9,
                    offset: 20,
                    len: 11
                }
            ]
        );
    }
    #[test]
    fn fall_back_on_alias_overflow_or_empty_range() {
        let mut g = Graph::default();
        assert!(!g.plan([w(1, 7, 0, 0, 4), w(2, 1, 0, 0, 4)]));
        assert!(!g.plan([w(1, 7, 0, u64::MAX, 1)]));
        assert!(!g.plan([w(1, 7, u64::MAX, 1, 1)]));
        assert!(!g.plan([w(1, 7, 0, 0, 0)]));
        assert!(g.plan([w(1, 7, 1, 0, 1)]));
        assert_eq!(g.spans.len(), 1);
    }
    #[test]
    fn randomized_replay_matches_every_byte() {
        let mut seed = 12345u32;
        let mut next = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 8) as usize
        };
        let mut g = Graph::default();
        for _ in 0..20000 {
            let input: Vec<_> = (0..next() % 52)
                .map(|_| {
                    w(
                        1 + next() % 4,
                        9 + next() % 3,
                        (next() % 128) as u64,
                        (next() % 200) as u64,
                        (1 + next() % 32) as u64,
                    )
                })
                .collect();
            assert!(g.plan(input.iter().copied()));
            let mut expected = [[(0, 0u64); 160]; 5];
            let mut actual = expected;
            for r in &input {
                for k in 0..r.len {
                    expected[r.dst][(r.at + k) as usize] = (r.src, r.offset + k);
                }
            }
            for s in &g.spans {
                let r = input[s.owner];
                for k in 0..s.len {
                    let b = &mut actual[r.dst][(s.at + k) as usize];
                    assert_eq!(*b, (0, 0));
                    *b = (r.src, s.offset + k);
                }
            }
            assert_eq!(actual, expected);
        }
    }
    #[test]
    fn exact_boxes_only() {
        let a = [0, 2, 3, 1, 0, 1];
        let b = [2, 1, 3, 1, 0, 1];
        assert!(disjoint(a, b));
        assert_eq!(union(a, b), Some([0, 3, 3, 1, 0, 1]));
        assert_eq!(union(b, a), union(a, b));
        assert_eq!(union(a, [2, 1, 4, 1, 0, 1]), None);
        assert_eq!(union(a, [3, 2, 3, 1, 0, 1]), None);
        assert!(!disjoint(a, [1, 1, 3, 1, 0, 1]));
        assert!(!disjoint([u32::MAX, 0, 0, 0, 0, 0], b));
        assert!(!disjoint([2, 0, 0, 0, 0, 0], a));
        assert!(disjoint([2, 0, 0, 0, 0, 0], [1, 0, 0, 0, 0, 0]));
        assert!(!disjoint([u32::MAX, 2, 3, 1, 0, 1], a));
    }
}
