use super::common::{
    clamp01, fast_exp_neg, fast_pow085, fast_sin, fbm, hash, mix, noise, noise2, smooth,
    PaletteLut, H, INV_S, N, SCALE, W,
};

const PALETTE: [[u8; 3]; 29] = [
    [0x11, 0x4a, 0x66], [0x16, 0x5c, 0x78], [0x1d, 0x70, 0x8a], [0x27, 0x86, 0x9b],
    [0x3a, 0x9f, 0xae], [0x58, 0xb9, 0xc0], [0x80, 0xd2, 0xd2], [0xb0, 0xe8, 0xe2],
    [0xe2, 0xfb, 0xf5],
    [0x5e, 0x6b, 0x62], [0x87, 0x92, 0x7f], [0xaa, 0xb3, 0x9a], [0xcf, 0xd2, 0xb4],
    [0x38, 0x46, 0x1a], [0x5a, 0x64, 0x20], [0x85, 0x7f, 0x2a], [0xb0, 0xa0, 0x3c],
    [0xd6, 0xc2, 0x5a], [0xef, 0xe0, 0x8e],
    [0x8e, 0x33, 0x55], [0xc4, 0x50, 0x6a], [0xe0, 0x78, 0x6e], [0xf0, 0xa0, 0x70],
    [0x6a, 0x3a, 0x78], [0x9a, 0x5a, 0xa8], [0xc8, 0x8a, 0xd0],
    [0x6f, 0x8a, 0x98], [0x9f, 0xb8, 0xc6], [0xcf, 0xe3, 0xea],
];

const SURF: f32 = 15.0;
const HZ: usize = 61;
const SUNX: f32 = 136.0;
const CT: usize = 64;
const CC: usize = 6;
const RAYS: usize = 320;
const RAY0: usize = 160;

const NONE: u8 = 0;
const SAND: u8 = 1;
const REEF: u8 = 2;
const FAR: u8 = 3;
const FAN: u8 = 4;

struct Prng(u32);
impl Prng {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x6d2b79f5);
        let mut t = (self.0 ^ (self.0 >> 15)).wrapping_mul(1 | self.0);
        t = (t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t))) ^ t;
        ((t ^ (t >> 14)) as f32) / 4294967296.0
    }
}

#[inline(always)]
fn dome(u: f32) -> f32 {
    1.0 - (1.0 - u * u).max(0.0).sqrt()
}

#[inline(always)]
fn left_top(x: f32) -> f32 {
    47.0 + 56.0 * dome((x / 86.0).min(1.0)) - 8.0 * fbm(x * 0.06, 3.1, 4) + 3.0 * ((10.0 - x) / 10.0).max(0.0)
}

#[inline(always)]
fn right_top(x: f32) -> f32 {
    let q = (x - 191.0) / 6.0;
    69.0 + 34.0 * dome(((196.0 - x) / 48.0).min(1.0)) - 5.0 * fbm(x * 0.08, 8.3, 3) - 3.0 * (-q * q).exp()
}

#[inline(always)]
fn far_top(x: f32) -> f32 {
    let q = (x - 120.0) / 18.0;
    (HZ - 1) as f32 - 6.0 * fbm(x * 0.035 + 2.0, 1.7, 3) - 3.0 * (-q * q).exp()
}

struct Fish {
    a: f32,
    b: f32,
    ph: f32,
    sp: f32,
}

struct Kelp {
    bx: f32,
    base: usize,
    len: usize,
    sz: f32,
    ph: f32,
    haze: f32,
}

struct Bubble {
    x0: f32,
    y0: f32,
    ph: f32,
    sp: f32,
    w: f32,
}

struct Snow {
    x: f32,
    y: f32,
    sp: f32,
    ph: f32,
    b: f32,
}

pub struct DeepReef {
    lut: PaletteLut,
    caus: Vec<f32>,
    wr: Vec<f32>,
    wg: Vec<f32>,
    wb: Vec<f32>,
    ray_at: Vec<u16>,
    mat: Vec<u8>,
    fog: Vec<f32>,
    cu: Vec<f32>,
    cv: Vec<f32>,
    cw: Vec<f32>,
    br: Vec<f32>,
    bg: Vec<f32>,
    bb: Vec<f32>,
    fish: Vec<Fish>,
    kelp: [Kelp; 2],
    bubbles: Vec<Bubble>,
    snow: Vec<Snow>,
    cr: Vec<f32>,
    cg: Vec<f32>,
    cb: Vec<f32>,
    floor: Vec<f32>,
    rays: Vec<f32>,
    depth_fade: [f32; H],
    surf_lit: [f32; H],
    surf_inv_dist: [f32; H],
    surf_q: [f32; H],
    surf_dy36: [f32; H],
    surf_dy70: [f32; H],
    caus_base_u1: Vec<f32>,
    caus_base_u2: Vec<f32>,
}

