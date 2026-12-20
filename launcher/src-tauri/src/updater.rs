//! Native update planner and detached self-update worker. No Python at runtime.
use super::{err, Launcher, Reply};
use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::{BTreeMap, BTreeSet}, fs, io::{Read, Seek, SeekFrom, Write}, path::{Path, PathBuf}, process::Command, time::{Duration, Instant}};
use tauri::{AppHandle, State};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const API: &str = "https://api.github.com/repos/EhRabz/VOID";
const RAW: &str = "https://raw.githubusercontent.com/EhRabz/VOID/";
const MAX_FILE: u64 = 128 * 1024 * 1024;
const MAX_EXE: u64 = 512 * 1024 * 1024;
const MAX_TOTAL: u64 = 1024 * 1024 * 1024;
const MAGIC: &[u8;8] = b"VOIDPK01";
const PENDING: &str = ".void-update/pending";
const TX: &str = ".void-update/native-transaction";

fn hex(s: &str, n: usize) -> bool { s.len()==n && s.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)) }
fn version(s: &str) -> Reply<[u32;3]> {
    let p: Vec<_> = s.split('.').collect();
    if p.len()!=3 || p.iter().any(|v|v.is_empty() || (v.len()>1 && v.starts_with('0')) || !v.bytes().all(|c|c.is_ascii_digit())) {return Err("Invalid release version".into())}
    Ok([p[0].parse::<u32>().map_err(err)?,p[1].parse::<u32>().map_err(err)?,p[2].parse::<u32>().map_err(err)?])
}
fn public_manifest(v: &Value, wanted: &str) -> Reply<()> {
    if v["schema"].as_u64()!=Some(1){return Err("Unsupported update.json schema. Expected 1.".into())}
    if v["channel"].as_str()!=Some("stable"){return Err(format!("Unsupported update.json channel {}. Expected stable.",v["channel"]))}
    if v["release_series"].as_str()!=Some("public"){return Err("Release belongs to the private development series".into())}
    if v["version"].as_str()!=Some(wanted){return Err(format!("Release version mismatch. Expected {wanted}, found {} in update.json.",v["version"]))}
    version(wanted)?; Ok(())
}
fn client()->Reply<Client>{Client::builder().user_agent("VOID-Native-Updater").timeout(Duration::from_secs(120)).build().map_err(err)}
fn read_url(c:&Client,url:&str,limit:u64)->Reply<Vec<u8>>{
    let mut response=c.get(url).send().map_err(err)?.error_for_status().map_err(err)?;
    let mut data=Vec::new();
    (&mut response).take(limit+1).read_to_end(&mut data).map_err(err)?;
    if data.len() as u64>limit{return Err("Download exceeds limit".into())} Ok(data)
}
fn api(c:&Client,path:&str)->Reply<Value>{serde_json::from_slice(&read_url(c,&format!("{API}{path}"),16*1024*1024)?).map_err(err)}
fn raw(commit:&str,name:&str)->Reply<String>{
    if !hex(commit,40){return Err("Invalid Git commit".into())}
    let mut u=reqwest::Url::parse(RAW).map_err(err)?;
    {let mut p=u.path_segments_mut().map_err(|_|"Invalid raw URL".to_owned())?;p.pop_if_empty();p.push(commit);for part in name.split('/'){p.push(part);}}
    Ok(u.to_string())
}
fn sha256(data:&[u8])->String{format!("{:x}",Sha256::digest(data))}
fn file_sha256(path:&Path)->Reply<String>{
    let mut f=fs::File::open(path).map_err(err)?;let mut h=Sha256::new();let mut b=[0u8;65536];
    loop{let n=f.read(&mut b).map_err(err)?;if n==0{break}h.update(&b[..n]);}Ok(format!("{:x}",h.finalize()))
}
// Git object IDs are SHA-1 over the blob header and contents. Release executable
// authenticity/integrity is separately checked against GitHub's SHA-256 digest.
fn sha1(data:&[u8])->String{
    let mut padded=data.to_vec();let bits=(data.len() as u64)*8;
    padded.push(0x80);while padded.len()%64!=56{padded.push(0)}padded.extend_from_slice(&bits.to_be_bytes());
    let mut h=[0x67452301u32,0xefcdab89,0x98badcfe,0x10325476,0xc3d2e1f0];
    for block in padded.chunks_exact(64){
        let mut w=[0u32;80];for (i,b) in block.chunks_exact(4).enumerate(){w[i]=u32::from_be_bytes(b.try_into().unwrap())}
        for i in 16..80{w[i]=(w[i-3]^w[i-8]^w[i-14]^w[i-16]).rotate_left(1)}
        let [mut a,mut b,mut c,mut d,mut e]=h;
        for (i,&word) in w.iter().enumerate(){let (f,k)=match i{0..=19=>((b&c)|(!b&d),0x5a827999),20..=39=>(b^c^d,0x6ed9eba1),40..=59=>((b&c)|(b&d)|(c&d),0x8f1bbcdc),_=>(b^c^d,0xca62c1d6)};
            let t=a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(word);e=d;d=c;c=b.rotate_left(30);b=a;a=t;}
        for(i,v)in[a,b,c,d,e].into_iter().enumerate(){h[i]=h[i].wrapping_add(v)}
    }
    h.iter().map(|v|format!("{v:08x}")).collect::<Vec<_>>().join("")
}
fn git_blob(data:&[u8])->String{let mut b=format!("blob {}\0",data.len()).into_bytes();b.extend_from_slice(data);sha1(&b)}
fn safe(name:&str)->Reply<()>{
    if name.is_empty()||name.len()>240||name.starts_with('/')||name.contains('\\')||name.contains(':'){return Err("Unsafe update path".into())}
    for part in name.split('/'){
        let stem=part.split('.').next().unwrap_or("").to_ascii_uppercase();
        if part.is_empty()||part=="."||part==".."||part.ends_with('.')||part.ends_with(' ')||part.chars().any(|c|c.is_control()||"<>\"|?*".contains(c))||matches!(stem.as_str(),"CON"|"PRN"|"AUX"|"NUL"|"CONIN$"|"CONOUT$")||["COM","LPT"].iter().any(|p|stem.strip_prefix(*p).is_some_and(|n|n.len()==1&&n.as_bytes()[0].is_ascii_digit())){
            return Err(format!("Unsafe update path: {name}"))
        }
    }Ok(())
}
pub(super) fn checked(root:&Path,name:&str)->Reply<PathBuf>{
    safe(name)?;let mut p=root.to_path_buf();
    for part in name.split('/'){p.push(part);match fs::symlink_metadata(&p){
        Ok(m)=>{if m.file_type().is_symlink(){return Err(format!("Symlink: {}",p.display()))}
            #[cfg(windows)] {use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return Err(format!("Reparse point: {}",p.display()))}}
        },Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{},Err(e)=>return Err(err(e))}}
    Ok(p)
}
fn managed(name:&str)->bool{
    if matches!(name,"update.json"|"README.md"|"LICENSE"|"changelog.md"){return true}
    let p:Vec<_>=name.split('/').collect();let ext=name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    if p.first()==Some(&"setup"){return p.len()==2&&matches!(ext.as_str(),"py"|"ps1"|"json")&&name!="setup/engine.json"&&name!="setup/f10.json"&&name!="setup/update.py"&&!p[1].starts_with("test_")}
    p.first()==Some(&"bin")&&p.len()>=2&&name!="bin/larp.exe"&&matches!(ext.as_str(),"exe"|"dll"|"asi"|"luau"|"png"|"dxil"|"txt"|"ini"|"json"|"md"|"license"|"pdb"|"bin"|"views"|"interface")
}
#[derive(Clone)]struct Item{size:u64,digest:String,url:String}
impl Item{
    fn matches(&self,p:&Path)->Reply<bool>{
        if !p.is_file()||fs::metadata(p).map_err(err)?.len()!=self.size{return Ok(false)}
        Ok(if self.digest.len()==64{file_sha256(p)?==self.digest}else{git_blob(&fs::read(p).map_err(err)?)==self.digest})
    }
    fn download(&self,c:&Client,dst:&Path)->Reply<()>{
        let data=read_url(c,&self.url,self.size)?;
        if data.len() as u64!=self.size || (if self.digest.len()==64{sha256(&data)}else{git_blob(&data)})!=self.digest{return Err(format!("Digest mismatch: {}",dst.display()))}
        fs::create_dir_all(dst.parent().ok_or("Missing parent")?).map_err(err)?;fs::write(dst,data).map_err(err)
    }
}
struct Plan{v:String,token:String,files:BTreeMap<String,Item>}
fn release(c:&Client,selected:Option<&str>)->Reply<Option<Plan>>{
    let r=match selected {Some(v)=>{version(v)?;api(c,&format!("/releases/tags/{v}"))?},None=>api(c,"/releases/latest")?};
    let tag=r["tag_name"].as_str().ok_or("Missing release tag")?;
    let v=tag.strip_prefix('v').unwrap_or(tag);
    if selected.is_some_and(|s|s!=v){return Err("Release tag changed".into())}
    if selected.is_none()&&version(v)?<version(VERSION)?{return Ok(None)}
    if r["draft"].as_bool()!=Some(false)||r["prerelease"].as_bool()!=Some(false){return Err("Not a stable release".into())}
    let a:Vec<_>=r["assets"].as_array().ok_or("Missing assets")?.iter().filter(|a|a["name"].as_str()==Some("VOID.exe")).collect();
    if a.len()!=1{return Err("Release must contain exactly one VOID.exe".into())}
    let a=a[0];let digest=a["digest"].as_str().and_then(|s|s.strip_prefix("sha256:")).filter(|s|hex(s,64)).ok_or("Missing release SHA-256")?;
    let size=a["size"].as_u64().filter(|n|*n>0&&*n<=MAX_EXE).ok_or("Invalid release size")?;
    let url=format!("https://github.com/EhRabz/VOID/releases/download/{tag}/VOID.exe");
    if a["browser_download_url"].as_str()!=Some(url.as_str())||a["state"].as_str()!=Some("uploaded"){return Err("Invalid release asset".into())}
    // The release tag, not the potentially newer main branch, defines this binary's snapshot.
    let commit=api(c,&format!("/commits/{tag}"))?["sha"].as_str().ok_or("Missing release commit")?.to_owned();
    let manifest:Value=serde_json::from_slice(&read_url(c,&raw(&commit,"update.json")?,65536)?).map_err(err)?;
    public_manifest(&manifest,v)?;
    if !hex(&commit,40){return Err("Invalid release commit".into())}
    let tree=api(c,&format!("/git/commits/{commit}"))?["tree"]["sha"].as_str().filter(|s|hex(s,40)).ok_or("Invalid tree")?.to_owned();
    let tree=api(c,&format!("/git/trees/{tree}?recursive=1"))?;
    if tree["truncated"].as_bool()!=Some(false){return Err("Incomplete repository tree".into())}
    let mut files=BTreeMap::new();let mut seen=BTreeSet::new();let mut total=size;
    for row in tree["tree"].as_array().ok_or("Missing tree entries")?{
        let n=row["path"].as_str().ok_or("Missing path")?;
        if row["type"].as_str()==Some("tree")||!managed(n){continue}
        safe(n)?;
        if !seen.insert(n.to_ascii_lowercase())||row["type"].as_str()!=Some("blob")||!matches!(row["mode"].as_str(),Some("100644"|"100755")){return Err("Unsafe repository object".into())}
        let s=row["size"].as_u64().filter(|n|*n<=MAX_FILE).ok_or("Invalid file size")?;
        let hash=row["sha"].as_str().filter(|s|hex(s,40)).ok_or("Invalid blob digest")?;
        total=total.checked_add(s).ok_or("Size overflow")?;
        files.insert(n.to_owned(),Item{size:s,digest:hash.to_owned(),url:raw(&commit,n)?});
    }
    if total>MAX_TOTAL||files.len()>4000||!files.contains_key("update.json")||!files.contains_key("bin/SDL3.dll"){return Err("Incomplete or oversized runtime".into())}
    files.insert("VOID.exe".into(),Item{size,digest:digest.into(),url});
    let token=sha256(format!("{commit}:{v}:{digest}:{size}").as_bytes())[..40].to_owned();
    Ok(Some(Plan{v:v.into(),token,files}))
}

