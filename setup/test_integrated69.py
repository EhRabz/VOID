"""Portable checks for the private 6.9 source distribution."""
import json
import random
import unittest
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
RS=ROOT/'launcher/src-tauri/src'
GPU=ROOT/'engine/crates/larp-gpu/src'
class Integrated69(unittest.TestCase):
    def test_route(self):
        profiles=json.loads((RS/'autobench_profiles.json').read_text())
        main=(RS/'main.rs').read_text()
        routes=(RS/'render51.rs').read_text()
        for key,timing in [('V69','false'),('V69P','true')]:
            value=profiles[key]
            self.assertEqual(list(profiles.values()).count(value),1)
            self.assertIn(value,main)
            self.assertIn(f'"{value}" => ("{profiles["V6"]}", "adaptive63", {timing})',routes)
            self.assertIn('"'+key+'"',(RS/'autobench.rs').read_text())
        self.assertIn('forgeMode:play70?',(ROOT/'launcher/src/main.ts').read_text())
        self.assertIn('if play69',main)
        self.assertIn('env("VOID_ASYNC_LAB","5-on")',main)
        self.assertIn('env("LARP_ONE_QUEUE","0")',main)
        self.assertIn('LARP_VOID69',(ROOT/'engine/crates/larp-shader/src/lib.rs').read_text())
    def test_integer_model(self):
        rand=random.Random(69)
        for w in (1,4,8,16,32,64):
            mask=(1<<w)-1
            for i in range(12000):
                x,d,c=[rand.getrandbits(w) for _ in range(3)]
                n=i%w
                self.assertEqual(((x>>n)<<n),x&(mask<<n))
                self.assertEqual(((x<<n)&mask)>>n,x&(mask>>n))
                if d>>n==mask>>n:self.assertEqual((x&d)>>n,x>>n)
                if not (~d&(mask>>n)):self.assertEqual(((x&d)<<n)&mask,(x<<n)&mask)
                if not d&c:
                    self.assertEqual((x|d)&c,x&c)
                    self.assertEqual((x^d)&c,x&c)
                if d|c==mask:self.assertEqual((x&d)|c,x|c)
                if not d&~c:self.assertEqual((x^d)|c,x|c)
                self.assertEqual(((x-d)&mask)+c & mask,(x+((c-d)&mask))&mask)
                self.assertEqual(((x+d)&mask)-c & mask,(x+((d-c)&mask))&mask)
                self.assertEqual(((x-d)&mask)-c & mask,(x-((d+c)&mask))&mask)
    def test_exact_copy_model(self):
        rand=random.Random(69)
        for _ in range(2000):
            ranges=sorted(tuple(sorted(rand.sample(range(100),2))) for _ in range(12))
            out=[]
            for a,b in ranges:
                if out and out[-1][0]<=a<=out[-1][1]:
                    out[-1]=(out[-1][0],max(b,out[-1][1]))
                else:out.append((a,b))
            covered=lambda rs:{i for a,b in rs for i in range(a,b)}
            self.assertEqual(covered(ranges),covered(out))
    def test_rotating_sampler(self):
        selected=set()
        for n in range(4096,4096+16*128):
            if n%16==(((n//16)*0x9e3779b97f4a7c15)&((1<<64)-1))>>60:selected.add(n%16)
        self.assertEqual(selected,set(range(16)))
    def test_marker(self):
        self.assertIn("'void69_backend':1",(ROOT/'setup/void_engine.py').read_text())
        self.assertIn('integrated69={} exact_folds69={}',(GPU/'frame63.rs').read_text())
        for f in [ROOT/'launcher/package.json',RS.parent/'tauri.conf.json']:
            self.assertEqual(json.loads(f.read_text())['version'],'1.0.2')
