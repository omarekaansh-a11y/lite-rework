use super::common::{
    clamp01, fast_exp, fast_sin, fast_sin_cos, fbm, fbm_wrap, hash, mix, noise, smooth,
    PaletteLut, PowLut, BAYER, H, INV_COVER, INV_S, N, PI, SCALE, TAU, W,
};

const HZ: usize = 105;
const HZ_F: f32 = 70.0;
const F: f32 = 110.0;
const FG: f32 = 60.0;
const CAM: f32 = 8.0;
const SC_X: f32 = 84.0;
const SC_Y: f32 = 33.0;
const SR: f32 = 25.0;
const INC: f32 = 0.34;
const ROLL: f32 = 0.14;
const SUN_X: f32 = 173.0;
const SUN_Y: f32 = 55.0;
const MOON_R: f32 = 2.85;
const MOON_T: f32 = 140.0;

const TW: usize = 256;
const TH: usize = 128;
const RB: usize = 520;
const TB: usize = 720;
const R0: f32 = 1.1;
const R1: f32 = 2.4;

const PALETTE: [u32; 30] = [
    0x0b0d14, 0x161922, 0x252935, 0x3a3f4c,
    0x3b2a1a, 0x5c4027, 0x7f5a35, 0xa37645, 0xc4925a, 0xdcae74, 0xecc893, 0xf6e0b8,
    0x6b6a6c, 0x8a8070, 0xb3a892, 0xd8cfba, 0x7f8a96,
    0x0e1a2e, 0x15284a, 0x1f3a66, 0x2c5085, 0x3f6aa3, 0x5e8bbf, 0x89afd6, 0xb6d0ea, 0xddebf8,
    0x2a7fb0, 0x56b3dc,
    0xffffff, 0xfff0c8,
];

const BRIGHT: [(usize, usize, f32, f32); 5] = [
    (176, 12, 1.0, 4.4),
    (12, 9, 0.85, 3.6),
    (194, 33, 0.8, 5.2),
    (150, 5, 0.75, 4.9),
    (7, 44, 0.7, 3.9),
];

const PLUMES: [(f32, usize, usize, f32, f32); 4] = [
    (146.0, 72, 40, 0.2, 0.9),
    (162.0, 75, 58, 0.22, 1.1),
    (124.0, 71, 26, 0.18, 0.8),
    (22.0, 77, 38, 0.2, 0.85),
];

const STRIPES: [f32; 3] = [25.0, 46.0, 92.0];

#[inline(always)]
fn norm3(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    [v[0] / l, v[1] / l, v[2] / l]
}

#[inline(always)]
fn ring_at(r: f32) -> (f32, f32, f32, f32) {
    let fine = 0.88 + 0.24 * fbm(r * 90.0, 3.3, 2);
    if r > 1.24 && r < 1.53 {
        (0.2 * fine, 0.55, 0.52, 0.48)
    } else if r >= 1.53 && r < 1.95 {
        (((0.7 + 0.4 * smooth(1.53, 1.7, r)) * fine).min(1.0), 1.0, 0.9, 0.72)
    } else if r >= 1.95 && r < 2.03 {
        (0.02, 0.5, 0.48, 0.45)
    } else if r >= 2.03 && r < 2.27 {
        (if r > 2.2 && r < 2.23 { 0.04 } else { 0.55 * fine }, 0.78, 0.74, 0.68)
    } else if r > 2.315 && r < 2.335 {
        (0.4, 0.85, 0.82, 0.76)
    } else {
        (0.0, 0.0, 0.0, 0.0)
    }
}

#[inline]
fn ice(x: f32, z: f32) -> f32 {
    let mut h = 0.9 * fbm(x * 0.03 + 11.0, z * 0.03, 3);
    let w = fbm(x * 0.012, z * 0.012 + 5.0, 2);
    let crest = 1.0 - (2.0 * noise(x * 0.016 + w * 2.5, z * 0.045 + w * 3.0) - 1.0).abs();
    h += 4.5 * crest.powi(8) * smooth(0.45, 0.65, fbm(x * 0.02 + 3.0, z * 0.02, 2));
    for &zc in &STRIPES {
        let zs = zc + 0.08 * x + zc * 0.12 * (fbm(x * 0.01, zc, 2) - 0.5);
        let wd = zc * 0.07;
        let d = (z - zs).abs() / wd;
        let d2 = (d - 1.8) / 0.7;
        h += wd * (-0.45 * (-d * d).exp() + 0.25 * (-d2 * d2).exp());
    }
    h
}

#[inline]
fn plates(x: f32, z: f32) -> f32 {
    let xi = x.floor() as i32;
    let zi = z.floor() as i32;
    let mut d1 = 9.0f32;
    let mut d2 = 9.0f32;
    for j in -1..=1 {
        for i in -1..=1 {
            let cx = xi + i;
            let cz = zi + j;
            let dx = cx as f32 + hash(cx, cz + 41) - x;
            let dz = cz as f32 + hash(cx + 43, cz) - z;
            let d = (dx * dx + dz * dz).sqrt();
            if d < d1 {
                d2 = d1;
                d1 = d;
            } else if d < d2 {
                d2 = d;
            }
        }
    }
    d2 - d1
}

