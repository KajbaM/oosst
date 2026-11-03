//! The 32-byte chunk container header (docs/16 §5.1; FR-DATA-003, NFR-DATA-002).

use super::{StreamError, StreamKind};
use crate::settings::Compression;

/// Chunk magic `OSC1`.
pub const MAGIC: [u8; 4] = *b"OSC1";
/// The only container version this build reads and writes (A12).
pub const CONTAINER_VERSION: u16 = 1;
/// Header size in bytes.
pub const HEADER_SIZE: usize = 32;
/// Flag bit 0: the payload is zstd-compressed (applied by the station).
pub const FLAG_PAYLOAD_ZSTD: u32 = 1;
const KNOWN_FLAGS: u32 = FLAG_PAYLOAD_ZSTD;

/// Decoded chunk header (docs/16 §5.1). All fields little-endian on disk:
/// magic (4), version u16, `record_size` u16, n u32, flags u32, `t0_us` i64,
/// reserved u64 (0).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChunkHeader {
    /// Bytes per record (0 for CBOR).
    pub record_size: u16,
    /// Record count.
    pub n: u32,
    /// Flag bits ([`FLAG_PAYLOAD_ZSTD`]).
    pub flags: u32,
    /// Chunk start time on the session clock (µs).
    pub t0_us: i64,
}

impl ChunkHeader {
    /// Serialises the header (version [`CONTAINER_VERSION`], reserved 0).
    #[must_use]
    pub fn to_bytes(&self) -> [u8; HEADER_SIZE] {
        let mut out = [0u8; HEADER_SIZE];
        out[0..4].copy_from_slice(&MAGIC);
        out[4..6].copy_from_slice(&CONTAINER_VERSION.to_le_bytes());
        out[6..8].copy_from_slice(&self.record_size.to_le_bytes());
        out[8..12].copy_from_slice(&self.n.to_le_bytes());
        out[12..16].copy_from_slice(&self.flags.to_le_bytes());
        out[16..24].copy_from_slice(&self.t0_us.to_le_bytes());
        out
    }

    /// Parses and validates a header, returning it with the payload bytes.
    /// Compressed chunks parse successfully so the station adapter can
    /// decompress the payload.
    ///
    /// # Errors
    /// Truncated input, bad magic, unknown version or flags, or a non-zero
    /// reserved field (NFR-DATA-002: newer data is rejected clearly).
    pub fn parse(chunk: &[u8]) -> Result<(Self, &[u8]), StreamError> {
        let mut reader = Reader::new(chunk);
        let magic = reader.array::<4>()?;
        if magic != MAGIC {
            return Err(StreamError::BadMagic(magic));
        }
        let version = reader.u16()?;
        if version != CONTAINER_VERSION {
            return Err(StreamError::UnsupportedVersion(version));
        }
        let record_size = reader.u16()?;
        let n = reader.u32()?;
        let flags = reader.u32()?;
        if flags & !KNOWN_FLAGS != 0 {
            return Err(StreamError::UnknownFlags(flags & !KNOWN_FLAGS));
        }
        let t0_us = reader.i64()?;
        if reader.array::<8>()? != [0; 8] {
            return Err(StreamError::ReservedNotZero);
        }
        let header = Self {
            record_size,
            n,
            flags,
            t0_us,
        };
        Ok((header, reader.rest()))
    }

    /// How the payload is stored, mapped onto the `storage.compress` setting.
    #[must_use]
    pub fn compression(&self) -> Compression {
        if self.flags & FLAG_PAYLOAD_ZSTD == 0 {
            Compression::None
        } else {
            Compression::Zstd
        }
    }
}

/// Builds a full uncompressed chunk from a header and payload.
pub(crate) fn assemble(
    record_size: u16,
    n: usize,
    t0_us: i64,
    payload: &[u8],
) -> Result<Vec<u8>, StreamError> {
    let n = u32::try_from(n).map_err(|_| StreamError::TooManyRecords)?;
    let header = ChunkHeader {
        record_size,
        n,
        flags: 0,
        t0_us,
    };
    let mut out = Vec::with_capacity(HEADER_SIZE + payload.len());
    out.extend_from_slice(&header.to_bytes());
    out.extend_from_slice(payload);
    Ok(out)
}

/// Parses an uncompressed chunk of `kind` with fixed-size records and checks
/// the record size and payload length.
pub(crate) fn open_fixed(
    chunk: &[u8],
    kind: StreamKind,
) -> Result<(ChunkHeader, &[u8]), StreamError> {
    let (header, payload) = open_uncompressed(chunk, kind)?;
    let expected = u64::from(header.n) * u64::from(header.record_size);
    let found = payload.len() as u64;
    if expected != found {
        return Err(StreamError::PayloadLength { expected, found });
    }
    Ok((header, payload))
}

/// Parses an uncompressed chunk of `kind` and checks its record size.
pub(crate) fn open_uncompressed(
    chunk: &[u8],
    kind: StreamKind,
) -> Result<(ChunkHeader, &[u8]), StreamError> {
    let (header, payload) = ChunkHeader::parse(chunk)?;
    if header.compression() != Compression::None {
        return Err(StreamError::CompressedPayload);
    }
    if header.record_size != kind.record_size() {
        return Err(StreamError::RecordSizeMismatch {
            kind: kind.id(),
            expected: kind.record_size(),
            found: header.record_size,
        });
    }
    Ok((header, payload))
}

/// Bounds-checked little-endian reader; never panics.
pub(crate) struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    pub(crate) fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, pos: 0 }
    }

    pub(crate) fn pos(&self) -> usize {
        self.pos
    }

    pub(crate) fn rest(&self) -> &'a [u8] {
        self.bytes.get(self.pos..).unwrap_or_default()
    }

    pub(crate) fn take(&mut self, len: usize) -> Result<&'a [u8], StreamError> {
        let slice = self
            .pos
            .checked_add(len)
            .and_then(|end| self.bytes.get(self.pos..end))
            .ok_or(StreamError::Truncated {
                offset: self.pos,
                needed: len,
            })?;
        self.pos += len;
        Ok(slice)
    }

    pub(crate) fn array<const N: usize>(&mut self) -> Result<[u8; N], StreamError> {
        let mut out = [0u8; N];
        out.copy_from_slice(self.take(N)?);
        Ok(out)
    }

    pub(crate) fn u8(&mut self) -> Result<u8, StreamError> {
        Ok(self.array::<1>()?[0])
    }

    pub(crate) fn u16(&mut self) -> Result<u16, StreamError> {
        self.array().map(u16::from_le_bytes)
    }

    pub(crate) fn i16(&mut self) -> Result<i16, StreamError> {
        self.array().map(i16::from_le_bytes)
    }

    pub(crate) fn u32(&mut self) -> Result<u32, StreamError> {
        self.array().map(u32::from_le_bytes)
    }

    pub(crate) fn i64(&mut self) -> Result<i64, StreamError> {
        self.array().map(i64::from_le_bytes)
    }

    pub(crate) fn f32(&mut self) -> Result<f32, StreamError> {
        self.array().map(f32::from_le_bytes)
    }
}
