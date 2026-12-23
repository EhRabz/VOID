//! Where the card's time goes: as zones in the profiler (builds that are
//! its client, `larp_tracy::ON`), and in any build with
//! `LARP_CARD_TIMES` set as sums by what ran, printed with the frame
//! line ([`report`]). Nothing otherwise.
//!
//! A host list recorded while a profiler is connected, or with the sums
//! on, takes a timestamp
//! of the card's clock at its start ([`START`]) and wherever the work
//! recorded into it becomes another kind ([`mark`]): draws into another set of targets, dispatches of
//! another program, work of the layer's own, the title's next render
//! phase ([`title_records`]). Each of these places ends the host's render
//! pass anyway, or follows a call that did. The list's close takes the last
//! one and copies them all into a buffer of the list's that stays mapped.
//!
//! Nothing waits for them. When the list's flight lands
//! ([`landed`], the thread that lands flights) the values are there, and
//! each stretch between two of them goes to the profiler as a zone on the
//! row of the host queue that ran the list, inside a zone for the title's
//! phase where one was named.
//!
//! What a zone's length is: the time between two timestamps on one queue.
//! The card runs both queues at once, so a zone holds whatever the other
//! queue's work took from it.
//! A list holds at most [`limit`] marks; what it records past them is in
//! the last zone.
//!
//! The layer's own lists, those no title list is recorded into, take
//! timestamps the same way ([`layer`]): each is one kind of work under a
//! name of its own, its first timestamp at its start, the last at its
//! close ([`layer_close`]). They are the sends ahead of a submission's
//! lists on the graphics queue (uploads into texture objects, the texture
//! events' uploads, readback objects' bytes,
//! card copies brought up to date, copies between card copies), and among
//! its lists on its queue the title's waits recorded again, the state
//! preludes, the copies back behind the lists, the compare of card copies,
//! and the present's copy. Their marks are kept on the thread that
//! prepares the submission ([`LAYERS`]) and go with its flight
//! ([`layers_sent`]), whose landing lands them in the order the queues ran
//! them ([`layers_landed`]). The time between two lists' zones on a queue
//! is the card idle, or lists that take no timestamps: the copy queue's
//! (below), those of the layer's that are no flight's (the relay's fetch of card
//! copies' pieces, frame generation's), and every list of a submission
//! that was waited for at once, which lands nothing.
//!
//! The copy queue's lists take none. Its timestamps are a query heap of
//! their own kind, and under vkd3d-proton the copy queue is the card's
//! transfer-only queue family where it has one (`device.c`,
//! `VKD3D_QUEUE_FAMILY_TRANSFER`), while the runtime resets and reads a
//! timestamp heap with `vkCmdResetQueryPool` and
//! `vkCmdCopyQueryPoolResults` in the list's own command buffer
//! (`command.c`, `d3d12_command_list_EndQuery`, `_ResolveQueryData`),
//! commands Vulkan allows on graphics and compute queues only. With them
//! on the copy queue's lists the card stopped at the third frame on the
//! NVIDIA driver. What the copy queue costs the host queues is in the time
//! their submissions stand behind a wait for it ([`behind`]).
//!
//! The sums (`LARP_CARD_TIMES`, [`times`]): each stretch between two
//! timestamps is added to its mark's name when the list lands, by queue, and
//! the frame line is followed by the heaviest forty. Dispatches go under
//! their program, and with the sums on so do draws, under their pipeline's
//! programs (not their set of targets, the profiler's coarser zones): a
//! timestamp wherever the draws change pipeline. Under vkd3d-proton that
//! does not end its render pass: a timestamp whose index the list has not
//! used yet is written inside the open pass, its reset moved to the list's
//! start (`d3d12_command_list_EndQuery`). A stretch runs to the
//! next mark, so it holds what the title recorded after the work it is
//! named for (clears, copies, barriers) and the layer's own work there.
//! The layer's upscaler is the exception: a mark behind it
//! ([`AFTER_UPSCALER`]) ends its stretch where its work ends.
//! Marks a full list could not take are counted ([`FULL`]): their work is
//! in the stretch of the list's last mark. With the sums on, the time
//! between the end of one list and the start of the next on a queue goes
//! there too ([`BETWEEN`], [`between`]): what no timestamp accounts for.
//! It is told apart by how the next list came to the queue ([`sending`]):
//! between two lists of one submission, which the queue had together;
//! before a submission's first list, the part before the submission was
//! sent, where the queue had nothing to run, and the part after, where it
//! had the list and did not begin it, by the waits the queue was told to
//! make ahead of the submission ([`behind`]: for the copy queue's fence,
//! the other queue's, the relay's fetch), with how long the submission
//! had been sent when the list ahead of it ended: one sent long before
//! did not stand for work that was sent just ahead of it. What else stands where the queue
//! had the list: lists that take no timestamps, the host's own step from
//! one list to the next, and the read-back of the list before, which is
//! behind its last timestamp. That last is measured: one
//! close in [`PROBE_EVERY`] reads its timestamps back twice with a
//! timestamp between, and the report scales what the first took.

use crate::host::HostList;
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use windows::Win32::Graphics::Direct3D12::{
    D3D12_HEAP_FLAG_NONE, D3D12_HEAP_PROPERTIES, D3D12_HEAP_TYPE_READBACK, D3D12_QUERY_HEAP_DESC,
    D3D12_QUERY_HEAP_TYPE_TIMESTAMP, D3D12_QUERY_TYPE_TIMESTAMP, D3D12_RESOURCE_DESC, D3D12_RESOURCE_DIMENSION_BUFFER,
    D3D12_RESOURCE_STATE_COPY_DEST, D3D12_TEXTURE_LAYOUT_ROW_MAJOR, ID3D12GraphicsCommandList, ID3D12QueryHeap,
    ID3D12Resource,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC;
use windows::core::Interface;

/// The mark at the start of a list ([`own`]): what the title records before
/// its first draw or dispatch there (clears, copies, barriers).
pub(crate) const START: &str = "list start, before a draw or dispatch";

/// The mark behind the layer's answer to the title's upscaler dispatch
/// ([`own`]; `crate::dlss`, `crate::fsr`): what the title records from
/// there to its next draw or dispatch (copies, clears, barriers), which
/// the stretches of the upscaler and of the layer's work with it would
/// hold otherwise.
pub(crate) const AFTER_UPSCALER: &str = "the title's work behind its upscaler dispatch";

/// Whether the card's time is summed by what ran (`LARP_CARD_TIMES`
/// set and not 0).
pub(crate) fn times() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("LARP_CARD_TIMES").is_ok_and(|value| !value.is_empty() && value != "0"))
}

/// Whether lists take timestamps at all in this run.
#[inline(always)]
fn on() -> bool {
    larp_tracy::ON || times()
}

pub(crate) fn mrt77() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    times() && *ENABLED.get_or_init(|| std::env::var("VOID_MRT77").as_deref() == Ok("1"))
}

/// Whether a draw is marked by its pipeline and not by its targets.
#[inline(always)]
pub(crate) fn draws_by_pipeline() -> bool {
    static COARSE: OnceLock<bool> = OnceLock::new();
    times() && !*COARSE.get_or_init(|| std::env::var("VOID_GPU_ZONES_COARSE").as_deref()==Ok("1"))
}

/// Marks a list keeps: one timestamp each and one at the close. By
/// pipeline a list marks far more often than for the profiler's zones.
fn limit() -> usize {
    if times() { 4095 } else { 255 }
}

/// Marks not taken since the last report because their list was full.
static FULL: AtomicU64 = AtomicU64::new(0);

