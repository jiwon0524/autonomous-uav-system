import importlib.util
import json
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

MODULE = Path(__file__).resolve().parents[1] / 'scripts' / 'sitl-manager.py'
spec = importlib.util.spec_from_file_location('sitl_manager', MODULE)
manager = importlib.util.module_from_spec(spec)
spec.loader.exec_module(manager)


def result(stdout='', code=0, stderr=''):
    return subprocess.CompletedProcess([], code, stdout, stderr)


class RecoveryTest(unittest.TestCase):
    def test_refuses_unowned_exact_name(self):
        def fake(*args, **kwargs):
            if args[:2] == ('ps', '-a'):
                return result('firescene-sitl-eval\n')
            if args[0] == 'inspect':
                return result(json.dumps([{'Name': '/firescene-sitl-eval', 'Config': {'Labels': {}}}]))
            raise AssertionError(args)
        with patch.object(manager, 'call', side_effect=fake):
            with self.assertRaisesRegex(RuntimeError, 'not marked'):
                manager.owned_container()

    def test_only_exact_container_name_is_considered(self):
        with patch.object(manager, 'call', return_value=result('firescene-sitl-eval-unrelated\n')) as call:
            self.assertIsNone(manager.owned_container())
            self.assertEqual(call.call_count, 1)

    def test_incomplete_collection_stops_but_does_not_remove(self):
        identifier = 'b' * 64
        container = {'Id': identifier, 'Name': '/firescene-sitl-eval', 'Config': {'Labels': {manager.LABEL_KEY: manager.LABEL_VALUE}}}
        invoked = []
        def fake(*args, **kwargs):
            invoked.append(args)
            if args[0] == 'info': return result('true\n')
            if args[0] == 'cp': return result(code=1, stderr='copy failed')
            if args[0] == 'inspect': return result(json.dumps([{'State': {'Running': False}}]))
            return result()
        with tempfile.TemporaryDirectory() as root, patch.object(manager, 'call', side_effect=fake), patch.object(manager, 'owned_container', return_value=container):
            with self.assertRaisesRegex(RuntimeError, 'stopped container retained'):
                manager.recover(root)
            self.assertTrue(any(args[0] == 'stop' for args in invoked))
            self.assertFalse(any(args[0] == 'rm' for args in invoked))
            self.assertTrue(list(Path(root).glob('firescene-recovery-*/collection.json')))

    def test_preflight_rejects_host_network_before_exec(self):
        container = {'HostConfig': {'NetworkMode': 'host'}}
        with patch.object(manager, 'call') as call:
            with self.assertRaisesRegex(RuntimeError, 'namespace'):
                manager.preflight(container)
            call.assert_not_called()

    def test_start_refuses_existing_owned_container(self):
        with patch.object(manager, 'call', return_value=result('true\n')) as call, patch.object(manager, 'owned_container', return_value={'Id': 'a' * 64}):
            with self.assertRaisesRegex(RuntimeError, 'already exists'):
                manager.start('/tmp')
            self.assertFalse(any(args.args[0] == 'run' for args in call.call_args_list))

    def test_stop_failure_retains_container_and_evidence(self):
        identifier = 'a' * 64
        container = {'Id': identifier, 'Name': '/firescene-sitl-eval', 'Config': {'Labels': {manager.LABEL_KEY: manager.LABEL_VALUE}}}
        invoked = []
        def fake(*args, **kwargs):
            invoked.append(args)
            if args[0] == 'info': return result('true\n')
            if args[0] == 'stop': return result(code=1, stderr='stop failed')
            return result()
        with tempfile.TemporaryDirectory() as root, patch.object(manager, 'call', side_effect=fake), patch.object(manager, 'owned_container', return_value=container):
            with self.assertRaisesRegex(RuntimeError, 'container retained'):
                manager.recover(root)
            self.assertFalse(any(args[0] == 'rm' for args in invoked))
            self.assertTrue(list(Path(root).glob('firescene-recovery-*/collection.json')))


if __name__ == '__main__':
    unittest.main()
