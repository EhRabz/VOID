//! Bounded prebuild answers. Only sizes live here, never resources or GPU pointers.
//! A collision can replace one shape, never validate a partial match.
use std::hash::Hasher;
use std::sync::{Mutex, OnceLock, atomic::{AtomicU64, Ordering::Relaxed}};

const SHARDS: usize = 32;
const SETS: usize = 256;
const WAYS: usize = 4;
pub(super) type Sizes = [u64;3];
#[derive(Default)]
struct Bucket {
    rows: [Option<(Box<[u64]>, Sizes)>; WAYS],
    oldest: usize,
}
impl Bucket {
    fn find(&self, key: &[u64]) -> Option<Sizes> {
        self.rows.iter().flatten().find(|(k,_)| k.as_ref()==key).map(|row|row.1)
    }
    fn insert(&mut self, key: &[u64], value: Sizes) {
        if self.find(key).is_some() {return}
        if self.rows[self.oldest].is_some() {EVICT.fetch_add(1,Relaxed);}
        self.rows[self.oldest]=Some((key.into(),value));
        self.oldest=(self.oldest+1)%WAYS;
    }
}
static HIT: AtomicU64=AtomicU64::new(0);
static MISS: AtomicU64=AtomicU64::new(0);
static EVICT: AtomicU64=AtomicU64::new(0);
fn bucket<R>(key:&[u64], f:impl FnOnce(&mut Bucket)->R)->R {
    static TABLE: OnceLock<Vec<Mutex<Vec<Bucket>>>>=OnceLock::new();
    let table=TABLE.get_or_init(|| (0..SHARDS).map(|_| Mutex::new(
        (0..SETS).map(|_| Bucket::default()).collect())).collect());
    let mut h=std::collections::hash_map::DefaultHasher::new();
    for &word in key {h.write_u64(word);}
    let n=h.finish() as usize;
    let mut shard=table[n%SHARDS].lock().unwrap_or_else(|e|e.into_inner());
    f(&mut shard[(n/SHARDS)%SETS])
}
pub(super) fn get(key:&[u64])->Option<Sizes>{
    let answer=bucket(key,|b| b.find(key));
    (if answer.is_some(){&HIT}else{&MISS}).fetch_add(1,Relaxed);
    answer
}
pub(super) fn store(key:&[u64], value:Sizes){
    if value[0]!=0 {bucket(key,|b| b.insert(key,value));}
}
pub(crate) fn counts()->[u64;3]{[HIT.load(Relaxed),MISS.load(Relaxed),EVICT.load(Relaxed)]}
#[test]
fn exact_key_survives_collisions70(){
    let mut b=Bucket::default();
    for x in 0..5 {b.insert(&[3,x],[x+1,7,9]);}
    assert_eq!(b.find(&[3,0]),None);
    assert_eq!(b.find(&[3]),None);
    assert_eq!(b.find(&[3,4]),Some([5,7,9]));
    b.insert(&[3,4],[5,7,9]);
    assert_eq!(b.find(&[3,1]),Some([2,7,9]));
}
