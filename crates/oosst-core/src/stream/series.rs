//! The values of a stored stream in a time range, for a timeline lane
//! (FR-SEN-010, FR-EXT-004, docs/18 §1 X6).
//!
//! The decoder reads each record from the channel table of the kind, so a
//! lane needs no code for the kind. A range with more samples than the plot
//! has points gives the smallest and the largest value of each interval: a
//! short peak stays visible.

use super::channels::{Channel, ValueType};
use super::container::{open_fixed, ChunkHeader, Reader};
use super::records::uniform_offset_us;
use super::{Layout, Scale, StreamError, StreamKind};
use serde::Serialize;
use serde_json::Value;

/// Longest time between two samples of a uniform stream without a gap, in
/// periods. A new chunk can move the time by half of a period.
const GAP_PERIODS: f64 = 3.0;
/// The same limit for a stream without a rate, for example a heart rate.
const IRREGULAR_GAP_US: i64 = 5_000_000;

/// One plotted channel of a [`Series`].
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SeriesChannel {
    pub name: &'static str,
    pub unit: &'static str,
    /// Values in the unit; `None` makes a gap in the line.
    pub values: Vec<Option<f32>>,
}

/// The plotted channels of a stream (tag `plot`) in a time range.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Series {
    /// Session time of each value, µs, in ascending order.
    pub t_us: Vec<i64>,
    pub channels: Vec<SeriesChannel>,
    /// True when each pair of values is the smallest and the largest value
    /// of an interval, and not a sample.
    pub reduced: bool,
}

/// How a channel gets from the record to the plot.
struct Plotted {
    channel: &'static Channel,
    offset: usize,
    factor: f64,
}

/// The samples of `chunks` in `[from_us, to_us]`. The chunks have no
/// compression and come in the order of their numbers. `rate_hz` is the rate
/// of a uniform stream, and `meta` is the `meta_json` of the stream.
///
/// # Errors
/// A chunk that does not decode, a uniform stream without a rate, a missing
/// scale, or a kind without plotted channels of a fixed size.
pub fn series<'a>(
    kind: StreamKind,
    rate_hz: Option<f64>,
    meta: &Value,
    chunks: impl IntoIterator<Item = &'a [u8]>,
    (from_us, to_us): (i64, i64),
    max_points: usize,
) -> Result<Series, StreamError> {
    let irregular = kind.layout() == Layout::Irregular;
    let rate = match (irregular, rate_hz) {
        (true, _) => None,
        (false, Some(rate)) if rate.is_finite() && rate > 0.0 => Some(rate),
        (false, _) => return Err(StreamError::InvalidRate),
    };
    let plotted = plotted(kind, meta)?;
    let mut samples: Vec<(i64, usize)> = Vec::new();
    let mut values: Vec<f32> = Vec::new();
    for chunk in chunks {
        let (header, payload) = open_fixed(chunk, kind)?;
        let size = usize::from(header.record_size).max(1);
        for (index, record) in (0u64..).zip(payload.chunks_exact(size)) {
            let t_us = time_us(&header, record, index, rate)?;
            if t_us < from_us || t_us > to_us {
                continue;
            }
            samples.push((t_us, values.len()));
            for item in &plotted {
                let bytes = record.get(item.offset..).unwrap_or_default();
                values.push((stored(item.channel.value_type, bytes)? * item.factor) as f32);
            }
        }
    }
    // A stream has its times in order; a damaged one must not break a plot.
    samples.sort_by_key(|(t_us, _)| *t_us);
    let gap_us = rate.map_or(IRREGULAR_GAP_US, |rate| {
        libm::ceil(GAP_PERIODS * 1e6 / rate) as i64
    });
    let runs = samples.chunk_by(|a, b| b.0.saturating_sub(a.0) <= gap_us);
    // Two values for each interval.
    let intervals = (max_points / 2).max(1);
    let reduced = samples.len() > max_points.max(2);
    let step_us = if reduced {
        let first = samples.first().map_or(0, |sample| sample.0);
        let last = samples.last().map_or(0, |sample| sample.0);
        last.saturating_sub(first) / intervals as i64 + 1
    } else {
        0
    };
    let mut out = Series {
        t_us: Vec::new(),
        channels: plotted
            .iter()
            .map(|item| SeriesChannel {
                name: item.channel.name,
                unit: item.channel.unit,
                values: Vec::new(),
            })
            .collect(),
        reduced,
    };
    for (number, run) in runs.enumerate() {
        if number > 0 {
            out.push(run[0].0, |_| None);
        }
        if !reduced {
            for (t_us, at) in run {
                out.push(*t_us, |k| Some(values[at + k]));
            }
            continue;
        }
        for part in run.chunk_by(|a, b| a.0.div_euclid(step_us) == b.0.div_euclid(step_us)) {
            let (first, last) = (part[0].0, part[part.len() - 1].0);
            let pick = |k: usize, better: fn(f32, f32) -> f32| {
                part.iter().map(|(_, at)| values[at + k]).reduce(better)
            };
            out.push(first, |k| pick(k, f32::min));
            if last > first {
                out.push(last, |k| pick(k, f32::max));
            }
        }
    }
    Ok(out)
}

