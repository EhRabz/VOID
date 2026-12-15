import json, tempfile, unittest
from pathlib import Path
from unittest.mock import patch
import update

class UpdateTests(unittest.TestCase):
 def test_version(self):
  self.assertGreater(update.version('3.10.0'),update.version('3.9.9'))
  for v in ['3.3','3.03.2','3.3.2-beta','v3.3.2','3.3.2/..',None]:
   with self.assertRaises(ValueError):update.version(v)
 def test_check_pins_release(self):
  token='a'*40
  with patch.object(update,'release',return_value=('3.4.0',token,{})):
   self.assertEqual(update.check('3.3.2'),{'version':'3.4.0','commit':token,'available':True})
 def test_same_version_binary_change(self):
  with tempfile.TemporaryDirectory() as d:
   root=Path(d)
   (root/'VOID.exe').write_bytes(b'old')
   info=(3,update.hashlib.sha256(b'new').hexdigest(),'https://example.invalid')
   with patch.object(update,'ROOT',root),patch.object(update,'release',return_value=('3.3.2','a'*40,{'VOID.exe':info})):
    self.assertTrue(update.check('3.3.2')['available'])
    (root/'VOID.exe').write_bytes(b'new')
    self.assertFalse(update.check('3.3.2')['available'])
 def test_stage_skips_unchanged(self):
  with tempfile.TemporaryDirectory() as d:
   root=Path(d)
   (root/'VOID.exe').write_bytes(b'old')
   info=(3,update.hashlib.sha256(b'old').hexdigest(),'https://example.invalid')
   with patch.object(update.urllib.request,'urlopen',side_effect=AssertionError('unnecessary download')):
    self.assertEqual(update.stage_binary(root,root/'stage',{'VOID.exe':info}),[])
 def test_git_file_digest(self):
  with tempfile.TemporaryDirectory() as d:
   p=Path(d)/'file.dll';p.write_bytes(b'hello')
   self.assertTrue(update.binary_matches(p,(5,update.blob(b'hello'),'unused')))
   self.assertFalse(update.binary_matches(p,(5,update.blob(b'world'),'unused')))
 def test_preserves_patched_engine(self):
  with tempfile.TemporaryDirectory() as d:
   root=Path(d);(root/'bin').mkdir();(root/'setup/original').mkdir(parents=True)
   (root/'bin/larp.exe').write_bytes(b'patched')
   (root/'setup/original/larp.exe').write_bytes(b'stock')
   (root/'setup/engine.json').write_text('{}')
   files={'bin/larp.exe':(5,update.blob(b'stock'),'unused')}
   self.assertEqual(update.effective_files(root,files),{})
 def test_paths(self):
  for name in ['../game','bin/../save','C:/game','bin/CON.txt','bin/a.','bin/a\\b']:
   with self.assertRaises(ValueError):update.safe_path(name)
  for name in ['launcher/settings.json','launcher/launch.ini','launcher/webview/x','data/7952987A/saves/file','game/game_scarlett_master.exe','forge/logs/x']:
   self.assertFalse(update.managed(name),name)
  self.assertTrue(update.managed('bin/shader-replace/foo.compute.views'))
  self.assertTrue(update.managed('setup/engine.json'))
  self.assertTrue(update.managed('setup/original/larp.exe'))
  self.assertFalse(update.managed('launcher/src/main.ts'))
 def test_blob_mismatch(self):
  b=b'hello';self.assertTrue(update.matches(b,(5,update.blob(b))));self.assertFalse(update.matches(b'world',(5,update.blob(b))))
  with tempfile.TemporaryDirectory() as d:
   root=Path(d)/'root';stage=Path(d)/'stage';root.mkdir();stage.mkdir()
   (root/'README.md').write_bytes(b)
   with patch.object(update,'raw',side_effect=AssertionError('unnecessary download')):update.stage_files(root,stage,'a'*40,{'README.md':(5,update.blob(b))})
   self.assertEqual((stage/'README.md').read_bytes(),b)
 def test_install_rollback(self):
  with tempfile.TemporaryDirectory() as d:
   root,stage,backup=[Path(d)/x for x in ('root','stage','backup')]
   for p in (root,stage,backup):p.mkdir()
   (root/'README.md').write_text('old');(root/'settings.json').write_text('preserve');(stage/'README.md').write_text('new');(stage/'LICENSE').write_text('new')
   real=update.os.replace
   def fail(src,dst):
    if dst.name=='LICENSE':raise OSError('test failure')
    return real(src,dst)
   with patch.object(update.os,'replace',side_effect=fail),self.assertRaises(OSError):update.install_files(root,stage,backup,['README.md','LICENSE'])
   self.assertEqual((root/'README.md').read_text(),'old');self.assertEqual((root/'settings.json').read_text(),'preserve');self.assertFalse((root/'LICENSE').exists());self.assertEqual((backup/'settled').read_text(),'rolled back')
 def test_tree_rejects_incomplete(self):
  with self.assertRaises(ValueError):update.plan({'truncated':True,'tree':[]})
  with self.assertRaises(ValueError):update.plan({'truncated':False,'tree':[{'path':'setup/update.py','type':'blob','mode':'120000','sha':'a'*40,'size':1}]})
if __name__=='__main__':unittest.main()
