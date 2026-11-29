//! Memory-only command lifecycle experiment. No IPC, serializer or transport.
//! Identities are caller-supplied labels, not authenticated vehicle identities.
#![allow(dead_code)]
use crate::{
    flight_command::{Request, Status},
    sitl_adapter::SitlAdapter,
    sitl_contract::{Observation, SessionId},
};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Target {
    system: u8,
    component: u8,
}

#[derive(Default)]
struct MockCommands {
    session: Option<SessionId>,
    target: Option<Target>,
    highest_session: u64,
    highest_request: u64,
    active: Option<SitlAdapter>,
    granted: bool,
}

impl MockCommands {
    // Offline test labels only. A real SITL authority gate does not exist here.
    fn begin(&mut self, session: SessionId, target: Target) -> Result<(), &'static str> {
        if session.0 <= self.highest_session || target.system == 0 || target.component == 0 {
            return Err("invalid or stale session/target");
        }
        self.revoke();
        self.session = Some(session);
        self.target = Some(target);
        self.highest_session = session.0;
        self.highest_request = 0;
        self.active = None;
        self.granted = true;
        Ok(())
    }
    fn request(
        &mut self,
        session: SessionId,
        target: Target,
        request: &Request,
        now: Instant,
        timeout: Duration,
    ) -> Result<(), &'static str> {
        if !self.granted || self.session != Some(session) || self.target != Some(target) {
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
        self.highest_request = request.id;
        self.active = Some(command);
        Ok(())
    }
    fn ack(&mut self, session: SessionId, target: Target, id: u64, accepted: bool, now: Instant) {
        if self.granted && self.session == Some(session) && self.target == Some(target) {
            if let Some(command) = &mut self.active {
                command.ack(session, id, accepted, now);
            }
        }
    }
    fn observe(&mut self, target: Target, value: &Observation, now: Instant) {
        if self.granted && self.session == Some(value.session) && self.target == Some(target) {
            if let Some(command) = &mut self.active {
                command.observe(value, now);
            }
        }
    }
    fn tick(&mut self, now: Instant) {
        if let Some(c) = &mut self.active {
            c.tick(now);
        }
    }
    fn revoke(&mut self) {
        self.granted = false;
        if let Some(c) = &mut self.active {
            c.revoke();
        }
        self.session = None;
        self.target = None;
    }
    fn status(&self) -> Option<&Status> {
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
        m.ack(next, v, 1, true, t + Duration::from_secs(2));
        assert_eq!(m.status(), Some(&Status::OutcomeUnknown));
    }
}
