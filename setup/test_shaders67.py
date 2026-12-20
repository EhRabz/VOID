import random
import unittest
import tempfile
from unittest.mock import patch
import render51
from pathlib import Path
import shaders67

class HotShadow(unittest.TestCase):
    def test_source(self):
        source=(Path(__file__).resolve().parents[1]/'engine/shaders/replace'/ (shaders67.NAME+'.hlsl')).read_text(encoding='utf-8')
        code=shaders67.specialize(source)
        self.assertEqual(source.count('GroupMemoryBarrierWithGroupSync();'),3)
        self.assertEqual(code.count('GroupMemoryBarrierWithGroupSync();'),2)
        self.assertIn('[WaveSize(32)]',code)
        self.assertEqual(code.count('WaveActiveAnyTrue(live && vcc)'),2)
        self.assertEqual(code.count('WaveIsFirstLane()) wave_flags'),2)
        self.assertIn('wave_flags[16]',code)
        with self.assertRaises(ValueError): shaders67.specialize(source+'\n')
    def test_foliage_whole_quad_gate(self):
        source=(Path(__file__).resolve().parents[1]/'engine/shaders/replace'/(shaders67.FOLIAGE+'.hlsl')).read_text(encoding='utf-8')
        code=shaders67.foliage_source(source)
        alpha=source[source.index('    float a_640_628 = '):source.index('    // Compute quad normal derivatives')]
        self.assertIn(alpha,code)
        self.assertEqual(code.count('float alpha_cut'),1)
        self.assertEqual(code.count('if (!quad_any(alive && !IsHelperLane()))'),3)
        self.assertLess(code.index('float alpha_cut'),code.index('tex2_res.Sample'))
        self.assertLess(code.index('tex2_res.Sample'),code.index('QuadReadLaneAt(asuint(N)'))
        self.assertLess(code.index('QuadReadLaneAt(asuint(N)'),code.index('if (!alive)'))
        with self.assertRaises(ValueError): shaders67.foliage_source(source+'\n')
    def test_isolated_build(self):
        engine=Path(__file__).resolve().parents[1]/'engine'
        with tempfile.TemporaryDirectory() as directory:
            root=Path(directory);binary=root/'bin';base=binary/'void65';work=root/'work';work.mkdir()
            for sub,heap in render51.HEAPS:
                for name in [shaders67.NAME,shaders67.FOLIAGE]:
                    p=base/sub/(name+'.dxil');p.parent.mkdir(parents=True,exist_ok=True);p.write_bytes(b'DXBCstock')
            od=base/'nvidia-od'/(shaders67.NAME+'.dxil');od.parent.mkdir();od.write_bytes(b'DXBCsafe-od')
            identity=render51.identity(base)
            calls=[]
            def mock(env,src,out,heap,profile,headers):
                calls.append((src.name,heap,profile))
                out.write_bytes(b'DXBCcandidate'+str(heap).encode())
            with patch('shaders67.shaders66.compile_one',side_effect=mock):
                result=shaders67.build(engine,work,binary,{},identity)
            self.assertEqual(len(calls),4)
            self.assertEqual(result,render51.identity(binary/'void67'))
            self.assertEqual(render51.identity(base),identity)
            self.assertEqual((binary/'void67/nvidia-od'/od.name).read_bytes(),b'DXBCsafe-od')
            with patch('shaders67.shaders66.compile_one',side_effect=ValueError('test')):
                with self.assertRaises(ValueError): shaders67.build(engine,work,binary,{},identity)
            self.assertEqual(render51.identity(binary/'void67'),result)
    def test_wave_exchange(self):
        r=random.Random(67)
        for lanes in [[False]*256,[True]*256]+[[i==n for i in range(256)] for n in range(256)]+[[r.random()<r.random() for _ in range(256)] for _ in range(1000)]:
            slots=[any(lanes[i:i+32]) for i in range(0,256,32)]
            for w in range(4):
                self.assertEqual(any(lanes[w*64:w*64+64]),slots[w*2] or slots[w*2+1])
if __name__=='__main__': unittest.main()
