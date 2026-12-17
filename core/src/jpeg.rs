//! A small decoder for baseline JPEG files, written for one picture: Windows XP's Bliss as its disc
//! carries it (`art` key `xp/bliss`, 51,127 bytes), so that the program holds the file and not its
//! 1.44 MB of pixels, and the core (headless, in its tests too) can draw it.
//!
//! It follows the Independent JPEG Group's library as Windows XP's Setup used it to turn the
//! disc's bliss.jpg into the installed Bliss.bmp: Huffman decoding with restart markers, the
//! "slow integer" inverse DCT (jidctint.c of release 6b, its range limiting included), the
//! "fancy" triangle upsampling of the chroma (jdsample.c), and the YCbCr conversion tables
//! (jdcolor.c). Decoded so, Bliss equals the installed BMP in every pixel
//! (`xp_desktop::tests::bliss_decodes_to_the_installed_bitmap`).
//!
//! Baseline (SOF0) and progressive (SOF2, spectral selection and successive
//! approximation — lot 12, for Vista's logon background, an Adobe progressive
//! JPEG in imageres.dll), 8-bit, one component or three (Y with 1x1, 2x1 or
//! 2x2 sampling, the chroma 1x1). Anything else gives `None`.

use crate::display::Picture;

struct Component {
    id: u8,
    h: usize,
    v: usize,
    tq: usize,
    td: usize,
    ta: usize,
    /// The decoded samples, `bw * 8` wide (whole blocks).
    data: Vec<u8>,
    bw: usize,
    bh: usize,
    /// Blocks that really exist (a one-component scan carries only
    /// these; interleaved scans pad the MCU grid to bw x bh).
    aw: usize,
    ah: usize,
    /// The coefficients, block by block (progressive scans refine these).
    coeffs: Vec<[i32; 64]>,
    pred: i32,
}

#[derive(Clone, Default)]
struct Huffman {
    /// Codes by length: (length, first code, index of its first value), as the canonical code.
    maxcode: [i32; 18],
    valptr: [i32; 17],
    mincode: [i32; 17],
    values: Vec<u8>,
}

impl Huffman {
    fn new(counts: &[u8], values: &[u8]) -> Huffman {
        let mut h = Huffman { values: values.to_vec(), ..Default::default() };
        let (mut code, mut k) = (0i32, 0i32);
        for l in 1..=16 {
            let n = i32::from(counts[l - 1]);
            if n == 0 {
                h.maxcode[l] = -1;
            } else {
                h.valptr[l] = k;
                h.mincode[l] = code;
                code += n;
                k += n;
                h.maxcode[l] = code - 1;
            }
            code <<= 1;
        }
        h.maxcode[17] = i32::MAX;
        h
    }
}

struct Bits<'a> {
    data: &'a [u8],
    pos: usize,
    acc: u32,
    n: u32,
}

impl Bits<'_> {
    fn bit(&mut self) -> i32 {
        if self.n == 0 {
            let mut b = 0u8;
            if self.pos < self.data.len() {
                b = self.data[self.pos];
                if b == 0xFF {
                    let next = self.data.get(self.pos + 1).copied().unwrap_or(0);
                    if next == 0 {
                        self.pos += 2;
                    } else {
                        // A marker: no more data here (zeros, as the IJG library feeds).
                        b = 0;
                    }
                } else {
                    self.pos += 1;
                }
            }
            self.acc = u32::from(b);
            self.n = 8;
        }
        self.n -= 1;
        ((self.acc >> self.n) & 1) as i32
    }

    fn bits(&mut self, count: u32) -> i32 {
        (0..count).fold(0, |v, _| (v << 1) | self.bit())
    }

    fn decode(&mut self, h: &Huffman) -> Option<u8> {
        let mut code = self.bit();
        let mut l = 1;
        while code > h.maxcode[l] {
            code = (code << 1) | self.bit();
            l += 1;
            if l > 16 {
                return None;
            }
        }
        h.values.get((h.valptr[l] + code - h.mincode[l]) as usize).copied()
    }

    /// After a restart interval: the rest of the byte goes, and the RSTn marker is skipped.
    fn restart(&mut self) {
        self.n = 0;
        while self.pos + 1 < self.data.len() && !(self.data[self.pos] == 0xFF && (0xD0..=0xD7).contains(&self.data[self.pos + 1])) {
            self.pos += 1;
        }
        self.pos = (self.pos + 2).min(self.data.len());
    }
}

