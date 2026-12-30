//! The native engine: the game as a Windows program of its own (`native/` in the source). The launcher runs `bin/void-native.exe`, which makes that
//! program from the player's own game files, prepares its shaders and starts it.
//!
//! Its settings are its own files beside the saves, `settings-native.ini` and `menu-native.ini`, which its F10 menu writes too. The launcher's
//! settings that both engines know are read from there and written there ([`SHARED`]); all others stay as they are. The keys and the controller's
//! buttons are the same files for both engines (`controls.ini`, `pad-map.txt`).
use super::*;
use std::sync::atomic::Ordering;

pub(super) const KEY:&str="VOID_ENGINE";
pub(super) const MEMORY:&str="VOID_NATIVE_MEMORY";
const TITLE:&str="7952987A";
pub(super) const SETTINGS:&str="settings-native.ini";
pub(super) const MENU:&str="menu-native.ini";
const SECTION:&str="[picture]";

/// The launcher's setting, the native one, and each value of the first with that of the second.
pub(super) const SHARED:&[(&str,&str,&[(&str,&str)])]=&[
 ("LARP_RESOLUTION","resolution",&[("1280x720","1280x720"),("1920x1080","1920x1080"),("1920x1200","1920x1200"),("2560x1440","2560x1440"),("2560x1600","2560x1600"),("3440x1440","3440x1440"),("3840x2160","3840x2160")]),
 ("LARP_DISPLAY_MODE","display_mode",&[("borderless","borderless"),("windowed","windowed")]),
 ("LARP_FRAME_RATE","frame_rate",&[("30","30"),("60","60"),("unlimited","unlimited")]),
 ("LARP_UPSCALER","upscaler",&[("dlss","dlss"),("fsr","fsr"),("off","off")]),
 ("LARP_UPSCALER_SCALE","upscaler_mode",&[("native","native"),("ultra quality","ultra quality"),("quality","quality"),("balanced","balanced"),("performance","performance"),("ultra performance","ultra performance")]),
 ("LARP_DLSS_PRESET","dlss_preset",&[("J","j"),("K","k"),("L","l"),("M","m")]),
 ("LARP_FRAME_GENERATOR","frame_generator",&[("dlss","dlss"),("fsr","fsr"),("mvfg","mvfg")]),
 ("LARP_FRAME_GENERATION","frame_generation",&[("off","off"),("2x","2x"),("3x","3x"),("4x","4x"),("5x","5x"),("6x","6x")]),
 ("LARP_REFLEX","reflex",&[("off","off"),("on","on"),("boost","boost")]),
 ("LARP_SKIP_INTRO","skip_intro",&[("0","off"),("1","on")]),
];

pub(super) fn chosen(c:&Config)->bool{c.values.get(KEY).is_none_or(|v|v!="classic")}

pub(super) fn folder(data:&Path)->PathBuf{data.join(TITLE)}

/// A line's key and value. (Comments, sections and empty lines have none.)
fn entry(line:&str)->Option<(&str,&str)>{
 let t=line.trim().trim_start_matches('\u{feff}');
 if t.is_empty()||t.starts_with([';','#','[']){return None}
 let (key,value)=t.split_once('=')?;
 Some((key.trim(),value.split([';','#']).next().unwrap_or("").trim()))
}
pub(super) fn value<'a>(text:&'a str,key:&str)->Option<&'a str>{text.lines().filter_map(entry).filter(|(k,_)|k.eq_ignore_ascii_case(key)).last().map(|e|e.1)}

