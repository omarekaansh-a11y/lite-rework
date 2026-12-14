use super::common::{
    clamp01, fast_exp, fast_sin, fast_sin_cos, fbm, fbm_wrap, hash, mix, noise, smooth,
    PaletteLut, PowLut, BAYER, H, INV_COVER, INV_S, N, PI, SCALE, W,
};

const LOG_W: f32 = 200.0;
const LOG_H: f32 = 100.0;
const HZ: usize = 90;
const HZ_F: f32 = 60.0;
const END: f32 = 150.0;
const GLOW_X: f32 = 156.0;
const GLOW_Y: f32 = HZ_F - 1.5;

const RL: usize = 256;
const CW: usize = 800;
const CH: usize = HZ - 9;

const SKY: u8 = 0;
const WATER: u8 = 1;
const BANK: u8 = 2;
const STEPS: u8 = 3;
const BLD: u8 = 4;
const SPIRE: u8 = 5;
const UMB: u8 = 6;
const FIG: u8 = 7;
const PLAT: u8 = 8;

const LIFT: [f32; 4] = [0.0, 2.5, 1.7, 1.35];
const FLAME: [f32; 3] = [1.0, 0.62, 0.22];
const WASH: [f32; 3] = [1.0, 0.5, 0.2];
const STAR_RGB: [u8; 3] = [0xd6, 0xd4, 0xee];

const PALETTE: [u32; 45] = [
    0x141230, 0x1d1a42, 0x272257, 0x332b6a, 0x45357a, 0x5a4388, 0x7259a8,
    0x6d3a73, 0x8a4677, 0xa8527a, 0xc4607a, 0xd97a92, 0xb866a0, 0x9a68c8, 0xc868b0, 0xe8707a,
    0xd9705f, 0xe88552, 0xf29f4a, 0xf8b85a, 0xfcd07a, 0xffe3a6, 0xfff2d2,
    0x1a1220, 0x24182a, 0x301f33, 0x3f2838, 0x523340, 0x3a2c4c, 0x4d3a64,
    0x5e3524, 0x7d4527, 0xa0582a, 0xc06e2e, 0xd98a46,
    0xffffff, 0xfff6d8, 0xffd860, 0xff9f2a, 0xf06a1e, 0xc8401a, 0x8a2a16,
    0x0f1a2c, 0x162540, 0x20325a,
];

const RAMP: [[f32; 4]; 12] = [
    [0.0, 0.085, 0.07, 0.24],
    [0.14, 0.13, 0.1, 0.34],
    [0.28, 0.22, 0.14, 0.44],
    [0.42, 0.34, 0.17, 0.48],
    [0.52, 0.47, 0.21, 0.47],
    [0.62, 0.6, 0.26, 0.42],
    [0.7, 0.7, 0.31, 0.36],
    [0.78, 0.8, 0.39, 0.3],
    [0.86, 0.88, 0.5, 0.26],
    [0.92, 0.95, 0.65, 0.32],
    [0.97, 1.0, 0.8, 0.48],
    [1.0, 1.0, 0.92, 0.7],
];

const SPIRES: [[f32; 3]; 6] = [
    [118.0, 33.0, 5.2],
    [64.0, 19.0, 4.0],
    [31.0, 15.0, 3.6],
    [139.0, 8.0, 1.6],
    [90.0, 11.0, 2.4],
    [129.0, 10.0, 2.0],
];

const AARTI: [[f32; 3]; 4] = [
    [11.0, 1.15, 1.25],
    [24.0, 0.8, 0.85],
    [39.0, 1.25, 1.1],
    [54.0, 0.75, 0.75],
];

const UMBS: [f32; 4] = [70.0, 83.0, 98.0, 109.0];

#[inline]
fn wl_f(x: f32) -> f32 {
    if x < END {
        HZ_F + 0.5 + 20.0 * (1.0 - x / END).powf(1.6)
    } else {
        HZ_F + 0.5
    }
}

#[inline]
fn sc_f(x: f32) -> f32 {
    0.45 + 1.75 * (1.0 - x / END).max(0.0).powf(1.3)
}

#[inline]
fn step_top_f(x: f32) -> f32 {
    wl_f(x) - 9.5 * sc_f(x) * (0.3 + 0.7 * smooth(END, END - 16.0, x))
}

#[inline]
fn sky_heat(x: f32, y: f32) -> f32 {
    let v = clamp01(y / HZ_F);
    let dx = (x - GLOW_X).abs();
    let dy = (GLOW_Y - y).abs();
    let wide = 0.46 * (-dx / 55.0 - dy / 23.0).exp();
    let dx13 = dx / 13.0;
    let dy45 = dy / 4.5;
    let core = 0.24 * (-(dx13 * dx13 + dy45 * dy45).sqrt()).exp();
    0.06 + 0.42 * v * v + wide + core
}

#[inline]
fn ramp_idx(h: f32) -> usize {
    (clamp01(h) * RL as f32 + 0.5) as usize * 3
}

fn cloud_density(x: f32, y: f32) -> f32 {
    let q = fbm_wrap(x * 0.005, y * 0.03, 3, 4, 0);
    let d = fbm_wrap(x * 0.0125 + q * 1.8, y * 0.09 + q * 0.9, 5, 10, 0);
    let e1 = (y - 13.0) / 4.0;
    let e2 = (y - 29.0) / 5.5;
    let env = 0.03 * (-e1 * e1).exp() + 0.1 * (-e2 * e2).exp();
    let c = 46.5 + 3.0 * (fbm_wrap(x * 0.01, 9.5, 2, 8, 0) - 0.5);
    let th = 1.0 + 0.9 * fbm_wrap(x * 0.05, 3.5, 2, 40, 0);
    let yc = (y - c) / th;
    let streak = (-yc * yc).exp()
        * smooth(0.42, 0.6, fbm_wrap(x * 0.0125, 21.5, 3, 10, 0))
        * (0.75 + 0.5 * fbm_wrap(x * 0.05, y * 0.3, 3, 40, 0));
    (d + env - 0.08).max(0.36 + 0.3 * streak)
}

