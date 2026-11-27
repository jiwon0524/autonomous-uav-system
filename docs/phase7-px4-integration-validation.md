# Phase 7 PX4 integration — 2026-11-27

## User-reported hardware observations

The user reports an assembled DJI F450 with KOA FC, PX4 v1.16.0, M10 GPS and KOA telemetry; QGroundControl connected, motors operated, and takeoff/landing succeeded. The user also reports a FireScene aircraft connection and attributes the previous COM4 receive failure to an incorrect hardware connection. These are user reports: no raw logs or field-by-field telemetry evidence were supplied. Do not call QGroundControl flight a FireScene control test, or independently claim the USB root cause verified. FireScene hardware command transmission remains disabled.

## Current read-only change — product commit cd5b339

Decode first eight SERVO_OUTPUT_RAW values for port 0 and 1 from the already identified source component, with a two-second freshness limit. Display fresh matching source/system/component values as raw microseconds in the maintenance panel. Other ports and MAVLink 2 extension channels 9–16 are not supported. A raw value, including zero, is not interpreted as motor mapping, actual rotation, RPM, or motor health; source remains unauthenticated. No motor command or serial policy changed. ACTUATOR_OUTPUT_STATUS, ESC telemetry and verified physical mapping are not implemented. The panel's separately polled connection/telemetry snapshots do not have a shared UI session identifier; reconnecting to the same system/component may briefly show the prior snapshot, so session-consistency GUI review remains P1. Real received output is NOT TESTED. [MAVLink SERVO_OUTPUT_RAW](https://mavlink.io/en/messages/common.html#SERVO_OUTPUT_RAW).

Existing decoding covers HEARTBEAT mode/ARM, SYS_STATUS sensors/battery, GPS, position, altitude, speed, attitude, heading, landed state and status messages subject to receipt, validity, freshness and source matching. Neither a connection nor message decoding demonstrates all fields have been received from the real FC. Connection provenance and replay/internal simulation distinction still need complete end-to-end validation.

## SITL boundary and safety

No isolated environment has been demonstrated; no SITL was launched. No new transmit adapter or SITL interface is implemented. A future adapter must have an independently verified VM/device/network boundary, explicit simulation-only endpoint provenance, exclusive authority against live/replay/internal sessions, token and watchdog revocation, bounded commands, explicit ACK versus state observation, loss behavior and fail-closed transport lifetime. Loopback or a system ID is not proof of isolation. Actual aircraft use additionally requires independent RC/receiver, verified authority handover, operator abort/failsafes, and separate reviewed staged physical tests. No safety policy is relaxed.

## Reuse and references

Existing Rust mavlink 0.21.0 and serialport 4.10.1 are reused; no QGroundControl source code copied. The v4.4.4 [SerialLink](https://github.com/mavlink/qgroundcontrol/blob/v4.4.4/src/comm/SerialLink.cc), [LinkManager](https://github.com/mavlink/qgroundcontrol/blob/v4.4.4/src/comm/LinkManager.cc), [MAVLinkProtocol](https://github.com/mavlink/qgroundcontrol/blob/v4.4.4/src/comm/MAVLinkProtocol.cc), and [Vehicle](https://github.com/mavlink/qgroundcontrol/blob/v4.4.4/src/Vehicle/Vehicle.cc) are references, not compatibility proof. The prior analysis documents QGC's licensing and current actuator reference. The exact QGC version used in the reported hardware flight and a supported QGC/PX4 v1.16 compatibility pairing are unverified. Command, modes, joystick, actuator, calibration and link-loss source review remains incomplete.

## Validation

Logs and source ID: `~/FireScene-evidence/phase7/px4-integration/cd5b339/`. TypeScript PASS, frontend 33 PASS, Vite build PASS with chunk warning; Rust default 62 PASS and simulation 88 PASS, each 1 ignored and Tauri permissions 1 PASS. New raw-output test covers values, port bound and freshness. Existing tests cover internal command and read-only connection behavior. X11 startup on current debug simulation build with temporary profile: Vite HTTP 200, Tauri window and five-second process survival PASS; GUI interaction, display correctness, virtual flight GUI and production release IPC NOT TESTED. Neither a GUI startup nor a unit test is a physical aircraft or SITL test.

P1: UI session consistency/provenance and current GUI/release safety regressions, actual telemetry field validation, SITL isolation and SITL-only transport. P2: output channels 9–16, other ports and actuator/ESC telemetry unsupported, QGC version compatibility and further source/license review, GUI automation tools missing. No new P0 observed; safety assessment incomplete. Real flight and motor control remain locked.
