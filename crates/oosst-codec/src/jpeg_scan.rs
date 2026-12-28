//! The image data of a camera JPEG (FR-CAP-004, docs/08 §2).
//!
//! A camera frame can lose a USB packet and keep its end marker. The decoder
//! can then fill the missing blocks and give no error. [`image_data`] makes
//! sure that a loss is found:
//!
//! - A frame without restart markers has its end marker directly after the
//!   data. In its strict mode, the decoder reaches this marker too early
//!   after a loss and gives an error. So the frame needs one decode only.
//! - In a frame with restart markers, the decoder continues at the next
//!   marker also after a loss. So this module reads the Huffman codes of
//!   each restart interval and counts the blocks. It does not calculate
//!   pixels. A frame without an end marker gets the same check.

/// The Huffman tables of ITU-T T.81 §K.3.3 as the content of a DHT segment.
/// A Motion JPEG frame can omit its tables and then uses these.
const STANDARD_TABLES: [u8; 416] = [
    0x00, 0x00, 0x01, 0x05, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B, 0x01, 0x00, 0x03,
    0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01,
    0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B, 0x10, 0x00, 0x02, 0x01, 0x03, 0x03,
    0x02, 0x04, 0x03, 0x05, 0x05, 0x04, 0x04, 0x00, 0x00, 0x01, 0x7D, 0x01, 0x02, 0x03, 0x00, 0x04,
    0x11, 0x05, 0x12, 0x21, 0x31, 0x41, 0x06, 0x13, 0x51, 0x61, 0x07, 0x22, 0x71, 0x14, 0x32, 0x81,
    0x91, 0xA1, 0x08, 0x23, 0x42, 0xB1, 0xC1, 0x15, 0x52, 0xD1, 0xF0, 0x24, 0x33, 0x62, 0x72, 0x82,
    0x09, 0x0A, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x34, 0x35, 0x36,
    0x37, 0x38, 0x39, 0x3A, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4A, 0x53, 0x54, 0x55, 0x56,
    0x57, 0x58, 0x59, 0x5A, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6A, 0x73, 0x74, 0x75, 0x76,
    0x77, 0x78, 0x79, 0x7A, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8A, 0x92, 0x93, 0x94, 0x95,
    0x96, 0x97, 0x98, 0x99, 0x9A, 0xA2, 0xA3, 0xA4, 0xA5, 0xA6, 0xA7, 0xA8, 0xA9, 0xAA, 0xB2, 0xB3,
    0xB4, 0xB5, 0xB6, 0xB7, 0xB8, 0xB9, 0xBA, 0xC2, 0xC3, 0xC4, 0xC5, 0xC6, 0xC7, 0xC8, 0xC9, 0xCA,
    0xD2, 0xD3, 0xD4, 0xD5, 0xD6, 0xD7, 0xD8, 0xD9, 0xDA, 0xE1, 0xE2, 0xE3, 0xE4, 0xE5, 0xE6, 0xE7,
    0xE8, 0xE9, 0xEA, 0xF1, 0xF2, 0xF3, 0xF4, 0xF5, 0xF6, 0xF7, 0xF8, 0xF9, 0xFA, 0x11, 0x00, 0x02,
    0x01, 0x02, 0x04, 0x04, 0x03, 0x04, 0x07, 0x05, 0x04, 0x04, 0x00, 0x01, 0x02, 0x77, 0x00, 0x01,
    0x02, 0x03, 0x11, 0x04, 0x05, 0x21, 0x31, 0x06, 0x12, 0x41, 0x51, 0x07, 0x61, 0x71, 0x13, 0x22,
    0x32, 0x81, 0x08, 0x14, 0x42, 0x91, 0xA1, 0xB1, 0xC1, 0x09, 0x23, 0x33, 0x52, 0xF0, 0x15, 0x62,
    0x72, 0xD1, 0x0A, 0x16, 0x24, 0x34, 0xE1, 0x25, 0xF1, 0x17, 0x18, 0x19, 0x1A, 0x26, 0x27, 0x28,
    0x29, 0x2A, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3A, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4A,
    0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5A, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6A,
    0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7A, 0x82, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89,
    0x8A, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9A, 0xA2, 0xA3, 0xA4, 0xA5, 0xA6, 0xA7,
    0xA8, 0xA9, 0xAA, 0xB2, 0xB3, 0xB4, 0xB5, 0xB6, 0xB7, 0xB8, 0xB9, 0xBA, 0xC2, 0xC3, 0xC4, 0xC5,
    0xC6, 0xC7, 0xC8, 0xC9, 0xCA, 0xD2, 0xD3, 0xD4, 0xD5, 0xD6, 0xD7, 0xD8, 0xD9, 0xDA, 0xE2, 0xE3,
    0xE4, 0xE5, 0xE6, 0xE7, 0xE8, 0xE9, 0xEA, 0xF2, 0xF3, 0xF4, 0xF5, 0xF6, 0xF7, 0xF8, 0xF9, 0xFA,
];

