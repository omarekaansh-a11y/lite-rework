use super::common::{
    clamp01, fast_exp_neg, fast_pow072, fast_sin, fbm_p, hash, mix, noise2, smooth, PaletteLut,
    BAYER, COVER, H, INV_S, N, SCALE, W,
};

const PALETTE: [[u8; 3]; 30] = [
    [0x0a, 0x12, 0x30], [0x0f, 0x1a, 0x40], [0x15, 0x23, 0x52], [0x1c, 0x2e, 0x66],
    [0x25, 0x3a, 0x7a], [0x30, 0x49, 0x8e], [0x3e, 0x5a, 0xa2],
    [0x0c, 0x0f, 0x1e], [0x16, 0x1a, 0x30], [0x23, 0x28, 0x42],
    [0x4a, 0x5a, 0x86], [0x64, 0x74, 0xa0], [0x82, 0x91, 0xb8], [0xa3, 0xaf, 0xcf],
    [0xc6, 0xce, 0xe3], [0xe6, 0xeb, 0xf5],
    [0xff, 0xf6, 0xdc], [0xff, 0xe6, 0xa8], [0xff, 0xd2, 0x77], [0xff, 0xb8, 0x4a],
    [0xf2, 0x9a, 0x34], [0xd8, 0x78, 0x2a], [0xa8, 0x5a, 0x26], [0x7a, 0x42, 0x24],
    [0xe8, 0xc4, 0x8c], [0xc8, 0x9a, 0x62], [0x9a, 0x70, 0x48], [0x6a, 0x4c, 0x38],
    [0x3e, 0x2c, 0x2a],
    [0xdf, 0xe6, 0xff],
];
const MATCH_PALETTE: [[u8; 3]; 29] = [
    [0x0a, 0x12, 0x30], [0x0f, 0x1a, 0x40], [0x15, 0x23, 0x52], [0x1c, 0x2e, 0x66],
    [0x25, 0x3a, 0x7a], [0x30, 0x49, 0x8e], [0x3e, 0x5a, 0xa2],
    [0x0c, 0x0f, 0x1e], [0x16, 0x1a, 0x30], [0x23, 0x28, 0x42],
    [0x4a, 0x5a, 0x86], [0x64, 0x74, 0xa0], [0x82, 0x91, 0xb8], [0xa3, 0xaf, 0xcf],
    [0xc6, 0xce, 0xe3], [0xe6, 0xeb, 0xf5],
    [0xff, 0xf6, 0xdc], [0xff, 0xe6, 0xa8], [0xff, 0xd2, 0x77], [0xff, 0xb8, 0x4a],
    [0xf2, 0x9a, 0x34], [0xd8, 0x78, 0x2a], [0xa8, 0x5a, 0x26], [0x7a, 0x42, 0x24],
    [0xe8, 0xc4, 0x8c], [0xc8, 0x9a, 0x62], [0x9a, 0x70, 0x48], [0x6a, 0x4c, 0x38],
    [0x3e, 0x2c, 0x2a],
];
const STAR_IDX: usize = 29;

const HZ: f32 = 64.0;
const FAR: f32 = 58.0;
const SHORE: f32 = 142.0;
const MOON_X: f32 = 170.0;
const MOON_Y: f32 = 13.0;
const GX: f32 = 75.0;

const LIFT: [f32; 4] = [0.0, 2.5, 1.7, 1.35];
const FLAME: [f32; 3] = [1.0, 0.62, 0.22];
const BULB: [f32; 3] = [1.0, 0.8, 0.45];

const SKY: u8 = 0;
const WATER: u8 = 1;
const TOWN: u8 = 2;
const BLD: u8 = 3;
const GATE: u8 = 4;
const ARCH: u8 = 5;
const STEP: u8 = 6;
const PALACE: u8 = 7;
const HILL: u8 = 8;
const MOONM: u8 = 9;

#[inline(always)]
fn wl_f(x: f32) -> f32 {
    if x < SHORE { HZ } else { FAR }
}

#[inline(always)]
fn ridge_f(x: f32) -> f32 {
    23.0 + 30.0 * ((x - 50.0) / 92.0).powi(2) + 3.0 * (fbm_p(x * 0.08, 1.3, 3, 0.0) - 0.5)
}

#[inline(always)]
fn hills_f(x: f32) -> f32 {
    50.0 - 7.0 * fbm_p(x * 0.022, 4.1, 3, 0.0) - 3.0 * smooth(120.0, 175.0, x)
}

#[inline(always)]
fn sky_at(x: f32, y: f32) -> [f32; 3] {
    let v = clamp01(y / FAR);
    let dmx = x - MOON_X;
    let dmy = y - MOON_Y;
    let halo = (-(dmx * dmx + dmy * dmy).sqrt() / 14.0).exp() * 0.16;
    let city = (-(FAR - y).max(0.0) / 7.0).exp() * (0.05 + 0.05 * smooth(130.0, 175.0, x));
    [
        0.03 + 0.08 * v * v + 0.7 * halo + city * 0.9,
        0.045 + 0.12 * v * v + 0.8 * halo + city * 0.6,
        0.15 + 0.24 * v.powf(1.5) + halo + city * 0.35,
    ]
}

struct Bulb {
    bx: f32,
    by: f32,
    ph: f32,
}

struct Diya {
    x0: f32,
    y0: f32,
    ph: f32,
    sz: f32,
    dir: f32,
}

struct StarCell {
    k: usize,
    r: usize,
    x: usize,
    freq: f32,
    phase: f32,
    w: f32,
}

struct WaterCell {
    k: usize,
    r: usize,
    x: usize,
    xf: f32,
    y: f32,
    v: f32,
    ym_base: f32,
    da_base: f32,
    fade: f32,
}

