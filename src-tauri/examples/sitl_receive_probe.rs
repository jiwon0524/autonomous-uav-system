//! Receive-only loopback probe for a separately verified SITL service.
//! Sender IDs and loopback do not authenticate the sender or prove isolation.
use mavlink::{
    dialects::common::{MavAutopilot, MavMessage},
    MAVLinkMessageRaw, MavlinkReader, Message,
};
use std::{
    io::Cursor,
    net::UdpSocket,
    time::{Duration, Instant},
};

#[derive(Default)]
struct Probe {
    identity: Option<(u32, u8)>,
    heartbeat: usize,
    telemetry: usize,
    last_heartbeat: Option<Instant>,
    last_telemetry: Option<Instant>,
}

impl Probe {
    fn accept(&mut self, raw: &MAVLinkMessageRaw) {
        if let MAVLinkMessageRaw::V2(frame) = raw {
            if frame.incompatibility_flags() != 0 {
                return;
            }
        }
        let identity = (raw.system_id(), raw.component_id());
        if identity.0 == 0 || identity.1 == 0 {
            return;
        }
        let Ok(message) = MavMessage::parse(raw.version(), raw.message_id(), raw.payload()) else {
            return;
        };
        if let MavMessage::HEARTBEAT(h) = message {
            let payload = raw.payload();
            if h.autopilot != MavAutopilot::MAV_AUTOPILOT_PX4
                || payload.len() != 9
                || payload[8] != 3
                || !matches!(payload[4], 1..=4 | 10..=15 | 19..=24 | 29 | 35 | 43 | 47)
                || self.identity.is_some_and(|id| id != identity)
            {
                return;
            }
            self.identity = Some(identity);
            self.heartbeat += 1;
            self.last_heartbeat = Some(Instant::now());
        } else if self.identity == Some(identity) {
            let valid = match message {
                MavMessage::ATTITUDE(m) => {
                    m.roll.is_finite() && m.pitch.is_finite() && m.yaw.is_finite()
                }
                MavMessage::GLOBAL_POSITION_INT(m) => {
                    m.lat.abs_diff(0) <= 900_000_000 && m.lon.abs_diff(0) <= 1_800_000_000
                }
                MavMessage::SYS_STATUS(m) => {
                    m.voltage_battery != u16::MAX || (0..=100).contains(&m.battery_remaining)
                }
                _ => false,
            };
            if valid {
                self.telemetry += 1;
                self.last_telemetry = Some(Instant::now());
            }
        }
    }

    fn datagram(&mut self, bytes: &[u8]) {
        let mut reader = MavlinkReader::new(Cursor::new(bytes));
        while let Ok(frame) = reader.read_any_raw_message::<MavMessage>() {
            self.accept(&frame);
        }
    }

    fn ready(&self, now: Instant) -> bool {
        [self.last_heartbeat, self.last_telemetry]
            .into_iter()
            .all(|value| {
                value
                    .and_then(|at| now.checked_duration_since(at))
                    .is_some_and(|age| age <= Duration::from_secs(5))
            })
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // No configurable destination, connect(), send(), or command serialization.
    let socket = UdpSocket::bind("127.0.0.1:14540")?;
    socket.set_read_timeout(Some(Duration::from_millis(250)))?;
    let deadline = Instant::now() + Duration::from_secs(120);
    let mut probe = Probe::default();
    let mut buffer = [0u8; 65535];
    while Instant::now() < deadline {
        match socket.recv_from(&mut buffer) {
            Ok((length, peer)) if peer.ip().is_loopback() => probe.datagram(&buffer[..length]),
            Ok(_) => {}
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock
                        | std::io::ErrorKind::TimedOut
                        | std::io::ErrorKind::Interrupted
                ) => {}
            Err(e) => return Err(e.into()),
        }
        if probe.ready(Instant::now()) {
            println!("PASS: PX4 heartbeat and basic telemetry received; identity={:?}, heartbeats={}, telemetry={}; sender is unverified", probe.identity, probe.heartbeat, probe.telemetry);
            return Ok(());
        }
    }
    Err(format!(
        "receive timeout: heartbeats={}, telemetry={}",
        probe.heartbeat, probe.telemetry
    )
    .into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use mavlink::{dialects::common::*, write_v1_msg, MavHeader};
    fn frame(message: MavMessage, system: u8, component: u8) -> Vec<u8> {
        let mut bytes = Vec::new();
        write_v1_msg(
            &mut bytes,
            MavHeader {
                system_id: system.into(),
                component_id: component,
                sequence: 1,
            },
            &message,
        )
        .unwrap();
        bytes
    }
    fn heartbeat() -> MavMessage {
        MavMessage::HEARTBEAT(HEARTBEAT_DATA {
            mavtype: MavType::MAV_TYPE_QUADROTOR,
            autopilot: MavAutopilot::MAV_AUTOPILOT_PX4,
            ..HEARTBEAT_DATA::DEFAULT
        })
    }
    #[test]
    fn only_valid_frames_from_selected_identity_count() {
        let mut p = Probe::default();
        let telemetry = MavMessage::ATTITUDE(ATTITUDE_DATA {
            roll: 0.5,
            ..ATTITUDE_DATA::DEFAULT
        });
        p.datagram(&frame(telemetry.clone(), 1, 1));
        assert_eq!(p.telemetry, 0);
        let mut corrupt = frame(heartbeat(), 1, 1);
        let end = corrupt.len();
        corrupt[end - 1] ^= 1;
        p.datagram(&corrupt);
        assert_eq!(p.heartbeat, 0);
        p.datagram(&frame(heartbeat(), 1, 1));
        assert_eq!(p.heartbeat, 1);
        p.datagram(&frame(telemetry.clone(), 2, 1));
        p.datagram(&frame(telemetry, 1, 2));
        assert_eq!(p.telemetry, 0);
        p.datagram(&frame(
            MavMessage::ATTITUDE(ATTITUDE_DATA {
                roll: f32::NAN,
                ..ATTITUDE_DATA::DEFAULT
            }),
            1,
            1,
        ));
        assert_eq!(p.telemetry, 0);
        p.datagram(&frame(MavMessage::ATTITUDE(ATTITUDE_DATA::DEFAULT), 1, 1));
        assert_eq!(p.telemetry, 1);
        assert!(p.ready(Instant::now()));
        assert!(!p.ready(Instant::now() + Duration::from_secs(6)));
    }
}
