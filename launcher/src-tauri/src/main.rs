#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use std::{collections::BTreeMap, fs, io::{BufRead, BufReader, Write}, path::{Path, PathBuf}, process::{Child, Command, Stdio}, sync::{Arc, Mutex}, thread, time::{SystemTime, UNIX_EPOCH}};
use serde::{Deserialize, Serialize};
mod session_gpu;
mod autobench;
mod render51;
mod render62;
mod render63;
mod updater;
mod storage;
mod sm610;
mod ditto;
mod controls;
mod save_manager;
mod mod_manager;
mod discord_presence;
mod app_maker;
mod phone_windows;
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};

const REQUIRED: &[(&str,&str)] = &[
 ("VOID_SHADER_MODEL","auto"),("LARP_RESOLUTION","2560x1440"),("LARP_DISPLAY_MODE","borderless"),("LARP_FRAME_RATE","unlimited"),
 ("LARP_UPSCALER","dlss"),("LARP_UPSCALER_SCALE","quality"),("LARP_DLSS_PRESET","L"),("LARP_FG_BACKEND","streamline"),("LARP_FRAME_GENERATOR","mvfg"),("LARP_FRAME_GENERATION","2x"),
 ("LARP_SUBRENDER_WORKERS","8"),("LARP_PRELOAD_THREADS","auto"),("VOID_PIPELINE_STARTUP","full"),("LARP_RAM_PRIORITY","0"),("LARP_GPU_DETILE","0"),("LARP_SKIP_INTRO","1"),
 ("LARP_INPLACE","0"),("LARP_HEAP_AHEAD","0"),("LARP_RECOMP","0"),("LARP_MFG_UNLOCKER","0"),("LARP_REFLEX_SLEEP","1"),("LARP_REFLEX","on")];
