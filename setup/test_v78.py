import json,re,unittest
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
GPU=ROOT/'engine/crates/larp-gpu/src'
HOST=(GPU/'host.rs').read_text()
AUTO=(ROOT/'launcher/src-tauri/src/autobench.rs').read_text()
UI=(ROOT/'launcher/src/main.ts').read_text()
class TestFences(unittest.TestCase):
    def test_queue_pairs(self):
        variants=json.loads(re.search(r'benchProfiles:Record<string,string>=(\{.*?\});',UI)[1])
        default=re.search("'(A,B,V78C,V78,V78,V78C,V78D,V78B)'",UI)[1].split(',')
        self.assertEqual(default[2:6],['V78C','V78','V78','V78C'])
        self.assertTrue(set(default+['V78P','V78Q'])<=variants.keys())
        self.assertIn('"V78" | "V78C" | "V78P" | "V78Q" => Some(("T","5-on"))',AUTO)
        self.assertIn('"V78B" | "V78D" => Some(("T","8-off"))',AUTO)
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
        self.assertIn('cmd.env_remove("VOID_V78");',main)
        self.assertIn('if r.fence_mode!="off"',main)
        self.assertIn('diagnostic || v["v78"]["active"]==false',AUTO)
        self.assertIn('if !startup_ok',AUTO)
    def test_clock_sources(self):
        telemetry=(GPU/'cardzones.rs').read_text()
        self.assertIn('host.v78_clock(q)?',telemetry)
        self.assertIn('v78_overlap(&g,&c)',telemetry)
        self.assertIn('VOID78_QUEUE',HOST)
        self.assertIn('VOID78_GPU',AUTO)
