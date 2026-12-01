#!/usr/bin/env python3
"""Independent read-only inspection; never grants control or authenticates MAVLink."""
import json
import subprocess
import sys

NAME = 'firescene-sitl-eval'


def inspect_boundary(rootless, container):
    host = container.get('HostConfig') or {}
    labels = (container.get('Config') or {}).get('Labels') or {}
    state = container.get('State') or {}
    return {
        'rootless': rootless == 'true',
        'exact_name': container.get('Name', '').lstrip('/') == NAME,
        'owner_label': labels.get('org.firescene.sitl.owner') == 'phase7-dev-manager-v1',
        'run_label_present': bool(labels.get('org.firescene.sitl.run')),
        'container_running': state.get('Running') is True,
        'network_none': host.get('NetworkMode') == 'none',
        'ipc_private': host.get('IpcMode') == 'private',
        'pid_private': 'PidMode' in host and host.get('PidMode') in ('private', ''),
        'unprivileged': host.get('Privileged') is False,
        'readonly_root': host.get('ReadonlyRootfs') is True,
        'no_host_mounts': isinstance(host.get('Binds'), list) and not host['Binds'] and isinstance(container.get('Mounts'), list) and not container['Mounts'],
        'no_devices': isinstance(host.get('Devices'), list) and not host['Devices'],
        'no_published_ports': isinstance(host.get('PortBindings'), dict) and not host['PortBindings'],
    }


def run(*args):
    return subprocess.run(['podman', *args], check=True, capture_output=True, text=True, timeout=15).stdout


def main():
    rootless = run('info', '--format', '{{.Host.Security.Rootless}}').strip()
    objects = json.loads(run('inspect', NAME))
    if len(objects) != 1:
        raise ValueError('ambiguous container')
    c = objects[0]
    cid = c.get('Id', '')
    if len(cid) != 64 or any(ch not in '0123456789abcdef' for ch in cid):
        raise ValueError('invalid immutable container ID')
    checks = inspect_boundary(rootless, c)
    if not all(checks.values()):
        print(json.dumps({'checks': checks, 'runtime': 'UNKNOWN', 'control_authority': 'NONE'}, indent=2))
        return 1
    # The command runs in the existing private namespace and only reads state.
    code = """import json,os,time
s=open('/proc/self/status').read()
checks={'unprivileged_uid':os.getuid()==65534,'no_effective_caps':'CapEff:\\t0000000000000000' in s,'no_new_privs':'NoNewPrivs:\\t1' in s,'seccomp_filter':'Seccomp:\\t2' in s,'loopback_only':set(os.listdir('/sys/class/net'))=={'lo'},'no_routes':open('/proc/net/route').read().count('\\n')==1,'common_serial_hidden':not any(os.path.exists('/dev/'+x) for x in ('ttyUSB0','ttyACM0'))}
p=[]
for n in os.listdir('/proc'):
 if n.isdigit():
  try:
   stat=open('/proc/'+n+'/stat').read().split(') ')[1]; cmd=open('/proc/'+n+'/cmdline','rb').read()
   if stat[0] not in 'ZTt': p.append(cmd)
  except (FileNotFoundError,ProcessLookupError): pass
for k,prefix in [('supervisor',b'python3\\0/tmp/supervisor.py\\0'),('px4',b'/opt/firescene-assets/bin/px4\\0'),('gazebo',b'gz sim '),('app',b'/tmp/firescene-gcs\\0')]: checks[k]=sum(x.startswith(prefix) for x in p)==1
try:
 sample=json.load(open('/tmp/runtime-status.json')); age=time.monotonic()-sample['sample_monotonic']
 app_state=json.load(open('/tmp/status.json'))
except (OSError,ValueError,KeyError,TypeError): sample=None; age=None; app_state=None
print(json.dumps({'checks':checks,'sample':sample,'age':age,'app_state':app_state}))"""
    observed = json.loads(run('exec', cid, 'python3', '-c', code))
    sample, age = observed.get('sample'), observed.get('age')
    labels = c['Config']['Labels']
    fresh = isinstance(sample, dict) and sample.get('run_id') == labels['org.firescene.sitl.run'] and isinstance(age, (int, float)) and 0 <= age <= 5
    connection = sample.get('connection') if fresh else None
    connected = (isinstance(connection, dict) and connection.get('source') == 'SIMULATION'
                 and connection.get('phase') == 'CONNECTED' and type(connection.get('session')) is int
                 and connection['session'] > 0 and sample.get('phase') == 'RUNNING')
    app = observed.get('app_state')
    vehicle = app.get('vehicle') if isinstance(app, dict) else None
    session_match = (connected and isinstance(app, dict) and app.get('phase') == 'CONNECTED'
                     and app.get('source') == 'SIMULATION' and isinstance(app.get('safety'), dict)
                     and app['safety'].get('session') == connection['session'] and isinstance(vehicle, dict)
                     and type(vehicle.get('system_id')) is int and vehicle['system_id'] > 0
                     and type(vehicle.get('component_id')) is int and vehicle['component_id'] > 0)
    result = {'container_id': cid, 'run_id': labels['org.firescene.sitl.run'],
              'inspect_checks': checks, 'runtime_checks': observed.get('checks', {}),
              'fresh_diagnostic': fresh, 'connection': connection, 'connected_observed': connected,
              'session_observation_matches': session_match,
              'observed_target': {'system_id': vehicle['system_id'], 'component_id': vehicle['component_id']} if session_match else None,
              'control_authority': 'NONE', 'sender_identity': 'UNVERIFIED'}
    print(json.dumps(result, indent=2))
    expected = {'unprivileged_uid', 'no_effective_caps', 'no_new_privs', 'seccomp_filter',
                'loopback_only', 'no_routes', 'common_serial_hidden', 'supervisor', 'px4', 'gazebo', 'app'}
    runtime_checks = result['runtime_checks']
    return 0 if fresh and session_match and isinstance(runtime_checks, dict) and set(runtime_checks) == expected and all(v is True for v in runtime_checks.values()) else 1


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (OSError, ValueError, KeyError, subprocess.SubprocessError) as exc:
        print(json.dumps({'result': 'UNKNOWN', 'error': str(exc), 'control_authority': 'NONE'}))
        sys.exit(1)
