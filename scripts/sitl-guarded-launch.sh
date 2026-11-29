#!/usr/bin/env bash
# User-operated, headless PX4 compatibility run. No FireScene sender or flight commands.
set -euo pipefail
readonly PROJECT=/home/jiwon/FireScene-Development/phase7
readonly PX4=/home/jiwon/FireScene-Development/PX4-v1.16.0-sitl
readonly RUNHOME="$PX4/build/firescene-sitl-service-home"
[ "$(id -u)" -eq 1000 ] || { echo 'FAIL: expected ordinary user UID 1000'; exit 1; }
# This audit must run in the same candidate service, with live host canaries.
/usr/bin/python3 /opt/firescene-sitl-service-audit.py || { echo 'FAIL: candidate service audit'; exit 1; }
# The read-only service mount alone does not prevent its host owner editing it.
/usr/bin/python3 /opt/firescene-bind-audit.py --require-protected /opt/firescene-assets || { echo 'FAIL: host-writable asset snapshot'; exit 1; }
# The checks are necessary but do not yet establish every host relay, device
# cgroup and immutable bind boundary. Fail closed until that review is complete.
echo 'BLOCKED: IPC and asset checks passed, but complete execution isolation is not yet verified. No simulator started.'
exit 78

# Preserved launch sequence; intentionally unreachable pending a verified boundary.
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
