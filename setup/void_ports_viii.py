"""Opt-in queue priority policies and batched presentation telemetry. No render work omitted."""
def swap(s,a,b):
    if s.count(a)!=1: raise ValueError('Ports VIII host anchor mismatch: '+a[:120])
    return s.replace(a,b,1)
def patch_host(s):
    for name,typ in [('compute','crate::queues::COMPUTE_TYPE'),('copy_queue','D3D12_COMMAND_LIST_TYPE_COPY')]:
        flag='VOID_VIII_COMPUTE_HIGH' if name=='compute' else 'VOID_VIII_COPY_HIGH'
        original=f'''        let {name}: ID3D12CommandQueue = device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC {{
            Type: {typ},
            ..Default::default()
        }})?;'''
        new=f'''        let void_{name}_high = std::env::var("{flag}").as_deref() == Ok("1");
        let {name}: ID3D12CommandQueue = device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC {{
            Type: {typ},
            Priority: if void_{name}_high {{ D3D12_COMMAND_QUEUE_PRIORITY_HIGH.0 }} else {{ D3D12_COMMAND_QUEUE_PRIORITY_NORMAL.0 }},
            ..Default::default()
        }})?;
        tracing::info!(high=void_{name}_high, "VOID VIII queue priority: {name}");'''
        s=swap(s,original,new)
    # Coalesce waits on the SAME fence only; no command is submitted between
    # them. Preserve the later fence value and all untracked-texture checks.
    s=swap(s,'''        self.order(GRAPHICS, shared, crate::queues::WHY_SHARED);
        if let Some((latest, found)) = untold {
            let waited = self.order(GRAPHICS, latest, crate::queues::WHY_UNTOLD);
            crate::queues::untold_textures(GRAPHICS, found, waited);
        }''','''        static MAX_WAIT: OnceLock<bool> = OnceLock::new();
        if *MAX_WAIT.get_or_init(|| std::env::var("VOID_VIII_MAX_WAIT").as_deref() == Ok("1")) {
            if let Some((latest, found)) = untold {
                let (value, reason) = if latest > shared { (latest, crate::queues::WHY_UNTOLD) }
                                      else { (shared, crate::queues::WHY_SHARED) };
                let waited = self.order(GRAPHICS, value, reason);
                crate::queues::untold_textures(GRAPHICS, found, waited && latest > shared);
            } else {
                self.order(GRAPHICS, shared, crate::queues::WHY_SHARED);
            }
        } else {
            self.order(GRAPHICS, shared, crate::queues::WHY_SHARED);
            if let Some((latest, found)) = untold {
                let waited = self.order(GRAPHICS, latest, crate::queues::WHY_UNTOLD);
                crate::queues::untold_textures(GRAPHICS, found, waited);
            }
        }''')
    # These are existing present-return samples, emitted once per normal
    # statistics window in chronological order, not one log line per frame.
    s=swap(s,'''        let mut times = std::mem::take(&mut self.intervals);
        if times.len() >= 2 {''','''        let mut times = std::mem::take(&mut self.intervals);
        if times.len() >= 2 {
            if std::env::var("VOID_VIII_FRAME_US").as_deref() == Ok("1") {
                tracing::info!("VOID_FRAME_US {:?}", times);
            }''')
    return s
