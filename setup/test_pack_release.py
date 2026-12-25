import hashlib, json, struct, tempfile, unittest
from pathlib import Path
from ci_release import verify_checkout, ROOT
from pack_release import pack, MAGIC, NATIVE_MAGIC

class PackTests(unittest.TestCase):
    def test_checkout_matches_launcher(self):
        self.assertTrue(verify_checkout())

    def test_private_build_ignores_release_metadata(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            for name in ["launcher/package.json", "launcher/src-tauri/tauri.conf.json",
                         "launcher/src-tauri/Cargo.toml", "launcher/src-tauri/Cargo.lock"]:
                (root/name).parent.mkdir(parents=True, exist_ok=True)
                (root/name).write_bytes((ROOT/name).read_bytes())
            expected = verify_checkout()
            self.assertEqual(verify_checkout(root), expected)
            for stale in ["invalid", '{"version":"0.0.1","channel":"experimental"}']:
                (root/"update.json").write_text(stale)
                self.assertEqual(verify_checkout(root), expected)
            (root/"launcher/src-tauri/tauri.conf.json").write_text('{"version":"0.0.0"}')
            with self.assertRaisesRegex(ValueError, "tauri.conf.json"):
                verify_checkout(root)

    def test_roundtrip_and_reject_old_engine(self):
        with tempfile.TemporaryDirectory() as d:
            root=Path(d)
            launcher, engine, marker, original, native, target=[root/n for n in ("launcher","engine","marker","original","native","VOID.exe")]
            launcher.write_bytes(b"MZlauncher")
            engine.write_bytes(b"MZpatched")
            original.write_bytes(b"MZoriginal")
            native.write_bytes(b"MZnative")
            digest=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
            marker.write_text(json.dumps(dict(version="3.3.5", revision="r", binary=digest(engine), original=digest(original))))
            pack(launcher,engine,marker,original,native,target,"3.3.5","r",digest(original))
            b=target.read_bytes()
            a,m,o,magic=struct.unpack("<QQQ8s",b[-32:])
            self.assertEqual(magic,MAGIC)
            self.assertEqual(b[-32-a-m-o:-32],engine.read_bytes()+marker.read_bytes()+original.read_bytes())
            before=b[:-32-a-m-o]
            size,digested,magic=struct.unpack("<Q32s8s",before[-48:])
            self.assertEqual((magic,digested),(NATIVE_MAGIC,hashlib.sha256(native.read_bytes()).digest()))
            self.assertEqual(before[:-48],launcher.read_bytes()+native.read_bytes())
            self.assertEqual(size,native.stat().st_size)
            with self.assertRaises(ValueError):
                pack(launcher,engine,marker,original,native,target,"3.3.6","r",digest(original))
            self.assertEqual(target.read_bytes(),b)

if __name__ == "__main__":
    unittest.main()