pub struct GangaurGhat {
    lut: PaletteLut,
    mat: Vec<u8>,
    s_r: Vec<f32>,
    s_g: Vec<f32>,
    s_b: Vec<f32>,
    flo: Vec<f32>,
    s_keep_r: Vec<f32>,
    s_keep_g: Vec<f32>,
    s_keep_b: Vec<f32>,
    bulbs: Vec<Bulb>,
    diyas: Vec<Diya>,
    dyn_r: Vec<f32>,
    dyn_g: Vec<f32>,
    dyn_b: Vec<f32>,
    dref: Vec<f32>,
    dyn_mark: Vec<u8>,
    dref_mark: Vec<u8>,
    dyn_dirty: Vec<usize>,
    dref_dirty: Vec<usize>,
    static_cells: Vec<u8>,
    stars: Vec<StarCell>,
    water: Vec<WaterCell>,
}

impl GangaurGhat {
    pub fn new() -> Self {
        let mut mat = vec![0u8; N];
        let mut s_r = vec![0.0f32; N];
        let mut s_g = vec![0.0f32; N];
        let mut s_b = vec![0.0f32; N];
        let mut flo = vec![0.0f32; N];
        macro_rules! set {
            ($k:expr, $m:expr, $r:expr, $g:expr, $b:expr, $f:expr) => {{
                let kk = $k;
                mat[kk] = $m;
                s_r[kk] = $r;
                s_g[kk] = $g;
                s_b[kk] = $b;
                flo[kk] = $f;
            }};
        }
        let mut bulbs: Vec<Bulb> = Vec::new();

        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..W {
                let k = r * W + x;
                let xc = (x as f32 + 0.5) * INV_S;
                if y >= wl_f(xc) {
                    set!(k, WATER, 0.0, 0.0, 0.0, 0.12);
                    continue;
                }
                let [cr, cg, cb] = sky_at(xc, y);
                let veil = 0.92 + 0.16 * fbm_p(xc * 0.04, y * 0.09, 3, 0.0);
                set!(k, SKY, cr * veil, cg * veil, cb * veil, 0.18);
                let dm = ((xc - MOON_X).powi(2) + (y - MOON_Y).powi(2)).sqrt();
                let dc = ((xc - MOON_X + 1.7).powi(2) + (y - MOON_Y + 0.9).powi(2)).sqrt();
                if dm < 3.7 && dc > 3.4 {
                    set!(k, MOONM, 1.0, 0.97, 0.86, 0.2);
                }
                if y >= hills_f(xc) && xc > 96.0 {
                    let s = 0.85 + 0.3 * fbm_p(xc * 0.15, y * 0.2, 2, 0.0);
                    set!(k, HILL, 0.045 * s, 0.06 * s, 0.14 * s, 0.1);
                }
                if xc < SHORE && y >= ridge_f(xc) {
                    set!(k, TOWN, 0.06, 0.07, 0.16, 0.1);
                    if hash((x * 5 + 1) as i32, (r * 9) as i32) < 0.035 && y > ridge_f(xc) + 2.0 {
                        set!(k, TOWN, 0.75, 0.48, 0.2, 0.1);
                    }
                }
            }
        }

        let mut blds: Vec<(f32, f32, f32, f32, f32)> = Vec::new();
        let keep_out = |yb: f32| -> (f32, f32) {
            if yb <= 41.0 {
                (999.0, -999.0)
            } else {
                (50.0 - (yb - 41.0) * 0.55, 100.0 + (yb - 41.0) * 0.55)
            }
        };
        let mut yb = 27.0f32;
        let mut row = 0i32;
        while yb <= HZ {
            let base = if yb > HZ - 2.7 { HZ } else { yb };
            let front = base == HZ;
            let sc = 0.7 + 0.55 * (base - 27.0) / (HZ - 27.0);
            let mut x = -3.0 + hash(row, 1) * 6.0;
            while x < SHORE {
                let xi = x as i32;
                let w = (5.0 + 9.0 * hash(xi, row * 3 + 2)) * sc;
                let h = (if front {
                    9.0 + 8.0 * hash(xi, row + 50)
                } else {
                    4.5 + 6.0 * hash(xi, row * 3 + 4)
                }) * sc;
                let x1 = (x + w).min(SHORE + if front { 1.0 } else { 0.0 });
                let (ko0, ko1) = keep_out(base);
                let mid = (x + x1) * 0.5;
                if base > ridge_f(mid) + h * 0.6 && !(x1 > ko0 && x < ko1) {
                    blds.push((x, x1, base - h, base, hash(xi, row * 7 + 9)));
                }
                x += w + if front { 0.0 } else { hash(xi, row + 20) * 2.5 };
            }
            yb += 2.7;
            row += 1;
        }
        blds.sort_by(|a, b| a.3.partial_cmp(&b.3).unwrap_or(core::cmp::Ordering::Equal));

