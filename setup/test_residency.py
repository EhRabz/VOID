import unittest, tempfile, json
from pathlib import Path
from recall import ResidencyAudit, RESIDENCY_KEYS
from test_recall import line as audit_line
from forge import report
import void_engine

def line(n,policy='adaptive',changed=None):
    return 'VOID_RECALL_RESIDENCY_V1 policy='+policy+' '+' '.join(f'{k}={n if k!="changed_victims" or changed is None else changed}' for k in RESIDENCY_KEYS)
class ResidencyTests(unittest.TestCase):
    def test_monotone(self):
        a=ResidencyAudit();a.add(line(10));a.add(line(20));a.add(line(15));self.assertEqual(a.result()['totals']['requests'],20);self.assertEqual(a.invalid,1)
    def test_policy_and_baseline(self):
        a=ResidencyAudit();a.add(line(10,'lru',0));a.add(line(20,'adaptive'));a.add(line(20,'lru'));self.assertEqual(a.result()['policy'],'lru');self.assertEqual(a.invalid,2)
    def test_report_modes(self):
        with tempfile.TemporaryDirectory() as d:
            p=Path(d)/'r.log';p.write_text('[Forge] '+json.dumps({'forge_mode':'recall-adaptive','residency_policy':'adaptive'})+'\n'+audit_line(10)+'\n'+line(10));r=report(p,Path(d)/'out');self.assertEqual(r['residency']['policy'],'adaptive')
            p.write_text('[Forge] {"forge_mode":"recall-adaptive","residency_policy":"adaptive"}\n'+audit_line(10)+'\n'+line(10,'lru',0));self.assertRaises(ValueError,report,p,Path(d)/'out')
    def test_transform(self):
        # Exact pinned Store anchors; unrelated budget/retirement statements must survive.
        src='''    by_name: HashMap<Name, Stored>,
    fn find(&mut self, name: Name, key: &[u32; 14], texinfo: usize) -> Option<(Arc<Hosted>, Option<Arc<Hashes>>)> {
        let Some(s) = self.by_name.get_mut(&name) else {
        if s.users == 0 {
            self.kept.remove(&s.since);
        let (_, name) = self.kept.pop_first()?;
        let s = self.by_name.remove(&name)?;
        self.kept_bytes = self.kept_bytes.saturating_sub(s.bytes);
        self.going.push_back((crate::host::started(), frame, s.bytes));
    recall_audit::line();'''
        out=void_engine.adaptive_residency(src);self.assertIn('recall_history: Option<recall_residency::History>',out);self.assertIn('self.kept.pop_first()?.1',out);self.assertIn('self.kept_bytes = self.kept_bytes.saturating_sub(s.bytes);',out);self.assertIn('self.going.push_back((crate::host::started(), frame, s.bytes));',out)
        with self.assertRaises(RuntimeError):void_engine.adaptive_residency(src.replace('self.kept.pop_first()?','self.kept.pop_last()?'))
if __name__=='__main__':unittest.main()
