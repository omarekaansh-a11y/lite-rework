use super::common::{
    clamp01, fast_exp, fast_sin, fbm, fbm_wrap, hash, mix, noise, smooth, PaletteLut, PowLut,
    BAYER, H, INV_COVER, INV_S, N, PI, SCALE, W,
};

const LOG_W: f32 = 200.0;
const LOG_H: f32 = 100.0;
const VX: f32 = 100.0;
const HY: usize = 75;
const HY_F: f32 = 50.0;
const F: f32 = 46.0;
const EYE: f32 = 1.5;
const HALF: f32 = 3.2;
const THICK: f32 = 0.3;
const ZF: f32 = 17.0;
const EXT: usize = 105;
const XH: usize = H + EXT;
const CW: usize = 400;

const SKY: usize = 0;
const WALL: usize = 1;
const ROAD: usize = 2;
const SIGN: usize = 3;
const SIDE: usize = 4;
const VEND: usize = 5;
const POLE: usize = 6;
const WIRE: usize = 7;
const TOWER: usize = 8;

const GIVE: [f32; 9] = [0.25, 0.1, 0.0, 1.0, 0.5, 0.9, 0.12, 0.15, 0.2];
const FLOOR: [f32; 9] = [0.12, 0.04, 0.05, 0.1, 0.06, 0.1, 0.03, 0.0, 0.0];

const PINK: [f32; 3] = [1.0, 0.2, 0.62];
const CYAN: [f32; 3] = [0.14, 0.88, 1.0];
const AMBER: [f32; 3] = [1.0, 0.6, 0.14];
const RED: [f32; 3] = [1.0, 0.16, 0.1];
const END_COL: [f32; 3] = [1.0, 0.7, 0.86];

const NEON: u8 = 0;
const PANEL: u8 = 1;
const WHITE: u8 = 2;
const BULBS: u8 = 3;

const PALETTE: [u32; 56] = [
    0x100f22, 0x17162f, 0x201e3d, 0x2b284e, 0x383463, 0x4a447a, 0x4c4890, 0x6a64c4,
    0x1d1520, 0x2c1f2e, 0x3e2b3e, 0x553a52,
    0x6a3a74, 0x8e4c8a, 0xb4649c, 0xd885ae,
    0x6e1248, 0xa3196c, 0xd8278c, 0xff47a8, 0xff85c6, 0xffc4e3,
    0x0c4656, 0x106f80, 0x16a0b2, 0x28d2e2, 0x7cecf4, 0xccfbfd,
    0x5e340a, 0x93540f, 0xcc7b16, 0xf7a32a, 0xffc65e, 0xffe2a0, 0xfff4d8,
    0x55100e, 0x8a1a14, 0xc22a1a, 0xee4626, 0xff7a4c,
    0x8ea2c4, 0xbccbe6, 0xe4ecfb, 0xffffff,
    0x2e62e0, 0x79a2ff, 0x20844c, 0x43d884, 0xe6c21e, 0xfff07a,
    0x6a7896, 0x9ba7c2, 0xc9d0e2,
    0x262a36, 0x3a3f4e, 0x565c6c,
];

fn font_glyph(name: &str) -> &'static [u8] {
    match name {
        "ra" => b".###. ..... ##### ....# ..##.",
        "-" => b"..#.. ..#.. ..#.. ..#.. ..#..",
        "me" => b"....# .#.#. ..#.. .#.#. #....",
        "n" => b"#.... .#..# ....# ...#. ###..",
        "ka" => b".#... ##### .#..# .#..# #..##",
        "o" => b"...#. ##### ..##. .#.#. #..#.",
        "ke" => b".#... .#### #..#. ...#. ..#..",
        "su" => b"####. ...#. ..#.. .#.#. #...#",
        "na" => b"..#.. ##### ..#.. ..#.. .#...",
        "tsu" => b"#.#.# .#..# ....# ...#. .##..",
        "ku" => b".#... .#### #...# ...#. .##..",
        "ho" => b"..#.. ##### ..#.. #.#.# ..#..",
        "te" => b"####. ..... ##### ..#.. .#...",
        "ru" => b".#.#. .#.#. .#.#. .#.## #..#.",
        "k1" => b"#.### ..#.# #.### ..#.# #.###",
        "k2" => b"##### #...# ##### #.#.. #.###",
        "k3" => b"#.### #.#.# ###.# #.#.# ###.#",
        "k4" => b"..#.. .#.#. ##### #.#.# #.###",
        "k5" => b"..#.. ##### .###. #.#.# ..#..",
        _ => b"..... ..... ..... ..... .....",
    }
}

struct SignDef {
    side: f32,
    s: f32,
    hb: f32,
    w: i32,
    g: i32,
    kind: u8,
    hue: [f32; 3],
    rows: i32,
    text: &'static [&'static str],
    edge: f32,
    group: u8,
    fail: i32,
}

const SIGNS: &[SignDef] = &[
    SignDef { side: -1.0, s: 27.0, hb: 2.3, w: 16, g: 2, kind: NEON, hue: PINK, rows: 0, text: &["ra", "-", "me", "n"], edge: HALF, group: 0, fail: 2 },
    SignDef { side: -1.0, s: 17.5, hb: 2.45, w: 14, g: 2, kind: PANEL, hue: AMBER, rows: 0, text: &["k1", "k2", "k3"], edge: HALF, group: 0, fail: -1 },
    SignDef { side: -1.0, s: 11.5, hb: 2.55, w: 9, g: 1, kind: NEON, hue: CYAN, rows: 0, text: &["k4", "k5", "k1"], edge: HALF, group: 1, fail: -1 },
    SignDef { side: -1.0, s: 7.4, hb: 2.6, w: 7, g: 1, kind: WHITE, hue: RED, rows: 0, text: &["k2", "k3", "k5"], edge: HALF, group: 0, fail: -1 },
    SignDef { side: -1.0, s: 5.0, hb: 2.7, w: 4, g: 0, kind: PANEL, hue: PINK, rows: 18, text: &[], edge: HALF, group: 0, fail: -1 },
    SignDef { side: -1.0, s: 5.0, hb: 6.6, w: 4, g: 0, kind: NEON, hue: AMBER, rows: 10, text: &[], edge: HALF, group: 0, fail: -1 },
    SignDef { side: -1.0, s: 3.4, hb: 2.5, w: 3, g: 0, kind: NEON, hue: CYAN, rows: 14, text: &[], edge: HALF, group: 0, fail: -1 },
    SignDef { side: -1.0, s: 2.3, hb: 2.8, w: 2, g: 0, kind: PANEL, hue: AMBER, rows: 10, text: &[], edge: HALF, group: 0, fail: -1 },
    SignDef { side: 1.0, s: 24.0, hb: 2.55, w: 16, g: 2, kind: NEON, hue: CYAN, rows: 0, text: &["ka", "ra", "o", "ke"], edge: HALF, group: 0, fail: -1 },
    SignDef { side: 1.0, s: 14.5, hb: 2.5, w: 11, g: 1, kind: BULBS, hue: PINK, rows: 0, text: &["su", "na", "tsu", "ku"], edge: HALF, group: 0, fail: -1 },
    SignDef { side: 1.0, s: 6.6, hb: 2.6, w: 7, g: 1, kind: PANEL, hue: AMBER, rows: 0, text: &["ho", "te", "ru"], edge: HALF, group: 0, fail: -1 },
    SignDef { side: 1.0, s: 4.6, hb: 2.7, w: 4, g: 0, kind: NEON, hue: CYAN, rows: 16, text: &[], edge: HALF, group: 2, fail: -1 },
    SignDef { side: 1.0, s: 4.6, hb: 6.4, w: 4, g: 0, kind: PANEL, hue: PINK, rows: 9, text: &[], edge: HALF, group: 0, fail: -1 },
    SignDef { side: 1.0, s: 3.1, hb: 2.6, w: 3, g: 0, kind: PANEL, hue: AMBER, rows: 13, text: &[], edge: HALF, group: 0, fail: -1 },
    SignDef { side: 1.0, s: 2.1, hb: 2.9, w: 2, g: 0, kind: NEON, hue: PINK, rows: 10, text: &[], edge: HALF, group: 0, fail: -1 },
    SignDef { side: 1.0, s: 18.0, hb: 0.14, w: 7, g: 1, kind: WHITE, hue: RED, rows: 0, text: &["k1", "k4"], edge: 2.44, group: 0, fail: -1 },
];

const LEFT: [[f32; 4]; 9] = [
    [0.0, 2.55, 10.5, 1.0],
    [2.55, 4.6, 7.2, 3.0],
    [4.6, 7.0, 6.2, 2.0],
    [7.0, 10.5, 11.0, 3.0],
    [10.5, 15.0, 8.4, 2.0],
    [15.0, 22.0, 12.5, 0.0],
    [22.0, 32.0, 9.5, 2.0],
    [32.0, 60.0, 14.0, 0.0],
    [60.0, 1e5, 18.0, 0.0],
];

const RIGHT: [[f32; 4]; 8] = [
    [0.0, 3.2, 9.6, 4.0],
    [3.2, 5.0, 8.2, 0.0],
    [5.0, 6.4, 0.0, 0.0],
    [6.4, 9.5, 7.4, 2.0],
    [9.5, 14.0, 13.5, 3.0],
    [14.0, 20.0, 8.0, 2.0],
    [20.0, 30.0, 11.0, 0.0],
    [30.0, 1e5, 16.0, 0.0],
];

