//! Opt-in 6.3 experiments. Queue routing is advisory: only existing,
//! committed fence values establish dependencies. No title writes delayed.
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock, atomic::{AtomicU64, Ordering::Relaxed}};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode { Off, Batch, Present, Copy, Combined, Adaptive, Native64, Shader64, Lighting65, Shaders66 }
pub(crate) fn mode() -> Mode {
    static M: OnceLock<Mode> = OnceLock::new();
    *M.get_or_init(|| match std::env::var("VOID_FRAME_GRAPH").as_deref() {
        Ok("batch63") => Mode::Batch, Ok("present63") => Mode::Present,
        Ok("copy63") => Mode::Copy, Ok("serial63") => Mode::Combined,
        Ok("adaptive63") => Mode::Adaptive, Ok("native64") => Mode::Native64, Ok("shader64") => Mode::Shader64, Ok("lighting65") => Mode::Lighting65, Ok("shaders66") => Mode::Shaders66, _ => Mode::Off
    })
}
pub(crate) fn integrated69() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| adaptive() && std::env::var("LARP_VOID69").as_deref()==Ok("1"))
}
pub(crate) fn batch() -> bool { matches!(mode(), Mode::Batch | Mode::Combined) }
pub(crate) fn present() -> bool { matches!(mode(), Mode::Present | Mode::Combined) }
pub(crate) fn copy() -> bool { integrated69() || matches!(mode(), Mode::Copy | Mode::Combined) }
pub(crate) fn adaptive() -> bool { mode() == Mode::Adaptive }

static LIGHTING_BINDS: AtomicU64 = AtomicU64::new(0);
static LIGHTING_FALLBACK: AtomicU64 = AtomicU64::new(0);
pub(crate) fn lighting65_bound(hash: &str, replaced: bool) {
    if !matches!(mode(), Mode::Lighting65 | Mode::Shaders66) || !matches!(hash, "1cd9bc634417a981" | "78a7a69c077ecfdc") { return; }
    (if replaced { &LIGHTING_BINDS } else { &LIGHTING_FALLBACK }).fetch_add(1, Relaxed);
}

static RAY_BINDS: AtomicU64 = AtomicU64::new(0);
static RAY_FALLBACK: AtomicU64 = AtomicU64::new(0);
pub(crate) fn rays66_bound(hash: &str, replaced: bool) {
    if mode() != Mode::Shaders66 || !matches!(hash,
        "002e93a6cc2aa355" | "07c93bfb77fecebb" | "0e64f14fae060d04" |
        "96ccb14ef981fd85" | "dbdbf36298727135") { return; }
    (if replaced { &RAY_BINDS } else { &RAY_FALLBACK }).fetch_add(1, Relaxed);
}

