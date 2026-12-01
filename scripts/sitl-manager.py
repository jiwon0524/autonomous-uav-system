#!/usr/bin/env python3
"""Run an isolated, receive-only FireScene SITL development session."""
import argparse
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import time
import uuid
import os
import hashlib

NAME = 'firescene-sitl-eval'
LABEL_KEY = 'org.firescene.sitl.owner'
LABEL_VALUE = 'phase7-dev-manager-v1'


def call(*args, check=True):
    return subprocess.run(['podman', *args], check=check, text=True, capture_output=True)


def owned_container():
    # Exact name plus a fixed ownership label; never act on a similarly named unit.
    listing = call('ps', '-a', '--format', '{{.Names}}').stdout.splitlines()
    if NAME not in listing:
        return None
    result = json.loads(call('inspect', NAME).stdout)
    if len(result) != 1 or result[0].get('Name', '').lstrip('/') != NAME:
        raise RuntimeError('container identity is ambiguous')
    labels = result[0].get('Config', {}).get('Labels') or {}
    if labels.get(LABEL_KEY) != LABEL_VALUE:
        raise RuntimeError('container is not marked as owned by this manager; refusing to touch it')
    return result[0]


def supervisor_alive(container_id):
    code = r"""import os
for p in os.listdir('/proc'):
 if not p.isdigit(): continue
 try:
  if open('/proc/'+p+'/cmdline','rb').read().startswith(b'python3\0/tmp/supervisor.py\0') and open('/proc/'+p+'/stat').read().split(') ')[1][0] != 'Z':
   raise SystemExit(0)
 except (FileNotFoundError, ProcessLookupError): pass
raise SystemExit(1)
"""
    result = call('exec', container_id, 'python3', '-c', code, check=False)
    if result.returncode not in (0, 1): raise RuntimeError('could not inspect supervisor state')
    return result.returncode == 0


def diagnostic_status(container, alive, sample=None, age=None):
    """Bounded diagnostic snapshot, never an identity or control grant."""
    labels = container.get('Config', {}).get('Labels') or {}
    run_id = labels.get('org.firescene.sitl.run')
    running = container.get('State', {}).get('Running') is True
    status = {'container_id': container.get('Id'), 'run_id': run_id,
              'container': 'RUNNING' if running else 'EXITED',
              'manager': 'ON_DEMAND', 'supervisor': 'UNKNOWN' if alive is None else ('RUNNING' if alive else 'EXITED'),
              'preflight': 'UNKNOWN', 'environment': 'UNKNOWN', 'px4': 'UNKNOWN',
              'gazebo': 'UNKNOWN', 'connection': None, 'control_authority': 'NONE'}
    if not running or alive is not True or not run_id or not isinstance(sample, dict):
        return status
    if sample.get('run_id') != run_id or not isinstance(age, (int, float)) or not 0 <= age <= 5:
        return status
    status['preflight'] = 'PASS' if sample.get('preflight') == 'PASS' else 'UNKNOWN'
    phase = sample.get('phase')
    if phase not in ('STARTING', 'RUNNING', 'FAILED', 'STOPPING', 'EXITED'):
        return status
    status['environment'] = phase
    for field in ('px4', 'gazebo'):
        if sample.get(field) in ('RUNNING', 'STOPPED', 'EXITED'):
            status[field] = sample[field]
    connection = sample.get('connection')
    if phase == 'RUNNING' and status['px4'] == 'RUNNING' and status['gazebo'] == 'RUNNING' and isinstance(connection, dict):
        session = connection.get('session')
        if connection.get('source') == 'SIMULATION' and connection.get('phase') == 'CONNECTED' and type(session) is int and session > 0:
            status['connection'] = {'phase': 'CONNECTED', 'session': session, 'source': 'SIMULATION'}
        else:
            status['connection'] = {'phase': connection.get('phase', 'UNKNOWN'), 'session': None, 'source': connection.get('source', 'UNKNOWN')}
    return status


def read_diagnostic(container_id):
    code = "import json,time; s=json.load(open('/tmp/runtime-status.json')); print(json.dumps({'sample':s,'age':time.monotonic()-s['sample_monotonic']}))"
    result = call('exec', container_id, 'python3', '-c', code, check=False)
    if result.returncode:
        return None, None
    try:
        data = json.loads(result.stdout)
        return data['sample'], data['age']
    except (ValueError, KeyError, TypeError):
        return None, None


