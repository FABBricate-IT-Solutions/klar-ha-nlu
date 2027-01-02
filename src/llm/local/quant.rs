//! Ultra-fast 100% safe (`#![forbid(unsafe_code)]`) quantized GGUF dot products,
//! Q8_0 activation quantization, dequantization, and multi-threaded parallel matvec.
//!
//! Pre-quantizing the input activation vector `x` into Q8_0 blocks ONCE per matvec turns
//! every Q4_K / Q5_K / Q6_K / Q4_0 / Q8_0 weight row into statically-sized (`as_chunks`)
//! bounds-check-free `i32` multiply-accumulate loops that LLVM auto-vectorizes to AVX2 / NEON.

use super::gguf::GgmlType;
use std::sync::OnceLock;

/// 64 KiB IEEE-754 half-precision lookup table (initialized once, 1-cycle load per f16).
fn f16_lut() -> &'static [f32; 65536] {
    static LUT: OnceLock<Box<[f32; 65536]>> = OnceLock::new();
    LUT.get_or_init(|| {
        let mut tbl = vec![0.0f32; 65536];
        for (bits, slot) in tbl.iter_mut().enumerate() {
            *slot = f16_bits_to_f32_slow(bits as u16);
        }
        tbl.into_boxed_slice().try_into().unwrap_or_else(|_| Box::new([0.0f32; 65536]))
    })
}

fn f16_bits_to_f32_slow(bits: u16) -> f32 {
    let sign = u32::from(bits >> 15) << 31;
    let exp = u32::from((bits >> 10) & 0x1F);
    let mant = u32::from(bits & 0x03FF);
    if exp == 0 {
        if mant == 0 {
            return f32::from_bits(sign);
        }
        let mut m = mant;
        let mut e = 127 - 14;
        while (m & 0x0400) == 0 {
            m <<= 1;
            e -= 1;
        }
        m &= 0x03FF;
        return f32::from_bits(sign | (e << 23) | (m << 13));
    }
    if exp == 31 {
        return f32::from_bits(sign | 0x7F80_0000 | (mant << 13));
    }
    f32::from_bits(sign | ((exp + (127 - 15)) << 23) | (mant << 13))
}

#[inline(always)]
pub fn bf16_to_f32(lo: u8, hi: u8) -> f32 {
    f32::from_bits(u32::from(u16::from_le_bytes([lo, hi])) << 16)
}

#[inline(always)]
fn get_scale_min_k4(j: usize, scales: &[u8]) -> (u8, u8) {
    if j < 4 {
        (scales[j] & 63, scales[j + 4] & 63)
    } else {
        ((scales[j + 4] & 0x0F) | ((scales[j - 4] >> 6) << 4), (scales[j + 4] >> 4) | ((scales[j] >> 6) << 4))
    }
}

/// Quantized 32-element activation block (`x[i] ≈ d * qs[i]`, plus precomputed `d_sum = d * Σ qs[i]`).
#[derive(Clone, Copy)]
pub struct Q8Block {
    pub d: f32,
    pub d_sum: f32,
    pub qs: [i8; 32],
    pub sum: i32,
}

/// Quantize a float activation vector into 32-element Q8 blocks ONCE before a matrix multiply.
pub fn quantize_q8_blocks(x: &[f32]) -> Vec<Q8Block> {
    let mut blocks = Vec::with_capacity(x.len() / 32);
    quantize_q8_blocks_into(x, &mut blocks);
    blocks
}

/// Zero-allocation Q8 block quantization into a reusable scratch buffer.
pub fn quantize_q8_blocks_into(x: &[f32], blocks: &mut Vec<Q8Block>) {
    blocks.clear();
    blocks.reserve(x.len() / 32);
    for chunk in x.as_chunks::<32>().0 {
        let mut amax = 0.0f32;
        for &v in chunk {
            let a = v.abs();
            if a > amax {
                amax = a;
            }
        }
        let d = amax / 127.0;
        let inv_d = if d > 0.0 { 1.0 / d } else { 0.0 };
        let mut qs = [0i8; 32];
        let mut sum = 0i32;
        for i in 0..32 {
            let q = (chunk[i] * inv_d).round().clamp(-127.0, 127.0) as i8;
            qs[i] = q;
            sum += i32::from(q);
        }
        blocks.push(Q8Block { d, d_sum: d * (sum as f32), qs, sum });
    }
}

