import json
import re
import unittest
from pathlib import Path
import shaders75
import shaders76

ROOT=Path(__file__).resolve().parents[1]
SRC=(ROOT/'engine/shaders/replace'/(shaders75.NAME+'.hlsl')).read_text(encoding='utf-8')

class CascadeLoops(unittest.TestCase):
    def test_taps(self):
        old=shaders75.specialize(SRC)
        new=shaders76.specialize(SRC)
        self.assertEqual(new.count('[loop] for (uint step76'),4)
        self.assertEqual(new.count('t_0_360.SampleLevel(')+7,old.count('t_0_360.SampleLevel('))
        for arr in shaders76.coefficients(SRC.splitlines()).values():
            self.assertEqual(len(arr),8)
        self.assertEqual(new.count('{'),new.count('}'))
        for pattern in ('WaveActive','GroupMemoryBarrier','typed_rw_store','rwtex('):
            self.assertEqual([x for x in old.splitlines() if pattern in x],[x for x in new.splitlines() if pattern in x])
        with self.assertRaises(ValueError): shaders76.specialize(SRC+' ')

    def test_march_boundaries(self):
        lines=SRC.splitlines()
        for start,width,count in shaders76.MARCHES:
            block='\n'.join(lines[start-1:start-1+width*count])
            self.assertEqual(block.count('.SampleLevel('),count)
            labels=re.findall(r'(j_\w+) = j_',block)
            self.assertEqual(len(set(labels)),count)
            for name in labels:
                self.assertEqual(SRC.count(name),4)
                self.assertEqual(block.count(name),3)
            candidate=shaders76.march(lines,start,width,count)
            self.assertEqual(candidate.count('.SampleLevel('),1)
            self.assertIn('step76<'+str(count)+'u',candidate)
            self.assertNotIn('j_',candidate)
            self.assertNotIn('live =',candidate)

    def test_routes(self):
        rs=ROOT/'launcher/src-tauri/src'
        self.assertEqual(json.loads((rs/'autobench_profiles.json').read_text())['V76'],'void76')
        self.assertIn('forge && auto.is_some() && !warm_cache && requested_mode=="void76"',(rs/'main.rs').read_text(encoding='utf-8'))
        auto=(rs/'autobench.rs').read_text(encoding='utf-8')
        self.assertIn('if canonical=="V76" {"/void76/"}',auto)
        self.assertIn('"K" => Some(("V76","5-on"))',auto)
        self.assertIn('"L" => Some(("V76","5-off"))',auto)
        self.assertIn('summary["async_pairs"]',auto)