        for (bi, &(x0, x1, top, base, sd)) in blds.iter().enumerate() {
            let sc = 0.7 + 0.55 * (base - 27.0) / (HZ - 27.0);
            let depth = 1.0 - (base - 27.0) / (HZ - 27.0);
            let style = if sd < 0.3 { 1 } else if sd < 0.55 { 0 } else if sd < 0.75 { 3 } else { 2 };
            let mid = (x0 + x1) * 0.5;
            let tw = (x1 - x0) * 0.55;
            let cw = 1.6f32.max(1.8 * sc);
            let r_start = (((top - 5.0 * sc) * SCALE).floor() as isize).max(0) as usize;
            let r_end = ((base * SCALE).ceil() as usize).min(H);
            let x_start = ((x0 * SCALE).floor() as isize).max(0) as usize;
            let x_end = ((x1 * SCALE).ceil() as isize).min(W as isize) as usize;
            for r in r_start..r_end {
                let y = (r as f32 + 0.5) * INV_S;
                if y >= base {
                    continue;
                }
                for x in x_start..x_end {
                    let xc = (x as f32 + 0.5) * INV_S;
                    if xc >= x1 {
                        continue;
                    }
                    let k = r * W + x;
                    let mut inside = y >= top;
                    let mut part = 0u8;
                    if !inside {
                        if style == 0 && y >= top - 1.0 && ((xc.floor() as i32) & 1) == 0 {
                            inside = true;
                            part = 1;
                        }
                        if style == 1 {
                            let dx = (xc - mid).abs() / cw;
                            let dy = top - 1.5 * sc - y;
                            if dx < 1.0 && dy >= 0.0 && dy < 2.2 * sc * (1.0 - dx * dx).sqrt() {
                                inside = true;
                                part = 1;
                            }
                            if dx < 1.15 && y >= top - 1.5 * sc - 0.6 && y < top - 1.5 * sc + 0.4 {
                                inside = true;
                                part = 1;
                            }
                            if ((dx - 0.85).abs() < 0.25 || dx.abs() < 0.15) && y >= top - 1.5 * sc {
                                inside = true;
                                part = 1;
                            }
                            if dx < 0.2 && dy >= 2.2 * sc && dy < 2.2 * sc + 1.0 {
                                inside = true;
                                part = 1;
                            }
                        }
                        if style == 3 && (xc - mid).abs() < tw * 0.5 && y >= top - 3.5 * sc {
                            inside = true;
                            part = 2;
                        }
                    }
                    if !inside {
                        continue;
                    }
                    let fy = (y - top) / (base - top).max(1.0);
                    let mut l = (0.7 + 0.45 * sd) * (0.95 - 0.3 * fy);
                    if xc < x0 + 1.2 + if sc > 1.0 { 1.0 } else { 0.0 } {
                        l *= 0.36;
                    } else if xc > x1 - 1.0 {
                        l *= 1.12;
                    }
                    if part == 0 && y < top + 1.0 {
                        l *= 1.25;
                    } else if part == 0 && y < top + 2.0 && style != 3 {
                        l *= 0.6;
                    }
                    if part == 0 && y > base - 1.0 {
                        l *= 0.6;
                    }
                    if part == 1 {
                        l *= 0.95;
                    }
                    if part == 2 && xc < mid - tw * 0.5 + 1.0 {
                        l *= 0.5;
                    }
                    let hz = 0.4 * depth;
                    set!(k, BLD, mix(0.6 * l, 0.12, hz), mix(0.67 * l, 0.17, hz), mix(0.84 * l, 0.38, hz), 0.14);

                    let mut pane = |k: usize, seed: f32, near: f32| {
                        if hash((seed * 997.0) as i32, k as i32) < 0.36 {
                            let cream = hash(k as i32, 3) < 0.4;
                            set!(k, BLD, if cream { 1.0 } else { 0.95 }, if cream { 0.86 } else { 0.66 }, if cream { 0.6 } else { 0.3 }, 0.14);
                        } else {
                            set!(k, BLD, 0.07 + 0.03 * near, 0.08 + 0.03 * near, 0.19, 0.12);
                        }
                    };

                    if part == 0 && y > top + 2.0 && y < base - 1.0 && xc > x0 + 1.5 && xc < x1 - 1.0 {
                        let lx = (xc - x0).floor() as i32;
                        let ly = (base - y).floor() as i32;
                        if sc > 1.05 {
                            if lx.rem_euclid(3) == 1 && ly.rem_euclid(4) >= 1 && ly.rem_euclid(4) <= 2 {
                                pane(k, sd * 1000.0 + bi as f32, 1.0 - depth);
                            }
                        } else if lx.rem_euclid(3) == 1 && ly.rem_euclid(3) == 1 {
                            pane(k, sd * 1000.0 + bi as f32, 1.0 - depth);
                        }
                    }
                    if part == 2 && y > top - 2.2 * sc && y < top - 0.8 && (xc - mid).abs() < tw * 0.5 - 1.0 && (xc.floor() as i32).rem_euclid(2) == 0 {
                        pane(k, sd * 1000.0 + bi as f32 + 5.0, 1.0 - depth);
                    }
                }
            }
            if base > 40.0 && hash(bi as i32, 71) < 0.55 {
                let mut x = x0 + 1.0;
                while x < x1 - 0.5 {
                    bulbs.push(Bulb {
                        bx: x,
                        by: top - if style == 0 { 1.5 } else { 0.5 },
                        ph: hash(x as i32, bi as i32) * 40.0,
                    });
                    x += 2.0;
                }
            }
        }