/// `key = value` in the place of the key's last line, else behind `section`, else at the end.
pub(super) fn put(text:&str,key:&str,value:&str,section:Option<&str>)->String{
 let newline=if text.contains("\r\n"){"\r\n"}else{"\n"};
 let mut lines:Vec<String>=text.lines().map(str::to_owned).collect();
 let line=format!("{key} = {value}");
 if let Some(i)=lines.iter().rposition(|l|entry(l).is_some_and(|e|e.0.eq_ignore_ascii_case(key))){lines[i]=line}
 else if let Some(section)=section{
  match lines.iter().position(|l|l.trim().trim_start_matches('\u{feff}')==section){Some(i)=>lines.insert(i+1,line),None=>{lines.push(section.to_owned());lines.push(line)}}
 }else{lines.push(line)}
 lines.join(newline)+newline
}
pub(super) fn text_of(path:&Path)->Reply<Option<String>>{
 match fs::read(path){
  Ok(bytes)=>String::from_utf8(bytes).map(Some).map_err(|_|format!("{} is not UTF-8 text, so it was left as it is",path.display())),
  Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Ok(None),
  Err(e)=>Err(format!("{}: {e}",path.display())),
 }
}
pub(super) fn write(path:&Path,text:&str)->Reply<()>{
 let parent=path.parent().ok_or("Missing settings folder")?;fs::create_dir_all(parent).map_err(err)?;
 let mut f=tempfile::NamedTempFile::new_in(parent).map_err(err)?;
 f.write_all(text.as_bytes()).map_err(err)?;f.as_file().sync_all().map_err(err)?;f.persist(path).map_err(err)?;Ok(())
}

/// What the native engine's files say, over the launcher's own. A value the launcher has no name for leaves its own.
pub(super) fn read_into(data:&Path,c:&mut Config){
 if let Ok(Some(text))=text_of(&folder(data).join(SETTINGS)){
  for (ours,theirs,values) in SHARED{
   if let Some(v)=value(&text,theirs).and_then(|v|values.iter().find(|p|p.1==v)){c.values.insert((*ours).into(),v.0.into());}
  }
  // (There is no generator that is "off": there it is the number of pictures alone.)
  if c.values["LARP_FRAME_GENERATOR"]=="off"&&c.values["LARP_FRAME_GENERATION"]!="off"{c.values.insert("LARP_FRAME_GENERATOR".into(),"mvfg".into());}
 }
 if let Ok(Some(text))=text_of(&folder(data).join(MENU))&&let Some(v)=value(&text,"console")&&matches!(v,"series-x"|"series-s"){c.profile=v.into();}
}

/// Classic's own choices of its F10 menu that are no default: the first settings of the native engine. What the launcher sets, and what only one of the
/// two knows, is not among them.
pub(super) fn first(data:&Path)->String{
 const NOT:&[&str]=&["quick_f10","shader_cache"];
 let classic=text_of(&folder(data).join("settings.ini")).ok().flatten().unwrap_or_default();
 let mut out=format!("; The native engine's settings. Its F10 menu and VOID's launcher write them.\n{SECTION}\n");
 for (key,v) in classic.lines().filter_map(entry){
  if v!="default"&&!v.is_empty()&&!NOT.contains(&key)&&!SHARED.iter().any(|s|s.1==key){out=put(&out,key,v,Some(SECTION));}
 }
 out
}

/// Writes what the player changed in the launcher (against `before`, the launcher's settings as they were) into the native engine's files; everything
/// that both know, when the native engine was not the chosen one before or has no files yet. What its file does not name yet is written too.
pub(super) fn write_from(data:&Path,c:&Config,before:&Config)->Reply<()>{
 let path=folder(data).join(SETTINGS);
 let have=text_of(&path)?;
 let all=have.is_none()||!chosen(before);
 let text=have.clone().unwrap_or_else(||first(data));
 let mut new=text.clone();
 for (ours,theirs,values) in SHARED{
  let v=c.values.get(*ours);
  if !all&&v==before.values.get(*ours)&&value(&new,theirs).is_some(){continue}
  if let Some(pair)=values.iter().find(|p|Some(p.0)==v.map(String::as_str)){if value(&new,theirs)!=Some(pair.1){new=put(&new,theirs,pair.1,Some(SECTION));}}
  // (DittoSR is Classic's alone, and the native engine's own default is no upscaler.)
  else if *theirs=="upscaler"&&value(&new,theirs).is_none(){new=put(&new,theirs,"dlss",Some(SECTION));}
  else if *theirs=="frame_generator"&&value(&new,theirs).is_none(){new=put(&new,theirs,"mvfg",Some(SECTION));}
 }
 if have.as_deref()!=Some(new.as_str()){write(&path,&new)?;}
 if all||c.profile!=before.profile{
  let path=folder(data).join(MENU);let text=text_of(&path)?.unwrap_or_default();
  if value(&text,"console")!=Some(c.profile.as_str()){write(&path,&put(&text,"console",&c.profile,None))?;}
 }
 Ok(())
}

