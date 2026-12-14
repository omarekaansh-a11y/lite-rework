use super::common::{
    clamp01, fast_exp, fast_sin, fast_sin_cos, fbm, fbm_wrap, hash, mix, noise, smooth,
    write_halftone_fast, PaletteLut, PowLut, H, INV_S, N, SCALE, TAU, W,
};

const LOG_H: f32 = 100.0;
const HZ: usize = 84;
const HZ_F: f32 = 56.0;
const SUN_X: f32 = 134.0;
const SUN_Y: f32 = HZ_F - 4.5;
const SR: f32 = 8.5;
const BOAT_X: f32 = 112.0;
const LANDW: usize = 90;
const LANDH: usize = HZ + 15;
const U_DIM: usize = 640;
const V_DIM: usize = 128;
const CW: usize = 720;

const PALETTE: [u32; 43] = [
    0x140f2c, 0x1e1640, 0x2b1c52, 0x3d2266, 0x552a74,
    0x6e2c78, 0x90327c, 0xb23c7c, 0xd24f7a, 0xea6a78,
    0xc2306a, 0xff5d8f, 0xff8a9a, 0x7a2456, 0xf05d5e,
    0xf2804f, 0xf99a43, 0xffb44a, 0xffcd62, 0xffe39a, 0xfff5d8,
    0xa8323c, 0xd2453c, 0xe8603e,
    0x2f1a3e, 0x47234f, 0x63305c, 0x874266, 0xac5b70,
    0xff9e86, 0xffc4a2, 0xffdcc0,
    0x0e1230, 0x171a46, 0x232059, 0x33286a, 0x4a2f78,
    0x1c2a5c, 0x2e4078,
    0x7d3f8f, 0xa24f98, 0xc8649e, 0xde8bb5,
];

const CHOP: [[f32; 6]; 4] = [
    [-0.45, 0.89, 22.0, 0.07, 2.1, 0.4],
    [0.5, 0.87, 37.0, 0.06, 2.9, 2.1],
    [-0.15, 0.99, 61.0, 0.05, 3.7, 4.4],
    [0.3, 0.95, 97.0, 0.04, 4.6, 1.3],
];

const PINES: [[f32; 3]; 8] = [
    [2.5, 10.0, 2.6],
    [8.0, 13.0, 3.0],
    [13.0, 18.0, 3.6],
    [18.5, 11.0, 2.8],
    [24.0, 20.0, 3.8],
    [30.0, 12.0, 2.9],
    [35.0, 8.0, 2.3],
    [39.5, 5.0, 1.8],
];

const STOPS: [[f32; 4]; 6] = [
    [0.0, 0.08, 0.1, 0.3],
    [0.3, 0.15, 0.1, 0.34],
    [0.52, 0.4, 0.15, 0.4],
    [0.72, 0.68, 0.27, 0.4],
    [0.88, 0.8, 0.32, 0.4],
    [1.0, 0.88, 0.4, 0.4],
];

#[inline(always)]
fn gradient(v: f32) -> [f32; 3] {
    let mut i = 1usize;
    while i < STOPS.len() - 1 && v > STOPS[i][0] {
        i += 1;
    }
    let a = STOPS[i - 1];
    let b = STOPS[i];
    let k = clamp01((v - a[0]) / (b[0] - a[0]));
    [mix(a[1], b[1], k), mix(a[2], b[2], k), mix(a[3], b[3], k)]
}

#[inline(always)]
fn ridge(x: f32) -> f32 {
    let t = (x - 19.0) / 9.0;
    HZ_F + 2.5 - 11.0 * smooth(54.0, 32.0, x).powf(0.7) - 2.4 * (-t * t).exp()
        - 2.0 * fbm(x * 0.21, 3.3, 3)
}

#[inline(always)]
fn shore(x: f32) -> f32 {
    HZ_F + 1.5 + 5.0 * smooth(54.0, 4.0, x)
}

