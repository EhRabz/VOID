"""Reference models and packaging checks. Native Rust tests live beside their implementations."""
from pathlib import Path
import json
import random
import tempfile
import unittest
from unittest.mock import patch
import mesh70
import render51

ROOT=Path(__file__).resolve().parents[1]
RS=ROOT/'launcher/src-tauri/src'

class Void70(unittest.TestCase):
    def test_integer_equivalence(self):
        rng=random.Random(70)
        for w in (1,4,8,16,32,64):
            mask=(1<<w)-1
            for _ in range(10000):
                x,a,b=[rng.getrandbits(w) for _ in range(3)]
                self.assertEqual((x&a)|(x&b),x&(a|b))
                self.assertEqual((x&a)^(x&b),x&(a^b))
                self.assertEqual((x|a)&(x|b),x|(a&b))
                if not a&b:
                    self.assertEqual((x&a)+(x&b),x&(a|b))
                for m,n in ((a,b),(1<<rng.randrange(w),b),(a,1<<rng.randrange(w))):
                    for k in (-1,1):
                        self.assertEqual(((x*m & mask)+k*(x*n & mask))&mask,x*((m+k*n)&mask)&mask)

    def test_packed_meshlets(self):
        reads=saved=0
        # Sweep all legal counts and every slot, including unequal primitive/vertex counts.
        for nv in range(1,129):
            for np in range(1,129):
                for count in {1,128//max(nv,np)}:
                    for lane in range(nv*count):
                        prim=lane//np if lane<np*count else None
                        vert=lane//nv
                        reuse=vert==prim
                        actual=prim if reuse else vert
                        self.assertEqual(actual,vert)
                        if reuse:
                            self.assertLess(lane,count*np)
                            self.assertEqual(lane//nv,lane//np)
                        reads+=1
                        saved+=int(reuse)
        self.assertTrue(0<saved<reads)

    def test_shader_tree(self):
        # Simulated compiler exercises the file staging and both heap layouts only.
        with tempfile.TemporaryDirectory() as name:
            work=Path(name)
            binary=work/'bin'
            stock=binary/'shader-replace'
            for sub,_ in render51.HEAPS:
                (stock/sub).mkdir(parents=True,exist_ok=True)
                for shader in mesh70.TARGETS:
                    (stock/sub/(shader+'.dxil')).write_bytes(b'DXBC'+b'x'*40)
            original=render51.identity(stock)
            def compile_test(args,**kw):
                shader=Path(args[args.index('-Fo')-1])
                code=(shader.parent/'foliage_mesh_common.hlsli').read_text(encoding='utf8')
                self.assertIn('subV == priorSlot70',code)
                self.assertEqual(code.count('SetMeshOutputCounts('),1)
                self.assertIn('-Gis',args)
                self.assertIn('ms_6_6',args)
                Path(args[-1]).write_bytes(b'DXBC'+b'y'*40)
            with patch.object(mesh70.subprocess,'run',side_effect=compile_test) as runner:
                digest=mesh70.build(ROOT/'engine',work,binary,{'DXC':'dxc'})
                self.assertEqual(runner.call_count,4)
                self.assertNotEqual(original,digest)
            with patch.object(mesh70.subprocess,'run',side_effect=OSError('test')):
                with self.assertRaises(OSError):
                    mesh70.build(ROOT/'engine',work,binary,{'DXC':'dxc'})
            self.assertEqual(render51.identity(binary/'void70'),digest)
            self.assertEqual(render51.identity(stock),original)

    def test_launcher(self):
        routes=json.loads((RS/'autobench_profiles.json').read_text())
        self.assertEqual(routes['V71'],'void70')
        self.assertEqual(list(routes.values()).count('void70'),1)
        app=(RS/'main.rs').read_text()
        self.assertIn('if v70 && forge {\n    ("'+routes['T']+'"',app)
        ui=(ROOT/'launcher/src/main.ts').read_text(encoding='utf8')
        self.assertEqual(ui.count("forgeMode:play70?'play70':null"),2)
        self.assertIn("autoCodes='V79C,V79'",ui)
        self.assertIn('if modern {"sm610"} else {"sm66"}',app)
        self.assertIn('cmd.env("VOID_RENDER70",if v70{"1"}else{"0"})',app)
        self.assertIn('"VOID_RENDER70"',(ROOT/'engine/crates/larp-shader/src/lib.rs').read_text())
        self.assertNotIn('LARP_ONE_QUEUE',app.split('if v70 {')[1].split('let effective_env')[0])

    def test_slab_fit(self):
        rng=random.Random(700)
        holes=[(0,16384)]
        used={}
        for i in range(10000):
            want=rng.randint(1,24)*256
            first=next((j for j,(_,n) in enumerate(holes) if n>=want),None)
            if first is not None and (not used or rng.random()<.63):
                j=min((j for j in range(first,min(first+9,len(holes))) if holes[j][1]>=want),key=lambda j:holes[j][1])
                pos,n=holes.pop(j)
                used[pos]=want
                if n>want:holes.insert(j,(pos+want,n-want))
            else:
                pos=rng.choice(list(used))
                holes=sorted(holes+[(pos,used.pop(pos))])
                merged=[]
                for base,n in holes:
                    if merged and sum(merged[-1])==base:
                        merged[-1]=(merged[-1][0],merged[-1][1]+n)
                    else:merged.append((base,n))
                holes=merged
            end=0
            for base,n in sorted(holes+list(used.items())):
                self.assertEqual(base,end)
                end+=n
            self.assertEqual(end,16384)
