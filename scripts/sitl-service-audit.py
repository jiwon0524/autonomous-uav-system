#!/usr/bin/env python3
"""Fail-closed audit of selected transient-service controls; never starts SITL."""
import errno
import os
import pathlib
import socket
import stat
import subprocess
import sys


def fail(message):
    print(f'FAIL: {message}', flush=True)
    sys.exit(1)


def run(*args):
    try:
        return subprocess.check_output(args, text=True, stderr=subprocess.STDOUT).strip()
    except (OSError, subprocess.CalledProcessError) as exc:
        fail(f'cannot inspect {args[0]}: {exc}')


if os.getuid() == 0:
    fail('service must not run as root')
status = pathlib.Path('/proc/self/status').read_text()
for required in ('CapEff:\t0000000000000000', 'NoNewPrivs:\t1'):
    if required not in status.splitlines():
        fail(f'required process property absent: {required}')
try:
    own_net = os.readlink('/proc/self/ns/net')
except OSError as exc:
    fail(f'cannot read service network namespace: {exc}')
host_net = os.environ.get('FIRESCENE_HOST_NETNS', '')
if not host_net.startswith('net:[') or not host_net.endswith(']'):
    fail('host network namespace was not supplied by the invoking terminal')
if own_net == host_net:
    fail('network namespace matches host PID 1')
links = run('ip', '-o', 'link', 'show').splitlines()
if len(links) != 1 or links[0].split(': ', 2)[1].split('@', 1)[0] != 'lo':
    fail('network interfaces other than loopback present')
if 'UP' not in links[0].split('>', 1)[0].split('<', 1)[-1].split(','):
    fail('loopback is not up')
for family in ('-4', '-6'):
    if run('ip', family, 'route', 'show', 'table', 'main'):
        fail(f'{family} main routing table is not empty')
for family in (getattr(socket, 'AF_PACKET', 17),):
    try:
        sock = socket.socket(family, socket.SOCK_STREAM)
    except OSError as exc:
        if exc.errno not in (errno.EPERM, errno.EACCES, errno.EAFNOSUPPORT):
            fail(f'address family {family} returned unexpected error: {exc}')
    else:
        sock.close()
        fail(f'address family {family} socket creation was permitted')
for descriptor in os.listdir('/proc/self/fd'):
    try:
        number = int(descriptor)
        mode = os.fstat(number).st_mode
    except (ValueError, OSError):
        continue
    if stat.S_ISSOCK(mode) or number > 2:
        fail(f'unexpected inherited file descriptor {number}')
for pattern in ('serial', 'ttyACM*', 'ttyUSB*', 'ttyS*', 'rfcomm*', 'hidraw*', 'bus/usb', 'video*', 'spidev*', 'i2c-*', 'uinput'):
    if any(pathlib.Path('/dev').glob(pattern)):
        fail(f'physical device path visible: /dev/{pattern}')
try:
    os.stat('/proc/1/root/dev')
except OSError as exc:
    if exc.errno not in (errno.EACCES, errno.EPERM, errno.ENOENT):
        fail(f'cannot determine access to host device path: {exc}')
else:
    fail('host PID 1 device directory is accessible')
if os.environ.get('AUDIT_ASSETS') != '/opt/firescene-assets':
    fail('copied asset mount is required for the local IPC audit')
try:
    subprocess.run(['/usr/bin/python3', '/opt/firescene-sitl-ipc-audit.py'], check=True)
except (OSError, subprocess.CalledProcessError) as exc:
    fail(f'local IPC or asset audit failed: {exc}')
print(f'PASS: uid={os.getuid()} netns={own_net}, loopback only, no routes, no capabilities, no inherited sockets, AF_PACKET denied, common devices hidden')
print('NOT VERIFIED: physical/bridge inventory, indirect file/FIFO/IPC relays, device cgroup policy, Gazebo compatibility and real aircraft isolation')