/// Both engines play the same saves. Before the native one does so for the first time, a copy of them as they were goes beside them.
fn keep_saves(data:&Path)->Reply<Option<PathBuf>>{
 let to=data.parent().ok_or("Missing save folder")?.join("backup-before-2.0");
 let from=folder(data);
 if to.exists()||!from.join("saves").is_dir(){return Ok(None)}
 let part=to.with_extension("part");
 if part.exists(){fs::remove_dir_all(&part).map_err(err)?;}
 fs::create_dir_all(part.join(TITLE)).map_err(err)?;
 save_manager::copy(&from,&part.join(TITLE)).map_err(|e|format!("Your saves could not be backed up first, so the game was not started: {e}"))?;
 fs::rename(&part,&to).map_err(err)?;Ok(Some(to))
}

/// What the game's F10 menu and F9 panel are told: the launcher's settings and keys, which they show and change, and the panel's size at the start.
fn menus(root:&Path,c:&Config)->Vec<(&'static str,std::ffi::OsString)>{
 vec![
  ("VOID_RELEASE_VERSION",env!("CARGO_PKG_VERSION").into()),
  ("VOID_LAUNCH_INI",launch_path(root).into()),
  ("VOID_MFG_INSTALLED",if mfg_present(root){"1"}else{"0"}.into()),
  ("DARNER_CONTROLS_INI",root.join("controls.ini").into()),
  ("VOID_PAD_MAP",root.join("pad-map.txt").into()),
  ("LARP_PERF_OVERLAY",c.values.get("LARP_PERF_OVERLAY").map(String::as_str).unwrap_or("off").into()),
 ]
}

/// "Card memory": by itself the engine writes straight into the card's memory where it can. "copies": not there either, as on a PC without Resizable BAR.
/// (Whatever the launcher itself was started with does not count.)
fn card_memory(cmd:&mut Command,c:&Config){
 const ASKS:&str="DARNER_PC_RENDER_GPU_UPLOAD";
 cmd.env_remove(ASKS);
 if c.values.get(MEMORY).is_some_and(|v|v=="copies"){cmd.env(ASKS,"off");}
}

/// The MFG Unlocker's file, when it is switched on: with it the game makes DLSS's pictures through Streamline (`bin/streamline`).
fn unlocker(root:&Path,c:&Config)->Reply<Option<PathBuf>>{
 if c.values.get("LARP_MFG_UNLOCKER").is_none_or(|v|v!="1"){return Ok(None)}
 if !mfg_present(root){return Err("Install MFG Unlocker in the launcher before enabling it.".into())}
 for name in ["sl.interposer.dll","sl.common.dll","sl.dlss_g.dll","sl.reflex.dll","sl.pcl.dll"]{if !root.join("bin/streamline").join(name).is_file(){return Err(format!("MFG requires Streamline: missing {name}"))}}
 Ok(Some(mfg_path(root)))
}

