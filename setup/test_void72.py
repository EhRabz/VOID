import json
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
RS = ROOT / 'launcher/src-tauri/src'
ENGINE = ROOT / 'engine/crates'

class ExperimentRoutes(unittest.TestCase):
    def test_isolated_modes(self):
        profiles = json.loads((RS / 'autobench_profiles.json').read_text())
        self.assertEqual([profiles[k] for k in ['V72','V73','V74']], ['void72','void73','void74'])
        main = (RS / 'main.rs').read_text()
        self.assertIn('matches!(requested_mode,"void72"|"void74")', main)
        self.assertIn('matches!(requested_mode,"void73"|"void74")', main)
        self.assertIn('else if pressure72 || traversal73 || cascade75 || cascade76 {\n    ("' + profiles['T'] + '"', main)
        self.assertIn('cmd.env("VOID_SHADER_PRESSURE72",if pressure72{"1"}else{"0"})', main)
        self.assertIn('cmd.env("VOID_RT_TRAVERSAL73",if traversal73{"1"}else{"0"})', main)
        self.assertIn('forge/pipelines/void72-pressure', main)

    def test_cache_and_telemetry(self):
        shader = (ENGINE / 'larp-shader/src/lib.rs').read_text()
        self.assertIn('"VOID_SHADER_PRESSURE72"', shader)
        self.assertIn('include_str!("emit/bitcode/opt/pressure72.rs")', shader)
        rt = (ENGINE / 'larp-gpu/src/rt.rs').read_text()
        self.assertIn('traversal73_flags(top, flags, FAST_BUILD, FAST_TRACE)', rt)
        self.assertIn('if top { (flags & !build) | trace } else { flags }',rt)
        report = (RS / 'autobench.rs').read_text()
        self.assertIn('VOID72_74 ', report)
        self.assertIn('async_pairs', report)
        self.assertIn("autoCodes='V79C,V79'",(ROOT/'launcher/src/main.ts').read_text())

if __name__ == '__main__':
    unittest.main()

class V77CacheTests(unittest.TestCase):
    def test_v77_diagnostic_route(self):
        main = (RS / 'main.rs').read_text()
        self.assertIn('let mrt77=forge && auto.is_some() && !warm_cache && requested_mode=="void77"', main)
        self.assertIn('cmd.env("VOID_MRT77",if mrt77 {"1"} else {"0"})', main)
        self.assertIn('join("forge/pipelines/void77").join(if modern {"sm610"} else {"sm66"})', main)
        self.assertIn('else if modern {let pipelines=cache.join("sm610-pipelines")', main)
        self.assertIn('let diagnostic=gpu_timing || matches!(canonical.as_str(),"V77"', (RS / 'autobench.rs').read_text())

    def test_v77_no_play_fallback(self):
        code = (ROOT / 'engine/apps/larp/src/run.rs').read_text()
        branch = code.split('if std::env::var("VOID_MRT77").as_deref() == Ok("1") {', 1)[1].split('    }', 1)[0]
        self.assertIn('pipelines_override(env.as_deref(), None)', branch)
        self.assertIn('cache_dir_at(&dir).context(', branch)
        self.assertIn('return Ok(dir);', branch)
        self.assertNotIn('cfg.cache_subdir', branch)
