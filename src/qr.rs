//! Compact pure-Rust ISO/IEC 18004 QR Code encoder (Versions 1..=10, Byte
//! mode, Error Correction Level L, up to 271 UTF-8 bytes) for displaying
//! scannable QR codes of copied links and short snippets without any network
//! access or external dependencies.

/// A rendered QR code grid (`size x size` modules; `true` = dark module).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QrMatrix {
    pub size: usize,
    pub modules: Vec<bool>,
}

impl QrMatrix {
    pub fn get(&self, row: usize, col: usize) -> bool {
        self.modules[row * self.size + col]
    }
}

/// Per-version EC-L specification for ISO/IEC 18004 Versions 1..=10.
struct VersionSpec {
    version: usize,
    /// Total data codewords across all blocks.
    data_codewords: usize,
    /// EC codewords per block.
    ec_per_block: usize,
    /// Group 1: `(blocks, data_codewords_per_block)`.
    g1: (usize, usize),
    /// Group 2: `(blocks, data_codewords_per_block)`.
    g2: (usize, usize),
    /// Alignment pattern center coordinates (empty for version 1).
    align: &'static [usize],
}

const SPECS: [VersionSpec; 10] = [
    VersionSpec {
        version: 1,
        data_codewords: 19,
        ec_per_block: 7,
        g1: (1, 19),
        g2: (0, 0),
        align: &[],
    },
    VersionSpec {
        version: 2,
        data_codewords: 34,
        ec_per_block: 10,
        g1: (1, 34),
        g2: (0, 0),
        align: &[6, 18],
    },
    VersionSpec {
        version: 3,
        data_codewords: 55,
        ec_per_block: 15,
        g1: (1, 55),
        g2: (0, 0),
        align: &[6, 22],
    },
    VersionSpec {
        version: 4,
        data_codewords: 80,
        ec_per_block: 20,
        g1: (1, 80),
        g2: (0, 0),
        align: &[6, 26],
    },
    VersionSpec {
        version: 5,
        data_codewords: 108,
        ec_per_block: 26,
        g1: (1, 108),
        g2: (0, 0),
        align: &[6, 30],
    },
    VersionSpec {
        version: 6,
        data_codewords: 136,
        ec_per_block: 18,
        g1: (2, 68),
        g2: (0, 0),
        align: &[6, 34],
    },
    VersionSpec {
        version: 7,
        data_codewords: 156,
        ec_per_block: 20,
        g1: (2, 78),
        g2: (0, 0),
        align: &[6, 22, 38],
    },
    VersionSpec {
        version: 8,
        data_codewords: 194,
        ec_per_block: 24,
        g1: (2, 97),
        g2: (0, 0),
        align: &[6, 24, 42],
    },
    VersionSpec {
        version: 9,
        data_codewords: 232,
        ec_per_block: 30,
        g1: (2, 116),
        g2: (0, 0),
        align: &[6, 26, 46],
    },
    VersionSpec {
        version: 10,
        data_codewords: 274,
        ec_per_block: 18,
        g1: (2, 68),
        g2: (2, 69),
        align: &[6, 28, 50],
    },
];

/// Encodes `text` (UTF-8 bytes) as a standard QR code (Versions 1..=10, EC-L).
/// Returns `None` if `text` is empty or exceeds 271 bytes.
pub fn encode(text: &str) -> Option<QrMatrix> {
    let bytes = text.as_bytes();
    if bytes.is_empty() {
        return None;
    }
    let spec = SPECS.iter().find(|s| {
        let count_bits = if s.version <= 9 { 8 } else { 16 };
        let needed_bits = 4 + count_bits + bytes.len() * 8;
        needed_bits <= s.data_codewords * 8
    })?;

    let codewords = build_codewords(bytes, spec);
    let size = 17 + 4 * spec.version;
    let mut base = vec![false; size * size];
    let mut reserved = vec![false; size * size];

    place_function_patterns(spec, size, &mut base, &mut reserved);
    place_data_bits(&codewords, size, &mut base, &reserved);

    // Evaluate all 8 standard masks and pick the lowest penalty.
    let mut best_modules = Vec::new();
    let mut best_penalty = u32::MAX;
    for mask in 0u8..8 {
        let mut candidate = base.clone();
        apply_mask(mask, size, &mut candidate, &reserved);
        place_format_info(mask, size, &mut candidate);
        if spec.version >= 7 {
            place_version_info(spec.version, size, &mut candidate);
        }
        let penalty = evaluate_penalty(&candidate, size);
        if penalty < best_penalty {
            best_penalty = penalty;
            best_modules = candidate;
        }
    }

    Some(QrMatrix {
        size,
        modules: best_modules,
    })
}

