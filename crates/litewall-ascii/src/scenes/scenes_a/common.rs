pub const W: usize = 300;
pub const H: usize = 150;
pub const N: usize = W * H;
pub const INV_S: f32 = 2.0 / 3.0;
pub const SCALE: f32 = 1.5;

/// UTF-32 codepoints for "·•●" (indices 0, 1, 2). Space is 255 (empty).
pub const GLYPHS: [u32; 3] = [0x00B7, 0x2022, 0x25CF];

pub const COVER: [f32; 4] = [0.0, 0.3, 0.6, 1.0];

pub const BAYER: [f32; 16] = [
    0.0 / 16.0 - 0.47,  8.0 / 16.0 - 0.47,  2.0 / 16.0 - 0.47, 10.0 / 16.0 - 0.47,
    12.0 / 16.0 - 0.47, 4.0 / 16.0 - 0.47, 14.0 / 16.0 - 0.47,  6.0 / 16.0 - 0.47,
    3.0 / 16.0 - 0.47, 11.0 / 16.0 - 0.47,  1.0 / 16.0 - 0.47,  9.0 / 16.0 - 0.47,
    15.0 / 16.0 - 0.47, 7.0 / 16.0 - 0.47, 13.0 / 16.0 - 0.47,  5.0 / 16.0 - 0.47,
];

const EXP_N: usize = 2048;
const EXP_MAX: f32 = 12.0;
const EXP_SCALE: f32 = (EXP_N - 1) as f32 / EXP_MAX;

const SIN_N: usize = 2048;
const SIN_SCALE: f32 = SIN_N as f32 / core::f32::consts::TAU;

const POW_N: usize = 1024;
const POW_MAX: f32 = 2.0;
const POW_SCALE: f32 = (POW_N - 1) as f32 / POW_MAX;

struct MathLuts {
    exp_neg: [f32; EXP_N],
    sin_tbl: [f32; SIN_N + 1],
    pow085: [f32; POW_N],
    pow110: [f32; POW_N],
    pow072: [f32; POW_N],
    pow075: [f32; POW_N],
    pow092: [f32; POW_N],
}

static mut MATH_LUTS_INIT: bool = false;
static mut MATH_LUTS: MathLuts = MathLuts {
    exp_neg: [0.0; EXP_N],
    sin_tbl: [0.0; SIN_N + 1],
    pow085: [0.0; POW_N],
    pow110: [0.0; POW_N],
    pow072: [0.0; POW_N],
    pow075: [0.0; POW_N],
    pow092: [0.0; POW_N],
};

#[allow(static_mut_refs)]
#[inline(always)]
fn math_luts() -> &'static MathLuts {
    unsafe { &MATH_LUTS }
}

#[allow(static_mut_refs)]
pub fn init_math_luts() {
    unsafe {
        if MATH_LUTS_INIT {
            return;
        }
        MATH_LUTS_INIT = true;
        for i in 0..EXP_N {
            let x = (i as f32) / EXP_SCALE;
            MATH_LUTS.exp_neg[i] = (-x).exp();
        }
        for i in 0..=SIN_N {
            let x = (i as f32) * core::f32::consts::TAU / (SIN_N as f32);
            MATH_LUTS.sin_tbl[i] = x.sin();
        }
        for i in 0..POW_N {
            let x = (i as f32) / POW_SCALE;
            MATH_LUTS.pow085[i] = x.powf(0.85);
            MATH_LUTS.pow110[i] = x.powf(1.1);
            MATH_LUTS.pow072[i] = x.powf(0.72);
            MATH_LUTS.pow075[i] = x.powf(0.75);
            MATH_LUTS.pow092[i] = x.powf(0.92);
        }
    }
}

#[inline(always)]
pub fn fast_exp_neg(x: f32) -> f32 {
    if x <= 0.0 {
        return (-x).exp();
    }
    if x >= EXP_MAX {
        return 0.0;
    }
    let f = x * EXP_SCALE;
    let i = f as usize;
    let t = f - (i as f32);
    let tbl = &math_luts().exp_neg;
    unsafe {
        let a = *tbl.get_unchecked(i);
        let b = *tbl.get_unchecked(i + 1);
        a + (b - a) * t
    }
}

#[inline(always)]
pub fn fast_exp(x: f32) -> f32 {
    if x <= 0.0 {
        fast_exp_neg(-x)
    } else {
        x.exp()
    }
}

