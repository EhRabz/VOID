"""Local VOID experiments, based on VODKA techniques and pinned upstream anchors.
All new behavior opt-in. Never download or modify a repository here.
"""
DESC='crates/larp-gpu/src/descriptor/host.rs'
FEED='crates/larp-gpu/src/heapfeed.rs'
SPARSE='crates/larp-gpu/src/sparse.rs'
HASHES={DESC:'1b5ea2adce1f24204ce71aab1636f9605c56f5ca',FEED:'0d67f851f3107da97c7673c0574a9243c6165312',SPARSE:'09d1de5c2a71b43991257462baaad167e21d695e'}

def swap(s,a,b):
    if s.count(a)!=1: raise RuntimeError('Ports 456: expected one anchor: '+a[:180])
    return s.replace(a,b,1)

def flag(fn,var):
    return f'''\n#[inline]
fn {fn}() -> bool {{
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("{var}").as_deref() == Ok("1"))
}}
'''

# 4: extend existing Loom C63 batching to readback uploads. Keep readback
# prefix separate until the next real GPU operation, where it must flush.
# The original object/mip/texture batching is left alone.
def patch_host(s):
    s=swap(s,'    fn small_and_heap_send(&self, number: u64) {','''    fn small_and_heap_send(&self, number: u64, mut void_readbacks: Option<&mut Vec<Option<ID3D12CommandList>>>) {''')
    s=swap(s,'    fn small_send(&self, number: u64) {','''    fn small_send(&self, number: u64, mut void_readbacks: Option<&mut Vec<Option<ID3D12CommandList>>>) {''')
    # Both functions have their own readback section. Other sends are untouched.
    for start,end in [('    fn small_and_heap_send(', '    fn small_send('),('    fn small_send(', '    /// A list of the copy queue\'s')]:
        a=s.index(start);b=s.index(end,a+len(start));f=s[a:b]
        f=swap(f,'        crate::cardzones::layer(&list, true, "layer: readback objects\' bytes up");','''        let void_batched = void_readbacks.is_some();
        crate::cardzones::layer(&list, !void_batched, "layer: readback objects' bytes up");''')
        f=swap(f,'                crate::cardzones::layer_close(&list);','''                if void_batched {
                    // Buffers normally decay at ExecuteCommandLists boundaries.
                    // Explicitly restore COMMON before another list in the same batch.
                    let mut seen = std::collections::HashSet::new();
                    let back: Vec<_> = owned.iter()
                        .filter(|send| seen.insert(send.copy.buffer.as_raw() as usize))
                        .map(|send| transition(&send.copy.buffer, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_COMMON))
                        .collect();
                    if !back.is_empty() { list.ResourceBarrier(&back); }
                }
                crate::cardzones::layer_close(&list);''')
        old='''                    self.with_queue(crate::queues::GRAPHICS, |q| {
                        q.ExecuteCommandLists(&[Some(cmd)]);
                    });'''
        f=swap(f,old,'''                    if let Some(batch) = void_readbacks.as_mut() {
                        batch.push(Some(cmd));
                    } else {
                        self.with_queue(crate::queues::GRAPHICS, |q| { q.ExecuteCommandLists(&[Some(cmd)]); });
                    }''')
        f=swap(f,'        self.card_sent(crate::queues::GRAPHICS);','        if !void_batched { self.card_sent(crate::queues::GRAPHICS); }')
        s=s[:a]+f+s[b:]
    anchor='    fn card_before(&self, _runs: &[&HostList], back: &[Declared], flown: bool) -> Option<CardPlan> {'
    s=swap(s,anchor,'''    // Flush only the extra readback prefix; the existing prelude path stays unchanged.
    fn void_flush_readbacks(&self, prefix: &mut Vec<Option<ID3D12CommandList>>) {
        if prefix.is_empty() { return; }
        crate::submitzones::host(|| {
            self.with_queue(crate::queues::GRAPHICS, |q| unsafe { q.ExecuteCommandLists(prefix) });
        });
        self.card_sent(crate::queues::GRAPHICS);
        prefix.clear();
    }

    fn card_before(&self, _runs: &[&HostList], back: &[Declared], flown: bool, void_readbacks: &mut Vec<Option<ID3D12CommandList>>) -> Option<CardPlan> {''')
    s=swap(s,'''        if declared.is_empty() && dirty.is_empty() && copies.is_empty() {
            return None;
        }
        let mut work = CARD_WORK''','''        if declared.is_empty() && dirty.is_empty() && copies.is_empty() {
            return None;
        }
        // Preserve original ordering before any card-side copy or compare.
        self.void_flush_readbacks(void_readbacks);
        let mut work = CARD_WORK''')
    s=swap(s,'        self.small_and_heap_send(this_submission);','        self.small_and_heap_send(this_submission, void_batch_readbacks.then_some(&mut void_readbacks));')
    s=swap(s,'                self.small_send(this_submission);','                self.small_send(this_submission, void_batch_readbacks.then_some(&mut void_readbacks));')
    s=swap(s,'''        crate::submitzones::to(crate::submitzones::Place::SmallSend);
        if crate::perf_flags::opt_copy_batch() {''','''        crate::submitzones::to(crate::submitzones::Place::SmallSend);
        // Only normal late graphics submissions; never compute, synchronous,
        // own submissions, or deep GPU timing. Respect existing batching switch.
        let void_batch_readbacks = void_submit_coalesce_enabled() && late && !own
            && queue == crate::queues::GRAPHICS && crate::perf_flags::wddm_batch()
            && crate::perf_flags::opt_copy_batch() && !crate::cardzones::times();
        let mut void_readbacks: Vec<Option<ID3D12CommandList>> = Vec::new();
        if crate::perf_flags::opt_copy_batch() {''')
    s=swap(s,'''        crate::sparse::send(self);
        crate::submitzones::to(crate::submitzones::Place::CardBefore);''','''        crate::sparse::send_before(self, || self.void_flush_readbacks(&mut void_readbacks));
        crate::submitzones::to(crate::submitzones::Place::CardBefore);''')
    s=swap(s,'        let card = self.card_before(runs, &back, flown);','        let card = self.card_before(runs, &back, flown, &mut void_readbacks);')
    s=swap(s,'''        self.sends_signal(&mut submitted, late);
        let prepared = std::time::Instant::now();''','''        // If readbacks survived the ordering boundaries, prepend them BEFORE
        // the existing graphics helpers (their previous order). The send fence
        // must not be published before the actual combined submission.
        let void_deferred_send = !void_readbacks.is_empty();
        if void_deferred_send {
            static VOID_SUBMIT_FIRST: std::sync::Once = std::sync::Once::new();
            VOID_SUBMIT_FIRST.call_once(|| tracing::info!("VOID ports 456: readback prefix merged into graphics submission"));
            void_readbacks.append(&mut gfx_batch);
            std::mem::swap(&mut gfx_batch, &mut void_readbacks);
        } else {
            self.sends_signal(&mut submitted, late);
        }
        let prepared = std::time::Instant::now();''')
    s=swap(s,'''            let (marks, fence) = match signalled {
                Ok(sent) => sent,
                Err(e) => fail(format_args!("a submission sent ahead could not be followed by a signal ({e})")),
            };''','''            let (marks, fence) = match signalled {
                Ok(sent) => sent,
                Err(e) => fail(format_args!("a submission sent ahead could not be followed by a signal ({e})")),
            };
            if void_deferred_send {
                // Under the submission lock; the final graphics fence covers
                // all the helpers and title lists, including the readbacks.
                self.sends_made.store(false, Ordering::Relaxed);
                self.sends_at.store(fence, Ordering::Release);
            }''')
    return s+flag('void_submit_coalesce_enabled','VOID_OPT_SUBMIT_COALESCE')