#[inline(always)]
fn stack(x: f32) -> f32 {
    if x > 52.0 && x < 58.0 {
        let t = (x - 55.0) / 3.0;
        HZ_F - 3.5 - 1.6 * fbm(x * 0.6, 8.1, 2) + 2.5 * t * t * t * t
    } else {
        1e9
    }
}

#[inline(always)]
fn deck_at(u: f32, v: f32) -> f32 {
    let q = fbm_wrap(u * 0.0125, v * 0.06, 2, 8, 0);
    let patch = fbm_wrap(u * 0.00625, v * 0.03 + 7.0, 2, 4, 0);
    fbm_wrap(u * 0.040625 + q * 1.6, v * 0.3, 5, 26, 0) + 0.25 * (patch - 0.5)
}

#[inline(always)]
fn lower_at(x: f32, y: f32) -> f32 {
    let b = fbm_wrap(x / 40.0, y * 0.3, 4, (CW / 40) as i32, 0);
    let gaps = fbm_wrap(x / 120.0, 5.0, 2, (CW / 120) as i32, 0);
    b + 0.01 + 0.5 * (gaps - 0.5) - 0.35 * smooth(HZ_F - 14.0, HZ_F - 20.0, y)
        - 0.25 * smooth(HZ_F - 4.0, HZ_F - 1.0, y)
}

pub struct OceanSunset {
    lut: PaletteLut,
    pow_lut: PowLut,
    sky: Vec<f32>,
    land: Vec<u8>,
    land_cells: Vec<u8>,
    lr: Vec<f32>,
    lg: Vec<f32>,
    lb: Vec<f32>,
    deck: Vec<f32>,
    deck_lit: Vec<f32>,
    thin_top: Vec<f32>,
    lo_cover: Vec<f32>,
    lo_lit: Vec<f32>,
    skr: Vec<f32>,
    skg: Vec<f32>,
    skb: Vec<f32>,
    sky_near: Vec<f32>,
    sky_az: Vec<f32>,
    sky_disc: Vec<f32>,
    sky_star: Vec<(usize, f32, f32, f32)>,
    sky_cloud: Vec<u8>,
    lo_mask: Vec<f32>,
    shore_lut: Vec<f32>,
    fbm_wave: Vec<f32>,
    water_path: Vec<f32>,
    water_soft: Vec<f32>,
    water_col_env: Vec<f32>,
}