fn extend(v: i32, t: u32) -> i32 {
    if t == 0 { 0 } else if v < 1 << (t - 1) { v - (1 << t) + 1 } else { v }
}

const ZIGZAG: [usize; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57,
    50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59, 52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];

/// The picture in `bytes`, or `None` for a file this decoder does not read.
pub fn decode(bytes: &[u8]) -> Option<Picture> {
    if bytes.get(..2) != Some(&[0xFF, 0xD8]) {
        return None;
    }
    let mut quant = [[0u16; 64]; 4];
    let (mut dc, mut ac) = (vec![Huffman::default(); 4], vec![Huffman::default(); 4]);
    let mut comps: Vec<Component> = Vec::new();
    let (mut width, mut height, mut restart) = (0usize, 0usize, 0usize);
    let mut progressive = false;
    let mut i = 2;
    loop {
        // Markers may be preceded by fill 0xFF bytes.
        if bytes.get(i) != Some(&0xFF) {
            return None;
        }
        let mut marker = *bytes.get(i + 1)?;
        while marker == 0xFF {
            i += 1;
            marker = *bytes.get(i + 1)?;
        }
        if marker == 0xD9 {
            break;
        }
        if (0xD0..=0xD7).contains(&marker) || marker == 0x01 {
            i += 2;
            continue;
        }
        let len = usize::from(*bytes.get(i + 2)?) << 8 | usize::from(*bytes.get(i + 3)?);
        if len < 2 {
            return None;
        }
        let seg = bytes.get(i + 4..i + 2 + len)?;
        match marker {
            0xDB => {
                let mut p = 0;
                while p < seg.len() {
                    let (pq, tq) = (seg[p] >> 4, usize::from(seg[p] & 15));
                    if pq != 0 || tq > 3 {
                        return None;
                    }
                    for k in 0..64 {
                        quant[tq][ZIGZAG[k]] = u16::from(*seg.get(p + 1 + k)?);
                    }
                    p += 65;
                }
            }
            0xC4 => {
                let mut p = 0;
                while p < seg.len() {
                    let (tc, th) = (seg[p] >> 4, usize::from(seg[p] & 15));
                    let counts = seg.get(p + 1..p + 17)?;
                    let n: usize = counts.iter().map(|&c| usize::from(c)).sum();
                    let values = seg.get(p + 17..p + 17 + n)?;
                    if th > 3 {
                        return None;
                    }
                    let h = Huffman::new(counts, values);
                    if tc == 0 { dc[th] = h } else { ac[th] = h }
                    p += 17 + n;
                }
            }
            0xC0 | 0xC2 => {
                if seg[0] != 8 || !comps.is_empty() {
                    return None;
                }
                progressive = marker == 0xC2;
                height = usize::from(seg[1]) << 8 | usize::from(seg[2]);
                width = usize::from(seg[3]) << 8 | usize::from(seg[4]);
                for k in 0..usize::from(seg[5]) {
                    let c = seg.get(6 + 3 * k..9 + 3 * k)?;
                    comps.push(Component {
                        id: c[0],
                        h: usize::from(c[1] >> 4),
                        v: usize::from(c[1] & 15),
                        tq: usize::from(c[2] & 3),
                        td: 0,
                        ta: 0,
                        data: Vec::new(),
                        bw: 0,
                        bh: 0,
                        aw: 0,
                        ah: 0,
                        coeffs: Vec::new(),
                        pred: 0,
                    });
                }
                geometry(width, height, &mut comps)?;
            }
            0xC1 | 0xC3 | 0xC5..=0xCF if marker != 0xC8 && marker != 0xCC => return None,
            0xDD => restart = usize::from(seg[0]) << 8 | usize::from(seg[1]),
            0xDA => {
                let ns = usize::from(*seg.first()?);
                let mut scan_comps = Vec::new();
                for k in 0..ns {
                    let id = *seg.get(1 + 2 * k)?;
                    let t = *seg.get(2 + 2 * k)?;
                    let idx = comps.iter().position(|c| c.id == id)?;
                    comps[idx].td = usize::from(t >> 4) & 3;
                    comps[idx].ta = usize::from(t & 15) & 3;
                    scan_comps.push(idx);
                }
                let tail = seg.get(1 + 2 * ns..4 + 2 * ns)?;
                let (ss, se, ah, al) = (usize::from(tail[0]), usize::from(tail[1]), u32::from(tail[2] >> 4), u32::from(tail[2] & 15));
                let data = &bytes[i + 2 + len..];
                let used = scan(data, restart, &mut comps, &scan_comps, &dc, &ac, ss, se, ah, al, progressive)?;
                i += 2 + len + used;
                continue;
            }
            _ => {}
        }
        i += 2 + len;
    }
    finish(width, height, &mut comps, &quant)
}

