// VOID Recall v1: observational only; no changes to operations or resource ownership.
mod recall_audit {
    use super::{Op, Hosted, Arc, CARD_COPIES, CARD_BYTES, FROM_SHOWN, FROM_KEPT, NOT_FOUND, READS_SAVED, READ_BYTES_SAVED, KEPT_ENTERED, DROPPED, DROPPED_BYTES};
    use std::collections::{HashMap, HashSet};
    use std::sync::{Mutex, OnceLock};
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    const LIMIT: usize = 4096;
    pub(super) fn on() -> bool {
        static ON: OnceLock<bool> = OnceLock::new();
        *ON.get_or_init(|| std::env::var_os("VOID_RECALL_AUDIT").is_some_and(|v| v == "1"))
    }
    #[derive(Default, Debug, Clone, Copy)]
    struct Counts { drains:u64, upload_ops:u64, upload_parts:u64, copy_ops:u64, copy_parts:u64,
        shows:u64, repeat_pairs:u64, chain_parts:u64, truncated:u64, self_copies:u64 }
    static TOTAL: Mutex<Counts> = Mutex::new(Counts{drains:0,upload_ops:0,upload_parts:0,copy_ops:0,copy_parts:0,shows:0,repeat_pairs:0,chain_parts:0,truncated:0,self_copies:0});
    // Only metadata for the lifetime of this drain. Arc owners remain in ops.
    // Never retain an address after the drain and never log addresses.
    #[derive(Default)]
    struct Tracker {
        pair: Option<(usize,usize)>, last: HashMap<u32,u32>, written: HashSet<(usize,u32)>, exhausted:bool,
    }
    impl Tracker {
        fn boundary(&mut self) {self.pair=None;self.last.clear();}
        fn upload(&mut self, dst:usize, sub:u32) {self.written.remove(&(dst,sub));}
        fn copy(&mut self, from:usize, into:usize, src:u32, dst:u32) -> (bool,bool) {
            if self.exhausted || from==into {self.boundary();return (false,false)}
            if self.pair!=Some((from,into)) {self.boundary();self.pair=Some((from,into));}
            if self.last.len()>=LIMIT || self.written.len()>=LIMIT {self.exhausted=true;self.boundary();self.written.clear();return (false,false)}
            let chain=self.written.contains(&(from,src));
            let repeat=self.last.insert(dst,src)==Some(src);
            self.written.insert((into,dst));
            (repeat,chain)
        }
    }
    fn id(h:&Arc<Hosted>)->usize {Arc::as_ptr(h) as usize}
    pub(super) fn observe(ops:&[Op]) {
        if !on() || ops.is_empty() {return}
        let mut n=Counts{drains:1,..Counts::default()};let mut t=Tracker::default();
        for op in ops {
            match op {
                Op::Upload{into,copies,..}=>{n.upload_ops+=1;n.upload_parts+=copies.len() as u64;t.boundary();for (sub,_) in copies {t.upload(id(into),*sub);}},
                Op::Copy{from,into,subresources}=>{n.copy_ops+=1;n.copy_parts+=subresources.len() as u64;let (a,b)=(id(from),id(into));if a==b {n.self_copies+=1;t.boundary();t.written.clear();} else {for &(s,d) in subresources {let (repeat,chain)=t.copy(a,b,s,d);n.repeat_pairs+=u64::from(repeat);n.chain_parts+=u64::from(chain);}}},
                Op::Shows{..}=>{n.shows+=1;t.boundary();},
            }
        }
        n.truncated=u64::from(t.exhausted);
        let mut total=TOTAL.lock().unwrap_or_else(|e|e.into_inner());
        total.drains+=n.drains;total.upload_ops+=n.upload_ops;total.upload_parts+=n.upload_parts;total.copy_ops+=n.copy_ops;total.copy_parts+=n.copy_parts;total.shows+=n.shows;total.repeat_pairs+=n.repeat_pairs;total.chain_parts+=n.chain_parts;total.truncated+=n.truncated;total.self_copies+=n.self_copies;
    }
    static STREAM:[AtomicU64;10]=[const{AtomicU64::new(0)};10];
    pub(super) fn note(i:usize,n:u64) {
        if !on(){return}
        let slot=match i {CARD_COPIES=>0,CARD_BYTES=>1,FROM_SHOWN=>2,FROM_KEPT=>3,NOT_FOUND=>4,READS_SAVED=>5,READ_BYTES_SAVED=>6,KEPT_ENTERED=>7,DROPPED=>8,DROPPED_BYTES=>9,_=>return};
        STREAM[slot].fetch_add(n,Relaxed);
    }
    pub(super) fn line() {
        if !on(){return}
        let n=*TOTAL.lock().unwrap_or_else(|e|e.into_inner());
        let s:[u64;10]=std::array::from_fn(|i|STREAM[i].load(Relaxed));
        tracing::info!("VOID_RECALL_V1 drains={} upload_ops={} upload_parts={} copy_ops={} copy_parts={} shows={} repeat_pairs={} chain_parts={} truncated={} self_copies={} queued_copy_parts={} queued_copy_bytes={} reuse_shown={} reuse_kept={} reuse_misses={} reads_saved={} read_bytes_saved={} kept_entered={} dropped={} dropped_bytes={} skipped=0",n.drains,n.upload_ops,n.upload_parts,n.copy_ops,n.copy_parts,n.shows,n.repeat_pairs,n.chain_parts,n.truncated,n.self_copies,s[0],s[1],s[2],s[3],s[4],s[5],s[6],s[7],s[8],s[9]);
    }
    #[cfg(test)]
    mod tests {
        use super::*;
        #[test] fn same_pair_and_overwrite() {let mut t=Tracker::default();assert_eq!(t.copy(1,2,0,0),(false,false));assert_eq!(t.copy(1,2,0,0),(true,false));assert_eq!(t.copy(1,2,1,0),(false,false));assert_eq!(t.copy(1,2,0,0),(false,false));}
        #[test] fn boundary_and_chain() {let mut t=Tracker::default();t.copy(1,2,3,4);t.boundary();assert_eq!(t.copy(1,2,3,4),(false,false));assert_eq!(t.copy(2,3,4,5),(false,true));t.upload(3,5);assert_eq!(t.copy(3,4,5,6),(false,false));}
        #[test] fn self_copy_and_cap() {let mut t=Tracker::default();assert_eq!(t.copy(1,1,0,0),(false,false));for i in 0..LIMIT as u32{t.copy(1,2,i,i);}assert_eq!(t.copy(1,2,5000,5000),(false,false));assert!(t.exhausted);}
    }
}