const TANKS: [[f32; 4]; 3] = [[-1.0, 5.3, 6.2, 1.7], [-1.0, 11.6, 12.7, 1.5], [1.0, 7.3, 8.1, 1.4]];
const MASTS: [[f32; 3]; 2] = [[-1.0, 13.8, 3.0], [1.0, 18.4, 2.4]];
const POLES: [[f32; 4]; 4] = [
    [2.9, 4.3, 9.4, 0.32],
    [-2.95, 9.6, 9.4, 0.3],
    [2.9, 15.0, 9.2, 0.28],
    [-2.95, 24.0, 9.2, 0.26],
];
const WIRES: [[f32; 7]; 10] = [
    [2.9, 8.6, 4.3, -2.95, 8.9, 9.6, 0.45],
    [2.9, 8.2, 4.3, -2.95, 8.4, 9.6, 0.55],
    [2.9, 7.6, 4.3, -3.2, 5.9, 6.0, 0.3],
    [2.9, 9.0, 4.3, 2.9, 8.9, 15.0, 0.4],
    [2.9, 8.4, 4.3, 2.9, 8.5, 15.0, 0.5],
    [-2.95, 8.9, 9.6, -2.95, 8.9, 24.0, 0.35],
    [-2.95, 8.4, 9.6, 2.9, 8.5, 15.0, 0.4],
    [2.9, 8.5, 15.0, -2.95, 8.6, 24.0, 0.3],
    [2.9, 8.9, 15.0, 2.9, 8.8, 28.0, 0.3],
    [-2.95, 8.4, 24.0, 2.9, 8.4, 34.0, 0.25],
];
const LANTERNS: [[f32; 4]; 2] = [[26.3, 2.72, 1.88, 0.0], [14.8, 2.72, 1.95, 1.9]];
const VEND_S: f32 = 16.0;

#[inline]
fn end_glow(x: f32, y: f32) -> f32 {
    let d = ((x - VX) * 0.9).hypot((y - HY_F + 2.0) * 1.25);
    (-d / 6.5).exp() * 0.95 + (-d / 16.0).exp() * 0.26 + (-d / 45.0).exp() * 0.08
}

#[inline]
fn walker_shape(u: f32, mut v: f32, ph: f32) -> u8 {
    v -= 0.014 * ph.cos().abs();
    let r_u = 0.56f32;
    let rim = 1.74f32;
    if v > rim - 0.07 {
        let q = u / r_u;
        if q > -1.0 && q < 1.0 {
            let top = rim + 0.4 * (1.0 - q * q).sqrt();
            let bottom = rim - 0.05 * (q * 2.5 * PI).cos().abs();
            if v <= top && v >= bottom {
                return if v > top - 0.06 { 2 } else { 3 };
            }
        }
        if u > -0.03 && u < 0.03 && v < rim + 0.5 {
            return 3;
        }
    }
    let hy = (v - 1.6) / 0.125;
    let hx = u / 0.1;
    if hx * hx + hy * hy < 1.0 {
        return 1;
    }
    if v >= 0.5 && v <= 1.48 {
        let hw = if v > 1.36 {
            let dv = (v - 1.36) / 0.12;
            0.2 * (1.0 - dv * dv).sqrt()
        } else {
            0.18 + 0.035 * smooth(0.85, 0.5, v)
        };
        if u > -hw && u < hw {
            return 1;
        }
    }
    if v > 1.2 && v < rim && u > 0.01 && u < 0.07 {
        return 1;
    }
    for i in [-1.0f32, 1.0] {
        let lift = 0.09 * (ph + if i > 0.0 { PI } else { 0.0 }).sin().max(0.0);
        let lx = u - i * 0.075;
        if v >= lift && v < 0.62 && lx > -0.055 && lx < 0.055 {
            return 1;
        }
    }
    0
}

fn blur(src: &[f32], rad: usize, passes: usize) -> Vec<f32> {
    let mut a = src.to_vec();
    let mut b = vec![0.0f32; N];
    let mut pre = vec![0.0f32; W.max(H) + 1];
    let n = (2 * rad + 1) as f32;
    for _ in 0..passes {
        for r in 0..H {
            for x in 0..W {
                pre[x + 1] = pre[x] + a[r * W + x];
            }
            for x in 0..W {
                b[r * W + x] = (pre[(x + rad + 1).min(W)] - pre[x.saturating_sub(rad)]) / n;
            }
        }
        for x in 0..W {
            for r in 0..H {
                pre[r + 1] = pre[r] + b[r * W + x];
            }
            for r in 0..H {
                a[r * W + x] = (pre[(r + rad + 1).min(H)] - pre[r.saturating_sub(rad)]) / n;
            }
        }
    }
    a
}

fn glow_pass(e: &[f32]) -> Vec<f32> {
    let mut a = blur(e, 3, 2);
    let b = blur(e, 9, 3);
    let c = blur(e, 30, 2);
    for k in 0..N {
        a[k] = a[k] * 0.5 + b[k] + c[k] * 0.22;
    }
    a
}

#[inline(always)]
fn draw_lantern<F: FnMut(usize, f32, f32, f32)>(li: usize, swing: f32, mut put: F) {
    let [s, lx, lh, _] = LANTERNS[li];
    let xc = VX + lx * s;
    let yc = HY_F - (lh - EYE) * s;
    let top = HY_F - (lh + 0.62 - EYE) * s;
    let r0 = (top * SCALE).floor().max(0.0) as usize;
    let r1 = (((yc + 0.48 * s) * SCALE).ceil() as usize).min(H);
    let x0 = ((xc - 0.36 * s - 1.0) * SCALE).floor().max(0.0) as usize;
    let x1 = (((xc + 0.36 * s + 1.0) * SCALE).ceil() as usize).min(W - 1);
    for r in r0..r1 {
        let y = (r as f32 + 0.5) * INV_S;
        let v = (yc - y) / s;
        let off = swing * (0.62 - v);
        for x in x0..=x1 {
            let u = ((x as f32 + 0.5) * INV_S - xc) / s - off;
            let k = r * W + x;
            if v > 0.44 {
                if u.abs() < 0.5 / s {
                    put(k, 0.04, 0.02, 0.02);
                }
                continue;
            }
            if v < -0.44 {
                continue;
            }
            if v.abs() > 0.38 {
                if u.abs() < 0.15 {
                    put(k, 0.06, 0.02, 0.02);
                }
                continue;
            }
            let dv = v / 0.46;
            let hw = 0.26 * (1.0 - dv * dv).sqrt();
            if u.abs() > hw {
                continue;
            }
            let q = u / hw;
            let mut b = 0.6 + 0.4 * (1.0 - q * q);
            if (v + 0.38) % 0.095 < 0.024 {
                b *= 0.5;
            }
            let letter = v.abs() < 0.24 && (u.abs() < 0.02 || (u.abs() < 0.08 && (v + 0.24) % 0.12 < 0.03));
            if letter {
                b *= 0.12;
            }
            put(k, b, b * 0.27, b * 0.11);
        }
    }
}

struct Drop {
    x0: f32,
    y0: f32,
    v: f32,
    len: usize,
    b: f32,
    sl: f32,
}

pub struct TokyoRain {
    lut: PaletteLut,
    pow_lut: PowLut,
    mat: Vec<u8>,
    s_arr: Vec<f32>,
    hzr: Vec<f32>,
    hzg: Vec<f32>,
    hzb: Vec<f32>,
    wet: Vec<f32>,
    bulbs: Vec<(usize, usize)>,
    cr: Vec<f32>,
    cg: Vec<f32>,
    cb: Vec<f32>,
    gr: Vec<f32>,
    gg: Vec<f32>,
    gb: Vec<f32>,
    rr: Vec<f32>,
    rg: Vec<f32>,
    rb: Vec<f32>,
    drop_c_ks: [Vec<usize>; 3],
    drop_c_vs: [Vec<f32>; 3],
    drop_r: [[Vec<f32>; 3]; 3],
    road_krx: Vec<(usize, usize, usize, f32, f32, f32)>,
    sky_krx: Vec<(usize, usize, f32)>,
    cloud: Vec<f32>,
    drops: Vec<Drop>,
    fr: Vec<f32>,
    fg: Vec<f32>,
    fb: Vec<f32>,
    rain: Vec<f32>,
    hold: Vec<f32>,
}