#[inline(always)]
fn dot_cell(
    cells: &mut [u8],
    lut: &PaletteLut,
    pow_lut: &PowLut,
    k: usize,
    cr: f32,
    cg: f32,
    cb: f32,
    floor: f32,
    cap: f32,
) {
    let r = k / W;
    let x = k - r * W;
    let peak = cr.max(cg).max(cb).max(1e-4);
    let level = clamp01(floor + (1.0 - floor) * pow_lut.get(peak));
    let step = (level * 3.0 + BAYER[(r & 3) * 4 + (x & 3)]).round().clamp(0.0, 3.0) as usize;
    let off = k * 4;
    if step == 0 {
        unsafe {
            *cells.get_unchecked_mut(off) = 255;
            *cells.get_unchecked_mut(off + 1) = 0;
            *cells.get_unchecked_mut(off + 2) = 0;
            *cells.get_unchecked_mut(off + 3) = 0;
        }
    } else {
        let want = ((level + 0.06) * INV_COVER[step]).min(1.0);
        let s = cap.min(0.3 + 0.7 * want) / peak;
        let rgb = lut.nearest_rgb(cr * s, cg * s, cb * s);
        unsafe {
            *cells.get_unchecked_mut(off) = (step - 1) as u8;
            *cells.get_unchecked_mut(off + 1) = rgb[0];
            *cells.get_unchecked_mut(off + 2) = rgb[1];
            *cells.get_unchecked_mut(off + 3) = rgb[2];
        }
    }
}

struct Grain {
    phase: f32,
    life: f32,
    vx: f32,
    vy: f32,
    g: f32,
    tw: f32,
}

pub struct SaturnRise {
    lut: PaletteLut,
    pow_lut: PowLut,
    e1: [f32; 3],
    e2: [f32; 3],
    ls: [f32; 3],
    sr: Vec<f32>,
    sg: Vec<f32>,
    sb: Vec<f32>,
    sf: Vec<f32>,
    scap: Vec<f32>,
    solid: Vec<u8>,
    static_cells: Vec<u8>,
    tr: Vec<f32>,
    tg: Vec<f32>,
    tb: Vec<f32>,
    rt: Vec<f32>,
    omega: Vec<f32>,
    sat: Vec<usize>,
    pa: Vec<f32>,
    pl: Vec<f32>,
    pu: Vec<f32>,
    pv: Vec<f32>,
    pz: Vec<f32>,
    ra: Vec<f32>,
    rcr: Vec<f32>,
    rcg: Vec<f32>,
    rcb: Vec<f32>,
    rz: Vec<f32>,
    rbin: Vec<u16>,
    rth: Vec<f32>,
    grains: Vec<Vec<Grain>>,
    live: Vec<u8>,
    live_cells: Vec<usize>,
    fr: Vec<f32>,
    fg: Vec<f32>,
    fb: Vec<f32>,
    ff: Vec<f32>,
    fc: Vec<f32>,
}

