//! Wire format of the WebSocket protocol `oosst.v1` (docs/17 §3).
//!
//! Implements the framing of FR-NET-002 (docs/17 §3.1, §3.5.1: the binary
//! `aim` batch) and the reserved channel codes and `sensor.announce` schema
//! of FR-EXT-005 (docs/17 §3.5, docs/18). Pure functions only; the stream
//! hub (`crate::hub`) and the socket handler (`crate::ws`) use them.

use crate::access::Role;
use oosst_core::{stream::StreamKind, vision::flags};
use serde_json::Value;

/// Protocol name sent in `hello` and `welcome` (docs/17 §3.2).
pub const PROTOCOL: &str = "oosst.v1";

/// Binary channel code of the `aim` channel (docs/17 §3.5).
pub const CODE_AIM: u8 = 0x01;
/// Binary channel code of `audio.level` (reserved; not produced yet).
pub const CODE_AUDIO_LEVEL: u8 = 0x02;
/// Binary channel code of `preview` (reserved; not produced yet).
pub const CODE_PREVIEW: u8 = 0x03;
/// First channel code reserved for `sensor.<kind>` streams (FR-EXT-005).
/// Codes `0x04..=0x0F` are reserved for future station channels.
pub const CODE_SENSOR_FIRST: u8 = 0x10;

/// The sensor channels with their codes (docs/17 §3.5.4, FR-SEN-005).
pub const SENSOR_CHANNELS: [(StreamKind, &str, u8); 7] = [
    (StreamKind::HrBpm, "sensor.hr.bpm.v1", 0x10),
    (StreamKind::HrRr, "sensor.hr.rr.v1", 0x11),
    (StreamKind::Imu, "sensor.imu.v1", 0x12),
    (StreamKind::Resp, "sensor.resp.v1", 0x13),
    (StreamKind::RespRate, "sensor.resp.rate.v1", 0x14),
    (StreamKind::TriggerForce, "sensor.trigger.force.v1", 0x15),
    (StreamKind::Ecg, "sensor.ecg.v1", 0x16),
];

/// False for a physiological channel and a role other than `owner`. Such a
/// client gets no message, also no `withheld` or `gap`: the number of the
/// RR messages is the heart rate (FR-SEN-040).
pub fn channel_exists_for(ch: &str, role: Role) -> bool {
    role == Role::Owner
        || !ch.starts_with("sensor.")
        || !SENSOR_CHANNELS
            .iter()
            .any(|(kind, name, _)| *name == ch && kind.is_physiology())
}

/// The binary channel table announced in `welcome` (docs/17 §3.5).
pub fn binary_codes(role: Role) -> serde_json::Value {
    let mut codes = serde_json::json!({"aim": CODE_AIM, "audio.level": CODE_AUDIO_LEVEL,
        "preview": CODE_PREVIEW, "sensor_first": CODE_SENSOR_FIRST});
    for (_, name, code) in SENSOR_CHANNELS {
        if channel_exists_for(name, role) {
            codes[name] = code.into();
        }
    }
    codes
}

/// Version byte of a sensor frame (docs/17 §3.5.4).
pub const SENSOR_VERSION: u8 = 1;
/// Frame header: code, version, count, seq, mode, source, reserved, lost.
pub const SENSOR_HEADER_BYTES: usize = 20;

/// Writes the hub sequence number into a sensor frame.
pub fn set_sensor_seq(frame: &mut [u8], seq: u64) {
    if let Some(field) = frame.get_mut(4..12) {
        field.copy_from_slice(&seq.to_le_bytes());
    }
}

/// Version byte of the `aim` batch (docs/17 §3.5.1).
pub const AIM_VERSION: u8 = 1;
/// Batch header: code, version, count, first seq, episode UUID.
pub const AIM_HEADER_BYTES: usize = 28;
/// One record: `t_us i64, x_mm f32, y_mm f32, flags u16, conf u8, methods u8`.
pub const AIM_RECORD_BYTES: usize = 20;
/// Records per binary frame. A frame never exceeds ~10 KiB.
pub const AIM_BATCH_MAX: usize = 512;

/// One live aim sample as carried by the binary `aim` channel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AimRecord {
    pub t_us: i64,
    pub x_mm: f32,
    pub y_mm: f32,
    pub flags: u16,
    pub conf: u8,
    pub methods: u8,
}

