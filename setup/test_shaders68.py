import json,re,unittest,tempfile
from pathlib import Path
from unittest.mock import patch
import shaders68 as mod
import render51
ROOT=Path(__file__).resolve().parents[1]
SOURCE=(ROOT/'engine/shaders/replace'/(mod.NAME+'.hlsl')).read_text()

class Test68(unittest.TestCase):
    def test_guard_invariants(self):
        lines=SOURCE.splitlines()
        spans=mod.regions(lines)
        self.assertEqual(len(spans),19)
        for a,b in spans:
            body='\n'.join(lines[a:b])
            self.assertEqual(body.count('{'),body.count('}'))
            self.assertNotRegex(body,r'WaveActive|WaveIsFirst|GroupMemoryBarrier')
            for label in re.findall(r'live = live \|\| (j_\w+)',body):
                self.assertNotRegex('\n'.join(lines[457:a]),rf'\b{label}\s*=')
            self.assertFalse(any(a<x<b<y for x,y in spans))
        out=mod.specialize(SOURCE)
        restored=out.replace('    [branch] if (live) { // VOID68 region\n    {','    if (live) {').replace('    } // VOID68 region\n','')
        self.assertEqual(restored.strip(),SOURCE.strip())
        with self.assertRaises(ValueError):mod.specialize(SOURCE+' ')
    def test_registry(self):
        src=ROOT/'launcher/src-tauri/src'
        profiles=json.loads((src/'autobench_profiles.json').read_text())
        for key in ('V68','V68P'):
            self.assertIn('"'+profiles[key]+'"',(src/'render51.rs').read_text())
            self.assertEqual(list(profiles.values()).count(profiles[key]),1)
            self.assertIn('"'+key+'"',(src/'render63.rs').read_text())
        for key in ('T','V65L','V68'):self.assertIn(key,profiles)
    def test_build_isolation(self):
        with tempfile.TemporaryDirectory() as tmp:
            root=Path(tmp)
            for sub,_ in render51.HEAPS:
                path=root/'void65'/sub/(mod.NAME+'.dxil')
                path.parent.mkdir(parents=True,exist_ok=True)
                path.write_bytes(b'DXBCstock')
            base=render51.identity(root/'void65')
            def mock(env,src,out,heap,profile,headers):
                self.assertEqual(profile,'cs_6_6')
                out.write_bytes(b'DXBC'+src.read_bytes())
            with patch.object(mod.shaders66,'compile_one',mock):
                digest=mod.build(ROOT/'engine',root,root,{},base)
            self.assertNotEqual(digest,base)
            self.assertEqual(render51.identity(root/'void65'),base)
            with patch.object(mod.shaders66,'compile_one',side_effect=ValueError):
                with self.assertRaises(ValueError):mod.build(ROOT/'engine',root,root,{},base)
            self.assertEqual(render51.identity(root/'void68'),digest)
