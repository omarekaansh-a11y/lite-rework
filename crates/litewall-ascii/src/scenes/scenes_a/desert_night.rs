use super::common::{
    clamp01, fast_pow075, fast_pow092, fast_sin, hash, mix, noise, noise2, smooth, PaletteLut,
    BAYER, COVER, H, INV_S, N, SCALE, W,
};

const PALETTE: [[u8; 3]; 43] = [
    [0x0a, 0x10, 0x24], [0x10, 0x18, 0x30], [0x16, 0x21, 0x3f], [0x1e, 0x2b, 0x50],
    [0x28, 0x38, 0x64], [0x34, 0x47, 0x7a], [0x45, 0x59, 0x8f], [0x5a, 0x6f, 0xa6],
    [0x74, 0x88, 0xbd], [0x93, 0xa5, 0xd2], [0xb6, 0xc3, 0xe4], [0xd8, 0xe0, 0xf2],
    [0xf4, 0xf6, 0xfb],
    [0xff, 0xf3, 0xdc], [0xff, 0xe2, 0xb4], [0xf5, 0xc9, 0x8e], [0xe2, 0xa8, 0x6e],
    [0xc4, 0x86, 0x4f], [0x9c, 0x64, 0x40], [0x74, 0x49, 0x2f],
    [0x2a, 0x22, 0x30], [0x3d, 0x2f, 0x3a], [0x56, 0x40, 0x4a], [0x73, 0x53, 0x58],
    [0x94, 0x6a, 0x62], [0xb6, 0x83, 0x6c],
    [0x4a, 0x3b, 0x48], [0x6b, 0x55, 0x62], [0x8a, 0x6f, 0x7a], [0xa8, 0x85, 0x90],
    [0xc9, 0xa3, 0xa3], [0xe2, 0xbf, 0xb4],
    [0x2a, 0x24, 0x48], [0x3d, 0x34, 0x66], [0x57, 0x49, 0x8a], [0x7a, 0x68, 0xa8],
    [0xff, 0xd8, 0xa8], [0xcf, 0xe0, 0xff], [0xa9, 0xc4, 0xff],
    [0xff, 0x9a, 0x52], [0xe0, 0x7a, 0x3e],
    [0x0d, 0x0f, 0x1a], [0x15, 0x18, 0x27],
];

const K: f32 = 0.62;
const HZ: f32 = 64.0;
const CAM: f32 = 6.0;
const HMAX: f32 = 16.0;
const TOWN_X: f32 = 30.0;
const TOWN_Y: f32 = 66.0;
const CORE_X: f32 = 152.0;
const CORE_Y: f32 = 38.0;
const ARC_X: f32 = 50.0;
const ARC_Y: f32 = 209.8;
const ARC_R: f32 = 199.8;
const ARC_S0: f32 = -1.035;
const ARC_S1: f32 = 0.8;
const ACACIA: usize = 150;

const SKY: u8 = 0;
const SAND: u8 = 1;
const TREE: u8 = 2;

#[inline(always)]
fn fbm_d(x: f32, y: f32, octaves: usize) -> f32 {
    let mut s = 0.0;
    let mut n = 0.0;
    let mut amp = 0.5;
    let mut f = 1.0;
    for i in 0..octaves {
        s += amp * noise(x * f + (i as f32) * 31.7, y * f);
        n += amp;
        amp *= 0.5;
        f *= 2.0;
    }
    s / n
}

#[inline(always)]
fn phase(x: f32, z: f32) -> f32 {
    let p = x * 0.9 + z * 0.42 + 26.0 * fbm_d(x * 0.014, z * 0.014, 3);
    let q = p / 19.0;
    q - q.floor()
}

#[inline(always)]
fn crest_x(z: f32) -> f32 {
    let k = clamp01((z - 22.0) / 52.0);
    -4.0 + 26.0 * k * k * (3.0 - 2.0 * k) + 5.0 * ((z - 22.0) * 0.09).sin()
}

