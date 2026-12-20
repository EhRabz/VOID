import unittest, tempfile, json
from pathlib import Path
from recall import Audit, KEYS, parse_line
from forge import report
import void_engine

def line(n):
    return "INFO mip: VOID_RECALL_V1 "+" ".join(f"{k}={0 if k=='skipped' else n}" for k in KEYS)
class RecallTests(unittest.TestCase):
    def test_snapshot(self):
        a=Audit();a.add(line(5));a.add(line(10));self.assertEqual(a.result()['totals']['copy_parts'],10);self.assertEqual(a.reports,2)
    def test_invalid(self):
        a=Audit();a.add(line(10));a.add(line(5));a.add(line(15).replace('skipped=0','skipped=1'));self.assertEqual(a.invalid,2);self.assertEqual(a.reports,1)
    def test_patch(self):
        source='pub(crate) fn take() -> Vec<Op> {\n    std::mem::take(&mut *OPS.lock().unwrap_or_else(|e| e.into_inner()))\n}\nfn add(i: usize, n: u64) {\n}\npub(crate) fn line(frames: f64) {\n}'
        out=void_engine.recall_audit(source);self.assertIn('recall_audit::observe(&ops);\n    ops',out);self.assertIn('recall_audit::note(i, n);',out);self.assertIn('recall_audit::line();',out)
        with self.assertRaises(RuntimeError):void_engine.recall_audit(source.replace('fn take()', 'fn take2()'))
    def test_report_no_fps(self):
        with tempfile.TemporaryDirectory() as d:
            p=Path(d)/'test.log';p.write_text('[Forge] '+json.dumps({'forge_mode':'recall'})+'\n'+line(3));r=report(p,Path(d)/'reports');self.assertEqual(r['recall']['totals']['copy_parts'],3)
    def test_missing(self):
        with tempfile.TemporaryDirectory() as d:
            p=Path(d)/'test.log';p.write_text('[Forge] {"forge_mode":"recall"}');self.assertRaises(ValueError,report,p,Path(d)/'reports')
if __name__=='__main__':unittest.main()
