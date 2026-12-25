//! Standalone native phone picture registration. ABI reference: VISE 0.5.0
//! (MIT), game_ui.cpp / docs/ui/pictures.md. No VISE module is loaded.
//! The launcher already provides normalized, tightly packed RGBA pixels.
//! Keep registered generations alive until title exit: native UI image
//! references can outlive a grid refresh. Bounded to 64 distinct icons/session.
use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering}};
use super::native_calls::{read, guarded};
const SIDE: usize = 128;
const BYTES: usize = SIDE * SIDE * 4;
const LIMIT: usize = 64;
const STORE: usize = 0x0AB42E88;
const STORE_VTABLE: usize = 0x061CF7C0;
const UI_LOCK: usize = 0x0AAD44E0;
const ASSET: usize = 0x4037A10;
const READY_TEST: usize = 0x13B8A20;
const SIZE: usize = 0x15BE960;
const ASSET_ENTRY: &[u8] = &[0x41,0x56,0x56,0x57,0x53,0x48,0x83,0xEC,0x58,0x48,0x89,0xCF,0x4C,0x89,0xC1];
const READY_ENTRY: &[u8] = &[0x41,0x57,0x41,0x56,0x41,0x55,0x41,0x54,0x56,0x57,0x53,0x48,0x83,0xEC,0x30,0x4C,0x8B,0x79,0x08];
const SIZE_ENTRY: &[u8] = &[0x56,0x48,0x83,0xEC,0x20,0x48,0xC7,0x01,0,0,0,0,0x48,0x85,0xD2];
static ASSET_ORIG: AtomicUsize = AtomicUsize::new(0);
static READY_ORIG: AtomicUsize = AtomicUsize::new(0);
static SIZE_ORIG: AtomicUsize = AtomicUsize::new(0);
static ACTIVE: AtomicBool = AtomicBool::new(false);
static BAD: AtomicBool = AtomicBool::new(false);
static KEYS: [AtomicU64; LIMIT] = [const { AtomicU64::new(0) }; LIMIT];
static HASHES: [AtomicU32; LIMIT] = [const { AtomicU32::new(0) }; LIMIT];
static COUNT: AtomicUsize = AtomicUsize::new(0);
static PENDING: AtomicBool = AtomicBool::new(false);
#[derive(Clone, Copy)]
struct Picture { key: u64, hash: u32 }
struct Job { id: String, rgba: Vec<u8> }
#[derive(Default)]
struct Cache { by_id: HashMap<String, Picture>, pending: VecDeque<Job> }
static CACHE: std::sync::LazyLock<Mutex<Cache>> = std::sync::LazyLock::new(|| Mutex::new(Cache::default()));