#[derive(Deserialize)]struct EngineMarker{version:String,binary:String,original:String}
struct Payload{marker:Vec<u8>,engine:Vec<u8>,original:Vec<u8>}
impl Payload{
    fn read(path:&Path,wanted:&str)->Reply<Self>{
        let mut f=fs::File::open(path).map_err(err)?;let size=f.metadata().map_err(err)?.len();
        if size<32||size>MAX_EXE{return Err("Invalid packed executable".into())}
        f.seek(SeekFrom::End(-32)).map_err(err)?;let mut tail=[0;32];f.read_exact(&mut tail).map_err(err)?;
        if &tail[24..]!=MAGIC{return Err("Missing embedded VOID engine. Run Build VOID.cmd and open the packed VOID.exe at the project root.".into())}
        let sizes=[u64::from_le_bytes(tail[0..8].try_into().unwrap()),u64::from_le_bytes(tail[8..16].try_into().unwrap()),u64::from_le_bytes(tail[16..24].try_into().unwrap())];
        if sizes[0]==0||sizes[0]>MAX_FILE||sizes[1]==0||sizes[1]>65536||sizes[2]==0||sizes[2]>MAX_FILE||sizes.iter().sum::<u64>()+32>=size{return Err("Invalid engine payload lengths".into())}
        f.seek(SeekFrom::End(-((sizes.iter().sum::<u64>()+32) as i64))).map_err(err)?;
        let mut engine=vec![0;sizes[0] as usize];let mut marker=vec![0;sizes[1] as usize];let mut original=vec![0;sizes[2] as usize];
        f.read_exact(&mut engine).map_err(err)?;f.read_exact(&mut marker).map_err(err)?;f.read_exact(&mut original).map_err(err)?;
        let m:EngineMarker=serde_json::from_slice(&marker).map_err(err)?;
        if m.version!=wanted||m.binary!=sha256(&engine)||m.original!=sha256(&original)||!engine.starts_with(b"MZ")||!original.starts_with(b"MZ"){return Err("Embedded engine integrity/version mismatch".into())}
        Ok(Self{marker,engine,original})
    }
    fn entries(&self,wanted:&str)->[(&'static str,&[u8]);3]{[("bin/larp.exe",&self.engine),("setup/engine.json",&self.marker),("setup/original/larp.exe",&self.original)]}
}
fn same_bytes(p:&Path,b:&[u8])->Reply<bool>{Ok(p.is_file()&&fs::metadata(p).map_err(err)?.len()==b.len() as u64&&file_sha256(p)?==sha256(b))}
pub(super)fn runtime_available(root:&Path)->bool{
    let read=(||->Reply<bool>{
        if !checked(root,"bin/larp.exe")?.is_file()||!checked(root,"bin/SDL3.dll")?.is_file()||!checked(root,"setup/original/larp.exe")?.is_file(){return Ok(false)}
        let p=checked(root,"setup/engine.json")?;
        let m:EngineMarker=serde_json::from_slice(&fs::read(p).map_err(err)?).map_err(err)?;
        Ok(m.version==VERSION&&hex(&m.binary,64)&&hex(&m.original,64))
    })();
    read.unwrap_or(false)
}
// Install the engine embedded in the executable actually being opened.
// A GitHub release is not required: a source checkout supplies its own
// runtime dependencies, or an existing installation supplies cached ones.
fn write_local(dst:&Path,bytes:&[u8])->Reply<()>{
    let parent=dst.parent().ok_or("Missing runtime parent")?;
    fs::create_dir_all(parent).map_err(err)?;
    let mut f=tempfile::NamedTempFile::new_in(parent).map_err(err)?;
    f.write_all(bytes).map_err(err)?;f.as_file().sync_all().map_err(err)?;
    f.persist(dst).map_err(err)?;Ok(())
}
fn checkout_files(root:&Path,dir:&str,out:&mut Vec<String>)->Reply<()>{
    let folder=checked(root,dir)?;
    if !folder.is_dir(){return Ok(())}
    for entry in fs::read_dir(folder).map_err(err)?{
        let entry=entry.map_err(err)?;
        let name=entry.file_name().into_string().map_err(|_|"Non-Unicode runtime path")?;
        let rel=format!("{dir}/{name}");
        // Do not carry forward a legacy bundled VISE directory when a user
        // extracts the new source release over an older checkout.
        if rel.eq_ignore_ascii_case("bin/void-mod-runtime"){continue}
        let path=checked(root,&rel)?;
        if path.is_dir(){if dir=="bin"||dir.starts_with("bin/"){checkout_files(root,&rel,out)?}}
        else if path.is_file()&&managed(&rel){out.push(rel);}
    }
    Ok(())
}
pub(super)fn prepare_current_runtime(root:&Path,exe:&Path)->Reply<()>{
    let payload=Payload::read(exe,VERSION)?;
    let entries=payload.entries(VERSION);
    let source=exe.parent().ok_or("Missing executable directory")?;
    // A complete matching checkout supplies DLLs, shaders and analysis
    // scripts. Do not trust an unrelated or older checkout's files.
    let checkout=source.join("Build VOID.cmd").is_file()&&source.join("setup/void_engine.py").is_file()
        &&source.join("launcher/package.json").is_file();
    let mut files=Vec::new();
    if checkout {
        // The packed engine and the local build marker identify this checkout.
        // Public release metadata belongs only to an explicit update request.
        for (n,b) in entries.iter(){if !same_bytes(&checked(source,n)?,b)?{return Err(format!("Source build output differs from packed executable: {n}. Rebuild VOID.exe."))}}
        checkout_files(source,"bin",&mut files)?;
        checkout_files(source,"setup",&mut files)?;
        for n in ["README.md","LICENSE","changelog.md"]{if checked(source,n)?.is_file(){files.push(n.into())}}
        if !files.iter().any(|n|n=="bin/SDL3.dll"){return Err("Source runtime is incomplete: SDL3.dll is missing.".into())}
    }
    if !checkout&&!checked(root,"bin/SDL3.dll")?.is_file(){
        // Missing dependencies are a real error, not a version restriction.
        // Let the UI offer an optional public release installation.
        return Ok(())
    }
    let mut changes=Vec::new();
    for n in files {
        let a=checked(source,&n)?;let b=checked(root,&n)?;
        if !b.is_file()||fs::metadata(&a).map_err(err)?.len()!=fs::metadata(&b).map_err(err)?.len()||file_sha256(&a)?!=file_sha256(&b)?{changes.push(n);}
    }
    let mut payload_changes=false;
    for (n,b) in entries.iter(){if !same_bytes(&checked(root,n)?,b)?{payload_changes=true;}}
    if changes.is_empty()&&!payload_changes{return Ok(())}
    no_running()?;
    let area=checked(root,".void-update")?;fs::create_dir_all(&area).map_err(err)?;
    let _lock=lock(root)?;
    if checked(root,PENDING)?.exists(){return Err("Finish the pending update before installing the current runtime.".into())}
    // Each write is atomic; install marker last. On interruption, reopening
    // the same executable will repair any missing or mismatched output.
    for n in changes {
        let a=checked(source,&n)?;let dst=checked(root,&n)?;
        let bytes=fs::read(a).map_err(err)?;
        if bytes.len() as u64>MAX_FILE{return Err(format!("Runtime file too large: {n}"))}
        write_local(&dst,&bytes)?;
    }
    for (n,b) in [entries[0],entries[2],entries[1]]{
        let dst=checked(root,n)?;
        if !same_bytes(&dst,b)?{write_local(&dst,b)?;}
    }
    if !runtime_available(root){return Err("Runtime preparation incomplete.".into())}
    Ok(())
}
#[tauri::command]pub(super)fn runtime_ready(state:State<Launcher>)->bool{runtime_available(&state.root)}
// Informational only. Never resolve a local tag, commit or manifest here.
// A download is planned separately after the user confirms the switch.
fn latest_notice(r:&Value, local:&str)->Reply<Value>{
    if r["draft"]!=false || r["prerelease"]!=false{return Err("No stable release available".into())}
    let tag=r["tag_name"].as_str().ok_or("Missing release tag")?;
    let remote=tag.strip_prefix('v').unwrap_or(tag);
    let newer=version(remote)?>version(local)?;
    let has_binary=r["assets"].as_array().is_some_and(|assets|{
        assets.iter().filter(|a|a["name"]=="VOID.exe" && a["state"]=="uploaded").count()==1
    });
    Ok(json!({"version":remote,"available":newer && has_binary}))
}
// Tags are numeric and validated before constructing this URL. The marker
// distinguishes the new public train even if older private tags still exist.
fn public_tag(c:&Client,tag:&str)->Reply<()>{
    let v=tag.strip_prefix('v').unwrap_or(tag);
    version(v)?;
    let data:Value=serde_json::from_slice(&read_url(c,&format!("{RAW}{tag}/update.json"),65536)?).map_err(err)?;
    public_manifest(&data,v)
}
fn check()->Reply<Value>{
    let c=Client::builder().user_agent("VOID-Native-Updater").timeout(Duration::from_secs(8)).build().map_err(err)?;
    let r=api(&c,"/releases/latest")?;
    let mut notice=latest_notice(&r,VERSION)?;
    if notice["available"]==true{
        let tag=r["tag_name"].as_str().ok_or("Missing release tag")?;
        // Private tags must never be offered as upgrades.
        if public_tag(&c,tag).is_err(){notice["available"]=json!(false);notice["version"]=json!(VERSION);}
    }
    Ok(notice)
}
#[derive(Serialize,Deserialize)]struct JournalItem{name:String,existed:bool}
fn allowed_install(n:&str)->bool{managed(n)||matches!(n,"VOID.exe"|"bin/larp.exe"|"setup/engine.json"|"setup/f10.json"|"setup/original/larp.exe")}
fn destination(root:&Path,launcher:&Path,name:&str)->Reply<PathBuf>{
    if name!="VOID.exe"{return checked(root,name)}
    if !launcher.is_absolute()||!launcher.extension().is_some_and(|e|e.to_string_lossy().eq_ignore_ascii_case("exe")){return Err("Invalid launcher path".into())}
    if let Ok(m)=fs::symlink_metadata(launcher){
        if !m.is_file()||m.file_type().is_symlink(){return Err("Invalid launcher destination".into())}
        #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return Err("Launcher is a reparse point".into())}}
    }
    Ok(launcher.to_path_buf())
}
// Stage executable replacement on its own volume; runtime files remain in LocalAppData.
fn replace_launcher(src:&Path,dst:&Path)->Reply<()>{
    let mut f=tempfile::NamedTempFile::new_in(dst.parent().ok_or("Missing launcher parent")?).map_err(err)?;
    std::io::copy(&mut fs::File::open(src).map_err(err)?,&mut f).map_err(err)?;
    f.as_file().sync_all().map_err(err)?;
    f.persist(dst).map_err(err)?;Ok(())
}
fn rollback(root:&Path,launcher:&Path,tx:&Path)->Reply<()>{
    let journal=checked(tx,"journal.json")?;
    if !journal.is_file(){return Ok(())}
    let items:Vec<JournalItem>=serde_json::from_slice(&fs::read(journal).map_err(err)?).map_err(err)?;
    let backup=checked(tx,"backup")?;
    for i in &items{if !allowed_install(&i.name){return Err("Invalid recovery journal".into())}if i.existed&&!checked(&backup,&i.name)?.is_file(){return Err("Missing recovery backup".into())}}
    for i in items.iter().rev(){let dst=destination(root,launcher,&i.name)?;if i.existed{
        fs::create_dir_all(dst.parent().ok_or("Missing parent")?).map_err(err)?;
        if i.name=="VOID.exe"{replace_launcher(&checked(&backup,&i.name)?,&dst)?;}else{fs::copy(checked(&backup,&i.name)?,dst).map_err(err)?;}
    }else if dst.is_file(){fs::remove_file(dst).map_err(err)?}}
    fs::write(checked(tx,"settled")?,b"rolled back").map_err(err)
}
fn install(root:&Path,launcher:&Path,tx:&Path,names:&[String])->Reply<()>{
    let stage=checked(tx,"stage")?;let backup=checked(tx,"backup")?;fs::create_dir_all(&backup).map_err(err)?;
    let mut items=Vec::new();
    for n in names{
        if !allowed_install(n){return Err("Invalid install path".into())}
        let dst=destination(root,launcher,n)?;let src=checked(&stage,n)?;
        if !src.is_file()||(dst.exists()&&!dst.is_file()){return Err(format!("Invalid destination: {n}"))}
        let existed=dst.is_file();if existed{let b=checked(&backup,n)?;fs::create_dir_all(b.parent().ok_or("Missing parent")?).map_err(err)?;fs::copy(&dst,b).map_err(err)?;}
        items.push(JournalItem{name:n.clone(),existed});
    }
    let journal=checked(tx,"journal.json")?;let mut f=fs::File::create(&journal).map_err(err)?;
    f.write_all(&serde_json::to_vec(&items).map_err(err)?).map_err(err)?;f.sync_all().map_err(err)?;drop(f);
    for i in &items{
        let result=(||->Reply<()>{let dst=destination(root,launcher,&i.name)?;fs::create_dir_all(dst.parent().ok_or("Missing parent")?).map_err(err)?;
            if i.name=="VOID.exe"{replace_launcher(&checked(&stage,&i.name)?,&dst)}else{fs::rename(checked(&stage,&i.name)?,dst).map_err(err)}})();
        if let Err(e)=result{rollback(root,launcher,tx)?;return Err(e)}
    }
    fs::write(checked(tx,"settled")?,b"installed").map_err(err)
}
fn process_list()->Reply<String>{
    let mut c=Command::new("tasklist.exe");c.args(["/FO","CSV","/NH"]);
    #[cfg(windows)]{use std::os::windows::process::CommandExt;c.creation_flags(0x08000000);}
    let o=c.output().map_err(err)?;if !o.status.success(){return Err("Could not inspect running processes".into())}Ok(String::from_utf8_lossy(&o.stdout).into_owned())
}
fn processes()->Reply<Vec<(String,u32)>>{
    Ok(process_list()?.lines().filter_map(|l|{let mut p=l.split(',');let n=p.next()?.trim_matches('"').to_ascii_lowercase();let id=p.next()?.trim_matches('"').parse().ok()?;Some((n,id))}).collect())
}
fn wait_parent(pid:u32)->Reply<()>{
    let end=Instant::now()+Duration::from_secs(45);
    while processes()?.iter().any(|(_,id)|*id==pid){if Instant::now()>end{return Err("Launcher did not close".into())}std::thread::sleep(Duration::from_millis(300));}Ok(())
}
pub(super) fn no_running()->Reply<()>{
    if processes()?.iter().any(|(n,p)|*p!=std::process::id()&&matches!(n.as_str(),"void.exe"|"larp.exe"|"void-update-worker.exe")){return Err("Close other VOID and game instances before updating".into())}Ok(())
}
fn lock(root:&Path)->Reply<fs::File>{
    let p=checked(root,".void-update/native.lock")?;let mut o=fs::OpenOptions::new();o.create(true).read(true).write(true);
    #[cfg(windows)]{use std::os::windows::fs::OpenOptionsExt;o.share_mode(0);}
    o.open(p).map_err(|e|format!("Updater already active or lock unavailable: {e}"))
}
#[cfg(windows)]fn console_open(){
    #[link(name="kernel32")]unsafe extern "system"{fn AllocConsole()->i32;fn SetConsoleTitleW(title:*const u16)->i32;}
    let t:Vec<u16>="VOID update / runtime installation".encode_utf16().chain(Some(0)).collect();
    unsafe{AllocConsole();SetConsoleTitleW(t.as_ptr());}
}
#[cfg(not(windows))]fn console_open(){}
#[cfg(windows)]fn console_line(s:&str){
    #[link(name="kernel32")]unsafe extern "system"{fn GetStdHandle(which:u32)->*mut std::ffi::c_void;fn WriteConsoleW(handle:*mut std::ffi::c_void,buffer:*const u16,count:u32,written:*mut u32,reserved:*mut std::ffi::c_void)->i32;}
    let t:Vec<u16>=format!("{s}\r\n").encode_utf16().collect();let mut written=0;
    unsafe{let h=GetStdHandle((-11i32)as u32);if !h.is_null()&&h as isize != -1{WriteConsoleW(h,t.as_ptr(),t.len() as u32,&mut written,std::ptr::null_mut());}}
}
#[cfg(not(windows))]fn console_line(s:&str){eprintln!("{s}")}
fn log(root:&Path,s:&str){console_line(s);if let Ok(p)=checked(root,".void-update/last-update.log"){if let Ok(mut f)=fs::OpenOptions::new().create(true).append(true).open(p){let _=writeln!(f,"{s}");}}}
#[derive(Serialize,Deserialize)]struct Pending{schema:u32,launcher:PathBuf}
fn read_pending(root:&Path)->Reply<Pending>{
    let p:Pending=serde_json::from_slice(&fs::read(checked(root,PENDING)?).map_err(err)?).map_err(err)?;
    if p.schema!=2{return Err("Unknown pending update format".into())}
    destination(root,&p.launcher,"VOID.exe")?;Ok(p)
}
fn apply(root:&Path,target:&str,token:&str,pid:u32)->Reply<()>{
    let launcher=read_pending(root)?.launcher;
    let launcher=launcher.as_path();
    let _lock=lock(root)?;let pending=checked(root,PENDING)?;
    if read_pending(root)?.launcher.as_path()!=launcher{return Err("Pending launcher changed".into())}
    let tx=checked(root,TX)?;
    if tx.exists(){return Err("Previous transaction needs recovery".into())}
    let result=(||->Reply<()>{
        wait_parent(pid)?;no_running()?;
        let c=client()?;let p=match release(&c,Some(target)){Ok(Some(p)) if p.token==token=>p,_=>release(&c,None)?.ok_or("No compatible release")?};
        if p.v!=target||p.token!=token{return Err("Release changed; check again".into())}
        if tx.exists(){return Err("Previous transaction needs recovery".into())}
        let stage=checked(&tx,"stage")?;fs::create_dir_all(&stage).map_err(err)?;
        let mut names=Vec::new();
        for(n,i)in &p.files{if !i.matches(&destination(root,launcher,n)?)?{log(root,&format!("Downloading {n}"));i.download(&c,&checked(&stage,n)?)?;names.push(n.clone())}}
        let exe=if names.iter().any(|n|n=="VOID.exe"){checked(&stage,"VOID.exe")?}else{launcher.to_path_buf()};
        let payload=Payload::read(&exe,target)?;
        for(n,b)in payload.entries(target){if !same_bytes(&checked(root,n)?,b)?{let d=checked(&stage,n)?;fs::create_dir_all(d.parent().ok_or("Missing parent")?).map_err(err)?;fs::write(d,b).map_err(err)?;names.push(n.into())}}
        names.sort_by_key(|n|n=="VOID.exe");no_running()?;install(root,launcher,&tx,&names)?;
        log(root,&format!("VOID {target} installed: {} changed files",names.len()));Ok(())
    })();
    let unsettled=checked(&tx,"journal.json")?.exists()&&!checked(&tx,"settled")?.exists();
    if !unsettled{
        if tx.exists(){fs::remove_dir_all(&tx).map_err(err)?}
        fs::remove_file(&pending).map_err(err)?;
    }
    result?;
    Command::new(launcher).current_dir(root).spawn().map_err(err)?;Ok(())
}
fn recover(root:&Path,launcher:&Path)->Reply<()>{
    let _lock=lock(root)?;no_running()?;
    let p=checked(root,PENDING)?;
    if read_pending(root)?.launcher.as_path()!=launcher{return Err("Run recovery from the original launcher location".into())}
    let tx=checked(root,TX)?;
    if tx.exists(){if !checked(&tx,"settled")?.exists(){rollback(root,launcher,&tx)?}fs::remove_dir_all(tx).map_err(err)?}
    fs::remove_file(p).map_err(err)?;log(root,"Recovery complete.");Ok(())
}
#[cfg(windows)]pub(super) fn message(s:&str){
    #[link(name="user32")]unsafe extern "system"{fn MessageBoxW(hwnd:*mut std::ffi::c_void,text:*const u16,caption:*const u16,kind:u32)->i32;}
    let a:Vec<u16>=s.encode_utf16().chain(Some(0)).collect();let b:Vec<u16>="VOID updater".encode_utf16().chain(Some(0)).collect();
    unsafe{MessageBoxW(std::ptr::null_mut(),a.as_ptr(),b.as_ptr(),0x10);}
}
#[cfg(not(windows))]pub(super) fn message(s:&str){eprintln!("{s}")}
pub(super)fn startup_pending(root:&Path)->bool{
    if checked(root,PENDING).is_ok_and(|p|p.exists()){
        message("VOID update in progress or interrupted. If the updater is no longer running, close all VOID instances and run VOID.exe --void-recover.");
        return true
    }
    if let Ok(p)=checked(root,".void-update/void-update-worker.exe"){let _=fs::remove_file(p);}
    false
}
pub(super)fn worker_mode()->bool{
    let a:Vec<_>=std::env::args().collect();
    let result=match a.get(1).map(String::as_str){
        Some("--void-update-worker") if a.len()==6=>{console_open();let root=match super::storage::root(){Ok(p) if p==PathBuf::from(&a[2])=>p,_=>{message("Invalid VOID runtime directory");return true}};log(&root,"Preparing verified VOID runtime installation...");let r=a[5].parse::<u32>().map_err(err).and_then(|pid|apply(&root,&a[3],&a[4],pid));if let Err(e)=&r{log(&root,e)}r},
        Some("--void-recover")=>super::storage::root().and_then(|root|std::env::current_exe().map_err(err).and_then(|p|recover(&root,&p))),
        _=>return false
    };
    if let Err(e)=result{message(&format!("{e}\nSee .void-update/last-update.log. If an update is interrupted, run VOID.exe --void-recover after closing all instances."))}
    true
}
#[tauri::command]pub(super)async fn release_list()->Reply<Value>{
    tauri::async_runtime::spawn_blocking(move||->Reply<Value>{
        let c=client()?;let mut out=Vec::new();
        for page in 1..=10 {
            let data=api(&c,&format!("/releases?per_page=100&page={page}"))?;
            let rows=data.as_array().ok_or("Invalid release list")?;
            for r in rows {
                if r["draft"].as_bool()!=Some(false)||r["prerelease"].as_bool()!=Some(false){continue}
                let Some(tag)=r["tag_name"].as_str() else{continue};let Ok(v)=version(tag) else{continue};
                if public_tag(&c,tag).is_err(){continue}
                let assets=r["assets"].as_array().ok_or("Missing release assets")?;
                let files:Vec<_>=assets.iter().filter(|a|a["name"].as_str()==Some("VOID.exe")).collect();
                let reason=if files.len()!=1{"No compiled VOID.exe"}
                else if !files[0]["digest"].as_str().and_then(|s|s.strip_prefix("sha256:")).is_some_and(|s|hex(s,64)){"Missing verified digest"}
                else if files[0]["state"].as_str()!=Some("uploaded")||!files[0]["size"].as_u64().is_some_and(|n|n>0&&n<=MAX_EXE){"Invalid release asset"}
                else{""};
                out.push((v,json!({"version":tag,"installable":reason.is_empty(),"reason":reason,"current":tag==VERSION})));
            }
            if rows.len()<100{break}
        }
        out.sort_by(|a,b|b.0.cmp(&a.0));Ok(json!(out.into_iter().map(|(_,v)|v).collect::<Vec<_>>()))
    }).await.map_err(err)?
}
#[tauri::command]pub(super)async fn release_plan(version:String,latest:Option<bool>)->Reply<Value>{
    tauri::async_runtime::spawn_blocking(move||->Reply<Value>{
        let c=client()?;
        let selected=if latest==Some(true){None}else{Some(version.as_str())};
        let p=release(&c,selected)?.ok_or("No compatible release")?;
        if p.v!=version{return Err("The latest GitHub release changed. Check again before installing.".into())}
        Ok(json!({"version":p.v,"commit":p.token,"available":true}))
    }).await.map_err(err)?
}
#[tauri::command]pub(super)async fn update_check()->Reply<Value>{
    tauri::async_runtime::spawn_blocking(check).await.map_err(err)?
}
#[tauri::command]pub(super)fn update_install(app:AppHandle,state:State<Launcher>,version:String,commit:String)->Reply<()>{
    let mut child=state.child.lock().map_err(err)?;
    if let Some(p)=child.as_mut(){if p.try_wait().map_err(err)?.is_none(){return Err("Stop the game before updating".into())}}
    self::version(&version)?;
    if !hex(&commit,40){return Err("Invalid update target".into())}
    let root=&state.root;let area=checked(root,".void-update")?;fs::create_dir_all(&area).map_err(err)?;
    let launcher=std::env::current_exe().map_err(err)?;let record=serde_json::to_vec(&Pending{schema:2,launcher:launcher.clone()}).map_err(err)?;
    let pending=checked(root,PENDING)?;let mut f=fs::OpenOptions::new().create_new(true).write(true).open(&pending).map_err(|_|"Another update is pending".to_owned())?;
    if let Err(e)=f.write_all(&record).and_then(|_|f.sync_all()){drop(f);let _=fs::remove_file(&pending);return Err(err(e))}drop(f);
    let result=(||->Reply<()>{
        let worker=checked(root,".void-update/void-update-worker.exe")?;
        fs::copy(&launcher,&worker).map_err(err)?;
        Command::new(worker).arg("--void-update-worker").arg(root).arg(&version).arg(&commit).arg(std::process::id().to_string()).current_dir(root).spawn().map_err(err)?;
        Ok(())
    })();
    if let Err(e)=result{let _=fs::remove_file(pending);return Err(e)}
    drop(child);app.exit(0);Ok(())
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]
    fn notices_accept_unpublished_local_versions(){
        for (tag,offer) in [("5.9.9",false),("6.0.0",false),("v6.0.1",true),("10.0.0",true)]{
            let remote=json!({"draft":false,"prerelease":false,"tag_name":tag,
                              "assets":[{"name":"VOID.exe","state":"uploaded"}]});
            let notice=latest_notice(&remote,"6.0.0").unwrap();
            assert_eq!(notice["available"],offer);
            assert_eq!(notice["version"],tag.trim_start_matches('v'));
            assert!(notice.get("commit").is_none());
        }
        let no_binary=json!({"draft":false,"prerelease":false,"tag_name":"7.0.0","assets":[]});
        assert_eq!(latest_notice(&no_binary,"6.0.0").unwrap()["available"],false);
        assert!(latest_notice(&Value::Null,"6.0.0").is_err());
    }
    #[test]
    fn public_download_still_requires_matching_release(){
        let mut data=json!({"schema":1,"version":"4.1.2","channel":"stable","release_series":"public"});
        public_manifest(&data,"4.1.2").unwrap();
        let public=json!({"schema":1,"version":"1.0.0","channel":"stable","release_series":"public"});
        public_manifest(&public,"1.0.0").unwrap();
        let private=json!({"schema":1,"version":"8.5.9","channel":"stable"});
        assert!(public_manifest(&private,"8.5.9").is_err());
        assert!(version("1.0.1").unwrap()>version("1.0.0").unwrap());
        assert!(public_manifest(&data,"4.1.1").is_err());
        data["channel"]=json!("experimental");
        assert!(public_manifest(&data,"4.1.2").unwrap_err().contains("channel"));
        data["channel"]=json!("stable");
        data["schema"]=json!(2);
        assert!(public_manifest(&data,"4.1.2").unwrap_err().contains("schema"));
    }
    #[test]
    fn private_checkout_needs_only_the_local_payload(){
        let dir=tempfile::tempdir().unwrap();
        let src=dir.path().join("src");
        let root=dir.path().join("cache");
        let exe=src.join("VOID.exe");
        let engine=b"MZlocal";
        let original=b"MZoriginal";
        let marker=serde_json::to_vec(&json!({"version":VERSION,"binary":sha256(engine),"original":sha256(original)})).unwrap();
        let mut packed=b"MZlauncher".to_vec();
        let parts:[&[u8];3]=[engine,&marker,original];
        for bytes in parts {packed.extend_from_slice(bytes);}
        for bytes in parts {packed.extend_from_slice(&(bytes.len() as u64).to_le_bytes());}
        packed.extend_from_slice(MAGIC);
        for rel in ["Build VOID.cmd","launcher/package.json","setup/void_engine.py","bin/SDL3.dll"]{
            write_local(&src.join(rel),b"local").unwrap();
        }
        write_local(&exe,&packed).unwrap();
        let payload=Payload::read(&exe,VERSION).unwrap();
        for (name,data) in payload.entries(VERSION){
            write_local(&src.join(name),data).unwrap();
            write_local(&root.join(name),data).unwrap();
        }
        for rel in ["setup/void_engine.py","bin/SDL3.dll"]{
            write_local(&root.join(rel),b"local").unwrap();
        }
        // Already installed, so no process inspection is necessary.
        prepare_current_runtime(&root,&exe).unwrap();
        write_local(&src.join("update.json"),b"invalid old metadata").unwrap();
        write_local(&root.join("update.json"),b"unrelated").unwrap();
        prepare_current_runtime(&root,&exe).unwrap();
        assert_eq!(fs::read(root.join("update.json")).unwrap(),b"unrelated");
        write_local(&src.join("bin/larp.exe"),b"MZwrong").unwrap();
        assert!(prepare_current_runtime(&root,&exe).unwrap_err().contains("bin/larp.exe"));
    }
    #[test]fn hashes(){assert_eq!(sha1(b"abc"),"a9993e364706816aba3e25717850c26c9cd0d89d");assert_eq!(git_blob(b"hello"),"b6fc4c620b67d95f953a5c1c1230aaab5db5a1b0");}
    #[test]fn paths(){for n in ["../a","bin/CON.txt","bin/a\\b","bin/a.","C:/foo"]{assert!(safe(n).is_err())}assert!(safe("bin/SDL3.dll").is_ok());assert!(!managed("launcher/settings.json"));}
    #[test]fn versions(){assert!(version("3.10.0").unwrap()>version("3.9.9").unwrap());assert!(version("3.03.2").is_err());}
}
