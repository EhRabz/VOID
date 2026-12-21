//! Dedicated COMPUTE queue for host-owned detile work. Never submit a title
//! DIRECT list here. Each native job owns an exclusive output arena until
//! its graphics copy retires, allowing it to run beside earlier graphics.
use std::sync::{Mutex, OnceLock, atomic::{AtomicU64, Ordering::Relaxed}};
use windows::core::Interface;
use windows::Win32::Graphics::Direct3D12::*;
use crate::mips::void_detile::Prepared;

pub(crate) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("VOID_FRAME_GRAPH").as_deref()==Ok("native64"))
}
static JOBS: AtomicU64=AtomicU64::new(0);
static BATCHES: AtomicU64=AtomicU64::new(0);
static COMPLETED: AtomicU64=AtomicU64::new(0);
static FALLBACK: AtomicU64=AtomicU64::new(0);
static READY: AtomicU64=AtomicU64::new(0);
static JOIN_READY: AtomicU64=AtomicU64::new(0);
static JOIN_WAIT: AtomicU64=AtomicU64::new(0);
pub(crate) fn counters() -> [u64;7] {
    if enabled() {
        if let Some(Some(q))=QUEUE.get() {
            if let Ok(mut q)=q.try_lock(){q.reap();}
        }
    }
    [READY.load(Relaxed),JOBS.load(Relaxed),BATCHES.load(Relaxed),COMPLETED.load(Relaxed),FALLBACK.load(Relaxed),JOIN_READY.load(Relaxed),JOIN_WAIT.load(Relaxed)]
}
struct Flight {
    value:u64, jobs:u64,
    allocator:ID3D12CommandAllocator,
    list:ID3D12GraphicsCommandList,
}
struct Lane {
    queue:ID3D12CommandQueue,
    fence:ID3D12Fence,
    next:u64,
    pending:Vec<Flight>,
    free:Vec<(ID3D12CommandAllocator,ID3D12GraphicsCommandList)>,
}
// COM D3D12 objects are free-threaded; all queue/list mutation is serialized.
unsafe impl Send for Lane {}
static QUEUE:OnceLock<Option<Mutex<Lane>>>=OnceLock::new();
impl Lane {
    fn reap(&mut self) {
        let done=unsafe{self.fence.GetCompletedValue()};
        if done==u64::MAX{return} // device removed; never recycle in that case
        let mut idx=0;
        while idx<self.pending.len(){
            if self.pending[idx].value<=done{
                let f=self.pending.swap_remove(idx);
                COMPLETED.fetch_add(f.jobs,Relaxed);
                self.free.push((f.allocator,f.list));
            }else{idx+=1}
        }
    }
}
fn lane(device:&ID3D12Device)->Option<&'static Mutex<Lane>> {
    QUEUE.get_or_init(||{
        let made=(||->windows::core::Result<Lane>{
            unsafe{
                let queue=device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC{Type:D3D12_COMMAND_LIST_TYPE_COMPUTE,..Default::default()})?;
                let fence=device.CreateFence(0,D3D12_FENCE_FLAG_NONE)?;
                Ok(Lane{queue,fence,next:0,pending:Vec::new(),free:Vec::new()})
            }
        })();
        match made {
            Ok(q)=>{READY.store(1,Relaxed);Some(Mutex::new(q))}
            Err(e)=>{tracing::warn!(error=%e,"VOID64 native compute unavailable; graphics fallback");None}
        }
    }).as_ref()
}
/// Fence for an already-submitted batch. Join before the first consumer.
pub(crate) struct Ticket { fence: ID3D12Fence, value: u64 }

impl Ticket {
    /// Join only at the first graphics consumer; already completed batches
    /// require no GPU-side Wait packet. Device removal must not be treated as completion.
    pub(crate) fn join(self, host: &crate::host::Host) {
        let done = unsafe { self.fence.GetCompletedValue() };
        if done == u64::MAX { crate::host::fail(format_args!("VOID64 compute device removed")); }
        if done >= self.value { JOIN_READY.fetch_add(1,Relaxed); return; }
        JOIN_WAIT.fetch_add(1,Relaxed);
        if let Err(e) = host.with_queue(crate::queues::GRAPHICS, |g| unsafe { g.Wait(&self.fence, self.value) }) {
            crate::host::fail(format_args!("VOID64 graphics handoff failed ({e})"));
        }
    }
}

/// Create and record before submitting, so a failure can safely fall back.
/// Once ExecuteCommandLists has been called, failures are fatal (not replayed).
pub(crate) fn dispatch(host:&crate::host::Host,jobs:&[&Prepared])->Option<Ticket>{
    if !enabled()||jobs.is_empty(){return None}
    let fallback=||{FALLBACK.fetch_add(jobs.len() as u64,Relaxed);None};
    // Reject unexpected aliasing instead of relying solely on pool policy.
    let mut resources=std::collections::HashSet::new();
    if jobs.iter().any(|j|j.footprint.Offset!=0 || !resources.insert(j.output().as_raw())) {return fallback()}
    let Some(m)=lane(&host.device) else{return fallback()};
    let mut q=m.lock().unwrap_or_else(|e|e.into_inner());
    q.reap();
    if q.pending.len()>=8{return fallback()}
    let recorded=(||->windows::core::Result<(ID3D12CommandAllocator,ID3D12GraphicsCommandList,ID3D12CommandList)>{
        unsafe{
            let (allocator,list)=if let Some((a,l))=q.free.pop(){
                a.Reset()?;l.Reset(&a,None)?;(a,l)
            }else{
                let a:ID3D12CommandAllocator=host.device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_COMPUTE)?;
                let l=host.device.CreateCommandList(0,D3D12_COMMAND_LIST_TYPE_COMPUTE,&a,None)?;
                (a,l)
            };
            let arenas=crate::mips::void_detile::dispatch_wave(&list,jobs);
            crate::mips::void_detile::finish_wave(&list,&arenas);
            list.Close()?;
            let cmd=list.cast()?;
            Ok((allocator,list,cmd))
        }
    })();
    let Ok((allocator,list,cmd))=recorded else{return fallback()};
    let value=q.next.checked_add(1).expect("VOID64 fence exhausted");
    unsafe{
        q.queue.ExecuteCommandLists(&[Some(cmd)]);
        if let Err(e)=q.queue.Signal(&q.fence,value){
            crate::host::fail(format_args!("VOID64 compute signal failed ({e})"));
        }
    }
    q.next=value;
    q.pending.push(Flight{value,jobs:jobs.len() as u64,allocator,list});
    JOBS.fetch_add(jobs.len() as u64,Relaxed);
    BATCHES.fetch_add(1,Relaxed);
    Some(Ticket { fence: q.fence.clone(), value })
}