/// Frames presented since the last report: what the sums are divided by.
/// (The frame line's own count is of its last second only, and the line
/// and the report come every five.)
static FRAMES: AtomicU64 = AtomicU64::new(0);

/// At each frame presented.
#[inline(always)]
pub(crate) fn frame() {
    if times() {
        FRAMES.fetch_add(1, Ordering::Relaxed);
    }
}

thread_local! {
    /// What the title is recording on this thread ([`title_records`]).
    static SCOPE: Cell<Option<&'static str>> = const { Cell::new(None) };
}

/// Says what the title records on this thread from here on (`None`:
/// nothing named), and what was said before: the name of a zone around
/// the work recorded meanwhile. For a hook around a stretch of the
/// title's recording, which puts back what it got.
pub fn title_records(what: Option<&'static str>) -> Option<&'static str> {
    SCOPE.replace(what)
}

/// The timestamps of a list and where they are read.
struct Stamps {
    heap: ID3D12QueryHeap,
    /// Room for the heap's timestamps twice: a close reads them back into
    /// the first half, and a close that measures the read-back
    /// ([`PROBE_EVERY`]) into the second half first.
    back: ID3D12Resource,
    /// `back`, mapped for as long as it lives.
    at: *const u64,
    /// The heap's timestamps: the bytes of half of `back`, over 8.
    count: u32,
}

/// A place in a list where its work became another kind.
struct Mark {
    scope: Option<&'static str>,
    name: Cow<'static, str>,
    /// With [`mrt77`]: what was recorded under the mark.
    held: Held,
}

/// What was recorded under a mark, or under every mark of one name: its
/// draws and dispatches, the waits ([`waits`]) ahead of them, and the
/// thread groups of its direct dispatches (indirect ones are not known).
#[derive(Default, Clone, Copy)]
struct Held {
    calls: u64,
    waits: u64,
    groups: u64,
}

impl Held {
    fn add(&mut self, more: Held) {
        self.calls += more.calls;
        self.waits += more.waits;
        self.groups += more.groups;
    }
}

thread_local! {
    /// Barrier calls that hold work back, recorded on this thread since the
    /// last mark's draw or dispatch.
    static WAITED: Cell<u64> = const { Cell::new(0) };
}

/// A `Barrier` call is recorded; `holds`: one of its barriers makes later
/// work wait for earlier work. Counted for V77 only.
#[inline(always)]
pub(crate) fn waits(holds: impl FnOnce() -> bool) {
    if mrt77() && holds() {
        WAITED.set(WAITED.get() + 1);
    }
}

/// A direct dispatch of `groups` thread groups goes into `list`, under its
/// last mark. Counted for V77 only.
#[inline(always)]
pub(crate) fn groups(list: &HostList, groups: u64) {
    if mrt77() {
        list.zones.holds(Held { groups, ..Held::default() });
    }
}

#[derive(Default)]
struct Marks {
    stamps: Option<Stamps>,
    /// Mark `i` is at timestamp `i`.
    marks: Vec<Mark>,
    /// Whether this recording takes timestamps: a profiler was connected
    /// at its first mark.
    on: bool,
    /// Timestamps the close copied out (0: none): one for each mark and
    /// the close's.
    closed: usize,
    /// The close measured its read-back ([`PROBE_EVERY`]): one more
    /// timestamp is behind those, taken after a read-back.
    probed: bool,
}

// SAFETY: the pointer is into a mapped buffer the struct owns.
unsafe impl Send for Marks {}

/// A host list's marks.
#[derive(Default)]
pub(crate) struct OnList {
    key63: AtomicU64,
    sample63: Mutex<Sample63>,
    /// What the last mark was for (0: none since the reset).
    key: AtomicU64,
    marks: Mutex<Marks>,
}

impl OnList {
    pub(crate) fn cost63(&self) -> Option<u64> {
        crate::frame63::cost(self.key63.load(Ordering::Relaxed))
    }
    fn marks(&self) -> std::sync::MutexGuard<'_, Marks> {
        self.marks.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Adds to what the last mark holds.
    fn holds(&self, more: Held) {
        if let Some(mark) = self.marks().marks.last_mut() {
            mark.held.add(more);
        }
    }

    /// For a list taken into use again.
    pub(crate) fn reset(&self) {
        if crate::frame63::adaptive() {
            self.key63.store(0,Ordering::Relaxed);
            let mut s=self.sample63.lock().unwrap_or_else(|e|e.into_inner());
            (s.attempted,s.open,s.closed)=(false,false,false);
        }
        if !on() {
            return;
        }
        self.key.store(0, Ordering::Relaxed);
        let mut m = self.marks();
        m.marks.clear();
        (m.on, m.closed, m.probed) = (false, 0, false);
    }
}

/// A heap of `count` timestamps for a list and its read-back buffer: one
/// for each mark the list may take, the close's, and the one a close that
/// measures its read-back takes.
fn stamps(count: u32) -> Option<Stamps> {
    let device = &crate::host::host()?.device;
    let mut heap: Option<ID3D12QueryHeap> = None;
    let mut back: Option<ID3D12Resource> = None;
    let readback = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_READBACK, ..Default::default() };
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Width: u64::from(count) * 8 * 2,
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        ..Default::default()
    };
    let mut at = std::ptr::null_mut();
    // SAFETY: plain object creation; a read-back buffer may stay mapped.
    unsafe {
        device
            .CreateQueryHeap(
                &D3D12_QUERY_HEAP_DESC { Type: D3D12_QUERY_HEAP_TYPE_TIMESTAMP, Count: count, NodeMask: 0 },
                &mut heap,
            )
            .ok()?;
        device
            .CreateCommittedResource(&readback, D3D12_HEAP_FLAG_NONE, &desc, D3D12_RESOURCE_STATE_COPY_DEST, None, &mut back)
            .ok()?;
        back.as_ref()?.Map(0, None, Some(&mut at)).ok()?;
    }
    crate::hostmem::committed(crate::hostmem::Pool::Diagnostics, &readback, back.as_ref()?);
    Some(Stamps { heap: heap?, back: back?, at: at.cast(), count })
}

/// Before work of kind `what` (not 0) is recorded into `list`: a mark
/// named by `name` if the last one was for another kind or under another
/// phase of the title's.
#[inline(always)]
pub(crate) fn mark(list: &HostList, what: u64, name: impl FnOnce() -> Cow<'static, str>) {
    if !on() {
        return;
    }
    let scope = SCOPE.get();
    let key = (what ^ scope.map_or(0, |s| (s.as_ptr() as u64).rotate_left(32))) | 1;
    if list.zones.key.load(Ordering::Relaxed) != key {
        marked(&list.list, &list.zones, key, scope, name());
    }
    if mrt77() {
        list.zones.holds(Held { calls: 1, waits: WAITED.take(), groups: 0 });
    }
}

/// [`mark`] for work of the layer's own, by its name.
#[inline(always)]
pub(crate) fn own(list: &HostList, name: &'static str) {
    if name==START && crate::frame63::adaptive(){start63(list);}
    mark(list, name.as_ptr() as u64, || Cow::Borrowed(name));
}


