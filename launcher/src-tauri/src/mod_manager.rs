//! Private, user-scoped mod packages and deterministic launch plans.
use super::{err, Launcher, Reply};
use serde::{Deserialize, Serialize};
use sha2::{Digest,Sha256};
use std::{collections::{BTreeMap,BTreeSet},fs,io::{Read,Write},path::{Path,PathBuf,Component},process::Command};
use tauri::{AppHandle,Manager,State};
#[path="mod_scan.rs"] mod scan;

const MAX: u64 = 512 * 1024 * 1024;
#[derive(Clone,Serialize,Deserialize)]
pub(super) struct ModEntry { id:String, name:String, enabled:bool, files:Vec<String>,
    /// The folder the scan found it in.
    #[serde(default,skip_serializing_if="Option::is_none")] found:Option<String> }
fn home(root:&Path)->PathBuf {root.join("managed-mods")}
fn regular(p:&Path)->Reply<()> {
    let m=fs::symlink_metadata(p).map_err(err)?;
    if m.file_type().is_symlink(){return Err(format!("Link refused: {}",p.display()))}
    #[cfg(windows)] {use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return Err("Reparse point refused".into())}}
    if !m.is_file(){return Err("Expected a regular file".into())} Ok(())
}
fn safe(s:&str)->Reply<PathBuf>{
    let fixed=s.replace('\\',"/");
    if fixed.is_empty()||fixed.len()>240||fixed.chars().any(char::is_control)||fixed.starts_with('/')||fixed.contains([':', '\0','\r','\n','<','>','|','?','*','"']){return Err("Unsafe mod path".into())}
    let mut result=PathBuf::new();
    for part in fixed.split('/') {
        let upper=part.split('.').next().unwrap_or("").to_ascii_uppercase();
        if part.is_empty()||part=="."||part==".."||part.ends_with(['.',' '])||matches!(upper.as_str(),"CON"|"PRN"|"AUX"|"NUL"|"COM1"|"COM2"|"COM3"|"COM4"|"COM5"|"COM6"|"COM7"|"COM8"|"COM9"|"LPT1"|"LPT2"|"LPT3"|"LPT4"|"LPT5"|"LPT6"|"LPT7"|"LPT8"|"LPT9"){return Err(format!("Unsafe mod path: {s}"))}
        result.push(part);
    }
    if result.components().any(|c|!matches!(c,Component::Normal(_))){return Err("Unsafe mod path".into())} Ok(result)
}
fn id_ok(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_hexdigit())}
fn digest(p:&Path)->Reply<String>{regular(p)?;let mut f=fs::File::open(p).map_err(err)?;let mut h=Sha256::new();std::io::copy(&mut f,&mut HashWriter(&mut h)).map_err(err)?;Ok(format!("{:x}",h.finalize()))}
struct HashWriter<'a>(&'a mut Sha256);
impl Write for HashWriter<'_>{fn write(&mut self,b:&[u8])->std::io::Result<usize>{self.0.update(b);Ok(b.len())}fn flush(&mut self)->std::io::Result<()>{Ok(())}}
fn extension(p:&Path)->String{p.extension().unwrap_or_default().to_string_lossy().to_ascii_lowercase()}
fn source_project691(files:&[String])->bool {
    let has=|suffix:&str|files.iter().any(|f|format!("/{}",f.to_ascii_lowercase()).ends_with(suffix));
    has("/core/src/core_dll.cpp") && has("/cmakelists.txt") && !has("/vise_core.dll")
}
fn runnable(files:&[String])->bool {
    if source_project691(files){return false}
    files.iter().any(|p| !p.split('/').any(|part|part.eq_ignore_ascii_case(".disabled"))
        && matches!(extension(Path::new(p)).as_str(),"dll"|"asi"|"luau"))
}
fn rust_source(files:&[String])->bool {
    files.iter().any(|p|Path::new(p).file_name().is_some_and(|n|n.eq_ignore_ascii_case("Cargo.toml")))
        && files.iter().any(|p|extension(Path::new(p))=="rs")
}
fn entries(root:&Path)->Reply<Vec<ModEntry>> {
    let p=home(root).join("index.json");
    if !p.exists(){return Ok(vec![])}
    regular(&p)?;
    let mut list:Vec<ModEntry>=serde_json::from_slice(&fs::read(p).map_err(err)?).map_err(err)?;
    for m in &list {if !id_ok(&m.id){return Err("Invalid mod ID".into())}for f in &m.files{safe(f)?;}}
    for m in &mut list {if source_project691(&m.files){m.enabled=false;}}
    Ok(list)
}
fn save(root:&Path,items:&[ModEntry])->Reply<()>{
    let h=home(root);fs::create_dir_all(&h).map_err(err)?;
    let mut tmp=tempfile::NamedTempFile::new_in(&h).map_err(err)?;
    tmp.write_all(&serde_json::to_vec_pretty(items).map_err(err)?).map_err(err)?;
    tmp.persist(h.join("index.json")).map_err(err)?;Ok(())
}
fn import(root:&Path,source:&Path)->Reply<Vec<ModEntry>> {
    let mut list=entries(root)?;
    regular(source)?;
    if fs::metadata(source).map_err(err)?.len()>MAX{return Err("Mod package exceeds 512 MiB".into())}
    let name=source.file_name().ok_or("Missing mod filename")?.to_string_lossy().into_owned();
    safe(&name)?;
    let id=digest(source)?;
    if list.iter().any(|m|m.id==id){return Ok(list)}
    let h=home(root);fs::create_dir_all(&h).map_err(err)?;
    let tmp=tempfile::tempdir_in(&h).map_err(err)?;
    let stage=tmp.path().join("package");fs::create_dir(&stage).map_err(err)?;
    let mut files=Vec::new();let mut seen=BTreeSet::new();
    if extension(source)=="zip" {
        let mut archive=zip::ZipArchive::new(fs::File::open(source).map_err(err)?).map_err(err)?;
        if archive.len()>4096{return Err("Too many archive entries".into())}
        let mut total=0u64;
        for i in 0..archive.len(){
            let mut f=archive.by_index(i).map_err(err)?;
            if f.enclosed_name().is_none(){return Err("Unsafe ZIP entry".into())}
            if f.unix_mode().is_some_and(|m|m&0o170000==0o120000){return Err("ZIP symlink refused".into())}
            let raw=f.name().trim_end_matches('/').to_owned();
            let rel=safe(&raw)?;let path=stage.join(&rel);
            if f.is_dir(){fs::create_dir_all(&path).map_err(err)?;continue}
            if !seen.insert(raw.replace('\\',"/").to_ascii_lowercase()){return Err("Duplicate ZIP path (case-insensitive)".into())}
            total=total.checked_add(f.size()).ok_or("ZIP size overflow")?;
            if total>MAX{return Err("Expanded ZIP exceeds 512 MiB".into())}
            fs::create_dir_all(path.parent().ok_or("Invalid ZIP parent")?).map_err(err)?;
            let mut dest=fs::OpenOptions::new().create_new(true).write(true).open(&path).map_err(err)?;
            let expected=f.size();let n=std::io::copy(&mut f.by_ref().take(expected+1),&mut dest).map_err(err)?;
            if n!=expected{return Err("ZIP length mismatch".into())}
            files.push(rel.to_string_lossy().replace('\\',"/"));
        }
    }else if matches!(extension(source).as_str(),"dll"|"asi"|"luau"){
        fs::copy(source,stage.join(&name)).map_err(err)?;files.push(name.clone());
    }else{return Err("Choose a DLL, ASI, Luau or ZIP file".into())}
    if source_project691(&files){return Err("Source archive contains development examples. Import the compiled Windows runner instead.".into())}
    if !runnable(&files) && !rust_source(&files) {
        return Err("No runnable DLL, ASI or Luau files, or Rust source project, in package. Import the compiled release ZIP.".into())
    }
    files.sort();
    let packages=h.join("packages");fs::create_dir_all(&packages).map_err(err)?;
    let dest=packages.join(&id);
    if dest.exists(){return Err("Mod package already exists on disk; recover or remove it first".into())}
    fs::rename(&stage,&dest).map_err(err)?;
    list.push(ModEntry{id,name,enabled:false,files,found:None});
    if let Err(e)=save(root,&list){let _=fs::remove_dir_all(dest);return Err(e)}
    Ok(list)
}
fn stopped(s:&Launcher)->Reply<()>{
    if super::benchmark::ACTIVE.load(std::sync::atomic::Ordering::Acquire){return Err("Stop the benchmark before changing mods".into())}
    if let Some(p)=s.child.lock().map_err(err)?.as_mut(){if p.try_wait().map_err(err)?.is_none(){return Err("Close the game before changing mods".into())}}
    if s.root.join(".void-update/pending").exists(){return Err("Finish the update first".into())}
    Ok(())
}
#[tauri::command] pub(super) fn mods_list(state:State<Launcher>)->Reply<Vec<ModEntry>>{let _g=state.operation.lock().map_err(err)?;entries(&state.root)}
/// Adds mods that lie in VOID's folders or the game's, switched off. Does nothing while the game runs.
#[tauri::command] pub(super) async fn mods_scan(app:AppHandle)->Reply<scan::Found>{tauri::async_runtime::spawn_blocking(move||{
    let state=app.state::<Launcher>();let _g=state.operation.lock().map_err(err)?;
    if stopped(&state).is_err(){return scan::unchanged(&state.root)}
    let game={let _io=state.io.lock().map_err(err)?;super::load_config(&state.root).game};
    scan::run(&state.root,state.data.parent(),(super::game_ok(Path::new(&game))||Path::new(&game).is_absolute()&&!Path::new(&game).exists()).then_some(Path::new(&game)))
}).await.map_err(err)?}
#[tauri::command] pub(super) fn mods_import(state:State<Launcher>,path:String)->Reply<Vec<ModEntry>>{let _g=state.operation.lock().map_err(err)?;stopped(&state)?;import(&state.root,Path::new(&path))}
#[tauri::command] pub(super) fn mods_toggle(state:State<Launcher>,id:String,enabled:bool)->Reply<Vec<ModEntry>>{
    let _g=state.operation.lock().map_err(err)?;stopped(&state)?;let mut list=entries(&state.root)?;
    let m=list.iter_mut().find(|m|m.id==id).ok_or("Mod not found")?;m.enabled=enabled;
    if enabled {plan(&state.root,&list)?;}save(&state.root,&list)?;Ok(list)
}
#[tauri::command] pub(super) fn mods_remove(state:State<Launcher>,id:String)->Reply<Vec<ModEntry>>{
    let _g=state.operation.lock().map_err(err)?;stopped(&state)?;let mut list=entries(&state.root)?;
    if !id_ok(&id)||!list.iter().any(|m|m.id==id){return Err("Mod not found".into())}
    // Keep package bytes in an archive so removal is reversible and never deletes user data.
    let h=home(&state.root);let from=h.join("packages").join(&id);let removed=h.join("removed");fs::create_dir_all(&removed).map_err(err)?;
    let to=removed.join(format!("{}-{}",id,std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(err)?.as_nanos()));
    fs::rename(&from,&to).map_err(err)?;list.retain(|m|m.id!=id);
    if let Err(e)=save(&state.root,&list){let _=fs::rename(to,from);return Err(e)}Ok(list)
}
#[tauri::command] pub(super) fn mods_open(state:State<Launcher>)->Reply<()>{let h=home(&state.root);fs::create_dir_all(&h).map_err(err)?;Command::new("explorer.exe").arg(h).spawn().map_err(err)?;Ok(())}