static PREFIXES: AtomicU64 = AtomicU64::new(0);
static FUSED_LISTS: AtomicU64 = AtomicU64::new(0);
static FLUSHES: AtomicU64 = AtomicU64::new(0);
static SIGNAL_SAVED: AtomicU64 = AtomicU64::new(0);
static SWAP_BUFFERS: AtomicU64 = AtomicU64::new(0);
pub(crate) fn swap_buffers(n: u32) { SWAP_BUFFERS.store(u64::from(n), Relaxed); }
static PRESENTS: AtomicU64 = AtomicU64::new(0);
static PRESENT_US: AtomicU64 = AtomicU64::new(0);
static PRESENT_MAX_US: AtomicU64 = AtomicU64::new(0);
static PRESENT_AIR: AtomicU64 = AtomicU64::new(0);
static COPIES: AtomicU64 = AtomicU64::new(0);
static COPY_SAVED: AtomicU64 = AtomicU64::new(0);
static EXTRA_BYTES: AtomicU64 = AtomicU64::new(0);
static SAMPLES: AtomicU64 = AtomicU64::new(0);
static KNOWN: AtomicU64 = AtomicU64::new(0);
static UNKNOWN: AtomicU64 = AtomicU64::new(0);
static OFFLOAD: AtomicU64 = AtomicU64::new(0);
static REJECT_WAIT: AtomicU64=AtomicU64::new(0);
static REJECT_UNKNOWN: AtomicU64=AtomicU64::new(0);
static REJECT_SMALL: AtomicU64=AtomicU64::new(0);
static REJECT_WINDOW: AtomicU64=AtomicU64::new(0);
pub(crate) fn prefix(n: usize) { PREFIXES.fetch_add(1, Relaxed); FUSED_LISTS.fetch_add(n as u64, Relaxed); }
pub(crate) fn flush() { FLUSHES.fetch_add(1, Relaxed); }
pub(crate) fn signal_saved() { SIGNAL_SAVED.fetch_add(1, Relaxed); }
pub(crate) fn presented(us: u64, air: u64) {
    PRESENTS.fetch_add(1, Relaxed); PRESENT_US.fetch_add(us, Relaxed);
    PRESENT_MAX_US.fetch_max(us, Relaxed); PRESENT_AIR.fetch_add(air, Relaxed);
}
pub(crate) fn copied(before: usize, after: usize, extra: usize) {
    COPIES.fetch_add(before as u64, Relaxed);
    COPY_SAVED.fetch_add(before.saturating_sub(after) as u64, Relaxed);
    EXTRA_BYTES.fetch_add(extra as u64, Relaxed);
}

// A single source and destination per object, same offset on both.
// Only combine overlapping or contiguous bytes. No extra reads.
fn exact_ranges69(ranges: &[(usize,usize)]) -> Vec<(usize,usize)> {
    let mut out: Vec<(usize,usize)> = Vec::with_capacity(ranges.len());
    for &(lo,hi) in ranges {
        if lo==hi {continue}
        if let Some(last)=out.last_mut() && lo>=last.0 && lo<=last.1 {
            last.1=last.1.max(hi);
        } else {out.push((lo,hi));}
    }
    out
}

/// The destination is a private readback ring allocation. Only the original
/// ranges are published into guest memory. Copy adjacent small gaps in one
/// command, never past the last requested byte, with at most 4 KiB overfetch
/// and at most 12.5% extra bytes per object. Input is joined and sorted.
pub(crate) fn copy_plan(ranges: &[(usize, usize)]) -> (Vec<(usize,usize)>, usize) {
    if integrated69() { return (exact_ranges69(ranges),0); }
    let payload: usize = ranges.iter().map(|&(a,b)| b.saturating_sub(a)).fold(0, usize::saturating_add);
    let budget = (payload / 8).min(4096);
    let mut out: Vec<(usize,usize)> = Vec::with_capacity(ranges.len());
    let mut extra = 0usize;
    for &(a,b) in ranges {
        if let Some(last) = out.last_mut() {
            if let Some(gap) = a.checked_sub(last.1) {
                if gap <= 256 && extra.saturating_add(gap) <= budget {
                    last.1=b; extra+=gap; continue
                }
            }
        }
        out.push((a,b));
    }
    (out,extra)
}

/// A bounded, process-local calibration keyed by command tape and pipeline
/// identifiers, not resource addresses. Keep a smoothed conservative duration
/// of completed samples. No learned cost is used as a synchronization value.
#[derive(Default)]
struct Estimate { us: u64, count: u32 }
impl Estimate {
    fn add(&mut self, us: u64) {
        self.us = if self.count == 0 { us } else { (self.us * 7 + us + 4) / 8 };
        self.count = self.count.saturating_add(1);
    }
    fn known(&self) -> Option<u64> { (self.count >= 3).then_some(self.us.max(1)) }
}
static COSTS: Mutex<Option<HashMap<u64,Estimate>>> = Mutex::new(None);
pub(crate) fn observe(key: u64, us: u64) {
    if key==0 || us==0 || us>100_000 { return }
    let mut costs=COSTS.lock().unwrap_or_else(|e|e.into_inner());
    let costs=costs.get_or_insert_with(HashMap::new);
    if costs.len()>=8192 && !costs.contains_key(&key) {return}
    costs.entry(key).or_default().add(us);
    SAMPLES.fetch_add(1,Relaxed);
}
pub(crate) fn cost(key: u64) -> Option<u64> {
    if key==0 {return None}
    COSTS.lock().unwrap_or_else(|e|e.into_inner()).as_ref()?.get(&key)?.known()
}

