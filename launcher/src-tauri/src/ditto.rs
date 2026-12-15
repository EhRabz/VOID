//! Pinned, isolated DittoSR runtime; never execute the upstream installer.
use super::{err,Reply};
use std::{fs,io::{Cursor,Read,Write},path::{Path,PathBuf},time::Duration};
use sha2::{Digest,Sha256};
use tauri::{AppHandle,Emitter};
const URL:&str="https://github.com/Vancete/DittoSR/releases/download/v0.7.1/DittoSR.zip";
const SHA:&str="bcae6a9dfb095b5c3a081d7eed49c80cc336a80bcab0cc16aa1fa32f28b3cee2";
const SIZE:usize=4637934;
const MAX:u64=32*1024*1024;
fn verified(b:&[u8])->bool{b.len()==SIZE&&format!("{:x}",Sha256::digest(b))==SHA}
fn publish(path:&Path,b:&[u8])->Reply<()>{
 let parent=path.parent().ok_or("Invalid DittoSR path")?;
 fs::create_dir_all(parent).map_err(err)?;
 let mut tmp=tempfile::NamedTempFile::new_in(parent).map_err(err)?;
 tmp.write_all(b).map_err(err)?;tmp.as_file().sync_all().map_err(err)?;
 tmp.persist(path).map_err(err)?;Ok(())
}
fn entry(zip:&mut zip::ZipArchive<Cursor<Vec<u8>>>,name:&str)->Reply<Vec<u8>>{
 let mut e=zip.by_name(name).map_err(err)?;
 let n=e.size();if n==0||n>MAX{return Err(format!("Invalid DittoSR entry size: {name}"))}
 let mut b=Vec::new();(&mut e).take(n+1).read_to_end(&mut b).map_err(err)?;
 if b.len() as u64!=n{return Err("Incomplete DittoSR entry".into())}Ok(b)
}
fn progress(app:&AppHandle,msg:&str){let _=app.emit("void-launch-progress",msg);let _=app.emit("void-log",format!("[VOID] {msg}"));}
pub(super) fn prepare(root:&Path,app:&AppHandle)->Reply<PathBuf>{
 let dir=super::updater::checked(root,"bin/dittosr-0.7.1")?;
 let archive=super::updater::checked(root,"tools/dittosr-0.7.1.zip")?;
 let dll=super::updater::checked(root,"bin/dittosr-0.7.1/amd_fidelityfx_dx12.dll")?;
 let ini=super::updater::checked(root,"bin/dittosr-0.7.1/dittosr.ini")?;
 let bytes=match fs::read(&archive){Ok(b) if verified(&b)=>b,_=>{
  progress(app,"Downloading DittoSR 0.7.1…");
  let mut response=reqwest::blocking::Client::builder().user_agent("VOID/3.5.0").timeout(Duration::from_secs(120)).build().map_err(err)?.get(URL).send().map_err(err)?.error_for_status().map_err(err)?;
  let mut b=Vec::new();(&mut response).take(SIZE as u64+1).read_to_end(&mut b).map_err(err)?;
  if !verified(&b){return Err("DittoSR package size or SHA-256 mismatch; launch cancelled.".into())}
  publish(&archive,&b)?;b
 }};
 let mut zip=zip::ZipArchive::new(Cursor::new(bytes)).map_err(err)?;
 let b=entry(&mut zip,"DittoSR/build/amd_fidelityfx_dx12.dll")?;
 if !super::sm610::valid_pe(&b,true){return Err("DittoSR runtime is not an x64 DLL".into())}
 if fs::read(&dll).ok().as_deref()!=Some(b.as_slice()){publish(&dll,&b)?;}
 if !ini.is_file(){publish(&ini,&entry(&mut zip,"DittoSR/dittosr.ini")?)?;}
 for name in ["LICENSE","THIRD-PARTY-NOTICES.md"]{
  let p=super::updater::checked(root,&format!("bin/dittosr-0.7.1/{name}"))?;
  let b=entry(&mut zip,&format!("DittoSR/{name}"))?;if fs::read(&p).ok().as_deref()!=Some(b.as_slice()){publish(&p,&b)?;}
 }
 progress(app,"DittoSR 0.7.1 runtime verified and ready.");
 Ok(dir)
}
