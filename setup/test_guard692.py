"""Cross-check the integrated profile, engine marker and launcher telemetry contract."""
from pathlib import Path
import unittest, re, json

ROOT=Path(__file__).resolve().parents[1]
GPU=ROOT/'engine/crates/larp-gpu/src'
TAURI=ROOT/'launcher/src-tauri'
def source(p):
    return p.read_text(encoding="utf-8")

class Guard692(unittest.TestCase):
    def test_release(self):
        versions=[json.loads(source(p))['version'] for p in [ROOT/'launcher/package.json',TAURI/'tauri.conf.json']]
        versions.append(re.search(r'^version = "([^"]+)"',source(TAURI/'Cargo.toml'),re.M)[1])
        versions.extend(re.findall(r'name = "void-launcher"\s+version = "([^"]+)"',source(TAURI/'Cargo.lock')))
        self.assertEqual(versions,['1.0.3']*4)

    def test_full_build_marker(self):
        engine=source(ROOT/'setup/void_engine.py')
        self.assertIn("'void692_guard':1",engine)
        self.assertIn("marker.get('void692_guard')==1",engine)
        main=source(TAURI/'src/main.rs')
        self.assertEqual(main.count('marker["void692_guard"]!=1'),2)
        self.assertIn('"v692-original-queues"',main)

    def test_original_queues(self):
        graph=source(GPU/'frame61.rs')
        self.assertIn('Ok("adaptive63") if crate::frame63::integrated69() => Mode::Observe69',graph)
        route=graph.split('pub(crate) fn route(')[1].split('pub(crate) fn commit(')[0]
        self.assertEqual(len(re.findall(r'after\[\w+\] = ',route)),2)
        self.assertEqual(route.count('if mode != Mode::Observe69'),2)
        self.assertNotIn('Observe69',route.split('if mode != Mode::Observe69')[0])
        self.assertNotIn('integrated69()',source(GPU/'barriers.rs'))
        self.assertNotIn('integrated69()',source(GPU/'frame63.rs').split('fn batch()')[1].split('}')[0])

    def test_log_contract(self):
        report=source(GPU/'frame61.rs').split('"VOID61_GRAPH ')[1].split('"')[0]
        evidence=source(TAURI/'src/render63.rs').split('fn original_queues(')[1].split('pub(super) fn evidence')[0]
        self.assertEqual(set(re.findall('"([a-z_]+)"',evidence))-set(re.findall(r'(\w+)=',report)),set())
        self.assertIn('original_queues={}',source(GPU/'frame63.rs'))
        self.assertIn('crate::frame63::stall_snapshot()',source(GPU/'stall.rs'))