impl Series {
    fn push(&mut self, t_us: i64, value: impl Fn(usize) -> Option<f32>) {
        self.t_us.push(t_us);
        for (k, channel) in self.channels.iter_mut().enumerate() {
            channel.values.push(value(k).filter(|v| v.is_finite()));
        }
    }
}

/// The channels with the tag `plot`, their place in the record and their
/// factor to the unit.
fn plotted(kind: StreamKind, meta: &Value) -> Result<Vec<Plotted>, StreamError> {
    let mut offset = match kind.layout() {
        Layout::Irregular => usize::from(super::DT_US_BYTES),
        Layout::Uniform => 0,
        Layout::Cbor => return Err(StreamError::NoSeries(kind.id())),
    };
    let mut plotted = Vec::new();
    for channel in kind.channels() {
        if channel.tags.contains(&"plot") {
            let key = match channel.scale {
                Scale::PerMetaLsb { key } => key,
                Scale::Identity | Scale::Fixed { .. } => "",
            };
            let lsb = meta.get(key).and_then(Value::as_f64);
            let factor = channel
                .scale
                .apply(1.0, lsb)
                .ok_or(StreamError::MissingScale(key))?;
            plotted.push(Plotted {
                channel,
                offset,
                factor,
            });
        }
        offset += usize::from(channel.value_type.size());
    }
    if plotted.is_empty() {
        return Err(StreamError::NoSeries(kind.id()));
    }
    Ok(plotted)
}

fn time_us(
    header: &ChunkHeader,
    record: &[u8],
    index: u64,
    rate: Option<f64>,
) -> Result<i64, StreamError> {
    let offset_us = match rate {
        Some(rate) => uniform_offset_us(index, rate)?,
        None => i64::from(Reader::new(record).u32()?),
    };
    header
        .t0_us
        .checked_add(offset_us)
        .ok_or(StreamError::TimeOverflow)
}

fn stored(value_type: ValueType, bytes: &[u8]) -> Result<f64, StreamError> {
    let mut reader = Reader::new(bytes);
    Ok(match value_type {
        ValueType::U8 => reader.u8()?.into(),
        ValueType::U16 => reader.u16()?.into(),
        ValueType::I16 => reader.i16()?.into(),
        ValueType::U32 => reader.u32()?.into(),
        ValueType::U64 => u64::from_le_bytes(reader.array()?) as f64,
        ValueType::F32 => reader.f32()?.into(),
    })
}

/// Splits the answer of the chunks route (docs/17 §4.6): each chunk has its
/// length as `u32` little-endian before it.
///
/// # Errors
/// [`StreamError::Truncated`] when the data ends in a chunk.
pub fn split_chunks(data: &[u8]) -> Result<Vec<&[u8]>, StreamError> {
    let mut reader = Reader::new(data);
    let mut chunks = Vec::new();
    while !reader.rest().is_empty() {
        let length = reader.u32()? as usize;
        chunks.push(reader.take(length)?);
    }
    Ok(chunks)
}
