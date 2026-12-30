#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use std::{collections::BTreeMap, fs, io::{BufRead, BufReader, Write}, path::{Path, PathBuf}, process::{Child, Command, Stdio}, sync::{Arc, Mutex}, thread, time::{SystemTime, UNIX_EPOCH}};
use serde::{Deserialize, Serialize};
mod benchmark;
mod virage;
mod updater;
mod storage;
mod sm610;
mod ditto;
mod controls;
mod save_manager;
mod mod_manager;
mod native;
mod options;
mod discord_presence;
mod app_maker;
mod phone_windows;
mod reports;
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};

const REQUIRED: &[(&str,&str)] = &[
 ("VOID_ENGINE","native"),("VOID_SHADER_MODEL","auto"),("LARP_RESOLUTION","2560x1440"),("LARP_DISPLAY_MODE","borderless"),("LARP_FRAME_RATE","unlimited"),
 ("LARP_UPSCALER","dlss"),("LARP_UPSCALER_SCALE","quality"),("LARP_DLSS_PRESET","L"),("LARP_FG_BACKEND","streamline"),("LARP_FRAME_GENERATOR","mvfg"),("LARP_FRAME_GENERATION","2x"),
 ("LARP_SUBRENDER_WORKERS","8"),("LARP_PRELOAD_THREADS","auto"),("VOID_NATIVE_MEMORY","auto"),("VOID_PIPELINE_STARTUP","full"),("LARP_RAM_PRIORITY","0"),("LARP_GPU_DETILE","0"),("LARP_SKIP_INTRO","1"),
 ("LARP_INPLACE","0"),("LARP_HEAP_AHEAD","0"),("LARP_RECOMP","0"),("LARP_MFG_UNLOCKER","0"),("LARP_REFLEX_SLEEP","1"),("LARP_REFLEX","on"),("LARP_PERF_OVERLAY","off")];
