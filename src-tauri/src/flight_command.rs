//! Isolated in-memory development simulation. No transport or flight commands.
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, Deserialize)]
pub struct Request {
    pub id: u64,
    pub kind: String,
    pub mode: Option<String>,
}
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Status {
    Requested,
    Validating,
    Pending,
    Acknowledged,
    Completed,
    Rejected,
    Failed,
    Timeout,
    Cancelled,
    OutcomeUnknown,
}
#[derive(Clone, Debug, Serialize)]
pub struct View {
    pub id: u64,
    pub session: u64,
    pub requested_at_ms: u64,
    pub authority: String,
    pub safety: String,
    pub kind: String,
    pub status: Status,
    pub reason: Option<String>,
    pub armed: bool,
    pub mode: String,
    pub model_applied: bool,
}
#[derive(Clone, Debug, Default, Serialize)]
pub struct Aircraft {
    pub airborne: bool,
    pub north: f64,
    pub east: f64,
    pub altitude: f64,
    pub yaw_deg: f64,
    pub velocity: super::virtual_control::Axes,
}
#[derive(Default)]
pub struct Manager {
    current: Option<View>,
    deadline: Option<Instant>,
    last_id: u64,
    armed: bool,
    mode: String,
    applied: bool,
    aircraft: Aircraft,
    hold_until_neutral: bool,
}
impl Manager {
    pub fn start(&mut self) {
        *self = Self {
            mode: "Position".into(),
            ..Self::default()
        };
    }
    pub fn aircraft(&self) -> Aircraft {
        self.aircraft.clone()
    }
    pub fn neutralize(&mut self) {
        self.aircraft.velocity = Default::default();
    }
    pub fn manual_step(&mut self, axes: super::virtual_control::Axes, step: Duration) {
        if !self.armed || !self.aircraft.airborne {
            self.neutralize();
            return;
        }
        if self.hold_until_neutral {
            self.neutralize();
            if axes == Default::default() {
                self.hold_until_neutral = false;
            }
            return;
        }
        let dt = step.min(Duration::from_millis(100)).as_secs_f64();
        self.aircraft.velocity = axes;
        // Body-forward/right input transformed into the model's north/east frame.
        let yaw = self.aircraft.yaw_deg.to_radians();
        self.aircraft.north += (axes.forward * yaw.cos() - axes.right * yaw.sin()) * dt;
        self.aircraft.east += (axes.forward * yaw.sin() + axes.right * yaw.cos()) * dt;
        self.aircraft.altitude = (self.aircraft.altitude + axes.up * dt).max(0.1);
        self.aircraft.yaw_deg = (self.aircraft.yaw_deg + axes.yaw * 45.0 * dt).rem_euclid(360.0);
    }
    pub fn model_state(&self) -> (bool, &str) {
        (self.armed, &self.mode)
    }
    pub fn view(&self) -> Option<View> {
        self.current.clone()
    }
    pub fn request(
        &mut self,
        session: u64,
        req: Request,
        now: Instant,
    ) -> Result<View, &'static str> {
        if req.id == 0 || req.id <= self.last_id {
            return Err("duplicate or stale command");
        }
        if self.current.as_ref().is_some_and(|v| {
            matches!(
                v.status,
                Status::Requested | Status::Validating | Status::Pending | Status::Acknowledged
            )
        }) {
            return Err("command pending");
        }
        if !matches!(
            req.kind.as_str(),
            "ARM" | "DISARM" | "TAKEOFF" | "HOLD" | "LAND" | "RETURN" | "MANUAL" | "MODE"
        ) {
            return Err("unknown command");
        }
        self.last_id = req.id;
        let reason = if req.kind == "MODE" {
            Some(
                match req.mode.as_deref() {
                    Some("Position") => "Position",
                    Some("Hold") => "Hold",
                    _ => "INVALID",
                }
                .into(),
            )
        } else {
            None
        };
        self.applied = false;
        let v = View {
            id: req.id,
            session,
            requested_at_ms: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as u64,
            authority: "SIMULATION".into(),
            safety: "NORMAL".into(),
            kind: req.kind,
            status: Status::Requested,
            reason,
            armed: self.armed,
            mode: self.mode.clone(),
            model_applied: false,
        };
        self.deadline = Some(now + Duration::from_secs(5));
        self.current = Some(v.clone());
        Ok(v)
    }
    pub fn advance(
        &mut self,
        session: u64,
        now: Instant,
        observation: Option<(bool, &str, bool)>,
        hold_for_test: bool,
    ) -> Option<View> {
        let c = self.current.as_mut()?;
        if c.session != session {
            return None;
        }
        if self.deadline.is_some_and(|d| now >= d)
            && matches!(
                c.status,
                Status::Requested | Status::Validating | Status::Pending | Status::Acknowledged
            )
        {
            c.status = Status::Timeout;
            c.reason = Some("simulation timeout".into());
            self.deadline = None;
            return Some(c.clone());
        }
        if hold_for_test {
            return None;
        }
        match c.status {
            Status::Requested => c.status = Status::Validating,
            Status::Validating => {
                if !matches!(
                    c.kind.as_str(),
                    "ARM" | "DISARM" | "MODE" | "TAKEOFF" | "LAND" | "HOLD"
                ) {
                    c.status = Status::Rejected;
                    c.reason = Some("not implemented".into());
                    self.deadline = None;
                } else if (c.kind == "TAKEOFF" && (!self.armed || self.aircraft.airborne))
                    || (c.kind == "DISARM" && self.aircraft.airborne)
                    || ((c.kind == "LAND" || c.kind == "HOLD") && !self.aircraft.airborne)
                {
                    c.status = Status::Rejected;
                    c.reason = Some("invalid simulated flight state".into());
                    self.deadline = None;
                } else if c.kind == "MODE"
                    && !matches!(c.reason.as_deref(), Some("Position" | "Hold"))
                {
                    c.status = Status::Rejected;
                    c.reason = Some("unsupported simulated mode".into());
                    self.deadline = None;
                } else {
                    c.status = Status::Pending;
                }
            }
            Status::Pending => {
                c.status = Status::Acknowledged;
            }
            Status::Acknowledged => {
                if self.applied {
                    if std::env::var_os("FIRESCENE_QA_HOLD_AFTER_APPLY").as_deref()
                        == Some(std::ffi::OsStr::new("1"))
                    {
                        return None;
                    }
                    if observation != Some((self.armed, self.mode.as_str(), self.aircraft.airborne))
                    {
                        return None;
                    }
                    c.armed = self.armed;
                    c.mode = self.mode.clone();
                    c.status = Status::Completed;
                    c.reason = None;
                    self.deadline = None;
                    return Some(c.clone());
                }
                match c.kind.as_str() {
                    "ARM" => self.armed = true,
                    "DISARM" => self.armed = false,
                    "MODE" => self.mode = c.reason.clone().unwrap_or_default(),
                    "TAKEOFF" => {
                        self.aircraft.airborne = true;
                        self.aircraft.altitude = 1.0;
                        self.mode = "Hold".into();
                        self.hold_until_neutral = true;
                    }
                    "HOLD" => {
                        self.aircraft.velocity = Default::default();
                        self.mode = "Hold".into();
                        self.hold_until_neutral = true;
                    }
                    "LAND" => {
                        self.aircraft.airborne = false;
                        self.aircraft.altitude = 0.0;
                        self.aircraft.velocity = Default::default();
                        self.mode = "Position".into();
                    }
                    _ => {
                        c.status = Status::Failed;
                        c.reason = Some("adapter unavailable".into());
                        return Some(c.clone());
                    }
                }
                self.applied = true;
                c.model_applied = true;
                c.armed = self.armed;
                c.mode = self.mode.clone();
                return None;
            }
            _ => return None,
        }
        Some(c.clone())
    }
    pub fn cancel(&mut self) -> Option<View> {
        let c = self.current.as_mut()?;
        if matches!(
            c.status,
            Status::Requested | Status::Validating | Status::Pending | Status::Acknowledged
        ) {
            c.status = Status::Cancelled;
            c.reason = Some("authority revoked".into());
            self.deadline = None;
            Some(c.clone())
        } else {
            None
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn req(id: u64, kind: &str) -> Request {
        Request {
            id,
            kind: kind.into(),
            mode: None,
        }
    }
    #[test]
    fn ack_is_not_completion_and_replay_is_rejected() {
        let now = Instant::now();
        let mut m = Manager::default();
        m.start();
        m.request(3, req(1, "ARM"), now).unwrap();
        assert!(m.request(3, req(1, "ARM"), now).is_err());
        for _ in 0..3 {
            m.advance(3, now, Some((true, "Position", false)), false);
        }
        let ack = m.view().unwrap();
        assert_eq!(ack.status, Status::Acknowledged);
        assert!(!ack.armed);
        assert!(m.advance(4, now, None, false).is_none());
        assert!(m
            .advance(3, now, Some((true, "Position", false)), false)
            .is_none());
        let end = m
            .advance(3, now, Some((true, "Position", false)), false)
            .unwrap();
        assert!(end.armed);
        assert_eq!(end.status, Status::Completed);
        assert!(m.request(3, req(1, "ARM"), now).is_err());
    }
    #[test]
    fn revoke_timeout_and_unsupported_fail_closed() {
        let now = Instant::now();
        let mut m = Manager::default();
        m.start();
        m.request(1, req(1, "ARM"), now).unwrap();
        m.advance(1, now, None, false);
        assert_eq!(m.cancel().unwrap().status, Status::Cancelled);
        assert!(m.advance(1, now, None, false).is_none());
        m.request(1, req(2, "LAND"), now).unwrap();
        m.advance(1, now, None, false);
        assert_eq!(
            m.advance(1, now, None, false).unwrap().status,
            Status::Rejected
        );
        m.request(1, req(3, "ARM"), now).unwrap();
        assert_eq!(
            m.advance(1, now + Duration::from_secs(5), None, false)
                .unwrap()
                .status,
            Status::Timeout
        );
    }
    #[test]
    fn cancellation_after_ack_never_completes_and_new_session_rejects_old_reply() {
        let t = Instant::now();
        let mut m = Manager::default();
        m.start();
        m.request(11, req(1, "ARM"), t).unwrap();
        for _ in 0..3 {
            m.advance(11, t, None, false);
        }
        assert_eq!(m.view().unwrap().status, Status::Acknowledged);
        assert_eq!(m.cancel().unwrap().status, Status::Cancelled);
        assert!(m.advance(11, t, None, false).is_none());
        assert!(!m.model_state().0);
        m.start();
        m.request(12, req(1, "DISARM"), t).unwrap();
        assert!(m.advance(11, t, None, false).is_none());
        assert_eq!(m.view().unwrap().status, Status::Requested);
    }
    #[test]
    fn revoke_between_model_apply_and_observation_does_not_complete() {
        let t = Instant::now();
        let mut m = Manager::default();
        m.start();
        m.request(1, req(1, "ARM"), t).unwrap();
        for _ in 0..4 {
            m.advance(1, t, Some((false, "Position", false)), false);
        }
        assert!(m.model_state().0);
        assert_eq!(m.view().unwrap().status, Status::Acknowledged);
        assert_eq!(m.cancel().unwrap().status, Status::Cancelled);
        assert!(m
            .advance(1, t, Some((true, "Position", false)), false)
            .is_none());
        m.start();
        assert!(!m.model_state().0);
        assert!(m.view().is_none());
    }
    #[test]
    fn completion_waits_for_independent_observation() {
        let t = Instant::now();
        let mut m = Manager::default();
        m.start();
        m.request(1, req(1, "ARM"), t).unwrap();
        for _ in 0..4 {
            m.advance(1, t, Some((false, "Position", false)), false);
        }
        assert_eq!(m.view().unwrap().status, Status::Acknowledged);
        assert!(m
            .advance(1, t, Some((false, "Position", false)), false)
            .is_none());
        assert!(m.advance(1, t, None, false).is_none());
        assert_eq!(
            m.advance(1, t, Some((true, "Position", false)), false)
                .unwrap()
                .status,
            Status::Completed
        );
    }
    #[test]
    fn invalid_mode_never_changes_model() {
        let t = Instant::now();
        let mut m = Manager::default();
        m.start();
        m.request(
            5,
            Request {
                id: 1,
                kind: "MODE".into(),
                mode: Some("invalid".into()),
            },
            t,
        )
        .unwrap();
        m.advance(5, t, None, false);
        let v = m.advance(5, t, None, false).unwrap();
        assert_eq!(v.status, Status::Rejected);
        assert_eq!(m.model_state().1, "Position");
    }
    #[test]
    fn manual_forward_uses_virtual_heading() {
        use crate::virtual_control::Axes;
        let mut m = Manager::default();
        m.start();
        m.armed = true;
        m.aircraft.airborne = true;
        m.aircraft.altitude = 1.0;
        m.aircraft.yaw_deg = 90.0;
        m.manual_step(
            Axes {
                forward: 1.0,
                ..Default::default()
            },
            Duration::from_millis(100),
        );
        assert!(m.aircraft.north.abs() < 1e-9);
        assert!((m.aircraft.east - 0.1).abs() < 1e-9);
    }
    #[test]
    fn flight_model_requires_arm_takeoff_and_neutralizes_on_hold_and_land() {
        use crate::virtual_control::Axes;
        let t = Instant::now();
        let mut m = Manager::default();
        m.start();
        let moving = Axes {
            forward: 1.0,
            right: -1.0,
            up: 1.0,
            yaw: 1.0,
        };
        m.manual_step(moving, Duration::from_millis(100));
        assert_eq!(m.aircraft().north, 0.0);
        m.request(1, req(1, "TAKEOFF"), t).unwrap();
        for _ in 0..2 {
            m.advance(1, t, None, false);
        }
        assert_eq!(m.view().unwrap().status, Status::Rejected);
        fn run(m: &mut Manager, id: u64, kind: &str, t: Instant) {
            m.request(1, req(id, kind), t).unwrap();
            for _ in 0..5 {
                let (armed, mode) = m.model_state();
                let mode = mode.to_owned();
                let airborne = m.aircraft().airborne;
                m.advance(1, t, Some((armed, &mode, airborne)), false);
            }
            assert_eq!(m.view().unwrap().status, Status::Completed);
        }
        run(&mut m, 2, "ARM", t);
        run(&mut m, 3, "TAKEOFF", t);
        assert_eq!(m.aircraft().altitude, 1.0);
        m.manual_step(Default::default(), Duration::from_millis(100));
        m.manual_step(moving, Duration::from_millis(100));
        let a = m.aircraft();
        assert!(a.north > 0.0 && a.east < 0.0 && a.altitude > 1.0 && a.yaw_deg > 0.0);
        run(&mut m, 4, "HOLD", t);
        m.manual_step(moving, Duration::from_millis(100));
        assert_eq!(m.aircraft().velocity, Default::default());
        m.request(1, req(5, "DISARM"), t).unwrap();
        for _ in 0..2 {
            m.advance(1, t, None, false);
        }
        assert_eq!(m.view().unwrap().status, Status::Rejected);
        run(&mut m, 6, "LAND", t);
        assert!(!m.aircraft().airborne);
        assert_eq!(m.aircraft().altitude, 0.0);
        assert_eq!(m.aircraft().velocity, Default::default());
        run(&mut m, 7, "DISARM", t);
        assert!(!m.model_state().0);
    }
    #[test]
    fn arm_disarm_and_mode_change_are_memory_only() {
        let t = Instant::now();
        let mut m = Manager::default();
        m.start();
        for (id, k, mode) in [
            (1, "ARM", None),
            (2, "MODE", Some("Hold".to_string())),
            (3, "DISARM", None),
        ] {
            m.request(
                9,
                Request {
                    id,
                    kind: k.into(),
                    mode,
                },
                t,
            )
            .unwrap();
            for _ in 0..5 {
                let (armed, mode) = m.model_state();
                let mode = mode.to_owned();
                m.advance(9, t, Some((armed, &mode, m.aircraft().airborne)), false);
            }
            assert_eq!(m.view().unwrap().status, Status::Completed);
        }
        let v = m.view().unwrap();
        assert!(!v.armed);
        assert_eq!(v.mode, "Hold");
    }
}