impl TokyoRain {
    pub fn new() -> Self {
        let mut mat = vec![0u8; N];
        let mut s_arr = vec![0.0f32; N];
        let mut er = vec![0.0f32; N];
        let mut eg = vec![0.0f32; N];
        let mut eb = vec![0.0f32; N];
        let mut ar = vec![0.0f32; N];
        let mut ag = vec![0.0f32; N];
        let mut ab = vec![0.0f32; N];
        let mut kg = vec![0.0f32; N];
        let mut grp = vec![0u8; N];
        let mut sr = vec![0.0f32; N];
        let mut sg = vec![0.0f32; N];
        let mut sb = vec![0.0f32; N];
        let mut wet = vec![0.0f32; N];

        let emit = |er: &mut [f32], eg: &mut [f32], eb: &mut [f32], ar: &mut [f32], ag: &mut [f32], ab: &mut [f32], k: usize, r: f32, g: f32, b: f32| {
            er[k] = r;
            eg[k] = g;
            eb[k] = b;
            ar[k] = 0.0;
            ag[k] = 0.0;
            ab[k] = 0.0;
        };
        let surface = |er: &mut [f32], eg: &mut [f32], eb: &mut [f32], ar: &mut [f32], ag: &mut [f32], ab: &mut [f32], kg: &mut [f32], k: usize, r: f32, g: f32, b: f32, kv: f32| {
            er[k] = 0.0;
            eg[k] = 0.0;
            eb[k] = 0.0;
            ar[k] = r;
            ag[k] = g;
            ab[k] = b;
            kg[k] = kv;
        };

        let mut wall_s = vec![0.0f32; W];
        let mut roof_y = vec![0.0f32; W];
        let mut bare_y = vec![0.0f32; W];
        let mut base_y = vec![0.0f32; W];
        let mut col_i = vec![0usize; W];
        let mut col_h = vec![0.0f32; W];
        let mut tank_col = vec![0u8; W];

        for x in 0..W {
            let xc = (x as f32 + 0.5) * INV_S;
            let side = if xc < VX { -1.0f32 } else { 1.0f32 };
            let list: &[[f32; 4]] = if side < 0.0 { &LEFT } else { &RIGHT };
            let s0 = (xc - VX).abs() / HALF;
            let z = F / s0;
            let mut i = 0usize;
            while i < list.len() - 1 && z >= list[i][1] {
                i += 1;
            }
            let mut s = s0;
            let mut hgt = list[i][2];
            if hgt == 0.0 {
                s = F / list[i][1];
                hgt = list[i + 1][2];
            }
            let mut extra = 0.0f32;
            for &[ts, a, b, e] in &TANKS {
                if ts == side && z >= a && z < b {
                    extra = e;
                    tank_col[x] = 1;
                }
            }
            wall_s[x] = s;
            base_y[x] = HY_F + EYE * s;
            bare_y[x] = HY_F - (hgt - EYE) * s;
            roof_y[x] = HY_F - (hgt + extra - EYE) * s;
            col_i[x] = i;
            col_h[x] = hgt;
        }
        for &[ms, at, e] in &MASTS {
            let s = F / at;
            let x = ((VX + ms * HALF * s) * SCALE).floor() as usize;
            if x < W {
                roof_y[x] = roof_y[x].min(bare_y[x] - e * s);
            }
        }

        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..W {
                let k = r * W + x;
                let xc = (x as f32 + 0.5) * INV_S;
                let side = if xc < VX { -1i32 } else { 1 };
                if y >= base_y[x] {
                    mat[k] = ROAD as u8;
                    let s = (y - HY_F) / EYE;
                    let z = F / s;
                    let xw = (xc - VX) / s;
                    let ax = xw.abs();
                    s_arr[k] = s;
                    let mut a = 0.11 + 0.07 * fbm(xw * 2.2, z * 1.1, 2);
                    let lo = ax - 0.5 / s;
                    let hi = ax + 0.5 / s;
                    let paint = clamp01((hi.min(2.66) - lo.max(2.52)) * s);
                    a = mix(a, 0.75, paint);
                    if ax > 2.85 {
                        a = if z % 0.55 < 0.08 { 0.07 } else { 0.2 };
                    }
                    surface(&mut er, &mut eg, &mut eb, &mut ar, &mut ag, &mut ab, &mut kg, k, a * 0.82, a * 0.86, a, 0.6);
                    er[k] = paint * 0.13;
                    eg[k] = paint * 0.14;
                    eb[k] = paint * 0.17;
                    wet[k] = 0.5 + 0.5 * smooth(0.42, 0.6, fbm(xw * 0.9 + 3.0, z * 0.35, 3));
                    continue;
                }
                let tank_leg = tank_col[x] != 0
                    && y < bare_y[x]
                    && y > roof_y[x]
                    && (HY_F - y) / wall_s[x] + EYE - col_h[x] < 0.45
                    && (x & 1) == 0;
                if y < roof_y[x] || tank_leg {
                    mat[k] = SKY as u8;
                    continue;
                }
                mat[k] = WALL as u8;
                let s = wall_s[x];
                s_arr[k] = s;
                let list: &[[f32; 4]] = if side < 0 { &LEFT } else { &RIGHT };
                let i = col_i[x];
                let [z0, z1, hgt_b, front_f] = list[i];
                let front = front_f as i32;
                let h = EYE + (HY_F - y) / s;
                let tone = 0.75 + 0.5 * hash(i as i32, side + 7);
                let tex = 0.8 + 0.35 * fbm(xc * 0.6, y * 0.6, 2);
                let wr = 0.3 * tone * tex;
                let wg = 0.28 * tone * tex;
                let wb = 0.33 * tone * tex;
                if hgt_b == 0.0 {
                    let xw = (xc - VX) / s;
                    let dl = (xw - 3.65).hypot((h - 2.9) * 0.8);
                    if dl < 0.1 {
                        emit(&mut er, &mut eg, &mut eb, &mut ar, &mut ag, &mut ab, k, 1.2, 1.0, 0.7);
                    } else if h > 2.95 && h < 3.05 && (xw - 3.65).abs() < 0.16 {
                        surface(&mut er, &mut eg, &mut eb, &mut ar, &mut ag, &mut ab, &mut kg, k, 0.05, 0.05, 0.06, 0.4);
                    } else if (xw - 3.36).abs() < 0.05 {
                        surface(&mut er, &mut eg, &mut eb, &mut ar, &mut ag, &mut ab, &mut kg, k, 0.12, 0.12, 0.14, 0.6);
                    } else if xw > 3.85 && h < 2.1 {
                        surface(&mut er, &mut eg, &mut eb, &mut ar, &mut ag, &mut ab, &mut kg, k, 0.06, 0.05, 0.05, 0.5);
                    } else {
                        let pool = (-dl / 0.9).exp() * 0.55;
                        surface(&mut er, &mut eg, &mut eb, &mut ar, &mut ag, &mut ab, &mut kg, k, wr * 0.8, wg * 0.8, wb * 0.8, 1.0);
                        er[k] = pool * 0.9;
                        eg[k] = pool * 0.62;
                        eb[k] = pool * 0.36;
                    }
                    continue;
                }
                let z = F / s;
                if side < 0 && i == 0 {
                    let lx = VX - HALF * (F / 1.62);
                    let ly = HY_F - (2.2 - EYE) * (F / 1.62);
                    let dl = ((xc - lx) / 1.4).hypot((y - ly) / 1.1);
                    if dl < 1.0 {
                        emit(&mut er, &mut eg, &mut eb, &mut ar, &mut ag, &mut ab, k, 1.3, 0.95, 0.6);
                        continue;
                    }
                    if dl < 1.9 && y < ly - 0.6 {
                        surface(&mut er, &mut eg, &mut eb, &mut ar, &mut ag, &mut ab, &mut kg, k, 0.06, 0.06, 0.07, 0.5);
                        continue;
                    }
                }
                if h > 2.6 {
                    let fl = ((h - 2.9) / 2.8).floor() as i32;
                    let fh = h - 2.9 - fl as f32 * 2.8;
                    let bay = ((z - z0 - 0.5) / 1.9).floor() as i32;
                    let bz = z - z0 - 0.5 - bay as f32 * 1.9;
                    if h > 2.9 && fh > 0.55 && fh < 1.85 && bz > 0.3 && bz < 1.3 && z < z1 - 0.5 && h < col_h[x] - 0.5 {
                        let hh = hash(bay * 7 + fl, side * 31 + i as i32);
                        if hh < 0.36 {
                            let v = (0.3 + 0.3 * hash(bay, fl + 9)) * if fh % 0.17 < 0.045 { 0.55 } else { 1.0 };
                            if hh < 0.12 {
                                emit(&mut er, &mut eg, &mut eb, &mut ar, &mut ag, &mut ab, k, 0.5 * v, 0.72 * v, v);
                            } else {
                                emit(&mut er, &mut eg, &mut eb, &mut ar, &mut ag, &mut ab, k, v, 0.7 * v, 0.4 * v);
                            }
                        } else {
                            surface(&mut er, &mut eg, &mut eb, &mut ar, &mut ag, &mut ab, &mut kg, k, 0.08, 0.09, 0.13, 0.9);
                        }
                    } else if h > 2.9 && fh < 0.14 {
                        surface(&mut er, &mut eg, &mut eb, &mut ar, &mut ag, &mut ab, &mut kg, k, wr * 1.25, wg * 1.25, wb * 1.25, 1.0);
                    } else {
                        surface(&mut er, &mut eg, &mut eb, &mut ar, &mut ag, &mut ab, &mut kg, k, wr, wg, wb, 1.0);
                    }
                    if side < 0 && i == 2 && z > 4.85 && z < 6.75 && h > 2.45 && h < 2.85 {
                        let m = (z - 4.85) % 0.42;
                        let letter = m > 0.1 && m < 0.3 && h > 2.53 && h < 2.77;
                        let mult = if letter { 0.12 } else { 0.9 };
                        emit(&mut er, &mut eg, &mut eb, &mut ar, &mut ag, &mut ab, k, AMBER[0] * mult, AMBER[1] * mult, AMBER[2] * mult);
                    }
                    continue;
                }
                surface(&mut er, &mut eg, &mut eb, &mut ar, &mut ag, &mut ab, &mut kg, k, wr, wg, wb, 1.0);
                if front == 1 {
                    let lx = VX - HALF * (F / 1.62);
                    let ly = HY_F - (2.2 - EYE) * (F / 1.62);
                    let pool = (-((xc - lx) * 0.7).hypot(y - ly) / 11.0).exp() * 0.42;
                    if h < 2.15 {
                        let rib = if h % 0.11 < 0.035 { 0.3 } else { 1.0 };
                        surface(&mut er, &mut eg, &mut eb, &mut ar, &mut ag, &mut ab, &mut kg, k, 0.27 * rib, 0.29 * rib, 0.35 * rib, 1.0);
                        er[k] = pool * rib;
                        eg[k] = pool * 0.72 * rib;
                        eb[k] = pool * 0.45 * rib;
                    } else {
                        surface(&mut er, &mut eg, &mut eb, &mut ar, &mut ag, &mut ab, &mut kg, k, 0.16, 0.16, 0.2, 1.0);
                    }
                } else if front == 2 {
                    let zz = z - z0;
                    if zz > 0.3 && zz < z1 - z0 - 0.3 && h > 0.1 && h < 2.15 {
                        let cool = i == 4 && side < 0;
                        let shelf = (h - 0.75).abs() < 0.05 || (h - 1.3).abs() < 0.05 || (h - 1.82).abs() < 0.05;
                        let v = (if zz % 1.4 < 0.07 {
                            0.05
                        } else if shelf {
                            0.3
                        } else {
                            0.62
                        }) * (0.85 + 0.3 * hash((zz * 3.0).floor() as i32, 5));
                        if cool {
                            emit(&mut er, &mut eg, &mut eb, &mut ar, &mut ag, &mut ab, k, 0.7 * v, 0.85 * v, v);
                        } else {
                            emit(&mut er, &mut eg, &mut eb, &mut ar, &mut ag, &mut ab, k, v, 0.72 * v, 0.44 * v);
                        }
                    }
                } else if front == 3 {
                    let zz = z - z0;
                    if zz > 0.35 && zz < 1.15 {
                        if h < 2.0 {
                            surface(&mut er, &mut eg, &mut eb, &mut ar, &mut ag, &mut ab, &mut kg, k, 0.07, 0.05, 0.04, 0.8);
                        } else if h < 2.22 {
                            emit(&mut er, &mut eg, &mut eb, &mut ar, &mut ag, &mut ab, k, 0.55, 0.38, 0.2);
                        }
                    } else if zz > 1.5 && zz < 2.5 && h > 1.0 && h < 1.9 {
                        let lattice = zz % 0.12 < 0.03 || (h - 1.0) % 0.18 < 0.035;
                        if lattice {
                            surface(&mut er, &mut eg, &mut eb, &mut ar, &mut ag, &mut ab, &mut kg, k, 0.06, 0.04, 0.03, 0.6);
                        } else {
                            emit(&mut er, &mut eg, &mut eb, &mut ar, &mut ag, &mut ab, k, 0.5, 0.36, 0.2);
                        }
                    }
                } else if front == 4 {
                    surface(&mut er, &mut eg, &mut eb, &mut ar, &mut ag, &mut ab, &mut kg, k, 0.3, 0.19, 0.12, 1.0);
                    if z > 2.35 && z < 3.0 && h < 2.05 {
                        if h > 1.42 {
                            let slit = (z - 2.35) % 0.217 < 0.028;
                            let cz = (z - 2.675) / 0.09;
                            let ch = (h - 1.76) / 0.13;
                            let r2 = cz * cz + ch * ch;
                            let crest = r2 < 1.0 && r2 > 0.35;
                            if slit {
                                emit(&mut er, &mut eg, &mut eb, &mut ar, &mut ag, &mut ab, k, 0.8, 0.5, 0.22);
                            } else if crest {
                                emit(&mut er, &mut eg, &mut eb, &mut ar, &mut ag, &mut ab, k, 0.75, 0.74, 0.72);
                            } else {
                                emit(&mut er, &mut eg, &mut eb, &mut ar, &mut ag, &mut ab, k, 0.09, 0.1, 0.3);
                            }
                        } else {
                            let mut v = (if (h - 0.95).abs() < 0.06 {
                                0.35
                            } else {
                                0.5 + 0.35 * smooth(0.2, 1.4, h)
                            }) * if h < 0.3 { 0.6 } else { 1.0 };
                            for &pz in &[2.52f32, 2.83] {
                                let dz = (z - pz) / 0.075;
                                let dh = (h - 1.3) / 0.1;
                                let head = dz * dz + dh * dh < 1.0;
                                let back = h > 0.9 && h < 1.22 && (z - pz).abs() < 0.1 + 0.05 * smooth(1.2, 0.95, h);
                                if head || back {
                                    v = 0.07;
                                }
                            }
                            emit(&mut er, &mut eg, &mut eb, &mut ar, &mut ag, &mut ab, k, v, 0.6 * v, 0.28 * v);
                        }
                    } else if z > 1.5 && z < 1.85 && h > 1.05 && h < 1.8 {
                        let lattice = z % 0.11 < 0.03 || (h - 1.05) % 0.19 < 0.04;
                        if lattice {
                            surface(&mut er, &mut eg, &mut eb, &mut ar, &mut ag, &mut ab, &mut kg, k, 0.12, 0.07, 0.04, 0.6);
                        } else {
                            emit(&mut er, &mut eg, &mut eb, &mut ar, &mut ag, &mut ab, k, 0.6, 0.38, 0.18);
                        }
                    }
                }
            }
        }

