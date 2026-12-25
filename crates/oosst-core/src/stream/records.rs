//! Fixed-size record kinds and the irregular/uniform layouts
//! (docs/16 §5.2–§5.3; FR-DATA-003, FR-EXT-001).

use super::container::{assemble, open_fixed, Reader};
use super::{StreamError, StreamKind, Timed, TimedCodec};

/// A kind whose records have a fixed size (docs/16 §5.2). `write_fields`
/// and `read_fields` cover only the kind-specific fields, little-endian;
/// irregular kinds are prefixed with `dt_us: u32` by the layout.
pub trait FixedRecord: Sized {
    /// The registered kind.
    const KIND: StreamKind;
    /// Appends the kind-specific fields.
    fn write_fields(&self, out: &mut Vec<u8>);
    /// Reads the kind-specific fields from exactly their size in bytes.
    ///
    /// # Errors
    /// [`StreamError::Truncated`] if `fields` is too short.
    fn read_fields(fields: &[u8]) -> Result<Self, StreamError>;
}

/// Marker for kinds with the irregular layout (per-record `dt_us`).
pub trait IrregularRecord: FixedRecord {}
/// Marker for kinds with the uniform layout (time implied by index and rate).
pub trait UniformRecord: FixedRecord {}

/// `aim.v1` record, 28 bytes with `dt_us` (docs/16 §5.3, docs/08 §8.1).
/// Fields are stored exactly as recorded, so encode → decode is bit-exact.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AimRecord {
    /// Calibrated aim x in nominal mm (NaN if not valid).
    pub x_mm: f32,
    /// Calibrated aim y in nominal mm (NaN if not valid).
    pub y_mm: f32,
    /// Raw image u in px.
    pub u_px: f32,
    /// Raw image v in px.
    pub v_px: f32,
    /// Detected radius × 32 (fixed point; see [`AimRecord::quantize_radius_px`]).
    pub r_px_x32: u16,
    /// Confidence × 255 (see [`AimRecord::quantize_confidence`]).
    pub conf_x255: u8,
    /// Detector bitmask: D1=1, D2=2, D3=4. Bit 8 is reserved: the removed
    /// D4 detector (FR-DET-004) had it.
    pub methods: u8,
    /// Flag bits (docs/08 §8.1).
    pub flags: u16,
    /// Frame sequence number, low 16 bits.
    pub frame_seq: u16,
}

impl AimRecord {
    /// Quantises a radius in px to the stored ×32 fixed point, rounding to
    /// nearest and saturating at 65535 (≈ 2047.97 px). Non-finite or
    /// negative radii store 0.
    #[must_use]
    pub fn quantize_radius_px(r_px: f64) -> u16 {
        if r_px.is_finite() && r_px > 0.0 {
            libm::round(r_px * 32.0).min(f64::from(u16::MAX)) as u16
        } else {
            0
        }
    }

    /// Quantises a confidence in 0..=1 to the stored ×255 value (clamped;
    /// NaN stores 0).
    #[must_use]
    pub fn quantize_confidence(conf: f64) -> u8 {
        if conf.is_finite() {
            libm::round(conf.clamp(0.0, 1.0) * 255.0) as u8
        } else {
            0
        }
    }

    /// The stored radius in px.
    #[must_use]
    pub fn radius_px(&self) -> f64 {
        f64::from(self.r_px_x32) / 32.0
    }

    /// The stored confidence in 0..=1.
    #[must_use]
    pub fn confidence(&self) -> f64 {
        f64::from(self.conf_x255) / 255.0
    }
}

impl FixedRecord for AimRecord {
    const KIND: StreamKind = StreamKind::Aim;
    fn write_fields(&self, out: &mut Vec<u8>) {
        for value in [self.x_mm, self.y_mm, self.u_px, self.v_px] {
            out.extend_from_slice(&value.to_le_bytes());
        }
        out.extend_from_slice(&self.r_px_x32.to_le_bytes());
        out.extend_from_slice(&[self.conf_x255, self.methods]);
        out.extend_from_slice(&self.flags.to_le_bytes());
        out.extend_from_slice(&self.frame_seq.to_le_bytes());
    }
    fn read_fields(fields: &[u8]) -> Result<Self, StreamError> {
        let mut r = Reader::new(fields);
        Ok(Self {
            x_mm: r.f32()?,
            y_mm: r.f32()?,
            u_px: r.f32()?,
            v_px: r.f32()?,
            r_px_x32: r.u16()?,
            conf_x255: r.u8()?,
            methods: r.u8()?,
            flags: r.u16()?,
            frame_seq: r.u16()?,
        })
    }
}
impl IrregularRecord for AimRecord {}

/// `hr.bpm.v1` record, 8 bytes with `dt_us` (docs/16 §5.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HrBpmRecord {
    /// Heart rate in beats per minute.
    pub bpm: u16,
    /// Sensor flags (contact, energy, …).
    pub flags: u16,
}

