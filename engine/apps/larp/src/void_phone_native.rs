//! VOID's bounded native dispatcher, for the one verified title build.
//! Native ABI and handler metadata referenced from MIT-licensed VISE 0.5.0.
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use larp_core::phone_apps::{Command, NativeArg, weather_hash};
use larp_core::phone_native_catalog::{NativeSpec, NATIVE_SPECS, native_spec};

static ORIGINAL: AtomicUsize = AtomicUsize::new(0);
static SCRIPT_HOOK: AtomicBool = AtomicBool::new(false);
static ACTIVE: AtomicBool = AtomicBool::new(false);
static BUSY: AtomicBool = AtomicBool::new(false);
static FAULTED: AtomicBool = AtomicBool::new(false);
const IMAGE_SIZE: usize = 184995840;
const INTERP: usize = 0x03DE2550;
const ENTRY: &[u8] = &[0x41,0x57,0x41,0x56,0x41,0x55,0x41,0x54,0x56,0x57,0x55,0x53,0x48,0x81,0xEC,0xD8,0x04,0,0];

#[link(name="kernel32")]
unsafe extern "system" {
    fn ReadProcessMemory(process: isize, address: *const core::ffi::c_void,
        out: *mut core::ffi::c_void, len: usize, read: *mut usize) -> i32;
}
#[repr(C)]
struct Fault { code: u32, access_kind: u32, address: u64, access_address: u64 }
// Reuse the existing engine's C/MSVC SEH boundary (larp-gpu/d3d12ma/seh_guard.c).
unsafe extern "C" {
    fn larp_seh_call(f: unsafe extern "C-unwind" fn(*mut core::ffi::c_void),
        context: *mut core::ffi::c_void, fault: *mut Fault) -> i32;
}
pub(super) fn read<T: Copy>(addr: usize) -> Option<T> {
    if !super::is_valid_ptr(addr) { return None; }
    let mut value = core::mem::MaybeUninit::<T>::uninit();
    let mut got = 0;
    let len = core::mem::size_of::<T>();
    let ok = unsafe { ReadProcessMemory(-1, addr as _, value.as_mut_ptr().cast(), len, &mut got) };
    if ok != 0 && got == len { Some(unsafe { value.assume_init() }) } else { None }
}
pub(super) fn guarded(f: unsafe extern "C-unwind" fn(*mut core::ffi::c_void), context: *mut core::ffi::c_void) -> bool {
    let mut fault = Fault {code:0,access_kind:0,address:0,access_address:0};
    let ok = unsafe { larp_seh_call(f,context,&raw mut fault) } != 0;
    if !ok { tracing::warn!(code=fault.code,address=fault.address,"VOID phone: guarded native call fault"); }
    ok
}
fn in_image(base: usize, p: usize, n: usize) -> bool {
    p >= base && p.checked_add(n).is_some_and(|end| end <= base + IMAGE_SIZE)
}
fn verified(base: usize, s: &NativeSpec) -> bool {
    let addr = base + s.rva;
    if !in_image(base, addr, 80) { return false; }
    let Some(bytes) = read::<[u8;80]>(addr) else { return false; };
    let Some(cmp) = bytes[..64].windows(4).position(|w| w == [0x83,0x79,0x10,0]) else { return false; };
    for i in cmp+4 .. (cmp+16).min(75) {
        let target = if bytes[i] == 0x78 {
            (addr+i+2).wrapping_add_signed(bytes[i+1] as i8 as isize)
        } else if bytes[i..i+2] == [0x0f,0x88] {
            (addr+i+6).wrapping_add_signed(i32::from_le_bytes(bytes[i+2..i+6].try_into().unwrap()) as isize)
        } else { continue; };
        if !in_image(base,target,24) { return false; }
        return read::<[u8;24]>(target).is_some_and(|block| block.windows(10).any(|w|
            matches!(w[0],0x48|0x49) && (0xb8..=0xbf).contains(&w[1]) &&
            u64::from_le_bytes(w[2..10].try_into().unwrap()) == s.hash));
    }
    false
}
fn context_valid(thread: usize) -> Option<()> {
    let index = larp_loader::title_tls_index()? as usize;
    if index >= 128 || !super::is_valid_ptr(thread) { return None; }
    let tls: usize;
    unsafe { core::arch::asm!("mov {}, gs:[0x58]", out(reg) tls, options(nostack, preserves_flags, readonly)); }
    let block = read::<usize>(tls.checked_add(index*8)?)?;
    if !super::is_valid_ptr(block) { return None; }
    if read::<u32>(block+0x1454)? == u32::MAX || read::<usize>(block+0x1478)? != thread { return None; }
    let vtable = read::<usize>(thread)?;
    if !in_image(super::base(),vtable,8) || read::<u8>(thread+0x10)? != 1 { return None; }
    let record = read::<usize>(thread+8)?;
    if !super::is_valid_ptr(record) || read::<u32>(record+0x344)? == 7 || read::<usize>(record+0x378)? == 0 { return None; }
    let frame = read::<usize>(thread+0x40)?;
    let current = read::<usize>(thread+0x48)?;
    if !super::is_valid_ptr(frame) || current < frame || !super::is_valid_ptr(current) { return None; }
    Some(())
}
unsafe extern "win64" fn script_tick(thread: usize) {
    let original: unsafe extern "win64" fn(usize) = unsafe { core::mem::transmute(ORIGINAL.load(Ordering::Acquire)) };
    if ((installed() && larp_core::phone_apps::commands_pending()) || super::icons::pending() || benchmark_due() || larp_hle::phone_hold::due()) &&
        context_valid(thread).is_some() && !BUSY.swap(true,Ordering::AcqRel) {
        if benchmark_due() { benchmark_tick(); }
        if super::icons::pending() { super::icons::tick(); }
        if larp_hle::phone_hold::due() { unsafe { larp_hle::phone_hold::step() }; }
        if installed() && larp_core::phone_apps::commands_pending() { super::tick_commands_on_script(); }
        BUSY.store(false,Ordering::Release);
    }
    unsafe { original(thread) };
}
pub(super) fn script_installed() -> bool { SCRIPT_HOOK.load(Ordering::Acquire) }
pub(super) fn installed() -> bool { ACTIVE.load(Ordering::Acquire) }
pub(super) fn install(base: usize) {
    let commands = std::env::var("VOID_PHONE_NATIVE_CALLS").ok().as_deref() == Some("1");
    if script_installed() { return; }
    if !commands && !super::icons::enabled() && !benchmark_enabled() { return; }
    let count = NATIVE_SPECS.iter().filter(|s| verified(base,s)).count();
    tracing::info!(verified=count,total=NATIVE_SPECS.len(),"VOID phone native bridge: handler verification");
    if read::<[u8;19]>(base+INTERP).as_ref().map(|b| b.as_slice()) != Some(ENTRY) {
        tracing::warn!("VOID phone native bridge: interpreter ABI mismatch or no handlers");
        return;
    }
    match unsafe { larp_loader::detour(base+INTERP, ENTRY, &[], script_tick as *const () as usize, &ORIGINAL) } {
        Ok(()) => { SCRIPT_HOOK.store(true,Ordering::Release); ACTIVE.store(commands && count != 0,Ordering::Release); tracing::info!(commands=commands && count != 0,"VOID phone native bridge: script hook installed"); },
        Err(e) => tracing::warn!("VOID phone native bridge: script hook refused: {e}"),
    }
}
// AutoBench uses a fresh process and isolated save copy. The launcher arms
// this only after auto-continue and stable scene telemetry, never at the menu.
// Reuse the fingerprinted script bridge rather than calling natives from a
// launcher thread. No App Maker registry or command queue is involved.
fn benchmark_path() -> Option<&'static std::path::PathBuf> {
    static PATH: std::sync::OnceLock<Option<std::path::PathBuf>> = std::sync::OnceLock::new();
    PATH.get_or_init(|| std::env::var_os("VOID_AUTOBENCH_ENVIRONMENT")
        .filter(|p| !p.is_empty()).map(Into::into)).as_ref()
}
pub(super) fn benchmark_enabled() -> bool { benchmark_path().is_some() }
// Cheap check before reading TLS/native script state: most interpreter
// invocations do no benchmark work.
static BENCH_NEXT_MS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
fn bench_ms() -> u64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_millis() as u64
}
fn benchmark_due() -> bool {
    benchmark_enabled() && bench_ms() >= BENCH_NEXT_MS.load(Ordering::Relaxed)
}


