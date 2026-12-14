use super::common::{
    clamp01, fast_exp, fast_pow085, fast_sin, fbm, fbm_p, hash, mix, noise, noise_p, smooth,
    write_halftone_cell_peak, PaletteLut, BAYER, H, INV_S, N, SCALE, W,
};

const POOL: f32 = 80.0;
const LEDGE: f32 = 50.0;
const BASE_X: f32 = 101.0;
const RAIN_X: f32 = 118.0;
const RAIN_Y: f32 = 116.0;
const RAIN_R: f32 = 56.0;
const SUN_X: f32 = 30.0;
const SUN_Y: f32 = -40.0;
const LOOP: f32 = 16.0;

const SKY: u8 = 0;
const CANOPY: u8 = 1;
const ROCK: u8 = 2;
const FALL: u8 = 3;
const WATER: u8 = 4;
const LEAF: u8 = 5;
const TRUNK: u8 = 6;
const VINE: u8 = 7;

const FALLS: [[f32; 6]; 4] = [
    [0.0, LEDGE - 1.0, 100.0, 100.5, 7.0, 9.5],
    [LEDGE + 1.0, POOL + 1.0, 101.0, 101.0, 14.0, 20.0],
    [31.0, POOL + 1.0, 131.0, 134.0, 1.6, 3.0],
    [37.0, POOL + 1.0, 71.0, 69.0, 1.2, 2.4],
];

const BOW: [[f32; 3]; 6] = [
    [0.55, 0.42, 0.82],
    [0.24, 0.52, 0.84],
    [0.42, 0.74, 0.34],
    [0.95, 0.82, 0.38],
    [0.94, 0.55, 0.2],
    [0.9, 0.28, 0.23],
];

const PALETTE: [[u8; 3]; 31] = [
    [0x0d, 0x26, 0x16], [0x17, 0x3d, 0x1f], [0x22, 0x5a, 0x26], [0x2f, 0x7a, 0x2c],
    [0x45, 0x98, 0x3a], [0x6b, 0xb5, 0x44], [0x9c, 0xcf, 0x55], [0xc9, 0xe2, 0x7a],
    [0x2a, 0x34, 0x36], [0x46, 0x52, 0x56], [0x6c, 0x76, 0x76], [0x9a, 0xa2, 0x9c],
    [0xf7, 0xfc, 0xfc], [0xd6, 0xee, 0xf0], [0xa8, 0xdc, 0xdf], [0x6c, 0xc5, 0xc6],
    [0x35, 0xae, 0xb0], [0x1d, 0x8b, 0x92], [0x11, 0x63, 0x6c],
    [0xc9, 0xe6, 0xef], [0x93, 0xc9, 0xe2], [0xff, 0xf1, 0xc2], [0xf2, 0xcf, 0x6b],
    [0xe5, 0x48, 0x3b], [0xf0, 0x8c, 0x34], [0x3d, 0x84, 0xd6], [0x8b, 0x6b, 0xd0],
    [0xa9, 0x2d, 0x25],
    [0x5b, 0x8f, 0x7a], [0x8f, 0xb8, 0xa0], [0x5e, 0x4a, 0x36],
];

pub struct JungleFalls {
    lut: PaletteLut,
    mat: Vec<u8>,
    shade: Vec<f32>,
    depth: Vec<u8>,
    moss: Vec<f32>,
    wet: Vec<f32>,
    fall_u: Vec<f32>,
    fall_v: Vec<f32>,
    spray: Vec<f32>,
    haze: Vec<f32>,
    vines: Vec<(f32, i32, i32, f32)>,
    vine: Vec<u8>,
    shafts: Vec<f32>,
    sky_r: Vec<f32>,
    sky_g: Vec<f32>,
    sky_b: Vec<f32>,
    wat_near: Vec<f32>,
    wat_d: Vec<f32>,
    wat_refl: Vec<f32>,
    wat_boil: Vec<f32>,
    wat_zone: Vec<f32>,
    bow_sin: Vec<f32>,
    bow_r: Vec<f32>,
    bow_g: Vec<f32>,
    bow_b: Vec<f32>,
}

