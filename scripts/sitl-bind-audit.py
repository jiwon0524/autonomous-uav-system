#!/usr/bin/python3
"""Read-only preflight for candidate bind sources; not an isolation proof."""
import argparse
import os
import stat
import sys


def nested_mounts(root, mountinfo):
    """Return submounts, including same-device bind mounts, without following them."""
    mounts = []
    for line in mountinfo:
        fields = line.split()
        if len(fields) < 10 or '-' not in fields:
            raise ValueError('invalid mountinfo')
        mount = fields[4]
        for escaped, value in (('\\040', ' '), ('\\011', '\t'), ('\\012', '\n'), ('\\134', '\\')):
            mount = mount.replace(escaped, value)
        mount = os.path.normpath(mount)
        if mount != root and os.path.commonpath((root, mount)) == root:
            mounts.append(mount)
    return mounts


def scan(root, require_protected=False):
    root = os.path.realpath(root)
    if not os.path.isdir(root):
        raise ValueError(f'not a directory: {root}')
    with open('/proc/self/mountinfo', encoding='utf-8') as info:
        submounts = set(nested_mounts(root, info))
    findings = [('nested-mount', path) for path in sorted(submounts)]
    if require_protected:
        if os.geteuid() == 0:
            raise ValueError('protected ownership check must run as the unprivileged service user')
        def check_protection(path, info):
            if info.st_uid != 0:
                findings.append(('not-root-owned', path))
            if not stat.S_ISLNK(info.st_mode) and (info.st_mode & 0o022 or os.access(path, os.W_OK)):
                findings.append(('writable', path))
        parent = root
        while True:
            check_protection(parent, os.lstat(parent))
            if parent == '/':
                break
            parent = os.path.dirname(parent)
    else:
        def check_protection(path, info):
            pass

    def failure(error):
        findings.append(('inaccessible', error.filename or root))

    for directory, subdirs, files in os.walk(root, followlinks=False, onerror=failure):
        subdirs[:] = [name for name in subdirs if os.path.join(directory, name) not in submounts]
        for name in subdirs + files:
            path = os.path.join(directory, name)
            if path in submounts:
                continue
            try:
                info = os.lstat(path)
                mode = info.st_mode
                check_protection(path, info)
                if stat.S_ISLNK(mode):
                    resolved = os.path.realpath(path, strict=True)
                    if os.path.commonpath((root, resolved)) != root:
                        findings.append(('external-symlink', path))
                elif stat.S_ISSOCK(mode) or stat.S_ISFIFO(mode) or stat.S_ISCHR(mode) or stat.S_ISBLK(mode):
                    findings.append(('special-file', path))
                elif stat.S_ISREG(mode) and info.st_nlink != 1:
                    findings.append(('multiple-hard-links', path))
                elif not (stat.S_ISDIR(mode) or stat.S_ISREG(mode)):
                    findings.append(('unknown-file-type', path))
            except (OSError, ValueError):
                findings.append(('unresolved-or-inaccessible', path))
    return root, findings


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--require-protected', action='store_true', help='require root-owned non-writable tree and ancestors; run unprivileged')
    parser.add_argument('roots', nargs='+', help='candidate bind source directories')
    args = parser.parse_args()
    failed = False
    for path in args.roots:
        root, findings = scan(path, require_protected=args.require_protected)
        print(f'{root}: {len(findings)} finding(s)')
        for kind, name in findings:
            print(f'  {kind}: {name}')
        failed |= bool(findings)
    print('NOT VERIFIED: host privileged writers, mount changes, other file relays, host IPC or device isolation')
    print('DIAGNOSTIC ONLY: no service or simulator started')
    return 1 if failed else 0


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (OSError, ValueError) as error:
        print(f'FAIL: {error}', file=sys.stderr)
        sys.exit(2)
