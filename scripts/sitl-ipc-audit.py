#!/usr/bin/python3
"""Diagnostic only: test candidate service isolation; never launch a simulator."""
import errno
import os
import socket
import stat
import subprocess
import sys
import tempfile


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def blocked(family, address):
    s = socket.socket(family, socket.SOCK_STREAM)
    s.settimeout(2)
    try:
        s.connect(address)
    except OSError as exc:
        require(exc.errno in (errno.ENOENT, errno.EACCES, errno.EPERM,
                              errno.ECONNREFUSED, errno.ENETUNREACH,
                              errno.EHOSTUNREACH), f'unexpected connection error: {exc}')
        return
    finally:
        s.close()
    raise RuntimeError(f'host canary reachable: family={family}')


def main():
    require(os.getuid() == int(os.environ['AUDIT_UID']) and os.getuid() != 0, 'incorrect service UID')
    status = open('/proc/self/status', encoding='ascii').read().splitlines()
    require('CapEff:\t0000000000000000' in status and 'NoNewPrivs:\t1' in status, 'capabilities or NoNewPrivileges')
    require(os.readlink('/proc/self/ns/net') != os.environ['AUDIT_HOST_NETNS'], 'host network namespace')
    links = subprocess.check_output(['/usr/sbin/ip', '-o', 'link', 'show'], text=True).splitlines()
    require(len(links) == 1 and links[0].split(': ', 2)[1] == 'lo' and 'UP' in links[0].split('>')[0].split('<')[-1].split(','), 'network interfaces')
    for family in ('-4', '-6'):
        require(not subprocess.check_output(['/usr/sbin/ip', family, 'route', 'show', 'table', 'main'], text=True).strip(), 'network route')
    for name in os.listdir('/proc/self/fd'):
        try:
            fd = int(name)
            mode = os.fstat(fd).st_mode
        except (ValueError, OSError):
            continue
        require(fd <= 2 and not stat.S_ISSOCK(mode), f'inherited descriptor {fd}')
    for path in ('/dev/serial', '/dev/bus/usb', '/run/systemd/system', '/home/jiwon', '/var/lib'):
        require(not os.path.exists(path), f'host path visible: {path}')
    with tempfile.TemporaryDirectory(prefix='local-ipc-', dir='/tmp') as directory:
        path = directory + '/local.sock'
        listener = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        listener.bind(path)
        listener.listen(1)
        client = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        client.settimeout(2)
        client.connect(path)
        peer, _ = listener.accept()
        client.sendall(b'local')
        require(peer.recv(5) == b'local', 'local UNIX exchange')
        peer.close(); client.close(); listener.close()
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as receiver, socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as sender:
        receiver.bind(('127.0.0.1', 0))
        receiver.settimeout(2)
        sender.sendto(b'local', receiver.getsockname())
        require(receiver.recv(5) == b'local', 'local loopback exchange')
    blocked(socket.AF_UNIX, os.environ['AUDIT_CANARY_PATH'])
    blocked(socket.AF_UNIX, '\0' + os.environ['AUDIT_CANARY_ABSTRACT'])
    blocked(socket.AF_INET, ('127.0.0.1', int(os.environ['AUDIT_CANARY_PORT'])))
    try:
        sock = socket.socket(getattr(socket, 'AF_PACKET', 17), socket.SOCK_RAW, 0)
    except OSError as exc:
        require(exc.errno in (errno.EPERM, errno.EACCES, errno.EAFNOSUPPORT), f'AF_PACKET error: {exc}')
    else:
        sock.close()
        raise RuntimeError('AF_PACKET allowed')
    if 'AUDIT_ASSETS' in os.environ:
        require(os.environ['AUDIT_ASSETS'] == '/opt/firescene-assets', 'unexpected asset mount')
        subprocess.run(['/usr/bin/python3', '/opt/firescene-bind-audit.py', os.environ['AUDIT_ASSETS']], check=True)
    print('PASS: local Unix exchange; selected host pathname, abstract and TCP canaries blocked')
    print('PASS: selected namespace, UID, capability, device path, descriptor and route checks')
    print('NOT VERIFIED: exhaustive host IPC, bind mounts, FIFO/file relays, alternate devices, cgroup enforcement, PX4 or Gazebo')
    print('DIAGNOSTIC ONLY: no simulator launched; this result is not authorization to start one')


if __name__ == '__main__':
    try:
        main()
    except (OSError, RuntimeError, KeyError, ValueError, subprocess.CalledProcessError) as exc:
        print(f'FAIL: {exc}', file=sys.stderr)
        sys.exit(1)