#[inline]
fn boat_at(lx: f32, ly: f32) -> f32 {
    let l = 9.0f32;
    if lx.abs() < l && ly > -0.6 && ly < 1.2 + 1.4 * (lx.abs() / l).powi(3) {
        return 1.0;
    }
    if lx > 4.6 && lx < 5.8 && ly > 0.0 && ly < 6.6 {
        return 1.0;
    }
    if (lx - 5.2).abs() < 0.7 && (ly - 7.2).abs() < 0.7 {
        return 1.0;
    }
    let ox = lx - 5.6;
    let oy = ly - 5.4;
    let along = ox * 0.42 - oy * 0.91;
    if along > 0.0 && along < 8.0 && (ox * 0.91 + oy * 0.42).abs() < 0.32 {
        return 1.0;
    }
    if lx > -4.0 && lx < -0.5 && ly > 0.0 && ly < 2.6 - 0.25 * (lx + 2.2).abs() {
        return 1.0;
    }
    0.0
}

pub struct VaranasiGhats {
    lut: PaletteLut,
    pow_lut: PowLut,
    rt: Vec<f32>,
    mat: Vec<u8>,
    sr: Vec<f32>,
    sg: Vec<f32>,
    sb: Vec<f32>,
    flo: Vec<f32>,
    alb: Vec<f32>,
    warm: Vec<f32>,
    step_lamps: Vec<(usize, f32)>,
    sref: Vec<f32>,
    refl0: Vec<f32>,
    refl1: Vec<f32>,
    refl2: Vec<f32>,
    mir_k: Vec<i32>,
    cover: Vec<f32>,
    clit: Vec<f32>,
    diyas: Vec<[f32; 4]>,
    dyn0: Vec<f32>,
    dyn1: Vec<f32>,
    dyn2: Vec<f32>,
    dref: Vec<f32>,
    arm: Vec<u8>,
    static_cells: Vec<u8>,
    water_reach: Vec<f32>,
    water_road: Vec<f32>,
}

