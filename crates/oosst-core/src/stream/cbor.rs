//! `sys.perf.v1`: the CBOR layout (docs/16 §5.2–§5.3; FR-DATA-003).
//!
//! The payload is a definite-length CBOR array of `n` maps with text keys.
//! CBOR itself is big-endian (RFC 8949); only the container header is
//! little-endian. The writer emits a fixed key order (`t`, `cap_fps`,
//! `proc_fps`, `drop`, `cpu`, `lat_ms_p50`, `lat_ms_p95`, `temp`), unsigned
//! integers in their shortest form and floats as float32 (A8), so output is
//! deterministic. The reader accepts any key order, float16/32/64 or integer
//! numbers, `null` for `temp`, and skips unknown keys (forward compatible).
//! Indefinite lengths, duplicate keys and non-text keys are rejected.

use super::container::{assemble, open_uncompressed, Reader};
use super::{StreamError, StreamKind, Timed, TimedCodec};

/// Nesting limit when skipping unknown values, so hostile input cannot
/// exhaust the stack.
const MAX_DEPTH: u32 = 16;

/// `sys.perf.v1` diagnostics record (1 Hz; docs/16 §5.3). Field types and
/// units are pinned in docs/16 §5.3 (Q-DATA-2 in docs/21).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SysPerfRecord {
    /// Camera capture rate (frames/s).
    pub cap_fps: f32,
    /// Vision processing rate (frames/s).
    pub proc_fps: f32,
    /// Dropped frames since the session started (cumulative count).
    pub drop: u64,
    /// Station process CPU use, percent of one core.
    pub cpu: f32,
    /// Capture-to-publish latency, median (ms).
    pub lat_ms_p50: f32,
    /// Capture-to-publish latency, 95th percentile (ms).
    pub lat_ms_p95: f32,
    /// Optional CPU temperature (°C).
    pub temp: Option<f32>,
}

impl TimedCodec for SysPerfRecord {
    const KIND: StreamKind = StreamKind::SysPerf;

    fn encode_chunk(t0_us: i64, records: &[Timed<Self>]) -> Result<Vec<u8>, StreamError> {
        let mut payload = Vec::new();
        head(&mut payload, 4, records.len() as u64);
        for timed in records {
            let offset = timed
                .t_us
                .checked_sub(t0_us)
                .and_then(|dt| u64::try_from(dt).ok())
                .ok_or(StreamError::TimeOffsetOutOfRange {
                    t_us: timed.t_us,
                    t0_us,
                })?;
            let record = &timed.record;
            head(&mut payload, 5, 7 + u64::from(record.temp.is_some()));
            text(&mut payload, "t");
            head(&mut payload, 0, offset);
            float_entry(&mut payload, "cap_fps", record.cap_fps);
            float_entry(&mut payload, "proc_fps", record.proc_fps);
            text(&mut payload, "drop");
            head(&mut payload, 0, record.drop);
            float_entry(&mut payload, "cpu", record.cpu);
            float_entry(&mut payload, "lat_ms_p50", record.lat_ms_p50);
            float_entry(&mut payload, "lat_ms_p95", record.lat_ms_p95);
            if let Some(temp) = record.temp {
                float_entry(&mut payload, "temp", temp);
            }
        }
        assemble(Self::KIND.record_size(), records.len(), t0_us, &payload)
    }

    fn decode_chunk(chunk: &[u8]) -> Result<Vec<Timed<Self>>, StreamError> {
        let (header, payload) = open_uncompressed(chunk, Self::KIND)?;
        let mut cbor = Cbor {
            reader: Reader::new(payload),
        };
        let count = cbor.expect(4, "expected an array of records")?;
        if count != u64::from(header.n) {
            return Err(cbor.error("array length differs from the header record count"));
        }
        let mut out = Vec::new();
        for _ in 0..count {
            out.push(cbor.record(header.t0_us)?);
        }
        if !cbor.reader.rest().is_empty() {
            return Err(cbor.error("trailing bytes after the record array"));
        }
        Ok(out)
    }
}

fn head(out: &mut Vec<u8>, major: u8, value: u64) {
    let major = major << 5;
    if value < 24 {
        out.push(major | value as u8);
    } else if let Ok(v) = u8::try_from(value) {
        out.extend_from_slice(&[major | 24, v]);
    } else if let Ok(v) = u16::try_from(value) {
        out.push(major | 25);
        out.extend_from_slice(&v.to_be_bytes());
    } else if let Ok(v) = u32::try_from(value) {
        out.push(major | 26);
        out.extend_from_slice(&v.to_be_bytes());
    } else {
        out.push(major | 27);
        out.extend_from_slice(&value.to_be_bytes());
    }
}

fn text(out: &mut Vec<u8>, key: &str) {
    head(out, 3, key.len() as u64);
    out.extend_from_slice(key.as_bytes());
}

fn float_entry(out: &mut Vec<u8>, key: &str, value: f32) {
    text(out, key);
    out.push(0xFA);
    out.extend_from_slice(&value.to_be_bytes());
}

/// Converts IEEE-754 binary16 bits to f32 exactly.
fn f16_to_f32(half: u16) -> f32 {
    let sign = u32::from(half >> 15) << 31;
    let exponent = u32::from((half >> 10) & 0x1F);
    let mantissa = u32::from(half & 0x3FF);
    match exponent {
        0 => {
            // Subnormal: mantissa × 2^-24 (exact in f32).
            let magnitude = mantissa as f32 / 16_777_216.0;
            if sign == 0 {
                magnitude
            } else {
                -magnitude
            }
        }
        31 => f32::from_bits(sign | 0x7F80_0000 | (mantissa << 13)),
        _ => f32::from_bits(sign | ((exponent + 112) << 23) | (mantissa << 13)),
    }
}