// Two timestamps per sampled recording. The native landing thread reads
// them only after the existing flight fence; no extra fence or CPU wait.
// Limit allocations and skip allocation failure (unknown cost, safe policy).
#[derive(Default)]
struct Sample63 {
    stamps: Option<Stamps>,
    attempted: bool,
    open: bool,
    closed: bool,
}
// SAFETY: mapped pointer belongs to the owned readback buffer, accessed
// only after its list's flight has completed.
unsafe impl Send for Sample63 {}
impl Drop for Sample63 {
    fn drop(&mut self) {
        if self.stamps.is_some() { HEAPS63.fetch_sub(1, Ordering::Relaxed); }
    }
}
static SELECT63: AtomicU64=AtomicU64::new(0);
static HEAPS63: AtomicU64=AtomicU64::new(0);
fn start63(list:&HostList) {
    let mut s=list.zones.sample63.lock().unwrap_or_else(|e|e.into_inner());
    if s.attempted{return}
    s.attempted=true;
    let sample=SELECT63.fetch_add(1,Ordering::Relaxed);
    if crate::frame63::integrated69() {
        // Fixed strides miss the same repeated list slots each frame.
        // Rotate the sample within each block, then reduce sampling after warmup.
        let stride=if sample<4096 {4u64} else {16u64};
        let block=sample/stride;
        let index=block.wrapping_mul(0x9e3779b97f4a7c15)>>60;
        if sample%stride!=index%stride {return}
    } else if sample%16!=0 {return}
    if s.stamps.is_none(){
        if HEAPS63.fetch_update(Ordering::Relaxed,Ordering::Relaxed,|v|(v<256).then_some(v+1)).is_err(){return}
        s.stamps=stamps(2);
        if s.stamps.is_none(){HEAPS63.fetch_sub(1,Ordering::Relaxed);return}
    }
    if let Some(t)=s.stamps.as_ref() {
        // SAFETY: recording has started, this heap belongs to this list.
        unsafe {list.list.EndQuery(&t.heap,D3D12_QUERY_TYPE_TIMESTAMP,0);}
        s.open=true;
    }
}
pub(crate) fn close63(list:&HostList,key:u64) {
    list.zones.key63.store(key,Ordering::Relaxed);
    let mut s=list.zones.sample63.lock().unwrap_or_else(|e|e.into_inner());
    if !s.open{return}
    if let Some(t)=s.stamps.as_ref(){
        // SAFETY: the list remains open; start and end have distinct indices.
        unsafe {
            list.list.EndQuery(&t.heap,D3D12_QUERY_TYPE_TIMESTAMP,1);
            list.list.ResolveQueryData(&t.heap,D3D12_QUERY_TYPE_TIMESTAMP,0,2,&t.back,0);
        }
        s.closed=true;
    }
    s.open=false;
}
fn landed63(queue:usize,list:&HostList) {
    let mut s=list.zones.sample63.lock().unwrap_or_else(|e|e.into_inner());
    if !std::mem::take(&mut s.closed){return}
    let Some(t)=s.stamps.as_ref() else{return};
    static HZ:[OnceLock<Option<u64>>;2]=[const {OnceLock::new()};2];
    let Some(hz)=*HZ[queue].get_or_init(||crate::host::host()?.queue_clock(queue).map(|(_,hz)|hz).filter(|&v|v>0)) else{return};
    // SAFETY: native flight completion precedes this read; the list and
    // backing allocation cannot be recycled until landing finishes.
    let (a,b)=unsafe {(t.at.read_volatile(),t.at.add(1).read_volatile())};
    if b>a {
        let us=((b-a) as u128*1_000_000/u128::from(hz)).min(u128::from(u64::MAX)) as u64;
        crate::frame63::observe(list.zones.key63.load(Ordering::Relaxed),us);
    }
}

/// A mark of `zones`, the marks of `list`, open.
fn marked(
    list: &ID3D12GraphicsCommandList,
    zones: &OnList,
    key: u64,
    scope: Option<&'static str>,
    name: Cow<'static, str>,
) {
    zones.key.store(key, Ordering::Relaxed);
    let mut m = zones.marks();
    if m.marks.is_empty() {
        m.on = times() || larp_tracy::connected();
        if m.on && m.stamps.is_none() {
            m.stamps = stamps(limit() as u32 + 2);
            m.on = m.stamps.is_some();
        }
    }
    if !m.on {
        return;
    }
    if m.marks.len() == limit() {
        FULL.fetch_add(1, Ordering::Relaxed);
        return;
    }
    let at = m.marks.len() as u32;
    if let Some(stamps) = &m.stamps {
        // SAFETY: an open list and its own heap.
        unsafe { list.EndQuery(&stamps.heap, D3D12_QUERY_TYPE_TIMESTAMP, at) };
    }
    m.marks.push(Mark { scope, name, held: Held::default() });
}

/// At the close of `list`, behind everything recorded into it: the last
/// timestamp, and all of them into the list's buffer.
pub(crate) fn close(list: &HostList) {
    if !on() {
        return;
    }
    close_on(&list.list, &list.zones);
}

/// [`close`] of `list`, whose marks are `zones`.
fn close_on(list: &ID3D12GraphicsCommandList, zones: &OnList) {
    // Waits behind the list's last work are not the next list's.
    WAITED.set(0);
    let mut m = zones.marks();
    let count = m.marks.len() as u32;
    if !m.on || count == 0 {
        return;
    }
    let Some(stamps) = &m.stamps else {
        return;
    };
    // One close in so many measures what the read-back takes: the same
    // read-back first, into the buffer's second half, and a timestamp
    // behind it. The read-back that counts then takes that timestamp too.
    let probed = times() && PROBES.fetch_add(1, Ordering::Relaxed) % probe_every() == 0;
    // SAFETY: an open list, its own heap and read-back buffer.
    unsafe {
        list.EndQuery(&stamps.heap, D3D12_QUERY_TYPE_TIMESTAMP, count);
        if probed {
            let half = u64::from(stamps.count) * 8;
            list.ResolveQueryData(&stamps.heap, D3D12_QUERY_TYPE_TIMESTAMP, 0, count + 1, &stamps.back, half);
            list.EndQuery(&stamps.heap, D3D12_QUERY_TYPE_TIMESTAMP, count + 1);
        }
        list.ResolveQueryData(&stamps.heap, D3D12_QUERY_TYPE_TIMESTAMP, 0, count + 1 + u32::from(probed), &stamps.back, 0);
    }
    (m.closed, m.probed) = (count as usize + 1, probed);
}

/// A list's read-back of its timestamps is on the card behind its last
/// timestamp, in the time before the next list ([`between`]). One close in
/// this many measures it, on lists as they come.
fn probe_every() -> u64 {
    static RATE: OnceLock<u64> = OnceLock::new();
    *RATE.get_or_init(|| match std::env::var("VOID_FORGE_PROBES").ok().as_deref() {
        Some("64") => 64,
        _ => 8,
    })
}

/// The closes since the start, for [`PROBE_EVERY`].
static PROBES: AtomicU64 = AtomicU64::new(0);

/// What the measured read-backs took since the last report, per host queue.
static READ_BACKS: [Mutex<Sum>; 2] = [const { Mutex::new(Sum { stretches: 0, ticks: 0, longest: 0, held: Held { calls: 0, waits: 0, groups: 0 } }) }; 2];

/// A list of the layer's own ([`layer`]), one recording of it: its one
/// mark, the host queue that runs it, and where among its submission's
/// lists it runs.
pub(crate) struct Layer {
    /// The list, for [`layer_close`] to find it by.
    list: usize,
    zones: OnList,
    queue: usize,
    /// Sent to the graphics queue at once, ahead of its submission's
    /// lists; else among them, on the submission's queue.
    ahead: bool,
    /// Among them: before the submission's title list of this place in
    /// the order they run (their number: behind all of them). Set by
    /// [`layers_before`].
    at: Option<usize>,
    /// Sent ahead: how it was sent, a submission of its own. Among the
    /// submission's lists, it is sent as they are.
    sent: Sending,
}