impl VaranasiGhats {
    pub fn new() -> Self {
        let mut rt = vec![0.0f32; (RL + 1) * 3];
        for i in 0..=RL {
            let h = i as f32 / RL as f32;
            let mut j = 0usize;
            while j < RAMP.len() - 2 && h > RAMP[j + 1][0] {
                j += 1;
            }
            let [h0, r0, g0, b0] = RAMP[j];
            let [h1, r1, g1, b1] = RAMP[j + 1];
            let k = clamp01((h - h0) / (h1 - h0));
            rt[i * 3] = mix(r0, r1, k);
            rt[i * 3 + 1] = mix(g0, g1, k);
            rt[i * 3 + 2] = mix(b0, b1, k);
        }

        let mut blds: Vec<[f32; 4]> = Vec::new();
        let mut bx = -6.0f32;
        while bx < END - 10.0 {
            let s = sc_f(bx.max(0.0));
            let w = (8.0 + 10.0 * hash(bx as i32, 3)) * s;
            let low = (if bx > 110.0 { 0.8 } else { 1.0 }) * (0.45 + 0.55 * smooth(END - 8.0, END - 34.0, bx));
            blds.push([bx, bx + w, (7.0 + 9.0 * hash(bx as i32, 4)) * low, hash(bx as i32, 5)]);
            bx += w;
        }
        let roof_of = |x: f32| -> f32 {
            for &[x0, x1, h, _] in &blds {
                if x >= x0 && x < x1 {
                    return step_top_f(x) - h * sc_f(x);
                }
            }
            step_top_f(x)
        };

        let mut mat = vec![0u8; N];
        let mut sr = vec![0.0f32; N];
        let mut sg = vec![0.0f32; N];
        let mut sb = vec![0.0f32; N];
        let mut flo = vec![0.0f32; N];
        let mut alb = vec![0.0f32; N];
        let mut warm = vec![0.0f32; N];

        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..W {
                let k = r * W + x;
                let xc = (x as f32 + 0.5) * INV_S;
                let wl = wl_f(xc);
                if y >= wl {
                    mat[k] = WATER;
                    alb[k] = 0.25;
                    continue;
                }
                let mut m = SKY;
                let mut cr = 0.0f32;
                let mut cg = 0.0f32;
                let mut cb = 0.0f32;
                let mut fl = 0.06f32;
                let mut al = 0.0f32;
                let s = sc_f(xc);

                let clump = smooth(0.42, 0.72, fbm(xc * 0.11, 3.0, 3)) * smooth(160.0, 172.0, xc);
                let bank_top = HZ_F - 2.2 - 0.6 * fbm(xc * 0.4, 7.0, 2) - 4.0 * clump;
                if xc >= END - 4.0 && y >= bank_top {
                    m = BANK;
                    cr = 0.1;
                    cg = 0.07;
                    cb = 0.125;
                    fl = 0.03;
                }

                if xc < END {
                    let st = step_top_f(xc);
                    let mut roof = st;
                    let mut bi: i32 = -1;
                    for (i, b) in blds.iter().enumerate() {
                        if xc >= b[0] && xc < b[1] {
                            roof = st - b[2] * s;
                            bi = i as i32;
                        }
                    }
                    let mut top = roof;
                    if bi >= 0 {
                        let [x0, x1, _, hb] = blds[bi as usize];
                        let mid = (x0 + x1) / 2.0;
                        let half = (x1 - x0) / 2.0;
                        if hb > 0.45 {
                            let cx = if hb > 0.75 { x0 + half * 0.4 } else { mid };
                            let dx = (xc - cx).abs() / (1.6 * s);
                            if dx < 1.0 {
                                top = top.min(roof - 1.4 * s - 1.5 * s * (1.0 - dx * dx).sqrt());
                            }
                            if dx < 1.1 && dx > 0.7 {
                                top = top.min(roof - 1.4 * s);
                            }
                        }
                        if (xc - x0).abs() < 0.6 * s || (xc - x1).abs() < 0.6 * s {
                            top = top.min(roof - 0.6 * s);
                        }
                    }
                    if y >= top && y < st {
                        m = BLD;
                        cr = 0.075;
                        cg = 0.05;
                        cb = 0.09;
                        let fy = (y - top) / (st - top).max(1.0);
                        cr *= 1.1 - 0.4 * fy;
                        cg *= 1.1 - 0.4 * fy;
                        cb *= 1.1 - 0.3 * fy;
                        al = 0.5;
                        if bi >= 0 && s > 0.6 {
                            let b = blds[bi as usize];
                            let fx = (xc - b[0]) / (2.4 * s);
                            let fz = (st - y) / (3.0 * s);
                            let ix = fx.floor() as i32;
                            let iz = fz.floor() as i32;
                            let ffx = fx - ix as f32;
                            let ffz = fz - iz as f32;
                            if ffx > 0.35 && ffx < 0.7 && ffz > 0.25 && ffz < 0.75 && iz >= 1 && st - y < b[2] * s - 1.5 * s {
                                let lit = hash(bi * 31 + ix, iz * 7) < if s > 1.2 { 0.28 } else { 0.2 };
                                if lit {
                                    cr += 0.5;
                                    cg += 0.28;
                                    cb += 0.08;
                                } else {
                                    cr *= 0.55;
                                    cg *= 0.55;
                                    cb *= 0.65;
                                    al = 0.2;
                                }
                            }
                        }
                        fl = 0.14;
                    }
                    if y >= st {
                        m = STEPS;
                        let sp = 1.6 * s;
                        let near = (wl - y) / (wl - st);
                        if sp < 2.2 {
                            let odd = ((wl - y).floor() as i32 & 1) != 0;
                            cr = 0.19;
                            cg = 0.13;
                            cb = 0.25;
                            if odd {
                                cr *= 0.55;
                                cg *= 0.55;
                                cb *= 0.58;
                            }
                            al = if odd { 0.4 } else { 0.75 };
                        } else {
                            let ph = ((wl - y) / sp) % 1.0;
                            if ph < 0.6 {
                                cr = 0.24 + 0.05 * (1.0 - near);
                                cg = 0.15;
                                cb = 0.2;
                                al = 1.0;
                            } else {
                                cr = 0.05;
                                cg = 0.035;
                                cb = 0.06;
                                al = 0.3;
                            }
                        }
                        if wl - y < 1.2 * s {
                            cr *= 0.6;
                            cg *= 0.6;
                            cb *= 0.75;
                            al *= 0.6;
                        }
                        fl = 0.12;
                    }
                }

                for &[sx, sh, sw] in &SPIRES {
                    let base = roof_of(sx) + 1.0;
                    let h = base - y;
                    if h < -1.0 || h > sh + 2.5 {
                        continue;
                    }
                    let dx = (xc - sx).abs();
                    let f = h / sh;
                    let mut hw = if f <= 1.0 {
                        sw * (1.0 - f.max(0.0).powf(1.8)).max(0.0).powf(0.6)
                    } else {
                        0.0
                    };
                    if f > 0.92 && f < 1.02 {
                        hw = hw.max(sw * 0.32);
                    }
                    if f >= 1.02 && h < sh + 2.2 {
                        hw = hw.max(0.35 + 0.2 * (((h - sh) / 2.2) * PI).sin());
                    }
                    if h >= -1.0 && h < 0.5 {
                        hw = sw * 1.15;
                    }
                    if dx <= hw {
                        m = SPIRE;
                        let band = if ((h / 1.6).floor() as i32) % 2 != 0 { 0.8 } else { 1.0 };
                        cr = 0.085 * band;
                        cg = 0.055 * band;
                        cb = 0.095 * band;
                        fl = 0.12;
                        al = 0.35;
                    }
                }

                for &ux in &UMBS {
                    let s2 = sc_f(ux);
                    let wl2 = wl_f(ux);
                    let cy = wl2 - (wl2 - step_top_f(ux)) * 0.55;
                    let dx = (xc - ux) / (3.0 * s2);
                    let dy = (cy - y) / (1.4 * s2);
                    if dy > 0.0 && dy < 1.0 && dx.abs() < (1.0 - dy * dy).sqrt() {
                        m = UMB;
                        cr = 0.07;
                        cg = 0.045;
                        cb = 0.075;
                        al = 0.4;
                    }
                    if dy <= 0.0 && dy > -0.25 && dx.abs() < 1.0 {
                        m = UMB;
                        cr = 0.05;
                        cg = 0.03;
                        cb = 0.05;
                        al = 0.2;
                    }
                    if (xc - ux).abs() < 0.5 && y > cy && y < cy + 2.2 * s2 {
                        m = UMB;
                        cr = 0.04;
                        cg = 0.03;
                        cb = 0.04;
                        al = 0.1;
                    }
                }

                for &[ax, _, _] in &AARTI {
                    let s2 = sc_f(ax);
                    let u = 1.3 * s2;
                    let base = wl_f(ax) - 2.6 * s2;
                    let dx = (xc - ax) / u;
                    let fy = (base - y) / u;
                    let bw = if fy < 0.0 {
                        -1.0
                    } else if fy < 2.2 {
                        0.66 - 0.04 * fy
                    } else if fy < 4.1 {
                        0.58 + 0.32 * smooth(2.2, 3.7, fy)
                    } else if fy < 4.5 {
                        0.28
                    } else {
                        -1.0
                    };
                    let head = (dx * 1.05).hypot(fy - 5.05) < 0.62;
                    if dx.abs() < bw || head {
                        m = FIG;
                        cr = 0.035;
                        cg = 0.022;
                        cb = 0.035;
                        fl = 0.02;
                        al = 0.04;
                    }
                    if y >= base && y < base + 0.7 * s2 && (xc - ax).abs() < 2.3 * u {
                        m = PLAT;
                        cr = 0.12;
                        cg = 0.07;
                        cb = 0.06;
                        fl = 0.04;
                        al = 0.8;
                    }
                }

                if m == SKY {
                    let veil = 0.92 + 0.16 * fbm(xc * 0.05, y * 0.1, 3);
                    let hh = sky_heat(xc, y)
                        + 0.05 * (fbm(xc * 0.07 + 11.0, y * 0.16, 2) - 0.5)
                        + 0.1 * (fbm(xc * 0.025 + 3.0, y * 0.09 + 5.0, 3) - 0.5);
                    warm[k] = smooth(0.3, 0.9, hh);
                    let i = ramp_idx(hh);
                    cr = rt[i] * veil;
                    cg = rt[i + 1] * veil;
                    cb = rt[i + 2] * veil;
                    fl = 0.2;
                }
                mat[k] = m;
                sr[k] = cr;
                sg[k] = cg;
                sb[k] = cb;
                flo[k] = fl;
                alb[k] = al;
            }
        }