#[inline(always)]
pub fn fast_sin(x: f32) -> f32 {
    let f = x * SIN_SCALE;
    let fl = f.floor();
    let t = f - fl;
    let i = (fl as i32 as usize) & (SIN_N - 1);
    let tbl = &math_luts().sin_tbl;
    unsafe {
        let a = *tbl.get_unchecked(i);
        let b = *tbl.get_unchecked(i + 1);
        a + (b - a) * t
    }
}

#[inline(always)]
pub fn fast_cos(x: f32) -> f32 {
    fast_sin(x + core::f32::consts::FRAC_PI_2)
}

#[inline(always)]
fn lookup_pow(tbl: &[f32; POW_N], x: f32, p: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= POW_MAX {
        return x.powf(p);
    }
    let f = x * POW_SCALE;
    let i = f as usize;
    let t = f - (i as f32);
    unsafe {
        let a = *tbl.get_unchecked(i);
        let b = *tbl.get_unchecked(i + 1);
        a + (b - a) * t
    }
}

#[inline(always)]
pub fn fast_pow085(x: f32) -> f32 {
    lookup_pow(&math_luts().pow085, x, 0.85)
}

#[inline(always)]
pub fn fast_pow110(x: f32) -> f32 {
    lookup_pow(&math_luts().pow110, x, 1.1)
}

#[inline(always)]
pub fn fast_pow072(x: f32) -> f32 {
    lookup_pow(&math_luts().pow072, x, 0.72)
}

#[inline(always)]
pub fn fast_pow075(x: f32) -> f32 {
    lookup_pow(&math_luts().pow075, x, 0.75)
}

#[inline(always)]
pub fn fast_pow092(x: f32) -> f32 {
    lookup_pow(&math_luts().pow092, x, 0.92)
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
    let mut h = x.wrapping_mul(374761393).wrapping_add(y.wrapping_mul(668265263)) as u32;
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    ((h ^ (h >> 16)) as f32) * (1.0 / 4294967296.0)
}

#[inline(always)]
pub fn noise(x: f32, y: f32) -> f32 {
    let xi = x.floor() as i32;
    let yi = y.floor() as i32;
    let fx = x - (xi as f32);
    let fy = y - (yi as f32);
    let u = fx * fx * (3.0 - 2.0 * fx);
    let v = fy * fy * (3.0 - 2.0 * fy);
    let a = hash(xi, yi);
    let b = hash(xi + 1, yi);
    let c = hash(xi, yi + 1);
    let d = hash(xi + 1, yi + 1);
    a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v
}

#[inline(always)]
pub fn noise2(x: f32, y: f32) -> f32 {
    let xi = x.floor() as i32;
    let yi = y.floor() as i32;
    let fx = x - (xi as f32);
    let fy = y - (yi as f32);
    let u = fx * fx * (3.0 - 2.0 * fx);
    let v = fy * fy * (3.0 - 2.0 * fy);
    let a = hash(xi, yi);
    let b = hash(xi + 1, yi);
    let c = hash(xi, yi + 1);
    let d = hash(xi + 1, yi + 1);
    a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v
}

#[inline(always)]
pub fn noise_p(x: f32, y: f32, period: i32) -> f32 {
    let xi = x.floor() as i32;
    let yi = y.floor() as i32;
    let fx = x - (xi as f32);
    let fy = y - (yi as f32);
    let u = fx * fx * (3.0 - 2.0 * fx);
    let v = fy * fy * (3.0 - 2.0 * fy);
    let (x0, x1) = if period != 0 {
        let p0 = xi.rem_euclid(period);
        (p0, (p0 + 1) % period)
    } else {
        (xi, xi + 1)
    };
    let a = hash(x0, yi);
    let b = hash(x1, yi);
    let c = hash(x0, yi + 1);
    let d = hash(x1, yi + 1);
    a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v
}

#[inline]
pub fn fbm(x: f32, y: f32, octaves: usize) -> f32 {
    let mut s = 0.0;
    let mut n = 0.0;
    let mut amp = 0.5;
    let mut f = 1.0;
    for _ in 0..octaves {
        s += amp * noise(x * f, y * f);
        n += amp;
        amp *= 0.5;
        f *= 2.0;
    }
    s / n
}

#[inline]
pub fn fbm_p(x: f32, y: f32, octaves: usize, period: f32) -> f32 {
    let mut s = 0.0;
    let mut n = 0.0;
    let mut amp = 0.5;
    let mut f = 1.0;
    for _ in 0..octaves {
        s += amp * noise_p(x * f, y * f, (period * f) as i32);
        n += amp;
        amp *= 0.5;
        f *= 2.0;
    }
    s / n
}