const OPTIONAL: &[(&str,&str)] = &[("LARP_FG_CAMERA","projection"),("LARP_DESCRIPTOR_STRIPES","1"),("LARP_COPY_MEMO","1"),("LARP_TEXTURE_AT_CACHE","1"),("LARP_WAIT_SPIN_US","50"),("LARP_TILE_QUEUE","1")];
const EXPERIMENTS: [&str;23]=["VOID_OPT_QUERY_POOL","VOID_OPT_COUNTER_SHARDS","VOID_OPT_TEXTURE_CACHE","VOID_OPT_SUBMIT_COALESCE","VOID_OPT_DESCRIPTOR_BITS","VOID_OPT_UPLOAD_COALESCE","VOID_OPT_GPU_DETILE",
 "VOID_OPT_PIPELINE_PRIORITY","VOID_OPT_STORAGE_BATCH","VOID_OPT_BARRIER_COMPACT","VOID_OPT_RANGE_APPEND","VOID_OPT_PRESENT_DIRECT","VOID_OPT_RELAY_COPY","VOID_OPT_SYNC_COPY","VOID_VIII_COMPUTE_HIGH",
 "VOID_VIII_COPY_HIGH","VOID_VIII_MAX_WAIT","VOID_VIII_FRAME_US","LARP_VOID69","LARP_SHIFT64","LARP_VOID5_BACKEND","VOID_SHADER_PRESSURE72","VOID_RT_TRAVERSAL73"];
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all="camelCase")]
struct Config { game: String, profile: String, values: BTreeMap<String,String>, optional: BTreeMap<String,bool>, theme: String, #[serde(default = "default_logging")] logging: bool, #[serde(default = "default_logging")] discord_presence: bool, #[serde(default)] setup_done: bool, #[serde(default)] shader_auto: bool, #[serde(default)] shader_model: String,
 /// Whether a report goes out after each session: "on", "off", or nothing as long as the player was not asked.
 #[serde(default)] reports: String }
fn default_logging()->bool { true }
struct Launcher { root: PathBuf, data: PathBuf, child: Mutex<Option<Child>>, operation: Mutex<()>, io: Mutex<()>, session: Mutex<Option<Arc<Mutex<fs::File>>>> }
type Reply<T> = Result<T,String>;
fn err(e: impl std::fmt::Display) -> String { e.to_string() }
fn game_ok(dir: &Path) -> bool { dir.join("game_scarlett_master.exe").is_file() }
fn default_config(root: &Path) -> Config {
 let old = fs::read_to_string(root.join("game-dir.txt")).unwrap_or_default();
 let mut game = old.trim().trim_matches('"').to_owned();
 if !game_ok(Path::new(&game)) { game = [root.join("game"),root.join("../game")].iter().find(|p|game_ok(p)).map(|p|p.to_string_lossy().into_owned()).unwrap_or_default(); }
 Config { game, profile:"series-x".into(), values:REQUIRED.iter().map(|(k,v)|(k.to_string(),v.to_string())).collect(), optional:OPTIONAL.iter().map(|(k,_)|(k.to_string(),false)).collect(), theme:"black-hole".into(), logging:true, discord_presence:true, setup_done:false, shader_auto:true, shader_model:String::new(), reports:String::new() }
}
fn config_path(root:&Path)->PathBuf { root.join("launcher").join("settings.json") }
fn launch_path(root:&Path)->PathBuf { root.join("launcher").join("launch.ini") }
fn read_launch(root:&Path,c:&mut Config) {
 if let Ok(raw)=fs::read_to_string(launch_path(root)) { for line in raw.lines() { if let Some((key,value))=line.split_once('=') {
 let key=key.trim();let v=value.trim();if v.is_empty(){continue;}
 if key=="profile" && matches!(v,"series-x"|"series-s"){c.profile=v.into();}
 else if c.values.contains_key(key){c.values.insert(key.into(),v.into());}
 else if c.optional.contains_key(key) && matches!(v,"0"|"1"){c.optional.insert(key.into(),v=="1");}
 } } }
}
fn write_launch(root:&Path,c:&Config)->Reply<()> {
 let mut out=format!("profile={}\n",c.profile);
 for (k,d) in REQUIRED {out.push_str(&format!("{}={}\n",k,c.values.get(*k).map(String::as_str).unwrap_or(d)));}
 for (k,_) in OPTIONAL {out.push_str(&format!("{}={}\n",k,if c.optional.get(*k)==Some(&true){"1"}else{"0"}));}
 let p=launch_path(root);fs::create_dir_all(p.parent().unwrap()).map_err(err)?;let tmp=p.with_extension("tmp");fs::write(&tmp,out).map_err(err)?;fs::rename(tmp,p).map_err(err)
}
fn session_log(root:&Path)->Reply<(PathBuf,Arc<Mutex<fs::File>>)> {
 let dir=root.join("logs");fs::create_dir_all(&dir).map_err(err)?;
 let now=SystemTime::now().duration_since(UNIX_EPOCH).map_err(err)?.as_millis();
 let path=dir.join(format!("void-{now}-{}.log",std::process::id()));
 let file=fs::OpenOptions::new().create_new(true).write(true).open(&path).map_err(err)?;
 let mut entries:Vec<_>=fs::read_dir(&dir).map_err(err)?.filter_map(Result::ok).filter(|e|e.file_type().is_ok_and(|t|t.is_file()) && e.file_name().to_string_lossy().starts_with("void-") && e.path().extension().is_some_and(|x|x=="log")).collect();
 entries.sort_by_key(|e|e.file_name());let n=entries.len().saturating_sub(10);for e in entries.into_iter().take(n){if e.path()!=path{let _=fs::remove_file(e.path());}}
 Ok((path,Arc::new(Mutex::new(file))))
}
#[tauri::command] fn open_logs(state:State<Launcher>)->Reply<()> {let dir=state.root.join("logs");fs::create_dir_all(&dir).map_err(err)?;Command::new("explorer.exe").arg(dir).spawn().map_err(err)?;Ok(())}

fn validate(c:&Config)->Reply<()> {
 if !matches!(c.values.get("LARP_REFLEX").map(String::as_str).unwrap_or("on"),"off"|"on"|"boost"){return Err("Invalid NVIDIA Reflex mode".into());}
 if !matches!(c.values.get(native::KEY).map(String::as_str).unwrap_or("native"),"native"|"classic"){return Err("Invalid engine".into());}
 if c.profile!="series-x" && c.profile!="series-s" { return Err("Invalid console profile".into()); }
 for (k,d) in REQUIRED { let v=c.values.get(*k).map(String::as_str).unwrap_or(d); if v.is_empty() || v.contains(&['\r','\n','\0'][..]) { return Err(format!("Invalid value for {k}")); }
 if ["LARP_GPU_DETILE","LARP_SKIP_INTRO","LARP_INPLACE","LARP_HEAP_AHEAD","LARP_RECOMP","LARP_MFG_UNLOCKER","LARP_REFLEX_SLEEP"].contains(k) && v!="0" && v!="1" {return Err("Invalid switch value".into())} }
 if !sm610::valid(c.values.get("VOID_SHADER_MODEL").map(String::as_str).unwrap_or("auto")){return Err("Invalid shader model".into())}
 let workers=c.values.get("LARP_PRELOAD_THREADS").map(String::as_str).unwrap_or("auto");
 if !matches!(workers,"auto"|"2"|"4"|"6"|"8"|"12"|"16"|"24"){return Err("Invalid shader worker limit".into())}
 if !matches!(c.values.get("LARP_PERF_OVERLAY").map(String::as_str).unwrap_or("off"),"off"|"mini"|"medium"){return Err("Invalid performance panel".into())}
 if !matches!(c.values.get(native::MEMORY).map(String::as_str).unwrap_or("auto"),"auto"|"copies"){return Err("Invalid card memory setting".into())}
 let startup=c.values.get("VOID_PIPELINE_STARTUP").map(String::as_str).unwrap_or("full");
 if !matches!(startup,"progressive"|"full"){return Err("Invalid pipeline startup mode".into())}
 if !matches!(c.values.get("LARP_UPSCALER").map(String::as_str).unwrap_or("dlss"),"dlss"|"fsr"|"dittosr"|"off"){return Err("Invalid upscaler".into())}
 let generator=c.values.get("LARP_FRAME_GENERATOR").map(String::as_str).unwrap_or("mvfg");
 if !matches!(generator,"off"|"dlss"|"fsr"|"mvfg"|"ditto"){return Err("Invalid frame generator".into())}
 let multiplier=c.values.get("LARP_FRAME_GENERATION").map(String::as_str).unwrap_or("2x");
 if !matches!(multiplier,"off"|"2x"|"3x"|"4x"|"5x"|"6x"){return Err("Invalid frame generation multiplier".into())}
 let res=c.values.get("LARP_RESOLUTION").map(String::as_str).unwrap_or("2560x1440");
 if !res.split_once('x').is_some_and(|(a,b)|a.parse::<u32>().is_ok_and(|n|n>0)&&b.parse::<u32>().is_ok_and(|n|n>0)) {return Err("Resolution must be WIDTHxHEIGHT".into())}
 if !c.values.get("LARP_SUBRENDER_WORKERS").map(String::as_str).unwrap_or("8").parse::<u32>().is_ok_and(|n|n>0) {return Err("Workers must be a positive integer".into())} Ok(())
}
#[tauri::command] fn load(state:State<Launcher>)->Config {let mut c=load_config(&state.root);if native::chosen(&c){native::read_into(&state.data,&mut c);}c}
fn load_config(root:&Path)->Config {
 let mut c=default_config(root);let (mut choice,mut kept)=(String::new(),false);
 if let Ok(bytes)=fs::read(config_path(root)) {if let Ok(saved)=serde_json::from_slice::<Config>(&bytes){choice=saved.shader_model;kept=saved.shader_auto;c.game=saved.game;c.profile=saved.profile;c.theme=match saved.theme.as_str(){"black-hole"|"nebula"|"pulsar"|"supernova"|"event-horizon"|"aurora"=>saved.theme.clone(),"sour"=>"aurora".into(),"rocks"=>"supernova".into(),"old-fashioned"=>"event-horizon".into(),"irish-coffee"=>"black-hole".into(),"pickleback"=>"supernova".into(),_=>"black-hole".into()};c.logging=saved.logging;c.discord_presence=saved.discord_presence;c.setup_done=saved.setup_done;c.reports=match saved.reports.as_str(){"on"|"off"=>saved.reports.clone(),_=>String::new()};for (k,v) in saved.values{if c.values.contains_key(&k){c.values.insert(k,v);}}for(k,v)in saved.optional{if c.optional.contains_key(&k){c.optional.insert(k,v);}}}}
 read_launch(root,&mut c);
 // Up to 1.0.3 the default was a fixed 6.6. Automatic is taken once; a choice made after that is kept.
 let model=sm610::restore(&c.values["VOID_SHADER_MODEL"],&choice,kept);c.values.insert("VOID_SHADER_MODEL".into(),model);
 c.shader_auto=true;
 if c.values.get("LARP_FRAME_GENERATOR").is_some_and(|v|v=="off"){c.values.insert("LARP_FRAME_GENERATION".into(),"off".into());}
 c
}
#[tauri::command] fn defaults(state:State<Launcher>)->Config { default_config(&state.root) }
#[tauri::command] fn save(state:State<Launcher>,config:Config)->Reply<()> {let _guard=state.io.lock().map_err(err)?; validate(&config)?; let before=load_config(&state.root);let to_native=native::chosen(&config); if to_native{native::write_from(&state.data,&config,&before)?;} if to_native!=native::chosen(&before){options::carry(&state.data,to_native)?;} save_config(&state.root,config)}
// An older release must still be able to read and save these files after a switch back to it.
fn save_config(root:&Path,mut config:Config)->Reply<()> {
 validate(&config)?;
 let choice=config.values.get("VOID_SHADER_MODEL").cloned().unwrap_or_else(||"auto".into());let stored=sm610::legacy(&choice);
 config.shader_auto=choice==stored;config.shader_model=choice;config.values.insert("VOID_SHADER_MODEL".into(),stored.into());
 let p=config_path(root);fs::create_dir_all(p.parent().unwrap()).map_err(err)?;fs::write(p,serde_json::to_vec_pretty(&config).map_err(err)?).map_err(err)?;write_launch(root,&config)
}
#[cfg(test)] mod settings_tests {
 use super::*;
 #[test] fn older_releases_can_read_the_saved_model(){
  for choice in ["auto","6.6","6.7","6.8","6.9","6.10"] {
   let dir=tempfile::tempdir().unwrap();let root=dir.path();
   let mut c=default_config(root);c.values.insert("VOID_SHADER_MODEL".into(),choice.into());
   save_config(root,c).unwrap();
   let json:serde_json::Value=serde_json::from_slice(&fs::read(config_path(root)).unwrap()).unwrap();
   assert!(matches!(json["values"]["VOID_SHADER_MODEL"].as_str(),Some("6.6"|"6.10")));
   let ini=fs::read_to_string(launch_path(root)).unwrap();
   assert!(ini.contains("VOID_SHADER_MODEL=6.6\n")||ini.contains("VOID_SHADER_MODEL=6.10\n"));
   assert_eq!(load_config(root).values["VOID_SHADER_MODEL"],choice);
   // The menu in the game writes launch.ini without the shader model.
   fs::write(launch_path(root),"LARP_REFLEX=boost\n").unwrap();
   assert_eq!(load_config(root).values["VOID_SHADER_MODEL"],choice);
  }
 }
 #[test] fn saved_model_from_other_releases(){
  // 1.0.4 marks a choice and may store any model; 1.0.3 has neither field.
  assert_eq!(sm610::restore("6.8","",true),"6.8");assert_eq!(sm610::restore("auto","",true),"auto");
  assert_eq!(sm610::restore("6.6","",false),"auto");assert_eq!(sm610::restore("6.10","",false),"auto");
  // A model written into launch.ini by hand counts.
  assert_eq!(sm610::restore("6.10","auto",false),"6.10");assert_eq!(sm610::restore("nonsense","auto",false),"auto");
 }
}