impl DeepReef {
    pub fn new() -> Self {
        let cs = CT as f32 / CC as f32;
        let mut caus = vec![0.0f32; CT * CT];
        {
            let mut rnd = Prng(7);
            let mut pts = Vec::with_capacity(CC * CC);
            for j in 0..CC {
                for i in 0..CC {
                    pts.push(((i as f32 + 0.15 + 0.7 * rnd.next()) * cs, (j as f32 + 0.15 + 0.7 * rnd.next()) * cs));
                }
            }
            for y in 0..CT {
                for x in 0..CT {
                    let mut f1 = 1e9f32;
                    let mut f2 = 1e9f32;
                    for &(px, py) in &pts {
                        for oy in [-1, 0, 1] {
                            for ox in [-1, 0, 1] {
                                let dx = x as f32 + 0.5 - px - (ox * CT as i32) as f32;
                                let dy = y as f32 + 0.5 - py - (oy * CT as i32) as f32;
                                let d = (dx * dx + dy * dy).sqrt();
                                if d < f1 {
                                    f2 = f1;
                                    f1 = d;
                                } else if d < f2 {
                                    f2 = d;
                                }
                            }
                        }
                    }
                    caus[y * CT + x] = (1.0 - smooth(0.0, 0.42 * cs, f2 - f1)).powf(2.2);
                }
            }
        }

        let mut wr = vec![0.0f32; N];
        let mut wg = vec![0.0f32; N];
        let mut wb = vec![0.0f32; N];
        let mut ray_at = vec![0u16; N];
        let suny = -12.0f32;
        for r in 0..H {
            let ry = (r as f32 + 0.5) * INV_S;
            let v = ry / 100.0;
            for x in 0..W {
                let k = r * W + x;
                let rx = (x as f32 + 0.5) * INV_S;
                let up = (1.0 - v).powf(2.2);
                let sun = (-((rx - SUNX) / 52.0).powi(2) - ((ry - 4.0) / 34.0).powi(2)).exp();
                let haze = (-((ry - 54.0) / 15.0).powi(2)).exp() * (1.0 - 0.6 * smooth(30.0, 100.0, (rx - 112.0).abs()));
                let edge = 1.0 - 0.4 * smooth(50.0, 104.0, (rx - 112.0).abs()) * smooth(8.0, 70.0, ry) - 0.3 * smooth(66.0, 100.0, ry);
                let veil = 0.78 + 0.44 * fbm(rx * 0.022 + 5.0, ry * 0.04, 4);
                wr[k] = (0.012 + 0.09 * up + 0.05 * sun + 0.04 * haze) * edge * veil;
                wg[k] = (0.1 + 0.32 * up + 0.14 * sun + 0.15 * haze) * edge * veil;
                wb[k] = (0.15 + 0.27 * up + 0.12 * sun + 0.17 * haze) * edge * veil;
                let a = (rx - SUNX).atan2(ry - suny);
                ray_at[k] = (((a + 1.6) * 100.0).round() as isize).clamp(0, (RAYS - 1) as isize) as u16;
            }
        }

        let mut mat = vec![NONE; N];
        let mut ar = vec![0.0f32; N];
        let mut ag = vec![0.0f32; N];
        let mut ab = vec![0.0f32; N];
        let mut fog = vec![0.0f32; N];
        let mut cu = vec![0.0f32; N];
        let mut cv = vec![0.0f32; N];
        let mut cw = vec![0.0f32; N];

        let raw_domes: [(f32, f32, f32, usize); 7] = [
            (16.0, 3.0, 7.0, 0), (41.0, 2.5, 6.5, 1), (53.0, 2.0, 4.5, 3),
            (65.0, 2.0, 5.0, 2), (158.0, 2.0, 4.0, 2), (186.0, 3.0, 5.0, 1), (196.0, 3.0, 4.5, 3),
        ];
        let domes: [(f32, f32, f32, usize); 7] = core::array::from_fn(|i| {
            let (x, d, r, kind) = raw_domes[i];
            (x, (if x < 100.0 { left_top(x) } else { right_top(x) }) + d, r, kind)
        });
        let coral: [[f32; 3]; 4] = [
            [0.86, 0.36, 0.44], [0.93, 0.55, 0.3], [0.6, 0.36, 0.72], [0.78, 0.7, 0.35],
        ];
        let rock = [0.016f32, 0.03, 0.042];
        let bommies: [(f32, f32, f32, f32, usize); 3] = [
            (114.0, 69.0, 9.0, 0.18, 0),
            (94.0, 63.6, 4.0, 0.5, 2),
            (139.0, 64.4, 4.0, 0.42, 1),
        ];
        let fan_c = [167.0f32, right_top(167.0) + 1.5];
        let fan_r = 27.0f32;

        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..W {
                let k = r * W + x;
                let xf = (x as f32 + 0.5) * INV_S;
                if y >= (HZ + 2) as f32 {
                    let d = y - HZ as f32;
                    let z = 300.0 / d;
                    let near = 0.4 + 0.6 * (d / 38.0);
                    let sx = (xf - 100.0) / near;
                    let sy = 30.0 * d.ln();
                    let aa = smooth(2.2, 1.4, 30.0 / d);
                    let ph = sy + 7.0 * fbm(sx * 0.07, sy * 0.06, 2) + sx * 0.05;
                    let crest = (0.5 + 0.5 * ph.sin()).powi(3) * smooth(0.3, 0.6, fbm(sx * 0.09 + 7.0, sy * 0.12, 2));
                    let rip = 0.74 + aa * (0.5 * crest - 0.12) + 0.12 * (fbm(sx * 0.08, sy * 0.15, 3) - 0.5);
                    mat[k] = SAND;
                    let lit = 0.6 + 0.15 * smooth(100.0, 130.0, xf) - 0.3 * smooth(84.0, 100.0, y);
                    ar[k] = 0.38 * rip * lit;
                    ag[k] = 0.37 * rip * lit;
                    ab[k] = 0.3 * rip * lit;
                    fog[k] = 1.0 - (-z / 40.0).exp();
                    cu[k] = sx * 0.9;
                    cv[k] = sy * 2.3;
                    cw[k] = 0.5 * smooth(14.0, 26.0, d);
                }
                if y >= far_top(xf) && y < (HZ + 6) as f32 {
                    mat[k] = FAR;
                    let s = (0.45 + 0.55 * fbm(xf * 0.15, y * 0.15, 2)) * (0.5 + 0.8 * (-(y - far_top(xf)) / 2.0).exp());
                    ar[k] = 0.06 * s;
                    ag[k] = 0.11 * s;
                    ab[k] = 0.14 * s;
                    fog[k] = 0.68;
                    cw[k] = 0.0;
                }
                {
                    let dx = xf - fan_c[0];
                    let dy = fan_c[1] - y;
                    let d = (dx * dx + dy * dy).sqrt();
                    let a = dx.atan2(dy);
                    let reach = fan_r * (0.68 + 0.36 * fbm(a * 2.6 + 5.0, 1.0, 3));
                    if dy > -1.0 && a.abs() < 1.2 && d < reach {
                        let aw = a + 0.08 * (fbm(d * 0.2, a * 2.0, 2) - 0.5) * 4.0;
                        let ray = (((aw * 7.5) / core::f32::consts::PI + 100.0).rem_euclid(1.0) - 0.5).abs();
                        let ring = ((d / 3.2 + 100.0).rem_euclid(1.0) - 0.5).abs();
                        let mesh = hash((x * 3) as i32, (r * 5) as i32) < 0.08;
                        let vein = ray > 0.42 || (ring > 0.45 && d > 5.0) || mesh || (d < 4.0 && dx.abs() < 1.2) || d > reach - 1.2;
                        mat[k] = FAN;
                        let o = smooth(2.0, reach, d);
                        let s = (0.35 + 0.75 * o) * if vein { 1.0 } else { 0.22 };
                        ar[k] = mix(0.32, 0.72, o) * s;
                        ag[k] = mix(0.12, 0.38, o) * s;
                        ab[k] = mix(0.38, 0.8, o) * s;
                        fog[k] = if vein { 0.2 } else { 0.4 };
                        cw[k] = 0.0;
                    }
                }
                for &(bx, crest, hw, f0, kind) in &bommies {
                    let u = (xf - bx) / hw;
                    let top = crest + u * u * u * u * hw * 0.5 - 1.6 * fbm(xf * 0.35, crest, 2);
                    if u.abs() < 1.1 && y >= top && y < crest + hw * 0.5 + 1.5 * fbm(xf * 0.3, crest + 5.0, 2) - 0.6 * u * u {
                        mat[k] = REEF;
                        let below = y - top;
                        let living = smooth(2.2, 0.6, below) * smooth(0.45, 0.6, fbm(xf * 0.25 + bx, y * 0.3, 2));
                        let lit = 0.3 + 0.6 * (-below / 1.5).exp();
                        let [cr0, cg0, cb0] = coral[kind];
                        ar[k] = mix(rock[0], cr0, living) * lit;
                        ag[k] = mix(rock[1], cg0, living) * lit;
                        ab[k] = mix(rock[2], cb0, living) * lit;
                        fog[k] = f0;
                        cu[k] = xf * 0.5;
                        cv[k] = y * 0.9;
                        cw[k] = 0.5 * (-below / 1.5).exp();
                    }
                }
                let tl = left_top(xf);
                let tr = right_top(xf);
                let top = if xf < 100.0 { tl } else { tr };
                if y >= top && (xf < 87.0 || xf > 147.0) {
                    mat[k] = REEF;
                    let below = y - top;
                    let n = fbm(xf * 0.18, y * 0.22, 4);
                    let lump = fbm(xf * 0.07, y * 0.1, 3);
                    let lump_up = fbm(xf * 0.07, (y - 1.5) * 0.1, 3);
                    let face = clamp01(0.5 + (lump_up - lump) * 14.0);
                    let lit = (0.25 + 0.5 * face + 0.6 * (-below / 5.0).exp() + 0.14 * (n - 0.5)) * (0.55 + 0.45 * smooth(100.0, 40.0, y));
                    let kind = ((fbm(xf * 0.06 + 11.0, y * 0.09, 3) * 7.0).floor() as usize) % 4;
                    let patch = fbm(xf * 0.12 + 4.0, y * 0.12, 3);
                    let living = (smooth(0.44, 0.56, patch) * smooth(7.0, 1.5, below))
                        .max(smooth(0.66, 0.72, patch) * 0.35 * smooth(24.0, 6.0, below));
                    let [cr0, cg0, cb0] = coral[kind];
                    let rim = smooth(2.4, 0.3, below) * 0.6;
                    let ledge = smooth(0.66, 0.9, face) * smooth(3.0, 8.0, below) * 0.55;
                    let rr = mix(mix(rock[0], 0.05, ledge), 0.12, rim);
                    let rg = mix(mix(rock[1], 0.11, ledge), 0.24, rim);
                    let rb = mix(mix(rock[2], 0.13, ledge), 0.25, rim);
                    ar[k] = mix(rr, cr0, living) * lit;
                    ag[k] = mix(rg, cg0, living) * lit;
                    ab[k] = mix(rb, cb0, living) * lit;
                    fog[k] = if xf < 100.0 { 0.04 + 0.04 * smooth(0.0, 80.0, xf) } else { 0.08 };
                    cu[k] = xf * 0.5;
                    cv[k] = y * 0.9;
                    cw[k] = 0.8 * (-below / 1.5).exp();
                }
                for &(dx0, dy0, dr, kind) in &domes {
                    let dx = xf - dx0;
                    let dy = y - dy0;
                    let d = (dx * dx + (dy * 1.25).powi(2)).sqrt();
                    if d < dr && dy < dr * 0.3 {
                        mat[k] = REEF;
                        let nz = (1.0 - (d / dr).powi(2)).max(0.0).sqrt();
                        let lamb = clamp01(0.15 + 0.85 * (nz * 0.6 - (dy / dr) * 0.55 + (dx / dr) * 0.25));
                        let groove = 0.75 + 0.25 * (d * 2.4 + 2.0 * fbm(xf * 0.3, y * 0.3, 2) * 3.0).sin();
                        let [cr0, cg0, cb0] = coral[(kind + 1) % 4];
                        let s = (0.15 + 0.9 * lamb) * groove;
                        ar[k] = cr0 * s;
                        ag[k] = cg0 * s;
                        ab[k] = cb0 * s;
                        fog[k] = if dx0 < 100.0 { 0.04 + 0.04 * smooth(0.0, 80.0, dx0) } else { 0.08 };
                        cu[k] = xf * 0.5;
                        cv[k] = y * 0.9;
                        cw[k] = 0.5 * clamp01(-dy / dr + 0.6);
                    }
                }
            }
        }

