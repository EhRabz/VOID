//! Optional SDK/compiler installation. No global Windows changes or driver installation.
use super::{err, Reply};
use std::{fs, io::{Read,Write,Cursor}, path::Path, process::{Command,Stdio},time::Duration};
use sha2::{Digest,Sha256};
use tauri::{AppHandle,Emitter};
const SDK:&str="https://api.nuget.org/v3-flatcontainer/microsoft.direct3d.d3d12/1.621.0/microsoft.direct3d.d3d12.1.621.0.nupkg";
const DXC:&str="https://github.com/microsoft/DirectXShaderCompiler/releases/download/v1.10.2611/dxc_2026_11_26.zip";
const DXC_SHA:&str="c3a3a2ae487b80907671eb2b141749a875fe316f50de228d1bf20eb96374f113";
const MAX:u64=128*1024*1024;
fn quiet(c:&mut Command)->&mut Command{
 #[cfg(windows)]{use std::os::windows::process::CommandExt;c.creation_flags(0x08000000);}
 c.stdin(Stdio::null())
}
fn progress(app:&AppHandle,msg:&str){let _=app.emit("void-launch-progress",msg);let _=app.emit("void-log",format!("[VOID] {msg}"));}
fn download(url:&str)->Reply<Vec<u8>>{
 let client=reqwest::blocking::Client::builder().user_agent("VOID-SM610/3.5.0").timeout(Duration::from_secs(180)).build().map_err(err)?;
 let mut res=client.get(url).send().map_err(err)?.error_for_status().map_err(err)?;
 let mut bytes=Vec::new();(&mut res).take(MAX+1).read_to_end(&mut bytes).map_err(err)?;
 if bytes.is_empty()||bytes.len() as u64>MAX{return Err("SDK/compiler download exceeds size limit or is empty".into())}
 Ok(bytes)
}
pub(super) fn valid_pe(bytes:&[u8],dll:bool)->bool{
 if bytes.get(..2)!=Some(&b"MZ"[..]){return false}
 let Some(off)=bytes.get(60..64).and_then(|v|<[u8;4]>::try_from(v).ok()).map(u32::from_le_bytes) else{return false};
 let off=off as usize;
 bytes.get(off..off.saturating_add(6))==Some(&b"PE\0\0\x64\x86"[..]) &&
 bytes.get(off.saturating_add(22)..off.saturating_add(24)).is_some_and(|v|(u16::from_le_bytes([v[0],v[1]])&0x2000!=0)==dll)
}
fn extract(zip:&mut zip::ZipArchive<Cursor<Vec<u8>>>,name:&str,path:&Path)->Reply<()>{
 let mut entry=zip.by_name(name).map_err(|e|format!("Missing {name} in official package: {e}"))?;
 let len=entry.size();if len==0||len>MAX{return Err("Invalid package entry size".into())}
 let mut bytes=Vec::new();(&mut entry).take(len+1).read_to_end(&mut bytes).map_err(err)?;
 if bytes.len() as u64!=len||!valid_pe(&bytes,name.ends_with(".dll")){return Err(format!("Invalid x64 PE: {name}"))}
 let parent=path.parent().ok_or("Invalid dependency path")?;fs::create_dir_all(parent).map_err(err)?;
 let mut f=tempfile::NamedTempFile::new_in(parent).map_err(err)?;f.write_all(&bytes).map_err(err)?;f.as_file().sync_all().map_err(err)?;
 f.persist(path).map_err(err)?;Ok(())
}
// Resolve the complete x64 compiler trio from a single directory, regardless of
// the official archive's outer prefix or directory order. Never extract arbitrary paths.
fn dxc_directory(paths:&[String])->Reply<String>{
 let normalized:Vec<String>=paths.iter().map(|p|p.replace('\\',"/").to_ascii_lowercase()).collect();
 let mut dirs:Vec<String>=normalized.iter().filter_map(|p|p.strip_suffix("/dxc.exe"))
  .filter(|d|d.split('/').any(|part|matches!(part,"x64"|"amd64"|"x86_64")))
  .filter(|d|["dxcompiler.dll","dxil.dll"].iter().all(|n|normalized.contains(&format!("{d}/{n}"))))
  .map(str::to_owned).collect();
 dirs.sort();dirs.dedup();
 if dirs.len()==1{return Ok(dirs.remove(0))}
 Err(format!("Expected one complete x64 DXC directory, found {}. Compiler entries: {}",dirs.len(),normalized.iter().filter(|p|p.ends_with("/dxc.exe")).cloned().collect::<Vec<_>>().join(", ")))
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test] fn resolves_nested_and_reordered_layouts(){
  for dir in ["bin/x64","x64/bin","release/bin/x64","bin/AMD64"]{
   let paths=["dxc.exe","dxcompiler.dll","dxil.dll"].map(|n|format!("{dir}/{n}"));
   assert_eq!(dxc_directory(&paths).unwrap(),dir.to_ascii_lowercase());
  }
 }
 #[test] fn refuses_incomplete_or_wrong_architecture(){
  assert!(dxc_directory(&["bin/x64/dxc.exe".into()]).is_err());
  assert!(dxc_directory(&["bin/arm64/dxc.exe".into(),"bin/arm64/dxcompiler.dll".into(),"bin/arm64/dxil.dll".into()]).is_err());
 }
}
fn signed_microsoft(path:&Path)->Reply<()>{
 // Authenticode validation uses Windows trust policy. No unsigned SDK DLL is activated.
 let out=quiet(Command::new("powershell.exe").args(["-NoProfile","-NonInteractive","-Command",
  "$s=Get-AuthenticodeSignature -LiteralPath $env:VOID_VERIFY_FILE; if ($s.Status -eq 'Valid' -and $s.SignerCertificate.Subject -match 'Microsoft Corporation') {exit 0} else {Write-Output $s.Status;exit 1}"]).env("VOID_VERIFY_FILE",path)).output().map_err(err)?;
 if !out.status.success(){return Err(format!("Microsoft SDK signature verification failed: {}",String::from_utf8_lossy(&out.stdout)))}
 Ok(())
}
fn valid_dxc(path:&Path)->Reply<()>{
 let dir=tempfile::tempdir().map_err(err)?;let src=dir.path().join("probe.hlsl");let dst=dir.path().join("probe.dxil");
 fs::write(&src,b"[numthreads(1,1,1)] void main() {}").map_err(err)?;
 let o=quiet(Command::new(path).args(["-nologo","-T","cs_6_10","-E","main","-Fo"]).arg(&dst).arg(&src)).output().map_err(err)?;
 if !o.status.success()||!fs::read(&dst).is_ok_and(|v|v.starts_with(b"DXBC")){return Err(format!("DXC cannot compile SM 6.10: {}",String::from_utf8_lossy(&o.stderr)))}
 Ok(())
}
pub(super) fn prepare(root:&Path,app:&AppHandle)->Reply<String>{
 let sdk=super::updater::checked(root,"bin/D3D12-621")?;
 let tools=super::updater::checked(root,"tools/dxc-1.10.2611/bin/x64")?;
 let core=super::updater::checked(root,"bin/D3D12-621/D3D12Core.dll")?;
 let dxc=super::updater::checked(root,"tools/dxc-1.10.2611/bin/x64/dxc.exe")?;
 for name in ["dxcompiler.dll","dxil.dll"]{super::updater::checked(root,&format!("tools/dxc-1.10.2611/bin/x64/{name}"))?;}
 // Stage and validate all required files before publishing them. A failed run is retryable.
 if !core.is_file()||signed_microsoft(&core).is_err(){
  progress(app,"Downloading Microsoft Agility SDK 1.621.0…");
  let stage=tempfile::tempdir_in(root).map_err(err)?;
  let mut zip=zip::ZipArchive::new(Cursor::new(download(SDK)?)).map_err(err)?;
  let staged=stage.path().join("D3D12Core.dll");extract(&mut zip,"build/native/bin/x64/D3D12Core.dll",&staged)?;
  signed_microsoft(&staged)?;
  fs::create_dir_all(&sdk).map_err(err)?;fs::copy(&staged,&core).map_err(err)?;
 }
 if !dxc.is_file()||!tools.join("dxcompiler.dll").is_file()||!tools.join("dxil.dll").is_file()||valid_dxc(&dxc).is_err(){
  progress(app,"Downloading Microsoft DXC 1.10.2611…");
  let bytes=download(DXC)?;if bytes.len()!=32522444||format!("{:x}",Sha256::digest(&bytes))!=DXC_SHA{return Err("DXC release size or SHA-256 mismatch".into())}
  let mut zip=zip::ZipArchive::new(Cursor::new(bytes)).map_err(err)?;
  let stage=tempfile::tempdir_in(root).map_err(err)?;
  let paths:Vec<String>=zip.file_names().map(str::to_owned).collect();
  let dir=dxc_directory(&paths)?;
  for name in ["dxc.exe","dxcompiler.dll","dxil.dll"]{
   let entry=paths.iter().find(|p|p.replace('\\',"/").eq_ignore_ascii_case(&format!("{dir}/{name}"))).ok_or_else(||format!("Missing {name} in selected DXC directory {dir}"))?;
   extract(&mut zip,entry,&stage.path().join(name))?;
  }
  valid_dxc(&stage.path().join("dxc.exe"))?;
  fs::create_dir_all(&tools).map_err(err)?;
  for name in ["dxcompiler.dll","dxil.dll","dxc.exe"]{fs::copy(stage.path().join(name),tools.join(name)).map_err(err)?;}
 }
 progress(app,"Checking selected GPU, driver and SM 6.10 shader variants…");
 probe(root)
}
pub(super) fn probe(root:&Path)->Reply<String>{
 let bin=super::updater::checked(root,"bin")?;
 let exe=super::updater::checked(root,"bin/larp.exe")?;
 let mut c=Command::new(exe);
 quiet(&mut c).current_dir(&bin).arg("sm610-probe").env("VOID_REQUIRE_SM610","1").env("LARP_SM_6_10","1").env_remove("LARP_AGILITY").env("LARP_SHADER_REPLACE",bin.join("shader-replace")).env("LARP_NO_MODS","1").env("LARP_LOG","info");
 let out=c.output().map_err(err)?;
 let stdout=strip_ansi(&String::from_utf8_lossy(&out.stdout));let stderr=strip_ansi(&String::from_utf8_lossy(&out.stderr));
 if out.status.success(){if let Some(line)=stdout.lines().find_map(|l|l.strip_prefix("VOID_SM610 OK ")){return Ok(line.to_owned())}}
 let diagnostic=stderr.lines().chain(stdout.lines()).find(|l|l.contains("SM 6.10 is not exposed")||l.contains("VOID_SM610 ERROR")||l.starts_with("Error:")).unwrap_or("The selected adapter failed the SM 6.10 capability probe.");
 Err(format!("{diagnostic}\nUpdate to a compatible driver or select SM 6.6."))
}

fn strip_ansi(s:&str)->String{
 let mut out=String::new();let mut chars=s.chars().peekable();
 while let Some(c)=chars.next(){if c=='\x1b'&&chars.peek()==Some(&'['){chars.next();for n in chars.by_ref(){if ('@'..='~').contains(&n){break}}}else if !c.is_control()||c=='\n'||c=='\t'{out.push(c)}}
 out
}
