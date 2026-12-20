import unittest
from pathlib import Path
import render51


class ShadowTileTest(unittest.TestCase):
    def test_only_tile_reads_change(self):
        path=Path(__file__).resolve().parents[1]/'engine'/'shaders'/'replace'/(render51.NAMES[0]+'.hlsl')
        original=path.read_text(encoding='utf-8')
        result=render51.shadow62_source(original)
        self.assertEqual(result.split('        uint tile = 0u;')[0],original.split('        uint group = group_id.x')[0])
        self.assertEqual(result.split('        s87 = (tile &')[1],original.split('        s87 = (tile &')[1])
        self.assertEqual(result.count('tile = WaveReadLaneFirst(tile);'),1)
        self.assertEqual(result.count('typed_rw_x('),original.count('typed_rw_x('))
        with self.assertRaises(ValueError):
            render51.shadow62_source(original.replace('group_id.x','gi'))

    def test_lane_broadcast(self):
        for wave in (4,8,16,32,64,128):
            for word in (0,0x12345678,0xfedcba09,0xffffffff):
                lanes=[word]+[0]*(wave-1)
                self.assertEqual([lanes[0] for _ in lanes],[word]*wave)

    def test_two_heap_install_and_failed_rebuild_preserves_old(self):
        from unittest.mock import patch
        import tempfile
        import subprocess
        engine=Path(__file__).resolve().parents[1]/'engine'
        with tempfile.TemporaryDirectory() as d:
            root=Path(d)
            stock=root/'bin'/'shader-replace'
            name=render51.NAMES[0]+'.dxil'
            for folder in ('','heap-2097152','nvidia-od'):
                (stock/folder).mkdir(parents=True,exist_ok=True)
                (stock/folder/name).write_bytes(b'DXBC-stock')
            def fake_dxc(args,env,check):
                self.assertTrue(check)
                text=Path(args[-3]).read_text()
                self.assertIn('tile = WaveReadLaneFirst(tile);',text)
                heap=next(a for a in args if a.startswith('-DLARP_VIEW_HEAP_SIZE='))
                Path(args[-1]).write_bytes(b'DXBC'+heap.encode())
            def build():
                return render51.build62(engine,root,root/'bin',{'DXC':'test-compiler'})
            with patch('render51.subprocess.run',side_effect=fake_dxc) as run:
                sha=build()
                self.assertEqual(run.call_count,2)
            target=root/'bin'/'void62'
            self.assertEqual(sha,render51.identity(target))
            for folder,heap in render51.HEAPS:
                self.assertIn(str(heap).encode(),(target/folder/name).read_bytes())
                self.assertEqual((stock/folder/name).read_bytes(),b'DXBC-stock')
            self.assertEqual((target/'nvidia-od'/name).read_bytes(),b'DXBC-stock')
            with patch('render51.subprocess.run',side_effect=subprocess.CalledProcessError(1,'test')):
                with self.assertRaises(subprocess.CalledProcessError):
                    build()
            self.assertEqual(render51.identity(target),sha)