impl FixedRecord for HrBpmRecord {
    const KIND: StreamKind = StreamKind::HrBpm;
    fn write_fields(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.bpm.to_le_bytes());
        out.extend_from_slice(&self.flags.to_le_bytes());
    }
    fn read_fields(fields: &[u8]) -> Result<Self, StreamError> {
        let mut r = Reader::new(fields);
        Ok(Self {
            bpm: r.u16()?,
            flags: r.u16()?,
        })
    }
}
impl IrregularRecord for HrBpmRecord {}

/// `hr.rr.v1` record, 8 bytes with `dt_us` (time of the beat).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HrRrRecord {
    /// RR interval in ms.
    pub rr_ms: f32,
}

impl FixedRecord for HrRrRecord {
    const KIND: StreamKind = StreamKind::HrRr;
    fn write_fields(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.rr_ms.to_le_bytes());
    }
    fn read_fields(fields: &[u8]) -> Result<Self, StreamError> {
        Ok(Self {
            rr_ms: Reader::new(fields).f32()?,
        })
    }
}
impl IrregularRecord for HrRrRecord {}

/// `resp.rate.v1` record, 12 bytes with `dt_us` (docs/16 §5.3). The last
/// two bytes are zero.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RespRateRecord {
    /// Respiration rate in breaths per minute.
    pub per_min: f32,
    /// Source and quality of the rate.
    pub flags: u16,
}

impl FixedRecord for RespRateRecord {
    const KIND: StreamKind = StreamKind::RespRate;
    fn write_fields(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.per_min.to_le_bytes());
        out.extend_from_slice(&self.flags.to_le_bytes());
        out.extend_from_slice(&[0; 2]);
    }
    fn read_fields(fields: &[u8]) -> Result<Self, StreamError> {
        let mut r = Reader::new(fields);
        let record = Self {
            per_min: r.f32()?,
            flags: r.u16()?,
        };
        if r.u16()? != 0 {
            return Err(StreamError::ReservedNotZero);
        }
        Ok(record)
    }
}
impl IrregularRecord for RespRateRecord {}

/// `audio.env.v1` sample, 2 bytes, uniform 500 Hz (docs/16 §5.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AudioEnvRecord {
    /// Envelope level after the high-pass filter, linear full scale × 65535.
    pub level: u16,
}

impl FixedRecord for AudioEnvRecord {
    const KIND: StreamKind = StreamKind::AudioEnv;
    fn write_fields(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.level.to_le_bytes());
    }
    fn read_fields(fields: &[u8]) -> Result<Self, StreamError> {
        Ok(Self {
            level: Reader::new(fields).u16()?,
        })
    }
}
impl UniformRecord for AudioEnvRecord {}

/// `imu.v1` sample, 12 bytes, uniform. Raw LSB counts; scales are in
/// `stream.meta_json` (`acc_lsb_per_g`, `gyro_lsb_per_dps`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImuRecord {
    /// Acceleration x, y, z.
    pub acc: [i16; 3],
    /// Angular rate x, y, z.
    pub gyro: [i16; 3],
}

impl FixedRecord for ImuRecord {
    const KIND: StreamKind = StreamKind::Imu;
    fn write_fields(&self, out: &mut Vec<u8>) {
        for value in self.acc.iter().chain(&self.gyro) {
            out.extend_from_slice(&value.to_le_bytes());
        }
    }
    fn read_fields(fields: &[u8]) -> Result<Self, StreamError> {
        let mut r = Reader::new(fields);
        Ok(Self {
            acc: [r.i16()?, r.i16()?, r.i16()?],
            gyro: [r.i16()?, r.i16()?, r.i16()?],
        })
    }
}
impl UniformRecord for ImuRecord {}

macro_rules! scalar_uniform {
    ($(#[$doc:meta])* $name:ident, $field:ident: $ty:ty, $read:ident, $kind:expr) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct $name {
            /// The sample value.
            pub $field: $ty,
        }
        impl FixedRecord for $name {
            const KIND: StreamKind = $kind;
            fn write_fields(&self, out: &mut Vec<u8>) {
                out.extend_from_slice(&self.$field.to_le_bytes());
            }
            fn read_fields(fields: &[u8]) -> Result<Self, StreamError> {
                Ok(Self { $field: Reader::new(fields).$read()? })
            }
        }
        impl UniformRecord for $name {}
    };
}

scalar_uniform!(
    /// `resp.v1` sample, f32 respiration signal (arbitrary units or chest
    /// expansion in mm).
    RespRecord, value: f32, f32, StreamKind::Resp
);
scalar_uniform!(
    /// `trigger.force.v1` sample, f32 force in newtons.
    TriggerForceRecord, force_n: f32, f32, StreamKind::TriggerForce
);
scalar_uniform!(
    /// `ecg.v1` sample, i16 µV.
    EcgRecord, microvolts: i16, i16, StreamKind::Ecg
);