#[inline]
fn ctop(x: f32) -> f32 {
    let d = (x - 100.0) / 9.0;
    17.0 + 4.0 * fbm_p(x * 0.06, 1.3, 3, 0.0) + 2.5 * (-d * d).exp()
}

#[inline]
fn crown(x: f32) -> f32 {
    ctop(x) - 2.0 - 7.0 * fbm_p(x * 0.11, 5.1, 3, 0.0)
}

#[inline]
fn edge(y: f32, layer: usize, side: usize) -> f32 {
    let s = (layer * 7 + side * 31) as f32;
    let base = [64.0f32, 52.0, 36.0][layer] - side as f32 * 3.0;
    let wob = [7.0f32, 10.0, 14.0][layer];
    base + wob * (fbm_p(y * (0.08 + layer as f32 * 0.02), s, 3, 0.0) - 0.5)
        - [16.0f32, 14.0, 4.0][layer] * smooth(70.0, 98.0, y)
}

#[inline]
fn canopy(d: f32, layer: usize, side: usize) -> f32 {
    [26.0f32, 28.0, 34.0][layer]
        * smooth([0.0, 4.0, 8.0][layer], [22.0, 26.0, 32.0][layer], d)
        - 8.0 * fbm_p(d * 0.14, (40 + layer * 3 + side * 9) as f32, 3, 0.0)
}

impl JungleFalls {
    pub fn new() -> Self {
        let lut = PaletteLut::new(&PALETTE);
        let mut mat = vec![0u8; N];
        let mut shade = vec![0.0f32; N];
        let mut depth = vec![0u8; N];
        let mut moss = vec![0.0f32; N];
        let mut wet = vec![0.0f32; N];
        let mut fall_u = vec![0.0f32; N];
        let mut fall_v = vec![0.0f32; N];
        let mut spray = vec![0.0f32; N];

        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..W {
                let k = r * W + x;
                let px = (x as f32 + 0.5) * INV_S;
                let ct = ctop(px);
                if y < crown(px) {
                    mat[k] = SKY;
                } else if y < ct {
                    mat[k] = CANOPY;
                    let n = fbm_p(px * 0.3, y * 0.3, 3, 0.0);
                    shade[k] = clamp01(0.3 + (n - fbm_p((px - 1.0) * 0.3, (y - 1.0) * 0.3, 3, 0.0)) * 8.0 + 0.4 * smooth(ct, ct - 6.0, y));
                } else if y < POOL + 0.5 {
                    mat[k] = ROCK;
                    let n = fbm_p(px * 0.1, y * 0.07, 4, 0.0);
                    let nl = fbm_p((px - 1.5) * 0.1, (y - 1.0) * 0.07, 4, 0.0);
                    let seam = noise_p(px * 0.45, y * 0.05, 0);
                    shade[k] = clamp01(0.4 + (n - nl) * 9.0 + 0.4 * (n - 0.5) - 0.3 * smooth(0.6, 0.85, seam));
                    let m = fbm_p(px * 0.09 + 20.0, y * 0.16, 3, 0.0);
                    moss[k] = clamp01(0.8 * smooth(0.58, 0.7, m) + 0.8 * smooth(ct + 4.0, ct, y));
                    if (px - 101.0).abs() < 26.0 - 4.0 * fbm_p(px * 0.2, 4.0, 2, 0.0) && y >= LEDGE - 1.5 && y < LEDGE + 2.5 {
                        shade[k] = if y < LEDGE { 0.95 } else { 0.3 - 0.1 * (y - LEDGE) };
                        moss[k] = if y < LEDGE { 1.0 } else { 0.2 };
                    }
                } else {
                    mat[k] = WATER;
                }

                if mat[k] == ROCK {
                    let mut near = 99.0f32;
                    for &[lip, foot, c0, c1, w0, w1] in &FALLS {
                        let top = if lip != 0.0 { lip } else { ct - 0.5 };
                        if y < top - 1.0 || y >= foot {
                            continue;
                        }
                        let f = (y - top) / (foot - top);
                        let cx = mix(c0, c1, f);
                        let hw = mix(w0, w1, f) * (1.0 + 0.14 * (noise_p(y * 0.3, c0, 0) - 0.5));
                        let d = (px - cx).abs() - hw;
                        if d < 0.0 && y >= top {
                            mat[k] = FALL;
                            fall_u[k] = (px - cx) / hw;
                            fall_v[k] = y - top;
                        }
                        near = near.min(d);
                    }
                    wet[k] = smooth(6.0, 0.0, near);
                }

                for layer in 0..3 {
                    let in_l = px < edge(y, layer, 0) && y > canopy(px, layer, 0);
                    let in_r = (200.0 - px) < edge(y, layer, 1) && y > canopy(200.0 - px, layer, 1);
                    if !in_l && !in_r {
                        continue;
                    }
                    mat[k] = LEAF;
                    depth[k] = layer as u8;
                    let f = 0.24 - layer as f32 * 0.04;
                    let n = fbm_p(px * f + (layer * 9) as f32, y * f, 4, 0.0);
                    let nl = fbm_p((px - 1.5) * f + (layer * 9) as f32, (y - 1.5) * f, 4, 0.0);
                    shade[k] = clamp01((n - 0.3) * 1.8) * clamp01(0.4 + (n - nl) * 12.0);
                }

                let d0 = (px - BASE_X) / 36.0;
                let d1 = (px - 100.0) / 17.0;
                spray[k] = (-d0 * d0).exp() * smooth(POOL - 38.0, POOL - 2.0, y) * smooth(POOL + 8.0, POOL, y)
                    + 0.7 * (-d1 * d1).exp() * smooth(LEDGE - 14.0, LEDGE - 1.0, y) * smooth(LEDGE + 9.0, LEDGE + 1.0, y);
            }
        }

