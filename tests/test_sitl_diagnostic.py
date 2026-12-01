import importlib.util
from pathlib import Path
import unittest

spec = importlib.util.spec_from_file_location('sitl_manager_diagnostic', Path(__file__).resolve().parents[1] / 'scripts/sitl-manager.py')
manager = importlib.util.module_from_spec(spec)
spec.loader.exec_module(manager)


class DiagnosticStatusTest(unittest.TestCase):
    def setUp(self):
        self.container = {'Id': 'a' * 64, 'State': {'Running': True},
                          'Config': {'Labels': {'org.firescene.sitl.run': 'run-2'}}}
        self.sample = {'run_id': 'run-2', 'phase': 'RUNNING', 'preflight': 'PASS',
                       'px4': 'RUNNING', 'gazebo': 'RUNNING',
                       'connection': {'source': 'SIMULATION', 'phase': 'CONNECTED', 'session': 4}}

    def test_current_sample_is_diagnostic_only(self):
        result = manager.diagnostic_status(self.container, True, self.sample, 1)
        self.assertEqual(result['connection']['session'], 4)
        self.assertEqual(result['control_authority'], 'NONE')
        self.assertEqual(result['preflight'], 'PASS')

    def test_stale_wrong_run_unknown_or_dead_supervisor_invalidates(self):
        for alive, sample, age in [(True, self.sample, 6), (True, {**self.sample, 'run_id': 'run-1'}, 1),
                                   (None, self.sample, 1), (False, self.sample, 1), (True, None, None)]:
            with self.subTest(alive=alive, age=age):
                status = manager.diagnostic_status(self.container, alive, sample, age)
                self.assertEqual(status['environment'], 'UNKNOWN')
                self.assertIsNone(status['connection'])
                self.assertEqual(status['control_authority'], 'NONE')
        stopped = {**self.container, 'State': {'Running': False}}
        self.assertIsNone(manager.diagnostic_status(stopped, True, self.sample, 1)['connection'])

    def test_loss_replacement_and_process_exit_drop_old_session(self):
        for change in [{'phase': 'STOPPING'}, {'phase': 'FAILED'}, {'px4': 'EXITED'}, {'gazebo': 'EXITED'}, {'px4': 'STOPPED'},
                       {'connection': {'source': 'SIMULATION', 'phase': 'CONNECTION_LOST', 'session': 4}},
                       {'connection': {'source': 'HARDWARE_LINK', 'phase': 'CONNECTED', 'session': 4}},
                       {'connection': {'source': 'SIMULATION', 'phase': 'CONNECTED', 'session': 0}}]:
            with self.subTest(change=change):
                status = manager.diagnostic_status(self.container, True, {**self.sample, **change}, 1)
                self.assertIsNone((status['connection'] or {}).get('session'))
                self.assertEqual(status['control_authority'], 'NONE')
        new = {**self.sample, 'connection': {**self.sample['connection'], 'session': 5}}
        self.assertEqual(manager.diagnostic_status(self.container, True, new, 1)['connection']['session'], 5)


if __name__ == '__main__':
    unittest.main()
