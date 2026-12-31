//! The game's own options in the launcher's Settings: Screen Effects, the 68 of Experimental and others. `src/engine-options.json` is the one list of
//! them. They are kept where each engine's F10 menu keeps them: the native engine's `settings-native.ini` and Classic's `settings.ini`. A choice made
//! here is written to both files at once, as far as Classic has the option.
use super::*;
use native::{SETTINGS,folder,put,text_of,value,write};

const CLASSIC:&str="settings.ini";
#[derive(Deserialize)]
struct Choice{
 key:String,classic:String,tab:String,values:Vec<String>,default:String,
 /// The default is the engine's own value, as it is on a Series X. Another setting may change it, so that a choice is always written as it was made.
 #[serde(default)] engine:bool,
}
fn list()->&'static [Choice]{
 static LIST:std::sync::OnceLock<Vec<Choice>>=std::sync::OnceLock::new();
 LIST.get_or_init(||serde_json::from_str(include_str!("../../src/engine-options.json")).expect("the list of options"))
}
fn section(o:&Choice)->&'static str{if o.tab=="Experimental"{"[untested]"}else{"[picture]"}}

/// What the file says of an option, with the list's own spelling (the engines take a choice's number too). Empty: the default.
fn chosen(o:&Choice,text:&str,key:&str)->Option<String>{
 let v=value(text,key)?;
 if v.is_empty()||v.eq_ignore_ascii_case("default"){return Some(String::new())}
 let same=|c:&&String|c.eq_ignore_ascii_case(v)||matches!((c.parse::<f64>(),v.parse::<f64>()),(Ok(a),Ok(b)) if (a-b).abs()<1e-4);
 let v=o.values.iter().find(same).map_or(v,|c|c);
 Some(if v==o.default&&!o.engine{String::new()}else{v.to_owned()})
}
/// Every option that is not at its default, or was chosen where the default is the engine's. (The native engine also reads Classic's name of an option.)
fn read(data:&Path,native:bool)->Reply<BTreeMap<String,String>>{
 let of=|name:&str|Ok::<_,String>(text_of(&folder(data).join(name))?.unwrap_or_default());
 let (ours,classic)=(of(SETTINGS)?,of(CLASSIC)?);
 let one=|o:&Choice|{
  let old=(!o.classic.is_empty()).then_some(o.classic.as_str());
  match old{Some(old) if !native=>chosen(o,&classic,old),_=>chosen(o,&ours,&o.key).or_else(||chosen(o,&ours,old?))}
 };
 Ok(list().iter().filter_map(|o|Some((o.key.clone(),one(o).filter(|v|!v.is_empty())?))).collect())
}
/// `to`: each option and its new value, empty for the default.
fn set(data:&Path,to:&[(&Choice,&str)],native:bool,classic:bool)->Reply<()>{
 let word=|v:&str|if v.is_empty(){"default".to_owned()}else{v.to_owned()};
 // Both are read first: a file that can't be read leaves the other as it is.
 let edit=|name:&str,new:&dyn Fn(&str,&Choice,&str)->String,none:&dyn Fn()->Option<String>|->Reply<Option<(PathBuf,String)>>{
  let path=folder(data).join(name);let have=text_of(&path)?;
  let Some(text)=have.clone().or_else(none) else{return Ok(None)};
  let out=to.iter().fold(text,|text,(o,v)|new(&text,o,&word(v)));
  Ok((have.as_deref()!=Some(out.as_str())).then_some((path,out)))
 };
 let mut files=Vec::new();
 if native{files.push(edit(SETTINGS,&|text,o,v|{
  // A line with Classic's name becomes this one: with both, the last of them would count.
  if value(text,&o.key).is_none()&&!o.classic.is_empty()&&o.classic!=o.key&&value(text,&o.classic).is_some(){renamed(text,&o.classic,&o.key,v)}
  else{put(text,&o.key,v,Some(section(o)))}
 },&||Some(native::first(data)))?);}
 // (Classic makes its own file at its first start. Until then there is only what is chosen here.)
 if classic{files.push(edit(CLASSIC,&|text,o,v|if o.classic.is_empty(){text.to_owned()}else{put(text,&o.classic,v,Some(section(o)))},
  &||to.iter().any(|(o,v)|!o.classic.is_empty()&&!v.is_empty()).then(String::new))?);}
 for (path,text) in files.into_iter().flatten(){write(&path,&text)?;}
 Ok(())
}
fn renamed(text:&str,old:&str,new:&str,v:&str)->String{
 let newline=if text.contains("\r\n"){"\r\n"}else{"\n"};
 let lines:Vec<&str>=text.lines().filter(|l|value(l,old).is_none()).collect();
 put(&(lines.join(newline)+newline),new,v,Some("[picture]"))
}
/// The engine was switched: the one that is chosen now gets what the other one had, where both have an option.
pub(super) fn carry(data:&Path,to_native:bool)->Reply<()>{
 let from=if to_native{CLASSIC}else{SETTINGS};
 if text_of(&folder(data).join(from))?.is_none(){return Ok(())}
 let had=read(data,!to_native)?;
 let both:Vec<_>=list().iter().filter(|o|!o.classic.is_empty()).map(|o|(o,had.get(&o.key).map_or("",String::as_str))).collect();
 set(data,&both,to_native,!to_native)
}

