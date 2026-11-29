//! Offline-only SITL command lifecycle prototype. No IPC, sockets, serializer or backend registration.
//! ACK association is supplied by a test caller and is NOT a MAVLink correlation guarantee.
#![allow(dead_code)]
use crate::flight_command::{Request, Status};
use crate::sitl_contract::{Observation, ObservationValue, SessionId};
use std::time::{Duration, Instant};

const MAX_OBSERVATION_AGE: Duration = Duration::from_millis(500);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Desired {
    Armed(bool),
    ModeHold,
    Airborne,
    Landed,
}

pub(crate) struct SitlAdapter {
    session: SessionId,
    request_id: u64,
    started: Instant,
    deadline: Instant,
    acked: Option<Instant>,
    last_observation: Option<Instant>,
    desired: Desired,
    status: Status,
    uncertain_reason: Option<&'static str>,
}

impl SitlAdapter {
    /// No transport or control authority is created by this constructor.
    pub(crate) fn new(
        session: SessionId,
        request: &Request,
        now: Instant,
        timeout: Duration,
    ) -> Result<Self, &'static str> {
        if session.0 == 0
            || request.id == 0
            || timeout.is_zero()
            || timeout > Duration::from_secs(30)
        {
            return Err("invalid session, id or timeout");
        }
        let desired = match (request.kind.as_str(), request.mode.as_deref()) {
            ("ARM", None) => Desired::Armed(true),
            ("DISARM", None) => Desired::Armed(false),
            ("TAKEOFF", None) => Desired::Airborne,
            ("LAND", None) => Desired::Landed,
            ("HOLD", None) | ("MODE", Some("Hold")) => Desired::ModeHold,
            _ => return Err("unsupported request"),
        };
        let deadline = now.checked_add(timeout).ok_or("invalid deadline")?;
        Ok(Self {
            session,
            request_id: request.id,
            started: now,
            deadline,
            acked: None,
            last_observation: None,
            desired,
            status: Status::Pending,
            uncertain_reason: None,
        })
    }
    pub(crate) fn status(&self) -> &Status {
        &self.status
    }
    pub(crate) fn uncertain_reason(&self) -> Option<&'static str> {
        self.uncertain_reason
    }
    pub(crate) fn tick(&mut self, now: Instant) {
        if matches!(self.status, Status::Pending | Status::Acknowledged)
            && (now < self.started || now >= self.deadline)
        {
            self.status = if self.status == Status::Acknowledged {
                self.uncertain_reason = Some("승인 후 상태 관찰 시간 초과");
                Status::OutcomeUnknown
            } else {
                Status::Timeout
            };
        }
    }
    /// Correlation must be independently guaranteed by the future transport.
    pub(crate) fn ack(
        &mut self,
        session: SessionId,
        request_id: u64,
        accepted: bool,
        now: Instant,
    ) {
        self.tick(now);
        if self.status != Status::Pending
            || session != self.session
            || request_id != self.request_id
            || now <= self.started
        {
            return;
        }
        if accepted {
            self.acked = Some(now);
            self.status = Status::Acknowledged;
        } else {
            self.status = Status::Rejected;
        }
    }
    pub(crate) fn observe(&mut self, value: &Observation, now: Instant) {
        self.tick(now);
        let Some(ack) = self.acked else { return };
        if self.status != Status::Acknowledged
            || value.session != self.session
            || value.received <= ack
            || now < value.received
            || now.duration_since(value.received) > MAX_OBSERVATION_AGE
        {
            return;
        }
        let matched = match (&self.desired, &value.value) {
            (Desired::Armed(expected), ObservationValue::Armed(actual)) => expected == actual,
            (Desired::ModeHold, ObservationValue::Mode(mode)) => mode == "Hold",
            (Desired::Airborne, ObservationValue::Airborne(airborne)) => *airborne,
            (Desired::Landed, ObservationValue::Airborne(airborne)) => !*airborne,
            _ => return,
        };
        // Receive timestamps order processing of observations already accepted
        // by a caller. They do not authenticate senders or detect wire replay.
        if self
            .last_observation
            .is_some_and(|last| value.received <= last)
        {
            return;
        }
        self.last_observation = Some(value.received);
        if matched {
            self.status = Status::Completed;
        }
    }
    pub(crate) fn revoke(&mut self) {
        if matches!(self.status, Status::Pending | Status::Acknowledged) {
            self.status = if self.status == Status::Acknowledged {
                self.uncertain_reason = Some("승인 후 권한 또는 세션 종료");
                Status::OutcomeUnknown
            } else {
                Status::Cancelled
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn request(kind: &str) -> Request {
        Request {
            id: 7,
            kind: kind.into(),
            mode: None,
        }
    }
    fn observed(t: Instant, session: u64) -> Observation {
        Observation {
            session: SessionId(session),
            received: t,
            value: ObservationValue::Armed(true),
        }
    }
    #[test]
    fn accepted_ack_is_not_completion_and_observation_must_be_fresh_and_same_session() {
        let t = Instant::now();
        let mut a =
            SitlAdapter::new(SessionId(1), &request("ARM"), t, Duration::from_secs(5)).unwrap();
        a.ack(SessionId(1), 7, true, t + Duration::from_millis(1));
        assert_eq!(*a.status(), Status::Acknowledged);
        a.observe(&observed(t, 1), t + Duration::from_millis(2));
        a.observe(
            &observed(t + Duration::from_millis(2), 2),
            t + Duration::from_millis(3),
        );
        a.observe(
            &observed(t + Duration::from_millis(2), 1),
            t + Duration::from_millis(600),
        );
        assert_eq!(*a.status(), Status::Acknowledged);
        a.observe(
            &observed(t + Duration::from_millis(601), 1),
            t + Duration::from_millis(602),
        );
        assert_eq!(*a.status(), Status::Completed);
    }
    #[test]
    fn mismatched_ack_timeout_and_revocation_fail_closed() {
        let t = Instant::now();
        let mut a =
            SitlAdapter::new(SessionId(2), &request("LAND"), t, Duration::from_secs(1)).unwrap();
        a.ack(SessionId(1), 7, true, t + Duration::from_millis(1));
        a.ack(SessionId(2), 8, true, t + Duration::from_millis(2));
        assert_eq!(*a.status(), Status::Pending);
        a.tick(t + Duration::from_secs(1));
        a.ack(SessionId(2), 7, true, t + Duration::from_secs(1));
        assert_eq!(*a.status(), Status::Timeout);
        let mut b =
            SitlAdapter::new(SessionId(3), &request("HOLD"), t, Duration::from_secs(1)).unwrap();
        b.revoke();
        b.ack(SessionId(3), 7, true, t + Duration::from_millis(1));
        assert_eq!(*b.status(), Status::Cancelled);
    }
    #[test]
    fn flight_state_requires_its_own_fresh_post_ack_observation() {
        let t = Instant::now();
        let mut a =
            SitlAdapter::new(SessionId(1), &request("TAKEOFF"), t, Duration::from_secs(3)).unwrap();
        a.ack(SessionId(1), 7, true, t + Duration::from_millis(10));
        let event = |session, ms, value| Observation {
            session: SessionId(session),
            received: t + Duration::from_millis(ms),
            value,
        };
        a.observe(
            &event(1, 11, ObservationValue::Armed(true)),
            t + Duration::from_millis(12),
        );
        a.observe(
            &event(1, 11, ObservationValue::Mode("Hold".into())),
            t + Duration::from_millis(12),
        );
        a.observe(
            &event(2, 11, ObservationValue::Airborne(true)),
            t + Duration::from_millis(12),
        );
        a.observe(
            &event(1, 9, ObservationValue::Airborne(true)),
            t + Duration::from_millis(12),
        );
        a.observe(
            &event(1, 11, ObservationValue::Airborne(true)),
            t + Duration::from_millis(512),
        );
        a.observe(
            &event(1, 20, ObservationValue::Airborne(true)),
            t + Duration::from_millis(19),
        );
        a.observe(
            &event(1, 20, ObservationValue::Airborne(false)),
            t + Duration::from_millis(21),
        );
        assert_eq!(*a.status(), Status::Acknowledged);
        a.observe(
            &event(1, 21, ObservationValue::Airborne(true)),
            t + Duration::from_millis(22),
        );
        assert_eq!(*a.status(), Status::Completed);
    }

    #[test]
    fn out_of_order_or_duplicate_observation_cannot_override_newer_state() {
        let t = Instant::now();
        let mut a =
            SitlAdapter::new(SessionId(1), &request("TAKEOFF"), t, Duration::from_secs(2)).unwrap();
        a.ack(SessionId(1), 7, true, t + Duration::from_millis(1));
        let event = |session, ms, value| Observation {
            session: SessionId(session),
            received: t + Duration::from_millis(ms),
            value: ObservationValue::Airborne(value),
        };
        a.observe(&event(1, 20, false), t + Duration::from_millis(21));
        a.observe(&event(1, 19, true), t + Duration::from_millis(22));
        a.observe(&event(1, 20, true), t + Duration::from_millis(23));
        a.observe(&event(2, 100, false), t + Duration::from_millis(101));
        assert_eq!(*a.status(), Status::Acknowledged);
        a.observe(&event(1, 30, true), t + Duration::from_millis(102));
        assert_eq!(*a.status(), Status::Completed);
    }

    #[test]
    fn synthetic_mavlink_state_completes_only_after_ack_for_same_session() {
        use crate::sitl_contract::landed_observation;
        use mavlink::dialects::common::{MavLandedState, MavMessage, EXTENDED_SYS_STATE_DATA};
        let t = Instant::now();
        let msg = MavMessage::EXTENDED_SYS_STATE(EXTENDED_SYS_STATE_DATA {
            landed_state: MavLandedState::MAV_LANDED_STATE_IN_AIR,
            ..EXTENDED_SYS_STATE_DATA::DEFAULT
        });
        let mut a =
            SitlAdapter::new(SessionId(3), &request("TAKEOFF"), t, Duration::from_secs(1)).unwrap();
        let before = landed_observation(SessionId(3), t + Duration::from_millis(2), &msg).unwrap();
        a.observe(&before, t + Duration::from_millis(3));
        assert_eq!(*a.status(), Status::Pending);
        a.ack(SessionId(3), 7, true, t + Duration::from_millis(4));
        a.observe(&before, t + Duration::from_millis(5));
        assert_eq!(*a.status(), Status::Acknowledged);
        let later = landed_observation(SessionId(3), t + Duration::from_millis(6), &msg).unwrap();
        a.observe(&later, t + Duration::from_millis(7));
        assert_eq!(*a.status(), Status::Completed);
    }

    #[test]
    fn deadline_and_revocation_remain_terminal_for_late_flight_state() {
        let t = Instant::now();
        let mut a =
            SitlAdapter::new(SessionId(4), &request("LAND"), t, Duration::from_secs(1)).unwrap();
        a.ack(SessionId(4), 7, true, t + Duration::from_millis(1));
        let event = Observation {
            session: SessionId(4),
            received: t + Duration::from_secs(1),
            value: ObservationValue::Airborne(false),
        };
        a.observe(&event, t + Duration::from_secs(1));
        assert_eq!(*a.status(), Status::OutcomeUnknown);
        let mut b =
            SitlAdapter::new(SessionId(4), &request("LAND"), t, Duration::from_secs(1)).unwrap();
        b.ack(SessionId(4), 7, true, t + Duration::from_millis(1));
        b.revoke();
        b.observe(&event, t + Duration::from_secs(1));
        assert_eq!(*b.status(), Status::OutcomeUnknown);
    }
}
