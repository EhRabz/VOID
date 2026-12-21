//! VOID's experimental local integer live-range reduction. No resource
//! access, lane operation, floating-point computation or control-flow change.
use super::*;
use std::sync::atomic::Ordering::Relaxed;

impl Module {
    // Restrict rematerialization to unflagged i32 integer operations with one
    // literal and one existing SSA input. No loads, handles, flags or shifts.
    fn pressure72_input(&self, id: u32) -> Option<u32> {
        let inst = &self.insts[id as usize];
        if self.int_bits(inst.ty) != Some(32) { return None; }
        let Op::Bin(op, a, b, 0) = inst.op else { return None };
        if !matches!(op, Bin::And | Bin::Or | Bin::Xor | Bin::Add | Bin::Sub) { return None; }
        let (input, literal) = match (a,b) {
            (V::Inst(i), V::Const(_)) => (i,b),
            (V::Const(_), V::Inst(i)) => (i,a),
            _ => return None,
        };
        if self.int_bits(self.insts[input as usize].ty) != Some(32)
            || self.int_k(literal).is_none() { return None; }
        Some(input)
    }

    /// Basic-block-local liveness estimate. Move single-use integer results
    /// to their use and, for two separated uses, recreate the cheap expression
    /// at the second site. Only act if the original source is already live
    /// all the way to the final use; do not extend the source live range.
    pub(super) fn pressure72(&mut self) -> (u64,u64,u64) {
        let n = self.insts.len();
        let mut global = vec![0usize; n];
        let mut count = |v| if let V::Inst(i) = v { global[i as usize] += 1; };
        for block in &self.blocks {
            for &i in block.phis.iter().chain(&block.body) {
                for_each_operand(&self.insts[i as usize].op, &mut count);
            }
            if let Some(Term::CondBr(v,_,_)) = block.term { count(v); }
        }
        for md in &self.mds {
            if let MdDef::Value(_,v) = md { count(*v); }
        }
        let cheap: Vec<_> = (0..n).map(|i| self.pressure72_input(i as u32)).collect();
        let (mut moved,mut recreated,mut blocks) = (0u64,0u64,0u64);
        for b in 0..self.blocks.len() {
            let body = &self.blocks[b].body;
            if body.len() < 40 { continue; }
            let mut local: HashMap<u32, Vec<usize>> = HashMap::new();
            for (pos,&i) in body.iter().enumerate() {
                for_each_operand(&self.insts[i as usize].op, |v| {
                    if let V::Inst(op) = v { local.entry(op).or_default().push(pos); }
                });
            }
            // Estimate simultaneous locally defined i32 values. This is an
            // IR pressure proxy, not a claim about physical GPU registers.
            let mut delta = vec![0i32; body.len()+1];
            for (pos,&id) in body.iter().enumerate() {
                if self.int_bits(self.insts[id as usize].ty) != Some(32) { continue; }
                if let Some(u) = local.get(&id) {
                    if let Some(&last) = u.last() {
                        if last > pos {
                            delta[pos] += 1;
                            delta[last+1] -= 1;
                        }
                    }
                }
            }
            let mut live = 0;
            let mut peak = 0;
            for d in delta { live += d; peak = peak.max(live); }
            if peak < 24 { continue; }

            let mut insert = vec![Vec::<u32>::new(); body.len()];
            let mut remove = vec![false; body.len()];
            let mut duplicate = Vec::<(usize,u32,u32)>::new();
            let mut budget = 32;
            for (pos,&id) in body.iter().enumerate() {
                if budget == 0 { break; }
                let Some(src) = cheap[id as usize] else { continue };
                let Some(u) = local.get(&id) else { continue };
                // All uses must be body instructions in this same block.
                // Exclude phi edges, terminators, metadata and other blocks.
                if u.len() != global[id as usize] || u.is_empty() || u.len() > 2 { continue; }
                let first = u[0];
                let last = *u.last().unwrap();
                if first < pos+12 || (u.len()==2 && last < first+16) { continue; }
                // Insertion anchors must not themselves be moved. The
                // original input must also stay live for an independent use.
                if u.iter().any(|&p| cheap[body[p] as usize].is_some()) { continue; }
                if !local.get(&src).and_then(|v| v.last()).is_some_and(|&p| p >= last) { continue; }
                remove[pos] = true;
                insert[first].push(id);
                moved += 1;
                if u.len()==2 { duplicate.push((last,id,body[last])); }
                budget -= 1;
            }
            if !remove.iter().any(|v| *v) { continue; }
            let old = std::mem::take(&mut self.blocks[b].body);
            for (pos,id,user) in duplicate {
                let new = self.insts.len() as u32;
                let copy = self.insts[id as usize].clone();
                self.insts.push(copy);
                map_operands(&mut self.insts[user as usize].op, |v| if v == V::Inst(id) { V::Inst(new) } else { v });
                insert[pos].push(new);
                recreated += 1;
            }
            let mut next = Vec::with_capacity(old.len());
            for (pos,id) in old.into_iter().enumerate() {
                next.append(&mut insert[pos]);
                if !remove[pos] { next.push(id); }
            }
            self.blocks[b].body = next;
            blocks += 1;
        }
        (moved,recreated,blocks)
    }
    pub(super) fn run_pressure72(&mut self) {
        let (m,r,b) = self.pressure72();
        crate::VOID72_MOVED.fetch_add(m,Relaxed);
        crate::VOID72_REMAT.fetch_add(r,Relaxed);
        crate::VOID72_BLOCKS.fetch_add(b,Relaxed);
    }
}
