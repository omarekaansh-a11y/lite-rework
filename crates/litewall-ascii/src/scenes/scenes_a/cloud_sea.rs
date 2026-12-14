use super::common::{
    clamp01, fast_exp_neg, fast_pow085, fast_sin, fbm_p, hash, mix, noise2, smooth, PaletteLut,
    BAYER, COVER, H, INV_S, N, SCALE, W,
};

const PALETTE: [[u8; 3]; 25] = [
    [0x0e, 0x0e, 0x0f], [0x16, 0x16, 0x17], [0x1f, 0x1f, 0x20], [0x2a, 0x2a, 0x2b],
    [0x35, 0x35, 0x36], [0x40, 0x40, 0x41], [0x54, 0x54, 0x56], [0x6c, 0x6c, 0x6e],
    [0x8a, 0x8a, 0x8c], [0xa3, 0x9a, 0x94], [0x2c, 0x21, 0x1c], [0x43, 0x30, 0x2a],
    [0x5e, 0x3c, 0x2a], [0x7c, 0x48, 0x26], [0x9c, 0x52, 0x1f], [0xc2, 0x60, 0x1c],
    [0xdc, 0x6f, 0x1e], [0xf3, 0x80, 0x20], [0xf6, 0x92, 0x2e], [0xfa, 0xae, 0x40],
    [0xfb, 0xbd, 0x5c], [0xfc, 0xcb, 0x7c], [0xfd, 0xda, 0x9e], [0xfe, 0xea, 0xc4],
    [0xff, 0xf6, 0xe6],
];

const HZ: f32 = 40.0;
const SUN_X: f32 = 150.0;
const SUN_Y: f32 = HZ + 1.5;
const SR: f32 = 10.0;
const SKY: u8 = 0;
const SEA: u8 = 1;

const WB: f32 = 1.7;
const PU: usize = 50;
const RES: usize = 16;
const US: usize = PU * RES;

const SKY_STOPS: [[f32; 4]; 5] = [
    [0.0, 0.035, 0.035, 0.04],
    [0.4, 0.075, 0.075, 0.08],
    [0.72, 0.16, 0.155, 0.16],
    [0.9, 0.2, 0.185, 0.18],
    [1.0, 0.25, 0.2, 0.18],
];

const SEA_STOPS: [[f32; 4]; 8] = [
    [0.0, 0.06, 0.06, 0.065],
    [0.2, 0.13, 0.125, 0.13],
    [0.38, 0.3, 0.2, 0.15],
    [0.55, 0.62, 0.3, 0.1],
    [0.7, 0.953, 0.502, 0.125],
    [0.84, 0.98, 0.682, 0.251],
    [0.94, 1.0, 0.84, 0.55],
    [1.0, 1.0, 0.94, 0.8],
];

#[inline(always)]
fn ramp(stops: &[[f32; 4]], v: f32) -> [f32; 3] {
    let mut i = 1;
    while i < stops.len() - 1 && v > stops[i][0] {
        i += 1;
    }
    let a = stops[i - 1];
    let b = stops[i];
    let k = clamp01((v - a[0]) / (b[0] - a[0]));
    [mix(a[1], b[1], k), mix(a[2], b[2], k), mix(a[3], b[3], k)]
}

#[inline(always)]
fn prof(j: usize, u: f32) -> f32 {
    let n = fbm_p(u * 0.9, j as f32 * 4.7, 4, PU as f32 * 0.9);
    0.05 + 0.36 * smooth(0.28, 0.74, n).powf(0.85)
}

pub struct CloudSea {
    lut: PaletteLut,
    dy: Vec<f32>,
    seat: Vec<f32>,
    sky: Vec<f32>,
    ht: Vec<f32>,
    sl: Vec<f32>,
    mat: Vec<u8>,
    lay: Vec<u8>,
    sv: Vec<f32>,
    sl_buf: Vec<f32>,
    uu: Vec<f32>,
    dtop: Vec<f32>,
    near_x: [f32; W],
    fade_r: [f32; H],
    sky_glow_base: Vec<f32>,
    sky_dd: Vec<f32>,
    star_amp: Vec<f32>,
    star_freq: Vec<f32>,
    star_phase: Vec<f32>,
    sea_hg_base: Vec<f32>,
    sea_bloom_base: Vec<f32>,
    sea_haze: Vec<f32>,
    sea_close: Vec<f32>,
    sea_dy_scale: Vec<f32>,
    sea_rim_inv: Vec<f32>,
}