        for k in 0..N {
            let x = ((k % W) as f32 + 0.5) * INV_S;
            let y = ((k / W) as f32 + 0.5) * INV_S;
            let v = clamp01(y / HY_F);
            let glow = end_glow(x, y);
            let v16 = v.powf(1.6);
            sr[k] = 0.11 + 0.16 * v16 + glow * END_COL[0];
            sg[k] = 0.08 + 0.08 * v16 + glow * END_COL[1];
            sb[k] = 0.24 + 0.16 * v16 + glow * END_COL[2];
        }

        for r in 12..57 {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 144..=155 {
                let xc = (x as f32 + 0.5) * INV_S;
                let k = r * W + x;
                if mat[k] != SKY as u8 {
                    continue;
                }
                let spire = (xc - 100.0).abs() < 1.0;
                if y < 15.0 && !(spire && y >= 9.0) {
                    continue;
                }
                mat[k] = TOWER as u8;
                s_arr[k] = 0.05;
                if y < 15.0 {
                    emit(&mut er, &mut eg, &mut eb, &mut ar, &mut ag, &mut ab, k, 0.015, 0.012, 0.025);
                } else if y < 17.0 {
                    emit(&mut er, &mut eg, &mut eb, &mut ar, &mut ag, &mut ab, k, 0.42, 0.36, 0.5);
                } else {
                    let lit = (x & 1) == 0 && (r & 1) == 1 && hash(x as i32, r as i32 + 5) < 0.45;
                    if lit {
                        emit(&mut er, &mut eg, &mut eb, &mut ar, &mut ag, &mut ab, k, 0.32, 0.24, 0.18);
                    } else {
                        emit(&mut er, &mut eg, &mut eb, &mut ar, &mut ag, &mut ab, k, 0.015, 0.012, 0.025);
                    }
                }
            }
        }

        for (p, &[px, pz, top, thick]) in POLES.iter().enumerate() {
            let s = F / pz;
            let xc = VX + px * s;
            let hw = (thick / 2.0) * s;
            let yt = HY_F - (top - EYE) * s;
            let yb = HY_F + EYE * s;
            let arm = top - 0.45;
            let r0 = ((yt - 3.0) * SCALE).floor().max(0.0) as usize;
            let r1 = ((yb * SCALE).ceil() as usize).min(H);
            let x0 = ((xc - 0.9 * s) * SCALE).floor().max(0.0) as usize;
            let x1 = (((xc + 0.9 * s) * SCALE).ceil() as usize).min(W);
            for r in r0..r1 {
                let y = (r as f32 + 0.5) * INV_S;
                let h = EYE + (HY_F - y) / s;
                for x in x0..x1 {
                    let px_cell = (x as f32 + 0.5) * INV_S;
                    let k = r * W + x;
                    if s_arr[k] >= s {
                        continue;
                    }
                    let mut cov = if h <= top && h >= 0.0 {
                        clamp01(((px_cell + 0.5 * INV_S).min(xc + hw) - (px_cell - 0.5 * INV_S).max(xc - hw)) * SCALE)
                    } else {
                        0.0
                    };
                    let on_arm = (h - arm).abs() < (0.5 / s).max(0.06) && (px_cell - xc).abs() < 0.65 * s;
                    let can = p == 1 && h > 6.4 && h < 7.5 && px_cell - xc > 0.0 && px_cell - xc < 0.45 * s;
                    if on_arm || can {
                        cov = cov.max(if can { 1.0 } else { clamp01(0.12 * s) });
                    }
                    if cov < 0.05 {
                        continue;
                    }
                    let (mut cr, mut cg, mut cb) = (0.36f32, 0.36f32, 0.4f32);
                    if p == 0 {
                        let u = (px_cell - xc) / hw;
                        let round = 0.55 + 0.45 * clamp01(1.0 - u * u).sqrt();
                        cr *= round;
                        cg *= round;
                        cb *= round;
                        if h > 0.25 && h < 1.8 {
                            if (h * 4.5 + u * 0.35).rem_euclid(1.0) < 0.5 {
                                cr = 0.9;
                                cg = 0.72;
                                cb = 0.08;
                            } else {
                                cr = 0.05;
                                cg = 0.05;
                                cb = 0.05;
                            }
                        } else if h > 1.95 && h < 2.35 && u.abs() < 0.85 {
                            if (x + r) % 2 == 0 && h > 2.03 && h < 2.27 {
                                cr = 0.85;
                                cg = 0.88;
                                cb = 0.95;
                            } else {
                                cr = 0.12;
                                cg = 0.25;
                                cb = 0.75;
                            }
                        }
                    } else if can {
                        cr = 0.4;
                        cg = 0.42;
                        cb = 0.46;
                    } else {
                        cr = 0.12;
                        cg = 0.12;
                        cb = 0.15;
                    }
                    ar[k] = mix(ar[k], cr, cov);
                    ag[k] = mix(ag[k], cg, cov);
                    ab[k] = mix(ab[k], cb, cov);
                    er[k] *= 1.0 - cov;
                    eg[k] *= 1.0 - cov;
                    eb[k] *= 1.0 - cov;
                    kg[k] = mix(kg[k], 1.0, cov);
                    if cov > 0.5 {
                        mat[k] = POLE as u8;
                        s_arr[k] = s;
                    }
                }
            }
        }