fn stopped(state:&Launcher)->Reply<()>{
 let mut child=state.child.lock().map_err(err)?;
 if let Some(p)=child.as_mut()&&p.try_wait().map_err(err)?.is_none(){return Err("Stop the game first, or use F10 in the game".into())}
 Ok(())
}
#[tauri::command] pub(super) fn options_list(state:State<Launcher>,native:bool)->Reply<BTreeMap<String,String>>{
 let _guard=state.io.lock().map_err(err)?;read(&state.data,native)
}
#[tauri::command] pub(super) fn options_set(state:State<Launcher>,key:String,value:String)->Reply<()>{
 let _operation=state.operation.lock().map_err(err)?;stopped(&state)?;let _guard=state.io.lock().map_err(err)?;
 let o=list().iter().find(|o|o.key==key).ok_or("Unknown option")?;
 if !value.is_empty()&&!o.values.contains(&value){return Err(format!("{key} can't be {value}"))}
 set(&state.data,&[(o,if value==o.default&&!o.engine{""}else{&value})],true,true)
}
#[tauri::command] pub(super) fn options_reset(state:State<Launcher>)->Reply<()>{
 let _operation=state.operation.lock().map_err(err)?;stopped(&state)?;let _guard=state.io.lock().map_err(err)?;
 // Only what is not at its default already, so that the files do not fill with lines that say nothing.
 for native in [true,false]{
  let had=read(&state.data,native)?;
  let back:Vec<_>=list().iter().filter(|o|had.contains_key(&o.key)&&(native||!o.classic.is_empty())).map(|o|(o,"")).collect();
  if !back.is_empty(){set(&state.data,&back,native,!native)?;}
 }
 Ok(())
}

#[cfg(test)]
mod tests{
 use super::*;
 fn data(native:Option<&str>,classic:Option<&str>)->tempfile::TempDir{
  let dir=tempfile::tempdir().unwrap();fs::create_dir_all(folder(dir.path())).unwrap();
  for (name,text) in [(SETTINGS,native),(CLASSIC,classic)]{if let Some(t)=text{fs::write(folder(dir.path()).join(name),t).unwrap();}}
  dir
 }
 fn text(dir:&tempfile::TempDir,name:&str)->String{fs::read_to_string(folder(dir.path()).join(name)).unwrap()}
 fn one(key:&str)->&'static Choice{list().iter().find(|o|o.key==key).unwrap()}

 #[test]fn the_list_is_whole(){
  assert_eq!(list().iter().filter(|o|o.tab=="Experimental").count(),82);
  let mut keys:Vec<_>=list().iter().map(|o|&o.key).collect();keys.sort();keys.dedup();assert_eq!(keys.len(),list().len());
  for o in list(){assert!(o.default.is_empty()||o.values.contains(&o.default),"{}",o.key);}
 }
 #[test]fn a_choice_goes_to_both_engines(){
  let dir=data(Some("; mine\r\n[picture]\r\nupscaler = dlss\r\nlod_scale = 2 ; old name\r\n[untested]\r\n"),Some("[picture]\r\ngamma = default\r\n[untested]\r\nlod_scale = 2\r\n"));let p=dir.path();
  assert_eq!(read(p,true).unwrap()["object_detail_distance"],"2");
  set(p,&[(one("gamma"),"20"),(one("object_detail_distance"),"1.5"),(one("vignette"),"off")],true,true).unwrap();
  let (n,c)=(text(&dir,SETTINGS),text(&dir,CLASSIC));
  assert!(n.contains("; mine")&&n.contains("gamma = 20")&&n.contains("object_detail_distance = 1.5")&&n.contains("vignette = off")&&!n.contains("lod_scale"));
  assert!(c.contains("gamma = 20")&&c.contains("lod_scale = 1.5")&&!c.contains("vignette"));
  assert_eq!(read(p,true).unwrap().len(),3);
  assert_eq!(read(p,false).unwrap().get("vignette").map(String::as_str),Some("off"));
 }
 #[test]fn on_and_off_of_the_engine_are_kept_as_chosen(){
  assert_eq!(list().iter().filter(|o|o.engine).count(),9);
  for o in list(){assert!(!o.default.is_empty()||o.values!=["off","on"],"{}",o.key);}
  let dir=data(Some("[untested]\ntree_tessellation_enabled = off\nvrs_enabled = default\n"),None);let p=dir.path();
  let v=read(p,true).unwrap();assert_eq!((v["tree_tessellation_enabled"].as_str(),v.len()),("off",1));
  set(p,&[(one("tree_tessellation_enabled"),"")],true,false).unwrap();assert!(read(p,true).unwrap().is_empty());
 }
 #[test]fn numbers_and_defaults_are_understood(){
  let dir=data(Some("[picture]\nexposure = 0.5\ngamma = 15\nvignette = OFF\nhdr = default\nray_tracing = software\n"),None);
  let v=read(dir.path(),true).unwrap();
  assert_eq!((v["exposure"].as_str(),v["vignette"].as_str(),v["ray_tracing"].as_str(),v.len()),("+0.5","off","software",3));
 }
 #[test]fn switching_the_engine_takes_the_choices_along(){
  let dir=data(Some("[picture]\nvignette = off\ngamma = 3\n"),Some("[picture]\ngamma = 22\n"));let p=dir.path();
  carry(p,true).unwrap();assert_eq!((read(p,true).unwrap()["gamma"].as_str(),read(p,true).unwrap()["vignette"].as_str()),("22","off"));
  set(p,&[(one("gamma"),"")],true,false).unwrap();carry(p,false).unwrap();assert!(!read(p,false).unwrap().contains_key("gamma"));
 }
 #[test]fn a_default_makes_no_file_for_classic(){
  let dir=data(None,None);set(dir.path(),&[(one("gamma"),"")],true,true).unwrap();
  assert!(folder(dir.path()).join(SETTINGS).is_file()&&!folder(dir.path()).join(CLASSIC).exists());
 }
}