        let mut rim_r = vec![0.0f32; N];
        let mut rim_g = vec![0.0f32; N];
        let mut rim_b = vec![0.0f32; N];
        for r in 1..(H - 1) {
            for x in 2..(W - 2) {
                let k = r * W + x;
                let m = mat[k];
                if m == SKY || m == WATER {
                    continue;
                }
                let xc = (x as f32 + 0.5) * INV_S;
                let toward = if xc < GLOW_X { 1isize } else { -1 };
                let strong = 0.75 * (-(xc - GLOW_X).abs() / 42.0).exp();
                let mut a = 0.0f32;
                if mat[(k as isize + toward) as usize] == SKY {
                    a = strong;
                } else if mat[(k as isize + 2 * toward) as usize] == SKY {
                    a = strong * 0.4;
                }
                if a > 0.0 {
                    rim_r[k] = 0.85 * a;
                    rim_g[k] = 0.45 * a;
                    rim_b[k] = 0.26 * a;
                }
                if mat[k - W] == SKY {
                    rim_r[k] += sr[k - W] * 0.3;
                    rim_g[k] += sg[k - W] * 0.3;
                    rim_b[k] += sb[k - W] * 0.3;
                }
            }
        }
        for k in 0..N {
            sr[k] += rim_r[k];
            sg[k] += rim_g[k];
            sb[k] += rim_b[k];
        }

        let mut step_lamps = Vec::new();
        for x in 3..177 {
            let xc = (x as f32 + 0.5) * INV_S;
            let s = sc_f(xc);
            let r0 = (step_top_f(xc) * SCALE).floor() as usize;
            let r1 = ((wl_f(xc) - 1.0) * SCALE).ceil() as usize;
            for r in r0..r1 {
                let k = r * W + x;
                if mat[k] != STEPS {
                    continue;
                }
                let y = (r as f32 + 0.5) * INV_S;
                let dx36 = (xc - 33.0) / 36.0;
                let near = (-dx36 * dx36).exp();
                if hash(x as i32 * 3 + 7, r as i32 * 5) < 0.02 * near + 0.004
                    && ((wl_f(xc) - y) / (1.6 * s)) % 1.0 < 0.3
                {
                    step_lamps.push((k, hash(x as i32, r as i32) * 40.0));
                }
            }
        }