#[inline(always)]
fn ridge(x: f32, z: f32) -> f32 {
    if z < 8.0 {
        return 0.0;
    }
    let hc = if z <= 74.0 {
        0.5 + 13.0 * clamp01((z - 12.0) / 62.0).powf(1.25)
    } else {
        13.5 * (1.0 - (z - 74.0) / 9.0)
    };
    let dx = x - crest_x(z);
    hc - if dx < 0.0 { -dx * 0.36 } else { dx * 0.8 }
}

#[inline(always)]
fn dunes(x: f32, z: f32) -> f32 {
    let u = phase(x, z);
    let prof = if u < 0.72 {
        (u / 0.72).powf(1.5)
    } else {
        ((1.0 - u) / 0.28).powf(0.75)
    };
    let rg = ridge(x, z);
    let amp = (1.0 + 4.5 * fbm_d(x * 0.008 + 5.0, z * 0.008, 2)) * (1.0 - 0.8 * smooth(-3.0, 3.0, rg));
    (prof * amp).max(rg) + 0.3 * fbm_d(x * 0.05, z * 0.05, 2)
}

fn march(u: f32, v: f32) -> f32 {
    let mut z = 3.0f32;
    let mut prev = z;
    let mut i = 0;
    while i < 300 && z < 600.0 {
        let y = CAM + v * z;
        if v > 0.0 && y > HMAX {
            return 0.0;
        }
        let gap = y - dunes(u * z, z);
        if gap < 0.0 {
            let mut a = prev;
            let mut b = z;
            for _ in 0..7 {
                let m = (a + b) * 0.5;
                if CAM + v * m - dunes(u * m, m) < 0.0 {
                    b = m;
                } else {
                    a = m;
                }
            }
            return b;
        }
        prev = z;
        z += (gap * 0.5).max(0.25) + z * 0.004;
        i += 1;
    }
    0.0
}

struct Star {
    k: usize,
    b: f32,
    tint: [f32; 3],
    rate: f32,
    ph: f32,
}

struct Lamp {
    k: usize,
    ph: f32,
    rate: f32,
}

fn meteor(n: i32) -> (f32, f32, f32, f32, f32, f32) {
    let start = if n == 0 {
        -0.35
    } else {
        7.0 * (n - 1) as f32 + 2.5 + hash(n, 71) * 2.5
    };
    let x0 = if n == 0 { 199.0 } else { 30.0 + hash(n, 72) * 140.0 };
    let y0 = if n == 0 { 4.0 } else { 4.0 + hash(n, 73) * 18.0 };
    let a = if n == 0 {
        2.65
    } else {
        (if x0 > 100.0 { 2.6 } else { 0.55 }) + (hash(n, 75) - 0.5) * 0.4
    };
    (start, x0, y0, a.cos(), a.sin(), 52.0 + hash(n, 76) * 30.0)
}

struct AirCell {
    k: usize,
    x_n: f32,
    y_n: f32,
    air: f32,
    base_r: f32,
    base_g: f32,
    base_b: f32,
    floor: f32,
    edge: f32,
    dith: f32,
}

struct CrestCell {
    k: usize,
    c: f32,
    rate: f32,
    phase: f32,
    base_r: f32,
    base_g: f32,
    base_b: f32,
    floor: f32,
    edge: f32,
    dith: f32,
}

struct StarCell {
    k: usize,
    b: f32,
    tint: [f32; 3],
    rate: f32,
    ph: f32,
    air: f32,
    x_n: f32,
    y_n: f32,
    base_r: f32,
    base_g: f32,
    base_b: f32,
    edge: f32,
    dith: f32,
}

struct LampCell {
    k: usize,
    rate: f32,
    ph: f32,
    edge: f32,
    dith: f32,
}

pub struct DesertNight {
    lut: PaletteLut,
    mat: Vec<u8>,
    k_r: Vec<f32>,
    k_g: Vec<f32>,
    k_b: Vec<f32>,
    floor0: Vec<f32>,
    dith: Vec<f32>,
    edge_r: [f32; H],
    static_cells: Vec<u8>,
    air_cells: Vec<AirCell>,
    crest_cells: Vec<CrestCell>,
    star_cells: Vec<StarCell>,
    lamp_cells: Vec<LampCell>,
}

