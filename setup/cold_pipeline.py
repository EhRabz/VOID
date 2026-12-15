# Verified exact-anchor patch against pinned upstream make.rs.

def patch_pipeline(source):
    changes = [
  [
    "fn listed() {",
    "fn progressive() -> bool {\n    static ON: OnceLock<bool> = OnceLock::new();\n    *ON.get_or_init(|| !preload_asked(std::env::var(\"LARP_PRELOAD\").ok().as_deref())\n        && std::env::var(\"VOID_PIPELINE_STARTUP\").as_deref() != Ok(\"full\"))\n}\nstatic VOID_DEFERRED: AtomicU64 = AtomicU64::new(0);\nstatic VOID_RATE_X10: AtomicU64 = AtomicU64::new(0);\nstatic VOID_MEMORY_CAP: AtomicUsize = AtomicUsize::new(0);\nstatic VOID_ACTIVE_CAP: AtomicUsize = AtomicUsize::new(0);\nstatic VOID_PHYS_MB: AtomicU64 = AtomicU64::new(0);\nstatic VOID_COMMIT_MB: AtomicU64 = AtomicU64::new(0);\n\nfn listed() {"
  ],
  [
    "        tracing::info!(\"pipelines: demand-only mode active (LARP_PIPELINE_DEMAND_ONLY=1)\");\n        return;\n    }\n    HOLD.store(true, Ordering::Relaxed);",
    "        tracing::info!(\"pipelines: demand-only mode active (LARP_PIPELINE_DEMAND_ONLY=1)\");\n        progress();\n        return;\n    }\n    if progressive() {\n        LISTED_QUEUED.store(true, Ordering::Relaxed);\n        tracing::info!(\"VOID startup: demand-first; bounded background queue, no complete history replay or menu hold\");\n        progress();\n        return;\n    }\n    HOLD.store(true, Ordering::Relaxed);"
  ],
  [
    "    if !waits_for_phases() {\n        return;\n    }\n    let began = Instant::now();",
    "    if progressive() || demand_only() {\n        tracing::info!(remaining = waiting(), \"VOID startup: phase proceeds; required draws and dispatches still wait for their pipeline\");\n        return;\n    }\n    if !waits_for_phases() {\n        return;\n    }\n    let began = Instant::now();"
  ],
  [
    "fn queue(p: &Arc<Pending>) {\n    // One made",
    "fn queue(p: &Arc<Pending>) {\n    if demand_only() { return; }\n    // One made"
  ],
  [
    "    let mut queue = QUEUE.lock().unwrap_or_else(|e| e.into_inner());\n    if let Some(new) = queue.push(p, priority) {",
    "    let mut queue = QUEUE.lock().unwrap_or_else(|e| e.into_inner());\n    if priority == QUEUED && progressive()\n        && p.queue_state.load(Ordering::Relaxed) == NOT_QUEUED\n        && !void_speculative_allowed(WAITING.load(Ordering::Relaxed), p.computes())\n    {\n        VOID_DEFERRED.fetch_add(1, Ordering::Relaxed);\n        return;\n    }\n    if let Some(new) = queue.push(p, priority) {"
  ],
  [
    "        AVAILABLE.notify_one();\n    }\n}\n\nfn next(worker: usize) -> Arc<Pending> {\n    let mut queue = QUEUE.lock().unwrap_or_else(|e| e.into_inner());\n    loop {\n        if let Some(p) = queue.pop(worker) {\n            return p;\n        }\n        queue = AVAILABLE.wait(queue).unwrap_or_else(|e| e.into_inner());\n    }\n}",
    "        if priority == REQUESTED { AVAILABLE.notify_all(); }\n        else { AVAILABLE.notify_one(); }\n    }\n}\n\nfn void_speculative_allowed(waiting: u64, compute: bool) -> bool {\n    waiting < if compute { 1024 } else { 256 }\n}\n\nfn next(worker: usize, steady: usize, maximum: usize) -> Arc<Pending> {\n    let mut queue = QUEUE.lock().unwrap_or_else(|e| e.into_inner());\n    queue.done(worker);\n    loop {\n        let cap = void_memory_cap(maximum);\n        let urgent = queue.requested.iter().any(|p| p.queue_state.load(Ordering::Relaxed) == REQUESTED);\n        let bulk = holding_input() || AT_PHASES.load(Ordering::Relaxed);\n        let gameplay = !bulk && crate::queue::presented() >= 120;\n        let background = if gameplay && !urgent {\n            in_play_worker_cap(steady).min(cap)\n        } else if bulk || urgent || progressive() { cap } else { steady.min(cap) };\n        VOID_ACTIVE_CAP.store(background, Ordering::Relaxed);\n        if worker < background {\n            if let Some(p) = queue.pop(worker) { return p; }\n        }\n        // Keep workers parked, not permanently retired. An urgent request or\n        // recovering memory can reactivate them without restarting the game.\n        queue = AVAILABLE.wait_timeout(queue, Duration::from_millis(250))\n            .unwrap_or_else(|e| e.into_inner()).0;\n    }\n}"
  ],
  [
    "        match budgeted_wait(\n            p.lasting() || cull,",
    "        if progressive() && waits_for_all() && (p.base.is_none() || p.lasting() || cull) {\n            // Required first uses must not be dropped just to shorten startup.\n            wait_for(p, frame);\n        } else {\n        match budgeted_wait(\n            p.lasting() || cull,"
  ],
  [
    "                    }\n                }\n            }\n        }\n    }\n    p.made.get()?.as_ref()",
    "                    }\n                }\n            }\n        }\n        }\n    }\n    p.made.get()?.as_ref()"
  ],
  [
    "    let default = default_workers_for(logical, ram_gib);\n    let env_val",
    "    let default = void_default_workers(logical, ram_gib);\n    let env_val"
  ],
  [
    "        None => (default, hold_workers_for(logical, ram_gib)),",
    "        None => (default, default),"
  ],
  [
    "fn bulk_building() -> bool {\n    holding_input() || AT_PHASES.load(Ordering::Relaxed)\n}\n\n/// Starts the workers ([`worker_count`]) on first use.\n/// Issue #129 / #239 / PR #209: during bulk first-time pipeline compilation,\n/// pause extra workers (`worker >= 2`) BEFORE popping queued work whenever\n/// Windows virtual commit headroom drops below 4 GiB OR available physical RAM\n/// drops below 2 GiB until commit recovers above 6 GiB and physical RAM\n/// recovers above 3 GiB (or bulk compilation ends), preventing OOM and\n/// pagefile thrashing without deadlocking popped jobs.\nfn wait_for_commit_headroom(worker: usize) {\n    const PHYS_LOW_BYTES: u64 = 2 << 30;\n    const PHYS_RESUME_BYTES: u64 = 3 << 30;\n    const SAMPLE_STRIDE: u64 = 8;\n    static CHECKS: AtomicU64 = AtomicU64::new(0);\n    static THROTTLED: AtomicBool = AtomicBool::new(false);\n    static WARNED: AtomicBool = AtomicBool::new(false);\n\n    if worker < 2 || !bulk_building() {\n        return;\n    }\n    let already = THROTTLED.load(Ordering::Relaxed);\n    if !already && !CHECKS.fetch_add(1, Ordering::Relaxed).is_multiple_of(SAMPLE_STRIDE) {\n        return;\n    }\n    let mut commit = SystemCommit::sample().map(|c| c.headroom()).unwrap_or(u64::MAX);\n    let mut phys = avail_phys_bytes().unwrap_or(u64::MAX);\n    if !already && commit >= DRAWN_LOW_COMMIT_HEADROOM_BYTES && phys >= PHYS_LOW_BYTES {\n        return;\n    }\n    THROTTLED.store(true, Ordering::Relaxed);\n    if !WARNED.swap(true, Ordering::Relaxed) {\n        tracing::warn!(\n            avail_commit_mb = commit >> 20,\n            avail_phys_mb = phys >> 20,\n            \"host pipeline workers: low Windows memory headroom; throttling bulk compile to 2 workers until memory drains\"\n        );\n    }\n    while (commit < DRAWN_RESUME_COMMIT_HEADROOM_BYTES || phys < PHYS_RESUME_BYTES) && bulk_building() {\n        std::thread::sleep(Duration::from_millis(100));\n        commit = SystemCommit::sample().map(|c| c.headroom()).unwrap_or(u64::MAX);\n        phys = avail_phys_bytes().unwrap_or(u64::MAX);\n    }\n    THROTTLED.store(false, Ordering::Relaxed);\n}\n\n",
    "fn void_default_workers(logical: usize, ram: Option<u64>) -> usize {\n    let cpu = default_workers_for(logical, ram);\n    let memory = match ram {\n        Some(n) if n < 12 => 3,\n        Some(n) if n < 24 => 6,\n        Some(n) if n < 48 => 12,\n        Some(n) if n < 64 => 18,\n        Some(_) => 24,\n        None => 6,\n    };\n    cpu.min(memory).max(1)\n}\n\n// Conservative starting policy. Tune with cold-cache benchmarks.\nfn void_target_cap(physical_mib: u64, commit_mib: u64, max: usize) -> usize {\n    let phys = match physical_mib {\n        0..=767 => 1, 768..=1535 => 2, 1536..=2559 => 4,\n        2560..=4095 => 6, 4096..=6143 => 8, 6144..=8191 => 12, _ => max,\n    };\n    let commit = match commit_mib {\n        0..=2047 => 1, 2048..=4095 => 2, 4096..=6143 => 4,\n        6144..=8191 => 6, 8192..=12287 => 8, _ => max,\n    };\n    phys.min(commit).min(max).max(1)\n}\n\nfn void_memory_cap(max: usize) -> usize {\n    struct Governor { last: Instant, raised: Instant, cap: usize }\n    static GOV: OnceLock<Mutex<Governor>> = OnceLock::new();\n    let lock = GOV.get_or_init(|| Mutex::new(Governor {\n        last: Instant::now() - Duration::from_secs(1),\n        raised: Instant::now() - Duration::from_secs(1),\n        cap: max,\n    }));\n    let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());\n    let now = Instant::now();\n    if now.duration_since(g.last) >= Duration::from_millis(250) {\n        g.last = now;\n        let phys = avail_phys_bytes().map(|v| v >> 20).unwrap_or(2048);\n        let commit = SystemCommit::sample().map(|v| v.headroom() >> 20).unwrap_or(4096);\n        let target = void_target_cap(phys, commit, max);\n        VOID_PHYS_MB.store(phys, Ordering::Relaxed);\n        VOID_COMMIT_MB.store(commit, Ordering::Relaxed);\n        let prev = g.cap;\n        if target < g.cap {\n            g.cap = target;\n            g.raised = now;\n        } else if target > g.cap && now.duration_since(g.raised) >= Duration::from_secs(1) {\n            g.cap += 1;\n            g.raised = now;\n        }\n        VOID_MEMORY_CAP.store(g.cap, Ordering::Relaxed);\n        if prev != g.cap {\n            tracing::info!(old = prev, limit = g.cap, target, physical_mib = phys,\n                commit_mib = commit, \"VOID adaptive pipeline worker limit\");\n        }\n    }\n    g.cap.min(max).max(1)\n}\n\npub(crate) fn void_progress_stats() -> (u64, u64, usize, usize, u64, u64, u64) {\n    (BUSY.load(Ordering::Relaxed), VOID_RATE_X10.load(Ordering::Relaxed),\n     VOID_ACTIVE_CAP.load(Ordering::Relaxed), VOID_MEMORY_CAP.load(Ordering::Relaxed),\n     VOID_PHYS_MB.load(Ordering::Relaxed), VOID_COMMIT_MB.load(Ordering::Relaxed),\n     VOID_DEFERRED.load(Ordering::Relaxed))\n}\n\n"
  ],
  [
    "                        if leaves(i, steady, holding_input()) {\n                            QUEUE.lock().unwrap_or_else(|e| e.into_inner()).done(i);\n                            WORKERS.fetch_sub(1, Ordering::Relaxed);\n                            return;\n                        }\n                        if bulk_building() {\n                            wait_for_commit_headroom(i);\n                        }\n                        let asked = Instant::now();\n                        let p = next(i);",
    "                        let asked = Instant::now();\n                        let p = next(i, steady, while_held);"
  ],
  [
    "let want = raised_now(holding_input(), raise_in_hold()) || AT_PHASES.load(Ordering::Relaxed);",
    "let want = raised_now(holding_input(), raise_in_hold()) || AT_PHASES.load(Ordering::Relaxed)\n                            || p.asked.load(Ordering::Relaxed) != u64::MAX;"
  ],
  [
    "        let mut shown: Option<(u64, u64, bool)> = None;",
    "        let mut shown: Option<(u64, u64, bool, u64, usize)> = None;\n        let mut rate_since = Instant::now();\n        let mut rate_from = FINISHED.load(Ordering::Relaxed);"
  ],
  [
    "            let waiting = WAITING.load(Ordering::Relaxed);\n            let made = FINISHED.load(Ordering::Relaxed).saturating_sub(batch_from);",
    "            let waiting = WAITING.load(Ordering::Relaxed);\n            let finished_now = FINISHED.load(Ordering::Relaxed);\n            let elapsed = rate_since.elapsed();\n            if elapsed >= Duration::from_secs(1) {\n                let rate = (finished_now.saturating_sub(rate_from) as f64 * 10.0 / elapsed.as_secs_f64()) as u64;\n                VOID_RATE_X10.store(rate, Ordering::Relaxed);\n                rate_since = Instant::now();\n                rate_from = finished_now;\n            }\n            let made = finished_now.saturating_sub(batch_from);"
  ],
  [
    "            if (hold || of >= SHOWN_FROM) && shown != Some((made, of, loading_cache)) {\n                shown = Some((made, of, loading_cache));",
    "            let rate = VOID_RATE_X10.load(Ordering::Relaxed);\n            let cap = VOID_ACTIVE_CAP.load(Ordering::Relaxed);\n            if (hold || of >= SHOWN_FROM) && shown != Some((made, of, loading_cache, rate, cap)) {\n                shown = Some((made, of, loading_cache, rate, cap));"
  ],
  [
    "    let title = larp_core::i18n::text(key);\n    let count = format!(\"{made} / {of}\");",
    "    let title = if progressive() && !holding_input() { \"Background pipelines\" } else { larp_core::i18n::text(key) };\n    let count = format!(\"{made} / {of}\");"
  ],
  [
    "            Row { band: Band::Meter { parts: vec![(filled, [120, 170, 255])], mark: None, thick: 4 }, spans: Vec::new() },",
    "            Row { band: Band::Plain, spans: vec![\n                Span { column: 0, text: format!(\"{:.1}/s  Workers {}/{}\", VOID_RATE_X10.load(Ordering::Relaxed) as f64 / 10.0, BUSY.load(Ordering::Relaxed), VOID_ACTIVE_CAP.load(Ordering::Relaxed)), tone: Tone::Text },\n            ] },\n            Row { band: Band::Meter { parts: vec![(filled, [120, 170, 255])], mark: None, thick: 4 }, spans: Vec::new() },"
  ]
]
    for old, new in changes:
        if source.count(old) != 1:
            raise RuntimeError('Unexpected pipeline anchor: ' + old[:120])
        source = source.replace(old, new, 1)
    return source + "\n#[cfg(test)]\nmod void_cold_start_tests {\n    use super::*;\n    #[test]\n    fn graduated_memory_caps() {\n        assert_eq!(void_target_cap(700, 24000, 18), 1);\n        assert_eq!(void_target_cap(1200, 24000, 18), 2);\n        assert_eq!(void_target_cap(2042, 28454, 18), 4);\n        assert_eq!(void_target_cap(3500, 24000, 18), 6);\n        assert_eq!(void_target_cap(5000, 24000, 18), 8);\n        assert_eq!(void_target_cap(9000, 3000, 18), 2);\n        assert_eq!(void_target_cap(9000, 24000, 18), 18);\n        assert_eq!(void_target_cap(9000, 24000, 3), 3);\n        assert_eq!(void_default_workers(24, Some(15)), 6);\n        assert_eq!(void_default_workers(24, Some(31)), 12);\n    }\n    #[test]\n    fn speculative_limits() {\n        assert!(void_speculative_allowed(255, false));\n        assert!(!void_speculative_allowed(256, false));\n        assert!(void_speculative_allowed(1023, true));\n        assert!(!void_speculative_allowed(1024, true));\n    }\n}\n"