pub(super) fn launch(app:AppHandle,state:&Launcher,config:Config,warm:bool)->Reply<()>{
 let _operation=state.operation.lock().map_err(err)?;
 if benchmark::ACTIVE.load(Ordering::Acquire){return Err("A benchmark is running".into())}
 validate(&config)?;
 {let mut child=state.child.lock().map_err(err)?;if let Some(p)=child.as_mut(){if p.try_wait().map_err(err)?.is_none(){return Err("VOID is already running".into())}}}
 if state.root.join(".void-update/pending").exists(){return Err("An update is pending. Finish the update first.".into())}
 updater::no_running()?;
 let exe=state.root.join("bin/void-native.exe");
 if !exe.is_file(){return Err("The native engine is not in this build. Run Build VOID.cmd, or choose the Classic engine in Settings.".into())}
 let game=PathBuf::from(config.game.trim().trim_matches('"'));if !game_ok(&game){return Err("Select your game folder first.".into())}
 let unlocker=if warm{None}else{unlocker(&state.root,&config)?};
 let home=state.root.join("native");let logs=state.root.join("logs").join("native");
 let cache=storage::runtime_cache(&state.root)?.join("native");
 for dir in [&home,&logs,&cache,&state.data]{fs::create_dir_all(dir).map_err(err)?;}
 let say=|line:String|{let _=app.emit("void-log",line);};
 if !warm&&let Some(to)=keep_saves(&state.data)?{say(format!("[VOID] Your saves as they were before the native engine: {}",to.display()));}
 {let _io=state.io.lock().map_err(err)?;write_from(&state.data,&config,&load_config(&state.root))?;save_config(&state.root,config.clone())?;}
 let mut cmd=Command::new(exe);
 cmd.arg(if warm{"warm"}else{"run"}).arg(game.join("game_scarlett_master.exe")).arg(&home).arg(&state.data).arg(&cache).arg(state.root.join("bin")).arg(logs.join("game.log")).current_dir(state.root.join("bin"));
 cmd.env_remove("VOID_NATIVE_THREADS");
 if let Some(n)=config.values.get("LARP_PRELOAD_THREADS").filter(|v|*v!="auto"){cmd.env("VOID_NATIVE_THREADS",n);}
 // (Whatever the launcher itself was started with does not count.)
 cmd.env_remove("VOID_MFG_DLL");
 if let Some(file)=unlocker{cmd.env("VOID_MFG_DLL",file);}
 card_memory(&mut cmd,&config);
 if !warm{
  cmd.env("VOID_APPS_PATH",state.root.join("apps").join("registry.json"));
  for (key,value) in menus(&state.root,&config){cmd.env(key,value);}
 }
 mod_manager::configure(&state.root,"native",&mut cmd,!warm)?;
 app_maker::configure_launch(&mut cmd,!warm);
 let log=if config.logging||warm{let (path,file)=session_log(&state.root)?;crate::reports::begins(&state.root,&config.reports,&path);if let Ok(mut f)=file.lock(){let _=writeln!(f,"[VOID] Session {:?} | {} | Native engine{}",SystemTime::now(),config.profile,if warm{crate::reports::WARMING}else{""});}Some(file)}else{None};
 cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).stdin(Stdio::null());
 #[cfg(windows)] {use std::os::windows::process::CommandExt;cmd.creation_flags(0x08000000);}
 say(format!("[VOID {}] Native engine",env!("CARGO_PKG_VERSION")));
 let mut child=state.child.lock().map_err(err)?;
 let mut p=cmd.spawn().map_err(err)?;
 if let Some(s)=p.stdout.take(){pump(app.clone(),s,log.clone())} if let Some(s)=p.stderr.take(){pump(app.clone(),s,log.clone())}
 let pid=p.id();*state.session.lock().map_err(err)?=log;*child=Some(p);drop(child);
 if !warm{phone_windows::after(state.root.clone(),pid);}
 if config.discord_presence&&!warm{discord_presence::start(app.clone(),pid);}
 Ok(())
}

/// Why the native engine cannot run with these settings, though Classic can. (Play leaves such a value out; a benchmark would measure something else.)
pub(super) fn runs_with(c:&Config)->Reply<()>{
 for (key,what) in [("LARP_RESOLUTION","this resolution"),("LARP_UPSCALER","this upscaler")]{
  let known=SHARED.iter().find(|s|s.0==key).is_some_and(|s|c.values.get(key).is_none_or(|v|s.2.iter().any(|p|p.0==v)));
  if !known{return Err(format!("The Native engine doesn't have {what}. Choose another one, or the Classic engine, for the benchmark."))}
 }
 Ok(())
}

