//! Model-streaming and inventory actions for the standalone VOID trainer.
//! ABI evidence: user-supplied Menyuke 3.1.0 (GPL-3.0-or-later).
//! One active streaming job, with explicit cancellation and completion states.
use super::{read, guarded, valid_ptr, entity, PLAYER_GLOBAL, VEHICLE_GLOBAL};
use larp_core::phone_apps::TrainerAction;
use std::sync::Mutex;
#[derive(Copy,Clone)]
enum Kind { Vehicle, Npc(f32) }
#[derive(Copy,Clone)]
enum Phase { Load{kind:Kind, hash:u64, id:u32, token:u32, remaining:u16}, VehicleCallback{hash:u64, remaining:u16} }
static JOB: Mutex<Option<Phase>>=Mutex::new(None);
pub(super) fn pending()->bool { JOB.lock().unwrap_or_else(|e|e.into_inner()).is_some() }
fn put(job:Phase){ *JOB.lock().unwrap_or_else(|e|e.into_inner())=Some(job); }

#[repr(C,align(16))]
struct Aligned<const N:usize>([u8;N]);
fn u32_at(buf:&mut [u8],off:usize,n:u32){buf[off..off+4].copy_from_slice(&n.to_le_bytes())}
fn f32_at(buf:&mut [u8],off:usize,n:f32){u32_at(buf,off,n.to_bits())}
fn model_info(b:usize,id:u32)->Option<usize>{
    let idx=(id&0x3fffff) as usize;
    if idx==0x3fffff{return None;}
    let bits=read::<usize>(b+0x76d5cc0)?;
    let arr=read::<usize>(b+0x76d5c98)?;
    let stride=read::<u32>(b+0x76d5ca0)? as usize;
    if !(8..=64).contains(&stride) || read::<u8>(bits.checked_add(idx>>3)?)? & (1u8 << (idx&7))==0 {return None;}
    read::<usize>(arr.checked_add(idx.checked_mul(stride)?)?).filter(|p|valid_ptr(*p))
}
unsafe fn resolve(b:usize,hash:u64,kind:u8)->Result<u32,&'static str>{
    let resolve:unsafe extern "win64" fn(u64,*mut u32,u32)=unsafe{core::mem::transmute(b+0x00bf810)};
    let mut id=0x3fffff;
    unsafe{resolve(hash,&mut id,0)};
    if id&0x3fffff==0x3fffff {unsafe{resolve(hash,&mut id,1)};}
    let info=model_info(b,id).ok_or("Model not found")?;
    if read::<u8>(info+0x99).map(|v|v&7)!=Some(kind) {return Err("Model is the wrong entity type");}
    if read::<u64>(info+0x60)!=Some(hash) {return Err("Model hash did not match resolved entry");}
    if kind==1 {
        let lo=read::<[f32;4]>(info+0x30).ok_or("Prop model bounds unavailable")?;
        let hi=read::<[f32;4]>(info+0x40).ok_or("Prop model bounds unavailable")?;
        if !(0..3).all(|i| { let d=hi[i]-lo[i]; d.is_finite() && d>0.02 && d<=18. }) {
            return Err("Unsupported prop size or static world model");
        }
    }
    Ok(id)
}
fn location(p:usize,dist:f32)->Option<[f32;3]> {
    let raw=read::<[u32;4]>(p+0x70)?;
    let f=read::<[f32;3]>(p+0x50)?;
    let l=f[0].hypot(f[1]);
    let x=f32::from_bits(raw[0])+f32::from((raw[3] as u16) as i16)*32.;
    let y=f32::from_bits(raw[1])+f32::from(((raw[3]>>16) as u16) as i16)*32.;
    let z=f32::from_bits(raw[2]);
    if ![x,y,z,l].iter().all(|n|n.is_finite())||x.abs()>20000.||y.abs()>20000.||z.abs()>10000.||!(0.01..=2.).contains(&l){return None;}
    Some([x+dist*f[0]/l,y+dist*f[1]/l,z+0.25])
}
unsafe fn release(b:usize,token:&mut u32){
    if *token&0x3fff!=0{
        let f:unsafe extern "win64" fn(*mut u32)=unsafe{core::mem::transmute(b+0x52d56f0)};
        unsafe{f(token)};
    }
    *token=0;
}
pub(super) unsafe fn start(b:usize,action:TrainerAction,p:usize)->Result<&'static str,&'static str>{
    use TrainerAction::*;
    match action {
        SpawnVehicle(hash)|SpawnNpc{model:hash,..}=>{
            if pending(){return Err("A spawn is already pending; wait for completion");}
            let (kind,ty)=match action{SpawnVehicle(_)=>(Kind::Vehicle,5),SpawnNpc{distance,..}=>(Kind::Npc(distance),6),_=>unreachable!()};
            let id=unsafe{resolve(b,hash,ty)}?;
            let mut token=0;
            let req:unsafe extern "win64" fn(*mut u32,u32)->*mut u32=unsafe{core::mem::transmute(b+0x3b25440)};
            unsafe{req(&mut token,id)};
            if token&0x3fff==0 {return Err("Model streaming request rejected");}
            put(Phase::Load{kind,hash,id,token,remaining:240});
            Ok("Model streaming requested")
        },
        SpawnProp{model,distance,dynamic}=>{
            let id=unsafe{resolve(b,model,1)}?;
            let pos=location(p,distance).ok_or("Player position unavailable")?;
            let mut params=Aligned([0;0x100]);
            let init:unsafe extern "win64" fn(*mut Aligned<0x100>,u64,u32)->*mut u8=unsafe{core::mem::transmute(b+0x086e840)};
            unsafe{init(&mut params,model,5)};
            params.0[..0x30].fill(0);
            for i in [0,0x14,0x28]{f32_at(&mut params.0,i,1.);}
            for (i,n) in pos.into_iter().enumerate(){f32_at(&mut params.0,0x30+i*4,n);}
            f32_at(&mut params.0,0x3c,0.);
            params.0[0x40]=2;u32_at(&mut params.0,0x4c,id);u32_at(&mut params.0,0x6c,0);
            params.0[0x91]|=1;params.0[0x92]=(params.0[0x92]&0xf6)|u8::from(dynamic);
            let a=Aligned([0;32]);let c=Aligned([0;32]);let d=Aligned([0;32]);let e=Aligned([0;32]);
            let f:unsafe extern "win64" fn(*mut Aligned<0x100>,*const Aligned<32>,*const Aligned<32>,*const Aligned<32>,*const Aligned<32>)->i32=unsafe{core::mem::transmute(b+0x1276fa0)};
            let req=unsafe{f(&mut params,&a,&c,&d,&e)};
            if req == -1 {Err("Prop creation rejected")}else{Ok("Prop creation request accepted (asynchronous)")}
        }
        GiveItem{hash,quantity}=>unsafe{grant_item(b,p,hash,quantity)},
        GiveWeapon{hash,ammo,equip}=>unsafe{grant_weapon(b,p,hash,ammo,equip)},
        GiveAmmo{hash,quantity}=>unsafe{grant_ammo(b,p,hash,quantity)},
        _=>Err("Not a spawn or inventory command")
    }
}
unsafe fn inventory(b:usize,p:usize)->Result<usize,&'static str>{
    let id=read::<u32>(p+0x9c).ok_or("Player entity ID unavailable")?;
    for offset in [0x50ab0d0,0x04dd470]{
        let f:unsafe extern "win64" fn(u32)->usize=unsafe{core::mem::transmute(b+offset)};
        let inv=unsafe{f(id)};if valid_ptr(inv){return Ok(inv);}
    }
    Err("Story inventory unavailable")
}
fn accepted(b:usize,tx:u32)->bool{tx!=0 && read::<u32>(b+0x0ab3cd80).is_some_and(|invalid|tx!=invalid)}
unsafe fn grant_item(b:usize,p:usize,hash:u32,qty:u32)->Result<&'static str,&'static str>{
    let inv=unsafe{inventory(b,p)}?;
    let flags=[0u8;16];let mut tx=0;
    let f:unsafe extern "win64" fn(usize,*mut u32,u32,i64,u32,*const u8)=unsafe{core::mem::transmute(b+0x2ec47e0)};
    unsafe{f(inv,&mut tx,hash,qty.into(),0x066532dd,flags.as_ptr())};
    if accepted(b,tx){Ok("Inventory item transaction accepted")}else{Err("Inventory item rejected")}
}
unsafe fn add_ammo(b:usize,inv:usize,hash:u32,qty:u32)->bool{
    let mut tx=0;
    let f:unsafe extern "win64" fn(usize,*mut u32,u32,i64,u32)=unsafe{core::mem::transmute(b+0x2ee4ff0)};
    unsafe{f(inv+0x190,&mut tx,hash,qty.into(),0x066532dd)};
    accepted(b,tx)
}
unsafe fn grant_ammo(b:usize,p:usize,hash:u32,qty:u32)->Result<&'static str,&'static str>{
    let inv=unsafe{inventory(b,p)}?;
    if unsafe{add_ammo(b,inv,hash,qty)}{Ok("Ammunition transaction accepted")}else{Err("Ammunition rejected")}
}
/// Whether the character has weapon `hash` at `place`: 1 is on them (the weapon wheel), 2 is put away
/// (owned, but not carried). The title's own look-up; its add asks it with the same two.
unsafe fn has_weapon(b:usize,inv:usize,hash:u32,place:u32)->bool{
    let find:unsafe extern "win64" fn(usize,*const u32,*const u32,*const u32)->usize=unsafe{core::mem::transmute(b+0x1aeeb20)};
    let any=u32::MAX;
    valid_ptr(unsafe{find(inv+0x190,&hash,&any,&place)})
}
unsafe fn grant_weapon(b:usize,p:usize,hash:u32,ammo:u32,equip:bool)->Result<&'static str,&'static str>{
    let inv=unsafe{inventory(b,p)}?;
    let carried=unsafe{has_weapon(b,inv,hash,1)};
    let stored=unsafe{has_weapon(b,inv,hash,2)};
    // One on the wheel already takes only the ammo: some kinds have a second place, and would be there twice.
    if !carried {
        let mut desc=Aligned([0;0x90]);let cb=Aligned([0;0x110]);
        // +0x6c, the inventory it goes to, stays 0: then it goes on the wheel. With the character's own
        // inventory there the title puts it away instead, and refuses one that is put away already.
        u32_at(&mut desc.0,0x28,1);u32_at(&mut desc.0,0x2c,1);u32_at(&mut desc.0,0x64,hash);
        u32_at(&mut desc.0,0x70,0xbc9403c8);
        u32_at(&mut desc.0,0x78,0xa1212100);u32_at(&mut desc.0,0x7c,2);
        let mut tx=0;
        let add:unsafe extern "win64" fn(usize,*mut u32,*const Aligned<0x90>,*const Aligned<0x110>)=unsafe{core::mem::transmute(b+0x2ee4c60)};
        unsafe{add(inv+0x190,&mut tx,&desc,&cb)};
        if !accepted(b,tx){return Err("The game refused the weapon: the wheel may have no room for it");}
    }
    let ammo_ok=unsafe{add_ammo(b,inv,hash,ammo)};
    // A weapon that was put away only goes on the wheel, not in the hand.
    if equip && (carried || !stored) {
        let has:unsafe extern "win64" fn(usize,u32)->usize=unsafe{core::mem::transmute(b+0x1aeea60)};
        // Transaction can be asynchronous: only equip if engine reports ownership.
        if valid_ptr(unsafe{has(p,hash)}) {let f:unsafe extern "win64" fn(usize,u32,u8,i32,u8,u8,u32)=unsafe{core::mem::transmute(b+0x4aa2e50)};unsafe{f(p,hash,1,0,1,0,0)};}
    }
    Ok(match (carried,ammo_ok) {
        (true,true)=>"Already on your weapon wheel; ammo added",
        (true,false)=>"Already on your weapon wheel; its ammo is full",
        (false,true)=>"Weapon and ammo are on your weapon wheel",
        (false,false)=>"Weapon is on your weapon wheel; no ammo added",
    })
}

