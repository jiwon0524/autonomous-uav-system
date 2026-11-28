#!/usr/bin/python3
"""Read-only preflight for candidate bind sources; not an isolation proof."""
import argparse
import os
import stat
import sys


def scan(root):
    root = os.path.realpath(root)
    if not os.path.isdir(root):
        raise ValueError(f'not a directory: {root}')
    findings = []

    def failure(error):
        findings.append(('inaccessible', error.filename or root))

    for directory, subdirs, files in os.walk(root, followlinks=False, onerror=failure):
        for name in subdirs + files:
            path = os.path.join(directory, name)
            try:
                mode = os.lstat(path).st_mode
                if stat.S_ISLNK(mode):
                    resolved = os.path.realpath(path, strict=True)
                    if os.path.commonpath((root, resolved)) != root:
                        findings.append(('external-symlink', path))
                elif stat.S_ISSOCK(mode) or stat.S_ISFIFO(mode) or stat.S_ISCHR(mode) or stat.S_ISBLK(mode):
                    findings.append(('special-file', path))
                elif not (stat.S_ISDIR(mode) or stat.S_ISREG(mode)):
                    findings.append(('unknown-file-type', path))
            except (OSError, ValueError):
                findings.append(('unresolved-or-inaccessible', path))
    return root, findings


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('roots', nargs='+', help='candidate bind source directories')
    args = parser.parse_args()
    failed = False
    for path in args.roots:
        root, findings = scan(path)
        print(f'{root}: {len(findings)} finding(s)')
        for kind, name in findings:
            print(f'  {kind}: {name}')
        failed |= bool(findings)
    print('NOT VERIFIED: race-free snapshot, hard links, mount topology, writable file relays, host IPC or device isolation')
    print('DIAGNOSTIC ONLY: no service or simulator started')
    return 1 if failed else 0


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (OSError, ValueError) as error:
        print(f'FAIL: {error}', file=sys.stderr)
        sys.exit(2)