thread_local! {
    /// The layer's own lists recorded on this thread for the submission
    /// it prepares, in the order they were closed ([`layers_sent`] takes
    /// them).
    static LAYERS: RefCell<Vec<Layer>> = const { RefCell::new(Vec::new()) };
}

/// Layers whose runs were read, or will not be: their timestamps are
/// used again by the next [`layer`].
static SPARE: Mutex<Vec<Layer>> = Mutex::new(Vec::new());

/// At the start of `list`, a list of the layer's own, open and recorded
/// while a submission is prepared on this thread (or, the present's copy,
/// right before it): its first timestamp, under `name`. `ahead`: the list
/// goes to the graphics queue at once, ahead of the submission's lists;
/// else it runs among them. [`layer_close`] takes its last.
pub(crate) fn layer(list: &ID3D12GraphicsCommandList, ahead: bool, name: &'static str) {
    if !on() || !(times() || larp_tracy::connected()) {
        return;
    }
    let spare = SPARE.lock().unwrap_or_else(|e| e.into_inner()).pop();
    let mut layer = match spare {
        Some(layer) => layer,
        None => {
            // One mark, the close's, and a measured read-back's.
            let Some(stamps) = stamps(3) else {
                return;
            };
            let zones = OnList::default();
            zones.marks().stamps = Some(stamps);
            Layer { list: 0, zones, queue: 0, ahead: false, at: None, sent: Sending::default() }
        }
    };
    layer.zones.reset();
    (layer.list, layer.queue, layer.ahead, layer.at) = (list.as_raw() as usize, crate::queues::GRAPHICS, ahead, None);
    layer.sent = Sending::default();
    marked(list, &layer.zones, name.as_ptr() as u64 | 1, None, Cow::Borrowed(name));
    LAYERS.with(|l| l.borrow_mut().push(layer));
}

/// Before `list`, a list of the layer's own that [`layer`] began, is
/// closed: [`close`] for it.
pub(crate) fn layer_close(list: &ID3D12GraphicsCommandList) {
    if !on() {
        return;
    }
    let at = list.as_raw() as usize;
    LAYERS.with(|layers| {
        if let Some(layer) = layers.borrow_mut().iter_mut().rev().find(|x| x.list == at && x.zones.marks().closed == 0) {
            close_on(list, &layer.zones);
            // (A send ahead goes to its queue right after its close.)
            if layer.ahead
                && times()
                && let Some(host) = crate::host::host()
            {
                layer.sent = Sending::now(host, crate::queues::GRAPHICS);
            }
        }
    });
}

/// A wait a host queue was told to make before it runs what is sent to it
/// from then on ([`behind`]): for the copy queue's fence.
pub(crate) const WAIT_COPY: u8 = 1;
/// For the other host queue's fence.
pub(crate) const WAIT_OTHER: u8 = 2;
/// The compute queue's, for the relay's fetch of card copies.
pub(crate) const WAIT_FETCH: u8 = 4;
/// A wait for the tile queue's mappings (`crate::host::Host::tiles_mapped_ahead`).
pub(crate) const WAIT_TILES: u8 = 8;
/// The sets of waits there are: what a table by `WAIT_` bits holds.
const WAIT_SETS: usize = (WAIT_COPY | WAIT_OTHER | WAIT_FETCH | WAIT_TILES) as usize + 1;

/// The waits (`WAIT_`) put on each host queue since a submission's first
/// lists were last sent to it.
static WAITS: [AtomicU8; 2] = [const { AtomicU8::new(0) }; 2];

/// Host queue `queue` was told to make the wait `what` (a `WAIT_`): the
/// next submission sent to it stands behind it. With the sums on only.
pub(crate) fn behind(queue: usize, what: u8) {
    if times() {
        WAITS[queue].fetch_or(what, Ordering::Relaxed);
    }
}

/// What a submission stood behind, for the report: the waits `behind`
/// (`WAIT_` bits) put on its queue ahead of it.
fn behind_name(behind: u8) -> &'static str {
    match behind {
        0 => "no wait put on the queue",
        WAIT_COPY => "behind a wait for the copy queue",
        WAIT_OTHER => "behind a wait for the other queue",
        WAIT_FETCH => "behind a wait for the relay's fetch",
        WAIT_TILES => "behind a wait for the tile mappings",
        _ => "behind waits of several kinds",
    }
}

/// How lists came to their queue: the submission they were sent as, by a
/// number of its own (0: none taken); what the queue's clock read before
/// the call that sent its first lists (0: not read); and the waits put on
/// the queue ahead of them (`WAIT_` bits).
#[derive(Clone, Copy, Default)]
pub(crate) struct Sending {
    submission: u64,
    clock: u64,
    behind: u8,
}

impl Sending {
    /// A submission about to go to host queue `queue`.
    fn now(host: &crate::host::Host, queue: usize) -> Self {
        static SUBMISSIONS: AtomicU64 = AtomicU64::new(0);
        Sending {
            submission: SUBMISSIONS.fetch_add(1, Ordering::Relaxed) + 1,
            clock: host.queue_clock(queue).map_or(0, |(now, _)| now),
            behind: WAITS[queue].swap(0, Ordering::Relaxed),
        }
    }
}

thread_local! {
    /// How the submission this thread prepares was sent, from its first
    /// lists' send on.
    static SENT: Cell<Sending> = const { Cell::new(Sending { submission: 0, clock: 0, behind: 0 }) };
}

/// Before lists of the submission this thread prepares go to host queue
/// `queue`: noted at the first of them, for the time between lists
/// ([`between`]). With the sums on only.
pub(crate) fn sending(host: &crate::host::Host, queue: usize) {
    if !times() {
        return;
    }
    if SENT.get().submission == 0 {
        SENT.set(Sending::now(host, queue));
    } else {
        // A wait put between a submission's sends holds lists inside it,
        // not the next submission.
        WAITS[queue].store(0, Ordering::Relaxed);
    }
}

/// What [`sending`] noted for the submission this thread prepared, for its
/// flight, which lands its lists with it ([`landed`]).
pub(crate) fn sent_at() -> Sending {
    SENT.take()
}

/// In a submission's preparing on host queue `queue`, once the lists of
/// the layer's own that run before its title list of place `run` (in the
/// order they run) are recorded: those not placed yet are placed there.
pub(crate) fn layers_before(run: usize, queue: usize) {
    if !on() {
        return;
    }
    LAYERS.with(|layers| {
        for layer in layers.borrow_mut().iter_mut().filter(|x| !x.ahead && x.at.is_none()) {
            (layer.at, layer.queue) = (Some(run), queue);
        }
    });
}

/// At the end of a submission's preparing on host queue `queue`, with
/// `runs` title lists: the lists of the layer's own it recorded, those not
/// placed yet behind every title list, in the order the queues run them
/// (the sends ahead first). For its flight, which lands them
/// ([`layers_landed`]).
pub(crate) fn layers_sent(runs: usize, queue: usize) -> Vec<Layer> {
    if !on() {
        return Vec::new();
    }
    layers_before(runs, queue);
    let mut layers = LAYERS.with(|l| std::mem::take(&mut *l.borrow_mut()));
    layers.sort_by_key(|l| (l.at.unwrap_or(0), !l.ahead));
    layers
}

/// At the end of a submission waited for at once, once it has run: the
/// lists of the layer's own it recorded are not read, as its title lists
/// are not.
pub(crate) fn layers_unread() {
    if !on() {
        return;
    }
    SENT.take();
    let layers = LAYERS.with(|l| std::mem::take(&mut *l.borrow_mut()));
    SPARE.lock().unwrap_or_else(|e| e.into_inner()).extend(layers);
}