struct Plan {native:Vec<PathBuf>, title:Vec<PathBuf>, vise:BTreeMap<String,PathBuf>, assets:BTreeMap<String,PathBuf>}
/// Read named exports without loading untrusted native code. Only x64 PE32+
/// is accepted for these specialized ABI decisions.
fn pe_has_export(data:&[u8], name:&[u8])->bool{
    fn u16at(b:&[u8],o:usize)->Option<u16>{Some(u16::from_le_bytes(b.get(o..o.checked_add(2)?)?.try_into().ok()?))}
    fn u32at(b:&[u8],o:usize)->Option<u32>{Some(u32::from_le_bytes(b.get(o..o.checked_add(4)?)?.try_into().ok()?))}
    fn find(b:&[u8],target:&[u8])->Option<bool>{
        if b.get(..2)?!=b"MZ"{return None}
        let pe=u32at(b,0x3c)? as usize;
        if b.get(pe..pe.checked_add(4)?)?!=b"PE\0\0" || u16at(b,pe.checked_add(4)?)?!=0x8664{return None}
        let sections=u16at(b,pe.checked_add(6)?)? as usize;
        let optional_size=u16at(b,pe.checked_add(20)?)? as usize;
        let optional=pe.checked_add(24)?;
        if optional_size<120||u16at(b,optional)?!=0x20b||u32at(b,optional.checked_add(108)?)?==0{return None}
        let directory=u32at(b,optional.checked_add(112)?)?;
        if directory==0{return Some(false)}
        let table=optional.checked_add(optional_size)?;
        let rva_offset=|rva:u32|->Option<usize>{
            for i in 0..sections {
                let sh=table.checked_add(i.checked_mul(40)?)?;
                let base=u32at(b,sh.checked_add(12)?)?;
                let size=u32at(b,sh.checked_add(16)?)?;
                let raw=u32at(b,sh.checked_add(20)?)?;
                if let Some(delta)=rva.checked_sub(base){if delta<size {
                    let off=(raw as usize).checked_add(delta as usize)?;
                    if off<b.len(){return Some(off)}else{return None}
                }}
            }None
        };
        let exports=rva_offset(directory)?;
        let count=u32at(b,exports.checked_add(24)?)? as usize;
        if count>65536{return None}
        let names=rva_offset(u32at(b,exports.checked_add(32)?)?)?;
        for i in 0..count{
            let off=names.checked_add(i.checked_mul(4)?)?;
            let start=rva_offset(u32at(b,off)?)?;
            let end=start.checked_add(target.len())?;
            if b.get(start..end)==Some(target)&&b.get(end)==Some(&0){return Some(true)}
        }
        Some(false)
    }
    find(data,name).unwrap_or(false)
}

