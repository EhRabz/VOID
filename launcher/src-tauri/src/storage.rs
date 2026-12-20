//! User-scoped runtime directory. The launcher executable is independent.
use super::{err, Reply};
use std::{fs, path::{Path, PathBuf}, io::Write};

pub(super) fn root() -> Reply<PathBuf> {
    let local=std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA is missing")?;
    let path=PathBuf::from(local).join("VOID");
    if !path.is_absolute(){return Err("LOCALAPPDATA must be absolute".into())}
    fs::create_dir_all(&path).map_err(err)?;
    let m=fs::symlink_metadata(&path).map_err(err)?;
    if reparse(&m)||!m.is_dir(){return Err("VOID data directory must not be a reparse point".into())}
    Ok(path)
}
fn reparse(m:&fs::Metadata)->bool{
    if m.file_type().is_symlink(){return true}
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return true}}
    false
}
// Copy only missing files; never follow links or replace newer local data.
fn copy_missing(src:&Path,dst:&Path)->Reply<()>{
    let m=match fs::symlink_metadata(src){Ok(m)=>m,Err(e) if e.kind()==std::io::ErrorKind::NotFound=>return Ok(()),Err(e)=>return Err(err(e))};
    if reparse(&m){return Ok(())}
    match fs::symlink_metadata(dst){
        Ok(d) if reparse(&d)=>return Ok(()),
        Ok(d) if !d.is_dir()||!m.is_dir()=>return Ok(()),
        Ok(_)=>{},
        Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{},
        Err(e)=>return Err(err(e))
    }
    if m.is_dir(){
        fs::create_dir_all(dst).map_err(err)?;
        for entry in fs::read_dir(src).map_err(err)?{let entry=entry.map_err(err)?;copy_missing(&entry.path(),&dst.join(entry.file_name()))?;}
    }else if m.is_file(){
        let parent=dst.parent().ok_or("Missing migration parent")?;
        fs::create_dir_all(parent).map_err(err)?;
        let mut temp=tempfile::NamedTempFile::new_in(parent).map_err(err)?;
        std::io::copy(&mut fs::File::open(src).map_err(err)?,&mut temp).map_err(err)?;
        temp.flush().map_err(err)?;
        match temp.persist_noclobber(dst){Ok(_)=>{},Err(e) if e.error.kind()==std::io::ErrorKind::AlreadyExists=>{},Err(e)=>return Err(err(e))}
    }
    Ok(())
}
pub(super) fn migrate(old:&Path,new:&Path)->Reply<()>{
    if fs::canonicalize(old).map_err(err)?==fs::canonicalize(new).map_err(err)?{return Ok(())}
    // Only migrate a real legacy installation, not arbitrary Downloads/Desktop folders.
    if !old.join("launcher/settings.json").is_file()&&!old.join("bin/larp.exe").is_file(){return Ok(())}
    let marker=new.join(".legacy-imported");
    if marker.exists(){return Ok(())}
    // Check parent directories before copying individual files.
    let old_launcher=old.join("launcher");let new_launcher=new.join("launcher");
    if !fs::symlink_metadata(&old_launcher).is_ok_and(|m|reparse(&m))&&!fs::symlink_metadata(&new_launcher).is_ok_and(|m|reparse(&m)){
        for name in ["settings.json","launch.ini"]{copy_missing(&old_launcher.join(name),&new_launcher.join(name))?;}
    }
    for name in ["game-dir.txt","logs","forge","mfg"]{copy_missing(&old.join(name),&new.join(name))?;}
    fs::write(marker,b"Legacy user data copied; original files retained.").map_err(err)
}
pub(super) fn clear_runtime_cache(root:&Path)->Reply<()>{
    let cache=runtime_cache(root)?;
    // Reject a redirected cache root. Do not touch other cache directories.
    match fs::symlink_metadata(&cache){
        Ok(m) if reparse(&m)||!m.is_dir()=>return Err("Cache directory is not a regular directory".into()),
        Ok(_)=>{},
        Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{},
        Err(e)=>return Err(err(e)),
    }
    match fs::remove_dir_all(&cache){
        Ok(())=>{},
        Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{},
        Err(e)=>return Err(err(e)),
    }
    fs::create_dir_all(&cache).map_err(err)?;if cache!=root.join("cache"){fs::write(cache.join(".void-cache-owner"),b"VOID runtime cache").map_err(err)?;}Ok(())
}
// Documents is resolved via the platform's known-folder API (including redirected folders).
pub(super) fn prepare_data(root:&Path,data:&Path,old:Option<&Path>)->Reply<()>{
    let parent=data.parent().ok_or("Missing Documents VOID directory")?;
    for p in [parent,data]{
        fs::create_dir_all(p).map_err(err)?;
        let m=fs::symlink_metadata(p).map_err(err)?;
        if reparse(&m)||!m.is_dir(){return Err("VOID save directory must be a regular directory".into())}
    }
    let marker=root.join(".documents-data-imported");
    if marker.exists(){return Ok(())}
    // Avoid merging two potentially incompatible save sets. An existing Documents
    // data directory takes priority; both legacy copies remain available for import.
    if fs::read_dir(data).map_err(err)?.next().is_none(){
        let local=root.join("data");
        if local.is_dir()&&!fs::symlink_metadata(&local).map_err(err).is_ok_and(|m|reparse(&m)){
            copy_missing(&local,data)?;
        }
        if fs::read_dir(data).map_err(err)?.next().is_none(){
            if let Some(old)=old{
                if old.join("launcher/settings.json").is_file()||old.join("bin/larp.exe").is_file(){
                    copy_missing(&old.join("data"),data)?;
                }
            }
        }
    }
    fs::write(marker,b"Documents data initialized; legacy originals retained.").map_err(err)
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn clear_only_runtime_cache(){
        let root=tempfile::tempdir().unwrap();
        for dir in ["cache","launcher","build-shader-cache","forge"]{
            fs::create_dir_all(root.path().join(dir)).unwrap();
            fs::write(root.path().join(dir).join("keep"),b"test").unwrap();
        }
        clear_runtime_cache(root.path()).unwrap();
        assert!(fs::read_dir(root.path().join("cache")).unwrap().next().is_none());
        for dir in ["launcher","build-shader-cache","forge"]{assert!(root.path().join(dir).join("keep").is_file());}
        assert!(!root.path().join(".legacy-cache-imported-v1").exists());
        clear_runtime_cache(root.path()).unwrap();
    }
    #[test]fn migration_does_not_overwrite(){
        let a=tempfile::tempdir().unwrap();let b=tempfile::tempdir().unwrap();
        fs::create_dir_all(a.path().join("launcher")).unwrap();fs::write(a.path().join("launcher/settings.json"),b"old").unwrap();
        fs::create_dir_all(a.path().join("data")).unwrap();fs::write(a.path().join("data/save"),b"save").unwrap();
        fs::create_dir_all(b.path().join("launcher")).unwrap();fs::write(b.path().join("launcher/settings.json"),b"new").unwrap();
        migrate(a.path(),b.path()).unwrap();
        assert_eq!(fs::read(b.path().join("launcher/settings.json")).unwrap(),b"new");
        let docs=tempfile::tempdir().unwrap();let data=docs.path().join("VOID/data");
        prepare_data(b.path(),&data,Some(a.path())).unwrap();
        assert_eq!(fs::read(data.join("save")).unwrap(),b"save");
        assert!(!b.path().join("data").exists());
        assert!(a.path().join("data/save").exists());
    }
}

