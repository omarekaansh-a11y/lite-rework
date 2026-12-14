use super::common::{
    clamp01, fast_sin, fbm, fbm_wrap, hash, mix, noise, smooth, PaletteLut, PowLut, BAYER, H,
    INV_COVER, INV_S, N, PI, SCALE, TAU, W,
};

const LOG_W: f32 = 200.0;
const LOG_H: f32 = 100.0;
const CX: f32 = 128.0;
const BASE: usize = 102;
const BASE_F: f32 = 68.0;
const HZ: usize = 90;
const HZ_F: f32 = 60.0;
const S: f32 = 0.7;
const SUN_X: f32 = 36.0;
const SUN_Y: f32 = 40.0;
const MX: f32 = 45.0;
const MB: f32 = 67.0;
const KR: f32 = 1.55;

const CW: usize = 400;
const CH: usize = 75;
const HWD: usize = 400;

const SKY: u8 = 0;
const BGTREE: u8 = 1;
const MARBLE: u8 = 2;
const LAWN: u8 = 3;
const WALK: u8 = 4;
const POOL: u8 = 5;
const CYPRESS: u8 = 6;
const MOSQUE: u8 = 7;

const PALETTE: [u32; 37] = [
    0x2e2a55, 0x3d3870, 0x514a8a, 0x6a62a3, 0x8a83bd,
    0x5a3a5e, 0x7a4d72, 0x9a6284, 0xb97a92, 0xd495a2,
    0xb8705a, 0xd98d66, 0xefab78, 0xf8c98e, 0xffe2ae, 0xfff3d8, 0xfffcf2,
    0x8e7f9e, 0xad9cb4, 0xcbb6c4, 0xe3cdd2, 0xf3e0dc,
    0x2a4a3e, 0x36584a, 0x4a6c58, 0x66845f, 0x8a9a68,
    0x8a4a3e, 0xb0624a, 0x3a2f4a, 0x4e3d5a, 0xf6d6c0, 0xe9bfae,
    0x5e6a40, 0x7d8a52, 0xa3a064, 0xc2b274,
];

#[inline]
fn onion(h: f32) -> f32 {
    if h < 0.3 {
        0.8 + 0.2 * ((h / 0.3) * PI * 0.5).sin()
    } else {
        (((h - 0.3) / 0.7) * PI * 0.5).cos().max(0.0).powf(1.45)
    }
}

#[inline]
fn arch(w: f32, h: f32) -> f32 {
    if h <= 0.0 {
        return w;
    }
    let c = w * 0.5;
    let r = w + c;
    let q = r * r - h * h;
    if q > 0.0 {
        (q.sqrt() - c).max(0.0)
    } else {
        0.0
    }
}

