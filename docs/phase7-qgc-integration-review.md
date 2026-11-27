# Phase 7 QGroundControl integration review

Status: partial analysis and read-only UI; PX4 SITL and physical aircraft NOT TESTED. Product checkpoint: `8dd095b`.

## Source and licensing

PX4 v1.16 documentation describes QGroundControl for configuration but does not establish a specific compatible QGC release in the material reviewed. QGC v4.4.4 is a fixed reference for the following source inspection, not a verified compatibility claim. Test a specific QGC release against the target PX4 firmware before selecting it.

* [v4.4.4 LinkManager.cc](https://github.com/mavlink/qgroundcontrol/blob/v4.4.4/src/comm/LinkManager.cc): link lifecycle and detection; compare FireScene's explicit allowlist and receive-only policy.
* [v4.4.4 MAVLinkProtocol.cc](https://github.com/mavlink/qgroundcontrol/blob/v4.4.4/src/comm/MAVLinkProtocol.cc): protocol handling. [QGC communication flow](https://github.com/mavlink/qgroundcontrol/blob/master/docs/en/qgc-dev-guide/communication_flow.md) describes detection, message parsing, vehicle creation and subsequent parameter requests; this master document is not a pinned v4.4.4 audit.
* [v4.4.4 Vehicle.cc](https://github.com/mavlink/qgroundcontrol/blob/v4.4.4/src/Vehicle/Vehicle.cc): vehicle state and command handling. The current [ActuatorTesting.cc](https://github.com/mavlink/qgroundcontrol/blob/master/src/Vehicle/Actuators/ActuatorTesting.cc) uses command acknowledgements and a watchdog; it is master, not a v4.4.4 compatibility assessment. These transmission paths are not incorporated or enabled.
* [v4.4.4 licensing](https://github.com/mavlink/qgroundcontrol/blob/v4.4.4/COPYING.md) describes Apache 2.0 / GPLv3 dual licensing and Qt licensing conditions. No QGC code was copied or linked. FireScene already uses Rust `mavlink` 0.21.0 (MIT/Apache-2.0 per package metadata) and `serialport` 4.10.1 (MPL-2.0 per package metadata). Full transitive dependency and distribution-license review remains open.

Serial transport configuration, UDP, mode and joystick management, actuator safety UI, and exact QGC v4.4.4/PX4 v1.16 compatibility require further source-level review. Do not treat QGC's bidirectional design as an authorization to weaken FireScene's read-only handle.

## Windows receive diagnosis

Existing evidence: COM4 discovered, opened and configured, RX 0, HEARTBEAT 0, RECEIVE_TIMEOUT, no Windows OS error. FireScene Windows code uses exclusive `GENERIC_READ`, `GetCommState`, `BuildCommDCBW`, `SetCommState`, and nonblocking-style read timeouts; it does not establish actual DTR/RTS state. QGC can send messages and request parameters; this differs from passive reception and may affect device behavior, but no causal conclusion follows without controlled hardware comparison. Compare same PC, cable, power, firmware, COM port and baud, with one application owning the port at a time; record QGC version, received data, and FireScene diagnostics. Preserve read-only policy. No verified serial defect was identified or modified; no claim of resolution.

## Maintenance panel and verification

Settings includes a read-only panel, unverified source and heartbeat type, received ARM only when LIVE, unsupported motor output/status, unverified F450 arrangement, disabled physical motor test and temporary simulated notes. Notes are not actual measurements, do not persist, and do not operate the internal aircraft model. Actual motor assignment, spin direction, telemetry, safety gate and test records are not implemented. No actual motor test may be performed until a separate reviewed safety procedure, propeller removal, independent safeguards and hardware-specific validation are in place.

At `8dd095b`: TypeScript, frontend tests (32), Vite build PASS; Rust default 61 PASS/1 ignored and simulation 87 PASS/1 ignored, each with Tauri permissions test 1 PASS. A subsequent focused maintenance server-render test passed; actual Tauri GUI, internal-flight GUI regression, production IPC and physical device are NOT TESTED for this change. Xvfb, tauri-driver and WebKitWebDriver were missing from the checked environment. Prior GUI and production IPC evidence applies to historical builds only. No SITL launch or command test occurred.

Open P1: complete source/connection target separation and verify GUI, simulation/real/replay interlocks and production IPC; independently isolate SITL and implement/review SITL-only transport. P2: Windows USB receive cause unconfirmed; motor mapping, telemetry and durable maintenance records unavailable; comprehensive QGC compatibility/license audit incomplete. No new P0 found; this is not a complete safety assessment.
