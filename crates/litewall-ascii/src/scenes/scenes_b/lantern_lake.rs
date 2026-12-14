use super::common::{
    clamp01, fast_exp, fast_pow085, fast_sin, fbm_p, hash, mix, noise, noise_p, smooth,
    write_halftone_cell_peak, PaletteLut, BAYER, H, INV_S, N, SCALE, W,
};

const WL: f32 = 64.0;
const WL_R: usize = 96;
const S: usize = WL_R * W;
const SRC: f32 = 100.0;
const BX: f32 = 108.5;
const BW: f32 = 90.0;
const SC: f32 = 1.4;
const FX: f32 = BX - 3.0 * SC;
const CYCLE: f32 = 20.0;
const LET_GO: f32 = 3.0;
const LIT: f32 = 6.0;
const HELD: f32 = 5.0 * SC;

const AIR: u8 = 0;
const FAR: u8 = 1;
const BACK: u8 = 2;
const PEAK: u8 = 3;
const TREE: u8 = 4;

const PALETTE: [[u8; 3]; 43] = [
    [0x14, 0x1b, 0x30], [0x1c, 0x2a, 0x52], [0x22, 0x34, 0x6a], [0x2a, 0x40, 0x80], [0x32, 0x4c, 0x96], [0x3c, 0x58, 0xa8],
    [0x33, 0x30, 0x6e], [0x43, 0x3c, 0x88], [0x54, 0x44, 0x9a],
    [0x62, 0x40, 0x7e], [0x7a, 0x4a, 0x88], [0x93, 0x4e, 0x86],
    [0xa4, 0x54, 0x6e], [0xbc, 0x5e, 0x66], [0xd0, 0x6a, 0x62],
    [0xdc, 0x76, 0x50], [0xe8, 0x84, 0x44], [0xf0, 0x92, 0x38],
    [0xd4, 0x58, 0x1a], [0xea, 0x6c, 0x1e], [0xf7, 0x82, 0x26], [0xff, 0x95, 0x30], [0xff, 0xa8, 0x3c], [0xff, 0xbb, 0x4e], [0xff, 0xcc, 0x66], [0xff, 0xdc, 0x86], [0xff, 0xe8, 0xa8],
    [0xff, 0xf3, 0xcf], [0xff, 0xfb, 0xec],
    [0xb8, 0x34, 0x1a], [0xd8, 0x44, 0x20],
    [0x2f, 0x37, 0x48], [0x4f, 0x58, 0x6c], [0x5e, 0x5a, 0x7e], [0x7a, 0x6a, 0x8c],
    [0x5a, 0x32, 0x20], [0x7c, 0x46, 0x28],
    [0x4a, 0x55, 0x78], [0x5d, 0x6a, 0x92], [0x73, 0x81, 0xab],
    [0xc4, 0xcd, 0xec], [0xe4, 0xe9, 0xfb], [0xff, 0xff, 0xff],
];

const STAR_IDX: usize = PALETTE.len() - 3;
const SL_IDX: usize = STAR_IDX - 3;

const PEAKS: [[f32; 3]; 4] = [[22.0, 42.0, 1.2], [-4.0, 33.0, 0.9], [172.0, 33.0, 1.05], [215.0, 22.0, 0.6]];
const SHOULDERS: [[f32; 3]; 4] = [[50.0, 25.0, 1.0], [64.0, 12.0, 0.75], [150.0, 17.0, 0.95], [196.0, 21.0, 0.75]];
const DISTANT: [[f32; 3]; 4] = [[98.0, 17.0, 0.42], [122.0, 14.0, 0.5], [82.0, 12.0, 0.45], [140.0, 11.0, 0.5]];

const HUES: [[f32; 3]; 6] = [
    [0.22, 0.36, 1.0], [0.46, 0.36, 1.0], [0.76, 0.42, 0.92],
    [1.0, 0.48, 0.58], [1.0, 0.54, 0.34], [1.0, 0.58, 0.2],
];

const ARMS_UP: [[f32; 2]; 3] = [[1.3, 9.4], [3.0, 11.5], [2.0, 14.1]];
const ARMS_DOWN: [[f32; 2]; 3] = [[1.3, 9.4], [2.0, 6.6], [1.9, 4.4]];
const ARMS_CHEST: [[f32; 2]; 3] = [[1.3, 9.4], [2.4, 7.2], [1.2, 6.0]];

struct Flight {
    i: i32,
    s: f32,
    v: f32,
    life: f32,
    off: f32,
    wd: f32,
    sw: f32,
    sf: f32,
    ph: f32,
    f1: f32,
    f2: f32,
    out: bool,
    wide: bool,
}

struct CloseLantern {
    i: i32,
    s: f32,
    v: f32,
    x: f32,
    path: f32,
    life: f32,
    off: f32,
    wd: f32,
    sw: f32,
    sf: f32,
    ph: f32,
}

pub struct LanternLake {
    lut: PaletteLut,
    mat: Vec<u8>,
    sr: Vec<f32>,
    sg: Vec<f32>,
    sb: Vec<f32>,
    take: Vec<f32>,
    far: Vec<u8>,
    floor_s: Vec<f32>,
    shore_lights: Vec<(usize, usize, f32)>,
    stars: Vec<(usize, f32, f32, f32)>,
    gap: Vec<u8>,
    shore: Vec<Flight>,
    close: Vec<CloseLantern>,
    box_x: i32,
    box_r: i32,
    box_w: usize,
    box_h: usize,
    hulls: Vec<u8>,
    shape: Vec<u8>,
    hide: Vec<u8>,
    road_x: Vec<f32>,
    road_w: Vec<f32>,
    road_a: Vec<f32>,
    r_buf: Vec<f32>,
    g_buf: Vec<f32>,
    b_buf: Vec<f32>,
    fl_buf: Vec<f32>,
}

