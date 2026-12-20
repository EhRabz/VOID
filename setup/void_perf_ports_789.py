"""Local, opt-in stage III on the pinned VOID engine. No Git operations."""
STORE='crates/larp-hle/src/modules/dstorage/store.rs'
HASHES={STORE:'e261a6b931951591aaa2cd0fa2d857e76c52dbea'}

def swap(s,a,b):
    if s.count(a)!=1: raise RuntimeError('Ports 789: expected one anchor: '+a[:150])
    return s.replace(a,b,1)

def flag(fn,var):
    return f'''\nfn {fn}() -> bool {{
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("{var}").as_deref() == Ok("1"))
}}
'''

def patch_pipeline(s):
    # Apply AFTER VOID's cold_pipeline.py. Keep memory governor and startup policy.
    s=swap(s,'''    fn pop(&mut self, worker: usize) -> Option<Arc<Pending>> {
        self.done(worker);''','''    fn pop(&mut self, worker: usize) -> Option<Arc<Pending>> {
        self.void_pop(worker, false)
    }

    fn void_pop(&mut self, worker: usize, requested_only: bool) -> Option<Arc<Pending>> {
        self.done(worker);''')
    s=swap(s,'        let p = if demand_only() {\n            requested?','        let p = if demand_only() || requested_only {\n            requested?')
    s=swap(s,'''        if worker < background {
            if let Some(p) = queue.pop(worker) { return p; }
        }''','''        if void_priority_enabled() && gameplay {
            // Keep one extra worker for demanded work only. Never increase
            // concurrency past the existing physical/commit governor.
            let speculative = in_play_worker_cap(steady).min(cap).min(2).max(1);
            let requested = speculative.saturating_add(1).min(cap);
            VOID_ACTIVE_CAP.store(if urgent { requested } else { speculative }, Ordering::Relaxed);
            if worker < requested {
                if let Some(p) = queue.void_pop(worker, worker >= speculative) {
                    if worker >= speculative {
                        static FIRST: std::sync::Once = std::sync::Once::new();
                        FIRST.call_once(|| tracing::info!(worker, speculative, requested,
                            "VOID ports 789: reserved demand pipeline lane used"));
                    }
                    return p;
                }
            }
        } else if worker < background {
            if let Some(p) = queue.pop(worker) { return p; }
        }''')
    return s+flag('void_priority_enabled','VOID_OPT_PIPELINE_PRIORITY')

INDEX=r'''
// A single shard is the original behavior. The experiment uses 16 shards.
// Same keys, records and decoder identity. No on-disk format change.
struct VoidIndex {
    shards: Box<[RwLock<IndexMap>]>,
    count: AtomicU64,
}
impl VoidIndex {
    fn new() -> Self {
        let n = if void_storage_enabled() { 16 } else { 1 };
        Self { shards: (0..n).map(|_| RwLock::new(IndexMap::default())).collect(), count: AtomicU64::new(0) }
    }
    fn shard(&self, key: &Key) -> usize {
        let mut h = KeyHasher::default();
        key.hash(&mut h);
        h.finish() as usize & (self.shards.len()-1)
    }
    fn get(&self, key: &Key) -> Option<Loc> {
        self.shards[self.shard(key)].read().unwrap_or_else(|e| e.into_inner()).get(key).copied()
    }
    fn insert(&self, key: Key, loc: Loc) {
        let mut m = self.shards[self.shard(&key)].write().unwrap_or_else(|e| e.into_inner());
        if m.insert(key,loc).is_none() { self.count.fetch_add(1, Relaxed); }
    }
    fn remove_if(&self, key: &Key, loc: Loc) {
        let mut m = self.shards[self.shard(key)].write().unwrap_or_else(|e| e.into_inner());
        if m.get(key) == Some(&loc) { m.remove(key); self.count.fetch_sub(1, Relaxed); }
    }
    fn len(&self) -> usize { self.count.load(Relaxed) as usize }
    fn load(&self, map: IndexMap) {
        // Startup only; READY not yet published.
        if self.shards.len()==1 {
            self.count.store(map.len() as u64, Relaxed);
            *self.shards[0].write().unwrap_or_else(|e| e.into_inner())=map;
        } else {
            for (key,loc) in map { self.insert(key,loc); }
        }
    }
    fn publish(&self, mut committed: Vec<(Key,Loc)>) {
        committed.sort_unstable_by_key(|(key,_)| self.shard(key));
        for group in committed.chunk_by(|a,b| self.shard(&a.0)==self.shard(&b.0)) {
            let mut m = self.shards[self.shard(&group[0].0)].write().unwrap_or_else(|e| e.into_inner());
            for &(key,loc) in group {
                if m.insert(key,loc).is_none() { self.count.fetch_add(1, Relaxed); }
            }
        }
    }
}
'''

