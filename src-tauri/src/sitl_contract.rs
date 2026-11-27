//! Type-only, development-only SITL boundary. No implementation, IPC or network access.
//! flight_command::Manager is an internal-aircraft model and must not be used as PX4 state.
#![allow(dead_code)]
use crate::{flight_command, virtual_control::Axes};
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SessionId(pub(crate) u64);

pub(crate) struct Observation {
    pub(crate) session: SessionId,
    pub(crate) received: Instant,
    pub(crate) armed: Option<bool>,
    pub(crate) mode: Option<String>,
}

/// An ACK and a later state observation are distinct events. A stale or
/// pre-request observation cannot be used as evidence of completion.
pub(crate) fn observation_after_request<'a>(
    session: SessionId, requested: Instant, observation: &'a Observation,
) -> Option<&'a Observation> {
    (session.0 != 0 && observation.session == session && observation.received > requested)
        .then_some(observation)
}

/// Design boundary only. There is intentionally no implementor or runtime registration.
pub(crate) trait SitlOnlyTransport {
    type Error;
    fn request(&mut self, session: SessionId, request: &flight_command::Request) -> Result<(), Self::Error>;
    fn manual(&mut self, session: SessionId, axes: Axes) -> Result<(), Self::Error>;
    fn revoke(&mut self, session: SessionId);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    #[test]
    fn observation_must_follow_request_and_belong_to_same_nonzero_session() {
        let requested = Instant::now();
        let mut value = Observation { session: SessionId(1), received: requested, armed: Some(true), mode: None };
        assert!(observation_after_request(SessionId(1), requested, &value).is_none());
        value.received += Duration::from_millis(1);
        assert!(observation_after_request(SessionId(1), requested, &value).is_some());
        assert!(observation_after_request(SessionId(2), requested, &value).is_none());
        value.session = SessionId(0);
        assert!(observation_after_request(SessionId(0), requested, &value).is_none());
    }
}