/// Sizes every component's block grid; `None` for sampling this decoder
/// does not read (Y 1x1/2x1/2x2, chroma 1x1, or one component).
fn geometry(width: usize, height: usize, comps: &mut [Component]) -> Option<()> {
    if width == 0 || height == 0 || !(comps.len() == 1 || comps.len() == 3) {
        return None;
    }
    let (hmax, vmax) = (comps.iter().map(|c| c.h).max()?, comps.iter().map(|c| c.v).max()?);
    let ok = comps.len() == 1
        || ((comps[0].h, comps[0].v) == (hmax, vmax) && comps[1..].iter().all(|c| (c.h, c.v) == (1, 1)) && vmax <= 2 && hmax <= 2);
    if !ok {
        return None;
    }
    let single = comps.len() == 1;
    let (hmax, vmax) = if single { (1, 1) } else { (hmax, vmax) };
    let (mcux, mcuy) = (width.div_ceil(8 * hmax), height.div_ceil(8 * vmax));
    for c in comps.iter_mut() {
        let (h, v) = if single { (1, 1) } else { (c.h, c.v) };
        c.bw = mcux * h;
        c.bh = mcuy * v;
        c.aw = (width * h).div_ceil(hmax).div_ceil(8).min(c.bw);
        c.ah = (height * v).div_ceil(vmax).div_ceil(8).min(c.bh);
        c.coeffs = vec![[0; 64]; c.bw * c.bh];
        c.data = vec![0; c.bw * 8 * c.bh * 8];
    }
    Some(())
}

