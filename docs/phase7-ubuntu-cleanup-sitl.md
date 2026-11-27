# Ubuntu cleanup and offline SITL lifecycle — 2026-11-27

## Approved cleanup

Only the eight expressly approved paths were removed: debug/build, release/build, debug/incremental under `/home/jiwon/autonomous-uav-system/src-tauri/target` and `/home/jiwon/Projects/firescene-phase7/src-tauri/target`, plus `/home/jiwon/.cache/pip` and `/home/jiwon/.npm/_cacache`. No other path was intentionally deleted. `df -B1 /home/jiwon`: available before 15090683904 bytes; immediately after 41258659840 bytes; increase 26167975936 bytes (24.37 GiB). Later builds change available space. Original release bundle and all of the current `/home/jiwon/FireScene-Development/phase7/src-tauri/target` were retained.

Before and after hashes identical: `FireScene GCS_0.1.1_amd64.deb` SHA-256 `97377f07d748fc857bfd8b076070e809ce78c6e2b5c8cd07d79520fa95202dc0`; `FireScene GCS_0.1.0_amd64.deb` `fb23e3c1bccf9b8389e8886874eb1049f1314964fea458cf3328223b8fbf9b42`. Original source changes, repository, evidence and PX4/Gazebo installation were not altered by cleanup.

## Product commit 389e7fd

`src-tauri/src/sitl_adapter.rs` implements an offline prototype using existing command Request and Status types. It provides pending/ACK/rejected/completed/timeout/cancelled state and requires a matching session, a post-ACK observation and maximum observation age to report completion. It understands ARM, DISARM, TAKEOFF, HOLD, LAND, and MODE Hold as abstract expected observations. It has no MAVLink serialization, no network/serial transport, no authority manager wiring, no real independent watchdog, no manual input interface, no IPC registration, no UI, and no runtime construction. It is included only under simulation+debug. It is not a functional PX4 SITL adapter or PX4 validation.

ACK request IDs are provided by the prototype's caller; real MAVLink COMMAND_ACK does not contain this internal ID. A future design must handle source/target identities, command-type matching, delayed/duplicate ACK ambiguity, retries and session/transport lifetime before relying on this. The prototype airborne flag is passed separately from observation and must be bound to one verified fresh telemetry snapshot before integration. Local revoke cannot cancel a vehicle command that has already been sent. No safety manager, interlock, recording or production command restrictions were relaxed. Follow [PX4 v1.16 MAVLink](https://docs.px4.io/v1.16/en/middleware/mavlink) and [MAVLink command protocol](https://mavlink.io/en/services/command.html).

## Validation and next work

Raw logs at `~/FireScene-evidence/phase7/px4-integration/389e7fd/`: Rust simulation 91 passed/1 ignored, Rust default 62 passed/1 ignored, Tauri permissions 1 passed each, TypeScript passed. New tests cover accepted ACK separate from observation, stale and wrong-session observation, mismatched ACK, timeout and revoke; these use local values only. No GUI interaction, production IPC or actual PX4 SITL test was performed for this commit.

VM plan was explicitly canceled. Existing Ubuntu network isolation has not been established and previous EPERM was not retried; loopback is not evidence of physical isolation. Do not enable a network sender until the real aircraft, serial/USB and radio/telemetry bridge are physically disconnected and host/network isolation is independently verified, along with a reviewed SITL-only transport. Actual flight and motors remain locked. P1: safe isolation, adapter/interlock/authority/watchdog integration, real ACK mapping, observed-state binding, lifecycle concurrency, GUI and release IPC validation. P2: full simulator compatibility and reproducible GUI tools. No new P0 established; verification is incomplete.
