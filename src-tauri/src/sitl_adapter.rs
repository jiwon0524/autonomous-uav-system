//! Offline-only SITL command lifecycle prototype. No IPC, sockets, serializer or backend registration.
//! ACK association is supplied by a test caller and is NOT a MAVLink correlation guarantee.
#![allow(dead_code)]
use crate::flight_command::{Request, Status};
use crate::sitl_contract::{Observation, SessionId};
use std::time::{Duration, Instant};

const MAX_OBSERVATION_AGE: Duration = Duration::from_millis(500);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Desired { Armed(bool), ModeHold, Airborne, Landed }

pub(crate) struct SitlAdapter {
    session: SessionId,
    request_id: u64,
    started: Instant,
    deadline: Instant,
    acked: Option<Instant>,
    desired: Desired,
    status: Status,
}

impl SitlAdapter {
    /// No transport or control authority is created by this constructor.
    pub(crate) fn new(session: SessionId, request: &Request, now: Instant, timeout: Duration) -> Result<Self, &'static str> {
        if session.0 == 0 || request.id == 0 || timeout.is_zero() || timeout > Duration::from_secs(30) { return Err("invalid session, id or timeout"); }
        let desired = match (request.kind.as_str(), request.mode.as_deref()) {
            ("ARM", None) => Desired::Armed(true),
            ("DISARM", None) => Desired::Armed(false),
            ("TAKEOFF", None) => Desired::Airborne,
            ("LAND", None) => Desired::Landed,
            ("HOLD", None) | ("MODE", Some("Hold")) => Desired::ModeHold,
            _ => return Err("unsupported request"),
        };
        let deadline = now.checked_add(timeout).ok_or("invalid deadline")?;
        Ok(Self { session, request_id: request.id, started: now, deadline, acked: None, desired, status: Status::Pending })
    }
    pub(crate) fn status(&self) -> &Status { &self.status }
    pub(crate) fn tick(&mut self, now: Instant) {
        if matches!(self.status, Status::Pending | Status::Acknowledged) && (now < self.started || now >= self.deadline) { self.status = Status::Timeout; }
    }
    /// Correlation must be independently guaranteed by the future transport.
    pub(crate) fn ack(&mut self, session: SessionId, request_id: u64, accepted: bool, now: Instant) {
        self.tick(now);
        if self.status != Status::Pending || session != self.session || request_id != self.request_id || now <= self.started { return; }
        if accepted { self.acked = Some(now); self.status = Status::Acknowledged; } else { self.status = Status::Rejected; }
    }
    pub(crate) fn observe(&mut self, value: &Observation, airborne: Option<bool>, now: Instant) {
        self.tick(now);
        let Some(ack) = self.acked else { return };
        if self.status != Status::Acknowledged || value.session != self.session || value.received <= ack || now < value.received || now.duration_since(value.received) > MAX_OBSERVATION_AGE { return; }
        let matched = match self.desired {
            Desired::Armed(v) => value.armed == Some(v),
            Desired::ModeHold => value.mode.as_deref() == Some("Hold"),
            Desired::Airborne => airborne == Some(true),
            Desired::Landed => airborne == Some(false),
        };
        if matched { self.status = Status::Completed; }
    }
    pub(crate) fn revoke(&mut self) {
        if matches!(self.status, Status::Pending | Status::Acknowledged) { self.status = Status::Cancelled; }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn request(kind: &str) -> Request { Request { id: 7, kind: kind.into(), mode: None } }
    fn observed(t: Instant, session: u64) -> Observation { Observation { session: SessionId(session), received: t, armed: Some(true), mode: Some("Hold".into()) } }
    #[test]
    fn accepted_ack_is_not_completion_and_observation_must_be_fresh_and_same_session() {
        let t=Instant::now(); let mut a=SitlAdapter::new(SessionId(1), &request("ARM"), t, Duration::from_secs(5)).unwrap();
        a.ack(SessionId(1),7,true,t+Duration::from_millis(1));
        assert_eq!(*a.status(),Status::Acknowledged);
        a.observe(&observed(t,1),None,t+Duration::from_millis(2));
        a.observe(&observed(t+Duration::from_millis(2),2),None,t+Duration::from_millis(3));
        a.observe(&observed(t+Duration::from_millis(2),1),None,t+Duration::from_millis(600));
        assert_eq!(*a.status(),Status::Acknowledged);
        a.observe(&observed(t+Duration::from_millis(601),1),None,t+Duration::from_millis(602));
        assert_eq!(*a.status(),Status::Completed);
    }
    #[test]
    fn mismatched_ack_timeout_and_revocation_fail_closed() {
        let t=Instant::now(); let mut a=SitlAdapter::new(SessionId(2), &request("LAND"),t,Duration::from_secs(1)).unwrap();
        a.ack(SessionId(1),7,true,t+Duration::from_millis(1));
        a.ack(SessionId(2),8,true,t+Duration::from_millis(2));
        assert_eq!(*a.status(),Status::Pending);
        a.tick(t+Duration::from_secs(1)); a.ack(SessionId(2),7,true,t+Duration::from_secs(1));
        assert_eq!(*a.status(),Status::Timeout);
        let mut b=SitlAdapter::new(SessionId(3),&request("HOLD"),t,Duration::from_secs(1)).unwrap();
        b.revoke(); b.ack(SessionId(3),7,true,t+Duration::from_millis(1));
        assert_eq!(*b.status(),Status::Cancelled);
    }
}
