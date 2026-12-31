//! The records and the stored chunks of an `aim.v1` stream (docs/16 §5).

use super::error;
use crate::history::{RecordedFrame, RecordedPoint};
use oosst_core::{
    stream::{
        decode_uniform_chunk, AimRecord, AudioEnvRecord, ChunkHeader, EncodedChunk, StreamKind,
        Timed, TimedCodec, FLAG_PAYLOAD_ZSTD,
    },
    vision::flags,
};
use rusqlite::{params, Transaction};

pub(super) const FLAG_VALID: u16 = flags::VALID;
const FLAG_REJECTED: u16 = flags::REJECTED;
/// The reason flags of a sample without a place on the target.
const REASONS: u16 = flags::SPIKE
    | flags::REJ_CONFIDENCE
    | flags::REJ_RADIUS
    | flags::REJ_JUMP
    | flags::REJ_NO_CANDIDATE;
/// Upper bound of one decompressed chunk (512 records of 28 bytes need
/// about 14 kB); larger values are corrupt.
const MAX_CHUNK_BYTES: usize = 16 << 20;

pub(super) fn record(recorded: &RecordedPoint) -> AimRecord {
    let point = &recorded.point;
    // Samples without a camera detection have no raw values. Their
    // confidence is full and their method mask is 0 (docs/16 §5.3).
    let (u_px, v_px, r_px) = recorded.raw.map_or((f32::NAN, f32::NAN, 0.0), |raw| {
        (raw.u_px, raw.v_px, raw.r_px)
    });
    AimRecord {
        x_mm: point.x_mm as f32,
        y_mm: point.y_mm as f32,
        u_px,
        v_px,
        // Fixed point r × 32; NaN gives 0 (docs/16 §5.3).
        r_px_x32: (r_px * 32.0).round() as u16,
        conf_x255: recorded.raw.map_or(255, |raw| raw.conf),
        methods: recorded.raw.map_or(0, |raw| raw.methods),
        flags: recorded
            .raw
            .map_or(FLAG_VALID, |raw| stored_flags(raw.flags) | FLAG_VALID),
        // The camera frame number, as in the interpolation record of a
        // shot. A sample without a camera has its own number.
        frame_seq: (recorded.raw.map_or(point.seq, |raw| raw.frame_seq) & 0xFFFF) as u16,
    }
}

/// The flag bits of a tracker sample without the bits of the live channel.
fn stored_flags(flags: u16) -> u16 {
    flags & !flags::RESERVED
}

/// The record of a frame that is not in a trace.
pub(super) fn frame_record(frame: &RecordedFrame) -> AimRecord {
    let raw = &frame.raw;
    let flags = stored_flags(raw.flags);
    let flags = if flags & FLAG_VALID != 0 {
        flags | flags::OFF_TRACE
    } else if flags & REASONS == 0 {
        // A record without a reason would be a break marker.
        flags | flags::REJ_NO_CANDIDATE
    } else {
        flags
    };
    let (x_mm, y_mm) = frame
        .aim_mm
        .map_or((f32::NAN, f32::NAN), |(x, y)| (x as f32, y as f32));
    AimRecord {
        x_mm,
        y_mm,
        u_px: raw.u_px,
        v_px: raw.v_px,
        r_px_x32: AimRecord::quantize_radius_px(f64::from(raw.r_px)),
        conf_x255: raw.conf,
        methods: raw.methods,
        flags,
        frame_seq: (raw.frame_seq & 0xFFFF) as u16,
    }
}

/// True for the marker of a trace break before the next sample.
pub(super) fn is_break(record: &AimRecord) -> bool {
    record.flags == FLAG_REJECTED
}

pub(super) fn break_marker(point: &RecordedPoint) -> AimRecord {
    AimRecord {
        x_mm: f32::NAN,
        y_mm: f32::NAN,
        u_px: f32::NAN,
        v_px: f32::NAN,
        r_px_x32: 0,
        conf_x255: 0,
        methods: 0,
        flags: FLAG_REJECTED,
        ..record(point)
    }
}