fn taj(x: f32, y: f32) -> Option<(f32, f32)> {
    let ax = x.abs();
    let left = if x < 0.0 { 1.0f32 } else { -1.0f32 };
    if y >= 72.0
        && y < 80.5
        && ax <= 0.75 + if (y - 74.5).abs() < 0.9 { 0.6 } else { 0.0 } + if (y - 77.0).abs() < 0.7 { 0.4 } else { 0.0 }
    {
        return Some((0.75 + 0.2 * left, 0.0));
    }
    if y >= 47.5 && y < 72.0 {
        let h = (y - 47.5) / 24.5;
        let hw = 15.0 * onion(h);
        if ax <= hw {
            let nx = x / (hw + 0.01);
            let nz = (1.0 - nx * nx).max(0.0).sqrt();
            return Some((clamp01(0.3 + 0.5 * (-0.8 * nx + 0.4 * nz) + 0.2 * h), 0.0));
        }
    }
    let cx = ax - 17.5;
    if cx.abs() <= 4.4 && y >= 39.5 && y < 55.5 {
        let scx = if x < 0.0 { -cx } else { cx };
        let nx = scx / 4.4;
        if y < 41.0 {
            return Some((clamp01(0.5 - 0.4 * nx * left), 0.0));
        }
        if y < 46.5 {
            if cx.abs() > 3.6 {
                return None;
            }
            let open = cx.abs() < 2.6 && cx.abs() > 0.6 && y < 45.5;
            return Some((clamp01(0.5 - 0.45 * scx / 4.0 * left), if open { 0.75 } else { 0.0 }));
        }
        if y < 47.3 {
            return Some((clamp01(0.55 - 0.4 * nx * left), 0.0));
        }
        let h = (y - 47.3) / 6.5;
        if h < 1.0 && cx.abs() <= 4.0 * onion(h) {
            return Some((clamp01(0.55 - 0.6 * (scx / (4.0 * onion(h) + 0.01)) * left + 0.1 * h), 0.0));
        }
        if h >= 1.0 && cx.abs() < 0.6 {
            return Some((0.6, 0.0));
        }
    }
    if y >= 40.0 && y < 47.5 && ax <= 12.2 {
        let nx = x / 12.2;
        let band = if y > 45.8 { 0.15 } else { 0.0 };
        return Some((clamp01(0.45 - 0.55 * nx + band), 0.0));
    }
    if ((ax - 8.8).abs() < 0.75 && y >= 40.0 && y < 47.5) || ((ax - 28.2).abs() < 0.75 && y >= 38.0 && y < 44.5) {
        return Some((0.55 + 0.25 * left, 0.0));
    }
    if ax <= 28.5 && y >= 7.0 && y < 40.0 {
        if y >= 38.5 && ax > 9.0 && ((((ax + 0.5) / 1.5).floor() as i32) & 1) != 0 {
            return None;
        }
        if ax <= 9.0 {
            let hw = arch(6.0, y - 25.0);
            if ax <= hw && y < 34.0 {
                let door = ax <= 3.2 && ax <= arch(3.2, y - 15.5);
                return Some((
                    0.35 + 0.15 * left,
                    if door { 0.82 } else { 0.6 + 0.12 * (1.0 - smooth(25.0, 33.0, y)) },
                ));
            }
            if ax <= hw + 0.8 && y < 35.2 {
                return Some((0.42, 0.35));
            }
            if ax > 7.6 && ax <= 9.0 && y < 40.0 {
                return Some((0.5 + 0.12 * left, 0.08));
            }
            return Some((0.5 + 0.08 * left, 0.0));
        }
        if ax <= 21.0 {
            let nx = ax - 15.0;
            for &(y0, y1) in &[(9.0f32, 21.5f32), (24.5, 37.0)] {
                if y >= y0 && y < y1 && nx.abs() <= arch(3.6, y - (y1 - 4.5)) {
                    return Some((0.4 + 0.1 * left, 0.5));
                }
                if y >= y0 - 0.6 && y < y1 + 0.6 && nx.abs() <= arch(4.3, y - (y1 - 4.2)) && nx.abs() > 3.6 {
                    return Some((0.45, 0.22));
                }
            }
            return Some((0.5 + 0.1 * left, 0.0));
        }
        let lit = 0.5 + 0.48 * left;
        let nx = ax - 24.7;
        for &(y0, y1) in &[(9.0f32, 21.5f32), (24.5, 37.0)] {
            if y >= y0 && y < y1 && nx.abs() <= arch(2.2, y - (y1 - 3.0)) {
                return Some((lit * 0.7, 0.45));
            }
        }
        return Some((lit, 0.0));
    }
    let mx = ax - 44.0;
    if y >= 7.0 && y < 57.0 {
        let s = if x < 0.0 { -mx } else { mx };
        let hw = 2.9 - 0.6 * (y - 7.0) / 40.0;
        for &g in &[19.5f32, 32.0, 44.5] {
            if y >= g && y < g + 1.4 && mx.abs() <= hw + 1.1 {
                return Some((clamp01(0.5 - 0.42 * s / (hw + 1.1) * left), if y < g + 0.5 { 0.35 } else { 0.0 }));
            }
        }
        if y < 46.0 && mx.abs() <= hw {
            return Some((clamp01(0.5 - 0.48 * (s / hw) * left), 0.0));
        }
        if y >= 45.9 && y < 49.5 && mx.abs() <= 2.2 {
            return Some((
                clamp01(0.5 - 0.4 * s / 2.2 * left),
                if mx.abs() < 1.4 && mx.abs() > 0.3 { 0.7 } else { 0.0 },
            ));
        }
        if y >= 49.5 {
            let h = (y - 49.5) / 4.5;
            if h < 1.0 && mx.abs() <= 2.5 * onion(h) {
                return Some((clamp01(0.55 - 0.55 * s / (2.5 * onion(h) + 0.01) * left), 0.0));
            }
            if h >= 1.0 && y < 56.0 && mx.abs() < 0.5 {
                return Some((0.6, 0.0));
            }
        }
    }
    if ax <= 47.5 && y >= 0.0 && y < 7.0 {
        if y > 6.2 {
            return Some((0.62, 0.0));
        }
        let k = (ax % 5.2) - 2.6;
        if y > 1.5 && y < 5.2 && k.abs() < 1.1 {
            return Some((0.42, 0.3));
        }
        return Some((0.52, 0.0));
    }
    None
}

fn mosque(xc: f32, y: f32) -> i8 {
    let mb = MB;
    let dx = xc - MX;
    let ax = dx.abs();
    if y >= mb - 2.5 && y < mb && ax <= 22.0 {
        return 0;
    }
    let tx = (ax - 19.5).abs();
    if tx <= 1.3 && y >= mb - 13.0 && y < mb - 2.5 {
        return 0;
    }
    if y >= mb - 15.5 && y < mb - 13.0 {
        let h = (mb - 13.0 - y) / 2.5;
        if tx <= 1.8 * onion(h) {
            return 1;
        }
    }
    if tx < 0.35 && y >= mb - 16.5 && y < mb - 15.5 {
        return 1;
    }
    if ax <= 5.5 && y >= mb - 15.0 && y < mb - 2.5 {
        if y < mb - 14.3 && ((xc.floor() as i32) & 1) != 0 {
            return -1;
        }
        if ax <= arch(3.4, mb - 9.5 - y) && y >= mb - 13.5 {
            return 2;
        }
        return 0;
    }
    if ax <= 18.0 && y >= mb - 10.0 && y < mb - 2.5 {
        let bay = ((ax - 5.5) % 4.2) - 2.1;
        if ax > 6.0 && y >= mb - 8.5 && bay.abs() <= arch(1.4, mb - 6.2 - y) {
            return 2;
        }
        return 0;
    }
    if ax <= 18.0 && y >= mb - 10.8 && y < mb - 10.0 && (((xc * 0.75).floor() as i32) & 1) != 0 {
        return 0;
    }
    let sx = (ax - 11.5).abs();
    if sx <= 2.6 && y >= mb - 12.0 && y < mb - 10.0 {
        return 0;
    }
    if y >= mb - 17.0 && y < mb - 12.0 {
        let h = (mb - 12.0 - y) / 5.0;
        if sx <= 3.6 * onion(h) {
            return 1;
        }
    }
    if sx < 0.35 && y >= mb - 18.5 && y < mb - 17.0 {
        return 1;
    }
    if ax <= 4.0 && y >= mb - 16.5 && y < mb - 15.0 {
        return 0;
    }
    if y >= mb - 23.5 && y < mb - 16.5 {
        let h = (mb - 16.5 - y) / 7.0;
        if ax <= 5.2 * onion(h) {
            return 1;
        }
    }
    if ax < 0.4 && y >= mb - 25.5 && y < mb - 23.5 {
        return 1;
    }
    -1
}