fn build_codewords(bytes: &[u8], spec: &VersionSpec) -> Vec<u8> {
    let mut bits = Vec::with_capacity(spec.data_codewords * 8);
    let push_bits = |bits: &mut Vec<bool>, val: u32, len: usize| {
        for i in (0..len).rev() {
            bits.push(((val >> i) & 1) != 0);
        }
    };
    // Byte mode indicator: 0100
    push_bits(&mut bits, 0b0100, 4);
    let count_bits = if spec.version <= 9 { 8 } else { 16 };
    push_bits(&mut bits, bytes.len() as u32, count_bits);
    for &b in bytes {
        push_bits(&mut bits, u32::from(b), 8);
    }
    let cap_bits = spec.data_codewords * 8;
    let term = (cap_bits - bits.len()).min(4);
    push_bits(&mut bits, 0, term);
    while !bits.len().is_multiple_of(8) {
        bits.push(false);
    }
    let mut data: Vec<u8> = bits
        .as_chunks::<8>()
        .0
        .iter()
        .map(|chunk| {
            let mut byte = 0u8;
            for &bit in chunk {
                byte = (byte << 1) | u8::from(bit);
            }
            byte
        })
        .collect();
    let pad_bytes = [0xECu8, 0x11u8];
    let mut pad_i = 0;
    while data.len() < spec.data_codewords {
        data.push(pad_bytes[pad_i % 2]);
        pad_i += 1;
    }

    // Split into blocks and compute Reed-Solomon EC codewords per block.
    let gen = rs_generator(spec.ec_per_block);
    let mut data_blocks: Vec<&[u8]> = Vec::new();
    let mut ec_blocks: Vec<Vec<u8>> = Vec::new();
    let mut offset = 0;
    for &(count, len) in &[spec.g1, spec.g2] {
        for _ in 0..count {
            let block = &data[offset..offset + len];
            offset += len;
            ec_blocks.push(rs_remainder(block, &gen));
            data_blocks.push(block);
        }
    }

    // Interleave data codewords, then EC codewords.
    let max_data_len = data_blocks.iter().map(|b| b.len()).max().unwrap_or(0);
    let mut out =
        Vec::with_capacity(spec.data_codewords + (spec.g1.0 + spec.g2.0) * spec.ec_per_block);
    for i in 0..max_data_len {
        for b in &data_blocks {
            if i < b.len() {
                out.push(b[i]);
            }
        }
    }
    for i in 0..spec.ec_per_block {
        for ec in &ec_blocks {
            out.push(ec[i]);
        }
    }
    out
}

fn gf_mul(mut a: u8, mut b: u8) -> u8 {
    let mut res = 0u8;
    for _ in 0..8 {
        if (b & 1) != 0 {
            res ^= a;
        }
        let hi = (a & 0x80) != 0;
        a <<= 1;
        if hi {
            a ^= 0x1D; // x^8 + x^4 + x^3 + x^2 + 1
        }
        b >>= 1;
    }
    res
}

fn rs_generator(degree: usize) -> Vec<u8> {
    let mut poly = vec![1u8];
    let mut root = 1u8;
    for _ in 0..degree {
        let mut next = vec![0u8; poly.len() + 1];
        for (i, &coeff) in poly.iter().enumerate() {
            next[i] ^= coeff;
            next[i + 1] ^= gf_mul(coeff, root);
        }
        poly = next;
        root = gf_mul(root, 2);
    }
    poly
}