impl SaturnRise {
    pub fn new() -> Self {
        let lut = PaletteLut::new(&PALETTE);
        let pow_lut = PowLut::new(0.85, 0.95);
        let nr = [-ROLL.sin() * INC.cos(), ROLL.cos() * INC.cos(), INC.sin()];
        let e1 = norm3([nr[1], -nr[0], 0.0]);
        let e2 = [-nr[2] * e1[1], nr[2] * e1[0], nr[0] * e1[1] - nr[1] * e1[0]];
        let ls = norm3([0.6, 0.28, 0.72]);
        let lg = norm3([0.78, 0.42, 0.3]);
        let lv = norm3([(SUN_X - 100.0) / F, (HZ_F - SUN_Y) / F, 1.0]);

        let mut sr = vec![0.0f32; N];
        let mut sg = vec![0.0f32; N];
        let mut sb = vec![0.0f32; N];
        let mut sf = vec![0.0f32; N];
        let mut scap = vec![1.0f32; N];
        let mut solid = vec![0u8; N];

        let mut crest = vec![0.0f32; W + 2];
        for x in -1..=(W as i32) {
            let px = (x as f32 + 0.5) * INV_S;
            let m = 1.0 - (2.0 * fbm(px * 0.035 + 4.0, 1.5, 3) - 1.0).abs();
            let d1 = (px - 38.0) / 30.0;
            let d2 = (px - 190.0) / 14.0;
            crest[(x + 1) as usize] = HZ_F
                - 0.5
                - (1.2 + 4.5 * m * m + 6.0 * (-d1 * d1).exp() + 3.0 * (-d2 * d2).exp() + 0.8 * hash(x, 7));
        }

        let mut gnd = vec![0u8; N];
        let mut gx = vec![0.0f32; N];
        let mut gz = vec![0.0f32; N];
        let mut gy = vec![0.0f32; N];
        for c in 0..W {
            let dir = ((c as f32 + 0.5) * INV_S - 100.0) / FG;
            let mut top_r = H;
            let mut z = 10.0f32;
            let mut prev_f = 1e9f32;
            let mut prev_z = 0.0f32;
            let mut prev_y = 0.0f32;
            while z < 3000.0 && top_r > 0 {
                let hy = ice(dir * z, z);
                let yf = (HZ_F + (FG * (CAM - hy)) / z) * SCALE;
                let r0 = ((yf - 0.5).ceil() as i32).max(0) as usize;
                for r in r0..top_r {
                    let a = if prev_f > yf + 1e-6 {
                        clamp01((prev_f - (r as f32 + 0.5)) / (prev_f - yf))
                    } else {
                        1.0
                    };
                    let k = r * W + c;
                    gnd[k] = 1;
                    gz[k] = if prev_z > 0.0 { mix(prev_z, z, a) } else { z };
                    gx[k] = dir * gz[k];
                    gy[k] = if prev_z > 0.0 { mix(prev_y, hy, a) } else { hy };
                }
                if r0 < top_r {
                    top_r = r0;
                }
                prev_f = yf;
                prev_y = hy;
                prev_z = z;
                z += 0.05 + z * 0.012;
            }
        }

        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..W {
                let px_cell = (x as f32 + 0.5) * INV_S;
                let k = r * W + x;
                let mut cr = 0.0f32;
                let mut cg = 0.0f32;
                let mut cb = 0.0f32;
                let mut floor = 0.0f32;
                let mut cap = 1.0f32;
                let ds = (px_cell - SUN_X).hypot(y - SUN_Y);

                if gnd[k] != 0 {
                    solid[k] = 1;
                    let ix = gx[k];
                    let iz = gz[k];
                    let iy = gy[k];
                    let e = 0.1 + iz * 0.006;
                    let hx = (ice(ix + e, iz) - ice(ix - e, iz)) / (2.0 * e);
                    let hz = (ice(ix, iz + e) - ice(ix, iz - e)) / (2.0 * e);
                    let nl = (hx * hx + 1.0 + hz * hz).sqrt();
                    let nx = -hx / nl;
                    let ny = 1.0 / nl;
                    let nz = -hz / nl;
                    let mut lam = (nx * lg[0] + ny * lg[1] + nz * lg[2]).max(0.0);
                    if lam > 0.0 && iz < 400.0 {
                        let mut s = 0.3 + iz * 0.004;
                        while s < 80.0 {
                            if ice(ix + lg[0] * s, iz + lg[2] * s) > iy + 0.02 + lg[1] * s {
                                lam = 0.0;
                                break;
                            }
                            s += 0.25 + s * 0.15;
                        }
                    }
                    let edge = plates(ix * 0.14, iz * 0.14);
                    let near = smooth(130.0, 30.0, iz);
                    let crack = smooth(0.05 + 0.6 / iz, 0.01, edge) * near;
                    let mut deep = 0.0f32;
                    for &zc in &STRIPES {
                        let zs = zc + 0.08 * ix + zc * 0.12 * (fbm(ix * 0.01, zc, 2) - 0.5);
                        let dt = (iz - zs).abs() / (zc * 0.07);
                        deep = deep.max((-dt * dt * 1.6).exp());
                    }
                    let albedo = 0.85 + 0.25 * (fbm(ix * 0.2, iz * 0.2, 2) - 0.5);
                    let sun = (2.2 * lam - 0.25).max(0.0);
                    cr = albedo * (sun * 1.0 + 0.06);
                    cg = albedo * (sun * 0.98 + 0.12);
                    cb = albedo * (sun * 0.95 + 0.28);
                    cr = mix(cr, 0.08, deep * 0.9);
                    cg = mix(cg, 0.36, deep * 0.9);
                    cb = mix(cb, 0.62, deep * 0.9);
                    cr = mix(cr, 0.0, crack);
                    cg = mix(cg, 0.02, crack);
                    cb = mix(cb, 0.06, crack);
                    let vx = -ix;
                    let vy = CAM - iy;
                    let vz = -iz;
                    let vl = (vx * vx + vy * vy + vz * vz).sqrt();
                    let hvx = lv[0] + vx / vl;
                    let hvy = lv[1] + vy / vl;
                    let hvz = lv[2] + vz / vl;
                    let hl = (hvx * hvx + hvy * hvy + hvz * hvz).sqrt();
                    let glint = ((nx * hvx + ny * hvy + nz * hvz) / hl).max(0.0).powi(60)
                        * smooth(0.6, 0.9, hash(x as i32, r as i32 * 5))
                        * (1.0 - crack);
                    cr += 1.2 * glint;
                    cg += 1.15 * glint;
                    cb += 1.05 * glint;
                    let far = smooth(35.0, 260.0, iz) * 0.8;
                    let toward = (-((px_cell - SUN_X).abs() / 28.0)).exp() * smooth(150.0, 600.0, iz);
                    cr = mix(cr, 0.22 + 0.6 * toward, far);
                    cg = mix(cg, 0.3 + 0.55 * toward, far);
                    cb = mix(cb, 0.48 + 0.4 * toward, far);
                    floor = 0.02;
                    cap = 0.5 + 0.6 * clamp01(cr.max(cg).max(cb));
                } else if y >= crest[x + 1] {
                    solid[k] = 1;
                    let slope = (crest[x + 2] - crest[x]) * SCALE;
                    let face = clamp01(slope * 0.5) * 0.4;
                    let below = y - crest[x + 1];
                    let rim = (-below / 0.9).exp() * (0.25 + 0.9 * (-(px_cell - SUN_X).abs() / 30.0).exp());
                    let streak = 0.75 + 0.5 * hash(x as i32, 3);
                    let b = (0.12 + face) * streak;
                    cr = 0.1 * b + rim * 1.0 + 0.3 * (-ds / 7.0).exp();
                    cg = 0.18 * b + rim * 0.97 + 0.26 * (-ds / 7.0).exp();
                    cb = 0.38 * b + rim * 0.9 + 0.2 * (-ds / 7.0).exp();
                    floor = 0.03;
                    cap = 0.22 + 0.85 * clamp01(cr.max(cg).max(cb));
                } else {
                    let bd = (y - (90.0 - px_cell * 0.45)) / 12.0;
                    let band = (-bd * bd).exp() * smooth(0.4, 0.7, fbm(px_cell * 0.05, y * 0.08, 3));
                    let hs = hash(x as i32 * 3 + 1, r as i32 * 7 + 2);
                    if hs > 0.992 - 0.04 * band {
                        let m = hash(x as i32 + 17, r as i32 + 29).powi(3);
                        let s = 0.18 + 0.5 * m;
                        let tint = hash(x as i32 + 5, r as i32 + 77);
                        let (tr, tg, tb) = if tint < 0.3 {
                            (0.84, 0.9, 1.0)
                        } else if tint > 0.88 {
                            (1.0, 0.93, 0.84)
                        } else {
                            (0.96, 0.96, 0.98)
                        };
                        cr = s * tr;
                        cg = s * tg;
                        cb = s * tb;
                    }
                    cr += 0.015 * band;
                    cg += 0.018 * band;
                    cb += 0.03 * band;
                }
                sr[k] = cr;
                sg[k] = cg;
                sb[k] = cb;
                sf[k] = floor;
                scap[k] = cap;
            }
        }

