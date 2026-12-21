//! VOID 5 experimental late SSA backend.
//! This backend runs after the console-semantics lowering and existing optimizer.
//! It never changes floating point instructions, wave instructions, memory operations,
//! branches, barriers, or shader IO. No speculative loads, no fast-math.
//! A global integer fact graph supplies exact mask simplification, followed by a
//! dependency-DAG scheduler that minimizes live values within each basic block.
use super::{Bin, Cast, Op, Term, TypeDef, V, Module, for_each_operand};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
struct Bits { zero: u64, one: u64 }
impl Bits {
    fn known(value: u64, mask: u64) -> Self { Self { zero: !value & mask, one: value & mask } }
    fn meet(self, other: Self) -> Self { Self { zero: self.zero & other.zero, one: self.one & other.one } }
    fn and(self, other: Self) -> Self { Self { zero: self.zero | other.zero, one: self.one & other.one } }
    fn or(self, other: Self) -> Self { Self { zero: self.zero & other.zero, one: self.one | other.one } }
    fn xor(self, other: Self) -> Self { Self { zero: (self.zero & other.zero) | (self.one & other.one), one: (self.zero & other.one) | (self.one & other.zero) } }
    fn restrict(self, mask: u64) -> Self { Self { zero: self.zero & mask, one: self.one & mask } }
}
fn mask(width: u32) -> u64 { if width >= 64 { u64::MAX } else { (1u64 << width) - 1 } }