/// Require a known job, an estimated independent graphics window, and a
/// material margin over queue handoff cost. Hysteresis favors a queue already
/// carrying useful work. Unknown timing folds only otherwise movable packets.
pub(crate) fn choose(known: Option<u64>, room: u64, title_wait: bool, on_secondary: bool) -> usize {
    if title_wait {REJECT_WAIT.fetch_add(1,Relaxed);return 0}
    let Some(work)=known else{REJECT_UNKNOWN.fetch_add(1,Relaxed);return 0};
    if integrated69() {
        let (lane,small)=partial69(work,room,on_secondary);
        if lane==0 {
            (if small {&REJECT_SMALL} else {&REJECT_WINDOW}).fetch_add(1,Relaxed);
        }
        return lane
    }
    let margin=if on_secondary {100}else{300};
    let minimum=if on_secondary {150}else{400};
    if work<minimum {REJECT_SMALL.fetch_add(1,Relaxed);return 0}
    if room<work.saturating_add(margin) {REJECT_WINDOW.fetch_add(1,Relaxed);return 0}
    1
}
// Estimate only the part of the job that can overlap. No prediction
// changes a hazard edge, a committed fence or title wait.
fn partial69(work:u64,room:u64,resident:bool)->(usize,bool){
    let handoff=if resident {80} else {200};
    let usable=work.min(room);
    (usize::from(usable>handoff),work<=handoff)
}
#[test]
fn partial_window_and_copy69(){
    assert_eq!(partial69(1800,600,false).0,1);
    assert_eq!(partial69(1800,100,false).0,0);
    assert_eq!(partial69(1800,100,true).0,1);
    assert_eq!(partial69(40,1000,true).0,0);
    assert_eq!(exact_ranges69(&[(0,8),(4,7),(8,12),(18,20)]),vec![(0,12),(18,20)]);
}
pub(crate) fn decision(known: Option<u64>, lane: usize) {
    (if known.is_some(){&KNOWN}else{&UNKNOWN}).fetch_add(1,Relaxed);
    if lane==1 {OFFLOAD.fetch_add(1,Relaxed);}
}

