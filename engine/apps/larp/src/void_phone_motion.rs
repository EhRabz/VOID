//! Native locomotion/waypoint actions. Title ABI/RVA evidence from supplied
//! Menyuke 3.1.0 (GPL-3.0-or-later); no external plugin or hook.
//! All title calls occur inside VOID's guarded in-game update callback.
use super::{read, entity, valid_ptr, guarded, Vec4, IMAGE_SIZE, PLAYER_GLOBAL, VEHICLE_GLOBAL};
use std::{sync::Mutex, time::Instant};
#[path = "void_phone_waypoint.rs"]
mod waypoint_reader;
use windows_sys::Win32::{
    UI::{Input::KeyboardAndMouse::GetAsyncKeyState, WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId}},
    System::Threading::GetCurrentProcessId,
};

#[derive(Clone,Copy,PartialEq,Eq)]
struct Target { ptr:usize, id:u32, ty:u8 }
fn identified(b:usize,p:usize)->Option<Target>{
    if !valid_ptr(p){return None}
    let vt=read::<usize>(p)?;
    let first=read::<usize>(vt)?;
    if !(b..b+IMAGE_SIZE).contains(&vt)||!(b..b+IMAGE_SIZE).contains(&first){return None}
    let ty=read::<u8>(p+0x30)?;
    let id=read::<u32>(p+0x9c)?;
    if ![2,3].contains(&ty)||id==0{return None}
    Some(Target{ptr:p,id,ty})
}
fn target(b:usize)->Option<Target>{
    let p=entity(b,PLAYER_GLOBAL).and_then(|p|identified(b,p)).filter(|p|p.ty==3)?;
    Some(entity(b,VEHICLE_GLOBAL).and_then(|v|identified(b,v)).filter(|v|v.ty==2).unwrap_or(p))
}
fn alive(b:usize,t:Target)->bool { identified(b,t.ptr)==Some(t) }
fn unpack(raw:[u32;4])->[f32;3]{
    [f32::from_bits(raw[0])+((raw[3] as u16) as i16) as f32*32.,
     f32::from_bits(raw[1])+(((raw[3]>>16) as u16) as i16) as f32*32.,f32::from_bits(raw[2])]
}
fn pack(v:[f32;3])->[u32;4]{
    let x=(v[0]/32.).floor() as i16;let y=(v[1]/32.).floor() as i16;
    [(v[0]-x as f32*32.).to_bits(),(v[1]-y as f32*32.).to_bits(),v[2].to_bits(),
     x as u16 as u32|((y as u16 as u32)<<16)]
}
fn valid_pos(p:[f32;3])->bool { p.iter().all(|x|x.is_finite()&&x.abs()<20000.) }
fn pos(t:Target)->Option<[f32;3]>{let p=unpack(read(t.ptr+0x70)?);valid_pos(p).then_some(p)}
fn basis(p:usize)->Option<[f32;4]>{
    let v=read::<[f32;4]>(p)?;
    let mag=(v[0]*v[0]+v[1]*v[1]+v[2]*v[2]).sqrt();
    if !(0.5..=1.5).contains(&mag){return None}
    Some([v[0]/mag,v[1]/mag,v[2]/mag,0.])
}
#[repr(C,align(16))]
struct Mat { right:[f32;4], forward:[f32;4], up:[f32;4], pos:[u32;4] }
unsafe fn velocity(b:usize,t:Target)->Result<(), &'static str>{
    let physics=read::<usize>(t.ptr+0x38).filter(|p|valid_ptr(*p)).ok_or("Physics unavailable")?;
    let f:unsafe extern "win64" fn(usize,u32,*const Vec4,u8)=unsafe{core::mem::transmute(b+0x028b690)};
    unsafe{f(physics,t.id,&Vec4([0.;4]),1)};Ok(())
}
unsafe fn collision(b:usize,t:Target,on:bool)->Result<(), &'static str>{
    if !alive(b,t){return Err("Entity changed")}
    let f:unsafe extern "win64" fn(usize,u8,u8,u8)=unsafe{core::mem::transmute(b+0x020833e0)};
    unsafe{f(t.ptr,on as u8,1,1)};Ok(())
}
// Native freeze/unfreeze suspends simulation gravity for this entity without
// changing world gravity. Manual SetMatrix/Teleport continues to move it.
unsafe fn freeze_physics(b:usize,t:Target,freeze:bool)->Result<(), &'static str>{
    if !alive(b,t){return Err("Entity changed")}
    let rva=if freeze{0x2ff4790}else{0x2ff4850};
    let f:unsafe extern "win64" fn(usize)=unsafe{core::mem::transmute(b+rva)};
    unsafe{f(t.ptr)};
    Ok(())
}
unsafe fn move_to(b:usize,t:Target,p:[f32;3])->Result<(), &'static str>{
    if !valid_pos(p)||!alive(b,t){return Err("Invalid teleport target")}
    read::<usize>(t.ptr+0x38).filter(|p|valid_ptr(*p)).ok_or("Physics unavailable")?;
    if t.ty==3{
        let f:unsafe extern "win64" fn(usize,*const Vec4,f32,u8,u8,u8,u8)=unsafe{core::mem::transmute(b+0x1caad90)};
        unsafe{f(t.ptr,&Vec4([p[0],p[1],p[2],0.]),0.,0,1,1,1)};
    }else{
        let old=pos(t).ok_or("Vehicle position unavailable")?;
        let warp=(0..3).map(|i|(p[i]-old[i]).powi(2)).sum::<f32>()>144.;
        let m=Mat{right:basis(t.ptr+0x40).ok_or("Vehicle basis unavailable")?,forward:basis(t.ptr+0x50).ok_or("Vehicle basis unavailable")?,up:basis(t.ptr+0x60).ok_or("Vehicle basis unavailable")?,pos:pack(p)};
        let vt=read::<usize>(t.ptr).ok_or("Vehicle vtable unavailable")?;
        let address=read::<usize>(vt+0x170).filter(|a|(b..b+IMAGE_SIZE).contains(a)).ok_or("Vehicle SetMatrix unavailable")?;
        let f:unsafe extern "win64" fn(usize,*const Mat,u8,u8,u8)=unsafe{core::mem::transmute(address)};
        unsafe{f(t.ptr,&m,1,1,warp as u8)};
        let lookup:unsafe extern "win64" fn(u32)->usize=unsafe{core::mem::transmute(b+0x50bb780)};
        let comp=unsafe{lookup(t.id)};
        if valid_ptr(comp){
            let commit:unsafe extern "win64" fn(usize)=unsafe{core::mem::transmute(b+0x2080950)};
            unsafe{commit(comp)};
        }
    }
    unsafe{velocity(b,t)}
}
#[derive(Clone,Copy)]
struct Flight{target:Target,speed:f32,last:Instant,anchor:[f32;3]}
#[derive(Clone,Copy)]
struct Settle{target:Target,pos:[f32;3],until:Instant,last_height_check:Instant,local_sampled:bool}
static FLIGHT:Mutex<Option<Flight>>=Mutex::new(None);
static SETTLE:Mutex<Option<Settle>>=Mutex::new(None);
fn flight()->Option<Flight>{*FLIGHT.lock().unwrap_or_else(|e|e.into_inner())}
fn set_flight(v:Option<Flight>){*FLIGHT.lock().unwrap_or_else(|e|e.into_inner())=v;}
fn settle()->Option<Settle>{*SETTLE.lock().unwrap_or_else(|e|e.into_inner())}
fn set_settle(v:Option<Settle>){*SETTLE.lock().unwrap_or_else(|e|e.into_inner())=v;}
pub(super) fn pending()->bool{flight().is_some()||settle().is_some()}
unsafe fn stop(b:usize)->Result<(), &'static str>{
    if let Some(old)=flight(){
        if alive(b,old.target){unsafe{collision(b,old.target,true)?;freeze_physics(b,old.target,false)?;}}
        set_flight(None);
    }
    Ok(())
}
pub(super) unsafe fn toggle(b:usize,speed:f32)->Result<&'static str,&'static str>{
    if flight().is_some(){unsafe{stop(b)?};return Ok("Noclip off; physics and collision restored")}
    let t=target(b).ok_or("Player unavailable")?;
    let anchor=pos(t).ok_or("Position unavailable")?;
    set_settle(None);
    // Freeze before disabling collisions, otherwise gravity can pull the
    // character through terrain during the first simulation update.
    unsafe{velocity(b,t)?;freeze_physics(b,t,true)?;collision(b,t,false)?;}
    set_flight(Some(Flight{target:t,speed,last:Instant::now(),anchor}));
    Ok("Noclip on — close phone; WASD, Space/Ctrl, Shift boost")
}
pub(super) unsafe fn disable(b:usize)->Result<&'static str,&'static str>{unsafe{stop(b)?};Ok("Noclip off")}
// Height-map values can be temporarily unavailable during cross-map streaming.
unsafe fn terrain_height(b:usize,p:[f32;3])->Option<f32>{
    let height:unsafe extern "win64" fn(f32,f32)->f32=unsafe{core::mem::transmute(b+0x4f46f90)};
    let h=unsafe{height(p[0],p[1])};
    (h.is_finite()&&(-30.0..=1500.0).contains(&h)).then_some(h)
}
// Menyuke uses nearby streamed ped/vehicle/object positions to refine the
// height map. Scan only on demand and at most once during settling.
fn local_ground(b:usize,p:[f32;3],reference:f32,skip:Target)->Option<f32>{
    let mut best:Option<(f32,f32)>=None;
    let local_player=entity(b,PLAYER_GLOBAL);
    for rva in [0xabb6918,0xabbe8c8,0xabbe2e8] {
        let Some(pool)=read::<usize>(b+rva).filter(|p|valid_ptr(*p)) else{continue};
        let (Some(storage),Some(stride),Some(count),Some(flags),Some(mask))=(
            read::<usize>(pool).filter(|p|valid_ptr(*p)),
            read::<u32>(pool+8).filter(|n|(128..=32768).contains(n)),
            read::<u32>(pool+12).filter(|n|(1..=32768).contains(n)),
            read::<usize>(pool+0x28).filter(|p|valid_ptr(*p)),
            read::<u32>(pool+0x30)
        )else{continue};
        for i in 0..count as usize{
            let Some(flag)=read::<u32>(flags+i*4) else{break};
            if if mask==0{flag==0}else{flag&mask!=mask}{continue}
            let Some(ent)=storage.checked_add(i*stride as usize) else{break};
            if ent==skip.ptr||Some(ent)==local_player{continue}
            let Some(raw)=read::<[u32;4]>(ent+0x70) else{continue};
            let v=unpack(raw);
            if !valid_pos(v)||!(-50.0..=1500.0).contains(&v[2])||(v[2]-reference).abs()>250.{continue}
            let d=(v[0]-p[0]).hypot(v[1]-p[1]);
            if d<120.&&best.is_none_or(|(old,_)|d<old){
                let Some(vt)=read::<usize>(ent) else{continue};
                if !(b..b+IMAGE_SIZE).contains(&vt){continue}
                best=Some((d,v[2]+1.2));
            }
        }
    }
    best.map(|(_,z)|z)
}
fn landing_z(p:[f32;3],floor:Option<f32>,local:Option<f32>,fallback:f32)->f32{
    if (2.0..=800.0).contains(&p[2])&&floor.is_none_or(|z|p[2]>=z-2.){
        return p[2]+1.2
    }
    match (floor,local){
        (Some(h),Some(l)) if l>=h-3.5=>l.max(1.5),
        (Some(h),_)=>h.max(1.5)+2.2,
        (None,Some(l))=>l.max(1.5),
        (None,None)=>fallback.clamp(15.,90.),
    }
}
pub(super) unsafe fn waypoint(b:usize)->Result<&'static str,&'static str>{
    let t=target(b).ok_or("Player unavailable")?;
    let old=pos(t).ok_or("Player position unavailable")?;
    let wp=waypoint_reader::active(b,old).ok_or("Set a map waypoint or add a marker first")?;
    let mut p=wp.pos;
    let floor=unsafe{terrain_height(b,p)};
    let local=if floor.is_none(){local_ground(b,p,old[2],t)}else{None};
    p[2]=landing_z(p,floor,local,old[2]+2.);
    tracing::info!(source=wp.source,?p,?floor,"VOID waypoint resolved");
    set_settle(None);
    unsafe{stop(b)?;move_to(b,t,p)?;}
    let now=Instant::now();
    // Recheck at the destination as collision and high-resolution terrain stream in.
    set_settle(Some(Settle{target:t,pos:p,until:now+std::time::Duration::from_millis(1800),last_height_check:now,local_sampled:false}));
    Ok("Waypoint teleport requested")
}
fn key(v:i32)->f32{if unsafe{GetAsyncKeyState(v)}<0{1.}else{0.}}
fn focused()->bool{
    let mut pid=0u32;
    unsafe{GetWindowThreadProcessId(GetForegroundWindow(),&mut pid);pid!=0&&pid==GetCurrentProcessId()}
}
fn flight_step(anchor:[f32;3],forward:[f32;4],right:[f32;4],input:[f32;3],distance:f32)->[f32;3]{
    let [a,r,z]=input;
    let length=(a*a+r*r+z*z).sqrt().max(1.);
    std::array::from_fn(|i|anchor[i]+(forward[i]*a+right[i]*r+if i==2{z}else{0.})*distance/length)
}
unsafe fn tick_inner(b:usize)->Result<(), &'static str>{
    if let Some(mut f)=flight(){
        if target(b)!=Some(f.target){
            unsafe{stop(b)?};return Ok(())
        }
        let now=Instant::now();let dt=now.duration_since(f.last).as_secs_f32().min(0.075);f.last=now;
        let live=pos(f.target).ok_or("Noclip position unavailable")?;
        let mut next=f.anchor;
        let can_move=focused()&&!larp_core::phone_apps::menu_open()&&!larp_hle::mapmouse::is_map_active();
        if can_move {
            let a=key(0x57)-key(0x53);let r=key(0x44)-key(0x41);let z=key(0x20)-key(0x11);
            let factor=f.speed*dt*if key(0x10)>0.{4.}else{1.};
            if a!=0.||r!=0.||z!=0.{
                // Vertical movement does not depend on the camera matrix.
                let forward=basis(b+0xa02cf40+0x10).or_else(||basis(f.target.ptr+0x50)).unwrap_or([0.,1.,0.,0.]);
                let right=basis(b+0xa02cf40).or_else(||basis(f.target.ptr+0x40)).unwrap_or([1.,0.,0.,0.]);
                next=flight_step(f.anchor,forward,right,[a,r,z],factor);
            }
        }
        if !valid_pos(next){next=f.anchor;}
        // The anchor is authoritative. Never integrate from a live position
        // that gravity, an animation, or a collision-free physics step moved.
        let moved=next!=f.anchor;
        let drift=(0..3).map(|i|(live[i]-next[i]).powi(2)).sum::<f32>();
        if moved||drift>0.0025{
            unsafe{move_to(b,f.target,next)?;collision(b,f.target,false)?;freeze_physics(b,f.target,true)?;}
            f.anchor=next;
        }else{
            unsafe{velocity(b,f.target)?;}
        }
        set_flight(Some(f));
    }
    if let Some(mut s)=settle(){
        let now=Instant::now();
        if target(b)!=Some(s.target){set_settle(None);}
        else if let Some(p)=pos(s.target){
            let d=(p[0]-s.pos[0]).hypot(p[1]-s.pos[1]);
            if now>=s.until{
                set_settle(None);
                if d<=30. {
                    larp_core::phone_apps::set_status("Teleported to map waypoint".into());
                } else {
                    tracing::warn!(distance=d,"VOID waypoint teleport did not reach destination");
                    larp_core::phone_apps::set_status("Waypoint teleport did not reach destination".into());
                }
            }else if d<=30.{
                if now.duration_since(s.last_height_check)>=std::time::Duration::from_millis(100){
                    s.last_height_check=now;
                    let floor=unsafe{terrain_height(b,s.pos)};
                    let local=if !s.local_sampled&&s.until.saturating_duration_since(now)<=std::time::Duration::from_millis(1350){
                        s.local_sampled=true;
                        local_ground(b,s.pos,floor.unwrap_or(s.pos[2]),s.target)
                    }else{None};
                    if floor.is_some()||local.is_some(){
                        let z=landing_z([s.pos[0],s.pos[1],0.],floor,local,s.pos[2]);
                        if z>s.pos[2]+0.5{s.pos[2]=z;}
                    }
                }
                if p[2]<s.pos[2]-3.5{unsafe{move_to(b,s.target,[s.pos[0],s.pos[1],s.pos[2]+1.5])?;}}
                set_settle(Some(s));
            }
        }else{set_settle(None);}
    }
    Ok(())
}
struct Tick{base:usize,result:Result<(), &'static str>}
unsafe extern "C-unwind" fn guarded_tick(raw:*mut core::ffi::c_void){
    let r=unsafe{&mut *raw.cast::<Tick>()};
    r.result=unsafe{tick_inner(r.base)};
}
pub(super) fn tick(b:usize)->Result<(), &'static str>{
    let mut request=Tick{base:b,result:Err("Motion tick incomplete")};
    if !guarded(guarded_tick,(&raw mut request).cast()){return Err("Motion native fault")}
    if request.result.is_err(){set_settle(None);}
    request.result
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn flight_anchor_stays_still_without_input(){
        assert_eq!(flight_step([1.,2.,3.],[0.,1.,0.,0.],[1.,0.,0.,0.],[0.;3],1.),[1.,2.,3.]);
    }
    #[test] fn flight_ascends_and_descends(){
        assert_eq!(flight_step([1.,2.,3.],[0.,1.,0.,0.],[1.,0.,0.,0.],[0.,0.,1.],2.),[1.,2.,5.]);
        assert_eq!(flight_step([1.,2.,3.],[0.,1.,0.,0.],[1.,0.,0.,0.],[0.,0.,-1.],2.),[1.,2.,1.]);
    }
    #[test] fn landing_elevation_fallback_and_sentinel(){
        assert_eq!(landing_z([10.,20.,0.],Some(30.),None,25.),32.2);
        assert_eq!(landing_z([10.,20.,-200.],None,None,25.),25.);
        assert_eq!(landing_z([10.,20.,40.],None,None,25.),41.2);
        assert_eq!(landing_z([10.,20.,10.],Some(30.),None,25.),32.2);
    }
    #[test] fn sector_roundtrip(){for p in [[-1.,31.9,20.],[250.5,-450.25,16.],[0.,0.,0.]]{assert_eq!(unpack(pack(p)),p);}}
}