def patch_store(s):
    s=swap(s,'    index: RwLock<IndexMap>,','    index: VoidIndex,')
    s=swap(s,'            index: RwLock::new(IndexMap::default()),','            index: VoidIndex::new(),')
    s=swap(s,'    *store.index.write().unwrap_or_else(|e| e.into_inner()) = map;','    store.index.load(map);')
    s=swap(s,'    if store.index.read().unwrap_or_else(|e| e.into_inner()).contains_key(&entry.key) {','    if store.index.get(&entry.key).is_some() {')
    s=swap(s,'''    let entries = {
        let mut index = store.index.write().unwrap_or_else(|e| e.into_inner());
        index.insert(entry.key, loc);
        index.len()
    };''','''    store.index.insert(entry.key, loc);
    let entries = store.index.len();''')
    s=swap(s,'store.index.read().unwrap_or_else(|e| e.into_inner()).get(&self.key).copied()','store.index.get(&self.key)')
    s=swap(s,'''                let mut index = store.index.write().unwrap_or_else(|e| e.into_inner());
                if index.get(&self.key) == Some(&loc) {
                    index.remove(&self.key);
                }''','''                store.index.remove_if(&self.key, loc);''')
    # Preserve upstream tests against the equivalent index API.
    for a,b in [('store.index.read().unwrap()[&e_a.key]','store.index.get(&e_a.key).unwrap()'),('!store.index.read().unwrap().contains_key(&e_a.key)','store.index.get(&e_a.key).is_none()'),('reloaded.index.read().unwrap().len()','reloaded.index.len()'),('store.index.read().unwrap()[&entry.key]','store.index.get(&entry.key).unwrap()')]:
        s=swap(s,a,b)
    # Reuse the exact pinned record encoder and payload writes. Publish only
    # after a single batched index write succeeds. Torn writes recover as before.
    a=s.index('    let bytes = &entry.bytes.0;',s.index('fn append_entry('))
    b=s.index('    write_all_at(&files.index, &record, files.index_end)?;',a)
    encoder=s[a:b]
    encoder=encoder.replace('return Ok(WriteOutcome::Oversized);','DROPPED.fetch_add(1, Relaxed); continue;').replace('return Ok(WriteOutcome::OverCap);','OVER_CAP.fetch_add(1, Relaxed); continue;')
    encoder=swap(encoder,'''    if merge {
        write_all_at(&files.data, write_buf, loc.offset)?;
    } else {
        write_all_at(&files.data, write_buf, loc.offset)?;
        write_all_at(&files.data, bytes, loc.offset + head_len as u64)?;
    }''', '''    // Append complete records to cached RAM, with a bounded payload batch.
    let record_len=head_len.saturating_add(bytes.len());
    if !data_buf.is_empty() && data_buf.len().saturating_add(record_len)>16*1024*1024 {
        write_all_at(&files.data,data_buf,data_start)?;
        data_buf.clear();
        data_start=loc.offset;
    }
    if record_len>16*1024*1024 {
        write_all_at(&files.data,write_buf,loc.offset)?;
        if !merge { write_all_at(&files.data,bytes,loc.offset+head_len as u64)?; }
        data_start=loc.offset+loc.record_len();
    } else {
        if data_buf.is_empty(){data_start=loc.offset;}
        data_buf.extend_from_slice(write_buf);
        if !merge {data_buf.extend_from_slice(bytes);}
    }''')
    # Don't set FULL on the first oversized record: a smaller one can still fit.
    batch='''
fn void_append_batch(store: &Store, files: &mut Files, batch: &[Entry], write_buf: &mut Vec<u8>, index_buf: &mut Vec<u8>, data_buf: &mut Vec<u8>) -> std::io::Result<()> {
    index_buf.clear(); data_buf.clear();
    let mut data_start=files.data_end;
    let mut committed = Vec::with_capacity(batch.len());
    let mut seen = std::collections::HashSet::with_capacity(batch.len());
    let mut bytes_written = 0u64;
    for entry in batch {
        if store.index.get(&entry.key).is_some() || !seen.insert(entry.key) {
            DUPLICATES.fetch_add(1, Relaxed); continue;
        }
'''+encoder+'''
        files.data_end += loc.record_len();
        index_buf.extend_from_slice(&record);
        bytes_written += u64::from(loc.len);
        committed.push((entry.key, loc));
    }
    if !data_buf.is_empty(){write_all_at(&files.data,data_buf,data_start)?;data_buf.clear();}
    if !committed.is_empty() {
        write_all_at(&files.index, index_buf, files.index_end)?;
        files.index_end += index_buf.len() as u64;
        let n = committed.len();
        store.index.publish(committed);
        STORED.fetch_add(n as u64, Relaxed);
        STORED_BYTES.fetch_add(bytes_written, Relaxed);
        ENTRIES.store(store.index.len() as u64, Relaxed);
        DATA_END.store(files.data_end, Relaxed);
        if n > 1 {
            static FIRST: std::sync::Once = std::sync::Once::new();
            FIRST.call_once(|| tracing::info!(entries=n, "VOID ports 789: batched DirectStorage index write"));
        }
    }
    if write_buf.capacity() > SCRATCH_RETAIN_CAP { *write_buf = Vec::new(); }
    Ok(())
}
fn void_write_batches(store: &Store, mut files: Files) {
    let mut write_buf = Vec::new();
    let mut index_buf = Vec::new();
    let mut data_buf = Vec::new();
    let mut batch = Vec::with_capacity(64);
    loop {
        batch.clear();
        {
            let mut queue = store.queue.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                if !WRITING.load(Acquire) { queue.clear(); return; }
                if !queue.is_empty() { break; }
                queue = store.wake.wait(queue).unwrap_or_else(|e| e.into_inner());
            }
            let mut bytes = 0usize;
            while let Some(e) = queue.front() {
                let n = e.bytes.0.len();
                if !batch.is_empty() && (batch.len() >= 64 || bytes.saturating_add(n) > 16*1024*1024) { break; }
                bytes = bytes.saturating_add(n);
                batch.push(queue.pop_front().expect("front exists"));
            }
        }
        if let Err(error) = void_append_batch(store, &mut files, &batch, &mut write_buf, &mut index_buf, &mut data_buf) {
            tracing::warn!(%error, "VOID ports 789: storage batch failed; writer stopped");
            stop_writing_with(store, &WRITING); return;
        }
    }
}
'''
    s=swap(s,'fn write(store: &Store, mut files: Files) {','''fn write(store: &Store, mut files: Files) {
    if void_storage_enabled() {
        tracing::info!(shards=16, "VOID ports 789: sharded DirectStorage writer active");
        return void_write_batches(store, files);
    }''')
    return s+INDEX+batch+flag('void_storage_enabled','VOID_OPT_STORAGE_BATCH')

