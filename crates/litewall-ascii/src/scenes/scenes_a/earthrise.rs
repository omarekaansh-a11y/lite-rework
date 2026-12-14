use super::common::{
    clamp01, fast_cos, fast_exp_neg, fast_pow085, fast_sin, fbm_p, hash, mix, noise_p, smooth,
    PaletteLut, BAYER, COVER, H, INV_S, N, SCALE, W,
};

const PALETTE: [[u8; 3]; 38] = [
    [0x18, 0x18, 0x1b], [0x23, 0x23, 0x26], [0x30, 0x30, 0x33], [0x41, 0x41, 0x43],
    [0x55, 0x55, 0x56], [0x6b, 0x6a, 0x69], [0x83, 0x81, 0x7d], [0x9c, 0x99, 0x93],
    [0xb6, 0xb2, 0xaa], [0xcf, 0xca, 0xc1], [0xe6, 0xe1, 0xd8], [0xf7, 0xf4, 0xee],
    [0x0c, 0x11, 0x20], [0x13, 0x1a, 0x2e], [0x1b, 0x25, 0x40], [0x26, 0x2f, 0x4a],
    [0xdf, 0xe9, 0xff],
    [0x0a, 0x22, 0x59], [0x0f, 0x2f, 0x72], [0x15, 0x40, 0x8c], [0x1d, 0x53, 0xa6],
    [0x2a, 0x69, 0xbf], [0x43, 0x86, 0xd3], [0x6e, 0xae, 0xea], [0xa8, 0xd3, 0xf6],
    [0xe8, 0xf0, 0xfa], [0xc2, 0xd0, 0xe3], [0x8b, 0x9f, 0xbc],
    [0x2f, 0x4a, 0x26], [0x3b, 0x5a, 0x2c], [0x5b, 0x72, 0x38], [0x7a, 0x91, 0x50],
    [0x77, 0x78, 0x3f], [0x8f, 0x85, 0x50], [0xa8, 0x95, 0x5e], [0x6b, 0x56, 0x34],
    [0xb9, 0x77, 0x4a], [0x8a, 0x48, 0x38],
];

const EYE: f32 = 37.0;
const F: f32 = 112.0;
const CAM_H: f32 = 20.0;
const RM: f32 = 1500.0;
const ZMAX: f32 = 520.0;
const EC_X: f32 = 141.0;
const EC_Y: f32 = 32.0;
const ER: f32 = 22.0;
const LON0: f32 = 3.5;
const RISE: f32 = 5.0;
const RISE_T: f32 = 150.0;
const TW: usize = 192;
const TH: usize = 96;

#[inline(always)]
fn bowl(q: f32, r: f32) -> f32 {
    let rim = (q - 1.0) / 0.25;
    r * ((if q < 1.0 { -0.36 * (1.0 - q * q) } else { 0.0 }) + 0.14 * (-rim * rim).exp())
}

fn craters(x: f32, z: f32, cell: f32, salt: i32, r0: f32, r1: f32, p: f32) -> f32 {
    let ci = (x / cell).floor() as i32;
    let cj = (z / cell).floor() as i32;
    let mut h = 0.0;
    for j in (cj - 1)..=(cj + 1) {
        for i in (ci - 1)..=(ci + 1) {
            if hash(i + salt, j - salt) > p {
                continue;
            }
            let cx = (i as f32 + hash(i, j + salt * 3)) * cell;
            let cz = (j as f32 + hash(i + salt * 5, j)) * cell;
            let e = hash(j + salt, i - salt * 7);
            let r = cell * (r0 + (r1 - r0) * e * e);
            let dx = x - cx;
            let dz = z - cz;
            let d2 = dx * dx + dz * dz;
            if d2 > 4.0 * r * r {
                continue;
            }
            h += bowl(d2.sqrt() / r, r) * 0.95;
        }
    }
    h
}

