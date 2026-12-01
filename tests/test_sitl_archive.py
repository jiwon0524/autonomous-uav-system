import hashlib
import importlib.util
import json
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location('archive_manager', Path(__file__).resolve().parents[1] / 'scripts/sitl-manager.py')
manager = importlib.util.module_from_spec(spec)
spec.loader.exec_module(manager)


class ArchiveTest(unittest.TestCase):
    def test_archival_retains_container_and_requires_verified_incomplete_evidence(self):
        cid = 'a' * 64
        container = {'Id': cid, 'State': {'Running': False, 'Status': 'exited'},
                     'Config': {'Labels': {'org.firescene.sitl.run': 'run'}}}
        with tempfile.TemporaryDirectory() as root:
            prior = Path(root) / 'prior'
            (prior / 'recovery').mkdir(parents=True)
            item = prior / 'recovery' / 'collection.json'
            item.write_text(json.dumps({'container_id': cid, 'errors': ['missing ULog']}))
            (prior / 'SHA256SUMS.txt').write_text(hashlib.sha256(item.read_bytes()).hexdigest()+'  recovery/collection.json\n')
            name = []
            def fake(*args, **kwargs):
                if args[0] == 'info': return subprocess.CompletedProcess(args, 0, 'true\n', '')
                if args[0] == 'logs': return subprocess.CompletedProcess(args, 0, 'log', '')
                if args[0] == 'rename': name.append(args[2]); return subprocess.CompletedProcess(args, 0, '', '')
                if args[0] == 'inspect': return subprocess.CompletedProcess(args, 0, json.dumps([{**container, 'Name': name[0]}]), '')
                raise AssertionError(args)
            with patch.object(manager, 'call', side_effect=fake), patch.object(manager, 'owned_container', side_effect=[container, None]):
                self.assertEqual(manager.archive_stopped(root, str(prior)), 0)
                self.assertEqual(len(name), 1)
            record = json.loads(next(Path(root).glob('firescene-archive-*/archive.json')).read_text())
            self.assertFalse(record['removed'])
            self.assertTrue(record['missing_tmpfs_not_recovered'])
            item.write_text('tampered')
            with patch.object(manager, 'call', side_effect=fake), patch.object(manager, 'owned_container', return_value=container):
                with self.assertRaisesRegex(RuntimeError, 'manifest mismatch'):
                    manager.archive_stopped(root, str(prior))

    def test_running_container_is_never_archived(self):
        result = subprocess.CompletedProcess([], 0, 'true\n', '')
        with patch.object(manager, 'call', return_value=result), patch.object(manager, 'owned_container', return_value={'State': {'Running': True}}):
            with self.assertRaisesRegex(RuntimeError, 'exited'):
                manager.archive_stopped('/tmp', '/tmp')


if __name__ == '__main__':
    unittest.main()
