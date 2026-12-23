//! V79: reorder existing SSA instructions only. No new accesses or arithmetic.
use super::*;

impl Module {
    // Advance a read over a short window of independent ALU. Never cross
    // another memory operation, call, lane operation or handle definition.
    fn early_reads79(&mut self) -> u64 {
        let mut moves = 0;
        for b in 0..self.blocks.len() {
            let n = self.blocks[b].body.len();
            for pos in 4..n {
                let body = &self.blocks[b].body;
                let id = body[pos];
                let Op::Call(f, args) = &self.insts[id as usize].op else { continue };
                let name = self.funcs[*f as usize].name.as_str();
                let cb = matches!(name,"dx.op.cbufferLoadLegacy.f32"|"dx.op.cbufferLoadLegacy.i32");
                let raw = matches!(name,"dx.op.rawBufferLoad.f32"|"dx.op.rawBufferLoad.i32")
                    && self.raw_srv_load(id).is_some();
                if !cb && !raw { continue; }
                let mut first = pos;
                for prev in (pos.saturating_sub(12)..pos).rev() {
                    let other = body[prev];
                    if args.contains(&V::Inst(other)) { break; }
                    match self.insts[other as usize].op {
                        Op::Bin(..) | Op::Cast(..) | Op::Cmp(..) | Op::Select(..) | Op::Extract(..) => first=prev,
                        _ => break,
                    }
                }
                if pos-first >= 4 {
                    self.blocks[b].body[first..=pos].rotate_right(1);
                    moves += 1;
                }
            }
        }
        moves
    }

    // Only sink a single-use i32 result when every nonconstant operand
    // remains live independently. Use original positions, then rebuild in
    // stable order, so a moved consumer can never precede its definition.
    fn late_values79(&mut self) -> (u64,u64) {
        let n=self.insts.len();
        let mut uses=vec![0u32;n];
        let mut count=|v| if let V::Inst(i)=v {uses[i as usize]+=1;};
        for block in &self.blocks {
            for &i in block.phis.iter().chain(&block.body) {
                for_each_operand(&self.insts[i as usize].op,&mut count);
            }
            if let Some(Term::CondBr(v,_,_))=block.term {count(v);}
        }
        for md in &self.mds {
            if let MdDef::Value(_,v)=md {count(*v);}
        }
        let mut moved=0;
        let mut distance=0;
        let mut last=vec![0usize;n];
        for b in 0..self.blocks.len() {
            let body=&self.blocks[b].body;
            if body.len()<10 { continue; }
            // Zero means no use in this block. Reset all local input entries.
            for (pos,&i) in body.iter().enumerate() {
                for_each_operand(&self.insts[i as usize].op,|v| {
                    if let V::Inst(src)=v { last[src as usize]=pos+1; }
                });
            }
            let mut schedule=Vec::new();
            for (pos,&id) in body.iter().enumerate() {
                let end=last[id as usize];
                if uses[id as usize]!=1 || end<=pos+8 {continue;}
                let inst=&self.insts[id as usize];
                if self.int_bits(inst.ty)!=Some(32) {continue;}
                let Op::Bin(Bin::And|Bin::Or|Bin::Xor|Bin::Add|Bin::Sub|Bin::Mul,a,c,0)=inst.op else {continue};
                let alive=|v| match v {
                    V::Inst(i)=>last[i as usize]>=end,
                    V::Const(_)=>self.int_k(v).is_some(),
                    _=>false,
                };
                if !alive(a) || !alive(c) {continue;}
                // Leave two slots for ALU latency. Do not move through a
                // previous move's target, keeping the original consumer fixed.
                if schedule.last().is_some_and(|&(_,until)|pos<=until) {continue;}
                schedule.push((pos,end-3));
            }
            for &id in body {
                for_each_operand(&self.insts[id as usize].op,|v| {
                    if let V::Inst(src)=v { last[src as usize]=0; }
                });
            }
            for (pos,target) in schedule {
                self.blocks[b].body[pos..=target].rotate_left(1);
                moved+=1;
                distance+=(target-pos) as u64;
            }
        }
        (moved,distance)
    }

    pub(super) fn schedule79(&mut self, mode:u8) -> [u64;3] {
        let loads=if mode & 1 != 0 {self.early_reads79()} else {0};
        let (values,span)=if mode & 2 != 0 {self.late_values79()} else {(0,0)};
        [loads,values,span]
    }
}
