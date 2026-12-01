//! Managed SITL lifecycle hint. It never identifies a sender or grants authority.
use serde::Deserialize;
use std::{path::Path, time::Duration};

#[derive(Deserialize)]
struct Lease {
    run_id: String,
    monotonic: f64,
    healthy: bool,
}

pub(crate) struct Guard {
    run_id: String,
}

impl Guard {
    pub(crate) fn from_environment() -> Option<Self> {
        std::env::var_os("FIRESCENE_SITL_RUN_ID").map(|id| Self {
            run_id: id.to_string_lossy().into_owned(),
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
        let data = std::fs::read(Path::new("/tmp/firescene-managed-lease.json"));
        data.ok()
            .filter(|bytes| bytes.len() <= 4096)
            .and_then(|bytes| serde_json::from_slice::<Lease>(&bytes).ok())
            .is_some_and(|lease| valid_sample(&self.run_id, &lease, now))
    }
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
}