#[tauri::command] fn import_saves(state:State<Launcher>,folder:String)->Reply<usize>{
 if benchmark::ACTIVE.load(std::sync::atomic::Ordering::Acquire){return Err("A benchmark is running".into())}
 let _guard=state.io.lock().map_err(err)?;
 let mut child=state.child.lock().map_err(err)?;if let Some(p)=child.as_mut(){if p.try_wait().map_err(err)?.is_none(){return Err("Close the game before importing saves.".into())}}
 let selected=PathBuf::from(folder);let selected=fs::canonicalize(selected).map_err(err)?;
 let candidates=[selected.join("data").join("7952987A").join("saves"),selected.join("7952987A").join("saves"),selected.join("saves"),selected.clone()];
 let source=candidates.into_iter().find(|p|p.is_dir()&&p.file_name().is_some_and(|n|n.to_string_lossy().eq_ignore_ascii_case("saves"))).ok_or("Select a previous installation, its data/title folder, or the saves folder itself.")?;
 let source=fs::canonicalize(source).map_err(err)?;
 let title=state.data.join("7952987A");fs::create_dir_all(&title).map_err(err)?;
 let dest=title.join("saves");if dest.exists(){let d=fs::canonicalize(&dest).map_err(err)?;if d==source{return Err("These saves are already in this installation.".into())}if fs::read_dir(&dest).map_err(err)?.next().is_some(){return Err("Existing saves were not overwritten. Back up or move the destination saves folder before importing another complete save set.".into())}}
 let canon_title=fs::canonicalize(&title).map_err(err)?;if canon_title.starts_with(&source){return Err("Cannot import a parent of the destination.".into())}
 fn copy_tree(src:&Path,dst:&Path)->Reply<usize>{let mut count=0;for entry in fs::read_dir(src).map_err(err)?{let entry=entry.map_err(err)?;let ty=entry.file_type().map_err(err)?;let p=entry.path();let to=dst.join(entry.file_name());
 #[cfg(windows)] {use std::os::windows::fs::MetadataExt;if fs::symlink_metadata(&p).map_err(err)?.file_attributes()&0x400!=0{return Err("Save import does not follow reparse points.".into())}}
 if ty.is_symlink(){return Err("Save import does not follow symbolic links.".into())}else if ty.is_dir(){fs::create_dir(&to).map_err(err)?;count+=copy_tree(&p,&to)?}else if ty.is_file(){fs::copy(&p,&to).map_err(err)?;count+=1;}}Ok(count)}
 let stage=tempfile::Builder::new().prefix("save-import-").tempdir_in(&title).map_err(err)?;let count=copy_tree(&source,stage.path())?;if count==0{return Err("The selected saves folder is empty.".into())}if dest.exists(){fs::remove_dir(&dest).map_err(err)?;}fs::rename(stage.path(),&dest).map_err(err)?;Ok(count)
}


