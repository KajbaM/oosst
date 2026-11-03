//! Pure chunk builders and multi-chunk decoding (docs/16 §5.1; FR-DATA-003).
//!
//! The writers only decide chunk boundaries and encode; persisting chunks,
//! the `storage.stream_flush_ms` timer, zstd and the `stream_chunk` row are
//! the station's job. Callers close a chunk explicitly with `flush` at an
//! episode boundary, a session pause, a calibration-version change (a chunk
//! never spans one) or when the flush timer fires.

use super::records::{encode_uniform_chunk, uniform_offset_us};
use super::{decode_uniform_chunk, StreamError, Timed, TimedCodec, UniformRecord};

/// Record limit per chunk for irregular (and CBOR) streams (docs/16 §5.1).
pub const MAX_IRREGULAR_RECORDS: usize = 512;

/// A closed chunk with the `stream_chunk` row metadata (docs/16 §4.4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EncodedChunk {
    /// Time of the first record (µs).
    pub t0_us: i64,
    /// Time of the last record (µs).
    pub t1_us: i64,
    /// Record count.
    pub n: u32,
    /// Header plus uncompressed payload.
    pub data: Vec<u8>,
}

/// Accumulates timed records (irregular or CBOR kinds) and closes a chunk
/// when the next record is `chunk_target_ms` or more after the chunk start,
/// or the chunk holds [`MAX_IRREGULAR_RECORDS`] records.
#[derive(Clone, Debug)]
pub struct ChunkWriter<R> {
    target_us: i64,
    records: Vec<Timed<R>>,
    last_t_us: Option<i64>,
}

impl<R: TimedCodec> ChunkWriter<R> {
    /// Creates a writer; pass `storage.chunk_target_ms` from the settings.
    /// The span is additionally capped so every `dt_us` fits a `u32`.
    #[must_use]
    pub fn new(chunk_target_ms: u32) -> Self {
        Self {
            target_us: (i64::from(chunk_target_ms) * 1000).min(i64::from(u32::MAX)),
            records: Vec::new(),
            last_t_us: None,
        }
    }

    /// Adds a record; returns the previous chunk if this record closed it.
    ///
    /// # Errors
    /// [`StreamError::NonMonotonicTime`] if `t_us` is earlier than the
    /// previous record (the record is not added).
    pub fn push(&mut self, timed: Timed<R>) -> Result<Option<EncodedChunk>, StreamError> {
        if let Some(previous_us) = self.last_t_us {
            if timed.t_us < previous_us {
                return Err(StreamError::NonMonotonicTime {
                    previous_us,
                    next_us: timed.t_us,
                });
            }
        }
        let full = self.records.first().is_some_and(|first| {
            timed.t_us.saturating_sub(first.t_us) >= self.target_us
                || self.records.len() >= MAX_IRREGULAR_RECORDS
        });
        let closed = if full { self.flush()? } else { None };
        self.last_t_us = Some(timed.t_us);
        self.records.push(timed);
        Ok(closed)
    }

    /// Closes the open chunk, if any.
    ///
    /// # Errors
    /// Encoding errors; the records stay pending.
    pub fn flush(&mut self) -> Result<Option<EncodedChunk>, StreamError> {
        let (Some(first), Some(last)) = (self.records.first(), self.records.last()) else {
            return Ok(None);
        };
        let (t0_us, t1_us) = (first.t_us, last.t_us);
        let data = R::encode_chunk(t0_us, &self.records)?;
        let n = u32::try_from(self.records.len()).map_err(|_| StreamError::TooManyRecords)?;
        self.records.clear();
        Ok(Some(EncodedChunk {
            t0_us,
            t1_us,
            n,
            data,
        }))
    }

    /// Records in the open chunk.
    #[must_use]
    pub fn pending(&self) -> usize {
        self.records.len()
    }
}

