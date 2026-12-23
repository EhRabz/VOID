"""V81 full GPU pass log: nothing cut off, V77 only, and one launcher run."""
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
    def test_launcher(self):
        ui=read(root/'launcher/src/main.ts')
        self.assertIn("['v81-gpu',",ui)
        self.assertIn('data-action="${action}"',ui)
        self.assertIn("autoCodes='V77'",ui)
        self.assertIn('"V77" => Some(("V77","5-off"))',read(root/'launcher/src-tauri/src/autobench.rs'))
        self.assertIn('line.contains("VOID81_TOTAL ")',read(root/'launcher/src-tauri/src/autobench.rs'))
if __name__=='__main__':unittest.main()
