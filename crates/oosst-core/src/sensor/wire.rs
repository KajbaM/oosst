//! Wire protocol `oosst.sensor.v1` of microcontroller sensors (FR-SEN-007).
//! The reference for firmware authors is docs/17 §7.
//!
//! [`FrameReader`] takes the bytes of a serial port in parts of any size. It
//! finds the frames, refuses damaged ones and counts each refusal (A10). Its
//! buffer has the size of the largest frame. [`Frame::parse`] and
//! [`Frame::to_bytes`] are the frame without the COBS encoding, for a
//! transport that keeps the message borders.
//!
//! This module only reads and writes bytes. The serial port, the time
//! requests and the start of the streams are the work of the station.

mod framing;
mod message;
#[cfg(test)]
mod tests;

pub use framing::{FrameReader, WireCounters};
pub use message::{
    counts, irregular_records, uniform_records, Command, CommandAnswer, DeviceStatus, Hello,
    HelloStream, SyncAnswer,
};

use std::fmt;

/// Id of the protocol in `hello`.
pub const PROTOCOL: &str = "oosst.sensor.v1";
/// Protocol version in each frame.
pub const VERSION: u8 = 1;
/// Largest payload of a frame, bytes.
pub const MAX_PAYLOAD: usize = 1024;
const HEADER: usize = 18;
const CRC: usize = 4;
/// Largest frame without the COBS encoding.
pub const MAX_FRAME: usize = HEADER + MAX_PAYLOAD + CRC;

/// The type of a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum FrameType {
    Hello = 1,
    Data = 2,
    SyncRequest = 3,
    SyncAnswer = 4,
    Status = 5,
    Config = 6,
    ConfigAnswer = 7,
}

impl FrameType {
    fn from_code(code: u8) -> Option<Self> {
        [
            Self::Hello,
            Self::Data,
            Self::SyncRequest,
            Self::SyncAnswer,
            Self::Status,
            Self::Config,
            Self::ConfigAnswer,
        ]
        .into_iter()
        .find(|kind| *kind as u8 == code)
    }
}

/// Flag bit of a data frame: a sample is at the end of the range.
pub const FLAG_SATURATED: u8 = 1;
/// Flag bit of a data frame: the device lost samples before this frame.
pub const FLAG_LOST_BEFORE: u8 = 2;

/// One frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame<'a> {
    pub kind: FrameType,
    /// Index of the stream in `hello`; 0 when the frame is not `data`.
    pub stream: u8,
    pub flags: u8,
    /// Number of the frame; it wraps.
    pub seq: u32,
    /// Device time, µs. For `data`, the time of the first sample.
    pub t_dev_us: u64,
    pub payload: &'a [u8],
}

/// Why the station refused bytes or a message of a sensor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WireError {
    /// The COBS encoding has an error.
    Encoding,
    /// The frame is too short or too long, or its length field is wrong.
    Length,
    /// The CRC-32 is wrong.
    Crc,
    /// The protocol version is not supported.
    Version(u8),
    /// The frame type is not known.
    Type(u8),
    /// The content of a message is wrong.
    Message(String),
}

impl fmt::Display for WireError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Encoding => write!(f, "the frame encoding is damaged"),
            Self::Length => write!(f, "the frame length is wrong"),
            Self::Crc => write!(f, "the frame checksum is wrong"),
            Self::Version(version) => write!(
                f,
                "the sensor uses protocol version {version}; this station needs version {VERSION}"
            ),
            Self::Type(code) => write!(f, "unknown frame type {code}"),
            Self::Message(text) => write!(f, "{text}"),
        }
    }
}

impl std::error::Error for WireError {}

fn message(text: impl Into<String>) -> WireError {
    WireError::Message(text.into())
}

/// `N` bytes at `at`; `None` after the end.
fn array<const N: usize>(bytes: &[u8], at: usize) -> Option<[u8; N]> {
    bytes.get(at..at.checked_add(N)?)?.try_into().ok()
}

impl<'a> Frame<'a> {
    /// Reads one frame without the COBS encoding.
    ///
    /// # Errors
    /// A wrong length, checksum, version or type.
    pub fn parse(bytes: &'a [u8]) -> Result<Self, WireError> {
        let (body, crc) = bytes.split_last_chunk::<CRC>().ok_or(WireError::Length)?;
        let (header, payload) = body.split_at_checked(HEADER).ok_or(WireError::Length)?;
        if payload.len() > MAX_PAYLOAD {
            return Err(WireError::Length);
        }
        // The checksum comes first: a damaged frame must not look like a
        // frame of another version.
        if crc32(body) != u32::from_le_bytes(*crc) {
            return Err(WireError::Crc);
        }
        if header[1] != VERSION {
            return Err(WireError::Version(header[1]));
        }
        let length = array(header, 16).map(u16::from_le_bytes);
        if length.map(usize::from) != Some(payload.len()) {
            return Err(WireError::Length);
        }
        Ok(Self {
            kind: FrameType::from_code(header[0]).ok_or(WireError::Type(header[0]))?,
            stream: header[2],
            flags: header[3],
            seq: array(header, 4).map_or(0, u32::from_le_bytes),
            t_dev_us: array(header, 8).map_or(0, u64::from_le_bytes),
            payload,
        })
    }

    /// The frame without the COBS encoding.
    ///
    /// # Errors
    /// [`WireError::Length`] for a payload above [`MAX_PAYLOAD`].
    pub fn to_bytes(&self) -> Result<Vec<u8>, WireError> {
        let length = u16::try_from(self.payload.len()).map_err(|_| WireError::Length)?;
        if self.payload.len() > MAX_PAYLOAD {
            return Err(WireError::Length);
        }
        let mut out = Vec::with_capacity(HEADER + self.payload.len() + CRC);
        out.extend_from_slice(&[self.kind as u8, VERSION, self.stream, self.flags]);
        out.extend_from_slice(&self.seq.to_le_bytes());
        out.extend_from_slice(&self.t_dev_us.to_le_bytes());
        out.extend_from_slice(&length.to_le_bytes());
        out.extend_from_slice(self.payload);
        let crc = crc32(&out);
        out.extend_from_slice(&crc.to_le_bytes());
        Ok(out)
    }

    /// The frame for a serial port: COBS and one zero byte at the end.
    ///
    /// # Errors
    /// [`WireError::Length`] for a payload above [`MAX_PAYLOAD`].
    pub fn to_serial(&self) -> Result<Vec<u8>, WireError> {
        let mut out = framing::cobs_encode(&self.to_bytes()?);
        out.push(0);
        Ok(out)
    }
}

const fn crc_table() -> [u32; 256] {
    let mut table = [0; 256];
    let mut index = 0;
    while index < 256 {
        let mut value = index as u32;
        let mut bit = 0;
        while bit < 8 {
            value = (value >> 1) ^ if value & 1 == 1 { 0xEDB8_8320 } else { 0 };
            bit += 1;
        }
        table[index] = value;
        index += 1;
    }
    table
}

static CRC_TABLE: [u32; 256] = crc_table();

/// CRC-32 (IEEE 802.3), as in Ethernet and ZIP.
#[must_use]
pub fn crc32(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(!0, |crc, byte| {
        (crc >> 8) ^ CRC_TABLE[usize::from(crc as u8 ^ byte)]
    })
}