# Conservative streamed BC mip path. Use only entire eligible sets of mips;
# loaded textures, CPU reads, hash validation, tails, XOR and arrays stay CPU.
DETILE=r'''
pub(crate) mod void_detile {
    use std::sync::{Arc, Mutex, OnceLock};
    use windows::core::{Interface, s};
    use windows::Win32::Graphics::Direct3D12::*;
    use larp_formats::texture::{Dimension, Layout, Swizzle};
    const ARENA: u64 = 16*1024*1024;
    const MAX_ARENAS: usize = 2;
    const SHADER: &str = r#"
cbuffer Params : register(b0) {
 uint width,height,pitch,bpe;
 uint bw,bh,blocks,block_bytes;
 uint x0,x1,x2,x3,x4,x5,x6,x7;
 uint y0,y1,y2,y3,y4,y5,y6,y7;
};
ByteAddressBuffer input_bytes : register(t0);
RWByteAddressBuffer output_bytes : register(u0);
[numthreads(64,1,1)]
void main(uint3 id:SV_DispatchThreadID) {
 uint x=id.x,y=id.y;
 if(x>=width || y>=height) return;
 uint src=(((y>>bh)*blocks)+(x>>bw))*block_bytes;
 src|=((x&1)?x0:0)|((x&2)?x1:0)|((x&4)?x2:0)|((x&8)?x3:0)|((x&16)?x4:0)|((x&32)?x5:0)|((x&64)?x6:0)|((x&128)?x7:0);
 src|=((y&1)?y0:0)|((y&2)?y1:0)|((y&4)?y2:0)|((y&8)?y3:0)|((y&16)?y4:0)|((y&32)?y5:0)|((y&64)?y6:0)|((y&128)?y7:0);
 uint dst=y*pitch+x*bpe;
 if(bpe==8) output_bytes.Store2(dst,input_bytes.Load2(src));
 else output_bytes.Store4(dst,input_bytes.Load4(src));
}
"#;
    struct Pass { root: ID3D12RootSignature, pipeline: ID3D12PipelineState }
    static PASS: OnceLock<Option<Pass>> = OnceLock::new();
    fn pass() -> Option<&'static Pass> {
        PASS.get_or_init(|| {
            let make = || -> windows::core::Result<Pass> {
                let device = &crate::host::host().ok_or_else(windows::core::Error::empty)?.device;
                let params = [crate::host::root_param_constants(0,24),
                    crate::host::root_param_descriptor(D3D12_ROOT_PARAMETER_TYPE_SRV,0),
                    crate::host::root_param_descriptor(D3D12_ROOT_PARAMETER_TYPE_UAV,0)];
                let root = crate::host::root_signature_from_params(device,&params)?;
                unsafe {
                    let code=crate::host::compile(SHADER,s!("main"),s!("cs_5_1"))?;
                    let pipeline=device.CreateComputePipelineState(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
                        pRootSignature: std::mem::transmute_copy(&root),
                        CS: D3D12_SHADER_BYTECODE { pShaderBytecode:code.as_ptr().cast(),BytecodeLength:code.len() },
                        ..Default::default()
                    })?;
                    Ok(Pass{root,pipeline})
                }
            };
            match make() {
                Ok(p) => Some(p),
                Err(e) => { tracing::warn!(error=%e,"VOID GPU detile unavailable; CPU fallback"); None }
            }
        }).as_ref()
    }
    struct Arena { buffer: ID3D12Resource }
    struct Slot { arena: Arc<Arena>, used:u64 }
    static POOL: Mutex<Vec<Slot>> = Mutex::new(Vec::new());
    fn reserve(n:u64)->Option<(Arc<Arena>,u64)> {
        let n=n.checked_next_multiple_of(512)?;
        if n==0 || n>ARENA {return None;}
        let mut pool=POOL.lock().unwrap_or_else(|e|e.into_inner());
        for slot in &mut *pool {
            if Arc::strong_count(&slot.arena)==1 {slot.used=0;}
            if slot.used+n<=ARENA {
                let offset=slot.used; slot.used+=n;
                return Some((slot.arena.clone(),offset));
            }
        }
        if pool.len()>=MAX_ARENAS {return None;}
        let buffer=crate::host::host()?.uav_buffer(crate::hostmem::Pool::Streamed,ARENA)?;
        let arena=Arc::new(Arena{buffer});
        pool.push(Slot{arena:arena.clone(),used:n});
        Some((arena,0))
    }
    pub(crate) struct Prepared {
        raw:Arc<crate::host::PooledUpload>, raw_at:u64,
        arena:Arc<Arena>,
        pub(crate) footprint:D3D12_PLACED_SUBRESOURCE_FOOTPRINT,
        pub(crate) sub:u32,
        params:[u32;24],
    }
    impl Prepared {
        pub(crate) fn output(&self)->&ID3D12Resource {&self.arena.buffer}
    }
    // Validate the address model across an entire swizzle block and the
    // final element; reject layouts outside the supported affine block map.
    fn parameters(layout:&Layout,mip:u32,source_len:usize,row_pitch:u32,output_bytes:u64)->Option<[u32;24]> {
        let d=&layout.desc;
        let m=layout.mips.get(mip as usize)?;
        let [bw,bh,_]=layout.block;
        if d.dimension!=Dimension::Tex2d || d.depth!=1 || layout.slices!=1 || layout.thick || d.samples!=1
            || d.block!=4 || !matches!(d.element_bytes,8|16) || d.swizzle==Swizzle::LINEAR || d.swizzle.xor()
            || !layout.addressable() || m.tail.is_some() || !bw.is_power_of_two() || !bh.is_power_of_two()
            || bw>256 || bh>256 || layout.alignment!=u64::from(bw)*u64::from(bh)*u64::from(d.element_bytes)
            || !layout.alignment.is_power_of_two() || m.width==0 || m.height==0 || m.pitch%bw!=0 || m.height>65535 || m.width.div_ceil(64)>65535
            || u64::from(m.width)*u64::from(m.height)*u64::from(d.element_bytes)<65536 {return None;}
        let row=u64::from(m.width)*u64::from(d.element_bytes);
        if row>u64::from(row_pitch) || u64::from(m.height-1)*u64::from(row_pitch)+row>output_bytes {return None;}
        let base=layout.offset(mip,0,0,0).ok()?;
        if base!=m.offset {return None;}
        let mut p=[0u32;24];
        p[..8].copy_from_slice(&[m.width,m.height,row_pitch,d.element_bytes,bw.trailing_zeros(),bh.trailing_zeros(),m.pitch/bw,layout.alignment.try_into().ok()?]);
        for bit in 0..8 {
            let a=1u32<<bit;
            if a<m.width.min(bw) {p[8+bit]=layout.offset(mip,a,0,0).ok()?.checked_sub(base)?.try_into().ok()?;}
            if a<m.height.min(bh) {p[16+bit]=layout.offset(mip,0,a,0).ok()?.checked_sub(base)?.try_into().ok()?;}
        }
        if p[8..].iter().any(|&v| u64::from(v)>=layout.alignment || v%d.element_bytes!=0) {return None;}
        let addr=|x:u32,y:u32|->u64 {
            let mut a=(u64::from(y/bh)*u64::from(p[6])+u64::from(x/bw))*u64::from(p[7]);
            for i in 0..8 {if x&(1<<i)!=0 {a|=u64::from(p[8+i]);} if y&(1<<i)!=0 {a|=u64::from(p[16+i]);}}
            a
        };
        // Check the full local mapping, and multiple outer-block positions.
        for y in 0..m.height.min(bh) {for x in 0..m.width.min(bw) {
            if layout.offset(mip,x,y,0).ok()?.checked_sub(base)?!=addr(x,y) {return None;}
        }}
        for y in [0,bh.min(m.height-1),m.height-1] {for x in [0,bw.min(m.width-1),m.width-1] {
            if layout.offset(mip,x,y,0).ok()?.checked_sub(base)?!=addr(x,y) {return None;}
        }}
        let blocks=((u64::from(m.height-1)/u64::from(bh))*u64::from(p[6])+u64::from(m.width-1)/u64::from(bw)+1)*u64::from(p[7]);
        if blocks>source_len as u64 || blocks>u64::from(u32::MAX) {return None;}
        Some(p)
    }
    pub(crate) fn prepare(layout:&Layout,mip:u32,source:&[u8],mut footprint:D3D12_PLACED_SUBRESOURCE_FOOTPRINT,bytes:u64,sub:u32)->Option<Prepared> {
        if footprint.Footprint.Depth!=1 || source.len()>u32::MAX as usize {return None;}
        let params=parameters(layout,mip,source.len(),footprint.Footprint.RowPitch,bytes)?;
        pass()?;
        let (arena,offset)=reserve(bytes)?;
        let (raw,raw_at,data)=crate::texevents::upload_memory(source.len() as u64)?;
        if raw_at%16!=0 {return None;}
        unsafe {std::ptr::copy_nonoverlapping(source.as_ptr(),data,source.len());}
        footprint.Offset=offset;
        static FIRST:std::sync::Once=std::sync::Once::new();
        FIRST.call_once(||tracing::info!("VOID ports 789: GPU detile prepared streamed BC mip"));
        Some(Prepared{raw,raw_at,arena,footprint,sub,params})
    }
    // Every reservation is non-overlapping and stays pinned through GPU
    // retirement. Dispatch all wave jobs, then execute texture copies in
    // original order. Three state transitions per arena per wave.
    pub(crate) unsafe fn dispatch_wave(list:&ID3D12GraphicsCommandList,jobs:&[&Prepared])->Vec<ID3D12Resource> {
        if jobs.is_empty(){return Vec::new();}
        let mut arenas:Vec<ID3D12Resource>=Vec::new();
        for job in jobs {if !arenas.iter().any(|a|a.as_raw()==job.output().as_raw()){arenas.push(job.output().clone());}}
        let barriers:Vec<_>=arenas.iter().map(|a|crate::host::transition(a,D3D12_RESOURCE_STATE_COMMON,D3D12_RESOURCE_STATE_UNORDERED_ACCESS)).collect();
        let pass=PASS.get().and_then(Option::as_ref).expect("prepared detile pass");
        unsafe {
            list.ResourceBarrier(&barriers);
            list.SetComputeRootSignature(&pass.root); list.SetPipelineState(&pass.pipeline);
            for job in jobs {
                list.SetComputeRoot32BitConstants(0,24,job.params.as_ptr().cast(),0);
                list.SetComputeRootShaderResourceView(1,job.raw.resource().GetGPUVirtualAddress()+job.raw_at);
                list.SetComputeRootUnorderedAccessView(2,job.output().GetGPUVirtualAddress()+job.footprint.Offset);
                list.Dispatch(job.params[0].div_ceil(64),job.params[1],1);
            }
            let barriers:Vec<_>=arenas.iter().map(|a|crate::host::transition(a,D3D12_RESOURCE_STATE_UNORDERED_ACCESS,D3D12_RESOURCE_STATE_COPY_SOURCE)).collect();
            list.ResourceBarrier(&barriers);
        }
        if jobs.len()>1 {
            static FIRST:std::sync::Once=std::sync::Once::new();
            FIRST.call_once(||tracing::info!(jobs=jobs.len(),arenas=arenas.len(),"VOID ports 789: GPU detile wave batched"));
        }
        arenas
    }
    pub(crate) unsafe fn finish_wave(list:&ID3D12GraphicsCommandList,arenas:&[ID3D12Resource]) {
        if !arenas.is_empty(){
            let barriers:Vec<_>=arenas.iter().map(|a|crate::host::transition(a,D3D12_RESOURCE_STATE_COPY_SOURCE,D3D12_RESOURCE_STATE_COMMON)).collect();
            unsafe {list.ResourceBarrier(&barriers);}
        }
    }
}
'''

