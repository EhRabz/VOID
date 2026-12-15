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
fn copy_missing(src:&Path,dst:&Path)->Reply<()>{copy_missing_with_progress(src,dst,&mut |_|{})}
fn copy_missing_with_progress(src:&Path,dst:&Path,progress:&mut impl FnMut(u64))->Reply<()>{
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
        for entry in fs::read_dir(src).map_err(err)?{let entry=entry.map_err(err)?;copy_missing_with_progress(&entry.path(),&dst.join(entry.file_name()),progress)?;}
    }else if m.is_file(){
        let parent=dst.parent().ok_or("Missing migration parent")?;
        fs::create_dir_all(parent).map_err(err)?;
        let mut temp=tempfile::NamedTempFile::new_in(parent).map_err(err)?;
        let bytes=std::io::copy(&mut fs::File::open(src).map_err(err)?,&mut temp).map_err(err)?;
        temp.flush().map_err(err)?;
        match temp.persist_noclobber(dst){Ok(_)=>progress(bytes),Err(e) if e.error.kind()==std::io::ErrorKind::AlreadyExists=>{},Err(e)=>return Err(err(e))}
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
// Keep both cache generations. The upstream translator keys entries by
// source, settings and GPU capabilities; D3D12 validates driver pipeline blobs.
pub(super) fn migrate_shader_cache(root:&Path,mut report:impl FnMut(u64,u64))->Reply<()>{
    let marker=root.join(".legacy-cache-imported-v1");
    if marker.exists(){return Ok(())}
    let local=std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA is missing")?;
    let old=PathBuf::from(local).join("larp").join("cache");
    if !old.is_dir(){return Ok(())}
    let dest=root.join("cache");
    let mut files=0u64;let mut bytes=0u64;let mut last=std::time::Instant::now();
    copy_missing_with_progress(&old,&dest,&mut |n|{
        files+=1;bytes=bytes.saturating_add(n);
        if last.elapsed()>=std::time::Duration::from_secs(1){
            report(files,bytes);last=std::time::Instant::now();
        }
    })?;
    report(files,bytes);
    fs::write(marker,b"Copied missing legacy cache files; compatibility verified by engine; originals retained.").map_err(err)
}
pub(super) fn clear_runtime_cache(root:&Path)->Reply<()>{
    let cache=root.join("cache");
    let marker=root.join(".legacy-cache-imported-v1");
    // Do not follow a redirected cache root or migration marker.
    if let Ok(m)=fs::symlink_metadata(&cache){if reparse(&m)||!m.is_dir(){return Err("Cache directory is not a regular directory".into())}}
    if let Ok(m)=fs::symlink_metadata(&marker){if reparse(&m)||!m.is_file(){return Err("Cache migration marker is not a regular file".into())}}
    // Explicit clean starts must not silently restore the previous legacy cache.
    fs::write(&marker,b"User explicitly cleared runtime cache; do not reimport legacy cache.").map_err(err)?;
    match fs::remove_dir_all(&cache){
        Ok(())=>{},
        Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{},
        Err(e)=>return Err(err(e)),
    }
    fs::create_dir_all(&cache).map_err(err)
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