/// For the Benchmark tab: what prepares the native engine as Warm does, to be run once and first, and the game's program itself, which VIrage starts. (Not
/// `void-native.exe`, which starts it for Play: VIrage counts the load of every program but the one it started.) That one gets the environment
/// `void-native.exe` gives it (`native/apps/void-native`, `Places::around`), with the run's own folders in the place of the player's.
///
/// `place`: a folder of the benchmark's own. The player's native settings are copied into its [`folder`], and `config` is written over them there.
pub(super) fn for_benchmark(state:&Launcher,config:&Config,run:&benchmark::Run,place:&Path)->Reply<(Command,Command)>{
 validate(config)?;runs_with(config)?;
 if state.root.join(".void-update/pending").exists(){return Err("An update is pending. Finish the update first.".into())}
 let bin=state.root.join("bin");let exe=bin.join("void-native.exe");
 if !exe.is_file(){return Err("The native engine is not in this build. Run Build VOID.cmd, or choose the Classic engine in Settings.".into())}
 let game=PathBuf::from(config.game.trim().trim_matches('"'));if !game_ok(&game){return Err("Select your game folder first.".into())}
 let home=state.root.join("native");let logs=state.root.join("logs").join("native");
 let cache=storage::runtime_cache(&state.root)?.join("native");
 for dir in [&home,&logs,&cache,&run.data]{fs::create_dir_all(dir).map_err(err)?;}
 benchmark_settings(&state.data,place,config)?;run.write_ini(config)?;
 let mut warm=Command::new(exe);
 warm.arg("warm").arg(game.join("game_scarlett_master.exe")).arg(&home).arg(&run.data).arg(&cache).arg(&bin).arg(logs.join("game.log")).current_dir(&bin);
 warm.env_remove("VOID_NATIVE_THREADS");
 if let Some(n)=config.values.get("LARP_PRELOAD_THREADS").filter(|v|*v!="auto"){warm.env("VOID_NATIVE_THREADS",n);}
 let mut play=Command::new(home.join("void-game.exe"));
 play.env("DARNER_GAME_DIR",&game).env("DARNER_DATA_DIR",&run.data).env("DARNER_CACHE_DIR",&cache).env("DARNER_HOME",&home)
  .env("DARNER_DLSS_PATH",bin.join("dlss")).env("DARNER_FSR_PATH",bin.join("fsr")).env("VOID_STREAMLINE_PATH",bin.join("streamline"));
 for (key,value) in menus(&state.root,config){play.env(key,value);}
 play.env("VOID_LAUNCH_INI",&run.launch_ini).env("DARNER_CONTROLS_INI",&run.controls_ini);
 play.env("VOID_BENCHMARK","1").env("VOID_BENCHMARK_SETTINGS",folder(place));
 for cmd in [&mut warm,&mut play]{
  for key in ["VOID_MFG_DLL","DARNER_NO_MODS","DARNER_MODS_DIR","DARNER_PROFILE","DARNER_LOG_FILE"]{cmd.env_remove(key);}
  card_memory(cmd,config);
  mod_manager::configure(&state.root,"native",cmd,false)?;
  app_maker::configure_launch(cmd,false);
 }
 Ok((warm,play))
}

/// The settings a run is measured with: the player's own native ones, and all that the launcher knows from `config`.
fn benchmark_settings(data:&Path,place:&Path,config:&Config)->Reply<()>{
 let (from,to)=(folder(data),folder(place));fs::create_dir_all(&to).map_err(err)?;
 for name in [SETTINGS,MENU]{if from.join(name).is_file(){fs::copy(from.join(name),to.join(name)).map_err(err)?;}}
 // (From an engine that was not chosen before, everything both know is written.)
 let mut before=config.clone();before.values.insert(KEY.into(),"classic".into());
 write_from(place,config,&before)?;
 // (VIrage leaves out what comes before the game itself, as with Classic.)
 let path=to.join(SETTINGS);let text=text_of(&path)?.unwrap_or_default();
 let text=put(&text,"skip_intro","off",Some(SECTION));
 // (What is measured is how fast the game can go: pictures are not held back to even steps.)
 write(&path,&put(&text,"frame_pacing","off",Some(SECTION)))
}