fn height(x: f32, z: f32) -> f32 {
    let mut h = 6.0 * fbm_p(x * 0.006 + 50.0, z * 0.006 + 50.0, 3, 0.0)
        + 0.6 * fbm_p(x * 0.04, z * 0.04, 2, 0.0);
    if z > 150.0 {
        let lift = smooth(150.0, 300.0, z);
        let m = 1.0 - (2.0 * fbm_p(x * 0.006 + 7.0, z * 0.006, 4, 0.0) - 1.0).abs();
        h += lift * (28.0 * (-((x + 260.0) / 230.0).powi(2)).exp() + 45.0 * (m * m - 0.35));
        let ridge = (-((z - 205.0) / 20.0).powi(2)).exp() * (-((x + 140.0) / 130.0).powi(2)).exp();
        h += ridge * 22.0 * (0.35 + fbm_p(x * 0.018 + 3.0, z * 0.01, 3, 0.0));
    }
    if z > 90.0 {
        h += craters(x, z, 110.0, 11, 0.14, 0.34, 0.55) * smooth(90.0, 150.0, z);
    }
    if z < 300.0 {
        h += craters(x, z, 34.0, 23, 0.12, 0.36, 0.85);
    }
    if z < 170.0 {
        h += craters(x, z, 10.0, 37, 0.12, 0.34, 0.85) * smooth(170.0, 110.0, z);
    }
    {
        let dx = x + 24.0;
        let dz = z - 58.0;
        let q = (dx * dx + dz * dz).sqrt() / 16.0;
        if q < 2.0 {
            h += bowl(q, 16.0);
        }
    }
    if z < 90.0 {
        let c = 5.0f32;
        let ci = (x / c).floor() as i32;
        let cj = (z / c).floor() as i32;
        if hash(ci + 91, cj) < 0.14 {
            let bx = (ci as f32 + 0.2 + 0.6 * hash(ci, cj + 92)) * c;
            let bz = (cj as f32 + 0.2 + 0.6 * hash(ci + 93, cj)) * c;
            let br = 0.3 + 0.5 * hash(ci + 94, cj + 95).powi(2);
            let d2 = ((x - bx).powi(2) + (z - bz).powi(2)) / (br * br);
            if d2 < 4.0 {
                h += br * 0.9 * (-d2 * 1.4).exp();
            }
        }
        let rocks: [(f32, f32, f32); 6] = [
            (30.0, 50.0, 2.4), (62.0, 63.0, 1.8), (12.0, 70.0, 1.3),
            (-4.0, 45.0, 1.2), (90.0, 55.0, 1.6), (46.0, 90.0, 1.4),
        ];
        for &(bx, bz, br) in &rocks {
            let d2 = ((x - bx).powi(2) + (z - bz).powi(2)) / (br * br);
            if d2 < 1.0 {
                h += br * (0.85 + 0.3 * noise_p(x * 1.3, z * 1.3, 0)) * (1.0 - d2).sqrt();
            }
        }
    }
    h
}

#[inline(always)]
fn fast_asin(x: f32) -> f32 {
    let ax = x.abs();
    let r = (1.0 - ax).max(0.0).sqrt();
    let p = 1.5707288 + ax * (-0.2121144 + ax * (0.0742610 - ax * 0.0187293));
    let res = core::f32::consts::FRAC_PI_2 - r * p;
    if x < 0.0 { -res } else { res }
}

#[inline(always)]
fn fast_atan2(y: f32, x: f32) -> f32 {
    let ax = x.abs();
    let ay = y.abs();
    let mx = ax.max(ay);
    if mx == 0.0 {
        return 0.0;
    }
    let mn = ax.min(ay);
    let a = mn / mx;
    let s = a * a;
    let mut r = ((-0.0464964749 * s + 0.15931422) * s - 0.327622764) * s * a + a;
    if ay > ax {
        r = core::f32::consts::FRAC_PI_2 - r;
    }
    if x < 0.0 {
        r = core::f32::consts::PI - r;
    }
    if y < 0.0 { -r } else { r }
}

struct BoxCell {
    k: usize,
    x: usize,
    r: usize,
    dx: f32,
    y_pos: f32,
    sr: f32,
    sg: f32,
    sb: f32,
    scap: f32,
}

struct Twinkle {
    k: usize,
    x: usize,
    r: usize,
    s: f32,
    p: f32,
    ph: f32,
    core: bool,
}

