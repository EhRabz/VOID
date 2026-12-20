//! Local Discord desktop RPC. No account credentials, SDK, or network requests.
use serde_json::{json, Value};
use std::io::{self, Read, Write};
use std::fs::{File, OpenOptions};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager};

const APP_ID: &str = "1582471804499533927";
const MAX_FRAME: usize = 1024 * 1024;

fn frame(op:u32, value:&Value)->io::Result<Vec<u8>> {
    let bytes=serde_json::to_vec(value).map_err(io::Error::other)?;
    if bytes.len()>MAX_FRAME{return Err(io::Error::other("Discord frame too large"))}
    let mut out=Vec::with_capacity(8+bytes.len());
    out.extend_from_slice(&op.to_le_bytes());
    out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(&bytes);
    Ok(out)
}
fn send(pipe:&mut File,op:u32,value:&Value)->io::Result<()> {
    pipe.write_all(&frame(op,value)?)
}
fn activity(pid:u32,start:Option<u64>,nonce:&str)->Value {
    let activity=match start {
        Some(start)=>json!({"type":0,"details":"Grand Theft Auto VI","state":format!("VOID {}",env!("CARGO_PKG_VERSION")),"timestamps":{"start":start},"instance":false}),
        None=>Value::Null
    };
    json!({"cmd":"SET_ACTIVITY","args":{"pid":pid,"activity":activity},"nonce":nonce})
}
#[cfg(windows)]
fn available(pipe:&File)->io::Result<usize> {
    use std::os::windows::io::AsRawHandle;
    use std::ffi::c_void;
    #[link(name="kernel32")]
    unsafe extern "system" {
        fn PeekNamedPipe(handle:*mut c_void,buffer:*mut c_void,size:u32,read:*mut u32,available:*mut u32,left:*mut u32)->i32;
    }
    let mut count=0u32;
    let ok=unsafe{PeekNamedPipe(pipe.as_raw_handle(),std::ptr::null_mut(),0,std::ptr::null_mut(),&mut count,std::ptr::null_mut())};
    if ok==0{Err(io::Error::last_os_error())}else{Ok(count as usize)}
}
#[cfg(not(windows))]
fn available(_: &File)->io::Result<usize>{Err(io::Error::other("Discord IPC requires Windows"))}

struct Connection {pipe:File,buffer:Vec<u8>}
impl Connection {
    fn open()->io::Result<Self>{
        for i in 0..10 {
            if let Ok(pipe)=OpenOptions::new().read(true).write(true).open(format!(r"\\.\pipe\discord-ipc-{i}")){
                let mut c=Self{pipe,buffer:Vec::new()};
                send(&mut c.pipe,0,&json!({"v":1,"client_id":APP_ID}))?;
                return Ok(c)
            }
        }
        Err(io::Error::new(io::ErrorKind::NotFound,"Discord desktop client not available"))
    }
    fn poll(&mut self)->io::Result<Vec<Value>>{
        let mut out=Vec::new();
        let count=available(&self.pipe)?.min(65536);
        if count>0 {
            let mut bytes=vec![0;count];
            let got=self.pipe.read(&mut bytes)?;
            if got==0{return Err(io::Error::other("Discord IPC closed"))}
            self.buffer.extend_from_slice(&bytes[..got]);
        }
        while self.buffer.len()>=8 {
            let op=u32::from_le_bytes(self.buffer[..4].try_into().unwrap());
            let len=u32::from_le_bytes(self.buffer[4..8].try_into().unwrap()) as usize;
            if len>MAX_FRAME{return Err(io::Error::other("Invalid Discord IPC frame"))}
            if self.buffer.len()<8+len{break}
            let value:Value=serde_json::from_slice(&self.buffer[8..8+len]).map_err(io::Error::other)?;
            self.buffer.drain(..8+len);
            match op {
                1=>out.push(value),
                2=>return Err(io::Error::other("Discord closed RPC")),
                3=>send(&mut self.pipe,4,&value)?,
                _=>{}
            }
        }
        Ok(out)
    }
}
fn game_running(app:&AppHandle,pid:u32)->bool{
    let state=app.state::<super::Launcher>();
    let Ok(mut child)=state.child.lock() else{return false};
    child.as_mut().is_some_and(|p|p.id()==pid && matches!(p.try_wait(),Ok(None)))
}
pub(super) fn start(app:AppHandle,pid:u32) {
    // Separate thread: Discord cannot block the renderer or the launcher UI.
    let _=std::thread::Builder::new().name("void-discord".into()).spawn(move||{
        let start=SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
        let mut conn:Option<Connection>=None;
        let mut connected_at=Instant::now();
        let mut sent=false;
        let mut confirmed=false;
        let mut retry=Instant::now();
        let mut logged=false;
        let nonce=format!("void-{pid}-{start}");
        while game_running(&app,pid){
            if conn.is_none() && Instant::now()>=retry {
                match Connection::open(){
                    Ok(c)=>{conn=Some(c);connected_at=Instant::now();sent=false;confirmed=false;},
                    Err(_)=>{retry=Instant::now()+Duration::from_secs(5);}
                }
            }
            if let Some(c)=conn.as_mut(){
                let result=(||->io::Result<()>{
                    for v in c.poll()?{
                        if v["evt"]=="ERROR"{return Err(io::Error::other("Discord rejected Rich Presence"))}
                        if !sent && v["evt"]=="READY" {
                            send(&mut c.pipe,1,&activity(pid,Some(start),&nonce))?;
                            sent=true;
                        }
                        if sent && v["cmd"]=="SET_ACTIVITY" && v["nonce"]==nonce && !confirmed {
                            confirmed=true;
                            if !logged{let _=app.emit("void-log","[VOID] Discord Rich Presence active");logged=true;}
                        }
                    }
                    if !confirmed && connected_at.elapsed()>Duration::from_secs(5){return Err(io::Error::other("Discord RPC timed out"))}
                    Ok(())
                })();
                if result.is_err(){conn=None;retry=Instant::now()+Duration::from_secs(5);}
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        if let Some(mut c)=conn{
            if sent{let _=send(&mut c.pipe,1,&activity(pid,None,&format!("{nonce}-clear")));}
        }
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]fn framing(){
        let v=json!({"v":1,"client_id":APP_ID});
        let b=frame(0,&v).unwrap();
        assert_eq!(&b[..4],&[0,0,0,0]);
        assert_eq!(u32::from_le_bytes(b[4..8].try_into().unwrap()) as usize,b.len()-8);
        assert_eq!(serde_json::from_slice::<Value>(&b[8..]).unwrap(),v);
    }
    #[test]fn session_activity(){
        let a=activity(42,Some(1234),"test");
        assert_eq!(a["args"]["pid"],42);
        assert_eq!(a["args"]["activity"]["timestamps"]["start"],1234);
        assert!(activity(42,None,"stop")["args"]["activity"].is_null());
    }
}