/// One scan (baseline interleaved, or one progressive spectral band).
/// Returns the entropy bytes consumed, so the marker loop can go on.
#[allow(clippy::too_many_arguments)]
fn scan(
    data: &[u8],
    restart: usize,
    comps: &mut [Component],
    scan_comps: &[usize],
    dc: &[Huffman],
    ac: &[Huffman],
    ss: usize,
    se: usize,
    ah: u32,
    al: u32,
    progressive: bool,
) -> Option<usize> {
    if scan_comps.is_empty() || se > 63 || ss > se {
        return None;
    }
    let single = comps.len() == 1;
    let (hmax, vmax) = if single {
        (1, 1)
    } else {
        (comps.iter().map(|c| c.h).max()?, comps.iter().map(|c| c.v).max()?)
    };
    // MCU grid: interleaved scans walk MCUs; a one-component scan walks
    // that component's own blocks.
    let interleaved = scan_comps.len() > 1;
    let (units_x, units_y) = if interleaved {
        (comps[0].bw / comps[0].h.max(1), comps[0].bh / comps[0].v.max(1))
    } else {
        let c = &comps[scan_comps[0]];
        (c.aw, c.ah)
    };
    let _ = (hmax, vmax);
    let mut bits = Bits { data, pos: 0, acc: 0, n: 0 };
    let mut eobrun = 0usize;
    let mut count = 0usize;
    for c in comps.iter_mut() {
        c.pred = 0;
    }
    for uy in 0..units_y {
        for ux in 0..units_x {
            if restart > 0 && count > 0 && count % restart == 0 {
                bits.restart();
                eobrun = 0;
                for c in comps.iter_mut() {
                    c.pred = 0;
                }
            }
            count += 1;
            for &idx in scan_comps {
                let (h, v) = if interleaved && !single { (comps[idx].h, comps[idx].v) } else { (1, 1) };
                for by in 0..v {
                    for bx in 0..h {
                        let (block_x, block_y) = if interleaved { (ux * h + bx, uy * v + by) } else { (ux, uy) };
                        let bw = comps[idx].bw;
                        let block = &mut comps[idx].coeffs[block_y * bw + block_x];
                        if !progressive {
                            let t = u32::from(bits.decode(&dc[comps[idx].td])?);
                            comps[idx].pred += extend(bits.bits(t), t);
                            block[0] = comps[idx].pred;
                            let mut k = 1;
                            while k < 64 {
                                let rs = bits.decode(&ac[comps[idx].ta])?;
                                let (r, s) = (usize::from(rs >> 4), u32::from(rs & 15));
                                if s == 0 {
                                    if r == 15 {
                                        k += 16;
                                        continue;
                                    }
                                    break;
                                }
                                k += r;
                                if k > 63 {
                                    return None;
                                }
                                block[ZIGZAG[k]] = extend(bits.bits(s), s);
                                k += 1;
                            }
                        } else if ss == 0 {
                            // DC first (ah = 0) or DC refinement.
                            if ah == 0 {
                                let t = u32::from(bits.decode(&dc[comps[idx].td])?);
                                comps[idx].pred += extend(bits.bits(t), t);
                                block[0] = comps[idx].pred << al;
                            } else if bits.bit() == 1 {
                                block[0] |= 1 << al;
                            }
                        } else {
                            ac_scan(&mut bits, &ac[comps[idx].ta], block, ss, se, ah, al, &mut eobrun)?;
                        }
                    }
                }
            }
        }
    }
    Some(bits.pos)
}