pub struct Earthrise {
    lut: PaletteLut,
    static_cells: Vec<u8>,
    sr: Vec<f32>,
    sg: Vec<f32>,
    sb: Vec<f32>,
    scap: Vec<f32>,
    tr: Vec<f32>,
    tg: Vec<f32>,
    tb: Vec<f32>,
    sea: Vec<f32>,
    cloud: Vec<f32>,
    box_cells: Vec<BoxCell>,
    twinkle: Vec<Twinkle>,
    l_dir: [f32; 3],
    hv: [f32; 3],
    ct: f32,
    st: f32,
    cn: f32,
    sn: f32,
}

impl Earthrise {
    pub fn new() -> Self {
        let mut lut = PaletteLut::new(&PALETTE);
        let sun_v = [0.94f32, 0.14, -0.3];
        let sun_l = (sun_v[0] * sun_v[0] + sun_v[1] * sun_v[1] + sun_v[2] * sun_v[2]).sqrt();
        let sun = [sun_v[0] / sun_l, sun_v[1] / sun_l, sun_v[2] / sun_l];

        let mut ground = vec![0u8; N];
        let mut top = [H as i32; W];
        let mut gx = vec![0.0f32; N];
        let mut gz = vec![0.0f32; N];
        let mut gy = vec![0.0f32; N];
        let cam_y = height(0.0, 7.0) + CAM_H;

        for c in 0..W {
            let dir = ((c as f32 + 0.5) * INV_S - 100.0) / F;
            let mut top_r = H as i32;
            let mut z = 26.0f32;
            let mut prev_y = 0.0f32;
            let mut prev_z = 0.0f32;
            let mut prev_f = 1e9f32;
            while z < ZMAX && top_r > 0 {
                let x = dir * z;
                let hy = height(x, z);
                let y = hy - (z * z) / (2.0 * RM);
                let yf = (EYE - (F * (y - cam_y)) / z) * SCALE;
                let r0 = ((yf - 0.5).ceil() as i32).max(0);
                for r in r0..top_r {
                    let a = if prev_f > yf + 1e-6 {
                        clamp01((prev_f - (r as f32 + 0.5)) / (prev_f - yf))
                    } else {
                        1.0
                    };
                    let k = r as usize * W + c;
                    ground[k] = 1;
                    gz[k] = if prev_z != 0.0 { mix(prev_z, z, a) } else { z };
                    gx[k] = dir * gz[k];
                    gy[k] = if prev_z != 0.0 { mix(prev_y, hy, a) } else { hy };
                }
                if r0 < top_r {
                    top_r = r0;
                }
                prev_f = yf;
                prev_y = hy;
                prev_z = z;
                z += 0.03 + z * 0.012;
            }
            top[c] = top_r;
        }

        let mut sr = vec![0.0f32; N];
        let mut sg = vec![0.0f32; N];
        let mut sb = vec![0.0f32; N];
        let mut scap = vec![1.0f32; N];
        for r in 0..H {
            for x in 0..W {
                let k = r * W + x;
                if ground[k] == 0 {
                    continue;
                }
                let px = gx[k];
                let pz = gz[k];
                let py = gy[k];
                let e = 0.1 + pz * 0.004;
                let hx = (height(px + e, pz) - height(px - e, pz)) / (2.0 * e);
                let hz = (height(px, pz + e) - height(px, pz - e)) / (2.0 * e);
                let nl = (hx * hx + 1.0 + hz * hz).sqrt();
                let lam = (-hx * sun[0] + sun[1] - hz * sun[2]) / nl;
                let vx = -px;
                let vy = cam_y - py;
                let vz = -pz;
                let vl = (vx * vx + vy * vy + vz * vz).sqrt();
                let mu = ((-hx * vx + vy - hz * vz) / (nl * vl)).max(0.02);
                let mut lit = 0.0f32;
                if lam > 0.0 {
                    lit = 1.0;
                    let mut s = 0.1 + pz * 0.003;
                    while s < 120.0 {
                        let qx = px + sun[0] * s;
                        let qz = pz + sun[2] * s;
                        let qy = py + sun[1] * s;
                        let d = qy - height(qx, qz);
                        if d < 0.0 {
                            lit = 0.0;
                            break;
                        }
                        lit = lit.min((d * 30.0) / s);
                        s += 0.05 + s * 0.2;
                    }
                    lit = smooth(0.0, 1.0, lit);
                }
                let albedo = 0.5
                    + 0.9 * fbm_p(px * 0.025 + 3.0, pz * 0.025, 3, 0.0)
                    + 0.3 * (fbm_p(px * 0.35, pz * 0.35, 2, 0.0) - 0.5)
                    - 0.22 * smooth(0.46, 0.64, fbm_p(px * 0.0035, pz * 0.0035 + 20.0, 3, 0.0));
                let ls = if lam > 0.0 { ((0.2 * lam) / (lam + mu) + 2.6 * lam) * lit } else { 0.0 };
                let ly = (r as f32 + 0.5) * INV_S;
                let lx = (x as f32 + 0.5) * INV_S;
                let vig = 1.0 - 0.3 * smooth(84.0, 102.0, ly) * smooth(30.0, 100.0, (lx - 100.0).abs());
                let mut b = (1.0 - (-ls * 1.5).exp()) * albedo * vig;
                let crest = r as i32 - top[x];
                if crest < 3 && lit > 0.2 {
                    b = b.max((if crest != 0 { 0.55 } else { 0.85 }) * albedo);
                }
                let fill = if lit > 0.02 || b > 0.03 { 0.008 + 0.007 * clamp01(-hz / nl + 0.5) } else { 0.0 };
                sr[k] = b * 1.0 + fill * 0.75;
                sg[k] = b * 0.95 + fill * 0.85;
                sb[k] = b * 0.86 + fill * 1.2;
                scap[k] = 0.42 + 0.62 * b;
            }
        }

        let near = |x: usize, r: usize| -> bool {
            let dx = (x as f32 + 0.5) * INV_S - EC_X;
            let dy = (r as f32 + 0.5) * INV_S - (EC_Y - RISE / 2.0);
            (dx * dx + dy * dy).sqrt() < 2.0 * ER
        };
        for r in 0..H {
            let ly = (r as f32 + 0.5) * INV_S;
            for x in 0..W {
                let k = r * W + x;
                if ground[k] != 0 {
                    continue;
                }
                let lx = (x as f32 + 0.5) * INV_S;
                let band_d = (ly - (4.0 + lx * 0.32)) / 1.05;
                let band = (-((band_d / 10.0).powi(2))).exp()
                    * smooth(0.35, 0.65, fbm_p(lx * 0.05, ly * 0.08, 3, 0.0))
                    * smooth(120.0, 70.0, lx);
                let (mut cr, mut cg, mut cb) = (0.0f32, 0.0f32, 0.0f32);
                let hs = hash((x * 3 + 1) as i32, (r * 7 + 2) as i32);
                if hs > 0.994 - 0.05 * band && !near(x, r) {
                    let m = hash((x + 17) as i32, (r + 29) as i32).powi(3);
                    let s = 0.2 + 0.5 * m;
                    let tint = hash((x + 5) as i32, (r + 77) as i32);
                    let [tr0, tg0, tb0] = if tint < 0.3 {
                        [0.84, 0.9, 1.0]
                    } else if tint > 0.88 {
                        [1.0, 0.93, 0.84]
                    } else {
                        [0.96, 0.96, 0.98]
                    };
                    cr = s * tr0;
                    cg = s * tg0;
                    cb = s * tb0;
                }
                sr[k] = cr;
                sg[k] = cg;
                sb[k] = cb;
                scap[k] = 1.0;
            }
        }

        let mut static_cells = vec![0u8; N * 4];
        for k in 0..N {
            let x = k % W;
            let r = k / W;
            Self::dot(&mut lut, &mut static_cells, k, x, r, sr[k], sg[k], sb[k], 0.0, scap[k]);
        }

        let mut tr = vec![0.0f32; TW * TH];
        let mut tg = vec![0.0f32; TW * TH];
        let mut tb = vec![0.0f32; TW * TH];
        let mut sea = vec![0.0f32; TW * TH];
        let mut cloud = vec![0.0f32; TW * TH];
        let mut elev = vec![0.0f32; TW * TH];
        let storms: [(f32, f32, f32); 5] = [
            (0.9, 0.8, 1.0), (3.1, -0.85, -1.0), (4.6, 0.62, 1.0), (1.9, 0.25, 1.0), (5.6, -0.55, -1.0),
        ];
        for j in 0..TH {
            let v = (j as f32 + 0.5) / TH as f32;
            let lat = (0.5 - v) * core::f32::consts::PI;
            let al = lat.abs();
            for i in 0..TW {
                let u = i as f32 / TW as f32;
                let lon = u * core::f32::consts::TAU;
                let t_idx = j * TW + i;
                let wx = fbm_p(u * 6.0, v * 3.0 + 9.0, 3, 6.0);
                elev[t_idx] = fbm_p(u * 8.0 + 1.6 * wx, v * 4.0, 5, 8.0) - 0.04 * smooth(1.2, 1.5, al);
                let mut cx = u * 14.0;
                let mut cy = v * 7.0;
                for &(slon, slat, spin) in &storms {
                    let mut dl = lon - slon;
                    dl -= (dl / core::f32::consts::TAU).round() * core::f32::consts::TAU;
                    let lx = dl * lat.cos();
                    let ly = lat - slat;
                    let dd = (lx * lx + ly * ly).sqrt();
                    let a = spin * 5.0 * (-dd / 0.2).exp();
                    if a * spin > 0.02 {
                        let ca = a.cos();
                        let sa = a.sin();
                        cx += ((lx * ca - ly * sa - lx) / core::f32::consts::TAU) * 14.0;
                        cy -= ((lx * sa + ly * ca - ly) / core::f32::consts::PI) * 7.0;
                    }
                }
                let q = fbm_p(cx * 0.5 + 3.0, cy * 1.2, 3, 7.0);
                let n0 = fbm_p(cx + 1.6 * q, cy * 1.3 + 0.5 * q, 5, 14.0);
                let n = 0.4 * n0 + 0.6 * (1.0 - (2.0 * fbm_p(cx * 1.5 + 2.2 * q, cy * 1.6 + 9.0, 4, 21.0) - 1.0).abs());
                let belt = 0.05 * (-((lat / 0.12).powi(2))).exp()
                    - 0.07 * (-(((al - 0.42) / 0.16).powi(2))).exp()
                    + 0.05 * (-(((al - 0.95) / 0.25).powi(2))).exp();
                cloud[t_idx] = n + belt;
            }
        }
        let quantile = |a: &[f32], p: f32| -> f32 {
            let mut s = a.to_vec();
            s.sort_by(|x, y| x.partial_cmp(y).unwrap_or(core::cmp::Ordering::Equal));
            s[(p * (s.len() - 1) as f32).floor() as usize]
        };
        let shore = quantile(&elev, 0.7);
        let c0 = quantile(&cloud, 0.6);
        let c1 = quantile(&cloud, 0.86);
        for j in 0..TH {
            let v = (j as f32 + 0.5) / TH as f32;
            let lat = (0.5 - v) * core::f32::consts::PI;
            let al = lat.abs();
            for i in 0..TW {
                let u = i as f32 / TW as f32;
                let t_idx = j * TW + i;
                let e = elev[t_idx];
                let land = smooth(shore - 0.004, shore + 0.006, e);
                let ice = smooth(1.22, 1.32, al + 0.12 * fbm_p(u * 12.0, v * 6.0, 2, 12.0));
                let grain = fbm_p(u * 36.0 + 2.0, v * 18.0, 3, 36.0) - 0.5;
                let arid = clamp01(
                    (-(((al - 0.4) / 0.22).powi(2))).exp() * (0.1 + 1.2 * fbm_p(u * 10.0 + 4.0, v * 5.0, 3, 10.0))
                        + (e - shore - 0.04) * 4.0
                        + 0.8 * grain,
                );
                let relief = 1.0 + 1.2 * grain - 2.5 * (e - shore - 0.08).max(0.0);
                let mut r = mix(0.13, 0.4, arid) * relief;
                let mut g = mix(0.25, 0.34, arid) * relief;
                let mut b = mix(0.08, 0.19, arid) * relief;
                let shelf = smooth(shore - 0.06, shore, e);
                let or = mix(0.025, 0.07, shelf);
                let og = mix(0.11, 0.3, shelf);
                let ob = mix(0.38, 0.62, shelf);
                r = mix(or, r, land);
                g = mix(og, g, land);
                b = mix(ob, b, land);
                r = mix(r, 0.92, ice);
                g = mix(g, 0.95, ice);
                b = mix(b, 0.99, ice);
                tr[t_idx] = r;
                tg[t_idx] = g;
                tb[t_idx] = b;
                sea[t_idx] = (1.0 - land) * (1.0 - ice);
                cloud[t_idx] = smooth(c0, c1, cloud[t_idx]);
            }
        }

        let l_dir = [sun[0], sun[1], -sun[2]];
        let hv_raw = [l_dir[0], l_dir[1], l_dir[2] + 1.0];
        let hv_l = (hv_raw[0] * hv_raw[0] + hv_raw[1] * hv_raw[1] + hv_raw[2] * hv_raw[2]).sqrt();
        let hv = [hv_raw[0] / hv_l, hv_raw[1] / hv_l, hv_raw[2] / hv_l];
        let tilt = 0.4f32;
        let nod = 0.22f32;

        let mut box_cells = Vec::new();
        let r_start = ((EC_Y - RISE - ER - 13.0) * SCALE).floor().max(0.0) as usize;
        let r_end = ((EC_Y + ER + 2.0) * SCALE).ceil().min((H - 1) as f32) as usize;
        let x_start = ((EC_X - ER - 13.0) * SCALE).floor().max(0.0) as usize;
        let x_end = ((EC_X + ER + 13.0) * SCALE).ceil().min((W - 1) as f32) as usize;
        for r in r_start..=r_end {
            let y_pos = (r as f32 + 0.5) * INV_S;
            for x in x_start..=x_end {
                let k = r * W + x;
                if ground[k] == 0 {
                    box_cells.push(BoxCell {
                        k,
                        x,
                        r,
                        dx: (x as f32 + 0.5) * INV_S - EC_X,
                        y_pos,
                        sr: sr[k],
                        sg: sg[k],
                        sb: sb[k],
                        scap: scap[k],
                    });
                }
            }
        }

        let bright: [(i32, i32, f32, f32); 4] = [
            (24, 9, 1.0, 4.6), (67, 27, 0.85, 3.4), (99, 12, 0.95, 5.8), (189, 7, 0.8, 4.1),
        ];
        let mut twinkle = Vec::new();
        for &(x, r, s, p) in &bright {
            let bx = (x as f32 * SCALE).round() as i32;
            let br = (r as f32 * SCALE).round() as i32;
            for &(ox, oy, w) in &[(0i32, 0i32, 1.0f32), (-1, 0, 0.2), (1, 0, 0.2), (0, -1, 0.2), (0, 1, 0.2)] {
                let xx = bx + ox;
                let rr = br + oy;
                if xx >= 0 && xx < W as i32 && rr >= 0 && rr < H as i32 {
                    let k = rr as usize * W + xx as usize;
                    if ground[k] == 0 {
                        twinkle.push(Twinkle {
                            k,
                            x: xx as usize,
                            r: rr as usize,
                            s: s * w,
                            p,
                            ph: hash(x, r) * 6.28,
                            core: w == 1.0,
                        });
                    }
                }
            }
        }

        Self {
            lut,
            static_cells,
            sr,
            sg,
            sb,
            scap,
            tr,
            tg,
            tb,
            sea,
            cloud,
            box_cells,
            twinkle,
            l_dir,
            hv,
            ct: tilt.cos(),
            st: tilt.sin(),
            cn: nod.cos(),
            sn: nod.sin(),
        }
    }