#[inline]
fn sun_glow(x: f32, y: f32) -> f32 {
    let dx = x - SUN_X;
    let dy = (y - SUN_Y) * 1.25;
    let d = dx.hypot(dy);
    (-d / 4.0).exp() * 0.9 + (-d / 13.0).exp() * 0.42 + (-d / 40.0).exp() * 0.3
}

#[inline]
fn sky_at(x: f32, y: f32) -> [f32; 3] {
    let v = clamp01(y / HZ_F);
    let up = smooth(0.05, 0.8, v);
    let mut r = mix(0.055, 0.3, up);
    let mut g = mix(0.05, 0.19, up);
    let mut b = mix(0.17, 0.36, up);
    let low = smooth(0.62, 1.0, v);
    r = mix(r, 0.66, low);
    g = mix(g, 0.4, low);
    b = mix(b, 0.42, low);
    let far = smooth(50.0, 200.0, x) * 0.18;
    r *= 1.0 - far;
    g *= 1.0 - far * 0.8;
    b *= 1.0 - far * 0.3;
    let glow = sun_glow(x, y) + (-(y - 57.0).abs() / 5.0).exp() * 0.25 * (-(x - SUN_X).abs() / 50.0).exp();
    r += glow;
    g += glow * 0.78;
    b += glow * 0.48;
    let ang = (y - SUN_Y).atan2(x - SUN_X);
    let ray = fbm(ang * 9.0 + 3.0, 1.7, 2);
    let rd = (x - SUN_X).hypot(y - SUN_Y);
    let shaft = smooth(0.5, 0.75, ray) * (-rd / 45.0).exp() * smooth(4.0, 14.0, rd) * 0.12;
    r += shaft;
    g += shaft * 0.8;
    b += shaft * 0.55;
    [r, g, b]
}

const BANKS: [[f32; 6]; 5] = [
    [76.0, 28.0, 40.0, 7.0, 3.5, 1.4],
    [152.0, 36.0, 52.0, 9.0, 4.0, 1.0],
    [16.0, 13.0, 32.0, 4.0, 2.5, 0.8],
    [250.0, 24.0, 40.0, 8.0, 4.0, 1.0],
    [330.0, 33.0, 36.0, 7.0, 4.0, 0.95],
];

fn cdens(x: f32, y: f32) -> f32 {
    let q = fbm_wrap(x * 0.01, y * 0.04, 2, (CW as f32 * 0.01) as i32, 0);
    let n = fbm_wrap(x * 0.025 + q * 1.6, y * 0.075 + q * 0.6, 5, (CW as f32 * 0.025) as i32, 0);
    let mut m = 0.0f32;
    for &[bx, by, rx, up, down, a] in &BANKS {
        let mut dx = x - bx;
        dx -= (dx / CW as f32).round() * CW as f32;
        let ex = dx / rx;
        let ey = (y - by) / if y < by { up } else { down };
        let e = (-ex * ex * ex * ex - ey * ey).exp() * a;
        if e > m {
            m = e;
        }
    }
    0.62 * m + 1.4 * (n - 0.5) + 0.02
}

struct Cypress {
    x: f32,
    base: f32,
    h: f32,
    w: f32,
    s: f32,
}

pub struct TajDawn {
    lut: PaletteLut,
    pow_lut: PowLut,
    mat: Vec<u8>,
    r_buf: Vec<f32>,
    g_buf: Vec<f32>,
    b_buf: Vec<f32>,
    rr_buf: Vec<f32>,
    rg_buf: Vec<f32>,
    rb_buf: Vec<f32>,
    floor_a: Vec<f32>,
    haze_w: Vec<f32>,
    glow_a: Vec<f32>,
    cloud: Vec<f32>,
    cloud_lit: Vec<f32>,
    haze1: Vec<f32>,
    haze2: Vec<f32>,
    haze_row: Vec<f32>,
    birds: [(f32, f32, f32); 3],
    dith: Vec<f32>,
    jit: Vec<f32>,
    tone: Vec<f32>,
    static_cells: Vec<u8>,
    stars: Vec<(usize, f32, f32, f32)>,
    sun_disc: Vec<f32>,
}