const MFG_RELEASE: &str = "v1.7.3";
const MFG_ASSET: &str = "MFGUnlocker-v1.7.3.zip";
const MFG_API: &str = "https://api.github.com/repos/dashdogy/MFG-Unlocker/releases/tags/v1.7.3";
const MFG_URL: &str = "https://github.com/dashdogy/MFG-Unlocker/releases/download/v1.7.3/MFGUnlocker-v1.7.3.zip";
fn mfg_path(root:&Path)->PathBuf {root.join("mfg").join("MFGUnlocker.dll")}
fn mfg_valid(bytes:&[u8])->bool {
 if bytes.get(..2)!=Some(&b"MZ"[..]){return false}
 let Some(off)=bytes.get(60..64).and_then(|v| <[u8;4]>::try_from(v).ok()).map(u32::from_le_bytes) else{return false};
 let off=off as usize;
 bytes.get(off..off.saturating_add(6))==Some(&b"PE\0\0\x64\x86"[..]) && bytes.get(off.saturating_add(22)..off.saturating_add(24)).is_some_and(|v|u16::from_le_bytes([v[0],v[1]])&0x2000!=0)
}
fn mfg_present(root:&Path)->bool {let p=mfg_path(root);fs::metadata(&p).is_ok_and(|m|m.is_file()&&m.len()<64*1024*1024)&&fs::read(p).is_ok_and(|b|mfg_valid(&b))}
#[tauri::command] fn mfg_status(state:State<Launcher>)->bool {mfg_present(&state.root)}
#[tauri::command] async fn install_mfg(state:State<'_,Launcher>)->Reply<String>{
 let root=state.root.clone();
 {let mut child=state.child.lock().map_err(err)?;if let Some(p)=child.as_mut(){if p.try_wait().map_err(err)?.is_none(){return Err("Close the game before installing MFG Unlocker.".into())}}}
 tauri::async_runtime::spawn_blocking(move || install_mfg_files(&root)).await.map_err(err)?
}
fn install_mfg_files(root:&Path)->Reply<String>{
 use std::io::Read;
 use sha2::{Digest,Sha256};
 let path=mfg_path(root);
 if mfg_present(root){return Ok("MFG Unlocker is already installed.".into())}
 if path.exists(){return Err("An invalid MFGUnlocker.dll already exists in VOID/mfg. Move it aside before reinstalling.".into())}
 let client=reqwest::blocking::Client::builder().user_agent(concat!("VOID/",env!("CARGO_PKG_VERSION"))).timeout(std::time::Duration::from_secs(90)).build().map_err(err)?;
 let response=client.get(MFG_API).header("Accept","application/vnd.github+json").send().map_err(err)?.error_for_status().map_err(err)?;
 let mut meta=Vec::new();response.take(2*1024*1024).read_to_end(&mut meta).map_err(err)?;
 let release:serde_json::Value=serde_json::from_slice(&meta).map_err(err)?;
 if release["tag_name"].as_str()!=Some(MFG_RELEASE) || release["draft"].as_bool()!=Some(false){return Err("Unexpected MFG release metadata.".into())}
 let asset=release["assets"].as_array().and_then(|a|a.iter().find(|v|v["name"].as_str()==Some(MFG_ASSET)&&v["browser_download_url"].as_str()==Some(MFG_URL))).ok_or("Pinned MFG release asset unavailable.")?;
 let digest=asset["digest"].as_str().and_then(|d|d.strip_prefix("sha256:")).filter(|d|d.len()==64&&d.bytes().all(|b|b.is_ascii_hexdigit())).ok_or("Official release SHA-256 unavailable. No DLL installed.")?;
 let size=asset["size"].as_u64().filter(|&n|n>0&&n<=64*1024*1024).ok_or("Unexpected MFG archive size.")?;
 let resp=client.get(MFG_URL).send().map_err(err)?.error_for_status().map_err(err)?;
 let mut bytes=Vec::new();resp.take(size+1).read_to_end(&mut bytes).map_err(err)?;
 if bytes.len() as u64!=size || !format!("{:x}",Sha256::digest(&bytes)).eq_ignore_ascii_case(digest){return Err("MFG download failed SHA-256 or size verification. No DLL installed.".into())}
 let mut zip=zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(err)?;
 // Official release contains the single named DLL. Never unpack arbitrary paths.
 let mut entry=zip.by_name("MFGUnlocker.dll").map_err(err)?;
 let len=entry.size();if len==0||len>64*1024*1024{return Err("Unexpected DLL size.".into())}
 let mut dll=Vec::new();(&mut entry).take(len+1).read_to_end(&mut dll).map_err(err)?;
 if dll.len() as u64!=len||!mfg_valid(&dll){return Err("Invalid x64 MFG Unlocker DLL.".into())}
 let dir=path.parent().ok_or("Invalid MFG path")?;fs::create_dir_all(dir).map_err(err)?;
 let mut tmp=tempfile::NamedTempFile::new_in(dir).map_err(err)?;tmp.write_all(&dll).map_err(err)?;tmp.as_file().sync_all().map_err(err)?;
 tmp.persist_noclobber(&path).map_err(err)?;
 Ok(format!("Installed MFG Unlocker {MFG_RELEASE}. Enable its toggle and restart the game."))
}