impl Module {
    fn v5_width(&self, v: V) -> Option<u32> {
        if matches!(v, V::Global(_) | V::Func(_)) { return None; }
        match self.types[self.type_of(v).0 as usize] { TypeDef::Int(n @ 1..=64) => Some(n), _ => None }
    }
    fn v5_fact(&self, facts: &[Bits], v: V) -> Bits {
        match v { V::Inst(i) => facts[i as usize], _ => self.int_k(v).map(|(w, x)| Bits::known(x, mask(w))).unwrap_or_default() }
    }
    // Monotone known-bit dataflow. Starting at unknown is deliberately
    // conservative for loops: no inductive or range assumptions are made.
    fn v5_transfer(&self, id: u32, facts: &[Bits]) -> Bits {
        let Some(w) = self.v5_width(V::Inst(id)) else { return Bits::default() };
        let m = mask(w);
        let get = |v| self.v5_fact(facts, v);
        let f = match &self.insts[id as usize].op {
            Op::Bin(Bin::And, a, b, 0) => get(*a).and(get(*b)),
            Op::Bin(Bin::Or, a, b, 0) => get(*a).or(get(*b)),
            Op::Bin(Bin::Xor, a, b, 0) => get(*a).xor(get(*b)),
            Op::Bin(op @ (Bin::Shl | Bin::LShr), a, b, 0) => {
                let Some((_, shift)) = self.int_k(*b) else { return Bits::default() };
                if shift >= u64::from(w) { return Bits::default(); }
                let a = get(*a); let n = shift as u32;
                if *op == Bin::Shl { Bits { zero: (a.zero << n) | mask(n), one: a.one << n } }
                else { Bits { zero: (a.zero >> n) | (m & !mask(w - n)), one: a.one >> n } }
            }
            Op::Cast(Cast::Trunc, v) => get(*v),
            Op::Cast(Cast::ZExt, v) => {
                let Some(src) = self.v5_width(*v) else { return Bits::default() };
                let a = get(*v); Bits { zero: a.zero | (m & !mask(src)), one: a.one }
            }
            Op::Select(_, a, b) => get(*a).meet(get(*b)),
            Op::Phi(xs) => xs.iter().map(|&(v, _)| get(v)).reduce(Bits::meet).unwrap_or_default(),
            _ => Bits::default(),
        };
        f.restrict(m)
    }
    fn v5_bits(&mut self) -> usize {
        let n = self.insts.len();
        let mut facts = vec![Bits::default(); n];
        // Bounded iterative analysis is sound even if not at convergence:
        // each fact starts unknown, and can only gain proven bits.
        let ids: Vec<u32> = self.blocks.iter().flat_map(|b| b.phis.iter().chain(&b.body)).copied().collect();
        for _ in 0..16 {
            let mut changed = false;
            for &id in &ids {
                let f = self.v5_transfer(id, &facts);
                if f != facts[id as usize] { facts[id as usize] = f; changed = true; }
            }
            if !changed { break; }
        }
        // Only simplify an explicit integer mask against proven bits of its
        // input. No replacing arbitrary unknown/poison values with constants.
        let mut count = 0;
        for id in ids {
            let Op::Bin(op @ (Bin::And | Bin::Or), a, b, 0) = self.insts[id as usize].op else { continue };
            let (v, k) = if self.int_k(b).is_some() { (a, b) } else if self.int_k(a).is_some() { (b, a) } else { continue };
            let Some((w, old)) = self.int_k(k) else { continue };
            if w == 0 || w > 64 { continue; }
            let fact = self.v5_fact(&facts, v);
            // Bits already zero need not be cleared; bits already one need not be set.
            let new = (if op == Bin::And { old | fact.zero } else { old & !fact.one }) & mask(w);
            if new == old { continue; }
            let ty = self.insts[id as usize].ty;
            let c = self.int_const(ty, new as i64);
            self.insts[id as usize].op = Op::Bin(op, v, c, 0);
            count += 1;
        }
        count
    }
    // Only flag-free integer ALU. Every load/store, call, phi, float, wave,
    // conversion and derivative is an ordered anchor. In particular a wave
    // active mask may not be moved or speculated.
    fn v5_movable(&self, id: u32) -> bool {
        self.v5_width(V::Inst(id)).is_some() && matches!(self.insts[id as usize].op,
            Op::Bin(Bin::Add | Bin::Sub | Bin::Mul | Bin::And | Bin::Or | Bin::Xor, _, _, 0))
    }
    fn v5_schedule(&mut self) -> (usize, usize) {
        let mut owner = vec![usize::MAX; self.insts.len()];
        for (b, block) in self.blocks.iter().enumerate() { for &i in &block.body { owner[i as usize] = b; } }
        let mut live_out = vec![false; self.insts.len()];
        // Phi operands are edge uses. Conservatively retain all cross-block
        // values to the block end, including loop-carried values.
        for (b, block) in self.blocks.iter().enumerate() {
            for &i in &block.phis {
                for_each_operand(&self.insts[i as usize].op, |v| if let V::Inst(x) = v { live_out[x as usize] = true; });
            }
            for &i in &block.body {
                for_each_operand(&self.insts[i as usize].op, |v| if let V::Inst(x) = v { if owner[x as usize] != b { live_out[x as usize] = true; } });
            }
            if let Some(Term::CondBr(V::Inst(x), _, _)) = block.term { live_out[x as usize] = true; }
        }
        let mut blocks = 0; let mut peak_saved = 0;
        for b in 0..self.blocks.len() {
            let old = &self.blocks[b].body;
            if old.len() < 8 || old.len() > 65536 { continue; }
            let set: HashSet<u32> = old.iter().copied().collect();
            let movable: HashSet<u32> = old.iter().copied().filter(|&id| self.v5_movable(id)).collect();
            if movable.len() < 2 { continue; }
            let mut done = HashSet::with_capacity(old.len());
            let mut scheduled = Vec::with_capacity(old.len());
            let mut ok = true;
            // Emit the dependencies of each ordered anchor at its last safe
            // position. The explicit stack avoids unbounded recursion.
            let mut roots: Vec<u32> = old.iter().copied().filter(|id| !movable.contains(id)).collect();
            roots.extend(old.iter().copied().filter(|&id| movable.contains(&id) && live_out[id as usize]));
            roots.extend(old.iter().copied()); // preserve unused and metadata-only nodes
            for root in roots {
                if done.contains(&root) { continue; }
                let mut stack = vec![(root, false)];
                let mut visiting = HashSet::new();
                while let Some((id, exit)) = stack.pop() {
                    if done.contains(&id) { continue; }
                    if exit { visiting.remove(&id); done.insert(id); scheduled.push(id); continue; }
                    if !visiting.insert(id) || (id != root && !movable.contains(&id)) { ok = false; break; }
                    stack.push((id, true));
                    let mut deps = Vec::new();
                    for_each_operand(&self.insts[id as usize].op, |v| if let V::Inst(x) = v { if set.contains(&x) && !done.contains(&x) { deps.push(x); } });
                    for x in deps.into_iter().rev() { stack.push((x, false)); }
                }
                if !ok { break; }
            }
            if !ok || scheduled.len() != old.len() { continue; }
            // Verify all intra-block dependencies and anchor order independently.
            let old_anchors: Vec<_> = old.iter().filter(|&&id| !movable.contains(&id)).copied().collect();
            let new_anchors: Vec<_> = scheduled.iter().filter(|&&id| !movable.contains(&id)).copied().collect();
            if old_anchors != new_anchors { continue; }
            let pos: HashMap<u32, usize> = scheduled.iter().enumerate().map(|(i,&x)|(x,i)).collect();
            if scheduled.iter().enumerate().any(|(k,&id)| { let mut bad = false; for_each_operand(&self.insts[id as usize].op, |v| if let V::Inst(x) = v { if pos.get(&x).is_some_and(|&j| j >= k) { bad = true; } }); bad }) { continue; }
            let a = self.v5_peak(old, &set, &live_out);
            let z = self.v5_peak(&scheduled, &set, &live_out);
            if z < a { self.blocks[b].body = scheduled; blocks += 1; peak_saved += a-z; }
        }
        (blocks, peak_saved)
    }
    fn v5_peak(&self, order: &[u32], set: &HashSet<u32>, live_out: &[bool]) -> usize {
        let mut remaining: HashMap<u32, usize> = HashMap::with_capacity(order.len());
        for &id in order { if live_out[id as usize] { remaining.insert(id, 1); } for_each_operand(&self.insts[id as usize].op, |v| if let V::Inst(x) = v { if set.contains(&x) { *remaining.entry(x).or_default() += 1; } }); }
        let mut live = 0usize; let mut peak = 0usize;
        for &id in order {
            for_each_operand(&self.insts[id as usize].op, |v| if let V::Inst(x) = v { if let Some(n) = remaining.get_mut(&x) { *n -= 1; if *n == 0 { live = live.saturating_sub(1); } } });
            if remaining.get(&id).copied().unwrap_or(0) != 0 { live += 1; }
            peak = peak.max(live);
        }
        peak
    }
    // Collapse (x op C1) op C2 before pressure scheduling. Only scalar
    // modular integer operations, with no overflow flags or FP semantics.
    fn v6_chains(&mut self) -> usize {
        let mut changed = 0;
        for i in 0..self.insts.len() {
            let Op::Bin(op, a, b, 0) = self.insts[i].op else { continue };
            let (inner, k) = if self.int_k(b).is_some() { (a,b) } else { (b,a) };
            let V::Inst(j) = inner else { continue };
            let Some((w,c)) = self.int_k(k) else { continue };
            if !(1..=64).contains(&w) || self.v5_width(inner)!=Some(w) {continue}
            let Op::Bin(prev, x, y, 0) = self.insts[j as usize].op else { continue };
            if prev != op {continue}
            let (base,k2) = if self.int_k(y).is_some() {(x,y)} else {(y,x)};
            let Some((_,d)) = self.int_k(k2) else {continue};
            let Some(val) = combine(op,c,d,w) else {continue};
            let k = self.int_const(self.insts[i].ty,val as i64);
            self.insts[i].op = Op::Bin(op,base,k,0);
            changed+=1;
        }
        changed
    }
    // Integer-only shift chains; never change flags, floating operations,
    // oversized shifts or the order of noncommutative operations.
    fn v64_shift_chains(&mut self)->usize{
        let mut count=0;
        for i in 0..self.insts.len(){
            let Op::Bin(op @ (Bin::Shl|Bin::LShr|Bin::AShr), V::Inst(j), b, 0)=self.insts[i].op else{continue};
            let Some((w,n))=self.int_k(b) else{continue};
            if self.v5_width(V::Inst(j))!=Some(w){continue}
            let Op::Bin(inner,x,k,0)=self.insts[j as usize].op else{continue};
            if inner!=op{continue}
            let Some((kw,m))=self.int_k(k) else{continue};
            if kw!=w{continue}
            let Some(sum)=shift64_amount(w,m,n) else{continue};
            let k=self.int_const(self.insts[i].ty,sum as i64);
            self.insts[i].op=Op::Bin(op,x,k,0);
            count+=1;
        }
        count
    }
    // Rewrite only scalar, unflagged integer instructions. Keep the
    // original producer for other users. Ordinary DCE removes unused work.
    fn exact69(&mut self) -> usize {
        let mut n=0;
        for i in 0..self.insts.len() {
            let Op::Bin(op,a,b,0)=self.insts[i].op else {continue};
            let Some(w)=self.v5_width(V::Inst(i as u32)) else {continue};
            let (input,k)=if self.int_k(b).is_some(){(a,b)}
                else if matches!(op,Bin::And|Bin::Or|Bin::Xor|Bin::Add) {(b,a)}
                else {continue};
            let Some((width,c))=self.int_k(k) else {continue};
            let V::Inst(j)=input else {continue};
            if w!=width || self.v5_width(input)!=Some(w){continue}
            let Op::Bin(prev,x,y,0)=self.insts[j as usize].op else {continue};
            let (base,constant)=if self.int_k(y).is_some(){(x,y)}
                else if matches!(prev,Bin::And|Bin::Or|Bin::Xor|Bin::Add){(y,x)}
                else {continue};
            let Some((inner,d))=self.int_k(constant) else {continue};
            if inner!=w {continue}
            if let Some((new_op,value))=reduce69(prev,op,d,c,w) {
                let imm=self.int_const(self.insts[i].ty,value as i64);
                self.insts[i].op=Op::Bin(new_op,base,imm,0);
                n+=1;
            }
        }
        n
    }
    // A pair of masked extracts or scaled addresses from one SSA definition
    // can often be represented by one instruction. No cross-block motion,
    // speculative reads, floating-point changes or enlarged shift ranges.
    fn coalesce70(&mut self) -> usize {
        let mut edits = Vec::new();
        for block in &self.blocks {
            for &id in &block.body {
                let Op::Bin(join, V::Inst(l), V::Inst(r), 0) = self.insts[id as usize].op else {continue};
                let Some(w) = self.v5_width(V::Inst(id)) else {continue};
                let extract = |i: u32| -> Option<(Bin,V,u64)> {
                    let Op::Bin(op, a, b, 0) = self.insts[i as usize].op else {return None};
                    let (x, c) = if self.int_k(b).is_some() {(a,b)}
                        else if matches!(op,Bin::And|Bin::Or|Bin::Xor|Bin::Mul) {(b,a)}
                        else {return None};
                    let (width, value) = self.int_k(c)?;
                    if width != w || !matches!(x,V::Inst(_)) || self.v5_width(x) != Some(w) {return None}
                    Some((op,x,value & mask(w)))
                };
                let (Some((a,x,m)),Some((b,y,n))) = (extract(l),extract(r)) else {continue};
                if x != y {continue}
                if let Some((op,k)) = pair70(join,a,m,b,n,w) {
                    edits.push((id,x,op,k));
                }
            }
        }
        for &(id, x, op, k) in &edits {
            let imm = self.int_const(self.insts[id as usize].ty,k as i64);
            self.insts[id as usize].op = Op::Bin(op,x,imm,0);
        }
        edits.len()
    }
    pub(super) fn void5_compile(&mut self, passes: u32) {
        if crate::void70_enabled() {
            use std::sync::atomic::Ordering::Relaxed;
            // Fixed work bound. Only request another pass if this program changed.
            for _ in 0..2 {
                let changes = self.coalesce70() + self.exact69() + self.v64_shift_chains() + self.v6_chains();
                if changes == 0 {break}
                crate::VOID70_REDUCED.fetch_add(changes as u64,Relaxed);
                self.merge(passes);
                self.drop_dead();
            }
            // Measure liveness in this program before accepting a new order.
            let (blocks, _) = self.v5_schedule();
            crate::VOID70_SCHEDULED.fetch_add(blocks as u64,Relaxed);
            return;
        }
        if std::env::var("LARP_SHIFT64").as_deref()==Ok("1"){
            let n=self.v64_shift_chains();
            if n!=0 {
                crate::VOID64_SHIFT_FOLDS.fetch_add(n as u64,std::sync::atomic::Ordering::Relaxed);
                self.merge(passes);self.drop_dead();
            }
        }
        let mode = std::env::var("LARP_VOID5_BACKEND");
        let v6 = mode.as_deref()==Ok("6");
        if !v6 && mode.as_deref()!=Ok("1") {return;}
        if v6 && self.v6_chains()!=0 {self.merge(passes);self.drop_dead();}
        if v6 && std::env::var("LARP_VOID69").as_deref()==Ok("1") {
            for _ in 0..3 {
                let count=self.exact69();
                if count==0 {break}
                crate::VOID69_FOLDS.fetch_add(count as u64,std::sync::atomic::Ordering::Relaxed);
                self.merge(passes);
                self.drop_dead();
            }
        }
        // Apply dataflow then the established exact folding/DCE machinery.
        let n = self.v5_bits();
        if n != 0 { self.merge(passes); self.drop_dead(); }
        // No late hoisting or merging after pressure scheduling.
        let (_blocks, _peak_saved) = self.v5_schedule();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn bit_lattice_all_u8() {
        for x in 0..=255u64 { for y in 0..=255u64 {
            let a = Bits::known(x,255); let b = Bits::known(y,255);
            assert_eq!(a.and(b),Bits::known(x&y,255));
            assert_eq!(a.or(b),Bits::known(x|y,255));
            assert_eq!(a.xor(b),Bits::known(x^y,255));
        }}
    }
}

fn combine(op:Bin,c:u64,d:u64,w:u32)->Option<u64>{
    Some((match op {
        Bin::And=>c&d, Bin::Or=>c|d, Bin::Xor=>c^d,
        Bin::Add=>c.wrapping_add(d), Bin::Mul=>c.wrapping_mul(d),
        _=>return None,
    }) & mask(w))
}
#[test]
fn v6_exhaustive_small_words(){
    for op in [Bin::Add,Bin::Mul,Bin::And,Bin::Or,Bin::Xor] {
        for x in 0..16 {for a in 0..16 {for b in 0..16 {
            let apply=|x,y|combine(op,x,y,4).unwrap();
            assert_eq!(apply(apply(x,a),b),apply(x,apply(a,b)));
        }}}
    }
    assert_eq!(combine(Bin::Add,u64::MAX,1,64),Some(0));
    assert_eq!(combine(Bin::Sub,1,2,8),None);
}

fn shift64_amount(width:u32,a:u64,b:u64)->Option<u64>{
    if !(1..=64).contains(&width) || a>=u64::from(width) || b>=u64::from(width){return None}
    a.checked_add(b).filter(|&v|v<u64::from(width))
}
#[test]
fn shift64_exhaustive_byte(){
    for x in 0..=255u8 {for a in 0..8u32 {for b in 0..8u32{
        if let Some(n)=shift64_amount(8,a.into(),b.into()){
            let n=n as u32;
            assert_eq!((x<<a)<<b,x<<n);
            assert_eq!((x>>a)>>b,x>>n);
            assert_eq!(((x as i8)>>a)>>b,(x as i8)>>n);
        }
    }}}
    assert_eq!(shift64_amount(32,17,16),None);
    assert_eq!(shift64_amount(64,64,0),None);
    assert_eq!(shift64_amount(64,31,32),Some(63));
}

// d is the inner constant, c the outer. Opposite shifts of equal
// width become a single mask. No assumptions about float or wave size.
fn reduce69(prev:Bin,op:Bin,d:u64,c:u64,w:u32)->Option<(Bin,u64)>{
    let all=mask(w);
    let (kind,value)=match (prev,op) {
        (Bin::LShr,Bin::Shl) if c==d && c<u64::from(w)=>(Bin::And,all<<c),
        (Bin::Shl,Bin::LShr) if c==d && c<u64::from(w)=>(Bin::And,all>>c),
        (Bin::And,Bin::LShr) if c<u64::from(w) && (d>>c)==(all>>c)=>(op,c),
        (Bin::And,Bin::Shl) if c<u64::from(w) && ((!d)&(all>>c))==0=>(op,c),
        (Bin::Or|Bin::Xor,Bin::And) if d&c==0=>(op,c),
        (Bin::And,Bin::Or) if (d|c)==all=>(op,c),
        (Bin::Xor,Bin::Or) if d & !c==0=>(op,c),
        (Bin::Sub,Bin::Add)=>(Bin::Add,c.wrapping_sub(d)),
        (Bin::Add,Bin::Sub)=>(Bin::Add,d.wrapping_sub(c)),
        (Bin::Sub,Bin::Sub)=>(Bin::Sub,d.wrapping_add(c)),
        _=>return None,
    };
    Some((kind,value&all))
}
#[test]
fn exact69_edges(){
    assert!(reduce69(Bin::LShr,Bin::Shl,32,32,32).is_none());
    assert!(reduce69(Bin::Or,Bin::And,1,1,32).is_none());
    assert_eq!(reduce69(Bin::Shl,Bin::LShr,4,4,32).unwrap().1,0x0fff_ffff);
    assert_eq!(reduce69(Bin::Sub,Bin::Add,255,1,8).unwrap().1,2);
}

fn pair70(join:Bin,a:Bin,m:u64,b:Bin,n:u64,w:u32)->Option<(Bin,u64)> {
    if !(1..=64).contains(&w) {return None}
    let scale = |op:Bin,k:u64| match op {
        Bin::Mul => Some(k),
        Bin::Shl if k < u64::from(w) => Some(1u64 << k),
        _ => None,
    };
    let (op,k) = match (a,b,join) {
        (Bin::And,Bin::And,Bin::Or) => (Bin::And,m | n),
        (Bin::And,Bin::And,Bin::Xor) => (Bin::And,m ^ n),
        (Bin::And,Bin::And,Bin::Add) if m & n == 0 => (Bin::And,m | n),
        (Bin::Or,Bin::Or,Bin::And) => (Bin::Or,m & n),
        (Bin::Xor,Bin::Xor,Bin::And) if m == n => (Bin::Xor,m),
        (_,_,Bin::Add) => (Bin::Mul,scale(a,m)?.wrapping_add(scale(b,n)?)),
        (_,_,Bin::Sub) => (Bin::Mul,scale(a,m)?.wrapping_sub(scale(b,n)?)),
        _ => return None,
    };
    Some((op,k & mask(w)))
}

#[test]
fn paired_integer_boundaries70() {
    use Bin::*;
    assert_eq!(pair70(Add,Shl,32,Mul,3,32),None);
    assert_eq!(pair70(Add,And,3,And,1,32),None);
    assert_eq!(pair70(Sub,Shl,0,Shl,63,64),Some((Mul,0x8000000000000001)));
    assert_eq!(pair70(Xor,And,23,And,27,8),Some((And,12)));
}