def patch_mips(s):
    s=swap(s,'''    /// Levels a change keeps, from the texture the handle showed into the''','''    // GPU-prepared private upload scratch; retained through GPU retirement.
    GpuUpload { into: Arc<Hosted>, jobs: Vec<void_detile::Prepared> },
    /// Levels a change keeps, from the texture the handle showed into the''')
    a='''    let Some((buffer, at, data)) = crate::texevents::upload_memory(total) else {
        add(NO_UPLOAD, 1);
        return d;
    };'''
    s=swap(s,a,'''    // Only streamed changes (not loaded textures that retain CPU pointers).
    // All pieces must qualify; otherwise discard reservations and use CPU.
    if void_gpu_detile_enabled() && count == DETILED_BYTES && !cpu && !hashes && layout.slices == 1 {
        let prepared = (|| -> Option<Vec<void_detile::Prepared>> {
            let mut jobs=Vec::with_capacity(parts.len());
            for &(level,slice,sub,f,rows,row_bytes) in &parts {
                let mip=level-shift;
                let m=&layout.mips[mip as usize];
                if rows!=m.height || row_bytes!=u64::from(m.width)*u64::from(layout.desc.element_bytes) {return None;}
                let (start,end)=place(layout,mip,slice);
                let start=usize::try_from(start.checked_sub(offset)?).ok()?;
                let end=usize::try_from(end.checked_sub(offset)?).ok()?;
                let source=bytes.get(start..end)?;
                let n=u64::from(rows)*u64::from(f.Footprint.RowPitch);
                jobs.push(void_detile::prepare(layout,mip,source,f,n,sub)?);
            }
            Some(jobs)
        })();
        if let Some(jobs)=prepared {
            for &(level,slice,_,f,rows,_) in &parts {
                d.done.push((level,slice));
                add(count,u64::from(f.Footprint.RowPitch)*u64::from(rows));
            }
            d.upload=Some(Op::GpuUpload{into:hosted.clone(),jobs});
            return d;
        }
    }
'''+a)
    # The existing VOID Recall audit is appended before this patch in real builds.
    # Raw upstream preflight has no Recall module, so only patch the integrated source.
    if 'recall_audit::observe(&ops)' in s:
        a='                Op::Shows{..}=>{n.shows+=1;t.boundary();},'
        s=swap(s,a,'                Op::GpuUpload{into,jobs}=>{n.upload_ops+=1;n.upload_parts+=jobs.len() as u64;t.boundary();for job in jobs {t.upload(id(into),job.sub);}},\n                Op::Shows{..}=>{n.shows+=1;t.boundary();},')
    return s+flag('void_gpu_detile_enabled','VOID_OPT_GPU_DETILE')+DETILE