impl AimRecord {
    /// Builds the record from a producer `aim` event's `data` object:
    /// `x_mm`/`y_mm` (number or `null` = not valid), optional `flags`,
    /// `conf` (0..1 or 0..255) and `methods` bit mask. Returns `None` when
    /// the data is not an aim sample (it is then forwarded as JSON).
    pub fn from_event(t_us: i64, data: &Value) -> Option<Self> {
        let coordinate = |key: &str| match data.get(key)? {
            Value::Null => Some(f32::NAN),
            value => value.as_f64().map(|v| v as f32),
        };
        let x_mm = coordinate("x_mm")?;
        let y_mm = coordinate("y_mm")?;
        let valid = x_mm.is_finite() && y_mm.is_finite();
        let flags = data
            .get("flags")
            .and_then(Value::as_u64)
            .and_then(|bits| u16::try_from(bits).ok())
            .unwrap_or(if valid { flags::VALID } else { flags::REJECTED });
        let conf = match data.get("conf").and_then(Value::as_f64) {
            Some(c) if (0.0..=1.0).contains(&c) => (c * 255.0).round() as u8,
            Some(c) if (0.0..=255.0).contains(&c) => c.round() as u8,
            _ => 255,
        };
        let methods = data
            .get("methods")
            .and_then(Value::as_u64)
            .and_then(|bits| u8::try_from(bits).ok())
            .unwrap_or(0);
        Some(Self {
            t_us,
            x_mm,
            y_mm,
            flags,
            conf,
            methods,
        })
    }

    /// The same sample after a spike reclassification (docs/08 §6.2): no
    /// position, `SPIKE` + `REJECTED`, not `VALID`.
    #[must_use]
    pub fn retracted(self) -> Self {
        Self {
            x_mm: f32::NAN,
            y_mm: f32::NAN,
            flags: (self.flags & !flags::VALID) | flags::SPIKE | flags::REJECTED,
            ..self
        }
    }
}

/// Parses an episode id (UUID string) for the batch header; the nil UUID
/// when absent or malformed (docs/17 §3.5.1).
pub fn episode_bytes(data: &Value) -> [u8; 16] {
    data.get("episode_id")
        .and_then(Value::as_str)
        .and_then(|id| uuid::Uuid::parse_str(id).ok())
        .map_or([0; 16], |id| *id.as_bytes())
}

/// Appends one binary `aim` batch (docs/17 §3.5.1, little-endian). The
/// records must have consecutive sequence numbers starting at `first_seq`
/// and belong to one episode.
pub fn encode_aim_batch(
    first_seq: u64,
    episode: [u8; 16],
    records: &[AimRecord],
    out: &mut Vec<u8>,
) {
    debug_assert!(records.len() <= AIM_BATCH_MAX);
    out.reserve(AIM_HEADER_BYTES + records.len() * AIM_RECORD_BYTES);
    out.push(CODE_AIM);
    out.push(AIM_VERSION);
    // Bounded by AIM_BATCH_MAX (512), so the count always fits.
    out.extend_from_slice(&(records.len().min(usize::from(u16::MAX)) as u16).to_le_bytes());
    out.extend_from_slice(&first_seq.to_le_bytes());
    out.extend_from_slice(&episode);
    encode_aim_records(records, out);
}

/// Appends the 20-byte records of docs/17 §3.5.1 without a batch header.
pub fn encode_aim_records(records: &[AimRecord], out: &mut Vec<u8>) {
    for record in records {
        out.extend_from_slice(&record.t_us.to_le_bytes());
        out.extend_from_slice(&record.x_mm.to_le_bytes());
        out.extend_from_slice(&record.y_mm.to_le_bytes());
        out.extend_from_slice(&record.flags.to_le_bytes());
        out.push(record.conf);
        out.push(record.methods);
    }
}

/// A decoded `aim` batch.
#[cfg(test)]
#[derive(Clone, Debug, PartialEq)]
pub struct AimBatch {
    pub first_seq: u64,
    pub episode: [u8; 16],
    pub records: Vec<AimRecord>,
}

