// VOID scheduling experiment: completed fence values are monotonic for the
// lifetime of the Host's private fences. Never infer a completion from a
// signal, a pending wait, a resource identity or an unknown dependency.
pub(crate) mod void_schedule {
    use std::sync::{OnceLock, atomic::{AtomicU64, Ordering::Relaxed}};
    #[derive(Clone,Copy,PartialEq,Eq)]
    pub(super) enum Mode { Off, Baseline, Memo }
    pub(super) fn mode() -> Mode {
        static MODE: OnceLock<Mode> = OnceLock::new();
        *MODE.get_or_init(|| match std::env::var("VOID_SCHEDULE").ok().as_deref() {
            Some("baseline") => Mode::Baseline, Some("memo") => Mode::Memo, _ => Mode::Off,
        })
    }
    pub(super) const ALREADY_WAITED:usize=0;
    pub(super) const COMPLETED:usize=1;
    pub(super) const MEMO:usize=2;
    pub(super) const WAIT:usize=3;
    pub(super) const QUERIES:usize=4;
    // Each counter is cumulative. Reports may straddle concurrent operations.
    static COUNTS:[[AtomicU64;5];2]=[const{[const{AtomicU64::new(0)};5]};2];
    static REASONS:[[AtomicU64;6];2]=[const{[const{AtomicU64::new(0)};6]};2];
    static SENDS:[[AtomicU64;3];2]=[const{[const{AtomicU64::new(0)};3]};2];
    pub(super) fn note(mode:Mode,q:usize,kind:usize,why:usize) {
        if mode==Mode::Off{return}
        COUNTS[q][kind].fetch_add(1,Relaxed);
        if kind==WAIT && why<6 {REASONS[q][why].fetch_add(1,Relaxed);}
    }
    pub(super) fn sent(q:usize,lists:usize) {
        if mode()==Mode::Off || lists==0{return}
        SENDS[q][0].fetch_add(1,Relaxed);SENDS[q][1].fetch_add(lists as u64,Relaxed);
    }
    pub(super) fn signalled(q:usize) {
        if mode()!=Mode::Off {SENDS[q][2].fetch_add(1,Relaxed);}
    }
    pub(super) fn remember(cached:u64, observed:u64)->u64 {
        // D3D12 returns UINT64_MAX on device removal, not a valid watermark.
        if observed==u64::MAX {cached} else {cached.max(observed)}
    }
    pub(crate) fn line() {
        let name=match mode(){Mode::Off=>return,Mode::Baseline=>"baseline",Mode::Memo=>"memo"};
        for q in 0..2 {
            let c=COUNTS[q].each_ref().map(|x|x.load(Relaxed));
            let r=REASONS[q].each_ref().map(|x|x.load(Relaxed));
            let s=SENDS[q].each_ref().map(|x|x.load(Relaxed));
            tracing::info!("VOID_SCHEDULE_V1 policy={} queue={} already_waited={} completed={} memo_hits={} waits={} queries={} title={} shared={} send={} untold={} setup={} fetch={} batches={} lists={} signals={}",name,if q==0{"graphics"}else{"compute"},c[0],c[1],c[2],c[3],c[4],r[0],r[1],r[2],r[3],r[4],r[5],s[0],s[1],s[2]);
        }
    }
    #[cfg(test)]
    mod tests {
        use super::*;
        #[test] fn completion_is_monotonic(){assert_eq!(remember(10,8),10);assert_eq!(remember(10,12),12);assert_eq!(remember(10,u64::MAX),10);}
    }
}