    #[inline(always)]
    fn dot(lut: &PaletteLut, cells: &mut [u8], k: usize, x: usize, r: usize, cr: f32, cg: f32, cb: f32, floor: f32, cap: f32) {
        let peak = cr.max(cg).max(cb).max(1e-4);
        let level = clamp01(floor + (1.0 - floor) * fast_pow085(peak) * 0.95);
        let step = ((level * 3.0 + BAYER[((r & 3) << 2) | (x & 3)]).round() as i32).clamp(0, 3) as usize;
        let off = k * 4;
        unsafe {
            if step == 0 {
                *cells.get_unchecked_mut(off) = 255;
                *cells.get_unchecked_mut(off + 1) = 0;
                *cells.get_unchecked_mut(off + 2) = 0;
                *cells.get_unchecked_mut(off + 3) = 0;
            } else {
                let want = ((level + 0.06) / *COVER.get_unchecked(step)).min(1.0);
                let s = cap.min(0.3 + 0.7 * want) / peak;
                let [pr, pg, pb] = lut.nearest_rgb(cr * s, cg * s, cb * s);
                *cells.get_unchecked_mut(off) = (step - 1) as u8;
                *cells.get_unchecked_mut(off + 1) = pr;
                *cells.get_unchecked_mut(off + 2) = pg;
                *cells.get_unchecked_mut(off + 3) = pb;
            }
        }
    }