        for &[ax, ah, az, bx, bh, bz, sag] in &WIRES {
            let mut px = 0.0f32;
            let mut py = 0.0f32;
            let mut ps = 0.0f32;
            for i in 0..=120 {
                let q = i as f32 / 120.0;
                let wx = mix(ax, bx, q);
                let wz = mix(az, bz, q);
                let wh = mix(ah, bh, q) - sag * 4.0 * q * (1.0 - q);
                let s = F / wz;
                let sx = VX + wx * s;
                let sy = HY_F - (wh - EYE) * s;
                if i > 0 {
                    let minx = ((px.min(sx) - 1.0) * SCALE).floor().max(0.0) as usize;
                    let maxx = (((px.max(sx) + 1.0) * SCALE).ceil() as usize).min(W - 1);
                    let miny = ((py.min(sy) - 1.0) * SCALE).floor().max(0.0) as usize;
                    let maxy = (((py.max(sy) + 1.0) * SCALE).ceil() as usize).min(H - 1);
                    let dx = sx - px;
                    let dy = sy - py;
                    let len2 = (dx * dx + dy * dy).max(1e-6);
                    for r in miny..=maxy {
                        let y = (r as f32 + 0.5) * INV_S;
                        for x in minx..=maxx {
                            let k = r * W + x;
                            let xc = (x as f32 + 0.5) * INV_S;
                            let kk = clamp01(((xc - px) * dx + (y - py) * dy) / len2);
                            let ex = px + dx * kk - xc;
                            let ey = py + dy * kk - y;
                            let cov = clamp01(1.15 - ex.hypot(ey) * 1.5) * 0.9;
                            let s2 = mix(ps, s, kk);
                            if cov < 0.05 || s_arr[k] >= s2 {
                                continue;
                            }
                            ar[k] = mix(ar[k], 0.05, cov);
                            ag[k] = mix(ag[k], 0.05, cov);
                            ab[k] = mix(ab[k], 0.07, cov);
                            er[k] *= 1.0 - cov;
                            eg[k] *= 1.0 - cov;
                            eb[k] *= 1.0 - cov;
                            kg[k] = mix(kg[k], 0.8, cov);
                            if mat[k] == SKY as u8 || mat[k] == TOWER as u8 {
                                sr[k] *= 1.0 - cov;
                                sg[k] *= 1.0 - cov;
                                sb[k] *= 1.0 - cov;
                            }
                            if cov > 0.45 && mat[k] != ROAD as u8 {
                                if mat[k] == SKY as u8 || mat[k] == TOWER as u8 {
                                    mat[k] = WIRE as u8;
                                }
                                s_arr[k] = s_arr[k].max(0.01);
                            }
                        }
                    }
                }
                px = sx;
                py = sy;
                ps = s;
            }
        }

        {
            let s = VEND_S;
            let s2 = s / (1.0 + (0.7 * s) / F);
            let cans = [
                [1.0f32, 0.16, 0.1],
                [0.15, 0.4, 1.0],
                [1.0, 0.55, 0.1],
                [0.2, 0.85, 0.45],
                [0.95, 0.95, 0.95],
                [1.0, 0.85, 0.15],
                [0.85, 0.2, 0.6],
            ];
            for r in 0..H {
                let y = (r as f32 + 0.5) * INV_S;
                let h0 = EYE + (HY_F - y) / s;
                for x in 60..120 {
                    let k = r * W + x;
                    let xc = (x as f32 + 0.5) * INV_S;
                    let u = (xc - VX) / s + 3.15;
                    if u >= 0.0 && u <= 0.95 && h0 >= 0.0 && h0 <= 1.83 && s_arr[k] < s {
                        mat[k] = VEND as u8;
                        s_arr[k] = s;
                        grp[k] = 0;
                        let (mut cr, mut cg, mut cb) = (0.62f32, 0.66f32, 0.74f32);
                        if u > 0.05 && u < 0.9 && h0 > 0.05 && h0 < 1.78 {
                            if h0 > 1.5 {
                                cr = 0.85;
                                cg = 0.93;
                                cb = 1.0;
                                if h0 > 1.6 && h0 < 1.71 {
                                    cr = 1.0;
                                    cg = 0.18;
                                    cb = 0.12;
                                }
                            } else if h0 > 0.53 {
                                let band = if h0 > 1.13 { 0 } else if h0 > 0.83 { 1 } else { 2 };
                                let b0 = [1.13f32, 0.83, 0.53][band];
                                let hb = h0 - b0;
                                let slot = ((u - 0.08) / 0.135).floor() as i32;
                                let su = u - 0.08 - slot as f32 * 0.135;
                                cr = 0.82;
                                cg = 0.9;
                                cb = 1.0;
                                if hb < 0.045 {
                                    let lit = su > 0.05 && su < 0.09 && slot >= 0 && slot < 6;
                                    cr = if lit { 0.35 } else { 0.2 };
                                    cg = if lit { 0.75 } else { 0.22 };
                                    cb = if lit { 1.0 } else { 0.28 };
                                } else if hb > 0.07 && hb < 0.26 && slot >= 0 && slot < 6 && su > 0.02 && su < 0.1 {
                                    let c = cans[(hash(slot, band as i32 + 3) * cans.len() as f32) as usize % cans.len()];
                                    cr = c[0] * 0.95;
                                    cg = c[1] * 0.95;
                                    cb = c[2] * 0.95;
                                }
                            } else {
                                cr = 0.3;
                                cg = 0.32;
                                cb = 0.38;
                                if u > 0.12 && u < 0.62 && h0 > 0.1 && h0 < 0.26 {
                                    cr = 0.02;
                                    cg = 0.02;
                                    cb = 0.03;
                                }
                                if u > 0.7 && u < 0.86 && h0 > 0.3 && h0 < 0.46 {
                                    let read = h0 > 0.38 && h0 < 0.44;
                                    cr = if read { 0.2 } else { 0.06 };
                                    cg = if read { 1.0 } else { 0.06 };
                                    cb = if read { 0.5 } else { 0.08 };
                                }
                            }
                        }
                        emit(&mut er, &mut eg, &mut eb, &mut ar, &mut ag, &mut ab, k, cr, cg, cb);
                    }
                }
            }
            let xin = VX - 2.2 * s;
            let xend = VX - 2.2 * s2;
            let x0 = ((xin * SCALE).floor() as i32).max(0) as usize;
            let x1 = ((xend * SCALE).ceil() as usize).min(W);
            for x in x0..x1 {
                let sc = (VX - (x as f32 + 0.5) * INV_S) / 2.2;
                if sc > s || sc < s2 {
                    continue;
                }
                let along = (F / sc - F / s) / 0.7;
                for r in 0..H {
                    let y = (r as f32 + 0.5) * INV_S;
                    let h = EYE + (HY_F - y) / sc;
                    let k = r * W + x;
                    if h < 0.0 || h > 1.83 || s_arr[k] >= sc {
                        continue;
                    }
                    mat[k] = VEND as u8;
                    s_arr[k] = sc;
                    let seam = (along - 0.5).abs() < 0.04;
                    let v = (if h > 1.72 { 0.5 } else { 0.36 }) * (if seam { 0.6 } else { 1.0 }) * (1.0 - 0.3 * along);
                    emit(&mut er, &mut eg, &mut eb, &mut ar, &mut ag, &mut ab, k, v * 0.92, v * 0.96, v * 1.05);
                }
            }
        }

        let mut bulbs = Vec::new();
        let mut order: Vec<usize> = (0..SIGNS.len()).collect();
        order.sort_by(|&a, &b| SIGNS[a].s.partial_cmp(&SIGNS[b].s).unwrap());
        for si in order {
            let sg_def = &SIGNS[si];
            let side = sg_def.side;
            let s = sg_def.s;
            let g = sg_def.g;
            let kind = sg_def.kind;
            let hue = sg_def.hue;
            let w = sg_def.w;
            let xo = (VX + side * sg_def.edge * s).round() as i32;
            let x0 = if side < 0.0 { xo } else { xo - w };
            let x1 = x0 + w;
            let y1 = (HY_F - (sg_def.hb - EYE) * s).round() as i32;
            let n = sg_def.text.len() as i32;
            let m = if kind == BULBS { 3 } else { g + 1 };
            let step = 5 * g + g + 1;
            let hc = if g > 0 { 2 * m + n * step - g - 1 } else { sg_def.rows };
            let y0 = y1 - hc;
            let gx = x0 + ((w - 5 * g) / 2);
            let pale = [mix(hue[0], 1.0, 0.32), mix(hue[1], 1.0, 0.32), mix(hue[2], 1.0, 0.32)];
            let mut ring = 0usize;
            let py0 = ((y0 as f32 * SCALE).floor() as i32).max(0);
            let py1 = ((y1 as f32 * SCALE).ceil() as i32).min(H as i32);
            let px0 = ((x0 as f32 * SCALE).floor() as i32).max(0);
            let px1 = ((x1 as f32 * SCALE).ceil() as i32).min(W as i32);
            for r in py0..py1 {
                let ly_f = (r as f32 + 0.5) * INV_S;
                for x in px0..px1 {
                    let k = r as usize * W + x as usize;
                    if s_arr[k] >= s {
                        continue;
                    }
                    let lx_f = (x as f32 + 0.5) * INV_S;
                    let i = (lx_f - x0 as f32).floor() as i32;
                    let j = (ly_f - y0 as f32).floor() as i32;
                    let edge = x == px0 || x == px1 - 1 || r == py0 || r == py1 - 1;
                    let mut stroke = false;
                    let mut gi = -1i32;
                    if g > 0 {
                        gi = (j - m).div_euclid(step);
                        let gr_p = j - m - gi * step;
                        let gc_p = (lx_f - gx as f32).floor() as i32;
                        if gi >= 0 && gi < n && gr_p >= 0 && gr_p < 5 * g && gc_p >= 0 && gc_p < 5 * g {
                            let glyph = font_glyph(sg_def.text[gi as usize]);
                            stroke = glyph[((gr_p / g) * 6 + (gc_p / g)) as usize] == b'#';
                        }
                    } else if w > 2 && i > 0 && i < w - 1 {
                        stroke = j % 4 == 1 || j % 4 == 2;
                    }
                    let (cr, cg, cb) = if kind == NEON {
                        if edge {
                            (hue[0], hue[1], hue[2])
                        } else if stroke {
                            (pale[0], pale[1], pale[2])
                        } else {
                            (0.03 + hue[0] * 0.05, 0.025 + hue[1] * 0.05, 0.045 + hue[2] * 0.05)
                        }
                    } else if kind == PANEL {
                        if stroke {
                            (hue[0] * 0.07, hue[1] * 0.07, hue[2] * 0.07)
                        } else if edge && w > 3 {
                            (hue[0] * 0.55, hue[1] * 0.55, hue[2] * 0.55)
                        } else {
                            (pale[0] * 0.92, pale[1] * 0.92, pale[2] * 0.92)
                        }
                    } else if kind == WHITE {
                        if stroke {
                            (hue[0] * 0.9, hue[1] * 0.9, hue[2] * 0.9)
                        } else if edge {
                            (hue[0] * 0.7, hue[1] * 0.7, hue[2] * 0.7)
                        } else {
                            (0.95, 0.93, 0.88)
                        }
                    } else {
                        if edge {
                            if (x - px0 + r - py0) % 2 == 0 {
                                bulbs.push((k, ring));
                                ring += 1;
                            }
                            (0.04, 0.03, 0.03)
                        } else if stroke {
                            (1.0, 0.95, 0.86)
                        } else {
                            (hue[0] * 0.42, hue[1] * 0.42, hue[2] * 0.42)
                        }
                    };
                    mat[k] = SIGN as u8;
                    s_arr[k] = s;
                    emit(&mut er, &mut eg, &mut eb, &mut ar, &mut ag, &mut ab, k, cr, cg, cb);
                    grp[k] = if sg_def.group != 0 {
                        sg_def.group
                    } else if sg_def.fail >= 0 && gi == sg_def.fail && stroke {
                        3
                    } else {
                        0
                    };
                }
            }
            let xin = if side < 0.0 { x1 } else { x0 } as f32;
            let xw_in = (xin - VX) / s;
            let s2 = s / (1.0 + (THICK * s) / F);
            let xend = VX + xw_in * s2;
            let hb = EYE + (HY_F - y1 as f32) / s;
            let ht = EYE + (HY_F - y0 as f32) / s;
            let lo = (xin.min(xend) * SCALE).floor().max(0.0) as usize;
            let hi = ((xin.max(xend) * SCALE).ceil() as usize).min(W);
            for x in lo..hi {
                let sc = ((x as f32 + 0.5) * INV_S - VX) / xw_in;
                if sc > s || sc < s2 {
                    continue;
                }
                let yt = HY_F - (ht - EYE) * sc;
                let yb = HY_F - (hb - EYE) * sc;
                let r0 = (yt * SCALE).floor().max(0.0) as usize;
                let r1 = ((yb * SCALE).ceil() as usize).min(H);
                for r in r0..r1 {
                    let y = (r as f32 + 0.5) * INV_S;
                    let k = r * W + x;
                    if y < yt || y >= yb || s_arr[k] >= sc {
                        continue;
                    }
                    let v = if kind == NEON {
                        0.14
                    } else if kind == BULBS {
                        0.3
                    } else {
                        0.5
                    };
                    let c = if kind == WHITE {
                        [0.95, 0.93, 0.88]
                    } else if kind == NEON {
                        hue
                    } else {
                        pale
                    };
                    mat[k] = SIDE as u8;
                    s_arr[k] = sc;
                    emit(&mut er, &mut eg, &mut eb, &mut ar, &mut ag, &mut ab, k, c[0] * v, c[1] * v, c[2] * v);
                    grp[k] = sg_def.group;
                }
            }
        }