/// One progressive AC block: first transmission (ah = 0) or refinement,
/// with the end-of-block run shared across the scan.
#[allow(clippy::too_many_arguments)]
fn ac_scan(bits: &mut Bits, table: &Huffman, block: &mut [i32; 64], ss: usize, se: usize, ah: u32, al: u32, eobrun: &mut usize) -> Option<()> {
    let p1 = 1i32 << al;
    // A refinement correction bit for a coefficient already nonzero.
    let correct = |bits: &mut Bits, coef: &mut i32| {
        if bits.bit() == 1 && *coef & p1 == 0 {
            *coef += if *coef > 0 { p1 } else { -p1 };
        }
    };
    if ah == 0 {
        if *eobrun > 0 {
            *eobrun -= 1;
            return Some(());
        }
        let mut k = ss;
        while k <= se {
            let rs = bits.decode(table)?;
            let (r, s) = (usize::from(rs >> 4), u32::from(rs & 15));
            if s == 0 {
                if r == 15 {
                    k += 16;
                    continue;
                }
                *eobrun = 1usize << r;
                if r > 0 {
                    *eobrun += bits.bits(r as u32) as usize;
                }
                *eobrun -= 1;
                break;
            }
            let value = extend(bits.bits(s), s) << al;
            k += r;
            if k > se {
                return None;
            }
            block[ZIGZAG[k]] = value;
            k += 1;
        }
        return Some(());
    }
    // Refinement.
    if *eobrun > 0 {
        for k in ss..=se {
            let coef = &mut block[ZIGZAG[k]];
            if *coef != 0 {
                correct(bits, coef);
            }
        }
        *eobrun -= 1;
        return Some(());
    }
    let mut k = ss;
    while k <= se {
        let rs = bits.decode(table)?;
        let (r, s) = (usize::from(rs >> 4), u32::from(rs & 15));
        if s == 0 {
            if r == 15 {
                // ZRL: skip 16 zero coefficients, correcting the nonzero
                // ones passed on the way.
                let mut left = 16;
                while left > 0 && k <= se {
                    let coef = &mut block[ZIGZAG[k]];
                    if *coef != 0 {
                        correct(bits, coef);
                    } else {
                        left -= 1;
                    }
                    k += 1;
                }
                continue;
            }
            *eobrun = 1usize << r;
            if r > 0 {
                *eobrun += bits.bits(r as u32) as usize;
            }
            // The rest of this block still takes its correction bits;
            // the run then covers the following blocks.
            for kk in k..=se {
                let coef = &mut block[ZIGZAG[kk]];
                if *coef != 0 {
                    correct(bits, coef);
                }
            }
            *eobrun -= 1;
            break;
        }
        if s != 1 {
            return None;
        }
        let value = if bits.bit() == 1 { p1 } else { -p1 };
        // Skip r zero coefficients, correcting nonzero ones passed.
        let mut left = r;
        loop {
            if k > se {
                return None;
            }
            let coef = &mut block[ZIGZAG[k]];
            if *coef != 0 {
                correct(bits, coef);
            } else if left == 0 {
                break;
            } else {
                left -= 1;
            }
            k += 1;
        }
        block[ZIGZAG[k]] = value;
        k += 1;
    }
    Some(())
}

/// Coefficients to pixels: the IDCT per block, fancy chroma upsampling,
/// YCbCr conversion — the baseline path's ending, shared.
fn finish(width: usize, height: usize, comps: &mut [Component], quant: &[[u16; 64]; 4]) -> Option<Picture> {
    if comps.is_empty() || comps.iter().any(|c| c.coeffs.is_empty()) {
        return None;
    }
    for c in comps.iter_mut() {
        for by in 0..c.bh {
            for bx in 0..c.bw {
                let block = c.coeffs[by * c.bw + bx];
                idct(&block, &quant[c.tq], &mut c.data, c.bw * 8, bx * 8, by * 8);
            }
        }
    }
    let mut pixels = vec![0u32; width * height];
    if comps.len() == 1 {
        let c = &comps[0];
        for y in 0..height {
            for x in 0..width {
                let g = u32::from(c.data[y * c.bw * 8 + x]);
                pixels[y * width + x] = 0xFF00_0000 | g << 16 | g << 8 | g;
            }
        }
        return Some(Picture { width: width as i32, height: height as i32, pixels });
    }
    let (hmax, vmax) = (comps[0].h, comps[0].v);
    let (cw, ch) = (width.div_ceil(hmax), height.div_ceil(vmax));
    let cb = upsample(&comps[1].data, comps[1].bw * 8, cw, ch, hmax, vmax, width, height);
    let cr = upsample(&comps[2].data, comps[2].bw * 8, cw, ch, hmax, vmax, width, height);
    let y = &comps[0];
    for row in 0..height {
        for x in 0..width {
            let l = i32::from(y.data[row * y.bw * 8 + x]);
            let (b, r) = (i32::from(cb[row * width + x]) - 128, i32::from(cr[row * width + x]) - 128);
            let red = l + ((91_881 * r + (1 << 15)) >> 16);
            let green = l + ((-22_554 * b + (1 << 15) - 46_802 * r) >> 16);
            let blue = l + ((116_130 * b + (1 << 15)) >> 16);
            let clamp = |v: i32| v.clamp(0, 255) as u32;
            pixels[row * width + x] = 0xFF00_0000 | clamp(red) << 16 | clamp(green) << 8 | clamp(blue);
        }
    }
    Some(Picture { width: width as i32, height: height as i32, pixels })
}