/// As a flight lands, before its title list of place `run` in the order
/// they ran (`usize::MAX`: behind the last): its lists of the layer's own
/// that ran before it ([`layers_sent`]), each as [`landed`] lands a list.
/// `sent`: the flight's [`sent_at`].
pub(crate) fn layers_landed(layers: &mut Vec<Layer>, run: usize, sent: Sending) {
    if layers.is_empty() {
        return;
    }
    let n = layers.iter().take_while(|l| l.at.unwrap_or(0) <= run).count();
    let done: Vec<Layer> = layers.drain(..n).collect();
    for layer in &done {
        landed_on(layer.queue, &layer.zones, if layer.ahead { layer.sent } else { sent });
    }
    SPARE.lock().unwrap_or_else(|e| e.into_inner()).extend(done);
}

/// A host queue's row in the profiler, and when the profiler was last told
/// what the queue's clock reads.
struct Row {
    row: larp_tracy::CardRow,
    synced: Mutex<std::time::Instant>,
}

/// Host queue `queue`'s row, made at its first use; the profiler is told
/// the clock's reading again every second.
fn row(queue: usize) -> Option<&'static larp_tracy::CardRow> {
    static ROWS: [OnceLock<Option<Row>>; 2] = [const { OnceLock::new() }; 2];
    let host = crate::host::host()?;
    let row = ROWS[queue]
        .get_or_init(|| {
            let made = host.queue_clock(queue).and_then(|(now, hz)| {
                let name = ["card: graphics queue", "card: compute queue"][queue];
                larp_tracy::CardRow::new(name, now as i64, (1e9 / hz.max(1) as f64) as f32)
            });
            if made.is_none() {
                tracing::warn!(queue, "card time zones: none for this queue; its clock could not be read against ours");
            }
            made.map(|row| Row { row, synced: Mutex::new(std::time::Instant::now()) })
        })
        .as_ref()?;
    let mut synced = row.synced.lock().unwrap_or_else(|e| e.into_inner());
    if synced.elapsed().as_secs() >= 1
        && let Some((now, _)) = host.queue_clock(queue)
    {
        row.row.sync(now as i64);
        *synced = std::time::Instant::now();
    }
    Some(&row.row)
}

/// After the card ran `list` on host queue `queue`, lists in the order it
/// ran them: the list's zones, to the profiler. `sent`: how the list's
/// submission was sent ([`sent_at`]).
pub(crate) fn landed(queue: usize, list: &HostList, sent: Sending) {
    if crate::frame63::adaptive(){landed63(queue,list);}
    if !on() {
        return;
    }
    landed_on(queue, &list.zones, sent);
}

/// [`landed`] for a list whose marks are `zones`.
fn landed_on(queue: usize, zones: &OnList, sent: Sending) {
    let m = zones.marks();
    let Some(stamps) = m.stamps.as_ref().filter(|_| m.closed == m.marks.len() + 1) else {
        return;
    };
    // SAFETY: the mapped buffer the list's run copied `closed` timestamps
    // into; the run is over.
    let t = unsafe { std::slice::from_raw_parts(stamps.at, m.closed + usize::from(m.probed)) };
    if times() {
        sum(queue, &m.marks, t);
        if queue == crate::queues::GRAPHICS && mrt77() {
            in_order(&m.marks, t);
        }
        // The list's end: its close, or behind the read-back a close that
        // measured it took first, so that the time to the next list holds
        // one read-back as any list's does.
        let mut end = t[m.closed - 1];
        if m.probed {
            READ_BACKS[queue].lock().unwrap_or_else(|e| e.into_inner()).add(t[m.closed].saturating_sub(end));
            end = end.max(t[m.closed]);
        }
        SPANS[queue].lock().unwrap_or_else(|e| e.into_inner()).spans.push(Span {
            start: t[0],
            end,
            sent,
            last: m.marks[m.marks.len() - 1].name.clone(),
        });
    }
    if !larp_tracy::ON || !larp_tracy::connected() {
        return;
    }
    let Some(row) = row(queue) else {
        return;
    };
    let same = |a: Option<&str>, b: Option<&str>| a.map(str::as_ptr) == b.map(str::as_ptr);
    let mut i = 0;
    while i < m.marks.len() {
        let scope = m.marks[i].scope;
        let end = (i + 1..m.marks.len()).find(|&j| !same(m.marks[j].scope, scope)).unwrap_or(m.marks.len());
        if let Some(scope) = scope {
            row.begin(scope, t[i] as i64);
        }
        for k in i..end {
            row.begin(&m.marks[k].name, t[k] as i64);
            row.end(t[k + 1] as i64);
        }
        if scope.is_some() {
            row.end(t[end] as i64);
        }
        i = end;
    }
}

/// What the card's time by what ran holds of one kind of work on one queue
/// since the last report: its stretches, their ticks, the longest one's.
#[derive(Default, Clone, Copy)]
struct Sum {
    stretches: u64,
    ticks: u64,
    longest: u64,
    /// With [`mrt77`] ([`Held`]).
    held: Held,
}

/// [`Sum`]s by mark name, per host queue.
static SUMS: [Mutex<Option<std::collections::HashMap<String, Sum>>>; 2] = [const { Mutex::new(None) }; 2];

/// Adds a landed list's stretches to the sums of `queue`.
fn sum(queue: usize, marks: &[Mark], t: &[u64]) {
    let mut sums = SUMS[queue].lock().unwrap_or_else(|e| e.into_inner());
    let sums = sums.get_or_insert_with(Default::default);
    for (k, mark) in marks.iter().enumerate() {
        let ticks = t[k + 1].saturating_sub(t[k]);
        let s = match sums.get_mut(mark.name.as_ref()) {
            Some(s) => s,
            None => sums.entry(mark.name.as_ref().to_owned()).or_default(),
        };
        s.stretches += 1;
        s.ticks += ticks;
        s.longest = s.longest.max(ticks);
        s.held.add(mark.held);
    }
}

// ----- Every pass (V77) -----

/// The title's own names of its programs, by the hash the marks carry.
static TITLES: Mutex<Option<std::collections::HashMap<String, String>>> = Mutex::new(None);

/// The program of `hash` is in `container`: its name is kept for
/// [`every_pass`], where the container has one. V77 only.
pub(crate) fn title_program(hash: &str, container: &[u8]) {
    if mrt77()
        && let Some(name) = crate::cullfirst::program_name(container)
    {
        TITLES
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get_or_insert_default()
            .insert(hash.to_owned(), name.to_owned());
    }
}

/// `name` with the title's names behind the hashes in it.
fn titled(name: &str) -> String {
    let titles = TITLES.lock().unwrap_or_else(|e| e.into_inner());
    let Some(titles) = titles.as_ref() else {
        return name.to_owned();
    };
    let words: Vec<String> = name
        .split(' ')
        .map(|word| match titles.get(word) {
            Some(title) => format!("{word}({title})"),
            None => word.to_owned(),
        })
        .collect();
    words.join(" ")
}

/// A short number for a mark's name, the same for the whole run.
fn number(name: &str) -> u32 {
    static NUMBERS: Mutex<Option<std::collections::HashMap<String, u32>>> = Mutex::new(None);
    let mut numbers = NUMBERS.lock().unwrap_or_else(|e| e.into_inner());
    let numbers = numbers.get_or_insert_default();
    if let Some(&n) = numbers.get(name) {
        return n;
    }
    let n = numbers.len() as u32 + 1;
    numbers.insert(name.to_owned(), n);
    n
}

