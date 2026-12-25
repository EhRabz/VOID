"""V79 launcher, translation and warm-cache wiring checks."""
import unittest, re
from pathlib import Path
root=Path(__file__).resolve().parents[1]
app=root/'launcher/src-tauri/src'
main=(app/'main.rs').read_text()
shader=root/'engine/crates/larp-shader/src'
gpu=root/'engine/crates/larp-gpu/src'
class Shader79(unittest.TestCase):
    def test_isolated_caches(self):
        lib=(shader/'lib.rs').read_text()
        switches=lib.split('pub const SWITCHES:',1)[1].split('];',1)[0]
        self.assertIn('"VOID_SHADER79"',switches)
        self.assertIn('include_str!("emit/bitcode/opt/schedule79.rs")',lib)
        run=(root/'engine/apps/larp/src/run.rs').read_text()
        self.assertEqual(len(set(re.findall('shaders-v79-[a-z]+',run))),4)
        self.assertEqual(run.count('cfg.cache_subdir(v79_shader_dir())'),2)
        self.assertIn('return cache_dir_at(&dir).context("Cannot open V79',run)
    def test_nvidia_gate_and_play(self):
        opt=(shader/'emit/bitcode/opt.rs').read_text()
        self.assertIn('mode79 & 3 != 0 && crate::emit::host_nvidia()',opt)
        self.assertIn('.env_remove("VOID_SHADER79")',main)
    def test_warm_stats(self):
        cache=(gpu/'shader_cache.rs').read_text()
        self.assertIn('bytes.extend_from_slice(b"V79A")',cache)
        self.assertIn('bytes.strip_suffix(b"V79A")?',cache)
        self.assertIn('and_then(|b| decode79(&b))',cache)
    def test_motion_guards(self):
        code=(shader/'emit/bitcode/opt/schedule79.rs').read_text()
        for needle in ('self.raw_srv_load(id).is_some()', 'args.contains(&V::Inst(other))',
                       'uses[id as usize]!=1','last[i as usize]>=end','pos.saturating_sub(12)'):
            self.assertIn(needle,code)
        self.assertNotIn('unsafe {',code)
