//! The payloads of `oosst.sensor.v1` (docs/17 §7.3 to §7.6; FR-SEN-007).

use super::{array, message, Frame, FrameType, WireError, MAX_PAYLOAD, PROTOCOL};
use crate::stream::{IrregularRecord, Layout, Scale, StreamKind, UniformRecord, DT_US_BYTES};
use serde::Deserialize;
use serde_json::{json, Map, Value};

/// Most streams of one device.
const MAX_STREAMS: usize = 8;
/// Highest sample rate, Hz.
const MAX_RATE_HZ: f64 = 4_000.0;
/// Longest name, characters.
const MAX_TEXT: usize = 64;

/// The description that a device sends until the station starts it.
#[derive(Clone, Debug, PartialEq)]
pub struct Hello {
    pub device_id: String,
    pub name: String,
    pub firmware: String,
    /// One entry for each stream of the message, so the index is the stream
    /// index of the data frames. An entry with an error does not start; the
    /// device card shows the text.
    pub streams: Vec<Result<HelloStream, String>>,
}

/// One stream of a device.
#[derive(Clone, Debug, PartialEq)]
pub struct HelloStream {
    pub kind: StreamKind,
    /// Sample rate; `None` for an irregular kind.
    pub rate_hz: Option<f64>,
    /// The other rates that the device can use.
    pub rates_hz: Vec<f64>,
    /// The samples are `i32` counts and not records of the kind.
    pub raw_i32: bool,
    /// Scales of the kind for `stream.meta_json`, for example
    /// `acc_lsb_per_g`.
    pub scale: Map<String, Value>,
    /// Measurement range for `stream.meta_json`.
    pub range: Map<String, Value>,
}

#[derive(Deserialize)]
struct RawHello {
    proto: String,
    device_id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    firmware: String,
    streams: Vec<Value>,
}

#[derive(Deserialize)]
struct RawStream {
    kind: String,
    rate_hz: Option<f64>,
    #[serde(default)]
    rates_hz: Vec<f64>,
    raw: Option<String>,
    #[serde(default)]
    scale: Map<String, Value>,
    #[serde(default)]
    range: Map<String, Value>,
}

impl Hello {
    /// Reads and checks the payload of a `hello` frame. Unknown keys have no
    /// effect.
    ///
    /// # Errors
    /// The message is not usable. An error of one stream is in its entry.
    pub fn parse(payload: &[u8]) -> Result<Self, WireError> {
        let raw: RawHello = serde_json::from_slice(payload)
            .map_err(|error| message(format!("the sensor description is wrong: {error}")))?;
        if raw.proto != PROTOCOL {
            return Err(message(format!(
                "the sensor uses the protocol {:?}; this station needs {PROTOCOL:?}",
                raw.proto
            )));
        }
        for (key, text, empty) in [
            ("device_id", &raw.device_id, false),
            ("name", &raw.name, true),
            ("firmware", &raw.firmware, true),
        ] {
            let long = text.chars().count() > MAX_TEXT;
            if long || text.chars().any(char::is_control) || (!empty && text.is_empty()) {
                return Err(message(format!(
                    "{key} must have 1 to {MAX_TEXT} printable characters"
                )));
            }
        }
        if raw.streams.is_empty() || raw.streams.len() > MAX_STREAMS {
            return Err(message(format!(
                "the sensor must have 1 to {MAX_STREAMS} streams"
            )));
        }
        let mut streams: Vec<Result<HelloStream, String>> = Vec::new();
        for value in raw.streams {
            let stream = HelloStream::parse(value).and_then(|stream| {
                let twice = streams.iter().flatten().any(|s| s.kind == stream.kind);
                if twice {
                    return Err(format!("the sensor has {} twice", stream.kind.id()));
                }
                Ok(stream)
            });
            streams.push(stream);
        }
        Ok(Self {
            name: if raw.name.is_empty() {
                raw.device_id.clone()
            } else {
                raw.name
            },
            device_id: raw.device_id,
            firmware: raw.firmware,
            streams,
        })
    }
}