impl OceanSunset {
    pub fn new() -> Self {
        let lut = PaletteLut::new(&PALETTE);
        let pow_lut = PowLut::new(0.85, 0.95);
        let mut sky = vec![0.0f32; HZ * W * 3];
        let mut sky_near = vec![0.0f32; HZ * W];
        let mut sky_az = vec![0.0f32; W];
        let mut sky_disc = vec![0.0f32; HZ * W];
        let mut sky_star = Vec::new();
        let mut lo_mask = vec![0.0f32; W];
        for x in 0..W {
            let px = (x as f32 + 0.5) * INV_S;
            let dx = px - SUN_X;
            sky_az[x] = (-dx.abs() / 60.0).exp();
            let dx13 = dx / 13.0;
            lo_mask[x] = (1.0 - 0.75 * (-dx13 * dx13).exp()) * (1.0 - 0.85 * smooth(76.0, 50.0, px));
        }
        for r in 0..HZ {
            let y = (r as f32 + 0.5) * INV_S;
            let v = y / HZ_F;
            for x in 0..W {
                let k = r * W + x;
                let px = (x as f32 + 0.5) * INV_S;
                let dx = px - SUN_X;
                let dy_s = y - SUN_Y;
                let dy = dy_s * 1.6;
                let d = (dx * dx + dy * dy).sqrt();
                let near = (-dx.abs() / 62.0).exp();
                let mut g = gradient(v.powf(1.0 + 0.12 * (1.0 - near)));
                let warm = (-dx.abs() / 36.0).exp() * smooth(0.45, 1.0, v) * 0.9;
                let mv = mix(0.6, 1.0, v);
                g[0] = mix(g[0], 1.0 * mv, warm);
                g[1] = mix(g[1], 0.64 * mv, warm);
                g[2] = mix(g[2], 0.3, warm);
                let fall = mix(1.0, 0.86 + 0.14 * near, smooth(0.6, 1.0, v));
                let glow = (-d / 40.0).exp() * 0.15 + (-d / 9.0).exp() * 0.1;
                let haze = 0.82 + 0.36 * fbm(px * 0.03, y * 0.12, 3);
                let s = k * 3;
                let vx = (px - 100.0).abs() / 100.0;
                let vig = (1.0 - 0.08 * vx * vx) * haze * fall;
                sky[s] = g[0] * (0.85 + 0.15 * near) * vig + glow;
                sky[s + 1] = g[1] * (0.65 + 0.35 * near) * vig + glow * 0.7;
                sky[s + 2] = g[2] * (1.1 - 0.2 * near) * vig + glow * 0.3;
                sky_near[k] = (-(dx * dx + dy_s * dy_s * 2.5).sqrt() / 45.0).exp();
                let ds = (dx * dx + (dy_s / 0.9) * (dy_s / 0.9)).sqrt();
                if ds < SR + 0.6 {
                    sky_disc[k] = ds + 1.0;
                }
                if y < 22.0 && hash(x as i32, r as i32 * 5 + 3) > 0.993 {
                    let freq = 0.8 + hash(r as i32, x as i32) * 1.6;
                    let phase = hash(x as i32, r as i32) * 6.28;
                    let falloff = smooth(22.0, 4.0, y) * 0.75;
                    sky_star.push((k, freq, phase, falloff));
                }
            }
        }

        let mut land = vec![0u8; N];
        let mut lr = vec![0.0f32; N];
        let mut lg = vec![0.0f32; N];
        let mut lb = vec![0.0f32; N];
        let mut edge = vec![-1.0f32; LANDH];
        for r in 0..LANDH {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..LANDW {
                let xc = (x as f32 + 0.5) * INV_S;
                if y >= ridge(xc) && y < shore(xc) {
                    edge[r] = xc;
                }
            }
        }
        for r in 0..LANDH {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..LANDW {
                let k = r * W + x;
                let xc = (x as f32 + 0.5) * INV_S;
                let t0 = ridge(xc);
                let st = stack(xc);
                let mut cr = 0.0f32;
                let mut cg = 0.0f32;
                let mut cb = 0.0f32;
                if (y >= t0 && y < shore(xc)) || (y >= st && y < HZ_F + 1.2) {
                    land[k] = 1;
                    let is_stack = !(y >= t0 && y < shore(xc));
                    let top = if is_stack { st } else { t0 };
                    let s = 0.6 + 0.8 * fbm(xc * 0.22, y * 0.7, 3);
                    cr = 0.06 * s;
                    cg = 0.042 * s;
                    cb = 0.15 * s;
                    let facing = clamp01(
                        0.4 + if is_stack {
                            0.5
                        } else {
                            (ridge(xc + 1.2) - ridge(xc - 1.2)) * 0.45
                        },
                    );
                    let rim = smooth(top + 2.4, top + 0.4, y) * facing;
                    let crag = smooth(0.35, 0.75, fbm(xc * 0.4 + 3.0, y * 0.5, 3));
                    let face = if is_stack {
                        smooth(53.5, 57.5, xc) * 0.7
                    } else if edge[r] > 30.0 {
                        (-(edge[r] - xc) / 4.0).exp() * smooth(HZ_F + 5.0, HZ_F - 4.0, y)
                    } else {
                        0.0
                    };
                    let lit = clamp01((rim * 0.9).max(face * (0.3 + 0.7 * crag) * 0.75));
                    cr = mix(cr, 0.95, lit);
                    cg = mix(cg, 0.38, lit * 0.95);
                    cb = mix(cb, 0.3, lit * 0.9);
                }
                for &[tx, th, tw] in &PINES {
                    let tb = ridge(tx);
                    let dy = y - (tb - th);
                    let tier = (dy + th * 0.3) / 2.4;
                    let half = (dy / th) * tw * (0.5 + 0.75 * (tier - tier.floor())) + 0.35;
                    let ex = xc - tx;
                    if dy >= 0.0 && y < tb + 1.5 && ex.abs() <= half {
                        land[k] = 2;
                        let s = 0.7 + 0.6 * hash(x as i32 * 13 + r as i32, 5);
                        cr = 0.045 * s;
                        cg = 0.03 * s;
                        cb = 0.1 * s;
                        let e = if ex > 0.0 && ex > half - 1.1 {
                            0.3 + 0.3 * smooth(th, 0.0, dy)
                        } else {
                            0.0
                        };
                        cr = mix(cr, 0.85, e);
                        cg = mix(cg, 0.3, e);
                        cb = mix(cb, 0.3, e);
                    }
                }
                if land[k] != 0 {
                    lr[k] = cr;
                    lg[k] = cg;
                    lb[k] = cb;
                }
            }
        }
        let boat_x0 = ((BOAT_X - 6.0) * SCALE).floor() as usize;
        let boat_x1 = ((BOAT_X + 6.0) * SCALE).ceil() as usize;
        for r in (HZ - 15)..(HZ + 6) {
            let y = (r as f32 + 0.5) * INV_S;
            for x in boat_x0..=boat_x1 {
                let k = r * W + x;
                let ex = (x as f32 + 0.5) * INV_S - BOAT_X;
                let hull = y >= HZ_F + 1.0 && y < HZ_F + 3.0 && (ex - 0.3).abs() < 4.6 - (y - HZ_F - 1.0) * 1.3;
                let mast = ex.abs() < 0.5 && y >= HZ_F - 9.0 && y < HZ_F + 1.0;
                let main = ex > 0.0 && y >= HZ_F - 8.5 && y < HZ_F + 0.5 && ex < 0.6 + (y - (HZ_F - 8.5)) * 0.42;
                let jib = ex < 0.0 && y >= HZ_F - 7.0 && y < HZ_F + 0.5 && -ex < (y - (HZ_F - 7.0)) * 0.36;
                if hull || mast || main || jib {
                    land[k] = 3;
                    let glow = if main { 0.12 + 0.18 * smooth(0.0, 3.5, ex) } else { 0.0 };
                    lr[k] = 0.05 + glow;
                    lg[k] = 0.03 + glow * 0.45;
                    lb[k] = 0.09 + glow * 0.35;
                }
            }
        }

        let mut deck = vec![0.0f32; U_DIM * V_DIM];
        let mut deck_lit = vec![0.0f32; U_DIM * V_DIM];
        for v in 0..V_DIM {
            for u in 0..U_DIM {
                let d = deck_at(u as f32, v as f32);
                deck[v * U_DIM + u] = d;
                let l = clamp01(0.5 + (d - deck_at(u as f32, v as f32 + 2.5)) * 9.0);
                deck_lit[v * U_DIM + u] = smooth(0.45, 0.85, l).powf(1.5);
            }
        }
        let mut thin_top = vec![0.0f32; W * HZ];
        for r in 0..HZ {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..W {
                let px = (x as f32 + 0.5) * INV_S;
                thin_top[r * W + x] = fbm(px * 0.05 + 11.0, y * 0.15, 2);
            }
        }
        let mut lo_cover = vec![0.0f32; CW * HZ];
        let mut lo_lit = vec![0.0f32; CW * HZ];
        for r in 0..HZ {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..CW {
                let k = r * CW + x;
                let dl = lower_at(x as f32, y);
                lo_cover[k] = smooth(0.58, 0.66, dl);
                lo_lit[k] = clamp01(0.5 + (dl - lower_at(x as f32, y + 1.2)) * 6.0);
            }
        }

        let mut land_cells = vec![0u8; N * 4];
        for r in 0..H {
            for x in 0..W {
                let k = r * W + x;
                if land[k] != 0 {
                    write_halftone_fast(&mut land_cells, &lut, &pow_lut, k, r, x, lr[k], lg[k], lb[k], 0.02, 1.0, true);
                }
            }
        }
        let mut shore_lut = vec![0.0f32; LANDW + 6];
        for x in 0..(LANDW + 6) {
            shore_lut[x] = shore((x as f32 + 0.5) * INV_S);
        }
        let wh = H - HZ;
        let mut fbm_wave = vec![0.0f32; wh * W];
        let mut water_path = vec![0.0f32; wh * W];
        let mut water_soft = vec![0.0f32; wh * W];
        let mut water_col_env = vec![0.0f32; wh * W];
        for r in HZ..H {
            let y = (r as f32 + 0.5) * INV_S;
            let dz = y - HZ_F;
            let z = 36.0 / dz;
            let pw = 3.0 + dz * 0.8;
            let col_z = (-dz / 5.0).exp() * smooth(0.0, 3.0, dz);
            let col_w = 1.0 + dz * 0.22;
            let row_off = (r - HZ) * W;
            for x in 0..W {
                let px = (x as f32 + 0.5) * INV_S;
                let dx = px - SUN_X;
                let x_proj = (px - 100.0) / dz;
                let idx = row_off + x;
                fbm_wave[idx] = 2.2 * fbm(x_proj * 0.35 + 3.0, z * 0.4, 2);
                let dx_pw = dx / pw;
                water_path[idx] = (-dx_pw * dx_pw).exp();
                let dx_pw16 = dx / (pw * 1.6);
                water_soft[idx] = (-dx_pw16 * dx_pw16).exp();
                let dx_col = dx / col_w;
                water_col_env[idx] = (-dx_col * dx_col).exp() * col_z;
            }
        }

        Self {
            lut,
            pow_lut,
            sky,
            land,
            land_cells,
            lr,
            lg,
            lb,
            deck,
            deck_lit,
            thin_top,
            lo_cover,
            lo_lit,
            skr: vec![0.0f32; HZ * W],
            skg: vec![0.0f32; HZ * W],
            skb: vec![0.0f32; HZ * W],
            sky_near,
            sky_az,
            sky_disc,
            sky_star,
            sky_cloud: vec![0u8; HZ * W],
            lo_mask,
            shore_lut,
            fbm_wave,
            water_path,
            water_soft,
            water_col_env,
        }
    }

