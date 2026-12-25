//! Chunked binary stream encodings (docs/16 §5; FR-DATA-003, FR-EXT-001).
//!
//! High-rate time series are stored as `stream_chunk.data` blobs (docs/16
//! §4.4): a 32-byte little-endian [`ChunkHeader`] followed by a payload in one
//! of three [`Layout`]s. This module is pure (AGENTS.md A1): it encodes and
//! decodes **uncompressed** payloads only. Header flag bit 0
//! ([`FLAG_PAYLOAD_ZSTD`]) marks a zstd-compressed payload; compressing and
//! decompressing is the station storage adapter's job (`storage.compress`),
//! because zstd is a C/native dependency that the wasm32 core must not carry.
//! The core decoders reject a compressed chunk with
//! [`StreamError::CompressedPayload`]; the adapter decompresses the payload,
//! clears the flag and passes the result back.
//!
//! Time is `i64` µs on the session clock (A7); spatial values are stored as
//! `f32` (A8). The container is versioned (A12): readers reject unknown
//! container versions, flags and record sizes with a descriptive error.

mod cbor;
mod channels;
mod container;
mod records;
mod series;
mod writer;

#[cfg(test)]
mod series_tests;
#[cfg(test)]
mod tests;

pub use cbor::SysPerfRecord;
pub use channels::{
    channel_bytes, descriptors, Channel, KindDescriptor, Scale, ValueType, DT_US_BYTES,
};
pub use container::{ChunkHeader, CONTAINER_VERSION, FLAG_PAYLOAD_ZSTD, HEADER_SIZE, MAGIC};
pub use records::{
    decode_uniform_chunk, encode_uniform_chunk, AimRecord, AudioEnvRecord, EcgRecord, FixedRecord,
    HrBpmRecord, HrRrRecord, ImuRecord, IrregularRecord, RespRateRecord, RespRecord,
    TriggerForceRecord, UniformRecord,
};
pub use series::{series, split_chunks, Series, SeriesChannel};
pub use writer::{
    decode_chunks, decode_uniform_chunks, ChunkWriter, EncodedChunk, UniformChunkWriter,
    MAX_IRREGULAR_RECORDS,
};

use std::fmt;

/// Payload layout of a stream (docs/16 §5.2; `stream.layout` column).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// Each record starts with `dt_us: u32` relative to the chunk `t0_us`.
    Irregular,
    /// Record `i` is at `t0_us + round(i·1e6/rate_hz)`; no per-record time.
    Uniform,
    /// A CBOR array of maps with key `t` (µs offset from `t0_us`).
    Cbor,
}

impl Layout {
    /// The `stream.layout` column value.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Irregular => "irregular",
            Self::Uniform => "uniform",
            Self::Cbor => "cbor",
        }
    }
}

/// Registered stream kinds v1 (docs/16 §5.3, docs/18 §1 X1; FR-EXT-001).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum StreamKind {
    /// `aim.v1`: one record per processed camera frame.
    Aim,
    /// `audio.env.v1`: audio envelope level for timeline lanes.
    AudioEnv,
    /// `sys.perf.v1`: diagnostics.
    SysPerf,
    /// `hr.bpm.v1`: heart rate of a sensor.
    HrBpm,
    /// `hr.rr.v1`: one record per heartbeat.
    HrRr,
    /// `imu.v1`: acceleration and angular rate.
    Imu,
    /// `resp.v1`: respiration waveform.
    Resp,
    /// `trigger.force.v1`: force on the trigger.
    TriggerForce,
    /// `ecg.v1`: electrocardiogram.
    Ecg,
    /// `resp.rate.v1`: respiration rate with its source and quality.
    RespRate,
}

impl StreamKind {
    /// Every registered kind, in registry order.
    pub const ALL: [Self; 10] = [
        Self::Aim,
        Self::AudioEnv,
        Self::SysPerf,
        Self::HrBpm,
        Self::HrRr,
        Self::Imu,
        Self::Resp,
        Self::TriggerForce,
        Self::Ecg,
        Self::RespRate,
    ];

