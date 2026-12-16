#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use std::{collections::BTreeMap, fs, io::{BufRead, BufReader, Write}, path::{Path, PathBuf}, process::{Child, Command, Stdio}, sync::{Arc, Mutex}, thread, time::{SystemTime, UNIX_EPOCH}};
use serde::{Deserialize, Serialize};
mod session_gpu;
mod updater;
mod storage;
mod sm610;
mod ditto;
mod controls;
mod discord_presence;
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};

const REQUIRED: &[(&str,&str)] = &[
 ("VOID_SHADER_MODEL","6.6"),("LARP_RESOLUTION","2560x1440"),("LARP_DISPLAY_MODE","borderless"),("LARP_FRAME_RATE","unlimited"),
 ("LARP_UPSCALER","dlss"),("LARP_UPSCALER_SCALE","quality"),("LARP_DLSS_PRESET","L"),("LARP_FG_BACKEND","streamline"),("LARP_FRAME_GENERATOR","mvfg"),("LARP_FRAME_GENERATION","2x"),
 ("LARP_SUBRENDER_WORKERS","8"),("LARP_PRELOAD_THREADS","auto"),("VOID_PIPELINE_STARTUP","full"),("LARP_RAM_PRIORITY","0"),("LARP_GPU_DETILE","0"),("LARP_SKIP_INTRO","1"),
 ("LARP_INPLACE","0"),("LARP_HEAP_AHEAD","0"),("LARP_RECOMP","0"),("LARP_MFG_UNLOCKER","0"),("LARP_REFLEX_SLEEP","1")];