fn cache_id(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}
// MurmurHash3 x64-128, seed zero, low 64 bits (title picture key).
fn picture_key(bytes: &[u8]) -> u64 {
    const C1: u64 = 0x87c37b91114253d5;
    const C2: u64 = 0x4cf5ad432745937f;
    fn mix(mut x: u64) -> u64 {
        x ^= x >> 33; x = x.wrapping_mul(0xff51afd7ed558ccd);
        x ^= x >> 33; x = x.wrapping_mul(0xc4ceb9fe1a85ec53);
        x ^ (x >> 33)
    }
    let (mut h1,mut h2)=(0u64,0u64);
    let mut chunks=bytes.chunks_exact(16);
    for block in &mut chunks {
        let k1=u64::from_le_bytes(block[..8].try_into().unwrap());
        let k2=u64::from_le_bytes(block[8..].try_into().unwrap());
        h1 ^= k1.wrapping_mul(C1).rotate_left(31).wrapping_mul(C2);
        h1=h1.rotate_left(27).wrapping_add(h2).wrapping_mul(5).wrapping_add(0x52dce729);
        h2 ^= k2.wrapping_mul(C2).rotate_left(33).wrapping_mul(C1);
        h2=h2.rotate_left(31).wrapping_add(h1).wrapping_mul(5).wrapping_add(0x38495ab5);
    }
    let mut tail=[0u8;16];
    tail[..chunks.remainder().len()].copy_from_slice(chunks.remainder());
    h1 ^= u64::from_le_bytes(tail[..8].try_into().unwrap()).wrapping_mul(C1).rotate_left(31).wrapping_mul(C2);
    h2 ^= u64::from_le_bytes(tail[8..].try_into().unwrap()).wrapping_mul(C2).rotate_left(33).wrapping_mul(C1);
    h1 ^= bytes.len() as u64; h2 ^= bytes.len() as u64;
    h1=h1.wrapping_add(h2); h2=h2.wrapping_add(h1);
    mix(h1).wrapping_add(mix(h2))
}
fn picture_identity(id: &str) -> Picture {
    // The dictionary key is private to VOID; it need not resolve a disk asset.
    // Use a separate namespace and preserve the same key for repeated images.
    let name = format!("void_phone_icon_{}", id.to_ascii_lowercase());
    let key = picture_key(name.as_bytes());
    let mut hash = 0u32;
    for byte in name.bytes() {
        hash = hash.wrapping_add(byte as u32);
        hash = hash.wrapping_add(hash << 10);
        hash ^= hash >> 6;
    }
    hash = hash.wrapping_add(hash << 3);
    hash ^= hash >> 11;
    hash = hash.wrapping_add(hash << 15);
    Picture { key, hash }
}

pub(super) fn enabled() -> bool { ACTIVE.load(Ordering::Acquire) && !BAD.load(Ordering::Acquire) }
pub(super) fn pending() -> bool { enabled() && PENDING.load(Ordering::Acquire) }