/// Decodes one binary `aim` batch; rejects other codes, versions and
/// truncated frames.
#[cfg(test)]
pub fn decode_aim_batch(bytes: &[u8]) -> Result<AimBatch, String> {
    if bytes.len() < AIM_HEADER_BYTES {
        return Err(format!("aim batch too short: {} bytes", bytes.len()));
    }
    if bytes[0] != CODE_AIM {
        return Err(format!("not an aim batch: code {:#04x}", bytes[0]));
    }
    if bytes[1] != AIM_VERSION {
        return Err(format!("unsupported aim batch version {}", bytes[1]));
    }
    let count = usize::from(u16::from_le_bytes([bytes[2], bytes[3]]));
    if bytes.len() != AIM_HEADER_BYTES + count * AIM_RECORD_BYTES {
        return Err(format!(
            "aim batch length {} does not match {count} records",
            bytes.len()
        ));
    }
    let u64_at = |at: usize| {
        let mut word = [0; 8];
        word.copy_from_slice(&bytes[at..at + 8]);
        word
    };
    let f32_at =
        |at: usize| f32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
    let mut episode = [0; 16];
    episode.copy_from_slice(&bytes[12..28]);
    let records = (0..count)
        .map(|index| {
            let at = AIM_HEADER_BYTES + index * AIM_RECORD_BYTES;
            AimRecord {
                t_us: i64::from_le_bytes(u64_at(at)),
                x_mm: f32_at(at + 8),
                y_mm: f32_at(at + 12),
                flags: u16::from_le_bytes([bytes[at + 16], bytes[at + 17]]),
                conf: bytes[at + 18],
                methods: bytes[at + 19],
            }
        })
        .collect();
    Ok(AimBatch {
        first_seq: u64::from_le_bytes(u64_at(4)),
        episode,
        records,
    })
}

/// A validated `sensor.announce` (FR-EXT-005, docs/17 §3.5, docs/18).
#[derive(Clone, Debug, PartialEq)]
pub struct SensorAnnounce {
    pub stream_kind: String,
    pub channel_code: u8,
}

/// Validates the `sensor.announce` schema: `stream_kind` is a dotted
/// lower-case name ending in a version (`hr.bpm.v1`), `device` is an
/// object and `channel_code` is in the reserved sensor range `0x10..=0xFF`.
/// Sensor streams are reserved in v1, so a valid announce is still refused
/// with `not_implemented` by the socket handler.
pub fn validate_sensor_announce(data: &Value) -> Result<SensorAnnounce, String> {
    let stream_kind = data
        .get("stream_kind")
        .and_then(Value::as_str)
        .ok_or("stream_kind must be a string")?;
    let parts: Vec<&str> = stream_kind.split('.').collect();
    let valid_part = |part: &&str| {
        !part.is_empty()
            && part
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    };
    let versioned = parts.last().is_some_and(|last| {
        last.strip_prefix('v')
            .is_some_and(|digits| !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()))
    });
    if parts.len() < 2 || !parts.iter().all(valid_part) || !versioned || stream_kind.len() > 64 {
        return Err(format!(
            "stream_kind `{stream_kind}` must look like `hr.bpm.v1`"
        ));
    }
    if !data.get("device").is_some_and(Value::is_object) {
        return Err("device must be an object".to_owned());
    }
    let channel_code = data
        .get("channel_code")
        .and_then(Value::as_u64)
        .and_then(|code| u8::try_from(code).ok())
        .filter(|code| *code >= CODE_SENSOR_FIRST)
        .ok_or("channel_code must be a reserved sensor code in 16..=255 (0x10..=0xFF)")?;
    Ok(SensorAnnounce {
        stream_kind: stream_kind.to_owned(),
        channel_code,
    })
}

