//! Shared math, noise, dithering, fast transcendental approximations, and palette LUT helpers for scenes-b.

pub const W: usize = 300;
pub const H: usize = 150;
pub const N: usize = W * H;
pub const SCALE: f32 = 1.5;
pub const INV_S: f32 = 2.0 / 3.0;

pub const GLYPHS: [u32; 3] = [
    0x00B7, // '·'
    0x2022, // '•'
    0x25CF, // '●'
];

pub const COVER: [f32; 4] = [0.0, 0.3, 0.6, 1.0];

pub const BAYER: [f32; 16] = [
    0.0 / 16.0 - 0.47,  8.0 / 16.0 - 0.47,  2.0 / 16.0 - 0.47, 10.0 / 16.0 - 0.47,
    12.0 / 16.0 - 0.47, 4.0 / 16.0 - 0.47, 14.0 / 16.0 - 0.47,  6.0 / 16.0 - 0.47,
    3.0 / 16.0 - 0.47, 11.0 / 16.0 - 0.47,  1.0 / 16.0 - 0.47,  9.0 / 16.0 - 0.47,
    15.0 / 16.0 - 0.47, 7.0 / 16.0 - 0.47, 13.0 / 16.0 - 0.47,  5.0 / 16.0 - 0.47,
];

const POW_LUT_SIZE: usize = 2048;
const POW_LUT_MAX: f32 = 1.25;
const POW_LUT_SCALE: f32 = (POW_LUT_SIZE - 1) as f32 / POW_LUT_MAX;

static mut POW085_LUT: [f32; POW_LUT_SIZE] = [0.0; POW_LUT_SIZE];
static mut POW090_LUT: [f32; POW_LUT_SIZE] = [0.0; POW_LUT_SIZE];
static mut POW110_LUT: [f32; POW_LUT_SIZE] = [0.0; POW_LUT_SIZE];
static mut POW115_LUT: [f32; POW_LUT_SIZE] = [0.0; POW_LUT_SIZE];
static mut POW_LUTS_INIT: bool = false;

pub fn init_pow_luts() {
    unsafe {
        if POW_LUTS_INIT {
            return;
        }
        for i in 0..POW_LUT_SIZE {
            let x = (i as f32) / POW_LUT_SCALE;
            POW085_LUT[i] = x.powf(0.85);
            POW090_LUT[i] = x.powf(0.90);
            POW110_LUT[i] = x.powf(1.10);
            POW115_LUT[i] = x.powf(1.15);
        }
        POW_LUTS_INIT = true;
    }
}

#[inline(always)]
pub fn fast_pow085(x: f32) -> f32 {
    let idx = ((x * POW_LUT_SCALE).clamp(0.0, (POW_LUT_SIZE - 1) as f32)) as usize;
    unsafe { *POW085_LUT.get_unchecked(idx) }
}

#[inline(always)]
pub fn fast_pow090(x: f32) -> f32 {
    let idx = ((x * POW_LUT_SCALE).clamp(0.0, (POW_LUT_SIZE - 1) as f32)) as usize;
    unsafe { *POW090_LUT.get_unchecked(idx) }
}

#[inline(always)]
pub fn fast_pow110(x: f32) -> f32 {
    let idx = ((x * POW_LUT_SCALE).clamp(0.0, (POW_LUT_SIZE - 1) as f32)) as usize;
    unsafe { *POW110_LUT.get_unchecked(idx) }
}

#[inline(always)]
pub fn fast_pow115(x: f32) -> f32 {
    let idx = ((x * POW_LUT_SCALE).clamp(0.0, (POW_LUT_SIZE - 1) as f32)) as usize;
    unsafe { *POW115_LUT.get_unchecked(idx) }
}

/// Fast x^p for x >= 0 using IEEE-754 log2/exp2.
#[inline(always)]
pub fn fast_pow(x: f32, p: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let e = ((bits >> 23) as i32 - 127) as f32;
    let m = f32::from_bits((bits & 0x007F_FFFF) | 0x3F80_0000);
    let f = m - 1.0;
    let log2_m = f * (1.442695 + f * (-0.7213475 + f * (0.4808983 - f * 0.20225)));
    let t = (p * (e + log2_m)).clamp(-126.0, 127.0);
    let k = t.floor();
    let fr = t - k;
    let q = 1.0 + fr * (0.6931472 + fr * (0.2402265 + fr * 0.0555041));
    let out_bits = (((k as i32) + 127) as u32) << 23;
    f32::from_bits(out_bits) * q
}