        {
            let s = 18.0f32;
            let y0 = ((HY_F + (EYE - 0.14) * s) * SCALE).round().max(0.0) as usize;
            let y1 = (((HY_F + EYE * s) * SCALE).round() as usize).min(H);
            for &xw in &[2.1f32, 2.4] {
                let x = ((VX + xw * s) * SCALE).floor() as usize;
                for r in y0..y1 {
                    let k = r * W + x;
                    if s_arr[k] < s {
                        mat[k] = POLE as u8;
                        s_arr[k] = s;
                        surface(&mut er, &mut eg, &mut eb, &mut ar, &mut ag, &mut ab, &mut kg, k, 0.05, 0.05, 0.06, 0.5);
                    }
                }
            }
        }

        let mut lr = vec![0.0f32; N];
        let mut lg = vec![0.0f32; N];
        let mut lb = vec![0.0f32; N];
        for li in 0..LANTERNS.len() {
            draw_lantern(li, 0.0, |k, r, g, b| {
                lr[k] = r;
                lg[k] = g;
                lb[k] = b;
            });
        }

        let mut fog = vec![0.0f32; N];
        let mut hzr = vec![0.0f32; N];
        let mut hzg = vec![0.0f32; N];
        let mut hzb = vec![0.0f32; N];
        for k in 0..N {
            let s = s_arr[k];
            fog[k] = if mat[k] == TOWER as u8 {
                0.1
            } else if s > 0.0 {
                1.0 - (-F / s / ZF).exp()
            } else {
                0.0
            };
            let x = ((k % W) as f32 + 0.5) * INV_S;
            let y = ((k / W) as f32 + 0.5) * INV_S;
            let g = end_glow(x, y) * 1.1;
            hzr[k] = 0.1 + g * END_COL[0];
            hzg[k] = 0.07 + g * END_COL[1];
            hzb[k] = 0.16 + g * END_COL[2];
        }

        let shade = |e_r: &[f32], e_g: &[f32], e_b: &[f32]| -> (Vec<f32>, Vec<f32>, Vec<f32>, Vec<f32>, Vec<f32>, Vec<f32>) {
            let mut sum_r = vec![0.0f32; N];
            let mut sum_g = vec![0.0f32; N];
            let mut sum_b = vec![0.0f32; N];
            for k in 0..N {
                sum_r[k] = e_r[k] + lr[k];
                sum_g[k] = e_g[k] + lg[k];
                sum_b[k] = e_b[k] + lb[k];
            }
            let gr = glow_pass(&sum_r);
            let gg = glow_pass(&sum_g);
            let gb = glow_pass(&sum_b);
            let mut cr = vec![0.0f32; N];
            let mut cg = vec![0.0f32; N];
            let mut cb = vec![0.0f32; N];
            for k in 0..N {
                let m = mat[k] as usize;
                let (r, g, b) = if m == SKY || m == WIRE {
                    let mut rr = sr[k] + gr[k] * 0.06;
                    let mut gg_v = sg[k] + gg[k] * 0.06;
                    let mut bb = sb[k] + gb[k] * 0.06;
                    if m == WIRE {
                        rr = rr * 0.3 + gr[k] * 0.3;
                        gg_v = gg_v * 0.3 + gg[k] * 0.3;
                        bb = bb * 0.3 + gb[k] * 0.3;
                    }
                    (rr, gg_v, bb)
                } else {
                    let kv = (kg[k] + if m == SIGN { 0.05 } else { 0.0 }) * 2.4;
                    let mut rr = e_r[k] + ar[k] * (0.06 + gr[k] * kv);
                    let mut gg_v = e_g[k] + ag[k] * (0.05 + gg[k] * kv);
                    let mut bb = e_b[k] + ab[k] * (0.09 + gb[k] * kv);
                    let f = fog[k];
                    rr = mix(rr, hzr[k] + gr[k] * 0.3, f);
                    gg_v = mix(gg_v, hzg[k] + gg[k] * 0.3, f);
                    bb = mix(bb, hzb[k] + gb[k] * 0.3, f);
                    (rr, gg_v, bb)
                };
                cr[k] = r;
                cg[k] = g;
                cb[k] = b;
            }
            (cr, cg, cb, gr, gg, gb)
        };

        let mirror = |c_r: &[f32], c_g: &[f32], c_b: &[f32]| -> [Vec<f32>; 3] {
            let mut xr = vec![0.0f32; W * XH];
            let mut xg = vec![0.0f32; W * XH];
            let mut xb = vec![0.0f32; W * XH];
            let mut xd = vec![-1.0f32; W * XH];
            for k in 0..N {
                let m = mat[k] as usize;
                if m == ROAD {
                    continue;
                }
                let x = k % W;
                let r = k / W;
                let s = s_arr[k];
                let rr = ((2.0 * HY_F + 2.0 * EYE * s) * SCALE - r as f32 - 0.5).floor() as i32;
                if rr < HY as i32 || rr >= XH as i32 || (rr < H as i32 && mat[rr as usize * W + x] != ROAD as u8) {
                    continue;
                }
                let q = rr as usize * W + x;
                if s <= xd[q] {
                    continue;
                }
                xd[q] = s;
                let f = GIVE[m];
                xr[q] = c_r[k] * f;
                xg[q] = c_g[k] * f;
                xb[q] = c_b[k] * f;
            }
            let mut rr = vec![0.0f32; N];
            let mut rg = vec![0.0f32; N];
            let mut rb = vec![0.0f32; N];
            let mut up_r = vec![0.0f32; XH];
            let mut up_g = vec![0.0f32; XH];
            let mut up_b = vec![0.0f32; XH];
            for x in 0..W {
                for r in (HY + 1)..XH {
                    let q = r * W + x;
                    if xd[q] < 0.0 && xd[q - W] >= 0.0 {
                        xr[q] = xr[q - W];
                        xg[q] = xg[q - W];
                        xb[q] = xb[q - W];
                        xd[q] = 0.0;
                    }
                }
                let mut ur = 0.0f32;
                let mut ug = 0.0f32;
                let mut ub = 0.0f32;
                let mut dr = 0.0f32;
                let mut dg = 0.0f32;
                let mut db = 0.0f32;
                for r in (HY..XH).rev() {
                    let q = r * W + x;
                    ur = ur * 0.96 + xr[q] * 0.04;
                    ug = ug * 0.96 + xg[q] * 0.04;
                    ub = ub * 0.96 + xb[q] * 0.04;
                    up_r[r] = ur;
                    up_g[r] = ug;
                    up_b[r] = ub;
                }
                for r in HY..H {
                    let q = r * W + x;
                    dr = dr * 0.9 + xr[q] * 0.1;
                    dg = dg * 0.9 + xg[q] * 0.1;
                    db = db * 0.9 + xb[q] * 0.1;
                    if mat[q] != ROAD as u8 {
                        continue;
                    }
                    let y = (r as f32 + 0.5) * INV_S;
                    let fres = 0.45 + 0.55 * smooth(LOG_H + 6.0, HY_F + 3.0, y);
                    rr[q] = (xr[q] * 0.35 + dr * 0.5 + up_r[r] * 1.1) * fres;
                    rg[q] = (xg[q] * 0.35 + dg * 0.5 + up_g[r] * 1.1) * fres;
                    rb[q] = (xb[q] * 0.35 + db * 0.5 + up_b[r] * 1.1) * fres;
                }
            }
            [rr, rg, rb]
        };

