"""Portable source-level guards for the mixed Windows startup path."""
from pathlib import Path
import unittest
ROOT=Path(__file__).resolve().parents[1]
MOD=(ROOT/'engine/apps/larp/src/mods.rs').read_text()
MANAGER=(ROOT/'launcher/src-tauri/src/mod_manager.rs').read_text()

class Order691(unittest.TestCase):
    def test_bootstrap_once_before_native(self):
        body=MOD.split('pub fn load_mods() {',1)[1].split('fn managed_module',1)[0]
        self.assertLess(body.index('bootstrap_vise('),body.index('load_managed('))
        self.assertEqual(MOD.count('bootstrap_vise(Path::new('),1)
    def test_title_barriers(self):
        body=MOD.split('pub fn load_title_mods(base:usize)',1)[1].split('#[cfg(not(windows))]',1)[0]
        self.assertLess(body.index('wait_for_vise('),body.index('init_title_mods(base)'))
        self.assertLess(body.index('init_title_mods(base)'),body.index('managed_module(path)'))
        self.assertIn('ONCE.swap',body)
        self.assertIn('if !init_title_mods(base)',body)
    def test_mixed_profile(self):
        self.assertIn('let mixed=!p.title.is_empty() || !p.vise.is_empty()',MANAGER)
        self.assertIn('env_remove("VOID_MOD_LAST")',MANAGER)
        self.assertIn('env("VOID_MOD_LAST",&dll);',MANAGER)
        self.assertIn('villain-wear.dll',MANAGER)
    def test_ready_guards(self):
        for guard in ('status.image!=base as u64','status.size!=24','vise_core_get_status','script-thread inline hook installed at','Duration::from_secs(6)'):
            self.assertIn(guard,MOD)