def patch_sparse(s):
    s=swap(s,'pub(crate) fn send(host: &crate::host::Host) {','''pub(crate) fn send(host: &crate::host::Host) {
    send_before(host, || {});
}

/// The callback runs only before actual GPU tile operations, after releasing
/// the registry lock, to preserve the preceding graphics readback ordering.
pub(crate) fn send_before(host: &crate::host::Host, before: impl FnOnce()) {''')
    s=swap(s,'''    if geometry_mapped || geometry_unmapped {
        host.geometry_tiles_behind_copies();''','''    if !maps.is_empty() || !unmaps.is_empty() { before(); }
    if geometry_mapped || geometry_unmapped {
        host.geometry_tiles_behind_copies();''')
    return s

# 5: atomic changed-slot tracker. Existing buffer-membership BTreeSet and
# is_buffer shadow remain authoritative. Preserve fallback for out-of-range slots.
BITSET=r'''
struct VoidChangedSlots {
    words: Box<[std::sync::atomic::AtomicU64]>,
    summary: Box<[std::sync::atomic::AtomicU64]>,
    count: usize,
}
impl VoidChangedSlots {
    fn new(count: usize) -> Self {
        let n = count.div_ceil(64);
        Self { words: (0..n).map(|_| std::sync::atomic::AtomicU64::new(0)).collect(),
            summary: (0..n.div_ceil(64)).map(|_| std::sync::atomic::AtomicU64::new(0)).collect(), count }
    }
    fn mark(&self, index: u32) -> bool {
        use std::sync::atomic::Ordering::Release;
        let i = index as usize;
        if i >= self.count { return false; }
        let w = i / 64;
        self.words[w].fetch_or(1 << (i % 64), Release);
        // Publish AFTER the leaf. Concurrent drains may see an extra empty
        // leaf on the next pass but cannot lose a mark.
        self.summary[w / 64].fetch_or(1 << (w % 64), Release);
        true
    }
    fn contains(&self, index: u32) -> bool {
        use std::sync::atomic::Ordering::Acquire;
        let i = index as usize;
        i < self.count && self.words[i / 64].load(Acquire) & (1 << (i % 64)) != 0
    }
    fn drain(&self) -> Vec<u32> {
        use std::sync::atomic::Ordering::AcqRel;
        let mut out = Vec::new();
        for (group, summary) in self.summary.iter().enumerate() {
            let mut active = summary.swap(0, AcqRel);
            while active != 0 {
                let w = group * 64 + active.trailing_zeros() as usize;
                active &= active - 1;
                let mut bits = self.words[w].swap(0, AcqRel);
                while bits != 0 {
                    let index = w * 64 + bits.trailing_zeros() as usize;
                    bits &= bits - 1;
                    out.push(index as u32);
                }
            }
        }
        out
    }
}
#[cfg(test)]
mod void_change_tests {
    use super::*;
    #[test] fn sparse_and_duplicate_marks() {
        let b=VoidChangedSlots::new(8193);
        for i in [0,63,64,4096,8192,64] { assert!(b.mark(i)); }
        assert!(!b.mark(8193)); assert!(b.contains(64));
        assert_eq!(b.drain(), vec![0,63,64,4096,8192]);
        assert!(b.drain().is_empty()); assert!(!b.contains(64));
    }
    #[test] fn concurrent_marks_not_lost() {
        let b=VoidChangedSlots::new(16384);
        let mut found=std::collections::HashSet::new();
        std::thread::scope(|scope| {
            let joins: Vec<_>=(0..4).map(|t| { let b=&b; scope.spawn(move || { for i in t*4096..(t+1)*4096 { b.mark(i); } }) }).collect();
            while joins.iter().any(|j| !j.is_finished()) { found.extend(b.drain()); std::thread::yield_now(); }
            for j in joins { j.join().unwrap(); }
        });
        found.extend(b.drain()); assert_eq!(found.len(),16384);
    }
}
'''
def patch_descriptor(s):
    s=swap(s,'    changed: Mutex<std::collections::HashSet<u32>>,','    changed: Mutex<std::collections::HashSet<u32>>,\n    void_changes: VoidChangedSlots,')
    s=swap(s,'            changed: Mutex::default(),','            changed: Mutex::default(),\n            void_changes: VoidChangedSlots::new(if void_descriptor_bits_enabled() && !sampler { count as usize } else { 0 }),')
    s=swap(s,'''        let mut changed = self.changed.lock().unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut *changed).into_iter().collect()''','''        if self.void_changes.count == 0 {
            let mut changed = self.changed.lock().unwrap_or_else(|e| e.into_inner());
            return std::mem::take(&mut *changed).into_iter().collect();
        }
        let mut out = self.void_changes.drain();
        let mut changed = self.changed.lock().unwrap_or_else(|e| e.into_inner());
        out.extend(std::mem::take(&mut *changed));
        out''')
    s=swap(s,'        self.changed.lock().unwrap_or_else(|e| e.into_inner()).contains(&index)','        self.void_changes.contains(index) || self.changed.lock().unwrap_or_else(|e| e.into_inner()).contains(&index)')
    s=swap(s,'            self.changed.lock().unwrap_or_else(|e| e.into_inner()).insert(index);','            self.void_mark_change(index);')
    s=swap(s,'''            self.changed
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .insert(index);''','            self.void_mark_change(index);')
    s=swap(s,'    pub(crate) fn buffer_changes(&self) -> Vec<u32> {','''    pub(crate) fn buffer_changes(&self) -> Vec<u32> {''')
    anchor='    /// Whether title slot `index` is among those the next'
    s=swap(s,anchor,'''    fn void_mark_change(&self, index: u32) {
        if !self.void_changes.mark(index) {
            self.changed.lock().unwrap_or_else(|e| e.into_inner()).insert(index);
        } else {
            static FIRST: std::sync::Once = std::sync::Once::new();
            FIRST.call_once(|| tracing::info!("VOID ports 456: atomic descriptor change tracker active"));
        }
    }

'''+anchor)
    return s+flag('void_descriptor_bits_enabled','VOID_OPT_DESCRIPTOR_BITS')+BITSET

