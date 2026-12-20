import unittest, tempfile
from pathlib import Path
from session import Session
from forge import parse, report
from test_schedule import line
SAMPLE='24.0 fps, 41.7 ms/frame (4.1 ms preparing: copies 0.0 ms 0.2 MB; 0.0 ms on the GPU; 0.0 ms copying back 0.0 MB), 7547 draws/frame; dropped per frame: 0 without a host pipeline (0 being made), 0 indirect executions; the card about 98% busy'
T='2026-12-14T18:00:00.000Z '
class SessionTests(unittest.TestCase):
 def test_time_series_and_device(self):
  s=Session();s.add(T+SAMPLE);s.add(T+"card's own in use 7900 MB of a budget of 10000 MB");s.add(T+'Reflex: 10 sleeps before a game tick since the last line, 28.0 ms on average');s.add('[VOID_GPU] unix_ms=1797271200000 csv=0, GPU-abc, NVIDIA GeForce RTX 3080 Ti, 70, 1800, 9500, 99, 8000, 12000, 300.5, P0');r=s.result('NVIDIA GeForce RTX 3080 Ti');self.assertEqual(r['samples'][0]['seconds'],0);self.assertEqual(r['samples'][0]['vram_mib'],7900);self.assertEqual(r['samples'][0]['reflex_sleep_ms'],28);self.assertEqual(r['gpu_selected'],'GPU-abc');self.assertEqual(r['minutes'][0]['temperature_c'],70)
 def test_invalid_missing_multi(self):
  s=Session();s.add(T+SAMPLE);s.add('[VOID_GPU] unix_ms=1 csv=0, GPU-a, GPU, N/A, 1800, 9500, 99, 8000, 12000, N/A, P0');s.add('[VOID_GPU] unix_ms=1 csv=1, GPU-b, GPU, 66, 1800, 9500, 99, 8000, 12000, 300, P0');s.add('[VOID_GPU] unix_ms=1 csv=bad');s.add('[VOID_GPU] unavailable: error');r=s.result('GPU');self.assertIsNone(r['gpu_selected']);self.assertIsNone(r['gpu'][0]['temperature_c']);self.assertEqual(r['invalid_gpu'],1);self.assertEqual(len(r['gpu_errors']),1)
 def test_pacing(self):
  s=Session();s.add(T+'times between presents over 100 frames: shortest 32.0 ms, median 40.0, 95th percentile 50.0, 99th 60.0, longest 70.0; change from one to the next: median 2.0 ms, 95th percentile 4.0, largest 8.0');s.add(T+SAMPLE.replace('0.0 ms on the GPU','4.7 ms on the GPU'));r=s.result();self.assertEqual(r['samples'][0]['frames'],100);self.assertEqual(r['samples'][0]['delta_p95_ms'],4.0);self.assertEqual(r['samples'][0]['reported_gpu_ms'],4.7);self.assertEqual(r['minutes'][0]['present_p95_ms'],50.0)
 def test_pending_filtered(self):
  s=Session();s.add(T+SAMPLE.replace('(0 being made)','(1 being made)'));r=s.result();self.assertFalse(r['samples'][0]['eligible']);self.assertEqual(r['minutes'],[])
 def test_native_mode_and_csv(self):
  with tempfile.TemporaryDirectory() as d:
   p=Path(d)/'run.log';p.write_text('[Forge] {"forge_mode":"schedule-reflex-nosleep"}\n'+line()+'\n'+line(queue='compute')+'\n'+T+SAMPLE+'\n');r=report(p,Path(d)/'out');self.assertEqual(r['native_gameplay_intervals'],1);self.assertTrue((Path(d)/'out'/'run-session.csv').is_file());self.assertEqual(r['session']['minutes'][0]['fps'],24)
if __name__=='__main__':unittest.main()
