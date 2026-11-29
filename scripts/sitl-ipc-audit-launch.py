#!/usr/bin/python3
"""Create harmless host canaries and run one diagnostic transient service."""
import argparse
import os
import secrets
import socket
import subprocess
import sys
import tempfile


def main():
    if os.getuid() == 0:
        raise RuntimeError('invoke as the ordinary desktop user, without sudo')
    project = os.path.dirname(os.path.dirname(os.path.realpath(__file__)))
    audit = os.path.join(project, 'scripts', 'sitl-ipc-audit.py')
    if not os.path.isfile(audit):
        raise RuntimeError('audit script missing')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--assets', help='candidate copied asset directory to inspect read-only inside the diagnostic service')
    parser.add_argument('--service-audit', action='store_true', help='run the combined service audit without starting a simulator')
    args = parser.parse_args()
    if args.service_audit and not args.assets:
        raise RuntimeError('--service-audit requires --assets')
    assets = os.path.realpath(args.assets, strict=True) if args.assets else None
    if assets and (not os.path.isdir(assets) or ':' in assets or any(c.isspace() for c in assets)):
        raise RuntimeError('invalid asset directory for systemd bind')
    host_net = os.readlink('/proc/self/ns/net')
    with tempfile.TemporaryDirectory(prefix='firescene-host-canary-', dir='/tmp') as directory:
        path = os.path.join(directory, 'host.sock')
        abstract = 'firescene-audit-' + secrets.token_hex(16)
        with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as pathname, \
             socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as abstract_socket, \
             socket.socket(socket.AF_INET, socket.SOCK_STREAM) as tcp:
            pathname.bind(path); pathname.listen(1)
            abstract_socket.bind('\0' + abstract); abstract_socket.listen(1)
            tcp.bind(('127.0.0.1', 0)); tcp.listen(1)
            port = tcp.getsockname()[1]
            # Positive controls: a denied service connection is meaningful only
            # when each host endpoint is actually accepting connections.
            for listener, family, address in ((pathname, socket.AF_UNIX, path),
                                              (abstract_socket, socket.AF_UNIX, '\0' + abstract),
                                              (tcp, socket.AF_INET, ('127.0.0.1', port))):
                with socket.socket(family, socket.SOCK_STREAM) as client:
                    client.settimeout(2)
                    client.connect(address)
                    peer, _ = listener.accept()
                    peer.close()
            options = [
                'PrivateNetwork=yes', 'PrivateDevices=yes', 'PrivateTmp=yes',
                'NoNewPrivileges=yes', 'CapabilityBoundingSet=',
                'RestrictAddressFamilies=AF_UNIX AF_INET AF_INET6 AF_NETLINK',
                'ProtectProc=invisible', 'ProtectSystem=strict', 'ProtectHome=tmpfs',
                'RestrictNamespaces=yes', 'SystemCallArchitectures=native',
                'TemporaryFileSystem=/run:ro', 'TemporaryFileSystem=/var:ro',
                'TemporaryFileSystem=/srv:ro', 'TemporaryFileSystem=/mnt:ro',
                'TemporaryFileSystem=/media:ro',
                f'BindReadOnlyPaths={audit}:/opt/firescene-sitl-ipc-audit.py',
                'WorkingDirectory=/tmp',
            ]
            if assets:
                options.extend([f'BindReadOnlyPaths={assets}:/opt/firescene-assets',
                    f'BindReadOnlyPaths={project}/scripts/sitl-bind-audit.py:/opt/firescene-bind-audit.py'])
            env = {'AUDIT_UID': str(os.getuid()), 'AUDIT_HOST_NETNS': host_net,
                   'AUDIT_CANARY_PATH': path, 'AUDIT_CANARY_ABSTRACT': abstract,
                   'AUDIT_CANARY_PORT': str(port)}
            if args.service_audit:
                options.append(f'BindReadOnlyPaths={project}/scripts/sitl-service-audit.py:/opt/firescene-sitl-service-audit.py')
                env['FIRESCENE_HOST_NETNS'] = host_net
            if assets:
                env['AUDIT_ASSETS'] = '/opt/firescene-assets'
            command = ['/usr/bin/sudo', '/usr/bin/systemd-run', '--wait', '--pipe', '--collect',
                       f'--uid={os.getuid()}']
            for option in options:
                command.extend(['--property', option])
            for key, value in env.items():
                command.extend(['--setenv', f'{key}={value}'])
            command.extend(['/usr/bin/python3', '/opt/firescene-sitl-service-audit.py' if args.service_audit else '/opt/firescene-sitl-ipc-audit.py'])
            print('Starting a diagnostic-only transient system service; sudo may request authentication.', flush=True)
            return subprocess.call(command)


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (OSError, RuntimeError) as exc:
        print(f'FAIL: {exc}', file=sys.stderr)
        sys.exit(1)