    /// The `stream.kind` column value, for example `aim.v1`.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Aim => "aim.v1",
            Self::AudioEnv => "audio.env.v1",
            Self::SysPerf => "sys.perf.v1",
            Self::HrBpm => "hr.bpm.v1",
            Self::HrRr => "hr.rr.v1",
            Self::Imu => "imu.v1",
            Self::Resp => "resp.v1",
            Self::TriggerForce => "trigger.force.v1",
            Self::Ecg => "ecg.v1",
            Self::RespRate => "resp.rate.v1",
        }
    }

    /// True for a kind with the `physiology` tag (heart, respiration):
    /// physiological data stays local unless the user opts in (NFR-SEC-006,
    /// docs/18 §7).
    pub fn is_physiology(self) -> bool {
        self.tags().contains(&"physiology")
    }

    /// Looks up a kind id. Unknown kinds are an error the caller can skip
    /// gracefully (docs/16 §5.3: readers must ignore unknown kinds).
    ///
    /// # Errors
    /// [`StreamError::UnknownKind`] if `id` is not registered.
    pub fn from_id(id: &str) -> Result<Self, StreamError> {
        Self::ALL
            .into_iter()
            .find(|kind| kind.id() == id)
            .ok_or_else(|| StreamError::UnknownKind(id.to_owned()))
    }

    /// The payload layout of this kind.
    #[must_use]
    pub fn layout(self) -> Layout {
        match self {
            Self::Aim | Self::HrBpm | Self::HrRr | Self::RespRate => Layout::Irregular,
            Self::SysPerf => Layout::Cbor,
            Self::AudioEnv | Self::Imu | Self::Resp | Self::TriggerForce | Self::Ecg => {
                Layout::Uniform
            }
        }
    }

    /// The header `record_size`: bytes per record including `dt_us` for
    /// irregular kinds, `0` for CBOR.
    #[must_use]
    pub fn record_size(self) -> u16 {
        match self {
            Self::Aim => 28,
            Self::HrBpm | Self::HrRr => 8,
            Self::Imu | Self::RespRate => 12,
            Self::Resp | Self::TriggerForce => 4,
            Self::AudioEnv | Self::Ecg => 2,
            Self::SysPerf => 0,
        }
    }

    /// Nominal rate fixed by the kind definition, if any (`audio.env.v1` is
    /// 500 Hz, `sys.perf.v1` 1 Hz). Other kinds take `stream.rate_hz`.
    #[must_use]
    pub fn nominal_rate_hz(self) -> Option<f64> {
        match self {
            Self::AudioEnv => Some(500.0),
            Self::SysPerf => Some(1.0),
            _ => None,
        }
    }
}

/// A decoded record with its absolute session time (A7).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Timed<R> {
    /// Session-clock time in µs.
    pub t_us: i64,
    /// The kind-specific fields.
    pub record: R,
}

/// Kinds whose records carry their own time (irregular and CBOR layouts).
/// [`ChunkWriter`] and [`decode_chunks`] work on any such kind.
pub trait TimedCodec: Sized {
    /// The registered kind.
    const KIND: StreamKind;

    /// Encodes one uncompressed chunk whose `t0_us` is `t0_us`.
    ///
    /// # Errors
    /// Records before `t0_us`, offsets that do not fit the layout, or more
    /// records than a header can count.
    fn encode_chunk(t0_us: i64, records: &[Timed<Self>]) -> Result<Vec<u8>, StreamError>;

    /// Decodes one uncompressed chunk.
    ///
    /// # Errors
    /// Truncated, corrupt, compressed, wrong-kind or unknown-version input.
    fn decode_chunk(chunk: &[u8]) -> Result<Vec<Timed<Self>>, StreamError>;
}

