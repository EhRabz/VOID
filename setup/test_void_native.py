import hashlib, json, os, re, tempfile, unittest
from pathlib import Path
from unittest import mock
import void_native
from void_native import ROOT, NATIVE, GAME

class NativeTests(unittest.TestCase):
    def test_the_three_names_are_the_same_everywhere(self):
        read=lambda p:(NATIVE/p).read_text(encoding='utf-8')
        parts=read('apps/void-native/src/parts.rs')
        manifest=read('game/apps/game/Cargo.toml')
        self.assertIn('name = "void_native"',manifest)
        self.assertIn('name = "void-native-make"',manifest)
        for name in void_native.PARTS:
            self.assertIn(f'"{name}"',parts)
            self.assertIn(f'"{name}"',read('apps/void-native/build.rs'))
        self.assertIn('"void_native.dll"',read('game/crates/darner-pc/src/system/program.rs'))
        launcher=(ROOT/'launcher/src-tauri/src/updater.rs').read_text(encoding='utf-8')
        for name in ('void-native.exe','void-game.exe'): self.assertIn(f'"{name}"',launcher)

    def test_starter_and_library_are_for_the_same_game(self):
        find=lambda p:re.search(r'"([0-9a-f]{64})"',(NATIVE/p).read_text(encoding='utf-8')).group(1)
        builds=set()
        for p in (GAME/'crates').rglob('title*.rs'):
            builds|=set(re.findall(r'BUILD: &str = "([0-9a-f]{64})"',p.read_text(encoding='utf-8')))
        self.assertEqual(builds,{find('apps/void-native/src/main.rs')})

    def test_starter_has_the_version_of_the_launcher(self):
        version=json.loads((ROOT/'launcher/package.json').read_text(encoding='utf-8'))['version']
        self.assertIn(f'[workspace.package]\nversion = "{version}"',(NATIVE/'Cargo.toml').read_text(encoding='utf-8'))
        self.assertIn(f'name = "void-native"\nversion = "{version}"',(NATIVE/'Cargo.lock').read_text(encoding='utf-8'))

    def test_ready_only_for_this_source_and_this_file(self):
        with tempfile.TemporaryDirectory() as d:
            d=Path(d); exe=d/'x.exe'; marker=d/'native.json'
            with mock.patch.multiple(void_native,BIN=exe,MARKER=marker,revision=lambda:'r'):
                self.assertFalse(void_native.ready())
                exe.write_bytes(b'MZ')
                marker.write_text(json.dumps({'binary':hashlib.sha256(b'MZ').hexdigest(),'revision':'r'}))
                self.assertTrue(void_native.ready())
                exe.write_bytes(b'MZ2')
                self.assertFalse(void_native.ready())

    def test_a_long_folder_is_refused_with_a_way_out(self):
        with mock.patch.object(void_native,'sources',lambda:[Path('C:/'+'x'*260)]):
            with self.assertRaisesRegex(RuntimeError,'shorter'): void_native.check_paths()

    def test_source_fits_a_usual_folder(self):
        longest=max(len(p.relative_to(ROOT).as_posix()) for p in void_native.sources())
        self.assertLess(longest,150)

if __name__=='__main__': unittest.main()
