//! VOID standalone trainer action backend. Game RVAs and ABI evidence:
//! Menyuke 3.1.0 (GPL-3.0-or-later), supplied config and hook source.
//! Executes only from the existing in-game update hook; no plugin dependency.
use crate::phone::apps::TrainerAction;
use std::sync::atomic::{AtomicBool, Ordering};
use super::native_calls::{read, guarded};
#[path = "spawn.rs"]
mod spawn;
#[path = "motion.rs"]
mod motion;
#[path = "wardrobe.rs"]
mod wardrobe;

static FAILED: AtomicBool = AtomicBool::new(false);
const IMAGE_SIZE: usize = 184995840;
const PLAYER_GLOBAL: usize = 0x0ab56e38;
const VEHICLE_GLOBAL: usize = 0x0ab760c8;

// Additional title fingerprint beyond the exact SHA-256 gate in super::verify.
fn compatible(base: usize) -> bool {
    let Some(insn) = read::<[u8;5]>(base + 0x0b0c9bd) else { return false; };
    insn[0] == 0xe8 && (0x0b0c9bdusize + 5).wrapping_add_signed(
        i32::from_le_bytes([insn[1],insn[2],insn[3],insn[4]]) as isize) == 0x2370f50
}
fn entity(base: usize, slot: usize) -> Option<usize> {
    let ptr = read::<usize>(base + slot)?;
    let table = read::<usize>(ptr)?;
    let first = read::<usize>(table)?;
    if table < base || table >= base + IMAGE_SIZE || first < base || first >= base + IMAGE_SIZE { return None; }
    Some(ptr)
}
fn valid_ptr(p: usize) -> bool { super::is_valid_ptr(p) && read::<u8>(p).is_some() }

#[repr(C, align(16))]
struct Vec4([f32; 4]);
#[repr(C)]
struct Request { base: usize, action: TrainerAction, result: Result<&'static str, &'static str> }

unsafe extern "C-unwind" fn call_action(raw: *mut core::ffi::c_void) {
    let r = unsafe { &mut *raw.cast::<Request>() };
    r.result = unsafe { execute_inner(r.base, r.action) };
}