/// Compresses the payload of an encoded chunk (header flag bit 0).
fn pack(data: &[u8], compress: bool) -> Result<(Vec<u8>, &'static str), String> {
    if !compress {
        return Ok((data.to_vec(), "raw"));
    }
    let (mut header, payload) = ChunkHeader::parse(data).map_err(|e| format!("{e:?}"))?;
    header.flags |= FLAG_PAYLOAD_ZSTD;
    let mut out = header.to_bytes().to_vec();
    out.extend(zstd::bulk::compress(payload, 3).map_err(error)?);
    Ok((out, "zstd"))
}

/// Returns the chunk with an uncompressed payload (flag bit 0 cleared), as
/// the core decoders and REST clients expect.
pub fn unpack(data: &[u8]) -> Result<Vec<u8>, String> {
    let (mut header, payload) = ChunkHeader::parse(data).map_err(|e| format!("{e:?}"))?;
    if header.flags & FLAG_PAYLOAD_ZSTD == 0 {
        return Ok(data.to_vec());
    }
    let expected = (header.n as usize).saturating_mul(usize::from(header.record_size));
    let capacity = if header.record_size == 0 {
        MAX_CHUNK_BYTES
    } else {
        expected.min(MAX_CHUNK_BYTES)
    };
    let payload = zstd::bulk::decompress(payload, capacity)
        .map_err(|e| format!("Corrupt zstd stream chunk: {e}"))?;
    header.flags &= !FLAG_PAYLOAD_ZSTD;
    let mut out = header.to_bytes().to_vec();
    out.extend(payload);
    Ok(out)
}

pub(super) fn decode(data: &[u8]) -> Result<Vec<Timed<AimRecord>>, String> {
    AimRecord::decode_chunk(&unpack(data)?).map_err(|e| format!("Corrupt aim.v1 chunk: {e:?}"))
}

/// Checks that a stored chunk of the stream `kind` decodes (FR-DATA-005) and
/// returns the time of its first and of its last record. The views read the
/// records of `aim.v1` and `audio.env.v1`. For the other kinds, a check of
/// the header and the compression is sufficient; the two times are then the
/// start of the chunk.
pub(in crate::history) fn check_chunk(
    kind: &str,
    rate_hz: Option<f64>,
    data: &[u8],
) -> Result<(i64, i64), String> {
    let data = unpack(data)?;
    let (header, _) = ChunkHeader::parse(&data).map_err(|e| format!("{e:?}"))?;
    let last_us = if kind == StreamKind::Aim.id() {
        let records =
            AimRecord::decode_chunk(&data).map_err(|e| format!("Corrupt aim.v1 chunk: {e:?}"))?;
        records.iter().map(|record| record.t_us).max()
    } else if kind == StreamKind::AudioEnv.id() {
        let rate_hz = rate_hz.ok_or("no rate")?;
        let records = decode_uniform_chunk::<AudioEnvRecord>(&data, rate_hz)
            .map_err(|problem| problem.to_string())?;
        records.last().map(|record| record.t_us)
    } else {
        None
    };
    Ok((header.t0_us, last_us.unwrap_or(header.t0_us)))
}

pub(in crate::history) fn write_chunk(
    transaction: &Transaction<'_>,
    stream_id: &str,
    index: i64,
    chunk: &EncodedChunk,
    compress: bool,
) -> Result<(), String> {
    let (data, codec) = pack(&chunk.data, compress)?;
    transaction
        .prepare_cached(
            "INSERT INTO stream_chunk(stream_id,chunk_index,t0_us,t1_us,n,codec,calib_version_id,data)
            VALUES(?1,?2,?3,?4,?5,?6,(SELECT e.version_id FROM calibration_event e JOIN stream s
                ON s.session_id=e.session_id WHERE s.id=?1 AND e.t_us<=?3
                ORDER BY e.t_us DESC,e.rowid DESC LIMIT 1),?7)
            ON CONFLICT(stream_id,chunk_index) DO UPDATE SET
            t0_us=excluded.t0_us,t1_us=excluded.t1_us,n=excluded.n,codec=excluded.codec,data=excluded.data",
        )
        .map_err(error)?
        .execute(params![
            stream_id, index, chunk.t0_us, chunk.t1_us, chunk.n, codec, data
        ])
        .map_err(error)?;
    Ok(())
}
