import random
import re
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch
import lighting65
import render51

ENGINE = Path(__file__).resolve().parents[1]/'engine'


def bits(mask):
    while mask:
        bit = (mask & -mask).bit_length()-1
        yield bit
        mask &= mask-1


def lane_local(lo, hi, masks):
    return [(w << 5)+bit for w in range(lo, hi+1) for bit in bits(masks.get(w, 0))]


def wave_reference(lanes):
    out = [[] for _ in lanes]
    if not lanes:
        return out
    for w in range(min(l[0] for l in lanes), max(l[1] for l in lanes)+1):
        masks = [m.get(w,0) if lo <= w <= hi else 0 for lo,hi,m in lanes]
        union = 0
        for mask in masks:
            union |= mask
        for bit in bits(union):
            for i,mask in enumerate(masks):
                if mask & (1 << bit):
                    out[i].append((w << 5)+bit)
    return out


class Lighting65Test(unittest.TestCase):
    def test_exact_order_and_lane_membership(self):
        rng = random.Random(65)
        for width in (1, 4, 32, 64):
            for _ in range(80):
                lanes = []
                for i in range(width):
                    lo = rng.randrange(18)
                    hi = rng.randrange(18)
                    masks = {w:rng.choice([0,rng.getrandbits(32),1 << rng.randrange(32)]) for w in range(18)}
                    lanes.append((lo,hi,masks))
                self.assertEqual(wave_reference(lanes), [lane_local(*l) for l in lanes])

    def test_boundaries_and_empty(self):
        lanes = [(65535,65535,{65535:0xffffffff}), (3,2,{3:1}), (65534,65535,{65535:0x80000000})]
        self.assertEqual(wave_reference(lanes),[lane_local(*l) for l in lanes])
        self.assertEqual(lane_local(*lanes[2]),[2097151])
        self.assertEqual(lane_local(0,0,{0:0}),[])

    def test_pinned_source_and_body(self):
        s = (ENGINE/'shaders'/'replace'/lighting65.HEADER).read_text()
        candidate = lighting65.specialize(s)
        # Reverse exactly the four edits to check no lighting/body arithmetic changed.
        restored = (candidate.replace('            if (my_lo <= my_hi) {',lighting65.RANGE)
                    .replace(lighting65.LOCAL_LOOP,lighting65.LOOP)
                    .replace(lighting65.FILTER_LOCAL,lighting65.FILTER)
                    .replace('return ResourceDescriptorHeap[NonUniformResourceIndex(min(slot, TITLE_LIMIT))];',lighting65.BINDLESS))
        self.assertEqual(restored,s)
        self.assertEqual(candidate.count('NonUniformResourceIndex(min(slot, TITLE_LIMIT))'),2)
        code = re.sub(r'//[^\n]*','',candidate)
        self.assertNotRegex(code,r'\b(?:Wave\w+|Quad\w+|ddx\w*|ddy\w*)\s*\(')
        self.assertNotRegex(code,r'\.Sample\s*\(')
        with self.assertRaises(ValueError):
            lighting65.specialize(s+'\n')

    def test_transaction_and_stock_isolation(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            stock = root/'bin'/'shader-replace'
            for sub,_ in render51.HEAPS:
                (stock/sub).mkdir(parents=True, exist_ok=True)
                for name in lighting65.NAMES:
                    (stock/sub/(name+'.dxil')).write_bytes(b'DXBCstock')
            (stock/'unrelated.dxil').write_bytes(b'DXBCother')
            old_stock = render51.identity(stock)
            def fake(args, env, check):
                self.assertTrue(check)
                self.assertIn('-Gis',args)
                self.assertIn('ps_6_6',args)
                self.assertIn('lane_mask &= lane_mask - 1u', (Path(args[-3]).parent/lighting65.HEADER).read_text())
                Path(args[-1]).write_bytes(b'DXBCnew')
            with patch('lighting65.subprocess.run',side_effect=fake) as run:
                digest = lighting65.build(ENGINE,root,root/'bin',{'DXC':'mock'})
                self.assertEqual(run.call_count,4)
            dest = root/'bin'/'void65'
            self.assertEqual(render51.identity(stock),old_stock)
            self.assertEqual(render51.identity(dest),digest)
            self.assertEqual((dest/'unrelated.dxil').read_bytes(),b'DXBCother')
            with patch('lighting65.subprocess.run',side_effect=subprocess.CalledProcessError(1,'mock')):
                with self.assertRaises(subprocess.CalledProcessError):
                    lighting65.build(ENGINE,root,root/'bin',{'DXC':'mock'})
            self.assertEqual(render51.identity(dest),digest)
            self.assertEqual(render51.identity(stock),old_stock)
            sidecar = stock/'6_10'/(lighting65.NAMES[0]+'.dxil')
            sidecar.parent.mkdir()
            sidecar.write_bytes(b'DXBCstock-sm610')
            with patch('lighting65.subprocess.run') as run:
                with self.assertRaises(ValueError):
                    lighting65.build(ENGINE,root,root/'bin',{'DXC':'mock'})
                run.assert_not_called()
            self.assertEqual(render51.identity(dest),digest)