/// The chroma plane (`cw` x `ch` samples in rows of `stride`) at the full size, by the IJG
/// library's fancy upsampling: 2x1 and 2x2 triangle filters, the edge rows and columns repeated.
#[allow(clippy::too_many_arguments)]
fn upsample(src: &[u8], stride: usize, cw: usize, ch: usize, hs: usize, vs: usize, width: usize, height: usize) -> Vec<u8> {
    let at = |x: usize, y: usize| i32::from(src[y.min(ch - 1) * stride + x.min(cw - 1)]);
    let mut out = vec![0u8; width * height];
    for oy in 0..height {
        let (iy, near) = (oy / vs, oy % vs);
        for ox in 0..width {
            let ix = ox / hs;
            let v = match (hs, vs) {
                (1, 1) => at(ix, iy),
                (2, 1) => {
                    let this = at(ix, iy) * 3;
                    if ox % 2 == 0 {
                        if ix == 0 { at(ix, iy) } else { (this + at(ix - 1, iy) + 1) >> 2 }
                    } else if ix + 1 >= cw {
                        at(ix, iy)
                    } else {
                        (this + at(ix + 1, iy) + 2) >> 2
                    }
                }
                _ => {
                    // The row above for the upper output row, the row below for the lower one.
                    let other = if near == 0 { iy.saturating_sub(1) } else { (iy + 1).min(ch - 1) };
                    let col = |x: usize| at(x, iy) * 3 + at(x, other);
                    let this = col(ix);
                    if ox % 2 == 0 {
                        if ix == 0 { (this * 4 + 8) >> 4 } else { (this * 3 + col(ix - 1) + 8) >> 4 }
                    } else if ix + 1 >= cw {
                        (this * 4 + 7) >> 4
                    } else {
                        (this * 3 + col(ix + 1) + 7) >> 4
                    }
                }
            };
            out[oy * width + ox] = v as u8;
        }
    }
    out
}

const CONST_BITS: i32 = 13;
const PASS1_BITS: i32 = 2;

fn descale(x: i64, n: i32) -> i64 {
    (x + (1 << (n - 1))) >> n
}

/// The IJG library's post-IDCT range limit: -128..127 becomes 0..255, beyond that 0 or 255 (with
/// its table's wrap at 1024).
fn range_limit(v: i64) -> u8 {
    let j = (v & 1023) as i32;
    match j {
        0..=127 => (j + 128) as u8,
        128..=511 => 255,
        512..=895 => 0,
        _ => (j - 896) as u8,
    }
}

