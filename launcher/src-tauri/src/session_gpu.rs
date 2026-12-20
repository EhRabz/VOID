//! Optional low-rate NVIDIA driver samples for Forge scheduling captures.
//! No NVML dependency, no background daemon, no engine changes.
use std::{path::PathBuf, process::{Command, Stdio}, sync::{Arc, Mutex}, fs::File, io::Write, thread, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};
use tauri::{AppHandle, Manager};

fn active(app: &AppHandle, pid: u32, log: &Arc<Mutex<File>>) -> bool {
    let state = app.state::<super::Launcher>();
    let Ok(mut child) = state.child.lock() else { return false };
    if !child.as_mut().is_some_and(|p| p.id()==pid && matches!(p.try_wait(), Ok(None))) { return false }
    let Ok(session)=state.session.lock() else {return false};
    session.as_ref().is_some_and(|current| Arc::ptr_eq(current,log))
}
fn write(log:&Arc<Mutex<File>>, line:&str) { if let Ok(mut f)=log.lock(){let _=writeln!(f,"{line}");} }
fn smi() -> Option<PathBuf> {
    let mut paths=Vec::new();
    if let Some(p)=std::env::var_os("SystemRoot") {paths.push(PathBuf::from(p).join("System32").join("nvidia-smi.exe"));}
    if let Some(p)=std::env::var_os("ProgramFiles") {paths.push(PathBuf::from(p).join("NVIDIA Corporation").join("NVSMI").join("nvidia-smi.exe"));}
    paths.into_iter().find(|p|p.is_file())
}
const QUERY:&str="--query-gpu=index,uuid,name,temperature.gpu,clocks.current.graphics,clocks.current.memory,utilization.gpu,memory.used,memory.total,power.draw,pstate";
pub(super) fn start(app:AppHandle,pid:u32,log:Arc<Mutex<File>>) {
    thread::spawn(move || {
        if !active(&app,pid,&log){return}
        let Some(exe)=smi() else {write(&log,"[VOID_GPU] unavailable: nvidia-smi.exe not found in standard NVIDIA locations");return};
        let mut errors=0;
        while active(&app,pid,&log) {
            let started=Instant::now();
            let mut cmd=Command::new(&exe);
            cmd.arg(QUERY).arg("--format=csv,noheader,nounits").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
            #[cfg(windows)] { use std::os::windows::process::CommandExt;cmd.creation_flags(0x08000000); }
            let result=match cmd.spawn(){
                Ok(mut p)=>loop {
                    if !active(&app,pid,&log) || started.elapsed()>=Duration::from_secs(3) {let _=p.kill();let _=p.wait();break None}
                    match p.try_wait(){Ok(Some(s)) if s.success()=>break p.wait_with_output().ok(),Ok(Some(_))=>break None,Ok(None)=>thread::sleep(Duration::from_millis(100)),Err(_)=>{let _=p.kill();let _=p.wait();break None}}
                }, Err(_)=>None,
            };
            if !active(&app,pid,&log){break}
            let ts=SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis();
            if let Some(o)=result {
                let data=String::from_utf8_lossy(&o.stdout);
                if !data.trim().is_empty(){
                    for row in data.lines().take(32){if !row.trim().is_empty(){write(&log,&format!("[VOID_GPU] unix_ms={ts} csv={}",row.trim()));}}
                    errors=0;
                }else{errors+=1;}
            }else{errors+=1;}
            if errors>=3 {write(&log,"[VOID_GPU] unavailable: three consecutive sample failures; monitoring stopped");break}
            while started.elapsed()<Duration::from_secs(5){if !active(&app,pid,&log){return}thread::sleep(Duration::from_millis(250));}
        }
    });
}