// Apply the existing App Maker commands once per isolated benchmark process.
fn benchmark_tick() {
    static APPLIED: std::sync::Mutex<bool> = std::sync::Mutex::new(false);
    let Ok(mut applied) = APPLIED.try_lock() else { return };
    BENCH_NEXT_MS.store(bench_ms().saturating_add(2000), Ordering::Relaxed);
    if !benchmark_path().is_some_and(|p| p.is_file()) { return; }
    if !*applied {
        *applied = true;
        for command in [
            Command::SetTime { hour: 12, minute: 0, second: 0 },
            Command::SetWeather("CLEAR".into()),
        ] {
            let status = super::execute_command(&command, true);
            tracing::info!(command = %command.describe(), %status, "VOID AutoBench App Maker command result");
        }
    }
    // Preserve existing movement evidence, independently of environment setup.
    if std::env::var_os("VOID_AUTOBENCH_INPUT").and_then(|p| std::fs::read_to_string(p).ok())
        .is_some_and(|v| v.trim()=="run-circle") {
        if let Ok(h) = player() {
            if let Ok(result) = call("ENTITY::GET_ENTITY_SPEED", &h) {
                let speed = f32::from_bits(result[0] as u32);
                tracing::info!("VOID AutoBench movement speed={speed:.3}");
            }
        }
    }
}