fn merge(map:&mut BTreeMap<String,(String,PathBuf)>,key:String,p:PathBuf)->Reply<bool>{
    let hash=digest(&p)?;if let Some((old,prior))=map.get(&key){
        if old!=&hash && !matches!(extension(Path::new(&key)).as_str(),"dll"|"asi"){return Err(format!("Conflicting asset {key}: {} and {}",prior.display(),p.display()))}
        if old!=&hash{return Err(format!("Conflicting versions of {key}: {} and {}. Disable one mod; native DLL versions cannot safely share one process by filename.",prior.display(),p.display()))}
        return Ok(false)
    }map.insert(key,(hash,p));Ok(true)
}
fn plan(root:&Path,list:&[ModEntry])->Reply<Plan>{
    let mut native=Vec::new();let mut title=Vec::new();let mut dlls=BTreeMap::new();let mut staged=BTreeMap::new();let mut assets=BTreeMap::new();
    let mut runtime_owner:Option<String>=None;
    for m in list.iter().filter(|m|m.enabled){
        if !runnable(&m.files) {
            return Err(format!("{} is a source-only or disabled-files package. Import its compiled release ZIP or build the DLL separately; VOID does not execute package build scripts.",m.name))
        }
        let pkg=home(root).join("packages").join(&m.id);
        let mut late=BTreeSet::new();
        let mut bbc_proxies=BTreeSet::new();
        let mut vise_plugins=BTreeSet::new();
        let mut runtime_base:Option<PathBuf>=None;
        for f in &m.files{
            if f.split('/').any(|part|part.eq_ignore_ascii_case(".disabled")){continue}
            let rel=safe(f)?;let path=pkg.join(&rel);
            if matches!(extension(&path).as_str(),"dll"|"asi"){
                regular(&path)?;
                let bytes=fs::read(&path).map_err(err)?;
                if pe_has_export(&bytes,b"bbc_mod_init"){late.insert(f.clone());}
                if pe_has_export(&bytes,b"bbc_loader_active"){bbc_proxies.insert(f.clone());}
                if pe_has_export(&bytes,b"vise_plugin_init"){vise_plugins.insert(f.clone());}
                if path.file_name().is_some_and(|n|n.eq_ignore_ascii_case("vise_core.dll")) {
                    if !pe_has_export(&bytes,b"vise_core_bootstrap"){return Err(format!("{}: invalid VISE core export; import a complete Windows x64 runner bundle.",m.name))}
                    if runtime_owner.is_some(){return Err("Multiple enabled VISE runtimes. Disable the older bundle; VOID will not mix core and plugin versions.".into())}
                    runtime_owner=Some(m.name.clone());
                    runtime_base=path.parent().map(Path::to_path_buf);
                }
            }
        }
        let script_parents:BTreeSet<_>=m.files.iter().filter_map(|f|{
            let p=Path::new(f);
            if extension(p)=="luau" && !f.split('/').any(|part|part.eq_ignore_ascii_case("scripts")) {
                p.parent().map(|p|p.to_path_buf())
            }else{None}
        }).collect();
        for f in &m.files{
            let rel=safe(f)?;let p=pkg.join(&rel);regular(&p)?;
            let ext=extension(&p);let name=p.file_name().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
            if name=="cmakelists.txt" || name=="cmakepresets.json" || ext=="cmake" {continue}
            let parts:Vec<_>=f.split('/').collect();
            if parts.iter().any(|part|part.eq_ignore_ascii_case(".disabled")) {continue}
            let folder=parts.iter().position(|s|s.eq_ignore_ascii_case("scripts")||s.eq_ignore_ascii_case("plugins"));
            let is_vise=folder.is_some_and(|i|parts[i].eq_ignore_ascii_case("plugins"));
            let plugin=matches!(ext.as_str(),"dll"|"asi") && (is_vise || vise_plugins.contains(f));
            // The imported runner bundle owns its core, manifest, title profiles
            // and companion libraries. Its standalone proxy is never staged.
            if let Some(base)=runtime_base.as_ref() {
                if let Ok(relative)=p.strip_prefix(base) {
                    let key=relative.to_string_lossy().replace('\\',"/").to_ascii_lowercase();
                    if matches!(key.as_str(),"vise_core.dll"|"vicehook.dll"|"vise-bundle.json"|"vise.ini")
                        || key.starts_with("profiles/") || key.starts_with("licenses/") {
                        if matches!(ext.as_str(),"dll"|"asi"){merge(&mut dlls,name.clone(),p.clone())?;}
                        merge(&mut staged,key,p)?;continue
                    }
                    // SDK type declarations and tools in a runner bundle are
                    // not runnable scripts. Keep them in the imported archive.
                    if !key.starts_with("plugins/")&&!key.starts_with("scripts/") && key!="xinput1_4.dll" {continue}
                }
            }
            if matches!(ext.as_str(),"dll"|"asi"){
                if matches!(name.as_str(),"winmm.dll"|"dxgi.dll"|"dinput8.dll"|"xinput1_4.dll"|"version.dll"|"vise_core.dll"|"vicehook.dll"){
                    // Never install standalone proxies in the runner directory.
                    if name=="xinput1_4.dll" && ((!late.is_empty() && bbc_proxies.contains(f)) || runtime_base.as_ref().is_some_and(|base|p.parent()==Some(base.as_path()))) {continue}
                    return Err(format!("Proxy {name} requires a dedicated compatibility adapter; do not overwrite VOID runtime files."))
                }
                if !merge(&mut dlls,name.clone(),p.clone())?{continue}
                if late.contains(f){title.push(p);continue}
            }
            if plugin||ext=="luau"||folder.is_some(){
                let key=if let Some(i)=folder{parts[i..].join("/")}else if plugin{format!("plugins/{name}")}else{format!("scripts/{}",p.file_name().unwrap_or_default().to_string_lossy())};
                let key=key.to_ascii_lowercase();merge(&mut staged,key,p)?;
            }else if matches!(ext.as_str(),"dll"|"asi"){native.push(p);}
            else if !late.is_empty() && matches!(ext.as_str(),"panim"|"json"|"ini"|"txt"|"xml"|"dat"|"bin"|"dds"|"png"|"jpg"|"jpeg"|"webp"|"wav"|"ogg"|"mp3") && parts.iter().any(|part|part.eq_ignore_ascii_case("mods")){
                let i=parts.iter().position(|part|part.eq_ignore_ascii_case("mods")).unwrap();
                if parts.len()>i+2 {merge(&mut assets,parts[i+1..].join("/").to_ascii_lowercase(),p)?;}
            }
            else if let Some(parent)=script_parents.iter().filter(|parent|rel.starts_with(parent)).max_by_key(|parent|parent.components().count()){
                let relative=rel.strip_prefix(parent).map_err(err)?.to_string_lossy().replace('\\',"/");
                if !relative.is_empty(){merge(&mut staged,format!("scripts/{}",relative.to_ascii_lowercase()),p)?;}
            }
        }
    }
    if !staged.is_empty() {
        if runtime_owner.is_none() {
            return Err("Missing VISE runtime: import and enable a complete VISE Windows x64 Runner Bundle before enabling Luau scripts or VISE plugins. VOID no longer bundles VISE.".into())
        }
        for required in ["vise_core.dll","vise-bundle.json","profiles/1.0.2.1.json","profiles/natives.1.0.2.1.json"] {
            if !staged.contains_key(required){return Err(format!("Incomplete VISE runner bundle: missing {required}. Import the complete compiled bundle."))}
        }
        if staged.keys().any(|k|k.starts_with("scripts/")&&k.ends_with(".luau")) && !staged.contains_key("plugins/vise-luau.asi"){
            return Err("Missing Luau runtime: enable a complete VISE bundle containing plugins/vise-luau.asi.".into())
        }
    }
    if list.iter().any(|m|m.enabled) && native.is_empty() && title.is_empty() && staged.is_empty(){
        return Err("No executable plugin or script remains after excluding standalone loader binaries.".into())
    }
    if native.is_empty() && title.is_empty() && !staged.is_empty() && !staged.keys().any(|k| {
        let parts:Vec<_>=k.split('/').collect();parts.len()==2&&(k.ends_with(".luau")||k.ends_with(".asi")||k.ends_with(".dll"))
    }) {return Err("No top-level script or plugin entry found. ZIP layout must include scripts/*.luau or plugins/*.asi".into())}
    Ok(Plan{native,title,vise:staged.into_iter().map(|(k,(_,p))|(k,p)).collect(),assets:assets.into_iter().map(|(k,(_,p))|(k,p)).collect()})
}
fn copy_verified(from:&Path,to:&Path)->Reply<()>{
    regular(from)?;
    if to.exists(){if digest(from)?!=digest(to)?{return Err(format!("Existing mod runtime file differs: {}",to.display()))}}
    else{fs::create_dir_all(to.parent().ok_or("Missing runtime parent")?).map_err(err)?;fs::copy(from,to).map_err(err)?;}
    Ok(())
}
fn mutable_runtime_seed(rel:&str)->bool{
    matches!(rel,"vise.ini"|"plugins/vise-menu-settings.json"|"plugins/vise-mnk.ini")
}
/// Recover a profile if a generated immutable file was changed. Archive,
/// never delete it: logs, settings and user-edited files remain recoverable.
fn prepare_profile(stage:&Path,files:&BTreeMap<String,PathBuf>)->Reply<()>{
    if stage.exists(){
        ordinary_dir(stage,false)?;
        let mut mismatch=false;
        for (rel,src) in files{
            let dst=stage.join(safe(rel)?);
            if dst.exists(){
                regular(&dst)?;
                if !mutable_runtime_seed(rel)&&digest(src)?!=digest(&dst)?{mismatch=true;break}
            }
        }
        if mismatch{
            let parent=stage.parent().ok_or("Missing profile parent")?;
            let archived=parent.join(format!("{}-recovered-{}",stage.file_name().ok_or("Missing profile name")?.to_string_lossy(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(err)?.as_nanos()));
            fs::rename(stage,archived).map_err(err)?;
        }
    }
    fs::create_dir_all(stage).map_err(err)?;
    for (rel,src) in files{
        let dst=stage.join(safe(rel)?);
        if mutable_runtime_seed(rel)&&dst.exists(){regular(&dst)?;continue}
        copy_verified(src,&dst)?;
    }
    Ok(())
}
fn asset_journal(root:&Path)->PathBuf{home(root).join("managed-assets.json")}
fn ordinary_dir(p:&Path,create:bool)->Reply<()>{
    match fs::symlink_metadata(p){
        Ok(m)=>{
            if !m.is_dir()||m.file_type().is_symlink(){return Err(format!("Unsafe mod asset directory: {}",p.display()))}
            #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return Err(format!("Reparse point refused: {}",p.display()))}}
        },
        Err(e) if e.kind()==std::io::ErrorKind::NotFound =>{if create{fs::create_dir(p).map_err(err)?;}},
        Err(e)=>return Err(err(e))
    }
    Ok(())
}
fn asset_path(root:&Path,rel:&str,create:bool)->Reply<PathBuf>{
    let relative=safe(rel)?;
    if relative.components().count()<2{return Err("Managed assets must be inside a mod subdirectory".into())}
    let mut dest=root.join("mods");ordinary_dir(&dest,create)?;
    let parent=relative.parent().ok_or("Missing asset parent")?;
    for part in parent.components(){dest.push(part.as_os_str());ordinary_dir(&dest,create)?;}
    dest.push(relative.file_name().ok_or("Missing asset filename")?);
    match fs::symlink_metadata(&dest){
        Ok(_)=>regular(&dest)?,
        Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{},
        Err(e)=>return Err(err(e))
    }
    Ok(dest)
}
fn write_asset_journal(root:&Path,owned:&BTreeMap<String,String>)->Reply<()>{
    let h=home(root);fs::create_dir_all(&h).map_err(err)?;
    let mut tmp=tempfile::NamedTempFile::new_in(&h).map_err(err)?;
    tmp.write_all(&serde_json::to_vec_pretty(owned).map_err(err)?).map_err(err)?;
    tmp.persist(asset_journal(root)).map_err(err)?;Ok(())
}
/// Some legacy payloads resolve data relative to the runner's own mods
/// directory. Copy only their data files, not executable proxies or DLLs.
/// Existing user files are never overwritten or claimed as ours.
fn reconcile_assets(root:&Path,desired:&BTreeMap<String,PathBuf>)->Reply<()>{
    let journal=asset_journal(root);
    let mut owned:BTreeMap<String,String>=if journal.exists(){
        regular(&journal)?;serde_json::from_slice(&fs::read(&journal).map_err(err)?).map_err(err)?
    }else{BTreeMap::new()};
    for (rel,hash) in &owned{
        if !id_ok(hash){return Err("Invalid managed asset journal".into())}
        asset_path(root,rel,false)?;
    }
    // Preflight all destinations before changing anything.
    let mut hashes=BTreeMap::new();
    for (rel,src) in desired{
        let hash=digest(src)?;
        let dst=asset_path(root,rel,false)?;
        if dst.exists(){
            let current=digest(&dst)?;
            if current!=hash && owned.get(rel)!=Some(&current){
                return Err(format!("Existing unmanaged mod asset differs: {}. Back it up or disable the conflicting mod.",dst.display()))
            }
        }
        hashes.insert(rel.clone(),hash);
    }
    // Remove files only when the exact recorded bytes are still present.
    // An externally edited file remains untouched even when the mod is disabled.
    for (rel,old) in owned.clone(){
        let dst=asset_path(root,&rel,false)?;
        if hashes.get(&rel)!=Some(&old)||!dst.exists(){
            if dst.exists()&&digest(&dst)?==old{fs::remove_file(&dst).map_err(err)?;}
            owned.remove(&rel);write_asset_journal(root,&owned)?;
        }
    }
    for (rel,src) in desired{
        let dst=asset_path(root,rel,true)?;
        if dst.exists(){
            if digest(&dst)?!=hashes[rel]{return Err(format!("Mod asset changed before install: {}",dst.display()))}
            continue
        }
        let mut tmp=tempfile::NamedTempFile::new_in(dst.parent().ok_or("Missing asset folder")?).map_err(err)?;
        std::io::copy(&mut fs::File::open(src).map_err(err)?,&mut tmp).map_err(err)?;
        if digest(tmp.path())?!=hashes[rel]{return Err("Mod asset source changed during copy".into())}
        tmp.persist_noclobber(&dst).map_err(err)?;
        owned.insert(rel.clone(),hashes[rel].clone());write_asset_journal(root,&owned)?;
    }
    Ok(())
}
fn defer_wardrobe(path:&Path,mixed:bool)->bool{
    mixed && path.file_name().is_some_and(|name|name.eq_ignore_ascii_case("villain-wear.dll"))
}
#[test]
fn wardrobe_only_deferred_in_mixed_profiles(){
    assert!(defer_wardrobe(Path::new("pkg/Villain-Wear.DLL"),true));
    assert!(!defer_wardrobe(Path::new("villain-wear.dll"),false));
    assert!(!defer_wardrobe(Path::new("other.dll"),true));
}
/// VISE from 0.7 on says it is ready only once its hook is in place; from those before, that is in its log.
fn hooked_when_ready(version:&str)->bool{
    let mut parts=version.trim().trim_start_matches('v').split(['.','-']).map(|n|n.parse::<u32>().ok());
    matches!((parts.next().flatten(),parts.next().flatten()),(Some(major),Some(minor)) if (major,minor)>=(0,7))
}
#[test]
fn vise_from_0_7_on_says_when_it_is_ready(){
    for v in ["0.7.0","v0.7.2","0.9.10","1.0.0","0.10.0-beta"]{assert!(hooked_when_ready(v),"{v}");}
    for v in ["0.6.9","0.5.0","","unknown"]{assert!(!hooked_when_ready(v),"{v}");}
}
/// Hands the enabled mods to the engine that `cmd` starts, whose folder in the install is `beside`.
pub(super) fn configure(root:&Path,beside:&str,cmd:&mut Command,allow:bool)->Reply<()>{
    cmd.env_remove("VOID_MOD_LAST").env_remove("VOID_VISE_LEGACY").env_remove("VOID_MOD_LIST").env_remove("VOID_MOD_VISE_ROOT").env_remove("VOID_MOD_TITLE_LIST");
    // Explicit manager owns the load list; no accidental legacy mods in benchmarks.
    cmd.env("LARP_NO_MODS","1");
    if !allow{return Ok(())}
    let entries=entries(root)?;
    let p=plan(root,&entries)?;
    let has_mods=!p.native.is_empty()||!p.title.is_empty()||!p.vise.is_empty();
    if !has_mods&&!asset_journal(root).exists(){return Ok(())}
    super::updater::no_running()?;
    let proxy=root.join(beside).join("xinput1_4.dll");
    if (!p.title.is_empty()||!p.vise.is_empty()) && proxy.exists(){
        return Err(format!("An unmanaged proxy already exists at {}. Rename it to xinput1_4.dll.disabled before using managed title or VISE mods.",proxy.display()))
    }
    reconcile_assets(root,&p.assets)?;
    if !has_mods{return Ok(())}
    let h=home(root);fs::create_dir_all(&h).map_err(err)?;
    // Same enabled set reuses its script data and logs rather than accumulating
    // a full copy of the optional framework on every launch.
    let mut hash=Sha256::new();hash.update(b"6.9.0"); // Preserve matching 6.9.0 profile data across the loader-only update.
    for m in entries.iter().filter(|m|m.enabled){hash.update(m.id.as_bytes());}
    // Include the resolved runtime bytes so a changed imported bundle cannot
    // reuse a profile containing an earlier version of a plugin.
    for (rel,from) in &p.vise{hash.update(rel.as_bytes());hash.update([0]);hash.update(digest(from)?.as_bytes());}
    let stage=h.join("profiles").join(format!("{:x}",hash.finalize()));
    prepare_profile(&stage,&p.vise)?;
    // Move only the standalone wardrobe plugin out of the early DLL list.
    // Preserve the imported path, dependencies, and single-mod behavior.
    let mixed=!p.title.is_empty() || !p.vise.is_empty();
    if !p.vise.is_empty() {
        let manifest=fs::read(stage.join("vise-bundle.json")).map_err(err)?;
        let modern=serde_json::from_slice::<serde_json::Value>(&manifest).ok()
            .is_some_and(|v|v["version"].as_str().is_some_and(hooked_when_ready));
        if !modern {cmd.env("VOID_VISE_LEGACY","1");}
    }
    let list=stage.join("native.txt");
    let mut file=tempfile::NamedTempFile::new_in(&stage).map_err(err)?;
    for dll in p.native {
        if defer_wardrobe(&dll,mixed) {
            cmd.env("VOID_MOD_LAST",&dll);
            continue
        }
        let line=dll.to_str().ok_or("Mod path is not Unicode")?;if line.contains(['\r','\n']){return Err("Invalid mod path".into())}writeln!(file,"{line}").map_err(err)?;}
    file.persist(&list).map_err(err)?;
    if !p.title.is_empty(){
        let late=stage.join("title.txt");let mut file=tempfile::NamedTempFile::new_in(&stage).map_err(err)?;
        for dll in p.title{let line=dll.to_str().ok_or("Title mod path is not Unicode")?;if line.contains(['\r','\n']){return Err("Invalid title mod path".into())}writeln!(file,"{line}").map_err(err)?;}
        file.persist(&late).map_err(err)?;cmd.env("VOID_MOD_TITLE_LIST",late);
        // Generic compatibility policy for title-aware detour plugins. The
        // optional engine sync recompiler owns some common native hook targets.
        // Leave those entry bytes to the plugin, without changing stock graphics
        // or other engine optimization groups. Only affects this modded process.
        cmd.env("LARP_RECOMP_SYNC","0");
    }
    if !p.vise.is_empty(){cmd.env("VOID_MOD_VISE_ROOT",&stage);}
    cmd.env("VOID_MOD_LIST",list);Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    pub(super) fn fixture(export:&[u8])->Vec<u8>{
        let mut b=vec![0u8;1024];b[..2].copy_from_slice(b"MZ");
        b[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        b[0x80..0x84].copy_from_slice(b"PE\0\0");
        b[0x84..0x86].copy_from_slice(&0x8664u16.to_le_bytes());
        b[0x86..0x88].copy_from_slice(&1u16.to_le_bytes());
        b[0x94..0x96].copy_from_slice(&240u16.to_le_bytes());
        b[0x98..0x9a].copy_from_slice(&0x20bu16.to_le_bytes());
        b[0x104..0x108].copy_from_slice(&16u32.to_le_bytes());
        b[0x108..0x10c].copy_from_slice(&0x1000u32.to_le_bytes());
        // One section: RVA 0x1000 -> file offset 0x200.
        b[0x194..0x198].copy_from_slice(&0x1000u32.to_le_bytes());
        b[0x198..0x19c].copy_from_slice(&0x200u32.to_le_bytes());
        b[0x19c..0x1a0].copy_from_slice(&0x200u32.to_le_bytes());
        b[0x218..0x21c].copy_from_slice(&1u32.to_le_bytes());
        b[0x220..0x224].copy_from_slice(&0x1040u32.to_le_bytes());
        b[0x240..0x244].copy_from_slice(&0x1050u32.to_le_bytes());
        b[0x250..0x250+export.len()].copy_from_slice(export);
        b
    }
    fn runtime_zip(root:&Path,name:&str)->PathBuf{
        let path=root.join(name);
        let mut z=zip::ZipWriter::new(fs::File::create(&path).unwrap());
        for (rel,bytes) in [
            ("runner/vise_core.dll",fixture(b"vise_core_bootstrap")),
            ("runner/xinput1_4.dll",b"proxy".to_vec()),
            ("runner/ViceHook.dll",b"compat".to_vec()),
            ("runner/vise-bundle.json",b"{}".to_vec()),
            ("runner/vise.ini",b"config".to_vec()),
            ("runner/profiles/1.0.2.1.json",b"{}".to_vec()),
            ("runner/profiles/natives.1.0.2.1.json",b"{}".to_vec()),
            ("runner/plugins/vise-luau.asi",fixture(b"vise_plugin_init")),
            ("runner/scripts/lib/test.luau",b"return 1".to_vec()),
            ("runner/sdk/luau/vise.d.luau",b"declare test: number".to_vec()),
        ]{
            z.start_file(rel,zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(&bytes).unwrap();
        }
        z.finish().unwrap();path
    }
    #[test] fn imported_runtime_is_the_only_provider_and_recovers_stale_profile(){
        let t=tempfile::tempdir().unwrap();
        let mut list=import(t.path(),&runtime_zip(t.path(),"bundle.zip")).unwrap();
        list[0].enabled=true;
        let p=plan(t.path(),&list).unwrap();
        assert!(p.native.is_empty());assert!(p.title.is_empty());
        assert!(p.vise.contains_key("vise_core.dll"));assert!(p.vise.contains_key("vicehook.dll"));
        assert!(!p.vise.keys().any(|k|k.contains("xinput1_4")||k.contains("vise.d.luau")));
        let stage=t.path().join("profile");
        prepare_profile(&stage,&p.vise).unwrap();
        fs::write(stage.join("vise.ini"),b"user setting").unwrap();
        prepare_profile(&stage,&p.vise).unwrap();
        assert_eq!(fs::read(stage.join("vise.ini")).unwrap(),b"user setting");
        fs::write(stage.join("plugins/vise-luau.asi"),b"stale").unwrap();
        prepare_profile(&stage,&p.vise).unwrap();
        assert_eq!(digest(&stage.join("plugins/vise-luau.asi")).unwrap(),digest(&p.vise["plugins/vise-luau.asi"]).unwrap());
        let archives:Vec<_>=fs::read_dir(t.path()).unwrap().flatten().filter(|e|e.file_name().to_string_lossy().starts_with("profile-recovered-")).collect();
        assert_eq!(archives.len(),1);
        assert_eq!(fs::read(archives[0].path().join("vise.ini")).unwrap(),b"user setting");
    }
    #[test] fn actual_vise_bundle_if_supplied(){
        let Some(path)=std::env::var_os("VOID_TEST_VISE_ARCHIVE") else {return};
        let t=tempfile::tempdir().unwrap();
        let mut list=import(t.path(),Path::new(&path)).unwrap();list[0].enabled=true;
        let p=plan(t.path(),&list).unwrap();
        let stage=t.path().join("profile");
        prepare_profile(&stage,&p.vise).unwrap();
        assert!(stage.join("vise_core.dll").exists());assert!(stage.join("plugins/vise-luau.asi").exists());
        assert!(!stage.join("xinput1_4.dll").exists());
    }
    #[test] fn title_abi_routes_without_proxy(){
        let t=tempfile::tempdir().unwrap();let id="a".repeat(64);
        let pkg=home(t.path()).join("packages").join(&id);
        fs::create_dir_all(pkg.join("bin")).unwrap();fs::create_dir_all(pkg.join("mods/sample")).unwrap();
        let payload=fixture(b"bbc_mod_init");let proxy=fixture(b"bbc_loader_active");
        assert!(pe_has_export(&payload,b"bbc_mod_init"));
        assert!(!pe_has_export(&payload,b"bbc_loader_active"));
        assert!(!pe_has_export(b"bbc_mod_init",b"bbc_mod_init"));
        fs::write(pkg.join("bin/bbc_mods.dll"),payload).unwrap();
        fs::write(pkg.join("bin/xinput1_4.dll"),proxy).unwrap();
        fs::write(pkg.join("mods/sample/data.json"),b"{}").unwrap();
        let m=ModEntry{id,name:"test".into(),enabled:true,files:vec!["bin/bbc_mods.dll".into(),"bin/xinput1_4.dll".into(),"mods/sample/data.json".into()],found:None};
        let p=plan(t.path(),&[m]).unwrap();assert!(p.native.is_empty());assert!(p.vise.is_empty());assert_eq!(p.title.len(),1);assert_eq!(p.assets.len(),1);
    }
    #[test] fn asset_ownership_never_deletes_user_files(){
        let t=tempfile::tempdir().unwrap();let src=t.path().join("source");fs::write(&src,b"data").unwrap();
        let desired=BTreeMap::from([("sample/asset.json".to_owned(),src)]);
        reconcile_assets(t.path(),&desired).unwrap();
        let dst=t.path().join("mods/sample/asset.json");
        assert!(dst.exists());reconcile_assets(t.path(),&BTreeMap::new()).unwrap();assert!(!dst.exists());
        fs::write(&dst,b"data").unwrap();reconcile_assets(t.path(),&desired).unwrap();
        reconcile_assets(t.path(),&BTreeMap::new()).unwrap();assert!(dst.exists());
        fs::write(&dst,b"user").unwrap();assert!(reconcile_assets(t.path(),&desired).is_err());assert_eq!(fs::read(&dst).unwrap(),b"user");
    }
    #[test] fn windows_archive_paths(){
        for p in ["../evil.dll","C:/evil.dll","a/../../evil.dll","a/CON.dll","a/foo.","//server/file","a/../file","a/hello:ads"]{assert!(safe(p).is_err(),"{p}")}
        assert!(safe("plugins/hello.asi").is_ok());
    }
    #[test] fn duplicate_shared_library_is_loaded_once(){
        let t=tempfile::tempdir().unwrap();
        let a=t.path().join("a.dll");let b=t.path().join("b.dll");
        fs::write(&a,b"shared").unwrap();fs::write(&b,b"shared").unwrap();
        let mut seen=BTreeMap::new();
        assert!(merge(&mut seen,"common.dll".into(),a).unwrap());
        assert!(!merge(&mut seen,"common.dll".into(),b.clone()).unwrap());
        fs::write(&b,b"different").unwrap();
        assert!(merge(&mut seen,"common.dll".into(),b).is_err());
    }
    #[test] fn source_zip_registers_but_cannot_activate(){
        let t=tempfile::tempdir().unwrap();
        let f=t.path().join("source.zip");
        let mut z=zip::ZipWriter::new(fs::File::create(&f).unwrap());
        for (path,body) in [("project/Cargo.toml","[package]"),("project/src/lib.rs","fn example() {}")] {
            z.start_file(path,zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(body.as_bytes()).unwrap();
        }
        z.finish().unwrap();
        let mut list=import(t.path(),&f).unwrap();
        assert_eq!(list.len(),1);assert!(!list[0].enabled);
        list[0].enabled=true;
        assert!(matches!(plan(t.path(),&list),Err(e) if e.contains("source-only")));
    }
    #[test] fn nested_release_zip_imports_and_routes_title_payload(){
        let t=tempfile::tempdir().unwrap();
        let f=t.path().join("release.zip");
        let mut z=zip::ZipWriter::new(fs::File::create(&f).unwrap());
        for (path,body) in [
            ("release/bin/bbc_mods.dll",fixture(b"bbc_mod_init")),
            ("release/bin/xinput1_4.dll",fixture(b"bbc_loader_active")),
            ("release/mods/sample/data.json",b"{}".to_vec()),
        ] {
            z.start_file(path,zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(&body).unwrap();
        }
        z.finish().unwrap();
        let mut list=import(t.path(),&f).unwrap();
        assert!(!list[0].enabled);list[0].enabled=true;
        let p=plan(t.path(),&list).unwrap();
        assert_eq!(p.title.len(),1);assert!(p.native.is_empty());assert!(p.vise.is_empty());
        assert!(p.assets.contains_key("sample/data.json"));
        let script=t.path().join("sample.luau");fs::write(&script,b"print('hello')").unwrap();
        let mut mixed=import(t.path(),&script).unwrap();
        for m in &mut mixed{m.enabled=true;}
        assert!(matches!(plan(t.path(),&mixed),Err(e) if e.contains("Missing VISE runtime")));
        let mut mixed=import(t.path(),&runtime_zip(t.path(),"bundle.zip")).unwrap();
        for m in &mut mixed{m.enabled=true;}
        let p=plan(t.path(),&mixed).unwrap();
        assert_eq!(p.title.len(),1);assert!(p.native.is_empty());
        assert!(p.vise.contains_key("scripts/sample.luau"));
        assert!(p.assets.contains_key("sample/data.json"));
    }
    #[test] fn external_release_archive_if_supplied(){
        let Some(path)=std::env::var_os("VOID_TEST_MOD_ARCHIVE") else {return};
        let t=tempfile::tempdir().unwrap();
        let mut list=import(t.path(),Path::new(&path)).unwrap();
        assert!(!list[0].enabled);list[0].enabled=true;
        let p=plan(t.path(),&list).unwrap();
        assert_eq!(p.title.len(),1);assert!(p.native.is_empty());assert!(p.vise.is_empty());
        assert!(!p.assets.is_empty());
    }
    #[test] fn import_defaults_disabled(){
        let t=tempfile::tempdir().unwrap();let f=t.path().join("hello.luau");fs::write(&f,b"print('hello')").unwrap();
        let list=import(t.path(),&f).unwrap(); assert_eq!(list.len(),1);assert!(!list[0].enabled);
        assert_eq!(import(t.path(),&f).unwrap().len(),1);assert!(plan(t.path(),&list).unwrap().vise.is_empty());
        let mut list=list;list[0].enabled=true;assert!(matches!(plan(t.path(),&list),Err(e) if e.contains("Missing VISE runtime")));
    }
}