const OPTIONAL: &[(&str,&str)] = &[("LARP_FG_CAMERA","projection"),("LARP_DESCRIPTOR_STRIPES","1"),("LARP_COPY_MEMO","1"),("LARP_TEXTURE_AT_CACHE","1"),("LARP_WAIT_SPIN_US","50"),("LARP_TILE_QUEUE","1")];
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all="camelCase")]
struct Config { game: String, profile: String, values: BTreeMap<String,String>, optional: BTreeMap<String,bool>, theme: String, #[serde(default = "default_logging")] logging: bool, #[serde(default = "default_logging")] discord_presence: bool, #[serde(default)] setup_done: bool, #[serde(default)] shader_auto: bool }
fn default_logging()->bool { true }
struct Launcher { root: PathBuf, data: PathBuf, child: Mutex<Option<Child>>, operation: Mutex<()>, io: Mutex<()>, session: Mutex<Option<Arc<Mutex<fs::File>>>> }
type Reply<T> = Result<T,String>;
fn err(e: impl std::fmt::Display) -> String { e.to_string() }
fn game_ok(dir: &Path) -> bool { dir.join("game_scarlett_master.exe").is_file() }
fn default_config(root: &Path) -> Config {
 let old = fs::read_to_string(root.join("game-dir.txt")).unwrap_or_default();
 let mut game = old.trim().trim_matches('"').to_owned();
 if !game_ok(Path::new(&game)) { game = [root.join("game"),root.join("../game")].iter().find(|p|game_ok(p)).map(|p|p.to_string_lossy().into_owned()).unwrap_or_default(); }
 Config { game, profile:"series-x".into(), values:REQUIRED.iter().map(|(k,v)|(k.to_string(),v.to_string())).collect(), optional:OPTIONAL.iter().map(|(k,_)|(k.to_string(),false)).collect(), theme:"black-hole".into(), logging:true, discord_presence:true, setup_done:false, shader_auto:true }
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
fn session_log(root:&Path,forge:bool)->Reply<(PathBuf,Arc<Mutex<fs::File>>)> {
 let dir=if forge {root.join("forge").join("logs")}else{root.join("logs")};fs::create_dir_all(&dir).map_err(err)?;
 let now=SystemTime::now().duration_since(UNIX_EPOCH).map_err(err)?.as_millis();
 let path=dir.join(format!("void-{now}-{}.log",std::process::id()));
 let file=fs::OpenOptions::new().create_new(true).write(true).open(&path).map_err(err)?;
 let mut entries:Vec<_>=fs::read_dir(&dir).map_err(err)?.filter_map(Result::ok).filter(|e|e.file_type().is_ok_and(|t|t.is_file()) && e.file_name().to_string_lossy().starts_with("void-") && e.path().extension().is_some_and(|x|x=="log")).collect();
 entries.sort_by_key(|e|e.file_name());let n=if forge {0}else{entries.len().saturating_sub(10)};for e in entries.into_iter().take(n){if e.path()!=path{let _=fs::remove_file(e.path());}}
 Ok((path,Arc::new(Mutex::new(file))))
}
#[tauri::command] fn open_logs(state:State<Launcher>)->Reply<()> {let dir=state.root.join("logs");fs::create_dir_all(&dir).map_err(err)?;Command::new("explorer.exe").arg(dir).spawn().map_err(err)?;Ok(())}

fn validate(c:&Config)->Reply<()> {
 if !matches!(c.values.get("LARP_REFLEX").map(String::as_str).unwrap_or("on"),"off"|"on"|"boost"){return Err("Invalid NVIDIA Reflex mode".into());}
 if c.profile!="series-x" && c.profile!="series-s" { return Err("Invalid console profile".into()); }
 for (k,d) in REQUIRED { let v=c.values.get(*k).map(String::as_str).unwrap_or(d); if v.is_empty() || v.contains(&['\r','\n','\0'][..]) { return Err(format!("Invalid value for {k}")); }
 if ["LARP_GPU_DETILE","LARP_SKIP_INTRO","LARP_INPLACE","LARP_HEAP_AHEAD","LARP_RECOMP","LARP_MFG_UNLOCKER","LARP_REFLEX_SLEEP"].contains(k) && v!="0" && v!="1" {return Err("Invalid switch value".into())} }
 if !sm610::valid(c.values.get("VOID_SHADER_MODEL").map(String::as_str).unwrap_or("auto")){return Err("Invalid shader model".into())}
 let workers=c.values.get("LARP_PRELOAD_THREADS").map(String::as_str).unwrap_or("auto");
 if !matches!(workers,"auto"|"2"|"4"|"6"|"8"|"12"|"16"|"24"){return Err("Invalid shader worker limit".into())}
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
#[tauri::command] fn load(state:State<Launcher>)->Config {
 let mut c=default_config(&state.root);
 if let Ok(bytes)=fs::read(config_path(&state.root)) {if let Ok(saved)=serde_json::from_slice::<Config>(&bytes){c.game=saved.game;c.profile=saved.profile;c.theme=match saved.theme.as_str(){"black-hole"|"nebula"|"pulsar"|"supernova"|"event-horizon"|"aurora"=>saved.theme.clone(),"sour"=>"aurora".into(),"rocks"=>"supernova".into(),"old-fashioned"=>"event-horizon".into(),"irish-coffee"=>"black-hole".into(),"pickleback"=>"supernova".into(),_=>"black-hole".into()};c.logging=saved.logging;c.discord_presence=saved.discord_presence;c.setup_done=saved.setup_done;for (k,v) in saved.values{if c.values.contains_key(&k){c.values.insert(k,v);}}for(k,v)in saved.optional{if c.optional.contains_key(&k){c.optional.insert(k,v);}}}}
 let chosen=fs::read(config_path(&state.root)).ok().and_then(|b|serde_json::from_slice::<Config>(&b).ok()).is_some_and(|s|s.shader_auto);
 read_launch(&state.root,&mut c);
 // Up to 1.0.3 the default was a fixed 6.6. Automatic is taken once; a choice made after that is kept.
 if !chosen{c.values.insert("VOID_SHADER_MODEL".into(),"auto".into());}
 c.shader_auto=true;
 if c.values.get("LARP_FRAME_GENERATOR").is_some_and(|v|v=="off"){c.values.insert("LARP_FRAME_GENERATION".into(),"off".into());}
 c
}
#[tauri::command] fn defaults(state:State<Launcher>)->Config { default_config(&state.root) }
#[tauri::command] fn save(state:State<Launcher>,config:Config)->Reply<()> {let _guard=state.io.lock().map_err(err)?; validate(&config)?; let p=config_path(&state.root);fs::create_dir_all(p.parent().unwrap()).map_err(err)?;fs::write(p,serde_json::to_vec_pretty(&config).map_err(err)?).map_err(err)?;write_launch(&state.root,&config)}

#[tauri::command] fn import_saves(state:State<Launcher>,folder:String)->Reply<usize>{
 if autobench::ACTIVE.load(std::sync::atomic::Ordering::Acquire){return Err("AutoBench queue is active".into())}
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
 let client=reqwest::blocking::Client::builder().user_agent("VOID/1.0.4").timeout(std::time::Duration::from_secs(90)).build().map_err(err)?;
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
/// NVIDIA's shader heap for larp.exe in MB as the driver has it: 0 when it is not set, null without an NVIDIA driver.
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
 let line=text.lines().find(|l|l.starts_with("larp.exe:"))?;
 let rest=line.split_once("shader heap ")?.1;
 if rest.starts_with("not set"){return Some(0)}
 rest.split_once(" MiB")?.0.trim().parse().ok()
}
#[test] fn reads_the_drivers_heap(){
 assert_eq!(heap_mb("larp.exe: profile \"Larp (shader heap)\", shader heap 2048 MiB (0x80000000)"),Some(2048));
 assert_eq!(heap_mb("larp.exe: profile \"x\", shader heap not set (the driver's 512 MiB)"),Some(0));
 assert_eq!(heap_mb("larp.exe: in no profile, shader heap not set (the driver's 512 MiB)"),Some(0));
 assert_eq!(heap_mb("nothing"),None);
}
#[tauri::command] fn check_game(game:String)->bool {game_ok(Path::new(game.trim().trim_matches('"')))}
#[tauri::command] async fn launch(app:AppHandle,config:Config,forge:Option<bool>,forge_mode:Option<String>,forge_variant:Option<String>,warm_cache:Option<bool>)->Reply<()> {
 tauri::async_runtime::spawn_blocking(move || {
  let state=app.state::<Launcher>();
  launch_inner(app.clone(), &state, config, forge, forge_mode, forge_variant, warm_cache, None)
 }).await.map_err(err)?
}
fn launch_inner(app:AppHandle,state:&Launcher,mut config:Config,forge:Option<bool>,forge_mode:Option<String>,forge_variant:Option<String>,warm_cache:Option<bool>,auto:Option<&autobench::Run>)->Reply<()> {
 if autobench::ACTIVE.load(std::sync::atomic::Ordering::Acquire) && auto.is_none(){return Err("AutoBench queue is active".into())}
 let _operation=state.operation.lock().map_err(err)?;
 if autobench::ACTIVE.load(std::sync::atomic::Ordering::Acquire) && auto.is_none(){return Err("AutoBench queue is active".into())}
 let warm_cache=warm_cache.unwrap_or(false);
 let forge=forge.unwrap_or(false);
 if warm_cache && forge {return Err("Cache warming is a separate operation".into())}
 let requested_mode=forge_mode.as_deref().unwrap_or("light");
 let v70=(!forge && requested_mode=="play70") || (forge && requested_mode=="void70" && !warm_cache);
 let cascade75=forge && auto.is_some() && !warm_cache && requested_mode=="void75";
 let mrt77=forge && auto.is_some() && !warm_cache && requested_mode=="void77";
 let cascade76=forge && auto.is_some() && !warm_cache && requested_mode=="void76";
 let pressure72=forge && !warm_cache && matches!(requested_mode,"void72"|"void74");
 let traversal73=forge && !warm_cache && matches!(requested_mode,"void73"|"void74");
 let play69=!forge && !warm_cache && requested_mode=="play69";
 let integrated69=play69 || (forge && !warm_cache && matches!(requested_mode,"schedule-async-5-off-lpt-dynamic-nosleep-opt-integrated69"|"schedule-async-5-off-lpt-dynamic-nosleep-opt-integrated69p"));
 let hot67=forge && matches!(requested_mode,"schedule-async-5-off-lpt-dynamic-nosleep-opt-hot67"|"schedule-async-5-off-lpt-dynamic-nosleep-opt-hot67p");
 let regions68=forge && matches!(requested_mode,"schedule-async-5-off-lpt-dynamic-nosleep-opt-regions68"|"schedule-async-5-off-lpt-dynamic-nosleep-opt-regions68p");
 // Translate experiment names before choosing the recording and queue modes.
 let (base_mode,graph_mode,profile_timing)=if mrt77 {
    ("schedule-async-5-off-lpt-dynamic-nosleep-opt-gpu-zones","off",false)
 } else if v70 && forge {
    ("schedule-async-5-off-lpt-dynamic-nosleep-opt-detile","off",false)
 } else if pressure72 || traversal73 || cascade75 || cascade76 {
    ("schedule-async-5-off-lpt-dynamic-nosleep-opt-detile","off",false)
 } else if play69 {("schedule-async-5-off-lpt-dynamic-nosleep-opt-render6","adaptive63",false)} else {render51::profile61(requested_mode,forge && !warm_cache)};
 let (mode,perf_port)=match base_mode.rsplit_once("-opt-") {
  Some(("schedule-async-5-off-lpt-dynamic-nosleep",p @ ("render6"|"render6p"|"overlap"|"overlap-serial"|"overlap-compute"|"overlap-copy"|"overlap-wait"|"overlap-combo"|"overlap-profile"))) if (forge || play69) && !warm_cache => ("schedule-async-5-on-lpt-dynamic-nosleep",p),
  Some(("schedule-async-5-off-lpt-dynamic-nosleep",p @ ("query"|"counters"|"texture"|"all"|"submit"|"descriptor"|"upload"|"stage2"|"staged-control"|"detile"|"region-dag"|"render51"|"render6s"|"priority"|"storage"|"stage3"|"stage23"|"barrier"|"range"|"stage4"|"tl-refit"|"tl-original"|"one-queue"|"no-compact"|"tl-combo"|"serial-rt"|"copy-legacy"|"gpu-timing"|"gpu-zones"|"present-direct"|"relay-copy"|"sync-copy"|"copy-present"|"shadow-exact"|"stage7"))) if forge && !warm_cache => ("schedule-async-5-off-lpt-dynamic-nosleep",p),
  _ => (requested_mode,"off"),
 };
 let v6=matches!(perf_port,"render6"|"render6s"|"render6p");
 let variant=if v6||perf_port=="render51" {"stock"} else if matches!(perf_port,"shadow-exact"|"stage7") {"shadow-exact-combo-v3"} else {forge_variant.as_deref().unwrap_or("stock")};
 let recall=matches!(mode,"recall"|"recall-adaptive");
 let adaptive=mode=="recall-adaptive";
 // Local async lab matrix; only stock five-worker mode may use async.
 let lab_request=mode.strip_prefix("schedule-async-").and_then(|raw| {
  let (raw,nosleep)=match raw.strip_suffix("-nosleep"){Some(v)=>(v,true),None=>(raw,false)};
  let (base,lpt)=if let Some(v)=raw.strip_suffix("-lpt-on"){(v,"on")}else if let Some(v)=raw.strip_suffix("-lpt-dynamic"){(v,"dynamic")}else{(raw,"off")};
  let workers=match base{"5-on"|"5-off"=>"5","6-off"=>"6","7-off"=>"7","8-off"=>"8",_=>return None};
  Some((base,workers,lpt,nosleep))
 });
 let async_lab=lab_request.is_some();
 let schedule=async_lab||matches!(mode,"schedule-baseline"|"schedule-memo"|"schedule-independent"|"schedule-trace"|"schedule-reflex-nosleep"|"schedule-reflex-trace");
 let memo=mode=="schedule-memo";
 let independent=mode=="schedule-independent";
 let no_reflex_sleep=matches!(mode,"schedule-reflex-nosleep"|"schedule-reflex-trace")||lab_request.is_some_and(|(_,_,_,nosleep)|nosleep);
 let schedule_trace=matches!(mode,"schedule-trace"|"schedule-reflex-trace");
 if forge && (!(async_lab||matches!(mode,"full"|"light"|"native"|"recall"|"recall-adaptive"|"schedule-baseline"|"schedule-memo"|"schedule-independent"|"schedule-trace"|"schedule-reflex-nosleep"|"schedule-reflex-trace")) || !matches!(variant,"stock"|"shadow-bitplane-v1"|"shadow-control-v2"|"foliage-late-v1"|"shadow-exact-combo-v3")){return Err("Invalid Forge experiment".into())}
 // Only explicitly selected Ports VII shadow experiments may combine a candidate with scheduling.
 let ports_vii_shadow=forge && !warm_cache && schedule && !recall && matches!(perf_port,"shadow-exact"|"stage7") && variant=="shadow-exact-combo-v3";
 if forge && (recall||schedule) && variant!="stock" && !ports_vii_shadow {return Err("Recall and Scheduling captures require Stock shaders".into())}
 validate(&config)?;
 let requested=config.clone();
 let controlled=forge && mode!="native";
 if controlled {if schedule {config.values.insert("LARP_REFLEX_SLEEP".into(),(if no_reflex_sleep{"0"}else{"1"}).into());}config.values.insert("LARP_SUBRENDER_WORKERS".into(),lab_request.map(|(_,workers,_,_)|workers).unwrap_or("8").into());config.values.insert("LARP_FRAME_GENERATOR".into(),"off".into());config.values.insert("LARP_MFG_UNLOCKER".into(),"0".into());config.optional.insert("LARP_FG_CAMERA".into(),false);}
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
 let stock_only=variant!="stock" && !ports_vii_shadow;
 if wanted=="6.10" && stock_only {return Err("SM 6.10 testing requires Stock Forge shaders.".into())}
 // Forge's own shader variants are built at 6.6, so Automatic means 6.6 for them.
 let wanted=if wanted=="auto" && stock_only {"6.6"} else {wanted};
 if wanted!="6.6" {updater::no_running()?;}
 let (shader_model,info)=sm610::resolve(&state.root,&app,wanted)?;
 let modern=shader_model=="6.10";
 let _=app.emit("void-log",format!("[VOID] {info}"));let _=app.emit("void-shader-model",&shader_model);
 let wants_ditto=!warm_cache||config.values.get("LARP_UPSCALER").is_some_and(|v|v=="dittosr");
 let ditto_path=if wants_ditto {Some(ditto::prepare(&state.root,&app)?)}else{None};
 let mut cmd=Command::new(exe);cmd.current_dir(&bin);
 mod_manager::configure(&state.root,&mut cmd,!forge && !warm_cache)?;
 cmd.env("VOID_HOT67",if hot67 || regions68 || cascade75 || cascade76{"1"}else{"0"});
 cmd.env_remove("LARP_DITTOSR_PATH");if let Some(p)=ditto_path {cmd.env("LARP_DITTOSR_PATH",p);}
 if warm_cache {cmd.arg("warm-cache").arg(game.join("game_scarlett_master.exe")).arg("--console").arg(&config.profile);}
 else {cmd.arg("run").arg(game.join("game_scarlett_master.exe")).arg("--execute").arg("--console").arg(&config.profile).arg("--");
 if config.values.get("LARP_SKIP_INTRO").map(String::as_str).unwrap_or("1")=="1" {cmd.arg("-skipToIIS");}}
 cmd.env("LARP_GAME_DIR",&game).env("LARP_CACHE_DIR",&cache).env("LARP_DATA_DIR",&data).env("LARP_SHADER_REPLACE",bin.join("shader-replace")).env("LARP_SDL_PATH",&bin).env("LARP_DLSS_PATH",bin.join("dlss")).env("LARP_STREAMLINE_DIR",bin.join("streamline")).env("LARP_FSR_PATH",bin.join("fsr"));
 for(k,d)in REQUIRED{cmd.env(*k,config.values.get(*k).map(String::as_str).unwrap_or(d));}
 // The engine gets the model itself, never "auto". 6.6 to 6.9 share one pipeline cache: it is kept by shader contents.
 cmd.env("VOID_SHADER_MODEL",&shader_model).env("VOID_REQUIRE_SM610",if modern{"1"}else{"0"}).env("LARP_SM_6_10",if modern{"1"}else{"0"}).env_remove("LARP_AGILITY");
 if mrt77 {
    let pipelines=state.root.join("forge/pipelines/void77").join(if modern {"sm610"} else {"sm66"});
    fs::create_dir_all(&pipelines).map_err(|e|format!("Cannot create V77 pipeline cache at {} ({e})",pipelines.display()))?;
    cmd.env("LARP_PIPELINE_CACHE_DIR",&pipelines);
    let _=app.emit("void-log",format!("[V77] Isolated pipeline cache at {}",pipelines.display()));
 } else if modern {let pipelines=cache.join("sm610-pipelines");fs::create_dir_all(&pipelines).map_err(err)?;cmd.env("LARP_PIPELINE_CACHE_DIR",&pipelines);}else{cmd.env_remove("LARP_PIPELINE_CACHE_DIR");}
 cmd.env_remove("LARP_PRELOAD").env_remove("LARP_PIPELINE_DEMAND_ONLY").env_remove("LARP_PIPELINE_WAIT");
 if warm_cache {cmd.env("VOID_PIPELINE_STARTUP","full").env("LARP_PIPELINE_HOLD_PRIORITY","normal");}
 if config.values.get("LARP_PRELOAD_THREADS").map(String::as_str).unwrap_or("auto")=="auto" {
  cmd.env_remove("LARP_PRELOAD_THREADS").env_remove("LARP_PRELOAD_CPU");
 }
 for(k,v)in OPTIONAL{cmd.env_remove(*k);if config.optional.get(*k)==Some(&true){cmd.env(*k,*v);}}
 // A zero frame count is the supported upstream Off mechanism; "off" is a UI sentinel.
 if config.values.get("LARP_FRAME_GENERATOR").is_some_and(|v|v=="off"){cmd.env_remove("LARP_FRAME_GENERATOR").env("LARP_FRAME_GENERATION","0").env("LARP_XESS_FG","0");}
 if auto.is_some_and(|r|!r.play){cmd.env("LARP_NO_MODS","1");} if forge {cmd.env("LARP_NO_MODS","1");if controlled {cmd.env("LARP_XESS_FG","0");}}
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
 cmd.env_remove("LARP_CARD_TIMES").env_remove("VOID_FORGE_PROFILE").env_remove("VOID_FORGE_PROBES").env_remove("VOID_RECALL_AUDIT").env_remove("VOID_RECALL_RESIDENCY").env_remove("VOID_SCHEDULE").env_remove("VOID_ASYNC_LAB");
 cmd.env("VOID_OPT_QUERY_POOL",if matches!(perf_port,"query"|"all"){"1"}else{"0"});
 cmd.env("VOID_OPT_COUNTER_SHARDS",if matches!(perf_port,"counters"|"all"){"1"}else{"0"});
 cmd.env("VOID_OPT_TEXTURE_CACHE",if matches!(perf_port,"texture"|"all"){"1"}else{"0"});
 cmd.env("VOID_OPT_SUBMIT_COALESCE",if matches!(perf_port,"submit"|"stage2"|"stage23"){"1"}else{"0"});
 cmd.env("VOID_OPT_DESCRIPTOR_BITS",if matches!(perf_port,"descriptor"|"stage2"|"stage23"){"1"}else{"0"});
 cmd.env("VOID_OPT_UPLOAD_COALESCE",if matches!(perf_port,"upload"|"stage2"|"stage23"){"1"}else{"0"});
 cmd.env("VOID_OPT_GPU_DETILE",if matches!(perf_port,"render6"|"render6p"|"detile"|"region-dag"|"render51"|"render6s"|"stage3"|"stage23"|"barrier"|"range"|"stage4"|"tl-refit"|"tl-original"|"one-queue"|"no-compact"|"tl-combo"|"serial-rt"|"copy-legacy"|"gpu-timing"|"gpu-zones"|"present-direct"|"relay-copy"|"sync-copy"|"copy-present"|"shadow-exact"|"stage7"|"overlap"|"overlap-serial"|"overlap-compute"|"overlap-copy"|"overlap-wait"|"overlap-combo"|"overlap-profile"){"1"}else{"0"});
 cmd.env("VOID_OPT_PIPELINE_PRIORITY",if matches!(perf_port,"priority"|"stage3"|"stage23"){"1"}else{"0"});
 cmd.env("VOID_OPT_STORAGE_BATCH",if matches!(perf_port,"storage"|"stage3"|"stage23"){"1"}else{"0"});
 cmd.env("VOID_OPT_BARRIER_COMPACT",if matches!(perf_port,"barrier"|"stage4"){"1"}else{"0"});
 cmd.env("VOID_OPT_RANGE_APPEND",if matches!(perf_port,"range"|"stage4"){"1"}else{"0"});
 // Q/S isolate the staged fallback. ReBAR remains enabled for every other J-based capture.
 if forge && !warm_cache && (mode=="schedule-async-5-off-lpt-dynamic-nosleep"||v6||matches!(perf_port,"overlap"|"overlap-serial"|"overlap-compute"|"overlap-copy"|"overlap-wait"|"overlap-combo"|"overlap-profile")) {
  cmd.env("LARP_REBAR_FED_HEAP",if matches!(perf_port,"upload"|"staged-control"){"0"}else{"1"});
 }
 cmd.env_remove("VOID_AUTOBENCH_INPUT").env_remove("VOID_AUTOBENCH_ENVIRONMENT");
 if let Some(r)=auto {
  cmd.env("VOID_AUTOBENCH_INPUT",&r.control)
     .env("VOID_AUTOBENCH_ENVIRONMENT",r.control.with_extension("environment"))
     // The optional dynamic-weather watchdog can release persistent weather.
     .env("LARP_WEATHER_FIX","0");
 }
 cmd.env("VOID_PAD_MAP",state.root.join("pad-map.txt"));
 cmd.env("VOID_APPS_PATH",state.root.join("apps").join("registry.json"));
 app_maker::configure_launch(&mut cmd, !warm_cache);
 cmd.env("LARP_CONTROLS_INI",auto.map(|r|r.controls_ini.clone()).unwrap_or_else(||state.root.join("controls.ini")));
 cmd.env("VOID_SETTINGS_LOCKED",if controlled{"1"}else{"0"}).env("VOID_LAUNCH_INI",auto.map(|r|r.launch_ini.clone()).unwrap_or_else(||launch_path(&state.root))).env("VOID_MFG_INSTALLED",if mfg_present(&state.root){"1"}else{"0"});
 let mut candidate_hashes:Vec<String>=Vec::new();
 if forge {
  cmd.env("VOID_FORGE_PROFILE","1");
  cmd.env_remove("LARP_NVIDIA_SHADOW_REPLACE").env_remove("LARP_SHADER_REPLACE_SKIP");
  if recall {
   use sha2::{Digest,Sha256};
   let marker:serde_json::Value=serde_json::from_slice(&fs::read(state.root.join("setup").join("engine.json")).map_err(|_|"Build the Recall engine with Build VOID.cmd first")?).map_err(err)?;
   let actual=format!("{:x}",Sha256::digest(fs::read(bin.join("larp.exe")).map_err(err)?));
   if marker["recall_audit"].as_u64()!=Some(1)||marker["recall_residency"].as_u64()!=Some(1)||marker["binary"].as_str()!=Some(actual.as_str()){return Err("Recall engine not built or binary changed. Run Build VOID.cmd normally.".into())}
   cmd.env("VOID_RECALL_AUDIT","1").env("VOID_RECALL_RESIDENCY",if adaptive{"1"}else{"0"});
  } else if schedule {
   use sha2::{Digest,Sha256};
   let marker:serde_json::Value=serde_json::from_slice(&fs::read(state.root.join("setup").join("engine.json")).map_err(|_|"Build VOID 3.3 engine first")?).map_err(err)?;
   let actual=format!("{:x}",Sha256::digest(fs::read(bin.join("larp.exe")).map_err(err)?));
   if marker["schedule"].as_u64()!=Some(1)||marker["binary"].as_str()!=Some(actual.as_str()){return Err("Scheduling engine not built or binary changed. Run Build VOID.cmd normally.".into())}
   if matches!(perf_port,"present-direct"|"relay-copy"|"sync-copy"|"copy-present"|"shadow-exact"|"stage7") && marker["ports_vii"].as_u64()!=Some(1) {return Err("Build Ports VII engine before benchmarking".into())}
   if matches!(perf_port,"overlap"|"overlap-serial"|"overlap-compute"|"overlap-copy"|"overlap-wait"|"overlap-combo"|"overlap-profile") && marker["ports_viii"].as_u64()!=Some(1) {return Err("Build Ports VIII engine before benchmarking".into())}
   if perf_port=="region-dag" && marker["void5_backend"].as_u64()!=Some(1) {return Err("Build the VOID 5 engine first".into())}
   if integrated69 && marker["void692_guard"]!=1{return Err("Rebuild VOID 1.0.4 first".into())}
   if matches!(graph_mode,"native64"|"shader64") && marker["void64_backend"]!=1{return Err("Run Build VOID.cmd normally for the 6.4 engine".into())}
   if graph_mode=="shaders66" && marker["void66_backend"]!=1{return Err("Run Build VOID.cmd normally for the 6.6 engine".into())}
   if graph_mode=="lighting65" && marker["void65_backend"]!=1{return Err("Run Build VOID.cmd normally for the 6.5 engine".into())}
   if graph_mode.ends_with("63") && marker["void63_backend"]!=1{return Err("Run Build VOID.cmd normally for the 6.3 engine".into())}
   if graph_mode.ends_with("62") && marker["void62_backend"]!=1{return Err("Run Build VOID.cmd normally for the 6.2 engine".into())}
   if graph_mode!="off" && marker["void61_backend"].as_u64()!=Some(1){return Err("Run Build VOID.cmd to build the 6.1 engine first".into())}
   if v6 && marker["void6_backend"].as_u64()!=Some(1){return Err("Rebuild VOID 6 before running V6".into())}
   if v6 || perf_port=="render51" || (auto.is_some() && perf_port=="detile") {
    let (folder,key)=if regions68{if !marker["void68_shaders"].is_string(){return Err("V68 missing. Check DXC build log.".into())} ("void68","void68_shaders")}else if hot67{if !marker["void67_shaders"].is_string(){return Err("V67 shaders not compiled; check DXC log.".into())} ("void67","void67_shaders")}else if graph_mode=="shaders66"{if !marker["void66_shaders"].is_string(){return Err("Optional V66 shaders were not compiled. Check the DXC build log.".into())} ("void66","void66_shaders")}else if graph_mode=="lighting65"{if !marker["void65_lighting"].is_string(){return Err("Optional V65L lighting shaders were not compiled. Check the DXC build log.".into())} ("void65","void65_lighting")}else if graph_mode=="shadow62"{if !marker["void62_shadow"].is_string(){return Err("Optional V62H was not compiled. Check the DXC build log.".into())} ("void62","void62_shadow")}else if perf_port=="render51"{("void51","void51_shaders")}else{("shader-replace","void51_stock")};
    let dir=bin.join(folder);
    let id=render51::identity(&dir)?;
    if marker[key].as_str()!=Some(id.as_str()){return Err(format!("Shader tree differs from this engine build ({folder}). Rebuild VOID 6 in a fresh checkout."))}
    if perf_port=="render51" || matches!(graph_mode,"shadow62"|"lighting65"|"shaders66"){candidate_hashes.push(id);}
    cmd.env("LARP_SHADER_REPLACE",dir);
   }
   cmd.env("VOID_SCHEDULE",if memo{"memo"}else{"baseline"}).env("LARP_SUBRENDER_LPT","dynamic").env("LARP_LPT_HOIST_DEP",if independent{"off"}else{"cap6"}).env("LARP_ONE_QUEUE","0");
   cmd.env("LARP_REFLEX_SLEEP",if no_reflex_sleep{"0"}else{"1"});
   if let Some((base,_,lpt,_))=lab_request {cmd.env("VOID_ASYNC_LAB",base).env("LARP_SUBRENDER_LPT",lpt).env("LARP_LPT_HOIST_DEP","off");}
   if schedule_trace {cmd.env("LARP_CARD_TIMES","1").env("VOID_FORGE_PROBES","64");}
  } else if mode!="native" {cmd.env("LARP_CARD_TIMES","1").env("VOID_FORGE_PROBES",if mode=="light"{"64"}else{"8"});}
  // Translated shaders, decoded storage and images remain in the common cache.
  // Only pipeline blobs need an isolated per-variant, per-binary directory.
  if variant!="stock" {
   let dir=state.root.join("forge").join("variants").join(variant);
   let manifest_dir=state.root.join("forge").join("manifests");
   let manifest_path=manifest_dir.join(format!("{variant}.json"));
   let legacy=dir.join("void-variant.json");
   if !manifest_path.is_file() && legacy.is_file() {fs::create_dir_all(&manifest_dir).map_err(err)?;fs::rename(&legacy,&manifest_path).map_err(err)?;}
   let manifest:serde_json::Value=serde_json::from_slice(&fs::read(&manifest_path).map_err(|_|"Build the selected candidate first: Build VOID.cmd forge")?).map_err(err)?;
   let shader=match variant {"foliage-late-v1"=>"d9fcb8a4425fc59b.pixel",_=>"191ecaed66eea3b1.compute"};
   if manifest["id"].as_str()!=Some(variant)||manifest["shader"].as_str()!=Some(shader)||manifest["source_commit"].as_str()!=Some("a52133514dc98c47967c915f0180b2de70d8b831"){return Err("Invalid Forge variant manifest".into())}
   use sha2::{Digest,Sha256};
   let name=format!("{shader}.dxil");
   let mut distinct=false;
   for (i,sub) in ["","heap-2097152"].iter().enumerate(){
    let path=dir.join(*sub).join(&name);
    let actual=format!("{:x}",Sha256::digest(fs::read(path).map_err(err)?));
    let original=format!("{:x}",Sha256::digest(fs::read(bin.join("shader-replace").join(*sub).join(&name)).map_err(err)?));
    if manifest["records"][i]["candidate"].as_str()!=Some(actual.as_str())||manifest["records"][i]["original"].as_str()!=Some(original.as_str()){return Err("Candidate or stock shader hash mismatch; rebuild variant in a fresh folder".into())}
    distinct|=actual!=original;candidate_hashes.push(actual);
   }
   if !distinct{return Err("Candidate is identical to stock".into())}
   let key=format!("{:x}",Sha256::digest(candidate_hashes.join(":"))); 
   let pipelines=state.root.join("forge").join("pipelines").join(variant).join(key);
   fs::create_dir_all(&pipelines).map_err(err)?;
   cmd.env("LARP_SHADER_REPLACE",&dir).env("LARP_PIPELINE_CACHE_DIR",&pipelines);
   if shader=="191ecaed66eea3b1.compute" {cmd.env("LARP_NVIDIA_SHADOW_REPLACE","o3");}
  }
 }
 if warm_cache {cmd.env_remove("LARP_FG_BACKEND").env("LARP_FRAME_GENERATION","0").env("LARP_MFG_UNLOCKER","0").env_remove("LARP_MFG_UNLOCKER_DLL").env("LARP_NO_MODS","1");}
 if let Some(r)=auto {let mut text=format!("profile={}\n",config.profile);for(k,v)in &config.values{text.push_str(&format!("{k}={v}\n"));}for(k,v)in &config.optional{text.push_str(&format!("{k}={}\n",if *v{1}else{0}));}fs::write(&r.launch_ini,text).map_err(err)?;}else if !controlled && !warm_cache {write_launch(&state.root,&config)?;}
 // Record only explicit engine-related environment changes, never the entire inherited environment.
 // Ports V: existing engine paths; explicit T defaults, no quality settings changed.
 if forge && !warm_cache && matches!(perf_port,"render6"|"render6p"|"detile"|"region-dag"|"render51"|"render6s"|"barrier"|"range"|"stage4"|"tl-refit"|"tl-original"|"one-queue"|"no-compact"|"tl-combo"|"serial-rt"|"copy-legacy"|"gpu-timing"|"gpu-zones"|"present-direct"|"relay-copy"|"sync-copy"|"copy-present"|"shadow-exact"|"stage7"|"overlap"|"overlap-serial"|"overlap-compute"|"overlap-copy"|"overlap-wait"|"overlap-combo"|"overlap-profile") {
  cmd.env("LARP_RT_TL_REFIT",if matches!(perf_port,"tl-refit"|"tl-combo"){"1"}else{"0"});
  cmd.env("LARP_RT_TL_REFIT_EVERY","8");
  cmd.env("LARP_RT_FAST_BUILD_TLAS",if matches!(perf_port,"tl-original"|"tl-combo"){"0"}else{"1"});
  cmd.env("LARP_ONE_QUEUE",if graph_mode=="serial" || matches!(perf_port,"one-queue"|"overlap-serial"){"1"}else{"0"});
  cmd.env("LARP_RT_OWN_COMPACTION",if perf_port=="no-compact"{"0"}else{"1"});
  cmd.env("LARP_RT_PARALLEL_BLAS",if perf_port=="serial-rt"{"0"}else{"1"});
  cmd.env("LARP_OPT_COPY_BATCH",if perf_port=="copy-legacy"{"0"}else{"1"});
 }
 cmd.env("VOID_MRT77",if mrt77 {"1"} else {"0"});
 if forge && !warm_cache && (profile_timing || matches!(perf_port,"gpu-timing"|"gpu-zones"|"overlap-profile"|"render6p")) {
  cmd.env("LARP_CARD_TIMES","1").env("VOID_FORGE_PROBES","64").env("VOID_GPU_ZONES_COARSE",if matches!(perf_port,"gpu-zones"|"overlap-profile"){"1"}else{"0"});
 }
 cmd.env("VOID_OPT_PRESENT_DIRECT",if matches!(perf_port,"present-direct"|"copy-present"|"stage7"){"1"}else{"0"});
 cmd.env("VOID_OPT_RELAY_COPY",if matches!(perf_port,"relay-copy"|"copy-present"|"stage7"){"1"}else{"0"});
 cmd.env("VOID_OPT_SYNC_COPY",if matches!(perf_port,"sync-copy"|"copy-present"|"stage7"){"1"}else{"0"});
 cmd.env("VOID_VIII_COMPUTE_HIGH",if matches!(perf_port,"overlap-compute"|"overlap-combo"){"1"}else{"0"});
 cmd.env("VOID_VIII_COPY_HIGH",if matches!(perf_port,"overlap-copy"|"overlap-combo"){"1"}else{"0"});
 cmd.env("VOID_VIII_MAX_WAIT",if matches!(perf_port,"overlap-wait"|"overlap-combo"){"1"}else{"0"});
 cmd.env("VOID_VIII_FRAME_US",if auto.is_some(){"1"}else{"0"});
 cmd.env("VOID_FRAME_GRAPH",graph_mode);
 cmd.env("LARP_VOID69",if integrated69{"1"}else{"0"});
 if integrated69 {
    cmd.env("VOID_OPT_BARRIER_COMPACT","0").env("VOID_OPT_RANGE_APPEND","1");
    cmd.env("LARP_OPT_COPY_BATCH","1").env("LARP_ONE_QUEUE","0").env("VOID_ASYNC_LAB","5-on")
       .env("LARP_SUBRENDER_WORKERS","5").env("LARP_SUBRENDER_LPT","dynamic")
       .env("LARP_LPT_HOIST_DEP","off").env("VOID_SCHEDULE","baseline");
    if play69 {
        // Only Play. Keep the benchmark profile identical to 1.1.0.
        // The engine validates the worker count and title switch at startup.
        cmd.env("VOID_ASYNC_LAB","5-off");
        let marker:serde_json::Value=serde_json::from_slice(&fs::read(state.root.join("setup/engine.json")).map_err(err)?).map_err(err)?;
        if marker["void692_guard"]!=1{return Err("Run Build VOID.cmd for the 1.0.4 engine first".into())}
        cmd.env("LARP_SHADER_REPLACE",bin.join("shader-replace"));
    }
 }
 cmd.env("LARP_SHIFT64",if integrated69 || graph_mode=="shader64"{"1"}else{"0"});
 cmd.env("VOID_RENDERER",if v6{"v6"}else if forge && perf_port=="render51"{"ay"}else{"stock"});
 cmd.env("LARP_VOID5_BACKEND",if v6{"6"}else if perf_port=="region-dag"{"1"}else{"0"});
 if (forge || play69) && matches!(perf_port,"render6"|"render6p"|"detile"|"region-dag"|"render51"|"render6s") {
  let pipelines=state.root.join("forge").join("pipelines").join("void5").join(match perf_port {
     _ if integrated69=>"v692-original-queues".to_owned(),
     _ if graph_mode=="shaders66"=>format!("v66-shaders-{}",candidate_hashes.first().ok_or("Missing V66 shader hash")?),
     _ if regions68=>format!("v68-regions-{}",candidate_hashes.first().ok_or("Missing V68 hash")?),
     _ if hot67=>format!("v67-shadow-{}",candidate_hashes.first().ok_or("Missing V67 hash")?),
     _ if graph_mode=="lighting65"=>format!("v65-lighting-{}",candidate_hashes.first().ok_or("Missing V65L shader hash")?),
     _ if graph_mode=="shadow62"=>format!("v62-shadow-{}",candidate_hashes.first().ok_or("Missing V62H shader hash")?),
     _ if graph_mode=="shader64"=> "v64-shader".to_owned(),
     _ if graph_mode=="native64"=> "v64-native".to_owned(),
     _ if graph_mode.ends_with("63")=>format!("v63-{graph_mode}"),
     _ if graph_mode.ends_with("62")=>format!("v62-{graph_mode}"),
     _ if graph_mode!="off"=>format!("v61-{graph_mode}"),
     "render6"|"render6s"|"render6p"=>format!("v6-{perf_port}"), "region-dag"=>"region-dag".to_owned(), "render51"=>format!("ay-{}",candidate_hashes.first().ok_or("Missing AY manifest")?), _=>"stock".to_owned()
  });
  fs::create_dir_all(&pipelines).map_err(err)?;
  cmd.env("LARP_PIPELINE_CACHE_DIR",pipelines);
 }
 cmd.env_remove("VOID_SHADER79");
 cmd.env_remove("VOID_V78");
 if let Some(r)=auto.filter(|r|!r.play) {
    // Never the Play preference: every benchmark names its own.
    cmd.env("LARP_TILE_QUEUE",if r.tile_queue {"1"} else {"0"});
    cmd.env("VOID_ASYNC_LAB",r.async_mode);
    if r.shader79!=0 {
        let dir=state.root.join("forge/pipelines/v79").join(r.shader79.to_string())
            .join(if modern {"sm610"} else {"sm66"});
        fs::create_dir_all(&dir).map_err(err)?;
        cmd.env("VOID_SHADER79",r.shader79.to_string()).env("LARP_PIPELINE_CACHE_DIR",dir)
           .env("LARP_SUBRENDER_WORKERS","8").env("LARP_ONE_QUEUE","0")
           .env_remove("LARP_CARD_TIMES");
    }
    if r.tiles80 {
        // T's profile asks for five workers: the pair runs with eight, as V79's does.
        cmd.env("LARP_SUBRENDER_WORKERS","8").env("LARP_ONE_QUEUE","0")
           .env_remove("LARP_CARD_TIMES");
    }
    if r.fence_mode!="off" {
        cmd.env("VOID_V78",r.fence_mode).env("LARP_WDDM_BATCH","1")
           .env("LARP_ONE_QUEUE","0").env("VOID_SCHEDULE","baseline")
           .env("LARP_SUBRENDER_WORKERS",if r.async_mode=="8-off"{"8"}else{"5"});
        if r.gpu_timing { cmd.env("LARP_CARD_TIMES","1").env("VOID_GPU_ZONES_COARSE","1"); }
        else { cmd.env_remove("LARP_CARD_TIMES"); }
    }
 }
 // V70 uses regular Play scheduling and the configured worker count.
 // In Forge, match T's controls so a shader comparison does not also change CPU policy.
 cmd.env("VOID_RENDER70",if v70{"1"}else{"0"});
 cmd.env("VOID_NATIVE_RT71",if v70{"1"}else{"0"});
 // Explicitly reset both new switches for every non-candidate (including T).
 cmd.env("VOID_CASCADE75",if cascade75{"1"}else{"0"});
 cmd.env("VOID_CASCADE76",if cascade76{"1"}else{"0"});
 if cascade75 || cascade76 {
    let (folder,key)=if cascade76 {("void76","void76_shaders")} else {("void75","void75_shaders")};
    let marker:serde_json::Value=serde_json::from_slice(&fs::read(state.root.join("setup/engine.json")).map_err(err)?).map_err(err)?;
    let id=render51::identity(&bin.join(folder))?;
    if marker[key].as_str()!=Some(id.as_str()) {
        return Err(format!("{folder} cascade files differ from the build. Run Build VOID.cmd."))
    }
    let pipelines=state.root.join("forge/pipelines").join(folder).join(if modern {"sm610"} else {"sm66"}).join(&id);
    fs::create_dir_all(&pipelines).map_err(err)?;
    cmd.env("LARP_PIPELINE_CACHE_DIR",pipelines);
    let _=app.emit("void-log",if cascade76 {"[V76] Looped PCSS and contact shadows"} else {"[V75] Shared cascade filter on T settings"});
 }
 cmd.env("VOID_SHADER_PRESSURE72",if pressure72{"1"}else{"0"});
 cmd.env("VOID_RT_TRAVERSAL73",if traversal73{"1"}else{"0"});
 // Pressure changes translated DXIL and therefore gets a separate PSO namespace.
 // V74 reuses V72's shaders; acceleration-structure hints do not alter bytecode.
 if pressure72 {
    let pipelines=state.root.join("forge/pipelines/void72-pressure").join(if modern {"sm610"} else {"sm66"});
    fs::create_dir_all(&pipelines).map_err(err)?;
    cmd.env("LARP_PIPELINE_CACHE_DIR",pipelines);
 }

 if v70 {
    let marker:serde_json::Value=serde_json::from_slice(&fs::read(state.root.join("setup/engine.json")).map_err(err)?).map_err(err)?;
    let dir=bin.join("void70");
    let id=render51::identity(&dir)?;
    if marker["void70_shaders"].as_str()!=Some(id.as_str()) {
        return Err("VOID 7 shader files differ from the local build. Run Build VOID.cmd in the full source folder.".into())
    }
    let pipelines=state.root.join("forge/pipelines/void711").join(if modern {"sm610"} else {"sm66"}).join(&id);
    fs::create_dir_all(&pipelines).map_err(err)?;
    cmd.env("LARP_SHADER_REPLACE",dir).env("LARP_PIPELINE_CACHE_DIR",pipelines);
    let _=app.emit("void-log","[VOID 7.1] Original queues | guarded native RT shader routing | mesh reuse | bounded RT cache");
 }
 // Keep controlled Forge and AFK comparisons on the original Reflex baseline.
 if controlled || auto.is_some_and(|r|!r.play) { cmd.env("LARP_REFLEX","on"); }
 let effective_env:BTreeMap<String,Option<String>>=cmd.get_envs().filter_map(|(k,v)|{let key=k.to_string_lossy();if !(key.starts_with("LARP_")||key.starts_with("VOID_")){return None} if key.ends_with("_DIR")||key.ends_with("_PATH")||key.ends_with("_DLL")||key=="LARP_SHADER_REPLACE"{return None} Some((key.into_owned(),v.map(|x|x.to_string_lossy().into_owned()))) }).collect();
 let requested_settings=serde_json::json!({"profile":requested.profile,"values":requested.values,"optional":requested.optional});
 if warm_cache {let _=app.emit("void-log","[VOID] Headless cache warming: accessible shader containers and recorded pipeline recipes; no game window.");}
 let log=if config.logging || forge || warm_cache || auto.is_some() {let (path,file)=if let Some(r)=auto{(r.log.clone(),Arc::new(Mutex::new(fs::OpenOptions::new().create_new(true).write(true).open(&r.log).map_err(err)?)))}else{session_log(&state.root,forge)?};if let Ok(mut f)=file.lock(){let _=writeln!(f,"[VOID] Session {:?} | {} | Dynamic LPT POP=0 | Stall=5s",SystemTime::now(),config.profile);for(k,v)in &config.values{let _=writeln!(f,"[VOID] {k}={v}");}let _=writeln!(f,"[VOID] Requested settings: {}",requested_settings);let _=writeln!(f,"[VOID] Effective environment (null = removed): {}",serde_json::json!(effective_env));if forge {let meta=serde_json::json!({"version":"1.0.4","profile":config.profile,"values":config.values,"optional":config.optional,"dynamic_pop":false,"timing":profile_timing||perf_port=="render6p"||schedule_trace||(!schedule&&mode!="native"&&!recall),"gpu_monitor":if schedule{"nvidia-smi-5s"}else{"off"},"reflex_sleep":if config.values.get("LARP_REFLEX_SLEEP").map(String::as_str).unwrap_or("1")=="0"{"off"}else{"on"},"schedule_policy":if schedule{if memo{"memo"}else{"baseline"}}else{"off"},"phase_hoist":if schedule{if independent||async_lab{"off"}else{"cap6"}}else{"default"},"async_lab":if let Some(r)=auto{r.async_mode}else if async_lab{mode}else{"off"},"recall_audit":recall,"residency_policy":if adaptive{"adaptive"}else{"lru"},"forge_mode":requested_mode,"perf_port":perf_port,"variant":variant,"candidate_hashes":candidate_hashes,"cache_policy":"shared-assets-isolated-pipelines-v1","probe_every":if mode=="light"||schedule_trace{64}else{8},"xess_fg":effective_env.get("LARP_XESS_FG"),"native_mods_disabled":true,"temporary_capture_overrides":controlled,"requested_settings":requested_settings,"effective_environment":effective_env});let _=writeln!(f,"[Forge] {}",meta);}}let _=app.emit("void-log",format!("[VOID] Logging to {}",path.display()));Some(file)}else{None};
 cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).stdin(Stdio::null());
 #[cfg(windows)] {use std::os::windows::process::CommandExt;cmd.creation_flags(0x08000000);}
 let _=app.emit("void-launch-progress","Starting engine…");
 let mut child=state.child.lock().map_err(err)?;
 if let Some(p)=child.as_mut(){if p.try_wait().map_err(err)?.is_none(){return Err("VOID is already running".into())}}
 if play69 {
     let _=app.emit("void-log","[VOID 1.0.4] Experimental Play | 5 workers | title async compute OFF requested. Check for async_compute=false in the engine log.");
 } else if integrated69 {
     let _=app.emit("void-log","[VOID 1.0.4] Original queues and waits, 5 recording workers. Graph observation only. Barrier fusion and readback prefix batching off.");
 }
 let mut p=cmd.spawn().map_err(err)?;
 fn read<R:std::io::Read+Send+'static>(app:AppHandle,stream:R,log:Option<Arc<Mutex<fs::File>>>){thread::spawn(move||{let mut r=BufReader::new(stream);let mut bytes=Vec::new();loop{bytes.clear();match r.read_until(b'\n',&mut bytes){Ok(0)|Err(_)=>break,Ok(_)=>{if let Some(f)=&log{if let Ok(mut f)=f.lock(){let _=f.write_all(&bytes);}}let line=String::from_utf8_lossy(&bytes).trim_end_matches(&['\r','\n'][..]).to_owned();if let Some(progress)=line.strip_prefix("VOID_WARM "){let _=app.emit("void-launch-progress",progress);}let _=app.emit("void-log",line);}}}});}
 if let Some(s)=p.stdout.take(){read(app.clone(),s,log.clone())} if let Some(s)=p.stderr.take(){read(app.clone(),s,log.clone())} let pid=p.id(); *state.session.lock().map_err(err)?=log.clone(); *child=Some(p);drop(child);phone_windows::after(state.root.clone(),pid);
 if config.discord_presence && !forge && !warm_cache && auto.is_none() {discord_presence::start(app.clone(),pid);}
 if forge && schedule {if let Some(f)=log {session_gpu::start(app.clone(),pid,f);}} Ok(())
}