impl DesertNight {
    pub fn new() -> Self {
        let unit = |v: [f32; 3]| -> [f32; 3] {
            let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            [v[0] / n, v[1] / n, v[2] / n]
        };
        let l_dir = unit([-0.8, 0.32, 0.5]);
        let g_dir = unit([0.6, 0.5, 0.4]);

        let mut mat = vec![SKY; N];
        let mut depth = vec![0.0f32; N];
        let mut s_r = vec![0.0f32; N];
        let mut s_g = vec![0.0f32; N];
        let mut s_b = vec![0.0f32; N];
        let mut crest = vec![0.0f32; N];
        let mut top = [H as i32; W];

        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            let v = ((HZ - y) / 100.0) * K;
            for x in 0..W {
                let lx = (x as f32 + 0.5) * INV_S;
                let u = ((lx - 100.0) / 100.0) * K;
                let z = march(u, v);
                if z == 0.0 {
                    continue;
                }
                let k = r * W + x;
                mat[k] = SAND;
                depth[k] = z;
                if (r as i32) < top[x] {
                    top[x] = r as i32;
                }
                let px = u * z;
                let py = CAM + v * z;
                let e = 0.2;
                let hx = (dunes(px + e, z) - dunes(px - e, z)) / (2.0 * e);
                let hz_v = (dunes(px, z + e) - dunes(px, z - e)) / (2.0 * e);
                let nl = (hx * hx + 1.0 + hz_v * hz_v).sqrt();
                let nx = -hx / nl;
                let ny = 1.0 / nl;
                let nz = -hz_v / nl;
                let mut lit = (nx * l_dir[0] + ny * l_dir[1] + nz * l_dir[2]).max(0.0);
                if lit > 0.0 {
                    let mut sh = 1.0f32;
                    let mut s = 0.6f32;
                    while s < 90.0 {
                        let qx = px + l_dir[0] * s;
                        let qy = py + l_dir[1] * s + 0.05;
                        let qz = z + l_dir[2] * s;
                        if qy > HMAX {
                            break;
                        }
                        sh = sh.min((qy - dunes(qx, qz)) / (0.08 * s));
                        if sh <= 0.0 {
                            break;
                        }
                        s += 0.5 + s * 0.05;
                    }
                    lit *= clamp01(sh);
                }
                lit = lit.powf(1.4).mul_add(1.45, 0.0).min(1.0);
                let ph = phase(px, z);
                let on_ridge = ridge(px, z) >= dunes(px, z) - 0.35;
                let dxc = px - crest_x(z);
                let fall = if on_ridge {
                    0.5 + 0.5 * (-dxc.abs() / 7.0).exp()
                } else {
                    0.55 + 0.45 * smooth(0.2, 0.72, ph)
                };
                let near = 0.72 + 0.28 * smooth(5.0, 25.0, z);
                let reach = (0.55 + 0.45 * (-(lx - TOWN_X).abs() / 90.0).exp()) * fall * near * smooth(300.0, 120.0, z);
                let fill = 0.045 * (nx * g_dir[0] + ny * g_dir[1] + nz * g_dir[2]).max(0.0);
                let ripple = (fbm_d(px * 0.6 + z * 0.2, z * 0.6, 2) - 0.5) * 0.05;
                let amb = (0.02 + 0.03 * ny + ripple) * near;
                let mut cr = amb * 0.7 + fill * 0.45 + lit * 1.0 * reach;
                let mut cg = amb * 0.62 + fill * 0.65 + lit * 0.63 * reach;
                let mut cb = amb * 1.35 + fill * 1.2 + lit * 0.53 * reach;
                if on_ridge && z < 76.0 && dxc > 0.0 {
                    let cell_w = z * K * 0.01;
                    let rim = smooth(2.2 * cell_w, 0.6 * cell_w, dxc) * smooth(10.0, 20.0, z);
                    cr += 0.1 * rim;
                    cg += 0.14 * rim;
                    cb += 0.24 * rim;
                }
                let haze = clamp01(1.0 - (-z / 260.0).exp()) * mix(0.7, 0.92, smooth(120.0, 300.0, z));
                let hg = (-(lx - TOWN_X).abs() / 40.0).exp() * 0.18;
                cr = mix(cr, 0.07 + hg, haze);
                cg = mix(cg, 0.085 + hg * 0.6, haze);
                cb = mix(cb, 0.15 + hg * 0.3, haze);
                s_r[k] = cr;
                s_g[k] = cg;
                s_b[k] = cb;
                let big = if ridge(px, z) > 0.5 && z < 76.0 { smooth(0.9, 0.0, dxc.abs()) } else { 0.0 };
                crest[k] = (smooth(0.07, 0.0, (ph - 0.72).abs()) * smooth(260.0, 30.0, z)).max(big) * (0.3 + 0.7 * smooth(0.0, 0.2, lit));
            }
        }