fn rs_remainder(data: &[u8], gen: &[u8]) -> Vec<u8> {
    let ec_len = gen.len() - 1;
    let mut rem = vec![0u8; ec_len];
    for &b in data {
        let factor = b ^ rem[0];
        rem.rotate_left(1);
        rem[ec_len - 1] = 0;
        for (r, &g) in rem.iter_mut().zip(&gen[1..]) {
            *r ^= gf_mul(g, factor);
        }
    }
    rem
}

fn place_function_patterns(
    spec: &VersionSpec,
    size: usize,
    modules: &mut [bool],
    reserved: &mut [bool],
) {
    let set = |r: usize, c: usize, dark: bool, m: &mut [bool], res: &mut [bool]| {
        m[r * size + c] = dark;
        res[r * size + c] = true;
    };

    // Finder patterns + separators at three corners.
    for &(fr, fc) in &[(0usize, 0usize), (0, size - 7), (size - 7, 0)] {
        for dr in -1i32..=7 {
            for dc in -1i32..=7 {
                let r = fr as i32 + dr;
                let c = fc as i32 + dc;
                if r < 0 || c < 0 || r >= size as i32 || c >= size as i32 {
                    continue;
                }
                let dist = (dr - 3).abs().max((dc - 3).abs());
                let dark = dist != 2 && dist <= 3;
                set(r as usize, c as usize, dark, modules, reserved);
            }
        }
    }

    // Timing patterns on row 6 and column 6.
    for i in 8..size - 8 {
        let dark = i.is_multiple_of(2);
        set(6, i, dark, modules, reserved);
        set(i, 6, dark, modules, reserved);
    }

    // Alignment patterns for versions >= 2. Skip ONLY the three finder corners
    // (NOT timing-line cells on row 6 / col 6, which versions 7..=10 overlap!).
    for &ar in spec.align {
        for &ac in spec.align {
            let in_finder =
                (ar == 6 && ac == 6) || (ar == 6 && ac == size - 7) || (ar == size - 7 && ac == 6);
            if in_finder {
                continue;
            }
            for dr in -2i32..=2 {
                for dc in -2i32..=2 {
                    let dist = dr.abs().max(dc.abs());
                    let dark = dist != 1;
                    set(
                        (ar as i32 + dr) as usize,
                        (ac as i32 + dc) as usize,
                        dark,
                        modules,
                        reserved,
                    );
                }
            }
        }
    }

    // Reserve format information areas.
    for i in 0..9 {
        if i != 6 {
            reserved[8 * size + i] = true;
            reserved[i * size + 8] = true;
        }
    }
    for i in 0..8 {
        reserved[8 * size + (size - 1 - i)] = true;
        reserved[(size - 1 - i) * size + 8] = true;
    }
    // Dark module.
    set(4 * spec.version + 9, 8, true, modules, reserved);

    // Reserve version information areas for versions >= 7.
    if spec.version >= 7 {
        for i in 0..6 {
            for j in 0..3 {
                reserved[i * size + (size - 11 + j)] = true;
                reserved[(size - 11 + j) * size + i] = true;
            }
        }
    }
}

fn place_data_bits(codewords: &[u8], size: usize, modules: &mut [bool], reserved: &[bool]) {
    let total_bits = codewords.len() * 8;
    let mut bit_idx = 0usize;
    let mut right = size as i32 - 1;
    let mut upward = true;
    while right >= 1 {
        if right == 6 {
            right -= 1; // Skip vertical timing column.
        }
        for step in 0..size {
            let row = if upward { size - 1 - step } else { step };
            for dx in 0..2 {
                let col = (right - dx) as usize;
                let idx = row * size + col;
                if !reserved[idx] {
                    let dark = if bit_idx < total_bits {
                        ((codewords[bit_idx / 8] >> (7 - (bit_idx % 8))) & 1) != 0
                    } else {
                        false
                    };
                    modules[idx] = dark;
                    bit_idx += 1;
                }
            }
        }
        right -= 2;
        upward = !upward;
    }
}