#[tauri::command] fn autobench_open(state:State<Launcher>)->Reply<()> {let dir=state.root.join("forge").join("autobench");fs::create_dir_all(&dir).map_err(err)?;Command::new("explorer.exe").arg(dir).spawn().map_err(err)?;Ok(())}
#[tauri::command] fn forge_open(state:State<Launcher>)->Reply<()> {let dir=state.root.join("forge");fs::create_dir_all(&dir).map_err(err)?;Command::new("explorer.exe").arg(dir).spawn().map_err(err)?;Ok(())}
#[tauri::command] fn forge_logs(state:State<Launcher>)->Reply<Vec<String>> {
 let dir=state.root.join("forge").join("logs");fs::create_dir_all(&dir).map_err(err)?;
 let mut files:Vec<String>=fs::read_dir(dir).map_err(err)?.filter_map(Result::ok).filter(|e|e.file_type().is_ok_and(|t|t.is_file())&&e.path().extension().is_some_and(|v|v=="log")).filter_map(|e|e.file_name().into_string().ok()).collect();files.sort();files.reverse();Ok(files)
}
#[tauri::command] fn forge_analyze(state:State<Launcher>,name:String)->Reply<serde_json::Value>{
 let mut child=state.child.lock().map_err(err)?;if child.as_mut().is_some_and(|p|p.try_wait().ok().flatten().is_none()){return Err("Stop the game before analyzing a capture.".into())}
 if name.is_empty()||!name.ends_with(".log")||name.contains(&['/','\\',':','\0'][..]){return Err("Invalid capture name".into())}
 let file=state.root.join("forge").join("logs").join(name);if !file.is_file(){return Err("Capture not found".into())}
 let script=state.root.join("setup").join("forge.py");let out=state.root.join("forge").join("reports");
 for (program,first) in [("py",Some("-3")),("python",None)]{let mut cmd=Command::new(program);if let Some(a)=first{cmd.arg(a);}cmd.arg(&script).arg(&file).arg("--out").arg(&out).arg("--shaders").arg(state.root.join("bin").join("shader-replace"));
 #[cfg(windows)]{use std::os::windows::process::CommandExt;cmd.creation_flags(0x08000000);}
 match cmd.output(){Ok(o) if o.status.success()=>return serde_json::from_slice(&o.stdout).map_err(err),Ok(o)=>return Err(String::from_utf8_lossy(&o.stderr).trim().to_owned()),Err(e) if e.kind()==std::io::ErrorKind::NotFound=>continue,Err(e)=>return Err(err(e))}}
 Err("Python 3 is required for Forge analysis (installed for the VOID build).".into())
}