const LOST: &str = "the image data is not complete";

/// What the decoder gets.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ImageData<'a> {
    pub bytes: &'a [u8],
    /// Each block of the image is in `bytes`. The decoder does not have to
    /// check this again.
    pub complete: bool,
}

/// The part of the frame `jpeg` for the decoder. An error means that the
/// frame lost image data. The decoder refuses a frame without usable
/// headers, so such a frame stays as it is.
pub(crate) fn image_data(jpeg: &[u8]) -> Result<ImageData<'_>, String> {
    let whole = ImageData {
        bytes: jpeg,
        complete: false,
    };
    let Some(headers) = Headers::read(jpeg) else {
        return Ok(whole);
    };
    if headers.progressive {
        return Ok(whole);
    }
    let Some(scan) = headers.scan() else {
        return Ok(whole);
    };
    if headers.restart_interval == 0 {
        if let Some((at, _)) = markers(jpeg, headers.data).find(|(_, marker)| *marker == EOI) {
            return Ok(ImageData {
                bytes: &jpeg[..at + 2],
                complete: false,
            });
        }
    }
    let end = scan.check(jpeg).ok_or(LOST)?;
    Ok(ImageData {
        bytes: &jpeg[..end],
        complete: true,
    })
}

/// The part of the frame `jpeg` for the decoder when all its blocks are
/// there. The strict mode of the decoder can refuse a complete frame, for
/// example for unusual bytes before its end marker. This check is slower
/// than [`image_data`], so use it only for a refused frame.
pub(crate) fn complete(jpeg: &[u8]) -> Option<&[u8]> {
    let headers = Headers::read(jpeg).filter(|headers| !headers.progressive)?;
    let end = headers.scan()?.check(jpeg)?;
    Some(&jpeg[..end])
}

const EOI: u8 = 0xD9;
const RST0: u8 = 0xD0;

/// The markers of the image data from `from`: the position of the `FF` byte
/// and the marker. A `FF 00` pair is a data byte and no marker.
fn markers(jpeg: &[u8], from: usize) -> impl Iterator<Item = (usize, u8)> + '_ {
    let mut next = from;
    std::iter::from_fn(move || loop {
        let at = next + memchr::memchr(0xFF, jpeg.get(next..)?)?;
        match *jpeg.get(at + 1)? {
            0 => next = at + 2,
            0xFF => next = at + 1,
            marker => {
                next = at + 2;
                return Some((at, marker));
            }
        }
    })
}

/// The length of a frame without an end marker and without the zeros after
/// its data. One zero stays, because it can be a part of the data.
fn without_padding(jpeg: &[u8]) -> usize {
    let data = jpeg.iter().rposition(|byte| *byte != 0);
    data.map_or(0, |last| jpeg.len().min(last + 2))
}

#[derive(Clone, Copy, Default)]
struct Component {
    id: u8,
    /// Blocks of the component in one MCU.
    blocks: u8,
    dc: u8,
    ac: u8,
}

/// The slot of the Huffman table `number` of the class 0 (DC) or 1 (AC).
fn table_slot(class: u8, number: u8) -> Option<usize> {
    (class < 2 && number < 4).then(|| usize::from(class * 4 + number))
}

/// The code counts and the values of the Huffman table in each slot.
type Tables<'a> = [Option<(&'a [u8], &'a [u8])>; 8];

/// Reads the content of a DHT segment into `tables`.
fn read_tables<'a>(tables: &mut Tables<'a>, mut segment: &'a [u8]) -> Option<()> {
    while let [slot, rest @ ..] = segment {
        let counts = rest.get(..16)?;
        let size = counts
            .iter()
            .map(|count| usize::from(*count))
            .sum::<usize>();
        let values = rest.get(16..16 + size)?;
        tables[table_slot(slot >> 4, slot & 15)?] = Some((counts, values));
        segment = &rest[16 + size..];
    }
    Some(())
}