# 6: snapshots small staged writes in cached RAM, coalesces strictly adjacent
# spans in the SAME reserved tail chunk, never reads WC memory or bridges gaps.
# Bounded per epoch/shard. Every drain waits for all producers then flushes.
UPLOAD=r'''
const VOID_UPLOAD_CAP: usize = 256 * 1024;
const VOID_UPLOAD_SHARDS: usize = 16;
const VOID_UPLOAD_ENTRIES: usize = 4096;
#[derive(Clone, Copy)]
struct VoidUploadSpan { chunk: usize, offset: usize, start: usize, len: usize }
#[derive(Default)]
struct VoidUploadBatch { bytes: Vec<u8>, spans: Vec<VoidUploadSpan> }
impl VoidUploadBatch {
    const fn new() -> Self { Self { bytes: Vec::new(), spans: Vec::new() } }
    fn flush(&mut self) {
        if self.spans.is_empty() { return; }
        // Unique reserved staging slices; order of disjoint writes is irrelevant.
        // Only join spans within the same 64 KiB allocation AND contiguous RAM.
        self.spans.sort_unstable_by_key(|p| (p.chunk, p.offset));
        let mut i=0;
        while i<self.spans.len() {
            let first=self.spans[i]; let mut len=first.len; i+=1;
            while i<self.spans.len() {
                let next=self.spans[i];
                if next.chunk!=first.chunk || next.offset!=first.offset+len || next.start!=first.start+len { break; }
                len+=next.len; i+=1;
            }
            if len > first.len {
                static FIRST: std::sync::Once = std::sync::Once::new();
                FIRST.call_once(|| tracing::info!("VOID ports 456: contiguous cached upload spans merged"));
            }
            // SAFETY: original queue_deferred reserved these disjoint ranges
            // inside one live chunk; the drain/producer owns the epoch.
            unsafe { std::ptr::copy_nonoverlapping(self.bytes.as_ptr().add(first.start), (first.chunk as *mut u8).add(first.offset), len); }
        }
        // The flushing thread owns WC stores; drain must publish them before GPU reads.
        #[cfg(target_arch="x86_64")]
        unsafe { std::arch::x86_64::_mm_sfence(); }
        self.bytes.clear(); self.spans.clear();
    }
    fn push(&mut self, p: PendingTake) {
        if self.bytes.len()+p.len>VOID_UPLOAD_CAP || self.spans.len()>=VOID_UPLOAD_ENTRIES { self.flush(); }
        let start=self.bytes.len();
        self.bytes.resize(start+p.len,0);
        // Snapshot now, before the original title memory may be modified.
        take(p.src, self.bytes[start..].as_mut_ptr(), p.len);
        self.spans.push(VoidUploadSpan { chunk:p.void_chunk, offset:p.dst as usize-p.void_chunk, start, len:p.len });
    }
}
static VOID_UPLOAD_BATCHES: [[Mutex<VoidUploadBatch>; VOID_UPLOAD_SHARDS]; 2] =
    [const { [const { Mutex::new(VoidUploadBatch::new()) }; VOID_UPLOAD_SHARDS] }; 2];
fn void_run_upload(p: PendingTake, guard: Option<&InFlightGuard>, direct: bool) {
    // Only reserved tail slices with no unannounced gaps. ReBAR and large
    // standalone pieces retain original immediate writes.
    if void_upload_coalesce_enabled() && !direct && p.void_chunk!=0 && p.gap==0
        && p.len>0 && p.len<=CHUNK_PIECE_MOST as usize {
        if let Some(g)=guard {
            static FIRST: std::sync::Once = std::sync::Once::new();
            FIRST.call_once(|| tracing::info!("VOID ports 456: staged cached RAM upload active"));
            let shard=my_inflight_shard() % VOID_UPLOAD_SHARDS;
            VOID_UPLOAD_BATCHES[g.slot][shard].lock().unwrap_or_else(|e| e.into_inner()).push(p);
            return;
        }
    }
    p.run();
}
fn void_flush_upload_epoch(slot: usize) {
    if !void_upload_coalesce_enabled() { return; }
    for batch in &VOID_UPLOAD_BATCHES[slot] { batch.lock().unwrap_or_else(|e| e.into_inner()).flush(); }
}
#[cfg(test)]
mod void_upload_tests {
    use super::*;
    #[test] fn contiguous_and_sparse_ranges_preserve_bytes() {
        let mut dest=vec![0xAAu8;64];
        let chunk=dest.as_mut_ptr() as usize;
        let mut b=VoidUploadBatch::new();
        b.bytes.extend_from_slice(&[1,2,3,4,5,6]);
        b.spans.extend([VoidUploadSpan{chunk,offset:2,start:0,len:2},VoidUploadSpan{chunk,offset:4,start:2,len:2},VoidUploadSpan{chunk,offset:10,start:4,len:2}]);
        b.flush(); assert_eq!(&dest[2..6], &[1,2,3,4]); assert_eq!(&dest[6..10], &[0xAA;4]); assert_eq!(&dest[10..12], &[5,6]);
    }
}
'''
def patch_feed(s):
    s=swap(s,'''struct PendingTake {
    src: usize,
    dst: *mut u8,
    len: usize,
    gap: usize,
}''','''struct PendingTake {
    src: usize,
    dst: *mut u8,
    len: usize,
    gap: usize,
    void_chunk: usize,
}''')
    for a,b in [
        ('dst, len: (gap + len) as usize, gap: gap as usize }','dst, len: (gap + len) as usize, gap: gap as usize, void_chunk: tail.data as usize }'),
        ('dst: unsafe { tail.data.add(begin as usize) }, len: len as usize, gap: 0 }','dst: unsafe { tail.data.add(begin as usize) }, len: len as usize, gap: 0, void_chunk: tail.data as usize }'),
        ('dst: data, len: len as usize, gap: 0 }','dst: data, len: len as usize, gap: 0, void_chunk: 0 }'),
        ('dst: std::ptr::null_mut(), len: 0, gap: 0 }','dst: std::ptr::null_mut(), len: 0, gap: 0, void_chunk: 0 }'),
        ('src: a, dst, len: n, gap: 0 }','src: a, dst, len: n, gap: 0, void_chunk: 0 }')]:
        s=swap(s,a,b)
    a='''        for &pt in &inline_copies[..inline_len] {
            pt.run();
        }
        for &pt in &spill_copies {
            pt.run();
        }'''
    s=swap(s,a,'''        for &pt in &inline_copies[..inline_len] {
            void_run_upload(pt, in_flight_guard.as_ref(), direct_write);
        }
        for &pt in &spill_copies {
            void_run_upload(pt, in_flight_guard.as_ref(), direct_write);
        }''')
    # The two drain entry points each call wait_in_flight in two branches.
    a='        wait_in_flight(slot);'
    if s.count(a)!=4: raise RuntimeError('Unexpected epoch drain sites')
    s=s.replace(a,a+'\n        void_flush_upload_epoch(slot);')
    return s+flag('void_upload_coalesce_enabled','VOID_OPT_UPLOAD_COALESCE')+UPLOAD