        let mut static_cells = vec![0u8; N * 4];
        for k in 0..N {
            dot_cell(&mut static_cells, &lut, &pow_lut, k, sr[k], sg[k], sb[k], sf[k], scap[k]);
        }

        let mut tr = vec![0.0f32; TW * TH];
        let mut tg = vec![0.0f32; TW * TH];
        let mut tb = vec![0.0f32; TW * TH];
        for j in 0..TH {
            let v = (j as f32 + 0.5) / TH as f32;
            let lat = (0.5 - v) * PI;
            for i in 0..TW {
                let u = i as f32 / TW as f32;
                let ld = lat / 0.3;
                let warp = 0.035 * (fbm_wrap(u * 10.0, v * 18.0, 3, 10, 0) - 0.5) * (1.0 + 1.5 * (-ld * ld).exp());
                let s = (lat + warp).sin();
                let wave = (s * 13.0 + 0.8 * (s * 4.0).sin()).sin() + 0.45 * (s * 33.0 + 1.3).sin();
                let mut tone = 0.56 + 0.3 * wave + 0.25 * (fbm(s * 22.0 + 3.0, 0.5, 3) - 0.5);
                tone += 0.05 * (fbm_wrap(u * 40.0, v * 20.0, 2, 40, 0) - 0.5);
                tone = clamp01(tone);
                let mut r = mix(0.5, 1.0, tone);
                let mut g = mix(0.3, 0.86, tone);
                let mut b = mix(0.13, 0.6, tone);
                let eq_d = s / 0.1;
                let eq = (-eq_d * eq_d).exp();
                r = mix(r, 1.0, 0.55 * eq);
                g = mix(g, 0.9, 0.55 * eq);
                b = mix(b, 0.66, 0.55 * eq);
                let pole = smooth(0.72, 0.96, s.abs());
                r = mix(r, 0.48, 0.65 * pole);
                g = mix(g, 0.53, 0.65 * pole);
                b = mix(b, 0.58, 0.65 * pole);
                let t = j * TW + i;
                tr[t] = r;
                tg[t] = g;
                tb[t] = b;
            }
        }

        let mut rt = vec![0.0f32; RB * TB];
        let mut omega = vec![0.0f32; RB];
        for i in 0..RB {
            let rr = R0 + ((R1 - R0) * (i as f32 + 0.5)) / RB as f32;
            omega[i] = 0.05 * rr.powf(-1.5);
            for j in 0..TB {
                rt[i * TB + j] = 0.8 + 0.4 * fbm_wrap(j as f32 / 16.0, i as f32 * 0.3, 3, 45, 0);
            }
        }

