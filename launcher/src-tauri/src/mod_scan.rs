//! Looks through VOID's own folders and the game's folder for mods VOID did not put there, and adds them to the Mods tab, switched off.
//! What has been looked at is kept in `managed-mods/scan-index.json`, by size and time, so only new and changed files are ever opened again.
use super::*;
use std::time::{SystemTime,UNIX_EPOCH};

/// Another number has everything looked at once more. Change it with the rules below.
const RULES:u32=1;
const MOST_FILES:usize=4096;
const DEEPEST:usize=8;
/// What a mod for this game exports. An ASI or a Luau script needs no such sign.
const SIGNS:[&[u8];5]=[b"bbc_mod_init",b"vise_plugin_init",b"larp_mod_main",b"pengvin_mod_v1",b"vise_core_bootstrap"];
/// Names of Windows libraries that loaders borrow. Alone, one of them is nothing VOID can run.
const BORROWED:[&str;5]=["winmm.dll","dxgi.dll","dinput8.dll","xinput1_4.dll","version.dll"];
/// Folders in VOID's own that VOID fills itself. (Mods in `native/mods` load without the tab, so they are not listed as off.)
const OWN:[&str;18]=[".void-update","apps","benchmark","bin","build-cache","build-shader-cache","cache","data","forge","game","launcher","logs","managed-mods","mfg","native","setup","tools","void-runtime-cache"];
/// Folders that are there for mods: any DLL in them counts as one.
const FOR_MODS:[&str;3]=["mods","plugins","scripts"];

#[derive(Default,Serialize,Deserialize)]
struct Index{rules:u32,files:BTreeMap<String,(u64,u64)>}
#[derive(Serialize)]
pub(crate) struct Found{mods:Vec<ModEntry>,added:Vec<String>,problems:Vec<String>}

struct Scan<'a>{root:&'a Path,known:Index,now:Index,list:Vec<ModEntry>,added:Vec<String>,problems:Vec<String>}
struct Listing{files:Vec<PathBuf>,dirs:Vec<PathBuf>}

fn name_of(p:&Path)->String{p.file_name().unwrap_or_default().to_string_lossy().into_owned()}
fn low(p:&Path)->String{name_of(p).to_ascii_lowercase()}
fn code(p:&Path)->bool{matches!(extension(p).as_str(),"dll"|"asi"|"luau")}
fn plain(m:&fs::Metadata)->bool{
    if m.file_type().is_symlink(){return false}
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false}}
    true
}
fn list_dir(dir:&Path)->Listing{
    let mut l=Listing{files:vec![],dirs:vec![]};
    for e in fs::read_dir(dir).into_iter().flatten().flatten(){
        let Ok(m)=e.metadata() else {continue};
        if !plain(&m){continue}
        if m.is_dir(){l.dirs.push(e.path())}else if m.is_file(){l.files.push(e.path())}
    }
    l.files.sort();l.dirs.sort();l
}
/// All files below `dir`, unless there are too many for one mod.
fn all_files(dir:&Path,depth:usize,out:&mut Vec<PathBuf>)->bool{
    if depth>DEEPEST{return true}
    let l=list_dir(dir);out.extend(l.files);
    out.len()<=MOST_FILES&&l.dirs.iter().all(|d|all_files(d,depth+1,out))
}
fn nanos(t:SystemTime)->u64{t.duration_since(UNIX_EPOCH).map_or(0,|d|d.as_nanos() as u64)}
fn signed(bytes:&[u8])->bool{SIGNS.iter().any(|s|pe_has_export(bytes,s))}
/// Surely a mod for this game, by what the file itself says. It is only read, never run.
fn sure(p:&Path)->Reply<bool>{
    if matches!(extension(p).as_str(),"asi"|"luau"){return Ok(true)}
    if fs::metadata(p).map_err(err)?.len()>MAX{return Ok(false)}
    Ok(signed(&fs::read(p).map_err(err)?))
}
/// `name` is `stem`, or `stem` and more after a sign such as `_`, `-` or a space.
fn belongs(stem:&str,name:&str)->bool{
    name.strip_prefix(stem).is_some_and(|rest|rest.chars().next().is_none_or(|c|!c.is_alphanumeric()))
}
fn stem(p:&Path)->String{p.file_stem().unwrap_or_default().to_string_lossy().to_ascii_lowercase()}
fn leftover(p:&Path)->bool{matches!(extension(p).as_str(),"bak"|"log"|"lock"|"old"|"tmp"|"disabled"|"proof")}
/// When the file came to this place, or was last changed there.
fn since(p:&Path)->SystemTime{
    fs::metadata(p).map_or(UNIX_EPOCH,|m|m.created().unwrap_or(UNIX_EPOCH).max(m.modified().unwrap_or(UNIX_EPOCH)))
}

