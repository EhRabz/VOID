import tempfile, unittest
from pathlib import Path
from forge import parse, report
from forge_variant import TABLE, planes, specialize, shadow_control, foliage_late
from forge_compare import compare

def row(n,g,c,work,draw):
    return f"2026-12-14 INFO the card's time by what ran (LARP_CARD_TIMES), per frame over {n} frames: graphics queue {g} ms in 42 kinds, compute queue {c} ms in 4 kinds, 0.0 marks not taken (list full); the heaviest as ms a frame (stretches a frame, the longest stretch in ms): {work}; the draws of all pipelines by their last stage's program (the pixel program where there is one), the heaviest thirty of 40 as ms a frame: {draw}\n"
class Tests(unittest.TestCase):
    def test_weighting_and_topk(self):
        with tempfile.TemporaryDirectory() as d:
            p=Path(d)/'a.log';p.write_text('[Forge] {"profile":"series-x"}\n'+row(100,20,3,'draws pixel 0123456789abcdef 4.000 (4.0, 1.000)','pixel 0123456789abcdef 4.000')+row(300,30,5,'dispatch compute 123456789abcdef0 2.000 (1.0, 2.000)','pixel 0123456789abcdef 2.000'))
            r=report(p,Path(d)/'results');self.assertEqual(r['frames'],400);self.assertEqual(r['graphics_queue_ms'],27.5);self.assertEqual(r['draw_programs'][0]['observed_ms'],2.5);self.assertEqual(r['workloads'][0]['observed_ms'],1.5);self.assertEqual(r['workloads'][0]['coverage'],.75);self.assertEqual(r['metadata']['profile'],'series-x');self.assertTrue((Path(d)/'results/a.json').exists())
    def test_candidates_and_metadata(self):
        with tempfile.TemporaryDirectory() as d:
            root=Path(d); p=root/'a.log'; shaders=root/'shaders'; shaders.mkdir(); (shaders/'0123456789abcdef.pixel.dxil').write_bytes(b'fixture')
            p.write_text('host device: selected high-performance adapter adapter=NVIDIA GeForce RTX 3080 Ti vendor=0x10de\n driver 621.40.0 (needs 512.15.0)\n26.7 fps, 37.5 ms/frame (3.3 ms preparing: test\n'+row(100,20,3,'draws pixel 0123456789abcdef 4.000 (4.0, 1.000); dispatch compute 123456789abcdef0 2.000 (1.0, 2.000)','pixel 0123456789abcdef 4.000'))
            r=report(p,root/'reports',shaders);self.assertEqual(len(r['candidates']),2);self.assertTrue(r['candidates'][0]['replacement']);self.assertFalse(r['candidates'][1]['replacement']);self.assertEqual(r['adapter'],'NVIDIA GeForce RTX 3080 Ti');self.assertEqual(r['driver'],'621.40.0');self.assertEqual(r['median_native_fps'],26.7);self.assertEqual(len(r['source_sha256']),64);self.assertTrue((root/'reports/a-candidates.csv').exists())
    def test_bitplane_equivalence(self):
        for i,expected in enumerate(TABLE):
            self.assertEqual(sum(((mask>>i)&1)<<b for b,mask in planes()),expected)
        fixture='static const uint MAT_FLAGS[32] = {'+','.join(hex(v)+'u' for v in TABLE)+'};\nv27 = 0x1fu & v11;\nv17 = MAT_FLAGS[v27];'
        result=specialize(fixture)
        self.assertIn('v17 = void_material_flags(v27);',result)
        self.assertNotIn('MAT_FLAGS',result)
        with self.assertRaises(ValueError):specialize(fixture.replace('0x1fu','0x3fu'))
    def test_native_mode(self):
        with tempfile.TemporaryDirectory() as d:
            p=Path(d)/'native.log'
            p.write_text('[Forge] {"forge_mode":"native"}\n26.7 fps, 37.5 ms/frame (3.3 ms preparing: copies), 7000 draws/frame; dropped per frame: 0 without a host pipeline (0 being made), 0 indirect executions; the card about 95% busy\n')
            r=report(p,Path(d)/'reports');self.assertEqual(r['frames'],0);self.assertEqual(r['native_gameplay_intervals'],1);self.assertEqual(r['median_native_fps'],26.7)
    def test_bracketed_comparison(self):
        runs=[dict(metadata={'variant':v,'forge_mode':'native','profile':'series-x','cache_policy':'shared-assets-isolated-pipelines-v1','candidate_hashes':[] if v=='stock' else ['candidate']},adapter='RTX',driver='621.40',native_gameplay_intervals=20,native_gameplay_median_ms=t,source_sha256=str(i),ended=True,native_samples=[dict(draws=7000,indirect=0,busy=95,ms=t)]*20) for i,(v,t) in enumerate(zip(['stock','shadow-control-v2','shadow-control-v2','stock'],[40,36,37,41]))]
        self.assertGreater(compare(runs)['frame_time_reduction_pct'],5)
        self.assertIn('Provisional',compare(runs[:3])['advisory'])
        runs[2]['native_samples']=[dict(draws=15000,indirect=0,busy=95,ms=37)]*20
        self.assertIsNone(compare(runs)['matched_medians_weighted_ms'])
        runs[2]['metadata']['profile']='series-s'
        with self.assertRaises(ValueError):compare(runs)
    def test_shadow_control(self):
        import random
        # Exact quotient proof: 9*M == 2^33+1; for 0<=r<=8 and
        # n<2^32, (r*2^33+n) < 9*2^33. Also sample boundary values.
        M=0x38e38e39; self.assertEqual(9*M,(1<<33)+1)
        self.assertLess(8*(1<<33)+(1<<32)-1,9*(1<<33))
        rng=random.Random(1)
        for n in list(range(1000))+list(range(2**32-1000,2**32))+[rng.randrange(2**32) for _ in range(10000)]:
            self.assertEqual(n-9*((n*M)>>33),n%9)
        s=''
        for a,b,c,d in [('02778','02784','02788','02790'),('05e00','05e0c','05e10','05e18')]:
            s+=f'        if (ex) v28 = mul_hi_u32(0x38e38e39u, v27); // {a}\n        if (ex) v28 = v28 >> (0x1u & 31u); // {b}\n        if (ex) v28 = (v28 << (0x3u & 31u)) + v28; // {c}\n        if (ex) v28 = v27 - v28; // {d}\n'
        s+=('        if (ex) v1 = v2; // a\n        if (ex) v3 = v1; // b\n        ex = false;\n')*12
        t=shadow_control(s);self.assertEqual(t.count('v27 % 9u'),2);self.assertEqual(t.count('if (ex) {'),12);self.assertEqual(t.count('ex = false;'),12)
    def test_foliage_order(self):
        s='''    // Unpack octahedral normal
    float N_vert = 1;
    RawView rv_A_ac0;
    float4 sample = tex.Sample(s,uv);
    float2 jitter  = 0;
    float  c_20_w = 1;
    float4 c_b0     = asfloat(cbv_load4(rv_C_0, 176u));
    float3 N = 1;
    float  c_100_x = 0;
    float3 vcol_rgb = 1;
    float a_640_628 = 1;
    alive = alpha;
    // Compute quad normal derivatives
    float3 N0 = QuadReadLaneAt(N,0u);
    if (!alive) { discard; return stage_output; }
    float3 dNdx = N1 - N0;
'''
        t=foliage_late(s)
        order=['tex.Sample','float4 c_b0','alive = alpha','Reject a fully dead quad','Unpack octahedral normal','float3 N =','QuadReadLaneAt','if (!alive)','float2 jitter','float  c_100_x','float3 vcol_rgb','float3 dNdx']
        self.assertEqual([t.index(x) for x in order],sorted(t.index(x) for x in order))
        self.assertEqual(t.count('float4 c_b0'),1)
        with self.assertRaises(ValueError):foliage_late(s.replace('float a_640_628','float something_else'))
    def test_empty(self):
        with tempfile.TemporaryDirectory() as d:
            p=Path(d)/'a.log';p.write_text('not timing');self.assertEqual(parse(p)['frames'],0)
            with self.assertRaises(ValueError):report(p,Path(d))
if __name__=='__main__':unittest.main()