        for (seed, count, x0, span, is_left) in [(31u32, 10usize, 3.0f32, 60.0f32, true), (53, 3, 178.0, 20.0, false)] {
            let mut r2 = Prng(seed);
            for i in 0..count {
                let bx = x0 + r2.next() * span;
                if (bx - fan_c[0]).abs() < 3.0 {
                    continue;
                }
                let base = if is_left { left_top(bx) } else { right_top(bx) };
                let h = 2.0 + r2.next() * 3.5;
                let lean = (r2.next() - 0.5) * 0.5;
                let kind = if r2.next() < 0.5 { 1 } else { 3 };
                let mut s = 0.0f32;
                while s < h {
                    let branch = if s > h * 0.55 {
                        (if i % 2 != 0 { 1.0 } else { -1.0 }) * (s - h * 0.55) * 0.6
                    } else {
                        0.0
                    };
                    let lx = bx + lean * s + branch;
                    let ly = base - s;
                    let x = (lx * SCALE).round() as isize;
                    let r = (ly * SCALE).round() as isize;
                    if x >= 0 && x < W as isize && r >= 0 && r < H as isize {
                        let k = r as usize * W + x as usize;
                        mat[k] = REEF;
                        let tip = s / h;
                        let [cr0, cg0, cb0] = coral[kind];
                        let sh = 0.4 + 0.6 * tip;
                        ar[k] = cr0 * sh;
                        ag[k] = cg0 * sh;
                        ab[k] = cb0 * sh;
                        fog[k] = 0.06;
                        cu[k] = lx * 0.5;
                        cv[k] = ly * 0.9;
                        cw[k] = 0.4;
                    }
                    s += 0.5 * INV_S;
                }
            }
        }