        let mut sat = Vec::new();
        let mut pa = vec![0.0f32; N];
        let mut pl = vec![0.0f32; N];
        let mut pu = vec![0.0f32; N];
        let mut pv = vec![0.0f32; N];
        let mut pz = vec![-9.0f32; N];
        let mut ra = vec![0.0f32; N];
        let mut rcr = vec![0.0f32; N];
        let mut rcg = vec![0.0f32; N];
        let mut rcb = vec![0.0f32; N];
        let mut rz = vec![0.0f32; N];
        let mut rbin = vec![0u16; N];
        let mut rth = vec![0.0f32; N];
        let sub = [(0.25f32, 0.25f32), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)];

        for r in 0..HZ {
            for x in 0..W {
                let k = r * W + x;
                if solid[k] != 0 {
                    continue;
                }
                let mut acov = 0.0f32;
                let mut ar = 0.0f32;
                let mut ag = 0.0f32;
                let mut ab = 0.0f32;
                let mut pcov = 0.0f32;
                for &(ox, oy) in &sub {
                    let px = ((x as f32 + ox) * INV_S - SC_X) / SR;
                    let py = -((r as f32 + oy) * INV_S - SC_Y) / SR;
                    let q2 = px * px + py * py;
                    let zs = if q2 < 1.0 { (1.0 - q2).sqrt() } else { -9.0 };
                    if q2 < 1.0 {
                        pcov += 0.25;
                    }
                    let zr = -(nr[0] * px + nr[1] * py) / nr[2];
                    let rr = (q2 + zr * zr).sqrt();
                    if rr < R0 || rr > R1 || zr < zs {
                        continue;
                    }
                    let (a, cr, cg, cb) = ring_at(rr);
                    if a <= 0.0 {
                        continue;
                    }
                    let d = px * ls[0] + py * ls[1] + zr * ls[2];
                    let perp = (rr * rr - d * d).max(0.0).sqrt();
                    let lit = if d < 0.0 { smooth(0.98, 1.03, perp) } else { 1.0 };
                    let b = 0.92 * (0.08 + 0.92 * lit);
                    acov += a * 0.25;
                    ar += a * cr * b * 0.25;
                    ag += a * cg * b * 0.25;
                    ab += a * cb * b * 0.25;
                }
                let px = ((x as f32 + 0.5) * INV_S - SC_X) / SR;
                let py = -((r as f32 + 0.5) * INV_S - SC_Y) / SR;
                let q2 = px * px + py * py;
                if pcov > 0.0 {
                    let q_sqrt = q2.sqrt();
                    let qc = q_sqrt.min(0.999);
                    let nz = (1.0 - qc * qc).sqrt();
                    let nx = if q2 > 0.998 { px / q_sqrt * qc } else { px };
                    let ny = if q2 > 0.998 { py / q_sqrt * qc } else { py };
                    let ndl = nx * ls[0] + ny * ls[1] + nz * ls[2];
                    let mut shade = 1.0f32;
                    let dn = nr[0] * ls[0] + nr[1] * ls[1] + nr[2] * ls[2];
                    let tt = -(nr[0] * nx + nr[1] * ny + nr[2] * nz) / dn;
                    if tt > 0.0 {
                        let qx = nx + tt * ls[0];
                        let qy = ny + tt * ls[1];
                        let qz = nz + tt * ls[2];
                        let qr = (qx * qx + qy * qy + qz * qz).sqrt();
                        shade = 1.0 - 0.88 * ring_at(qr).0;
                    }
                    let day = smooth(-0.03, 0.14, ndl) * (0.3 + 0.85 * clamp01(ndl).sqrt());
                    let limb = 0.5 + 0.5 * nz.sqrt();
                    pl[k] = day * limb * shade + 0.05 * limb;
                    let sy = nx * nr[0] + ny * nr[1] + nz * nr[2];
                    let s1 = nx * e1[0] + ny * e1[1] + nz * e1[2];
                    let s2 = nx * e2[0] + ny * e2[1] + nz * e2[2];
                    pu[k] = s1.atan2(s2) / TAU;
                    pv[k] = (0.5 - sy.clamp(-1.0, 1.0).asin() / PI) * TH as f32 - 0.5;
                    pa[k] = pcov;
                    pz[k] = nz;
                }
                let zr = -(nr[0] * px + nr[1] * py) / nr[2];
                let rr = (q2 + zr * zr).sqrt();
                if acov > 0.002 {
                    ra[k] = acov;
                    rcr[k] = ar;
                    rcg[k] = ag;
                    rcb[k] = ab;
                    rz[k] = zr;
                    rbin[k] = ((((rr - R0) / (R1 - R0)) * RB as f32).floor() as i32).clamp(0, RB as i32 - 1) as u16;
                    rth[k] = (px * e2[0] + py * e2[1] + zr * e2[2]).atan2(px * e1[0] + py * e1[1] + zr * e1[2]);
                }
                if pcov > 0.0 || acov > 0.002 {
                    sat.push(k);
                }
            }
        }

        let grains: Vec<Vec<Grain>> = PLUMES
            .iter()
            .enumerate()
            .map(|(pi, &(_, _, ph, sp, _))| {
                (0..150)
                    .map(|i| {
                        let life = 16.0 + 12.0 * hash(i, pi as i32 * 7 + 1);
                        let vy = (ph as f32 * (0.75 + 0.5 * hash(i, pi as i32 * 7 + 2))) / (life * 0.8);
                        let vx = (hash(i, pi as i32 * 7 + 3) - 0.5) * 3.2 * sp * vy;
                        Grain {
                            phase: hash(i, pi as i32 * 7 + 4),
                            life,
                            vx,
                            vy,
                            g: vy / life * 0.35,
                            tw: hash(i, pi as i32 * 7 + 5) * 6.28,
                        }
                    })
                    .collect()
            })
            .collect();

        let mut live = vec![0u8; N];
        for &k in &sat {
            live[k] = 1;
        }
        for i in 0..720 {
            let a = (i as f32 / 720.0) * TAU;
            let ca = a.cos() * MOON_R;
            let sa = a.sin() * MOON_R;
            let ox = ca * e1[0] + sa * e2[0];
            let oy = ca * e1[1] + sa * e2[1];
            let cx = ((SC_X + ox * SR) * SCALE).round() as i32;
            let cy = ((SC_Y - oy * SR) * SCALE).round() as i32;
            for dy in -5..=5 {
                for dx in -5..=5 {
                    let x = cx + dx;
                    let r = cy + dy;
                    if x >= 0 && x < W as i32 && r >= 0 && r < H as i32 {
                        live[r as usize * W + x as usize] = 1;
                    }
                }
            }
        }
        for &(bx, by, ph, sp, _) in &PLUMES {
            let r0 = ((by as f32 - ph as f32 - 8.0) * SCALE).floor().max(0.0) as usize;
            let r1 = ((by as f32 * SCALE).ceil() as usize).min(H - 1);
            for r in r0..=r1 {
                let y = (r as f32 + 0.5) * INV_S;
                let hw = ((0.7 + (by as f32 - y).max(0.0) * sp * 1.4) * 2.2).ceil() + 3.0;
                let x0 = ((bx - hw) * SCALE).floor().max(0.0) as usize;
                let x1 = (((bx + hw) * SCALE).ceil() as usize).min(W - 1);
                for x in x0..=x1 {
                    live[r * W + x] = 1;
                }
            }
        }
        let sr0 = ((SUN_Y - 14.0) * SCALE).floor().max(0.0) as usize;
        let sr1 = (((SUN_Y + 14.0) * SCALE).ceil() as usize).min(H - 1);
        let sx0 = ((SUN_X - 26.0) * SCALE).floor().max(0.0) as usize;
        let sx1 = (((SUN_X + 26.0) * SCALE).ceil() as usize).min(W - 1);
        for r in sr0..=sr1 {
            for x in sx0..=sx1 {
                live[r * W + x] = 1;
            }
        }
        for &(bx, br, _, _) in &BRIGHT {
            let px = (bx as f32 * SCALE + 0.5).floor() as i32;
            let pr = (br as f32 * SCALE + 0.5).floor() as i32;
            for dy in -1i32..=1 {
                for dx in -1i32..=1 {
                    let r = pr + dy;
                    let x = px + dx;
                    if x >= 0 && x < W as i32 && r >= 0 && r < H as i32 {
                        live[r as usize * W + x as usize] = 1;
                    }
                }
            }
        }
        let mut live_cells = Vec::new();
        for k in 0..N {
            if live[k] != 0 {
                live_cells.push(k);
            }
        }

        Self {
            lut,
            pow_lut,
            e1,
            e2,
            ls,
            sr,
            sg,
            sb,
            sf,
            scap,
            solid,
            static_cells,
            tr,
            tg,
            tb,
            rt,
            omega,
            sat,
            pa,
            pl,
            pu,
            pv,
            pz,
            ra,
            rcr,
            rcg,
            rcb,
            rz,
            rbin,
            rth,
            grains,
            live,
            live_cells,
            fr: vec![0.0f32; N],
            fg: vec![0.0f32; N],
            fb: vec![0.0f32; N],
            ff: vec![0.0f32; N],
            fc: vec![0.0f32; N],
        }
    }

    #[inline]
    fn sample(a: &[f32], u: f32, vy: f32) -> f32 {
        let fx = u.rem_euclid(1.0) * TW as f32;
        let x0 = fx.floor() as usize;
        let ax = fx - x0 as f32;
        let x1 = (x0 + 1) % TW;
        let y0 = (vy.floor() as i32).clamp(0, TH as i32 - 2) as usize;
        let ay = clamp01(vy - y0 as f32);
        let a0 = a[y0 * TW + x0];
        let b0 = a[y0 * TW + x1];
        let c0 = a[y0 * TW + TW + x0];
        let d0 = a[y0 * TW + TW + x1];
        a0 + (b0 - a0) * ax + (c0 - a0) * ay + (a0 - b0 - c0 + d0) * ax * ay
    }

    pub fn render(&mut self, t: f32, cells: &mut [u8]) {
        cells[..N * 4].copy_from_slice(&self.static_cells);
        for &k in &self.live_cells {
            self.fr[k] = self.sr[k];
            self.fg[k] = self.sg[k];
            self.fb[k] = self.sb[k];
            self.ff[k] = self.sf[k];
            self.fc[k] = self.scap[k];
        }

        let ang = 1.9 + (t / MOON_T) * TAU;
        let (sa_raw, ca_raw) = fast_sin_cos(ang);
        let ca = ca_raw * MOON_R;
        let sa = sa_raw * MOON_R;
        let mx = ca * self.e1[0] + sa * self.e2[0];
        let my = ca * self.e1[1] + sa * self.e2[1];
        let mz = ca * self.e1[2] + sa * self.e2[2];
        let msx = SC_X + mx * SR;
        let msy = SC_Y - my * SR;

        let moon_at = |k: usize| -> f32 {
            let x = ((k % W) as f32 + 0.5) * INV_S;
            let r = ((k / W) as f32 + 0.5) * INV_S;
            let d = (x - msx).hypot(r - msy);
            smooth(1.9, 1.2, d)
        };
        let moon_lit = |k: usize| -> f32 {
            let x = ((k % W) as f32 + 0.5) * INV_S;
            let r = ((k / W) as f32 + 0.5) * INV_S;
            0.35 + 0.65 * smooth(-0.4, 0.6, ((x - msx) * self.ls[0] - (r - msy) * self.ls[1]) / 1.4)
        };

        let spin = t * 0.0025;
        for idx in 0..self.sat.len() {
            let k = self.sat[idx];
            let m = moon_at(k);
            let mz_behind = mz < self.pz[k] && self.pa[k] > 0.5;
            if m > 0.0 && !mz_behind && (self.ra[k] == 0.0 || mz < self.rz[k]) {
                let ml = moon_lit(k);
                self.fr[k] = mix(self.fr[k], 0.82 * ml, m);
                self.fg[k] = mix(self.fg[k], 0.8 * ml, m);
                self.fb[k] = mix(self.fb[k], 0.76 * ml, m);
            }
            let ring_over = self.ra[k] > 0.0 && (self.pa[k] == 0.0 || self.rz[k] > self.pz[k] - 1e-3);
            let draw_ring = |fr: &mut [f32], fg: &mut [f32], fb: &mut [f32], fc: &mut [f32]| {
                let b = self.rbin[k] as usize;
                let th = ((self.rth[k] - self.omega[b] * t) / TAU).rem_euclid(1.0) * TB as f32;
                let j0 = th as usize;
                let j1 = (j0 + 1) % TB;
                let aj = th - j0 as f32;
                let mut s = self.rt[b * TB + j0] * (1.0 - aj) + self.rt[b * TB + j1] * aj;
                let sp_raw = (self.rth[k] - 0.4 - t * 0.016) / TAU;
                let sp = (sp_raw - (sp_raw * 2.0).round() / 2.0).abs();
                let rr = R0 + ((R1 - R0) * b as f32) / RB as f32;
                let spd = sp * (1.0 / 0.012);
                s *= 1.0 - 0.3 * fast_exp(-spd * spd) * smooth(1.6, 1.7, rr) * smooth(1.92, 1.82, rr);
                let a = self.ra[k];
                fr[k] = fr[k] * (1.0 - a) + self.rcr[k] * s;
                fg[k] = fg[k] * (1.0 - a) + self.rcg[k] * s;
                fb[k] = fb[k] * (1.0 - a) + self.rcb[k] * s;
                fc[k] = 1.0;
            };
            if self.ra[k] > 0.0 && !ring_over {
                draw_ring(&mut self.fr, &mut self.fg, &mut self.fb, &mut self.fc);
            }
            if self.pa[k] > 0.0 {
                let u = self.pu[k] + spin;
                let v = self.pv[k];
                let l = self.pl[k];
                let c = self.pa[k];
                self.fr[k] = mix(self.fr[k], Self::sample(&self.tr, u, v) * l, c);
                self.fg[k] = mix(self.fg[k], Self::sample(&self.tg, u, v) * l, c);
                self.fb[k] = mix(self.fb[k], Self::sample(&self.tb, u, v) * l, c);
                self.ff[k] = 0.1 * l.min(1.0) * c;
                self.fc[k] = 0.35 + 0.7 * clamp01(self.fr[k].max(self.fg[k]).max(self.fb[k]));
            }
            if ring_over {
                draw_ring(&mut self.fr, &mut self.fg, &mut self.fb, &mut self.fc);
            }
            let z_front = (if self.pa[k] > 0.5 { self.pz[k] } else { -9.0 })
                .max(if self.ra[k] > 0.0 { self.rz[k] } else { -9.0 });
            if m > 0.0 && mz > z_front {
                let ml = moon_lit(k);
                self.fr[k] = mix(self.fr[k], 0.82 * ml, m);
                self.fg[k] = mix(self.fg[k], 0.8 * ml, m);
                self.fb[k] = mix(self.fb[k], 0.76 * ml, m);
            }
        }

        let mr0 = ((msy - 2.0) * SCALE).floor().max(0.0) as usize;
        let mr1 = (((msy + 2.0) * SCALE).ceil() as usize).min(HZ);
        let mx0 = ((msx - 2.0) * SCALE).floor().max(0.0) as usize;
        let mx1 = (((msx + 2.0) * SCALE).ceil() as usize).min(W - 1);
        for r in mr0..=mr1 {
            for x in mx0..=mx1 {
                let k = r * W + x;
                if self.solid[k] != 0 || self.pa[k] > 0.0 || self.ra[k] > 0.0 {
                    continue;
                }
                let m = moon_at(k);
                if m > 0.0 {
                    let ml = moon_lit(k);
                    self.fr[k] = mix(self.fr[k], 0.82 * ml, m);
                    self.fg[k] = mix(self.fg[k], 0.8 * ml, m);
                    self.fb[k] = mix(self.fb[k], 0.76 * ml, m);
                    self.fc[k] = 1.0;
                }
            }
        }

        for (p, &(bx, by, ph, sp, pb)) in PLUMES.iter().enumerate() {
            let fs = pb * (0.55 + 1.3 * fast_exp(-(bx - SUN_X).abs() / 25.0));
            let r0 = ((by as f32 - ph as f32 - 8.0) * SCALE).floor().max(0.0) as usize;
            let r1 = ((by as f32 * SCALE).ceil() as usize).min(H);
            for r in r0..r1 {
                let y = (r as f32 + 0.5) * INV_S;
                if y >= by as f32 {
                    continue;
                }
                let h = by as f32 - y;
                let w = 0.7 + h * sp * 1.4;
                let hw = (w * 2.2).ceil();
                let x0 = ((bx - hw) * SCALE).floor().max(0.0) as usize;
                let x1 = (((bx + hw) * SCALE).ceil() as usize).min(W - 1);
                let row_env = (3.0 / (w + 2.0))
                    * smooth(ph as f32 * 1.2, ph as f32 * 0.25, h)
                    * smooth(0.0, 5.0, h)
                    * fs
                    * 0.55;
                let inv_w = 1.0 / w;
                let ry_n = (h - t * 1.3) * 0.11;
                let p9 = p as f32 * 9.0;
                for x in x0..=x1 {
                    let k = r * W + x;
                    let dx = (x as f32 + 0.5) * INV_S - bx;
                    let dxw = dx * inv_w;
                    let fan = fast_exp(-dxw * dxw);
                    let rise = noise(dx * 0.22 + p9, ry_n);
                    let mut d = fan * row_env * (0.5 + 0.8 * rise);
                    d = (d - 0.03).max(0.0);
                    self.fr[k] += d * 0.72;
                    self.fg[k] += d * 0.86;
                    self.fb[k] += d;
                    if d > 0.05 {
                        self.fc[k] = 1.0;
                        self.ff[k] = self.ff[k].max(0.12 * smooth(0.05, 0.3, d));
                    }
                }
            }
            for gr in &self.grains[p] {
                let age = (t / gr.life + gr.phase).rem_euclid(1.0) * gr.life;
                let gx = bx + gr.vx * age;
                let gy = by as f32 - gr.vy * age + gr.g * age * age;
                if gy >= by as f32 {
                    continue;
                }
                let x = (gx * SCALE).floor() as i32;
                let r = (gy * SCALE).floor() as i32;
                if x < 0 || x >= W as i32 || r < 0 {
                    continue;
                }
                let k = r as usize * W + x as usize;
                if self.live[k] == 0 {
                    continue;
                }
                let v = (1.0 - age / gr.life) * (0.55 + 0.45 * fast_sin(t * 3.0 + gr.tw)) * fs * 0.7;
                self.fr[k] += v * 0.85;
                self.fg[k] += v * 0.93;
                self.fb[k] += v;
                self.fc[k] = 1.0;
            }
        }

        let breathe = 1.0 + 0.12 * fast_sin(t * 0.9);
        let inv_8b = 1.0 / (8.0 * breathe);
        let inv_4b = 1.0 / (4.0 * breathe);
        let sr0 = ((SUN_Y - 14.0) * SCALE).floor().max(0.0) as usize;
        let sr1 = (((SUN_Y + 14.0) * SCALE).ceil() as usize).min(H - 1);
        let sx0 = ((SUN_X - 26.0) * SCALE).floor().max(0.0) as usize;
        let sx1 = (((SUN_X + 26.0) * SCALE).ceil() as usize).min(W - 1);
        for r in sr0..=sr1 {
            let y = (r as f32 + 0.5) * INV_S;
            let dy = y - SUN_Y;
            let dy_exp1 = fast_exp(-dy * dy * 2.0);
            let dy_exp2 = fast_exp(-dy.abs() * inv_4b) * 0.9;
            for x in sx0..=sx1 {
                let k = r * W + x;
                let dx = (x as f32 + 0.5) * INV_S - SUN_X;
                let d = dx.hypot(dy);
                let mut g = if d < 1.6 {
                    3.0
                } else {
                    fast_exp(-d * 0.5) * 1.4
                        + fast_exp(-d * 0.125) * 0.2
                        + dy_exp1 * fast_exp(-dx.abs() * inv_8b) * 1.1
                        + fast_exp(-dx * dx * 2.0) * dy_exp2
                };
                if self.solid[k] != 0 {
                    g *= 0.4;
                }
                self.fr[k] += g;
                self.fg[k] += g * 0.96;
                self.fb[k] += g * 0.86;
                if g > 0.08 {
                    self.fc[k] = 1.0;
                }
            }
        }

        for &(bx, br, s, p) in &BRIGHT {
            let v = s * (0.8 + 0.2 * fast_sin((t / p) * TAU + hash(bx as i32, br as i32) * 6.28));
            let x = (bx as f32 * SCALE + 0.5).floor() as usize;
            let r = (br as f32 * SCALE + 0.5).floor() as usize;
            let k = r * W + x;
            if self.pa[k] > 0.0 || self.ra[k] > 0.0 {
                continue;
            }
            self.fr[k] = self.fr[k].max(v * 0.95);
            self.fg[k] = self.fg[k].max(v * 0.97);
            self.fb[k] = self.fb[k].max(v);
            for o in [k - 1, k + 1, k - W, k + W] {
                self.fr[o] += v * 0.16;
                self.fg[o] += v * 0.17;
                self.fb[o] += v * 0.2;
            }
        }

        for &k in &self.live_cells {
            dot_cell(&mut cells[..N * 4], &self.lut, &self.pow_lut, k, self.fr[k], self.fg[k], self.fb[k], self.ff[k], self.fc[k]);
        }
    }
}
