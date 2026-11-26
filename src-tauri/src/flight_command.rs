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
}
#[derive(Default)]
pub struct Manager {
    current: Option<View>,
    deadline: Option<Instant>,
    last_id: u64,
    armed: bool,
    mode: String,
    applied: bool,
}
impl Manager {
    pub fn start(&mut self) {
        *self = Self {
            mode: "Position".into(),
            ..Self::default()
        };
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
        };
        self.deadline = Some(now + Duration::from_secs(5));
        self.current = Some(v.clone());
        Ok(v)
    }
    pub fn advance(&mut self, session: u64, now: Instant) -> Option<View> {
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
        match c.status {
            Status::Requested => c.status = Status::Validating,
            Status::Validating => {
                if !matches!(c.kind.as_str(), "ARM" | "DISARM" | "MODE") {
                    c.status = Status::Rejected;
                    c.reason = Some("not implemented".into());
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
                    _ => {
                        c.status = Status::Failed;
                        c.reason = Some("adapter unavailable".into());
                        return Some(c.clone());
                    }
                }
                self.applied = true;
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
            m.advance(3, now);
        }
        let ack = m.view().unwrap();
        assert_eq!(ack.status, Status::Acknowledged);
        assert!(!ack.armed);
        assert!(m.advance(4, now).is_none());
        assert!(m.advance(3, now).is_none());
        let end = m.advance(3, now).unwrap();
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
        m.advance(1, now);
        assert_eq!(m.cancel().unwrap().status, Status::Cancelled);
        assert!(m.advance(1, now).is_none());
        m.request(1, req(2, "LAND"), now).unwrap();
        m.advance(1, now);
        assert_eq!(m.advance(1, now).unwrap().status, Status::Rejected);
        m.request(1, req(3, "ARM"), now).unwrap();
        assert_eq!(
            m.advance(1, now + Duration::from_secs(5)).unwrap().status,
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
            m.advance(11, t);
        }
        assert_eq!(m.view().unwrap().status, Status::Acknowledged);
        assert_eq!(m.cancel().unwrap().status, Status::Cancelled);
        assert!(m.advance(11, t).is_none());
        assert!(!m.model_state().0);
        m.start();
        m.request(12, req(1, "DISARM"), t).unwrap();
        assert!(m.advance(11, t).is_none());
        assert_eq!(m.view().unwrap().status, Status::Requested);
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
        m.advance(5, t);
        let v = m.advance(5, t).unwrap();
        assert_eq!(v.status, Status::Rejected);
        assert_eq!(m.model_state().1, "Position");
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
                m.advance(9, t);
            }
            assert_eq!(m.view().unwrap().status, Status::Completed);
        }
        let v = m.view().unwrap();
        assert!(!v.armed);
        assert_eq!(v.mode, "Hold");
    }
}