// Runs on the existing registry watcher, not the renderer or script thread.
pub(super) fn queue(registry: &crate::phone::apps::Registry, dir: &std::path::Path) {
    if !enabled() { return; }
    let mut c = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    c.pending.clear();
    for app in &registry.apps {
        let id = &app.icon_key;
        if !cache_id(id) || c.by_id.contains_key(id) || c.pending.iter().any(|p| &p.id == id) { continue; }
        if c.by_id.len() + c.pending.len() >= LIMIT {
            tracing::warn!("VOID phone icon: session texture limit reached; restart to load more");
            break;
        }
        let path = dir.join("icons").join(format!("{id}.rgba"));
        if std::fs::metadata(&path).ok().is_none_or(|m| m.len() != BYTES as u64) {
            tracing::warn!(%id,"VOID phone icon: invalid or missing RGBA cache");
            continue;
        }
        if let Ok(rgba) = std::fs::read(path) {
            if rgba.len() == BYTES { c.pending.push_back(Job { id: id.clone(), rgba }); }
        }
    }
    PENDING.store(!c.pending.is_empty(), Ordering::Release);
}
pub(super) fn key(id: &str) -> Option<u64> {
    if !enabled() { return None; }
    CACHE.lock().ok()?.by_id.get(id).map(|p| p.key)
}
fn resolve(key: u64) -> Option<Picture> {
    if !enabled() || key == 0 { return None; }
    let count=COUNT.load(Ordering::Acquire);
    (0..count).find(|&i|KEYS[i].load(Ordering::Relaxed)==key)
        .map(|i|Picture {key,hash:HASHES[i].load(Ordering::Relaxed)})
}
fn fail(reason: &str) {
    BAD.store(true, Ordering::Release);
    tracing::error!(%reason,"VOID phone icon: native picture bridge disabled for this session");
}
#[repr(C)]
struct Source { pixels: *const u8, bytes: u64, reserved: [u64;3] }
struct Insert { picture: Picture, pixels: *const u8, stage: u8 }
unsafe fn drop_dictionary(dict: usize) {
    unsafe {
        let count = &*((dict+0x18) as *const std::sync::atomic::AtomicU32);
        if count.fetch_sub(1,Ordering::AcqRel)==1 {
            let vtable = *(dict as *const usize);
            let dtor: unsafe extern "win64" fn(usize,i32) = core::mem::transmute(*(vtable as *const usize));
            dtor(dict,1);
        }
    }
}
unsafe extern "C-unwind" fn insert(ctx: *mut core::ffi::c_void) {
    unsafe {
        let req = &mut *ctx.cast::<Insert>();
        let b = super::base();
        let exists: unsafe extern "win64" fn(usize,u64)->bool = core::mem::transmute(b+0x1D5A310);
        if exists(b+STORE,req.picture.key) { req.stage=1; return; }
        let mut desc=[0u8;16];
        desc[0..2].copy_from_slice(&(SIDE as u16).to_le_bytes());
        desc[2..4].copy_from_slice(&(SIDE as u16).to_le_bytes());
        desc[4..11].copy_from_slice(&[1,0,1,0x1c,0xff,0,1]);
        let src=Source { pixels:req.pixels,bytes:BYTES as u64,reserved:[0;3] };
        let mut extra=[0u8;0x30];
        let create: unsafe extern "win64" fn(u64,*const u8,u32,u32,*const Source,u32,u8,*mut u8,u64,usize)->usize=core::mem::transmute(b+0x34BEB0);
        let texture=create(0,desc.as_ptr(),0,2,&src,8,0,extra.as_mut_ptr(),0,0);
        if texture==0 { req.stage=2; return; }
        let release: unsafe extern "win64" fn(usize)=core::mem::transmute(b+0x4FB0380);
        let alloc: unsafe extern "win64" fn(u64)->usize=core::mem::transmute(b+0x4F97130);
        let dict=alloc(0x40);
        if dict==0 { release(texture); req.stage=3; return; }
        let ctor: unsafe extern "win64" fn(usize)->usize=core::mem::transmute(b+0x1D5A370);
        ctor(dict);
        let add: unsafe extern "win64" fn(usize,u32,usize)->bool=core::mem::transmute(b+0x5C061F0);
        if !add(dict,req.picture.hash,texture) { drop_dictionary(dict); release(texture); req.stage=4; return; }
        let register: unsafe extern "win64" fn(*mut usize,*mut u32,u64,usize)=core::mem::transmute(b+0x1D5A3E0);
        let mut store=b+STORE;
        let mut slot=0x3fffff;
        register(&mut store,&mut slot,req.picture.key,dict);
        if slot==0x3fffff { drop_dictionary(dict); req.stage=5; return; }
        req.stage=6;
    }
}
unsafe extern "C-unwind" fn lock_ui(_: *mut core::ffi::c_void) {
    let b=super::base();
    let f: unsafe extern "win64" fn(usize)=unsafe { core::mem::transmute(b+0x4B40) };
    unsafe { f(b+UI_LOCK) };
}
unsafe extern "C-unwind" fn unlock_ui(_: *mut core::ffi::c_void) {
    let b=super::base();
    let f: unsafe extern "win64" fn(usize)=unsafe { core::mem::transmute(b+0x4D9DAB0) };
    unsafe { f(b+UI_LOCK) };
}
// Called only from the validated title script interpreter, under its UI lock.
pub(super) fn tick() {
    if !pending() || read::<usize>(super::base()+STORE)!=Some(super::base()+STORE_VTABLE) { return; }
    let job = {
        let mut c=CACHE.lock().unwrap_or_else(|e|e.into_inner());
        let job=c.pending.pop_front();
        PENDING.store(!c.pending.is_empty(), Ordering::Release);
        if c.by_id.len()>=LIMIT { return; }
        job
    };
    let Some(job)=job else { return; };
    if key(&job.id).is_some() { return; }
    let picture=picture_identity(&job.id);
    if picture.key==0 { return; }
    let mut req=Insert { picture,pixels:job.rgba.as_ptr(),stage:0 };
    if !guarded(lock_ui,core::ptr::null_mut()) { fail("UI lock"); return; }
    let ok=guarded(insert,(&raw mut req).cast());
    let unlocked=guarded(unlock_ui,core::ptr::null_mut());
    if !ok || !unlocked { fail("texture registration or UI unlock"); return; }
    if req.stage==6 {
        let mut cache=CACHE.lock().unwrap_or_else(|e|e.into_inner());
        let i=COUNT.load(Ordering::Relaxed);
        if i>=LIMIT { return; }
        HASHES[i].store(picture.hash,Ordering::Relaxed);
        KEYS[i].store(picture.key,Ordering::Relaxed);
        COUNT.store(i+1,Ordering::Release);
        cache.by_id.insert(job.id.clone(),picture);
        tracing::info!(icon=%job.id,key=format_args!("{:#018x}",picture.key),"VOID phone icon: native texture registered");
    } else { tracing::warn!(icon=%job.id,stage=req.stage,"VOID phone icon: texture registration refused"); }
}