fn apply_mask(mask: u8, size: usize, modules: &mut [bool], reserved: &[bool]) {
    for r in 0..size {
        for c in 0..size {
            let idx = r * size + c;
            if reserved[idx] {
                continue;
            }
            let invert = match mask {
                0 => (r + c).is_multiple_of(2),
                1 => r.is_multiple_of(2),
                2 => c.is_multiple_of(3),
                3 => (r + c).is_multiple_of(3),
                4 => (r / 2 + c / 3).is_multiple_of(2),
                5 => (r * c).is_multiple_of(2) && (r * c).is_multiple_of(3),
                6 => ((r * c) % 2 + (r * c) % 3).is_multiple_of(2),
                _ => ((r + c) % 2 + (r * c) % 3).is_multiple_of(2),
            };
            if invert {
                modules[idx] = !modules[idx];
            }
        }
    }
}

fn place_format_info(mask: u8, size: usize, modules: &mut [bool]) {
    // EC Level L indicator is `01` (bits 4..=3), followed by 3-bit mask.
    let data = (0b01u32 << 3) | u32::from(mask);
    let mut rem = data << 10;
    for i in (10..15).rev() {
        if ((rem >> i) & 1) != 0 {
            rem ^= 0x537 << (i - 10);
        }
    }
    let bits = ((data << 10) | rem) ^ 0x5412;

    // Bit 0 is LSB, bit 14 is MSB.
    let bit = |i: usize| ((bits >> i) & 1) != 0;

    // Around top-left finder.
    for i in 0..6 {
        modules[i * size + 8] = bit(i);
    }
    modules[7 * size + 8] = bit(6);
    modules[8 * size + 8] = bit(7);
    modules[8 * size + 7] = bit(8);
    for i in 9..15 {
        modules[8 * size + (14 - i)] = bit(i);
    }

    // Split between top-right and bottom-left finders.
    for i in 0..8 {
        modules[8 * size + (size - 1 - i)] = bit(i);
    }
    for i in 8..15 {
        modules[(size - 15 + i) * size + 8] = bit(i);
    }
}

fn place_version_info(version: usize, size: usize, modules: &mut [bool]) {
    let data = version as u32;
    let mut rem = data << 12;
    for i in (12..18).rev() {
        if ((rem >> i) & 1) != 0 {
            rem ^= 0x1F25 << (i - 12);
        }
    }
    let bits = (data << 12) | rem;
    for i in 0..18 {
        let dark = ((bits >> i) & 1) != 0;
        let a = size - 11 + (i % 3);
        let b = i / 3;
        modules[a * size + b] = dark;
        modules[b * size + a] = dark;
    }
}

