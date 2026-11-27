# Phase 7-2B recovery and SITL validation — 2026-11-27

## Recovery status

The registered worktree `/tmp/firescene-phase7` is missing (Git reports it prunable); HEAD was `5eac7fe10cc7d32a807861014e94ae34a7a5e1b7`. Its index has no staged changes relative to HEAD. The prior unstaged `frontend/src/App.tsx`, `frontend/src/VirtualControl.tsx`, `tests/desktop_qa/run.py`, `handoff.md`, and untracked `docs/phase7-step2-sitl-validation.md` cannot be recovered from that missing directory. A filesystem search under the user's home and /tmp did not find the missing validation document. Git unreachable objects were inspected; they do not establish recovery of those files. Do not prune the original registration: a backup or snapshot may still exist. This separate recovery clone starts at the committed baseline, not the lost working tree. In particular its display changes are not the previously tested version, and source provenance labels require review.

The main checkout is on `phase6-integrated-release` at `f37abcc` with pre-existing modified and untracked documentation; it was not changed. No product implementation has been reconstructed or tested in this recovery clone.

## Evidence and scope

`~/FireScene-evidence/phase7/step2-sitl/internal-gui-results.json` reports PASS for simulated manual arm, takeoff, axes, release, opposite input, hold, land, disarm and unsupported return. The screenshot is beside it. This is an internal model result, not PX4 SITL. Because its corresponding uncommitted source is missing, it cannot validate the restored baseline. Previous TypeScript, frontend, Rust, build and GUI results were reported by the user, but their correspondence to the lost working tree cannot be independently established here.

`~/FireScene-evidence/phase7/step2/phase72-{normal,feature}-ipc/results.json` each report read-only status available and development virtual IPC rejected (eight not found, virtual_command denied by ACL). These are historical results, not fresh verification of the recovery clone. No safety policy was changed.

## PX4 and isolation

Existing `/home/jiwon/PX4-Autopilot` is clean on main and describes as `v1.18.0-beta1-759-gf90b40d61e`; it is not v1.16.0. The v1.16.0 tag peels to `6ea3539157ca358c70a515878b77077af7d4611d`; its Gazebo submodule commit `e05f4312d3f28aa621157610584a4870406cb6d3` is present in the existing local submodule object store. Ubuntu 24.04.5 and `gz-sim8` 8.15.0 are installed. PX4 v1.16 documentation specifies Gazebo Harmonic and Ubuntu 22.04/24.04, consistent with the installed major version, but a build and complete dependency check were not performed. Existing checkout and build were not changed.

Previously `unshare --net true` returned EPERM; not repeated. Here `/proc/self/status` reports `Seccomp: 2`, `NoNewPrivs: 1`, and no effective capabilities; user and network namespace IDs match visible PID 1. `kernel.unprivileged_userns_clone=1`, `user.max_user_namespaces=2147483647`, and `kernel.apparmor_restrict_unprivileged_userns=1`. These observations establish sandbox restrictions and an OS policy that may matter, but do not isolate the actual cause of EPERM or prove what an ordinary Ubuntu terminal permits. No restriction was bypassed. Loopback alone is not isolation. No PX4 launch, FireScene SITL integration or PX4 command test was performed; all are NOT TESTED.

## User-side preparation and safe procedure

