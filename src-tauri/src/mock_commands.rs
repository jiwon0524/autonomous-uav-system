//! Memory-only command lifecycle experiment. No IPC, serializer or transport.
//! Identities are caller-supplied labels, not authenticated vehicle identities.
#![allow(dead_code)]
use crate::{
    flight_command::{Request, Status},
    sitl_adapter::SitlAdapter,
    sitl_contract::{Observation, SessionId},
};
use std::collections::VecDeque;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const HISTORY_LIMIT: usize = 32;

#[derive(Clone, Debug, serde::Serialize)]
pub(crate) struct MockRecord {
    environment: &'static str,
    session: u64,
    system: u8,
    component: u8,
    request_id: u64,
    kind: String,
    status: Status,
    recorded_at_ms: u64,
    requested_at_ms: u64,
    reason: &'static str,
}

#[derive(serde::Deserialize)]
pub(crate) struct MockRequest {
    pub id: u64,
    pub kind: String,
    pub behavior: String,
}

struct ActiveMetadata {
    session: SessionId,
    target: Target,
    request_id: u64,
    kind: String,
    requested_at_ms: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Target {
    pub(crate) system: u8,
    pub(crate) component: u8,
}

#[derive(Default)]
pub(crate) struct MockCommands {
    session: Option<SessionId>,
    target: Option<Target>,
    highest_session: u64,
    highest_request: u64,
    active: Option<SitlAdapter>,
    active_metadata: Option<ActiveMetadata>,
    history: VecDeque<MockRecord>,
    behavior: Option<String>,
}

impl MockCommands {
    // Session binding only. Authority belongs to the caller holding the runtime lock.
    pub(crate) fn begin(&mut self, session: SessionId, target: Target) -> Result<(), &'static str> {
        if session.0 <= self.highest_session || target.system == 0 || target.component == 0 {
            return Err("invalid or stale session/target");
        }
        self.revoke();
        self.session = Some(session);
        self.target = Some(target);
        self.highest_session = session.0;
        self.highest_request = 0;
        self.archive_terminal();
        self.active = None;
        self.active_metadata = None;
        self.behavior = None;
        Ok(())
    }
    pub(crate) fn request(
        &mut self,
        session: SessionId,
        target: Target,
        request: &Request,
        now: Instant,
        timeout: Duration,
    ) -> Result<(), &'static str> {
        if self.session != Some(session) || self.target != Some(target) {
            return Err("no matching mock authority");
        }
        if request.id <= self.highest_request {
            return Err("duplicate or stale request");
        }
        if self
            .active
            .as_ref()
            .is_some_and(|a| matches!(a.status(), Status::Pending | Status::Acknowledged))
        {
            return Err("command pending");
        }
        let command = SitlAdapter::new(session, request, now, timeout)?;
        self.archive_terminal();
        self.highest_request = request.id;
        self.active = Some(command);
        self.active_metadata = Some(ActiveMetadata {
            session,
            target,
            request_id: request.id,
            kind: request.kind.clone(),
            requested_at_ms: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis()
                .min(u64::MAX as u128) as u64,
        });
        Ok(())
    }
    pub(crate) fn start_mock(
        &mut self,
        session: SessionId,
        target: Target,
        request: MockRequest,
        now: Instant,
    ) -> Result<(), &'static str> {
        if !matches!(
            request.behavior.as_str(),
            "accept" | "reject" | "timeout" | "unconfirmed"
        ) {
            return Err("invalid mock behavior");
        }
        let req = Request {
            id: request.id,
            kind: request.kind,
            mode: None,
        };
        self.request(session, target, &req, now, Duration::from_secs(3))?;
        self.behavior = Some(request.behavior);
        Ok(())
    }
    pub(crate) fn advance_mock(&mut self, now: Instant) {
        use crate::sitl_contract::ObservationValue;
        self.tick(now);
        let Some(meta) = self.active_metadata.as_ref() else {
            return;
        };
        let (session, target, id, kind) = (
            meta.session,
            meta.target,
            meta.request_id,
            meta.kind.clone(),
        );
        let behavior = self.behavior.clone().unwrap_or_default();
        match self.status() {
            Some(Status::Pending) if behavior == "accept" || behavior == "unconfirmed" => {
                self.ack(session, target, id, true, now)
            }
            Some(Status::Pending) if behavior == "reject" => {
                self.ack(session, target, id, false, now)
            }
            Some(Status::Acknowledged) if behavior == "accept" => {
                let value = match kind.as_str() {
                    "ARM" => ObservationValue::Armed(true),
                    "DISARM" => ObservationValue::Armed(false),
                    "TAKEOFF" => ObservationValue::Airborne(true),
                    "LAND" => ObservationValue::Airborne(false),
                    "HOLD" => ObservationValue::Mode("Hold".into()),
                    _ => return,
                };
                self.observe(
                    target,
                    &Observation {
                        session,
                        received: now,
                        value,
                    },
                    now,
                );
            }
            _ => {}
        }
        self.archive_terminal();
    }
    pub(crate) fn current(&self) -> Option<MockRecord> {
        let meta = self.active_metadata.as_ref()?;
        let command = self.active.as_ref()?;
        Some(MockRecord {
            environment: "MOCK_SITL_NO_TRANSPORT",
            session: meta.session.0,
            system: meta.target.system,
            component: meta.target.component,
            request_id: meta.request_id,
            kind: meta.kind.clone(),
            status: command.status().clone(),
            recorded_at_ms: 0,
            requested_at_ms: meta.requested_at_ms,
            reason: "모의 명령 · 실제 PX4 상태 아님",
        })
    }
    pub(crate) fn ack(
        &mut self,
        session: SessionId,
        target: Target,
        id: u64,
        accepted: bool,
        now: Instant,
    ) {
        if self.session == Some(session) && self.target == Some(target) {
            if let Some(command) = &mut self.active {
                command.ack(session, id, accepted, now);
            }
        }
    }
    pub(crate) fn observe(&mut self, target: Target, value: &Observation, now: Instant) {
        if self.session == Some(value.session) && self.target == Some(target) {
            if let Some(command) = &mut self.active {
                command.observe(value, now);
            }
        }
    }
    pub(crate) fn tick(&mut self, now: Instant) {
        if let Some(c) = &mut self.active {
            c.tick(now);
        }
        self.archive_terminal();
    }
    pub(crate) fn revoke(&mut self) {
        if let Some(c) = &mut self.active {
            c.revoke();
        }
        self.archive_terminal();
        self.session = None;
        self.target = None;
    }
    fn archive_terminal(&mut self) {
        let Some(command) = self.active.as_ref() else {
            return;
        };
        let Some(meta) = self.active_metadata.as_ref() else {
            return;
        };
        let status = command.status();
        if matches!(status, Status::Pending | Status::Acknowledged) {
            return;
        }
        if self
            .history
            .iter()
            .any(|r| r.session == meta.session.0 && r.request_id == meta.request_id)
        {
            return;
        }
        let reason = match status {
            Status::OutcomeUnknown => command
                .uncertain_reason()
                .unwrap_or("승인 후 결과 확인 불가"),
            Status::Cancelled => "승인 전 세션 종료",
            Status::Timeout => "승인 전 시간 초과",
            Status::Rejected => "모의 거부",
            Status::Completed => "모의 상태 확인 완료",
            _ => "모의 명령 종료",
        };
        if self.history.len() == HISTORY_LIMIT {
            self.history.pop_front();
        }
        self.history.push_back(MockRecord {
            environment: "MOCK_SITL_NO_TRANSPORT",
            session: meta.session.0,
            system: meta.target.system,
            component: meta.target.component,
            request_id: meta.request_id,
            kind: meta.kind.clone(),
            status: status.clone(),
            recorded_at_ms: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis()
                .min(u64::MAX as u128) as u64,
            requested_at_ms: meta.requested_at_ms,
            reason,
        });
    }
    pub(crate) fn history(&self) -> Vec<MockRecord> {
        self.history.iter().cloned().collect()
    }
    pub(crate) fn status(&self) -> Option<&Status> {
        self.active.as_ref().map(SitlAdapter::status)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sitl_contract::ObservationValue;
    fn req(id: u64) -> Request {
        Request {
            id,
            kind: "ARM".into(),
            mode: None,
        }
    }
    fn target() -> Target {
        Target {
            system: 1,
            component: 1,
        }
    }
    #[test]
    fn revoked_session_and_mismatched_targets_cannot_request_again() {
        let mut m = MockCommands::default();
        let now = Instant::now();
        let original = target();
        let other = Target {
            system: 2,
            component: 1,
        };
        assert!(m.begin(SessionId(0), original).is_err());
        m.begin(SessionId(1), original).unwrap();
        assert!(m
            .request(SessionId(2), original, &req(1), now, Duration::from_secs(1))
            .is_err());
        assert!(m
            .request(SessionId(1), other, &req(1), now, Duration::from_secs(1))
            .is_err());
        m.revoke();
        assert!(m
            .request(SessionId(1), original, &req(1), now, Duration::from_secs(1))
            .is_err());
        assert!(m.begin(SessionId(1), original).is_err());
        m.begin(SessionId(2), other).unwrap();
        assert!(m
            .request(SessionId(1), original, &req(1), now, Duration::from_secs(1))
            .is_err());
        assert!(m
            .request(SessionId(2), original, &req(1), now, Duration::from_secs(1))
            .is_err());
        assert!(m
            .request(SessionId(2), other, &req(1), now, Duration::from_secs(1))
            .is_ok());
    }
    #[test]
    fn mock_ack_requires_target_and_fresh_observed_state_to_complete() {
        let t = Instant::now();
        let mut m = MockCommands::default();
        let s = SessionId(1);
        let v = target();
        m.begin(s, v).unwrap();
        m.request(s, v, &req(1), t, Duration::from_secs(2)).unwrap();
        assert!(m.request(s, v, &req(2), t, Duration::from_secs(2)).is_err());
        m.ack(
            s,
            Target {
                system: 2,
                component: 1,
            },
            1,
            true,
            t + Duration::from_millis(1),
        );
        assert_eq!(m.status(), Some(&Status::Pending));
        m.ack(s, v, 1, true, t + Duration::from_millis(2));
        assert_eq!(m.status(), Some(&Status::Acknowledged));
        m.ack(s, v, 1, false, t + Duration::from_millis(3));
        assert_eq!(m.status(), Some(&Status::Acknowledged));
        let obs = Observation {
            session: s,
            received: t + Duration::from_millis(3),
            value: ObservationValue::Armed(true),
        };
        m.observe(
            Target {
                system: 2,
                component: 1,
            },
            &obs,
            t + Duration::from_millis(4),
        );
        assert_eq!(m.status(), Some(&Status::Acknowledged));
        m.observe(v, &obs, t + Duration::from_millis(4));
        assert_eq!(m.status(), Some(&Status::Completed));
        assert!(m
            .request(
                s,
                v,
                &req(1),
                t + Duration::from_millis(5),
                Duration::from_secs(2)
            )
            .is_err());
    }
    #[test]
    fn rejection_timeout_and_lost_session_are_terminal() {
        let t = Instant::now();
        let mut m = MockCommands::default();
        let v = target();
        let s = SessionId(1);
        m.begin(s, v).unwrap();
        m.request(s, v, &req(1), t, Duration::from_secs(1)).unwrap();
        m.ack(s, v, 1, false, t + Duration::from_millis(1));
        assert_eq!(m.status(), Some(&Status::Rejected));
        m.request(s, v, &req(2), t, Duration::from_secs(1)).unwrap();
        m.tick(t + Duration::from_secs(1));
        m.ack(s, v, 2, true, t + Duration::from_secs(1));
        assert_eq!(m.status(), Some(&Status::Timeout));
        m.request(s, v, &req(3), t, Duration::from_secs(1)).unwrap();
        m.revoke();
        m.ack(s, v, 3, true, t + Duration::from_millis(1));
        assert_eq!(m.status(), Some(&Status::Cancelled));
        assert!(m.begin(s, v).is_err());
        let next = SessionId(2);
        m.begin(next, v).unwrap();
        assert!(m.request(s, v, &req(4), t, Duration::from_secs(1)).is_err());
        m.request(next, v, &req(1), t, Duration::from_secs(1))
            .unwrap();
        m.ack(s, v, 1, true, t + Duration::from_millis(1));
        assert_eq!(m.status(), Some(&Status::Pending));
    }
    #[test]
    fn acknowledged_command_remains_unknown_after_revocation_or_timeout_and_late_events() {
        let t = Instant::now();
        let v = target();
        let session = SessionId(1);
        let mut m = MockCommands::default();
        m.begin(session, v).unwrap();
        m.request(session, v, &req(1), t, Duration::from_secs(1))
            .unwrap();
        m.ack(session, v, 1, true, t + Duration::from_millis(1));
        m.revoke();
        assert_eq!(m.status(), Some(&Status::OutcomeUnknown));
        assert_eq!(
            m.history().last().unwrap().reason,
            "승인 후 권한 또는 세션 종료"
        );
        m.ack(session, v, 1, false, t + Duration::from_millis(2));
        let observation = Observation {
            session,
            received: t + Duration::from_millis(3),
            value: ObservationValue::Armed(true),
        };
        m.observe(v, &observation, t + Duration::from_millis(4));
        assert_eq!(m.status(), Some(&Status::OutcomeUnknown));

        let next = SessionId(2);
        m.begin(next, v).unwrap();
        m.request(next, v, &req(1), t, Duration::from_secs(1))
            .unwrap();
        m.ack(next, v, 1, true, t + Duration::from_millis(1));
        m.tick(t + Duration::from_secs(1));
        assert_eq!(m.status(), Some(&Status::OutcomeUnknown));
        assert_eq!(
            m.history().last().unwrap().reason,
            "승인 후 상태 관찰 시간 초과"
        );
        m.ack(next, v, 1, true, t + Duration::from_secs(2));
        assert_eq!(m.status(), Some(&Status::OutcomeUnknown));
    }
    #[test]
    fn uncertain_history_survives_session_change_and_is_bounded() {
        let t = Instant::now();
        let v = target();
        let mut m = MockCommands::default();
        for session in 1..=35 {
            let s = SessionId(session);
            m.begin(s, v).unwrap();
            m.request(s, v, &req(1), t, Duration::from_secs(1)).unwrap();
            m.ack(s, v, 1, true, t + Duration::from_millis(1));
            m.revoke();
        }
        let history = m.history();
        assert_eq!(history.len(), HISTORY_LIMIT);
        assert_eq!(history.first().unwrap().session, 4);
        assert_eq!(history.last().unwrap().session, 35);
        assert_eq!(history.last().unwrap().status, Status::OutcomeUnknown);
        assert_eq!(
            (
                history.last().unwrap().system,
                history.last().unwrap().component
            ),
            (1, 1)
        );
        m.begin(SessionId(36), v).unwrap();
        m.ack(SessionId(35), v, 1, false, t + Duration::from_millis(2));
        assert_eq!(m.history().last().unwrap().status, Status::OutcomeUnknown);
    }
}