def archive_stopped(evidence_root, prior_evidence):
    """Preserve an incomplete stopped container and its verified evidence; never delete it."""
    if call('info', '--format', '{{.Host.Security.Rootless}}').stdout.strip() != 'true':
        raise RuntimeError('rootless Podman is required')
    c = owned_container()
    if c is None or c.get('State', {}).get('Running') is not False or c.get('State', {}).get('Status') != 'exited':
        raise RuntimeError('an owned, exited container is required')
    cid = c.get('Id', '')
    labels = c.get('Config', {}).get('Labels') or {}
    if len(cid) != 64 or any(ch not in '0123456789abcdef' for ch in cid) or not labels.get('org.firescene.sitl.run'):
        raise RuntimeError('invalid immutable container or run ID')
    prior = Path(prior_evidence).expanduser().resolve(strict=True)
    manifest = prior / 'SHA256SUMS.txt'
    verified = set()
    for line in manifest.read_text().splitlines():
        if line.startswith('SYMLINK '):
            raise RuntimeError('symlink entries are not accepted for archival evidence')
        digest, rel = line.split('  ', 1)
        path = (prior / rel).resolve(strict=True)
        if prior not in path.parents or not path.is_file() or hashlib.sha256(path.read_bytes()).hexdigest() != digest:
            raise RuntimeError('prior evidence manifest mismatch')
        verified.add(rel)
    matches = []
    for rel in verified:
        if rel.endswith('/collection.json'):
            data = json.loads((prior / rel).read_text())
            if data.get('container_id') == cid and data.get('errors'):
                matches.append(rel)
    if not matches:
        raise RuntimeError('verified incomplete recovery record for this container is required')
    root = Path(evidence_root).expanduser().resolve(strict=True)
    run_dir = Path(tempfile.mkdtemp(prefix='firescene-archive-', dir=root))
    (run_dir / 'container-inspect.json').write_text(json.dumps(c, indent=2)+'\n')
    logs = call('logs', cid, check=False)
    if logs.returncode: raise RuntimeError(f'container logs unavailable; retained: {run_dir}')
    (run_dir / 'container.log').write_text(logs.stdout + logs.stderr)
    archive_name = 'firescene-sitl-preserved-' + uuid.uuid4().hex
    record = {'container_id': cid, 'original_name': NAME, 'preserved_name': archive_name,
              'run_id': labels['org.firescene.sitl.run'], 'prior_evidence': str(prior),
              'verified_incomplete_recovery': matches, 'missing_tmpfs_not_recovered': True,
              'removed': False, 'renamed': False}
    (run_dir / 'archive.json').write_text(json.dumps(record, indent=2)+'\n')
    # Rename keeps the exact immutable container, layers and metadata intact.
    call('rename', cid, archive_name)
    record['renamed'] = True
    (run_dir / 'archive.json').write_text(json.dumps(record, indent=2)+'\n')
    archived = json.loads(call('inspect', cid).stdout)
    if len(archived) != 1 or archived[0].get('Name', '').lstrip('/') != archive_name or archived[0].get('State', {}).get('Running') is not False:
        raise RuntimeError(f'archive verification failed; inspect immutable ID {cid}; evidence {run_dir}')
    if owned_container() is not None:
        raise RuntimeError(f'original name still occupied; evidence {run_dir}')
    print(f'Preserved stopped container {cid} as {archive_name}; incomplete evidence: {run_dir}')
    return 0


