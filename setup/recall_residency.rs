// Recall Adaptive Residency v1. Metadata only; no resource handles, content substitution,
// extra VRAM, or changes to ownership, barriers, copy operations or budget checks.
mod recall_residency {
    use super::Name;
    use std::hash::{Hash, Hasher};
    use std::sync::{OnceLock, atomic::{AtomicU64, Ordering::Relaxed}};
    const SLOTS: usize = 65536;
    pub(super) const WINDOW: usize = 8;
    const DECAY: u64 = 240;
    const GHOST_AGE: u64 = 1200;
    #[derive(Clone, Copy)]
    struct Entry { name: Name, last: u64, count: u8, evicted: Option<u64> }
    pub(super) struct History { entries: Vec<Option<Entry>> }
    static COUNTS: [AtomicU64; 9] = [const {AtomicU64::new(0)}; 9];
    fn add(i: usize, n: u64) { COUNTS[i].fetch_add(n, Relaxed); }
    pub(super) fn enabled() -> bool { super::recall_audit::on() || adaptive() }
    pub(super) fn adaptive() -> bool {
        static ON: OnceLock<bool> = OnceLock::new();
        *ON.get_or_init(|| std::env::var_os("VOID_RECALL_RESIDENCY").is_some_and(|v|v=="1"))
    }
    fn slot(name: Name) -> usize {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        name.hash(&mut h);
        h.finish() as usize & (SLOTS - 1)
    }
    fn aged(e: Entry, now: u64) -> u8 {
        e.count >> ((now.saturating_sub(e.last)/DECAY).min(7) as u32)
    }
    impl History {
        pub(super) fn new() -> Self { Self { entries: vec![None;SLOTS] } }
        pub(super) fn request(&mut self, name: Name, frame: u64, miss: bool) {
            add(0,1);
            let i=slot(name);
            let old=self.entries[i];
            let count=match old {
                Some(e) if e.name==name => {
                    if miss && e.evicted.is_some_and(|t| frame.saturating_sub(t)<=GHOST_AGE) {add(1,1);}
                    aged(e,frame).saturating_add(1).min(15)
                }
                Some(_) => {add(2,1);1}
                None=>1,
            };
            self.entries[i]=Some(Entry{name,last:frame,count,evicted:None});
        }
        pub(super) fn evict(&mut self, name: Name, frame: u64, bytes:u64) {
            add(3,1); add(4,bytes);
            let i=slot(name);
            // Retain existing frequency only for the exact name. Never treat a hash collision as a hit.
            match self.entries[i] {
                Some(mut e) if e.name==name => {e.evicted=Some(frame);self.entries[i]=Some(e);},
                _ => {if self.entries[i].is_some(){add(2,1)} self.entries[i]=Some(Entry{name,last:frame,count:0,evicted:Some(frame)});}
            }
        }
        pub(super) fn score(&self,name:Name, frame:u64, bytes:u64)->u32 {
            let Some(e)=self.entries[slot(name)].filter(|e| e.name==name) else {return 0};
            // Give no protection to a one-touch texture. Cost/size is only a heuristic:
            // approximate retention value per allocated byte, modestly penalize large items.
            let repeats=aged(e,frame).saturating_sub(1) as u32;
            let size_class=if bytes<=128*1024 {1} else if bytes<=512*1024 {2} else if bytes<=2*1024*1024 {3} else {4};
            repeats*12/size_class
        }
    }
    pub(super) fn decision(considered:usize, changed:bool, old_score:u32, chosen_score:u32) {
        add(5,1); add(6,considered as u64); add(7,u64::from(changed));
        add(8,u64::from(old_score.saturating_sub(chosen_score)));
    }
    pub(super) fn line() {
        if !enabled(){return}
        let a:[u64;9]=std::array::from_fn(|i|COUNTS[i].load(Relaxed));
        tracing::info!("VOID_RECALL_RESIDENCY_V1 policy={} requests={} ghost_reloads={} history_collisions={} evictions={} evicted_bytes={} decisions={} considered={} changed_victims={} score_delta={}",if adaptive(){"adaptive"}else{"lru"},a[0],a[1],a[2],a[3],a[4],a[5],a[6],a[7],a[8]);
    }
    #[cfg(test)]
    mod tests {
        use super::*;
        fn name(n:u32)->Name{Name{path:n,index:0,first:0}}
        #[test] fn repeat_decay_size() {let mut h=History::new();let n=name(1);h.request(n,0,true);assert_eq!(h.score(n,0,1),0);h.request(n,1,false);assert!(h.score(n,1,1)>h.score(n,1,4<<20));assert_eq!(h.score(n,481,1),0);}
        #[test] fn ghost_is_exact_and_bounded() {let mut h=History::new();let n=name(2);h.request(n,1,true);h.evict(n,2,64);assert_eq!(h.entries[slot(n)].unwrap().evicted,Some(2));h.request(n,3,true);assert_eq!(h.entries[slot(n)].unwrap().evicted,None);assert_eq!(h.entries.len(),SLOTS);}
    }
}