        let (cr, cg, cb, gr, gg, gb) = shade(&er, &eg, &eb);
        let [mut rr, mut rg, mut rb] = mirror(&cr, &cg, &cb);

        let mut drop_c_ks: [Vec<usize>; 3] = [Vec::new(), Vec::new(), Vec::new()];
        let mut drop_c_vs: [Vec<f32>; 3] = [Vec::new(), Vec::new(), Vec::new()];
        let mut drop_r: [[Vec<f32>; 3]; 3] = [
            [Vec::new(), Vec::new(), Vec::new()],
            [Vec::new(), Vec::new(), Vec::new()],
            [Vec::new(), Vec::new(), Vec::new()],
        ];
        for gi in 1..=3usize {
            let mut er2 = er.clone();
            let mut eg2 = eg.clone();
            let mut eb2 = eb.clone();
            for k in 0..N {
                if grp[k] != gi as u8 {
                    continue;
                }
                if gi == 3 {
                    er2[k] = 0.03 + PINK[0] * 0.05;
                    eg2[k] = 0.025 + PINK[1] * 0.05;
                    eb2[k] = 0.045 + PINK[2] * 0.05;
                } else {
                    er2[k] *= 0.08;
                    eg2[k] *= 0.08;
                    eb2[k] *= 0.08;
                }
            }
            let (cr2, cg2, cb2, _, _, _) = shade(&er2, &eg2, &eb2);
            let mut ks = Vec::new();
            let mut vs = Vec::new();
            for k in 0..N {
                let d = (cr[k] - cr2[k]).abs() + (cg[k] - cg2[k]).abs() + (cb[k] - cb2[k]).abs();
                if d > 0.004 {
                    ks.push(k);
                    vs.push(cr[k] - cr2[k]);
                    vs.push(cg[k] - cg2[k]);
                    vs.push(cb[k] - cb2[k]);
                }
            }
            drop_c_ks[gi - 1] = ks;
            drop_c_vs[gi - 1] = vs;
            let [rr2, rg2, rb2] = mirror(&cr2, &cg2, &cb2);
            drop_r[gi - 1] = [
                (0..N).map(|k| rr[k] - rr2[k]).collect(),
                (0..N).map(|k| rg[k] - rg2[k]).collect(),
                (0..N).map(|k| rb[k] - rb2[k]).collect(),
            ];
        }

        for k in 0..N {
            if mat[k] != ROAD as u8 {
                continue;
            }
            let s = s_arr[k];
            let d = (((k % W) as f32 + 0.5) * INV_S - VX).abs();
            let path = (-(d / (1.4 + 0.36 * s)).powf(1.6)).exp() * (0.16 + 0.7 * (-s / 12.0).exp());
            rr[k] += path * END_COL[0];
            rg[k] += path * END_COL[1];
            rb[k] += path * END_COL[2];
        }

        let mut road_k = Vec::new();
        let mut sky_k = Vec::new();
        for k in 0..N {
            if mat[k] == ROAD as u8 {
                road_k.push(k);
            } else if mat[k] == SKY as u8 {
                sky_k.push(k);
            }
        }

        let mut cloud = vec![0.0f32; CW * HY];
        for r in 0..HY {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..CW {
                cloud[r * CW + x] = fbm_wrap(x as f32 * 0.03, y * 0.09, 4, (CW as f32 * 0.03) as i32, 0);
            }
        }

        let layers = [
            (150usize, 40.0f32, 3usize, 0.18f32, 0.1f32),
            (190, 72.0, 6, 0.38, 0.13),
            (60, 125.0, 11, 0.7, 0.17),
        ];
        let mut drops = Vec::new();
        for (li, &(count, v, len, b, sl)) in layers.iter().enumerate() {
            for i in 0..count {
                let s = (i * 7 + li * 1001) as i32;
                drops.push(Drop {
                    x0: hash(s, 1) * (LOG_W + 30.0) - 20.0,
                    y0: hash(s, 2) * (LOG_H + len as f32 + 6.0),
                    v: v * (0.85 + 0.3 * hash(s, 3)),
                    len,
                    b: b * (0.75 + 0.5 * hash(s, 4)),
                    sl,
                });
            }
        }

        let road_krx: Vec<(usize, usize, usize, f32, f32, f32)> = road_k
            .iter()
            .map(|&k| {
                let r = k / W;
                let x = k - r * W;
                let px = (x as f32 + 0.5) * INV_S;
                let y = (r as f32 + 0.5) * INV_S;
                let v = (y - HY_F) / (LOG_H - HY_F);
                (k, r * W, x, px, y, v)
            })
            .collect();
        let sky_krx: Vec<(usize, usize, f32)> = sky_k
            .iter()
            .map(|&k| {
                let r = k / W;
                let x = k - r * W;
                let px = (x as f32 + 0.5) * INV_S;
                (k, r * CW, px)
            })
            .collect();