impl TajDawn {
    pub fn new() -> Self {
        let mut cloud = vec![0.0f32; CW * CH];
        let mut cloud_lit = vec![0.0f32; CW * CH];
        for r in 0..CH {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..CW {
                let d = cdens(x as f32, y);
                cloud[r * CW + x] = smooth(0.46, 0.66, d);
                let toward = cdens(x as f32 - 2.0, y + 2.5);
                cloud_lit[r * CW + x] = clamp01(
                    0.56 + (d - toward) * 0.75 - (d - 0.6) * 0.2
                        + 0.7 * (fbm_wrap(x as f32 * 0.09, y * 0.2, 2, (CW as f32 * 0.09) as i32, 0) - 0.5),
                );
            }
        }

        let mut crowns = Vec::new();
        let mut x_c = -12.0f32;
        let mut i_c = 0i32;
        while x_c < LOG_W + 12.0 {
            let rad = 3.0 + hash(i_c, 61) * 4.5;
            crowns.push((x_c, 60.5 - hash(i_c, 62) * 2.5 - 2.5 * fbm(x_c * 0.03, 2.0, 2) + rad * 0.35, rad));
            x_c += 4.0 + hash(i_c, 60) * 5.0;
            i_c += 1;
        }
        let mut tops = vec![0.0f32; W];
        for x in 0..W {
            let xc = (x as f32 + 0.5) * INV_S;
            let mut t0 = 64.0f32;
            for &(cx, cy, rad) in &crowns {
                let dx = xc - cx;
                if dx.abs() < rad {
                    t0 = t0.min(cy - (rad * rad - dx * dx).sqrt() * 0.75);
                }
            }
            tops[x] = t0 - 0.6 * fbm(xc * 0.5, 7.0, 2);
        }
        let tree_top = |x: f32| tops[((x * SCALE).floor() as i32).clamp(0, W as i32 - 1) as usize];
        let pool_half = |y: f32| 0.5 * (y - HZ_F) + 1.0;
        let walk_half = |y: f32| 0.7 * (y - HZ_F) + 1.5;

        let mut trees = Vec::new();
        for &s in &[8.5f32, 10.4, 13.0, 16.8, 22.5, 31.0] {
            for &side in &[-1.0f32, 1.0] {
                for &(off, tall) in &[(4.3f32, 0.8f32), (2.45, 1.0)] {
                    if off > 3.0 && (s > 20.0 || side > 0.0) {
                        continue;
                    }
                    if side < 0.0 && s > 30.0 {
                        continue;
                    }
                    let cxp = CX + side * off * s;
                    trees.push(Cypress {
                        x: cxp + (hash((s * 10.0) as i32, (side + off) as i32) - 0.5) * 0.6,
                        base: HZ_F + s,
                        h: 1.6 * tall * s * (0.94 + 0.12 * hash((s * 7.0) as i32, (side + 3.0 + off) as i32)),
                        w: 0.26 * s,
                        s,
                    });
                }
            }
        }
        let shadow_at = |xc: f32, y: f32| -> f32 {
            let mut lit = 1.0f32;
            for tr in &trees {
                let dx = xc - tr.x;
                let dy = y - tr.base;
                if dy < -0.5 {
                    continue;
                }
                let along = (dx * 0.6 + dy * 0.8) / tr.s;
                let across = (dx * 0.8 - dy * 0.6) / tr.s;
                if along > 0.0 && along < 3.0 && across.abs() < 0.17 * (1.0 - along / 3.4) + 0.03 {
                    lit *= 0.08 + 0.92 * smooth(1.6, 3.0, along);
                }
            }
            lit
        };

        let mut mq = vec![-1i8; N];
        let mr0 = ((MB - 27.0) * SCALE).floor() as usize;
        let mr1 = (MB * SCALE).ceil() as usize;
        let mx0 = ((MX - 24.0) * SCALE).floor() as usize;
        let mx1 = ((MX + 24.0) * SCALE).ceil() as usize;
        for r in mr0..mr1 {
            let y = (r as f32 + 0.5) * INV_S;
            for x in mx0..=mx1 {
                mq[r * W + x] = mosque((x as f32 + 0.5) * INV_S, y);
            }
        }

        let mut mat = vec![0u8; N];
        let mut r_buf = vec![0.0f32; N];
        let mut g_buf = vec![0.0f32; N];
        let mut b_buf = vec![0.0f32; N];
        let mut floor_a = vec![0.12f32; N];
        let mut haze_w = vec![0.0f32; N];
        let mut glow_a = vec![0.0f32; N];

        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..W {
                let k = r * W + x;
                let xc = (x as f32 + 0.5) * INV_S;
                let mut m = SKY;
                let mut cr = 0.0f32;
                let mut cg = 0.0f32;
                let mut cb = 0.0f32;
                let mut fl = 0.18f32;
                let mut hz = 0.0f32;
                let tt = tree_top(xc);
                if y < BASE_F && y >= tt {
                    m = BGTREE;
                } else if y >= BASE_F {
                    let dx = (xc - CX).abs();
                    m = if dx < pool_half(y) {
                        POOL
                    } else if dx < walk_half(y) {
                        WALK
                    } else {
                        LAWN
                    };
                }
                if m == SKY {
                    let sky = sky_at(xc, y);
                    let veil = 0.88 + 0.24 * fbm(xc * 0.05, y * 0.09, 3);
                    cr = sky[0] * veil;
                    cg = sky[1] * veil;
                    cb = sky[2] * veil;
                    glow_a[k] = sun_glow(xc, y);
                    hz = 0.5 + 0.5 * smooth(20.0, 58.0, y);
                    fl = 0.05 + 0.13 * smooth(18.0, 42.0, y);
                } else if m == BGTREE {
                    let tex = fbm(xc * 0.25, y * 0.3, 3);
                    let depth = smooth(tt, BASE_F, y);
                    let sky = sky_at(xc, tt);
                    let a = 0.46 - 0.12 * depth + 0.12 * tex;
                    cr = mix(0.1, sky[0], a);
                    cg = mix(0.09, sky[1], a);
                    cb = mix(0.15, sky[2], a);
                    let rim = smooth(tt + 1.8, tt, y) * (-(xc - SUN_X).abs() / 18.0).exp();
                    cr += 0.4 * rim;
                    cg += 0.27 * rim;
                    cb += 0.14 * rim;
                    let patch = 0.45 + 0.75 * smooth(0.3, 0.7, fbm(xc * 0.035 + 11.0, y * 0.18, 3));
                    let mist = smooth(tt + 1.0, BASE_F + 1.0, y) * 0.75 * patch.min(1.0);
                    let mw = (-(xc - SUN_X).abs() / 90.0).exp();
                    cr = mix(cr, 0.62 + 0.25 * mw, mist);
                    cg = mix(cg, 0.46 + 0.16 * mw, mist);
                    cb = mix(cb, 0.55 + 0.02 * mw, mist);
                    fl = 0.1;
                    hz = 0.8;
                } else if m == LAWN {
                    let v = (y - BASE_F) / (LOG_H - BASE_F);
                    let u = (xc - CX) / (y - HZ_F);
                    let tex = fbm(u * 3.0, 40.0 / (y - HZ_F), 3);
                    let stripe = if ((u * 1.4).floor() as i32 & 1) != 0 { 1.0 } else { 0.55 };
                    let mut lit = (0.6 + 0.4 * (-(xc - SUN_X).abs() / 60.0).exp()) * stripe * (0.85 + 0.3 * tex);
                    lit *= shadow_at(xc, y);
                    let vig = 1.0 - 0.45 * smooth(0.5, 1.0, v) * (0.6 + 0.4 * smooth(40.0, 0.0, xc.min(LOG_W - xc)));
                    let fall = 1.0 - 0.35 * v;
                    let warm = (-(xc - SUN_X).abs() / 80.0).exp();
                    let amb = 0.75 + 0.5 * stripe - 0.25 * v;
                    cr = (0.12 * amb + 0.56 * lit * fall) * vig;
                    cg = (0.09 * amb + (0.36 + 0.14 * warm) * lit * fall) * vig;
                    cb = (0.24 * amb + (0.26 - 0.1 * warm) * lit * fall) * vig;
                    let far = smooth(BASE_F + 10.0, BASE_F, y) * 0.7;
                    let mw = (-(xc - SUN_X).abs() / 90.0).exp();
                    cr = mix(cr, 0.62 + 0.25 * mw, far);
                    cg = mix(cg, 0.46 + 0.16 * mw, far);
                    cb = mix(cb, 0.55 + 0.02 * mw, far);
                    fl = 0.1;
                    hz = 0.7 * (1.0 - v);
                } else if m == WALK {
                    let v = (y - BASE_F) / (LOG_H - BASE_F);
                    let lit = if xc < CX { 1.0 } else { 0.86 };
                    let joint = (if (90.0 / (y - HZ_F)) % 1.0 < 0.14 { 0.72 } else { 1.0 }) * (0.5 + 0.5 * shadow_at(xc, y));
                    cr = (0.78 - 0.22 * v) * lit * joint;
                    cg = (0.57 - 0.16 * v) * lit * joint;
                    cb = (0.53 - 0.12 * v) * lit * joint;
                    fl = 0.15;
                    hz = 0.3;
                } else {
                    fl = 0.15;
                }

                let q = mq[k];
                if q >= 0 {
                    m = MOSQUE;
                    let sg = sun_glow(xc, y);
                    let a = if q == 1 {
                        [0.2, 0.11, 0.19]
                    } else if q == 2 {
                        [0.07, 0.04, 0.07]
                    } else {
                        [0.31, 0.13, 0.15]
                    };
                    let air = 0.06 + 0.3 * smooth(MB - 8.0, MB, y);
                    cr = mix(a[0], 0.62, air);
                    cg = mix(a[1], 0.44, air);
                    cb = mix(a[2], 0.5, air);
                    let lft = if x > 0 { mq[k - 1] } else { -1 };
                    let up = if r > 0 { mq[k - W] } else { -1 };
                    let toward = if xc < SUN_X {
                        if x < W - 1 { mq[k + 1] } else { -1 }
                    } else {
                        lft
                    };
                    let rim = ((if up < 0 { 0.75f32 } else { 0.0 })
                        + (if toward < 0 { 0.9 } else { 0.0 })
                        + (if lft < 0 && up < 0 { 0.2 } else { 0.0 }))
                    .min(1.0)
                        * (0.25 + sg * 1.6).min(1.0);
                    cr = mix(cr, 1.0, rim * 0.8);
                    cg = mix(cg, 0.7, rim * 0.8);
                    cb = mix(cb, 0.48, rim * 0.8);
                    fl = 0.04;
                    hz = 0.15;
                }

                if y < BASE_F + 0.01 {
                    if let Some((lit, rec)) = taj((xc - CX) / S, (BASE_F - y) / S) {
                        m = MARBLE;
                        let sh = [0.42f32, 0.36, 0.56];
                        let fr = [0.9f32, 0.76, 0.75];
                        let gd = [1.0f32, 0.88, 0.72];
                        let (a, b2, kk) = if lit < 0.5 {
                            (sh, fr, (lit * 2.0).powf(1.4))
                        } else {
                            (fr, gd, (lit - 0.5) * 2.0)
                        };
                        cr = mix(a[0], b2[0], kk);
                        cg = mix(a[1], b2[1], kk);
                        cb = mix(a[2], b2[2], kk);
                        if rec > 0.0 {
                            let d = 1.0 - rec * 0.78;
                            cr *= d * 0.95;
                            cg *= d * 0.92;
                            cb *= d;
                        }
                        let g = 0.94 + 0.08 * hash(x as i32 * 3 + 1, r as i32 * 5 + 2);
                        cr *= g;
                        cg *= g;
                        cb *= g;
                        let low = smooth(40.0, BASE_F, y) * 0.2;
                        let sky = sky_at(xc, y);
                        cr = mix(cr, sky[0], low);
                        cg = mix(cg, sky[1], low);
                        cb = mix(cb, sky[2], low);
                        fl = 0.12;
                        hz = 0.55;
                    }
                }
                mat[k] = m;
                r_buf[k] = cr;
                g_buf[k] = cg;
                b_buf[k] = cb;
                floor_a[k] = fl;
                haze_w[k] = hz;
            }
        }