struct Lookup { context:usize,data:usize,place:usize,picture:Picture,result:usize }
unsafe extern "C-unwind" fn lookup(ctx:*mut core::ffi::c_void) {
    unsafe {
        let c=&mut *ctx.cast::<Lookup>();
        let renderer=*((c.context+0x18) as *const usize);
        let flags=*((c.data+0x10) as *const u32);
        #[repr(align(16))]
        struct Rect([f32;4]);
        let rect=Rect((c.place as *const [f32;4]).read_unaligned());
        if renderer!=0 {
            let f:unsafe extern "win64" fn(usize,u32,u64,u32,*const f32)->usize=core::mem::transmute(super::base()+0x1A2FED0);
            c.result=f(renderer,flags,c.picture.key,c.picture.hash,rect.0.as_ptr());
        }
    }
}
unsafe extern "win64" fn asset(context:usize,data:usize,key:u64,place:usize)->usize {
    if let Some(picture)=resolve(key) {
        if context!=0 && data!=0 && place!=0 {
            let mut c=Lookup {context,data,place,picture,result:0};
            if !guarded(lookup,(&raw mut c).cast()) { fail("asset lookup"); }
            else if c.result!=0 { return c.result; }
        }
    }
    let orig:unsafe extern "win64" fn(usize,usize,u64,usize)->usize=unsafe { core::mem::transmute(ASSET_ORIG.load(Ordering::Acquire)) };
    unsafe { orig(context,data,key,place) }
}
unsafe extern "win64" fn ready(reference:usize)->u8 {
    if enabled() && COUNT.load(Ordering::Acquire)!=0 && reference!=0 && read::<u64>(reference+8).and_then(resolve).is_some() { return 1; }
    let orig:unsafe extern "win64" fn(usize)->u8=unsafe { core::mem::transmute(READY_ORIG.load(Ordering::Acquire)) };
    unsafe { orig(reference) }
}
unsafe extern "win64" fn size(out:*mut f32,key:u64) {
    if !out.is_null() && resolve(key).is_some() {
        unsafe { out.write(SIDE as f32); out.add(1).write(SIDE as f32); }
        return;
    }
    let orig:unsafe extern "win64" fn(*mut f32,u64)=unsafe { core::mem::transmute(SIZE_ORIG.load(Ordering::Acquire)) };
    unsafe { orig(out,key) }
}
static VERIFIED:AtomicBool=AtomicBool::new(false);
/// Compares what it hooks and calls, before anybody changes the program.
pub(super) fn verify(b:usize) {
    if std::env::var("VOID_PHONE_ICONS").ok().as_deref()!=Some("1") { return; }
    let checks: &[(usize,&[u8])]=&[
        (ASSET,ASSET_ENTRY),(READY_TEST,READY_ENTRY),(SIZE,SIZE_ENTRY),
        (0x34BEB0,&[0x41,0x57,0x41,0x56,0x41,0x55,0x41,0x54,0x56,0x57,0x55,0x53,0x48,0x83,0xEC,0x68]),
        (0x1D5A370,&[0x56,0x48,0x83,0xEC,0x20,0x48,0x89,0xCE,0xE8]),
        (0x5C061F0,&[0x56,0x57,0x53,0x48,0x83,0xEC,0x30,0x48,0x89,0xCF,0x89,0x54,0x24,0x24]),
        (0x1D5A3E0,&[0x41,0x57,0x41,0x56,0x56,0x57,0x55,0x53,0x48,0x83,0xEC,0x28,0x48,0x89,0xCF,0x48,0x8B,0x09]),
        (0x1D5A310,&[0x44,0x8B,0x91,0x98,0,0,0,0x49,0x89,0xD0,0x48,0x89,0xD0,0x31,0xD2]),
        (0x4FB0380,&[0x56,0x48,0x83,0xEC,0x20,0x66,0xB8,0xFF,0xFF,0x66,0xF0,0x0F,0xC1,0x41,0x46]),
        (0x4F97130,&[0xBA,0x10,0,0,0,0xE9]),
        (0x4B40,&[0x41,0x57,0x41,0x56,0x56,0x57,0x55,0x53,0x48,0x83,0xEC,0x28,0x8B,0x69,0x1C]),
        (0x4D9DAB0,&[0x48,0x8B,0x01,0xFF,0x49,0x10,0x75,0x2A,0x49,0xB8,0,0,0,0,0xFF,0xFF]),
        (0x1A2FED0,&[0x41,0x56,0x56,0x57,0x55,0x53,0x48,0x83,0xEC,0x60]),
        (0x1A2FFF8,&[0xE8,0x23,0x6F,0x60,0x02]),
        (0x4036F20,&[0x41,0x57,0x41,0x56,0x41,0x54,0x56,0x57,0x55,0x53,0x48,0x83,0xEC,0x60]),
        (0x13B88D7,&[0xE8,0x44,0x01,0,0]),(0x22CAD03,&[0xE8,0x18,0xDD,0x0E,0xFF]),
        (0x15BE764,&[0xE8,0xF7,0x01,0,0]),(0x173CB25,&[0xE8,0xF6,0xBE,0xC7,0xFF]),(0x13B89C7,&[0xE8,0x04,0x10,0x5B,0]),
    ];
    for &(rva,bytes) in checks {
        if !bytes.iter().enumerate().all(|(i,&byte)|read::<u8>(b+rva+i)==Some(byte)) {
            tracing::warn!(rva=format_args!("{rva:#x}"),"VOID phone icon: ABI mismatch; native icons disabled");
            return;
        }
    }
    VERIFIED.store(true,Ordering::Release);
}
pub(super) fn install(b:usize) {
    if !VERIFIED.load(Ordering::Acquire) { return; }
    for (rva,entry,hook,original) in [(ASSET,ASSET_ENTRY,asset as *const () as usize,&ASSET_ORIG),(READY_TEST,READY_ENTRY,ready as *const () as usize,&READY_ORIG),(SIZE,SIZE_ENTRY,size as *const () as usize,&SIZE_ORIG)] {
        if let Err(err)=unsafe { crate::phone::hook::hook(b+rva,entry,hook,original) } {
            tracing::warn!(%err,"VOID phone icon: hook refused; native icons disabled");
            return;
        }
    }
    ACTIVE.store(true,Ordering::Release);
    tracing::info!("VOID phone icon: texture registry and three image gates installed");
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn cache_keys_are_bounded_and_stable() {
        let a="a".repeat(64); let b="b".repeat(64);
        assert!(cache_id(&a)); assert!(!cache_id("../icons")); assert!(!cache_id(&"g".repeat(64)));
        assert_eq!(picture_identity(&a).key,picture_identity(&a).key);
        assert_ne!(picture_identity(&a).key,picture_identity(&b).key);
        assert_eq!(BYTES,65536);
        assert_eq!(picture_key(b"loading_screen_01"),0x4139DEC467B6636B);
    }
}
