#!/usr/bin/env bash
# User-operated, headless PX4 compatibility run. No FireScene sender or flight commands.
set -euo pipefail
readonly PROJECT=/home/jiwon/FireScene-Development/phase7
readonly PX4=/home/jiwon/FireScene-Development/PX4-v1.16.0-sitl
readonly RUNHOME="$PX4/build/firescene-sitl-service-home"
[ "$(id -u)" -eq 1000 ] || { echo 'FAIL: expected ordinary user UID 1000'; exit 1; }
/usr/bin/python3 "$PROJECT/scripts/sitl-service-audit.py" || { echo 'FAIL: candidate service audit'; exit 1; }
# PX4 POSIX startup requires a local daemon socket. Do not start PX4 when the
# current policy blocks AF_UNIX, and do not change that policy here.
if ! /usr/bin/python3 -c 'import socket; s=socket.socket(socket.AF_UNIX, socket.SOCK_STREAM); s.close()' >/dev/null 2>&1; then
  echo 'BLOCKED: PX4 requires AF_UNIX; the current isolation policy denies it. No simulator was started.'
  exit 78
fi
printf '\n%s\n' 'PAUSED: PX4 and Gazebo have NOT started.'
printf '%s\n' 'Inspect this service and its device cgroup from another terminal.'
printf '%s\n' 'Verify physical devices, bridges and indirect file/FIFO/IPC paths separately.'
printf '%s\n' 'Do not proceed if any isolation condition is uncertain.'
printf 'Service cgroup: '; cat /proc/self/cgroup
printf 'To proceed after verification type START-SITL, otherwise press Enter: '
IFS= read -r consent || exit 1
[ "$consent" = 'START-SITL' ] || { echo 'Stopped without starting SITL'; exit 1; }
cd "$PX4"
umask 077
mkdir -p "$RUNHOME"
export HOME="$RUNHOME"
export HEADLESS=1
log="$RUNHOME/px4-sitl-$(date +%Y%m%d-%H%M%S)-$$.log"
printf 'Starting headless PX4/Gazebo for at most 180 seconds. Log: %s\n' "$log"
printf '%s\n' 'No FireScene sender or flight commands are started by this script.'
set +e
timeout --signal=INT --kill-after=15s 180s make px4_sitl gz_x500 2>&1 | tee "$log"
result=${PIPESTATUS[0]}
set -e
printf 'PX4/Gazebo command exit: %s; log: %s\n' "$result" "$log"
exit "$result"
