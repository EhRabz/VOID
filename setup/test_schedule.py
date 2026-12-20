import unittest, tempfile, json
from pathlib import Path
from schedule import ScheduleAudit, KEYS
from forge import report

def line(policy='baseline',queue='graphics',**values):
    return f'VOID_SCHEDULE_V1 policy={policy} queue={queue} '+' '.join(f'{k}={values.get(k,0)}' for k in KEYS)
class ScheduleTests(unittest.TestCase):
    def test_cumulative_and_queues(self):
        a=ScheduleAudit();a.add(line(queries=4));a.add(line(queries=8));a.add(line(queue='compute',queries=2));r=a.result();self.assertEqual(r['totals']['queries'],10);self.assertTrue(r['complete']);self.assertEqual(r['reports'],3)
    def test_bad_policy_and_nonmonotonic(self):
        a=ScheduleAudit();a.add(line(queries=5));a.add(line(queries=4));a.add(line('memo',queries=9));a.add(line(memo_hits=1,queries=9));a.add('VOID_SCHEDULE_V1 invalid');self.assertEqual(a.result()['invalid'],4);self.assertEqual(a.result()['totals']['queries'],5)
    def test_memo_and_incomplete(self):
        a=ScheduleAudit();a.add(line('memo',memo_hits=9,queries=4));self.assertEqual(a.result()['totals']['memo_hits'],9);self.assertFalse(a.result()['complete'])
    def test_native_report_and_policy(self):
        with tempfile.TemporaryDirectory() as d:
            p=Path(d)/'test.log';out=Path(d)/'reports';sample='24.0 fps, 41.7 ms/frame (4.1 ms preparing: copies 0.0 ms 0.2 MB; 0.0 ms on the GPU; 0.0 ms copying back 0.0 MB), 7547 draws/frame; dropped per frame: 0 without a host pipeline (0 being made), 0 indirect executions; the card about 98% busy'
            p.write_text('[Forge] '+json.dumps({'forge_mode':'schedule-memo'})+'\n'+line('memo',queries=2,memo_hits=3)+'\n'+line('memo','compute')+'\n'+sample+'\n')
            r=report(p,out);self.assertEqual(r['median_native_fps'],24);self.assertEqual(r['schedule']['totals']['memo_hits'],3)
            p.write_text('[Forge] '+json.dumps({'forge_mode':'schedule-baseline'})+'\n'+line('memo')+'\n'+line('memo','compute')+'\n'+sample+'\n')
            with self.assertRaises(ValueError):report(p,out)
    def test_baseline_prior_capture_no_schedule(self):
        a=ScheduleAudit();a.add('old log');self.assertIsNone(a.result())
if __name__=='__main__':unittest.main()
