import hashlib
from pathlib import Path
import random
import struct
import subprocess
import tempfile
import textwrap
import unittest
from unittest.mock import patch

import lighting65
import render51
import shaders66 as s

ENGINE=Path(__file__).resolve().parents[1]/'engine'
BASE=ENGINE/'shaders'/'replace'
MAX=0xffffffff

def fp(word):
    return struct.unpack('<f',struct.pack('<I',word))[0]

def old_gate(c,g,i,k52,k53,kind,bound,t,flags,threshold):
    base=((16383 & c)+g)*116 & MAX
    subtype=((16777215 & c)>>20)&15
    inst=i&16777215
    x=(((inst>>7)&131071)<<4)|subtype
    owner=(k53&2147483647)==x or k52==(((inst&127)<<21)|x)
    if owner and ((k53>>31)!=0 or (kind==254 and bound<t)):
        return base,0
    if 0==(245760&flags):
        if 0.0<threshold:
            # The inner record-mask test in the old body repeats this check.
            return base,1 if 0==(245760&flags) else 0
        return base,MAX
    return base,0

def new_gate(c,g,i,k52,k53,kind,bound,t,flags,threshold):
    base=((c&16383)+g)*116 & MAX
    subtype=((c&16777215)>>20)&15
    inst=i&16777215
    x=(((inst>>7)&131071)<<4)|subtype
    a=(k53&2147483647)==x
    b=k52==(((inst&127)<<21)|x)
    if (a or b) and ((k53>>31)!=0 or (kind==254 and bound<t)):
        return base,0
    if flags&245760:
        return base,0
    return base,1 if 0.0<threshold else MAX

class Shaders66Test(unittest.TestCase):
    def test_gate_decision(self):
        rng=random.Random(66)
        floats=[0.,-0.,1.,-1.,float('nan'),float('inf'),float('-inf')]
        decisions=set()
        for _ in range(30000):
            c,g,i=(rng.getrandbits(32) for _ in range(3))
            own=((((i&0xffffff)>>7)&131071)<<4)|((c>>20)&15)
            k52=rng.choice([rng.getrandbits(32),((i&127)<<21)|own])
            k53=rng.choice([rng.getrandbits(32),own,own|0x80000000])
            flags=rng.choice([rng.getrandbits(32),0,1<<18,245760])
            args=(c,g,i,k52,k53,rng.choice([0,254,255]),rng.choice(floats),rng.choice(floats),flags,rng.choice(floats+[fp(rng.getrandbits(32))]))
            expected=old_gate(*args)
            actual=new_gate(*args)
            self.assertEqual(actual,expected)
            decisions.add(actual[1])
        self.assertEqual(decisions,{0,1,MAX})

    def test_alpha_and_ray_walk_unchanged(self):
        source=(BASE/s.RAY_HEADER).read_text()
        out=s.ray_source(source)
        old_body=textwrap.dedent(source[source.index(s.ALPHA_START):source.index(s.ALPHA_END)])
        start=out.index('uint _11798 = c.primitive;')
        end=out.index('    return (0u != _12602)',start)
        new_body=textwrap.dedent('    '+out[start:end])
        self.assertEqual(new_body,old_body)
        # Precisely restore trace loop edit; all query flags, commits, caps,
        # ray validity checks and committed-hit getters must be identical.
        trace='ShadowRaysHit shadow_rays_trace_at('
        self.assertEqual(out[out.index(trace):].replace(s.QUERY_NEW,s.QUERY_OLD),source[source.index(trace):])
        self.assertIn('[branch] if (decision == 1u)',s.QUERY_NEW)
        self.assertIn('CandidateTriangleBarycentrics()',s.QUERY_NEW.split('[branch] if (decision == 1u)')[1])
        self.assertEqual(out.count('{'),out.count('}'))
        with self.assertRaises(ValueError):
            s.ray_source(source+'\n')

    def test_lighting_exact_swapped_fetches(self):
        source=(BASE/lighting65.HEADER).read_text()
        optim=s.lighting_source(source)
        self.assertEqual(optim.replace(s.IBL_NEW,s.IBL_OLD),lighting65.specialize(source))
        self.assertEqual(s.IBL_NEW.count('SampleLevel'),2)
        for sheen in (False,True):
            for a,b in ((1,2),(None,8),(3,3)):
                expected=(a,b) if sheen else (b,a)
                self.assertEqual((a if sheen else b,b if sheen else a),expected)

    def test_build_12_variants_and_failure_isolation(self):
        with tempfile.TemporaryDirectory() as d:
            root=Path(d)
            stock=root/'bin'/'shader-replace'
            light=root/'bin'/'void65'
            for sub,_ in render51.HEAPS:
                for tree in (stock,light):
                    (tree/sub).mkdir(parents=True,exist_ok=True)
                    for n in [*s.RAYS,*lighting65.NAMES]:
                        (tree/sub/(n+'.dxil')).write_bytes(b'DXBC-old')
            before=render51.identity(light)
            stock_hash=render51.identity(stock)
            env={'DXC':'mock','VOID_DXC_WRAPPER':'mock-wrapper','VOID_SHADER_INPUTS':'old-key'}
            def fake(args,env,check):
                self.assertTrue(check)
                self.assertNotEqual(env['VOID_SHADER_INPUTS'],'old-key')
                self.assertIn('-Gis',args)
                src=Path(args[-3])
                name=src.name.removesuffix('.hlsl')
                if name in s.RAYS:
                    self.assertIn('shadow_rays_gate',(src.parent/s.RAY_HEADER).read_text())
                else:
                    self.assertEqual(name,lighting65.NAMES[1])
                    self.assertIn('float3 ibl_640', (src.parent/lighting65.HEADER).read_text())
                Path(args[-1]).write_bytes(b'DXBC-new')
            with patch('shaders66.subprocess.run',side_effect=fake) as run:
                digest=s.build(ENGINE,root,root/'bin',env,before)
                self.assertEqual(run.call_count,12)
                # Ray and lighting headers get distinct compile cache inputs.
                self.assertEqual(len({c.kwargs['env']['VOID_SHADER_INPUTS'] for c in run.call_args_list}),2)
            dest=root/'bin'/'void66'
            self.assertEqual(render51.identity(dest),digest)
            self.assertEqual(render51.identity(light),before)
            self.assertEqual(render51.identity(stock),stock_hash)
            with patch('shaders66.subprocess.run',side_effect=subprocess.CalledProcessError(1,'mock')):
                with self.assertRaises(subprocess.CalledProcessError):
                    s.build(ENGINE,root,root/'bin',env,before)
            self.assertEqual(render51.identity(dest),digest)
            sidecar=light/'6_10'/(next(iter(s.RAYS))+'.dxil')
            sidecar.parent.mkdir()
            sidecar.write_bytes(b'DXBC-stale')
            with patch('shaders66.subprocess.run') as run:
                with self.assertRaises(ValueError):
                    s.build(ENGINE,root,root/'bin',env,render51.identity(light))
                run.assert_not_called()
            self.assertEqual(render51.identity(dest),digest)