        let mut sref = vec![0.0f32; N];
        let mut x_l = 58.0f32;
        while x_l < END - 3.0 {
            let s = sc_f(x_l);
            let ly = step_top_f(x_l) - 0.4 * s + (wl_f(x_l) - step_top_f(x_l)) * 0.55 * hash(x_l as i32, 78).powi(2);
            let halo = 1.0 + 3.2 * s;
            let rad = (halo * 3.0).ceil();
            let r0 = ((ly - rad) * SCALE).floor().max(0.0) as usize;
            let r1 = (((ly + rad) * SCALE).ceil() as usize).min(H);
            let x0 = ((x_l - rad) * SCALE).floor().max(0.0) as usize;
            let x1 = (((x_l + rad) * SCALE).ceil() as usize).min(W);
            for r in r0..r1 {
                let y = (r as f32 + 0.5) * INV_S;
                for xx in x0..x1 {
                    let k = r * W + xx;
                    if mat[k] == WATER || mat[k] == SKY {
                        continue;
                    }
                    let d = ((xx as f32 + 0.5) * INV_S - x_l).hypot(y - ly);
                    let d06 = d / 0.6;
                    let v = (-d06 * d06).exp() * 1.3 + (-d / 1.4).exp() * 0.12;
                    let p = (-d / halo).exp() * 0.3 * alb[k];
                    sr[k] += v + p * WASH[0];
                    sg[k] += v * 0.76 + p * WASH[1];
                    sb[k] += v * 0.42 + p * WASH[2];
                }
            }
            let wl = wl_f(x_l);
            let width = 0.35 + 0.35 * s;
            let len = 9.0 * s;
            for r in ((wl * SCALE).floor() as usize)..H {
                let y = (r as f32 + 0.5) * INV_S;
                let a = (-(y - wl).max(0.0) / len).exp() * 0.5;
                if a < 0.01 {
                    break;
                }
                let xx0 = ((x_l - 3.0) * SCALE).floor().max(0.0) as usize;
                let xx1 = (((x_l + 3.0) * SCALE).ceil() as usize).min(W);
                for xx in xx0..xx1 {
                    let xw = ((xx as f32 + 0.5) * INV_S - x_l) / width;
                    sref[r * W + xx] += a * (-xw * xw).exp();
                }
            }
            x_l += (5.0 + 10.0 * hash(x_l as i32, 77)) * s.max(0.8);
        }

