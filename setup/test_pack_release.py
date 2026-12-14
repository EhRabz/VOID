import hashlib, json, struct, tempfile, unittest
from pathlib import Path
from pack_release import pack, MAGIC

class PackTests(unittest.TestCase):
    def test_roundtrip_and_reject_old_engine(self):
        with tempfile.TemporaryDirectory() as d:
            root=Path(d)
            launcher, engine, marker, original, target=[root/n for n in ("launcher","engine","marker","original","VOID.exe")]
            launcher.write_bytes(b"MZlauncher")
            engine.write_bytes(b"MZpatched")
            original.write_bytes(b"MZoriginal")
            digest=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
            marker.write_text(json.dumps(dict(version="3.3.5", revision="r", binary=digest(engine), original=digest(original))))
            pack(launcher,engine,marker,original,target,"3.3.5","r",digest(original))
            b=target.read_bytes()
            a,m,o,magic=struct.unpack("<QQQ8s",b[-32:])
            self.assertEqual(magic,MAGIC)
            self.assertEqual(b[-32-a-m-o:-32],engine.read_bytes()+marker.read_bytes()+original.read_bytes())
            with self.assertRaises(ValueError):
                pack(launcher,engine,marker,original,target,"3.3.6","r",digest(original))
            self.assertEqual(target.read_bytes(),b)

if __name__ == "__main__":
    unittest.main()
