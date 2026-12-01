import importlib.util
from pathlib import Path
import unittest
import json
from unittest.mock import patch

spec = importlib.util.spec_from_file_location('sitl_audit', Path(__file__).resolve().parents[1] / 'scripts/sitl-readonly-audit.py')
audit = importlib.util.module_from_spec(spec)
spec.loader.exec_module(audit)


class IndependentAuditTest(unittest.TestCase):
    def test_unknown_or_unsafe_configuration_is_not_accepted(self):
        base = {'Name': '/firescene-sitl-eval', 'State': {'Running': True},
                'Config': {'Labels': {'org.firescene.sitl.owner': 'phase7-dev-manager-v1', 'org.firescene.sitl.run': 'run'}},
                'Mounts': [], 'HostConfig': {'NetworkMode': 'none', 'IpcMode': 'private', 'PidMode': 'private',
                                             'Privileged': False, 'ReadonlyRootfs': True,
                                             'Binds': [], 'Devices': [], 'PortBindings': {}}}
        self.assertTrue(all(audit.inspect_boundary('true', base).values()))
        self.assertFalse(all(audit.inspect_boundary('false', base).values()))
        for field, value in [('NetworkMode', 'host'), ('IpcMode', 'host'), ('Privileged', True),
                             ('Devices', [{'PathOnHost': '/dev/ttyUSB0'}]), ('Binds', ['/tmp:/host']),
                             ('PortBindings', {'14540/udp': [{}]}), ('ReadonlyRootfs', False)]:
            with self.subTest(field=field):
                item = {**base, 'HostConfig': {**base['HostConfig'], field: value}}
                self.assertFalse(all(audit.inspect_boundary('true', item).values()))
        self.assertFalse(all(audit.inspect_boundary('true', {**base, 'State': {}}).values()))
        unknown = dict(base['HostConfig'])
        del unknown['Devices']
        self.assertFalse(all(audit.inspect_boundary('true', {**base, 'HostConfig': unknown}).values()))
        self.assertFalse(all(audit.inspect_boundary('true', {**base, 'HostConfig': {**base['HostConfig'], 'Devices': None}}).values()))

    def test_fresh_matching_session_and_all_processes_are_required(self):
        runtime_names = ['unprivileged_uid', 'no_effective_caps', 'no_new_privs', 'seccomp_filter',
                         'loopback_only', 'no_routes', 'common_serial_hidden', 'supervisor', 'px4', 'gazebo', 'app']
        container = {'Id': 'a' * 64, 'Name': '/firescene-sitl-eval', 'State': {'Running': True}, 'Mounts': [],
                     'Config': {'Labels': {'org.firescene.sitl.owner': 'phase7-dev-manager-v1', 'org.firescene.sitl.run': 'current'}},
                     'HostConfig': {'NetworkMode': 'none', 'IpcMode': 'private', 'PidMode': 'private', 'Privileged': False,
                                    'ReadonlyRootfs': True, 'Binds': [], 'Devices': [], 'PortBindings': {}}}
        sample = {'run_id': 'current', 'phase': 'RUNNING', 'connection': {'phase': 'CONNECTED', 'source': 'SIMULATION', 'session': 2}}
        app = {'phase': 'CONNECTED', 'source': 'SIMULATION', 'safety': {'session': 2}, 'vehicle': {'system_id': 1, 'component_id': 1}}
        observed = {'sample': sample, 'app_state': app, 'age': 1, 'checks': {name: True for name in runtime_names}}
        def trial(value):
            with patch.object(audit, 'run', side_effect=['true', json.dumps([container]), json.dumps(value)]), patch('builtins.print'):
                return audit.main()
        self.assertEqual(trial(observed), 0)
        self.assertEqual(trial({**observed, 'age': 6}), 1)
        self.assertEqual(trial({**observed, 'sample': {**sample, 'run_id': 'old'}}), 1)
        self.assertEqual(trial({**observed, 'checks': {**observed['checks'], 'px4': False}}), 1)
        self.assertEqual(trial({**observed, 'sample': {**sample, 'connection': {'phase': 'CONNECTION_LOST'}}}), 1)
        self.assertEqual(trial({**observed, 'app_state': {**app, 'safety': {'session': 1}}}), 1)


if __name__ == '__main__':
    unittest.main()
