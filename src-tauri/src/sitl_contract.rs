//! Type-only, development-only SITL boundary. No implementation, IPC or network access.
//! flight_command::Manager is an internal-aircraft model and must not be used as PX4 state.
#![allow(dead_code)]
use crate::{flight_command, virtual_control::Axes};
use mavlink::dialects::common::{MavLandedState, MavMessage};
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SessionId(pub(crate) u64);

pub(crate) struct Observation {
    pub(crate) session: SessionId,
    pub(crate) received: Instant,
    pub(crate) value: ObservationValue,
}

/// Each value carries its own session and receive time through Observation.
/// Do not merge fields from separate MAVLink messages into one timestamp.
pub(crate) enum ObservationValue {
    Armed(bool),
    Mode(String),
    Airborne(bool),
}

/// Offline conversion only: the caller must separately establish message
/// origin, session and receive time. Transitional and unknown states are not
/// evidence of either a completed takeoff or landing.
pub(crate) fn landed_observation(
    session: SessionId,
    received: Instant,
    message: &MavMessage,
) -> Option<Observation> {
    if session.0 == 0 {
        return None;
    }
    let MavMessage::EXTENDED_SYS_STATE(state) = message else {
        return None;
    };
    let airborne = match state.landed_state {
        MavLandedState::MAV_LANDED_STATE_ON_GROUND => false,
        MavLandedState::MAV_LANDED_STATE_IN_AIR => true,
        _ => return None,
    };
    Some(Observation {
        session,
        received,
        value: ObservationValue::Airborne(airborne),
    })
}

/// An ACK and a later state observation are distinct events. A stale or
/// pre-request observation cannot be used as evidence of completion.
pub(crate) fn observation_after_request<'a>(
    session: SessionId,
    requested: Instant,
    observation: &'a Observation,
) -> Option<&'a Observation> {
    (session.0 != 0 && observation.session == session && observation.received > requested)
        .then_some(observation)
}

/// Design boundary only. There is intentionally no implementor or runtime registration.
pub(crate) trait SitlOnlyTransport {
    type Error;
    fn request(
        &mut self,
        session: SessionId,
        request: &flight_command::Request,
    ) -> Result<(), Self::Error>;
    fn manual(&mut self, session: SessionId, axes: Axes) -> Result<(), Self::Error>;
    fn revoke(&mut self, session: SessionId);
}

#[cfg(test)]
mod tests {
    use super::*;
    use mavlink::dialects::common::EXTENDED_SYS_STATE_DATA;
    use std::time::Duration;
    #[test]
    fn observation_must_follow_request_and_belong_to_same_nonzero_session() {
        let requested = Instant::now();
        let mut value = Observation {
            session: SessionId(1),
            received: requested,
            value: ObservationValue::Armed(true),
        };
        assert!(observation_after_request(SessionId(1), requested, &value).is_none());
        value.received += Duration::from_millis(1);
        assert!(observation_after_request(SessionId(1), requested, &value).is_some());
        assert!(observation_after_request(SessionId(2), requested, &value).is_none());
        value.session = SessionId(0);
        assert!(observation_after_request(SessionId(0), requested, &value).is_none());
    }

    #[test]
    fn synthetic_landed_messages_require_definite_state_and_nonzero_session() {
        let t = Instant::now();
        let message = |landed_state| {
            MavMessage::EXTENDED_SYS_STATE(EXTENDED_SYS_STATE_DATA {
                landed_state,
                ..EXTENDED_SYS_STATE_DATA::DEFAULT
            })
        };
        for (state, expected) in [
            (MavLandedState::MAV_LANDED_STATE_IN_AIR, true),
            (MavLandedState::MAV_LANDED_STATE_ON_GROUND, false),
        ] {
            let event = landed_observation(SessionId(1), t, &message(state)).unwrap();
            assert_eq!(event.session, SessionId(1));
            assert_eq!(event.received, t);
            assert!(matches!(event.value,ObservationValue::Airborne(v) if v==expected));
        }
        for state in [
            MavLandedState::MAV_LANDED_STATE_UNDEFINED,
            MavLandedState::MAV_LANDED_STATE_TAKEOFF,
            MavLandedState::MAV_LANDED_STATE_LANDING,
        ] {
            assert!(landed_observation(SessionId(1), t, &message(state)).is_none());
        }
        assert!(landed_observation(
            SessionId(0),
            t,
            &message(MavLandedState::MAV_LANDED_STATE_IN_AIR)
        )
        .is_none());
    }
}