impl HelloStream {
    fn parse(value: Value) -> Result<Self, String> {
        let raw: RawStream = serde_json::from_value(value).map_err(|error| error.to_string())?;
        let kind = StreamKind::from_id(&raw.kind).map_err(|error| error.to_string())?;
        if !kind.tags().contains(&"sensor") {
            return Err(format!("{} is not a sensor stream", kind.id()));
        }
        let uniform = kind.layout() == Layout::Uniform;
        let rate_ok = |rate: &f64| *rate > 0.0 && *rate <= MAX_RATE_HZ;
        if uniform != raw.rate_hz.is_some() || !raw.rate_hz.iter().all(rate_ok) {
            return Err(if uniform {
                format!(
                    "{} needs a rate_hz above 0 and up to {MAX_RATE_HZ}",
                    kind.id()
                )
            } else {
                format!("{} has no fixed rate, so rate_hz must be absent", kind.id())
            });
        }
        if !raw.rates_hz.iter().all(rate_ok) || (!uniform && !raw.rates_hz.is_empty()) {
            return Err(format!("rates_hz of {} is wrong", kind.id()));
        }
        let raw_i32 = match raw.raw.as_deref() {
            None => false,
            Some("i32") if kind == StreamKind::TriggerForce => true,
            Some(other) => return Err(format!("{} cannot have raw {other:?}", kind.id())),
        };
        for channel in kind.channels() {
            if let Scale::PerMetaLsb { key } = channel.scale {
                let scale = raw.scale.get(key).and_then(Value::as_f64);
                if channel.scale.apply(1.0, scale).is_none() {
                    return Err(format!("{} needs the scale {key} above 0", kind.id()));
                }
            }
        }
        Ok(Self {
            kind,
            rate_hz: raw.rate_hz,
            rates_hz: raw.rates_hz,
            raw_i32,
            scale: raw.scale,
            range: raw.range,
        })
    }

    fn record_size(&self) -> usize {
        if self.raw_i32 {
            4
        } else {
            usize::from(self.kind.record_size())
        }
    }

    /// The number of samples of a data frame.
    ///
    /// # Errors
    /// The payload is empty or has a part of a record.
    pub fn samples(&self, frame: &Frame<'_>) -> Result<usize, WireError> {
        let size = self.record_size();
        if frame.payload.is_empty() || !frame.payload.len().is_multiple_of(size) {
            return Err(message(format!(
                "a data frame of {} has {} bytes; a record has {size}",
                self.kind.id(),
                frame.payload.len()
            )));
        }
        Ok(frame.payload.len() / size)
    }

    /// The device time of the last sample of a data frame, for
    /// [`super::super::clock::SensorClock::arrival`].
    ///
    /// # Errors
    /// As [`Self::samples`].
    pub fn last_dev_us(&self, frame: &Frame<'_>) -> Result<u64, WireError> {
        let samples = self.samples(frame)?;
        let after_us = match self.rate_hz {
            Some(rate_hz) => libm::round((samples - 1) as f64 * 1e6 / rate_hz) as u64,
            None => {
                let last = (samples - 1) * self.record_size();
                array(frame.payload, last).map_or(0, |dt| u64::from(u32::from_le_bytes(dt)))
            }
        };
        Ok(frame.t_dev_us.saturating_add(after_us))
    }
}

fn wrong_records(kind: StreamKind) -> WireError {
    message(format!("a data frame of {} has a wrong record", kind.id()))
}

/// The records of a data frame of a uniform kind, without `raw`.
///
/// # Errors
/// The payload is not whole records.
pub fn uniform_records<R: UniformRecord>(payload: &[u8]) -> Result<Vec<R>, WireError> {
    fields(payload, usize::from(R::KIND.record_size()), |bytes| {
        R::read_fields(bytes).ok()
    })
    .ok_or_else(|| wrong_records(R::KIND))
}

/// The records of a data frame of an irregular kind. The time of each record
/// is the device time in µs.
///
/// # Errors
/// The payload is not whole records.
pub fn irregular_records<R: IrregularRecord>(
    frame: &Frame<'_>,
) -> Result<Vec<(u64, R)>, WireError> {
    let size = usize::from(R::KIND.record_size());
    fields(frame.payload, size, |bytes| {
        let dt_us = u32::from_le_bytes(array(bytes, 0)?);
        let record = R::read_fields(&bytes[usize::from(DT_US_BYTES)..]).ok()?;
        Some((frame.t_dev_us.saturating_add(u64::from(dt_us)), record))
    })
    .ok_or_else(|| wrong_records(R::KIND))
}