fn evaluate_penalty(modules: &[bool], size: usize) -> u32 {
    let mut penalty = 0u32;
    // Rule 1: 5+ consecutive same-color modules in rows and columns.
    for r in 0..size {
        let mut run_color = modules[r * size];
        let mut run_len = 1u32;
        for c in 1..size {
            let cur = modules[r * size + c];
            if cur == run_color {
                run_len += 1;
            } else {
                if run_len >= 5 {
                    penalty += 3 + (run_len - 5);
                }
                run_color = cur;
                run_len = 1;
            }
        }
        if run_len >= 5 {
            penalty += 3 + (run_len - 5);
        }
    }
    for c in 0..size {
        let mut run_color = modules[c];
        let mut run_len = 1u32;
        for r in 1..size {
            let cur = modules[r * size + c];
            if cur == run_color {
                run_len += 1;
            } else {
                if run_len >= 5 {
                    penalty += 3 + (run_len - 5);
                }
                run_color = cur;
                run_len = 1;
            }
        }
        if run_len >= 5 {
            penalty += 3 + (run_len - 5);
        }
    }
    // Rule 2: 2x2 same-color blocks.
    for r in 0..size - 1 {
        for c in 0..size - 1 {
            let v = modules[r * size + c];
            if v == modules[r * size + c + 1]
                && v == modules[(r + 1) * size + c]
                && v == modules[(r + 1) * size + c + 1]
            {
                penalty += 3;
            }
        }
    }
    // Rule 3: finder-like 1:1:3:1:1 patterns with 4 light modules on either side.
    const P1: [bool; 11] = [
        true, false, true, true, true, false, true, false, false, false, false,
    ];
    const P2: [bool; 11] = [
        false, false, false, false, true, false, true, true, true, false, true,
    ];
    for r in 0..size {
        for c in 0..=size.saturating_sub(11) {
            let slice = &modules[r * size + c..r * size + c + 11];
            if slice == P1 || slice == P2 {
                penalty += 40;
            }
        }
    }
    for c in 0..size {
        for r in 0..=size.saturating_sub(11) {
            let matches = |pat: &[bool; 11]| (0..11).all(|k| modules[(r + k) * size + c] == pat[k]);
            if matches(&P1) || matches(&P2) {
                penalty += 40;
            }
        }
    }
    // Rule 4: dark/light balance.
    let dark = modules.iter().filter(|&&m| m).count();
    let total = modules.len();
    let percent = (dark * 100) / total;
    let diff = percent.abs_diff(50) / 5;
    penalty += (diff as u32) * 10;
    penalty
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_short_url_as_version_1_or_2_with_valid_finders_and_timing() {
        let qr = encode("https://example.com").expect("qr");
        assert_eq!(qr.size, 25); // 19 bytes -> Version 2 (25x25)
                                 // Top-left 7x7 finder border is dark, center 3x3 is dark, ring between is light.
        for i in 0..7 {
            assert!(qr.get(0, i));
            assert!(qr.get(6, i));
            assert!(qr.get(i, 0));
            assert!(qr.get(i, 6));
        }
        assert!(!qr.get(1, 1));
        assert!(qr.get(3, 3));
        // Dark module at (4*2 + 9, 8) = (17, 8).
        assert!(qr.get(17, 8));
        // Timing pattern alternates on row 6.
        for c in 8..qr.size - 8 {
            assert_eq!(qr.get(6, c), c % 2 == 0);
        }
    }

    #[test]
    fn encodes_version_1_version_7_and_version_10_alignment_patterns_and_rejects_oversize() {
        let v1 = encode("hello").expect("v1");
        assert_eq!(v1.size, 21);
        let v7 = encode(&"a".repeat(140)).expect("v7");
        assert_eq!(v7.size, 45);
        // Version 7 alignment centers at (6, 22) and (22, 6) overlap timing lines
        // and MUST have their 5x5 alignment patterns (dark border, light ring, dark center).
        for (ar, ac) in [(6usize, 22usize), (22, 6), (22, 22), (38, 38)] {
            assert!(v7.get(ar, ac), "v7 alignment center ({ar},{ac})");
            assert!(!v7.get(ar - 1, ac - 1), "v7 alignment ring ({ar},{ac})");
            assert!(v7.get(ar - 2, ac - 2), "v7 alignment border ({ar},{ac})");
        }
        let v10 = encode(&"b".repeat(271)).expect("v10 max bytes");
        assert_eq!(v10.size, 57);
        for (ar, ac) in [(6usize, 28usize), (28, 6), (28, 28), (50, 50)] {
            assert!(v10.get(ar, ac), "v10 alignment center ({ar},{ac})");
            assert!(!v10.get(ar - 1, ac - 1), "v10 alignment ring ({ar},{ac})");
            assert!(v10.get(ar - 2, ac - 2), "v10 alignment border ({ar},{ac})");
        }
        assert!(encode("").is_none());
        assert!(encode(&"a".repeat(272)).is_none());
    }
}