#[cfg(not(test))]
pub(crate) fn report() {
    let m=mode();
    if m==Mode::Off{return}
    let [native_ready,native_jobs,native_batches,native_done,native_fallback,native_join_ready,native_join_wait]=crate::native64::counters();
    tracing::info!(
        "VOID63 mode={} prefixes={} fused_lists={} forced_flushes={} signal_saved={} swap_buffers={} presents={} present_us={} present_max_us={} present_air={} copy_regions={} copy_saved={} extra_bytes={} samples={} known={} unknown={} offload={} native_ready={} native_jobs={} native_batches={} native_done={} native_fallback={} native_join_ready={} native_join_wait={} reject_wait={} reject_unknown={} reject_small={} reject_window={} shader_folds={} lighting_binds={} lighting_fallback={} ray_binds={} ray_fallback={} integrated69={} exact_folds69={} original_queues={}",
        match m {Mode::Off=>0,Mode::Batch=>1,Mode::Present=>2,Mode::Copy=>3,Mode::Combined=>4,Mode::Adaptive=>5,Mode::Native64=>6,Mode::Shader64=>7,Mode::Lighting65=>8,Mode::Shaders66=>9},
        PREFIXES.load(Relaxed),FUSED_LISTS.load(Relaxed),FLUSHES.load(Relaxed),SIGNAL_SAVED.load(Relaxed),
        SWAP_BUFFERS.load(Relaxed),PRESENTS.load(Relaxed),PRESENT_US.load(Relaxed),PRESENT_MAX_US.load(Relaxed),PRESENT_AIR.load(Relaxed),
        COPIES.load(Relaxed),COPY_SAVED.load(Relaxed),EXTRA_BYTES.load(Relaxed),
        SAMPLES.load(Relaxed),KNOWN.load(Relaxed),UNKNOWN.load(Relaxed),OFFLOAD.load(Relaxed),native_ready,native_jobs,native_batches,native_done,native_fallback,native_join_ready,native_join_wait,REJECT_WAIT.load(Relaxed),REJECT_UNKNOWN.load(Relaxed),REJECT_SMALL.load(Relaxed),REJECT_WINDOW.load(Relaxed),larp_shader::VOID64_SHIFT_FOLDS.load(Relaxed),LIGHTING_BINDS.load(Relaxed),LIGHTING_FALLBACK.load(Relaxed),RAY_BINDS.load(Relaxed),RAY_FALLBACK.load(Relaxed),u8::from(integrated69()),larp_shader::VOID69_FOLDS.load(Relaxed),u8::from(integrated69())
    );
}
#[cfg(test)]
pub(crate) fn report() {}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn copy_plan_never_changes_published_bytes() {
        let original=[(100,612),(620,1120),(1500,2000),(2008,2508)];
        let (plan,extra)=copy_plan(&original);
        assert_eq!(plan,vec![(100,1120),(1500,2508)]);
        assert_eq!(extra,16);
        let src: Vec<_>=(0..3000).map(|n| (n*7%251) as u8).collect();
        let mut private=vec![0;src.len()];
        for (a,b) in plan {private[a..b].copy_from_slice(&src[a..b]);}
        let mut guest=vec![255;src.len()];let mut reference=guest.clone();
        for (a,b) in original {guest[a..b].copy_from_slice(&private[a..b]);reference[a..b].copy_from_slice(&src[a..b]);}
        assert_eq!(guest,reference);
    }
    #[test]
    fn copy_budget_and_bounds(){
        let r=[(0,3),(9,12),(15,18)];assert_eq!(copy_plan(&r),(r.to_vec(),0));
        let r:Vec<_>=(0..100).map(|n|(n*1024,n*1024+900)).collect();
        let (p,e)=copy_plan(&r);assert!(e<=4096);assert!(p.len()<r.len());
        assert_eq!(p[0].0,0);assert_eq!(p.last().unwrap().1,r.last().unwrap().1);
    }
    #[test]
    fn learning_and_hysteresis(){
        let mut a=Estimate::default();a.add(500);a.add(500);assert_eq!(a.known(),None);
        a.add(500);assert_eq!(a.known(),Some(500));a.add(900);assert_eq!(a.known(),Some(550));
        assert_eq!(choose(None,5000,false,false),0);
        assert_eq!(choose(Some(500),799,false,false),0);
        assert_eq!(choose(Some(500),800,false,false),1);
        assert_eq!(choose(Some(500),800,true,false),0);
        assert_eq!(choose(Some(200),350,false,true),1);
        assert_eq!(choose(Some(200),350,false,false),0);
    }
}

static MESH_DROPS: AtomicU64 = AtomicU64::new(0);
static LAST_DROP_FRAME: AtomicU64 = AtomicU64::new(0);
pub(crate) fn mesh_drop(reason: &'static str, stride: u32, max: u32) {
    let frame = crate::frame::current();
    let count = MESH_DROPS.fetch_add(1, Relaxed) + 1;
    LAST_DROP_FRAME.store(frame, Relaxed);
    // Bound logging even if every recorded mesh is rejected.
    if count <= 8 || count.is_power_of_two() {
        tracing::warn!("VOID692 mesh_drop frame={} reason={} stride={} max={} total={}",
                       frame, reason, stride, max, count);
    }
}
pub(crate) fn stall_snapshot() {
    if integrated69() {
        tracing::warn!("VOID692 stall routing=original mesh_drops={} last_drop_frame={}",
                       MESH_DROPS.load(Relaxed), LAST_DROP_FRAME.load(Relaxed));
        super::frame61::report();
        report();
    }
}