#[repr(C,align(32))]
struct Cells([u64; 16]);
#[repr(C)]
struct Context { args: *mut u64, result: *mut u64, count: i32, reserved: i32 }
#[repr(C)]
struct Call { handler: unsafe extern "C-unwind" fn(*mut Context), ctx: *mut Context }
unsafe extern "C-unwind" fn invoke(p: *mut core::ffi::c_void) {
    let c = unsafe { &mut *p.cast::<Call>() };
    unsafe { (c.handler)(c.ctx) };
}
fn call(name: &str, args: &[u64]) -> Result<[u64;16],String> {
    if FAULTED.load(Ordering::Acquire) { return Err("Native bridge disabled after a fault; restart VOID".into()); }
    let spec = native_spec(name).ok_or_else(|| format!("Unknown handler {name}"))?;
    let base = super::base();
    if !verified(base,spec) || args.len()>16 { return Err(format!("Handler ABI check failed: {name}")); }
    let mut a = Cells([0;16]); a.0[..args.len()].copy_from_slice(args);
    let mut r = Cells([0;16]);
    let mut ctx = Context { args:a.0.as_mut_ptr(), result:r.0.as_mut_ptr(), count:args.len() as i32, reserved:0 };
    let mut c = Call {handler:unsafe { core::mem::transmute(base+spec.rva) },ctx:&mut ctx};
    let mut fault = Fault {code:0,access_kind:0,address:0,access_address:0};
    let ok = unsafe { larp_seh_call(invoke, (&raw mut c).cast(), &raw mut fault) };
    if ok == 0 {
        FAULTED.store(true,Ordering::Release);
        tracing::error!(%name,code=fault.code,address=fault.address,"VOID phone native bridge: fault caught, disabled for session");
        return Err(format!("Native fault 0x{:08X}: {name}",fault.code));
    }
    tracing::info!(%name,hash=format_args!("0x{:016X}",spec.hash),"VOID phone native bridge: invoked");
    Ok(r.0)
}
fn handle(r: [u64;16]) -> [u64;2] { [r[0],r[1]] }
fn validate_handle(h: [u64;2]) -> Result<[u64;2],String> {
    if h == [0,0] || call("ENTITY::DOES_ENTITY_EXIST",&h)?[0] & 0xff == 0 {
        Err("Target not available".into())
    } else { Ok(h) }
}
fn player() -> Result<[u64;2],String> { validate_handle(handle(call("PLAYER::PLAYER_PED_ID",&[])?)) }
fn vehicle() -> Result<[u64;2],String> {
    let h = player()?;
    validate_handle(handle(call("PED::GET_VEHICLE_PED_IS_USING",&[h[0],h[1],0])?))
}
fn native(name: &str, args: &[NativeArg]) -> Result<String,String> {
    let mut cells = Vec::new();
    for a in args {
        match a {
            NativeArg::Player => cells.extend(player()?),
            NativeArg::Vehicle => cells.extend(vehicle()?),
            NativeArg::Cell(v) => cells.push(*v),
        }
    }
    let result = call(name,&cells)?;
    let ret = native_spec(name).unwrap().sig.split("->").nth(1).unwrap_or("");
    Ok(match ret {
        "b" => format!("{name}: {}",result[0]&0xff != 0),
        "i32" => format!("{name}: {}",result[0] as i32),
        "f32" => format!("{name}: {:.3}",f32::from_bits(result[0] as u32)),
        "v3" => format!("{name}: {:.2}, {:.2}, {:.2}",f32::from_bits(result[0] as u32),f32::from_bits((result[0]>>32) as u32),f32::from_bits(result[1] as u32)),
        _ => format!("{name}: invoked"),
    })
}
pub(super) fn execute(command: &Command) -> Result<String,String> {
    use NativeArg::{Player,Vehicle,Cell};
    match command {
        Command::Native {name,args} => native(name,args),
        Command::GodMode(b) => native("ENTITY::SET_ENTITY_INVINCIBLE",&[Player,Cell(*b as u64)]),
        Command::ClearWanted => native("PLAYER::CLEAR_PLAYER_WANTED_LEVEL",&[Player]),
        Command::SetWanted(n) => native("PLAYER::SET_PLAYER_WANTED_LEVEL",&[Player,Cell(*n as u64)]),
        Command::RepairVehicle => native("VEHICLE::SET_VEHICLE_FIXED",&[Vehicle]),
        Command::CleanVehicle => native("VEHICLE::_RESET_ALL_VEHICLE_DIRT",&[Vehicle]),
        Command::SetWeather(w) => native("MISC::SET_WEATHER_TYPE",&[Cell(weather_hash(w).into()),Cell(1),Cell(1),Cell(0),Cell(0),Cell(0),Cell(0)]),
        Command::Heal => {
            let h = player()?;
            let hp = call("PED::GET_PED_MAX_HEALTH",&h)?[0] as i32;
            if hp<=0 || hp>1_000_000 { return Err("Invalid maximum player health".into()); }
            call("ENTITY::SET_ENTITY_HEALTH",&[h[0],h[1],hp as u64,0,0,0,0])?;
            Ok(format!("Heal invoked: {hp} HP"))
        },
        _ => Err("No verified native implementation for this action".into()),
    }
}
