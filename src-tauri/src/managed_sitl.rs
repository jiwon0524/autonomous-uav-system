//! Managed SITL lifecycle hint. It never identifies a sender or grants authority.
use serde::Deserialize;
use std::{fs::OpenOptions, io::Read, os::unix::fs::OpenOptionsExt, path::Path, time::Duration};

#[derive(Deserialize)]
struct Lease {
    run_id: String,
    monotonic: f64,
    healthy: bool,
}

pub(crate) struct Guard {
    run_id: String,
    supervisor: Option<(u32, u64)>,
}

impl Guard {
    pub(crate) fn from_environment() -> Option<Self> {
        std::env::var_os("FIRESCENE_SITL_RUN_ID").map(|id| Self {
            run_id: id.to_string_lossy().into_owned(),
            supervisor: std::env::var("FIRESCENE_SITL_SUPERVISOR_PID")
                .ok()
                .and_then(|s| s.parse::<u32>().ok())
                .filter(|p| *p > 0)
                .zip(
                    std::env::var("FIRESCENE_SITL_SUPERVISOR_START")
                        .ok()
                        .and_then(|s| s.parse::<u64>().ok())
                        .filter(|s| *s > 0),
                ),
        })
    }

    pub(crate) fn valid(&self) -> bool {
        let mut clock = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        // CLOCK_MONOTONIC is shared with the supervisor in this container.
        if unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut clock) } != 0 {
            return false;
        }
        let now = clock.tv_sec as f64 + clock.tv_nsec as f64 / 1e9;
        self.valid_at(
            Path::new("/tmp/firescene-managed-lease.json"),
            Path::new("/proc"),
            now,
        )
    }

    fn valid_at(&self, path: &Path, proc_root: &Path, now: f64) -> bool {
        let Some((pid, start)) = self.supervisor else {
            return false;
        };
        let process = proc_root.join(pid.to_string());
        let Some(stat) = read_bounded(&process.join("stat"), 4096) else {
            return false;
        };
        let Some(cmdline) = read_bounded(&process.join("cmdline"), 4096) else {
            return false;
        };
        if !supervisor_matches(&stat, &cmdline, start) {
            return false;
        }
        let lease_valid = read_bounded(path, 4096)
            .and_then(|bytes| serde_json::from_slice::<Lease>(&bytes).ok())
            .is_some_and(|lease| valid_sample(&self.run_id, &lease, now));
        lease_valid
            && read_bounded(&process.join("stat"), 4096)
                .is_some_and(|last| supervisor_matches(&last, &cmdline, start))
    }
}

fn read_bounded(path: &Path, limit: usize) -> Option<Vec<u8>> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC)
        .open(path)
        .ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    file.take((limit + 1) as u64).read_to_end(&mut bytes).ok()?;
    (bytes.len() <= limit).then_some(bytes)
}

fn supervisor_matches(stat: &[u8], cmdline: &[u8], expected_start: u64) -> bool {
    let Ok(stat) = std::str::from_utf8(stat) else {
        return false;
    };
    let Some((_, fields)) = stat.rsplit_once(") ") else {
        return false;
    };
    let mut fields = fields.split_whitespace();
    let Some(state) = fields.next() else {
        return false;
    };
    let start = fields.nth(18).and_then(|s| s.parse::<u64>().ok());
    matches!(state, "R" | "S" | "D" | "I")
        && start == Some(expected_start)
        && cmdline.starts_with(b"python3\0/tmp/supervisor.py\0")
}

fn valid_sample(run_id: &str, lease: &Lease, now: f64) -> bool {
    !run_id.is_empty()
        && lease.run_id == run_id
        && lease.healthy
        && (0.0..=Duration::from_secs(3).as_secs_f64()).contains(&(now - lease.monotonic))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, os::unix::fs::symlink, time::SystemTime};
    #[test]
    fn only_current_fresh_healthy_sample_is_accepted() {
        let mut lease = Lease {
            run_id: "run".into(),
            monotonic: 10.0,
            healthy: true,
        };
        assert!(valid_sample("run", &lease, 12.0));
        assert!(!valid_sample("old", &lease, 12.0));
        assert!(!valid_sample("run", &lease, 14.0));
        assert!(!valid_sample("run", &lease, 9.0));
        lease.healthy = false;
        assert!(!valid_sample("run", &lease, 11.0));
    }

    #[test]
    fn supervisor_replacement_expiry_and_unsafe_lease_fail_closed() {
        let path = std::env::temp_dir().join(format!(
            "firescene-guard-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let process = path.join("proc/17");
        fs::create_dir_all(&process).unwrap();
        let stat = |state: &str, start: u64| {
            format!(
                "17 (supervisor) {state} {} {start}\n",
                vec!["1"; 18].join(" ")
            )
        };
        fs::write(process.join("stat"), stat("S", 123)).unwrap();
        fs::write(process.join("cmdline"), b"python3\0/tmp/supervisor.py\0").unwrap();
        let lease = path.join("lease");
        fs::write(
            &lease,
            r#"{"run_id":"run","monotonic":10.0,"healthy":true}"#,
        )
        .unwrap();
        let guard = Guard {
            run_id: "run".into(),
            supervisor: Some((17, 123)),
        };
        assert!(guard.valid_at(&lease, &path.join("proc"), 11.0));
        assert!(!guard.valid_at(&lease, &path.join("proc"), 14.0));
        fs::write(process.join("stat"), stat("S", 124)).unwrap();
        assert!(!guard.valid_at(&lease, &path.join("proc"), 11.0));
        fs::write(process.join("stat"), stat("T", 123)).unwrap();
        assert!(!guard.valid_at(&lease, &path.join("proc"), 11.0));
        fs::write(process.join("stat"), stat("S", 123)).unwrap();
        fs::write(process.join("cmdline"), b"different\0").unwrap();
        assert!(!guard.valid_at(&lease, &path.join("proc"), 11.0));
        fs::write(process.join("cmdline"), b"python3\0/tmp/supervisor.py\0").unwrap();
        fs::remove_file(&lease).unwrap();
        symlink(process.join("stat"), &lease).unwrap();
        assert!(!guard.valid_at(&lease, &path.join("proc"), 11.0));
        fs::remove_file(&lease).unwrap();
        fs::write(&lease, vec![b'x'; 4097]).unwrap();
        assert!(!guard.valid_at(&lease, &path.join("proc"), 11.0));
        fs::remove_file(&lease).unwrap();
        use std::os::unix::ffi::OsStrExt;
        let fifo = std::ffi::CString::new(lease.as_os_str().as_bytes()).unwrap();
        assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o600) }, 0);
        assert!(!guard.valid_at(&lease, &path.join("proc"), 11.0));
        assert!(!Guard {
            run_id: "run".into(),
            supervisor: None
        }
        .valid_at(&lease, &path.join("proc"), 11.0));
        fs::remove_dir_all(path).unwrap();
    }
}