/// Errors from encoding or decoding stream chunks. Decoding never panics.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StreamError {
    /// Input ended early.
    Truncated {
        /// Byte offset where more data was needed.
        offset: usize,
        /// Bytes needed at that offset.
        needed: usize,
    },
    /// The first four bytes are not `OSC1`.
    BadMagic([u8; 4]),
    /// The container version is not supported by this build.
    UnsupportedVersion(u16),
    /// Flag bits this version does not define are set.
    UnknownFlags(u32),
    /// A reserved field of the header or of a record is not zero.
    ReservedNotZero,
    /// The payload is compressed; the station adapter must decompress it.
    CompressedPayload,
    /// The kind id is not registered.
    UnknownKind(String),
    /// The header record size does not match the kind.
    RecordSizeMismatch {
        /// Kind id being decoded.
        kind: &'static str,
        /// Size defined by the kind.
        expected: u16,
        /// Size in the header.
        found: u16,
    },
    /// The payload length does not match `n × record_size`.
    PayloadLength {
        /// Length implied by the header.
        expected: u64,
        /// Actual payload length.
        found: u64,
    },
    /// A record time is before the chunk `t0_us` or too far after it.
    TimeOffsetOutOfRange {
        /// Record time.
        t_us: i64,
        /// Chunk start time.
        t0_us: i64,
    },
    /// A decoded time overflows `i64`.
    TimeOverflow,
    /// Records were pushed out of time order.
    NonMonotonicTime {
        /// Time of the previous record.
        previous_us: i64,
        /// Time of the rejected record.
        next_us: i64,
    },
    /// More records than the `u32` header count allows.
    TooManyRecords,
    /// A uniform rate is not finite and positive.
    InvalidRate,
    /// Malformed CBOR payload.
    Cbor {
        /// Byte offset in the payload.
        offset: usize,
        /// What was wrong.
        reason: &'static str,
    },
    /// A required CBOR field is missing.
    MissingField(&'static str),
    /// The `meta_json` of the stream has no scale with this key.
    MissingScale(&'static str),
    /// The kind has no channel of a fixed size that a lane can plot.
    NoSeries(&'static str),
}

impl fmt::Display for StreamError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated { offset, needed } => {
                write!(f, "stream chunk truncated: {needed} more byte(s) needed at offset {offset}")
            }
            Self::BadMagic(magic) => write!(f, "not a stream chunk: magic {magic:02x?}, expected \"OSC1\""),
            Self::UnsupportedVersion(v) => write!(
                f,
                "stream chunk version {v} is not supported (this build reads version {CONTAINER_VERSION}); update OOSST"
            ),
            Self::UnknownFlags(flags) => write!(f, "stream chunk has unknown flag bits {flags:#010x}"),
            Self::ReservedNotZero => write!(f, "stream chunk has a reserved field that is not zero"),
            Self::CompressedPayload => write!(
                f,
                "stream chunk payload is zstd-compressed; the storage adapter must decompress it first"
            ),
            Self::UnknownKind(id) => write!(f, "unknown stream kind {id:?}"),
            Self::RecordSizeMismatch { kind, expected, found } => write!(
                f,
                "{kind} chunk has record size {found}, expected {expected}"
            ),
            Self::PayloadLength { expected, found } => write!(
                f,
                "stream chunk payload is {found} byte(s), header implies {expected}"
            ),
            Self::TimeOffsetOutOfRange { t_us, t0_us } => write!(
                f,
                "record time {t_us} µs cannot be encoded relative to chunk start {t0_us} µs"
            ),
            Self::TimeOverflow => write!(f, "stream record time overflows i64 µs"),
            Self::NonMonotonicTime { previous_us, next_us } => write!(
                f,
                "stream record at {next_us} µs is earlier than the previous record at {previous_us} µs"
            ),
            Self::TooManyRecords => write!(f, "too many records for one stream chunk"),
            Self::InvalidRate => write!(f, "uniform stream rate must be finite and positive"),
            Self::Cbor { offset, reason } => write!(f, "malformed CBOR payload at offset {offset}: {reason}"),
            Self::MissingField(name) => write!(f, "CBOR record is missing required field {name:?}"),
            Self::MissingScale(key) => write!(f, "stream metadata has no scale {key:?}"),
            Self::NoSeries(kind) => write!(f, "{kind} has no channel for a timeline lane"),
        }
    }
}

impl std::error::Error for StreamError {}
