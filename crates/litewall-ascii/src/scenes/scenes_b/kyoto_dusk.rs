use super::common::{
    clamp01, fast_exp, fast_pow110, fast_sin, fbm_p, hash, mix, noise, noise_p, smooth,
    write_halftone_cell_peak, PaletteLut, BAYER, H, INV_S, N, SCALE, W,
};

const SHORE: f32 = 80.0;
const SHORE_R: usize = 120;
const PX: f32 = 141.0;
const MOON_X: f32 = 176.0;
const MOON_Y: f32 = 17.0;
const LX: f32 = 53.0;
const LB: f32 = 98.0;
const LS: f32 = 1.8;
const LAMP_X: f32 = LX;
const LAMP_Y: f32 = LB - (LB - 83.0) * LS;

const SKY: u8 = 0;
const HILL: u8 = 1;
const TOWN: u8 = 2;
const PAGODA: u8 = 3;
const POND: u8 = 4;
const BANK: u8 = 5;
const TREE: u8 = 6;
const BLOOM: u8 = 7;
const STONE: u8 = 8;
const FLAME: u8 = 9;

const CW: usize = 750;
const C0: f32 = 34.0;
const C1: f32 = 68.0;
const C0_R: usize = 51;
const C1_R: usize = 102;

const EAVE: [f32; 5] = [68.5, 58.0, 48.5, 40.0, 32.5];
const ROOF: [f32; 5] = [14.5, 13.4, 12.3, 11.2, 10.1];
const BODY: [f32; 5] = [6.4, 5.9, 5.4, 4.9, 4.4];

const PALETTE: [[u8; 3]; 41] = [
    [0x1c, 0x1d, 0x4a], [0x26, 0x27, 0x59], [0x33, 0x31, 0x6b], [0x43, 0x3d, 0x7c], [0x57, 0x4a, 0x8c], [0x6e, 0x5a, 0x9a],
    [0x8a, 0x5a, 0x92], [0xa8, 0x66, 0x8f], [0xc4, 0x74, 0x8f], [0xdb, 0x8a, 0x95], [0xec, 0x9f, 0x9c], [0xf6, 0xb8, 0xa8], [0xfb, 0xd0, 0xb8],
    [0xff, 0xf1, 0xd8], [0xff, 0xfa, 0xf0], [0x7e, 0x5f, 0x9e],
    [0xf9, 0xd3, 0xdc], [0xf2, 0xb2, 0xc4], [0xe2, 0x8f, 0xab], [0xc6, 0x6e, 0x92], [0x9c, 0x52, 0x79], [0x74, 0x40, 0x5f],
    [0xff, 0xd9, 0xa0], [0xff, 0xbb, 0x6a], [0xf2, 0x9a, 0x4a], [0xd0, 0x76, 0x3a], [0xa3, 0x5a, 0x35],
    [0x2a, 0x22, 0x40], [0x3a, 0x2c, 0x50], [0x4a, 0x38, 0x60],
    [0x5b, 0x4f, 0x86], [0x7a, 0x6a, 0xa0],
    [0x2c, 0x3a, 0x3a], [0x3d, 0x4c, 0x46], [0x56, 0x60, 0x4f],
    [0x9a, 0x6a, 0xa0], [0xb4, 0x7e, 0xa6],
    [0x4a, 0x30, 0x38], [0x6a, 0x44, 0x48],
    [0x2b, 0x3a, 0x6a], [0x3e, 0x4f, 0x86],
];

struct Petal {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    sw: f32,
    sf: f32,
    ph: f32,
    tum: f32,
}

pub struct KyotoDusk {
    lut: PaletteLut,
    mat: Vec<u8>,
    r_base: Vec<f32>,
    g_base: Vec<f32>,
    b_base: Vec<f32>,
    rr: Vec<f32>,
    rg: Vec<f32>,
    rb: Vec<f32>,
    floor_a: Vec<f32>,
    warmth: Vec<f32>,
    glow: Vec<f32>,
    stars: Vec<(usize, f32, f32)>,
    ccov: Vec<f32>,
    clit: Vec<f32>,
    petals: Vec<Petal>,
    floaters: Vec<(f32, f32, f32)>,
    dith: Vec<f32>,
    tone: [f32; 1025],
    bg_cells: Vec<u8>,
    dyn_pixels: Vec<u32>,
    west_x: [f32; W],
}