/// Dequantize a single contiguous row of `n_cols` weights into `out`.
pub fn dequantize_row(ty: GgmlType, row: &[u8], out: &mut [f32]) {
    let lut = f16_lut();
    match ty {
        GgmlType::F32 => {
            for (dst, chunk) in out.iter_mut().zip(row.as_chunks::<4>().0) {
                *dst = f32::from_le_bytes(*chunk);
            }
        }
        GgmlType::F16 => {
            for (dst, chunk) in out.iter_mut().zip(row.as_chunks::<2>().0) {
                *dst = lut[u16::from_le_bytes(*chunk) as usize];
            }
        }
        GgmlType::Bf16 => {
            for (dst, chunk) in out.iter_mut().zip(row.as_chunks::<2>().0) {
                *dst = bf16_to_f32(chunk[0], chunk[1]);
            }
        }
        GgmlType::Q4_0 => {
            for (block, dst) in row.as_chunks::<18>().0.iter().zip(out.as_chunks_mut::<32>().0.iter_mut()) {
                let d = lut[u16::from_le_bytes([block[0], block[1]]) as usize];
                let qs = &block[2..18];
                for j in 0..16 {
                    let b = qs[j];
                    dst[j] = ((b & 0x0F) as i32 - 8) as f32 * d;
                    dst[j + 16] = ((b >> 4) as i32 - 8) as f32 * d;
                }
            }
        }
        GgmlType::Q4_1 => {
            for (block, dst) in row.as_chunks::<20>().0.iter().zip(out.as_chunks_mut::<32>().0.iter_mut()) {
                let d = lut[u16::from_le_bytes([block[0], block[1]]) as usize];
                let m = lut[u16::from_le_bytes([block[2], block[3]]) as usize];
                let qs = &block[4..20];
                for j in 0..16 {
                    let b = qs[j];
                    dst[j] = f32::from(b & 0x0F) * d + m;
                    dst[j + 16] = f32::from(b >> 4) * d + m;
                }
            }
        }
        GgmlType::Q5_0 => {
            for (block, dst) in row.as_chunks::<22>().0.iter().zip(out.as_chunks_mut::<32>().0.iter_mut()) {
                let d = lut[u16::from_le_bytes([block[0], block[1]]) as usize];
                let qh = u32::from_le_bytes([block[2], block[3], block[4], block[5]]);
                let qs = &block[6..22];
                for j in 0..16 {
                    let b = qs[j];
                    let xh0 = (((qh >> j) & 1) << 4) as i32;
                    let xh1 = (((qh >> (j + 16)) & 1) << 4) as i32;
                    dst[j] = ((i32::from(b & 0x0F) | xh0) - 16) as f32 * d;
                    dst[j + 16] = ((i32::from(b >> 4) | xh1) - 16) as f32 * d;
                }
            }
        }
        GgmlType::Q5_1 => {
            for (block, dst) in row.as_chunks::<24>().0.iter().zip(out.as_chunks_mut::<32>().0.iter_mut()) {
                let d = lut[u16::from_le_bytes([block[0], block[1]]) as usize];
                let m = lut[u16::from_le_bytes([block[2], block[3]]) as usize];
                let qh = u32::from_le_bytes([block[4], block[5], block[6], block[7]]);
                let qs = &block[8..24];
                for j in 0..16 {
                    let b = qs[j];
                    let xh0 = (((qh >> j) & 1) << 4) as u8;
                    let xh1 = (((qh >> (j + 16)) & 1) << 4) as u8;
                    dst[j] = f32::from((b & 0x0F) | xh0) * d + m;
                    dst[j + 16] = f32::from((b >> 4) | xh1) * d + m;
                }
            }
        }
        GgmlType::Q8_0 => {
            for (block, dst) in row.as_chunks::<34>().0.iter().zip(out.as_chunks_mut::<32>().0.iter_mut()) {
                let d = lut[u16::from_le_bytes([block[0], block[1]]) as usize];
                let qs = &block[2..34];
                for j in 0..32 {
                    dst[j] = f32::from(qs[j] as i8) * d;
                }
            }
        }
        GgmlType::Q4K => {
            for (block, dst) in row.as_chunks::<144>().0.iter().zip(out.as_chunks_mut::<256>().0.iter_mut()) {
                let d = lut[u16::from_le_bytes([block[0], block[1]]) as usize];
                let dmin = lut[u16::from_le_bytes([block[2], block[3]]) as usize];
                let scales = &block[4..16];
                let qs = &block[16..144];
                for chunk in 0..4 {
                    let (sc1, m1) = get_scale_min_k4(chunk * 2, scales);
                    let (sc2, m2) = get_scale_min_k4(chunk * 2 + 1, scales);
                    let d1 = d * f32::from(sc1);
                    let min1 = dmin * f32::from(m1);
                    let d2 = d * f32::from(sc2);
                    let min2 = dmin * f32::from(m2);
                    let q = &qs[chunk * 32..chunk * 32 + 32];
                    let base = chunk * 64;
                    for l in 0..32 {
                        let b = q[l];
                        dst[base + l] = d1 * f32::from(b & 0x0F) - min1;
                        dst[base + 32 + l] = d2 * f32::from(b >> 4) - min2;
                    }
                }
            }
        }
        GgmlType::Q5K => {
            for (block, dst) in row.as_chunks::<176>().0.iter().zip(out.as_chunks_mut::<256>().0.iter_mut()) {
                let d = lut[u16::from_le_bytes([block[0], block[1]]) as usize];
                let dmin = lut[u16::from_le_bytes([block[2], block[3]]) as usize];
                let scales = &block[4..16];
                let qh = &block[16..48];
                let qs = &block[48..176];
                for chunk in 0..4 {
                    let (sc1, m1) = get_scale_min_k4(chunk * 2, scales);
                    let (sc2, m2) = get_scale_min_k4(chunk * 2 + 1, scales);
                    let d1 = d * f32::from(sc1);
                    let min1 = dmin * f32::from(m1);
                    let d2 = d * f32::from(sc2);
                    let min2 = dmin * f32::from(m2);
                    let u1 = 1u8 << (chunk * 2);
                    let u2 = 1u8 << (chunk * 2 + 1);
                    let q = &qs[chunk * 32..chunk * 32 + 32];
                    let base = chunk * 64;
                    for l in 0..32 {
                        let b = q[l];
                        let h = qh[l];
                        let v1 = (b & 0x0F) + if (h & u1) != 0 { 16 } else { 0 };
                        let v2 = (b >> 4) + if (h & u2) != 0 { 16 } else { 0 };
                        dst[base + l] = d1 * f32::from(v1) - min1;
                        dst[base + 32 + l] = d2 * f32::from(v2) - min2;
                    }
                }
            }
        }
        GgmlType::Q6K => {
            for (block, dst) in row.as_chunks::<210>().0.iter().zip(out.as_chunks_mut::<256>().0.iter_mut()) {
                let ql = &block[0..128];
                let qh = &block[128..192];
                let scales = &block[192..208];
                let d = lut[u16::from_le_bytes([block[208], block[209]]) as usize];
                for half in 0..2 {
                    let ql_off = half * 64;
                    let qh_off = half * 32;
                    let sc_off = half * 8;
                    let base = half * 128;
                    for l in 0..32 {
                        let is = l / 16;
                        let h = qh[qh_off + l];
                        let q1 = ((ql[ql_off + l] & 0x0F) | ((h & 3) << 4)) as i32 - 32;
                        let q2 = ((ql[ql_off + l + 32] & 0x0F) | (((h >> 2) & 3) << 4)) as i32 - 32;
                        let q3 = ((ql[ql_off + l] >> 4) | (((h >> 4) & 3) << 4)) as i32 - 32;
                        let q4 = ((ql[ql_off + l + 32] >> 4) | (((h >> 6) & 3) << 4)) as i32 - 32;
                        dst[base + l] = d * f32::from(scales[sc_off + is] as i8) * (q1 as f32);
                        dst[base + l + 32] = d * f32::from(scales[sc_off + is + 2] as i8) * (q2 as f32);
                        dst[base + l + 64] = d * f32::from(scales[sc_off + is + 4] as i8) * (q3 as f32);
                        dst[base + l + 96] = d * f32::from(scales[sc_off + is + 6] as i8) * (q4 as f32);
                    }
                }
            }
        }
    }
}