impl Scan<'_>{
    /// Notes `p` in the index; true when it is new or changed since the last scan.
    fn fresh(&mut self,p:&Path)->bool{
        let Ok(m)=fs::metadata(p) else {return false};
        let key=p.to_string_lossy().to_lowercase();
        let is=(m.len(),m.modified().map_or(0,nanos));
        let new=self.known.files.get(&key)!=Some(&is);
        self.now.files.insert(key,is);new
    }
    /// To be looked at again next time, such as a file that is still being copied.
    fn again(&mut self,files:&[PathBuf]){for p in files{self.now.files.remove(&p.to_string_lossy().to_lowercase());}}

    /// The tab has this already: each name is in a listed mod, as the same file or as one that came later.
    fn listed(&self,names:&[(String,Option<&Path>)],came:SystemTime)->bool{
        !names.is_empty()&&names.iter().all(|(name,path)|self.list.iter().any(|m|{
            let package=home(self.root).join("packages").join(&m.id);
            m.files.iter().filter(|f|low(Path::new(f))==*name).any(|f|{
                let there=package.join(f);
                let same=path.is_some_and(|p|fs::metadata(p).ok().map(|m|m.len())==fs::metadata(&there).ok().map(|m|m.len())
                    &&digest(p).is_ok_and(|d|digest(&there).is_ok_and(|t|t==d)));
                same||fs::metadata(&package).and_then(|m|m.created()).is_ok_and(|added|added>=came)
            })
        }))
    }
    fn found(&mut self,from:&Path,before:usize,result:Reply<Vec<ModEntry>>,name:&str){
        match result{
            Ok(list)=>{
                self.list=list;
                if self.list.len()>before&&let Some(m)=self.list.last_mut(){
                    m.found=Some(from.to_string_lossy().into_owned());
                    self.added.push(m.name.clone());
                    if let Err(e)=save(self.root,&self.list){self.problems.push(e)}
                }
            }
            Err(e)=>self.problems.push(format!("{name}: {e}")),
        }
    }
    /// One mod of `files`, named by their place below `base`.
    fn package(&mut self,name:&str,base:&Path,files:Vec<PathBuf>,trusted:bool){
        let runs:Vec<PathBuf>=files.iter().filter(|p|code(p)).cloned().collect();
        // Every file is noted, also after the first new one.
        let new=runs.iter().fold(false,|any,p|self.fresh(p)|any);
        if !new||runs.iter().all(|p|BORROWED.contains(&low(p).as_str())){return}
        let mut is=trusted;
        for p in &runs{
            if fs::File::open(p).is_err(){self.again(&runs);return}
            if !is{match sure(p){Ok(yes)=>is=yes,Err(_)=>{self.again(&runs);return}}}
        }
        if !is{return}
        let names:Vec<_>=runs.iter().map(|p|(low(p),Some(p.as_path()))).collect();
        let came=runs.iter().map(|p|since(p)).max().unwrap_or(UNIX_EPOCH);
        if self.listed(&names,came){return}
        let before=self.list.len();
        let result=if let [one]=files.as_slice()&&one.parent()==Some(base){import(self.root,one)}else{adopt(self.root,name,base,&files)};
        self.found(runs[0].parent().unwrap_or(base),before,result,name);
    }
    fn archive(&mut self,p:&Path,trusted:bool){
        if !self.fresh(p){return}
        let Ok(file)=fs::File::open(p) else {self.again(&[p.to_owned()]);return};
        let Ok(mut zip)=zip::ZipArchive::new(file) else {return};
        let names:Vec<String>=zip.file_names().map(str::to_owned).collect();
        if !runnable(&names){return}
        let runs:Vec<String>=names.into_iter().filter(|n|code(Path::new(n))).collect();
        let mut is=trusted||runs.iter().any(|n|extension(Path::new(n))!="dll");
        for n in &runs{
            if is{break}
            let Ok(f)=zip.by_name(n) else {continue};
            let mut bytes=Vec::new();
            if f.size()<=MAX&&f.take(MAX).read_to_end(&mut bytes).is_ok(){is=signed(&bytes);}
        }
        let names:Vec<_>=runs.iter().map(|n|(low(Path::new(n)),None)).collect();
        if !is||self.listed(&names,since(p)){return}
        let before=self.list.len();let result=import(self.root,p);
        self.found(p.parent().unwrap_or(p),before,result,&name_of(p));
    }
    /// The files lying in `dir` itself: each mod with what is named after it. Gives back the folders that went with one.
    fn loose(&mut self,dir:&Path,l:&Listing,trusted:bool)->BTreeSet<PathBuf>{
        let mut runs:Vec<&PathBuf>=l.files.iter().filter(|p|code(p)).collect();
        runs.sort_by_key(|p|(stem(p).chars().count(),p.to_path_buf()));
        let mut mods:Vec<(String,Vec<PathBuf>)>=Vec::new();
        for p in runs{
            let s=stem(p);
            match mods.iter_mut().find(|(leader,_)|belongs(leader,&s)){Some((_,with))=>with.push(p.clone()),None=>mods.push((s,vec![p.clone()]))}
        }
        let mut taken=BTreeSet::new();
        for (leader,mut files) in mods{
            let name=name_of(&files[0]);
            files.extend(l.files.iter().filter(|p|!code(p)&&extension(p)!="zip"&&!leftover(p)&&belongs(&leader,&stem(p))).cloned());
            for d in l.dirs.iter().filter(|d|belongs(&leader,&low(d))&&!FOR_MODS.contains(&low(d).as_str())){
                let mut inside=Vec::new();
                if all_files(d,1,&mut inside)&&inside.iter().any(|p|code(p)){files.extend(inside.into_iter().filter(|p|!leftover(p)));taken.insert(d.clone());}
            }
            self.package(&name,dir,files,trusted);
        }
        for p in l.files.iter().filter(|p|extension(p)=="zip"){self.archive(p,trusted);}
        taken
    }
    /// A folder that is one mod as a whole.
    fn folder(&mut self,dir:&Path,base:&Path,trusted:bool){
        let mut files=Vec::new();
        if !all_files(dir,1,&mut files){return}
        files.retain(|p|!leftover(p));
        if files.iter().any(|p|code(p)){self.package(&name_of(dir),base,files,trusted);}
    }
    /// `dir` itself and the folders in it, but for those `skip` names.
    fn place(&mut self,dir:&Path,trusted:bool,skip:&dyn Fn(&Path)->bool){
        let mut l=list_dir(dir);
        l.dirs.retain(|d|!skip(d)&&d!=self.root);
        let taken=self.loose(dir,&l,trusted);
        for d in l.dirs.iter().filter(|d|!taken.contains(*d)){
            match low(d).as_str(){
                "mods"=>self.place(d,true,&|_|false),
                // Scripts share helpers, so these stay together, with the folder's name VISE goes by.
                "plugins"|"scripts"=>self.folder(d,dir,true),
                _=>self.folder(d,d,trusted&&low(dir)=="mods"),
            }
        }
    }
}