/// The `i32` counts of a stream with `raw`.
///
/// # Errors
/// The payload is not whole counts.
pub fn counts(payload: &[u8]) -> Result<Vec<i32>, WireError> {
    fields(payload, 4, |bytes| array(bytes, 0).map(i32::from_le_bytes))
        .ok_or_else(|| message("a data frame has a part of a count"))
}

fn fields<T>(payload: &[u8], size: usize, read: impl Fn(&[u8]) -> Option<T>) -> Option<Vec<T>> {
    let records = payload.chunks_exact(size);
    records
        .remainder()
        .is_empty()
        .then(|| records.map(read).collect())?
}

/// The answer to a time request. The station adds its own times and gives
/// all four to [`super::super::clock::SensorClock::round_trip`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SyncAnswer {
    pub id: u32,
    pub dev_received_us: u64,
    pub dev_sent_us: u64,
}

impl SyncAnswer {
    /// # Errors
    /// The payload does not have 20 bytes.
    pub fn parse(payload: &[u8]) -> Result<Self, WireError> {
        if payload.len() != 20 {
            return Err(message("a time answer must have 20 bytes"));
        }
        Ok(Self {
            id: array(payload, 0).map_or(0, u32::from_le_bytes),
            dev_received_us: array(payload, 4).map_or(0, u64::from_le_bytes),
            dev_sent_us: array(payload, 12).map_or(0, u64::from_le_bytes),
        })
    }
}

/// The payload of a `status` frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeviceStatus {
    /// Battery charge; `None` for a device without a battery.
    pub battery_pct: Option<u8>,
    pub temperature_c: Option<f64>,
    /// Samples that the device lost since its start.
    pub lost_samples: u32,
}

impl DeviceStatus {
    /// # Errors
    /// The payload does not have 7 bytes, or the battery is above 100 %.
    pub fn parse(payload: &[u8]) -> Result<Self, WireError> {
        let (Some([battery]), Some(temperature), Some(lost), 7) = (
            array(payload, 0),
            array(payload, 1).map(i16::from_le_bytes),
            array(payload, 3).map(u32::from_le_bytes),
            payload.len(),
        ) else {
            return Err(message("a status must have 7 bytes"));
        };
        if battery > 100 && battery != 255 {
            return Err(message(format!("the battery value {battery} % is wrong")));
        }
        Ok(Self {
            battery_pct: (battery != 255).then_some(battery),
            temperature_c: (temperature != i16::MIN).then(|| f64::from(temperature) / 10.0),
            lost_samples: lost,
        })
    }
}

/// All messages that the station can send. No message moves or switches a
/// part of a gun (FR-SEN-007).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    /// A time request.
    Sync {
        id: u32,
    },
    Start,
    Stop,
    /// A rate of the list `rates_hz` in `hello`.
    Rate {
        stream: u8,
        rate_hz: f64,
    },
}

impl Command {
    /// The bytes for the serial port. `seq` is the frame number of the
    /// station.
    ///
    /// # Errors
    /// Never for these messages: their payload is short.
    pub fn to_serial(self, seq: u32) -> Result<Vec<u8>, WireError> {
        let (kind, payload) = match self {
            Self::Sync { id } => (FrameType::SyncRequest, id.to_le_bytes().to_vec()),
            Self::Start => (FrameType::Config, json!({"start": true}).to_string().into()),
            Self::Stop => (FrameType::Config, json!({"stop": true}).to_string().into()),
            Self::Rate { stream, rate_hz } => (
                FrameType::Config,
                json!({"stream": stream, "rate_hz": rate_hz})
                    .to_string()
                    .into(),
            ),
        };
        debug_assert!(payload.len() <= MAX_PAYLOAD);
        Frame {
            kind,
            stream: 0,
            flags: 0,
            seq,
            t_dev_us: 0,
            payload: &payload,
        }
        .to_serial()
    }
}

/// The payload of a `config_answer` frame.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct CommandAnswer {
    pub ok: bool,
    /// Why the device refused the command.
    #[serde(default)]
    pub error: String,
}

impl CommandAnswer {
    /// # Errors
    /// The payload is not the JSON object of docs/17 §7.6.
    pub fn parse(payload: &[u8]) -> Result<Self, WireError> {
        serde_json::from_slice(payload)
            .map_err(|error| message(format!("the answer of the sensor is wrong: {error}")))
    }
}