        for tr in &trees {
            let top = tr.base - tr.h;
            let sun_side = if tr.x < CX { 0.9 } else { 0.6 };
            let r0 = ((top * SCALE).floor() as i32).max(0) as usize;
            let r1 = (((tr.base + 0.6) * SCALE).ceil() as usize).min(H);
            let x0 = (((tr.x - tr.w - 2.0) * SCALE).floor() as i32).max(0) as usize;
            let x1 = (((tr.x + tr.w + 2.0) * SCALE).ceil() as usize).min(W);
            for r in r0..r1 {
                let y = (r as f32 + 0.5) * INV_S;
                let u = (tr.base - y) / tr.h;
                if u > 1.0 {
                    continue;
                }
                let p = if u < 0.06 {
                    0.18
                } else if u < 0.3 {
                    0.8 + 0.2 * (u / 0.3)
                } else {
                    ((1.0 - u) / 0.7).powf(0.8)
                };
                for x in x0..x1 {
                    let xc = (x as f32 + 0.5) * INV_S;
                    let n = noise(xc * 0.9, y * 0.55 + tr.s);
                    let hw = tr.w * p * (0.88 + 0.26 * n) + 0.35;
                    let dx = (xc - tr.x) / hw;
                    if dx.abs() > 1.0 {
                        continue;
                    }
                    let k = r * W + x;
                    let leaf = fbm(xc * 0.6, y * 0.35 + tr.s * 3.0, 2);
                    let rim = smooth(-0.2, -0.9, dx) * (0.4 + 0.6 * leaf) * (0.5 + 0.5 * (-(tr.x - SUN_X).abs() / 80.0).exp());
                    let clump = smooth(0.45, 0.7, fbm(xc * 0.45, y * 0.3 + tr.s * 3.0, 3));
                    let base = 0.5 + 0.5 * leaf + 0.5 * clump;
                    let dist = smooth(30.0, 8.0, tr.s);
                    let mut cr = 0.045 * base + sun_side * rim;
                    let mut cg = 0.1 * base + sun_side * 0.63 * rim;
                    let mut cb = 0.08 * base + sun_side * 0.27 * rim;
                    cr = mix(cr, 0.7, dist * 0.45);
                    cg = mix(cg, 0.5, dist * 0.45);
                    cb = mix(cb, 0.56, dist * 0.45);
                    mat[k] = CYPRESS;
                    r_buf[k] = cr;
                    g_buf[k] = cg;
                    b_buf[k] = cb;
                    floor_a[k] = 0.05;
                    haze_w[k] = (0.3 + 0.4 * dist) * smooth(tr.base - tr.h * 0.7, tr.base, y);
                }
            }
        }

