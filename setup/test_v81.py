"""V81 full GPU pass log: nothing cut off, and V77 only."""
import unittest
from pathlib import Path
root=Path(__file__).resolve().parents[1]
gpu=root/'engine/crates/larp-gpu/src'
read=lambda p:p.read_text(encoding='utf8')
zones=read(gpu/'cardzones.rs')
class Passes81(unittest.TestCase):
    def test_every_pass_is_logged(self):
        body=zones.split('fn every_pass(',1)[1].split('\n}\n',1)[0]
        self.assertIn('all.chunks(20)',body)
        self.assertNotIn('take(40)',body)
        for line in ('VOID81_TOTAL','VOID81_PASSES','VOID81_ORDER'):
            self.assertIn(line,body)
    def test_only_with_v77(self):
        for name in ('fn waits(','fn groups(','fn title_program('):
            self.assertIn('if mrt77()',zones.split(name,1)[1].split('\n}\n',1)[0])
        self.assertEqual(zones.count('GRAPHICS && mrt77()'),2)
if __name__=='__main__':unittest.main()
