//! Hand-written indexed PNG encoder.
//!
//! Colour type 3 (palette), 8-bit indices, per-row filter selection,
//! and a zlib stream compressed with a hand-written LZ77 + fixed-Huffman
//! DEFLATE encoder. Stored (uncompressed) blocks are the internal
//! fallback when they would be smaller. CRC-32 and Adler-32 are
//! implemented here too; there are no dependencies to lean on.

use crate::scene::Rgb;

// ---------------------------------------------------------------- CRC-32

const CRC_TABLE: [u32; 256] = build_crc_table();

const fn build_crc_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 {
                0xedb8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
            k += 1;
        }
        table[i] = c;
        i += 1;
    }
    table
}

pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for &byte in data {
        crc = CRC_TABLE[((crc ^ u32::from(byte)) & 0xff) as usize] ^ (crc >> 8);
    }
    crc ^ 0xffff_ffff
}

pub fn adler32(data: &[u8]) -> u32 {
    const MOD: u32 = 65521;
    let mut a = 1u32;
    let mut b = 0u32;
    for chunk in data.chunks(5552) {
        for &byte in chunk {
            a += u32::from(byte);
            b += a;
        }
        a %= MOD;
        b %= MOD;
    }
    (b << 16) | a
}

// ------------------------------------------------------------- DEFLATE

struct BitWriter {
    bytes: Vec<u8>,
    bit_buffer: u32,
    bit_count: u32,
}

impl BitWriter {
    fn new() -> Self {
        BitWriter {
            bytes: Vec::new(),
            bit_buffer: 0,
            bit_count: 0,
        }
    }

    /// Write `count` bits, least-significant bit first (DEFLATE order).
    fn write_bits(&mut self, value: u32, count: u32) {
        self.bit_buffer |= value << self.bit_count;
        self.bit_count += count;
        while self.bit_count >= 8 {
            self.bytes.push((self.bit_buffer & 0xff) as u8);
            self.bit_buffer >>= 8;
            self.bit_count -= 8;
        }
    }

    /// Write a Huffman code, which DEFLATE packs most-significant first.
    fn write_code(&mut self, code: u32, length: u32) {
        let reversed = code.reverse_bits() >> (32 - length);
        self.write_bits(reversed, length);
    }

    fn finish(mut self) -> Vec<u8> {
        if self.bit_count > 0 {
            self.bytes.push((self.bit_buffer & 0xff) as u8);
        }
        self.bytes
    }
}

/// Canonical Huffman codes from code lengths.
fn canonical_codes(lengths: &[u8]) -> Vec<(u32, u32)> {
    let max_len = *lengths.iter().max().unwrap_or(&0) as usize;
    let mut bl_count = vec![0u32; max_len + 1];
    for &len in lengths {
        if len > 0 {
            bl_count[len as usize] += 1;
        }
    }
    let mut next_code = vec![0u32; max_len + 1];
    let mut code = 0u32;
    for bits in 1..=max_len {
        code = (code + bl_count[bits - 1]) << 1;
        next_code[bits] = code;
    }
    lengths
        .iter()
        .map(|&len| {
            if len == 0 {
                (0, 0)
            } else {
                let assigned = next_code[len as usize];
                next_code[len as usize] += 1;
                (assigned, u32::from(len))
            }
        })
        .collect()
}

/// Fixed-Huffman literal/length code lengths (RFC 1951 §3.2.6).
fn fixed_lit_lengths() -> [u8; 288] {
    let mut lengths = [0u8; 288];
    lengths[0..144].fill(8);
    lengths[144..256].fill(9);
    lengths[256..280].fill(7);
    lengths[280..288].fill(8);
    lengths
}