        let mut br = vec![0.0f32; N];
        let mut bg = vec![0.0f32; N];
        let mut bb = vec![0.0f32; N];
        for k in 0..N {
            if mat[k] == NONE {
                br[k] = wr[k];
                bg[k] = wg[k];
                bb[k] = wb[k];
            } else {
                let f = fog[k];
                let tint = 1.0 - f;
                let ex = 1.9;
                br[k] = mix(ar[k] * ex * (0.55 + 0.45 * tint), wr[k], f);
                bg[k] = mix(ag[k] * ex * (0.85 + 0.15 * tint), wg[k], f);
                bb[k] = mix(ab[k] * ex, wb[k], f);
            }
        }

        let mut rnd = Prng(1234);
        let gauss = |r: &mut Prng| -> f32 {
            let s = r.next() + r.next() + r.next() + r.next();
            (s - 2.0) * 1.7
        };
        let mut fish = Vec::with_capacity(150);
        for _ in 0..150 {
            let a = gauss(&mut rnd) * 10.0;
            let b = gauss(&mut rnd) * 3.8;
            fish.push(Fish {
                a,
                b,
                ph: rnd.next() * 6.28,
                sp: 0.8 + rnd.next() * 0.6,
            });
        }
        let kelp = [
            Kelp { bx: 14.0, base: H, len: (96.0 * SCALE) as usize, sz: 3.5, ph: 0.0, haze: 0.0 },
            Kelp { bx: 189.0, base: H, len: (96.0 * SCALE) as usize, sz: 3.5, ph: 5.2, haze: 0.0 },
        ];
        let mut bubbles = Vec::new();
        for &(x0, y0, n) in &[(44.0f32, 52.0f32, 8usize), (168.0, 66.0, 7), (116.0, 96.0, 6)] {
            for _ in 0..n {
                bubbles.push(Bubble {
                    x0,
                    y0,
                    ph: rnd.next(),
                    sp: 4.0 + rnd.next() * 3.0,
                    w: rnd.next() * 6.28,
                });
            }
        }
        let mut snow = Vec::with_capacity(90);
        for _ in 0..90 {
            snow.push(Snow {
                x: rnd.next() * 200.0,
                y: rnd.next() * 100.0,
                sp: 0.3 + rnd.next() * 0.7,
                ph: rnd.next() * 6.28,
                b: 0.12 + rnd.next() * 0.22,
            });
        }