/// One frame of the graphics queue, in the order it ran ([`every_pass`]).
#[derive(Default)]
struct Order {
    /// 0: nothing asked for, 1: from the next present on, 2: being taken,
    /// 3: whole.
    state: u8,
    words: Vec<String>,
}

static ORDER: Mutex<Order> = Mutex::new(Order { state: 0, words: Vec::new() });

/// A landed list's marks for [`ORDER`]: `L@start`, then per mark
/// `number:ticks:calls:waits`.
fn in_order(marks: &[Mark], t: &[u64]) {
    let mut order = ORDER.lock().unwrap_or_else(|e| e.into_inner());
    let present = marks[0].name == "layer: the present's copy";
    match order.state {
        1 if present => order.state = 2,
        2 => {
            order.words.push(format!("L@{}", t[0]));
            for (k, mark) in marks.iter().enumerate() {
                let ticks = t[k + 1].saturating_sub(t[k]);
                order.words.push(format!("{}:{ticks}:{}:{}", number(&mark.name), mark.held.calls, mark.held.waits));
            }
            if present {
                order.state = 3;
            }
        }
        _ => {}
    }
}

/// The reports summed up in [`every_pass`] before it says them.
const REPORTS: u32 = 3;

/// The graphics queue's sums of one report, for V77: every third report
/// all of them since the last are logged, none cut off, and one frame's
/// passes in their order.
fn every_pass(sums: &std::collections::HashMap<String, Sum>, gaps: Sum, hz: u64, frames: f64) {
    #[derive(Default)]
    struct Kept {
        reports: u32,
        frames: f64,
        gaps: u64,
        sums: std::collections::HashMap<String, Sum>,
    }
    static KEPT: Mutex<Option<Kept>> = Mutex::new(None);
    let mut held = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    let kept = held.get_or_insert_default();
    kept.reports += 1;
    kept.frames += frames;
    kept.gaps += gaps.ticks;
    for (name, more) in sums {
        let s = kept.sums.entry(name.clone()).or_default();
        s.stretches += more.stretches;
        s.ticks += more.ticks;
        s.longest = s.longest.max(more.longest);
        s.held.add(more.held);
    }
    if kept.reports < REPORTS {
        return;
    }
    let Some(kept) = held.take() else {
        return;
    };
    drop(held);
    let per = |n: u64| n as f64 / kept.frames;
    let ms = |ticks: u64| ticks as f64 * 1e3 / hz as f64;
    let mut all: Vec<(&String, &Sum)> = kept.sums.iter().collect();
    all.sort_by(|a, b| b.1.ticks.cmp(&a.1.ticks));
    let total: u64 = all.iter().map(|(_, s)| s.ticks).sum();
    tracing::info!(
        "VOID81_TOTAL frames={:.0} kinds={} passes_ms={:.3} between_lists_ms={:.3} hz={hz}",
        kept.frames,
        all.len(),
        ms(total) / kept.frames,
        ms(kept.gaps) / kept.frames
    );
    // Per frame: milliseconds, stretches, calls, waits, thread groups.
    for part in all.chunks(20) {
        let part: Vec<String> = part
            .iter()
            .map(|(name, s)| {
                format!(
                    "#{} ms={:.4} n={:.2} calls={:.2} waits={:.2} groups={:.0} longest={:.3} {}",
                    number(name),
                    ms(s.ticks) / kept.frames,
                    per(s.stretches),
                    per(s.held.calls),
                    per(s.held.waits),
                    per(s.held.groups),
                    ms(s.longest),
                    titled(name)
                )
            })
            .collect();
        tracing::info!("VOID81_PASSES {}", part.join(" | "));
    }
    crate::speclog::report();
    let words = {
        let mut order = ORDER.lock().unwrap_or_else(|e| e.into_inner());
        if order.state == 2 {
            // Being taken: said with the next.
            return;
        }
        order.state = 1;
        std::mem::take(&mut order.words)
    };
    for part in words.chunks(300) {
        tracing::info!("VOID81_ORDER {}", part.join(" "));
    }
}

/// The name of the time on a queue between its lists ([`between`]).
const BETWEEN: &str = "between lists";

/// A list landed on a host queue: its first and last timestamp, how it was
/// sent, and the name of its last mark.
struct Span {
    start: u64,
    end: u64,
    sent: Sending,
    last: Cow<'static, str>,
}

/// A host queue's lists landed since the last report, and of those before
/// the one that reached furthest: its last timestamp, its last mark and
/// its submission.
struct Spans {
    spans: Vec<Span>,
    reach: u64,
    last: Cow<'static, str>,
    submission: u64,
}

/// [`Spans`] per host queue.
static SPANS: [Mutex<Spans>; 2] =
    [const { Mutex::new(Spans { spans: Vec::new(), reach: 0, last: Cow::Borrowed(""), submission: 0 }) }; 2];

/// The time on a host queue that no landed list's timestamps cover
/// ([`between`]).
#[derive(Default)]
struct Gaps {
    all: Sum,
    /// Between two lists of one submission.
    inside: Sum,
    /// Before a submission's first list, until the submission was sent:
    /// the queue had nothing to run.
    unsent: Sum,
    /// Before a submission's first list, from when it was sent; and by the
    /// waits put on the queue ahead of the submission (`WAIT_` bits).
    sent: Sum,
    sent_behind: [Sum; WAIT_SETS],
    /// Of `sent_behind`, the stretches before a submission sent less than
    /// [`SENT_LATE_MS`] before the list ahead of it ended, or after: what
    /// the queue was told to wait for may still have been running.
    sent_late: [Sum; WAIT_SETS],
    /// By the same waits: how long a submission had been sent when the
    /// list ahead of it ended, of those sent before that.
    sent_lead: [Sum; WAIT_SETS],
    /// Before a submission's first list, when it was sent not read.
    unknown: Sum,
    /// `inside` and `sent`, by the last kind of work before the stretch.
    after: std::collections::HashMap<String, Sum>,
}

impl Sum {
    fn add(&mut self, ticks: u64) {
        if ticks > 0 {
            self.stretches += 1;
            self.ticks += ticks;
            self.longest = self.longest.max(ticks);
        }
    }
}

/// A submission sent less than this before the list ahead of it ended is
/// counted apart ([`Gaps`]): the copies and the other queue's work it was
/// put behind are sent just ahead of it, and take about this long or less.
const SENT_LATE_MS: u64 = 1;

/// The time on host queue `queue` since the last report that no landed
/// list's timestamps cover: each stretch from the end of one list to the
/// start of the next, in the order of their timestamps, by how the next
/// came to the queue ([`Gaps`]). The clock at a send is read on the
/// sending thread before the call that sends, so what the host's own
/// queueing of the call takes counts as time the queue had the list.
/// `late`: [`SENT_LATE_MS`] in the queue's ticks.
fn between(queue: usize, late: u64) -> Gaps {
    let mut spans = SPANS[queue].lock().unwrap_or_else(|e| e.into_inner());
    let mut landed = std::mem::take(&mut spans.spans);
    landed.sort_unstable_by_key(|s| s.start);
    let mut gaps = Gaps::default();
    for s in landed {
        if spans.reach != 0 && s.start > spans.reach {
            let gap = s.start - spans.reach;
            gaps.all.add(gap);
            let had = if s.sent.submission != 0 && s.sent.submission == spans.submission {
                gaps.inside.add(gap);
                gap
            } else if s.sent.clock == 0 {
                gaps.unknown.add(gap);
                0
            } else {
                let cut = s.sent.clock.clamp(spans.reach, s.start);
                gaps.unsent.add(cut - spans.reach);
                gaps.sent.add(s.start - cut);
                let behind = usize::from(s.sent.behind) % WAIT_SETS;
                gaps.sent_behind[behind].add(s.start - cut);
                let lead = spans.reach.saturating_sub(s.sent.clock);
                gaps.sent_lead[behind].add(lead);
                if lead < late {
                    gaps.sent_late[behind].add(s.start - cut);
                }
                s.start - cut
            };
            if had > 0 {
                match gaps.after.get_mut(spans.last.as_ref()) {
                    Some(sum) => sum.add(had),
                    None => gaps.after.entry(spans.last.as_ref().to_owned()).or_default().add(had),
                }
            }
        }
        if s.end >= spans.reach {
            (spans.reach, spans.last, spans.submission) = (s.end, s.last, s.sent.submission);
        }
    }
    gaps
}