    #[inline(always)]
    fn sample_coords(lon: f32, vy: f32) -> (usize, usize, usize, usize, f32, f32) {
        let mut fx = lon * (TW as f32 / core::f32::consts::TAU);
        fx -= (fx * (1.0 / TW as f32)).floor() * TW as f32;
        let x0 = (fx as usize).min(TW - 1);
        let ax = fx - x0 as f32;
        let x1 = if x0 + 1 < TW { x0 + 1 } else { 0 };
        let y0 = (vy.floor() as isize).clamp(0, (TH - 2) as isize) as usize;
        let ay = clamp01(vy - y0 as f32);
        let r0 = y0 * TW;
        let r1 = r0 + TW;
        (r0 + x0, r0 + x1, r1 + x0, r1 + x1, ax, ay)
    }

    #[inline(always)]
    fn sample_at(a: &[f32], i00: usize, i01: usize, i10: usize, i11: usize, ax: f32, ay: f32) -> f32 {
        unsafe {
            let va = *a.get_unchecked(i00);
            let vb = *a.get_unchecked(i01);
            let vc = *a.get_unchecked(i10);
            let vd = *a.get_unchecked(i11);
            va + (vb - va) * ax + (vc - va) * ay + (va - vb - vc + vd) * ax * ay
        }
    }