/// Checks a client binary frame header. Sensor frames (`u8 code ≥ 0x10,
/// u8 version, u16 count, records…`) are well-formed but not implemented
/// in v1; every other code is invalid from a client.
pub fn classify_client_frame(bytes: &[u8]) -> Result<u8, String> {
    match bytes.first() {
        Some(&code) if code >= CODE_SENSOR_FIRST && bytes.len() >= 4 => Ok(code),
        Some(&code) if code >= CODE_SENSOR_FIRST => Err("sensor frame header is truncated".into()),
        Some(&code) => Err(format!("clients may not send channel code {code:#04x}")),
        None => Err("empty binary frame".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn fr_net_002_aim_batch_round_trips_little_endian_layout() {
        let records = [
            AimRecord::from_event(1_000, &json!({"x_mm": 1.5, "y_mm": -2.25})).expect("aim"),
            AimRecord::from_event(11_000, &json!({"x_mm": null, "y_mm": null})).expect("aim"),
        ];
        let episode = episode_bytes(&json!({"episode_id": "0192f0c4-6a00-7000-8000-000000000001"}));
        let mut bytes = Vec::new();
        encode_aim_batch(41, episode, &records, &mut bytes);
        assert_eq!(bytes.len(), AIM_HEADER_BYTES + 2 * AIM_RECORD_BYTES);
        assert_eq!(&bytes[..4], &[CODE_AIM, AIM_VERSION, 2, 0]);
        assert_eq!(
            u64::from_le_bytes(bytes[4..12].try_into().expect("seq")),
            41
        );
        assert_eq!(
            i64::from_le_bytes(bytes[28..36].try_into().expect("t")),
            1_000
        );
        let batch = decode_aim_batch(&bytes).expect("decode");
        assert_eq!(batch.first_seq, 41);
        assert_eq!(batch.episode, episode);
        assert_eq!(batch.records[0], records[0]);
        assert_eq!(batch.records[0].flags, flags::VALID);
        assert!(batch.records[1].x_mm.is_nan());
        assert_eq!(batch.records[1].flags, flags::REJECTED);
        assert!(decode_aim_batch(&bytes[..bytes.len() - 1]).is_err());
    }

    #[test]
    fn fr_net_002_non_sample_aim_data_is_not_binary() {
        assert!(AimRecord::from_event(0, &json!({})).is_none());
        assert!(AimRecord::from_event(0, &json!({"x_mm": "1", "y_mm": 2})).is_none());
        assert_eq!(episode_bytes(&json!({})), [0; 16]);
    }

    #[test]
    fn fr_det_009_retracted_sample_has_no_position_and_spike_flags() {
        let sample = AimRecord::from_event(5, &json!({"x_mm": 1, "y_mm": 2})).expect("aim");
        let retracted = sample.retracted();
        assert!(retracted.x_mm.is_nan() && retracted.y_mm.is_nan());
        assert_eq!(retracted.flags, flags::SPIKE | flags::REJECTED);
        assert_eq!(retracted.t_us, 5);
    }

    #[test]
    fn fr_ext_005_sensor_announce_schema_is_validated() {
        let valid =
            json!({"stream_kind": "hr.bpm.v1", "device": {"name": "strap"}, "channel_code": 16});
        assert_eq!(
            validate_sensor_announce(&valid),
            Ok(SensorAnnounce {
                stream_kind: "hr.bpm.v1".into(),
                channel_code: 0x10
            })
        );
        for invalid in [
            json!({"stream_kind": "hr.bpm", "device": {}, "channel_code": 16}),
            json!({"stream_kind": "HR.bpm.v1", "device": {}, "channel_code": 16}),
            json!({"stream_kind": "v1", "device": {}, "channel_code": 16}),
            json!({"stream_kind": "hr.bpm.v1", "device": "strap", "channel_code": 16}),
            json!({"stream_kind": "hr.bpm.v1", "device": {}, "channel_code": 3}),
            json!({"stream_kind": "hr.bpm.v1", "device": {}, "channel_code": 256}),
            json!({"device": {}, "channel_code": 16}),
        ] {
            assert!(validate_sensor_announce(&invalid).is_err(), "{invalid}");
        }
    }

    #[test]
    fn fr_ext_005_client_frames_only_use_reserved_sensor_codes() {
        assert_eq!(classify_client_frame(&[0x10, 1, 0, 0]), Ok(0x10));
        assert!(classify_client_frame(&[0x10, 1]).is_err());
        assert!(classify_client_frame(&[CODE_AIM, 1, 0, 0]).is_err());
        assert!(classify_client_frame(&[CODE_PREVIEW]).is_err());
        assert!(classify_client_frame(&[]).is_err());
        assert_eq!(CODE_AUDIO_LEVEL, 0x02);
    }
}