        let mut bark = vec![0.0f32; N];
        {
            let ac_col = (ACACIA as f32 * SCALE) as usize;
            let base = top[ac_col] as f32 * INV_S;
            let canopy_top = base - 16.0;
            let span = 17.0f32;
            let canopy = |x: i32, px: f32, py: f32| -> bool {
                let q = (px - ACACIA as f32) / span;
                if q.abs() > 1.08 {
                    return false;
                }
                let top_y = canopy_top + 0.4 + 2.6 * q * q + 1.3 * (noise(px * 0.3, 7.1) - 0.5);
                let bot_y = canopy_top
                    + 3.8
                    + 1.4 * (1.0 - q * q)
                    - 1.4 * smooth(0.8, 1.08, q.abs())
                    + 1.2 * (noise(px * 0.45, 3.3) - 0.5)
                    + if hash(x, 51) < 0.2 { 0.9 } else { 0.0 };
                py > top_y && py < bot_y
            };
            let fork = (ACACIA as f32 + 0.3, base - 5.0);
            let ct_f = canopy_top;
            let ac_f = ACACIA as f32;
            let limbs: [((f32, f32), (f32, f32), f32); 7] = [
                ((ac_f, base + 1.0), fork, 1.3),
                (fork, (ac_f - 9.0, ct_f + 3.0), 0.8),
                (fork, (ac_f + 1.5, ct_f + 2.0), 0.75),
                (fork, (ac_f + 10.0, ct_f + 3.2), 0.8),
                (fork, (ac_f - 4.0, ct_f + 2.6), 0.55),
                ((ac_f - 4.0, base - 9.0), (ac_f - 14.0, ct_f + 3.5), 0.55),
                ((ac_f + 3.0, base - 8.0), (ac_f + 15.0, ct_f + 3.6), 0.5),
            ];
            let r0 = ((canopy_top - 3.0) * SCALE).floor().max(0.0) as i32;
            let r1 = ((base + 1.0) * SCALE).ceil().min((H - 1) as f32) as i32;
            let x0 = ((ac_f - 26.0) * SCALE).floor().max(0.0) as i32;
            let x1 = ((ac_f + 26.0) * SCALE).ceil().min((W - 1) as f32) as i32;
            for r in r0..=r1 {
                let py = (r as f32 + 0.5) * INV_S;
                for x in x0..=x1 {
                    let px = (x as f32 + 0.5) * INV_S;
                    let mut on = canopy(x, px, py);
                    for &((ax, ay), (bx, by), w) in &limbs {
                        let lx = bx - ax;
                        let ly = by - ay;
                        let lt = clamp01(((px - ax) * lx + (py - ay) * ly) / (lx * lx + ly * ly));
                        let dx = px - (ax + lx * lt);
                        let dy = py - (ay + ly * lt);
                        let rad = w * (1.0 - 0.4 * lt);
                        if dx * dx + dy * dy < rad * rad {
                            on = true;
                        }
                    }
                    if on {
                        mat[r as usize * W + x as usize] = TREE;
                    }
                }
            }
            for r in 1..H {
                let py = (r as f32 + 0.5) * INV_S;
                for x in 0..W {
                    let k = r * W + x;
                    if mat[k] != TREE || mat[k - W] != SKY {
                        continue;
                    }
                    let dx = (x as f32 + 0.5) * INV_S - CORE_X;
                    let dy = (py - CORE_Y) * 1.3;
                    bark[k] = 0.25 + 0.75 * (-(dx * dx + dy * dy).sqrt() / 18.0).exp();
                }
            }
        }

