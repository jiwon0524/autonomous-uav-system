# Rootless Podman PX4 SITL trial — 2026-11-29

Result: actual PX4 v1.16.0 and Gazebo Sim 8.15.0 started; x500_0 was spawned and PX4 logged `gz_bridge` connection and successful startup. The existing receive-only `sitl_receive_probe` received a PX4 HEARTBEAT and a valid basic telemetry message from system 1, component 1. It does not identify which telemetry field passed and does not authenticate the sender. No flight commands were sent. FireScene backend and Tauri GUI were not tested.

The trial used `localhost/firescene-sitl:transport-fix` (sha256 d7af144295e8fc8c70d9d2e00aa9a86e188b481b0aceec92a089b7396286f61a), built from the original `localhost/firescene-sitl:dev` with `RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends gz-transport13-cli && rm -rf /var/lib/apt/lists/*`. The original Containerfile is alongside this report. Package versions and the Ubuntu tag are not pinned: rebuilding is not byte reproducible. The OSRF key is copied from `/usr/share/keyrings/pkgs-osrf-archive-keyring.gpg`, not supplied here; verify its origin independently.

The original build context `assets` was copied from the independent PX4 v1.16 checkout at commit 6ea3539157ca358c70a515878b77077af7d4611d: `build/px4_sitl_default/bin`, `build/px4_sitl_default/etc`, `build/px4_sitl_default/src/modules/simulation/gz_plugins`, `Tools/simulation/gz/models`, `Tools/simulation/gz/worlds`, and `src/modules/simulation/gz_bridge/server.config`. The copied PX4 executable SHA-256 is `6b106a20d2a89d774b09f350d6801d2810beb21df0e907bbd643d174e4a086f6`. These large assets and the image are not committed. Copy the six items into an `assets` directory under the build context, preserving the names `bin`, `etc`, `gz_plugins`, `models`, `worlds`, and `server.config`; copy the OSRF key as `osrf.gpg`. Build the original Containerfile and then apply the CLI layer described above. Recheck versions and image provenance; reconstructed assets and build are not yet independently retested.

The exact candidate invocation was:

```sh
podman run -d --name firescene-sitl-eval --network none --ipc private --pid private --user 65534:65534 --cap-drop all --security-opt no-new-privileges --read-only --read-only-tmpfs=false --tmpfs /tmp:rw,nosuid,nodev,size=1g,mode=1777 --tmpfs /run:rw,nosuid,nodev,size=32m,mode=1777 --tmpfs /dev/shm:rw,nosuid,nodev,size=128m,mode=1777 --no-hosts --pids-limit 512 localhost/firescene-sitl:transport-fix python3 -c 'import signal,time; signal.signal(signal.SIGTERM, lambda *_: exit(0)); time.sleep(1200)'
```

Before launch inspect the effective settings and mounts and run `python3 canary-check.py` on the host while the named container runs. The check uses positive host pathname/abstract Unix and TCP listeners, verifies their isolation, verifies local Unix and UDP, writable private shm, hidden host home and denial of mknod. Inspect also loopback-only networking and empty routes, private IPC/PID, no added devices or user binds, read-only root, UID, caps, NoNewPrivs and seccomp, writable directories and FIFO/socket exposure. Podman supplies its own hostname and container metadata mounts and pseudo-device mounts. These observations cover the tested configuration, not every possible host relay or a formal proof of isolation. Do not start if a check fails.

Copy the already built `src-tauri/target/debug/examples/sitl_receive_probe` into container `/tmp/sitl_receive_probe` using `podman cp`; start it before PX4 with its output redirected to `/tmp/receiver.log`. It only binds UDP loopback and receives. In the container create `/tmp/home`, `/tmp/work`, `/tmp/physics`, then link `/tmp/physics/libgz-physics-dartsim-plugin.so` to `/usr/lib/x86_64-linux-gnu/gz-physics-7/engine-plugins/libgz-physics7-dartsim-plugin.so.7`. In `/tmp/work`, launch `/opt/firescene-assets/bin/px4 -d /opt/firescene-assets/etc` with:

```sh
HOME=/tmp/home
PATH=/opt/firescene-assets/bin:/usr/bin:/bin
HEADLESS=1
PX4_SIM_MODEL=gz_x500
PX4_GZ_MODELS=/opt/firescene-assets/models
PX4_GZ_WORLDS=/opt/firescene-assets/worlds
GZ_SIM_RESOURCE_PATH=/opt/firescene-assets/models:/opt/firescene-assets/worlds
GZ_SIM_SYSTEM_PLUGIN_PATH=/opt/firescene-assets/gz_plugins
GZ_SIM_SERVER_CONFIG_PATH=/opt/firescene-assets/server.config
GZ_SIM_PHYSICS_ENGINE_PATH=/tmp/physics
GZ_IP=127.0.0.1
```

Export those variables. Read the retained logs and verify actual world, model, bridge and receive results separately. The initial launch used the wrong PX4 data path; correcting it allowed initialization. The original image lacked `gz-transport13-cli`, so PX4 could not discover the world; the added package fixed that failure. Gazebo reports missing OpticalFlow and GStreamer plugin dependencies; they were not needed to establish the observed x500/telemetry result and remain unresolved. Initial preflight warnings included EKF data and no GCS connection. This is not an arming or flight test.

PX4 shutdown was requested using its local `px4-shutdown` executable: it returned 255 but the log recorded `Exiting NOW.` and the PX4 process disappeared. Gazebo remained and was sent SIGINT, after which it became a zombie until the container stopped. The test PID 1 did not reap orphaned children; complete graceful lifecycle management remains open. The container was stopped and removed, not left running. A ULog was copied to `/home/jiwon/FireScene-evidence/phase7/podman-sitl-20261129/firescene-sitl-ulog`. Avoid running a GUI or host network bridge until separately reviewed. Real-aircraft command lock remains in force.