const OPTIONAL: &[(&str,&str)] = &[("LARP_FG_CAMERA","projection"),("LARP_DESCRIPTOR_STRIPES","1"),("LARP_COPY_MEMO","1"),("LARP_TEXTURE_AT_CACHE","1"),("LARP_WAIT_SPIN_US","50")];
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all="camelCase")]
struct Config { game: String, profile: String, values: BTreeMap<String,String>, optional: BTreeMap<String,bool>, theme: String, #[serde(default = "default_logging")] logging: bool, #[serde(default = "default_logging")] discord_presence: bool, #[serde(default)] setup_done: bool }
fn default_logging()->bool { true }
struct Launcher { root: PathBuf, data: PathBuf, local_build: bool, child: Mutex<Option<Child>>, operation: Mutex<()>, io: Mutex<()>, session: Mutex<Option<Arc<Mutex<fs::File>>>> }
type Reply<T> = Result<T,String>;
fn err(e: impl std::fmt::Display) -> String { e.to_string() }
fn game_ok(dir: &Path) -> bool { dir.join("game_scarlett_master.exe").is_file() }
fn default_config(root: &Path) -> Config {
 let old = fs::read_to_string(root.join("game-dir.txt")).unwrap_or_default();
 let mut game = old.trim().trim_matches('"').to_owned();
 if !game_ok(Path::new(&game)) { game = [root.join("game"),root.join("../game")].iter().find(|p|game_ok(p)).map(|p|p.to_string_lossy().into_owned()).unwrap_or_default(); }
 Config { game, profile:"series-x".into(), values:REQUIRED.iter().map(|(k,v)|(k.to_string(),v.to_string())).collect(), optional:OPTIONAL.iter().map(|(k,_)|(k.to_string(),false)).collect(), theme:"black-hole".into(), logging:true, discord_presence:true, setup_done:false }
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
 if c.profile!="series-x" && c.profile!="series-s" { return Err("Invalid console profile".into()); }
 for (k,d) in REQUIRED { let v=c.values.get(*k).map(String::as_str).unwrap_or(d); if v.is_empty() || v.contains(&['\r','\n','\0'][..]) { return Err(format!("Invalid value for {k}")); }
 if ["LARP_GPU_DETILE","LARP_SKIP_INTRO","LARP_INPLACE","LARP_HEAP_AHEAD","LARP_RECOMP","LARP_MFG_UNLOCKER","LARP_REFLEX_SLEEP"].contains(k) && v!="0" && v!="1" {return Err("Invalid switch value".into())} }
 if !matches!(c.values.get("VOID_SHADER_MODEL").map(String::as_str).unwrap_or("6.6"),"6.6"|"6.10"){return Err("Invalid shader model".into())}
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
 read_launch(&state.root,&mut c);
 if c.values.get("LARP_FRAME_GENERATOR").is_some_and(|v|v=="off"){c.values.insert("LARP_FRAME_GENERATION".into(),"off".into());}
 c
}
#[tauri::command] fn defaults(state:State<Launcher>)->Config { default_config(&state.root) }
#[tauri::command] fn save(state:State<Launcher>,config:Config)->Reply<()> {let _guard=state.io.lock().map_err(err)?; validate(&config)?; let p=config_path(&state.root);fs::create_dir_all(p.parent().unwrap()).map_err(err)?;fs::write(p,serde_json::to_vec_pretty(&config).map_err(err)?).map_err(err)?;write_launch(&state.root,&config)}

#[tauri::command] fn import_saves(state:State<Launcher>,folder:String)->Reply<usize>{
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
 let client=reqwest::blocking::Client::builder().user_agent("VOID/4.0.0").timeout(std::time::Duration::from_secs(90)).build().map_err(err)?;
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
#[tauri::command] fn check_game(game:String)->bool {game_ok(Path::new(game.trim().trim_matches('"')))}
#[tauri::command] async fn launch(app:AppHandle,config:Config,forge:Option<bool>,forge_mode:Option<String>,forge_variant:Option<String>,warm_cache:Option<bool>)->Reply<()> {
 tauri::async_runtime::spawn_blocking(move || {
  let state=app.state::<Launcher>();
  launch_inner(app.clone(), &state, config, forge, forge_mode, forge_variant, warm_cache)
 }).await.map_err(err)?
}
fn launch_inner(app:AppHandle,state:&Launcher,mut config:Config,forge:Option<bool>,forge_mode:Option<String>,forge_variant:Option<String>,warm_cache:Option<bool>)->Reply<()> {
 let _operation=state.operation.lock().map_err(err)?;
 let warm_cache=warm_cache.unwrap_or(false);
 let forge=forge.unwrap_or(false);
 if warm_cache && forge {return Err("Cache warming is a separate operation".into())}
 let mode=forge_mode.as_deref().unwrap_or("light");
 let variant=forge_variant.as_deref().unwrap_or("stock");
 let recall=matches!(mode,"recall"|"recall-adaptive");
 let adaptive=mode=="recall-adaptive";
 let async_lab=matches!(mode,"schedule-async-5-on"|"schedule-async-5-off"|"schedule-async-8-off");
 let schedule=async_lab||matches!(mode,"schedule-baseline"|"schedule-memo"|"schedule-independent"|"schedule-trace"|"schedule-reflex-nosleep"|"schedule-reflex-trace");
 let memo=mode=="schedule-memo";
 let independent=mode=="schedule-independent";
 let no_reflex_sleep=matches!(mode,"schedule-reflex-nosleep"|"schedule-reflex-trace");
 let schedule_trace=matches!(mode,"schedule-trace"|"schedule-reflex-trace");
 if forge && (!(async_lab||matches!(mode,"full"|"light"|"native"|"recall"|"recall-adaptive"|"schedule-baseline"|"schedule-memo"|"schedule-independent"|"schedule-trace"|"schedule-reflex-nosleep"|"schedule-reflex-trace")) || !matches!(variant,"stock"|"shadow-bitplane-v1"|"shadow-control-v2"|"foliage-late-v1")){return Err("Invalid Forge experiment".into())}
 if forge && (recall||schedule) && variant!="stock" {return Err("Recall and Scheduling captures require Stock shaders".into())}
 validate(&config)?;
 let requested=config.clone();
 let controlled=forge && mode!="native";
 if controlled {if schedule {config.values.insert("LARP_REFLEX_SLEEP".into(),(if no_reflex_sleep{"0"}else{"1"}).into());}config.values.insert("LARP_SUBRENDER_WORKERS".into(),(if async_lab && mode!="schedule-async-8-off" {"5"}else{"8"}).into());config.values.insert("LARP_FRAME_GENERATOR".into(),"off".into());config.values.insert("LARP_MFG_UNLOCKER".into(),"0".into());config.optional.insert("LARP_FG_CAMERA".into(),false);}
 if config.values.get("LARP_FRAME_GENERATOR").is_some_and(|v|v=="off"){config.values.insert("LARP_FRAME_GENERATION".into(),"off".into());}
 {let mut child=state.child.lock().map_err(err)?;if let Some(p)=child.as_mut(){if p.try_wait().map_err(err)?.is_none(){return Err("VOID is already running".into())}}}
 if state.root.join(".void-update/pending").exists(){return Err("An update is pending. Finish the update first.".into())}
 if !updater::runtime_available(&state.root){return Err("Install the matching VOID runtime from the update button first.".into())}
 let game=PathBuf::from(config.game.trim().trim_matches('"'));if !game_ok(&game){return Err("Select your game folder first.".into())}
 let game=fs::canonicalize(&game).map_err(err)?;
 // Windows canonicalize may yield a verbatim path. Strip the local drive prefix, not UNC.
 let g=game.to_string_lossy();let game=if let Some(s)=g.strip_prefix(r"\\?\UNC\"){PathBuf::from(format!(r"\\{}",s))}else if let Some(s)=g.strip_prefix(r"\\?\"){PathBuf::from(s)}else{game.clone()};
 let bin=state.root.join("bin");let exe=bin.join("larp.exe");if !exe.is_file(){return Err("VOID files missing; extract the complete package".into())}
 let data=state.data.clone();fs::create_dir_all(&data).map_err(err)?;
 // Use only VOID's own runtime cache; no import from another engine or installation.
 let cache=state.root.join("cache");fs::create_dir_all(&cache).map_err(err)?;
 let modern=config.values.get("VOID_SHADER_MODEL").is_some_and(|v|v=="6.10");
 if modern && variant!="stock"{return Err("SM 6.10 testing requires Stock Forge shaders.".into())}
 if modern {updater::no_running()?;let info=sm610::prepare(&state.root,&app)?;let _=app.emit("void-log",format!("[VOID] {info}"));}
 let wants_ditto=!warm_cache||config.values.get("LARP_UPSCALER").is_some_and(|v|v=="dittosr");
 let ditto_path=if wants_ditto {Some(ditto::prepare(&state.root,&app)?)}else{None};
 let mut cmd=Command::new(exe);cmd.current_dir(&bin);
 cmd.env_remove("LARP_DITTOSR_PATH");if let Some(p)=ditto_path {cmd.env("LARP_DITTOSR_PATH",p);}
 if warm_cache {cmd.arg("warm-cache").arg(game.join("game_scarlett_master.exe")).arg("--console").arg(&config.profile);}
 else {cmd.arg("run").arg(game.join("game_scarlett_master.exe")).arg("--execute").arg("--console").arg(&config.profile).arg("--");
 if config.values.get("LARP_SKIP_INTRO").map(String::as_str).unwrap_or("1")=="1" {cmd.arg("-skipToIIS");}}
 cmd.env("LARP_GAME_DIR",&game).env("LARP_CACHE_DIR",&cache).env("LARP_DATA_DIR",&data).env("LARP_SHADER_REPLACE",bin.join("shader-replace")).env("LARP_SDL_PATH",&bin).env("LARP_DLSS_PATH",bin.join("dlss")).env("LARP_STREAMLINE_DIR",bin.join("streamline")).env("LARP_FSR_PATH",bin.join("fsr"));
 for(k,d)in REQUIRED{cmd.env(*k,config.values.get(*k).map(String::as_str).unwrap_or(d));}
 cmd.env("VOID_REQUIRE_SM610",if modern{"1"}else{"0"}).env("LARP_SM_6_10",if modern{"1"}else{"0"}).env_remove("LARP_AGILITY");
 if modern {let pipelines=cache.join("sm610-pipelines");fs::create_dir_all(&pipelines).map_err(err)?;cmd.env("LARP_PIPELINE_CACHE_DIR",&pipelines);}else{cmd.env_remove("LARP_PIPELINE_CACHE_DIR");}
 cmd.env_remove("LARP_PRELOAD").env_remove("LARP_PIPELINE_DEMAND_ONLY").env_remove("LARP_PIPELINE_WAIT");
 if warm_cache {cmd.env("VOID_PIPELINE_STARTUP","full").env("LARP_PIPELINE_HOLD_PRIORITY","normal");}
 if config.values.get("LARP_PRELOAD_THREADS").map(String::as_str).unwrap_or("auto")=="auto" {
  cmd.env_remove("LARP_PRELOAD_THREADS").env_remove("LARP_PRELOAD_CPU");
 }
 for(k,v)in OPTIONAL{cmd.env_remove(*k);if config.optional.get(*k)==Some(&true){cmd.env(*k,*v);}}
 // A zero frame count is the supported upstream Off mechanism; "off" is a UI sentinel.
 if config.values.get("LARP_FRAME_GENERATOR").is_some_and(|v|v=="off"){cmd.env_remove("LARP_FRAME_GENERATOR").env("LARP_FRAME_GENERATION","0").env("LARP_XESS_FG","0");}
 if forge {cmd.env("LARP_NO_MODS","1");if controlled {cmd.env("LARP_XESS_FG","0");}}
 // The external path itself enables the unlocker upstream. Always clear inherited paths.
 cmd.env_remove("LARP_MFG_UNLOCKER_DLL");
 if config.values.get("LARP_MFG_UNLOCKER").is_some_and(|v|v=="1") {
  if !mfg_present(&state.root){return Err("Install MFG Unlocker in the launcher before enabling it.".into())}
  for name in ["sl.interposer.dll","sl.common.dll","sl.dlss_g.dll","sl.reflex.dll","sl.pcl.dll"] {if !bin.join("streamline").join(name).is_file(){return Err(format!("MFG requires Streamline: missing {name}"))}}
  cmd.env("LARP_MFG_UNLOCKER","1").env("LARP_MFG_UNLOCKER_DLL",mfg_path(&state.root)).env("LARP_FG_BACKEND","streamline");
 } else {cmd.env("LARP_MFG_UNLOCKER","0");}
 // Stability baseline: never opt back into dynamic POP implicitly.
 cmd.env("LARP_LPT_DYNAMIC_POP","0").env("LARP_STALL_S","5").env("LARP_LOG","info");
 cmd.env_remove("LARP_CARD_TIMES").env_remove("VOID_FORGE_PROFILE").env_remove("VOID_FORGE_PROBES").env_remove("VOID_RECALL_AUDIT").env_remove("VOID_RECALL_RESIDENCY").env_remove("VOID_SCHEDULE").env_remove("VOID_ASYNC_LAB");
 cmd.env("LARP_CONTROLS_INI",state.root.join("controls.ini"));
 cmd.env("VOID_SETTINGS_LOCKED",if controlled{"1"}else{"0"}).env("VOID_LAUNCH_INI",launch_path(&state.root)).env("VOID_MFG_INSTALLED",if mfg_present(&state.root){"1"}else{"0"});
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
   cmd.env("VOID_SCHEDULE",if memo{"memo"}else{"baseline"}).env("LARP_SUBRENDER_LPT","dynamic").env("LARP_LPT_HOIST_DEP",if independent{"off"}else{"cap6"}).env("LARP_ONE_QUEUE","0");
   cmd.env("LARP_REFLEX_SLEEP",if no_reflex_sleep{"0"}else{"1"});
   if async_lab {cmd.env("VOID_ASYNC_LAB",mode.strip_prefix("schedule-async-").unwrap()).env("LARP_SUBRENDER_LPT","off").env("LARP_LPT_HOIST_DEP","off");}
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
 if !controlled && !warm_cache {write_launch(&state.root,&config)?;}
 // Record only explicit engine-related environment changes, never the entire inherited environment.
 let effective_env:BTreeMap<String,Option<String>>=cmd.get_envs().filter_map(|(k,v)|{let key=k.to_string_lossy();if !(key.starts_with("LARP_")||key.starts_with("VOID_")){return None} if key.ends_with("_DIR")||key.ends_with("_PATH")||key.ends_with("_DLL")||key=="LARP_SHADER_REPLACE"{return None} Some((key.into_owned(),v.map(|x|x.to_string_lossy().into_owned()))) }).collect();
 let requested_settings=serde_json::json!({"profile":requested.profile,"values":requested.values,"optional":requested.optional});
 if warm_cache {let _=app.emit("void-log","[VOID] Headless cache warming: accessible shader containers and recorded pipeline recipes; no game window.");}
 let log=if config.logging || forge || warm_cache {let (path,file)=session_log(&state.root,forge)?;if let Ok(mut f)=file.lock(){let _=writeln!(f,"[VOID] Session {:?} | {} | Dynamic LPT POP=0 | Stall=5s",SystemTime::now(),config.profile);for(k,v)in &config.values{let _=writeln!(f,"[VOID] {k}={v}");}let _=writeln!(f,"[VOID] Requested settings: {}",requested_settings);let _=writeln!(f,"[VOID] Effective environment (null = removed): {}",serde_json::json!(effective_env));if forge {let meta=serde_json::json!({"version":"4.0.0","profile":config.profile,"values":config.values,"optional":config.optional,"dynamic_pop":false,"timing":schedule_trace||(!schedule&&mode!="native"&&!recall),"gpu_monitor":if schedule{"nvidia-smi-5s"}else{"off"},"reflex_sleep":if config.values.get("LARP_REFLEX_SLEEP").map(String::as_str).unwrap_or("1")=="0"{"off"}else{"on"},"schedule_policy":if schedule{if memo{"memo"}else{"baseline"}}else{"off"},"phase_hoist":if schedule{if independent||async_lab{"off"}else{"cap6"}}else{"default"},"async_lab":if async_lab{mode}else{"off"},"recall_audit":recall,"residency_policy":if adaptive{"adaptive"}else{"lru"},"forge_mode":mode,"variant":variant,"candidate_hashes":candidate_hashes,"cache_policy":"shared-assets-isolated-pipelines-v1","probe_every":if mode=="light"||schedule_trace{64}else{8},"xess_fg":effective_env.get("LARP_XESS_FG"),"native_mods_disabled":true,"temporary_capture_overrides":controlled,"requested_settings":requested_settings,"effective_environment":effective_env});let _=writeln!(f,"[Forge] {}",meta);}}let _=app.emit("void-log",format!("[VOID] Logging to {}",path.display()));Some(file)}else{None};
 cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).stdin(Stdio::null());
 #[cfg(windows)] {use std::os::windows::process::CommandExt;cmd.creation_flags(0x08000000);}
 let _=app.emit("void-launch-progress","Starting engine…");
 let mut child=state.child.lock().map_err(err)?;
 if let Some(p)=child.as_mut(){if p.try_wait().map_err(err)?.is_none(){return Err("VOID is already running".into())}}
 let mut p=cmd.spawn().map_err(err)?;
 fn read<R:std::io::Read+Send+'static>(app:AppHandle,stream:R,log:Option<Arc<Mutex<fs::File>>>){thread::spawn(move||{let mut r=BufReader::new(stream);let mut bytes=Vec::new();loop{bytes.clear();match r.read_until(b'\n',&mut bytes){Ok(0)|Err(_)=>break,Ok(_)=>{if let Some(f)=&log{if let Ok(mut f)=f.lock(){let _=f.write_all(&bytes);}}let line=String::from_utf8_lossy(&bytes).trim_end_matches(&['\r','\n'][..]).to_owned();if let Some(progress)=line.strip_prefix("VOID_WARM "){let _=app.emit("void-launch-progress",progress);}let _=app.emit("void-log",line);}}}});}
 if let Some(s)=p.stdout.take(){read(app.clone(),s,log.clone())} if let Some(s)=p.stderr.take(){read(app.clone(),s,log.clone())} let pid=p.id(); *state.session.lock().map_err(err)?=log.clone(); *child=Some(p);drop(child);
 if config.discord_presence && !forge && !warm_cache {discord_presence::start(app.clone(),pid);}
 if forge && schedule {if let Some(f)=log {session_gpu::start(app.clone(),pid,f);}} Ok(())
}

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
#[tauri::command] fn stop(state:State<Launcher>)->Reply<()>{if let Some(p)=state.child.lock().map_err(err)?.as_mut(){if p.try_wait().map_err(err)?.is_none(){p.kill().map_err(err)?;}}Ok(())}
fn main(){if updater::worker_mode(){return}let exe=match std::env::current_exe(){Ok(p)=>p,Err(e)=>{updater::message(&err(e));return}};let local=match updater::local_checkout(&exe){Ok(p)=>p,Err(e)=>{updater::message(&e);return}};let local_build=local.is_some();let root=if let Some(p)=local{if let Err(e)=storage::seed_local_settings(&p){updater::message(&e);return}p}else{match storage::root(){Ok(p)=>p,Err(e)=>{updater::message(&e);return}}};if updater::startup_pending(&root){return}if !local_build{if let Some(old)=exe.parent(){if let Err(e)=storage::migrate(old,&root){updater::message(&e);return}}};tauri::Builder::default().plugin(tauri_plugin_dialog::init()).setup(move |app|{let root=root.clone();if root.join(".void-update/pending").exists(){return Err("VOID update in progress. Finish the updater before launching.".into());}let data=app.path().document_dir()?.join("VOID").join("data");storage::prepare_data(&root,&data,std::env::current_exe()?.parent()).map_err(std::io::Error::other)?;let webview=root.join("launcher").join("webview");fs::create_dir_all(&webview)?;app.manage(Launcher{root,data,local_build,child:Mutex::new(None),operation:Mutex::new(()),io:Mutex::new(()),session:Mutex::new(None)});let window=&app.config().app.windows[0];let w=tauri::WebviewWindowBuilder::from_config(app,window)?.data_directory(webview).title("VOID 4.0.0").build()?;w.set_icon(tauri::image::Image::new(include_bytes!("../icons/void-window.rgba"),256,256))?;Ok(())}).on_window_event(|w,event|{if matches!(event,WindowEvent::CloseRequested{..}){let _=stop(w.state::<Launcher>());}}).invoke_handler(tauri::generate_handler![load,defaults,save,check_game,sm610_nvidia,open_sm610_driver,prepare_sm610,launch,status,stop,clear_cache,open_logs,import_saves,mfg_status,install_mfg,forge_open,forge_logs,forge_analyze,updater::runtime_ready,updater::local_build,updater::update_check,updater::update_install,updater::release_list,updater::release_plan,reset_controls,controls::controls_list,controls::controls_edit]).run(tauri::generate_context!()).expect("VOID could not start");}