#[cfg(test)]
mod tests{
 use super::*;
 fn config(values:&[(&str,&str)])->Config{let mut c=default_config(Path::new("nowhere"));for (k,v) in values{c.values.insert((*k).into(),(*v).into());}c}

 #[test]fn native_is_the_default(){
  assert!(chosen(&config(&[])));assert!(!chosen(&config(&[(KEY,"classic")])));
 }
 #[test]fn the_menus_get_the_launchers_own_files(){
  let all=menus(Path::new("root"),&config(&[("LARP_PERF_OVERLAY","mini")]));
  let of=|key:&str|all.iter().find(|e|e.0==key).map(|e|PathBuf::from(&e.1)).unwrap();
  assert_eq!([of("VOID_LAUNCH_INI"),of("DARNER_CONTROLS_INI"),of("VOID_PAD_MAP")],[launch_path(Path::new("root")),Path::new("root").join("controls.ini"),Path::new("root").join("pad-map.txt")]);
  assert_eq!((of("LARP_PERF_OVERLAY"),of("VOID_RELEASE_VERSION")),("mini".into(),env!("CARGO_PKG_VERSION").into()));
 }
 #[test]fn card_memory_goes_by_copies_only_when_chosen(){
  let of=|c:&Config|{let mut cmd=Command::new("x");cmd.env("DARNER_PC_RENDER_GPU_UPLOAD","0");card_memory(&mut cmd,c);cmd.get_envs().next().and_then(|e|e.1).map(|v|v.to_owned())};
  assert_eq!([of(&config(&[])),of(&config(&[(MEMORY,"copies")]))],[None,Some("off".into())]);
  assert!(validate(&config(&[(MEMORY,"copies")])).is_ok()&&validate(&config(&[(MEMORY,"x")])).is_err());
 }
 #[test]fn the_unlocker_is_used_only_when_it_is_on_and_whole(){
  let t=tempfile::tempdir().unwrap();let root=t.path();let on=config(&[("LARP_MFG_UNLOCKER","1")]);
  assert_eq!(unlocker(root,&config(&[])),Ok(None));
  assert!(unlocker(root,&on).unwrap_err().contains("Install MFG Unlocker"));
  let mut dll=vec![0u8;256];dll[..2].copy_from_slice(b"MZ");dll[60]=128;dll[128..134].copy_from_slice(b"PE\0\0\x64\x86");dll[151]=0x20;
  fs::create_dir_all(root.join("mfg")).unwrap();fs::write(mfg_path(root),dll).unwrap();
  assert_eq!(unlocker(root,&on),Err("MFG requires Streamline: missing sl.interposer.dll".into()));
  fs::create_dir_all(root.join("bin/streamline")).unwrap();
  for name in ["interposer","common","dlss_g","reflex","pcl"]{fs::write(root.join(format!("bin/streamline/sl.{name}.dll")),b"x").unwrap();}
  assert_eq!(unlocker(root,&on),Ok(Some(mfg_path(root))));
  assert_eq!(unlocker(root,&config(&[("LARP_MFG_UNLOCKER","0")])),Ok(None));
 }
 #[test]fn first_start_takes_over_what_classic_had(){
  let t=tempfile::tempdir().unwrap();let title=folder(t.path());fs::create_dir_all(&title).unwrap();
  fs::write(title.join("settings.ini"),"; text\r\n[picture]\r\nfirst_person = off\r\nupscaler = fsr\r\nframe_generator = mvfg\r\nhdr = default\r\n[untested]\r\nlod_scale = 1\r\n").unwrap();
  let c=config(&[("LARP_UPSCALER","dlss"),("LARP_DLSS_PRESET","L"),("LARP_REFLEX","boost")]);
  write_from(t.path(),&c,&c).unwrap();
  let text=fs::read_to_string(title.join(SETTINGS)).unwrap();
  for (k,v) in [("first_person","off"),("lod_scale","1"),("upscaler","dlss"),("dlss_preset","l"),("reflex","boost"),("skip_intro","on"),("resolution","2560x1440")]{assert_eq!(value(&text,k),Some(v),"{k}");}
  assert!(value(&text,"hdr").is_none());
  assert_eq!(value(&fs::read_to_string(title.join(MENU)).unwrap(),"console"),Some("series-x"));
  // Classic's own file is not touched.
  assert!(fs::read_to_string(title.join("settings.ini")).unwrap().contains("upscaler = fsr"));
 }
 #[test]fn what_the_menu_changed_stays_until_the_launcher_changes_it(){
  let t=tempfile::tempdir().unwrap();let title=folder(t.path());
  let mut old=config(&[]);write_from(t.path(),&old,&old).unwrap();
  let path=title.join(SETTINGS);
  fs::write(&path,fs::read_to_string(&path).unwrap().replace("upscaler = dlss","upscaler = xess ; mine").replace("frame_rate = unlimited","frame_rate = 60")).unwrap();
  read_into(t.path(),&mut old);
  assert_eq!((old.values["LARP_UPSCALER"].as_str(),old.values["LARP_FRAME_RATE"].as_str()),("dlss","60"));
  let mut new=old.clone();new.values.insert("LARP_REFLEX".into(),"off".into());
  write_from(t.path(),&new,&old).unwrap();
  let text=fs::read_to_string(&path).unwrap();
  assert_eq!([value(&text,"upscaler"),value(&text,"frame_rate"),value(&text,"reflex")],[Some("xess"),Some("60"),Some("off")]);
  // Back from Classic, what was chosen there counts.
  let mut classic=new.clone();classic.values.insert(KEY.into(),"classic".into());classic.values.insert("LARP_RESOLUTION".into(),"3840x2160".into());
  let mut back=classic.clone();back.values.insert(KEY.into(),"native".into());
  write_from(t.path(),&back,&classic).unwrap();
  let text=fs::read_to_string(&path).unwrap();
  assert_eq!([value(&text,"resolution"),value(&text,"upscaler")],[Some("3840x2160"),Some("dlss")]);
 }
 #[test]fn frame_generation_is_the_same_for_both(){
  let t=tempfile::tempdir().unwrap();let title=folder(t.path());fs::create_dir_all(&title).unwrap();let path=title.join(SETTINGS);
  let said=||{let text=fs::read_to_string(&path).unwrap();["frame_generator","frame_generation"].map(|k|value(&text,k).map(str::to_owned))};
  let two=|a:&str,b:&str|[Some(a.to_owned()),Some(b.to_owned())];
  // A file from before the native engine had it: what the launcher shows is written, though nobody changed it.
  fs::write(&path,"[picture]\nupscaler = dlss\n").unwrap();
  let c=config(&[("LARP_FRAME_GENERATOR","mvfg"),("LARP_FRAME_GENERATION","3x")]);
  write_from(t.path(),&c,&c).unwrap();assert_eq!(said(),two("mvfg","3x"));
  // Off in the launcher; the menu turns it on again.
  let off=config(&[("LARP_FRAME_GENERATOR","off"),("LARP_FRAME_GENERATION","off")]);
  write_from(t.path(),&off,&c).unwrap();assert_eq!(said(),two("mvfg","off"));
  fs::write(&path,"[picture]\nframe_generator = fsr\nframe_generation = 2x\n").unwrap();
  let mut now=off.clone();read_into(t.path(),&mut now);
  assert_eq!((now.values["LARP_FRAME_GENERATOR"].as_str(),now.values["LARP_FRAME_GENERATION"].as_str()),("fsr","2x"));
  validate(&now).unwrap();
  // Off in the menu stays off.
  fs::write(&path,"[picture]\nframe_generator = default\nframe_generation = default\n").unwrap();
  write_from(t.path(),&c,&c).unwrap();assert_eq!(said(),two("default","default"));
  // DittoSR's generator is Classic's alone.
  fs::remove_file(&path).unwrap();let d=config(&[("LARP_FRAME_GENERATOR","ditto"),("LARP_FRAME_GENERATION","2x")]);
  write_from(t.path(),&d,&d).unwrap();assert_eq!(said(),two("mvfg","2x"));
 }
 #[test]fn a_value_only_classic_has_is_not_written(){
  let t=tempfile::tempdir().unwrap();let c=config(&[("LARP_UPSCALER","dittosr"),("LARP_RESOLUTION","2560x1080")]);
  write_from(t.path(),&c,&c).unwrap();
  let text=fs::read_to_string(folder(t.path()).join(SETTINGS)).unwrap();
  assert_eq!([value(&text,"upscaler"),value(&text,"resolution")],[Some("dlss"),None]);
 }
 #[test]fn a_benchmark_has_the_players_settings_and_changes_none(){
  let t=tempfile::tempdir().unwrap();let (data,place)=(t.path().join("data"),t.path().join("place"));
  let c=config(&[("LARP_FRAME_GENERATION","3x"),("LARP_FRAME_GENERATOR","mvfg")]);write_from(&data,&c,&c).unwrap();
  let own=folder(&data).join(SETTINGS);fs::write(&own,put(&fs::read_to_string(&own).unwrap(),"hdr","on",Some(SECTION))).unwrap();
  let before=fs::read(&own).unwrap();
  let mut run=c.clone();run.profile="series-s".into();
  for (k,v) in [("LARP_FRAME_GENERATION","off"),("LARP_FRAME_GENERATOR","off"),("LARP_UPSCALER","fsr")]{run.values.insert(k.into(),v.into());}
  benchmark_settings(&data,&place,&run).unwrap();
  let text=fs::read_to_string(folder(&place).join(SETTINGS)).unwrap();
  for (k,v) in [("hdr","on"),("frame_generation","off"),("upscaler","fsr"),("skip_intro","off"),("resolution","2560x1440")]{assert_eq!(value(&text,k),Some(v),"{k}");}
  assert_eq!(value(&fs::read_to_string(folder(&place).join(MENU)).unwrap(),"console"),Some("series-s"));
  assert_eq!(fs::read(&own).unwrap(),before);
 }
 #[test]fn a_benchmark_wants_what_native_has(){
  assert!(runs_with(&config(&[("LARP_RESOLUTION","3440x1440")])).is_ok());
  for (k,v) in [("LARP_RESOLUTION","2560x1080"),("LARP_UPSCALER","dittosr")]{assert!(runs_with(&config(&[(k,v)])).is_err(),"{v}");}
 }
 #[test]fn a_file_that_is_no_text_is_left_alone(){
  let t=tempfile::tempdir().unwrap();let title=folder(t.path());fs::create_dir_all(&title).unwrap();
  fs::write(title.join(SETTINGS),[0xff,0xfe,0x41]).unwrap();let c=config(&[]);
  assert!(write_from(t.path(),&c,&c).is_err());assert_eq!(fs::read(title.join(SETTINGS)).unwrap(),[0xff,0xfe,0x41]);
 }
 #[test]fn saves_are_copied_once(){
  let t=tempfile::tempdir().unwrap();let data=t.path().join("VOID/data");let saves=folder(&data).join("saves/0009");
  assert!(keep_saves(&data).unwrap().is_none());
  fs::create_dir_all(&saves).unwrap();fs::write(saves.join("SGTA50000"),b"one").unwrap();
  let to=keep_saves(&data).unwrap().unwrap();
  fs::write(saves.join("SGTA50000"),b"two").unwrap();
  assert!(keep_saves(&data).unwrap().is_none());
  assert_eq!(fs::read(to.join(TITLE).join("saves/0009/SGTA50000")).unwrap(),b"one");
 }
}