/// The headers of a frame up to its first scan.
struct Headers<'a> {
    progressive: bool,
    width: usize,
    height: usize,
    /// The largest sampling factors.
    sampling: (u8, u8),
    components: [Component; 4],
    count: usize,
    /// The first scan has all the components.
    interleaved: bool,
    /// MCUs between two restart markers, 0 for none.
    restart_interval: usize,
    tables: Tables<'a>,
    /// The position of the image data.
    data: usize,
}

impl<'a> Headers<'a> {
    fn read(jpeg: &'a [u8]) -> Option<Self> {
        let mut headers = Self {
            progressive: false,
            width: 0,
            height: 0,
            sampling: (0, 0),
            components: [Component::default(); 4],
            count: 0,
            interleaved: false,
            restart_interval: 0,
            tables: [None; 8],
            data: 0,
        };
        let mut from = 0;
        loop {
            let (at, marker) = markers(jpeg, from).next()?;
            from = at + 2;
            // The markers without a segment.
            if matches!(marker, 0x01 | RST0..=0xD8) {
                continue;
            }
            let length = usize::from(u16::from_be_bytes([*jpeg.get(from)?, *jpeg.get(from + 1)?]));
            let segment = jpeg.get(from + 2..from + length)?;
            from += length;
            match marker {
                0xC0..=0xC2 => {
                    headers.progressive = marker == 0xC2;
                    headers.frame(segment)?;
                }
                0xC4 => read_tables(&mut headers.tables, segment)?,
                0xDD => {
                    let interval = [*segment.first()?, *segment.get(1)?];
                    headers.restart_interval = usize::from(u16::from_be_bytes(interval));
                }
                0xDA => {
                    headers.first_scan(segment)?;
                    headers.data = from;
                    return Some(headers);
                }
                EOI => return None,
                _ => {}
            }
        }
    }

    fn frame(&mut self, segment: &[u8]) -> Option<()> {
        let [_, h1, h0, w1, w0, count, components @ ..] = segment else {
            return None;
        };
        self.height = usize::from(u16::from_be_bytes([*h1, *h0]));
        self.width = usize::from(u16::from_be_bytes([*w1, *w0]));
        self.count = usize::from(*count);
        if self.width == 0 || self.height == 0 || !(1..=4).contains(&self.count) {
            return None;
        }
        self.sampling = (0, 0);
        for index in 0..self.count {
            let [id, factors, _] = components.get(index * 3..index * 3 + 3)? else {
                return None;
            };
            let (across, down) = (factors >> 4, factors & 15);
            if !(1..=4).contains(&across) || !(1..=4).contains(&down) {
                return None;
            }
            self.sampling = (self.sampling.0.max(across), self.sampling.1.max(down));
            self.components[index] = Component {
                id: *id,
                blocks: across * down,
                ..Component::default()
            };
        }
        Some(())
    }

    fn first_scan(&mut self, segment: &[u8]) -> Option<()> {
        let (count, scan) = segment.split_first()?;
        self.interleaved = self.count > 0 && usize::from(*count) == self.count;
        for index in 0..usize::from(*count).min(self.count) {
            let [id, tables] = scan.get(index * 2..index * 2 + 2)? else {
                return None;
            };
            self.interleaved &= self.components[index].id == *id;
            self.components[index].dc = tables >> 4;
            self.components[index].ac = tables & 15;
        }
        Some(())
    }

    /// The scan for [`Scan::check`], or `None` when each component has its
    /// own scan or a table is not correct.
    fn scan(&self) -> Option<Scan> {
        if !self.interleaved {
            return None;
        }
        let (mut across, mut down) = (
            8 * usize::from(self.sampling.0),
            8 * usize::from(self.sampling.1),
        );
        if self.count == 1 {
            // The MCU of one component is always one block.
            (across, down) = (8, 8);
        }
        let mut sources: Tables<'_> = [None; 8];
        read_tables(&mut sources, &STANDARD_TABLES)?;
        for (source, own) in sources.iter_mut().zip(self.tables) {
            *source = own.or(*source);
        }
        let mut parts = [(0, 0, 0); 4];
        let mut tables = std::array::from_fn(|_| None);
        for (part, component) in parts.iter_mut().zip(&self.components[..self.count]) {
            let (dc, ac) = (table_slot(0, component.dc)?, table_slot(1, component.ac)?);
            for slot in [dc, ac] {
                let (counts, values) = sources[slot]?;
                if tables[slot].is_none() {
                    tables[slot] = Some(Table::new(slot >= 4, counts, values)?);
                }
            }
            let blocks = if self.count == 1 { 1 } else { component.blocks };
            *part = (blocks, dc, ac);
        }
        let mcus = self.width.div_ceil(across) * self.height.div_ceil(down);
        Some(Scan {
            data: self.data,
            mcus,
            restart_interval: match self.restart_interval {
                0 => mcus,
                interval => interval,
            },
            parts,
            count: self.count,
            tables,
        })
    }
}