#[tauri::command] async fn sm610_nvidia()->Reply<bool>{
 tauri::async_runtime::spawn_blocking(||{
  let mut cmd=Command::new("powershell.exe");
  cmd.args(["-NoProfile","-NonInteractive","-Command","$ErrorActionPreference='Stop'; if (Get-CimInstance Win32_VideoController | Where-Object {$_.PNPDeviceID -match 'VEN_10DE'}) {exit 0} else {exit 1}"]);
  #[cfg(windows)]{use std::os::windows::process::CommandExt;cmd.creation_flags(0x08000000);}
  let out=cmd.output().map_err(err)?;
  match out.status.code(){Some(0)=>Ok(true),Some(1) if out.stderr.is_empty()=>Ok(false),_=>Err("Could not detect GPU vendor; check Windows video adapter configuration.".into())}
 }).await.map_err(err)?
}
#[tauri::command] fn open_sm610_driver()->Reply<()>{
 Command::new("explorer.exe").arg("https://developer.nvidia.com/downloads/assets/secure/geforce-drivers/635.05_gameready_win11_win10-dch_64bit_international.exe").spawn().map_err(err)?;
 Ok(())
}
#[tauri::command] async fn prepare_sm610(app:AppHandle)->Reply<String>{
 tauri::async_runtime::spawn_blocking(move ||{
  let state=app.state::<Launcher>();let _operation=state.operation.lock().map_err(err)?;
  updater::no_running()?;
  if !updater::runtime_available(&state.root){return Err("Install matching VOID runtime first.".into())}
  sm610::prepare(&state.root,&app)
 }).await.map_err(err)?
}
/// The model a setting gives on this card, before the game is started: (model, what to tell the user).
#[tauri::command] async fn shader_model_check(app:AppHandle,model:String)->Reply<(String,String)>{
 tauri::async_runtime::spawn_blocking(move ||{
  let state=app.state::<Launcher>();let _operation=state.operation.lock().map_err(err)?;
  updater::no_running()?;
  if !updater::runtime_available(&state.root){return Err("Install matching VOID runtime first.".into())}
  sm610::resolve(&state.root,&app,&model)
 }).await.map_err(err)?
}
/// NVIDIA's shader heap in MB as the driver has it, the smaller one of both engines': 0 when it is not set, null without an NVIDIA driver.
#[tauri::command] async fn heap_status(app:AppHandle)->Reply<Option<u32>>{
 tauri::async_runtime::spawn_blocking(move ||{
  let state=app.state::<Launcher>();let exe=state.root.join("bin/larp.exe");if !exe.is_file(){return Ok(None)}
  let mut cmd=Command::new(exe);cmd.arg("nv-profile").stdin(Stdio::null());
  #[cfg(windows)]{use std::os::windows::process::CommandExt;cmd.creation_flags(0x08000000);}
  let out=cmd.output().map_err(err)?;if !out.status.success(){return Ok(None)}
  Ok(heap_mb(&String::from_utf8_lossy(&out.stdout)))
 }).await.map_err(err)?
}
fn heap_mb(text:&str)->Option<u32>{
 let of=|exe:&str|text.lines().find_map(|l|heap_of(l.strip_prefix(exe)?));
 let classic=of("larp.exe:")?;Some(of("void-game.exe:").map_or(classic,|native|native.min(classic)))
}
fn heap_of(line:&str)->Option<u32>{
 let rest=line.split_once("shader heap ")?.1;
 if rest.starts_with("not set"){return Some(0)}
 rest.split_once(" MiB")?.0.trim().parse().ok()
}
#[test] fn reads_the_drivers_heap(){
 assert_eq!(heap_mb("larp.exe: profile \"Larp (shader heap)\", shader heap 2048 MiB (0x80000000)"),Some(2048));
 assert_eq!(heap_mb("larp.exe: profile \"x\", shader heap not set (the driver's 512 MiB)"),Some(0));
 assert_eq!(heap_mb("larp.exe: in no profile, shader heap not set (the driver's 512 MiB)"),Some(0));
 assert_eq!(heap_mb("nothing"),None);
 assert_eq!(heap_mb("larp.exe: profile \"larp\", shader heap 2048 MiB (0x80000000)\nvoid-game.exe: in no profile, shader heap not set (the driver's 512 MiB)"),Some(0));
 assert_eq!(heap_mb("larp.exe: profile \"larp\", shader heap 2048 MiB (0x80000000)\nvoid-game.exe: profile \"x\", shader heap 2048 MiB (0x80000000)"),Some(2048));
}
#[tauri::command] fn check_game(game:String)->bool {game_ok(Path::new(game.trim().trim_matches('"')))}
#[tauri::command] async fn launch(app:AppHandle,config:Config,warm_cache:Option<bool>)->Reply<()> {
 tauri::async_runtime::spawn_blocking(move || {
  let state=app.state::<Launcher>();let warm_cache=warm_cache.unwrap_or(false);
  if native::chosen(&config) {return native::launch(app.clone(), &state, config, warm_cache);}
  launch_inner(app.clone(), &state, config, warm_cache, None)
 }).await.map_err(err)?
}
/// Every line a child prints goes to the session's log and the Console. Some also move the launcher's bar or say why there is no game.
fn pump<R:std::io::Read+Send+'static>(app:AppHandle,stream:R,log:Option<Arc<Mutex<fs::File>>>){thread::spawn(move||{let mut r=BufReader::new(stream);let mut bytes=Vec::new();loop{bytes.clear();match r.read_until(b'\n',&mut bytes){Ok(0)|Err(_)=>break,Ok(_)=>{if let Some(f)=&log{if let Ok(mut f)=f.lock(){let _=f.write_all(&bytes);}}let line=String::from_utf8_lossy(&bytes).trim_end_matches(&['\r','\n'][..]).to_owned();if let Some(progress)=line.strip_prefix("VOID_WARM "){let _=app.emit("void-launch-progress",progress);}else if let Some(why)=line.strip_prefix("VOID_NATIVE_CANNOT "){let _=app.emit("void-native-cannot",why);}else if line=="VOID_NATIVE_STARTED"{let _=app.emit("void-native-started",());}let _=app.emit("void-log",line);}}}});}
/// Starts the Classic engine. With `auto` nothing is started: the command Play would use is left there for the Benchmark tab.
fn launch_inner(app:AppHandle,state:&Launcher,mut config:Config,warm_cache:bool,auto:Option<&benchmark::Run>)->Reply<()> {
 if benchmark::ACTIVE.load(std::sync::atomic::Ordering::Acquire) && auto.is_none(){return Err("A benchmark is running".into())}
 let _operation=state.operation.lock().map_err(err)?;
 if benchmark::ACTIVE.load(std::sync::atomic::Ordering::Acquire) && auto.is_none(){return Err("A benchmark is running".into())}
 validate(&config)?;
 let requested=config.clone();
 if config.values.get("LARP_FRAME_GENERATOR").is_some_and(|v|v=="off"){config.values.insert("LARP_FRAME_GENERATION".into(),"off".into());}
 {let mut child=state.child.lock().map_err(err)?;if let Some(p)=child.as_mut(){if p.try_wait().map_err(err)?.is_none(){return Err("VOID is already running".into())}}}
 if state.root.join(".void-update/pending").exists(){return Err("An update is pending. Finish the update first.".into())}
 if !updater::runtime_available(&state.root){return Err("Runtime dependencies are missing. Build from the complete source checkout or install a published release.".into())}
 let game=PathBuf::from(config.game.trim().trim_matches('"'));if !game_ok(&game){return Err("Select your game folder first.".into())}
 let game=fs::canonicalize(&game).map_err(err)?;
 // Windows canonicalize may yield a verbatim path. Strip the local drive prefix, not UNC.
 let g=game.to_string_lossy();let game=if let Some(s)=g.strip_prefix(r"\\?\UNC\"){PathBuf::from(format!(r"\\{}",s))}else if let Some(s)=g.strip_prefix(r"\\?\"){PathBuf::from(s)}else{game.clone()};
 let bin=state.root.join("bin");let exe=bin.join("larp.exe");if !exe.is_file(){return Err("VOID files missing; extract the complete package".into())}
 let data=auto.map(|r|r.data.clone()).unwrap_or_else(||state.data.clone());fs::create_dir_all(&data).map_err(err)?;
 // Use only VOID's own runtime cache; no import from another engine or installation.
 let cache=storage::runtime_cache(&state.root)?;fs::create_dir_all(&cache).map_err(err)?;
 let wanted=config.values.get("VOID_SHADER_MODEL").map(String::as_str).unwrap_or("auto");
 if wanted!="6.6" {updater::no_running()?;}
 let (shader_model,info)=sm610::resolve(&state.root,&app,wanted)?;
 let modern=shader_model=="6.10";
 let _=app.emit("void-log",format!("[VOID] {info}"));let _=app.emit("void-shader-model",&shader_model);
 let wants_ditto=!warm_cache||config.values.get("LARP_UPSCALER").is_some_and(|v|v=="dittosr");
 let ditto_path=if wants_ditto {Some(ditto::prepare(&state.root,&app)?)}else{None};
 let mut cmd=Command::new(exe);cmd.current_dir(&bin);
 // VIrage measures without mods, App Maker or its phone apps: they hook the same script calls.
 let planned=auto.is_some();
 mod_manager::configure(&state.root,"bin",&mut cmd,!warm_cache && !planned)?;
 cmd.env_remove("LARP_DITTOSR_PATH");if let Some(p)=ditto_path {cmd.env("LARP_DITTOSR_PATH",p);}
 if warm_cache {cmd.arg("warm-cache").arg(game.join("game_scarlett_master.exe")).arg("--console").arg(&config.profile);}
 else {cmd.arg("run").arg(game.join("game_scarlett_master.exe")).arg("--execute").arg("--console").arg(&config.profile).arg("--");
 if config.values.get("LARP_SKIP_INTRO").map(String::as_str).unwrap_or("1")=="1" {cmd.arg("-skipToIIS");}}
 cmd.env("LARP_GAME_DIR",&game).env("LARP_CACHE_DIR",&cache).env("LARP_DATA_DIR",&data).env("LARP_SHADER_REPLACE",bin.join("shader-replace")).env("LARP_SDL_PATH",&bin).env("LARP_DLSS_PATH",bin.join("dlss")).env("LARP_STREAMLINE_DIR",bin.join("streamline")).env("LARP_FSR_PATH",bin.join("fsr"));
 for(k,d)in REQUIRED{cmd.env(*k,config.values.get(*k).map(String::as_str).unwrap_or(d));}
 // The engine gets the model itself, never "auto". 6.6 to 6.9 share one pipeline cache: it is kept by shader contents.
 cmd.env("VOID_SHADER_MODEL",&shader_model).env("VOID_REQUIRE_SM610",if modern{"1"}else{"0"}).env("LARP_SM_6_10",if modern{"1"}else{"0"}).env_remove("LARP_AGILITY");
 if modern {let pipelines=cache.join("sm610-pipelines");fs::create_dir_all(&pipelines).map_err(err)?;cmd.env("LARP_PIPELINE_CACHE_DIR",&pipelines);}else{cmd.env_remove("LARP_PIPELINE_CACHE_DIR");}
 cmd.env_remove("LARP_PRELOAD").env_remove("LARP_PIPELINE_DEMAND_ONLY").env_remove("LARP_PIPELINE_WAIT");
 if warm_cache {cmd.env("VOID_PIPELINE_STARTUP","full").env("LARP_PIPELINE_HOLD_PRIORITY","normal");}
 if config.values.get("LARP_PRELOAD_THREADS").map(String::as_str).unwrap_or("auto")=="auto" {
  cmd.env_remove("LARP_PRELOAD_THREADS").env_remove("LARP_PRELOAD_CPU");
 }
 for(k,v)in OPTIONAL{cmd.env_remove(*k);if config.optional.get(*k)==Some(&true){cmd.env(*k,*v);}}
 // A zero frame count is the supported upstream Off mechanism; "off" is a UI sentinel.
 if config.values.get("LARP_FRAME_GENERATOR").is_some_and(|v|v=="off"){cmd.env_remove("LARP_FRAME_GENERATOR").env("LARP_FRAME_GENERATION","0").env("LARP_XESS_FG","0");}
 // The external path itself enables the unlocker upstream. Always clear inherited paths.
 cmd.env_remove("LARP_MFG_UNLOCKER_DLL");
 if config.values.get("LARP_MFG_UNLOCKER").is_some_and(|v|v=="1") {
  if !mfg_present(&state.root){return Err("Install MFG Unlocker in the launcher before enabling it.".into())}
  for name in ["sl.interposer.dll","sl.common.dll","sl.dlss_g.dll","sl.reflex.dll","sl.pcl.dll"] {if !bin.join("streamline").join(name).is_file(){return Err(format!("MFG requires Streamline: missing {name}"))}}
  cmd.env("LARP_MFG_UNLOCKER","1").env("LARP_MFG_UNLOCKER_DLL",mfg_path(&state.root)).env("LARP_FG_BACKEND","streamline");
 } else {cmd.env("LARP_MFG_UNLOCKER","0");}
 // Stability baseline: never opt back into dynamic POP implicitly.
 cmd.env("LARP_LPT_DYNAMIC_POP","0").env("LARP_STALL_S","5").env("LARP_LOG","info");
 cmd.env_remove("VOID_GPU_ZONES_COARSE");
 cmd.env_remove("LARP_CARD_TIMES").env_remove("VOID_RECALL_AUDIT").env_remove("VOID_RECALL_RESIDENCY").env_remove("VOID_SCHEDULE").env_remove("VOID_ASYNC_LAB");
 // The engine's rendering experiments stay off, whatever the environment holds.
 for k in EXPERIMENTS{cmd.env(k,"0");}
 cmd.env("VOID_MRT77","0").env("VOID_FRAME_GRAPH","off").env("VOID_RENDERER","stock").env_remove("VOID_SHADER79").env_remove("VOID_V78");
 // The optional dynamic-weather watchdog can release persistent weather.
 if planned {cmd.env("LARP_WEATHER_FIX","0");}
 cmd.env("VOID_PAD_MAP",state.root.join("pad-map.txt"));
 cmd.env("VOID_APPS_PATH",state.root.join("apps").join("registry.json"));
 app_maker::configure_launch(&mut cmd, !warm_cache && !planned);
 cmd.env("LARP_CONTROLS_INI",auto.map(|r|r.controls_ini.clone()).unwrap_or_else(||state.root.join("controls.ini")));
 cmd.env("VOID_LAUNCH_INI",auto.map(|r|r.launch_ini.clone()).unwrap_or_else(||launch_path(&state.root))).env("VOID_MFG_INSTALLED",if mfg_present(&state.root){"1"}else{"0"});
 if warm_cache {cmd.env_remove("LARP_FG_BACKEND").env("LARP_FRAME_GENERATION","0").env("LARP_MFG_UNLOCKER","0").env_remove("LARP_MFG_UNLOCKER_DLL").env("LARP_NO_MODS","1");}
 if let Some(r)=auto {r.write_ini(&config)?;}else if !warm_cache {write_launch(&state.root,&config)?;}
 if let Some(r)=auto {*r.plan.lock().map_err(err)?=Some(cmd);return Ok(());}
 // Record only explicit engine-related environment changes, never the entire inherited environment.
 let effective_env:BTreeMap<String,Option<String>>=cmd.get_envs().filter_map(|(k,v)|{let key=k.to_string_lossy();if !(key.starts_with("LARP_")||key.starts_with("VOID_")){return None} if key.ends_with("_DIR")||key.ends_with("_PATH")||key.ends_with("_DLL")||key=="LARP_SHADER_REPLACE"{return None} Some((key.into_owned(),v.map(|x|x.to_string_lossy().into_owned()))) }).collect();
 let requested_settings=serde_json::json!({"profile":requested.profile,"values":requested.values,"optional":requested.optional});
 if warm_cache {let _=app.emit("void-log","[VOID] Headless cache warming: accessible shader containers and recorded pipeline recipes; no game window.");}
 let log=if config.logging || warm_cache {let (path,file)=session_log(&state.root)?;reports::begins(&state.root,&config.reports,&path);if let Ok(mut f)=file.lock(){let _=writeln!(f,"[VOID] Session {:?} | {} | Dynamic LPT POP=0 | Stall=5s{}",SystemTime::now(),config.profile,if warm_cache{reports::WARMING}else{""});for(k,v)in &config.values{let _=writeln!(f,"[VOID] {k}={v}");}let _=writeln!(f,"[VOID] Requested settings: {}",requested_settings);let _=writeln!(f,"[VOID] Effective environment (null = removed): {}",serde_json::json!(effective_env));}let _=app.emit("void-log",format!("[VOID] Logging to {}",path.display()));Some(file)}else{None};
 cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).stdin(Stdio::null());
 #[cfg(windows)] {use std::os::windows::process::CommandExt;cmd.creation_flags(0x08000000);}
 let _=app.emit("void-launch-progress","Starting engine…");
 let mut child=state.child.lock().map_err(err)?;
 if let Some(p)=child.as_mut(){if p.try_wait().map_err(err)?.is_none(){return Err("VOID is already running".into())}}
 let mut p=cmd.spawn().map_err(err)?;
 if let Some(s)=p.stdout.take(){pump(app.clone(),s,log.clone())} if let Some(s)=p.stderr.take(){pump(app.clone(),s,log.clone())} let pid=p.id(); *state.session.lock().map_err(err)?=log.clone(); *child=Some(p);drop(child);phone_windows::after(state.root.clone(),pid);
 if config.discord_presence && !warm_cache {discord_presence::start(app.clone(),pid);}
 Ok(())
}

