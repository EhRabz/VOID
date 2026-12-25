"""V80 tile mapping queue: switch and ordering checks."""
import unittest
from pathlib import Path
root=Path(__file__).resolve().parents[1]
app=root/'launcher/src-tauri/src'
gpu=root/'engine/crates/larp-gpu/src'
read=lambda p:p.read_text(encoding='utf8')
ui,main=read(root/'launcher/src/main.ts'),read(app/'main.rs')
sparse,host=read(gpu/'sparse.rs'),read(gpu/'host.rs')
class Tiles80(unittest.TestCase):
    def test_switch_is_optional(self):
        self.assertIn('("LARP_TILE_QUEUE","1")',main.split('const OPTIONAL',1)[1].split('];',1)[0])
        self.assertIn("key:'LARP_TILE_QUEUE'",ui)
    def test_logged(self):
        for line in ('VOID80_QUEUE own_queue=','VOID80_TILES frames='):
            self.assertIn(line,host+sparse)
    def test_order(self):
        body=sparse.split('if host.tiles_apart() {',1)[1].split('        return;',1)[0]
        self.assertLess(body.index('tiles_mapped_ahead'),body.index('tiles_unmapped_behind'))
        self.assertIn('going().push_back',body)
        unmap=host.split('fn tiles_unmapped_behind',1)[1].split('fn tiles_signal',1)[0]
        self.assertLess(unmap.index('q.Signal(&tiles.drained'),unmap.index('tiles.queue.Wait(&tiles.drained'))
        self.assertLess(unmap.index('tiles.queue.Wait'),unmap.index('send(&tiles.queue)'))
if __name__=='__main__':unittest.main()
