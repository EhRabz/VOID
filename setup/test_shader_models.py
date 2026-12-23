"""Shader models 6.6 to 6.10: compilers, engine folders, launcher choices and the Play settings test."""
import os, re, tempfile, unittest
from pathlib import Path
from unittest.mock import patch
import shader_build as sc

ROOT = Path(__file__).resolve().parents[1]
RS = ROOT / 'launcher/src-tauri/src'
MODELS = ['6.6', '6.7', '6.8', '6.9', '6.10']

def read(p): return (ROOT / p).read_text(encoding='utf-8')

class ShaderModels(unittest.TestCase):
    def configure(self, abilities):
        """The compilers `configure` names, given {name: highest minor version it compiles}."""
        with tempfile.TemporaryDirectory() as d:
            root = Path(d); (root / 'src/shaders/replace').mkdir(parents=True)
            (root / 'src/apps/larp/src').mkdir(parents=True)
            (root / 'src/apps/larp/src/replace_build_flags.rs').write_text('')
            tools = []
            for name in abilities:
                p = root / name / 'dxc.exe'; p.parent.mkdir(); p.write_bytes(name.encode()); tools.append(p.resolve())
            def probe(p, profile): return int(profile.rsplit('_', 1)[1]) <= abilities[p.parent.name]
            env = {}
            with patch.dict(os.environ, {'LOCALAPPDATA': str(root / 'lad')}), patch.object(sc, 'candidates', lambda: iter(tools)), \
                 patch.object(sc, 'probe', side_effect=probe):
                for k in ('DXC', 'DXC_6_10'): os.environ.pop(k, None)
                sc.configure(root / 'src', root / 'work', env)
            return {k: Path(v).parent.name for k, v in env.items() if re.fullmatch(r'DXC(_6_\d+)?', k)}

    def test_compiler_for_each_model(self):
        self.assertEqual(self.configure({'kit': 8, 'new': 10}),
                         {'DXC': 'kit', 'DXC_6_7': 'kit', 'DXC_6_8': 'kit', 'DXC_6_9': 'new', 'DXC_6_10': 'new'})
        self.assertEqual(self.configure({'kit': 8}), {'DXC': 'kit', 'DXC_6_7': 'kit', 'DXC_6_8': 'kit'})
        self.assertEqual(self.configure({'old': 6}), {'DXC': 'old'})

    def test_same_models_everywhere(self):
        self.assertIn('const NEWER_MODELS: [u8; 4] = [7, 8, 9, 10];', read('engine/apps/larp/build.rs'))
        self.assertIn('const NEWER: [&str; 4] = ["6_7", "6_8", "6_9", "6_10"];', read('engine/crates/larp-gpu/src/shader_replace.rs'))
        rust = re.search(r'MODELS:\[&str;5\]=\[([^\]]*)\]', (RS / 'sm610.rs').read_text(encoding='utf-8'))[1]
        self.assertEqual(re.findall(r'"([^"]+)"', rust), MODELS)
        field = re.search(r"\{key:'VOID_SHADER_MODEL'.*?\]\]\}", read('launcher/src/main.ts'))[0]
        self.assertEqual(re.findall(r"\['([^']+)'", field), ['auto'] + MODELS)

    def test_automatic_is_the_default(self):
        main = (RS / 'main.rs').read_text(encoding='utf-8')
        self.assertIn('("VOID_SHADER_MODEL","auto")', main)
        # The engine is given the model itself, after the loop that passes the settings as they are.
        self.assertLess(main.index('for(k,d)in REQUIRED{cmd.env('), main.index('cmd.env("VOID_SHADER_MODEL",&shader_model)'))
        self.assertNotIn("VOID_SHADER_MODEL='6.6'", read('launcher/src/main.ts'))

    def test_play_settings_test(self):
        bench = (RS / 'autobench.rs').read_text(encoding='utf-8')
        self.assertLess(bench.index('let play_config=config.clone();'), bench.index('("VOID_SHADER_MODEL","6.10")'))
        self.assertIn('if play {play_config.clone()} else {config.clone()},Some(!play)', bench)
        main = (RS / 'main.rs').read_text(encoding='utf-8')
        for unforced in ('if auto.is_some_and(|r|!r.play){cmd.env("LARP_NO_MODS","1");}',
                         'if let Some(r)=auto.filter(|r|!r.play) {',
                         'if controlled || auto.is_some_and(|r|!r.play) { cmd.env("LARP_REFLEX","on"); }'):
            self.assertIn(unforced, main)

if __name__ == '__main__': unittest.main()