/// jidctint.c (release 6b): the slow but accurate integer inverse DCT of one dequantized block,
/// written into `out` at (x0, y0).
fn idct(coef: &[i32; 64], q: &[u16; 64], out: &mut [u8], stride: usize, x0: usize, y0: usize) {
    const F0_298: i64 = 2446;
    const F0_390: i64 = 3196;
    const F0_541: i64 = 4433;
    const F0_765: i64 = 6270;
    const F0_899: i64 = 7373;
    const F1_175: i64 = 9633;
    const F1_501: i64 = 12299;
    const F1_847: i64 = 15137;
    const F1_961: i64 = 16069;
    const F2_053: i64 = 16819;
    const F2_562: i64 = 20995;
    const F3_072: i64 = 25172;
    let mut ws = [0i64; 64];
    let deq = |k: usize| i64::from(coef[k]) * i64::from(q[k]);
    // Pass 1: the columns.
    for col in 0..8 {
        if (1..8).all(|r| coef[col + 8 * r] == 0) {
            let dc = deq(col) << PASS1_BITS;
            for r in 0..8 {
                ws[col + 8 * r] = dc;
            }
            continue;
        }
        let (z2, z3) = (deq(col + 16), deq(col + 48));
        let z1 = (z2 + z3) * F0_541;
        let tmp2 = z1 + z3 * -F1_847;
        let tmp3 = z1 + z2 * F0_765;
        let (z2, z3) = (deq(col), deq(col + 32));
        let tmp0 = (z2 + z3) << CONST_BITS;
        let tmp1 = (z2 - z3) << CONST_BITS;
        let (tmp10, tmp13, tmp11, tmp12) = (tmp0 + tmp3, tmp0 - tmp3, tmp1 + tmp2, tmp1 - tmp2);
        let (t0, t1, t2, t3) = (deq(col + 56), deq(col + 40), deq(col + 24), deq(col + 8));
        let (o0, o1, o2, o3) = odd(t0, t1, t2, t3, [F0_298, F0_390, F0_899, F1_175, F1_501, F1_961, F2_053, F2_562, F3_072]);
        let n = CONST_BITS - PASS1_BITS;
        ws[col] = descale(tmp10 + o3, n);
        ws[col + 56] = descale(tmp10 - o3, n);
        ws[col + 8] = descale(tmp11 + o2, n);
        ws[col + 48] = descale(tmp11 - o2, n);
        ws[col + 16] = descale(tmp12 + o1, n);
        ws[col + 40] = descale(tmp12 - o1, n);
        ws[col + 24] = descale(tmp13 + o0, n);
        ws[col + 32] = descale(tmp13 - o0, n);
    }
    // Pass 2: the rows.
    let n = CONST_BITS + PASS1_BITS + 3;
    for row in 0..8 {
        let w = &ws[row * 8..row * 8 + 8];
        let o = (y0 + row) * stride + x0;
        if w[1..].iter().all(|&v| v == 0) {
            let v = range_limit(descale(w[0], PASS1_BITS + 3));
            out[o..o + 8].fill(v);
            continue;
        }
        let z1 = (w[2] + w[6]) * F0_541;
        let tmp2 = z1 + w[6] * -F1_847;
        let tmp3 = z1 + w[2] * F0_765;
        let tmp0 = (w[0] + w[4]) << CONST_BITS;
        let tmp1 = (w[0] - w[4]) << CONST_BITS;
        let (tmp10, tmp13, tmp11, tmp12) = (tmp0 + tmp3, tmp0 - tmp3, tmp1 + tmp2, tmp1 - tmp2);
        let (o0, o1, o2, o3) = odd(w[7], w[5], w[3], w[1], [F0_298, F0_390, F0_899, F1_175, F1_501, F1_961, F2_053, F2_562, F3_072]);
        let put = [tmp10 + o3, tmp11 + o2, tmp12 + o1, tmp13 + o0, tmp13 - o0, tmp12 - o1, tmp11 - o2, tmp10 - o3];
        for (k, v) in put.into_iter().enumerate() {
            out[o + k] = range_limit(descale(v, n));
        }
    }
}

/// The odd part of jidctint.c: (tmp0, tmp1, tmp2, tmp3) from the inputs 7, 5, 3, 1.
fn odd(t0: i64, t1: i64, t2: i64, t3: i64, f: [i64; 9]) -> (i64, i64, i64, i64) {
    let [f0_298, f0_390, f0_899, f1_175, f1_501, f1_961, f2_053, f2_562, f3_072] = f;
    let (z1, z2, z3, z4) = (t0 + t3, t1 + t2, t0 + t2, t1 + t3);
    let z5 = (z3 + z4) * f1_175;
    let (t0, t1, t2, t3) = (t0 * f0_298, t1 * f2_053, t2 * f3_072, t3 * f1_501);
    let (z1, z2) = (z1 * -f0_899, z2 * -f2_562);
    let (z3, z4) = (z3 * -f1_961 + z5, z4 * -f0_390 + z5);
    (t0 + z1 + z3, t1 + z2 + z4, t2 + z2 + z3, t3 + z1 + z4)
}