/// One package of several files; its ID is the hash of their names and contents.
fn adopt(root:&Path,name:&str,base:&Path,files:&[PathBuf])->Reply<Vec<ModEntry>>{
    let mut list=entries(root)?;safe(name)?;
    if files.len()>MOST_FILES{return Err("Too many files for one mod".into())}
    let mut total=0u64;let mut rows=Vec::new();
    for p in files{
        regular(p)?;total=total.saturating_add(fs::metadata(p).map_err(err)?.len());
        if total>MAX{return Err("Mod exceeds 512 MiB".into())}
        let rel=safe(&p.strip_prefix(base).map_err(err)?.to_string_lossy())?.to_string_lossy().replace('\\',"/");
        rows.push((rel,p));
    }
    rows.sort();
    let mut hash=Sha256::new();
    for (rel,p) in &rows{hash.update(rel.to_ascii_lowercase().as_bytes());hash.update([0]);hash.update(digest(p)?.as_bytes());}
    let id=format!("{:x}",hash.finalize());
    if list.iter().any(|m|m.id==id){return Ok(list)}
    let packages=home(root).join("packages");fs::create_dir_all(&packages).map_err(err)?;
    let dest=packages.join(&id);
    if dest.exists(){return Err("Mod package already exists on disk; recover or remove it first".into())}
    let tmp=tempfile::tempdir_in(home(root)).map_err(err)?;let stage=tmp.path().join("package");
    for (rel,p) in &rows{
        let to=stage.join(rel);fs::create_dir_all(to.parent().ok_or("Invalid mod path")?).map_err(err)?;
        fs::copy(p,to).map_err(err)?;
    }
    fs::rename(&stage,&dest).map_err(err)?;
    list.push(ModEntry{id,name:name.to_owned(),enabled:false,files:rows.into_iter().map(|(rel,_)|rel).collect(),found:None});
    if let Err(e)=save(root,&list){let _=fs::remove_dir_all(dest);return Err(e)}
    Ok(list)
}