const LENGTH_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LENGTH_EXTRA: [u32; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DIST_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DIST_EXTRA: [u32; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];

fn length_symbol(length: usize) -> (usize, u32, u32) {
    // Returns (symbol index 0..29, extra value, extra bit count).
    for i in (0..29).rev() {
        if length >= usize::from(LENGTH_BASE[i]) {
            return (
                i,
                (length - usize::from(LENGTH_BASE[i])) as u32,
                LENGTH_EXTRA[i],
            );
        }
    }
    unreachable!("length {length} below minimum match")
}

fn dist_symbol(dist: usize) -> (usize, u32, u32) {
    for i in (0..30).rev() {
        if dist >= usize::from(DIST_BASE[i]) {
            return (i, (dist - usize::from(DIST_BASE[i])) as u32, DIST_EXTRA[i]);
        }
    }
    unreachable!("distance {dist} below 1")
}

const HASH_BITS: u32 = 15;
const HASH_SIZE: usize = 1 << HASH_BITS;
const MAX_CHAIN: usize = 64;
const MAX_MATCH: usize = 258;
const MIN_MATCH: usize = 3;
const WINDOW: usize = 32768;

fn hash3(data: &[u8], pos: usize) -> usize {
    let v =
        (u32::from(data[pos]) << 16) | (u32::from(data[pos + 1]) << 8) | u32::from(data[pos + 2]);
    ((v.wrapping_mul(0x9e37_79b1)) >> (32 - HASH_BITS)) as usize
}

/// Greedy LZ77 with hash chains, emitted as one fixed-Huffman block.
fn deflate_fixed(data: &[u8]) -> Vec<u8> {
    let lit_codes = canonical_codes(&fixed_lit_lengths());
    let dist_codes = canonical_codes(&[5u8; 30]);
    let mut writer = BitWriter::new();
    writer.write_bits(1, 1); // BFINAL
    writer.write_bits(0b01, 2); // BTYPE = fixed Huffman

    let mut head = vec![-1i64; HASH_SIZE];
    let mut prev = vec![-1i64; data.len()];

    let emit_literal = |writer: &mut BitWriter, byte: u8| {
        let (code, len) = lit_codes[usize::from(byte)];
        writer.write_code(code, len);
    };

    let mut pos = 0usize;
    while pos < data.len() {
        let mut best_len = 0usize;
        let mut best_dist = 0usize;
        if pos + MIN_MATCH <= data.len() {
            let hash = hash3(data, pos);
            let mut candidate = head[hash];
            let mut chain = 0;
            while candidate >= 0 && chain < MAX_CHAIN {
                let start = candidate as usize;
                let dist = pos - start;
                if dist > WINDOW {
                    break;
                }
                // Quick reject on the byte that would extend the best match.
                if best_len == 0
                    || (pos + best_len < data.len()
                        && data[start + best_len] == data[pos + best_len])
                {
                    let max_len = MAX_MATCH.min(data.len() - pos);
                    let mut len = 0;
                    while len < max_len && data[start + len] == data[pos + len] {
                        len += 1;
                    }
                    if len >= MIN_MATCH && len > best_len {
                        best_len = len;
                        best_dist = dist;
                        if len >= MAX_MATCH {
                            break;
                        }
                    }
                }
                candidate = prev[start];
                chain += 1;
            }
        }

        if best_len >= MIN_MATCH {
            let (sym, extra, extra_bits) = length_symbol(best_len);
            let (code, len) = lit_codes[257 + sym];
            writer.write_code(code, len);
            if extra_bits > 0 {
                writer.write_bits(extra, extra_bits);
            }
            let (dsym, dextra, dextra_bits) = dist_symbol(best_dist);
            let (dcode, dlen) = dist_codes[dsym];
            writer.write_code(dcode, dlen);
            if dextra_bits > 0 {
                writer.write_bits(dextra, dextra_bits);
            }
            // Index every position the match covers so later matches can
            // start inside it.
            let end = pos + best_len;
            while pos < end {
                if pos + MIN_MATCH <= data.len() {
                    let hash = hash3(data, pos);
                    prev[pos] = head[hash];
                    head[hash] = pos as i64;
                }
                pos += 1;
            }
        } else {
            emit_literal(&mut writer, data[pos]);
            if pos + MIN_MATCH <= data.len() {
                let hash = hash3(data, pos);
                prev[pos] = head[hash];
                head[hash] = pos as i64;
            }
            pos += 1;
        }
    }

    let (code, len) = lit_codes[256]; // end of block
    writer.write_code(code, len);
    writer.finish()
}

/// Stored (uncompressed) DEFLATE blocks; the fallback when fixed-Huffman
/// output would be larger than the input.
fn deflate_stored(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() + data.len() / 65535 * 5 + 5);
    let chunks: Vec<&[u8]> = if data.is_empty() {
        vec![&[]]
    } else {
        data.chunks(65535).collect()
    };
    for (i, chunk) in chunks.iter().enumerate() {
        let last = i + 1 == chunks.len();
        out.push(if last { 0x01 } else { 0x00 }); // BFINAL + BTYPE=00, padded
        let len = chunk.len() as u16;
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&(!len).to_le_bytes());
        out.extend_from_slice(chunk);
    }
    out
}