#[derive(Serialize)] struct Status{running:bool,code:Option<i32>}
#[tauri::command] fn status(app:AppHandle,state:State<Launcher>)->Reply<Status>{let mut child=state.child.lock().map_err(err)?;if let Some(p)=child.as_mut(){if let Some(exit)=p.try_wait().map_err(err)?{if let Some(f)=state.session.lock().map_err(err)?.take(){if let Ok(mut f)=f.lock(){let _=writeln!(f,"\n[VOID] Play ended ({:#010X})",exit.code().unwrap_or(-1) as u32);}reports::ended(&app,exit.code());}*child=None;return Ok(Status{running:false,code:exit.code()})}return Ok(Status{running:true,code:None})}Ok(Status{running:false,code:None})}
#[tauri::command] async fn clear_cache(app:AppHandle)->Reply<String>{
 tauri::async_runtime::spawn_blocking(move || {
 let state=app.state::<Launcher>();
 let _operation=state.operation.lock().map_err(err)?;
 {let mut child=state.child.lock().map_err(err)?;
 if let Some(p)=child.as_mut(){if p.try_wait().map_err(err)?.is_none(){return Err("Stop the game or cache warming first.".into())}}}
 if state.root.join(".void-update/pending").exists(){return Err("Finish the update before clearing cache.".into())}
 updater::no_running()?;
 storage::clear_runtime_cache(&state.root)?;
 Ok("Runtime cache cleared. Saves and settings are unchanged.".into())
 }).await.map_err(err)?
}
#[tauri::command] fn reset_controls(state:State<Launcher>)->Reply<String>{
 let _operation=state.operation.lock().map_err(err)?;
 let mut child=state.child.lock().map_err(err)?;
 if let Some(p)=child.as_mut(){if p.try_wait().map_err(err)?.is_none(){return Err("Stop the game before resetting controls".into())}}
 let path=state.root.join("controls.ini");
 if !path.is_file(){return Ok("Controls are already at defaults".into())}
 let backup=state.root.join(format!("controls.backup-{}.ini",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(err)?.as_millis()));
 fs::rename(&path,&backup).map_err(err)?;Ok(format!("Controls reset. Previous bindings saved to {}",backup.display()))
}
#[tauri::command] fn stop(state:State<Launcher>)->Reply<()>{if benchmark::ACTIVE.load(std::sync::atomic::Ordering::Acquire){let _=benchmark::benchmark_stop();}if let Some(p)=state.child.lock().map_err(err)?.as_mut(){if p.try_wait().map_err(err)?.is_none(){p.kill().map_err(err)?;reports::STOPPED.store(true,std::sync::atomic::Ordering::Relaxed);}}Ok(())}
#[tauri::command] fn cache_location(state:State<Launcher>)->Reply<String>{Ok(storage::runtime_cache(&state.root)?.to_string_lossy().into_owned())}
#[tauri::command] fn choose_cache(state:State<Launcher>,folder:String,migrate:bool)->Reply<String>{let _g=state.operation.lock().map_err(err)?;if benchmark::ACTIVE.load(std::sync::atomic::Ordering::Acquire){return Err("Stop the benchmark first".into())}if let Some(p)=state.child.lock().map_err(err)?.as_mut(){if p.try_wait().map_err(err)?.is_none(){return Err("Stop the game first".into())}}storage::choose_cache(&state.root,Path::new(&folder),migrate)}
#[tauri::command] fn open_saves(state:State<Launcher>)->Reply<()> {
 let p=state.data.join("7952987A").join("saves").join("0009000000000001").join("00000000-0000-0000-0000-00007952987a");
 if !p.is_dir(){return Err(format!("Save directory not found: {}",p.display()))}
 let mut cmd=Command::new("powershell.exe");cmd.args(["-NoProfile","-NonInteractive","-Command","$ErrorActionPreference='Stop'; Invoke-Item -LiteralPath $env:VOID_OPEN_SAVE_DIR"]).env("VOID_OPEN_SAVE_DIR",&p);
 #[cfg(windows)] {use std::os::windows::process::CommandExt;cmd.creation_flags(0x08000000);}
 let out=cmd.output().map_err(err)?;if !out.status.success(){return Err(format!("Could not open {}: {}",p.display(),String::from_utf8_lossy(&out.stderr)))} Ok(())
}
fn base64_ps(bytes:&[u8])->String{const A:&[u8]=b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";let mut out=String::new();for c in bytes.chunks(3){let n=(u32::from(c[0])<<16)|(u32::from(*c.get(1).unwrap_or(&0))<<8)|u32::from(*c.get(2).unwrap_or(&0));for i in 0..4{out.push(if i>c.len(){'='}else{A[((n>>(18-i*6))&63) as usize] as char});}}out}
#[tauri::command] fn open_github()->Reply<()>{Command::new("explorer.exe").arg("https://github.com/EhRabz/VOID").spawn().map_err(err)?;Ok(())}
#[tauri::command] fn open_support()->Reply<()>{Command::new("explorer.exe").arg("https://ko-fi.com/ehrabz").spawn().map_err(err)?;Ok(())}
#[tauri::command] async fn heap2048(app:AppHandle)->Reply<String>{tauri::async_runtime::spawn_blocking(move||{let state=app.state::<Launcher>();let _g=state.operation.lock().map_err(err)?;if let Some(p)=state.child.lock().map_err(err)?.as_mut(){if p.try_wait().map_err(err)?.is_none(){return Err("Stop the game first".into())}}let exe=state.root.join("bin/larp.exe");let path=exe.to_string_lossy().replace("'","''");let inner=format!("& '{}' nv-profile --mb 2048; exit $LASTEXITCODE",path);let encoded=inner.encode_utf16().flat_map(|u|u.to_le_bytes()).collect::<Vec<_>>();let script=format!("$ErrorActionPreference='Stop'; $p=Start-Process -FilePath powershell.exe -ArgumentList '-NoProfile','-EncodedCommand','{}' -Verb RunAs -Wait -PassThru; exit $p.ExitCode",base64_ps(&encoded));let out=Command::new("powershell.exe").args(["-NoProfile","-Command",&script]).output().map_err(err)?;if !out.status.success(){return Err(format!("NVIDIA heap change failed or UAC cancelled: {}",String::from_utf8_lossy(&out.stderr)))}Ok("2048 MB NVIDIA heap applied (elevated process succeeded)".into())}).await.map_err(err)?}

#[tauri::command]
async fn hardware_info()->Reply<serde_json::Value>{tauri::async_runtime::spawn_blocking(||{
 let script=r#"$cpu=Get-CimInstance Win32_Processor | Select-Object -First 1; $ram=(Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory; $gpu=@(Get-CimInstance Win32_VideoController | ForEach-Object {$_.Name}); $nv=@(); if(Get-Command nvidia-smi -ErrorAction SilentlyContinue){$nv=@(nvidia-smi --query-gpu=name,memory.total --format=csv,noheader,nounits 2>$null)}; @{cpu=$cpu.Name;cores=$cpu.NumberOfCores;threads=$cpu.NumberOfLogicalProcessors;ram=$ram;gpu=$gpu;nv=$nv}|ConvertTo-Json -Compress"#;
 let mut cmd=Command::new("powershell.exe");cmd.args(["-NoProfile","-NonInteractive","-Command",script]);
 #[cfg(windows)] {use std::os::windows::process::CommandExt;cmd.creation_flags(0x08000000);}
 let out=cmd.output().map_err(err)?;if !out.status.success(){return Err("Hardware detection failed".into())}serde_json::from_slice(&out.stdout).map_err(err)
 }).await.map_err(err)?}
fn main(){if updater::worker_mode(){return}let root=match storage::root(){Ok(p)=>p,Err(e)=>{updater::message(&e);return}};if updater::startup_pending(&root){return}let exe=match std::env::current_exe(){Ok(p)=>p,Err(e)=>{updater::message(&err(e));return}};if let Some(old)=exe.parent(){if let Err(e)=storage::migrate(old,&root){updater::message(&e);return}};if let Err(e)=updater::prepare_current_runtime(&root,&exe){updater::message(&e);return}tauri::Builder::default().plugin(tauri_plugin_dialog::init()).setup(move |app|{let root=root.clone();if root.join(".void-update/pending").exists(){return Err("VOID update in progress. Finish the updater before launching.".into());}let data=app.path().document_dir()?.join("VOID").join("data");storage::prepare_data(&root,&data,std::env::current_exe()?.parent()).map_err(std::io::Error::other)?;let webview=root.join("launcher").join("webview");fs::create_dir_all(&webview)?;virage::bring_runs(&root);app.manage(Launcher{root,data,child:Mutex::new(None),operation:Mutex::new(()),io:Mutex::new(()),session:Mutex::new(None)});{let root=app.state::<Launcher>().root.clone();std::thread::spawn(move||{if updater::no_running().is_ok(){phone_windows::give_back(&root);}});}reports::catch_up(app.handle());let window=&app.config().app.windows[0];let w=tauri::WebviewWindowBuilder::from_config(app,window)?.data_directory(webview).title(concat!("VOID ",env!("CARGO_PKG_VERSION"))).build()?;w.set_icon(tauri::image::Image::new(include_bytes!("../icons/void-window.rgba"),256,256))?;Ok(())}).on_window_event(|w,event|{if matches!(event,WindowEvent::CloseRequested{..}){let state=w.state::<Launcher>();let _=stop(w.state::<Launcher>());if let Ok(mut child)=state.child.lock(){if let Some(p)=child.as_mut(){let code=p.wait().ok().and_then(|s|s.code());reports::closing(&state.root,code);phone_windows::give_back(&state.root);}};}}).invoke_handler(tauri::generate_handler![app_maker::app_drafts,app_maker::app_save,app_maker::app_live_push,app_maker::app_exe_info,hardware_info,save_manager::save_set,save_manager::pad_map,cache_location,choose_cache,open_saves,heap2048,open_support,open_github,load,defaults,save,check_game,sm610_nvidia,open_sm610_driver,prepare_sm610,shader_model_check,heap_status,launch,status,stop,clear_cache,open_logs,reports::reports_can,reports::log_text,reports::log_send,import_saves,mfg_status,install_mfg,benchmark::benchmark_stop,virage::virage_history,virage::virage_start,virage::virage_open,virage::virage_delete,virage::virage_link,virage::virage_save,updater::runtime_ready,updater::update_check,updater::update_install,updater::release_list,updater::release_plan,reset_controls,controls::controls_list,controls::controls_edit,mod_manager::mods_list,mod_manager::mods_scan,mod_manager::mods_import,mod_manager::mods_toggle,mod_manager::mods_remove,mod_manager::mods_open,options::options_list,options::options_set,options::options_reset]).run(tauri::generate_context!()).expect("VOID could not start");}