/// `documents` is VOID's folder in Documents and `game` the game's.
pub(super) fn run(root:&Path,documents:Option<&Path>,game:Option<&Path>)->Reply<Found>{
    let at=home(root).join("scan-index.json");
    // An index that is missing, damaged or of other rules only means that everything is looked at once more.
    let mut known:Index=fs::read(&at).ok().and_then(|b|serde_json::from_slice(&b).ok()).unwrap_or_default();
    if known.rules!=RULES{known=Index::default();}
    let mut s=Scan{root,known,now:Index{rules:RULES,files:BTreeMap::new()},list:entries(root)?,added:vec![],problems:vec![]};
    s.place(root,true,&|d|OWN.contains(&low(d).as_str()));
    // In these three VOID or a package puts files of its own beside what somebody may have dropped there.
    s.place(&root.join("bin"),false,&|d|!FOR_MODS.contains(&low(d).as_str()));
    for own in ["native","managed-mods"]{s.place(&root.join(own),own=="managed-mods",&|_|true);}
    for (place,trusted) in [(documents,true),(game,false)]{
        let Some(dir)=place else {continue};
        if dir.is_dir(){s.place(dir,trusted,&|d|trusted&&(low(d).starts_with("backup")||OWN.contains(&low(d).as_str())));}
        else{
            // Not there now, such as on a drive that is unplugged: what is known of it stays known.
            let below=format!("{}{}",dir.to_string_lossy().to_lowercase(),std::path::MAIN_SEPARATOR);
            let kept:Vec<_>=s.known.files.iter().filter(|(k,_)|k.starts_with(&below)).map(|(k,v)|(k.clone(),*v)).collect();
            s.now.files.extend(kept);
        }
    }
    if s.now.files!=s.known.files||s.known.rules!=RULES{
        let h=home(root);fs::create_dir_all(&h).map_err(err)?;
        let mut tmp=tempfile::NamedTempFile::new_in(&h).map_err(err)?;
        tmp.write_all(&serde_json::to_vec(&s.now).map_err(err)?).map_err(err)?;
        tmp.persist(at).map_err(err)?;
    }
    Ok(Found{mods:s.list,added:s.added,problems:s.problems})
}
/// The list as it is, for when nothing may be changed now.
pub(super) fn unchanged(root:&Path)->Reply<Found>{Ok(Found{mods:entries(root)?,added:vec![],problems:vec![]})}

#[cfg(test)]
mod tests{
    use super::*;
    use super::super::tests::fixture;
    fn put(p:PathBuf,b:&[u8]){fs::create_dir_all(p.parent().unwrap()).unwrap();fs::write(p,b).unwrap();}
    fn names(f:&Found)->Vec<&str>{f.added.iter().map(String::as_str).collect()}

