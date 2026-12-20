"""VOID 4.0 local experiments; adapted from VODKA/LarpCity techniques.
All switches default off. No queue ordering, shaders, or render settings changed.
"""
QUERY = 'crates/larp-gpu/src/query.rs'
LIST = 'crates/larp-gpu/src/list.rs'
HASHES = {QUERY: '685feb59c14491c9b000d44ca2ecf6d3be1ef8c6', LIST: '75f1789b2d964be85fa807271d61fd603426000b'}

def swap(s, a, b):
    if s.count(a) != 1:
        raise RuntimeError('Performance port: unexpected source anchor: '+a[:160])
    return s.replace(a,b,1)

def flag(name, var):
    return f'''#[inline]
fn {name}() -> bool {{
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var("{var}").as_deref() == Ok("1"))
}}
'''

QUERY_POOL = r'''
// Bounded idle pool, inspired by VODKA's query chunk pool. Active chunks
// stay with their recording until HostList::clear (after completion).
const VOID_IDLE_QUERY_LIMIT: usize = 32;
struct VoidQueryPool<T> { idle: std::sync::Mutex<Vec<T>> }
impl<T> VoidQueryPool<T> {
    const fn new() -> Self { Self { idle: std::sync::Mutex::new(Vec::new()) } }
    fn acquire(&self, make: impl FnOnce() -> Option<T>) -> Option<T> {
        let hit = self.idle.lock().unwrap_or_else(|e| e.into_inner()).pop();
        hit.or_else(make)
    }
    fn release(&self, chunks: &mut Vec<T>) {
        if chunks.is_empty() { return; }
        {
            let mut idle = self.idle.lock().unwrap_or_else(|e| e.into_inner());
            let n = chunks.len().min(VOID_IDLE_QUERY_LIMIT.saturating_sub(idle.len()));
            idle.extend(chunks.drain(chunks.len()-n..));
        }
        // Never destroy driver objects with the global pool locked.
        chunks.clear();
    }
}
static VOID_QUERY_POOL: VoidQueryPool<Chunk> = VoidQueryPool::new();

#[cfg(test)]
mod void_query_pool_tests {
    use super::*;
    #[test]
    fn bounded_and_reuses_chunks() {
        let pool = VoidQueryPool::<usize>::new();
        let mut chunks: Vec<_> = (0..48).collect();
        pool.release(&mut chunks);
        assert!(chunks.is_empty());
        assert_eq!(pool.idle.lock().unwrap().len(), VOID_IDLE_QUERY_LIMIT);
        for _ in 0..VOID_IDLE_QUERY_LIMIT { assert!(pool.acquire(|| panic!("unexpected allocation")).is_some()); }
        assert_eq!(pool.acquire(|| Some(123)), Some(123));
    }
}
'''

def patch_query(s):
    s = swap(s, 'unsafe impl Send for Chunk {}', 'unsafe impl Send for Chunk {}\n'+flag('void_query_pool_enabled','VOID_OPT_QUERY_POOL')+QUERY_POOL)
    s = swap(s, '            match chunk() {', '            let acquired = if void_query_pool_enabled() { VOID_QUERY_POOL.acquire(chunk) } else { chunk() };\n            match acquired {')
    s = swap(s, '    for o in std::mem::take(&mut q.open) {', '    for o in q.open.drain(..) {')
    s = swap(s, '    q.held.clear();\n    list.queries().open.store(false, Ordering::Relaxed);', '''    q.held.clear();
    // HostList::clear is reached after the last submission completed.
    // Deferred query-result reads must have landed before recycling.
    if void_query_pool_enabled() { VOID_QUERY_POOL.release(&mut q.chunks); }
    list.queries().open.store(false, Ordering::Relaxed);''')
    # Preserve original allocation behavior when disabled, including open Vec.
    s = swap(s, '''    for o in q.open.drain(..) {
        count(C_OPEN_AT_CLOSE, 1);
        list.defer_write(o.answers.answer(o.index) as *mut u8, crate::queue::Written::Own(OLD), 8);
    }''', '''    let finish_open = |o: Open| {
        count(C_OPEN_AT_CLOSE, 1);
        list.defer_write(o.answers.answer(o.index) as *mut u8, crate::queue::Written::Own(OLD), 8);
    };
    if void_query_pool_enabled() {
        for o in q.open.drain(..) { finish_open(o); }
    } else {
        for o in std::mem::take(&mut q.open) { finish_open(o); }
    }''')
    return s