/// The scan of a frame with all components in one scan.
struct Scan {
    data: usize,
    mcus: usize,
    /// MCUs between two restart markers; `mcus` for a frame without them.
    restart_interval: usize,
    /// Blocks in an MCU, and the slots of the DC and the AC table.
    parts: [(u8, usize, usize); 4],
    count: usize,
    tables: [Option<Table>; 8],
}

impl Scan {
    /// The end of the frame, with its end marker, or `None` when a part of
    /// the image data is missing.
    fn check(&self, jpeg: &[u8]) -> Option<usize> {
        let intervals = self.mcus.div_ceil(self.restart_interval);
        let mut found = markers(jpeg, self.data);
        let mut start = self.data;
        for index in 0..intervals {
            let last = index + 1 == intervals;
            let (at, marker) = match found.next() {
                Some(marker) => marker,
                None if last => (without_padding(jpeg), EOI),
                None => return None,
            };
            let number = u8::try_from(index % 8).ok()?;
            if !last && marker != RST0 + number {
                return None;
            }
            let mcus = self
                .restart_interval
                .min(self.mcus - index * self.restart_interval);
            self.interval(jpeg.get(start..at)?, mcus)?;
            start = at + 2;
            if last && marker != EOI {
                // Some encoders put one more restart marker at the end.
                start = found
                    .find(|(_, marker)| *marker == EOI)
                    .map_or(jpeg.len(), |(at, _)| at + 2);
            }
        }
        Some(start.min(jpeg.len()))
    }

    /// Reads the `mcus` MCUs of one restart interval. `None` when the data
    /// ends early, has a wrong code or has more data than these MCUs.
    fn interval(&self, data: &[u8], mcus: usize) -> Option<()> {
        let mut bits = Bits::new(data);
        for _ in 0..mcus {
            for (blocks, dc, ac) in &self.parts[..self.count] {
                let (dc, ac) = (self.tables[*dc].as_ref()?, self.tables[*ac].as_ref()?);
                for _ in 0..*blocks {
                    bits.block(dc, ac)?;
                }
            }
        }
        bits.at_end().then_some(())
    }
}

/// Codes up to this length are in the direct table.
const DIRECT_BITS: u32 = 10;

/// The coefficients of a step that ends its block. It is larger than each
/// position that a run of zeros can reach.
const END_OF_BLOCK: usize = 128;

/// One Huffman code and its extra bits: `bits << 8 | coefficients`. The scan
/// needs only the length of the bits, not the value of a coefficient.
fn step(ac: bool, length: u32, value: u8) -> u16 {
    let (zeros, size) = (value >> 4, value & 15);
    let coefficients = match (ac, zeros, size) {
        (false, ..) => 1,
        (true, 0..=14, 0) => END_OF_BLOCK as u16,
        (true, ..) => u16::from(zeros) + 1,
    };
    (length as u16 + u16::from(size)) << 8 | coefficients
}

/// A Huffman table that gives the step of a code.
struct Table {
    /// The step for the next [`DIRECT_BITS`] bits, 0 for a longer code.
    direct: [u16; 1 << DIRECT_BITS],
    /// For each code length: the first 16-bit value after its codes, and
    /// the offset from a code to its value.
    limits: [(u32, i32); 17],
    values: [u8; 256],
    /// The table is for the AC coefficients.
    ac: bool,
}