    #[test] fn finds_mods_and_leaves_void_and_the_game_alone(){
        let t=tempfile::tempdir().unwrap();let (root,docs,game)=(t.path().join("VOID"),t.path().join("Documents"),t.path().join("game"));
        put(root.join("bin/SDL3.dll"),&fixture(b"SDL_Init"));put(root.join("mfg/MFGUnlocker.dll"),&fixture(b"x"));
        put(root.join("native/void_native.dll"),&fixture(b"darner_start"));put(root.join("native/mods/own.asi"),b"loads without the tab");
        put(game.join("XCurl.dll"),&fixture(b"curl_easy_init"));put(game.join("dxgi.dll"),&fixture(b"vise_core_bootstrap"));
        put(root.join("mods/sixm.dll"),&fixture(b"a"));put(root.join("mods/sixm_host.dll"),&fixture(b"larp_mod_main"));put(root.join("mods/sixm.dll.bak"),b"old");
        put(root.join("mods/Cool/cool.dll"),&fixture(b"b"));put(root.join("mods/Cool/data/a.json"),b"{}");
        put(game.join("pose.dll"),&fixture(b"bbc_mod_init"));put(game.join("scripts/a.luau"),b"a");put(game.join("scripts/lib/b.luau"),b"b");
        put(docs.join("data/x.asi"),b"x");
        let f=run(&root,Some(&docs),Some(&game)).unwrap();
        assert_eq!(names(&f),["sixm.dll","Cool","pose.dll","scripts"]);assert!(f.problems.is_empty(),"{:?}",f.problems);
        assert!(f.mods.iter().all(|m|!m.enabled&&m.found.is_some()));
        assert_eq!(f.mods[0].files,["sixm.dll","sixm_host.dll"]);assert_eq!(f.mods[1].files,["cool.dll","data/a.json"]);
        assert_eq!(f.mods[3].files,["scripts/a.luau","scripts/lib/b.luau"]);
        assert!(root.join("mods/sixm.dll").is_file()); // Only copied.
        assert!(run(&root,Some(&docs),Some(&game)).unwrap().added.is_empty());
    }
    #[test] fn a_known_file_is_not_looked_at_again_until_it_changes(){
        let t=tempfile::tempdir().unwrap();let root=t.path();
        put(root.join("mods/a.asi"),b"one");
        assert_eq!(run(root,None,None).unwrap().added.len(),1);
        // Taken out of the tab: it stays out, though the file is still there.
        save(root,&[]).unwrap();
        assert!(run(root,None,None).unwrap().added.is_empty());
        put(root.join("mods/a.asi"),b"second");
        assert_eq!(names(&run(root,None,None).unwrap()),["a.asi"]);
    }
    #[test] fn an_older_copy_of_a_listed_mod_is_left_out(){
        let t=tempfile::tempdir().unwrap();let root=t.path().join("VOID");
        put(root.join("wear.dll"),&fixture(b"old"));
        std::thread::sleep(std::time::Duration::from_millis(30));
        let new=t.path().join("wear.dll");put(new.clone(),&fixture(b"new"));import(&root,&new).unwrap();
        assert!(run(&root,None,None).unwrap().added.is_empty());
        std::thread::sleep(std::time::Duration::from_millis(30));
        put(root.join("mods/wear.dll"),&fixture(b"newest"));
        assert_eq!(names(&run(&root,None,None).unwrap()),["wear.dll"]);
    }
    #[test] fn an_unplugged_game_drive_is_not_forgotten(){
        let t=tempfile::tempdir().unwrap();let (root,game,away)=(t.path().join("VOID"),t.path().join("game"),t.path().join("away"));
        put(game.join("a.asi"),b"one");assert_eq!(run(&root,None,Some(&game)).unwrap().added.len(),1);
        save(&root,&[]).unwrap();fs::rename(&game,&away).unwrap();run(&root,None,Some(&game)).unwrap();
        fs::rename(&away,&game).unwrap();assert!(run(&root,None,Some(&game)).unwrap().added.is_empty());
    }
}