/// Wrap DEFLATE output in a zlib stream (RFC 1950).
pub fn zlib_compress(data: &[u8]) -> Vec<u8> {
    let fixed = deflate_fixed(data);
    let stored = deflate_stored(data);
    let body = if stored.len() < fixed.len() {
        stored
    } else {
        fixed
    };
    let mut out = Vec::with_capacity(body.len() + 6);
    out.extend_from_slice(&[0x78, 0x9c]); // 32K window, default algorithm, check bits valid
    out.extend_from_slice(&body);
    out.extend_from_slice(&adler32(data).to_be_bytes());
    out
}

// ------------------------------------------------------------------- PNG

fn write_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let mut crc_data = Vec::with_capacity(4 + data.len());
    crc_data.extend_from_slice(kind);
    crc_data.extend_from_slice(data);
    out.extend_from_slice(&crc32(&crc_data).to_be_bytes());
}

fn paeth(a: i32, b: i32, c: i32) -> u8 {
    let p = a + b - c;
    let pa = (p - a).abs();
    let pb = (p - b).abs();
    let pc = (p - c).abs();
    if pa <= pb && pa <= pc {
        a as u8
    } else if pb <= pc {
        b as u8
    } else {
        c as u8
    }
}

/// Apply PNG row filters, choosing per row whichever filter minimises the
/// sum of absolute signed filtered bytes (a standard cheap heuristic).
fn filter_rows(width: usize, height: usize, indices: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(height * (width + 1));
    let mut previous: &[u8] = &[];
    for row in 0..height {
        let line = &indices[row * width..(row + 1) * width];
        let mut best_filter = 0u8;
        let mut best_score = u64::MAX;
        let mut best_bytes: Vec<u8> = Vec::new();
        for filter in 0..=4u8 {
            let mut filtered = Vec::with_capacity(width);
            let mut score = 0u64;
            for x in 0..width {
                let raw = line[x];
                let left = if x > 0 { line[x - 1] } else { 0 };
                let up = if previous.is_empty() { 0 } else { previous[x] };
                let up_left = if x > 0 && !previous.is_empty() {
                    previous[x - 1]
                } else {
                    0
                };
                let predictor = match filter {
                    0 => 0,
                    1 => left,
                    2 => up,
                    3 => ((u16::from(left) + u16::from(up)) / 2) as u8,
                    _ => paeth(i32::from(left), i32::from(up), i32::from(up_left)),
                };
                let value = raw.wrapping_sub(predictor);
                score += u64::from((value as i8).unsigned_abs());
                filtered.push(value);
            }
            if score < best_score {
                best_score = score;
                best_filter = filter;
                best_bytes = filtered;
            }
        }
        out.push(best_filter);
        out.extend_from_slice(&best_bytes);
        previous = line;
    }
    out
}