        let rr_buf = r_buf.clone();
        let rg_buf = g_buf.clone();
        let rb_buf = b_buf.clone();

        let mut haze1 = vec![0.0f32; HWD * H];
        let mut haze2 = vec![0.0f32; HWD * H];
        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..HWD {
                haze1[r * HWD + x] = smooth(0.4, 0.75, fbm_wrap(x as f32 * 0.018, y * 0.09, 4, (HWD as f32 * 0.018) as i32, 0));
                haze2[r * HWD + x] = smooth(0.42, 0.8, fbm_wrap(x as f32 * 0.04 + 7.0, y * 0.16 + 3.0, 3, (HWD as f32 * 0.04) as i32, 0));
            }
        }
        let mut haze_row = vec![0.0f32; H];
        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            haze_row[r] = 0.03 + 0.42 * (-(y - 63.0).abs() / 6.0).exp();
        }
        let birds = [
            (58.0 + hash(0, 40) * 4.0, 30.0 + hash(0, 41) * 2.0, hash(0, 42) * 6.28),
            (66.0 + hash(1, 40) * 4.0, 27.5 + hash(1, 41) * 2.0, hash(1, 42) * 6.28),
            (74.0 + hash(2, 40) * 4.0, 25.0 + hash(2, 41) * 2.0, hash(2, 42) * 6.28),
        ];
        let mut dith = vec![0.0f32; N];
        let mut jit = vec![0.0f32; N];
        for k in 0..N {
            dith[k] = BAYER[((k / W) & 3) * 4 + (k % W & 3)] * 0.85;
            jit[k] = hash(k as i32, 77) - 0.5;
        }
        let mut tone = vec![0.0f32; 1025];
        for i in 0..=1024 {
            let v = i as f32 / 256.0;
            tone[i] = if v < 0.75 { v } else { 0.75 + 0.25 * (1.0 - (-(v - 0.75) * 4.0).exp()) };
        }

        let lut = PaletteLut::new(&PALETTE);
        let pow_lut = PowLut::new(1.1, 1.02);
        let mut static_cells = vec![0u8; N * 4];
        let mut stars = Vec::new();
        let mut sun_disc = vec![0.0f32; N];
        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..W {
                let px = (x as f32 + 0.5) * INV_S;
                let k = r * W + x;
                let m = mat[k];
                if m == SKY {
                    let dx = px - SUN_X;
                    let dy = y - SUN_Y;
                    let dd = dx * dx + dy * dy;
                    if dd < 22.0 {
                        sun_disc[k] = smooth(22.0, 9.0, dd);
                    }
                    if y < 24.0 && px > 96.0 && hash(x as i32, r as i32 * 3 + 11) > 0.988 {
                        let freq = 1.2 + hash(x as i32, r as i32) * 2.0;
                        let phase = hash(r as i32, x as i32) * 6.28;
                        let falloff = 0.62 * smooth(24.0, 8.0, y) * smooth(96.0, 140.0, px);
                        stars.push((k, freq, phase, falloff));
                    }
                } else if m != POOL && haze_w[k] == 0.0 {
                    let cr = tone[((r_buf[k] * 256.0) as i32).clamp(0, 1024) as usize];
                    let cg = tone[((g_buf[k] * 256.0) as i32).clamp(0, 1024) as usize];
                    let cb = tone[((b_buf[k] * 256.0) as i32).clamp(0, 1024) as usize];
                    let fl = floor_a[k];
                    let peak = cr.max(cg).max(cb).max(1e-4);
                    let level = clamp01(fl + (1.0 - fl) * pow_lut.get(peak));
                    let step = (level * 3.0 + dith[k] + jit[k] * if level < 0.3 { 0.12 } else { 0.3 })
                        .round()
                        .clamp(0.0, 3.0) as usize;
                    let off = k * 4;
                    if step == 0 {
                        static_cells[off] = 255;
                    } else {
                        let want = ((level + 0.06) * INV_COVER[step]).min(1.0);
                        let s = (0.3 + 0.7 * want) / peak;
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
            mat,
            r_buf,
            g_buf,
            b_buf,
            rr_buf,
            rg_buf,
            rb_buf,
            floor_a,
            haze_w,
            glow_a,
            cloud,
            cloud_lit,
            haze1,
            haze2,
            haze_row,
            birds,
            dith,
            jit,
            tone,
            static_cells,
            stars,
            sun_disc,
        }
    }

    pub fn render(&mut self, t: f32, cells: &mut [u8]) {
        let d1 = t * 1.1;
        let d2 = t * 2.3;
        let cd = t * 0.5;
        let breathe = 0.035 * fast_sin((t / 6.0) * TAU);

        let mut bx = [0.0f32; 3];
        let mut by = [0.0f32; 3];
        let mut bu = [false; 3];
        for (i, &(x0, y0, ph)) in self.birds.iter().enumerate() {
            bx[i] = (x0 + t * 3.2).rem_euclid(260.0) - 30.0;
            by[i] = y0 + fast_sin(t * 0.4 + ph) * 1.3;
            bu[i] = fast_sin(t * 7.0 + ph) > 0.0;
        }

        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            let hr = self.haze_row[r];
            let pool_depth = (y - BASE_F) / (LOG_H - BASE_F);
            let pool_fade = 0.8 + 0.2 * smooth(LOG_H + 2.0, LOG_H - 6.0, y);
            let pool_y_wob = y * 1.9 - t * 2.4;
            let pool_wob_amp = 0.2 + 0.7 * pool_depth;
            let pool_base_sr = BASE_F - 0.5 - (y - BASE_F) * KR;
            let pool_shimmer_y = y > BASE_F && y <= BASE_F + 4.0;
            let pool_shimmer_amp = 0.5 - 0.08 * (y - BASE_F);
            let is_base_row = r == BASE;
            let r_lt_ch = r < CH;
            let row_cw = r * CW;
            let row_hwd = r * HWD;

            for x in 0..W {
                let k = r * W + x;
                let m = self.mat[k];
                let hw = self.haze_w[k];
                if m != SKY && m != POOL && hw == 0.0 {
                    let off = k * 4;
                    cells[off..off + 4].copy_from_slice(&self.static_cells[off..off + 4]);
                    continue;
                }

                let px = (x as f32 + 0.5) * INV_S;
                let mut cr;
                let mut cg;
                let mut cb;
                let mut fl = self.floor_a[k];
                let mut fade = 1.0f32;

                if m == POOL {
                    let wob = fast_sin(pool_y_wob + fast_sin(px * 0.11 + t * 0.7) * 1.5) * pool_wob_amp;
                    let sx = (((px + wob) * SCALE).round() as i32).clamp(0, W as i32 - 1) as usize;
                    let sr = (((pool_base_sr - if fast_sin(px * 0.3 + t * 1.3 + y) > 0.6 { 1.0 } else { 0.0 }) * SCALE)
                        .round() as i32)
                        .clamp(0, BASE as i32 - 1) as usize;
                    let j = sr * W + sx;
                    let src = if self.mat[j] == MARBLE { 1.0 } else { 0.85 };
                    let dim = src - 0.1 * pool_depth;
                    cr = self.rr_buf[j] * dim * 0.9;
                    cg = self.rg_buf[j] * dim * 0.94;
                    cb = self.rb_buf[j] * dim + 0.05;
                    let w = noise(px * 0.12 + t * 0.15, y * 0.9 - t * 0.9);
                    let glint = smooth(0.75, 0.95, w) * 0.14;
                    cr += glint;
                    cg += glint * 0.85;
                    cb += glint * 0.75;
                    if pool_shimmer_y {
                        let gl = smooth(0.62, 0.85, noise(px * 0.55 - t * 0.9, y * 2.7 + t * 0.2)) * pool_shimmer_amp;
                        cr += gl;
                        cg += gl * 0.85;
                        cb += gl * 0.6;
                    }
                    if is_base_row {
                        cr += 0.2;
                        cg += 0.16;
                        cb += 0.12;
                    }
                    fade = pool_fade;
                } else {
                    cr = self.r_buf[k];
                    cg = self.g_buf[k];
                    cb = self.b_buf[k];
                    if m == SKY {
                        let ga = self.glow_a[k] * breathe;
                        cr += ga;
                        cg += ga * 0.78;
                        cb += ga * 0.48;
                        if r_lt_ch {
                            let sx = px + cd;
                            let ix_f = sx.floor();
                            let fx = sx - ix_f;
                            let ix = (ix_f as i32).rem_euclid(CW as i32) as usize;
                            let i0 = row_cw + ix;
                            let i1 = row_cw + if ix + 1 < CW { ix + 1 } else { 0 };
                            let c = self.cloud[i0] + (self.cloud[i1] - self.cloud[i0]) * fx;
                            if c > 0.01 {
                                let l = self.cloud_lit[i0] + (self.cloud_lit[i1] - self.cloud_lit[i0]) * fx;
                                let near = (self.glow_a[k] * 1.7).min(1.0);
                                let b2 = clamp01(0.2 + 0.6 * l + near * 0.55 * l);
                                let (kr, kg, kb) = if b2 < 0.5 {
                                    let q = b2 * 2.0;
                                    (mix(0.16, 0.6, q), mix(0.12, 0.34, q), mix(0.3, 0.5, q))
                                } else {
                                    let q = (b2 - 0.5) * 2.0;
                                    (mix(0.6, 1.05, q), mix(0.34, 0.8, q), mix(0.5, 0.55, q))
                                };
                                let a = c.min(1.0) * 0.9;
                                cr = mix(cr, kr, a);
                                cg = mix(cg, kg, a);
                                cb = mix(cb, kb, a);
                            }
                        }
                        let sd = self.sun_disc[k];
                        if sd > 0.0 {
                            cr = mix(cr, 1.05, sd);
                            cg = mix(cg, 0.98, sd);
                            cb = mix(cb, 0.86, sd);
                        }
                    }
                }

                if hw > 0.0 || m == POOL {
                    let a = (if m == POOL { 0.12 } else { hw }) * hr;
                    let sx1 = (px + d1).rem_euclid(HWD as f32) as usize;
                    let sx2 = (px + d2).rem_euclid(HWD as f32) as usize;
                    let i1 = row_hwd + sx1;
                    let i2 = row_hwd + sx2;
                    let hz = a * (0.35 + 0.75 * self.haze1[i1] + 0.45 * self.haze2[i2]);
                    cr = mix(cr, 0.9, hz);
                    cg = mix(cg, 0.64, hz);
                    cb = mix(cb, 0.62, hz);
                }

                let cr_t = unsafe { *self.tone.get_unchecked(((cr * 256.0) as i32).clamp(0, 1024) as usize) };
                let cg_t = unsafe { *self.tone.get_unchecked(((cg * 256.0) as i32).clamp(0, 1024) as usize) };
                let cb_t = unsafe { *self.tone.get_unchecked(((cb * 256.0) as i32).clamp(0, 1024) as usize) };
                let peak = cr_t.max(cg_t).max(cb_t).max(1e-4);
                let level = clamp01(fl + (1.0 - fl) * self.pow_lut.get(peak)) * fade;
                let step = (level * 3.0 + self.dith[k] + self.jit[k] * if level < 0.3 { 0.12 } else { 0.3 })
                    .round()
                    .clamp(0.0, 3.0) as usize;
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
                    let mut s = (0.3 + 0.7 * want) / peak;
                    if m == SKY && s > 1.6 {
                        s = 1.6;
                    }
                    let rgb = self.lut.nearest_rgb(cr_t * s, cg_t * s, cb_t * s);
                    unsafe {
                        *cells.get_unchecked_mut(off) = (step - 1) as u8;
                        *cells.get_unchecked_mut(off + 1) = rgb[0];
                        *cells.get_unchecked_mut(off + 2) = rgb[1];
                        *cells.get_unchecked_mut(off + 3) = rgb[2];
                    }
                }
            }
        }

        for &(k, freq, phase, falloff) in &self.stars {
            let r = k / W;
            let x = k - r * W;
            let px = (x as f32 + 0.5) * INV_S;
            if r < CH {
                let sx = px + cd;
                let ix_f = sx.floor();
                let fx = sx - ix_f;
                let ix = (ix_f as i32).rem_euclid(CW as i32) as usize;
                let i0 = r * CW + ix;
                let i1 = r * CW + if ix + 1 < CW { ix + 1 } else { 0 };
                let c = self.cloud[i0] + (self.cloud[i1] - self.cloud[i0]) * fx;
                if c > 0.01 {
                    continue;
                }
            }
            let tw = 0.7 + 0.3 * fast_sin(t * freq + phase);
            let s = tw * falloff;
            let ga = self.glow_a[k] * breathe;
            let cr = (self.r_buf[k] + ga).max(s * 0.85);
            let cg = (self.g_buf[k] + ga * 0.78).max(s * 0.85);
            let cb = (self.b_buf[k] + ga * 0.48).max(s);
            let cr_t = self.tone[((cr * 256.0) as i32).clamp(0, 1024) as usize];
            let cg_t = self.tone[((cg * 256.0) as i32).clamp(0, 1024) as usize];
            let cb_t = self.tone[((cb * 256.0) as i32).clamp(0, 1024) as usize];
            let fl = self.floor_a[k];
            let peak = cr_t.max(cg_t).max(cb_t).max(1e-4);
            let level = clamp01(fl + (1.0 - fl) * self.pow_lut.get(peak));
            let step = (level * 3.0 + self.dith[k] + self.jit[k] * if level < 0.3 { 0.12 } else { 0.3 })
                .round()
                .clamp(0.0, 3.0) as usize;
            let off = k * 4;
            if step == 0 {
                cells[off] = 255;
                cells[off + 1] = 0;
                cells[off + 2] = 0;
                cells[off + 3] = 0;
            } else {
                let want = ((level + 0.06) * INV_COVER[step]).min(1.0);
                let mut sc = (0.3 + 0.7 * want) / peak;
                if sc > 1.6 {
                    sc = 1.6;
                }
                let rgb = self.lut.nearest_rgb(cr_t * sc, cg_t * sc, cb_t * sc);
                cells[off] = (step - 1) as u8;
                cells[off + 1] = rgb[0];
                cells[off + 2] = rgb[1];
                cells[off + 3] = rgb[2];
            }
        }

        for i in 0..3 {
            let cx = (bx[i] * SCALE).round() as i32;
            let cy = (by[i] * SCALE).round() as i32;
            let offsets: [(i32, i32); 5] = if bu[i] {
                [(0, 0), (-1, -1), (1, -1), (-2, -1), (2, -1)]
            } else {
                [(0, 0), (-1, 0), (1, 0), (-2, 1), (2, 1)]
            };
            for &(ox, oy) in &offsets {
                let x = cx + ox;
                let r = cy + oy;
                if x < 0 || x >= W as i32 || r < 0 || r >= H as i32 {
                    continue;
                }
                let k = r as usize * W + x as usize;
                if self.mat[k] != SKY {
                    continue;
                }
                let cr = 0.16f32;
                let cg = 0.1f32;
                let cb = 0.17f32;
                let peak = 0.17f32;
                let level = clamp01(self.pow_lut.get(peak));
                let step = (level * 3.0 + self.dith[k] + self.jit[k] * 0.12).round().clamp(0.0, 3.0) as usize;
                let off = k * 4;
                if step == 0 {
                    cells[off] = 255;
                    cells[off + 1] = 0;
                    cells[off + 2] = 0;
                    cells[off + 3] = 0;
                } else {
                    let want = ((level + 0.06) * INV_COVER[step]).min(1.0);
                    let sc = ((0.3 + 0.7 * want) / peak).min(1.6);
                    let rgb = self.lut.nearest_rgb(cr * sc, cg * sc, cb * sc);
                    cells[off] = (step - 1) as u8;
                    cells[off + 1] = rgb[0];
                    cells[off + 2] = rgb[1];
                    cells[off + 3] = rgb[2];
                }
            }
        }
    }
}