def recover_interrupted(container, evidence_root):
    """Collect available evidence from a manager run with no live supervisor."""
    cid = container.get('Id', '')
    if not cid or any(ch not in '0123456789abcdef' for ch in cid):
        raise RuntimeError('invalid immutable container ID')
    root = Path(evidence_root).expanduser().resolve(strict=True)
    if not root.is_dir(): raise RuntimeError('evidence root is not a directory')
    run_dir = Path(tempfile.mkdtemp(prefix='firescene-interrupted-', dir=root))
    (run_dir/'container-inspect.json').write_text(json.dumps(container, indent=2)+'\n')
    snapshot = call('exec', cid, 'ps', '-eo', 'pid,ppid,pgid,stat,args', check=False)
    if snapshot.returncode: raise RuntimeError(f'process snapshot failed; container retained; evidence {run_dir}')
    (run_dir/'processes-before.txt').write_text(snapshot.stdout)
    # Only a PX4 binary inside this exact owned PID namespace may receive the
    # existing local shutdown request. Never signal a host PID.
    code = r"""import os,subprocess,time,json

def px4():
 out=[]
 for p in os.listdir('/proc'):
  if not p.isdigit(): continue
  try:
   if open('/proc/'+p+'/cmdline','rb').read().startswith(b'/opt/firescene-assets/bin/px4\0') and open('/proc/'+p+'/stat').read().split(') ')[1][0] != 'Z': out.append(p)
  except (FileNotFoundError,ProcessLookupError): pass
 return out
before=px4(); result={'px4_before':before}
if before:
 try:
  c=subprocess.run(['/opt/firescene-assets/bin/px4-shutdown'],capture_output=True,text=True,timeout=15)
  result.update(client_exit=c.returncode, client_output=c.stdout+c.stderr)
 except subprocess.TimeoutExpired: result['client_timeout']=True
 for _ in range(100):
  if not px4(): break
  time.sleep(.2)
result['px4_after']=px4()
print(json.dumps(result))
"""
    outcome = call('exec', cid, 'python3', '-c', code, check=False)
    if outcome.returncode: raise RuntimeError(f'PX4 shutdown check failed; container retained; evidence {run_dir}')
    shutdown = json.loads(outcome.stdout)
    (run_dir/'shutdown.json').write_text(json.dumps(shutdown,indent=2)+'\n')
    if shutdown['px4_after']: raise RuntimeError(f'PX4 remains running; container retained; evidence {run_dir}')
    missing, failures = [], []
    for name, source in [('px4.log','/tmp/px4.log'),('firescene.log','/tmp/driver.log'),('gazebo.log','/tmp/gazebo.log'),('status.json','/tmp/status.json'),('ulog','/tmp/work/log')]:
        exists = call('exec', cid, 'test', '-e', source, check=False)
        if exists.returncode == 1:
            missing.append(source); continue
        if exists.returncode:
            failures.append('cannot inspect '+source); continue
        copied = call('cp', f'{cid}:{source}', str(run_dir/name), check=False)
        if copied.returncode: failures.append(name+': '+copied.stderr.strip())
    output = call('logs',cid,check=False)
    if output.returncode: failures.append('container logs')
    (run_dir/'container.log').write_text(output.stdout+output.stderr)
    (run_dir/'collection.json').write_text(json.dumps({'complete':False,'reason':'supervisor absent or startup interrupted','missing':missing,'errors':failures,'container_id':cid},indent=2)+'\n')
    if failures: raise RuntimeError(f'collection failed; container retained; evidence {run_dir}: {failures}')
    stopped = call('stop','--time','10',cid,check=False)
    if stopped.returncode: raise RuntimeError(f'container stop failed; retained; evidence {run_dir}: {stopped.stderr}')
    if json.loads(call('inspect',cid).stdout)[0].get('State',{}).get('Running'): raise RuntimeError('container still running')
    call('rm',cid)
    (run_dir/'cleanup.json').write_text(json.dumps({'stopped':True,'removed':True,'evidence_complete':False},indent=2)+'\n')
    raise RuntimeError(f'interrupted run recovered with incomplete evidence: {run_dir}')