#[cfg(test)]
mod tests {
    /// A progressive JPEG (spectral selection + successive approximation,
    /// 2x2 sampling) generated for this test: decodes to the same pixels
    /// libjpeg gives (channel sum pinned). Vista's logon background is
    /// the same kind of file (Adobe progressive, lot 12).
    #[test]
    fn progressive_decodes() {
        const BYTES: &[u8] = &[255, 216, 255, 224, 0, 16, 74, 70, 73, 70, 0, 1, 1, 0, 0, 1, 0, 1, 0, 0, 255, 219, 0, 67, 0, 3, 2, 2, 3, 2, 2, 3, 3, 3, 3, 4, 3, 3, 4, 5, 8, 5, 5, 4, 4, 5, 10, 7, 7, 6, 8, 12, 10, 12, 12, 11, 10, 11, 11, 13, 14, 18, 16, 13, 14, 17, 14, 11, 11, 16, 22, 16, 17, 19, 20, 21, 21, 21, 12, 15, 23, 24, 22, 20, 24, 18, 20, 21, 20, 255, 219, 0, 67, 1, 3, 4, 4, 5, 4, 5, 9, 5, 5, 9, 20, 13, 11, 13, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 255, 194, 0, 17, 8, 0, 24, 0, 32, 3, 1, 34, 0, 2, 17, 1, 3, 17, 1, 255, 196, 0, 23, 0, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 5, 0, 6, 8, 255, 196, 0, 24, 1, 0, 2, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 4, 7, 3, 6, 8, 255, 218, 0, 12, 3, 1, 0, 2, 16, 3, 16, 0, 0, 1, 231, 247, 180, 175, 192, 54, 105, 237, 43, 231, 51, 199, 122, 171, 89, 125, 247, 168, 214, 127, 255, 196, 0, 22, 16, 0, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 3, 4, 255, 218, 0, 8, 1, 1, 0, 1, 5, 2, 76, 34, 97, 19, 8, 152, 68, 194, 38, 17, 48, 137, 132, 76, 34, 97, 19, 8, 152, 79, 255, 196, 0, 25, 17, 0, 3, 0, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 5, 33, 3, 4, 49, 255, 218, 0, 8, 1, 3, 1, 1, 63, 1, 92, 211, 148, 92, 211, 148, 95, 177, 146, 81, 126, 198, 73, 79, 255, 196, 0, 23, 17, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 1, 3, 255, 218, 0, 8, 1, 2, 1, 1, 63, 1, 29, 161, 218, 11, 96, 182, 255, 196, 0, 21, 16, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 49, 255, 218, 0, 8, 1, 1, 0, 6, 63, 2, 136, 136, 136, 136, 136, 136, 255, 196, 0, 21, 16, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 49, 255, 218, 0, 8, 1, 1, 0, 1, 63, 33, 153, 50, 100, 201, 147, 38, 76, 153, 50, 100, 207, 255, 218, 0, 12, 3, 1, 0, 2, 0, 3, 0, 0, 0, 16, 109, 167, 94, 255, 196, 0, 20, 17, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 32, 255, 218, 0, 8, 1, 3, 1, 1, 63, 16, 8, 152, 135, 255, 196, 0, 22, 17, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 97, 0, 16, 255, 218, 0, 8, 1, 2, 1, 1, 63, 16, 73, 53, 47, 255, 196, 0, 21, 16, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 241, 255, 218, 0, 8, 1, 1, 0, 1, 63, 16, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 255, 217];
        let picture = super::decode(BYTES).expect("progressive decodes");
        assert_eq!((picture.width, picture.height), (32, 24));
        let sum: u64 = picture
            .pixels
            .iter()
            .map(|&px| u64::from(px & 0xFF) + u64::from((px >> 8) & 0xFF) + u64::from((px >> 16) & 0xFF))
            .sum();
        assert_eq!(sum, 266_833);
        assert_eq!(picture.pixels[0] & 0xFF_FFFF, 0x00_0102);
    }
}
