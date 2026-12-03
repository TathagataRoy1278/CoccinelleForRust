import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch
import subprocess
import sys
import _accept_common as common

ROOT = Path(__file__).resolve().parent

class PromotionTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.src = Path(self.tmp.name) / 'source'
        self.dst = Path(self.tmp.name) / 'destination'
        self.src.mkdir(); self.dst.mkdir()

    def seed(self, folder, n, ff=False):
        for name in common.names(n, ff):
            (folder / name).write_bytes(name.encode())

    def cli(self, script, *args):
        return subprocess.run([sys.executable, str(ROOT / script), str(self.src), str(self.dst), *map(str,args)], capture_output=True, text=True)

    def test_gap_and_multiple(self):
        self.seed(self.src, 8); self.seed(self.src, 4)
        self.seed(self.dst, 1); self.seed(self.dst, 4)
        (self.dst / 'expected3.rs').touch()
        result = self.cli('accept_test.py', 8, 4)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual((self.dst / 'test2.rs').read_bytes(), b'test8.rs')
        self.assertEqual((self.dst / 'test5.rs').read_bytes(), b'test4.rs')
        self.assertEqual(len(list(self.src.iterdir())), 6)

    def test_dry_run(self):
        self.seed(self.src, 1)
        result = self.cli('accept_test.py', 1, '--dry-run')
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertFalse(list(self.dst.iterdir()))

    def test_false_failure(self):
        self.seed(self.src, 9, True)
        result = self.cli('accept_false_failure.py', 9)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual((self.dst / 'correct_expected1.rs').read_bytes(), b'correct_expected9.rs')
        self.assertEqual(len(list(self.dst.iterdir())), 4)

    def test_missing_and_duplicate(self):
        self.seed(self.src, 1)
        for args in [(1,2), (1,1), (0,)]:
            self.assertNotEqual(self.cli('accept_test.py', *args).returncode, 0)
            self.assertFalse(list(self.dst.iterdir()))

    def test_wrong_tool(self):
        self.seed(self.src, 1, True)
        self.assertNotEqual(self.cli('accept_test.py', 1).returncode, 0)
        self.assertFalse(list(self.dst.iterdir()))

    def test_rollback(self):
        self.seed(self.src, 1); self.seed(self.src, 2)
        original = common.shutil.copyfileobj
        calls = 0
        def fail(inp, out):
            nonlocal calls
            calls += 1
            if calls == 4:
                raise OSError('simulated failure')
            original(inp, out)
        with patch.object(common.shutil, 'copyfileobj', fail):
            with self.assertRaises(OSError):
                common.copy_batch(self.src, self.dst, [(1,1),(2,2)], False)
        self.assertFalse(list(self.dst.iterdir()))
        self.assertEqual(len(list(self.src.iterdir())), 6)

    def test_collision_rollback(self):
        self.seed(self.src, 1)
        (self.dst / 'test1.rs').write_text('existing')
        with self.assertRaises(FileExistsError):
            common.copy_batch(self.src, self.dst, [(1,1)], False)
        self.assertEqual([p.name for p in self.dst.iterdir()], ['test1.rs'])
        self.assertEqual((self.dst / 'test1.rs').read_text(), 'existing')

    def test_symlink(self):
        self.seed(self.src, 1)
        (self.src / 'test1.rs').unlink()
        (self.src / 'test1.rs').symlink_to(self.src / 'expected1.rs')
        self.assertNotEqual(self.cli('accept_test.py', 1).returncode, 0)
        self.assertFalse(list(self.dst.iterdir()))

if __name__ == '__main__':
    unittest.main()