pub(super) fn runtime_cache(root:&Path)->Reply<PathBuf>{
 let marker=root.join("launcher/cache-location.txt");
 let path=match fs::read_to_string(marker){Ok(v)=>PathBuf::from(v.trim()),Err(e) if e.kind()==std::io::ErrorKind::NotFound=>root.join("cache"),Err(e)=>return Err(err(e))};
 if !path.is_absolute() || (path!=root.join("cache") && path.file_name().and_then(|v|v.to_str())!=Some("VOID-runtime-cache")){return Err("Invalid dedicated cache path".into())}
 if path!=root.join("cache") && !path.join(".void-cache-owner").is_file(){return Err("Custom cache ownership marker missing".into())}
 Ok(path)
}
pub(super) fn choose_cache(root:&Path,folder:&Path,migrate:bool)->Reply<String>{
 let base=fs::canonicalize(folder).map_err(err)?;let old=runtime_cache(root)?;let dest=base.join("VOID-runtime-cache");
 if dest==old{return Ok(dest.to_string_lossy().into_owned())}
 if dest.starts_with(&old)||old.starts_with(&dest){return Err("Choose a folder outside the current cache".into())}
 if dest.exists(){return Err("Choose a folder without an existing VOID-runtime-cache child".into())}
 fs::create_dir(&dest).map_err(err)?;
 if migrate{copy_missing(&old,&dest)?;}
 fs::write(dest.join(".void-cache-owner"),b"VOID runtime cache").map_err(err)?;
 let marker=root.join("launcher/cache-location.txt");fs::create_dir_all(marker.parent().unwrap()).map_err(err)?;fs::write(marker,dest.to_string_lossy().as_bytes()).map_err(err)?;
 Ok(dest.to_string_lossy().into_owned())
}
