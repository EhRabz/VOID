"""Pinned-source, opt-in Ports VII. No change to resource bytes or rendering settings."""
def swap(s,a,b):
    if s.count(a)!=1: raise ValueError('Ports VII anchor mismatch: '+a[:150])
    return s.replace(a,b,1)

def patch_host(s):
    # Preserve the overlay decision and every copy/capture. Skip only the
    # transition through COPY_DEST when no copy will consume that state.
    s=swap(s,'''            if state != D3D12_RESOURCE_STATE_COPY_DEST {
                to(&mut state, D3D12_RESOURCE_STATE_COPY_DEST);
            }
            // The layer's panel over the frame, if one shows.
            let overlay =
                if crate::overlay::shown() { crate::overlay::record(self, list, &back, format, width, height) } else { None };''','''            let void_direct = void_vii_present();
            let void_panel = if void_direct { crate::overlay::shown() } else { false };
            if state != D3D12_RESOURCE_STATE_COPY_DEST && (!void_direct || void_panel) {
                to(&mut state, D3D12_RESOURCE_STATE_COPY_DEST);
            }
            // The layer's panel over the frame, if one shows.
            let overlay = if if void_direct { void_panel } else { crate::overlay::shown() } {
                crate::overlay::record(self, list, &back, format, width, height)
            } else { None };''')
    s=swap(s,'            list.ResourceBarrier(&[transition(&back, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_PRESENT)]);','''            if void_direct && state != D3D12_RESOURCE_STATE_COPY_DEST {
                static ONCE: std::sync::Once = std::sync::Once::new();
                ONCE.call_once(|| tracing::info!("VOID VII: direct back-buffer transition used"));
            }
            list.ResourceBarrier(&[transition(&back, state, D3D12_RESOURCE_STATE_PRESENT)]);''')
    # Only coalesce consecutive source and destination ranges from the same
    # live shadow. Preserve piece vector and every CPU merge/guard/fence.
    s=swap(s,'''                for (shadow, lo, hi, at) in &pieces {
                    list.CopyBufferRegion(&buffer, *at, &shadow.buffer, *lo as u64, (*hi - *lo) as u64);
                }''','''                if void_vii_relay() {
                    let mut i = 0;
                    while i < pieces.len() {
                        let (shadow, lo, hi, at) = &pieces[i];
                        let mut end = *hi;
                        let mut j = i + 1;
                        while j < pieces.len() {
                            let (next, from, to, dst) = &pieces[j];
                            if !std::sync::Arc::ptr_eq(shadow, next) || *from != end
                                || at.checked_add((end - *lo) as u64) != Some(*dst) { break; }
                            end = *to;
                            j += 1;
                        }
                        if j > i + 1 {
                            static ONCE: std::sync::Once = std::sync::Once::new();
                            ONCE.call_once(|| tracing::info!("VOID VII: contiguous relay copy-back merged"));
                        }
                        list.CopyBufferRegion(&buffer, *at, &shadow.buffer, *lo as u64, (end - *lo) as u64);
                        i = j;
                    }
                } else {
                    for (shadow, lo, hi, at) in &pieces {
                        list.CopyBufferRegion(&buffer, *at, &shadow.buffer, *lo as u64, (*hi - *lo) as u64);
                    }
                }''')
    s=swap(s,'''                    for &(i, lo, hi, at) in &pieces {
                        list.CopyBufferRegion(fetched, at, &plan.ranges[i].shadow.buffer, lo as u64, (hi - lo) as u64);
                    }''','''                    if void_vii_sync() {
                        let mut p = 0;
                        while p < pieces.len() {
                            let (i, lo, hi, at) = pieces[p];
                            let shadow = &plan.ranges[i].shadow;
                            let mut end = hi;
                            let mut j = p + 1;
                            while j < pieces.len() {
                                let (next, from, to, dst) = pieces[j];
                                if !std::sync::Arc::ptr_eq(shadow, &plan.ranges[next].shadow) || from != end
                                    || at.checked_add((end - lo) as u64) != Some(dst) { break; }
                                end = to;
                                j += 1;
                            }
                            if j > p + 1 {
                                static ONCE: std::sync::Once = std::sync::Once::new();
                                ONCE.call_once(|| tracing::info!("VOID VII: contiguous synchronous copy-back merged"));
                            }
                            list.CopyBufferRegion(fetched, at, &shadow.buffer, lo as u64, (end - lo) as u64);
                            p = j;
                        }
                    } else {
                        for &(i, lo, hi, at) in &pieces {
                            list.CopyBufferRegion(fetched, at, &plan.ranges[i].shadow.buffer, lo as u64, (hi - lo) as u64);
                        }
                    }''')
    for name,env in [('present','VOID_OPT_PRESENT_DIRECT'),('relay','VOID_OPT_RELAY_COPY'),('sync','VOID_OPT_SYNC_COPY')]:
        s+=f'''\n#[inline]\nfn void_vii_{name}() -> bool {{\n    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();\n    *ON.get_or_init(|| std::env::var("{env}").as_deref() == Ok("1"))\n}}\n'''
    return s
