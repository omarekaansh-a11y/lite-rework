use super::common::{
    clamp01, fast_pow090, fast_sin, fbm_p, hash, mix, noise_p, smooth,
    write_halftone_cell_peak, PaletteLut, BAYER, H, INV_S, N, SCALE, W,
};

const SUN_X: f32 = 146.0;
const SUN_Y: f32 = 45.5;
const SUN_R: f32 = 3.4;
const SKY: i8 = -1;
const FLOOR: i8 = 5;
const GIANT: i8 = 6;
const FW: usize = 600;
const CH_R: usize = 69;
const RA: usize = 720;

const PALETTE: [[u8; 3]; 32] = [
    [0xff, 0xfb, 0xea], [0xff, 0xf0, 0xc8], [0xfb, 0xe2, 0xa6], [0xf2, 0xc9, 0x7e], [0xe0, 0xa9, 0x5e], [0xb9, 0x83, 0x4a],
    [0xe4, 0xeb, 0xe6], [0xcb, 0xe0, 0xdc], [0xa8, 0xd2, 0xd0], [0x86, 0xc0, 0xc2], [0x68, 0xa7, 0xac], [0x4f, 0x8c, 0x93], [0x3b, 0x70, 0x78],
    [0x55, 0x75, 0x70], [0x45, 0x67, 0x61], [0x36, 0x59, 0x52], [0x2a, 0x4a, 0x44], [0x1f, 0x3c, 0x37], [0x17, 0x2f, 0x2b], [0x11, 0x23, 0x1f],
    [0xa4, 0xa3, 0x5a], [0x8a, 0x8f, 0x4c], [0x6d, 0x74, 0x40], [0x4d, 0x55, 0x30], [0x7a, 0x5a, 0x3a], [0x5b, 0x45, 0x32],
    [0xa9, 0xc3, 0xcc], [0x8e, 0xad, 0xb8], [0x6f, 0x93, 0xa2], [0x53, 0x79, 0x8a], [0x3d, 0x61, 0x72], [0x2b, 0x4a, 0x5a],
];

const LAYERS: [[f32; 10]; 5] = [
    [50.0, 6.0, 1.6, 1.0, 2.5, 0.48, 0.8, 1.0, 0.14, 0.6],
    [59.0, 6.0, 2.0, 3.0, 5.5, 0.3, 1.3, 0.8, 0.16, 0.8],
    [69.0, 7.0, 2.6, 4.0, 7.0, 0.13, 2.0, 0.66, 0.18, 0.9],
    [80.0, 6.0, 3.4, 5.0, 9.0, 0.03, 2.8, 0.44, 0.14, 1.0],
    [90.0, 1.5, 10.0, 9.0, 24.0, 0.03, 3.4, 0.0, 0.08, 0.6],
];
const NEAR_IDX: usize = LAYERS.len() - 1;

const SHAFTS: [[f32; 3]; 7] = [
    [1.42, 0.05, 0.7], [1.66, 0.07, 1.0], [1.93, 0.05, 0.8], [2.18, 0.08, 1.0],
    [2.45, 0.05, 0.75], [2.7, 0.06, 0.9], [2.95, 0.04, 0.6],
];

#[inline]
fn fog_r(s: f32) -> f32 {
    mix(0.7, 1.05, s)
}
#[inline]
fn fog_g(s: f32) -> f32 {
    mix(0.92, 0.92, s)
}
#[inline]
fn fog_b(s: f32) -> f32 {
    mix(0.9, 0.6, s)
}

pub struct MistyForest {
    lut: PaletteLut,
    sr: Vec<f32>,
    sg: Vec<f32>,
    sb: Vec<f32>,
    fog_amt: Vec<f32>,
    fog_speed: Vec<f32>,
    ray_amt: Vec<f32>,
    sun_s: Vec<f32>,
    floor_lit: Vec<f32>,
    lift: Vec<f32>,
    cloud_amt: Vec<f32>,
    abin: Vec<f32>,
    dist: Vec<f32>,
    fog: Vec<f32>,
    cloud: Vec<f32>,
    ray_a: Vec<f32>,
    ray_b: Vec<f32>,
    motes: Vec<(f32, f32, f32, f32, f32)>,
    bg_cells: Vec<u8>,
    cloud_r: Vec<f32>,
    cloud_g: Vec<f32>,
    cloud_b: Vec<f32>,
    ray_fall: Vec<f32>,
    mote_exp: Vec<f32>,
    is_static: Vec<u8>,
}