def recover(evidence_root):
    if call('info', '--format', '{{.Host.Security.Rootless}}').stdout.strip() != 'true':
        raise RuntimeError('rootless Podman is required')
    container = owned_container()
    if container is None:
        print('No owned stale container found.')
        return 0
    labels = container.get('Config', {}).get('Labels') or {}
    if container.get('State', {}).get('Running') and labels.get('org.firescene.sitl.run'):
        finished = call('exec', container['Id'], 'test', '-f', '/tmp/shutdown.json', check=False).returncode == 0
        if finished:
            print('Completed supervisor shutdown found; collecting remaining evidence.')
            return stop(evidence_root)
        alive = supervisor_alive(container['Id'])
        ready = call('exec', container['Id'], 'test', '-f', '/tmp/ready.json', check=False).returncode == 0
        if not alive:
            return recover_interrupted(container, evidence_root)
        if ready:
            print('Ready supervisor found; recovering through controlled stop and final log collection.')
            return stop(evidence_root)
        raise RuntimeError('startup still in progress; container retained until ready or supervisor exits')
    image_id = container.get('Id', '')
    if not image_id or any(c not in '0123456789abcdef' for c in image_id):
        raise RuntimeError('invalid immutable container ID')
    root = Path(evidence_root).expanduser().resolve(strict=True)
    if not root.is_dir():
        raise RuntimeError('evidence root is not a directory')
    run_dir = Path(tempfile.mkdtemp(prefix='firescene-recovery-', dir=root))
    (run_dir / 'container-inspect.json').write_text(json.dumps(container, indent=2) + '\n')
    # Capture container output and known logs before shutdown; never delete an
    # existing host path. A missing ULog is reported rather than fabricated.
    failures = []
    output = call('logs', image_id, check=False)
    (run_dir / 'container.log').write_text(output.stdout + output.stderr)
    if output.returncode:
        failures.append(f'container.log: exit {output.returncode}')
    for label, source in [('px4.log', '/tmp/px4.log'), ('firescene.log', '/tmp/firescene.log'), ('gazebo.log', '/tmp/gazebo.log')]:
        copied = call('cp', f'{image_id}:{source}', str(run_dir / label), check=False)
        if copied.returncode:
            failures.append(f'{label}: {copied.stderr.strip()}')
    logs = call('cp', f'{image_id}:/tmp/work/log', str(run_dir / 'ulog'), check=False)
    if logs.returncode:
        failures.append('ULog copy: ' + logs.stderr.strip())
    (run_dir / 'collection.json').write_text(json.dumps({'container_id': image_id, 'errors': failures}, indent=2) + '\n')
    # Stopping destroys tmpfs; retain a running container when any copy failed.
    if failures:
        raise RuntimeError(f'log collection incomplete; container retained for recovery; evidence {run_dir}: {failures}')
    stopped = call('stop', '--time', '10', image_id, check=False)
    if stopped.returncode:
        raise RuntimeError(f'container stop failed; container retained; evidence {run_dir}: {stopped.stderr.strip()}')
    # Reinspect by immutable ID and require stopped state before removing.
    state = json.loads(call('inspect', image_id).stdout)[0].get('State', {})
    if state.get('Running'):
        raise RuntimeError(f'container still running; retained; evidence {run_dir}')
    removed = call('rm', image_id, check=False)
    if removed.returncode:
        raise RuntimeError(f'container removal failed; retained; evidence {run_dir}: {removed.stderr.strip()}')
    (run_dir / 'cleanup.json').write_text(json.dumps({'stopped': True, 'removed': True, 'collection_errors': failures}, indent=2) + '\n')
    print(f'Owned container stopped and removed. Evidence: {run_dir}')
    return 0


ROOT = Path(__file__).resolve().parents[1]
IMAGE = 'localhost/firescene-sitl:gui-test'
DRIVER = Path('/home/jiwon/FireScene-Development/sitl-setup-20261127/tools/bin/tauri-driver')


def preflight(container):
    host = container.get('HostConfig', {})
    if host.get('Privileged') or host.get('NetworkMode') != 'none' or host.get('IpcMode') != 'private' or host.get('PidMode') not in ('private', ''):
        raise RuntimeError('container namespace or privilege safety check failed')
    if host.get('Binds') or host.get('Devices') or host.get('PortBindings') or not host.get('ReadonlyRootfs'):
        raise RuntimeError('container mount, device, port or root safety check failed')
    if container.get('Mounts'):
        raise RuntimeError('unexpected container mounts')
    code = r"""import os,socket
assert os.getuid()==65534
s=open('/proc/self/status').read()
assert 'CapEff:\t0000000000000000' in s and 'NoNewPrivs:\t1' in s and 'Seccomp:\t2' in s
assert not os.path.exists('/home/jiwon')
assert not os.path.exists('/dev/ttyUSB0') and not os.path.exists('/dev/ttyACM0')
assert os.access('/dev/shm',os.W_OK)
assert open('/proc/net/route').read().count('\n')==1
assert set(os.listdir('/sys/class/net'))=={'lo'}
"""
    call('exec', container['Id'], 'python3', '-c', code)
    subprocess.run([sys.executable, str(ROOT / 'docs/phase7-podman-sitl/canary-check.py')], check=True)