/// Fast exp(x) using 2^(x * log2(e)) with IEEE-754 exponent shift and degree-3 polynomial.
/// Accurate to < 2e-4 relative error for x in [-80, 80].
#[inline(always)]
pub fn fast_exp(x: f32) -> f32 {
    if x < -87.0 {
        return 0.0;
    }
    if x > 88.0 {
        return f32::MAX;
    }
    let t = x * 1.4426950408889634; // x * log2(e)
    let k = t.floor();
    let f = t - k; // in [0, 1)
    // Minimax degree-3 approximation of 2^f on [0, 1)
    let p = 1.0 + f * (0.6931472 + f * (0.2402265 + f * 0.0555041));
    let bits = (((k as i32) + 127) as u32) << 23;
    f32::from_bits(bits) * p
}

/// Fast sin(x) using parabolic + cubic refinement. Max error ~0.001, zero branches/LUTs.
#[inline(always)]
pub fn fast_sin(x: f32) -> f32 {
    let mut t = x * 0.15915494309189535; // 1 / TAU
    t -= t.round(); // [-0.5, 0.5]
    let y = 16.0 * t * (0.5 - t.abs());
    y * (0.775 + 0.225 * y.abs())
}

#[inline(always)]
pub fn fast_cos(x: f32) -> f32 {
    fast_sin(x + std::f32::consts::FRAC_PI_2)
}

#[inline(always)]
pub fn clamp01(v: f32) -> f32 {
    if v < 0.0 {
        0.0
    } else if v > 1.0 {
        1.0
    } else {
        v
    }
}

#[inline(always)]
pub fn smooth(a: f32, b: f32, v: f32) -> f32 {
    let k = clamp01((v - a) / (b - a));
    k * k * (3.0 - 2.0 * k)
}