impl Table {
    fn new(ac: bool, counts: &[u8], values: &[u8]) -> Option<Self> {
        let mut table = Self {
            direct: [0; 1 << DIRECT_BITS],
            limits: [(0, 0); 17],
            values: [0; 256],
            ac,
        };
        table
            .values
            .get_mut(..values.len())?
            .copy_from_slice(values);
        let (mut code, mut index) = (0_u32, 0_usize);
        for length in 1..=16_u32 {
            let count = usize::from(*counts.get(length as usize - 1)?);
            table.limits[length as usize].1 = i32::try_from(index).ok()? - code as i32;
            for value in values.get(index..index + count)? {
                if code >> length != 0 {
                    return None;
                }
                if length <= DIRECT_BITS {
                    let from = (code << (DIRECT_BITS - length)) as usize;
                    let entry = step(ac, length, *value);
                    table.direct[from..from + (1 << (DIRECT_BITS - length))].fill(entry);
                }
                code += 1;
            }
            index += count;
            table.limits[length as usize].0 = code << (16 - length);
            code <<= 1;
        }
        Some(table)
    }

    /// The step of the code at the start of the 16 bits `next`: its bits
    /// and its coefficients.
    #[inline]
    fn step(&self, next: u32) -> Option<(u32, usize)> {
        let entry = match self.direct[(next >> (16 - DIRECT_BITS)) as usize] {
            0 => self.long_step(next)?,
            entry => entry,
        };
        Some((u32::from(entry >> 8), usize::from(entry & 0xFF)))
    }

    /// The step of a code that is longer than [`DIRECT_BITS`].
    #[cold]
    fn long_step(&self, next: u32) -> Option<u16> {
        (DIRECT_BITS + 1..=16).find_map(|length| {
            let (limit, offset) = self.limits[length as usize];
            if next >= limit {
                return None;
            }
            let index = (next >> (16 - length)) as i32 + offset;
            let value = *self.values.get(usize::try_from(index).ok()?)?;
            Some(step(self.ac, length, value))
        })
    }
}

/// Reads the bits of one restart interval. The interval has no marker.
struct Bits<'a> {
    data: &'a [u8],
    next: usize,
    /// The next bits, from the highest bit.
    buffer: u64,
    /// The bits in `buffer`. It is negative after a read past the end.
    count: i32,
}

impl<'a> Bits<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            next: 0,
            buffer: 0,
            count: 0,
        }
    }

    /// Fills the buffer to 32 bits or more, or to the end of the data.
    #[inline]
    fn fill(&mut self) {
        if self.count >= 32 {
            return;
        }
        if let Some(bytes) = self.data.get(self.next..self.next + 4) {
            let word = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
            // True for a word without an `FF` byte.
            let inverted = !word;
            if inverted.wrapping_sub(0x0101_0101) & word & 0x8080_8080 == 0 {
                self.buffer |= u64::from(word) << (32 - self.count);
                self.count += 32;
                self.next += 4;
                return;
            }
        }
        while self.count <= 56 {
            let Some(byte) = self.data.get(self.next) else {
                return;
            };
            self.buffer |= u64::from(*byte) << (56 - self.count);
            self.count += 8;
            // The zero after an `FF` byte is not data.
            self.next += if *byte == 0xFF { 2 } else { 1 };
        }
    }

    /// Reads one Huffman code with its extra bits, 31 bits at most, and
    /// gives its coefficients. After the end of the data, `count` is
    /// negative.
    #[inline]
    fn step(&mut self, table: &Table) -> Option<usize> {
        self.fill();
        let (bits, coefficients) = table.step((self.buffer >> 48) as u32)?;
        self.buffer <<= bits;
        self.count -= bits as i32;
        Some(coefficients)
    }

    /// Reads one block of 64 coefficients.
    #[inline]
    fn block(&mut self, dc: &Table, ac: &Table) -> Option<()> {
        let mut coefficients = self.step(dc)?;
        while coefficients < 64 {
            coefficients += self.step(ac)?;
        }
        let complete = coefficients == 64 || coefficients >= END_OF_BLOCK;
        (complete && self.count >= 0).then_some(())
    }

    /// True when the rest is only the padding of the last byte, or bytes
    /// that some encoders put before a marker.
    fn at_end(&self) -> bool {
        let rest = self.data.get(self.next..).unwrap_or(&[]);
        let mut whole = (0..self.count / 8)
            .map(|byte| (self.buffer << (self.count % 8) >> (56 - 8 * byte)) as u8);
        whole.all(|byte| byte == 0 || byte == 0xFF)
            && rest.iter().all(|byte| *byte == 0 || *byte == 0xFF)
    }
}

#[cfg(test)]
#[path = "jpeg_scan_tests.rs"]
mod tests;
