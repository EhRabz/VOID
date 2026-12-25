//! Read-only waypoint discovery using Menyuke 2.5's schema-28 RVA evidence
//! (GPL-3.0-or-later). VOID performs its own checked reads and dispatches
//! movement through the existing guarded update callback.
use super::read;

#[derive(Clone,Copy,Debug,PartialEq)]
pub(super) struct Waypoint { pub pos:[f32;3], pub source:&'static str }

trait Memory {
    fn bytes<const N:usize>(&self,addr:usize)->Option<[u8;N]>;
    fn u8(&self,a:usize)->Option<u8>{Some(self.bytes::<1>(a)?[0])}
    fn u16(&self,a:usize)->Option<u16>{Some(u16::from_le_bytes(self.bytes(a)?))}
    fn u32(&self,a:usize)->Option<u32>{Some(u32::from_le_bytes(self.bytes(a)?))}
    fn ptr(&self,a:usize)->Option<usize>{
        let p=u64::from_le_bytes(self.bytes(a)?) as usize;
        (0x10000..0x0000_7fff_ffff_0000).contains(&p).then_some(p)
    }
    fn xyz(&self,a:usize)->Option<[f32;3]>{
        let raw=self.bytes::<16>(a)?;
        let p=std::array::from_fn(|i|f32::from_le_bytes(raw[i*4..i*4+4].try_into().unwrap()));
        (p.iter().all(|v|v.is_finite()&&v.abs()<20000.)&&(p[0].abs()>1.||p[1].abs()>1.)).then_some(p)
    }
}
struct Live;
impl Memory for Live{
    fn bytes<const N:usize>(&self,a:usize)->Option<[u8;N]>{read(a)}
}
fn hit(pos:[f32;3],source:&'static str)->Waypoint{Waypoint{pos,source}}
fn marked(m:&impl Memory,b:usize,flag:usize,coords:usize)->Option<[f32;3]>{
    if m.u8(b+flag)?!=1{return None}
    m.xyz(b+coords)
}
fn blip(m:&impl Memory,p:usize)->Option<[f32;3]>{
    if m.u8(p+0xc1)?<=3{return None}
    m.xyz(p+0x20)
}
fn pointer_blip(m:&impl Memory,b:usize,rva:usize)->Option<[f32;3]>{
    blip(m,m.ptr(b+rva)?)
}
// Pause map ADD MARKER stores entries in 16-bucket Swiss-table groups.
// A marker isn't necessarily reflected in the legacy waypoint globals.
fn latest_marker(m:&impl Memory,b:usize)->Option<[f32;3]>{
    let mgr=m.ptr(b+0x074fc268)?;
    let groups=m.u32(mgr+0x98)?;
    if !(1..=256).contains(&groups){return None}
    let base=m.ptr(mgr+0xa0)?;
    let mut newest:Option<(u32,[f32;3])>=None;
    for g in 0..groups as usize {
        let group=base.checked_add(g*0x7a10)?;
        let Some(ctrl)=m.bytes::<16>(group) else{continue};
        for (j,flag) in ctrl.into_iter().enumerate(){
            if flag&0x80!=0{continue}
            let bucket=group+0x10+j*0x7a0;
            let Some(count)=m.u32(bucket+0x790).filter(|c|(1..=0x3c).contains(c)) else{continue};
            let entry=bucket+0x10+(count as usize-1)*0x20;
            let (Some(id),Some(p))=(m.u32(entry+0x10),m.xyz(entry)) else{continue};
            if newest.is_none_or(|(old,_)|id>=old){newest=Some((id,p));}
        }
    }
    newest.map(|(_,p)|p)
}
fn routed_blip(m:&impl Memory,b:usize)->Option<[f32;3]>{
    let pool=m.ptr(b+0x9e576c8)?;
    let storage=m.ptr(pool)?;
    let stride=m.u32(pool+8)?;
    let count=m.u32(pool+12)?;
    let flags=m.ptr(pool+0x28)?;
    let mask=m.u32(pool+0x30)?;
    if !(0x118..=4096).contains(&stride)||!(1..=16384).contains(&count){return None}
    let mut attached=None;
    for i in 0..count as usize {
        let Some(flag)=m.u32(flags+i*4) else{break};
        if if mask==0 {flag==0} else {flag&mask!=mask}{continue}
        let p=storage.checked_add(i*stride as usize)?;
        if m.u16(p+0xb0).unwrap_or(0)&0x0400==0{continue}
        let Some(coords)=blip(m,p) else{continue};
        // Prefer a free-standing route pin, falling back to an attached route objective.
        let Some(raw)=m.bytes::<8>(p+0x110) else{continue};
        if u64::from_le_bytes(raw)==0{return Some(coords)}
        if attached.is_none(){attached=Some(coords)}
    }
    attached
}
fn resolve(m:&impl Memory,b:usize,player:[f32;3])->Option<Waypoint>{
    if let Some(p)=marked(m,b,0x9dd7d4d,0x9dd7d60){return Some(hit(p,"primary map waypoint"))}
    if let Some(p)=pointer_blip(m,b,0x9dd7d80){return Some(hit(p,"active waypoint blip"))}
    if m.u32(b+0x076cff60).unwrap_or(0)!=0{
        if let Some(p)=m.xyz(b+0x076cff70){return Some(hit(p,"pause map marker"))}
    }
    if let Some(p)=latest_marker(m,b){return Some(hit(p,"pause map POI"))}
    if let Some(p)=marked(m,b,0x9dd7d8d,0x9dd7dc0){return Some(hit(p,"secondary map pin"))}
    for slot in [0x7c260e0,0x7c262b0]{
        if m.u8(b+slot)==Some(1){
            for offset in [0x10,0x20]{
                if let Some(p)=m.xyz(b+slot+offset){return Some(hit(p,"GPS route slot"))}
            }
        }
    }
    if let Some(p)=marked(m,b,0x076d4d40,0x076d4d50){return Some(hit(p,"alternate map pin"))}
    if m.u8(b+0x76d4d68).unwrap_or(0)!=0{
        if let Some(p)=m.xyz(b+0x76d4cf0){return Some(hit(p,"legacy GPS route"))}
    }
    if let Some(p)=routed_blip(m,b){return Some(hit(p,"routed blip pool"))}
    if let Some(p)=pointer_blip(m,b,0x09f148d8){return Some(hit(p,"primary map blip"))}
    let distant=|p:&[f32;3]|(p[0]-player[0]).hypot(p[1]-player[1])>5.;
    if m.u32(b+0x0ab56f70).is_some_and(|x|(x as i32)>0){
        if let Some(p)=m.xyz(b+0x0ab56f50).filter(distant){return Some(hit(p,"map focus"))}
    }
    if m.u32(b+0x0ab56f20)==Some(2){
        if let Some(p)=m.xyz(b+0x0ab56f30).filter(distant){return Some(hit(p,"map target"))}
    }
    None
}
pub(super) fn active(b:usize,player:[f32;3])->Option<Waypoint>{resolve(&Live,b,player)}

#[cfg(test)]
mod tests{
    use super::*;
    use std::collections::BTreeMap;
    const BASE:usize=0x10000000;
    const PIN:[f32;3]=[123.,456.,0.];
    #[derive(Default)]
    struct Mock(BTreeMap<usize,u8>);
    impl Mock{
        fn put(&mut self,a:usize,raw:&[u8]){for(i,v)in raw.iter().enumerate(){self.0.insert(a+i,*v);}}
        fn coords(&mut self,a:usize,p:[f32;3]){for(i,v)in [p[0],p[1],p[2],0.].into_iter().enumerate(){self.put(a+i*4,&v.to_le_bytes());}}
        fn put_ptr(&mut self,a:usize,p:usize){self.put(a,&(p as u64).to_le_bytes());}
        fn put_u32(&mut self,a:usize,v:u32){self.put(a,&v.to_le_bytes());}
    }
    impl Memory for Mock{
        fn bytes<const N:usize>(&self,a:usize)->Option<[u8;N]>{let mut bytes=[0;N];for(i,v)in bytes.iter_mut().enumerate(){*v=*self.0.get(&(a+i))?;}Some(bytes)}
    }
    #[test] fn active_blip_works_without_legacy_flag(){
        let mut m=Mock::default();let blip=0x20000000;
        m.put_ptr(BASE+0x9dd7d80,blip);m.put(blip+0xc1,&[4]);m.coords(blip+0x20,PIN);
        assert_eq!(resolve(&m,BASE,[0.;3]),Some(hit(PIN,"active waypoint blip")));
        m.put(blip+0xc1,&[3]);assert_eq!(resolve(&m,BASE,[0.;3]),None);
    }
    #[test] fn pause_map_add_marker_without_waypoint(){
        let mut m=Mock::default();let mgr=0x30000000;let group=0x31000000;let bucket=group+0x10;
        m.put_ptr(BASE+0x074fc268,mgr);m.put_u32(mgr+0x98,1);m.put_ptr(mgr+0xa0,group);
        let mut ctrl=[0x80;16];ctrl[0]=0;m.put(group,&ctrl);
        m.put_u32(bucket+0x790,1);m.coords(bucket+0x10,PIN);m.put_u32(bucket+0x20,12);
        assert_eq!(resolve(&m,BASE,[0.;3]),Some(hit(PIN,"pause map POI")));
        m.put(BASE+0x9dd7d4d,&[1]);m.coords(BASE+0x9dd7d60,[500.,600.,7.]);
        assert_eq!(resolve(&m,BASE,[0.;3]),Some(hit([500.,600.,7.],"primary map waypoint")));
    }
    #[test] fn gps_slot_and_invalid_coordinates(){
        let mut m=Mock::default();let slot=BASE+0x7c262b0;
        m.put(slot,&[1]);m.coords(slot+0x10,[f32::NAN,4.,0.]);m.coords(slot+0x20,PIN);
        assert_eq!(resolve(&m,BASE,[0.;3]),Some(hit(PIN,"GPS route slot")));
    }
    #[test] fn routed_blip_prefers_unattached(){
        let mut m=Mock::default();let pool=0x40000000;let data=0x41000000;let flags=0x42000000;
        m.put_ptr(BASE+0x9e576c8,pool);m.put_ptr(pool,data);m.put_u32(pool+8,0x200);m.put_u32(pool+12,2);
        m.put_ptr(pool+0x28,flags);m.put_u32(pool+0x30,1);m.put_u32(flags,1);m.put_u32(flags+4,1);
        for (i,p) in [[10.,20.,0.],PIN].into_iter().enumerate(){
            let addr=data+i*0x200;m.put(addr+0xc1,&[4]);m.put(addr+0xb0,&0x400u16.to_le_bytes());
            m.coords(addr+0x20,p);m.put_ptr(addr+0x110,if i==0{0x50000000}else{0});
        }
        assert_eq!(resolve(&m,BASE,[0.;3]),Some(hit(PIN,"routed blip pool")));
    }
}