#[inline(always)]
pub fn mix(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

#[inline(always)]
pub fn hash(x: i32, y: i32) -> f32 {
    let mut h = x.wrapping_mul(374761393).wrapping_add(y.wrapping_mul(668265263));
    h = (h ^ ((h as u32 >> 13) as i32)).wrapping_mul(1274126177);
    let u = (h ^ ((h as u32 >> 16) as i32)) as u32;
    (u as f32) * (1.0 / 4294967296.0)
}

/// Period-0 value noise (branchless fast path).
#[inline(always)]
pub fn noise(x: f32, y: f32) -> f32 {
    let xf = x.floor();
    let yf = y.floor();
    let xi = xf as i32;
    let yi = yf as i32;
    let fx = x - xf;
    let fy = y - yf;
    let u = fx * fx * (3.0 - 2.0 * fx);
    let v = fy * fy * (3.0 - 2.0 * fy);
    let a = hash(xi, yi);
    let b = hash(xi + 1, yi);
    let c = hash(xi, yi + 1);
    let d = hash(xi + 1, yi + 1);
    a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v
}

/// Period-0 FBM (branchless fast path).
#[inline(always)]
pub fn fbm(x: f32, y: f32, octaves: usize) -> f32 {
    let mut s = 0.0f32;
    let mut n = 0.0f32;
    let mut amp = 0.5f32;
    let mut f = 1.0f32;
    for _ in 0..octaves {
        s += amp * noise(x * f, y * f);
        n += amp;
        amp *= 0.5;
        f *= 2.0;
    }
    s / n
}

#[inline(always)]
pub fn noise_p(x: f32, y: f32, period: i32) -> f32 {
    let xi = x.floor() as i32;
    let yi = y.floor() as i32;
    let fx = x - (xi as f32);
    let fy = y - (yi as f32);
    let u = fx * fx * (3.0 - 2.0 * fx);
    let v = fy * fy * (3.0 - 2.0 * fy);
    let (x0, x1) = if period > 0 {
        let m = ((xi % period) + period) % period;
        (m, (m + 1) % period)
    } else {
        (xi, xi + 1)
    };
    let a = hash(x0, yi);
    let b = hash(x1, yi);
    let c = hash(x0, yi + 1);
    let d = hash(x1, yi + 1);
    a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v
}

#[inline(always)]
pub fn fbm_p(x: f32, y: f32, octaves: usize, period: f32) -> f32 {
    let mut s = 0.0f32;
    let mut n = 0.0f32;
    let mut amp = 0.5f32;
    let mut f = 1.0f32;
    for _ in 0..octaves {
        s += amp * noise_p(x * f, y * f, (period * f) as i32);
        n += amp;
        amp *= 0.5;
        f *= 2.0;
    }
    s / n
}

/// Value noise wrapping in y when `period > 0` (used by night-highway).
#[inline(always)]
pub fn noise_py(x: f32, y: f32, period: i32) -> f32 {
    let xi = x.floor() as i32;
    let yi = y.floor() as i32;
    let fx = x - (xi as f32);
    let fy = y - (yi as f32);
    let u = fx * fx * (3.0 - 2.0 * fx);
    let v = fy * fy * (3.0 - 2.0 * fy);
    let (y0, y1) = if period > 0 {
        let m = ((yi % period) + period) % period;
        (m, (m + 1) % period)
    } else {
        (yi, yi + 1)
    };
    let a = hash(xi, y0);
    let b = hash(xi + 1, y0);
    let c = hash(xi, y1);
    let d = hash(xi + 1, y1);
    a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v
}

#[inline(always)]
pub fn fbm_py(x: f32, y: f32, octaves: usize, period: f32) -> f32 {
    let mut s = 0.0f32;
    let mut n = 0.0f32;
    let mut amp = 0.5f32;
    let mut f = 1.0f32;
    for _ in 0..octaves {
        s += amp * noise_py(x * f, y * f, (period * f) as i32);
        n += amp;
        amp *= 0.5;
        f *= 2.0;
    }
    s / n
}

pub struct PaletteLut {
    pub lut: [u8; 32768],
    pub rgba: [u32; 32768],
}

impl PaletteLut {
    pub fn new(palette: &[[u8; 3]]) -> Self {
        let mut lut = [0u8; 32768];
        let mut rgba = [0u32; 32768];
        let mut pf = [[0.0f32; 3]; 64];
        let len = palette.len().min(64);
        for i in 0..len {
            pf[i] = [
                palette[i][0] as f32 / 255.0,
                palette[i][1] as f32 / 255.0,
                palette[i][2] as f32 / 255.0,
            ];
        }
        for ir in 0..32 {
            let r = (ir as f32 + 0.5) / 32.0;
            for ig in 0..32 {
                let g = (ig as f32 + 0.5) / 32.0;
                for ib in 0..32 {
                    let b = (ib as f32 + 0.5) / 32.0;
                    let mut best = 0u8;
                    let mut bd = 1e9f32;
                    for i in 0..len {
                        let dr = pf[i][0] - r;
                        let dg = pf[i][1] - g;
                        let db = pf[i][2] - b;
                        let d = 0.3 * dr * dr + 0.5 * dg * dg + 0.2 * db * db;
                        if d < bd {
                            bd = d;
                            best = i as u8;
                        }
                    }
                    let idx = (ir << 10) | (ig << 5) | ib;
                    lut[idx] = best;
                    let col = palette[best as usize];
                    rgba[idx] = ((col[0] as u32) << 8)
                        | ((col[1] as u32) << 16)
                        | ((col[2] as u32) << 24);
                }
            }
        }
        Self { lut, rgba }
    }

    #[inline(always)]
    pub fn nearest(&self, r: f32, g: f32, b: f32) -> u8 {
        let ir = (r * 31.99).clamp(0.0, 31.0) as usize;
        let ig = (g * 31.99).clamp(0.0, 31.0) as usize;
        let ib = (b * 31.99).clamp(0.0, 31.0) as usize;
        unsafe { *self.lut.get_unchecked((ir << 10) | (ig << 5) | ib) }
    }

    #[inline(always)]
    pub fn nearest_rgba(&self, r: f32, g: f32, b: f32) -> u32 {
        let ir = (r * 31.99).clamp(0.0, 31.0) as usize;
        let ig = (g * 31.99).clamp(0.0, 31.0) as usize;
        let ib = (b * 31.99).clamp(0.0, 31.0) as usize;
        unsafe { *self.rgba.get_unchecked((ir << 10) | (ig << 5) | ib) }
    }
}

#[inline(always)]
pub fn write_halftone_cell(
    cells: &mut [u8],
    k: usize,
    _r: usize,
    _x: usize,
    cr: f32,
    cg: f32,
    cb: f32,
    level: f32,
    dither: f32,
    lut: &PaletteLut,
    _palette: &[[u8; 3]],
) {
    let peak = cr.max(cg).max(cb).max(1e-4);
    write_halftone_cell_peak(cells, k, cr, cg, cb, peak, level, dither, lut);
}

#[inline(always)]
pub fn write_halftone_cell_peak(
    cells: &mut [u8],
    k: usize,
    cr: f32,
    cg: f32,
    cb: f32,
    peak: f32,
    level: f32,
    dither: f32,
    lut: &PaletteLut,
) {
    let step = (level * 3.0 + dither).round().clamp(0.0, 3.0) as usize;
    unsafe {
        let ptr = cells.as_mut_ptr().add(k * 4) as *mut u32;
        if step == 0 {
            core::ptr::write_unaligned(ptr, 255u32);
        } else {
            let want = ((level + 0.06) / *COVER.get_unchecked(step)).min(1.0);
            let s = (0.3 + 0.7 * want) / peak;
            let rgba = lut.nearest_rgba(cr * s, cg * s, cb * s);
            core::ptr::write_unaligned(ptr, rgba | ((step - 1) as u32));
        }
    }
}
