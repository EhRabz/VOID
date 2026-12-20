import json, os, tempfile, unittest
from pathlib import Path
from unittest.mock import patch
import shader_build as sc

class ShaderBuildTests(unittest.TestCase):
    def test_cache_hit_flags_and_corruption(self):
        with tempfile.TemporaryDirectory() as d:
            root=Path(d);src=root/'a.hlsl';src.write_bytes(b'first')
            compiler=root/'dxc.exe';compiler.write_bytes(b'compiler')
            out=root/'a.dxil';stats=root/'stats';stats.mkdir()
            env={'VOID_DXC_IDENTITIES':json.dumps({str(compiler.resolve()):'test'}),
                 'VOID_SHADER_INPUTS':'includes','VOID_DXC_CACHE':str(root/'objects'),'VOID_DXC_STATS':str(stats)}
            calls=[]
            def fake(args):
                calls.append(args)
                Path(args[args.index('-Fo')+1]).write_bytes(b'DXBC'+bytes([len(calls)]))
                return type('Result',(),{'returncode':0})()
            with patch.dict(os.environ,env),patch.object(sc.subprocess,'run',side_effect=fake):
                args=['-T','cs_6_6',str(src),'-Fo',str(out)]
                self.assertEqual(sc.run_cached(str(compiler),args),0)
                self.assertEqual(sc.run_cached(str(compiler),args),0)
                self.assertEqual(len(calls),1)
                src.write_bytes(b'changed')
                sc.run_cached(str(compiler),args)
                self.assertEqual(len(calls),2)
                args[1]='cs_6_10'
                sc.run_cached(str(compiler),args)
                self.assertEqual(len(calls),3)
                for p in (root/'objects').rglob('*'):
                    if p.is_file() and p.suffix!='.json': p.write_bytes(b'bad')
                sc.run_cached(str(compiler),args)
                self.assertEqual(len(calls),4)
if __name__=='__main__': unittest.main()