        let mut refl0 = vec![0.0f32; N];
        let mut refl1 = vec![0.0f32; N];
        let mut refl2 = vec![0.0f32; N];
        let mut mir_k = vec![-1i32; N];
        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..W {
                let k = r * W + x;
                if mat[k] != WATER {
                    continue;
                }
                let xc = (x as f32 + 0.5) * INV_S;
                let wl = wl_f(xc);
                let d = y - wl;
                let mut ar = 0.0f32;
                let mut ag = 0.0f32;
                let mut ab = 0.0f32;
                for o in 0..2 {
                    let ym = wl - d * 0.85 - 0.4 - o as f32 * 0.8;
                    let ym_p = (ym * SCALE).floor() as isize;
                    let q = if ym_p < 0 {
                        -1isize
                    } else {
                        ym_p * W as isize + x as isize
                    };
                    let i = ramp_idx(sky_heat(xc, (wl - d * 0.36 - 1.0 - o as f32 * 0.6).max(0.0)));
                    let (cr, cg, cb) = if q < 0 || mat[q as usize] == WATER || mat[q as usize] == SKY {
                        (rt[i], rt[i + 1], rt[i + 2])
                    } else {
                        let qu = q as usize;
                        if o == 0 {
                            mir_k[k] = qu as i32;
                        }
                        (sr[qu] + rt[i] * 0.22, sg[qu] + rt[i + 1] * 0.22, sb[qu] + rt[i + 2] * 0.22)
                    };
                    ar += cr;
                    ag += cg;
                    ab += cb;
                }
                let a = 0.8 - 0.4 * smooth(HZ_F, LOG_H, y);
                refl0[k] = (ar / 2.0) * a;
                refl1[k] = (ag / 2.0) * a;
                refl2[k] = (ab / 2.0) * a;
            }
        }

        let mut cover = vec![0.0f32; CW * CH];
        let mut clit = vec![0.0f32; CW * CH];
        for r in 0..CH {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..CW {
                let d = cloud_density(x as f32, y);
                cover[r * CW + x] = smooth(0.47, 0.62, d);
                clit[r * CW + x] = clamp01(0.4 + (d - cloud_density(x as f32, y + 2.0)) * 5.5 + (cloud_density(x as f32, y - 2.5) - d) * 1.5);
            }
        }

        let diyas = (0..34)
            .map(|i| {
                let q = hash(i, 61);
                let y = HZ_F + 5.0 + 34.0 * q.powf(1.3);
                [hash(i, 62) * 260.0 - 30.0, y, hash(i, 63) * 50.0, 0.6 + 0.6 * hash(i, 64)]
            })
            .collect();

        let lut = PaletteLut::new(&PALETTE);
        let pow_lut = PowLut::new(0.72, 0.95);
        let mut static_cells = vec![0u8; N * 4];
        let mut water_reach = vec![0.0f32; N];
        let mut water_road = vec![0.0f32; N];
        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..W {
                let px = (x as f32 + 0.5) * INV_S;
                let k = r * W + x;
                let m = mat[k];
                if m == WATER {
                    let rdx = (px - GLOW_X) / 15.0;
                    water_reach[k] = (-rdx * rdx).exp() * smooth(HZ_F + 2.5, HZ_F + 5.5, y);
                    let gw = 1.3 + (y - HZ_F) * 0.15;
                    let gx = (px - GLOW_X) / gw;
                    if gx > -3.0 && gx < 3.0 {
                        water_road[k] = (-gx * gx).exp() * (-(y - HZ_F) / 24.0).exp();
                    }
                } else if m != SKY {
                    let cr = sr[k];
                    let cg = sg[k];
                    let cb = sb[k];
                    let fl = flo[k];
                    let peak = cr.max(cg).max(cb).max(1e-4);
                    let level = clamp01(fl + (1.0 - fl) * pow_lut.get(peak));
                    let step = (level * 3.0 + BAYER[(r & 3) * 4 + (x & 3)]).round().clamp(0.0, 3.0) as usize;
                    let off = k * 4;
                    if step == 0 {
                        static_cells[off] = 255;
                    } else {
                        let want = ((level + 0.06) * INV_COVER[step]).min(1.0);
                        let s = LIFT[step].min((0.3 + 0.7 * want) / peak);
                        let rgb = lut.nearest_rgb(cr * s, cg * s, cb * s);
                        static_cells[off] = (step - 1) as u8;
                        static_cells[off + 1] = rgb[0];
                        static_cells[off + 2] = rgb[1];
                        static_cells[off + 3] = rgb[2];
                    }
                }
            }
        }

        Self {
            lut,
            pow_lut,
            rt,
            mat,
            sr,
            sg,
            sb,
            flo,
            alb,
            warm,
            step_lamps,
            sref,
            refl0,
            refl1,
            refl2,
            mir_k,
            cover,
            clit,
            diyas,
            dyn0: vec![0.0f32; N],
            dyn1: vec![0.0f32; N],
            dyn2: vec![0.0f32; N],
            dref: vec![0.0f32; N],
            arm: vec![0u8; N],
            static_cells,
            water_reach,
            water_road,
        }
    }

    #[inline(always)]
    fn add_glow(&mut self, fx: f32, fy: f32, core: f32, halo: f32, amp: f32) {
        let rad = (halo * 3.2).ceil();
        let r0 = ((fy - rad) * SCALE).floor().max(0.0) as usize;
        let r1 = (((fy + rad) * SCALE).ceil() as usize).min(H);
        let x0 = ((fx - rad) * SCALE).floor().max(0.0) as usize;
        let x1 = (((fx + rad) * SCALE).ceil() as usize).min(W);
        let inv_core = 1.0 / core;
        let inv_halo = 1.0 / halo;
        for r in r0..r1 {
            let dy = ((r as f32 + 0.5) * INV_S - fy) * 0.85;
            for x in x0..x1 {
                let k = r * W + x;
                let dx = (x as f32 + 0.5) * INV_S - fx;
                let d = dx.hypot(dy);
                let am = if self.mat[k] == FIG { amp * 0.15 } else { amp };
                let dc = d * inv_core;
                let c = fast_exp(-dc * dc) * 1.6 * am;
                let v = fast_exp(-d * inv_halo) * 0.35 * am;
                self.dyn0[k] += c + v * FLAME[0];
                self.dyn1[k] += c * 0.86 + v * FLAME[1];
                self.dyn2[k] += c * 0.55 + v * FLAME[2];
            }
        }
    }

    #[inline(always)]
    fn add_wash(&mut self, fx: f32, fy: f32, halo: f32, amp: f32) {
        let rad = (halo * 2.6).ceil();
        let r0 = ((fy - rad) * SCALE).floor().max(0.0) as usize;
        let r1 = (((fy + rad) * SCALE).ceil() as usize).min(H);
        let x0 = ((fx - rad) * SCALE).floor().max(0.0) as usize;
        let x1 = (((fx + rad) * SCALE).ceil() as usize).min(W);
        let inv_halo = 1.0 / halo;
        for r in r0..r1 {
            let py = (r as f32 + 0.5) * INV_S;
            for x in x0..x1 {
                let k = r * W + x;
                let a = self.alb[k];
                if a == 0.0 {
                    continue;
                }
                let d = ((x as f32 + 0.5) * INV_S - fx).hypot(py - fy);
                let v = fast_exp(-d * inv_halo) * amp * a;
                self.dyn0[k] += v * WASH[0];
                self.dyn1[k] += v * WASH[1];
                self.dyn2[k] += v * WASH[2];
            }
        }
    }

    #[inline(always)]
    fn add_streak(&mut self, fx: f32, wl: f32, width: f32, len: f32, amp: f32) {
        let r0 = (wl * SCALE).floor().max(0.0) as usize;
        let x0 = ((fx - 3.0 * width - 1.0) * SCALE).floor().max(0.0) as usize;
        let x1 = (((fx + 3.0 * width + 1.0) * SCALE).ceil() as usize).min(W);
        let inv_len = 1.0 / len;
        let inv_w = 1.0 / width;
        for r in r0..H {
            let dy = (r as f32 + 0.5) * INV_S - wl;
            let a = fast_exp(-dy.max(0.0) * inv_len) * amp * smooth(-0.5, 1.0, dy);
            if a < 0.01 && dy > 0.0 {
                break;
            }
            for x in x0..x1 {
                let k = r * W + x;
                if self.mat[k] == WATER {
                    let xw = ((x as f32 + 0.5) * INV_S - fx) * inv_w;
                    self.dref[k] += a * fast_exp(-xw * xw);
                }
            }
        }
    }

    pub fn render(&mut self, t: f32, cells: &mut [u8]) {
        self.dyn0.fill(0.0);
        self.dyn1.fill(0.0);
        self.dyn2.fill(0.0);
        self.dref.fill(0.0);
        self.arm.fill(0);

        for (i, &[ax, sw, sl]) in AARTI.iter().enumerate() {
            let s = sc_f(ax);
            let u = 1.3 * s;
            let base = wl_f(ax) - 2.6 * s;
            let ph = t * 1.1 + i as f32 * 1.3;
            let (s_ph, c_ph) = fast_sin_cos(ph);
            let fx = ax + 0.9 * u + c_ph * 1.1 * u;
            let fy = base - 7.2 * u + s_ph * 0.6 * u;
            let sx0 = ax + 0.62 * u;
            let sy0 = base - 3.8 * u;
            let ex = fx - sx0;
            let ey = fy + 0.6 * u - sy0;
            let el = ex * ex + ey * ey;
            let r0 = ((sy0.min(fy) - 1.0) * SCALE).floor().max(0.0) as usize;
            let r1 = (((sy0.max(fy) + 1.0) * SCALE).ceil() as usize).min(H - 1);
            let x0 = ((sx0.min(fx) - 1.0) * SCALE).floor().max(0.0) as usize;
            let x1 = (((sx0.max(fx) + 1.0) * SCALE).ceil() as usize).min(W - 1);
            for r in r0..=r1 {
                let py = (r as f32 + 0.5) * INV_S - sy0;
                for x in x0..=x1 {
                    let px = (x as f32 + 0.5) * INV_S - sx0;
                    let q = clamp01((px * ex + py * ey) / el);
                    if (px - q * ex).hypot(py - q * ey) < 0.28 * u {
                        self.arm[r * W + x] = 1;
                    }
                }
            }
            let fl = 0.85 + 0.15 * fast_sin(t * 13.0 + i as f32 * 5.0) * fast_sin(t * 7.3 + i as f32);
            self.add_glow(fx, fy, 0.6 * u, 1.7 * u, fl);
            self.add_wash(fx, fy + 2.0 * u, 7.5 * s, 0.34 * fl);
            self.add_streak(fx, wl_f(fx), 0.8 * s * sw, 15.0 * s * sl, 0.75 * fl);
        }

        for &(k, ph) in &self.step_lamps {
            let v = 0.7 + 0.3 * fast_sin(t * 5.0 + ph);
            self.dyn0[k] += v * FLAME[0];
            self.dyn1[k] += v * FLAME[1] * 0.95;
            self.dyn2[k] += v * FLAME[2];
        }

        for idx in 0..self.diyas.len() {
            let [x0, y, ph, sz] = self.diyas[idx];
            let near = (y - HZ_F) / (LOG_H - HZ_F);
            let x = (x0 + t * (0.25 + 0.9 * near)).rem_euclid(260.0) - 30.0;
            if x < -3.0 || x > LOG_W + 3.0 || y < wl_f(x) + 0.8 {
                continue;
            }
            let fl = 0.8 + 0.2 * fast_sin(t * 9.0 + ph);
            let s = (0.35 + 0.9 * near) * sz;
            self.add_glow(x, y - 0.3, 0.45 + 0.3 * s, 0.6 + 1.2 * s, fl * 0.8);
            self.add_streak(x, y + 0.2, 0.3 + 0.35 * s, 2.0 + 5.0 * s, 0.6 * fl);
        }

        let drift = t * 0.9 + 720.0;
        let bx = (159.0 - t * 0.1 + 24.0).rem_euclid(250.0) - 24.0;
        let by = 71.0 + fast_sin(t * 0.9) * 0.15;

        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            let in_boat_y = y > by - 11.0 && y < by + 11.0;
            let lo_sky = smooth(12.0, 30.0, y);
            let water_v = (y - HZ_F) / (LOG_H - HZ_F);
            let water_wob_amp = 1.2 + 4.0 * water_v;
            let water_fade = smooth(LOG_H + 4.0, LOG_H - 16.0, y);
            let r_lt_ch = r < CH;
            let row_cw = r * CW;
            let row_w = r * W;

            for x in 0..W {
                let k = row_w + x;
                let m = self.mat[k];
                let d0 = self.dyn0[k];
                let d1 = self.dyn1[k];
                let d2 = self.dyn2[k];
                let arm_k = self.arm[k];

                if m != SKY && m != WATER && d0 == 0.0 && d1 == 0.0 && d2 == 0.0 && arm_k == 0 && !in_boat_y {
                    let off = k * 4;
                    cells[off..off + 4].copy_from_slice(&self.static_cells[off..off + 4]);
                    continue;
                }

                let px = (x as f32 + 0.5) * INV_S;
                let mut cr = self.sr[k];
                let mut cg = self.sg[k];
                let mut cb = self.sb[k];
                let mut floor = self.flo[k];
                let mut fade = 1.0f32;
                let mut star = false;

                if m == SKY {
                    if r_lt_ch {
                        let sx = px + drift;
                        let ix_f = sx.floor();
                        let fx = sx - ix_f;
                        let ix = (ix_f as i32).rem_euclid(CW as i32) as usize;
                        let i0 = row_cw + ix;
                        let i1 = row_cw + if ix + 1 < CW { ix + 1 } else { 0 };
                        let c = self.cover[i0] + (self.cover[i1] - self.cover[i0]) * fx;
                        if c > 0.01 {
                            let l = self.clit[i0] + (self.clit[i1] - self.clit[i0]) * fx;
                            let lit = mix(0.3 + 0.7 * l, 0.9 * l * l, lo_sky);
                            let i = ramp_idx(0.56 + 0.38 * self.warm[k] + 0.08 * l);
                            let kr = mix(0.075, self.rt[i], lit);
                            let kg = mix(0.05, self.rt[i + 1], lit);
                            let kb = mix(0.15, self.rt[i + 2], lit);
                            cr = mix(cr, kr, c);
                            cg = mix(cg, kg, c);
                            cb = mix(cb, kb, c);
                            floor = mix(floor, 0.06, c * (1.0 - lit));
                        } else if y < 24.0 && hash(x as i32, r as i32 * 3 + 11) > 0.993 {
                            let tw = 0.4 + 0.25 * fast_sin(t * (1.3 + hash(x as i32, r as i32) * 2.0) + hash(r as i32, x as i32) * 6.28);
                            cr = cr.max(tw * 0.9);
                            cg = cg.max(tw * 0.88);
                            cb = cb.max(tw);
                            star = true;
                        }
                    }
                } else if m == WATER {
                    let w = 0.6 * noise(px * 0.05 + t * 0.08, y * 0.45 - t * 0.45)
                        + 0.4 * noise(px * 0.16 - t * 0.15, y * 0.95 - t * 0.9);
                    let swell = 0.55 + 0.9 * w;
                    cr = 0.035 * swell;
                    cg = 0.045 * swell;
                    cb = 0.12 * swell;
                    let wob = (noise(px * 0.04 + 7.0, y * 0.3 - t * 0.6) - 0.5) * water_wob_amp;
                    let sx = ((px + wob) * SCALE).clamp(0.0, W as f32 - 1.001);
                    let sx_i = sx as usize;
                    let i0 = row_w + sx_i;
                    let fx = sx - sx_i as f32;
                    let dash = smooth(0.25, 0.75, noise(px * 0.12 + 3.0, y * 0.8 - t * 1.1));
                    let reach = self.water_reach[k];
                    let da = mix(0.15 + 1.1 * dash, 0.7 + 0.5 * dash, reach);
                    cr += (self.refl0[i0] + (self.refl0[i0 + 1] - self.refl0[i0]) * fx) * da;
                    cg += (self.refl1[i0] + (self.refl1[i0 + 1] - self.refl1[i0]) * fx) * da;
                    cb += (self.refl2[i0] + (self.refl2[i0 + 1] - self.refl2[i0]) * fx) * da;
                    let q = self.mir_k[k];
                    if q >= 0 {
                        let qu = q as usize;
                        cr += self.dyn0[qu] * 0.4 * da;
                        cg += self.dyn1[qu] * 0.4 * da;
                        cb += self.dyn2[qu] * 0.4 * da;
                    }
                    let fl = (self.dref[i0] + (self.dref[i0 + 1] - self.dref[i0]) * fx
                        + self.sref[i0]
                        + (self.sref[i0 + 1] - self.sref[i0]) * fx)
                        * (0.2 + 1.1 * dash);
                    cr += fl * FLAME[0];
                    cg += fl * FLAME[1];
                    cb += fl * FLAME[2];
                    let road = self.water_road[k];
                    if road > 0.0 {
                        let rip = noise(px * 0.45 + y * 0.1 - t * 0.3, y * 1.3 - t * 1.6);
                        let glint = smooth(0.42, 0.78, 0.45 * w + 0.55 * rip) * road;
                        cr += glint + 0.12 * road;
                        cg += 0.78 * glint + 0.07 * road;
                        cb += 0.42 * glint + 0.04 * road;
                    }
                    floor = 0.12;
                    fade = water_fade;
                }

                if in_boat_y {
                    let lx = px - bx;
                    if lx > -14.0 && lx < 15.0 {
                        let bs = 0.85f32;
                        let mut cov = 0.0f32;
                        let mut rc = 0.0f32;
                        for sy2 in 0..2 {
                            for sx2 in 0..2 {
                                let bpx = (lx + (-0.25 + sx2 as f32 * 0.5) * INV_S) / bs;
                                let bpy = (by - (y + (-0.25 + sy2 as f32 * 0.5) * INV_S)) / bs;
                                cov += boat_at(bpx, bpy);
                                if m == WATER {
                                    rc += boat_at(bpx, -bpy * 0.9);
                                }
                            }
                        }
                        cov *= 0.25;
                        rc *= 0.25;
                        if cov > 0.0 {
                            cr = mix(cr, 0.035, cov);
                            cg = mix(cg, 0.022, cov);
                            cb = mix(cb, 0.035, cov);
                            floor = mix(floor, 0.02, cov);
                            star = false;
                        } else if rc > 0.0 {
                            cr *= 1.0 - 0.8 * rc;
                            cg *= 1.0 - 0.8 * rc;
                            cb *= 1.0 - 0.75 * rc;
                        }
                    }
                }

                if arm_k != 0 {
                    cr = 0.035 + d0 * 0.12;
                    cg = 0.022 + d1 * 0.12;
                    cb = 0.035 + d2 * 0.12;
                    floor = 0.02;
                } else {
                    cr += d0;
                    cg += d1;
                    cb += d2;
                }

                let peak = cr.max(cg).max(cb).max(1e-4);
                let level = clamp01(floor + (1.0 - floor) * self.pow_lut.get(peak)) * fade;
                let step = (level * 3.0 + BAYER[(r & 3) * 4 + (x & 3)]).round().clamp(0.0, 3.0) as usize;
                let off = k * 4;
                if step == 0 {
                    unsafe {
                        *cells.get_unchecked_mut(off) = 255;
                        *cells.get_unchecked_mut(off + 1) = 0;
                        *cells.get_unchecked_mut(off + 2) = 0;
                        *cells.get_unchecked_mut(off + 3) = 0;
                    }
                } else if star {
                    unsafe {
                        *cells.get_unchecked_mut(off) = (step - 1) as u8;
                        *cells.get_unchecked_mut(off + 1) = STAR_RGB[0];
                        *cells.get_unchecked_mut(off + 2) = STAR_RGB[1];
                        *cells.get_unchecked_mut(off + 3) = STAR_RGB[2];
                    }
                } else {
                    let want = ((level + 0.06) * INV_COVER[step]).min(1.0);
                    let s = LIFT[step].min((0.3 + 0.7 * want) / peak);
                    let rgb = self.lut.nearest_rgb(cr * s, cg * s, cb * s);
                    unsafe {
                        *cells.get_unchecked_mut(off) = (step - 1) as u8;
                        *cells.get_unchecked_mut(off + 1) = rgb[0];
                        *cells.get_unchecked_mut(off + 2) = rgb[1];
                        *cells.get_unchecked_mut(off + 3) = rgb[2];
                    }
                }
            }
        }
    }
}