/// With `LARP_CARD_TIMES`, behind the frame line: the card's time since
/// the last report by what ran, over the frames presented since. Per queue the sum of all
/// stretches a frame and the marks full lists did not take; then the
/// heaviest forty kinds of both queues with their milliseconds a frame,
/// stretches a frame and longest stretch, the time between lists
/// ([`between`]) among them but not in the queue's sum (all of it, its
/// parts, what the lists' read-backs took by those measured, and on the
/// graphics queue the three heaviest kinds of work that the time a list
/// was the queue's and not begun followed); then the draws
/// summed over all pipelines by the program of their last stage, the
/// heaviest thirty.
pub(crate) fn report() {
    if !times() {
        return;
    }
    let frames = FRAMES.swap(0, Ordering::Relaxed).max(1) as f64;
    if crate::host::v78::mode() != 0 && v78_timing(frames).is_none() {
        tracing::warn!("VOID78 GPU timestamps unavailable for this window");
    }
    let mut all: Vec<(f64, f64, f64, String)> = Vec::new();
    let mut queues = [(0.0, 0); 2];
    // The draws again by the program of their last stage: one pixel
    // program is in many pipelines, each too light for the forty.
    let mut last_stage: std::collections::HashMap<String, f64> = Default::default();
    // Per queue, by the waits put on it: how its submissions stood.
    let mut stood: Vec<String> = Vec::new();
    for queue in 0..2 {
        let hz = crate::host::host().and_then(|h| h.queue_clock(queue)).map(|(_, hz)| hz).filter(|&hz| hz != 0);
        let gaps = between(queue, hz.map_or(0, |hz| hz * SENT_LATE_MS / 1000));
        let Some(sums) = SUMS[queue].lock().unwrap_or_else(|e| e.into_inner()).take() else {
            continue;
        };
        let Some(hz) = hz else {
            continue;
        };
        if queue == crate::queues::GRAPHICS && mrt77() {
            every_pass(&sums, gaps.all, hz, frames);
        }
        let ms = |ticks: u64| ticks as f64 * 1e3 / hz as f64;
        queues[queue] = (sums.values().map(|s| ms(s.ticks)).sum::<f64>() / frames, sums.len());
        let tag = ["", " (compute queue)"][queue];
        for (name, s) in &sums {
            if let Some(programs) = name.strip_prefix(DRAWS) {
                let last = programs.rsplit(" + ").next().unwrap_or(programs);
                *last_stage.entry(last.to_owned()).or_default() += ms(s.ticks) / frames;
            }
        }
        all.extend(
            sums.into_iter()
                .map(|(name, s)| (ms(s.ticks) / frames, s.stretches as f64 / frames, ms(s.longest), format!("{name}{tag}"))),
        );
        let mut gap = |s: Sum, name: String| {
            if s.stretches > 0 {
                all.push((ms(s.ticks) / frames, s.stretches as f64 / frames, ms(s.longest), name));
            }
        };
        gap(gaps.all, format!("{BETWEEN}{tag}"));
        gap(gaps.inside, format!("{BETWEEN}: lists of one submission{tag}"));
        gap(gaps.unsent, format!("{BETWEEN}: a submission not yet sent{tag}"));
        gap(gaps.sent, format!("{BETWEEN}: a submission sent and not begun{tag}"));
        for (behind, s) in gaps.sent_behind.into_iter().enumerate() {
            if s.stretches > 0 {
                let (late, lead) = (gaps.sent_late[behind], gaps.sent_lead[behind]);
                stood.push(format!(
                    "{}{tag} {:.3} ms in {:.1} stretches, of them {:.3} ms in {:.1} before a submission sent under \
                     {SENT_LATE_MS} ms before the list ahead of it ended or after; {:.1} were sent before that, by {:.2} \
                     ms on average and {:.2} at most",
                    behind_name(behind as u8),
                    ms(s.ticks) / frames,
                    s.stretches as f64 / frames,
                    ms(late.ticks) / frames,
                    late.stretches as f64 / frames,
                    lead.stretches as f64 / frames,
                    ms(lead.ticks) / lead.stretches.max(1) as f64,
                    ms(lead.longest),
                ));
            }
            gap(s, format!("{BETWEEN}: a submission sent and not begun, {}{tag}", behind_name(behind as u8)));
        }
        gap(gaps.unknown, format!("{BETWEEN}: when a submission was sent not read{tag}"));
        // What the read-backs of all the lists took, by those measured.
        let mut read = std::mem::take(&mut *READ_BACKS[queue].lock().unwrap_or_else(|e| e.into_inner()));
        let probe_rate = probe_every();
        (read.ticks, read.stretches) = (read.ticks * probe_rate, read.stretches * probe_rate);
        gap(read, format!("{BETWEEN}: the lists' read-backs of their timestamps, by one in {probe_rate} measured{tag}"));
        if queue == crate::queues::GRAPHICS {
            let mut after: Vec<(String, Sum)> = gaps.after.into_iter().collect();
            after.sort_by_key(|(_, s)| std::cmp::Reverse(s.ticks));
            for (name, s) in after.into_iter().take(3) {
                gap(s, format!("{BETWEEN}: a list the queue had and not begun, after {name}"));
            }
        }
    }
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    // Select before the global top-40 cutoff. Include every matching zone in the total.
    if mrt77() {
        let mut total = 0.0;
        let mut count = 0;
        let mut top = Vec::new();
        for (ms, stretches, _, name) in &all {
            if let Some(label) = name.strip_prefix("MRT6 ") {
                count += 1;
                total += *ms;
                if top.len() < 12 {
                    top.push(format!("{ms:.4} ms/frame {stretches:.2} stretches/frame {label}"));
                }
            }
        }
        if count > 0 {
            tracing::info!("VOID77 MRT6 (LARP_CARD_TIMES) frames={frames:.0} total_ms_per_frame={total:.4} groups={count} top={}", top.join("; "));
        }
    }
    let heaviest: Vec<String> =
        all.iter().take(40).map(|(ms, n, longest, name)| format!("{name} {ms:.3} ({n:.1}, {longest:.3})")).collect();
    let mut last_stage: Vec<(String, f64)> = last_stage.into_iter().collect();
    last_stage.sort_by(|a, b| b.1.total_cmp(&a.1));
    let draws: Vec<String> = last_stage.iter().take(30).map(|(name, ms)| format!("{name} {ms:.3}")).collect();
    tracing::info!(
        "the card's time by what ran (LARP_CARD_TIMES), per frame over {frames:.0} frames: graphics queue {:.2} ms in {} kinds, compute \
         queue {:.2} ms in {} kinds, {:.1} marks not taken (list full); the heaviest as ms a frame (stretches a \
         frame, the longest stretch in ms): {}; the draws of all pipelines by their last stage's program (the pixel \
         program where there is one), the heaviest thirty of {} as ms a frame: {}",
        queues[0].0,
        queues[0].1,
        queues[1].0,
        queues[1].1,
        FULL.swap(0, Ordering::Relaxed) as f64 / frames,
        heaviest.join("; "),
        last_stage.len(),
        draws.join("; ")
    );
    crate::framewaits::report(frames);
    crate::tablefill::report(frames);
    crate::descriptor::stage::ways::report(frames);
    if !stood.is_empty() {
        tracing::info!(
            "the time submissions stood sent and not begun (LARP_CARD_TIMES), per frame over {frames:.0} frames, by the \
             waits put on their queue ahead of them: {}",
            stood.join("; ")
        );
    }
}

