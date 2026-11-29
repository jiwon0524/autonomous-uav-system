import importlib.util
import os
from pathlib import Path
import tempfile
import unittest

spec = importlib.util.spec_from_file_location(
    'sitl_bind_audit', Path(__file__).resolve().parents[1] / 'scripts/sitl-bind-audit.py')
audit = importlib.util.module_from_spec(spec)
spec.loader.exec_module(audit)


class BindAuditTest(unittest.TestCase):
    def test_hard_links_and_escaping_links_fail(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory) / 'root'
            root.mkdir()
            (root / 'source').write_text('data')
            os.link(root / 'source', root / 'copy')
            (root / 'escape').symlink_to('/etc/passwd')
            (root / 'broken').symlink_to('not-present')
            os.mkfifo(root / 'fifo')
            _, findings = audit.scan(str(root))
            kinds = {kind for kind, _ in findings}
            self.assertEqual(kinds, {'multiple-hard-links', 'external-symlink', 'unresolved-or-inaccessible', 'special-file'})

    def test_clean_tree_and_internal_link_pass(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / 'source').write_text('data')
            (root / 'link').symlink_to('source')
            self.assertEqual(audit.scan(str(root))[1], [])

    def test_protected_tree_rejects_user_ownership_and_writable_parents(self):
        if os.geteuid() == 0:
            self.skipTest('requires unprivileged caller')
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory) / 'assets'
            root.mkdir()
            (root / 'payload').write_text('data')
            _, findings = audit.scan(str(root), require_protected=True)
            self.assertIn(('not-root-owned', str(root)), findings)
            self.assertIn(('writable', str(root)), findings)
            self.assertIn(('writable', '/tmp'), findings)

    def test_same_device_bind_and_escaped_paths_are_not_missed(self):
        rows = [
            '10 1 8:1 / /opt/data rw - ext4 /dev/a rw\n',
            '11 10 8:1 /other /opt/data/a\\040b rw - ext4 /dev/a rw\n',
            '12 10 8:1 / /opt/data-other rw - ext4 /dev/a rw\n',
        ]
        self.assertEqual(audit.nested_mounts('/opt/data', rows), ['/opt/data/a b'])
        with self.assertRaises(ValueError):
            audit.nested_mounts('/opt/data', ['invalid'])


if __name__ == '__main__':
    unittest.main()