        let stamp = |mat: &mut [u8], depth: &mut [u8], shade: &mut [f32], cx: f32, cy: f32, rad: f32, s: f32| {
            let y0 = ((cy - rad) * SCALE).floor() as i32;
            let y1 = ((cy + rad) * SCALE).ceil() as i32;
            let x0 = ((cx - rad) * SCALE).floor() as i32;
            let x1 = ((cx + rad) * SCALE).ceil() as i32;
            for yy in y0..=y1 {
                for xx in x0..=x1 {
                    if xx < 0 || xx >= W as i32 || yy < 0 || yy >= H as i32 {
                        continue;
                    }
                    let ox = (xx as f32 + 0.5) * INV_S - cx;
                    let oy = (yy as f32 + 0.5) * INV_S - cy;
                    if ox * ox + oy * oy > rad * rad + 0.15 {
                        continue;
                    }
                    let k = (yy as usize) * W + (xx as usize);
                    mat[k] = LEAF;
                    depth[k] = 2;
                    shade[k] = s;
                }
            }
        };

        let frond = |mat: &mut [u8], depth: &mut [u8], shade: &mut [f32], x0: f32, y0: f32, ang: f32, len: f32, droop: f32, seed: i32| {
            let dx = ang.cos();
            let dy = ang.sin();
            let steps = (len * 3.0).ceil() as i32;
            for i in 0..=steps {
                let s = i as f32 / steps as f32;
                let x = x0 + dx * len * s;
                let y = y0 + dy * len * s + droop * s * s * len;
                let tx = dx;
                let ty = dy + 2.0 * droop * s;
                let tl = tx.hypot(ty);
                stamp(mat, depth, shade, x, y, 0.7, 0.6);
                if i % 3 != 0 {
                    continue;
                }
                let leaf = (1.2 + 4.2 * (std::f32::consts::PI * (s * 1.1).min(1.0)).sin()) * (0.8 + 0.4 * hash(i, seed));
                for &side in &[-1.0f32, 1.0] {
                    let lx = (-ty / tl) * side - (0.4 * tx) / tl;
                    let ly = (tx / tl) * side - (0.4 * ty) / tl + 0.5;
                    let ll = lx.hypot(ly);
                    let up = ly / ll < 0.2;
                    let mut j = 1.0f32;
                    while j <= leaf {
                        let sh = if up { 0.95 - 0.3 * (j / leaf) } else { 0.5 - 0.2 * (j / leaf) };
                        stamp(mat, depth, shade, x + (lx / ll) * j, y + (ly / ll) * j, 0.45, sh);
                        j += 0.8;
                    }
                }
            }
        };