        Self {
            lut: PaletteLut::new(&PALETTE),
            pow_lut: PowLut::new(0.64, 0.95),
            mat,
            s_arr,
            hzr,
            hzg,
            hzb,
            wet,
            bulbs,
            cr,
            cg,
            cb,
            gr,
            gg,
            gb,
            rr,
            rg,
            rb,
            drop_c_ks,
            drop_c_vs,
            drop_r,
            road_krx,
            sky_krx,
            cloud,
            drops,
            fr: vec![0.0f32; N],
            fg: vec![0.0f32; N],
            fb: vec![0.0f32; N],
            rain: vec![0.0f32; N],
            hold: vec![0.0f32; N],
        }
    }

    #[inline]
    fn flicker(gi: usize, t: f32) -> f32 {
        let f = (t * 15.0).floor() as i32;
        if gi == 1 {
            let c = (t + 3.0) % 9.0;
            if c < 0.9 {
                if hash(f, 11) > 0.45 { 1.0 } else { 0.1 }
            } else {
                0.96 + 0.04 * hash(f, 12)
            }
        } else if gi == 2 {
            let c = (t + 7.0) % 13.0;
            if c < 0.7 || (c > 4.0 && c < 4.8) {
                if hash(f, 21) > 0.5 { 1.0 } else { 0.0 }
            } else if c < 4.0 {
                0.0
            } else {
                1.0
            }
        } else {
            let c = (t + 1.5) % 7.0;
            if c < 1.2 {
                if hash(f, 31) > 0.35 { 1.0 } else { 0.0 }
            } else {
                1.0
            }
        }
    }

    pub fn render(&mut self, t: f32, cells: &mut [u8]) {
        self.fr.copy_from_slice(&self.cr);
        self.fg.copy_from_slice(&self.cg);
        self.fb.copy_from_slice(&self.cb);

        let mg = [1.0f32, Self::flicker(1, t), Self::flicker(2, t), Self::flicker(3, t)];
        for gi in 1..=3usize {
            let off = 1.0 - mg[gi];
            if off <= 0.0 {
                continue;
            }
            let ks = &self.drop_c_ks[gi - 1];
            let vs = &self.drop_c_vs[gi - 1];
            for (i, &k) in ks.iter().enumerate() {
                self.fr[k] -= vs[i * 3] * off;
                self.fg[k] -= vs[i * 3 + 1] * off;
                self.fb[k] -= vs[i * 3 + 2] * off;
            }
        }

        let drift = t * 0.9;
        for &(k, row_cw, px) in &self.sky_krx {
            let sx = px + drift;
            let ix_f = sx.floor();
            let fx = sx - ix_f;
            let ix = (ix_f as i32).rem_euclid(CW as i32) as usize;
            let c0 = self.cloud[row_cw + ix];
            let c1 = self.cloud[row_cw + if ix + 1 < CW { ix + 1 } else { 0 }];
            let c = 0.72 + 0.7 * smooth(0.35, 0.75, c0 + (c1 - c0) * fx);
            self.fr[k] *= c;
            self.fg[k] *= c;
            self.fb[k] *= c;
        }

        let tau = (t + 5.5).rem_euclid(24.0);
        let wk_k = clamp01((tau - 3.0) / 4.0);
        let ramp = if tau < 3.0 {
            0.0
        } else if tau < 7.0 {
            4.0 * (wk_k * wk_k * wk_k - (wk_k * wk_k * wk_k * wk_k) / 2.0)
        } else {
            2.0 + tau - 7.0
        };
        let wk_z = 5.6 + 0.06 * tau + 0.5 * ramp;
        let wk_xw = 4.4 - 4.05 * smooth(0.0, 5.5, tau);
        let wk_s = F / wk_z;
        let wk_fade = smooth(15.0, 12.0, wk_z);
        let wk_ph = tau * 1.7 * PI;

        let fs = wk_s;
        let fx = VX + wk_xw * fs;
        let fy = HY_F + EYE * fs;
        let fz = fs * 1.12;
        let seen = wk_fade * smooth(3.5, 2.7, wk_xw);
        let bx0 = ((fx - 0.62 * fz - 1.0) * SCALE).floor().max(0.0) as usize;
        let bx1 = (((fx + 0.62 * fz + 1.0) * SCALE).ceil() as usize).min(W - 1);

        for &(k, row_w, x, px, y, v) in &self.road_krx {
            let wob = (noise(px * 0.07 + 7.0, y * 0.55 - t * 0.9) - 0.5) * (0.6 + 4.0 * v)
                + (noise(px * 0.3, y * 1.3 - t * 2.1) - 0.5) * (0.3 + 1.2 * v);
            let sx = ((px + wob) * SCALE).clamp(0.0, W as f32 - 1.001);
            let sx_i = sx as usize;
            let j = row_w + sx_i;
            let f = sx - sx_i as f32;
            let dash = 0.3 + smooth(0.3, 0.65, noise(px * 0.09 + 3.0, y * (0.7 + 0.5 * v) - t * 1.5));
            let mut rr = self.rr[j] + (self.rr[j + 1] - self.rr[j]) * f;
            let mut rg = self.rg[j] + (self.rg[j + 1] - self.rg[j]) * f;
            let mut rb = self.rb[j] + (self.rb[j + 1] - self.rb[j]) * f;
            for gi in 1..=3usize {
                let off = 1.0 - mg[gi];
                if off <= 0.0 {
                    continue;
                }
                let dr = &self.drop_r[gi - 1][0];
                let dg = &self.drop_r[gi - 1][1];
                let db = &self.drop_r[gi - 1][2];
                rr -= (dr[j] + (dr[j + 1] - dr[j]) * f) * off;
                rg -= (dg[j] + (dg[j + 1] - dg[j]) * f) * off;
                rb -= (db[j] + (db[j + 1] - db[j]) * f) * off;
            }
            let mut a = dash * self.wet[k];
            if seen > 0.0 && x >= bx0 && x <= bx1 && y > fy && y < fy + 2.3 * fz {
                if walker_shape((px - fx) / fz, (y - fy) / fz, wk_ph) != 0 {
                    a *= 1.0 - 0.8 * seen;
                }
            }
            self.fr[k] += rr.max(0.0) * a;
            self.fg[k] += rg.max(0.0) * a;
            self.fb[k] += rb.max(0.0) * a;
        }

        for li in 0..LANTERNS.len() {
            let sw = 0.05 * fast_sin(t * 1.1 + LANTERNS[li][3]) + 0.015 * fast_sin(t * 2.7 + li as f32);
            let ls = LANTERNS[li][0];
            draw_lantern(li, sw, |k, r, g, b| {
                if self.s_arr[k] > ls {
                    return;
                }
                let f = if self.mat[k] == TOWER as u8 {
                    0.1
                } else if self.s_arr[k] > 0.0 {
                    1.0 - fast_exp(-F / self.s_arr[k] / ZF)
                } else {
                    0.0
                } * 0.3;
                self.fr[k] = mix(r, self.hzr[k], f);
                self.fg[k] = mix(g, self.hzg[k], f);
                self.fb[k] = mix(b, self.hzb[k], f);
            });
        }

        let chase = (t * 6.0).floor() as usize;
        for &(k, i) in &self.bulbs {
            let on = (i + chase) % 3 != 0;
            self.fr[k] = if on { 1.0 } else { 0.22 };
            self.fg[k] = if on { 0.9 } else { 0.1 };
            self.fb[k] = if on { 0.7 } else { 0.06 };
        }

        {
            let c = t.rem_euclid(24.0);
            let lamp = if c < 14.0 { 0 } else if c < 17.0 { 1 } else { 2 };
            let k = 61 * W + 148 + lamp;
            let col = [[0.25f32, 1.0, 0.55], [1.0, 0.75, 0.15], [1.0, 0.15, 0.1]][lamp];
            self.fr[k] = col[0];
            self.fg[k] = col[1];
            self.fb[k] = col[2];
            for o in [k - 1, k + 1, k - W, k + W] {
                self.fr[o] += col[0] * 0.12;
                self.fg[o] += col[1] * 0.12;
                self.fb[o] += col[2] * 0.12;
            }
            let on = t.rem_euclid(1.6) < 0.35;
            let kb = 12 * W + 148;
            self.fr[kb] = if on { 1.0 } else { 0.2 };
            self.fg[kb] = if on { 0.15 } else { 0.05 };
            self.fb[kb] = if on { 0.1 } else { 0.05 };
        }

        self.hold.fill(0.0);
        if wk_fade > 0.0 {
            let f = 0.7 * smooth(8.0, 26.0, wk_z);
            let top = ((fy - 2.3 * fz - 1.0) * SCALE).floor().max(0.0) as usize;
            let bot = ((fy * SCALE).ceil() as usize).min(H - 1);
            for r in top..=bot {
                for x in bx0..=bx1 {
                    let k = r * W + x;
                    if self.s_arr[k] >= fs {
                        continue;
                    }
                    let mut cov = 0.0f32;
                    let mut lit = 0.0f32;
                    for q in 0..4 {
                        let u = ((x as f32 + 0.25 + 0.5 * (q & 1) as f32) * INV_S - fx) / fz;
                        let v = (fy - (r as f32 + 0.25 + 0.5 * (q >> 1) as f32) * INV_S) / fz;
                        let sh = walker_shape(u, v, wk_ph);
                        if sh != 0 {
                            cov += 0.25;
                        }
                        if sh == 2 {
                            lit += 0.25;
                        }
                    }
                    if cov == 0.0 {
                        continue;
                    }
                    let l = lit / cov;
                    let cr = mix(0.006 + l * self.gr[k] * 0.12, self.hzr[k], f);
                    let cg = mix(0.005 + l * self.gg[k] * 0.12, self.hzg[k], f);
                    let cb = mix(0.01 + l * self.gb[k] * 0.12, self.hzb[k], f);
                    let a = cov * wk_fade;
                    self.fr[k] = mix(self.fr[k], cr, a);
                    self.fg[k] = mix(self.fg[k], cg, a);
                    self.fb[k] = mix(self.fb[k], cb, a);
                    self.hold[k] = a * (1.0 - f);
                }
            }
        }

        for i in 0..34 {
            let per = 0.7 + 0.6 * hash(i, 301);
            let tt = t + hash(i, 302) * per;
            let c = (tt / per).floor() as i32;
            let a = (tt - c as f32 * per) / per;
            let cy = 56.0 + 43.0 * hash(i * 7 + c, 303);
            let xw = (hash(i * 5 + c, 304) * 2.0 - 1.0) * 2.7;
            let s = (cy - HY_F) / EYE;
            let cx = VX + xw * s;
            let rad = (0.04 + 0.18 * a) * s;
            let sq = (EYE * s) / F;
            let ry = (rad * sq).max(0.6);
            let b = (1.0 - a).powf(1.4) * 0.8;
            let r0 = ((cy - ry - 1.0) * SCALE).floor().max(0.0) as usize;
            let r1 = (((cy + ry + 1.0) * SCALE).ceil() as usize).min(H - 1);
            let x0 = ((cx - rad - 1.0) * SCALE).floor().max(0.0) as usize;
            let x1 = (((cx + rad + 1.0) * SCALE).ceil() as usize).min(W - 1);
            for r in r0..=r1 {
                let y = (r as f32 + 0.5) * INV_S;
                for x in x0..=x1 {
                    let k = r * W + x;
                    if self.mat[k] != ROAD as u8 {
                        continue;
                    }
                    let d = (((x as f32 + 0.5) * INV_S - cx) / rad.max(0.6)).hypot((y - cy) / ry);
                    let dr = (d - 1.0) * (1.0 / 0.35);
                    let ring = fast_exp(-dr * dr) * b + if a < 0.12 && d < 0.6 { 0.5 } else { 0.0 };
                    if ring < 0.02 {
                        continue;
                    }
                    self.fr[k] += ring * (0.4 + self.rr[k] * 2.0);
                    self.fg[k] += ring * (0.44 + self.rg[k] * 2.0);
                    self.fb[k] += ring * (0.55 + self.rb[k] * 2.0);
                }
            }
        }

        self.rain.fill(0.0);
        for d in &self.drops {
            let span = LOG_H + d.len as f32 + 6.0;
            let head = (d.y0 + d.v * t).rem_euclid(span) - 3.0;
            let steps = ((d.len as f32) * SCALE).ceil() as usize;
            for i in 0..steps {
                let y = head - (i as f32) * INV_S;
                let r = (y * SCALE).floor() as i32;
                if r < 0 || r >= H as i32 {
                    continue;
                }
                let x = ((d.x0 + d.sl * y) * SCALE).floor() as i32;
                if x < 0 || x >= W as i32 {
                    continue;
                }
                let k = r as usize * W + x as usize;
                let a = d.b * (1.0 - (0.7 * i as f32) / steps as f32);
                if a > self.rain[k] {
                    self.rain[k] = a;
                }
            }
        }

        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            let fade = smooth(LOG_H + 8.0, LOG_H - 6.0, y);
            for x in 0..W {
                let k = r * W + x;
                let mut cr = self.fr[k];
                let mut cg = self.fg[k];
                let mut cb = self.fb[k];
                let rn = self.rain[k] * (1.0 - 0.85 * self.hold[k]);
                if rn > 0.0 {
                    cr += rn * (0.42 + self.gr[k] * 0.8);
                    cg += rn * (0.47 + self.gg[k] * 0.8);
                    cb += rn * (0.6 + self.gb[k] * 0.8);
                }
                cr = cr.max(0.0);
                cg = cg.max(0.0);
                cb = cb.max(0.0);
                let peak = cr.max(cg).max(cb).max(1e-4);
                let fl = FLOOR[self.mat[k] as usize] * (1.0 - self.hold[k]);
                let level = clamp01(fl + (1.0 - fl) * self.pow_lut.get(peak)) * fade;
                let mut step = (level * 3.0 + BAYER[(r & 3) * 4 + (x & 3)]).round().clamp(0.0, 3.0) as usize;
                if rn > 0.22 {
                    let min_s = if rn > 0.55 { 2 } else { 1 };
                    if step < min_s {
                        step = min_s;
                    }
                }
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
                    let s = (0.3 + 0.7 * want) / peak;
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