#[inline]
pub fn ridged(x: f32, y: f32, octaves: usize) -> f32 {
    let mut s = 0.0;
    let mut n = 0.0;
    let mut amp = 0.5;
    let mut f = 1.0;
    for i in 0..octaves {
        let v = 1.0 - (2.0 * noise(x * f + (i as f32) * 17.3, y * f) - 1.0).abs();
        s += amp * v * v;
        n += amp;
        amp *= 0.5;
        f *= 2.1;
    }
    s / n
}

pub struct PaletteLut {
    pub rgb: &'static [[u8; 3]],
    pub lut: Vec<u8>,
    pub lut_rgb: Vec<[u8; 3]>,
}

impl PaletteLut {
    pub fn new(rgb: &'static [[u8; 3]]) -> Self {
        init_math_luts();
        let mut lut = vec![0u8; 32768];
        let mut lut_rgb = vec![[0u8; 3]; 32768];
        let mut pal_f = [[0.0f32; 3]; 64];
        let plen = rgb.len().min(64);
        for i in 0..plen {
            pal_f[i][0] = rgb[i][0] as f32 / 255.0;
            pal_f[i][1] = rgb[i][1] as f32 / 255.0;
            pal_f[i][2] = rgb[i][2] as f32 / 255.0;
        }
        let inv31 = 1.0 / 31.99;
        for ri in 0..32 {
            let r = (ri as f32 + 0.5) * inv31;
            for gi in 0..32 {
                let g = (gi as f32 + 0.5) * inv31;
                for bi in 0..32 {
                    let b = (bi as f32 + 0.5) * inv31;
                    let mut best = 0usize;
                    let mut bd = 1e9f32;
                    for i in 0..plen {
                        let dr = pal_f[i][0] - r;
                        let dg = pal_f[i][1] - g;
                        let db = pal_f[i][2] - b;
                        let d = 0.3 * dr * dr + 0.5 * dg * dg + 0.2 * db * db;
                        if d < bd {
                            bd = d;
                            best = i;
                        }
                    }
                    let k = (ri << 10) | (gi << 5) | bi;
                    lut[k] = best as u8;
                    lut_rgb[k] = rgb[best];
                }
            }
        }
        Self { rgb, lut, lut_rgb }
    }

    #[inline(always)]
    pub fn nearest(&self, r: f32, g: f32, b: f32) -> u8 {
        let ri = ((r * 31.99) as i32).clamp(0, 31) as usize;
        let gi = ((g * 31.99) as i32).clamp(0, 31) as usize;
        let bi = ((b * 31.99) as i32).clamp(0, 31) as usize;
        unsafe { *self.lut.get_unchecked((ri << 10) | (gi << 5) | bi) }
    }

    #[inline(always)]
    pub fn nearest_rgb(&self, r: f32, g: f32, b: f32) -> [u8; 3] {
        let ri = ((r * 31.99) as i32).clamp(0, 31) as usize;
        let gi = ((g * 31.99) as i32).clamp(0, 31) as usize;
        let bi = ((b * 31.99) as i32).clamp(0, 31) as usize;
        unsafe { *self.lut_rgb.get_unchecked((ri << 10) | (gi << 5) | bi) }
    }

    #[inline(always)]
    pub fn write_halftone(
        &self,
        cells: &mut [u8],
        k: usize,
        r: usize,
        x: usize,
        cr: f32,
        cg: f32,
        cb: f32,
        level: f32,
        peak: f32,
    ) {
        let dither = unsafe { *BAYER.get_unchecked(((r & 3) << 2) | (x & 3)) };
        let step = ((level * 3.0 + dither).round() as i32).clamp(0, 3) as usize;
        let off = k * 4;
        unsafe {
            if step == 0 {
                *cells.get_unchecked_mut(off) = 255;
                *cells.get_unchecked_mut(off + 1) = 0;
                *cells.get_unchecked_mut(off + 2) = 0;
                *cells.get_unchecked_mut(off + 3) = 0;
            } else {
                let want = ((level + 0.06) / *COVER.get_unchecked(step)).min(1.0);
                let s = (0.3 + 0.7 * want) / peak;
                let [pr, pg, pb] = self.nearest_rgb(cr * s, cg * s, cb * s);
                *cells.get_unchecked_mut(off) = (step - 1) as u8;
                *cells.get_unchecked_mut(off + 1) = pr;
                *cells.get_unchecked_mut(off + 2) = pg;
                *cells.get_unchecked_mut(off + 3) = pb;
            }
        }
    }
}
