# Ubuntu isolated SITL namespace plan — 2026-11-27

## Current evidence

At FireScene commit `39ff5e7`, worktree clean; PX4 v1.16.0 checkout is at `6ea3539157ca358c70a515878b77077af7d4611d` and its prebuilt PX4 SHA-256 remains `6b106a20d2a89d774b09f350d6801d2810beb21df0e907bbd643d174e4a086f6`; Gazebo Sim is 8.15.0. User reports unprivileged `unshare --net true` exit 1 and `sudo unshare --net true` exit 0 in a normal Ubuntu terminal. This report establishes only that root can create a network namespace; it does not establish a safe SITL environment or change Codex sandbox permissions. No host configuration was changed and no PX4 was started in this work.

## Proposed transient environment

Ubuntu systemd 255 documents `PrivateNetwork=yes` as a separate network namespace with only loopback, and `PrivateDevices=yes` as a private `/dev` plus device restrictions. A single systemd transient service can contain PX4, Gazebo and the FireScene test process, so they share the same private network while the host retains its Ethernet, Tailscale and Internet. The service must use the ordinary `jiwon` user, no effective capabilities, `NoNewPrivileges=yes`, and no inherited external network sockets or physical devices. Root is needed only to create the transient service; it must not run PX4, Gazebo or FireScene as root. This is a proposal pending an actual test, not an isolation guarantee.

Important limitations: `PrivateNetwork` does not block filesystem-based AF_UNIX sockets, other IPC mechanisms, inherited file descriptors, proxies or brokers. `PrivateDevices` and the user's inability to access serial devices must be verified, including device-cgroup enforcement, alternate device paths and services that could relay to real hardware. A host GUI/display, session bus, shared runtime directories or X11 may themselves provide IPC to host services; do not bind them into the test as a shortcut. Prefer headless Gazebo for initial tests. Offline models and assets may be missing and lack of host Internet in the service may prevent startup. Do not change system-wide security settings or expose a bridge to fix this. This plan has not been evaluated against every possible IPC or hardware path and requires an explicit reviewed boundary before enabling a sender.

## Diagnostic only — run in a normal Ubuntu terminal

The user was asked to run a `sudo systemd-run` diagnostic with `PrivateNetwork`, `PrivateDevices`, `NoNewPrivileges` and an empty capability bounding set. No result has been received yet. A supplemental repository script makes selected assertions:

```sh
sudo systemd-run --wait --pipe --collect --uid=jiwon \
  -p PrivateNetwork=yes -p PrivateDevices=yes -p NoNewPrivileges=yes \
  -p 'CapabilityBoundingSet=' \
  /home/jiwon/FireScene-Development/phase7/scripts/sitl-isolation-probe.sh
```

The script is read-only, refuses root, checks zero effective capabilities and NoNewPrivs, only loopback and no IPv4/IPv6 routes, and checks common physical device paths. Its PASS covers only those checks. It deliberately prints the remaining IPC, descriptor, alternate device and hardware/bridge inventory items as NOT VERIFIED. It does not run a simulator or send commands. A failed assertion or missing command means stop and retain output. Inspect the transient unit's actual network/device namespace, device cgroup policy, accessible Unix sockets and bridges, inherited descriptors and process credentials independently before accepting isolation. Verify F450/FC/telemetry hardware and bridges are disconnected/unpowered. Do not test an attack against live equipment.

## Subsequent work after verified isolation

A single service with an explicitly reviewed IPC/filesystem boundary must launch the existing PX4 v1.16.0, Gazebo and, later, FireScene as the same unprivileged user. Capture process credentials, namespace IDs, device exposure, interface/routes and simulator logs before any command. Observe a real running simulator and distinguish it from all internal model evidence. Existing `sitl_contract.rs` and `sitl_adapter.rs` are unregistered offline prototypes: they have no transport, real MAVLink ACK mapping, session/authority interlock, manual input or watchdog wiring. Their use in a live sender requires source/session binding, ambiguity-safe ACK matching, freshness and post-ACK state observations, failure handling, watchdog/authority revocation, no real serial or network access, and release exclusion. No real or simulated command is authorized merely by this plan or by one diagnostic PASS. Preserve the no-transmission real-aircraft lock and do not disable PX4 safety checks.

Prior GUI internal-model and two release IPC checks at product `389e7fd` remain historical evidence only. PX4 launch, PX4 telemetry, commands and FireScene SITL integration are NOT TESTED in this continuation.

## 2026-11-27 user-reported basic isolation result

The user reports transient `run-u350.service` ran the earlier probe with UID 1000, private `net:[4026533472]`, only loopback, no effective capabilities, NoNewPrivs 1, Seccomp 2 and exit 0. The user's F450 is disconnected because it is damaged. This is accepted as a user-reported PASS for the selected basic checks; it does not prove the separate service that will run PX4 has the same configuration. Filesystem Unix sockets, other IPC, inherited descriptors, physical-device/bridge inventory and alternate device paths remain open.

`scripts/sitl-service-audit.py` adds fail-closed checks for a different network namespace from the host identifier supplied by the invoking terminal; one up loopback and empty main routes; zero effective capabilities and NoNewPrivs; inability to create AF_UNIX and AF_PACKET sockets; absence of inherited socket/extra descriptors; common device paths; and no access to host PID 1's device directory. A negative test in the current environment supplied its own network namespace as the host namespace and correctly failed before any simulator launch. `python3 -m py_compile` passed. The script has not yet been run inside the user-side candidate service. It does not prove physical or bridge inventory, inherited information outside its own file descriptor snapshot, file/FIFO/IPC relays, alternate device nodes or device cgroup enforcement; it prints these as NOT VERIFIED.

The user has been asked to run this audit under an additional transient service with `PrivateNetwork`, `PrivateDevices`, `PrivateTmp`, `NoNewPrivileges`, empty capabilities, `RestrictAddressFamilies=AF_INET AF_INET6 AF_NETLINK`, `ProtectProc=invisible`, `ProtectSystem=strict`, `ProtectHome=read-only` and `RestrictNamespaces=yes`. This is diagnostic only; the service does not launch PX4, Gazebo or FireScene. If any setting fails or Gazebo requires a prohibited IPC family, do not silently relax it. Any future actual service must repeat the effective checks in the same service and additionally verify its device cgroup, file/FIFO/host service boundaries and physical inventory. On multi-ABI systems review `SystemCallArchitectures=native` as part of enforcement. Headless rendering and offline asset availability remain untested under these constraints. No SITL command or sender is enabled.
