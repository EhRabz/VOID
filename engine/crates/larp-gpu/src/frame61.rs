//! Online submission DAG. A game may wait on the CPU for work midway through
//! a frame, so only predecessors that have actually been submitted are used.
//! Native lists stay intact. Resource edges guide placement, never authorise
//! deleting a D3D barrier or skipping the existing cross-flight checks.
pub(crate) mod next;
use next::Reason;
use crate::host::FastMap as HashMap;
use std::sync::{
    Mutex, OnceLock,
    atomic::{AtomicU64, Ordering::Relaxed},
};
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Mode {
    Off,
    Serial,
    Adaptive,
    Serial62,
    Shadow62,
    Adaptive62,
    Adaptive63,
    Observe69,
}
pub(crate) fn mode() -> Mode {
    static MODE: OnceLock<Mode> = OnceLock::new();
    *MODE.get_or_init(|| match std::env::var("VOID_FRAME_GRAPH").as_deref() {
        Ok("serial") => Mode::Serial,
        Ok("adaptive") => Mode::Adaptive,
        Ok("serial62") => Mode::Serial62,
        Ok("shadow62") => Mode::Shadow62,
        Ok("adaptive62") => Mode::Adaptive62,
        // Keep resource telemetry, but leave the title's physical lanes
        // and wait values intact. Ordinary V63A remains adaptive.
        Ok("adaptive63") if crate::frame63::integrated69() => Mode::Observe69,
        Ok("adaptive63") => Mode::Adaptive63,
        _ => Mode::Off,
    })
}
#[inline]
pub(crate) fn legacy_batches() -> bool {
    matches!(mode(), Mode::Adaptive | Mode::Serial)
}
#[inline]
pub(crate) fn enabled() -> bool {
    !matches!(mode(), Mode::Off | Mode::Serial62 | Mode::Shadow62)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Op {
    Draw,
    Mesh,
    Dispatch,
    Indirect,
    IndirectCompute,
    Copy,
    Resolve,
    Clear,
    Ray,
    Barrier,
    SplitBarrier,
    Query,
    Upscale,
    Other,
}
#[derive(Default)]
pub(crate) struct Tape(Mutex<Vec<(Op, u32)>>);
impl Tape {
    pub(crate) fn boundary(&self, incoming: Op) -> bool {
        next::boundary(&self.0.lock().unwrap_or_else(|e| e.into_inner()), incoming)
    }
    #[inline]
    pub(crate) fn record(&self, op: Op) {
        if !enabled() {
            return;
        }
        let mut runs = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((last, n)) = runs.last_mut()
            && *last == op
        {
            *n = n.saturating_add(1);
            return;
        }
        // A pathological list stays on its original queue. Bound telemetry
        // storage even if the title never submits or resets the list.
        if runs.len() >= 4096 {
            if runs.len() == 4096 {
                runs.push((Op::Other, 1));
            }
            return;
        }
        runs.push((op, 1));
    }
    pub(crate) fn reset(&self) {
        if enabled() {
            self.0.lock().unwrap_or_else(|e| e.into_inner()).clear();
        }
    }
    pub(crate) fn hash(&self, h: &mut impl std::hash::Hasher) {
        use std::hash::Hash;
        self.0.lock().unwrap_or_else(|e|e.into_inner()).hash(h);
    }
    pub(crate) fn append(&self, packet: &mut Packet) -> bool {
        packet.lists += 1;
        let runs = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let mut work=false;
        for &(op, n) in runs.iter() {
            work |= !matches!(op, Op::Barrier | Op::SplitBarrier);
            packet.add(op, n);
        }
        work
    }
}
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub(crate) enum Key {
    Texture(usize),
    Page(usize),
    Ray,
    Shadow(usize),
}
#[derive(Default)]
pub(crate) struct Packet {
    pub lists: u64,
    pub pinned: bool,
    reasons: u32,
    completion: bool,
    pub access: HashMap<Key, bool>,
    pub subresources: u64,
    draws: u64,
    compute: u64,
    copies: u64,
    ray: u64,
    segments: u64,
    ops: u64,
    pub(crate) known_us: u64,
    pub(crate) unknown_costs: u64,
}
impl Packet {
    pub(crate) fn pin(&mut self, reason: Reason) {
        self.pinned = true;
        self.reasons |= 1 << (reason as usize);
    }
    pub(crate) fn writes(&mut self, ends: bool, writes: bool, adaptive62: bool) {
        if ends || writes {
            // Only the existing, explicitly signalled cut is movable. The
            // native queue publishes its value using the actual group mark.
            if ends && writes && adaptive62 {
                self.completion = true;
            } else {
                self.pin(Reason::Write);
            }
        }
    }

    fn add(&mut self, op: Op, n: u32) {
        let n = u64::from(n);
        self.ops += n;
        self.segments += 1;
        match op {
            Op::Draw | Op::Mesh | Op::Indirect => self.draws += n,
            Op::Dispatch | Op::IndirectCompute => self.compute += n,
            Op::Copy => self.copies += n,
            Op::Ray => self.ray += n,
            Op::Barrier => {}
            Op::SplitBarrier => self.pin(Reason::SplitBarrier),
            Op::Clear => self.pin(Reason::Clear),
            Op::Query => self.pin(Reason::Query),
            Op::Resolve => self.pin(Reason::Resolve),
            Op::Upscale => self.pin(Reason::Foreign),
            Op::Other => self.pin(Reason::Unknown),
        }
    }
    pub(crate) fn touch(&mut self, k: Key, write: bool) {
        if self.access.len() >= 16384 {
            self.pin(Reason::Capacity);
            return;
        }
        *self.access.entry(k).or_default() |= write;
    }
    // Use guest pages across shadow identities, rounding outwards. Large or
    // invalid spans retain native routing. Physical shadow keys are separate.
    pub(crate) fn span(&mut self, at: usize, len: usize, write: bool) {
        if len == 0 {
            return;
        }
        let Some(last) = at.checked_add(len - 1) else {
            self.pin(Reason::Range);
            return;
        };
        let (lo, hi) = (at >> 16, last >> 16);
        if hi - lo >= 256 {
            self.pin(Reason::Range);
            return;
        }
        for page in lo..=hi {
            self.touch(Key::Page(page), write)
        }
    }
}
#[derive(Debug, Default, Clone, Copy)]
struct Access {
    writer: usize,
    readers: [usize; 2],
}
#[derive(Debug, Default)]
struct Node {
    end: u64,
    fence: u64,
    lane: usize,
    parents: [usize; 2],
}
#[derive(Default)]
pub(crate) struct Graph {
    frame: Option<u64>,
    nodes: Vec<Node>, // one plus index, zero is the frame entry
    resources: HashMap<Key, Access>,
    tails: [usize; 2],
    // Physical lane and signal of the last logical compute submission.
    // Never clear this at Present. Frames can be in flight simultaneously.
    last_compute: Option<(usize, u64)>,
    // Cost model only. The real fence above survives frame boundaries.
    compute_end69: u64,
    saturated: bool,
    scratch: HashMap<Key, bool>,
}
pub(crate) struct Route {
    pub lane: usize,
    pub after: [u64; 2],
}
static FRAMES: AtomicU64 = AtomicU64::new(0);
static PACKETS: AtomicU64 = AtomicU64::new(0);
static LISTS: AtomicU64 = AtomicU64::new(0);
static OPS: AtomicU64 = AtomicU64::new(0);
static DRAWS: AtomicU64 = AtomicU64::new(0);
static DISPATCHES: AtomicU64 = AtomicU64::new(0);
static RAYS: AtomicU64 = AtomicU64::new(0);
static COPIES: AtomicU64 = AtomicU64::new(0);
static EDGES: AtomicU64 = AtomicU64::new(0);
static HAZARDS: AtomicU64 = AtomicU64::new(0);
static SUBS: AtomicU64 = AtomicU64::new(0);
static SEGMENTS: AtomicU64 = AtomicU64::new(0);
static GPU1: AtomicU64 = AtomicU64::new(0);
static FOLDED: AtomicU64 = AtomicU64::new(0);
static PINNED: AtomicU64 = AtomicU64::new(0);
static SWITCH: AtomicU64 = AtomicU64::new(0);
static OVERFLOW: AtomicU64 = AtomicU64::new(0);
static UPLOADS: AtomicU64 = AtomicU64::new(0);
static SAVED: AtomicU64 = AtomicU64::new(0);
static MERGED: AtomicU64 = AtomicU64::new(0);
pub(crate) fn merged(n: usize) {
    if n > 0 {
        MERGED.fetch_add(n as u64, Relaxed);
    }
}
static REQUIRED: AtomicU64 = AtomicU64::new(0);
static WAIT: AtomicU64 = AtomicU64::new(0);
static PLAN_NS: AtomicU64 = AtomicU64::new(0);
pub(crate) fn upload(count: usize, saved: u64) {
    UPLOADS.fetch_add(count as u64, Relaxed);
    SAVED.fetch_add(saved, Relaxed);
}
pub(crate) fn waited() {
    WAIT.fetch_add(1, Relaxed);
}
pub(crate) fn planning(t: std::time::Instant) {
    PLAN_NS.fetch_add(t.elapsed().as_nanos() as u64, Relaxed);
}
impl Graph {
    pub(crate) fn plan(
        &mut self,
        frame: u64,
        logical: usize,
        after: [u64; 2],
        describe: impl FnOnce(&mut Packet),
    ) -> Route {
        // The caller holds the host submission lock. Reuse the resource map
        // across submissions, without retaining title objects beyond submit.
        let mut packet = Packet {
            access: std::mem::take(&mut self.scratch),
            ..Packet::default()
        };
        describe(&mut packet);
        let route = self.route(frame, logical, after, &packet, mode());
        packet.access.clear();
        if packet.access.capacity() <= 4096 {
            self.scratch = packet.access;
        }
        route
    }
    fn end(&self, id: usize) -> u64 {
        if id == 0 { 0 } else { self.nodes[id - 1].end }
    }
    pub(crate) fn route(
        &mut self,
        frame: u64,
        logical: usize,
        mut after: [u64; 2],
        p: &Packet,
        mode: Mode,
    ) -> Route {
        if self.frame != Some(frame) {
            self.nodes.clear();
            self.resources.clear();
            self.tails = [0; 2];
            self.saturated = false;
            self.frame = Some(frame);
            self.compute_end69=0;
            FRAMES.fetch_add(1, Relaxed);
        }
        if !self.saturated
            && (self.nodes.len() >= 8192 || self.resources.len() + p.access.len() > 131072)
        {
            self.saturated = true;
            OVERFLOW.fetch_add(1, Relaxed);
        }
        let mut parents = [0; 2];
        let mut hazards = 0;
        // A later node on a physical lane subsumes all earlier nodes on it.
        // Edges are always backward, so packet insertion order is topological.
        let mut depend = |id: usize| {
            if id != 0 {
                let q = self.nodes[id - 1].lane;
                parents[q] = parents[q].max(id);
                hazards += 1;
            }
        };
        if !self.saturated {
            for (key, &write) in &p.access {
                if let Some(a) = self.resources.get(key) {
                    depend(a.writer);
                    if write {
                        for r in a.readers {
                            depend(r);
                        }
                    }
                }
            }
        }
        let mut lane = if mode == Mode::Serial { 0 } else { logical };
        if logical == 1 {
            // A DIRECT list may stay on the original second DIRECT queue or
            // join graphics. Never turn a graphics list into a COPY list.
            let work = p.compute * 4 + p.ray * 8 + p.copies;
            let must_pin =
                p.pinned || self.saturated || p.draws != 0 || work == 0 || p.access.is_empty();
            if matches!(mode, Mode::Adaptive62 | Mode::Adaptive63) {
                let mut reasons = p.reasons;
                for (condition, why) in [
                    (self.saturated, Reason::Overflow),
                    (p.draws != 0, Reason::Graphics),
                    (work == 0, Reason::Empty),
                    (p.access.is_empty(), Reason::Untracked),
                ] {
                    if condition {
                        reasons |= 1 << (why as usize);
                    }
                }
                next::record_reasons(reasons, p.completion, must_pin);
            }
            if must_pin {
                PINNED.fetch_add(1, Relaxed);
            }
            if matches!(mode, Mode::Adaptive | Mode::Adaptive62 | Mode::Adaptive63) && !must_pin {
                let graphics_tail = self.end(self.tails[0]);
                let ready = self.end(parents[0]).max(self.end(self.tails[1]));
                // Estimated command units, not milliseconds. Crossing back
                // must save more than the conservative switching penalty.
                let penalty = if self.last_compute.is_some_and(|(q, _)| q == 0) {
                    6
                } else {
                    2
                };
                if mode == Mode::Adaptive63 {
                    let known = (p.unknown_costs == 0 && p.known_us > 0).then_some(p.known_us);
                    // A job folded onto graphics cannot be overtaken when
                    // switching back, even without an explicit resource edge.
                    let ready=if crate::frame63::integrated69() {
                        ready.max(self.compute_end69)
                    } else {ready};
                    let room = graphics_tail.saturating_sub(ready);
                    lane = crate::frame63::choose(known, room, after[0]!=0,
                        self.last_compute.is_some_and(|(q,_)|q==1));
                    crate::frame63::decision(known,lane);
                } else if mode == Mode::Adaptive62 {
                    // A synchronized or small job does not buy a second queue.
                    // Only use it when both the available window and the job
                    // exceed the handoff cost. Never use a guessed time as a fence.
                    let room = graphics_tail.saturating_sub(ready);
                    if after[0] != 0 || room.min(work) <= penalty || work < 8 {
                        lane = 0;
                    }
                } else if (after[0] != 0
                    || graphics_tail.saturating_sub(ready) <= penalty
                    || work <= 2)
                    && self.end(self.tails[1]) <= graphics_tail + penalty
                {
                    lane = 0;
                }
            }
            if mode != Mode::Observe69
                && let Some((prior, fence)) = self.last_compute
                && prior != lane
            {
                after[prior] = after[prior].max(fence);
                SWITCH.fetch_add(1, Relaxed);
            }
            if lane == 0 {
                FOLDED.fetch_add(1, Relaxed);
            } else {
                GPU1.fetch_add(1, Relaxed);
            }
        }
        if !self.saturated {
            // A real conflict on the other lane must be fenced. Do this
            // before adding heuristic cost edges. Only committed predecessor
            // signals may be added, never a guessed future fence value.
            let other = 1 - lane;
            // In observation mode the host uses its original cross-flight
            // checks below the planner. Never inject synthetic queue waits.
            if mode != Mode::Observe69
                && let Some(i) = parents[other].checked_sub(1) {
                let signal = self.nodes[i].fence;
                if signal > after[other] {
                    after[other] = signal;
                    REQUIRED.fetch_add(1, Relaxed);
                }
            }
            parents[lane] = self.tails[lane];
            if logical == 1
                && let Some((q, _)) = self.last_compute
            {
                parents[q] = self.tails[q];
            }
            if after[1 - lane] != 0 || p.pinned {
                parents[1 - lane] = self.tails[1 - lane];
            }
            let cost = if mode == Mode::Adaptive63 {
                // Sum measured durations; unknowns add no speculative room.
                p.known_us.max(1)
            } else {1 + p.draws + p.compute * 4 + p.ray * 8 + p.copies};
            let end = self.end(parents[0]).max(self.end(parents[1])).saturating_add(cost);
            let id = self.nodes.len() + 1;
            self.nodes.push(Node {
                end,
                lane,
                parents,
                fence: 0,
            });
            self.tails[lane] = id;
            EDGES.fetch_add(
                self.nodes[id - 1]
                    .parents
                    .iter()
                    .filter(|&&i| i != 0)
                    .count() as u64,
                Relaxed,
            );
            for (&key, &write) in &p.access {
                let a = self.resources.entry(key).or_default();
                if write {
                    a.readers = [0; 2];
                    a.writer = id;
                } else {
                    a.readers[lane] = id;
                }
            }
        }
        PACKETS.fetch_add(1, Relaxed);
        LISTS.fetch_add(p.lists, Relaxed);
        OPS.fetch_add(p.ops, Relaxed);
        DRAWS.fetch_add(p.draws, Relaxed);
        DISPATCHES.fetch_add(p.compute, Relaxed);
        RAYS.fetch_add(p.ray, Relaxed);
        COPIES.fetch_add(p.copies, Relaxed);
        HAZARDS.fetch_add(hazards, Relaxed);
        SUBS.fetch_add(p.subresources, Relaxed);
        SEGMENTS.fetch_add(p.segments, Relaxed);
        Route { lane, after }
    }
    pub(crate) fn commit(&mut self, logical: usize, lane: usize, fence: u64) {
        // Host::submit holds the submission lock from route to commit.
        if !self.saturated
            && let Some(last) = self.nodes.last_mut()
        {
            debug_assert_eq!(last.lane, lane);
            last.fence = fence;
        }
        if logical == 1 {
            self.last_compute = Some((lane, fence));
            if !self.saturated { self.compute_end69=self.end(self.tails[lane]); }
        }
    }
}
#[cfg(not(test))]
pub(crate) fn report() {
    if enabled() {
        tracing::info!(
            "VOID61_GRAPH frames={} packets={} lists={} ops={} segments={} draws={} dispatches={} rt={} copies={} edges={} hazards={} subresources={} secondary={} folded={} pinned={} switches={} overflow={} uploads={} saved_bytes={} barrier_merges={} resource_fences={} waits={} plan_us={} adaptive={}",
            FRAMES.load(Relaxed),
            PACKETS.load(Relaxed),
            LISTS.load(Relaxed),
            OPS.load(Relaxed),
            SEGMENTS.load(Relaxed),
            DRAWS.load(Relaxed),
            DISPATCHES.load(Relaxed),
            RAYS.load(Relaxed),
            COPIES.load(Relaxed),
            EDGES.load(Relaxed),
            HAZARDS.load(Relaxed),
            SUBS.load(Relaxed),
            GPU1.load(Relaxed),
            FOLDED.load(Relaxed),
            PINNED.load(Relaxed),
            SWITCH.load(Relaxed),
            OVERFLOW.load(Relaxed),
            UPLOADS.load(Relaxed),
            SAVED.load(Relaxed),
            MERGED.load(Relaxed),
            REQUIRED.load(Relaxed),
            WAIT.load(Relaxed),
            PLAN_NS.load(Relaxed) / 1000,
            u8::from(matches!(mode(), Mode::Adaptive | Mode::Adaptive62 | Mode::Adaptive63))
        );
    }
}
#[cfg(test)]
pub(crate) fn report() {}

#[cfg(test)]
mod tests {
    use super::*;
    fn packet(op: Op, n: u32, key: usize, write: bool) -> Packet {
        let mut p = Packet::default();
        p.add(op, n);
        p.touch(Key::Texture(key), write);
        p
    }
    #[test]
    fn integrated_preserves_lanes_and_title_waits() {
        let mut graph = Graph::default();
        for frame in 0..3 {
            for (logical, op, waits, signal) in [
                (0, Op::Draw, [0, 0], 40),
                (1, Op::Dispatch, [1, 0], 23),
                (0, Op::Mesh, [0, 2], 41),
                (1, Op::IndirectCompute, [0, 0], 24),
            ] {
                let p = packet(op, 1, 7, true);
                let r = graph.route(frame, logical, waits, &p, Mode::Observe69);
                assert_eq!((r.lane, r.after), (logical, waits));
                graph.commit(logical, r.lane, signal + 100 * frame);
            }
        }
    }
    #[test]
    fn gated_signal_keeps_real_handoff_order() {
        let mut g = Graph::default();
        let mut p = packet(Op::Dispatch, 1, 2, true);
        p.writes(true, true, true);
        assert!(!p.pinned);
        let a = Mode::Adaptive62;
        assert_eq!(g.route(0, 1, [0; 2], &p, a).lane, 0);
        g.commit(1, 0, 19);
        g.route(0, 0, [0; 2], &packet(Op::Draw, 30, 3, true), a);
        g.commit(0, 0, 20);
        let r = g.route(0, 1, [0; 2], &packet(Op::Dispatch, 5, 4, false), a);
        assert_eq!((r.lane, r.after), (1, [19, 0]));
        g.commit(1, 1, 7);
        let r = g.route(1, 1, [2, 0], &p, a);
        assert_eq!((r.lane, r.after), (0, [2, 7]));
        p.writes(false, true, true);
        assert!(p.pinned);
        let mut old = Packet::default();
        old.writes(true, true, false);
        assert!(old.pinned);
    }
    #[test]
    fn tape_clears_between_recordings() {
        if !enabled() {
            return;
        }
        let tape = Tape::default();
        tape.record(Op::Draw);
        tape.record(Op::Draw);
        tape.record(Op::Dispatch);
        let mut p = Packet::default();
        tape.append(&mut p);
        assert_eq!((p.segments, p.ops, p.draws, p.compute), (2, 3, 2, 1));
        tape.reset();
        for _ in 0..3000 {
            tape.record(Op::Draw);
            tape.record(Op::Copy);
        }
        let mut q = Packet::default();
        tape.append(&mut q);
        assert!(q.pinned);
        assert_eq!(q.compute, 0);
        assert!(q.segments <= 4097);
    }
    #[test]
    fn independent_then_conflicting_then_pinned_across_present() {
        let mut g = Graph::default();
        let a = Mode::Adaptive;
        g.route(10, 0, [0; 2], &packet(Op::Draw, 40, 1, true), a);
        g.commit(0, 0, 4);
        let r = g.route(10, 1, [0; 2], &packet(Op::Dispatch, 2, 2, false), a);
        assert_eq!((r.lane, r.after), (1, [0, 0]));
        g.commit(1, 1, 61);
        let r = g.route(10, 1, [0, 57], &packet(Op::Dispatch, 1, 1, false), a);
        assert_eq!((r.lane, r.after), (0, [0, 61]));
        g.commit(1, 0, 5);
        let r = g.route(11, 1, [0; 2], &packet(Op::Query, 1, 4, false), a);
        assert_eq!((r.lane, r.after), (1, [5, 0]));
        assert_eq!(g.nodes[0].parents, [0, 0]);
        assert!(!g.resources.contains_key(&Key::Texture(1)));
        g.commit(1, 1, 62);
        let r = g.route(12, 1, [0, 81], &packet(Op::Dispatch, 1, 4, false), a);
        assert_eq!((r.lane, r.after), (0, [0, 81]));
    }
    #[test]
    fn aliased_pages_and_physical_hazards() {
        let mut g = Graph::default();
        let mut p = Packet::default();
        p.add(Op::Query, 1);
        p.span(65535, 2, true);
        g.route(1, 1, [0; 2], &p, Mode::Adaptive);
        g.commit(1, 1, 3);
        let mut q = Packet::default();
        q.span(65539, 4, false);
        let r = g.route(1, 0, [0; 2], &q, Mode::Adaptive);
        assert_eq!(r.after, [0, 3]); // RAW
        g.commit(0, 0, 6);
        let r = g.route(1, 1, [0; 2], &p, Mode::Adaptive);
        assert_eq!(r.after, [6, 0]); // WAR
        g.commit(1, 1, 7);
        let r = g.route(1, 0, [0; 2], &p, Mode::Adaptive);
        assert_eq!(r.after, [0, 7]); // WAW
        g.commit(0, 0, 9);
        let r = g.route(1, 1, [14, 0], &p, Mode::Adaptive);
        assert_eq!(r.after, [14, 0]); // do not replace stronger title order
    }
    #[test]
    fn range_limits_and_opaque_work_keep_native_lane() {
        let mut p = packet(Op::Dispatch, 1, 5, false);
        p.span(usize::MAX, 2, true);
        assert!(p.pinned);
        let mut g = Graph::default();
        assert_eq!(g.route(1, 1, [0; 2], &p, Mode::Adaptive).lane, 1);
        p.pinned = false;
        p.span(0, 257 * 65536, false);
        assert!(p.pinned);
        assert_eq!(g.route(1, 1, [0; 2], &p, Mode::Serial).lane, 0);
    }
    #[test]
    fn adaptive63_uses_measured_window_and_real_handoff() {
        let mut g = Graph::default();
        let mut graphics = packet(Op::Draw, 10, 1, true);
        graphics.known_us = 2500;
        let mut compute = packet(Op::Dispatch, 2, 2, true);
        compute.known_us = 600;
        assert_eq!(g.route(1, 0, [0; 2], &graphics, Mode::Adaptive63).lane, 0);
        g.commit(0, 0, 11);
        let r = g.route(1, 1, [0; 2], &compute, Mode::Adaptive63);
        assert_eq!((r.lane, r.after), (1, [0, 0]));
        g.commit(1, 1, 7);
        let mut unknown = packet(Op::Dispatch, 1, 3, true);
        unknown.unknown_costs = 1;
        let r = g.route(1, 1, [11, 0], &unknown, Mode::Adaptive63);
        assert_eq!((r.lane, r.after), (0, [11, 7]));
        g.commit(1, 0, 12);
        let r = g.route(2, 1, [0, 0], &compute, Mode::Adaptive63);
        assert_eq!(r.lane, 0);
    }
    #[test]
    fn adaptive62_stream_preserves_dependency_fences() {
        let mut g = Graph::default();
        let mut signals = [0u64; 2];
        let mut writers = [None; 31];
        let mut readers = [[0u64; 2]; 31];
        let mut prior = None;
        let mut switched = 0;
        let mut seed = 31u32;
        for i in 0..48000 {
            let frame = i / 120;
            if i % 120 == 0 {
                writers.fill(None);
                readers.fill([0; 2]);
            }
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let logical = (seed >> 31) as usize;
            let k = (seed as usize >> 11) % 31;
            let write = seed & 4 == 0;
            let mut p = packet(
                if logical == 0 { Op::Draw } else { Op::Dispatch },
                1 + seed % 13,
                k,
                write,
            );
            if logical == 1 && seed & 8 != 0 {
                p.writes(true, true, true);
            }
            if seed % 19 == 0 {
                p.pin(Reason::Query);
            }
            let explicit = if seed % 7 == 0 { signals } else { [0; 2] };
            let r = g.route(frame, logical, explicit, &p, Mode::Adaptive62);
            for q in 0..2 {
                assert!((explicit[q]..=signals[q]).contains(&r.after[q]));
            }
            if p.pinned || logical == 0 {
                assert_eq!(r.lane, logical);
            }
            let other = 1 - r.lane;
            if let Some((q, f)) = writers[k]
                && q == other
            {
                assert!(r.after[q] >= f);
            }
            if write {
                assert!(r.after[other] >= readers[k][other]);
            }
            signals[r.lane] += 1;
            let fence = signals[r.lane];
            if logical == 1 {
                if let Some((q, f)) = prior
                    && q != r.lane
                {
                    switched += 1;
                    assert!(r.after[q] >= f);
                }
                prior = Some((r.lane, fence));
            }
            if write {
                writers[k] = Some((r.lane, fence));
                readers[k] = [0; 2];
            } else {
                readers[k][r.lane] = fence;
            }
            g.commit(logical, r.lane, fence);
        }
        assert!(switched > 500);
    }
    #[test]
    fn bounded_graph_and_generated_stream() {
        let mut g = Graph::default();
        let mut signals = [0u64; 2];
        let mut prev = None;
        let mut seed = 1u32;
        for i in 0..9000 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let logical = (seed >> 31) as usize;
            let p = packet(
                if logical == 1 { Op::Dispatch } else { Op::Draw },
                1 + seed % 10,
                (seed as usize >> 8) % 17,
                seed & 1 == 0,
            );
            let r = g.route(5, logical, [0; 2], &p, Mode::Adaptive);
            for q in 0..2 {
                assert!(r.after[q] <= signals[q]);
            }
            if i < 8192 {
                assert!(g.nodes[i].parents.iter().all(|&id| id <= i));
            } else {
                assert_eq!(r.lane, logical);
            }
            signals[r.lane] += 1;
            g.commit(logical, r.lane, signals[r.lane]);
            if logical == 1 {
                if let Some((q, f)) = prev
                    && q != r.lane
                {
                    assert!(r.after[q] >= f);
                }
                prev = Some((r.lane, signals[r.lane]));
            }
        }
        assert!(g.saturated);
        assert_eq!(g.nodes.len(), 8192);
        g.route(6, 0, [0; 2], &Packet::default(), Mode::Adaptive);
        assert!(!g.saturated);
        assert_eq!(g.nodes.len(), 1);
    }
}