        let mut depth_fade = [0.0f32; H];
        let mut surf_lit = [0.0f32; H];
        let mut surf_inv_dist = [0.0f32; H];
        let mut surf_q = [0.0f32; H];
        let mut surf_dy36 = [0.0f32; H];
        let mut surf_dy70 = [0.0f32; H];
        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            depth_fade[r] = (-y / 30.0).exp() * smooth(0.0, 14.0, y + 6.0);
            if y < SURF + 6.0 {
                let dist = SURF + 7.0 - y;
                surf_inv_dist[r] = 1.0 / dist;
                surf_q[r] = 30.0 / dist;
                surf_lit[r] = smooth(SURF + 6.0, 0.0, y).powf(1.3);
                surf_dy36[r] = ((y - 6.0) / 3.6).powi(2);
                surf_dy70[r] = ((y - 6.0) / 7.0).powi(2);
            }
        }
        let mut caus_base_u1 = vec![0.0f32; 36 * W];
        let mut caus_base_u2 = vec![0.0f32; 36 * W];
        for r in 0..36 {
            let y = (r as f32 + 0.5) * INV_S;
            let inv_d = 1.0 / (SURF + 7.0 - y);
            for x in 0..W {
                let lx = (x as f32 + 0.5) * INV_S;
                let base = (lx - 100.0) * inv_d;
                caus_base_u1[r * W + x] = base * 1.6;
                caus_base_u2[r * W + x] = base * 1.2 + 31.0;
            }
        }

        Self {
            lut: PaletteLut::new(&PALETTE),
            caus,
            wr,
            wg,
            wb,
            ray_at,
            mat,
            fog,
            cu,
            cv,
            cw,
            br,
            bg,
            bb,
            fish,
            kelp,
            bubbles,
            snow,
            cr: vec![0.0; N],
            cg: vec![0.0; N],
            cb: vec![0.0; N],
            floor: vec![0.0; N],
            rays: vec![0.0; RAYS],
            depth_fade,
            surf_lit,
            surf_inv_dist,
            surf_q,
            surf_dy36,
            surf_dy70,
            caus_base_u1,
            caus_base_u2,
        }
    }

    #[inline(always)]
    fn caus_at(&self, u: f32, v: f32) -> f32 {
        let uf = u.floor();
        let vf = v.floor();
        let ax = u - uf;
        let ay = v - vf;
        let x0 = (uf as i32 as usize) & (CT - 1);
        let y0 = (vf as i32 as usize) & (CT - 1);
        let x1 = (x0 + 1) & (CT - 1);
        let y1 = (y0 + 1) & (CT - 1);
        unsafe {
            let r0 = y0 * CT;
            let r1 = y1 * CT;
            let a = *self.caus.get_unchecked(r0 + x0);
            let b = *self.caus.get_unchecked(r0 + x1);
            let c = *self.caus.get_unchecked(r1 + x0);
            let d = *self.caus.get_unchecked(r1 + x1);
            a + (b - a) * ax + (c - a) * ay + (a - b - c + d) * ax * ay
        }
    }

    pub fn render(&mut self, t: f32, cells: &mut [u8]) {
        for u in 0..RAYS {
            let uf = u as f32;
            let s = smooth(0.5, 0.62, fbm(uf * 0.06 + t * 0.025, 3.3, 3)).powf(1.2);
            let shimmer = 0.6 + 0.4 * noise2(uf * 0.18 - t * 0.7, t * 0.3);
            let q = (uf - RAY0 as f32) / 60.0;
            self.rays[u] = s * shimmer * (0.35 + 0.65 * fast_exp_neg(q * q));
        }
        let cx0 = t * 0.9;
        let cy0 = t * 0.35;
        let cx1 = -t * 0.6 + 21.0;
        let cy1 = t * 0.5 + 9.0;
        let hx = SUNX + 1.6 * fast_sin(t * 0.6) + 0.8 * fast_sin(t * 1.7 + 1.0);
        let t16 = t * 1.6;
        let t08 = t * 0.8;
        let t11 = t * 1.1;
        let t06 = t * 0.6;

        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            let depth_fade = self.depth_fade[r];
            let is_surf = y < SURF + 6.0;
            let lit = self.surf_lit[r];
            let q_base = self.surf_q[r];
            let v1 = q_base * 6.0 + t08;
            let v2 = q_base * 4.5 - t06 + 17.0;
            let dy36 = self.surf_dy36[r];
            let dy70 = self.surf_dy70[r];
            for x in 0..W {
                let k = r * W + x;
                unsafe {
                    let mut rr = *self.br.get_unchecked(k);
                    let mut gg = *self.bg.get_unchecked(k);
                    let mut bb = *self.bb.get_unchecked(k);
                    let m = *self.mat.get_unchecked(k);
                    let ray = *self.rays.get_unchecked(*self.ray_at.get_unchecked(k) as usize) * depth_fade;
                    if m == NONE {
                        if is_surf {
                            let lx = (x as f32 + 0.5) * INV_S;
                            let a = self.caus_at(*self.caus_base_u1.get_unchecked(k) + t16, v1);
                            let b2 = self.caus_at(*self.caus_base_u2.get_unchecked(k) - t11, v2);
                            let c = a.max(b2).powf(1.6);
                            let dx = lx - hx;
                            let nq = dx * (1.0 / 34.0);
                            let near = fast_exp_neg(nq * nq);
                            let dim = 1.0 - lit * 0.7 * (1.0 - c);
                            rr *= dim;
                            gg *= dim;
                            bb *= dim;
                            let v = lit * c * (0.1 + 0.42 * near);
                            let hot = fast_exp_neg(dx * dx * (1.0 / 64.0) + dy36) * (1.0 + 0.3 * c);
                            let halo = fast_exp_neg(dx * dx * (1.0 / 225.0) + dy70) * 0.3 * (0.6 + 0.6 * c);
                            rr += 0.55 * v + 0.9 * hot + 0.35 * halo;
                            gg += 0.85 * v + 1.0 * hot + 0.6 * halo;
                            bb += 0.8 * v + 0.97 * hot + 0.58 * halo;
                        }
                        rr += 0.42 * ray;
                        gg += 0.86 * ray;
                        bb += 0.78 * ray;
                        *self.floor.get_unchecked_mut(k) = 0.0;
                    } else {
                        let f = *self.fog.get_unchecked(k);
                        let cw = *self.cw.get_unchecked(k);
                        if cw > 0.0 {
                            let cu = *self.cu.get_unchecked(k);
                            let cv = *self.cv.get_unchecked(k);
                            let c = self.caus_at(cu + cx0, cv + cy0).min(1.0) * 0.6
                                + self.caus_at(cu * 0.8 + cx1, cv * 0.8 + cy1) * 0.6;
                            let s = cw * c * c * (1.0 - f) * (0.6 + 0.6 * ray + 0.3 * depth_fade);
                            if m == SAND {
                                rr += 0.62 * s;
                                gg += 0.66 * s;
                                bb += 0.5 * s;
                            } else {
                                rr += 0.55 * s;
                                gg += 0.72 * s;
                                bb += 0.62 * s;
                            }
                        }
                        rr += 0.16 * ray * f;
                        gg += 0.3 * ray * f;
                        bb += 0.28 * ray * f;
                        *self.floor.get_unchecked_mut(k) = 0.02;
                    }
                    *self.cr.get_unchecked_mut(k) = rr;
                    *self.cg.get_unchecked_mut(k) = gg;
                    *self.cb.get_unchecked_mut(k) = bb;
                }
            }
        }

        for f in &self.fish {
            let s = t - f.a * 0.08;
            let px_s = 95.0 + 24.0 * fast_sin(0.11 * s + 0.4);
            let py_s = 44.0 + 8.0 * fast_sin(0.17 * s + 2.2);
            let vx = 24.0 * 0.11 * fast_sin(0.11 * s + 0.4 + core::f32::consts::FRAC_PI_2);
            let vy = 8.0 * 0.17 * fast_sin(0.17 * s + 2.2 + core::f32::consts::FRAC_PI_2);
            let th = vy.atan2(vx);
            let ct = th.cos();
            let st = th.sin();
            let wob = fast_sin(t * 1.3 * f.sp + f.ph);
            let px = px_s + f.a * ct - f.b * st + wob * 0.6;
            let py = py_s + f.a * st + f.b * ct + fast_sin(t * f.sp + f.ph + core::f32::consts::FRAC_PI_2) * 0.4;
            let h = th + 0.15 * wob;
            let dx = h.cos();
            let dy = h.sin();
            let flash = smooth(0.72, 0.97, fast_sin(th * 1.6 + f.a * 0.35 + f.b * 0.4 - t * 0.5 + 0.6).abs());
            let r0 = mix(0.008, 0.85, flash);
            let g0 = mix(0.018, 0.97, flash);
            let b0 = mix(0.026, 1.0, flash);
            for j in 0..2 {
                let gx = ((px - dx * j as f32 * 0.9) * SCALE).round() as isize;
                let gy = ((py - dy * j as f32 * 0.9) * SCALE).round() as isize;
                if gx >= 0 && gx < W as isize && gy >= 0 && gy < H as isize {
                    let k = gy as usize * W + gx as usize;
                    let a = if j == 0 { 1.0 } else { 0.85 };
                    self.cr[k] = mix(self.cr[k], r0, a);
                    self.cg[k] = mix(self.cg[k], g0, a);
                    self.cb[k] = mix(self.cb[k], b0, a);
                }
            }
        }

        for kp in &self.kelp {
            let side = if kp.bx < 100.0 { 1.0 } else { -1.0 };
            let r_end = kp.base.saturating_sub(kp.len);
            for r in (r_end..kp.base).rev() {
                let s01 = (kp.base - r) as f32 / kp.len as f32;
                let lean = side * 2.5 * kp.sz * s01 * s01;
                let bend = fast_sin(t * 0.55 + kp.ph - s01 * 4.2) * 2.2 * kp.sz * s01.powf(1.2)
                    + fast_sin(t * 0.21 + kp.ph) * 1.5 * s01
                    + lean;
                let x = kp.bx + bend;
                let stem = 0.8 + 0.4 * kp.sz * (1.0 - s01);
                let beat = s01 * (kp.len as f32 * INV_S) * 0.32 + kp.ph;
                let bs = fast_sin(beat);
                let lobe_l = bs.max(0.0).powf(1.2) * kp.sz * 2.3 * (1.0 - 0.35 * s01);
                let lobe_r = (-bs).max(0.0).powf(1.2) * kp.sz * 2.3 * (1.0 - 0.35 * s01);
                let drag = fast_sin(t * 0.55 + kp.ph - s01 * 4.2 + core::f32::consts::FRAC_PI_2) * 0.8 * kp.sz;
                let x0 = x - stem - lobe_l + drag.min(0.0);
                let x1 = x + stem + lobe_r + drag.max(0.0);
                let xr = ((x * SCALE).round() as isize).clamp(0, (W - 1) as isize) as usize;
                let ray = self.rays[self.ray_at[r * W + xr] as usize] * fast_exp_neg((r as f32 * INV_S) / 30.0);
                let lit = smooth(0.3, 0.6, ray);
                let xa = (x0 * SCALE).round() as isize;
                let xb = (x1 * SCALE).round() as isize;
                for xx in xa..=xb {
                    if xx < 0 || xx >= W as isize {
                        continue;
                    }
                    let xu = xx as usize;
                    let k = r * W + xu;
                    let lx = (xu as f32 + 0.5) * INV_S;
                    let sun = if side > 0.0 { xx == xb } else { xx == xa };
                    let rim = xx == xa || xx == xb;
                    let blade = if (lx - x).abs() > stem { 1.0 } else { 0.0 };
                    let through = blade * 0.12 * smooth(0.0, 1.0, (lx - x).abs() - stem) * (0.5 + 0.5 * hash((xx * 7) as i32, (r * 3) as i32));
                    let g = 0.02 + through + if rim { 0.16 } else { 0.0 } + if sun { 0.34 + 0.66 * lit * (0.4 + 0.6 * blade) } else { 0.0 };
                    self.cr[k] = mix(0.62 * g, self.wr[k], kp.haze);
                    self.cg[k] = mix(0.58 * g, self.wg[k], kp.haze);
                    self.cb[k] = mix(0.18 * g, self.wb[k], kp.haze);
                    self.floor[k] = 0.02;
                }
            }
        }

        for b in &self.bubbles {
            let span = b.y0 - SURF;
            let p = ((t * b.sp) / span + b.ph).rem_euclid(1.0);
            let y = b.y0 - p * span;
            let x = b.x0 + fast_sin(y * 0.35 + b.w) * 1.2 + p * 3.0;
            let v = 0.55 + 0.45 * p;
            let xi = (x * SCALE).round() as isize;
            let ri = (y * SCALE).round() as isize;
            if xi >= 0 && xi < W as isize && ri >= 0 && ri < H as isize {
                let k = ri as usize * W + xi as usize;
                self.cr[k] += 0.7 * v;
                self.cg[k] += 0.95 * v;
                self.cb[k] += 1.0 * v;
            }
        }

        for s in &self.snow {
            let x = (s.x + t * s.sp + 2.0 * fast_sin(t * 0.3 + s.ph)).rem_euclid(200.0);
            let y = (s.y + t * s.sp * 0.4).rem_euclid(100.0);
            let xi = (x * SCALE).floor() as usize;
            let ri = (y * SCALE).floor() as usize;
            if xi < W && ri < H {
                let k = ri * W + xi;
                self.cr[k] += s.b * 0.7;
                self.cg[k] += s.b * 0.9;
                self.cb[k] += s.b;
            }
        }

        for r in 0..H {
            for x in 0..W {
                let k = r * W + x;
                unsafe {
                    let rr = *self.cr.get_unchecked(k);
                    let gg = *self.cg.get_unchecked(k);
                    let bb = *self.cb.get_unchecked(k);
                    let fl = *self.floor.get_unchecked(k);
                    let peak = rr.max(gg).max(bb).max(1e-4);
                    let level = clamp01(fl + (1.0 - fl) * fast_pow085(peak) * 0.95);
                    self.lut.write_halftone(cells, k, r, x, rr, gg, bb, level, peak);
                }
            }
        }
    }
}