COUNTERS = r'''
// Counter sharding is deliberately limited to the existing diagnostic
// counters. Native-frame telemetry retains its existing semantics.
const VOID_LIST_SHARDS: usize = 16;
#[repr(align(128))]
struct VoidListCounter {
    draws: std::sync::atomic::AtomicU64,
    dispatches: std::sync::atomic::AtomicU64,
}
impl VoidListCounter {
    const fn new() -> Self { Self { draws: std::sync::atomic::AtomicU64::new(0), dispatches: std::sync::atomic::AtomicU64::new(0) } }
}
static VOID_LIST_COUNTERS: [VoidListCounter; VOID_LIST_SHARDS] = [const { VoidListCounter::new() }; VOID_LIST_SHARDS];
#[inline]
fn void_list_counter() -> &'static VoidListCounter {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    thread_local! { static SLOT: usize = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed) % VOID_LIST_SHARDS; }
    &VOID_LIST_COUNTERS[SLOT.with(|slot| *slot)]
}
#[inline]
fn void_count_draw() {
    let c = if void_counter_shards_enabled() { &void_list_counter().draws } else { &DRAWS };
    c.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}
#[inline]
fn void_count_dispatch() {
    let c = if void_counter_shards_enabled() { &void_list_counter().dispatches } else { &DISPATCHES };
    c.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}
'''

def patch_list(s):
    s = swap(s, 'DRAWS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);', 'void_count_draw();')
    s = swap(s, 'DISPATCHES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);', 'void_count_dispatch();')
    anchor = 'static DISPATCHES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);'
    s = swap(s, anchor, anchor+'\n'+flag('void_counter_shards_enabled','VOID_OPT_COUNTER_SHARDS')+COUNTERS)
    s = swap(s, '    (DRAWS.swap(0, Relaxed), DISPATCHES.swap(0, Relaxed))', '''    let mut draws = DRAWS.swap(0, Relaxed);
    let mut dispatches = DISPATCHES.swap(0, Relaxed);
    if void_counter_shards_enabled() {
        for shard in &VOID_LIST_COUNTERS {
            draws += shard.draws.swap(0, Relaxed);
            dispatches += shard.dispatches.swap(0, Relaxed);
        }
    }
    (draws, dispatches)''')
    return s

HELD = r'''
// 64 two-way sets, inspired by VODKA's recently-held cache. When off,
// exactly the old eight direct-mapped locations are used.
const HELD_LATELY: usize = 64;
const VOID_USED_LATELY: usize = 32;
#[derive(Default)]
struct VoidHeldSet([std::sync::atomic::AtomicUsize; 2]);
impl VoidHeldSet {
    #[inline]
    fn contains(&self, copy: usize, expanded: bool) -> bool {
        self.0[0].load(Ordering::Relaxed) == copy || (expanded && self.0[1].load(Ordering::Relaxed) == copy)
    }
    // Caller holds deferred, which owns the Arc for every remembered key.
    #[inline]
    fn remember(&self, copy: usize, expanded: bool) {
        let old = self.0[0].load(Ordering::Relaxed);
        if expanded && old != copy { self.0[1].store(old, Ordering::Relaxed); }
        self.0[0].store(copy, Ordering::Relaxed);
    }
    fn clear(&self) {
        self.0[0].store(0, Ordering::Relaxed);
        self.0[1].store(0, Ordering::Relaxed);
    }
}
#[inline]
fn void_held_slot(copy: usize, expanded: bool) -> usize {
    if expanded { ((copy as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 58) as usize }
    else { (copy >> 6) % 8 }
}
#[inline]
fn void_used_slot(copy: usize) -> usize {
    ((copy as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 59) as usize
}
// One atomic stores the complete key, rather than separately publishing
// a pointer and state. Only read-only legacy states and aligned pointers
// qualify. Writes and owned resources always run the original path.
#[inline]
fn void_read_key(copy: usize, wanted: u32) -> usize {
    if copy != 0 && copy & 7 == 0 && wanted != 0 && wanted & !0xe0 == 0 {
        copy | ((wanted >> 5) as usize)
    } else { 0 }
}
#[cfg(test)]
mod void_texture_cache_tests {
    use super::*;
    #[test]
    fn colliding_holds_and_reset() {
        let set = VoidHeldSet::default();
        set.remember(0x1000, true); set.remember(0x2000, true);
        assert!(set.contains(0x1000, true) && set.contains(0x2000, true));
        assert!(!set.contains(0x1000, false));
        set.clear(); assert!(!set.contains(0x1000, true));
    }
    #[test]
    fn read_keys_are_exact_and_reject_writes() {
        assert_ne!(void_read_key(0x1000, 0x40), void_read_key(0x1000, 0x80));
        assert_ne!(void_read_key(0x1000, 0xc0), void_read_key(0x2000, 0xc0));
        assert_eq!(void_read_key(0x1000, 0x8), 0);
        assert_eq!(void_read_key(0x1001, 0x80), 0);
        assert_eq!(void_read_key(0x1000, 0), 0);
    }
}
'''