struct Cbor<'a> {
    reader: Reader<'a>,
}

impl<'a> Cbor<'a> {
    fn error(&self, reason: &'static str) -> StreamError {
        StreamError::Cbor {
            offset: self.reader.pos(),
            reason,
        }
    }

    /// Reads an initial byte and its argument: (major type, additional
    /// info, argument). Floats return their raw bits as the argument.
    fn head(&mut self) -> Result<(u8, u8, u64), StreamError> {
        let initial = self.reader.u8()?;
        let (major, info) = (initial >> 5, initial & 0x1F);
        let argument = match info {
            0..=23 => u64::from(info),
            24 => u64::from(self.reader.u8()?),
            25 => u64::from(u16::from_be_bytes(self.reader.array()?)),
            26 => u64::from(u32::from_be_bytes(self.reader.array()?)),
            27 => u64::from_be_bytes(self.reader.array()?),
            _ => return Err(self.error("indefinite length or reserved additional info")),
        };
        Ok((major, info, argument))
    }

    fn expect(&mut self, major: u8, reason: &'static str) -> Result<u64, StreamError> {
        match self.head()? {
            (found, _, argument) if found == major => Ok(argument),
            _ => Err(self.error(reason)),
        }
    }

    fn take(&mut self, len: u64) -> Result<&'a [u8], StreamError> {
        let len = usize::try_from(len).map_err(|_| self.error("length does not fit memory"))?;
        self.reader.take(len)
    }

    /// Reads a number as f32; `Ok(None)` for `null`.
    fn number(&mut self) -> Result<Option<f32>, StreamError> {
        let value = match self.head()? {
            (0, _, n) => n as f32,
            (1, _, n) => (-1.0 - n as f64) as f32,
            (7, 22, _) => return Ok(None),
            (7, 25, bits) => f16_to_f32(bits as u16),
            (7, 26, bits) => f32::from_bits(bits as u32),
            (7, 27, bits) => f64::from_bits(bits) as f32,
            _ => return Err(self.error("expected a number")),
        };
        Ok(Some(value))
    }

    fn required_number(&mut self) -> Result<f32, StreamError> {
        self.number()?
            .ok_or(self.error("expected a number, found null"))
    }

    fn skip(&mut self, depth: u32) -> Result<(), StreamError> {
        if depth > MAX_DEPTH {
            return Err(self.error("nesting too deep"));
        }
        let (major, _, argument) = self.head()?;
        match major {
            2 | 3 => {
                self.take(argument)?;
            }
            4 | 5 => {
                let items = if major == 5 { 2 } else { 1 };
                for _ in 0..argument {
                    for _ in 0..items {
                        self.skip(depth + 1)?;
                    }
                }
            }
            6 => self.skip(depth + 1)?,
            _ => {}
        }
        Ok(())
    }

    fn record(&mut self, t0_us: i64) -> Result<Timed<SysPerfRecord>, StreamError> {
        let entries = self.expect(5, "expected a record map")?;
        let mut t = None;
        let mut floats: [Option<f32>; 5] = [None; 5];
        let mut drop = None;
        let mut temp = None;
        for _ in 0..entries {
            let key_len = self.expect(3, "map key is not a text string")?;
            let key = self.take(key_len)?;
            let duplicate = match key {
                b"t" => set(&mut t, self.expect(0, "t is not an unsigned integer")?),
                b"drop" => set(
                    &mut drop,
                    self.expect(0, "drop is not an unsigned integer")?,
                ),
                b"temp" => set(&mut temp, self.number()?),
                _ => match FLOAT_KEYS.iter().position(|name| name.as_bytes() == key) {
                    Some(index) => set(&mut floats[index], self.required_number()?),
                    None => {
                        self.skip(0)?;
                        false
                    }
                },
            };
            if duplicate {
                return Err(self.error("duplicate map key"));
            }
        }
        let offset = t.ok_or(StreamError::MissingField("t"))?;
        let t_us = i64::try_from(offset)
            .ok()
            .and_then(|offset| t0_us.checked_add(offset))
            .ok_or(StreamError::TimeOverflow)?;
        let [cap_fps, proc_fps, cpu, lat_ms_p50, lat_ms_p95] = floats;
        let field = |value: Option<f32>, name| value.ok_or(StreamError::MissingField(name));
        Ok(Timed {
            t_us,
            record: SysPerfRecord {
                cap_fps: field(cap_fps, FLOAT_KEYS[0])?,
                proc_fps: field(proc_fps, FLOAT_KEYS[1])?,
                drop: drop.ok_or(StreamError::MissingField("drop"))?,
                cpu: field(cpu, FLOAT_KEYS[2])?,
                lat_ms_p50: field(lat_ms_p50, FLOAT_KEYS[3])?,
                lat_ms_p95: field(lat_ms_p95, FLOAT_KEYS[4])?,
                temp: temp.flatten(),
            },
        })
    }
}

const FLOAT_KEYS: [&str; 5] = ["cap_fps", "proc_fps", "cpu", "lat_ms_p50", "lat_ms_p95"];

/// Stores `value` in an empty slot; returns `true` if the slot was taken.
fn set<T>(slot: &mut Option<T>, value: T) -> bool {
    let duplicate = slot.is_some();
    *slot = Some(value);
    duplicate
}