def patch_host(s):
    a=s.index('    fn mips_send(');b=s.index('    /// Ahead of submission `number`\'s lists: the uploads of',a)
    h=s[a:b]
    h=swap(h,'                Op::Copy { from, into, .. } => {','''                Op::GpuUpload { into, .. } => {
                    let Some(i)=find(&mut seen,&mut seen_idx,into) else {continue};
                    steps.push(MipsStep::Upload(i)); step_ops.push(op_idx);
                }
                Op::Copy { from, into, .. } => {''')
    h=swap(h,'                    for &step_i in wave_step_indices {','''                    let jobs:Vec<_>=if wave_step_indices.iter().any(|&i|matches!(&ops[step_ops[i]],Op::GpuUpload{..})) {
                        wave_step_indices.iter().flat_map(|&i| match &ops[step_ops[i]] {
                            Op::GpuUpload{jobs,..}=>jobs.as_slice(), _=>&[],
                        }).collect()
                    } else {Vec::new()};
                    let arenas=crate::mips::void_detile::dispatch_wave(&list,&jobs);
                    for &step_i in wave_step_indices {''')
    h=swap(h,'                            (&MipsStep::Copy { from: f, into }, Op::Copy { subresources, .. }) => {','''                            (&MipsStep::Upload(into), Op::GpuUpload { jobs, .. }) => {
                                for job in jobs {
                                    let to=D3D12_TEXTURE_COPY_LOCATION {
                                        pResource:std::mem::transmute_copy(&seen[into].texture),
                                        Type:D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                                        Anonymous:D3D12_TEXTURE_COPY_LOCATION_0{SubresourceIndex:job.sub},
                                    };
                                    let from=D3D12_TEXTURE_COPY_LOCATION {
                                        pResource:std::mem::transmute_copy(job.output()),
                                        Type:D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                                        Anonymous:D3D12_TEXTURE_COPY_LOCATION_0{PlacedFootprint:job.footprint},
                                    };
                                    list.CopyTextureRegion(&to,0,0,0,&from,None);
                                }
                            }
                            (&MipsStep::Copy { from: f, into }, Op::Copy { subresources, .. }) => {''')
    h=swap(h,'''                    }
                });
                barriers.clear();''','''                    }
                    crate::mips::void_detile::finish_wave(&list,&arenas);
                });
                barriers.clear();''')
    h=swap(h,'        drop(ops);','''        let gpu_ops:Vec<_>=ops.into_iter().filter(|op|matches!(op,Op::GpuUpload{..})).collect();
        if !gpu_ops.is_empty(){retire(gpu_ops);}''')
    return s[:a]+h+s[b:]