        let tx = 38.0f32;
        let tb = 33.0f32;
        let th = 19.0f32;
        let tw = 5.5f32;
        for r in (((tb - th - 3.0) * SCALE).floor() as usize)..(((tb + 4.0) * SCALE).ceil() as usize) {
            let y = (r as f32 + 0.5) * INV_S;
            for x in (((tx - 12.0) * SCALE).floor() as usize)..(((tx + 12.0) * SCALE).ceil() as usize) {
                let k = r * W + x;
                let xc = (x as f32 + 0.5) * INV_S;
                let h = tb - y;
                let dx = xc - tx;
                let f = h / th;
                let mut hw = if f <= 1.0 && f >= 0.0 {
                    tw * (1.0 - f.powf(1.7)).max(0.0).powf(0.55)
                } else {
                    -1.0
                };
                if f > 0.9 && f < 1.03 {
                    hw = hw.max(tw * 0.4);
                }
                if f >= 1.03 && h < th + 2.2 {
                    hw = 0.6;
                }
                if h < 0.0 && h > -4.0 {
                    hw = tw * 1.25;
                }
                let md = (((xc - (tx + 8.0)) / 4.2).powi(2) + ((y - (tb - 2.0)) / 3.4).powi(2)).sqrt();
                let in_m = (md < 1.0 && y < tb - 2.0) || ((xc - (tx + 8.0)).abs() < 4.6 && y >= tb - 2.0 && y < tb + 4.0);
                if dx.abs() <= hw || in_m {
                    let rib = if dx.abs() < hw * 0.3 { 1.08 } else if dx < 0.0 { 0.62 } else { 0.95 };
                    let course = if !in_m && (h / 1.5).floor() as i32 % 2 != 0 { 0.85 } else { 1.0 };
                    let l = rib * course * if in_m { if xc < tx + 6.0 { 0.65 } else { 0.9 } } else { 1.0 };
                    set!(k, BLD, 0.72 * l, 0.77 * l, 0.9 * l, 0.14);
                }
                if h > th + 1.6 && h < th + 3.8 && dx > 0.4 && dx < 3.0 - (h - th - 1.6) * 0.3 {
                    set!(k, BLD, 0.85, 0.45, 0.2, 0.1);
                }
            }
        }

        let g0 = 53.0f32;
        let g1 = 97.0f32;
        let gt = 38.0f32;
        let gb = 57.0f32;
        let arches: [(f32, f32, f32); 3] = [(GX, 6.0, 51.5), (GX - 14.5, 4.2, 53.0), (GX + 14.5, 4.2, 53.0)];
        let arch_in = |xc: f32, y: f32| -> f32 {
            let mut best = -9.0f32;
            for &(cx, hw, spring) in &arches {
                let rad = hw * 1.55;
                let dx = (xc - cx).abs();
                let d = if y >= spring {
                    (hw - dx).min(gb - y + 0.5)
                } else {
                    rad - ((dx + (rad - hw)).powi(2) + (y - spring).powi(2)).sqrt()
                };
                best = best.max(d);
            }
            best
        };
        for r in ((24.0 * SCALE) as usize)..((gb * SCALE).ceil() as usize + 1) {
            let y = (r as f32 + 0.5) * INV_S;
            for x in (((g0 - 2.0) * SCALE) as usize)..(((g1 + 2.0) * SCALE) as usize) {
                let k = r * W + x;
                let xc = (x as f32 + 0.5) * INV_S;
                let mut inside = xc >= g0 && xc < g1 && y >= gt && y < gb;
                let mut l = 1.0f32;
                let mut dome = false;
                if xc >= g0 - 1.0 && xc < g1 + 1.0 && y >= gt && y < gt + 1.2 {
                    inside = true;
                    l = 1.1;
                }
                if y >= gt + 1.2 && y < gt + 2.2 {
                    l = 0.55;
                }
                if y >= gt - 2.0 && y < gt && xc >= g0 && xc < g1 {
                    inside = true;
                    l = if (xc.floor() as i32) % 3 == 0 && y < gt - 1.0 { 0.5 } else { 0.95 };
                }
                for cx in [g0 + 2.5, GX, g1 - 2.5] {
                    let big = if cx == GX { 1.6 } else { 1.15 };
                    let dx = (xc - cx).abs() / (2.6 * big);
                    let db = gt - 2.0 - 2.4 * big;
                    if dx < 1.0 && y < db && y >= db - 2.8 * big * (1.0 - dx * dx).sqrt() {
                        inside = true;
                        dome = true;
                        l = if xc < cx - 1.2 * big { 0.55 } else { 1.15 };
                    }
                    if dx < 0.18 && y < db - 2.8 * big && y >= db - 2.8 * big - 1.2 {
                        inside = true;
                        dome = true;
                        l = 1.2;
                    }
                    if dx < 1.18 && y >= db && y < db + 0.8 {
                        inside = true;
                        dome = true;
                        l = 1.1;
                    }
                    if y >= db + 0.8 && y < gt - 2.0 && ((dx - 0.8).abs() < 0.2 || (dx + 0.8).abs() < 0.2) {
                        inside = true;
                        dome = true;
                        l = 0.9;
                    } else if dx < 0.6 && y >= db + 0.8 && y < gt - 2.0 {
                        inside = true;
                        dome = true;
                        l = 0.22;
                    }
                }
                if !inside {
                    let mut rim = y >= gt - 3.0 && y < gt - 2.0 && xc >= g0 - 1.0 && xc < g1 + 1.0;
                    for cx in [g0 + 2.5, GX, g1 - 2.5] {
                        let big = if cx == GX { 1.6 } else { 1.15 };
                        let db = gt - 2.0 - 2.4 * big;
                        let dx = (xc - cx).abs() / (2.6 * big + 1.2);
                        if dx < 1.0 && y < gt - 2.0 && y >= db - (2.8 * big + 1.4) * (1.0 - dx * dx).sqrt() {
                            rim = true;
                        }
                    }
                    if rim && mat[k] != SKY {
                        set!(k, TOWN, 0.05, 0.06, 0.14, 0.08);
                    }
                    continue;
                }
                let ai = arch_in(xc, y);
                if ai > 0.0 && y >= gt + 2.0 {
                    let g = 0.07 + 0.22 * smooth(gb - 9.0, gb, y);
                    set!(k, ARCH, g * 1.1, g * 0.62, g * 0.32, 0.06);
                    continue;
                }
                let lift = if dome { 0.55 } else { smooth(gt - 6.0, gb, y) };
                let mould = if ai > -1.2 && ai <= 0.0 && y >= gt + 2.0 { 1.18 } else { 1.0 };
                let pil = if (xc - (GX - 8.3)).abs() < 1.0 || (xc - (GX + 8.3)).abs() < 1.0 { 1.1 } else { 1.0 };
                let b = l * mould * pil * (0.62 + 0.42 * lift);
                set!(k, GATE, mix(0.74, 0.98, lift) * b, mix(0.62, 0.74, lift) * b, mix(0.58, 0.46, lift) * b, 0.16);
            }
        }
        {
            let mut x = g0 + 0.5;
            while x < g1 {
                bulbs.push(Bulb { bx: x, by: gt - 2.5, ph: hash(x as i32, 333) * 40.0 });
                x += 2.0;
            }
        }
        for &(cx, hw, spring) in &arches {
            let rad = hw * 1.55;
            let o = rad - hw;
            let ro = rad + 1.2;
            let end = (o / ro).acos();
            let n = ((end * ro) / 2.0).round().max(2.0) as i32;
            for j in 0..n {
                let a = (end * j as f32) / n as f32;
                for s in [-1.0f32, 1.0] {
                    bulbs.push(Bulb {
                        bx: cx + s * (ro * a.cos() - o),
                        by: spring - ro * a.sin(),
                        ph: hash((cx * 7.0 + s) as i32, j) * 40.0,
                    });
                }
            }
            bulbs.push(Bulb { bx: cx, by: spring - ro * end.sin(), ph: hash(cx as i32, 5) * 40.0 });
        }