impl MistyForest {
    pub fn new() -> Self {
        let lut = PaletteLut::new(&PALETTE);
        let mut layer = vec![SKY; N];
        let mut edge = vec![0.0f32; N];
        let mut below = vec![0.0f32; N];
        let mut tex = vec![0.0f32; N];
        let mut ground = vec![0.0f32; N];

        let mut fill = vec![0u8; N];
        let mut spire = vec![0u8; N];

        for (i, &[y_base, amp, gap, h0, h1, _, _, _, _, _]) in LAYERS.iter().enumerate() {
            let ridge = |x: f32| -> f32 {
                let valley = if i > 0 && i < NEAR_IDX {
                    (2.0 + i as f32 * 2.0) * (-((x - SUN_X - 4.0) / 38.0).powi(2)).exp()
                } else {
                    0.0
                };
                y_base
                    + amp * (fbm_p(x * (0.018 + i as f32 * 0.003), i as f32 * 13.0 + 2.0, 3, 0.0) - 0.5)
                        * if i < 3 { 4.0 } else { 3.0 }
                    + valley
            };
            let mut base = [0.0f32; W];
            for x in 0..W {
                base[x] = ridge((x as f32 + 0.5) * INV_S);
            }
            fill.fill(0);
            spire.fill(0);
            for x in 0..W {
                for r in (base[x] * SCALE).floor().max(0.0) as usize..H {
                    fill[r * W + x] = 1;
                }
            }
            let mut tx = -2.0 + hash(i as i32, 1) * gap;
            while tx < 202.0 {
                if !(i == NEAR_IDX && tx > 92.0 && tx < 140.0) {
                    let th = h0 + (h1 - h0) * hash((tx * 7.0) as i32, i as i32 + 5);
                    let r_tx = ridge(tx);
                    let tip = r_tx - th;
                    let tier = 2.0 + th * 0.12;
                    let r_start = (tip * SCALE).floor().max(0.0) as usize;
                    let r_end = ((r_tx + 2.0) * SCALE).ceil().min(H as f32) as usize;
                    for r in r_start..r_end {
                        let d = (r as f32 + 0.5) * INV_S - tip;
                        if d < 0.0 {
                            continue;
                        }
                        let saw = d.rem_euclid(tier) / tier;
                        let half = d * 0.3 * (0.6 + 0.5 * saw) + 0.35;
                        let x_start = ((tx - half) * SCALE).floor().max(0.0) as usize;
                        let x_end = ((tx + half) * SCALE).ceil().min((W - 1) as f32) as usize;
                        for x in x_start..=x_end {
                            let dx = ((x as f32 + 0.5) * INV_S - tx).abs();
                            if dx > half {
                                continue;
                            }
                            let k = r * W + x;
                            fill[k] = 1;
                            spire[k] = 1;
                            if i == NEAR_IDX {
                                tex[k] = smooth(0.62, 0.95, saw) * smooth(0.3, 0.85, dx / half) * (0.55 + 0.45 * hash(x as i32, r as i32 * 5));
                            }
                        }
                    }
                }
                tx += gap * (0.7 + hash(tx as i32, i as i32 + 3) * 0.7);
            }

            let mut top = [100.0f32; W];
            for x in 0..W {
                for r in 0..H {
                    if fill[r * W + x] != 0 {
                        top[x] = (r as f32 + 0.5) * INV_S;
                        break;
                    }
                }
            }
            let mut line = [0.0f32; W];
            for x in 0..W {
                let mut s = 0.0f32;
                for d in -4i32..=4 {
                    let xi = (x as i32 + d).clamp(0, W as i32 - 1) as usize;
                    s += top[xi];
                }
                line[x] = (s / 9.0).max(top[x]);
            }

            let open = |xx: i32, rr: i32, fill: &[u8]| -> bool {
                xx >= 0 && xx < W as i32 && (rr < 0 || fill[(rr as usize) * W + (xx as usize)] == 0)
            };
            for r in 0..H {
                let y = (r as f32 + 0.5) * INV_S;
                for x in 0..W {
                    let k = r * W + x;
                    if fill[k] == 0 {
                        continue;
                    }
                    layer[k] = if i == NEAR_IDX && spire[k] == 0 { FLOOR } else { i as i8 };
                    if i != NEAR_IDX {
                        tex[k] = 0.0;
                    }
                    below[k] = y - line[x];
                    ground[k] = base[x];
                    let toward = if (x as f32 + 0.5) * INV_S < SUN_X { 1 } else { -1 };
                    edge[k] = if open(x as i32 + toward, r as i32, &fill) || open(x as i32, r as i32 - 1, &fill) {
                        1.0
                    } else if open(x as i32 + 2 * toward, r as i32, &fill) {
                        0.5
                    } else {
                        0.0
                    };
                }
            }
        }

        let mut giant = vec![0u8; N];
        for &(gx, tip, spread, tier) in &[(9.0f32, -12.0f32, 15.0f32, 7.0f32), (192.0, 12.0, 7.0, 5.0)] {
            for r in (tip * SCALE).floor().max(0.0) as usize..H {
                let y = (r as f32 + 0.5) * INV_S;
                let d = y - tip;
                let saw = d.rem_euclid(tier) / tier;
                let half = (spread * (0.5 + 0.5 * saw)).min(d * 0.34 * (0.45 + 0.7 * saw) + 0.5);
                let x_start = ((gx - half) * SCALE).floor().max(0.0) as usize;
                let x_end = ((gx + half) * SCALE).ceil().min((W - 1) as f32) as usize;
                for x in x_start..=x_end {
                    let px = (x as f32 + 0.5) * INV_S;
                    let dx = (px - gx).abs();
                    let outer = if (px - gx) * (gx - 100.0) > 0.0 { 1.6 } else { 1.0 };
                    let ragged = half * outer * (0.82 + 0.3 * noise_p(px * 0.5, y * 0.4, 0));
                    if dx <= ragged || dx < 0.9 {
                        let k = r * W + x;
                        giant[k] = 1;
                        tex[k] = smooth(0.66, 0.96, saw) * smooth(0.25, 0.8, dx / ragged) * (0.5 + 0.5 * hash(x as i32 * 3, r as i32));
                    }
                }
            }
        }
        for k in 0..N {
            if giant[k] != 0 {
                layer[k] = GIANT;
                below[k] = 0.0;
            }
        }
        {
            let open = |x: i32, r: i32| x >= 0 && x < W as i32 && (r < 0 || giant[(r as usize) * W + (x as usize)] == 0);
            for r in 0..H {
                for x in 0..W {
                    let k = r * W + x;
                    if giant[k] == 0 {
                        continue;
                    }
                    let tx = if (x as f32 + 0.5) * INV_S < SUN_X { 1 } else { -1 };
                    edge[k] = if open(x as i32 + tx, r as i32) || open(x as i32, r as i32 - 1) {
                        1.0
                    } else if open(x as i32 + 2 * tx, r as i32) {
                        0.6
                    } else {
                        0.0
                    };
                }
            }
        }

        let mut sr = vec![0.0f32; N];
        let mut sg = vec![0.0f32; N];
        let mut sb = vec![0.0f32; N];
        let mut fog_amt = vec![0.0f32; N];
        let mut fog_speed = vec![0.0f32; N];
        let mut ray_amt = vec![0.0f32; N];
        let mut sun_s = vec![0.0f32; N];
        let mut floor_lit = vec![0.0f32; N];
        let mut lift = vec![0.0f32; N];
        let mut cloud_amt = vec![0.0f32; N];
        let mut abin = vec![0.0f32; N];
        let mut dist = vec![0.0f32; N];

        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..W {
                let k = r * W + x;
                let px = (x as f32 + 0.5) * INV_S;
                let l = layer[k];
                let dx = px - SUN_X;
                let dy = y - SUN_Y;
                let ang = dy.atan2(dx);
                abin[k] = (ang / std::f32::consts::TAU * RA as f32).rem_euclid(RA as f32);
                let d = (dx * dx + dy * dy).sqrt();
                dist[k] = d;
                let s = (-(dx * dx + dy * dy * 1.96).sqrt() / 30.0).exp();
                sun_s[k] = s;
                let bloom = (-d / 16.0).exp() * 0.25 + (-d / 6.0).exp() * 0.1;

                let (mut cr, mut cg, mut cb, mut ray);
                if l == SKY {
                    let v = clamp01(y / 52.0);
                    let p = v.powf(1.6);
                    let veil = 0.95 + 0.1 * fbm_p(px * 0.04, y * 0.08, 3, 0.0);
                    cr = mix(0.065, 0.36, p) * veil;
                    cg = mix(0.14, 0.58, p) * veil;
                    cb = mix(0.17, 0.62, p) * veil;
                    let band = 0.75 * smooth(28.0, 50.0, y) * (0.55 + 0.75 * fbm_p(px * 0.025, y * 0.16, 3, 0.0));
                    cr = mix(cr, fog_r(0.0), band);
                    cg = mix(cg, fog_g(0.0), band);
                    cb = mix(cb, fog_b(0.0), band);
                    let kw = s * 0.55;
                    let kb = 0.5 + 0.5 * (-d / 9.0).exp();
                    cr = mix(cr, fog_r(s) * kb, kw);
                    cg = mix(cg, fog_g(s) * kb, kw);
                    cb = mix(cb, fog_b(s) * kb, kw);
                    let glow = (-d / 3.0).exp() * 0.3 + (-d / 10.0).exp() * 0.18;
                    cr += glow + bloom;
                    cg += glow * 0.9 + bloom * 0.78;
                    cb += glow * 0.66 + bloom * 0.45;
                    let disc = smooth(SUN_R + 0.6, SUN_R - 0.4, d);
                    cr = mix(cr, 1.3, disc);
                    cg = mix(cg, 1.24, disc);
                    cb = mix(cb, 1.08, disc);
                    fog_amt[k] = 0.3 * smooth(30.0, 50.0, y);
                    fog_speed[k] = 0.4;
                    cloud_amt[k] = 0.75 * smooth(5.0, 15.0, y) * smooth(44.0, 28.0, y) * smooth(SUN_R + 2.0, SUN_R + 8.0, d);
                    ray = 0.35 * smooth(26.0, 46.0, y);
                    lift[k] = 0.04;
                } else if l < NEAR_IDX as i8 {
                    let lu = l as usize;
                    let haze = LAYERS[lu][5];
                    let speed = LAYERS[lu][6];
                    let m = LAYERS[lu][7];
                    let drift = LAYERS[lu][8];
                    let beam = LAYERS[lu][9];
                    let pool = smooth(2.5, 8.0 + lu as f32 * 1.5, below[k]) * smooth(20.0, 11.0, below[k]);
                    let sheet = (-((y - (ground[k] + 5.0)) / 3.0).powi(2)).exp() * (0.75 + 0.5 * fbm_p(px * 0.035, lu as f32 * 7.3, 3, 0.0));
                    let mist = clamp01((pool * 0.5).max(sheet) * m);
                    let h = clamp01(haze + (1.0 - haze) * mist);
                    let veil = 0.9 + 0.2 * fbm_p(px * 0.06, y * 0.12, 3, 0.0);
                    cr = mix(0.02, fog_r(s) * veil, h);
                    cg = mix(0.075, fog_g(s) * veil, h);
                    cb = mix(0.07, fog_b(s) * veil, h);
                    cr += bloom * h;
                    cg += bloom * 0.78 * h;
                    cb += bloom * 0.45 * h;
                    let rim = edge[k] * s * (0.2 + 0.6 * (1.0 - haze));
                    cr += rim * 0.95;
                    cg += rim * 0.8;
                    cb += rim * 0.45;
                    fog_amt[k] = drift;
                    fog_speed[k] = speed;
                    ray = beam * if lu < 3 { 0.45 + 0.55 * clamp01(mist / m) } else { 0.25 + 0.75 * clamp01(mist / m) };
                    lift[k] = 0.03;
                } else if l == NEAR_IDX as i8 {
                    let g = tex[k] * 0.12;
                    cr = 0.001 + g * 0.35;
                    cg = 0.004 + g;
                    cb = 0.004 + g * 0.9;
                    let rim = edge[k] * (0.12 + 0.6 * s);
                    cr += rim * 0.9;
                    cg += rim * 0.7;
                    cb += rim * 0.38;
                    fog_amt[k] = LAYERS[NEAR_IDX][8];
                    fog_speed[k] = LAYERS[NEAR_IDX][6];
                    ray = 0.12;
                    lift[k] = 0.0;
                } else if l == FLOOR {
                    let clump = smooth(0.42, 0.72, fbm_p(px * 0.09, y * 0.4, 3, 0.0));
                    let speck = if hash(x as i32 * 7, r as i32 * 11) > 0.55 { 1.0 } else { 0.35 };
                    let m = (0.06 + 0.3 * clump) * speck * smooth(102.0, 92.0, y);
                    cr = 0.02 + m * 0.6;
                    cg = 0.03 + m * 0.62;
                    cb = 0.02 + m * 0.3;
                    fog_amt[k] = 0.06;
                    fog_speed[k] = 3.4;
                    ray = 0.0;
                    floor_lit[k] = smooth(0.32, 0.56, fbm_p(px * 0.06 + 3.0, y * 0.24, 3, 0.0)) * smooth(103.0, 94.0, y);
                    lift[k] = 0.0;
                } else {
                    let g = tex[k] * 0.15;
                    cr = 0.001 + g * 0.35;
                    cg = 0.004 + g;
                    cb = 0.004 + g * 0.9;
                    let warm = (-d / 50.0).exp();
                    let rim = edge[k] * (0.13 + 0.55 * warm);
                    cr += rim * mix(0.4, 0.95, warm);
                    cg += rim * mix(0.75, 0.66, warm);
                    cb += rim * mix(0.72, 0.32, warm);
                    fog_amt[k] = 0.04;
                    fog_speed[k] = 4.0;
                    ray = 0.04;
                    lift[k] = 0.0;
                }
                ray *= 0.2 + 0.8 * smooth(1.25, 1.75, ang) * smooth(3.1, 2.6, ang);
                ray_amt[k] = ray;
                sr[k] = cr;
                sg[k] = cg;
                sb[k] = cb;
            }
        }