    pub fn render(&mut self, t: f32, cells: &mut [u8]) {
        let d_up = t * 0.9;
        let d_lo = t * 1.7;

        for r in 0..HZ {
            let y = (r as f32 + 0.5) * INV_S;
            let v = y / HZ_F;
            let low = v * v;
            let dd_plane = 58.0 / (HZ_F - y + 2.5);
            let far = smooth(4.8, 2.7, dd_plane) * smooth(1.08, 1.7, dd_plane);
            let sqrt_far = far.sqrt();
            let thin_factor = 0.22 * (1.0 - far);
            let sv = (dd_plane - 0.9) * 10.0;
            let iv = sv.floor() as usize;
            let fv = sv - iv as f32;
            let a0 = iv * U_DIM;
            let a1 = a0 + U_DIM;
            let sr_c = mix(0.1, 0.2, v);
            let sg_c = mix(0.065, 0.07, v);
            let sb_c = mix(0.23, 0.27, v);
            let low_mul = 0.55 + 0.25 * low;

            for x in 0..W {
                let k = r * W + x;
                let s = k * 3;
                let mut cr = self.sky[s];
                let mut cg = self.sky[s + 1];
                let mut cb = self.sky[s + 2];
                let px = (x as f32 + 0.5) * INV_S;
                let dx = px - SUN_X;
                let mut disc = 0.0f32;
                let ds_p = self.sky_disc[k];
                if ds_p > 0.0 {
                    let ds = ds_p - 1.0;
                    let e = ds / SR;
                    disc = smooth(SR + 0.45, SR - 0.45, ds);
                    let e2 = e * e;
                    let e4 = e2 * e2;
                    cr = mix(cr, 1.0, disc);
                    cg = mix(cg, 0.95 - 0.2 * e4, disc);
                    cb = mix(cb, 0.78 - 0.38 * e4, disc);
                }
                let near = self.sky_near[k];
                let mut cloud = 0.0f32;
                if far > 0.0 {
                    let su = dx * dd_plane + d_up + 64200.0;
                    let iu_f = su.floor();
                    let fu = su - iu_f;
                    let iu = (iu_f as i32).rem_euclid(U_DIM as i32) as usize;
                    let iu1 = if iu + 1 < U_DIM { iu + 1 } else { 0 };
                    let d0 = self.deck[a0 + iu] + (self.deck[a0 + iu1] - self.deck[a0 + iu]) * fu;
                    let d1 = self.deck[a1 + iu] + (self.deck[a1 + iu1] - self.deck[a1 + iu]) * fu;
                    let dd = d0 + (d1 - d0) * fv - thin_factor * self.thin_top[k];
                    let c = smooth(0.56, 0.68, dd) * sqrt_far;
                    if c > 0.01 {
                        cloud = c;
                        let l0 = self.deck_lit[a0 + iu] + (self.deck_lit[a0 + iu1] - self.deck_lit[a0 + iu]) * fu;
                        let l1 = self.deck_lit[a1 + iu] + (self.deck_lit[a1 + iu1] - self.deck_lit[a1 + iu]) * fu;
                        let l_pow = l0 + (l1 - l0) * fv;
                        let az = self.sky_az[x];
                        let thin = 1.0 - smooth(0.6, 0.76, dd);
                        let b = clamp01(l_pow * (low_mul + 0.35 * az) + 0.3 * thin * az * low);
                        let warm = clamp01(az * (0.1 + 1.2 * low));
                        let hg = mix(0.45, 0.72, warm);
                        let hb = mix(0.52, 0.38, warm);
                        cr = mix(cr, mix(sr_c, 1.0, b), c);
                        cg = mix(cg, mix(sg_c, hg, b), c);
                        cb = mix(cb, mix(sb_c, hb, b), c);
                    }
                }
                let sx = px + d_lo;
                let ix_f = sx.floor();
                let fx = sx - ix_f;
                let ix = (ix_f as i32).rem_euclid(CW as i32) as usize;
                let i0 = r * CW + ix;
                let i1 = r * CW + if ix + 1 < CW { ix + 1 } else { 0 };
                let c = (self.lo_cover[i0] + (self.lo_cover[i1] - self.lo_cover[i0]) * fx) * self.lo_mask[x];
                if c > 0.01 {
                    cloud = cloud.max(c);
                    let l = self.lo_lit[i0] + (self.lo_lit[i1] - self.lo_lit[i0]) * fx;
                    let rim = l * l * (0.35 + 0.9 * near);
                    let a = (c * 1.2).min(1.0) * 0.92;
                    cr = mix(cr, 0.3 + 0.7 * rim, a);
                    cg = mix(cg, 0.09 + 0.55 * rim, a);
                    cb = mix(cb, 0.24 + 0.18 * rim, a);
                }
                self.sky_cloud[k] = if cloud < 0.05 { 1 } else { 0 };
                let keep = 1.0 - 0.75 * disc;
                self.skr[k] = cr * keep;
                self.skg[k] = cg * keep;
                self.skb[k] = cb * keep;
                if self.land[k] != 0 {
                    let off = k * 4;
                    cells[off..off + 4].copy_from_slice(&self.land_cells[off..off + 4]);
                } else {
                    write_halftone_fast(cells, &self.lut, &self.pow_lut, k, r, x, cr, cg, cb, 0.05, 1.0, true);
                }
            }
        }

        for &(k, freq, phase, falloff) in &self.sky_star {
            if self.sky_cloud[k] != 0 {
                let tw = 0.55 + 0.45 * fast_sin(t * freq + phase);
                let st = tw * falloff;
                let cr = (self.skr[k]).max(st * 0.95);
                let cg = (self.skg[k]).max(st * 0.85);
                let cb = (self.skb[k]).max(st);
                self.skr[k] = cr;
                self.skg[k] = cg;
                self.skb[k] = cb;
                if self.land[k] == 0 {
                    let r = k / W;
                    let x = k % W;
                    write_halftone_fast(cells, &self.lut, &self.pow_lut, k, r, x, cr, cg, cb, 0.05, 1.0, true);
                }
            }
        }

        for r in HZ..H {
            let y = (r as f32 + 0.5) * INV_S;
            let dz = y - HZ_F;
            let z = 36.0 / dz;
            let rows = 36.0 / (dz * dz);
            let swell_amt = smooth(8.0, 26.0, dz);
            let hot = fast_exp(-dz / 9.0);
            let fx = (0.9 / (1.0 + dz * 0.06)) * 0.35;
            let fy = 1.6 / (1.0 + dz * 0.05);
            let fres = 0.24 + 0.46 * fast_exp(-dz / 8.0);
            let depth = smooth(HZ_F, LOG_H, y);
            let fade = smooth(LOG_H + 6.0, LOG_H - 4.0, y);
            let slope_clamp = clamp01(1.4 / (13.0 * rows));
            let chop_clamp: [f32; 4] = [
                CHOP[0][3] * clamp01(1.6 / (CHOP[0][2] * rows)),
                CHOP[1][3] * clamp01(1.6 / (CHOP[1][2] * rows)),
                CHOP[2][3] * clamp01(1.6 / (CHOP[2][2] * rows)),
                CHOP[3][3] * clamp01(1.6 / (CHOP[3][2] * rows)),
            ];
            let ry_base = HZ_F - 1.0 - dz * 0.85;
            let row_off = (r - HZ) * W;
            let dim_near = dz < 1.5;

            for x in 0..W {
                let k = r * W + x;
                if self.land[k] != 0 {
                    let off = k * 4;
                    cells[off..off + 4].copy_from_slice(&self.land_cells[off..off + 4]);
                    continue;
                }
                let px = (x as f32 + 0.5) * INV_S;
                let x_proj = (px - 100.0) / dz;
                let idx = row_off + x;
                let p = 13.0 * (z + 0.05 * x_proj) + self.fbm_wave[idx] + t * 0.8;
                let (wv, slope) = fast_sin_cos(p);
                let mut sz = 0.11 * slope * slope_clamp;
                let mut sxl = 0.015 * slope;
                for (ci, &[kx, kz, kk, _, w, f]) in CHOP.iter().enumerate() {
                    let ph = kk * (kx * x_proj + kz * z) - w * t + f;
                    let c = fast_sin(ph + core::f32::consts::FRAC_PI_2) * chop_clamp[ci];
                    sz += c * kz;
                    sxl += c * kx;
                }
                let ry = (((ry_base - 70.0 * sz) * SCALE).round() as i32).clamp(0, HZ as i32 - 1) as usize;
                let rx = (((px - 60.0 * sxl) * SCALE).round() as i32).clamp(0, W as i32 - 1) as usize;
                let q = ry * W + rx;
                let rip = noise(px * fx * 1.4 + 13.0 - t * 0.15, y * fy * 1.1 + t * 0.25);
                let rf = fres * (0.5 + 1.1 * rip * rip);
                let mut cr = self.skr[q] * rf * 0.8 + 0.03 - 0.01 * depth;
                let mut cg = self.skg[q] * rf * 0.75 + 0.022;
                let mut cb = self.skb[q] * rf + 0.095 + 0.03 * depth;
                let n = 0.55 * noise(px * fx + t * 0.3, y * fy * 1.3 - t * 0.4)
                    + 0.45 * noise(px * fx * 1.7 - t * 0.4, y * fy * 2.0 + t * 0.3 + 40.0);
                let wave = (p / TAU).floor();
                let u = 0.5 + 0.5 * wv;
                let u2 = u * u;
                let crest = u2 * u2 * u2 * u * swell_amt * smooth(0.4, 0.65, noise(x_proj * 2.5 + 7.0, wave * 3.7));
                let path = self.water_path[idx];
                let soft = self.water_soft[idx];
                if slope > 0.0 {
                    let d = 1.0 - 0.7 * swell_amt * slope;
                    cr *= d;
                    cg *= d;
                    cb *= d;
                }
                let th = 0.84 - 0.3 * path * (0.45 + 0.55 * hot);
                let glint = smooth(th, th + 0.08, n) * (0.25 + 0.75 * path) * soft;
                let white = path * path * smooth(th + 0.04, th + 0.2, n);
                cr += 0.2 * soft * (0.4 + hot) + glint * 1.1;
                cg += 0.1 * soft * (0.4 + hot) + glint * (0.55 + 0.3 * hot + 0.35 * white);
                cb += 0.04 * soft + glint * (0.2 + 0.25 * hot + 0.45 * white);
                let catch_l = crest * (0.15 + 0.85 * soft) * (0.6 + 0.6 * n);
                cr += catch_l * 0.95;
                cg += catch_l * mix(0.3, 0.7, soft);
                cb += catch_l * mix(0.5, 0.3, soft);
                let dash = smooth(0.4, 0.7, noise(px * 0.18 + t * 0.25, y * 0.9 - t * 0.5));
                let col = self.water_col_env[idx] * (0.6 + 0.4 * n) * dash;
                cr += col;
                cg += col * 0.8;
                cb += col * 0.45;
                if x < LANDW + 6 && dz < 26.0 {
                    let xs = px + 1.3 * fast_sin(y * 1.1 + t * 1.2 + px * 0.05);
                    let ix = ((xs * SCALE).floor() as i32).clamp(0, LANDW as i32 - 1) as usize;
                    let ft = self.shore_lut[ix];
                    if y > ft {
                        let my = ((2.0 * ft - y) * SCALE).floor() as i32;
                        if my >= 0 && (my as usize) < LANDH {
                            let m = my as usize * W + ix;
                            if self.land[m] != 0 {
                                let a = 0.8 * smooth(ft + 24.0, ft + 4.0, y);
                                cr = mix(cr, self.lr[m] * 0.8 + 0.02, a);
                                cg = mix(cg, self.lg[m] * 0.7 + 0.015, a);
                                cb = mix(cb, self.lb[m] * 0.85 + 0.05, a);
                            }
                        }
                        let foam = smooth(ft + 1.6, ft + 0.3, y) * smooth(0.45, 0.8, noise(px * 0.5 - t * 0.4, t * 0.3));
                        cr += 0.5 * foam;
                        cg += 0.3 * foam;
                        cb += 0.35 * foam;
                    }
                }
                if dz > 2.5 && dz < 14.0 && px > BOAT_X - 8.0 && px < BOAT_X + 8.0 {
                    let ix = ((px + 0.9 * fast_sin(y * 1.3 + t * 1.6)) * SCALE).floor() as i32;
                    let my = ((2.0 * (HZ_F + 3.0) - y) * SCALE).floor() as i32;
                    if ix >= 0 && (ix as usize) < W && my >= 0 && (my as usize) < H {
                        let m = my as usize * W + ix as usize;
                        if self.land[m] == 3 {
                            let a = 0.7 * smooth(HZ_F + 14.0, HZ_F + 4.0, y) * (0.6 + 0.4 * rip);
                            cr = mix(cr, 0.04, a);
                            cg = mix(cg, 0.03, a);
                            cb = mix(cb, 0.1, a);
                        }
                    }
                }
                if dim_near {
                    cr *= 0.55;
                    cg *= 0.55;
                    cb *= 0.55;
                }
                write_halftone_fast(cells, &self.lut, &self.pow_lut, k, r, x, cr, cg, cb, 0.18, fade, true);
            }
        }
    }
}