def patch_host(s):
    s = swap(s, 'const HELD_LATELY: usize = 8;', flag('void_texture_cache_enabled','VOID_OPT_TEXTURE_CACHE')+HELD)
    s = swap(s, 'held_lately: [std::sync::atomic::AtomicUsize; HELD_LATELY],', 'held_lately: [VoidHeldSet; HELD_LATELY],\n    void_used_lately: [std::sync::atomic::AtomicUsize; VOID_USED_LATELY],')
    s = swap(s, 'held_lately: Default::default(),', 'held_lately: std::array::from_fn(|_| VoidHeldSet::default()),\n                void_used_lately: Default::default(),')
    s = swap(s, 'for held in &self.held_lately {\n                held.store(0, Ordering::Relaxed);\n            }', 'for held in &self.held_lately { held.clear(); }')
    s = swap(s, '        self.named.lock().unwrap_or_else(|e| e.into_inner()).clear();', '        self.named.lock().unwrap_or_else(|e| e.into_inner()).clear();\n        for entry in &self.void_used_lately { entry.store(0, Ordering::Relaxed); }')
    s = swap(s, '        let lately = &self.held_lately[(copy >> 6) % HELD_LATELY];\n        let first = if lately.load(Ordering::Relaxed) == copy {', '        let expanded = void_texture_cache_enabled();\n        let lately = &self.held_lately[void_held_slot(copy, expanded)];\n        let first = if lately.contains(copy, expanded) {')
    s = swap(s, '            lately.store(copy, Ordering::Relaxed);', '            lately.remember(copy, expanded);')
    # Match the entire opening, not some other legal_for() call.
    anchor = 'pub(crate) fn uses(&self, resource: crate::object::This, copy: &std::sync::Arc<crate::resource::HostTexture>, wanted: u32) -> bool {\n        let legal = legal_for(copy.flags(), wanted);'
    s = swap(s, anchor, anchor+'''
        let cache_on = !cfg!(feature = "diagnostics") && void_texture_cache_enabled();
        let ptr = std::sync::Arc::as_ptr(copy) as usize;
        let slot = void_used_slot(ptr);
        let key = if cache_on && copy.rest().is_none() && !crate::copyback::writes(legal) {
            void_read_key(ptr, wanted)
        } else { 0 };
        // Recording of each D3D12 list is serialized by its existing caller.
        // A cached key proves that named already holds this exact read use.
        if key != 0 && self.void_used_lately[slot].load(Ordering::Relaxed) == key { return false; }''')
    s = swap(s, '            n.write |= write;\n            (before, new)', '''            n.write |= write;
            // Invalidate on all non-cacheable uses, including write transitions.
            if cache_on { self.void_used_lately[slot].store(key, Ordering::Relaxed); }
            (before, new)''')
    # Explicitly invalidate a slot before barrier and twin writes. These paths
    # don't change Named.last today, but conservative invalidation is cheap.
    anchor = 'pub(crate) fn stated(&self, copy: &std::sync::Arc<crate::resource::HostTexture>, sub: [u32; 6], layout: u32, written: bool) {'
    s = swap(s, anchor, anchor+'''
        if void_texture_cache_enabled() {
            self.void_used_lately[void_used_slot(std::sync::Arc::as_ptr(copy) as usize)].store(0, Ordering::Relaxed);
        }''')
    anchor = '            named.entry(std::sync::Arc::as_ptr(depth) as usize).or_insert_with(|| Named::of(depth)).write = true;'
    if s.count(anchor)!=2: raise RuntimeError('Unexpected twin writes')
    s = s.replace(anchor, anchor+'''
            if void_texture_cache_enabled() {
                self.void_used_lately[void_used_slot(std::sync::Arc::as_ptr(depth) as usize)].store(0, Ordering::Relaxed);
            }''')
    return s
