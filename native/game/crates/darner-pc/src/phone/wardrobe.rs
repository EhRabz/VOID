//! Reversible-by-wardrobe outerwear/accessory removal, using the title's own
//! MetaPed category API. ABI/category evidence: supplied Menyuke 3.1.0.
//! Outerwear-only actions retain base garments; full clothing removal preserves
//! base body and grooming categories.
use super::{read,valid_ptr,entity,IMAGE_SIZE,PLAYER_GLOBAL};
const ACCESSORIES:&[u32]=&[0x777ec6ef,0xd7c6badd,0x9925c067,0x7505ef42,0xeabe0032,0x7fe84e9e,0x9ee0c21a,0xa0d27180,0xd49a5421];
const JACKETS:&[u32]=&[0x485ee834,0x70d4be6a,0xb82d0dba,0x690ffee0];
const GROOMING:&[u32]=&[0x864b03ae,0x44d2709f,0x1a19ee85,0x129c4311,0x83bc550a];
const SHIRTS:&[u32]=&[0x1b3e549c,0xb7174333,0x3f50f104];
#[repr(C)]
struct Cats{ptr:*const u32,count:u32,pad:u32}
fn ped_id(b:usize,p:usize)->Option<u32>{
    if !valid_ptr(p){return None}
    let vt=read::<usize>(p)?;
    if !(b..b+IMAGE_SIZE).contains(&vt)||!read::<usize>(vt).is_some_and(|x|(b..b+IMAGE_SIZE).contains(&x)){return None}
    if read::<u8>(p+0x30)!=Some(3){return None}
    read::<u32>(p+0x9c).filter(|id|*id!=0)
}
fn pos(p:usize)->Option<[f32;3]>{
    let v=read::<[u32;4]>(p+0x70)?;
    let out=[f32::from_bits(v[0])+(v[3] as u16 as i16) as f32*32.,f32::from_bits(v[1])+((v[3]>>16) as u16 as i16) as f32*32.,f32::from_bits(v[2])];
    out.iter().all(|x|x.is_finite()&&x.abs()<20000.).then_some(out)
}
fn model_hash(p:usize)->Option<u64>{
    let model=read::<usize>(p+0x20).filter(|p|valid_ptr(*p))?;
    read::<u64>(model+0x60)
}
fn original_adult_model(hash:u64)->bool{
    matches!(hash,0x6b13b6b43f959856|0xfbf1dae41545b75d)
}
fn original_local_protagonist(b:usize,p:usize)->bool{
    entity(b,PLAYER_GLOBAL)==Some(p) && model_hash(p).is_some_and(original_adult_model)
}
fn non_player_ped(b:usize,p:usize)->bool{
    entity(b,PLAYER_GLOBAL).is_some_and(|player|player!=p) && ped_id(b,p).is_some()
}
#[derive(Clone,Copy)]
enum WardrobeMode{Outerwear,FullPlayer,FullNpc}
impl WardrobeMode{
    fn permitted(self,b:usize,p:usize)->bool{
        match self {
            Self::Outerwear=>true,
            Self::FullPlayer=>original_local_protagonist(b,p),
            Self::FullNpc=>non_player_ped(b,p),
        }
    }
    fn full(self)->bool{!matches!(self,Self::Outerwear)}
}
unsafe fn remove(b:usize,p:usize,mode:WardrobeMode)->usize{
    if !mode.permitted(b,p){return 0}
    let Some(id)=ped_id(b,p) else{return 0};
    let dead:unsafe extern "win64" fn(u32)->u8=unsafe{core::mem::transmute(b+0x04e3fa30)};
    if unsafe{dead(id)}!=0{return 0}
    let get:unsafe extern "win64" fn(u32)->usize=unsafe{core::mem::transmute(b+0x0fe83b0)};
    let mp=unsafe{get(id)};
    if !valid_ptr(mp){return 0}
    let Some(n)=read::<u32>(mp+0x160).filter(|n|*n>0&&*n<=256) else{return 0};
    let mut present=Vec::new();
    for i in 0..n as usize{
        let Some(chunk)=read::<usize>(mp+0x168+(i/3)*8).filter(|p|valid_ptr(*p)) else{continue};
        let Some(asset)=read::<usize>(chunk+(i%3)*0x28).filter(|p|valid_ptr(*p)) else{continue};
        if let Some(cat)=read::<u32>(asset+0x54){if cat!=0&&!present.contains(&cat){present.push(cat)}}
    }
    let shirt=present.iter().any(|c|SHIRTS.contains(c));
    let base_body:unsafe extern "win64" fn(u32)->u8=unsafe{core::mem::transmute(b+0x11d6060)};
    present.retain(|c|{
        let allowed=if mode.full(){!GROOMING.contains(c)}else{ACCESSORIES.contains(c)||(shirt&&JACKETS.contains(c))};
        allowed&&unsafe{base_body(*c)}==0
    });
    if present.is_empty()||ped_id(b,p)!=Some(id)||!mode.permitted(b,p){return 0}
    let slice=Cats{ptr:present.as_ptr(),count:present.len() as u32,pad:0};
    let f:unsafe extern "win64" fn(usize,*const Cats,*mut u8,u8)=unsafe{core::mem::transmute(b+0x27ab720)};
    unsafe{f(p,&slice,std::ptr::null_mut(),0x1d)};
    present.len()
}
pub(super) unsafe fn player(b:usize,p:usize)->Result<&'static str,&'static str>{
    if unsafe{remove(b,p,WardrobeMode::Outerwear)}>0{Ok("Player outerwear removal requested")}else{Err("No supported player outerwear found")}
}
pub(super) unsafe fn player_all(b:usize,p:usize)->Result<&'static str,&'static str>{
    if !original_local_protagonist(b,p){return Err("Full clothing removal is only available on the original local adult protagonist")}
    if unsafe{remove(b,p,WardrobeMode::FullPlayer)}>0{Ok("Player clothing removal requested")}else{Err("No removable player clothing found")}
}
pub(super) unsafe fn nearby(b:usize,p:usize,radius:f32)->Result<&'static str,&'static str>{
    unsafe{nearby_mode(b,p,radius,WardrobeMode::Outerwear)}
}
pub(super) unsafe fn nearby_all(b:usize,p:usize,radius:f32)->Result<&'static str,&'static str>{
    unsafe{nearby_mode(b,p,radius,WardrobeMode::FullNpc)}
}
unsafe fn nearby_mode(b:usize,p:usize,radius:f32,mode:WardrobeMode)->Result<&'static str,&'static str>{
    if !radius.is_finite()||!(2.0..=25.0).contains(&radius){return Err("NPC radius must be 2–25 m")}
    let center=pos(p).ok_or("Player position unavailable")?;
    let pool=read::<usize>(b+0xabb6918).filter(|p|valid_ptr(*p)).ok_or("NPC pool unavailable")?;
    let storage=read::<usize>(pool).filter(|p|valid_ptr(*p)).ok_or("NPC storage unavailable")?;
    let size=read::<u32>(pool+8).filter(|n|(128..=32768).contains(n)).ok_or("NPC pool stride invalid")? as usize;
    let n=read::<u32>(pool+0xc).filter(|n|*n>0&&*n<=8192).ok_or("NPC pool size unsupported")? as usize;
    let flags=read::<usize>(pool+0x28).filter(|p|valid_ptr(*p)).ok_or("NPC pool flags unavailable")?;
    let mask=read::<u32>(pool+0x30).ok_or("NPC pool mask unavailable")?;
    let mut found=Vec::new();
    for i in 0..n{
        let Some(flag)=read::<u32>(flags+i*4) else{break};
        if (mask!=0&&flag&mask!=mask)||(mask==0&&flag==0){continue}
        let Some(ent)=storage.checked_add(i*size) else{break};
        if ent==p||ped_id(b,ent).is_none()||!mode.permitted(b,ent){continue}
        let Some(v)=pos(ent) else{continue};
        let d=(0..3).map(|j|(v[j]-center[j]).powi(2)).sum::<f32>();
        if d<=radius*radius{found.push((d,ent))}
    }
    found.sort_unstable_by(|a,b|a.0.total_cmp(&b.0));
    let mut changed=0;
    for (_,ent) in found.into_iter().take(16){if unsafe{remove(b,ent,mode)}>0{changed+=1;}}
    match (mode.full(),changed>0){
        (true,true)=>Ok("Nearby NPC clothing removal requested"),
        (true,false)=>Err("No nearby NPCs with removable clothing"),
        (false,true)=>Ok("Nearby NPC outerwear removal requested"),
        (false,false)=>Err("No nearby NPCs with supported outerwear"),
    }
}