impl CloudSea {
    pub fn new() -> Self {
        let mut dy = Vec::new();
        let mut d = 0.7f32;
        while d < 120.0 {
            dy.push(d);
            d *= 1.1;
        }
        let nl = dy.len();

        let mut seat = vec![0.0f32; 256 * 3];
        for i in 0..256 {
            let g = ramp(&SEA_STOPS, i as f32 / 255.0);
            seat[i * 3] = g[0];
            seat[i * 3 + 1] = g[1];
            seat[i * 3 + 2] = g[2];
        }

        let mut sky = vec![0.0f32; N * 3];
        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..W {
                let xf = (x as f32 + 0.5) * INV_S;
                let dx = xf - SUN_X;
                let v = (y / HZ).min(1.0);
                let near = (-dx.abs() / 60.0).exp();
                let g = ramp(&SKY_STOPS, v.powf(1.15 - 0.2 * near));
                let haze = 0.9 + 0.2 * fbm_p(xf * 0.025, y * 0.14, 3, 0.0);
                let hot = smooth(0.6, 1.0, v).powf(1.6) * (0.08 + 0.92 * near);
                let k = (r * W + x) * 3;
                sky[k] = (g[0] + 0.75 * hot) * haze;
                sky[k + 1] = (g[1] + 0.33 * hot) * haze;
                sky[k + 2] = (g[2] * (1.0 - 0.3 * hot) + 0.03 * hot) * haze;
                let ci = smooth(0.6, 0.78, fbm_p(xf * 0.011 + y * 0.02, y * 0.42, 4, 0.0))
                    * smooth(4.0, 14.0, y)
                    * smooth(34.0, 20.0, y);
                let lit = ci * 0.5 * near;
                sky[k] = mix(sky[k], 0.95, lit);
                sky[k + 1] = mix(sky[k + 1], 0.5, lit);
                sky[k + 2] = mix(sky[k + 2], 0.18, lit);
            }
        }

        let mut ht = vec![0.0f32; nl * US];
        let mut sl = vec![0.0f32; nl * US];
        for j in 0..nl {
            for i in 0..US {
                let u = i as f32 / RES as f32;
                ht[j * US + i] = prof(j, u);
                sl[j * US + i] = (prof(j, u + 0.05) - prof(j, u - 0.05)) * 10.0;
            }
        }