/// Encode an indexed image as PNG. `palette` must hold at most 256
/// colours and every index must address it. `text` pairs become tEXt
/// chunks (seed/theme provenance; never a timestamp, so output stays
/// byte-deterministic).
pub fn encode_png(
    width: u32,
    height: u32,
    palette: &[Rgb],
    indices: &[u8],
    text: &[(&str, &str)],
) -> Vec<u8> {
    debug_assert!(!palette.is_empty() && palette.len() <= 256);
    debug_assert_eq!(indices.len(), (width * height) as usize);
    debug_assert!(indices.iter().all(|&i| (i as usize) < palette.len()));

    let mut out = Vec::new();
    out.extend_from_slice(b"\x89PNG\r\n\x1a\n");

    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.push(8); // bit depth
    ihdr.push(3); // colour type: indexed
    ihdr.push(0); // compression
    ihdr.push(0); // filter method
    ihdr.push(0); // no interlace
    write_chunk(&mut out, b"IHDR", &ihdr);

    let mut plte = Vec::with_capacity(palette.len() * 3);
    for color in palette {
        plte.extend_from_slice(color);
    }
    write_chunk(&mut out, b"PLTE", &plte);

    for (key, value) in text {
        let mut chunk = Vec::with_capacity(key.len() + 1 + value.len());
        chunk.extend_from_slice(key.as_bytes());
        chunk.push(0);
        chunk.extend_from_slice(value.as_bytes());
        write_chunk(&mut out, b"tEXt", &chunk);
    }

    let filtered = filter_rows(width as usize, height as usize, indices);
    let compressed = zlib_compress(&filtered);
    write_chunk(&mut out, b"IDAT", &compressed);
    write_chunk(&mut out, b"IEND", &[]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::Rng;

    // A small inflater (stored + fixed-Huffman) so tests can prove the
    // encoder's output actually decodes, byte for byte.
    struct BitReader<'a> {
        data: &'a [u8],
        pos: usize,
        bit_buffer: u32,
        bit_count: u32,
    }

    impl<'a> BitReader<'a> {
        fn new(data: &'a [u8]) -> Self {
            BitReader {
                data,
                pos: 0,
                bit_buffer: 0,
                bit_count: 0,
            }
        }

        fn bits(&mut self, count: u32) -> u32 {
            while self.bit_count < count {
                let byte = if self.pos < self.data.len() {
                    self.data[self.pos]
                } else {
                    0
                };
                self.pos += 1;
                self.bit_buffer |= u32::from(byte) << self.bit_count;
                self.bit_count += 8;
            }
            let value = if count == 0 {
                0
            } else {
                self.bit_buffer & ((1u32 << count) - 1)
            };
            self.bit_buffer >>= count;
            self.bit_count -= count;
            value
        }

        fn align_byte(&mut self) {
            let drop = self.bit_count % 8;
            self.bits(drop);
        }
    }

    struct Huffman {
        counts: [u32; 16],
        symbols: Vec<u16>,
    }

    impl Huffman {
        fn new(lengths: &[u8]) -> Self {
            let mut counts = [0u32; 16];
            for &len in lengths {
                counts[len as usize] += 1;
            }
            counts[0] = 0;
            let mut offsets = [0u32; 16];
            for bits in 1..16 {
                offsets[bits] = offsets[bits - 1] + counts[bits - 1];
            }
            let mut symbols = vec![0u16; lengths.iter().filter(|&&l| l > 0).count()];
            for (sym, &len) in lengths.iter().enumerate() {
                if len > 0 {
                    symbols[offsets[len as usize] as usize] = sym as u16;
                    offsets[len as usize] += 1;
                }
            }
            Huffman { counts, symbols }
        }

        fn decode(&self, reader: &mut BitReader) -> u16 {
            let mut code = 0i64;
            let mut first = 0i64;
            let mut index = 0i64;
            for bits in 1..16 {
                code |= i64::from(reader.bits(1));
                let count = i64::from(self.counts[bits]);
                if code - count < first {
                    return self.symbols[(index + (code - first)) as usize];
                }
                index += count;
                first = (first + count) << 1;
                code <<= 1;
            }
            panic!("invalid Huffman code");
        }
    }

    fn inflate_zlib(data: &[u8]) -> Vec<u8> {
        assert!(data.len() >= 6);
        let cmf = u32::from(data[0]);
        let flg = u32::from(data[1]);
        assert_eq!(((cmf << 8) | flg) % 31, 0, "zlib check bits");
        assert_eq!(cmf & 0x0f, 8, "deflate method");
        let adler = u32::from_be_bytes(data[data.len() - 4..].try_into().unwrap());
        let mut reader = BitReader::new(&data[2..data.len() - 4]);
        let mut out = Vec::new();
        loop {
            let bfinal = reader.bits(1);
            let btype = reader.bits(2);
            match btype {
                0 => {
                    reader.align_byte();
                    let len = reader.bits(16) as usize;
                    let nlen = reader.bits(16);
                    assert_eq!(len as u16, !(nlen as u16));
                    for _ in 0..len {
                        out.push(reader.bits(8) as u8);
                    }
                }
                1 => {
                    let lit = Huffman::new(&fixed_lit_lengths());
                    let dist = Huffman::new(&[5u8; 30]);
                    loop {
                        let sym = lit.decode(&mut reader);
                        match sym {
                            0..=255 => out.push(sym as u8),
                            256 => break,
                            257..=285 => {
                                let i = (sym - 257) as usize;
                                let length = usize::from(LENGTH_BASE[i])
                                    + reader.bits(LENGTH_EXTRA[i]) as usize;
                                let dsym = dist.decode(&mut reader) as usize;
                                let distance = usize::from(DIST_BASE[dsym])
                                    + reader.bits(DIST_EXTRA[dsym]) as usize;
                                assert!(distance <= out.len());
                                let start = out.len() - distance;
                                for k in 0..length {
                                    let byte = out[start + k];
                                    out.push(byte);
                                }
                            }
                            other => panic!("bad literal/length symbol {other}"),
                        }
                    }
                }
                other => panic!("unexpected block type {other} in test inflater"),
            }
            if bfinal == 1 {
                break;
            }
        }
        assert_eq!(adler32(&out), adler, "adler32 mismatch");
        out
    }

    #[test]
    fn crc_and_adler_known_vectors() {
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
        assert_eq!(crc32(b""), 0);
        assert_eq!(adler32(b"Wikipedia"), 0x11e6_0398);
        assert_eq!(adler32(b""), 1);
    }

    #[test]
    fn zlib_round_trips_through_test_inflater() {
        let mut rng = Rng::new(1234);
        let random: Vec<u8> = (0..70_000).map(|_| rng.next_u64() as u8).collect();
        let repetitive: Vec<u8> = (0..100_000).map(|i| (i / 97 % 5) as u8).collect();
        let text: Vec<u8> = b"the quick brown fox jumps over the lazy dog. ".repeat(400);
        for data in [&b""[..], b"a", b"abcabcabcabc", &random, &repetitive, &text] {
            let compressed = zlib_compress(data);
            assert_eq!(inflate_zlib(&compressed), data);
        }
        // Repetitive data must actually compress hard.
        assert!(zlib_compress(&repetitive).len() < repetitive.len() / 20);
        // Incompressible data must not blow up beyond stored overhead.
        assert!(zlib_compress(&random).len() < random.len() + 64);
    }

    #[test]
    fn png_structure_crc_and_idat() {
        let palette: Vec<Rgb> = vec![[10, 20, 30], [200, 100, 50], [0, 0, 0]];
        let indices: Vec<u8> = (0..64 * 48).map(|i| (i / 64 % 3) as u8).collect();
        let png = encode_png(
            64,
            48,
            &palette,
            &indices,
            &[("Seed", "42"), ("Theme", "snow")],
        );
        assert_eq!(&png[0..8], b"\x89PNG\r\n\x1a\n");

        let mut pos = 8;
        let mut kinds = Vec::new();
        let mut idat = Vec::new();
        while pos < png.len() {
            let len = u32::from_be_bytes(png[pos..pos + 4].try_into().unwrap()) as usize;
            let kind = &png[pos + 4..pos + 8];
            let data = &png[pos + 8..pos + 8 + len];
            let stored_crc =
                u32::from_be_bytes(png[pos + 8 + len..pos + 12 + len].try_into().unwrap());
            let mut crc_data = kind.to_vec();
            crc_data.extend_from_slice(data);
            assert_eq!(crc32(&crc_data), stored_crc, "CRC mismatch in {kind:?}");
            kinds.push(std::str::from_utf8(kind).unwrap().to_string());
            match kind {
                b"IHDR" => {
                    assert_eq!(u32::from_be_bytes(data[0..4].try_into().unwrap()), 64);
                    assert_eq!(u32::from_be_bytes(data[4..8].try_into().unwrap()), 48);
                    assert_eq!(data[8], 8);
                    assert_eq!(data[9], 3);
                }
                b"PLTE" => assert_eq!(data.len(), palette.len() * 3),
                b"tEXt" => {
                    let text = std::str::from_utf8(data).unwrap();
                    assert!(text.starts_with("Seed\0") || text.starts_with("Theme\0"));
                }
                b"IDAT" => idat.extend_from_slice(data),
                _ => {}
            }
            pos += 12 + len;
        }
        assert_eq!(pos, png.len());
        assert_eq!(kinds, ["IHDR", "PLTE", "tEXt", "tEXt", "IDAT", "IEND"]);
        let raw = inflate_zlib(&idat);
        assert_eq!(raw.len(), 48 * 65);
    }
}