def start(evidence_root):
    if call('info', '--format', '{{.Host.Security.Rootless}}').stdout.strip() != 'true':
        raise RuntimeError('rootless Podman is required')
    if owned_container() is not None:
        raise RuntimeError('owned container already exists; stop or recover it first')
    call('image', 'inspect', IMAGE)
    paths = [ROOT / 'src-tauri/target/debug/firescene-gcs', ROOT / 'frontend/dist', DRIVER, ROOT / 'scripts/sitl-supervisor.py']
    if not all(p.exists() for p in paths):
        raise RuntimeError('simulation-feature debug binary, frontend/dist, or tauri-driver missing')
    run_id = uuid.uuid4().hex
    call('run', '-d', '--name', NAME, '--label', f'{LABEL_KEY}={LABEL_VALUE}', '--label', f'org.firescene.sitl.run={run_id}', '--network', 'none', '--ipc', 'private', '--pid', 'private', '--user', '65534:65534', '--cap-drop', 'all', '--security-opt', 'no-new-privileges', '--read-only', '--read-only-tmpfs=false', '--tmpfs', '/tmp:rw,nosuid,nodev,size=2g,mode=1777', '--tmpfs', '/run:rw,nosuid,nodev,size=32m,mode=1777', '--tmpfs', '/dev/shm:rw,nosuid,nodev,size=128m,mode=1777', '--no-hosts', '--pids-limit', '512', IMAGE, 'python3', '-c', 'import signal,time; signal.signal(signal.SIGCHLD, signal.SIG_IGN); signal.signal(signal.SIGTERM, lambda *_: exit(0)); time.sleep(86400)')
    try:
        c = owned_container()
        preflight(c)
        for source, dest in zip(paths, ['/tmp/firescene-gcs', '/tmp/frontend', '/tmp/tauri-driver', '/tmp/supervisor.py']):
            call('cp', str(source), f"{c['Id']}:{dest}")
        call('exec', '-d', '-e', f'FIRESCENE_SITL_RUN_ID={run_id}', '-e', 'FIRESCENE_SITL_PREFLIGHT=PASS', c['Id'], 'python3', '/tmp/supervisor.py')
        deadline = time.monotonic() + 180
        while time.monotonic() < deadline:
            failed = call('exec', c['Id'], 'cat', '/tmp/error.json', check=False)
            if failed.returncode == 0: raise RuntimeError('startup failed: ' + failed.stdout)
            ready = call('exec', c['Id'], 'cat', '/tmp/ready.json', check=False)
            if ready.returncode == 0:
                print(f'SITL ready: run {run_id}, container {c["Id"]}; FireScene received heartbeat and telemetry.')
                return 0
            time.sleep(1)
        raise RuntimeError('startup timed out')
    except Exception as exc:
        print(f'Start failed: {exc}. Owned container retained for stop/recover.', file=sys.stderr)
        raise


