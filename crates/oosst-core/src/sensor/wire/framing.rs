//! COBS framing on a serial port (docs/17 §7.2; FR-SEN-007).

use super::{Frame, WireError, MAX_FRAME};
use serde::Serialize;

/// Largest frame with the COBS encoding: one more byte for each 254 bytes,
/// and the first code byte.
const MAX_ENCODED: usize = MAX_FRAME + MAX_FRAME / 254 + 1;

/// Counters of a serial connection for the diagnostics (A10).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct WireCounters {
    /// Accepted frames.
    pub frames: u64,
    /// Refused parts between two zero bytes. After the port opens, the rest
    /// of a frame can be the first one.
    pub refused: u64,
    /// The refused parts with a wrong checksum.
    pub refused_checksum: u64,
    /// The refused parts with a version or a type that is not known.
    pub refused_unknown: u64,
    /// Gaps in the frame numbers.
    pub gaps: u64,
    /// Frames that these gaps have.
    pub lost_frames: u64,
}

/// Finds the frames in the bytes of a serial port.
#[derive(Clone, Debug, Default)]
pub struct FrameReader {
    buffer: Vec<u8>,
    /// The part is longer than a frame can be.
    too_long: bool,
    next_seq: Option<u32>,
    counters: WireCounters,
}

impl FrameReader {
    #[must_use]
    pub fn new() -> Self {
        Self {
            buffer: Vec::with_capacity(MAX_ENCODED),
            ..Self::default()
        }
    }

    #[must_use]
    pub fn counters(&self) -> WireCounters {
        self.counters
    }

    #[cfg(test)]
    pub(super) fn buffer_size(&self) -> usize {
        self.buffer.capacity()
    }

    /// Takes the next bytes and gives each complete frame to `on_frame`.
    pub fn push(&mut self, mut bytes: &[u8], mut on_frame: impl FnMut(Frame<'_>)) {
        while let Some(end) = bytes.iter().position(|byte| *byte == 0) {
            self.keep(&bytes[..end]);
            self.finish(&mut on_frame);
            bytes = &bytes[end + 1..];
        }
        self.keep(bytes);
    }

    fn keep(&mut self, bytes: &[u8]) {
        if self.too_long || self.buffer.len() + bytes.len() > MAX_ENCODED {
            self.too_long = true;
            self.buffer.clear();
        } else {
            self.buffer.extend_from_slice(bytes);
        }
    }

    fn finish(&mut self, on_frame: &mut impl FnMut(Frame<'_>)) {
        let too_long = std::mem::take(&mut self.too_long);
        // Two zero bytes in sequence have no frame between them.
        if self.buffer.is_empty() && !too_long {
            return;
        }
        let frame = if too_long {
            Err(WireError::Length)
        } else {
            cobs_decode(&mut self.buffer)
                .ok_or(WireError::Encoding)
                .and_then(|length| Frame::parse(&self.buffer[..length]))
        };
        match frame {
            Ok(frame) => {
                self.counters.frames += 1;
                let lost = self.next_seq.map_or(0, |next| frame.seq.wrapping_sub(next));
                // A number that goes back is a new start of the device.
                if lost > 0 && lost < 1 << 31 {
                    self.counters.gaps += 1;
                    self.counters.lost_frames += u64::from(lost);
                }
                self.next_seq = Some(frame.seq.wrapping_add(1));
                on_frame(frame);
            }
            Err(error) => {
                self.counters.refused += 1;
                match error {
                    WireError::Crc => self.counters.refused_checksum += 1,
                    WireError::Version(_) | WireError::Type(_) => {
                        self.counters.refused_unknown += 1;
                    }
                    _ => {}
                }
            }
        }
        self.buffer.clear();
    }
}

/// COBS without the zero byte at the end. The result has no zero byte.
pub(super) fn cobs_encode(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len() + bytes.len() / 254 + 2);
    let mut rest = Some(bytes);
    while let Some(part) = rest {
        let end = part.iter().take(254).position(|byte| *byte == 0);
        let length = end.unwrap_or(part.len().min(254));
        // `length` is 254 or less.
        out.push(length as u8 + 1);
        out.extend_from_slice(&part[..length]);
        rest = match end {
            Some(end) => Some(&part[end + 1..]),
            None if part.len() > length => Some(&part[length..]),
            None => None,
        };
    }
    out
}

/// Decodes in place and gives the length of the result. `None` when a code
/// byte points after the end, or for a zero byte.
pub(super) fn cobs_decode(bytes: &mut [u8]) -> Option<usize> {
    let (mut read, mut write) = (0, 0);
    while read < bytes.len() {
        let code = usize::from(bytes[read]);
        let end = read + code;
        if code == 0 || end > bytes.len() {
            return None;
        }
        bytes.copy_within(read + 1..end, write);
        write += code - 1;
        read = end;
        // `write` is always before `read`.
        if code < 255 && read < bytes.len() {
            bytes[write] = 0;
            write += 1;
        }
    }
    Some(write)
}