/// Fast quantized-weight × Q8-activation integer dot product (auto-vectorizes to AVX2 / NEON).
#[inline]
pub fn vec_dot_q8(ty: GgmlType, row: &[u8], xq: &[Q8Block], x_f32: &[f32]) -> f32 {
    let lut = f16_lut();
    match ty {
        GgmlType::Q4K => {
            let mut sum = 0.0f32;
            for (block, xbs) in row.as_chunks::<144>().0.iter().zip(xq.as_chunks::<8>().0.iter()) {
                let d = lut[u16::from_le_bytes([block[0], block[1]]) as usize];
                let dmin = lut[u16::from_le_bytes([block[2], block[3]]) as usize];
                let scales = &block[4..16];
                let q_chunks = block[16..144].as_chunks::<32>().0;
                let mut acc_d = 0.0f32;
                let mut acc_m = 0.0f32;
                for (chunk, q) in q_chunks.iter().enumerate() {
                    let (sc1, m1) = get_scale_min_k4(chunk * 2, scales);
                    let (sc2, m2) = get_scale_min_k4(chunk * 2 + 1, scales);
                    let xb1 = &xbs[chunk * 2];
                    let xb2 = &xbs[chunk * 2 + 1];
                    let mut isum1 = 0i32;
                    let mut isum2 = 0i32;
                    for l in 0..32 {
                        let b = q[l];
                        isum1 += i32::from(b & 0x0F) * i32::from(xb1.qs[l]);
                        isum2 += i32::from(b >> 4) * i32::from(xb2.qs[l]);
                    }
                    acc_d += f32::from(sc1) * xb1.d * (isum1 as f32) + f32::from(sc2) * xb2.d * (isum2 as f32);
                    acc_m += f32::from(m1) * xb1.d_sum + f32::from(m2) * xb2.d_sum;
                }
                sum += d * acc_d - dmin * acc_m;
            }
            sum
        }
        GgmlType::Q5K => {
            let mut sum = 0.0f32;
            for (block, xbs) in row.as_chunks::<176>().0.iter().zip(xq.as_chunks::<8>().0.iter()) {
                let d = lut[u16::from_le_bytes([block[0], block[1]]) as usize];
                let dmin = lut[u16::from_le_bytes([block[2], block[3]]) as usize];
                let scales = &block[4..16];
                let qh: &[u8; 32] = block[16..48].try_into().unwrap();
                let q_chunks = block[48..176].as_chunks::<32>().0;
                let mut acc_d = 0.0f32;
                let mut acc_m = 0.0f32;
                for (chunk, q) in q_chunks.iter().enumerate() {
                    let (sc1, m1) = get_scale_min_k4(chunk * 2, scales);
                    let (sc2, m2) = get_scale_min_k4(chunk * 2 + 1, scales);
                    let s1 = chunk * 2;
                    let s2 = s1 + 1;
                    let xb1 = &xbs[s1];
                    let xb2 = &xbs[s2];
                    let mut isum1 = 0i32;
                    let mut isum2 = 0i32;
                    for l in 0..32 {
                        let b = q[l];
                        let h = qh[l];
                        let v1 = i32::from(b & 0x0F) + (i32::from((h >> s1) & 1) << 4);
                        let v2 = i32::from(b >> 4) + (i32::from((h >> s2) & 1) << 4);
                        isum1 += v1 * i32::from(xb1.qs[l]);
                        isum2 += v2 * i32::from(xb2.qs[l]);
                    }
                    acc_d += f32::from(sc1) * xb1.d * (isum1 as f32) + f32::from(sc2) * xb2.d * (isum2 as f32);
                    acc_m += f32::from(m1) * xb1.d_sum + f32::from(m2) * xb2.d_sum;
                }
                sum += d * acc_d - dmin * acc_m;
            }
            sum
        }
        GgmlType::Q6K => {
            let mut sum = 0.0f32;
            for (block, xbs) in row.as_chunks::<210>().0.iter().zip(xq.as_chunks::<8>().0.iter()) {
                let ql = &block[0..128];
                let qh = &block[128..192];
                let scales = &block[192..208];
                let d = lut[u16::from_le_bytes([block[208], block[209]]) as usize];
                let mut acc = 0.0f32;
                for half in 0..2 {
                    let ql_off = half * 64;
                    let qh_off = half * 32;
                    let sc_off = half * 8;
                    let xb0 = &xbs[half * 4];
                    let xb1 = &xbs[half * 4 + 1];
                    let xb2 = &xbs[half * 4 + 2];
                    let xb3 = &xbs[half * 4 + 3];
                    let (mut s0a, mut s0b, mut s1a, mut s1b) = (0i32, 0i32, 0i32, 0i32);
                    let (mut s2a, mut s2b, mut s3a, mut s3b) = (0i32, 0i32, 0i32, 0i32);
                    for l in 0..16 {
                        let h = qh[qh_off + l];
                        let q1 = ((ql[ql_off + l] & 0x0F) | ((h & 3) << 4)) as i32 - 32;
                        let q2 = ((ql[ql_off + l + 32] & 0x0F) | (((h >> 2) & 3) << 4)) as i32 - 32;
                        let q3 = ((ql[ql_off + l] >> 4) | (((h >> 4) & 3) << 4)) as i32 - 32;
                        let q4 = ((ql[ql_off + l + 32] >> 4) | (((h >> 6) & 3) << 4)) as i32 - 32;
                        s0a += q1 * i32::from(xb0.qs[l]);
                        s1a += q2 * i32::from(xb1.qs[l]);
                        s2a += q3 * i32::from(xb2.qs[l]);
                        s3a += q4 * i32::from(xb3.qs[l]);
                    }
                    for l in 16..32 {
                        let h = qh[qh_off + l];
                        let q1 = ((ql[ql_off + l] & 0x0F) | ((h & 3) << 4)) as i32 - 32;
                        let q2 = ((ql[ql_off + l + 32] & 0x0F) | (((h >> 2) & 3) << 4)) as i32 - 32;
                        let q3 = ((ql[ql_off + l] >> 4) | (((h >> 4) & 3) << 4)) as i32 - 32;
                        let q4 = ((ql[ql_off + l + 32] >> 4) | (((h >> 6) & 3) << 4)) as i32 - 32;
                        s0b += q1 * i32::from(xb0.qs[l]);
                        s1b += q2 * i32::from(xb1.qs[l]);
                        s2b += q3 * i32::from(xb2.qs[l]);
                        s3b += q4 * i32::from(xb3.qs[l]);
                    }
                    acc += xb0.d * (f32::from(scales[sc_off] as i8) * (s0a as f32) + f32::from(scales[sc_off + 1] as i8) * (s0b as f32))
                        + xb1.d * (f32::from(scales[sc_off + 2] as i8) * (s1a as f32) + f32::from(scales[sc_off + 3] as i8) * (s1b as f32))
                        + xb2.d * (f32::from(scales[sc_off + 4] as i8) * (s2a as f32) + f32::from(scales[sc_off + 5] as i8) * (s2b as f32))
                        + xb3.d * (f32::from(scales[sc_off + 6] as i8) * (s3a as f32) + f32::from(scales[sc_off + 7] as i8) * (s3b as f32));
                }
                sum += d * acc;
            }
            sum
        }
        GgmlType::Q4_0 => {
            let mut sum = 0.0f32;
            for (block, xb) in row.as_chunks::<18>().0.iter().zip(xq.iter()) {
                let d = lut[u16::from_le_bytes([block[0], block[1]]) as usize];
                let qs: &[u8; 16] = block[2..18].try_into().unwrap();
                let mut isum = 0i32;
                for j in 0..16 {
                    let b = qs[j];
                    isum += i32::from(b & 0x0F) * i32::from(xb.qs[j]) + i32::from(b >> 4) * i32::from(xb.qs[j + 16]);
                }
                sum += d * (xb.d * (isum as f32) - 8.0 * xb.d_sum);
            }
            sum
        }
        GgmlType::Q4_1 => {
            let mut sum = 0.0f32;
            for (block, xb) in row.as_chunks::<20>().0.iter().zip(xq.iter()) {
                let d = lut[u16::from_le_bytes([block[0], block[1]]) as usize];
                let m = lut[u16::from_le_bytes([block[2], block[3]]) as usize];
                let qs: &[u8; 16] = block[4..20].try_into().unwrap();
                let mut isum = 0i32;
                for j in 0..16 {
                    let b = qs[j];
                    isum += i32::from(b & 0x0F) * i32::from(xb.qs[j]) + i32::from(b >> 4) * i32::from(xb.qs[j + 16]);
                }
                sum += d * xb.d * (isum as f32) + m * xb.d_sum;
            }
            sum
        }
        GgmlType::Q5_0 => {
            let mut sum = 0.0f32;
            for (block, xb) in row.as_chunks::<22>().0.iter().zip(xq.iter()) {
                let d = lut[u16::from_le_bytes([block[0], block[1]]) as usize];
                let qh = u32::from_le_bytes([block[2], block[3], block[4], block[5]]);
                let qs: &[u8; 16] = block[6..22].try_into().unwrap();
                let mut isum = 0i32;
                for j in 0..16 {
                    let b = qs[j];
                    let xh0 = (((qh >> j) & 1) << 4) as i32;
                    let xh1 = (((qh >> (j + 16)) & 1) << 4) as i32;
                    let v0 = i32::from(b & 0x0F) | xh0;
                    let v1 = i32::from(b >> 4) | xh1;
                    isum += v0 * i32::from(xb.qs[j]) + v1 * i32::from(xb.qs[j + 16]);
                }
                sum += d * (xb.d * (isum as f32) - 16.0 * xb.d_sum);
            }
            sum
        }
        GgmlType::Q5_1 => {
            let mut sum = 0.0f32;
            for (block, xb) in row.as_chunks::<24>().0.iter().zip(xq.iter()) {
                let d = lut[u16::from_le_bytes([block[0], block[1]]) as usize];
                let m = lut[u16::from_le_bytes([block[2], block[3]]) as usize];
                let qh = u32::from_le_bytes([block[4], block[5], block[6], block[7]]);
                let qs: &[u8; 16] = block[8..24].try_into().unwrap();
                let mut isum = 0i32;
                for j in 0..16 {
                    let b = qs[j];
                    let xh0 = (((qh >> j) & 1) << 4) as i32;
                    let xh1 = (((qh >> (j + 16)) & 1) << 4) as i32;
                    let v0 = i32::from(b & 0x0F) | xh0;
                    let v1 = i32::from(b >> 4) | xh1;
                    isum += v0 * i32::from(xb.qs[j]) + v1 * i32::from(xb.qs[j + 16]);
                }
                sum += d * xb.d * (isum as f32) + m * xb.d_sum;
            }
            sum
        }
        GgmlType::Q8_0 => {
            let mut sum = 0.0f32;
            for (block, xb) in row.as_chunks::<34>().0.iter().zip(xq.iter()) {
                let d = lut[u16::from_le_bytes([block[0], block[1]]) as usize];
                let qs: &[u8; 32] = block[2..34].try_into().unwrap();
                let mut isum = 0i32;
                for j in 0..32 {
                    isum += i32::from(qs[j] as i8) * i32::from(xb.qs[j]);
                }
                sum += d * xb.d * (isum as f32);
            }
            sum
        }
        GgmlType::F16 => {
            let mut acc = [0.0f32; 8];
            let (w_chunks, w_rem) = row.as_chunks::<16>();
            let (x_chunks, x_rem) = x_f32.as_chunks::<8>();
            for (wc, xc) in w_chunks.iter().zip(x_chunks.iter()) {
                for k in 0..8 {
                    acc[k] += lut[u16::from_le_bytes([wc[k * 2], wc[k * 2 + 1]]) as usize] * xc[k];
                }
            }
            let mut sum = acc[0] + acc[1] + acc[2] + acc[3] + acc[4] + acc[5] + acc[6] + acc[7];
            for (wc, &xv) in w_rem.as_chunks::<2>().0.iter().zip(x_rem.iter()) {
                sum += lut[u16::from_le_bytes(*wc) as usize] * xv;
            }
            sum
        }
        GgmlType::Bf16 => {
            let mut sum = 0.0f32;
            for (chunk, &xv) in row.as_chunks::<2>().0.iter().zip(x_f32.iter()) {
                sum += bf16_to_f32(chunk[0], chunk[1]) * xv;
            }
            sum
        }
        GgmlType::F32 => {
            let mut acc = [0.0f32; 8];
            let (w_chunks, w_rem) = row.as_chunks::<32>();
            let (x_chunks, x_rem) = x_f32.as_chunks::<8>();
            for (wc, xc) in w_chunks.iter().zip(x_chunks.iter()) {
                for k in 0..8 {
                    let o = k * 4;
                    acc[k] += f32::from_le_bytes([wc[o], wc[o + 1], wc[o + 2], wc[o + 3]]) * xc[k];
                }
            }
            let mut sum = acc[0] + acc[1] + acc[2] + acc[3] + acc[4] + acc[5] + acc[6] + acc[7];
            for (wc, &xv) in w_rem.as_chunks::<4>().0.iter().zip(x_rem.iter()) {
                sum += f32::from_le_bytes(*wc) * xv;
            }
            sum
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn q4_k_q8_dot_matches_dequant_dot() {
        let mut block = [0u8; 144];
        block[0] = 0x00;
        block[1] = 0x38;
        block[2] = 0x00;
        block[3] = 0x34;
        for (i, b) in block[4..16].iter_mut().enumerate() {
            *b = ((i as u8).wrapping_mul(17) ^ 0x2A) & 0x3F;
        }
        for (i, b) in block[16..144].iter_mut().enumerate() {
            *b = (i as u8).wrapping_mul(31).wrapping_add(7);
        }
        let x: Vec<f32> = (0..256).map(|i| ((i as f32) - 128.0) * 0.013).collect();
        let xq = quantize_q8_blocks(&x);
        let mut deq = [0.0f32; 256];
        dequantize_row(GgmlType::Q4K, &block, &mut deq);
        let expected: f32 = deq.iter().zip(&x).map(|(a, b)| a * b).sum();
        let got = vec_dot_q8(GgmlType::Q4K, &block, &xq, &x);
        let rel = (expected - got).abs() / expected.abs().max(1.0);
        assert!(rel < 0.015, "expected={expected} got={got} rel={rel}");
    }

    #[test]
    fn q6_k_q5_k_q4_0_and_q8_0_dots_match_dequant() {
        let x32: Vec<f32> = (0..32).map(|i| (i as f32 - 15.0) * 0.05).collect();
        let xq32 = quantize_q8_blocks(&x32);

        let mut b4 = [0u8; 18];
        b4[0] = 0x00;
        b4[1] = 0x3C;
        for (i, b) in b4[2..18].iter_mut().enumerate() {
            *b = ((i as u8) << 4) | (15 - i as u8);
        }
        let mut d4 = [0.0f32; 32];
        dequantize_row(GgmlType::Q4_0, &b4, &mut d4);
        let exp4: f32 = d4.iter().zip(&x32).map(|(a, b)| a * b).sum();
        let got4 = vec_dot_q8(GgmlType::Q4_0, &b4, &xq32, &x32);
        assert!((exp4 - got4).abs() < 0.25, "q4_0 exp={exp4} got={got4}");

        let mut b8 = [0u8; 34];
        b8[0] = 0x00;
        b8[1] = 0x38;
        for (i, b) in b8[2..34].iter_mut().enumerate() {
            *b = ((i as i8) * 3 - 40) as u8;
        }
        let mut d8 = [0.0f32; 32];
        dequantize_row(GgmlType::Q8_0, &b8, &mut d8);
        let exp8: f32 = d8.iter().zip(&x32).map(|(a, b)| a * b).sum();
        let got8 = vec_dot_q8(GgmlType::Q8_0, &b8, &xq32, &x32);
        assert!((exp8 - got8).abs() < 0.5, "q8_0 exp={exp8} got={got8}");

        let x256: Vec<f32> = (0..256).map(|i| (i as f32 - 100.0) * 0.01).collect();
        let xq256 = quantize_q8_blocks(&x256);
        let mut b6 = [0u8; 210];
        for (i, b) in b6[0..208].iter_mut().enumerate() {
            *b = (i as u8).wrapping_mul(29);
        }
        b6[208] = 0x00;
        b6[209] = 0x34;
        let mut d6 = [0.0f32; 256];
        dequantize_row(GgmlType::Q6K, &b6, &mut d6);
        let exp6: f32 = d6.iter().zip(&x256).map(|(a, b)| a * b).sum();
        let got6 = vec_dot_q8(GgmlType::Q6K, &b6, &xq256, &x256);
        let rel6 = (exp6 - got6).abs() / exp6.abs().max(1.0);
        assert!(rel6 < 0.02, "q6_k exp={exp6} got={got6} rel={rel6}");

        let mut b5 = [0u8; 176];
        b5[0] = 0x00;
        b5[1] = 0x38;
        b5[2] = 0x00;
        b5[3] = 0x34;
        for (i, b) in b5[4..176].iter_mut().enumerate() {
            *b = (i as u8).wrapping_mul(23);
        }
        let mut d5 = [0.0f32; 256];
        dequantize_row(GgmlType::Q5K, &b5, &mut d5);
        let exp5: f32 = d5.iter().zip(&x256).map(|(a, b)| a * b).sum();
        let got5 = vec_dot_q8(GgmlType::Q5K, &b5, &xq256, &x256);
        let rel5 = (exp5 - got5).abs() / exp5.abs().max(1.0);
        assert!(rel5 < 0.02, "q5_k exp={exp5} got={got5} rel={rel5}");
    }
}