        let palm = |mat: &mut [u8], depth: &mut [u8], shade: &mut [f32], rx: f32, ry: f32, qx: f32, qy: f32, kx: f32, ky: f32, seed: i32| {
            for i in 0..=360 {
                let s = i as f32 / 360.0;
                let omt = 1.0 - s;
                let x = omt * omt * rx + 2.0 * omt * s * qx + s * s * kx;
                let y = omt * omt * ry + 2.0 * omt * s * qy + s * s * ky;
                let rad = 2.8 - 1.2 * s;
                for yy in ((y - rad) * SCALE).floor() as i32..=((y + rad) * SCALE).ceil() as i32 {
                    for xx in ((x - rad) * SCALE).floor() as i32..=((x + rad) * SCALE).ceil() as i32 {
                        if xx < 0 || xx >= W as i32 || yy < 0 || yy >= H as i32 {
                            continue;
                        }
                        let ox = (xx as f32 + 0.5) * INV_S - x;
                        let oy = (yy as f32 + 0.5) * INV_S - y;
                        if ox * ox + oy * oy > rad * rad {
                            continue;
                        }
                        let k = (yy as usize) * W + (xx as usize);
                        mat[k] = TRUNK;
                        shade[k] = clamp01(0.4 - 0.6 * (ox / rad)) * if yy % 3 == 0 { 0.65 } else { 1.0 };
                    }
                }
            }
            let n = 8;
            for i in 0..n {
                let a = -std::f32::consts::PI * 1.1
                    + (i as f32 / (n - 1) as f32) * std::f32::consts::PI * 1.2
                    + 0.25 * (hash(i, seed) - 0.5);
                let len = 19.0 + 9.0 * hash(i, seed + 1);
                frond(mat, depth, shade, kx, ky, a, len, 0.3 + 0.35 * hash(i, seed + 2), seed * 10 + i);
            }
        };

        palm(&mut mat, &mut depth, &mut shade, 16.0, 104.0, 18.0, 56.0, 42.0, 15.0, 3);
        palm(&mut mat, &mut depth, &mut shade, 188.0, 104.0, 190.0, 54.0, 160.0, 12.0, 7);

        let ferns: [(i32, i32, f32); 6] = [
            (4, 101, 1.0), (26, 102, 1.0), (46, 103, 1.0),
            (196, 101, -1.0), (174, 102, -1.0), (156, 103, -1.0),
        ];
        for (fx, fy, dir) in ferns {
            for i in 0..5 {
                let a = -std::f32::consts::FRAC_PI_2 + dir * (0.25 + i as f32 * 0.32) + 0.15 * (hash(fx, i) - 0.5);
                frond(&mut mat, &mut depth, &mut shade, fx as f32, fy as f32, a, 13.0 + 6.0 * hash(i, fx), 0.55, fx * 3 + i);
            }
        }

        let mut vines = Vec::new();
        for i in 0..10 {
            let left = i < 5;
            let x = if left {
                62.0 + i as f32 * 4.6 + hash(i, 1) * 2.0
            } else {
                118.0 + (i - 5) as f32 * 4.8 + hash(i, 2) * 2.0
            };
            if (x - 100.0).abs() < 12.0 {
                continue;
            }
            vines.push((
                x,
                (ctop(x) * SCALE).floor() as i32 - 1,
                ((14.0 + 26.0 * hash(i, 3)) * SCALE) as i32,
                hash(i, 4) * 6.28,
            ));
        }

        let mut haze = vec![0.0f32; N];
        for k in 0..N {
            haze[k] = fbm_p(((k % W) as f32 + 0.5) * INV_S * 0.04, ((k / W) as f32 + 0.5) * INV_S * 0.1, 3, 0.0);
        }