// Each branch uses the title-build-specific function prototype, never user-provided
// pointers or addresses. A fault disables this entire backend until restart.
unsafe fn execute_inner(b: usize, action: TrainerAction) -> Result<&'static str, &'static str> {
    use TrainerAction::*;
    let player = || entity(b, PLAYER_GLOBAL).ok_or("Player unavailable");
    let vehicle = || entity(b, VEHICLE_GLOBAL).ok_or("Enter a vehicle first");
    match action {
        NoclipToggle(speed) => unsafe { motion::toggle(b,speed) },
        NoclipOff => unsafe { motion::disable(b) },
        WaypointTeleport => unsafe { motion::waypoint(b) },
        RemovePlayerOuterwear => unsafe { wardrobe::player(b,player()?) },
        RemovePlayerAllClothing => unsafe { wardrobe::player_all(b,player()?) },
        RemoveNearbyOuterwear(radius) => unsafe { wardrobe::nearby(b,player()?,radius) },
        RemoveNearbyAllClothing(radius) => unsafe { wardrobe::nearby_all(b,player()?,radius) },
        // (`execute` hands these to `crate::trainer`.)
        Feature{..} | Loadout(_) => Err("Not one of this backend's actions"),
        SpawnVehicle(_) | SpawnNpc{..} | SpawnProp{..} | GiveItem{..} | GiveWeapon{..} | GiveAmmo{..} =>
            unsafe { spawn::start(b,action,player()?) },
        WorldGravity(scale) => {
            let _: usize = player()?;
            let f: unsafe extern "win64" fn(f32) = unsafe { core::mem::transmute(b+0x1ca5040) };
            unsafe { f(scale) };
            Ok("World gravity updated")
        }
        PlayerAlpha(alpha) | VehicleAlpha(alpha) => {
            let target = if matches!(action, PlayerAlpha(_)) { player()? } else { vehicle()? };
            if alpha >= 250 {
                let reset: unsafe extern "win64" fn(usize) = unsafe { core::mem::transmute(b+0x3c28c50) };
                unsafe { reset(target) };
            } else {
                let set: unsafe extern "win64" fn(usize,u32,u8) = unsafe { core::mem::transmute(b+0x3c27ec0) };
                unsafe { set(target, alpha.into(), 0) };
            }
            Ok("Entity opacity updated")
        }
        VehicleStop => {
            let v = vehicle()?;
            let physics = read::<usize>(v+0x38).filter(|p| valid_ptr(*p)).ok_or("Vehicle physics unavailable")?;
            let eid = read::<u32>(v+0x9c).ok_or("Vehicle ID unavailable")?;
            let vec = Vec4([0.,0.,-0.3,0.]);
            let f: unsafe extern "win64" fn(usize,u32,*const Vec4,u8) = unsafe { core::mem::transmute(b+0x028b690) };
            unsafe { f(physics,eid,&vec,1) };
            Ok("Vehicle stopped")
        }
        VehicleGravity(scale) => {
            let eid = read::<u32>(vehicle()?+0x9c).ok_or("Vehicle ID unavailable")?;
            let lookup: unsafe extern "win64" fn(u32)->usize = unsafe { core::mem::transmute(b+0x4db7a10) };
            let comp = unsafe { lookup(eid) };
            if !valid_ptr(comp) { return Err("Vehicle engine unavailable"); }
            let f: unsafe extern "win64" fn(usize,f32) = unsafe { core::mem::transmute(b+0x11d9480) };
            unsafe { f(comp,scale) };
            Ok("Vehicle gravity updated")
        }
        VehicleRefuel => {
            let eid = read::<u32>(vehicle()?+0x9c).ok_or("Vehicle ID unavailable")?;
            let lookup: unsafe extern "win64" fn(u32)->usize = unsafe { core::mem::transmute(b+0x50572a0) };
            let comp = unsafe { lookup(eid) };
            if !valid_ptr(comp) { return Err("Fuel system unavailable"); }
            let n = read::<u32>(comp+0xc4).filter(|n| (1..=16).contains(n)).ok_or("Invalid fuel tank count")?;
            let tanks = read::<usize>(comp+0xc8).filter(|p| valid_ptr(*p)).ok_or("Fuel tanks unavailable")?;
            for i in 0..n as usize {
                let max = read::<f32>(tanks + i*0x14 + 8).ok_or("Fuel capacity unavailable")?;
                if !max.is_finite() || max <= 0. { return Err("Invalid fuel capacity"); }
            }
            let fill: unsafe extern "win64" fn(u32,usize,f32) = unsafe { core::mem::transmute(b+0x3d31940) };
            unsafe { fill(n,tanks,1.) };
            Ok("Vehicle fuel replenished")
        }
        SetWaypoint([x,y,z]) => {
            let _ = player()?;
            let pos=Vec4([x,y,z,0.]); let other=Vec4([0.;4]);
            let f: unsafe extern "win64" fn(*const Vec4,*const Vec4,f32,u8,u32,u32) = unsafe { core::mem::transmute(b+0x2761060) };
            unsafe { f(&pos,&other,60.,0,1,2) };
            Ok("Map waypoint set")
        }
        ClearWaypoint => {
            let _ = player()?;
            let f: unsafe extern "win64" fn(u32) = unsafe { core::mem::transmute(b+0x2761170) };
            unsafe { f(2) };
            Ok("Map waypoint cleared")
        }
        ClockRate(ms) => {
            let _ = player()?;
            let slot = b+0x7f028e4;
            let old=read::<u32>(slot).ok_or("Clock timing unavailable")?;
            if old == 0 || old > 600000 { return Err("Unexpected clock timing"); }
            let f: unsafe extern "win64" fn(u32) = unsafe { core::mem::transmute(b+0x30138d0) };
            unsafe { f(ms) };
            Ok("Clock rate updated")
        }
    }
}
pub(super) fn execute(action: TrainerAction) -> Result<String,String> {
    // The trainer's own options run on the script thread, by the title's script functions.
    if let TrainerAction::Feature{..} | TrainerAction::Loadout(_) = action { return crate::trainer::from_phone(action); }
    if FAILED.load(Ordering::Acquire) { return Err("Trainer disabled after a fault; restart VOID".into()); }
    let b = super::base();
    if b == 0 || !compatible(b) { return Err("Trainer unavailable: title callsite verification failed".into()); }
    let mut req = Request { base:b, action, result:Err("Trainer call incomplete") };
    if !guarded(call_action, (&raw mut req).cast()) {
        FAILED.store(true, Ordering::Release);
        return Err("Trainer fault caught; disabled for this session".into());
    }
    req.result.map(str::to_owned).map_err(str::to_owned)
}

/// Advance exactly one model-streaming job on each title update; the interpreter
/// never owns the pending job. Do not run after any guarded fault.
pub(super) fn tick() {
    if FAILED.load(Ordering::Acquire) || (!spawn::pending() && !motion::pending()) { return; }
    let b=super::base();
    if b==0 || !compatible(b) { return; }
    if motion::pending() {
        if let Err(msg)=motion::tick(b) {
            tracing::warn!(%msg,"VOID motion tick error");
            // Attempt guarded collision restoration on a normal validation failure;
            // do not call the title again after an access violation.
            if msg=="Motion native fault" { FAILED.store(true,Ordering::Release); }
            else { let _=execute(TrainerAction::NoclipOff); }
            crate::phone::apps::set_status(msg.to_owned());
            if FAILED.load(Ordering::Acquire){return}
        }
    }
    if let Some(result)=spawn::tick(b) {
        match result {
            Ok(msg)=>{ tracing::info!(%msg,"VOID spawn completion"); crate::phone::apps::set_status(msg); },
            Err(msg)=>{ FAILED.store(true,Ordering::Release);
                tracing::warn!(%msg,"VOID spawn backend disabled"); crate::phone::apps::set_status(msg); }
        }
    }
}