/// Accumulates uniform samples starting at `t_start_us` and closes a chunk
/// once the next sample is `chunk_target_ms` or more after the chunk start.
/// Chunk `t0_us` is the exact time of its first sample, so the decoded times
/// are independent of chunk boundaries whenever `1e6/rate_hz` is an integer
/// (otherwise they may differ by the ±0.5 µs rounding; Q-DATA-3).
#[derive(Clone, Debug)]
pub struct UniformChunkWriter<R> {
    t_start_us: i64,
    rate_hz: f64,
    target_us: i64,
    next_index: u64,
    chunk_start: u64,
    values: Vec<R>,
}

impl<R: UniformRecord> UniformChunkWriter<R> {
    /// Creates a writer for a stream whose sample 0 is at `t_start_us`.
    ///
    /// # Errors
    /// [`StreamError::InvalidRate`] unless `rate_hz` is finite and positive.
    pub fn new(t_start_us: i64, rate_hz: f64, chunk_target_ms: u32) -> Result<Self, StreamError> {
        if !rate_hz.is_finite() || rate_hz <= 0.0 {
            return Err(StreamError::InvalidRate);
        }
        Ok(Self {
            t_start_us,
            rate_hz,
            target_us: i64::from(chunk_target_ms) * 1000,
            next_index: 0,
            chunk_start: 0,
            values: Vec::new(),
        })
    }

    fn time_of(&self, index: u64) -> Result<i64, StreamError> {
        self.t_start_us
            .checked_add(uniform_offset_us(index, self.rate_hz)?)
            .ok_or(StreamError::TimeOverflow)
    }

    /// Adds the next sample; returns the previous chunk if this closed it.
    ///
    /// # Errors
    /// [`StreamError::TimeOverflow`] if the sample time overflows.
    pub fn push(&mut self, value: R) -> Result<Option<EncodedChunk>, StreamError> {
        let t_us = self.time_of(self.next_index)?;
        let full = !self.values.is_empty()
            && (t_us.saturating_sub(self.time_of(self.chunk_start)?) >= self.target_us
                || self.values.len() >= u32::MAX as usize);
        let closed = if full { self.flush()? } else { None };
        self.values.push(value);
        self.next_index += 1;
        Ok(closed)
    }

    /// Closes the open chunk, if any.
    ///
    /// # Errors
    /// Encoding errors; the samples stay pending.
    pub fn flush(&mut self) -> Result<Option<EncodedChunk>, StreamError> {
        if self.values.is_empty() {
            return Ok(None);
        }
        let t0_us = self.time_of(self.chunk_start)?;
        let t1_us = self.time_of(self.next_index - 1)?;
        let data = encode_uniform_chunk(t0_us, &self.values)?;
        let n = u32::try_from(self.values.len()).map_err(|_| StreamError::TooManyRecords)?;
        self.values.clear();
        self.chunk_start = self.next_index;
        Ok(Some(EncodedChunk {
            t0_us,
            t1_us,
            n,
            data,
        }))
    }
}

/// Decodes a stream's chunks in `chunk_index` order into one record list.
///
/// # Errors
/// The first chunk that fails to decode.
pub fn decode_chunks<'a, R: TimedCodec>(
    chunks: impl IntoIterator<Item = &'a [u8]>,
) -> Result<Vec<Timed<R>>, StreamError> {
    let mut out = Vec::new();
    for chunk in chunks {
        out.extend(R::decode_chunk(chunk)?);
    }
    Ok(out)
}

/// Decodes a uniform stream's chunks in `chunk_index` order.
///
/// # Errors
/// The first chunk that fails to decode.
pub fn decode_uniform_chunks<'a, R: UniformRecord>(
    chunks: impl IntoIterator<Item = &'a [u8]>,
    rate_hz: f64,
) -> Result<Vec<Timed<R>>, StreamError> {
    let mut out = Vec::new();
    for chunk in chunks {
        out.extend(decode_uniform_chunk(chunk, rate_hz)?);
    }
    Ok(out)
}