    pub fn render(&mut self, t: f32, cells: &mut [u8]) {
        cells.copy_from_slice(&self.static_cells);
        let spin = t * 0.045;
        let drift = t * 0.012;
        let ey = EC_Y - RISE * (0.5 - 0.5 * fast_cos((t / RISE_T) * core::f32::consts::TAU));

        for bc in &self.box_cells {
            let dx = bc.dx;
            let dy = bc.y_pos - ey;
            let d2 = dx * dx + dy * dy;
            if d2 >= (ER + 12.0) * (ER + 12.0) {
                continue;
            }
            let d = d2.sqrt();
            let mut cr = bc.sr;
            let mut cg = bc.sg;
            let mut cb = bc.sb;
            let mut cap = bc.scap;
            let mut floor = 0.0f32;
            if d >= ER - 1.0 {
                let side = smooth(-0.3, 0.75, (dx * self.l_dir[0] - dy * self.l_dir[1]) / d);
                let mut g = fast_exp_neg((d - ER).max(0.0) * (1.0 / 1.2)) * 0.55 * side;
                if g < 0.05 {
                    g = 0.0;
                }
                cr += 0.25 * g;
                cg += 0.52 * g;
                cb += 1.0 * g;
                if g > 0.0 {
                    cap = 1.0;
                }
            }
            if d < ER {
                let nx = dx * (1.0 / ER);
                let ny = -dy * (1.0 / ER);
                let q2 = nx * nx + ny * ny;
                let nz = (1.0 - q2).max(0.0).sqrt();
                let ax = nx * self.ct + ny * self.st;
                let ay0 = -nx * self.st + ny * self.ct;
                let ay = ay0 * self.cn - nz * self.sn;
                let az = ay0 * self.sn + nz * self.cn;
                let lat = fast_asin(ay.clamp(-1.0, 1.0));
                let lon = fast_atan2(ax, az) + LON0 + spin;
                let vy = (0.5 - lat * (1.0 / core::f32::consts::PI)) * TH as f32 - 0.5;
                let ndl = nx * self.l_dir[0] + ny * self.l_dir[1] + nz * self.l_dir[2];
                let day = smooth(-0.005, 0.06, ndl) * (0.45 + 0.8 * clamp01(ndl).sqrt());
                let dusk_q = (ndl - 0.02) * (1.0 / 0.035);
                let dusk = fast_exp_neg(dusk_q * dusk_q);

                let (c00, c01, c10, c11, cax, cay) = Self::sample_coords(lon + drift, vy);
                let cl = Self::sample_at(&self.cloud, c00, c01, c10, c11, cax, cay);
                let (s00, s01, s10, s11, sax, say) = Self::sample_coords(lon + drift - 0.03, vy + 0.4);
                let sh = Self::sample_at(&self.cloud, s00, s01, s10, s11, sax, say);

                let (t00, t01, t10, t11, tax, tay) = Self::sample_coords(lon, vy);
                let sw = Self::sample_at(&self.sea, t00, t01, t10, t11, tax, tay);
                let mut er = Self::sample_at(&self.tr, t00, t01, t10, t11, tax, tay);
                let mut eg = Self::sample_at(&self.tg, t00, t01, t10, t11, tax, tay);
                let mut eb = Self::sample_at(&self.tb, t00, t01, t10, t11, tax, tay);

                let shade = 1.0 - 0.45 * sh * (1.0 - cl);
                er *= shade;
                eg *= shade;
                eb *= shade;
                er = mix(er, 0.95, cl);
                eg = mix(eg, 0.97, cl);
                eb = mix(eb, 1.0, cl);
                er *= day * (1.0 + 0.06 * dusk);
                eg *= day * (1.0 - 0.03 * dusk);
                eb *= day * (1.0 - 0.1 * dusk);
                let hv = (nx * self.hv[0] + ny * self.hv[1] + nz * self.hv[2]).max(0.0);
                let glint = hv.powi(70) * 0.8 * sw * (1.0 - cl);
                let onz = 1.0 - nz;
                let rim = onz * onz * onz.sqrt().min(1.0) * smooth(0.0, 0.3, ndl);
                er += glint * 0.95 + rim * 0.2;
                eg += glint * 0.92 + rim * 0.42;
                eb += glint * 0.85 + rim * 0.85;
                let edge = smooth(1.0, 0.95, q2.sqrt());
                cr = mix(cr, er, edge);
                cg = mix(cg, eg, edge);
                cb = mix(cb, eb, edge);
                cap = mix(1.0, 0.66, (1.0 - sw) * (1.0 - cl) * smooth(0.95, 0.85, ay.abs()));
                floor = 0.15 * day.min(1.0) * edge;
            }
            Self::dot(&self.lut, cells, bc.k, bc.x, bc.r, cr, cg, cb, floor, cap);
        }

        for tw in &self.twinkle {
            let v = tw.s * (0.86 + 0.14 * fast_sin((t / tw.p) * core::f32::consts::TAU + tw.ph));
            if tw.core {
                Self::dot(&self.lut, cells, tw.k, tw.x, tw.r, v * 0.97, v * 0.98, v, 0.0, 1.0);
            } else {
                Self::dot(
                    &self.lut,
                    cells,
                    tw.k,
                    tw.x,
                    tw.r,
                    self.sr[tw.k].max(v * 0.95),
                    self.sg[tw.k].max(v),
                    self.sb[tw.k].max(v * 1.15),
                    0.0,
                    0.6,
                );
            }
        }
    }
}