        let mut near_x = [0.0f32; W];
        for x in 0..W {
            let dx = (x as f32 + 0.5) * INV_S - SUN_X;
            near_x[x] = (-dx.abs() / 55.0).exp();
        }
        let mut fade_r = [0.0f32; H];
        for r in 0..H {
            fade_r[r] = smooth(104.0, 94.0, (r as f32 + 0.5) * INV_S);
        }
        let mut sky_glow_base = vec![0.0f32; N];
        let mut sky_dd = vec![0.0f32; N];
        let mut star_amp = vec![0.0f32; N];
        let mut star_freq = vec![0.0f32; N];
        let mut star_phase = vec![0.0f32; N];
        let mut sea_hg_base = vec![0.0f32; N];
        let mut sea_bloom_base = vec![0.0f32; N];
        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            let dsy = y - SUN_Y;
            for x in 0..W {
                let k = r * W + x;
                let dx = (x as f32 + 0.5) * INV_S - SUN_X;
                let ds = (dx * dx + dsy * dsy * 2.2).sqrt();
                sky_glow_base[k] = (-ds / 30.0).exp() * 0.3 + (-ds / 11.0).exp() * 0.35;
                sky_dd[k] = (dx * dx + dsy * dsy).sqrt();
                sea_hg_base[k] = (-ds / 26.0).exp() * 0.5 + 0.5 * near_x[x];
                sea_bloom_base[k] = (-ds / 13.0).exp() * 0.5;
                if y < 16.0 && hash(x as i32, (r * 5 + 3) as i32) > 0.992 {
                    star_amp[k] = smooth(16.0, 2.0, y) * 0.7;
                    star_freq[k] = 0.8 + hash(r as i32, x as i32) * 1.6;
                    star_phase[k] = hash(x as i32, r as i32) * 6.28;
                }
            }
        }
        let mut sea_haze = Vec::with_capacity(nl);
        let mut sea_close = Vec::with_capacity(nl);
        let mut sea_dy_scale = Vec::with_capacity(nl);
        let mut sea_rim_inv = Vec::with_capacity(nl);
        for &dy_v in &dy {
            sea_haze.push((-dy_v / 5.0).exp() * 0.85);
            sea_close.push(smooth(3.0, 14.0, dy_v));
            sea_dy_scale.push(0.9 + 0.12 * smooth(30.0, 4.0, dy_v));
            sea_rim_inv.push(1.0 / (0.7 + 0.06 * dy_v));
        }

        Self {
            lut: PaletteLut::new(&PALETTE),
            dy,
            seat,
            sky,
            ht,
            sl,
            mat: vec![SKY; N],
            lay: vec![0; N],
            sv: vec![0.0; N],
            sl_buf: vec![0.0; N],
            uu: vec![0.0; N],
            dtop: vec![0.0; N],
            near_x,
            fade_r,
            sky_glow_base,
            sky_dd,
            star_amp,
            star_freq,
            star_phase,
            sea_hg_base,
            sea_bloom_base,
            sea_haze,
            sea_close,
            sea_dy_scale,
            sea_rim_inv,
        }
    }

    #[inline(always)]
    fn write_cloud_cell(
        lut: &PaletteLut,
        cells: &mut [u8],
        k: usize,
        r: usize,
        x: usize,
        cr: f32,
        cg: f32,
        cb: f32,
        floor: f32,
        fd: f32,
    ) {
        let peak = cr.max(cg).max(cb).max(1e-4);
        let level = clamp01(floor + (1.0 - floor) * fast_pow085(peak) * 0.95) * fd;
        let step = ((level * 3.0 + BAYER[((r & 3) << 2) | (x & 3)]).round() as i32)
            .clamp(0, 3) as usize;
        let off = k * 4;
        unsafe {
            if step == 0 {
                *cells.get_unchecked_mut(off) = 255;
                *cells.get_unchecked_mut(off + 1) = 0;
                *cells.get_unchecked_mut(off + 2) = 0;
                *cells.get_unchecked_mut(off + 3) = 0;
            } else {
                let want = ((level + 0.06) / *COVER.get_unchecked(step)).min(1.0);
                let s = ((0.3 + 0.7 * want) * (0.4 + 0.6 * smooth(0.14, 0.5, level))) / peak;
                let [pr, pg, pb] = lut.nearest_rgb(cr * s, cg * s, cb * s);
                *cells.get_unchecked_mut(off) = (step - 1) as u8;
                *cells.get_unchecked_mut(off + 1) = pr;
                *cells.get_unchecked_mut(off + 2) = pg;
                *cells.get_unchecked_mut(off + 3) = pb;
            }
        }
    }

    pub fn render(&mut self, t: f32, cells: &mut [u8]) {
        let drift = t * 0.12;
        let pulse = fast_sin((t / 4.0) * core::f32::consts::TAU);
        self.mat.fill(SKY);

        let nl = self.dy.len();
        for x in 0..W {
            let xc = (x as f32 + 0.5) * INV_S;
            let mut ub = H;
            for j in (0..nl).rev() {
                if ub == 0 {
                    break;
                }
                let dy = self.dy[j];
                let base = HZ + dy;
                let u = (xc - 100.0) / dy * WB + drift + j as f32 * 13.7;
                let su = (u * RES as f32).rem_euclid(US as f32);
                let i0 = su as usize % US;
                let f = su - i0 as f32;
                let i1 = (i0 + 1) % US;
                let o = j * US;
                let ht = self.ht[o + i0] + (self.ht[o + i1] - self.ht[o + i0]) * f;
                let h = ht * dy;
                let top = base - h;
                let r0 = ((top * SCALE - 0.5).ceil() as isize).max(0) as usize;
                if r0 >= ub {
                    continue;
                }
                let slope = self.sl[o + i0] + (self.sl[o + i1] - self.sl[o + i0]) * f;
                let inv_h = 1.0 / h;
                for r in r0..ub {
                    let y = (r as f32 + 0.5) * INV_S;
                    let k = r * W + x;
                    unsafe {
                        *self.mat.get_unchecked_mut(k) = SEA;
                        *self.lay.get_unchecked_mut(k) = j as u8;
                        *self.sv.get_unchecked_mut(k) = (base - y) * inv_h;
                        *self.sl_buf.get_unchecked_mut(k) = slope;
                        *self.uu.get_unchecked_mut(k) = u;
                        *self.dtop.get_unchecked_mut(k) = y - top;
                    }
                }
                ub = r0;
            }
        }

        let sr = SR + 0.35 * pulse;
        let glow_k = 1.0 + 0.12 * pulse;
        let t035 = t * 0.35;
        let t025 = t * 0.25;

        for r in 0..H {
            let fade = self.fade_r[r];
            for x in 0..W {
                let k = r * W + x;
                unsafe {
                    let m = *self.mat.get_unchecked(k);
                    let near = *self.near_x.get_unchecked(x);
                    if m == SKY {
                        let s = k * 3;
                        let glow = *self.sky_glow_base.get_unchecked(k) * glow_k;
                        let mut cr = *self.sky.get_unchecked(s) + glow;
                        let mut cg = *self.sky.get_unchecked(s + 1) + glow * 0.55;
                        let mut cb = *self.sky.get_unchecked(s + 2) + glow * 0.18;
                        let dd = *self.sky_dd.get_unchecked(k);
                        if dd < sr + 0.6 {
                            let e = dd / sr;
                            let a = smooth(sr + 0.45, sr - 0.45, dd);
                            cr = mix(cr, 1.0, a);
                            cg = mix(cg, 0.94 - 0.3 * e * e * e, a);
                            cb = mix(cb, 0.78 - 0.5 * e * e, a);
                        }
                        let amp = *self.star_amp.get_unchecked(k);
                        if amp > 0.0 {
                            let tw = 0.55 + 0.45 * fast_sin(t * *self.star_freq.get_unchecked(k) + *self.star_phase.get_unchecked(k));
                            let st = tw * amp;
                            cr = cr.max(st * 0.95);
                            cg = cg.max(st * 0.92);
                            cb = cb.max(st * 0.86);
                        }
                        Self::write_cloud_cell(&self.lut, cells, k, r, x, cr, cg, cb, 0.04, 1.0);
                    } else {
                        let j = *self.lay.get_unchecked(k) as usize;
                        let s = *self.sv.get_unchecked(k);
                        let u = *self.uu.get_unchecked(k);
                        let dt = *self.dtop.get_unchecked(k);
                        let rim = fast_exp_neg(dt * *self.sea_rim_inv.get_unchecked(j));
                        let face = clamp01(s);
                        let sgn = if (x as f32 + 0.5) * INV_S < SUN_X { -1.0 } else { 1.0 };
                        let side = clamp01(0.5 - *self.sl_buf.get_unchecked(k) * sgn * 0.9);
                        let close = *self.sea_close.get_unchecked(j);
                        let tex = (noise2(u * 3.2, s * 2.5 + j as f32 * 5.3) - 0.5) * 0.18 * close;
                        let sh = noise2(u * 2.2 - t035, j as f32 * 1.7 + t025);
                        let shimmer = smooth(0.55, 0.85, sh) * rim * (0.1 + 0.45 * near);
                        let az = 0.25 + 0.9 * near;
                        let mut b = (0.07 + 0.17 * face + 0.22 * (side - 0.5) * face + tex) * az
                            + rim * (0.22 + 0.55 * near)
                            + shimmer
                            - 0.2 * smooth(0.0, -0.6, s);
                        b = clamp01(b * *self.sea_dy_scale.get_unchecked(j));
                        let ci = ((b * 255.0) as usize).min(255) * 3;
                        let mut cr = *self.seat.get_unchecked(ci);
                        let mut cg = *self.seat.get_unchecked(ci + 1);
                        let mut cb = *self.seat.get_unchecked(ci + 2);
                        let cool = (1.0 - near) * (1.0 - rim) * 0.7;
                        cr = mix(cr, 0.07 * az, cool);
                        cg = mix(cg, 0.068 * az, cool);
                        cb = mix(cb, 0.072 * az, cool);
                        let haze = *self.sea_haze.get_unchecked(j);
                        let hg = *self.sea_hg_base.get_unchecked(k) * glow_k;
                        cr = mix(cr, 0.17 + 0.83 * hg, haze);
                        cg = mix(cg, 0.16 + 0.48 * hg, haze);
                        cb = mix(cb, 0.17, haze);
                        let bloom = *self.sea_bloom_base.get_unchecked(k) * glow_k * (0.4 + rim);
                        cr += bloom;
                        cg += bloom * 0.62;
                        cb += bloom * 0.25;
                        Self::write_cloud_cell(&self.lut, cells, k, r, x, cr, cg, cb, 0.06, fade);
                    }
                }
            }
        }

        for i in 0..3 {
            let fi = i as f32;
            let bx = (((t * (4.5 + fi * 0.4) + fi * 11.0 + 30.0).rem_euclid(240.0) - 20.0) * SCALE).floor() as i32;
            let by = ((16.0 + fi * 2.6 + 0.8 * fast_sin(t * 0.9 + fi * 2.0)) * SCALE).round() as i32;
            let up = fast_sin(t * 7.0 + fi * 1.9) > 0.0;
            let cells_off = if up {
                [(0, 0), (-1, -1), (1, -1), (-2, -1), (2, -1)]
            } else {
                [(0, 0), (-1, 0), (1, 0), (-2, 1), (2, 1)]
            };
            for (ox, oy) in cells_off {
                let x = bx + ox;
                let r = by + oy;
                if x < 0 || x >= W as i32 || r < 0 || r >= H as i32 {
                    continue;
                }
                let k = (r as usize) * W + (x as usize);
                if self.mat[k] != SKY {
                    continue;
                }
                Self::write_cloud_cell(&self.lut, cells, k, r as usize, x as usize, 0.3, 0.18, 0.12, 0.04, 1.0);
            }
        }
    }
}