#[inline]
fn seg(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> (f32, f32) {
    let dx = bx - ax;
    let dy = by - ay;
    let k = clamp01(((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy));
    let ex = ax + dx * k - px;
    let ey = ay + dy * k - py;
    ((ex * ex + ey * ey).sqrt(), k)
}

fn pagoda_at(dx: f32, y: f32) -> u8 {
    let ax = dx.abs();
    if y >= 76.0 && y < SHORE + 0.5 {
        return if ax <= 9.5 - if y < 77.0 { 1.0 } else { 0.0 } { 1 } else { 0 };
    }
    for i in 0..5 {
        let e = EAVE[i];
        let r = ROOF[i];
        let u = ax / r;
        if u <= 1.0 {
            let lift = 3.5 * u * u * u * u;
            let bottom = e - lift + 0.6;
            let top = e - lift - 1.2 - 3.6 * (1.0 - u).powf(1.7);
            if y >= top && y < bottom {
                if y < top + 0.9 {
                    return 4;
                }
                if y > bottom - 1.0 {
                    return 3;
                }
                return 2;
            }
        }
        let floor = if i == 0 { 76.0 } else { EAVE[i - 1] - 3.6 };
        if y >= e + 0.6 && y < floor && ax <= BODY[i] {
            if i == 0 && ax <= 1.0 && y > 72.0 && y < 75.5 {
                return 6;
            }
            if y < e + 2.0 && ax <= BODY[i] + 1.2 {
                return 3;
            }
            return 1;
        }
        if i > 0 && y >= e + 0.6 && y < e + 2.0 && ax <= BODY[i] + 1.2 {
            return 3;
        }
    }
    let top = EAVE[4] - 1.2 - 3.6 - 0.2;
    if y < top && y >= 9.0 {
        if y >= top - 1.5 {
            return if ax <= 2.4 { 3 } else { 0 };
        }
        if y >= 15.0 && y < top - 1.5 {
            let ring = (((y - 15.0) / 1.2).floor() as i32) & 1;
            return if ax <= if ring != 0 { 1.4 } else { 0.55 } { 5 } else { 0 };
        }
        if y >= 12.0 {
            return if ax <= 1.3 - (y - 12.0) * 0.2 { 5 } else { 0 };
        }
        return if ax <= 0.6 { 5 } else { 0 };
    }
    0
}

fn sky_at(x: f32, y: f32) -> [f32; 3] {
    let v = clamp01(y / SHORE);
    let west = (-(x - 80.0).abs() / 120.0).exp();
    let mut a = smooth(0.0, 0.5, v);
    let mut r = mix(0.07, 0.22, a);
    let mut g = mix(0.07, 0.14, a);
    let mut b = mix(0.25, 0.38, a);
    a = smooth(0.42, 0.86, v);
    r = mix(r, 0.52, a);
    g = mix(g, 0.32, a);
    b = mix(b, 0.58, a);
    a = smooth(0.78, 0.98, v) * (0.55 + 0.45 * west);
    r = mix(r, 1.0, a);
    g = mix(g, 0.62, a);
    b = mix(b, 0.48, a);
    let band = (-(y - 74.0).abs() / 4.0).exp() * west * 0.18;
    r += band;
    g += band * 0.66;
    b += band * 0.45;
    let veil = 0.86 + 0.28 * fbm_p(x * 0.035, y * 0.09, 3, 0.0);
    r *= veil;
    g *= veil;
    b *= veil;
    let dx = x - MOON_X;
    let dy = y - MOON_Y;
    let d = (dx * dx + dy * dy).sqrt();
    let halo = (-d / 5.0).exp() * 0.24 + (-d / 16.0).exp() * 0.07;
    [r + halo * 0.75, g + halo * 0.72, b + halo]
}

#[inline]
fn hill_a(x: f32) -> f32 {
    77.5 - (3.0 + 13.0 * smooth(70.0, 175.0, x)) * (0.3 + 1.1 * fbm_p(x * 0.022 + 3.0, 1.0, 4, 0.0))
}

#[inline]
fn hill_b(x: f32) -> f32 {
    77.0 - 2.5 * fbm_p(x * 0.04 + 9.0, 2.0, 4, 0.0)
}

#[inline]
fn town_at(x: f32) -> f32 {
    let i = ((x + 3.0) / 11.0).floor();
    let f = (x + 3.0) / 11.0 - i;
    let h = 2.0 + hash(i as i32, 5) * 2.5;
    let e = (f - 0.5).abs() * 2.0;
    if e > 0.86 { SHORE } else { SHORE - 1.0 - h + (e - 0.35).max(0.0) * 6.0 }
}

#[inline]
fn bank_x(y: f32) -> f32 {
    38.0 + (y - SHORE) * 2.3 + 4.0 * fbm_p(y * 0.2, 4.0, 2, 0.0)
}

fn lantern_shape(dx: f32, y: f32) -> u8 {
    let ax = dx.abs();
    if y >= 93.5 && y < LB {
        return if ax <= 4.2 - if y < 94.5 { 0.8 } else { 0.0 } { 1 } else { 0 };
    }
    if y >= 87.0 && y < 93.5 {
        return if ax <= 1.4 { 1 } else { 0 };
    }
    if y >= 85.5 && y < 87.0 {
        return if ax <= 3.6 - if y < 86.2 { 0.6 } else { 0.0 } { 1 } else { 0 };
    }
    if y >= 80.0 && y < 85.5 {
        if ax <= 1.7 && y >= 80.8 && y < 84.8 {
            return 2;
        }
        return if ax <= 2.9 { 1 } else { 0 };
    }
    if y >= 76.5 && y < 80.0 {
        let u = (80.0 - y) / 3.5;
        let hw = 5.6 - 4.1 * u.powf(0.8) + if y > 79.2 { 0.6 } else { 0.0 };
        return if ax <= hw { 3 } else { 0 };
    }
    if y >= 73.5 && y < 76.5 {
        return if ax <= 1.3 - (y - 75.0).abs() * 0.25 || ax <= 0.5 { 3 } else { 0 };
    }
    0
}

impl KyotoDusk {
    pub fn new() -> Self {
        let lut = PaletteLut::new(&PALETTE);
        let mut mat = vec![0u8; N];
        let mut r_base = vec![0.0f32; N];
        let mut g_base = vec![0.0f32; N];
        let mut b_base = vec![0.0f32; N];
        let mut floor_a = vec![0.12f32; N];
        let mut warmth = vec![0.0f32; N];

        let mut branches: Vec<[f32; 6]> = vec![
            [16.0, 101.0, 20.0, 86.0, 5.2, 4.4], [20.0, 86.0, 27.0, 70.0, 4.4, 3.6], [27.0, 70.0, 31.0, 58.0, 3.6, 3.0],
            [31.0, 58.0, 50.0, 46.0, 3.0, 2.1], [50.0, 46.0, 74.0, 37.0, 2.1, 1.4], [74.0, 37.0, 98.0, 31.0, 1.4, 0.9], [98.0, 31.0, 116.0, 30.0, 0.9, 0.5],
            [31.0, 58.0, 24.0, 40.0, 2.6, 1.8], [24.0, 40.0, 12.0, 26.0, 1.8, 1.1], [12.0, 26.0, 0.0, 18.0, 1.1, 0.7],
            [29.0, 50.0, 42.0, 30.0, 2.0, 1.3], [42.0, 30.0, 52.0, 19.0, 1.3, 0.8], [52.0, 19.0, 70.0, 13.0, 0.8, 0.5],
            [50.0, 46.0, 60.0, 52.0, 1.2, 0.7], [74.0, 37.0, 86.0, 44.0, 1.0, 0.5], [42.0, 30.0, 66.0, 24.0, 1.0, 0.6], [66.0, 24.0, 90.0, 21.0, 0.6, 0.4],
            [24.0, 40.0, 34.0, 25.0, 1.0, 0.6], [12.0, 26.0, 6.0, 16.0, 0.7, 0.4], [98.0, 31.0, 104.0, 40.0, 0.6, 0.35],
            [40.0, 51.0, 44.0, 58.0, 1.1, 0.4], [58.0, 43.0, 62.0, 55.0, 0.9, 0.35], [70.0, 38.0, 76.0, 47.0, 0.7, 0.3],
        ];
        let limbs = branches.len();
        for b in 3..limbs {
            let [ax, ay, bx, by, w0, w1] = branches[b];
            let ang = (by - ay).atan2(bx - ax);
            for j in 0..3 {
                let k = 0.25 + 0.65 * hash(b as i32 * 7 + j, 31);
                let sx = mix(ax, bx, k);
                let sy = mix(ay, by, k);
                let turn = (if (j & 1) != 0 { 1.0 } else { -1.0 }) * (0.5 + 0.6 * hash(b as i32, j + 40));
                let len = 4.0 + 7.0 * hash(b as i32 + j, 41);
                let a2 = ang + turn - 0.25;
                branches.push([sx, sy, sx + a2.cos() * len, sy + a2.sin() * len, mix(w0, w1, k) * 0.55, 0.3]);
            }
        }
        let mut clusters: Vec<[f32; 3]> = Vec::new();
        for b in 3..branches.len() {
            let [ax, ay, bx, by, w0, _] = branches[b];
            let len = (bx - ax).hypot(by - ay);
            let n = 1 + (len / 1.7).round() as usize;
            for i in 0..=n {
                let k = i as f32 / n as f32;
                if k < 0.3 && w0 > 2.0 {
                    continue;
                }
                let h1 = hash(b as i32 * 13 + i as i32, 7);
                let h2 = hash(b as i32 * 5 + i as i32, 11);
                let h3 = hash(b as i32 * 3 + i as i32, 17);
                let cx = mix(ax, bx, k) + (h1 - 0.5) * 6.0;
                let cy = mix(ay, by, k) + (h2 - 0.5) * 4.5 - 1.0;
                let spray = (b >= limbs - 3 && b < limbs) || b >= limbs + 3 * (limbs - 6);
                let dome = 9.0 + 10.0 * clamp01((cx - 52.0).abs() / 70.0).powf(1.6);
                if cx > 122.0 || cy < dome || cy > if spray { 55.0 } else { 47.0 } {
                    continue;
                }
                clusters.push([cx, cy, 1.4 + 1.6 * h3 + 0.8 * k]);
            }
        }

        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..W {
                let k = r * W + x;
                let xc = (x as f32 + 0.5) * INV_S;
                let mut m = SKY;
                let mut cr = 0.0f32;
                let mut cg = 0.0f32;
                let mut cb = 0.0f32;
                let mut fl = 0.12f32;
                let mut warm = 0.0f32;

                if y < SHORE {
                    let s = sky_at(xc, y);
                    cr = s[0];
                    cg = s[1];
                    cb = s[2];
                    fl = 0.04;
                    let ha = hill_a(xc);
                    if y >= ha {
                        m = HILL;
                        let sa = sky_at(xc, ha);
                        let d = smooth(ha, ha + 8.0, y);
                        let tex = fbm_p(xc * 0.3, y * 0.45, 3, 0.0);
                        let a = 0.6 + 0.2 * d + 0.25 * (tex - 0.5);
                        cr = mix(sa[0], 0.14, a);
                        cg = mix(sa[1], 0.08, a);
                        cb = mix(sa[2], 0.24, a);
                        let lip = smooth(ha + 1.4, ha, y) * 0.3;
                        cr = mix(cr, sa[0] * 1.1, lip);
                        cg = mix(cg, sa[1] * 1.05, lip);
                        cb = mix(cb, sa[2], lip);
                    }
                    let hb = hill_b(xc);
                    if y >= hb {
                        m = HILL;
                        let tex = fbm_p(xc * 0.3, y * 0.3, 3, 0.0);
                        cr = 0.1 + 0.05 * tex;
                        cg = 0.07 + 0.03 * tex;
                        cb = 0.17 + 0.05 * tex;
                        let mist = smooth(hb + 1.0, SHORE, y) * 0.5;
                        cr = mix(cr, 0.7, mist);
                        cg = mix(cg, 0.44, mist);
                        cb = mix(cb, 0.58, mist);
                    }
                    let tw = town_at(xc);
                    if y >= tw && xc > 70.0 {
                        m = TOWN;
                        cr = 0.08;
                        cg = 0.06;
                        cb = 0.14;
                        let tf = (((xc + 3.0) / 11.0).rem_euclid(1.0) - 0.5).abs() * 2.0;
                        if y < tw + 0.9 && tf < 0.45 {
                            cr = 0.5;
                            cg = 0.31;
                            cb = 0.44;
                            fl = 0.06;
                        }
                        let wi = (xc / 4.0).floor() as i32;
                        if y > SHORE - 1.6 && y < SHORE - 0.5 && xc.rem_euclid(4.0) < 1.2 && hash(wi, 7) > 0.74 {
                            cr = 1.0;
                            cg = 0.66;
                            cb = 0.32;
                            fl = 0.3;
                        }
                    }
                    let p = pagoda_at(xc - PX, y);
                    if p != 0 {
                        m = PAGODA;
                        let dx = xc - PX;
                        let rim = (-(dx + 4.0).abs() / 30.0).exp();
                        match p {
                            1 => { cr = 0.07; cg = 0.05; cb = 0.12; }
                            2 => { cr = 0.2 + 0.08 * rim; cg = 0.13 + 0.03 * rim; cb = 0.27 + 0.04 * rim; }
                            3 => { cr = 0.05; cg = 0.04; cb = 0.1; }
                            4 => { cr = 0.9 * rim + 0.25; cg = 0.5 * rim + 0.15; cb = 0.5 * rim + 0.3; }
                            5 => { cr = 0.3 + 0.2 * if dx < 0.0 { 1.0 } else { 0.0 }; cg = 0.22; cb = 0.32; }
                            _ => { cr = 0.7; cg = 0.42; cb = 0.24; fl = 0.2; }
                        }
                    }
                } else if xc < bank_x(y) {
                    m = BANK;
                    let tex = fbm_p(xc * 0.3, y * 0.5, 3, 0.0);
                    cr = 0.08 + 0.05 * tex;
                    cg = 0.08 + 0.05 * tex;
                    cb = 0.1 + 0.05 * tex;
                    if hash(x as i32 * 7, r as i32 * 3) > 0.975 - 0.015 * smooth(SHORE + 4.0, 100.0, y) {
                        cr = 0.42;
                        cg = 0.22;
                        cb = 0.3;
                        fl = 0.06;
                    }
                    if xc > bank_x(y) - 2.6 {
                        let s = 0.85 + 0.3 * hash(x as i32 * 3, r as i32 * 5);
                        cr = 0.45 * s;
                        cg = 0.38 * s;
                        cb = 0.46 * s;
                        fl = 0.1;
                    }
                    warm = 1.0;
                } else {
                    m = POND;
                }

                mat[k] = m;
                r_base[k] = cr;
                g_base[k] = cg;
                b_base[k] = cb;
                floor_a[k] = fl;
                warmth[k] = warm;
            }
        }

        let rr = r_base.clone();
        let rg = g_base.clone();
        let rb = b_base.clone();

        let at = |xc: f32, y: f32| lantern_shape((xc - LX) / LS, LB - (LB - y) / LS);
        for r in (45.0 * SCALE) as usize..H {
            let y = (r as f32 + 0.5) * INV_S;
            for x in ((LX - 14.0) * SCALE).floor() as i32..=((LX + 14.0) * SCALE).ceil() as i32 {
                let xc = (x as f32 + 0.5) * INV_S;
                let l = at(xc, y);
                if l == 0 {
                    continue;
                }
                let k = r * W + x as usize;
                let py = LB - (LB - y) / LS;
                let pdx = (xc - LX) / LS;
                if l == 2 {
                    mat[k] = FLAME;
                    let c = (-(pdx * pdx * 0.5 + (py - 82.8).powi(2) * 0.35)).exp();
                    r_base[k] = 0.85 + 0.15 * c;
                    g_base[k] = 0.5 + 0.38 * c;
                    b_base[k] = 0.2 + 0.4 * c * c;
                    floor_a[k] = 0.35;
                } else {
                    mat[k] = STONE;
                    let g = 0.8 + 0.4 * hash(x * 5, r as i32 * 3);
                    let edge = if at(xc, y - 1.0) == 0 { 1.0 } else { 0.0 };
                    r_base[k] = (0.05 + 0.22 * edge) * g;
                    g_base[k] = (0.04 + 0.14 * edge) * g;
                    b_base[k] = (0.08 + 0.2 * edge) * g;
                    let under = (l == 3 && py > 78.6) || (py >= 85.5 && py < 86.4);
                    if under {
                        let f = (-(py - 82.8).abs() / 3.0).exp() * 0.75;
                        r_base[k] += f;
                        g_base[k] += f * 0.5;
                        b_base[k] += f * 0.18;
                    }
                    floor_a[k] = 0.02;
                }
                warmth[k] = if l == 2 { 0.0 } else { 0.75 };
            }
        }

        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..(130.0 * SCALE) as usize {
                let k = r * W + x;
                let xc = (x as f32 + 0.5) * INV_S;
                let mut d = 0.0f32;
                let mut best = 0.0f32;
                let mut up = 0.0f32;
                for &[cx, cy, rad] in &clusters {
                    let dx = xc - cx;
                    let dy = (y - cy) * 1.15;
                    let q = (dx * dx + dy * dy) / (rad * rad);
                    if q < 3.0 {
                        let c = (-q * 1.4).exp();
                        d += c;
                        if c > best {
                            best = c;
                            up = (dy + dx * 0.4) / rad;
                        }
                    }
                }
                let n = fbm_p(xc * 0.11, y * 0.15, 3, 0.0);
                let n2 = noise_p(xc * 0.5, y * 0.6, 0);
                let bloom = (1.0 - (-d * 1.5).exp()) * (0.15 + 1.35 * n) * (0.75 + 0.5 * n2);
                let mut on_branch = false;
                let mut bw = 0.0f32;
                for &[ax, ay, bx, by, w0, w1] in &branches {
                    let (dist, kk) = seg(xc, y, ax, ay, bx, by);
                    let w = mix(w0, w1, kk) * 0.5 + 0.15;
                    if dist < w {
                        on_branch = true;
                        let sgn = if xc < ax + (bx - ax) * kk { -1.0 } else { 1.0 };
                        bw = bw.max((dist / w) * sgn);
                    }
                }
                if on_branch && bloom < 0.85 {
                    mat[k] = TREE;
                    let lit = smooth(0.35, 1.0, bw);
                    r_base[k] = 0.05 + 0.03 * lit;
                    g_base[k] = 0.035 + 0.01 * lit;
                    b_base[k] = 0.07;
                    floor_a[k] = 0.0;
                    warmth[k] = 0.8;
                } else if bloom > 0.5 {
                    mat[k] = BLOOM;
                    let inner = hash(x as i32 * 3, r as i32 * 7);
                    let mut b = clamp01(0.62 - 0.6 * up + 0.26 * (inner - 0.5) - 0.3 * smooth(0.75, 0.5, bloom));
                    b = mix(b, 0.12, smooth(0.3, 1.1, up));
                    b *= 1.0 - 0.3 * smooth(28.0, 48.0, y);
                    r_base[k] = 0.34 + 0.64 * b;
                    g_base[k] = 0.08 + 0.62 * b * b;
                    b_base[k] = 0.2 + 0.5 * b;
                    floor_a[k] = 0.1;
                    warmth[k] = 1.0;
                }
            }
        }

        let mut glow = vec![0.0f32; N];
        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..W {
                let k = r * W + x;
                let xc = (x as f32 + 0.5) * INV_S;
                let dx = xc - LAMP_X;
                let dy = (y - LAMP_Y) * 1.1;
                let d = (dx * dx + dy * dy).sqrt();
                glow[k] = (-d / 4.0).exp() * 0.6 + (-d / 11.0).exp() * 0.32 + (-d / 32.0).exp() * 0.1;
                let m = mat[k];
                if m == BLOOM || m == TREE {
                    glow[k] += (-d / 11.0).exp() * 1.6;
                }
                if m == BANK {
                    let px = (xc - LX) / 20.0;
                    let py = (y - LB + 3.0) / 8.0;
                    glow[k] += (-(px * px + py * py)).exp() * 0.6;
                }
            }
        }

        let mut stars = Vec::new();
        for i in 0..400 {
            let x = (hash(i, 91) * W as f32).floor() as usize;
            let r = (hash(i, 92) * 40.0 * SCALE).floor() as usize;
            let k = r * W + x;
            if mat[k] == SKY && hash(i, 93) > 0.72 {
                stars.push((k, hash(i, 94) * 6.28, 0.6 + hash(i, 95) * 1.6));
            }
        }

        let cdens = |x: f32, y: f32| {
            fbm_p(x * 0.014, y * 0.13, 4, CW as f32 * INV_S * 0.014)
                - 0.3 * (1.0 - smooth(C0, C0 + 10.0, y) * smooth(C1, C1 - 8.0, y))
        };
        let mut ccov = vec![0.0f32; CW * (C1_R - C0_R)];
        let mut clit = vec![0.0f32; CW * (C1_R - C0_R)];
        for r in C0_R..C1_R {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..CW {
                let xf = (x as f32 + 0.5) * INV_S;
                let d = cdens(xf, y);
                ccov[(r - C0_R) * CW + x] = smooth(0.56, 0.7, d);
                clit[(r - C0_R) * CW + x] = clamp01(0.5 + (d - cdens(xf - 1.0, y + 2.2)) * 7.0);
            }
        }

        let mut petals = Vec::with_capacity(50);
        for i in 0..50 {
            petals.push(Petal {
                x: hash(i, 101).powf(2.2) * 140.0,
                y: hash(i, 102) * 120.0,
                vx: 3.0 + hash(i, 103) * 4.0,
                vy: 1.6 + hash(i, 104) * 2.2,
                sw: 1.0 + hash(i, 105) * 2.0,
                sf: 0.6 + hash(i, 106) * 1.2,
                ph: hash(i, 107) * 6.28,
                tum: 2.0 + hash(i, 108) * 4.0,
            });
        }
        let mut floaters = Vec::with_capacity(26);
        for i in 0..26 {
            floaters.push((hash(i, 111) * 200.0, SHORE + 3.0 + hash(i, 112) * 20.0, 0.3 + hash(i, 113) * 0.5));
        }

        let mut dith = vec![0.0f32; N];
        for k in 0..N {
            dith[k] = BAYER[((k / W) & 3) * 4 + ((k % W) & 3)] * 0.4 + (hash(k as i32, 77) - 0.5) * 0.5;
        }
        let mut tone = [0.0f32; 1025];
        for i in 0..=1024 {
            let v = i as f32 / 256.0;
            tone[i] = if v < 0.75 { v } else { 0.75 + 0.25 * (1.0 - (-(v - 0.75) * 4.0).exp()) };
        }

        let mut west_x = [0.0f32; W];
        for x in 0..W {
            let xc = (x as f32 + 0.5) * INV_S;
            west_x[x] = 0.6 + 0.4 * (-(xc - 80.0).abs() / 90.0).exp();
        }

        let mut bg_cells = vec![0u8; N * 4];
        let mut dyn_pixels = Vec::with_capacity(N / 2);
        for r in 0..H {
            for x in 0..W {
                let k = r * W + x;
                let m = mat[k];
                let is_dyn = m == POND
                    || m == FLAME
                    || (m == SKY && r >= C0_R && r < C1_R)
                    || warmth[k] > 0.0
                    || ((m == SKY || m == POND) && glow[k] > 0.0);
                if is_dyn {
                    dyn_pixels.push(k as u32);
                } else {
                    let cr = tone[((r_base[k] * 256.0) as usize).min(1024)];
                    let cg = tone[((g_base[k] * 256.0) as usize).min(1024)];
                    let cb = tone[((b_base[k] * 256.0) as usize).min(1024)];
                    let fl = floor_a[k];
                    let peak = cr.max(cg).max(cb).max(1e-4);
                    let level = clamp01(fl + (1.0 - fl) * fast_pow110(peak) * 1.02);
                    write_halftone_cell_peak(&mut bg_cells, k, cr, cg, cb, peak, level, dith[k], &lut);
                }
            }
        }

        Self {
            lut,
            mat,
            r_base,
            g_base,
            b_base,
            rr,
            rg,
            rb,
            floor_a,
            warmth,
            glow,
            stars,
            ccov,
            clit,
            petals,
            floaters,
            dith,
            tone,
            bg_cells,
            dyn_pixels,
            west_x,
        }
    }

    pub fn render(&mut self, t: f32, cells: &mut [u8]) {
        let flick = 0.82
            + 0.1 * fast_sin(t * 7.3) * fast_sin(t * 3.1 + 1.0)
            + 0.12 * (noise(t * 4.0, 3.3) - 0.5) * 2.0;
        let cdrift = (t * 0.8 * SCALE).rem_euclid(CW as f32);
        let cdrift_i = cdrift.floor() as usize;
        let cdrift_f = cdrift - cdrift_i as f32;

        cells.copy_from_slice(&self.bg_cells);

        let t02 = t * 0.2;
        let t08 = t * 0.8;
        let t20 = t * 2.0;
        let t06 = t * 0.6;

        for &ku in &self.dyn_pixels {
            let k = ku as usize;
            let r = k / W;
            let x = k - r * W;
            let y = (r as f32 + 0.5) * INV_S;
            let xc = (x as f32 + 0.5) * INV_S;
            let m = self.mat[k];
            let mut fl = self.floor_a[k];
            let mut fade = 1.0f32;

            let (mut cr, mut cg, mut cb) = if m == POND {
                let depth = (y - SHORE) / (100.0 - SHORE);
                let wob = fast_sin(y * 1.7 - t20 + fast_sin(xc * 0.13 + t06) * 1.4) * (0.05 + 0.8 * depth);
                let sx = ((xc + wob) * SCALE - 0.5).round().clamp(0.0, (W - 1) as f32) as usize;
                let w = noise(xc * 0.14 + t02, y * 1.1 - t08);
                let sr_idx = ((SHORE - (y - SHORE) * 1.35 + (w - 0.5) * 3.0 * depth) * SCALE - 0.5)
                    .round()
                    .clamp(0.0, (SHORE_R - 1) as f32) as usize;
                let j = sr_idx * W + sx;
                let lit = mix(0.95, 0.6, smooth(SHORE + 1.0, SHORE + 6.0, y)) * (0.8 + 0.4 * w);
                let mut r0 = self.rr[j] * lit * 0.9;
                let mut g0 = self.rg[j] * lit * 0.92;
                let mut b0 = self.rb[j] * lit + 0.03;
                let glint = smooth(0.74, 0.95, w) * 0.06;
                r0 += glint;
                g0 += glint * 0.8;
                b0 += glint;
                let sl = fast_exp(-(xc - LX - 9.0 - (y - SHORE) * 0.25).abs() / (3.5 + depth * 3.0))
                    * smooth(0.45, 0.8, w)
                    * flick;
                r0 += sl;
                g0 += sl * 0.62;
                b0 += sl * 0.25;
                fade = smooth(102.0, 91.0, y);
                (r0, g0, b0)
            } else {
                let mut r0 = self.r_base[k];
                let mut g0 = self.g_base[k];
                let mut b0 = self.b_base[k];
                if m == SKY && r >= C0_R && r < C1_R {
                    let ix = x + cdrift_i;
                    let row_c = (r - C0_R) * CW;
                    let i0 = row_c + (ix % CW);
                    let i1 = row_c + ((ix + 1) % CW);
                    let c = self.ccov[i0] + (self.ccov[i1] - self.ccov[i0]) * cdrift_f;
                    if c > 0.01 {
                        let l = self.clit[i0] + (self.clit[i1] - self.clit[i0]) * cdrift_f;
                        let sun = l * (0.45 + 0.55 * smooth(C0, C1, y)) * self.west_x[x];
                        let a = c * 0.85;
                        r0 = mix(r0, mix(0.2, 1.0, sun), a);
                        g0 = mix(g0, mix(0.12, 0.58, sun), a);
                        b0 = mix(b0, mix(0.27, 0.5, sun), a);
                    }
                }
                (r0, g0, b0)
            };

            let wm = self.warmth[k];
            if wm > 0.0 {
                let g = self.glow[k] * flick * wm;
                cr += g;
                cg += g * 0.58;
                cb += g * 0.22;
            } else if m == SKY || m == POND {
                let g = self.glow[k] * flick * 0.6;
                cr += g;
                cg += g * 0.6;
                cb += g * 0.3;
            }
            if m == FLAME {
                let f = 0.85 + 0.25 * flick;
                cr = f;
                cg = 0.72 * f;
                cb = 0.38 * f;
            }

            cr = self.tone[((cr * 256.0) as usize).min(1024)];
            cg = self.tone[((cg * 256.0) as usize).min(1024)];
            cb = self.tone[((cb * 256.0) as usize).min(1024)];
            let peak = cr.max(cg).max(cb).max(1e-4);
            let level = clamp01(fl + (1.0 - fl) * fast_pow110(peak) * 1.02) * fade;
            write_halftone_cell_peak(cells, k, cr, cg, cb, peak, level, self.dith[k], &self.lut);
        }

        for p in &self.petals {
            let xx = (p.x + p.vx * t + p.sw * fast_sin(t * p.sf + p.ph)).rem_euclid(240.0) - 20.0;
            let yy = (p.y + p.vy * t + 0.6 * fast_sin(t * p.sf * 1.7 + p.ph)).rem_euclid(120.0) - 10.0;
            let x = (xx * SCALE).round() as i32;
            let r = (yy * SCALE).round() as i32;
            if x < 0 || x >= W as i32 || r < 0 || r >= H as i32 {
                continue;
            }
            let ru = r as usize;
            let xu = x as usize;
            let k = ru * W + xu;
            let m = self.mat[k];
            if m == FLAME {
                continue;
            }
            let face = (0.55 + 0.45 * fast_sin(t * p.tum + p.ph).abs()) * if m == POND || m == BANK { 0.6 } else { 1.0 };
            let lg = self.glow[k] * flick * 1.6;
            let cr = self.tone[(((1.0 * face + lg * 0.6) * 256.0) as usize).min(1024)];
            let cg = self.tone[(((0.76 * face + lg * 0.35) * 256.0) as usize).min(1024)];
            let cb = self.tone[(((0.84 * face + lg * 0.1) * 256.0) as usize).min(1024)];
            let fade = if m == POND { smooth(102.0, 91.0, (ru as f32 + 0.5) * INV_S) } else { 1.0 };
            let peak = cr.max(cg).max(cb).max(1e-4);
            let level = clamp01(0.3 + 0.7 * fast_pow110(peak) * 1.02) * fade;
            write_halftone_cell_peak(cells, k, cr, cg, cb, peak, level, self.dith[k], &self.lut);
        }

        let moon_col = PALETTE[self.lut.nearest(1.0, 0.96, 0.86) as usize];
        for r in ((MOON_Y - 6.0) * SCALE).floor() as i32..=((MOON_Y + 6.0) * SCALE).ceil() as i32 {
            for x in ((MOON_X - 6.0) * SCALE).floor() as i32..=((MOON_X + 6.0) * SCALE).ceil() as i32 {
                if x < 0 || x >= W as i32 || r < 0 || r >= H as i32 {
                    continue;
                }
                let dx = (x as f32 + 0.5) * INV_S - MOON_X;
                let dy = (r as f32 + 0.5) * INV_S - MOON_Y;
                let inside = dx * dx + dy * dy < 5.2 * 5.2;
                let ex = dx - 2.2;
                let ey = dy + 1.6;
                if inside && ex * ex + ey * ey > 4.9 * 4.9 {
                    let off = ((r as usize) * W + (x as usize)) * 4;
                    cells[off] = 2; // '●'
                    cells[off + 1] = moon_col[0];
                    cells[off + 2] = moon_col[1];
                    cells[off + 3] = moon_col[2];
                }
            }
        }

        let star_col = PALETTE[self.lut.nearest(0.9, 0.88, 1.0) as usize];
        for &(k, ph, sp) in &self.stars {
            let s = (t * sp + ph).sin();
            if s > -0.3 {
                let off = k * 4;
                cells[off] = if s > 0.7 { 1 } else { 0 }; // '•' or '·'
                cells[off + 1] = star_col[0];
                cells[off + 2] = star_col[1];
                cells[off + 3] = star_col[2];
            }
        }

        let fl_col = PALETTE[self.lut.nearest(0.95, 0.72, 0.8) as usize];
        for &(fx, fy, sp) in &self.floaters {
            let x = (((fx + t * sp).rem_euclid(200.0)) * SCALE).round() as usize % W;
            let r = ((fy + 0.3 * (t * 0.8 + fx).sin()) * SCALE).round() as usize;
            if r >= H {
                continue;
            }
            let k = r * W + x;
            if self.mat[k] != POND {
                continue;
            }
            let off = k * 4;
            cells[off] = 1; // '•'
            cells[off + 1] = fl_col[0];
            cells[off + 2] = fl_col[1];
            cells[off + 3] = fl_col[2];
        }
    }
}