#[derive(Serialize)] struct Status{running:bool,code:Option<i32>}
#[tauri::command] fn status(state:State<Launcher>)->Reply<Status>{let mut child=state.child.lock().map_err(err)?;if let Some(p)=child.as_mut(){if let Some(exit)=p.try_wait().map_err(err)?{if let Some(f)=state.session.lock().map_err(err)?.take(){if let Ok(mut f)=f.lock(){let _=writeln!(f,"\n[VOID] Play ended ({:#010X})",exit.code().unwrap_or(-1) as u32);}}*child=None;return Ok(Status{running:false,code:exit.code()})}return Ok(Status{running:true,code:None})}Ok(Status{running:false,code:None})}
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
#[tauri::command] fn stop(state:State<Launcher>)->Reply<()>{if autobench::ACTIVE.load(std::sync::atomic::Ordering::Acquire){let _=autobench::autobench_cancel();}if let Some(p)=state.child.lock().map_err(err)?.as_mut(){if p.try_wait().map_err(err)?.is_none(){p.kill().map_err(err)?;}}Ok(())}
#[tauri::command] fn cache_location(state:State<Launcher>)->Reply<String>{Ok(storage::runtime_cache(&state.root)?.to_string_lossy().into_owned())}
#[tauri::command] fn choose_cache(state:State<Launcher>,folder:String,migrate:bool)->Reply<String>{let _g=state.operation.lock().map_err(err)?;if autobench::ACTIVE.load(std::sync::atomic::Ordering::Acquire){return Err("Stop AutoBench first".into())}if let Some(p)=state.child.lock().map_err(err)?.as_mut(){if p.try_wait().map_err(err)?.is_none(){return Err("Stop the game first".into())}}storage::choose_cache(&state.root,Path::new(&folder),migrate)}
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
fn main(){if updater::worker_mode(){return}let root=match storage::root(){Ok(p)=>p,Err(e)=>{updater::message(&e);return}};if updater::startup_pending(&root){return}let exe=match std::env::current_exe(){Ok(p)=>p,Err(e)=>{updater::message(&err(e));return}};if let Some(old)=exe.parent(){if let Err(e)=storage::migrate(old,&root){updater::message(&e);return}};if let Err(e)=updater::prepare_current_runtime(&root,&exe){updater::message(&e);return}tauri::Builder::default().plugin(tauri_plugin_dialog::init()).setup(move |app|{let root=root.clone();if root.join(".void-update/pending").exists(){return Err("VOID update in progress. Finish the updater before launching.".into());}let data=app.path().document_dir()?.join("VOID").join("data");storage::prepare_data(&root,&data,std::env::current_exe()?.parent()).map_err(std::io::Error::other)?;let webview=root.join("launcher").join("webview");fs::create_dir_all(&webview)?;app.manage(Launcher{root,data,child:Mutex::new(None),operation:Mutex::new(()),io:Mutex::new(()),session:Mutex::new(None)});{let root=app.state::<Launcher>().root.clone();std::thread::spawn(move||{if updater::no_running().is_ok(){phone_windows::give_back(&root);}});}let window=&app.config().app.windows[0];let w=tauri::WebviewWindowBuilder::from_config(app,window)?.data_directory(webview).title("VOID 1.0.4").build()?;w.set_icon(tauri::image::Image::new(include_bytes!("../icons/void-window.rgba"),256,256))?;Ok(())}).on_window_event(|w,event|{if matches!(event,WindowEvent::CloseRequested{..}){let state=w.state::<Launcher>();let _=stop(w.state::<Launcher>());if let Ok(mut child)=state.child.lock(){if let Some(p)=child.as_mut(){let _=p.wait();phone_windows::give_back(&state.root);}};}}).invoke_handler(tauri::generate_handler![app_maker::app_drafts,app_maker::app_save,app_maker::app_live_push,app_maker::app_exe_info,hardware_info,save_manager::save_set,save_manager::pad_map,cache_location,choose_cache,open_saves,heap2048,open_support,open_github,load,defaults,save,check_game,sm610_nvidia,open_sm610_driver,prepare_sm610,shader_model_check,heap_status,launch,status,stop,clear_cache,open_logs,import_saves,mfg_status,install_mfg,forge_open,autobench_open,forge_logs,forge_analyze,autobench::autobench_start,autobench::autobench_cancel,updater::runtime_ready,updater::update_check,updater::update_install,updater::release_list,updater::release_plan,reset_controls,controls::controls_list,controls::controls_edit,mod_manager::mods_list,mod_manager::mods_import,mod_manager::mods_toggle,mod_manager::mods_remove,mod_manager::mods_open]).run(tauri::generate_context!()).expect("VOID could not start");}