def stop(evidence_root):
    if call('info', '--format', '{{.Host.Security.Rootless}}').stdout.strip() != 'true':
        raise RuntimeError('rootless Podman is required')
    c = owned_container()
    if c is None:
        print('No owned container.')
        return 0
    cid = c['Id']
    if not cid or any(ch not in '0123456789abcdef' for ch in cid): raise RuntimeError('invalid immutable container ID')
    call('exec', cid, 'touch', '/tmp/stop-request')
    deadline = time.monotonic() + 60
    while time.monotonic() < deadline:
        result = call('exec', cid, 'cat', '/tmp/shutdown.json', check=False)
        if result.returncode == 0: break
        time.sleep(1)
    else: raise RuntimeError('supervisor did not finish; container retained for recover')
    shutdown = json.loads(result.stdout)
    print('Shutdown:', json.dumps(shutdown))
    if shutdown.get('remaining_groups'):
        raise RuntimeError('managed process groups remain; container retained for recover: '+str(shutdown['remaining_groups']))
    if shutdown.get('px4_exit_before_group_cleanup') is None:
        raise RuntimeError('PX4 did not exit gracefully; container retained for recover')
    root = Path(evidence_root).expanduser().resolve(strict=True)
    run_dir = Path(tempfile.mkdtemp(prefix='firescene-run-', dir=root))
    (run_dir / 'container-inspect.json').write_text(json.dumps(c, indent=2)+'\n')
    (run_dir / 'shutdown.json').write_text(json.dumps(shutdown, indent=2)+'\n')
    failures=[]
    for name, source in [('px4.log','/tmp/px4.log'),('gazebo.log','/tmp/gazebo.log'),('firescene.log','/tmp/firescene.log'),('status.json','/tmp/status.json'),('ulog','/tmp/work/log')]:
        result = call('cp', f'{cid}:{source}', str(run_dir / name), check=False)
        if result.returncode: failures.append(name+': '+result.stderr.strip())
    ulogs = list((run_dir / 'ulog').rglob('*.ulg')) if (run_dir / 'ulog').exists() else []
    if not ulogs or not all(path.is_file() and path.stat().st_size > 0 for path in ulogs):
        failures.append('ULog missing or empty')
    if shutdown.get('px4_exit') == 0 and (run_dir / 'px4.log').exists() and 'Exiting NOW.' not in (run_dir / 'px4.log').read_text(errors='replace'):
        failures.append('PX4 shutdown log marker missing')
    output=call('logs', cid, check=False)
    (run_dir/'container.log').write_text(output.stdout+output.stderr)
    if output.returncode: failures.append('container logs')
    (run_dir/'collection.json').write_text(json.dumps({'errors':failures},indent=2))
    if failures: raise RuntimeError(f'collection incomplete; running container retained: {run_dir}: {failures}')
    stopped=call('stop','--time','10',cid,check=False)
    if stopped.returncode: raise RuntimeError('container stop failed; retained: '+stopped.stderr)
    if json.loads(call('inspect',cid).stdout)[0].get('State',{}).get('Running'): raise RuntimeError('container still running')
    call('rm',cid)
    if owned_container() is not None: raise RuntimeError('container remains after removal')
    (run_dir/'cleanup.json').write_text(json.dumps({'stopped':True,'removed':True},indent=2))
    print(f'Container stopped and removed; evidence: {run_dir}')
    if shutdown.get('error') or shutdown.get('px4_exit') != 0:
        raise RuntimeError(f'managed process failed; evidence: {run_dir}')
    return 0

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('action', choices=['start', 'status', 'stop', 'recover', 'archive-stopped'])
    parser.add_argument('--evidence-root', default=str(Path.home() / 'FireScene-evidence/phase7'), help='existing evidence directory (default: ~/FireScene-evidence/phase7)')
    parser.add_argument('--prior-evidence', help='verified previous evidence directory for archive-stopped')
    args = parser.parse_args()
    if args.action == 'status':
        c = owned_container()
        if c is None: print(json.dumps({'container': 'ABSENT', 'manager': 'ON_DEMAND', 'environment': 'UNKNOWN', 'connection': None, 'control_authority': 'NONE'}))
        else:
            running = c.get('State', {}).get('Running', False)
            labels = c.get('Config', {}).get('Labels') or {}
            try:
                alive = supervisor_alive(c['Id']) if running and labels.get('org.firescene.sitl.run') else None
                sample, age = read_diagnostic(c['Id']) if alive else (None, None)
            except (RuntimeError, OSError, subprocess.CalledProcessError):
                alive, sample, age = None, None, None
            finished = call('exec', c['Id'], 'test', '-f', '/tmp/shutdown.json', check=False).returncode == 0 if running and alive is False else False
            status = diagnostic_status(c, alive, sample, age)
            status['shutdown_complete'] = finished
            print(json.dumps(status, indent=2))
            if alive is False and not finished: return 1
        return 0
    if args.action == 'start': return start(args.evidence_root)
    if args.action == 'stop': return stop(args.evidence_root)
    if args.action == 'archive-stopped':
        if not args.prior_evidence: raise RuntimeError('archive-stopped requires --prior-evidence')
        return archive_stopped(args.evidence_root, args.prior_evidence)
    return recover(args.evidence_root)


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (RuntimeError, OSError, ValueError, subprocess.CalledProcessError) as exc:
        print(f'FAIL: {exc}', file=sys.stderr)
        sys.exit(1)