        let mut fog = vec![0.0f32; FW * H];
        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            for u in 0..FW {
                fog[r * FW + u] = smooth(0.42, 0.75, fbm_p((u as f32 + 0.5) * INV_S * 0.022, y * 0.09, 4, FW as f32 * INV_S * 0.022));
            }
        }
        let mut cloud = vec![0.0f32; FW * CH_R];
        for r in 0..CH_R {
            let y = (r as f32 + 0.5) * INV_S;
            for u in 0..FW {
                let uf = (u as f32 + 0.5) * INV_S;
                let q = fbm_p(uf * 0.01, y * 0.05, 2, FW as f32 * INV_S * 0.01);
                cloud[r * FW + u] = smooth(0.44, 0.68, fbm_p(uf * 0.016 + q * 1.5, y * 0.17, 4, FW as f32 * INV_S * 0.016));
            }
        }

        let mut ray_a = vec![0.0f32; RA];
        let mut ray_b = vec![0.0f32; RA];
        for i in 0..RA {
            let a = (i as f32 / RA as f32) * std::f32::consts::TAU;
            let mut v = 0.0f32;
            for &[c, w, st] in &SHAFTS {
                v = v.max(st * smooth(w, w * 0.35, (a - c).abs()));
            }
            ray_a[i] = v * (0.8 + 0.2 * fbm_p(i as f32 * 0.4, 3.1, 2, RA as f32 * 0.4));
            ray_b[i] = smooth(0.4, 0.7, fbm_p(i as f32 * 0.03, 8.7, 2, RA as f32 * 0.03));
        }

        let mut motes = Vec::with_capacity(110);
        for i in 0..110 {
            motes.push((hash(i, 1) * 200.0, 50.0 + hash(i, 2) * 44.0, 0.3 + hash(i, 3) * 0.8, hash(i, 4) * 6.28, hash(i, 5)));
        }

        let mut bg_cells = vec![0u8; N * 4];
        let mut cloud_r = vec![0.0f32; N];
        let mut cloud_g = vec![0.0f32; N];
        let mut cloud_b = vec![0.0f32; N];
        let mut ray_fall = vec![0.0f32; N];
        let mut mote_exp = vec![0.0f32; N];
        let mut is_static = vec![0u8; N];

        for r in 0..H {
            let bayer_row = (r & 3) * 4;
            for x in 0..W {
                let k = r * W + x;
                let w = (-dist[k] / 40.0).exp();
                cloud_r[k] = mix(0.26, 0.95, w);
                cloud_g[k] = mix(0.38, 0.72, w);
                cloud_b[k] = mix(0.42, 0.45, w);
                if ray_amt[k] > 0.01 && dist[k] > SUN_R {
                    ray_fall[k] = (-dist[k] / 80.0).exp() * smooth(SUN_R, 12.0, dist[k]) * ray_amt[k] * 2.2;
                }
                mote_exp[k] = (-dist[k] / 90.0).exp();

                let stat = fog_amt[k] <= 0.01
                    && !(cloud_amt[k] > 0.01 && r < CH_R)
                    && !(ray_amt[k] > 0.01 && dist[k] > SUN_R)
                    && floor_lit[k] <= 0.01;
                if stat {
                    is_static[k] = 1;
                    let cr = sr[k];
                    let cg = sg[k];
                    let cb = sb[k];
                    let floor = lift[k];
                    let peak = cr.max(cg).max(cb).max(1e-4);
                    let level = clamp01(floor + (1.0 - floor) * fast_pow090(peak) * 0.95);
                    let dither = BAYER[bayer_row + (x & 3)];
                    write_halftone_cell_peak(&mut bg_cells, k, cr, cg, cb, peak, level, dither, &lut);
                }
            }
        }

        Self {
            lut,
            sr,
            sg,
            sb,
            fog_amt,
            fog_speed,
            ray_amt,
            sun_s,
            floor_lit,
            lift,
            cloud_amt,
            abin,
            dist,
            fog,
            cloud,
            ray_a,
            ray_b,
            motes,
            bg_cells,
            cloud_r,
            cloud_g,
            cloud_b,
            ray_fall,
            mote_exp,
            is_static,
        }
    }

    pub fn render(&mut self, t: f32, cells: &mut [u8]) {
        let shift_a = 2.0 * fast_sin(t * 0.35);
        let shift_b = -t * 1.6;
        let pulse = 0.88 + 0.12 * fast_sin(t * 0.7);
        let t_scale = t * SCALE;
        let cloud_u_off = t * 0.6 * SCALE;

        cells.copy_from_slice(&self.bg_cells);

        for r in 0..H {
            let row_off = r * W;
            let fog_row = r * FW;
            let bayer_row = (r & 3) * 4;
            let in_ch = r < CH_R;
            for x in 0..W {
                let k = row_off + x;
                if self.is_static[k] != 0 {
                    continue;
                }
                let mut cr = self.sr[k];
                let mut cg = self.sg[k];
                let mut cb = self.sb[k];
                let s = self.sun_s[k];

                let fa = self.fog_amt[k];
                if fa > 0.01 {
                    let u = x as f32 + t_scale * self.fog_speed[k];
                    let ui = u.floor() as usize;
                    let uf = u - ui as f32;
                    let f0 = self.fog[fog_row + (ui % FW)];
                    let f1 = self.fog[fog_row + ((ui + 1) % FW)];
                    let a = (f0 + (f1 - f0) * uf) * fa;
                    cr = mix(cr, fog_r(s), a);
                    cg = mix(cg, fog_g(s), a);
                    cb = mix(cb, fog_b(s), a);
                }

                let ca = self.cloud_amt[k];
                if ca > 0.01 && in_ch {
                    let u = x as f32 + cloud_u_off;
                    let ui = u.floor() as usize;
                    let uf = u - ui as f32;
                    let c0 = self.cloud[fog_row + (ui % FW)];
                    let c1 = self.cloud[fog_row + ((ui + 1) % FW)];
                    let a = (c0 + (c1 - c0) * uf) * ca;
                    if a > 0.005 {
                        cr = mix(cr, self.cloud_r[k], a);
                        cg = mix(cg, self.cloud_g[k], a);
                        cb = mix(cb, self.cloud_b[k], a);
                    }
                }

                let rf = self.ray_fall[k];
                let fl = self.floor_lit[k];
                if rf > 0.0 || fl > 0.01 {
                    let ai = self.abin[k];
                    let ia = ((ai + shift_a).floor() as i32).rem_euclid(RA as i32) as usize;
                    let ib = ((ai + shift_b).floor() as i32).rem_euclid(RA as i32) as usize;
                    let beam = self.ray_a[ia] * (0.6 + 0.4 * self.ray_b[ib]) * pulse;
                    if rf > 0.0 {
                        let b = (beam - 0.3) * rf;
                        if b > 0.0 {
                            cr += b * 1.05;
                            cg += b * 0.8;
                            cb += b * 0.42;
                        } else {
                            let dim = 1.0 + b;
                            cr *= dim;
                            cg *= dim;
                            cb *= dim;
                        }
                    }
                    if fl > 0.01 {
                        let b = beam * fl * 1.1;
                        cr += b;
                        cg += b * 0.78;
                        cb += b * 0.4;
                    }
                }

                let floor = self.lift[k];
                let peak = cr.max(cg).max(cb).max(1e-4);
                let level = clamp01(floor + (1.0 - floor) * fast_pow090(peak) * 0.95);
                let dither = BAYER[bayer_row + (x & 3)];
                write_halftone_cell_peak(cells, k, cr, cg, cb, peak, level, dither, &self.lut);
            }
        }

        for &(mx, my, sp, ph, sz) in &self.motes {
            let x = ((mx + t * sp + 2.5 * fast_sin(t * 0.4 + ph)).rem_euclid(200.0) * SCALE).floor() as usize % W;
            let y = ((my + 2.0 * fast_sin(t * 0.3 + ph * 1.7) - (t * sp * 0.2).rem_euclid(6.0)) * SCALE).floor() as i32;
            if y < 0 || y >= H as i32 {
                continue;
            }
            let r = y as usize;
            let k = r * W + x;
            if self.dist[k] <= 6.0 {
                continue;
            }
            let ia = ((self.abin[k] + shift_a).floor() as i32).rem_euclid(RA as i32) as usize;
            let lit = self.ray_a[ia] * self.mote_exp[k];
            let v = (0.5 + 0.5 * sz) * (0.1 + 1.6 * lit) * (self.ray_amt[k] * 2.0).min(1.0);
            if v > 0.18 {
                let cr = v * 1.05;
                let cg = v * 0.97;
                let cb = v * 0.7;
                let peak = cr.max(cg).max(cb).max(1e-4);
                let level = clamp01(0.3 + 0.7 * fast_pow090(peak) * 0.95);
                let dither = BAYER[(r & 3) * 4 + (x & 3)];
                write_halftone_cell_peak(cells, k, cr, cg, cb, peak, level, dither, &self.lut);
            }
        }
    }
}