        let mut lamps: Vec<Lamp> = Vec::new();
        for lx in (TOWN_X as i32 - 9)..=(TOWN_X as i32 + 9) {
            if lamps.len() >= 5 {
                break;
            }
            let x = (lx as f32 * SCALE).round() as i32;
            if x < 0 || x >= W as i32 {
                continue;
            }
            let r = top[x as usize];
            if r >= H as i32 || depth[r as usize * W + x as usize] < 140.0 || hash(lx, 91) > 0.45 {
                continue;
            }
            if lamps.iter().any(|l| ((l.k % W) as i32 - x).abs() < 3) {
                continue;
            }
            lamps.push(Lamp {
                k: r as usize * W + x as usize,
                ph: hash(lx, 92) * 6.28,
                rate: 0.7 + hash(lx, 93) * 1.4,
            });
        }

        let mut k_r = vec![0.0f32; N];
        let mut k_g = vec![0.0f32; N];
        let mut k_b = vec![0.0f32; N];
        let mut air = vec![0.0f32; N];
        let mut band = vec![0.0f32; N];
        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..W {
                let k = r * W + x;
                let xf = (x as f32 + 0.5) * INV_S;
                let v = clamp01(y / HZ);
                let mut cr = 0.02 + 0.03 * v * v;
                let mut cg = 0.035 + 0.045 * v * v;
                let mut cb = 0.1 + 0.08 * v * v;
                let tx = xf - TOWN_X;
                let ty = (y - TOWN_Y) * 1.9;
                let td = (tx * tx + ty * ty).sqrt();
                let glow = (-td / 16.0).exp() * 0.4 + (-td / 60.0).exp() * 0.22;
                let cool = 1.0 - 0.85 * clamp01((-td / 22.0).exp() * 1.5);
                cr = cr * cool + glow;
                cg = cg * cool + glow * 0.5;
                cb = cb * cool + glow * 0.16;
                let along = 0.72 + 0.5 * fbm_d(xf * 0.025 + 3.0, y * 0.04, 2);
                air[k] = smooth(0.3, 0.94, v).powi(3) * (1.0 - 0.3 * smooth(0.92, 1.02, v)) * 0.32 * cool * along;

                let ax = xf - ARC_X;
                let ay = y - ARC_Y;
                let d = (ax * ax + ay * ay).sqrt() - ARC_R;
                let s_raw = (ARC_S0 - ay.atan2(ax)) / ARC_S1;
                let s = clamp01(s_raw);
                let end = if s_raw < 0.0 { (-((s_raw / 0.05).powi(2))).exp() } else { 1.0 };
                let lane_end = if s_raw < 0.0 { (-((s_raw / 0.11).powi(2))).exp() } else { 1.0 };
                let w = 9.0 + 8.0 * (1.0 - s).powf(1.4);
                let lane0 = (noise(s * 9.0, 3.3) - 0.5) * w * 0.5 * smooth(0.0, 0.25, s);
                let mut b = (-((d / w).powi(2))).exp();
                let clump = fbm_d(xf * 0.09, y * 0.09, 4);
                b *= 0.35 + 1.1 * smooth(0.3, 0.75, clump);
                b *= (0.55 + 0.55 * (1.0 - s)) * end;
                let cx = xf - CORE_X;
                let cy = (y - CORE_Y) * 1.3;
                let cd = (cx * cx + cy * cy).sqrt();
                let core = (-cd / 6.0).exp() * 0.5 + (-cd / 22.0).exp() * 0.25;
                b += core;
                let near_core = (-cd / 16.0).exp();
                let lane = (-(((d - lane0) / (w * 0.12)).powi(2))).exp()
                    * mix((0.55 + 0.6 * fbm_d(xf * 0.12, y * 0.12, 3)) * (0.55 + 0.45 * (1.0 - s)), 1.0, near_core)
                    * lane_end;
                let fil = smooth(0.58, 0.78, fbm_d(xf * 0.16 + 9.0, y * 0.16, 3)) * 0.6;
                b *= clamp01(1.0 - mix(0.92, 0.97, near_core) * lane) * (1.0 - fil * (-((d / (w * 1.3)).powi(2))).exp());
                band[k] = (-((d / (w * 1.2)).powi(2))).exp() * end + core;
                let warm = clamp01((-cd / 26.0).exp() * 1.2 + (1.0 - s) * 0.25);
                cr += b * mix(0.62, 1.0, warm) * 0.75;
                cg += b * mix(0.68, 0.9, warm) * 0.75;
                cb += b * mix(0.95, 0.74, warm) * 0.75;
                k_r[k] = cr;
                k_g[k] = cg;
                k_b[k] = cb;
            }
        }

        let mut dith = vec![0.0f32; N];
        let mut floor0 = vec![0.0f32; N];
        for r in 0..H {
            for x in 0..W {
                let k = r * W + x;
                let bay = BAYER[(r & 3) * 4 + (x & 3)];
                if mat[k] == SKY {
                    let inb = clamp01(band[k]);
                    let soft = inb.max(clamp01(air[k] / 0.2));
                    let rnd = (hash((x * 3 + 1) as i32, (r * 5 + 2) as i32) - 0.5) * mix(0.6, 0.94, soft);
                    dith[k] = mix(rnd, bay, 0.5 * soft);
                    floor0[k] = 0.1 * inb;
                } else {
                    dith[k] = bay;
                    floor0[k] = if mat[k] == SAND { 0.02 } else { 0.0 };
                }
            }
        }

        let mut stars = Vec::new();
        for r in 0..((HZ * SCALE) as usize + 3) {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..W {
                let k = r * W + x;
                if mat[k] != SKY {
                    continue;
                }
                let p = 0.015 + 0.12 * clamp01(band[k]);
                if hash((x * 7 + 3) as i32, (r * 13 + 1) as i32) > p {
                    continue;
                }
                let m = hash((x * 5 + 1) as i32, (r * 3 + 7) as i32).powi(12);
                let bright = (0.2 + 0.95 * m) * smooth(HZ + 1.0, HZ - 6.0, y);
                let c = hash((x * 11) as i32, (r * 17 + 5) as i32);
                let tint = if c < 0.2 {
                    [0.78, 0.86, 1.0]
                } else if c < 0.9 {
                    [1.0, 1.0, 1.0]
                } else {
                    [1.0, 0.82, 0.6]
                };
                stars.push(Star {
                    k,
                    b: bright,
                    tint,
                    rate: 1.5 + hash(x as i32, (r * 9) as i32) * 4.0,
                    ph: hash(r as i32, (x * 3) as i32) * 6.28,
                });
            }
        }

        let lut = PaletteLut::new(&PALETTE);
        let mut edge_r = [1.0f32; H];
        for r in 0..H {
            edge_r[r] = smooth(101.0, 88.0, (r as f32 + 0.5) * INV_S);
        }

        let mut static_cells = vec![255u8; N * 4];
        let mut crest_cells = Vec::new();
        for k in 0..N {
            let r = k / W;
            let edge = edge_r[r];
            let m = mat[k];
            let (cr, cg, cbl, fl) = if m == SAND {
                let c = crest[k];
                if c > 0.0 {
                    let h = hash(k as i32, 5);
                    crest_cells.push(CrestCell {
                        k,
                        c,
                        rate: 0.8 + 2.2 * h,
                        phase: h * 40.0,
                        base_r: s_r[k],
                        base_g: s_g[k],
                        base_b: s_b[k],
                        floor: floor0[k],
                        edge,
                        dith: dith[k],
                    });
                }
                (s_r[k], s_g[k], s_b[k], floor0[k])
            } else if m == TREE {
                let e = bark[k];
                (e * 0.42, e * 0.3, e * 0.2, if e > 0.0 { 0.1 } else { 0.0 })
            } else {
                (k_r[k], k_g[k], k_b[k], floor0[k])
            };
            let is_sky = m == SKY;
            Self::write_desert_cell(&lut, &mut static_cells, k, cr, cg, cbl, fl, edge, dith[k], is_sky);
        }

        let air0 = (HZ * 0.3 * SCALE).floor() as usize;
        let air1 = ((HZ * SCALE) as usize + 3).min(H);
        let mut air_cells = Vec::new();
        for r in air0..air1 {
            let y = (r as f32 + 0.5) * INV_S;
            let y_n = y * 0.08;
            let edge = edge_r[r];
            for x in 0..W {
                let k = r * W + x;
                if mat[k] == SKY && air[k] > 0.0 {
                    air_cells.push(AirCell {
                        k,
                        x_n: (x as f32 + 0.5) * INV_S,
                        y_n,
                        air: air[k],
                        base_r: k_r[k],
                        base_g: k_g[k],
                        base_b: k_b[k],
                        floor: floor0[k],
                        edge,
                        dith: dith[k],
                    });
                }
            }
        }

        let mut star_cells = Vec::with_capacity(stars.len());
        for s in stars {
            let r = s.k / W;
            let x = s.k % W;
            let y = (r as f32 + 0.5) * INV_S;
            let has_air = r >= air0 && r < air1 && air[s.k] > 0.0;
            star_cells.push(StarCell {
                k: s.k,
                b: s.b,
                tint: s.tint,
                rate: s.rate,
                ph: s.ph,
                air: if has_air { air[s.k] } else { 0.0 },
                x_n: (x as f32 + 0.5) * INV_S,
                y_n: y * 0.08,
                base_r: k_r[s.k],
                base_g: k_g[s.k],
                base_b: k_b[s.k],
                edge: edge_r[r],
                dith: dith[s.k],
            });
        }

        let mut lamp_cells = Vec::with_capacity(lamps.len());
        for l in lamps {
            let r = l.k / W;
            lamp_cells.push(LampCell {
                k: l.k,
                rate: l.rate,
                ph: l.ph,
                edge: edge_r[r],
                dith: dith[l.k],
            });
        }

        Self {
            lut,
            mat,
            k_r,
            k_g,
            k_b,
            floor0,
            dith,
            edge_r,
            static_cells,
            air_cells,
            crest_cells,
            star_cells,
            lamp_cells,
        }
    }

    #[inline(always)]
    fn write_desert_cell(
        lut: &PaletteLut,
        cells: &mut [u8],
        k: usize,
        cr: f32,
        cg: f32,
        cbl: f32,
        fl: f32,
        edge: f32,
        dith: f32,
        is_sky: bool,
    ) {
        let peak = cr.max(cg).max(cbl).max(1e-4);
        let p = if is_sky { fast_pow092(peak) } else { fast_pow075(peak) };
        let level = clamp01(fl + (1.0 - fl) * p) * edge;
        let step = ((level * 3.0 + dith).round() as i32).clamp(0, 3) as usize;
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
                let [pr, pg, pb] = lut.nearest_rgb(cr * s, cg * s, cbl * s);
                *cells.get_unchecked_mut(off) = (step - 1) as u8;
                *cells.get_unchecked_mut(off + 1) = pr;
                *cells.get_unchecked_mut(off + 2) = pg;
                *cells.get_unchecked_mut(off + 3) = pb;
            }
        }
    }

    pub fn render(&mut self, t: f32, cells: &mut [u8]) {
        cells.copy_from_slice(&self.static_cells);

        let t03 = t * 0.3;
        for ac in &self.air_cells {
            let a = ac.air * (0.86 + 0.28 * noise2((ac.x_n - t03) * 0.03, ac.y_n));
            let cr = ac.base_r + a * 0.3;
            let cg = ac.base_g + a * 0.5;
            let cbl = ac.base_b + a * 1.2;
            Self::write_desert_cell(&self.lut, cells, ac.k, cr, cg, cbl, ac.floor, ac.edge, ac.dith, true);
        }

        for cc in &self.crest_cells {
            let s = fast_sin(t * cc.rate + cc.phase).max(0.0);
            let s2 = s * s;
            let s4 = s2 * s2;
            let g = cc.c * (s4 * s4) * 0.5;
            let cr = cc.base_r + g;
            let cg = cc.base_g + g * 0.85;
            let cbl = cc.base_b + g * 0.7;
            Self::write_desert_cell(&self.lut, cells, cc.k, cr, cg, cbl, cc.floor, cc.edge, cc.dith, false);
        }

        for s in &self.star_cells {
            let tw = if s.b > 0.35 {
                0.72 + 0.28 * fast_sin(t * s.rate + s.ph)
            } else {
                0.6 + 0.4 * fast_sin(t * s.rate + s.ph)
            };
            let v = s.b * tw;
            let mut cr = s.base_r + v * s.tint[0];
            let mut cg = s.base_g + v * s.tint[1];
            let mut cbl = s.base_b + v * s.tint[2];
            if s.air > 0.0 {
                let a = s.air * (0.86 + 0.28 * noise2((s.x_n - t03) * 0.03, s.y_n));
                cr += a * 0.3;
                cg += a * 0.5;
                cbl += a * 1.2;
            }
            Self::write_desert_cell(&self.lut, cells, s.k, cr, cg, cbl, 0.28, s.edge, s.dith, true);
        }

        for l in &self.lamp_cells {
            let g = 0.42 + 0.14 * fast_sin(t * l.rate + l.ph) * fast_sin(t * l.rate * 2.3 + l.ph * 3.0);
            Self::write_desert_cell(&self.lut, cells, l.k, g, 0.85 * g, 0.66 * g, 0.12, l.edge, l.dith, false);
        }

        let n = ((t - 2.5) / 7.0).floor() as i32 + 1;
        for i in (n - 1).max(0)..=(n + 1) {
            let (start, x0, y0, dx, dy, speed) = meteor(i);
            let age = t - start;
            if age < 0.0 || age > 0.9 {
                continue;
            }
            let fade_in = smooth(0.0, 0.12, age);
            let fade_out = smooth(0.9, 0.6, age);
            let hx = x0 + dx * speed * age;
            let hy = y0 + dy * speed * age * 0.75;
            let len = (speed * age).min(28.0);
            let steps = (len * 2.0 * SCALE) as i32;
            for j in 0..steps {
                let f = j as f32 / steps as f32;
                let px = ((hx - dx * f * len) * SCALE).round() as isize;
                let py = ((hy - dy * f * len * 0.75) * SCALE).round() as isize;
                if px < 0 || px >= W as isize || py < 0 || py >= H as isize {
                    continue;
                }
                let k = py as usize * W + px as usize;
                if self.mat[k] != SKY {
                    continue;
                }
                let s = (1.0 - f) * fade_in * fade_out * 1.25;
                let cr = self.k_r[k].max(s * 0.9);
                let cg = self.k_g[k].max(s * 0.96);
                let cbl = self.k_b[k].max(s);
                let fl = self.floor0[k].max(if s > 0.12 { 0.4 } else { 0.0 });
                Self::write_desert_cell(&self.lut, cells, k, cr, cg, cbl, fl, self.edge_r[py as usize], self.dith[k], true);
            }
        }
    }
}
