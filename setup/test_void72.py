import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ENGINE = ROOT / 'engine/crates'

class ExperimentRoutes(unittest.TestCase):
    def test_cache_and_telemetry(self):
        shader = (ENGINE / 'larp-shader/src/lib.rs').read_text()
        self.assertIn('"VOID_SHADER_PRESSURE72"', shader)
        self.assertIn('include_str!("emit/bitcode/opt/pressure72.rs")', shader)
        rt = (ENGINE / 'larp-gpu/src/rt.rs').read_text()
        self.assertIn('traversal73_flags(top, flags, FAST_BUILD, FAST_TRACE)', rt)
        self.assertIn('if top { (flags & !build) | trace } else { flags }',rt)

if __name__ == '__main__':
    unittest.main()

class V77CacheTests(unittest.TestCase):
    def test_v77_no_play_fallback(self):
        code = (ROOT / 'engine/apps/larp/src/run.rs').read_text()
        branch = code.split('if std::env::var("VOID_MRT77").as_deref() == Ok("1") {', 1)[1].split('    }', 1)[0]
        self.assertIn('pipelines_override(env.as_deref(), None)', branch)
        self.assertIn('cache_dir_at(&dir).context(', branch)
        self.assertIn('return Ok(dir);', branch)
        self.assertNotIn('cfg.cache_subdir', branch)
