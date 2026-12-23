"""V79 launcher, translation and warm-cache wiring checks."""
import unittest, re, json
from pathlib import Path
root=Path(__file__).resolve().parents[1]
app=root/'launcher/src-tauri/src'
ui=(root/'launcher/src/main.ts').read_text()
bench=(app/'autobench.rs').read_text()
main=(app/'main.rs').read_text()
shader=root/'engine/crates/larp-shader/src'
gpu=root/'engine/crates/larp-gpu/src'
class Shader79(unittest.TestCase):
    def test_queue_ids(self):
        labels=json.loads(re.search(r'benchProfiles:Record<string,string>=(\{.*?\});',ui)[1])
        self.assertEqual(re.search("autoCodes='([^']+)'",ui)[1],'V79C,V79')
        self.assertIn('V79C,V79L,V79R,V79,V79,V79R,V79L,V79C',ui)
        for name,mode in [('V79L',1),('V79R',2),('V79',3),('V79C',4)]:
            self.assertIn(name,labels)
            self.assertIn(f'"{name}"=>{mode}',bench)
        self.assertIn('"V79C" | "V79L" | "V79R" | "V79" => Some(("T","8-off"))',bench)
    def test_isolated_caches(self):
        lib=(shader/'lib.rs').read_text()
        switches=lib.split('pub const SWITCHES:',1)[1].split('];',1)[0]
        self.assertIn('"VOID_SHADER79"',switches)
        self.assertIn('include_str!("emit/bitcode/opt/schedule79.rs")',lib)
        run=(root/'engine/apps/larp/src/run.rs').read_text()
        self.assertEqual(len(set(re.findall('shaders-v79-[a-z]+',run))),4)
        self.assertEqual(run.count('cfg.cache_subdir(v79_shader_dir())'),2)
        self.assertIn('return cache_dir_at(&dir).context("Cannot open V79',run)
        self.assertIn('join("forge/pipelines/v79").join(r.shader79.to_string())',main)
    def test_nvidia_gate_and_play(self):
        opt=(shader/'emit/bitcode/opt.rs').read_text()
        self.assertIn('mode79 & 3 != 0 && crate::emit::host_nvidia()',opt)
        self.assertIn('cmd.env_remove("VOID_SHADER79")',main)
        self.assertLess(main.index('if r.shader79!=0'),main.index('cmd.env("VOID_SHADER79"'))
        self.assertIn('stats79["nvidia"].as_u64()!=Some(1)',bench)
        self.assertIn('stats79["reads"].as_u64().unwrap_or(0)==0',bench)
    def test_warm_stats(self):
        cache=(gpu/'shader_cache.rs').read_text()
        self.assertIn('bytes.extend_from_slice(b"V79A")',cache)
        self.assertIn('bytes.strip_suffix(b"V79A")?',cache)
        self.assertIn('and_then(|b| decode79(&b))',cache)
        self.assertIn('summary["v79_shader_pairs"]',bench)
    def test_motion_guards(self):
        code=(shader/'emit/bitcode/opt/schedule79.rs').read_text()
        for needle in ('self.raw_srv_load(id).is_some()', 'args.contains(&V::Inst(other))',
                       'uses[id as usize]!=1','last[i as usize]>=end','pos.saturating_sub(12)'):
            self.assertIn(needle,code)
        self.assertNotIn('unsafe {',code)