        for r in ((gb * SCALE).round() as usize)..((HZ * SCALE).round() as usize) {
            let y = (r as f32 + 0.5) * INV_S;
            let half = 26.0 + (y - gb) * 1.3;
            for x in (((GX - half) * SCALE).floor() as usize)..(((GX + half) * SCALE).ceil() as usize) {
                if x >= W {
                    continue;
                }
                let k = r * W + x;
                let xc = (x as f32 + 0.5) * INV_S;
                let q = (xc - GX) / 26.0;
                let warm = (-q * q).exp() * (1.0 - 0.05 * (y - gb));
                let tread = ((y - gb).floor() as i32) % 2 == 0;
                let l = (if tread { 1.0 } else { 0.38 }) * (0.55 + 0.45 * warm);
                let wet = if y >= HZ - 1.0 { 0.6 } else { 1.0 };
                set!(k, STEP, mix(0.42, 0.95, warm) * l * wet, mix(0.47, 0.68, warm) * l * wet, mix(0.62, 0.4, warm) * l * wet, 0.14);
            }
        }

        let wings: [(f32, f32, f32); 7] = [
            (147.0, 155.0, 50.0), (155.0, 163.0, 48.0), (163.0, 171.0, 46.5),
            (171.0, 179.0, 49.0), (179.0, 187.0, 45.5), (187.0, 195.0, 48.0), (195.0, 201.0, 50.5),
        ];
        for &(x0, x1, top) in &wings {
            let mid = (x0 + x1) * 0.5;
            for r in (((top - 5.0) * SCALE).floor() as usize)..((FAR * SCALE).round() as usize) {
                let y = (r as f32 + 0.5) * INV_S;
                for x in ((x0 * SCALE).floor() as usize)..(((x1 * SCALE).ceil() as usize).min(W)) {
                    let k = r * W + x;
                    let xc = (x as f32 + 0.5) * INV_S;
                    let mut inside = y >= top;
                    if top < 48.0 {
                        let dx = (xc - mid).abs() / 2.2;
                        if dx < 1.0 && y < top && y >= top - 0.8 - 2.4 * (1.0 - dx * dx).sqrt() {
                            inside = true;
                        }
                        if dx < 0.25 && y < top && y >= top - 4.2 {
                            inside = true;
                        }
                    }
                    if !inside {
                        continue;
                    }
                    let l = (if xc < x0 + 1.0 { 0.55 } else { 1.0 })
                        * (if y < top + 1.0 { 1.15 } else { 1.0 })
                        * (1.0 - 0.35 * smooth(top, FAR, y));
                    set!(k, PALACE, 0.6 * l, 0.46 * l, 0.32 * l, 0.14);
                    if y > top + 1.5
                        && y < FAR - 1.5
                        && ((xc - x0).floor() as i32).rem_euclid(3) == 1
                        && ((FAR - y).floor() as i32).rem_euclid(2) == 0
                    {
                        let lit = hash((x * 3) as i32, (r * 11) as i32) < 0.75;
                        if lit {
                            set!(k, PALACE, 1.0, 0.84, 0.5, 0.14);
                        } else {
                            set!(k, PALACE, 0.22, 0.16, 0.14, 0.1);
                        }
                    }
                }
            }
            let mut x = x0 + 1.5;
            while x < 200.0f32.min(x1 - 1.0) {
                bulbs.push(Bulb { bx: x, by: top + 0.5, ph: hash(x as i32, 909) * 40.0 });
                x += 3.0;
            }
        }

        for i in 0..blds.len().saturating_sub(1) {
            let a = blds[i];
            let b = blds[i + 1];
            if a.3 == HZ && b.3 == HZ && hash(i as i32, 401) < 0.6 {
                let xa = a.1 - 1.0;
                let ya = a.2 + 0.5;
                let xb = b.1 - 1.0;
                let yb = b.2 + 0.5;
                let n = ((xb - xa).abs() / 2.0).round().max(2.0) as usize;
                for j in 0..=n {
                    let u = j as f32 / n as f32;
                    bulbs.push(Bulb {
                        bx: mix(xa, xb, u),
                        by: mix(ya, yb, u) + 2.2 * 4.0 * u * (1.0 - u),
                        ph: hash(j as i32, (xa * 13.0) as i32) * 40.0,
                    });
                }
            }
        }