1. First recover the original worktree and missing uncommitted files from a backup or snapshot, if available, without overwriting the existing Git worktree metadata. Save the five files listed above and any supporting files. The recovery clone is in volatile `/tmp`; preserve its documentation if needed.
2. Use a dedicated Ubuntu 22.04/24.04 VM with no physical USB/serial device passthrough, no network interface or route to any aircraft, FC, radio, telemetry bridge, or other host that can reach one. Verify device assignments, interfaces and routes inside the VM, and inspect the VM host's virtual network configuration; do not rely on localhost or a firewall assumption. Keep real hardware disconnected and unpowered. Do not attach FireScene to a SITL target until this isolation and target provenance have been independently verified and a SITL-only adapter has been implemented and reviewed. If isolation cannot be demonstrated, stop before command testing.
3. In that VM, use an independent checkout and install only dependencies approved by the user following the official [PX4 v1.16 Ubuntu setup](https://docs.px4.io/v1.16/en/dev_setup/dev_env_linux_ubuntu). Setup scripts may change system packages and need administrator privileges; inspect them before running. Network access may be needed for clone, submodules, dependencies and simulator assets. Do not reuse or overwrite the existing PX4 build.
4. In the isolated VM terminal, prepare and identify the independent source (choose a new directory):

```sh
git clone --branch v1.16.0 --recursive https://github.com/PX4/PX4-Autopilot.git PX4-Autopilot-v1.16.0
cd PX4-Autopilot-v1.16.0
git rev-parse HEAD
git describe --tags --exact-match
git submodule status --recursive
gz sim --versions
```

Confirm HEAD is `6ea3539157ca358c70a515878b77077af7d4611d`, tag is `v1.16.0`, submodules are initialized at recorded revisions (no `-`, `+` or `U` prefix), and Gazebo is Harmonic/gz-sim8. Record failures; do not infer binary version from an unrelated existing build.
5. After isolation is verified, follow [PX4 v1.16 Gazebo instructions](https://docs.px4.io/v1.16/en/sim_gazebo_gz/index):

```sh
mkdir -p "$HOME/firescene-sitl-logs"
make px4_sitl gz_x500 2>&1 | tee "$HOME/firescene-sitl-logs/px4-gazebo.log"
```

`HEADLESS=1 make px4_sitl gz_x500` is the documented headless alternative. Confirm build succeeds, PX4 starts, Gazebo displays the x500 (or headless server and simulation clock run), and PX4 console reports simulator connection and changing simulated state. Capture complete startup log, version and submodule output, Gazebo version, isolation evidence (redact sensitive details), and relevant error messages. An ACK alone does not prove a vehicle state transition. Do not run ARM or other command tests until FireScene's separate SITL-only transport and isolation are verified.
6. End using Ctrl-C in the launch terminal, check that PX4 and Gazebo child processes exited, and shut down the isolated VM. Preserve the logs. Do not kill unrelated host processes.

## Open items

P1: lost uncommitted work and source/evidence correspondence; provenance UI and safety regression must be restored/reviewed. P1: no independently demonstrated SITL isolation or SITL-only transport; all PX4 manual control, ACK/state, loss and authority-revocation tests remain NOT TESTED. No new P0 observed, but missing source prevents a complete P0/P1 assessment. P2: Windows COM4 opened and configured with RX 0, HEARTBEAT 0, RECEIVE_TIMEOUT and no Windows OS error according to prior hardware diagnosis; QGroundControl comparison on friend's laptop remains outstanding. Cause unknown; hardware remains read-only. Phase 7-3 is blocked pending recovery and requested SITL validation; do not start autonomous flight.


## 2026-11-27 persistent recovery continuation

The recovery clone was copied to `/home/jiwon/FireScene-Development/phase7`; its clean `1b6f2e2` checkpoint was preserved in `/home/jiwon/Archive/Drone-Research/Backups/firescene-phase7-recovery-1b6f2e2-persistent.bundle`, verified as a complete bundle. Original missing worktree registration and main checkout changes remain untouched. The lost uncommitted files were not recovered. `cfeb948` is a limited reimplementation: internal virtual control is explicitly identified as INTERNAL SIMULATION and not PX4 SITL, while user-selected simulation input is identified as UNVERIFIED SIMULATION SOURCE; compact display now uses the full provenance label. It does not implement a unified connection-target state or establish sender identity. Existing backend and command lock were not modified.

Fresh checks at product commit `cfeb948`: TypeScript PASS; frontend node test runner 32 PASS; Vite production build PASS (large chunk warning); Rust default 61 PASS, 1 ignored; simulation 87 PASS, 1 ignored; each Rust run included Tauri permissions test 1 PASS. These results were observed in command output; full raw logs were not captured. Actual Tauri GUI, flight actions, watchdog/focus GUI, replay and live-connection GUI interlocks, and normal/simulation release IPC were not rerun and remain NOT TESTED for this source. Existing historical evidence does not validate this commit. The prior development WebDriver tools under `/tmp/firescene-qa-tools` are missing; Xvfb, tauri-driver and WebKitWebDriver were not found on PATH. Further setup and GUI verification are required.

PX4 SITL remains NOT TESTED; follow the isolated VM procedure above. Windows COM4 diagnosis and read-only policy remain unchanged. P1: source labels and target state remain incomplete; GUI and release IPC verification is outstanding; SITL isolation and adapter remain unverified. P2: Windows USB receive timeout cause is unknown pending QGroundControl comparison. No new P0 was identified, but incomplete verification prevents a complete safety assessment. Phase 7-3 remains blocked.
