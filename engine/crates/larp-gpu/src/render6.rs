//! A graph is scoped to one mips_send. Nodes have a single output and
//! optionally a source. Dependency levels use physical texture identities.
//! No resource can cross the original submission fence.
use std::sync::{
    OnceLock,
    atomic::{AtomicU64, Ordering::Relaxed},
};
pub(crate) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("VOID_RENDERER").as_deref() == Ok("v6"))
}
pub(crate) static FUSED: AtomicU64 = AtomicU64::new(0);
pub(crate) static FAILED: AtomicU64 = AtomicU64::new(0);
static NODES: AtomicU64 = AtomicU64::new(0);
static DEAD: AtomicU64 = AtomicU64::new(0);
static MOVED: AtomicU64 = AtomicU64::new(0);
pub(crate) struct Node {
    pub src: Option<usize>,
    pub dst: usize,
    // Exact subresource reads. Only whole, proven writes may kill a prior write.
    pub reads: Vec<u32>,
    pub writes: Vec<u32>,
}
pub(crate) fn schedule(nodes: &[Node], resources: usize) -> Vec<usize> {
    use std::collections::HashSet;
    let mut killed = HashSet::new();
    let mut live = vec![true; nodes.len()];
    for (i, n) in nodes.iter().enumerate().rev() {
        if !n.writes.is_empty() && n.writes.iter().all(|s| killed.contains(&(n.dst, *s))) {
            live[i] = false;
            continue;
        }
        for &s in &n.writes {
            killed.insert((n.dst, s));
        }
        if let Some(src) = n.src {
            for &s in &n.reads {
                killed.remove(&(src, s));
            }
        }
    }
    // Latest writer and highest outstanding reader level, plus one.
    let mut writer = vec![0; resources];
    let mut reader = vec![0; resources];
    let mut levels = Vec::<Vec<usize>>::new();
    for (i, n) in nodes.iter().enumerate() {
        if !live[i] {
            continue;
        }
        let mut level = writer[n.dst].max(reader[n.dst]);
        if let Some(src) = n.src {
            level = level.max(writer[src]);
            reader[src] = reader[src].max(level + 1);
        }
        writer[n.dst] = level + 1;
        if level == levels.len() {
            levels.push(Vec::new());
        }
        levels[level].push(i);
    }
    let order: Vec<_> = levels.into_iter().flatten().collect();
    NODES.fetch_add(nodes.len() as u64, Relaxed);
    DEAD.fetch_add((nodes.len() - order.len()) as u64, Relaxed);
    MOVED.fetch_add(
        order.windows(2).filter(|w| w[0] > w[1]).count() as u64,
        Relaxed,
    );
    order
}
#[cfg(not(test))]
pub(crate) fn report() {
    if enabled() {
        tracing::info!(
            "VOID6_GRAPH nodes={} removed={} reordered={} fused={} failed={}",
            NODES.load(Relaxed),
            DEAD.load(Relaxed),
            MOVED.load(Relaxed),
            FUSED.load(Relaxed),
            FAILED.load(Relaxed)
        );
    }
}
#[cfg(test)]
pub(crate) fn report() {}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn equivalence() {
        let mut seed = 23u32;
        let mut next = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            seed as usize
        };
        for len in 1..100 {
            for _ in 0..100 {
                let nodes: Vec<_> = (0..len)
                    .map(|_| {
                        let dst = (next() >> 16) % 5;
                        let src = Some((next() >> 16) % 5).filter(|s| *s != dst);
                        Node {
                            src,
                            dst,
                            reads: vec![((next() >> 16) % 3) as u32],
                            writes: vec![((next() >> 16) % 3) as u32],
                        }
                    })
                    .collect();
                let run = |order: Vec<usize>| {
                    let mut state = [[0; 3]; 5];
                    for i in order {
                        let n = &nodes[i];
                        let v = n.src.map_or(i + 1, |s| state[s][n.reads[0] as usize]);
                        state[n.dst][n.writes[0] as usize] = v;
                    }
                    state
                };
                assert_eq!(run((0..len).collect()), run(schedule(&nodes, 5)));
            }
        }
    }
}