#[inline]
fn seg(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let dx = bx - ax;
    let dy = by - ay;
    let k = clamp01(((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy));
    let ex = ax + dx * k - px;
    let ey = ay + dy * k - py;
    (ex * ex + ey * ey).sqrt()
}

fn range_at(x: f32, peaks: &[[f32; 3]; 4], seed: f32, rough: f32) -> (f32, f32) {
    let mut m = -99.0f32;
    let mut px = 0.0f32;
    for &[cx, h, s] in peaks {
        let v = h - (x - cx).abs() * s;
        if v > m {
            m = v;
            px = cx;
        }
    }
    let j = rough * (fbm_p(x * 0.09, seed, 3, 0.0) - 0.5) + rough * 0.45 * (noise_p(x * 0.45, seed + 5.0, 0) - 0.5);
    (m + j * (m.max(0.0) / 6.0).min(1.0), px)
}

#[inline]
fn inside(u: f32, v: f32) -> bool {
    if v < 0.0 || v > 1.0 {
        return false;
    }
    let mut hw = 0.34 - 0.08 * v;
    if v < 0.14 {
        hw *= (1.0 - 0.6 * ((0.14 - v) / 0.14).powi(2)).sqrt();
    }
    u <= hw && u >= -hw
}

#[inline(always)]
fn dome_at(x: f32, y: f32) -> f32 {
    let up = (WL - 6.0 - y).max(0.0);
    let dx = (x - SRC - 0.3 * up) / (44.0 + up);
    (-dx * dx).exp() * (0.6 * (-up / 14.0).exp() + 0.4 * (-up / 40.0).exp())
}

#[inline]
fn hue_at(w: f32, j: usize) -> f32 {
    let f = clamp01(w) * 5.0;
    let i = (f.floor() as usize).min(4);
    mix(HUES[i][j], HUES[i + 1][j], f - i as f32)
}

#[inline]
fn gunwale(dx: f32) -> f32 {
    2.4 + (if dx > 0.0 { 3.0 } else { 1.8 }) * smooth(4.0, 12.5, dx.abs()).powi(2)
}

#[inline]
fn hull_fn(dx: f32, up: f32) -> bool {
    up <= gunwale(dx) && up > -0.6 && dx.abs() <= 12.5 - (1.8 - up).max(0.0) * 2.4
}

fn body_fn(dx: f32, up: f32, arms: &[[f32; 2]; 3]) -> bool {
    if (dx * dx) / 1.3 + (up - 11.2).powi(2) / 1.5 < 1.0 {
        return true;
    }
    if up <= 9.8 && up > 1.0 && dx.abs() <= 1.35 + 0.5 * smooth(9.8, 2.0, up) {
        return true;
    }
    let ax = dx.abs();
    seg(ax, up, arms[0][0], arms[0][1], arms[1][0], arms[1][1]) < 0.66
        || seg(ax, up, arms[1][0], arms[1][1], arms[2][0], arms[2][1]) < 0.58
}

impl LanternLake {
    pub fn new() -> Self {
        let lut = PaletteLut::new(&PALETTE[..SL_IDX]);
        let mut mat = vec![0u8; S];
        let mut sr = vec![0.0f32; S];
        let mut sg = vec![0.0f32; S];
        let mut sb = vec![0.0f32; S];
        let mut take = vec![0.0f32; S];
        let mut far = vec![0u8; S];

        let mut back_top = [0.0f32; W];
        let mut back_x = [0.0f32; W];
        let mut front_top = [0.0f32; W];
        let mut front_x = [0.0f32; W];
        let mut far_top = [0.0f32; W];
        for x in 0..W {
            let xf = (x as f32 + 0.5) * INV_S;
            let (hb, pb) = range_at(xf, &PEAKS, 3.1, 4.0);
            let (hf, pf) = range_at(xf, &SHOULDERS, 7.7, 3.0);
            let (hd, _) = range_at(xf, &DISTANT, 11.3, 2.2);
            back_top[x] = WL - hb.max(0.0);
            back_x[x] = pb;
            front_top[x] = WL - hf.max(0.0);
            front_x[x] = pf;
            far_top[x] = WL - hd.max(0.0);
        }

        let slope = |sr: &mut [f32], sg: &mut [f32], sb: &mut [f32], k: usize, x: usize, y: f32, top: f32, px: f32, haze: f32, relief: f32, edge: f32, warm: f32| -> f32 {
            let xc = (x as f32 + 0.5) * INV_S;
            let depth = y - top;
            let inward = if px < SRC { 1.0 } else { -1.0 };
            let ridge = px + (depth + 1.0) * 0.6 * (noise_p(y * 0.1, px, 0) - 0.5);
            let face = smooth(-4.0, 4.0, (xc - ridge) * inward);
            let sgn = if xc - px >= 0.0 { 1.0 } else { -1.0 };
            let u = xc + depth * 0.45 * sgn;
            let rib = |q: f32| fbm_p(q * 0.13, px * 0.37, 3, 0.0);
            let grad = (rib(u + 1.0) - rib(u - 1.0)) * 7.0 * inward;
            let lit = clamp01(0.3 + 0.5 * face + grad * 0.5);
            let tex = 0.8 + 0.4 * fbm_p(xc * 0.35, y * 0.35, 2, 0.0);
            let w = lit * (-((xc - SRC) / 70.0).powi(2)).exp() * (0.4 + 0.6 * smooth(top + 2.0, WL, y)) * 0.9;
            let b = (haze + relief * lit * lit) * tex + 0.16 * w;
            let rim = smooth(1.8, 0.3, depth) * edge;
            let sky = dome_at(xc, top - 1.0);
            sr[k] = b * hue_at(w * warm, 0) + rim * hue_at(sky, 0);
            sg[k] = b * hue_at(w * warm, 1) + rim * hue_at(sky, 1);
            sb[k] = b * hue_at(w * warm, 2) + rim * hue_at(sky, 2);
            w
        };

        for r in 0..WL_R {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..W {
                let k = r * W + x;
                let xc = (x as f32 + 0.5) * INV_S;
                if y >= front_top[x] {
                    mat[k] = PEAK;
                    slope(&mut sr, &mut sg, &mut sb, k, x, y, front_top[x], front_x[x], 0.05, 0.06, 0.3, 1.0);
                } else if y >= back_top[x] {
                    mat[k] = BACK;
                    if slope(&mut sr, &mut sg, &mut sb, k, x, y, back_top[x], back_x[x], 0.24, 0.3, 0.35, 0.5) < 0.3 && y - back_top[x] > 1.2 {
                        far[k] = 1;
                    }
                } else if y >= far_top[x] {
                    mat[k] = FAR;
                    let tex = fbm_p(xc * 0.2, y * 0.3, 3, 0.0);
                    let w = dome_at(xc, y);
                    let b = 0.06 + 0.04 * tex + 0.3 * w + 0.7 * w.powi(3);
                    sr[k] = b * hue_at(w, 0);
                    sg[k] = b * hue_at(w, 1);
                    sb[k] = b * hue_at(w, 2);
                } else {
                    let v = (y / WL).powf(1.5);
                    let hz = 0.85 + 0.3 * fbm_p(xc * 0.04, y * 0.07, 3, 0.0);
                    let w = dome_at(xc, y);
                    let b = (0.18 + 0.32 * v) * hz + 0.5 * w;
                    sr[k] = b * hue_at(w, 0);
                    sg[k] = b * hue_at(w, 1);
                    sb[k] = b * hue_at(w, 2);
                    take[k] = w;
                }
            }
        }

        let scrub = |x: f32| WL - 2.4 - 1.4 * fbm_p(x * 0.15, 5.5, 3, 0.0);
        for r in 0..WL_R {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..W {
                if y >= scrub((x as f32 + 0.5) * INV_S) {
                    mat[r * W + x] = TREE;
                }
            }
        }
        let mut spruce = |tx: f32, th: f32, tw: f32, tb: f32| {
            let r_start = ((tb - th) * SCALE).floor().max(0.0) as usize;
            for r in r_start..WL_R {
                let y = (r as f32 + 0.5) * INV_S;
                let dy = y - (tb - th);
                if dy < 0.0 || y >= tb + 0.5 {
                    continue;
                }
                let tier = (dy + th * 0.3) / 1.6;
                let w = (dy / th) * tw * (0.7 + 0.45 * (tier - tier.floor())) + 0.3;
                let x_start = ((tx - tw - 1.0) * SCALE).floor().max(0.0) as usize;
                let x_end = ((tx + tw + 1.0) * SCALE).ceil().min((W - 1) as f32) as usize;
                for x in x_start..=x_end {
                    if ((x as f32 + 0.5) * INV_S - tx).abs() <= w {
                        mat[r * W + x] = TREE;
                    }
                }
            }
        };
        let mut x = -2.0f32;
        while x < 202.0 {
            let h = hash((x * 7.0).floor() as i32, 21);
            let clearing = smooth(22.0, 0.0, (x - SRC).abs());
            let th = (2.6 + 4.4 * hash((x * 3.0).floor() as i32, 5).powf(1.2)) * (1.0 - 0.3 * clearing);
            let xi = x.floor() as i32;
            spruce(x + hash(xi, 2), th, 1.0 + 0.8 * hash(xi, 4), scrub(x) + 1.0);
            x += 1.2 + 1.8 * h;
        }
        for k in 0..S {
            if mat[k] != TREE {
                continue;
            }
            let x = k % W;
            let r = k / W;
            let h = hash(x as i32 * 13 + r as i32, 5);
            sr[k] = 0.004 + 0.004 * h;
            sg[k] = 0.006 + 0.006 * h;
            sb[k] = 0.012 + 0.008 * h;
            let edge = if r == 0 || mat[k - W] != TREE {
                1.0
            } else if r > 1 && mat[k - 2 * W] != TREE {
                0.35
            } else {
                0.0
            };
            let g = edge * dome_at((x as f32 + 0.5) * INV_S, (r as f32 + 0.5) * INV_S) * 0.45;
            sr[k] += g;
            sg[k] += g * 0.5;
            sb[k] += g * 0.18;
            take[k] = edge * 0.5;
        }
        let mut floor_s = vec![0.0f32; S];
        for k in 0..S {
            floor_s[k] = if mat[k] == AIR {
                0.04 + 0.08 * (k / W) as f32 / WL_R as f32
            } else if mat[k] == FAR || mat[k] == BACK {
                0.03
            } else {
                0.0
            };
        }

        let mut shore_lights = Vec::with_capacity(8);
        let mut sx = SRC - 24.0;
        for i in 0..8 {
            shore_lights.push((
                (sx * SCALE).round() as usize,
                WL_R - 1 - if hash(i, 62) > 0.6 { 1 } else { 0 },
                hash(i, 63) * 6.28,
            ));
            sx += 2.0 + 9.0 * hash(i, 61).powi(2);
        }

        let mut stars = Vec::new();
        for k in 0..S {
            if mat[k] != AIR {
                continue;
            }
            let h = hash((k % W) as i32, (k / W) as i32 + 101);
            if h > 0.985 && take[k] < 0.25 {
                stars.push((k, hash(k as i32, 3) * 6.28, 0.8 + hash(k as i32, 4) * 2.5, (0.45 + (h - 0.985) * 40.0) * (1.0 - take[k] * 2.5)));
            }
        }

        let mut gap = vec![0u8; H];
        for r in WL_R..H {
            if hash(r as i32, 404) < 0.3 {
                gap[r] = 1;
            }
        }

        let mut shore = Vec::with_capacity(240);
        for i in 0..240 {
            let near = i >= 196;
            let s = if near {
                1.5 + 1.7 * hash(i, 11).powf(1.5)
            } else {
                0.45 + 0.9 * hash(i, 11).powf(1.4)
            };
            let v = 0.3 + 0.62 * s;
            let out = near && hash(i, 12) < 0.7;
            let climb = if out { WL + 3.0 * s + 4.0 } else { 12.0 + 46.0 * hash(i, 13).powf(0.8) };
            shore.push(Flight {
                i,
                s,
                v,
                life: (climb + s + 1.0) / v,
                off: hash(i, 14),
                wd: 0.12 + 0.3 * hash(i, 15),
                sw: 0.25 * s + 0.2,
                sf: 0.3 + 0.5 * hash(i, 16),
                ph: hash(i, 17) * 6.28,
                f1: 2.0 + 3.0 * hash(i, 18),
                f2: 5.0 + 4.0 * hash(i, 19),
                out,
                wide: near || hash(i, 20) < 0.08,
            });
        }
        shore.sort_by(|a, b| a.s.partial_cmp(&b.s).unwrap_or(std::cmp::Ordering::Equal));

        const NEAR_DATA: [[f32; 3]; 11] = [
            [12.5, 34.0, 30.0], [8.5, 178.0, 14.0], [6.5, 66.0, 74.0], [5.2, 154.0, 46.0], [4.4, 18.0, 86.0], [4.6, 136.0, 4.0],
            [9.5, 190.0, 116.0], [10.5, 150.0, 160.0], [5.8, 80.0, 128.0], [7.0, 28.0, 190.0], [4.2, 172.0, 150.0],
        ];
        let mut close = Vec::with_capacity(11);
        for (i, &[s, x, y]) in NEAR_DATA.iter().enumerate() {
            let v = 0.35 + 0.42 * s;
            let path = 100.0 + 5.0 * s;
            let life = (path / v) * (1.08 + 0.3 * hash(i as i32, 41));
            close.push(CloseLantern {
                i: i as i32,
                s,
                v,
                x,
                path,
                life,
                off: (100.0 + 2.5 * s - y) / v / life,
                wd: s * 0.05,
                sw: 0.35 * s,
                sf: 0.2 + 0.2 * hash(i as i32, 42),
                ph: hash(i as i32, 43) * 6.28,
            });
        }

        let box_x = ((BX - 13.0 * SC) * SCALE).floor() as i32;
        let box_r = (BW * SCALE) as i32 - (16.0 * SC * SCALE).ceil() as i32;
        let box_w = (27.0 * SC * SCALE).ceil() as usize;
        let box_h = (16.0 * SC * SCALE).ceil() as usize + 2;
        let mut hulls = vec![0u8; box_w * box_h];
        for j in 0..box_h {
            for i in 0..box_w {
                if hull_fn(((box_x as f32 + i as f32 + 0.5) * INV_S - BX) / SC, (BW - (box_r as f32 + j as f32 + 0.5) * INV_S) / SC) {
                    hulls[j * box_w + i] = 1;
                }
            }
        }

        let mut hide = vec![0u8; S];
        for k in 0..S {
            if mat[k] == TREE {
                hide[k] = 1;
            }
        }
        let mut road_x = vec![0.0f32; H];
        let mut road_w = vec![0.0f32; H];
        let mut road_a = vec![0.0f32; H];
        for r in WL_R..H {
            let dw = (r as f32 + 0.5) * INV_S - WL;
            road_x[r] = SRC + 4.0 + dw * 0.12;
            road_w[r] = 7.0 + dw * 0.9;
            road_a[r] = 0.9 * smooth(3.0, 16.0, dw) * (-dw / 60.0).exp();
        }

        Self {
            lut,
            mat,
            sr,
            sg,
            sb,
            take,
            far,
            floor_s,
            shore_lights,
            stars,
            gap,
            shore,
            close,
            box_x,
            box_r,
            box_w,
            box_h,
            hulls,
            shape: vec![0u8; box_w * box_h],
            hide,
            road_x,
            road_w,
            road_a,
            r_buf: vec![0.0; N],
            g_buf: vec![0.0; N],
            b_buf: vec![0.0; N],
            fl_buf: vec![0.0; N],
        }
    }

    #[inline]
    fn paint(&mut self, k: usize, pr: f32, pg: f32, pb: f32, a: f32) {
        self.r_buf[k] += (pr - self.r_buf[k]) * a;
        self.g_buf[k] += (pg - self.g_buf[k]) * a;
        self.b_buf[k] += (pb - self.b_buf[k]) * a;
        if self.fl_buf[k] < 0.12 * a {
            self.fl_buf[k] = 0.12 * a;
        }
    }

    fn draw_lantern(&mut self, cx: f32, cy: f32, h: f32, intensity: f32, a: f32, limit: usize, use_hide: bool) {
        if h < 1.4 {
            let x = (cx * SCALE).floor() as i32;
            let r = (cy * SCALE).floor() as i32;
            if x < 0 || x >= W as i32 || r < 0 || r >= limit as i32 {
                return;
            }
            let k = (r as usize) * W + (x as usize);
            if use_hide && self.hide[k] != 0 {
                return;
            }
            let q = intensity * (0.85 + 0.15 * h);
            self.paint(k, q, q * (0.42 + 0.3 * q), q * (0.1 + 0.18 * q * q), a);
            return;
        }
        if h < 2.6 {
            let x = (cx * SCALE).floor() as i32;
            let top = (cy - 1.0) * SCALE;
            let r0 = top.floor() as i32;
            if x < 0 || x >= W as i32 {
                return;
            }
            for r in r0..=(r0 + 3) {
                if r < 0 || r >= limit as i32 {
                    continue;
                }
                let k = (r as usize) * W + (x as usize);
                if use_hide && self.hide[k] != 0 {
                    continue;
                }
                let rf = r as f32;
                let up = ((rf + 1.0).min(top + 1.5) - rf.max(top)).max(0.0);
                let dn = ((rf + 1.0).min(top + 3.0) - rf.max(top + 1.5)).max(0.0);
                if up + dn < 0.02 {
                    continue;
                }
                let q = intensity * (0.8 * up + 1.1 * dn) / (up + dn);
                self.paint(k, q, q * (0.34 + 0.36 * q), q * (0.06 + 0.2 * q * q), a * (up + dn).min(1.0));
            }
            return;
        }
        let top = cy - h / 2.0;
        let x0 = ((cx - 0.36 * h) * SCALE).floor().max(0.0) as usize;
        let x1 = ((cx + 0.36 * h) * SCALE).floor().min((W - 1) as f32) as usize;
        let r0 = (top * SCALE).floor().max(0.0) as usize;
        let r1 = ((top + h) * SCALE).floor().min((limit - 1) as f32) as usize;
        for r in r0..=r1 {
            for x in x0..=x1 {
                let k = r * W + x;
                if use_hide && self.hide[k] != 0 {
                    continue;
                }
                let mut cov = 0u32;
                for sy in 0..3 {
                    for sx in 0..3 {
                        if inside(
                            ((x as f32 + (sx as f32 + 0.5) / 3.0) * INV_S - cx) / h,
                            ((r as f32 + (sy as f32 + 0.5) / 3.0) * INV_S - top) / h,
                        ) {
                            cov += 1;
                        }
                    }
                }
                if cov == 0 {
                    continue;
                }
                let u = ((x as f32 + 0.5) * INV_S - cx) / h;
                let v = clamp01(((r as f32 + 0.5) * INV_S - top) / h);
                let xn = (u.abs() / (0.34 - 0.08 * v)).min(1.0);
                let q = intensity * (1.0 - 0.3 * xn * xn) * (0.78 + 0.42 * v);
                let fl = fast_exp(-((u / 0.13).powi(2) + ((v - 0.9) / 0.1).powi(2))) * intensity;
                self.paint(
                    k,
                    q + fl * 0.3,
                    q * (0.3 + 0.42 * q) + fl * 0.6,
                    q * (0.04 + 0.2 * q * q) + fl * 0.5,
                    (cov as f32 / 9.0) * a,
                );
            }
        }
    }

    fn draw_halo(&mut self, cx: f32, cy: f32, h: f32, g: f32, limit: usize) {
        let e = 0.4 + 0.32 * h;
        let reach = (e * 4.0).ceil();
        let r0 = ((cy - reach) * SCALE).floor().max(0.0) as usize;
        let r1 = ((cy + reach) * SCALE).floor().min((limit - 1) as f32) as usize;
        let x0 = ((cx - reach) * SCALE).floor().max(0.0) as usize;
        let x1 = ((cx + reach) * SCALE).floor().min((W - 1) as f32) as usize;
        for r in r0..=r1 {
            let dy = (r as f32 + 0.5) * INV_S - cy;
            for x in x0..=x1 {
                let dx = (x as f32 + 0.5) * INV_S - cx;
                let d = ((dx * dx + dy * dy).sqrt() - 0.3 * h).max(0.0);
                let q = g * (fast_exp(-d / e) + 0.25 * fast_exp(-d / (e * 2.5)));
                let k = r * W + x;
                self.r_buf[k] += q;
                self.g_buf[k] += q * 0.5;
                self.b_buf[k] += q * 0.17;
            }
        }
    }

    fn update_pose(&mut self, a: &[[f32; 2]; 3], b: &[[f32; 2]; 3], k: f32) {
        let mut arms = [[0.0f32; 2]; 3];
        for i in 0..3 {
            arms[i][0] = mix(a[i][0], b[i][0], k);
            arms[i][1] = mix(a[i][1], b[i][1], k);
        }
        for j in 0..self.box_h {
            for i in 0..self.box_w {
                let q = j * self.box_w + i;
                self.shape[q] = if self.hulls[q] != 0 {
                    1
                } else if body_fn(((self.box_x as f32 + i as f32 + 0.5) * INV_S - FX) / SC, (BW - (self.box_r as f32 + j as f32 + 0.5) * INV_S) / SC, &arms) {
                    2
                } else {
                    0
                };
            }
        }
    }

    pub fn render(&mut self, t: f32, cells: &mut [u8]) {
        let breathe = 0.06 * fast_sin(t * 0.5) + 0.04 * fast_sin(t * 1.7 + 1.0);

        for k in 0..S {
            let g = 1.0 + self.take[k] * breathe;
            self.r_buf[k] = self.sr[k] * g;
            self.g_buf[k] = self.sg[k] * g;
            self.b_buf[k] = self.sb[k] * g;
            self.fl_buf[k] = self.floor_s[k];
        }

        for fi in 0..self.shore.len() {
            let (f_i, f_s, f_v, f_life, f_off, f_wd, f_sw, f_sf, f_ph, f_f1, f_f2, f_out, f_wide) = {
                let f = &self.shore[fi];
                (f.i, f.s, f.v, f.life, f.off, f.wd, f.sw, f.sf, f.ph, f.f1, f.f2, f.out, f.wide)
            };
            let u = t / f_life + f_off;
            let lap = u.floor() as i32;
            let a = (u - lap as f32) * f_life;
            let n = f_i * 7 + lap * 131;
            let sx = if f_wide {
                12.0 + 176.0 * hash(n, 23)
            } else {
                SRC - 6.0 + 30.0 * (hash(n, 23) + hash(n, 24) + hash(n, 25) - 1.5)
            };
            let climb = f_v * a;
            let lean = climb * f_wd + climb * climb * 0.004;
            let cx = sx + lean + f_sw * (fast_sin(a * f_sf + f_ph) - fast_sin(f_ph));
            let cy = WL + f_s * 0.5 + 0.6 - f_v * a;
            if cy < -2.0 * f_s - 2.0 {
                continue;
            }
            let mut intensity = (0.7 + 0.45 * f_s.min(1.0)) * (0.88 + 0.08 * fast_sin(t * f_f1 + f_ph) + 0.04 * fast_sin(t * f_f2));
            let mut alpha = 1.0f32;
            if !f_out {
                let end = smooth(f_life - 4.0, f_life, a);
                intensity *= 1.0 - 0.55 * end * (0.6 + 0.4 * fast_sin(a * 11.0 + f_ph));
                alpha = 1.0 - end;
            }
            if alpha <= 0.01 {
                continue;
            }
            if f_s >= 1.4 {
                self.draw_halo(cx, cy, f_s, 0.07 * intensity * alpha * smooth(0.0, 2.0, a), WL_R);
            }
            self.draw_lantern(cx, cy, f_s, intensity, alpha, WL_R, true);
        }

        for &(x, r, ph) in &self.shore_lights {
            let k = r * W + x;
            let q = 0.9 + 0.15 * fast_sin(t * 3.1 + ph) + 0.1 * fast_sin(t * 7.3 + ph * 2.0);
            self.r_buf[k] = q;
            self.g_buf[k] = q * 0.62;
            self.b_buf[k] = q * 0.24;
            self.fl_buf[k] = 0.2;
        }

        let t005 = t * 0.05;
        let t035 = t * 0.35;
        let t16 = t * 1.6;
        let t004 = t * 0.04;
        let t030 = t * 0.3;
        let t010 = t * 0.1;
        let t055 = t * 0.55;
        let t140 = t * 1.4;
        let t003 = t * 0.03;
        let t025 = t * 0.25;

        for r in WL_R..H {
            let y = (r as f32 + 0.5) * INV_S;
            let dw = y - WL;
            let deep = mix(1.0, 0.65, dw / (100.0 - WL));
            let ry = (WL_R as i32 - 1) - (r - WL_R) as i32;
            let r0 = ry.max(0) as usize * W;
            let r1 = (ry - 1).max(0) as usize * W;
            let r2 = (ry - 2).max(0) as usize * W;
            let fade = smooth(104.0, 93.0, y);
            let rx = self.road_x[r];
            let inv_rw = 1.0 / self.road_w[r];
            let ra = self.road_a[r];
            let gap_r = self.gap[r] != 0;
            let dw_exp = if dw < 10.0 { fast_exp(-dw / 4.0) * 0.8 } else { 0.0 };
            let row_off = r * W;
            let y_055 = y * 0.55 - t035;
            let y_13_t16 = y * 1.3 + t16;
            let y_075 = y * 0.75 - t030;
            let y_09 = y * 0.9 - t055;
            let y_13_t14 = y * 1.3 - t140;
            let y_11 = y * 1.1 - t025;
            let sx_amp = 0.45 + dw * 0.075;

            for x in 0..W {
                let k = row_off + x;
                let xf = (x as f32 + 0.5) * INV_S;
                let wave = noise(xf * 0.04 + t005, y_055);
                let sx = (xf + sx_amp * fast_sin(y_13_t16 + wave * 4.0)) * SCALE - 0.5;
                let ixf = sx.floor();
                let fx = sx - ixf;
                let ix = (ixf as i32).clamp(0, W as i32 - 2) as usize;
                let a0 = r0 + ix;
                let a1 = r1 + ix;
                let a2 = r2 + ix;
                let sky = self.mat[a0] != TREE;
                let streak = smooth(0.25, 0.75, noise(xf * 0.035 + t004, y_075));
                let mut kr = 0.9 * (0.5 + 0.5 * streak) * (0.85 + 0.25 * wave) * deep;
                if gap_r && wave < 0.45 {
                    kr *= 0.2;
                }
                let gx = 1.0 - fx;
                let mut cr = ((self.r_buf[a0] * gx + self.r_buf[a0 + 1] * fx) * 0.5 + (self.r_buf[a1] * gx + self.r_buf[a1 + 1] * fx) * 0.3 + (self.r_buf[a2] * gx + self.r_buf[a2 + 1] * fx) * 0.2) * kr + 0.006;
                let mut cg = ((self.g_buf[a0] * gx + self.g_buf[a0 + 1] * fx) * 0.5 + (self.g_buf[a1] * gx + self.g_buf[a1 + 1] * fx) * 0.3 + (self.g_buf[a2] * gx + self.g_buf[a2 + 1] * fx) * 0.2) * kr + 0.012;
                let mut cb = ((self.b_buf[a0] * gx + self.b_buf[a0 + 1] * fx) * 0.5 + (self.b_buf[a1] * gx + self.b_buf[a1 + 1] * fx) * 0.3 + (self.b_buf[a2] * gx + self.b_buf[a2 + 1] * fx) * 0.2) * kr + 0.028;

                let mut g = 0.0f32;
                let qx = (xf - rx) * inv_rw;
                if qx > -2.2 && qx < 2.2 {
                    let dash = smooth(0.42, 0.72, noise(xf * 0.11 + t010, y_09));
                    g = ra * fast_exp(-qx * qx) * (0.3 + 0.7 * dash) * if gap_r { 0.55 } else { 1.0 };
                }
                if dw < 10.0 {
                    for &(lx, _, ph) in &self.shore_lights {
                        let d = xf - (lx as f32 + 0.5) * INV_S;
                        if d > 3.0 || d < -3.0 {
                            continue;
                        }
                        g += fast_exp(-d * d * 1.5) * dw_exp * smooth(0.35, 0.7, noise(xf * 0.6 + ph, y_13_t14));
                    }
                }
                if g > 0.0 {
                    let keep = 1.0 - (g * 4.0).min(0.9);
                    cr = cr * keep + g;
                    cg = cg * keep + g * 0.56;
                    cb = cb * keep + g * 0.2;
                }
                if g < 0.2 {
                    let sheen = smooth(0.6, 0.85, noise(xf * 0.07 + t003, y_11)) * 0.12 * (1.0 - g * 5.0) * deep;
                    cr += sheen * 0.3;
                    cg += sheen * 0.48;
                    cb += sheen;
                }
                self.r_buf[k] = cr * fade;
                self.g_buf[k] = cg * fade;
                self.b_buf[k] = cb * fade;
                self.fl_buf[k] = (if sky { 0.07 * deep } else { 0.03 }) * fade;
            }
        }

        let tc = t.rem_euclid(CYCLE);
        let bob = |at: f32| 0.3 * fast_sin(at * 1.3);
        let hold_y = BW - 14.1 * SC - HELD / 2.0;
        let flick = |m: i32| 1.1 + 0.05 * fast_sin(t * 4.7 + m as f32 * 2.1) + 0.03 * fast_sin(t * 11.3 + m as f32 * 5.3);
        let n = (t / CYCLE).floor() as i32;
        let mine = flick(if tc < LET_GO { n } else { n + 1 });

        let mut hy = 0.0f32;
        let mut hs = HELD;
        let mut ha = 0.0f32;
        if tc < LET_GO || tc >= LIT + 5.0 {
            hy = hold_y + bob(t);
            ha = 1.0;
        } else if tc >= LIT {
            ha = smooth(LIT, LIT + 2.5, tc);
            hs = HELD * (0.75 + 0.25 * smooth(LIT, LIT + 3.0, tc));
            hy = mix(BW - 8.6 * SC, hold_y + bob(t), smooth(LIT + 3.5, LIT + 5.0, tc));
        }

        if tc < LET_GO + 2.0 {
            self.update_pose(&ARMS_UP, &ARMS_DOWN, smooth(LET_GO + 1.0, LET_GO + 2.0, tc));
        } else if tc < LIT + 1.0 {
            self.update_pose(&ARMS_DOWN, &ARMS_CHEST, smooth(LIT - 0.6, LIT, tc));
        } else {
            self.update_pose(&ARMS_CHEST, &ARMS_UP, smooth(LIT + 3.5, LIT + 5.0, tc));
        }

        let mut flights: [(f32, f32, f32); 3] = [(0.0, 0.0, 0.0); 3];
        let mut nf = 0usize;
        for m in [n, n - 1, n - 2] {
            let tr = m as f32 * CYCLE + LET_GO;
            let age = t - tr;
            if age < 0.0 {
                continue;
            }
            let y = hold_y + bob(tr) - 2.8 * (age - 1.5 * (1.0 - fast_exp(-age / 1.5)));
            if y < -3.0 * HELD {
                continue;
            }
            flights[nf] = (FX + 0.3 * age + 1.2 * fast_sin(age * 0.35), y, flick(m));
            nf += 1;
        }

        let bow_x = BX + 11.2 * SC;
        let bow_y = BW - (gunwale(11.2) + 1.2) * SC;
        let lamp = 1.2 + 0.04 * fast_sin(t * 5.3) + 0.03 * fast_sin(t * 12.7);

        let mut lights: [(f32, f32, f32, f32); 5] = [(0.0, 0.0, 0.0, 0.0); 5];
        let mut nl = 0usize;
        lights[nl] = (bow_x, bow_y + 1.0, 0.4 * lamp, 0.4);
        nl += 1;
        self.draw_halo(bow_x, bow_y, 2.0, 0.07 * lamp, H);
        if ha > 0.0 {
            lights[nl] = (FX, hy + hs / 2.0, ha * mine, 1.0);
            nl += 1;
        }
        for i in 0..nf {
            let (fx, fy, l) = flights[i];
            self.draw_halo(fx, fy, HELD, 0.2 * l, H);
            lights[nl] = (fx, fy + HELD / 2.0, l * fast_exp(-(hold_y - fy).max(0.0) / 8.0), 1.0);
            nl += 1;
        }
        if ha > 0.0 {
            self.draw_halo(FX, hy, HELD, 0.2 * ha * mine, H);
        }

        let t13 = t * 1.3;
        for li in 0..nl {
            let (lx, _, q, sz) = lights[li];
            if q < 0.003 {
                continue;
            }
            let r_start = ((BW - 9.0 * SC) * SCALE).floor().max(0.0) as usize;
            let x_start = ((lx - 34.0 * sz) * SCALE).floor().max(0.0) as usize;
            let x_end = ((lx + 34.0 * sz) * SCALE).ceil().min(W as f32) as usize;
            let inv_dx_div = 1.0 / (16.0 * SC * 0.8 * sz);
            let inv_w_base = 0.5 + 0.5 * sz;
            let inv_16sz = 1.0 / (16.0 * sz);
            for r in r_start..H {
                let y = (r as f32 + 0.5) * INV_S;
                let dw = y - BW;
                let dy_div = if dw < 0.0 { 2.6 } else { 3.6 } * SC * sz;
                let dw_term = (dw / dy_div) * (dw / dy_div);
                let dw_pos = dw.max(0.0);
                let inv_w = 1.0 / ((1.4 + 0.2 * dw_pos) * inv_w_base);
                let dw_exp_l = if dw > -1.0 { fast_exp(-dw_pos * inv_16sz) * 1.1 } else { 0.0 };
                let y_12 = y * 1.2 - t13;
                let row_off = r * W;
                for x in x_start..x_end {
                    let k = row_off + x;
                    let xf = (x as f32 + 0.5) * INV_S;
                    let dx = xf - lx;
                    let dx_n = dx * inv_dx_div;
                    let mut g = fast_exp(-(dx_n * dx_n + dw_term).sqrt()) * 0.5;
                    if dw > -1.0 {
                        let dwn = dx * inv_w;
                        g += fast_exp(-dwn * dwn)
                            * dw_exp_l
                            * smooth(0.4, 0.72, noise(xf * 0.45 + 3.0, y_12));
                    }
                    g *= q;
                    let keep = 1.0 - (g * 4.0).min(0.9);
                    self.r_buf[k] = self.r_buf[k] * keep + g;
                    self.g_buf[k] = self.g_buf[k] * keep + g * 0.62;
                    self.b_buf[k] = self.b_buf[k] * keep + g * 0.26;
                }
            }
        }

        for j in 0..self.box_h {
            for i in 0..self.box_w {
                let m = self.shape[j * self.box_w + i];
                if m == 0 {
                    continue;
                }
                let x = self.box_x + i as i32;
                let r = self.box_r + j as i32;
                if x < 0 || x >= W as i32 || r < 0 || r >= H as i32 {
                    continue;
                }
                let k = (r as usize) * W + (x as usize);
                let mut g = if m == 2
                    && (i == 0 || i == self.box_w - 1 || self.shape[j * self.box_w + i - 1] == 0 || self.shape[j * self.box_w + i + 1] == 0)
                {
                    0.16
                } else {
                    0.0
                };
                let top = j == 0 || self.shape[(j - 1) * self.box_w + i] == 0;
                for li in 0..nl {
                    let (lx, ly, lq, _) = lights[li];
                    if lq < 0.003 {
                        continue;
                    }
                    let dx = lx - (x as f32 + 0.5) * INV_S;
                    let dy = ly - (r as f32 + 0.5) * INV_S;
                    let d = (dx * dx + dy * dy).sqrt().max(1.0);
                    if m == 2 {
                        let ni = i as i32 + (dx / d).round() as i32;
                        let nj = j as i32 + (dy / d).round() as i32;
                        let open = ni < 0
                            || nj < 0
                            || ni >= self.box_w as i32
                            || nj >= self.box_h as i32
                            || self.shape[(nj as usize) * self.box_w + (ni as usize)] == 0;
                        g += lq * if open { 0.95 } else { 0.05 } * fast_exp(-d / (6.0 * SC));
                    } else {
                        g += lq * if top { 0.6 * fast_exp(-dx.abs() / (11.0 * SC)) } else { 0.02 };
                    }
                }
                self.r_buf[k] = 0.01 + g;
                self.g_buf[k] = 0.008 + g * 0.55;
                self.b_buf[k] = 0.014 + g * 0.22;
                self.fl_buf[k] = 0.0;
            }
        }

        self.draw_lantern(bow_x, bow_y, 2.0, lamp, 1.0, H, false);
        for i in 0..nf {
            let (fx, fy, q) = flights[i];
            self.draw_lantern(fx, fy, HELD, q, 1.0, H, false);
        }
        if ha > 0.0 {
            self.draw_lantern(FX, hy, hs, ha * mine, (ha * 1.4).min(1.0), H, false);
        }

        for ci in 0..self.close.len() {
            let (c_i, c_s, c_v, c_x, c_path, c_life, c_off, c_wd, c_sw, c_sf, c_ph) = {
                let c = &self.close[ci];
                (c.i, c.s, c.v, c.x, c.path, c.life, c.off, c.wd, c.sw, c.sf, c.ph)
            };
            let u = t / c_life + c_off;
            let lap = u.floor() as i32;
            let a = (u - lap as f32) * c_life;
            if lap < 0 || a * c_v > c_path {
                continue;
            }
            let mut x0 = c_x;
            if lap != 0 {
                x0 = 6.0 + 188.0 * hash(c_i * 17 + lap, 44);
                if x0 > 84.0 && x0 < 132.0 {
                    x0 = if x0 < 108.0 { x0 - 32.0 } else { x0 + 32.0 };
                }
            }
            let cx = x0 + c_wd * a + c_sw * (fast_sin(a * c_sf + c_ph) - fast_sin(c_ph));
            let cy = 100.0 + 2.5 * c_s - c_v * a;
            let intensity = 1.15 + 0.05 * fast_sin(t * 3.3 + c_ph) + 0.03 * fast_sin(t * 8.1 + c_i as f32);
            self.draw_halo(cx, cy, c_s, 0.1 * intensity, H);
            self.draw_lantern(cx, cy, c_s, intensity, 1.0, H, false);
        }

        for r in 0..H {
            let row_off = r * W;
            let bayer_row = (r & 3) * 4;
            for x in 0..W {
                let k = row_off + x;
                let cr = self.r_buf[k];
                let cg = self.g_buf[k];
                let cb = self.b_buf[k];
                let floor = self.fl_buf[k];
                let peak = cr.max(cg).max(cb).max(1e-4);
                let level = clamp01(floor + (1.0 - floor) * fast_pow085(peak) * 0.95);
                let dither = BAYER[bayer_row + (x & 3)];
                if k < S && self.far[k] != 0 && floor < 0.05 && cb >= cr {
                    let step = (level * 3.0 + dither).round().clamp(0.0, 3.0) as usize;
                    let off = k * 4;
                    if step == 0 {
                        cells[off] = 255;
                        cells[off + 1] = 0;
                        cells[off + 2] = 0;
                        cells[off + 3] = 0;
                    } else {
                        let idx = SL_IDX + if level > 0.42 { 2 } else if level > 0.3 { 1 } else { 0 };
                        let col = PALETTE[idx];
                        cells[off] = (step - 1) as u8;
                        cells[off + 1] = col[0];
                        cells[off + 2] = col[1];
                        cells[off + 3] = col[2];
                    }
                    continue;
                }
                write_halftone_cell_peak(cells, k, cr, cg, cb, peak, level, dither, &self.lut);
            }
        }

        for &(k, ph, rate, b) in &self.stars {
            let s = b * (0.7 + 0.3 * fast_sin(t * rate + ph));
            if s < 0.3 || self.r_buf[k].max(self.g_buf[k]).max(self.b_buf[k]) > 0.4 {
                continue;
            }
            let off = k * 4;
            cells[off] = if s > 0.95 { 2 } else if s > 0.45 { 1 } else { 0 };
            let idx = STAR_IDX + if s > 0.8 { 2 } else if s > 0.55 { 1 } else { 0 };
            let col = PALETTE[idx];
            cells[off + 1] = col[0];
            cells[off + 2] = col[1];
            cells[off + 3] = col[2];
        }
    }
}