unsafe fn create_npc(b:usize,p:usize,id:u32,dist:f32)->Result<&'static str,&'static str>{
    let pos=location(p,dist).ok_or("Player position unavailable")?;
    let forward=read::<[f32;3]>(p+0x50).ok_or("Player direction unavailable")?;
    let len=forward[0].hypot(forward[1]);if !len.is_finite()||len<0.01{return Err("Invalid player direction");}
    let (x,y)=(forward[0]/len,forward[1]/len);
    #[repr(C,align(16))]struct Matrix([f32;16]);
    let mat=Matrix([y,-x,0.,0.,x,y,0.,0.,0.,0.,1.,0.,pos[0],pos[1],pos[2],0.]);
    let mut params=Aligned([0;0x180]);
    let ctor:unsafe extern "win64" fn(*mut Aligned<0x180>,*const u32,*const Matrix)->*mut u8=unsafe{core::mem::transmute(b+0x09ac2e0)};
    unsafe{ctor(&mut params,&id,&mat)};
    params.0[0..2].copy_from_slice(&1u16.to_le_bytes());u32_at(&mut params.0,4,7);
    params.0[8..10].copy_from_slice(&6u16.to_le_bytes());params.0[0x60]=0;params.0[0x64]=1;params.0[0x69]=1;
    let create:unsafe extern "win64" fn(*mut Aligned<0x180>)->usize=unsafe{core::mem::transmute(b+0x3b6a750)};
    let ped=unsafe{create(&mut params)};if !valid_ptr(ped){return Err("NPC creation rejected");}
    let variation:unsafe extern "win64" fn(usize,u32,u32)=unsafe{core::mem::transmute(b+0x128ac60)};
    unsafe{variation(ped,0,0)};
    let add:unsafe extern "win64" fn(usize,u32,u32,u32,usize,u8)=unsafe{core::mem::transmute(b+0x0cb5900)};
    unsafe{add(ped,0,0,0,0,0)};
    // MetaPed appearance stream for human NPCs.
    if let Some(eid)=read::<u32>(ped+0x9c){
        let get:unsafe extern "win64" fn(u32)->usize=unsafe{core::mem::transmute(b+0x50a16e0)};
        if valid_ptr(unsafe{get(eid)}) {
            let mut outfit=[0u32;3];
            let pick:unsafe extern "win64" fn(*mut [u32;3],u32,*const u8)->*mut [u32;3]=unsafe{core::mem::transmute(b+0x075f0e0)};
            unsafe{pick(&mut outfit,id,core::ptr::null())};
            if outfit[0]!=0 {let mut token=[0u32;4];let filter=Aligned([0;32]);
                let apply:unsafe extern "win64" fn(*mut [u32;4],usize,u8,*const [u32;3],u8,*const Aligned<32>)=unsafe{core::mem::transmute(b+0x2797ae0)};
                unsafe{apply(&mut token,ped,2,&outfit,0,&filter)};
            }
        }
    }
    let alpha:unsafe extern "win64" fn(usize)=unsafe{core::mem::transmute(b+0x3c28c50)};
    unsafe{alpha(ped)};
    Ok("NPC created; appearance streaming may continue")
}
struct Tick { b:usize, job:Phase, status:Option<&'static str> }
unsafe extern "C-unwind" fn step(raw:*mut core::ffi::c_void){
    let r=unsafe{&mut*raw.cast::<Tick>()};let b=r.b;
    match r.job {
        Phase::Load{kind,hash,id,mut token,remaining}=>{
            let Some(p)=entity(b,PLAYER_GLOBAL) else{unsafe{release(b,&mut token)};r.status=Some("Spawn cancelled: player unavailable");return;};
            let ready:unsafe extern "win64" fn(*const u32)->u8=unsafe{core::mem::transmute(b+0x3b254c0)};
            if unsafe{ready(&token)}==0 {
                if remaining<=1{unsafe{release(b,&mut token)};r.status=Some("Model streaming timed out");}
                else{put(Phase::Load{kind,hash,id,token,remaining:remaining-1});}
                return;
            }
            match kind{
                Kind::Npc(dist)=>{let result=unsafe{create_npc(b,p,id,dist)};unsafe{release(b,&mut token)};r.status=Some(result.unwrap_or_else(|e|e));}
                Kind::Vehicle=>{
                    // Never replace a vehicle the local player is occupying.
                    if entity(b,VEHICLE_GLOBAL).is_some(){unsafe{release(b,&mut token)};r.status=Some("Exit your vehicle before spawning another");return;}
                    let slot=b+0x6a93230;
                    let Some(prev)=read::<u32>(slot) else{unsafe{release(b,&mut token)};r.status=Some("Vehicle spawn slot unavailable");return;};
                    // Retain previous cheat vehicle instead of deleting it.
                    unsafe{(slot as *mut u32).write_volatile(prev|0x1ffff)};
                    let spawn:unsafe extern "win64" fn(u64)=unsafe{core::mem::transmute(b+0x3011d30)};
                    unsafe{spawn(hash);release(b,&mut token)};
                    put(Phase::VehicleCallback{hash,remaining:180});
                }
            }
        }
        Phase::VehicleCallback{hash,remaining}=>{
            if let Some(h)=read::<u32>(b+0x6a93230).filter(|h|h&0x1ffff!=0x1ffff){
                let lookup:unsafe extern "win64" fn(u32)->usize=unsafe{core::mem::transmute(b+0x4dd0bd0)};
                let v=unsafe{lookup(h)};
                if let Some(mi)=read::<usize>(v+0x20){
                    if read::<u64>(mi+0x60)==Some(hash){r.status=Some("Vehicle spawn confirmed");return;}
                }
            }
            if remaining<=1{r.status=Some("Vehicle spawn not confirmed before timeout");}
            else{put(Phase::VehicleCallback{hash,remaining:remaining-1});}
        }
    }
}
pub(super) fn tick(b:usize)->Option<Result<String,String>>{
    let job=JOB.lock().unwrap_or_else(|e|e.into_inner()).take()?;
    let mut ctx=Tick{b,job,status:None};
    if !guarded(step,(&raw mut ctx).cast()) {return Some(Err("Spawn fault: trainer disabled until restart".into()));}
    ctx.status.map(|s|Ok(s.into()))
}
