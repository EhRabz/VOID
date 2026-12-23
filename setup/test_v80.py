"""V80 tile mapping queue: switch, benchmark pair and ordering checks."""
import unittest
from pathlib import Path
root=Path(__file__).resolve().parents[1]
app=root/'launcher/src-tauri/src'
gpu=root/'engine/crates/larp-gpu/src'
read=lambda p:p.read_text(encoding='utf8')
ui,bench,main=read(root/'launcher/src/main.ts'),read(app/'autobench.rs'),read(app/'main.rs')
sparse,host=read(gpu/'sparse.rs'),read(gpu/'host.rs')
class Tiles80(unittest.TestCase):
    def test_switch_is_optional_and_benchmarks_name_their_own(self):
        self.assertIn('("LARP_TILE_QUEUE","1")',main.split('const OPTIONAL',1)[1].split('];',1)[0])
        self.assertIn("key:'LARP_TILE_QUEUE'",ui)
        self.assertIn('cmd.env("LARP_TILE_QUEUE",if r.tile_queue {"1"} else {"0"})',main)
    def test_pair(self):
        self.assertIn("autoCodes='V80C,V80,V80,V80C'",ui)
        self.assertIn('"V80C" | "V80" => Some(("T","8-off"))',bench)
        self.assertIn('own_queue80!=Some(u64::from(run.tile_queue))',bench)
        for line in ('VOID80_QUEUE own_queue=','VOID80_TILES frames='):
            self.assertIn(line,host+sparse)
    def test_pair_runs_with_eight_workers(self):
        block=main.split('if r.tiles80 {',1)[1].split('    }\n',1)[0]
        self.assertIn('cmd.env("LARP_SUBRENDER_WORKERS","8")',block)
        self.assertLess(main.index('cmd.env("VOID_ASYNC_LAB",r.async_mode)'),main.index('if r.tiles80 {'))
    def test_order(self):
        body=sparse.split('if host.tiles_apart() {',1)[1].split('        return;',1)[0]
        self.assertLess(body.index('tiles_mapped_ahead'),body.index('tiles_unmapped_behind'))
        self.assertIn('going().push_back',body)
        unmap=host.split('fn tiles_unmapped_behind',1)[1].split('fn tiles_signal',1)[0]
        self.assertLess(unmap.index('q.Signal(&tiles.drained'),unmap.index('tiles.queue.Wait(&tiles.drained'))
        self.assertLess(unmap.index('tiles.queue.Wait'),unmap.index('send(&tiles.queue)'))
if __name__=='__main__':unittest.main()