/// Encodes one irregular chunk (docs/16 §5.2): each record is `dt_us: u32`
/// from `t0_us` followed by the fields.
pub(crate) fn encode_irregular<R: IrregularRecord>(
    t0_us: i64,
    records: &[Timed<R>],
) -> Result<Vec<u8>, StreamError> {
    let mut payload = Vec::with_capacity(records.len() * usize::from(R::KIND.record_size()));
    for timed in records {
        let dt = timed
            .t_us
            .checked_sub(t0_us)
            .and_then(|dt| u32::try_from(dt).ok())
            .ok_or(StreamError::TimeOffsetOutOfRange {
                t_us: timed.t_us,
                t0_us,
            })?;
        payload.extend_from_slice(&dt.to_le_bytes());
        timed.record.write_fields(&mut payload);
    }
    assemble(R::KIND.record_size(), records.len(), t0_us, &payload)
}

/// Decodes one uncompressed irregular chunk.
pub(crate) fn decode_irregular<R: IrregularRecord>(
    chunk: &[u8],
) -> Result<Vec<Timed<R>>, StreamError> {
    let (header, payload) = open_fixed(chunk, R::KIND)?;
    let size = usize::from(header.record_size);
    if size < 4 {
        return Err(StreamError::RecordSizeMismatch {
            kind: R::KIND.id(),
            expected: 4,
            found: header.record_size,
        });
    }
    let mut out = Vec::with_capacity(payload.len() / size);
    for bytes in payload.chunks_exact(size) {
        let mut reader = Reader::new(bytes);
        let dt = reader.u32()?;
        let t_us = header
            .t0_us
            .checked_add(i64::from(dt))
            .ok_or(StreamError::TimeOverflow)?;
        out.push(Timed {
            t_us,
            record: R::read_fields(reader.rest())?,
        });
    }
    Ok(out)
}

macro_rules! irregular_codec {
    ($($name:ty),*) => {$(
        impl TimedCodec for $name {
            const KIND: StreamKind = <$name as FixedRecord>::KIND;
            fn encode_chunk(t0_us: i64, records: &[Timed<Self>]) -> Result<Vec<u8>, StreamError> {
                encode_irregular(t0_us, records)
            }
            fn decode_chunk(chunk: &[u8]) -> Result<Vec<Timed<Self>>, StreamError> {
                decode_irregular(chunk)
            }
        }
    )*};
}
irregular_codec!(AimRecord, HrBpmRecord, HrRrRecord, RespRateRecord);

/// Encodes one uniform chunk (docs/16 §5.2): records hold only their fields;
/// record `i` is at `t0_us + round(i·1e6/rate_hz)`.
///
/// # Errors
/// [`StreamError::TooManyRecords`] beyond `u32::MAX` records.
pub fn encode_uniform_chunk<R: UniformRecord>(
    t0_us: i64,
    values: &[R],
) -> Result<Vec<u8>, StreamError> {
    let mut payload = Vec::with_capacity(values.len() * usize::from(R::KIND.record_size()));
    for value in values {
        value.write_fields(&mut payload);
    }
    assemble(R::KIND.record_size(), values.len(), t0_us, &payload)
}

/// Decodes one uncompressed uniform chunk at `rate_hz` (`stream.rate_hz`).
///
/// # Errors
/// Invalid rate, or truncated, corrupt, compressed, wrong-kind or
/// unknown-version input.
pub fn decode_uniform_chunk<R: UniformRecord>(
    chunk: &[u8],
    rate_hz: f64,
) -> Result<Vec<Timed<R>>, StreamError> {
    if !rate_hz.is_finite() || rate_hz <= 0.0 {
        return Err(StreamError::InvalidRate);
    }
    let (header, payload) = open_fixed(chunk, R::KIND)?;
    let size = usize::from(header.record_size);
    if size == 0 {
        return Err(StreamError::RecordSizeMismatch {
            kind: R::KIND.id(),
            expected: 1,
            found: 0,
        });
    }
    let mut out = Vec::with_capacity(payload.len() / size);
    for (index, bytes) in (0u64..).zip(payload.chunks_exact(size)) {
        let t_us = header
            .t0_us
            .checked_add(uniform_offset_us(index, rate_hz)?)
            .ok_or(StreamError::TimeOverflow)?;
        out.push(Timed {
            t_us,
            record: R::read_fields(bytes)?,
        });
    }
    Ok(out)
}

/// `round(index·1e6/rate_hz)` in µs (docs/16 §5.2), checked for overflow.
pub(crate) fn uniform_offset_us(index: u64, rate_hz: f64) -> Result<i64, StreamError> {
    let offset = libm::round(index as f64 * 1e6 / rate_hz);
    // 2^62 keeps the cast exact-enough and far from i64 saturation.
    if offset.is_finite() && (0.0..4.611_686_018_427_388e18).contains(&offset) {
        Ok(offset as i64)
    } else {
        Err(StreamError::TimeOverflow)
    }
}
