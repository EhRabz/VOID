"""Regression coverage for relocated source caches and package completeness."""
import os
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest import TestCase, main
from unittest.mock import patch
import build_cache
import void_engine


class AppMakerCacheTests(TestCase):
    def test_consolidated_source(self):
        void_engine.verify_app_maker_source(void_engine.ROOT / 'engine')
        with TemporaryDirectory() as root:
            with self.assertRaisesRegex(RuntimeError, 'Incomplete App Maker source'):
                void_engine.verify_app_maker_source(Path(root))

    def test_phone_surface_and_flight_sources(self):
        root = void_engine.ROOT / 'engine'
        draw = (root/'crates/larp-gpu/src/draw.rs').read_text()
        lists = (root/'crates/larp-gpu/src/list.rs').read_text()
        core = (root/'crates/larp-core/src/phone_apps.rs').read_text()
        ui = (root/'crates/larp-hle/src/modules/gameinput.rs').read_text()
        motion = (root/'apps/larp/src/void_phone_motion.rs').read_text()
        self.assertIn('if !menu_open() { HOMESCREEN_SEEN.fetch_add',core)
        self.assertIn('generation - target.0 > 2',draw)
        self.assertIn('note_native_phone_copy()',draw)
        self.assertIn('state.finish_native_phone_target(host);',lists)
        self.assertIn('phone_render_watch(larp_gpu::overlay::native_phone_copy_count())',ui)
        self.assertIn('freeze_physics(b,t,true)?;collision(b,t,false)?;',motion)
        self.assertIn('freeze_physics(b,old.target,false)?;',motion)
        self.assertIn('let mut next=f.anchor;',motion)
        self.assertIn('flight_step(f.anchor',motion)

    def test_bundled_deflate_overrides_old_folder(self):
        env = {'LARP_DEFLATE_SRC': 'old directory'}
        build_cache.configure_deflate(void_engine.ROOT / 'engine', env)
        self.assertTrue(Path(env['LARP_DEFLATE_SRC'], 'libdeflate.h').is_file())
        self.assertNotEqual(env['LARP_DEFLATE_SRC'], 'old directory')
        with TemporaryDirectory() as root:
            with self.assertRaisesRegex(RuntimeError, 'Incomplete bundled libdeflate'):
                build_cache.configure_deflate(Path(root), env)

    def test_workspace_names(self):
        packages = build_cache.workspace_packages(void_engine.ROOT / 'engine')
        self.assertIn('larp-core', packages)
        self.assertIn('larp-deflate', packages)
        self.assertIn('larp', packages)

    def test_shared_cache_relocation_and_revision(self):
        with TemporaryDirectory() as root:
            root = Path(root)
            a, b, cache = root / 'old folder', root / '138', root / 'cache'
            for p in (a,b,cache/'release',cache/'dist'):
                p.mkdir(parents=True)
            env = {'CARGO_TARGET_DIR': str(cache)}
            packages = ['larp-deflate','larp-core','larp']
            def refresh(source, revision='one', profile='release'):
                build_cache.refresh_workspace_cache(source,env,profile,packages,revision,'engine')
            with patch.object(build_cache.subprocess,'run') as run:
                refresh(a)
                self.assertEqual(run.call_count, 1)
                self.assertEqual(run.call_args.args[0][-6:], ['-p','larp-deflate','-p','larp-core','-p','larp'])
                refresh(a); self.assertEqual(run.call_count,1)
                refresh(b); self.assertEqual(run.call_count,2)
                refresh(b,'two'); self.assertEqual(run.call_count,3)
                refresh(b,'two','dist'); self.assertEqual(run.call_count,4)
                refresh(b,'two'); self.assertEqual(run.call_count,4)

    def test_fresh_cache_and_failed_clean(self):
        with TemporaryDirectory() as root:
            root=Path(root)
            env={'CARGO_TARGET_DIR':str(root/'cache')}
            args=(root,env,'release',['larp'],'one','engine')
            with patch.object(build_cache.subprocess,'run') as run:
                build_cache.refresh_workspace_cache(*args)
                run.assert_not_called()
                tag=(root/'cache'/'CACHEDIR.TAG').read_text()
                self.assertTrue(tag.startswith('Signature: 8a477f597d28d172789f06886806bc55'))
                (root/'cache'/'release').mkdir()
                run.side_effect=RuntimeError('clean failed')
                with self.assertRaisesRegex(RuntimeError,'clean failed'):
                    build_cache.refresh_workspace_cache(root,env,'release',['larp'],'two','engine')
                run.reset_mock(side_effect=True)
                build_cache.refresh_workspace_cache(root,env,'release',['larp'],'two','engine')
                run.assert_called_once()

    def test_only_build_caches_are_marked(self):
        with TemporaryDirectory() as root:
            for name,mark in (('.rustc_info.json',True),('.void-engine-release-source-v2.sha256',True),('photo.jpg',False)):
                folder=Path(root)/name.strip('.'); folder.mkdir(); (folder/name).write_text('x')
                build_cache.mark_cargo_cache(folder)
                self.assertEqual((folder/'CACHEDIR.TAG').is_file(),mark)

    def test_build_scripts_resolve_at_runtime(self):
        for name in ('apps/larp/build.rs','crates/larp-deflate/build.rs'):
            source=(void_engine.ROOT/'engine'/name).read_text()
            self.assertIn('std::env::var_os("CARGO_MANIFEST_DIR")',source)
            self.assertNotIn('env!("CARGO_MANIFEST_DIR")',source)


if __name__ == '__main__':
    main()
