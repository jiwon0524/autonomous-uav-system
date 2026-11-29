#!/usr/bin/env python3
"""Development SITL container recovery. Launch integration is not implemented."""
import argparse
import json
from pathlib import Path
import subprocess
import sys
import tempfile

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


def recover(evidence_root):
    if call('info', '--format', '{{.Host.Security.Rootless}}').stdout.strip() != 'true':
        raise RuntimeError('rootless Podman is required')
    container = owned_container()
    if container is None:
        print('No owned stale container found.')
        return 0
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
    stop = call('stop', '--time', '10', image_id, check=False)
    if stop.returncode:
        raise RuntimeError(f'container stop failed; container retained; evidence {run_dir}: {stop.stderr.strip()}')
    # Reinspect by immutable ID and require stopped state before removing.
    state = json.loads(call('inspect', image_id).stdout)[0].get('State', {})
    if state.get('Running'):
        raise RuntimeError(f'container still running; retained; evidence {run_dir}')
    if failures:
        raise RuntimeError(f'log collection incomplete; stopped container retained for recovery; evidence {run_dir}: {failures}')
    removed = call('rm', image_id, check=False)
    if removed.returncode:
        raise RuntimeError(f'container removal failed; retained; evidence {run_dir}: {removed.stderr.strip()}')
    (run_dir / 'cleanup.json').write_text(json.dumps({'stopped': True, 'removed': True, 'collection_errors': failures}, indent=2) + '\n')
    print(f'Owned container stopped and removed. Evidence: {run_dir}')
    return 0


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('action', choices=['status', 'recover'])
    parser.add_argument('--evidence-root', default='/tmp')
    args = parser.parse_args()
    if args.action == 'status':
        c = owned_container()
        print('No owned container.' if c is None else json.dumps({'id': c['Id'], 'state': c.get('State', {})}, indent=2))
        return 0
    return recover(args.evidence_root)


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (RuntimeError, OSError, ValueError, subprocess.CalledProcessError) as exc:
        print(f'FAIL: {exc}', file=sys.stderr)
        sys.exit(1)