        let mut sky_r = vec![0.0f32; N];
        let mut sky_g = vec![0.0f32; N];
        let mut sky_b = vec![0.0f32; N];
        let mut wat_near = vec![0.0f32; N];
        let mut wat_d = vec![0.0f32; N];
        let mut wat_refl = vec![0.0f32; N];
        let mut wat_boil = vec![0.0f32; N];
        let mut wat_zone = vec![0.0f32; N];
        let mut bow_sin = vec![0.0f32; N];
        let mut bow_r = vec![0.0f32; N];
        let mut bow_g = vec![0.0f32; N];
        let mut bow_b = vec![0.0f32; N];

        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..W {
                let k = r * W + x;
                let px = (x as f32 + 0.5) * INV_S;
                if mat[k] == SKY {
                    let v = y / 20.0;
                    let ds = (px - SUN_X).hypot(y - SUN_Y);
                    let sun = (-ds / 60.0).exp() * 0.5;
                    let veil = 0.9 + 0.15 * haze[k];
                    sky_r[k] = (0.5 + 0.35 * v) * veil + sun;
                    sky_g[k] = (0.74 + 0.18 * v) * veil + sun * 0.95;
                    sky_b[k] = (0.9 + 0.06 * v) * veil + sun * 0.7;
                } else if mat[k] == WATER {
                    let dx = (px - BASE_X) / 1.6;
                    let dy = (y - POOL) * 3.2;
                    let d = (dx * dx + dy * dy).sqrt();
                    wat_d[k] = d;
                    wat_near[k] = (-d / 30.0).exp();
                    let mut rf = 0.0f32;
                    let mut bl = 0.0f32;
                    let sm_y = smooth(100.0, POOL + 4.0, y);
                    let sm_b = smooth(POOL + 6.0, POOL, y);
                    for &[_, _, _, c1, _, w1] in &FALLS {
                        let rd = (px - c1) / (w1 * 0.9);
                        rf += (-rd * rd).exp() * sm_y;
                        if w1 < 5.0 {
                            let bd = (px - c1) / 5.0;
                            bl += (-bd * bd).exp() * sm_b;
                        }
                    }
                    wat_refl[k] = rf;
                    wat_boil[k] = bl;
                    let zd = (px - BASE_X) / 25.0;
                    wat_zone[k] = (-zd * zd).exp() * smooth(POOL + 15.0, POOL, y);
                }
                let dr = (px - RAIN_X).hypot(y - RAIN_Y) - RAIN_R;
                if dr > -6.0 && dr < 6.0 {
                    let q = ((dr + 6.0) / 12.0) * (BOW.len() - 1) as f32;
                    let i = (q.floor() as usize).min(BOW.len() - 2);
                    let f = q - i as f32;
                    bow_sin[k] = ((dr + 6.0) / 12.0 * std::f32::consts::PI).sin();
                    bow_r[k] = mix(BOW[i][0], BOW[i + 1][0], f);
                    bow_g[k] = mix(BOW[i][1], BOW[i + 1][1], f);
                    bow_b[k] = mix(BOW[i][2], BOW[i + 1][2], f);
                }
            }
        }

        Self {
            lut,
            mat,
            shade,
            depth,
            moss,
            wet,
            fall_u,
            fall_v,
            spray,
            haze,
            vines,
            vine: vec![0u8; N],
            shafts: vec![0.0f32; 280],
            sky_r,
            sky_g,
            sky_b,
            wat_near,
            wat_d,
            wat_refl,
            wat_boil,
            wat_zone,
            bow_sin,
            bow_r,
            bow_g,
            bow_b,
        }
    }

    pub fn render(&mut self, t: f32, cells: &mut [u8]) {
        self.vine.fill(0);
        for &(vx, top, len, ph) in &self.vines {
            let vxi = vx as i32;
            for i in 0..len {
                let s = i as f32 / len as f32;
                let r = top + i;
                let x_log = vx - 0.5 + 0.9 * s * s * (t * 0.9 + ph).sin() + 1.5 * ((i as f32 * INV_S) * 0.15 + ph).sin();
                let x = (x_log * SCALE).round() as i32;
                if x < 0 || x >= W as i32 || r < 0 || r >= H as i32 {
                    continue;
                }
                self.vine[(r as usize) * W + (x as usize)] = 1;
                if hash(i, vxi) > 0.5 {
                    let lx = x + if hash(vxi, i) > 0.5 { 1 } else { -1 };
                    if lx >= 0 && lx < W as i32 {
                        self.vine[(r as usize) * W + (lx as usize)] = 2;
                    }
                }
            }
        }

        for i in 0..self.shafts.len() {
            let p = i as f32 - 70.0;
            self.shafts[i] = smooth(0.55, 0.8, noise(p * 0.16 + t * 0.04, 3.1 + t * 0.08)) * smooth(-20.0, 50.0, p);
        }

        let t6 = (t * 6.0) as i32 * 13;
        let t17 = t * 1.7;
        let t45 = t * 4.5;
        let t05 = t * 0.5;
        let t20 = t * 2.0;
        let t13_sin = fast_sin(t * 1.3) * 0.6;
        let t12 = t * 1.2;
        let t025 = t * 0.25;
        let t055 = t * 0.55;

        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            let row_off = r * W;
            let bayer_row = (r & 3) * 4;
            let shaft_y = smooth(100.0, 10.0, y) * 0.75;
            let y_m_t05 = y * 0.6 - t05;
            let y_m_t20 = y * 0.8 - t20;
            let y_m_t12 = y * 0.4 - t12;
            let y_spray = y * 0.08 + t055;
            let v_wat = (y - POOL) / (100.0 - POOL);
            let y62 = -0.62 * y + 70.0;

            for x in 0..W {
                let k = row_off + x;
                let px = (x as f32 + 0.5) * INV_S;
                let mut m = self.mat[k];
                let mut cr = 0.0f32;
                let mut cg = 0.0f32;
                let mut cb = 0.0f32;
                let mut floor = 0.15f32;
                let mut air = 1.0f32;

                if self.vine[k] != 0 && m != TRUNK && !(m == LEAF && self.depth[k] == 2) {
                    m = VINE;
                }

                match m {
                    SKY => {
                        cr = self.sky_r[k];
                        cg = self.sky_g[k];
                        cb = self.sky_b[k];
                        floor = 0.3;
                    }
                    CANOPY => {
                        let s = self.shade[k];
                        cr = 0.24 + 0.32 * s;
                        cg = 0.42 + 0.4 * s;
                        cb = 0.28 + 0.22 * s;
                        floor = 0.2;
                    }
                    ROCK => {
                        let s = self.shade[k];
                        let w = self.wet[k];
                        let mo = self.moss[k];
                        cr = (0.07 + 0.27 * s) * (1.0 - 0.4 * w);
                        cg = (0.09 + 0.28 * s) * (1.0 - 0.35 * w);
                        cb = (0.1 + 0.28 * s) * (1.0 - 0.3 * w);
                        let g = 0.25 + 0.75 * s;
                        cr = mix(cr, 0.12 * g + 0.02, mo * 0.8);
                        cg = mix(cg, 0.48 * g + 0.05, mo * 0.8);
                        cb = mix(cb, 0.1 * g + 0.02, mo * 0.8);
                        if w > 0.3 && hash(x as i32 + t6, r as i32) > 0.95 {
                            cr += 0.5 * w;
                            cg += 0.55 * w;
                            cb += 0.55 * w;
                        }
                        floor = 0.05;
                    }
                    FALL => {
                        let u = self.fall_u[k];
                        let v = self.fall_v[k];
                        let speed = 8.0 + 1.4 * v;
                        let s1 = noise(px * 0.65, (y - t * speed) * 0.09);
                        let s2 = noise(px * 1.4 + 31.0, (y - t * speed * 1.3) * 0.2);
                        let s = 0.6 * s1 + 0.4 * s2;
                        let lip = smooth(4.0, 0.0, v);
                        let edge_k = smooth(1.0, 0.55, u.abs());
                        let white = clamp01(smooth(0.28, 0.68, s) * (0.6 + 0.4 * edge_k) + 0.3 * edge_k);
                        cr = mix(0.3, 0.98, white);
                        cg = mix(0.56, 1.0, white);
                        cb = mix(0.6, 1.0, white);
                        cr = mix(cr, 0.25 + 0.5 * s, lip);
                        cg = mix(cg, 0.72 + 0.25 * s, lip);
                        cb = mix(cb, 0.72 + 0.25 * s, lip);
                        let thin = (1.0 - edge_k) * (1.0 - smooth(0.35, 0.62, s));
                        cr = mix(cr, 0.08, thin);
                        cg = mix(cg, 0.11, thin);
                        cb = mix(cb, 0.12, thin);
                        floor = 0.2;
                        air = 0.5;
                    }
                    WATER => {
                        let d = self.wat_d[k];
                        let near = self.wat_near[k];
                        cr = 0.05 + 0.2 * near - 0.03 * v_wat;
                        cg = 0.45 + 0.3 * near - 0.15 * v_wat;
                        cb = 0.48 + 0.28 * near - 0.14 * v_wat;

                        let rip = fast_sin(d * 0.42 - t45) * 0.5 + 0.5;
                        let brk = noise(px * 0.12, y_m_t05);
                        let crest = smooth(0.7, 0.95, rip) * smooth(0.35, 0.7, brk) * (0.5 + 0.5 * near);
                        cr += 0.55 * crest;
                        cg += 0.5 * crest;
                        cb += 0.45 * crest;

                        let wob = smooth(0.4, 0.9, noise(px * 0.5, y_m_t20));
                        let refl = self.wat_refl[k] * wob;
                        cr += 0.25 * refl;
                        cg += 0.28 * refl;
                        cb += 0.28 * refl;

                        let ch = fbm(px * 0.16 + t13_sin, y_m_t12, 2);
                        let foam = clamp01(smooth(0.4, 0.6, ch) * self.wat_zone[k] * 1.7 + smooth(0.78, 0.92, brk) * near * 0.7 + self.wat_boil[k] * ch);
                        cr = mix(cr, 0.96, foam);
                        cg = mix(cg, 0.99, foam);
                        cb = mix(cb, 1.0, foam);
                        floor = 0.15;
                    }
                    LEAF => {
                        let lay = self.depth[k];
                        let flick = if lay == 2 {
                            0.1 * fast_sin(t17 + hash((x >> 2) as i32, (r >> 2) as i32) * 6.28)
                        } else {
                            0.0
                        };
                        let b = clamp01(self.shade[k] * if lay == 2 { 1.1 } else { 1.0 } + if lay == 2 { 0.06 } else { 0.0 } + flick);
                        if lay == 0 {
                            cr = 0.12 + 0.3 * b;
                            cg = 0.28 + 0.42 * b;
                            cb = 0.2 + 0.24 * b;
                            air = 0.9;
                            floor = 0.12;
                        } else if lay == 1 {
                            cr = 0.03 + 0.3 * b * b;
                            cg = 0.1 + 0.55 * b;
                            cb = 0.03 + 0.1 * b;
                            air = 0.55;
                            floor = 0.04;
                        } else {
                            cr = 0.01 + 0.55 * b * b * b;
                            cg = 0.03 + 0.78 * b * b;
                            cb = 0.01 + 0.14 * b * b;
                            air = 0.15;
                            floor = 0.0;
                        }
                    }
                    TRUNK => {
                        let s = self.shade[k];
                        cr = 0.1 + 0.55 * s * s;
                        cg = 0.085 + 0.47 * s * s;
                        cb = 0.06 + 0.34 * s * s;
                        air = 0.15;
                        floor = 0.1;
                    }
                    _ => {
                        if self.vine[k] == 2 {
                            cr = 0.4;
                            cg = 0.78;
                            cb = 0.2;
                        } else {
                            cr = 0.12;
                            cg = 0.3;
                            cb = 0.1;
                        }
                        air = 0.4;
                        floor = 0.0;
                    }
                }

                let e = self.spray[k] * air;
                if e > 0.02 {
                    let dn = fbm(px * 0.05 - t025, y_spray, 2);
                    let mist = clamp01(e * (smooth(0.3, 0.7, dn) * 1.1 + 0.15));
                    cr = mix(cr, 0.9, mist * 0.85);
                    cg = mix(cg, 0.96, mist * 0.85);
                    cb = mix(cb, 0.97, mist * 0.85);

                    let bs = self.bow_sin[k];
                    if bs > 0.0 {
                        let a = (bs * (0.35 + mist * 1.6 + e * 0.6)).min(0.85);
                        cr = mix(cr, self.bow_r[k], a);
                        cg = mix(cg, self.bow_g[k], a);
                        cb = mix(cb, self.bow_b[k], a);
                    }
                }

                let si = ((px + y62) as i32).clamp(0, 279) as usize;
                let sh = self.shafts[si] * shaft_y * air;
                if sh > 0.0 {
                    cr = mix(cr, 1.0, sh * 0.9);
                    cg = mix(cg, 0.94, sh * 0.85);
                    cb = mix(cb, 0.7, sh * 0.7);
                }

                let peak = cr.max(cg).max(cb).max(1e-4);
                let level = clamp01(floor + (1.0 - floor) * fast_pow085(peak) * 0.95);
                let dither = BAYER[bayer_row + (x & 3)];
                let step = (level * 3.0 + dither).round().clamp(0.0, 3.0) as usize;
                let off = k * 4;
                if step == 0 {
                    unsafe {
                        core::ptr::write_unaligned(cells.as_mut_ptr().add(off) as *mut u32, 255u32);
                    }
                } else {
                    let want = ((level + 0.06) / super::common::COVER[step]).min(1.0);
                    let s = ((0.3 + 0.7 * want) / peak).min(2.2);
                    let rgba = self.lut.nearest_rgba(cr * s, cg * s, cb * s);
                    unsafe {
                        core::ptr::write_unaligned(
                            cells.as_mut_ptr().add(off) as *mut u32,
                            rgba | ((step - 1) as u32),
                        );
                    }
                }
            }
        }

        let ph = (t.rem_euclid(LOOP)) / LOOP;
        for b in 0..2 {
            let bf = b as f32;
            let bx = -30.0 + ph * 270.0 - bf * 24.0;
            let by = 29.0 + bf * 6.0 + 2.5 * (ph * std::f32::consts::PI * 4.0 + bf).sin();
            let flap = (t * 7.0 + bf * 2.1).sin();
            let r0 = ((by - 10.0) * SCALE).floor() as i32;
            let r1 = ((by + 10.0) * SCALE).ceil() as i32;
            let x0 = ((bx - 18.0) * SCALE).floor() as i32;
            let x1 = ((bx + 8.0) * SCALE).ceil() as i32;
            for r in r0..=r1 {
                for x in x0..=x1 {
                    if x < 0 || x >= W as i32 || r < 0 || r >= H as i32 {
                        continue;
                    }
                    let lx = (x as f32 + 0.5) * INV_S - bx;
                    let ly = (r as f32 + 0.5) * INV_S - by;
                    let mut c: i32 = -1;
                    let tl = -lx - 4.0;
                    if tl > 0.0 && tl < 13.0 && (ly - tl * 0.1).abs() < 1.3 * (1.0 - tl / 14.0) {
                        c = if tl > 8.0 { 25 } else { 23 };
                    }
                    if (lx / 4.6).powi(2) + (ly / 1.7).powi(2) < 1.0 {
                        c = 23;
                    }
                    if (lx - 4.4).powi(2) + (ly + 0.6).powi(2) < 2.6 {
                        c = if lx > 4.6 && ly < -0.6 { 12 } else { 23 };
                    }
                    if lx > 5.6 && lx < 7.2 && ly > -1.0 && ly < 1.0 {
                        c = 13;
                    }
                    let tip = -flap * 8.0;
                    let reach = 1.0 - (lx + 0.5).abs() / 3.8;
                    if reach > 0.0 && tip.abs() > 0.8 {
                        let f = ly / (tip * reach);
                        if f > 0.15 && f < 1.0 {
                            c = if f < 0.4 { 27 } else if f < 0.58 { 22 } else { 25 };
                        }
                    }
                    if c < 0 {
                        continue;
                    }
                    let off = ((r as usize) * W + (x as usize)) * 4;
                    let col = PALETTE[c as usize];
                    cells[off] = 2; // '●'
                    cells[off + 1] = col[0];
                    cells[off + 2] = col[1];
                    cells[off + 3] = col[2];
                }
            }
        }
    }
}
