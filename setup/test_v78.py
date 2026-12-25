import unittest
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
GPU=ROOT/'engine/crates/larp-gpu/src'
HOST=(GPU/'host.rs').read_text()
class TestFences(unittest.TestCase):
    def test_prefix_order(self):
        path=HOST.split('if upload_batch && !lists.is_empty()',1)[1]
        self.assertLess(path.index('prefix_fence = Some(self.send_lists'),path.index('self.send_groups'))
        self.assertLess(path.index('let (marks, fence) = match signalled'),path.index('v78::publish'))
        self.assertIn('marks.first().copied().unwrap_or(fence)',path)
        self.assertNotIn('marks.insert',path)
    def test_mip_lifetime(self):
        self.assertIn('pending_mips.push(*handle)',HOST)
        self.assertEqual(HOST.count('v78::publish(&mut pending_mips)'),2)
        early=HOST.split('let mut pending_mips = Vec::new();',1)[1]
        self.assertLess(early.index('q.ExecuteCommandLists(&gfx_batch)'),early.index('v78::publish'))
    def test_no_play_override(self):
        main=(ROOT/'launcher/src-tauri/src/main.rs').read_text()
        self.assertIn('.env_remove("VOID_V78");',main)
    def test_clock_sources(self):
        telemetry=(GPU/'cardzones.rs').read_text()
        self.assertIn('host.v78_clock(q)?',telemetry)
        self.assertIn('v78_overlap(&g,&c)',telemetry)
        self.assertIn('VOID78_QUEUE',HOST)