/// What the name of a graphics pipeline's work starts with ([`pipeline`];
/// [`report`] finds the draws by it).
const DRAWS: &str = "draws: ";

/// What a pipeline's work goes under: its programs, each by [`program`]
/// and joined by " + ". Made once per pipeline and kept.
pub(crate) fn pipeline(p: &crate::pipeline::host::HostPipeline) -> Cow<'static, str> {
    Cow::Borrowed(p.card_name.get_or_init(|| {
        let programs: Vec<Cow<'static, str>> = p.stages.iter().map(|s| program(s.shader.stage, &s.shader.hash)).collect();
        let text = match (p.compute, programs.is_empty()) {
            (true, true) => "dispatches".to_owned(),
            (true, false) => programs.join(" + "),
            (false, true) => "draws".to_owned(),
            (false, false) => format!("{DRAWS}{}", programs.join(" + ")),
        };
        Box::leak(text.into_boxed_str())
    }))
}

/// A program's name in a mark: the name the names file gives its hash
/// (`LARP_SHADER_NAMES`: a file of lines `hash<TAB>name`, read once),
/// else its stage and hash. With the sums on, the stage and hash follow a
/// name: the sums are read to find a program by.
pub(crate) fn program(stage: &str, hash: &str) -> Cow<'static, str> {
    static NAMES: OnceLock<std::collections::HashMap<String, String>> = OnceLock::new();
    let names = NAMES.get_or_init(|| {
        let text = std::env::var_os("LARP_SHADER_NAMES").and_then(|path| std::fs::read_to_string(path).ok());
        text.iter()
            .flat_map(|t| t.lines())
            .filter_map(|line| {
                let mut columns = line.split('\t');
                let (hash, name) = (columns.next()?, columns.next()?);
                (!name.is_empty()).then(|| (hash.to_owned(), name.to_owned()))
            })
            .collect()
    });
    match names.get(hash) {
        Some(name) if times() => Cow::Owned(format!("{name} [{stage} {hash}]")),
        Some(name) => Cow::Owned(name.clone()),
        None => Cow::Owned(format!("{stage} {hash}")),
    }
}

#[cfg(test)]
mod wait_tests {
    use super::{Gaps, WAIT_COPY, WAIT_FETCH, WAIT_OTHER, WAIT_TILES, behind_name};

    /// The gaps are summed in tables by the waits' bits: a wait added with
    /// no room for it would be counted as none.
    #[test]
    fn every_set_of_waits_has_a_place() {
        let every = WAIT_COPY | WAIT_OTHER | WAIT_FETCH | WAIT_TILES;
        let gaps = Gaps::default();
        for table in [gaps.sent_behind.len(), gaps.sent_late.len(), gaps.sent_lead.len()] {
            assert!(table > usize::from(every));
        }
        assert_eq!(behind_name(WAIT_TILES), "behind a wait for the tile mappings");
    }
}

#[cfg(test)]
mod name_tests {
    use super::{AFTER_UPSCALER, START};
    use crate::ffx::Library;

    /// The card's time is summed by a mark's name: two kinds of work under
    /// one name are one row, and a name changed changes the rows a report
    /// is read by.
    #[test]
    fn the_upscalers_and_the_work_around_them_have_card_names_of_their_own() {
        let names = [
            START,
            crate::dlss::CARD_UPSCALING,
            crate::fsr::card_name(Library::Amd),
            crate::fsr::card_name(Library::Ditto),
            crate::dlssfg::CARD_INPUTS,
            AFTER_UPSCALER,
            crate::hudless::CARD_COPY,
        ];
        let wanted = [
            "list start, before a draw or dispatch",
            "layer: DLSS upscaling",
            "layer: FSR upscaling",
            "layer: DittoSR upscaling",
            "layer: frame generation's copies of depth and motion vectors",
            "the title's work behind its upscaler dispatch",
            "layer: frame generation's copy of the colour without the interface",
        ];
        assert_eq!(names, wanted);
    }
}

// V78P/Q only. Convert each queue's own ticks to the common QPC timeline.
// Count each interval once even where timestamped command lists overlap.
type V78Span = (f64, f64);

fn v78_union(mut spans: Vec<V78Span>) -> Vec<V78Span> {
    spans.sort_unstable_by(|a,b| a.0.total_cmp(&b.0));
    let mut merged: Vec<V78Span> = Vec::new();
    for (start,end) in spans {
        if let Some(last) = merged.last_mut() && start <= last.1 {
            last.1 = last.1.max(end);
        } else {
            merged.push((start,end));
        }
    }
    merged
}

fn v78_overlap(g: &[V78Span], c: &[V78Span]) -> f64 {
    let (mut i,mut j,mut total) = (0,0,0.0);
    while i < g.len() && j < c.len() {
        let (a,b) = g[i];
        let (x,y) = c[j];
        total += (b.min(y) - a.max(x)).max(0.0);
        if b <= y { i += 1; } else { j += 1; }
    }
    total
}

fn v78_timing(frames:f64) -> Option<()> {
    let host = crate::host::host()?;
    let mut hz = 0i64;
    // SAFETY: QPC writes one signed 64-bit frequency.
    if unsafe { windows_sys::Win32::System::Performance::QueryPerformanceFrequency(&mut hz) } == 0 || hz <= 0 {
        return None;
    }
    let ranges = |q:usize| -> Option<Vec<V78Span>> {
        let (gpu,cpu,freq) = host.v78_clock(q)?;
        if freq == 0 { return None; }
        let ms = |tick:u64| (cpu as f64 / hz as f64 + (tick as i128 - gpu as i128) as f64 / freq as f64)*1000.0;
        let raw = SPANS[q].lock().unwrap_or_else(|e| e.into_inner()).spans.iter()
            .filter(|span| span.start > 0 && span.end > span.start)
            .map(|span| (ms(span.start),ms(span.end))).collect();
        Some(v78_union(raw))
    };
    let g = ranges(crate::queues::GRAPHICS)?;
    let c = ranges(crate::queues::COMPUTE)?;
    let duration = |v:&[V78Span]| v.iter().map(|&(a,b)| b-a).sum::<f64>() / frames;
    if g.is_empty() { return None; }
    tracing::info!("VOID78_GPU frames={frames:.0} graphics_ms={:.5} compute_ms={:.5} overlap_ms={:.5}",
        duration(&g),duration(&c),v78_overlap(&g,&c)/frames);
    Some(())
}

#[test]
fn v78_no_double_count() {
    let g = v78_union(vec![(3.0,5.0),(1.0,4.0),(6.0,7.0)]);
    assert_eq!(v78_overlap(&g,&[(2.0,6.5)]),3.5);
    assert_eq!(v78_overlap(&g,&[]),0.0);
}