        let mut diyas = Vec::with_capacity(52);
        for i in 0..52 {
            let ii = i as i32;
            let q = hash(ii, 61);
            let y = HZ + 3.0 + 32.0 * q.powf(0.95);
            let dir = if hash(ii, 65) < 0.62 { 1.0 } else { -1.0 };
            diyas.push(Diya {
                x0: hash(ii, 62) * 260.0,
                y0: y,
                ph: hash(ii, 63) * 50.0,
                sz: 0.7 + 0.5 * hash(ii, 64),
                dir,
            });
        }

        let lut = PaletteLut::new(&MATCH_PALETTE);
        let mut s_keep_r = vec![0.0f32; N];
        let mut s_keep_g = vec![0.0f32; N];
        let mut s_keep_b = vec![0.0f32; N];
        let mut static_cells = vec![255u8; N * 4];
        let mut stars = Vec::new();
        let mut water = Vec::new();

        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            let fade_w = smooth(104.0, 86.0, y);
            let da_base = 0.85 - 0.3 * smooth(HZ, 100.0, y);
            let v = (y - FAR) / (100.0 - FAR);
            for x in 0..W {
                let k = r * W + x;
                let xf = (x as f32 + 0.5) * INV_S;
                let sr = s_r[k];
                let sg = s_g[k];
                let sb = s_b[k];
                let sp = sr.max(sg).max(sb);
                let keep = (0.24 + 0.55 * smooth(0.5, 0.9, sr - sb + 0.6)) * if sp > 1.0 { 1.0 / sp } else { 1.0 };
                s_keep_r[k] = sr * keep;
                s_keep_g[k] = sg * keep;
                s_keep_b[k] = sb * keep;

                let m = mat[k];
                if m != WATER {
                    Self::write_ghat_cell(&lut, &mut static_cells, k, r, x, sr, sg, sb, flo[k], 1.0, false);
                    if m == SKY && y < 48.0 && hash(x as i32, (r * 3 + 11) as i32) > 0.986 {
                        let dm = ((xf - MOON_X).powi(2) + (y - MOON_Y).powi(2)).sqrt();
                        let w = smooth(48.0, 18.0, y) * smooth(6.0, 16.0, dm);
                        if w > 0.0 {
                            stars.push(StarCell {
                                k,
                                r,
                                x,
                                freq: 1.2 + hash(x as i32, r as i32) * 2.5,
                                phase: hash(r as i32, x as i32) * 6.28,
                                w,
                            });
                        }
                    }
                } else {
                    let wl = wl_f(xf);
                    let d = y - wl;
                    water.push(WaterCell {
                        k,
                        r,
                        x,
                        xf,
                        y,
                        v,
                        ym_base: wl - d * 0.92 - 0.6,
                        da_base,
                        fade: fade_w,
                    });
                }
            }
        }

        Self {
            lut,
            mat,
            s_r,
            s_g,
            s_b,
            flo,
            s_keep_r,
            s_keep_g,
            s_keep_b,
            bulbs,
            diyas,
            dyn_r: vec![0.0; N],
            dyn_g: vec![0.0; N],
            dyn_b: vec![0.0; N],
            dref: vec![0.0; N],
            dyn_mark: vec![0; N],
            dref_mark: vec![0; N],
            dyn_dirty: Vec::with_capacity(4096),
            dref_dirty: Vec::with_capacity(2048),
            static_cells,
            stars,
            water,
        }
    }

    #[inline(always)]
    fn write_ghat_cell(
        lut: &PaletteLut,
        cells: &mut [u8],
        k: usize,
        r: usize,
        x: usize,
        cr: f32,
        cg: f32,
        cb: f32,
        floor: f32,
        fade: f32,
        star: bool,
    ) {
        let peak = cr.max(cg).max(cb).max(1e-4);
        let level = clamp01(floor + (1.0 - floor) * fast_pow072(peak) * 0.95) * fade;
        let step = ((level * 3.0 + BAYER[((r & 3) << 2) | (x & 3)]).round() as i32)
            .clamp(0, 3) as usize;
        let off = k * 4;
        unsafe {
            if step == 0 {
                *cells.get_unchecked_mut(off) = 255;
                *cells.get_unchecked_mut(off + 1) = 0;
                *cells.get_unchecked_mut(off + 2) = 0;
                *cells.get_unchecked_mut(off + 3) = 0;
            } else if star {
                let [pr, pg, pb] = PALETTE[STAR_IDX];
                *cells.get_unchecked_mut(off) = (step - 1) as u8;
                *cells.get_unchecked_mut(off + 1) = pr;
                *cells.get_unchecked_mut(off + 2) = pg;
                *cells.get_unchecked_mut(off + 3) = pb;
            } else {
                let want = ((level + 0.06) / *COVER.get_unchecked(step)).min(1.0);
                let s = (*LIFT.get_unchecked(step)).min((0.3 + 0.7 * want) / peak);
                let [pr, pg, pb] = lut.nearest_rgb(cr * s, cg * s, cb * s);
                *cells.get_unchecked_mut(off) = (step - 1) as u8;
                *cells.get_unchecked_mut(off + 1) = pr;
                *cells.get_unchecked_mut(off + 2) = pg;
                *cells.get_unchecked_mut(off + 3) = pb;
            }
        }
    }

    #[inline(always)]
    fn mark_dyn(&mut self, k: usize) {
        unsafe {
            if *self.dyn_mark.get_unchecked(k) == 0 {
                *self.dyn_mark.get_unchecked_mut(k) = 1;
                self.dyn_dirty.push(k);
            }
        }
    }

    #[inline(always)]
    fn add_glow(&mut self, fx: f32, fy: f32, core: f32, halo: f32, amp: f32, c: [f32; 3]) {
        let rad = halo * 3.0;
        let r0 = ((fy - rad) * SCALE).floor().max(0.0).min(H as f32) as usize;
        let r1 = ((fy + rad) * SCALE).ceil().max(0.0).min(H as f32) as usize;
        let x0 = ((fx - rad) * SCALE).floor().max(0.0).min(W as f32) as usize;
        let x1 = ((fx + rad) * SCALE).ceil().max(0.0).min(W as f32) as usize;
        let inv_core = 1.0 / core;
        let inv_halo = 1.0 / halo;
        let amp18 = 1.8 * amp;
        let amp03 = 0.3 * amp;
        for r in r0..r1 {
            let dy = (r as f32 + 0.5) * INV_S - fy;
            let dy2 = dy * dy;
            for x in x0..x1 {
                let k = r * W + x;
                let dx = (x as f32 + 0.5) * INV_S - fx;
                let d = (dx * dx + dy2).sqrt();
                let dc = d * inv_core;
                let h = fast_exp_neg(dc * dc) * amp18;
                let v = fast_exp_neg(d * inv_halo) * amp03;
                self.mark_dyn(k);
                unsafe {
                    *self.dyn_r.get_unchecked_mut(k) += h + v * c[0];
                    *self.dyn_g.get_unchecked_mut(k) += h * 0.88 + v * c[1];
                    *self.dyn_b.get_unchecked_mut(k) += h * 0.6 + v * c[2];
                }
            }
        }
    }

    #[inline(always)]
    fn add_streak(&mut self, fx: f32, y0: f32, width: f32, len: f32, amp: f32) {
        let r0 = (y0 * SCALE).floor().max(0.0).min(H as f32) as usize;
        let x0 = ((fx - 3.0 * width - 1.0) * SCALE).floor().max(0.0).min(W as f32) as usize;
        let x1 = ((fx + 3.0 * width + 1.0) * SCALE).ceil().max(0.0).min(W as f32) as usize;
        let inv_len = 1.0 / len;
        let inv_w = 1.0 / width;
        for r in r0..H {
            let dy = (r as f32 + 0.5) * INV_S - y0;
            let a = fast_exp_neg(dy * inv_len) * amp * smooth(-0.5, 1.0, dy);
            if a < 0.01 {
                break;
            }
            for x in x0..x1 {
                let q = ((x as f32 + 0.5) * INV_S - fx) * inv_w;
                let k = r * W + x;
                unsafe {
                    if *self.dref_mark.get_unchecked(k) == 0 {
                        *self.dref_mark.get_unchecked_mut(k) = 1;
                        self.dref_dirty.push(k);
                    }
                    *self.dref.get_unchecked_mut(k) += a * fast_exp_neg(q * q);
                }
            }
        }
    }

    pub fn render(&mut self, t: f32, cells: &mut [u8]) {
        cells.copy_from_slice(&self.static_cells);

        for i in 0..self.bulbs.len() {
            let b_bx = self.bulbs[i].bx;
            let b_by = self.bulbs[i].by;
            let b_ph = self.bulbs[i].ph;
            let x = (b_bx * SCALE).floor() as isize;
            let r = (b_by * SCALE).floor() as isize;
            if x < 1 || x >= (W - 1) as isize || r < 1 || r >= (H - 1) as isize {
                continue;
            }
            let v = 0.62 + 0.38 * fast_sin(t * (1.6 + b_ph.rem_euclid(1.7)) + b_ph);
            let k = r as usize * W + x as usize;
            self.mark_dyn(k);
            unsafe {
                *self.dyn_r.get_unchecked_mut(k) += v * BULB[0];
                *self.dyn_g.get_unchecked_mut(k) += v * BULB[1];
                *self.dyn_b.get_unchecked_mut(k) += v * BULB[2];
                for o in [k - 1, k + 1, k - W, k + W] {
                    self.mark_dyn(o);
                    *self.dyn_r.get_unchecked_mut(o) += 0.12 * v;
                    *self.dyn_g.get_unchecked_mut(o) += 0.08 * v;
                    *self.dyn_b.get_unchecked_mut(o) += 0.03 * v;
                }
            }
        }

        self.add_glow(GX, 46.5, 0.9, 2.6, 0.85 + 0.15 * fast_sin(t * 7.0) * fast_sin(t * 4.3), FLAME);

        for i in 0..self.diyas.len() {
            let (d_x0, d_y0, d_ph, d_sz, d_dir) = {
                let d = &self.diyas[i];
                (d.x0, d.y0, d.ph, d.sz, d.dir)
            };
            let near = (d_y0 - HZ) / (100.0 - HZ);
            let x = (d_x0 + d_dir * t * (0.35 + 0.8 * near)).rem_euclid(260.0) - 30.0;
            let y = d_y0 + (1.0 + 1.6 * near) * fast_sin(x * 0.045 + d_ph);
            if x < -3.0 || x > 203.0 || y < wl_f(x) + 1.0 {
                continue;
            }
            let fl = 0.78 + 0.22 * fast_sin(t * 9.0 + d_ph) * fast_sin(t * 5.3 + d_ph * 2.0);
            let s = (0.35 + 0.9 * near) * d_sz;
            self.add_glow(x, y - 0.4, 0.5 + 0.45 * s, 0.9 + 1.8 * s, fl * 1.3, FLAME);
            let cr = (y * SCALE).floor() as isize;
            if cr >= 0 && cr < H as isize {
                let x_a = ((x - 0.8 - s) * SCALE).floor() as isize;
                let x_b = ((x + 0.8 + s) * SCALE).floor() as isize;
                let x_a = x_a.clamp(0, (W - 1) as isize);
                let x_b = x_b.clamp(-1, (W - 1) as isize);
                for xx in x_a..=x_b {
                    let k = cr as usize * W + xx as usize;
                    self.mark_dyn(k);
                    unsafe {
                        *self.dyn_r.get_unchecked_mut(k) += 0.28 * fl;
                        *self.dyn_g.get_unchecked_mut(k) += 0.12 * fl;
                        *self.dyn_b.get_unchecked_mut(k) += 0.04 * fl;
                    }
                }
            }
            self.add_streak(x, y + 0.6, 0.35 + 0.35 * s, 2.0 + 5.0 * s, 0.55 * fl);
        }

        for &k in &self.dyn_dirty {
            unsafe {
                if *self.mat.get_unchecked(k) != WATER {
                    let r = k / W;
                    let x = k % W;
                    let cr = *self.s_r.get_unchecked(k) + *self.dyn_r.get_unchecked(k);
                    let cg = *self.s_g.get_unchecked(k) + *self.dyn_g.get_unchecked(k);
                    let cb = *self.s_b.get_unchecked(k) + *self.dyn_b.get_unchecked(k);
                    let fl = *self.flo.get_unchecked(k);
                    Self::write_ghat_cell(&self.lut, cells, k, r, x, cr, cg, cb, fl, 1.0, false);
                }
            }
        }

        for st in &self.stars {
            let tw = (0.45 + 0.4 * fast_sin(t * st.freq + st.phase)) * st.w;
            if tw > 0.12 {
                unsafe {
                    let cr = (*self.s_r.get_unchecked(st.k)).max(tw * 0.9) + *self.dyn_r.get_unchecked(st.k);
                    let cg = (*self.s_g.get_unchecked(st.k)).max(tw * 0.92) + *self.dyn_g.get_unchecked(st.k);
                    let cb = (*self.s_b.get_unchecked(st.k)).max(tw) + *self.dyn_b.get_unchecked(st.k);
                    let fl = *self.flo.get_unchecked(st.k);
                    Self::write_ghat_cell(&self.lut, cells, st.k, st.r, st.x, cr, cg, cb, fl, 1.0, true);
                }
            }
        }

        let t007 = t * 0.07;
        let t04 = t * 0.4;
        let t013 = t * 0.13;
        let t085 = t * 0.85;
        let t06 = t * 0.6;
        let t09 = t * 0.9;
        let t10 = t * 1.0;

        for wc in &self.water {
            let xf = wc.xf;
            let y = wc.y;
            let v = wc.v;
            let w = 0.6 * noise2(xf * 0.05 + t007, y * 0.45 - t04)
                + 0.4 * noise2(xf * 0.16 - t013, y * 0.95 - t085);
            let swell = 0.55 + 0.9 * w;
            let mut cr = 0.025 * swell;
            let mut cg = 0.04 * swell;
            let mut cb = 0.12 * swell;
            let wx = (noise2(xf * 0.05 + 7.0, y * 0.35 - t06) - 0.5) * (1.5 + 4.0 * v);
            let wy = (noise2(xf * 0.09 + 3.0, y * 0.6 - t09) - 0.5) * (1.0 + 2.5 * v);
            let ym = (wc.ym_base + wy) * SCALE;
            let sx = (((xf + wx) * SCALE - 0.5).round() as isize).clamp(0, (W - 1) as isize) as usize;
            if ym >= 0.0 {
                let q = (ym.floor() as usize).min(H - 1) * W + sx;
                unsafe {
                    if *self.mat.get_unchecked(q) != WATER {
                        let dash = smooth(0.3, 0.75, noise2(xf * 0.09 + 3.0, y * 0.9 - t10));
                        let da = (0.12 + 0.88 * dash) * wc.da_base;
                        cr += (*self.s_keep_r.get_unchecked(q) + *self.dyn_r.get_unchecked(q)) * da;
                        cg += (*self.s_keep_g.get_unchecked(q) + *self.dyn_g.get_unchecked(q)) * da;
                        cb += (*self.s_keep_b.get_unchecked(q) + *self.dyn_b.get_unchecked(q)) * da;
                    }
                }
            }
            unsafe {
                let fl = *self.dref.get_unchecked(wc.k) * (0.25 + 1.0 * smooth(0.3, 0.7, w));
                cr += fl * FLAME[0] + *self.dyn_r.get_unchecked(wc.k);
                cg += fl * FLAME[1] + *self.dyn_g.get_unchecked(wc.k);
                cb += fl * FLAME[2] + *self.dyn_b.get_unchecked(wc.k);
            }
            Self::write_ghat_cell(&self.lut, cells, wc.k, wc.r, wc.x, cr, cg, cb, 0.12, wc.fade, false);
        }

        for &k in &self.dyn_dirty {
            unsafe {
                *self.dyn_r.get_unchecked_mut(k) = 0.0;
                *self.dyn_g.get_unchecked_mut(k) = 0.0;
                *self.dyn_b.get_unchecked_mut(k) = 0.0;
                *self.dyn_mark.get_unchecked_mut(k) = 0;
            }
        }
        self.dyn_dirty.clear();
        for &k in &self.dref_dirty {
            unsafe {
                *self.dref.get_unchecked_mut(k) = 0.0;
                *self.dref_mark.get_unchecked_mut(k) = 0;
            }
        }
        self.dref_dirty.clear();
    }
}
