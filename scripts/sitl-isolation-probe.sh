#!/bin/sh
# Diagnostic only. It never starts PX4, sends commands, or changes namespaces.
set -eu
fail() { printf 'FAIL: %s\n' "$*" >&2; exit 1; }
[ "$(id -u)" -ne 0 ] || fail 'run as a non-root user'
command -v ip >/dev/null 2>&1 || fail 'ip command unavailable'
status=$(cat /proc/self/status)
printf '%s\n' "$status" | grep -q '^CapEff:[[:space:]]*0000000000000000$' || fail 'effective capabilities are not zero'
printf '%s\n' "$status" | grep -q '^NoNewPrivs:[[:space:]]*1$' || fail 'NoNewPrivs is not set'
links=$(ip -o link show) || fail 'cannot inspect network interfaces'
printf '%s\n' "$links"
names=$(printf '%s\n' "$links" | awk -F': ' '{print $2}' | cut -d@ -f1)
[ "$names" = 'lo' ] || fail 'network namespace contains non-loopback interfaces'
ip -o link show lo | grep -q 'UP' || fail 'loopback is not up'
routes4=$(ip -4 route show) || fail 'cannot inspect IPv4 routes'
routes6=$(ip -6 route show) || fail 'cannot inspect IPv6 routes'
[ -z "$routes4" ] || fail 'IPv4 routes exist'
[ -z "$routes6" ] || fail 'IPv6 routes exist'
for path in /dev/serial /dev/ttyACM* /dev/ttyUSB* /dev/ttyS* /dev/rfcomm* /dev/hidraw* /dev/bus/usb /dev/video* /dev/spidev* /dev/i2c-* /dev/uinput; do
  [ ! -e "$path" ] || fail "device path accessible: $path"
done
printf 'UID: %s\n' "$(id -u)"
printf 'network namespace: %s\n' "$(readlink /proc/self/ns/net)"
printf '%s\n' "$status" | grep -E '^(CapEff|NoNewPrivs|Seccomp):'
printf '%s\n' 'PASS: selected interface, route, capability and device checks'
printf '%s\n' 'NOT VERIFIED: filesystem Unix sockets, other IPC, descriptors, physical device and bridge inventory, and enforcement against alternate device paths.'
