use super::common::{
    clamp01, fast_cos, fast_pow085, fast_sin, fbm_p, hash, mix, smooth, write_halftone_cell_peak,
    PaletteLut, BAYER, H, INV_S, N, SCALE, W,
};

const HZ: f32 = 62.0;
const SUN_X: f32 = 56.0;
const SUN_Y: f32 = 50.0;
const SUN_R: f32 = 6.5;

const SKY: f32 = -1.0;
const BACK: f32 = -0.6;
const HILL: f32 = -0.3;

const PALETTE: [[u8; 3]; 26] = [
    [0x6a, 0x5a, 0xf0], [0x8a, 0x78, 0xd0], [0xc0, 0x8c, 0xc8], [0xf0, 0xa0, 0xc0],
    [0xff, 0xab, 0x7a], [0xff, 0xc2, 0x5e], [0xff, 0xdc, 0x8c], [0xff, 0xf6, 0xdc],
    [0x9c, 0x7a, 0xe0], [0x7a, 0x62, 0xc4], [0xb8, 0x9a, 0xe8],
    [0xff, 0x5f, 0x58], [0xff, 0x84, 0x78], [0xff, 0xaa, 0x9c], [0xff, 0xd6, 0xc4],
    [0xff, 0x2f, 0x7d], [0xff, 0x8f, 0xc4], [0xff, 0xd4, 0x00], [0x22, 0xc5, 0x5e],
    [0xa3, 0xe6, 0x35], [0xe8, 0x10, 0x2a], [0x1f, 0x6f, 0xff], [0x5e, 0xc8, 0xff],
    [0x8b, 0x3d, 0xff], [0xff, 0xff, 0xff], [0xff, 0x7a, 0x00],
];

const PAPER: [[f32; 3]; 11] = [
    [1.0, 0.17, 0.5],
    [1.0, 0.55, 0.78],
    [1.0, 0.84, 0.02],
    [0.12, 0.78, 0.38],
    [0.62, 0.9, 0.2],
    [0.92, 0.06, 0.16],
    [0.12, 0.43, 1.0],
    [0.36, 0.78, 1.0],
    [0.56, 0.25, 1.0],
    [1.0, 1.0, 1.0],
    [1.0, 0.5, 0.02],
];

const CLOTH: [[f32; 3]; 7] = [
    [1.0, 1.0, 0.95], [1.0, 0.82, 0.1], [0.95, 0.12, 0.2], [1.0, 0.3, 0.6],
    [0.2, 0.5, 1.0], [1.0, 0.55, 0.1], [0.2, 0.75, 0.4],
];

const PLASTER: [[f32; 3]; 4] = [
    [0.96, 0.57, 0.49], [0.87, 0.45, 0.37], [0.95, 0.66, 0.43], [0.97, 0.85, 0.75],
];

struct LayerCfg {
    base: i32,
    hmin: f32,
    hmax: f32,
    wmin: f32,
    wmax: f32,
    haze: f32,
    d: f32,
    chh: f32,
    fig: f32,
    size: i32,
}

const LAYERS: [LayerCfg; 5] = [
    LayerCfg { base: 66, hmin: 1.0, hmax: 4.0, wmin: 3.0, wmax: 7.0, haze: 0.58, d: 0.1, chh: 0.14, fig: 0.0, size: 0 },
    LayerCfg { base: 72, hmin: 2.0, hmax: 6.0, wmin: 5.0, wmax: 10.0, haze: 0.42, d: 0.3, chh: 0.25, fig: 0.0, size: 1 },
    LayerCfg { base: 79, hmin: 2.0, hmax: 7.0, wmin: 7.0, wmax: 14.0, haze: 0.27, d: 0.5, chh: 0.32, fig: 0.12, size: 2 },
    LayerCfg { base: 89, hmin: 3.0, hmax: 10.0, wmin: 10.0, wmax: 19.0, haze: 0.13, d: 0.7, chh: 0.35, fig: 0.22, size: 3 },
    LayerCfg { base: 101, hmin: 6.0, hmax: 13.0, wmin: 16.0, wmax: 30.0, haze: 0.04, d: 0.9, chh: 0.3, fig: 0.4, size: 4 },
];

const STOPS: [(f32, [f32; 3]); 6] = [
    (0.0, [0.1, 0.085, 0.25]),
    (0.3, [0.22, 0.18, 0.42]),
    (0.55, [0.6, 0.38, 0.5]),
    (0.75, [0.97, 0.62, 0.4]),
    (0.9, [1.0, 0.76, 0.38]),
    (1.0, [1.0, 0.86, 0.52]),
];

fn sky_at(x: f32, y: f32) -> [f32; 3] {
    let v = clamp01(y / HZ);
    let mut i = 0;
    while i < STOPS.len() - 2 && v > STOPS[i + 1].0 {
        i += 1;
    }
    let (v0, a) = STOPS[i];
    let (v1, b) = STOPS[i + 1];
    let k = (v - v0) / (v1 - v0);
    let dx = x - SUN_X;
    let dy = y - SUN_Y;
    let d = (dx * dx + dy * dy).sqrt();
    let glow = 0.3 * (-d / 7.0).exp() + 0.22 * (-d / 24.0).exp() + 0.12 * (-dy.abs() / 7.0 - dx.abs() / 90.0).exp();
    [mix(a[0], b[0], k) + glow, mix(a[1], b[1], k) + glow * 0.82, mix(a[2], b[2], k) + glow * 0.48]
}

fn haze_at(x: f32) -> [f32; 3] {
    let c = sky_at(x, HZ - 4.0);
    [c[0] * 0.8, c[1] * 0.72, c[2] * 0.72]
}

fn ridge_s(x: f32) -> f32 {
    59.5 - 12.0 * (-((x - 156.0) / 36.0).powi(2)).exp()
        - 5.0 * (-((x - 102.0) / 20.0).powi(2)).exp()
        - 3.0 * (-((x - 14.0) / 16.0).powi(2)).exp()
}

fn ridge(x: f32) -> f32 {
    ridge_s(x) - 1.8 * fbm_p(x * 0.09, 2.1, 3, 0.0) + 0.9
}

fn back_ridge(x: f32) -> f32 {
    55.5 - 3.0 * fbm_p(x * 0.03, 7.3, 3, 0.0) - 4.0 * (-((x - 60.0) / 30.0).powi(2)).exp()
}

struct Kite {
    x: f32,
    y: f32,
    z: f32,
    h: f32,
    w: f32,
    a_col: [f32; 3],
    b_col: [f32; 3],
    lit_a: [f32; 3],
    lit_b: [f32; 3],
    design: usize,
    tilt: f32,
    amp: f32,
    w1: f32,
    w2: f32,
    p1: f32,
    p2: f32,
    dive: bool,
    cut: f32,
    period: f32,
    drop: f32,
    hand: Option<[f32; 3]>,
    tail: f32,
}

struct Bird {
    x: f32,
    y: f32,
    p: f32,
    circle: bool,
    r: f32,
}

pub struct KiteFestival {
    lut: PaletteLut,
    bg_r: Vec<f32>,
    bg_g: Vec<f32>,
    bg_b: Vec<f32>,
    sk_r: Vec<f32>,
    sk_g: Vec<f32>,
    sk_b: Vec<f32>,
    dep: Vec<f32>,
    flo: Vec<f32>,
    bg_cells: Vec<u8>,
    kites: Vec<Kite>,
    birds: Vec<Bird>,
    r_buf: Vec<f32>,
    g_buf: Vec<f32>,
    b_buf: Vec<f32>,
    f_buf: Vec<f32>,
    dirty: Vec<usize>,
    dirty_stamp: Vec<u32>,
    frame_id: u32,
}

impl KiteFestival {
    pub fn new() -> Self {
        let lut = PaletteLut::new(&PALETTE);
        let mut bg_r = vec![0.0f32; N];
        let mut bg_g = vec![0.0f32; N];
        let mut bg_b = vec![0.0f32; N];
        let mut sk_r = vec![0.0f32; N];
        let mut sk_g = vec![0.0f32; N];
        let mut sk_b = vec![0.0f32; N];
        let mut dep = vec![SKY; N];
        let mut flo = vec![0.02f32; N];

        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..W {
                let k = r * W + x;
                let px = (x as f32 + 0.5) * INV_S;
                let [sr, sg, sb] = sky_at(px, y);
                sk_r[k] = sr;
                sk_g[k] = sg;
                sk_b[k] = sb;
                let mut cr = sr;
                let mut cg = sg;
                let mut cb = sb;
                let dx = px - SUN_X;
                let dy = y - SUN_Y;
                let ds = (dx * dx + dy * dy).sqrt();
                if ds < SUN_R + 0.6 {
                    let a = smooth(SUN_R + 0.6, SUN_R - 0.6, ds);
                    let low = smooth(-SUN_R, SUN_R, dy);
                    cr = mix(cr, 1.2, a);
                    cg = mix(cg, 1.15 - 0.2 * low, a);
                    cb = mix(cb, 1.0 - 0.35 * low, a);
                }
                bg_r[k] = cr;
                bg_g[k] = cg;
                bg_b[k] = cb;
            }
        }

        let put = |bg_r: &mut [f32], bg_g: &mut [f32], bg_b: &mut [f32], dep: &mut [f32], flo: &mut [f32], x: i32, r: i32, c: [f32; 3], d: f32, f: f32| {
            if x < 0 || x >= W as i32 || r < 0 || r >= H as i32 {
                return;
            }
            let k = (r as usize) * W + (x as usize);
            bg_r[k] = c[0];
            bg_g[k] = c[1];
            bg_b[k] = c[2];
            dep[k] = d;
            flo[k] = f;
        };

        for x in 0..W {
            let xf = (x as f32 + 0.5) * INV_S;
            let rt = ridge(xf);
            let bt = back_ridge(xf);
            let slope = ridge(xf + 1.0) - ridge(xf - 1.0);
            let r_start = (rt.min(bt) * SCALE).floor().max(0.0) as usize;
            for r in r_start..H {
                let y = (r as f32 + 0.5) * INV_S;
                let k = r * W + x;
                if y >= rt {
                    let s = clamp01(0.5 - slope * 0.5 + 0.4 * (fbm_p(xf * 0.3, y * 0.3, 3, 0.0) - 0.5));
                    let hz = 0.04 + 0.12 * smooth(rt + 2.0, rt + 14.0, y);
                    let c = [0.11 + 0.06 * s, 0.08 + 0.04 * s, 0.2 + 0.06 * s];
                    put(&mut bg_r, &mut bg_g, &mut bg_b, &mut dep, &mut flo, x as i32, r as i32, [mix(c[0], 0.62, hz), mix(c[1], 0.44, hz), mix(c[2], 0.66, hz)], HILL, 0.0);
                } else if y >= bt {
                    put(&mut bg_r, &mut bg_g, &mut bg_b, &mut dep, &mut flo, x as i32, r as i32, [mix(0.3, sk_r[k], 0.12), mix(0.24, sk_g[k], 0.12), mix(0.46, sk_b[k], 0.12)], BACK, 0.02);
                }
            }
        }

        let fort_col = |lit: f32| [0.08 + 0.9 * lit, 0.06 + 0.5 * lit, 0.16 + 0.22 * lit];
        for x in (112.0 * SCALE) as i32..(197.0 * SCALE) as i32 {
            let px = (x as f32 + 0.5) * INV_S;
            let base = ridge_s(px) + 1.0;
            let wt = base - 3.0;
            for r in ((wt - 1.0) * SCALE).floor() as i32..((base + 2.0) * SCALE).ceil() as i32 {
                let y = (r as f32 + 0.5) * INV_S;
                if y < wt && (px.floor() as i32) % 2 == 1 {
                    continue;
                }
                if y < wt - 1.0 {
                    continue;
                }
                put(&mut bg_r, &mut bg_g, &mut bg_b, &mut dep, &mut flo, x, r, fort_col(if y < wt + 0.5 { 0.6 } else { 0.0 }), HILL + 0.02, 0.04);
            }
        }
        for &bx in &[114, 127, 139, 171, 184, 195] {
            let base = ridge_s(bx as f32) + 1.0;
            for r in ((base - 9.0) * SCALE).floor() as i32..((base + 2.0) * SCALE).ceil() as i32 {
                for x in ((bx as f32 - 3.0) * SCALE).floor() as i32..=((bx as f32 + 3.0) * SCALE).ceil() as i32 {
                    let y = (r as f32 + 0.5) * INV_S;
                    let dx = (x as f32 + 0.5) * INV_S - bx as f32;
                    let top = base - 6.0;
                    let tower = dx.abs() <= 2.4 && y >= top;
                    let dome = (dx / 2.0).powi(2) + ((y - top) / 2.2).powi(2) <= 1.0 && y < top;
                    if tower || dome {
                        put(&mut bg_r, &mut bg_g, &mut bg_b, &mut dep, &mut flo, x, r, fort_col(if dx < -1.2 { 0.6 } else { 0.0 }), HILL + 0.03, 0.04);
                    }
                }
            }
        }
        {
            let top = ridge_s(153.0) - 8.0;
            let end_r = ((ridge_s(153.0) + 2.0) * SCALE).ceil() as i32;
            for r in ((top - 4.0) * SCALE).floor() as i32..end_r {
                for x in (142.0 * SCALE) as i32..(165.0 * SCALE) as i32 {
                    let y = (r as f32 + 0.5) * INV_S;
                    let px = (x as f32 + 0.5) * INV_S;
                    let mut on = y >= top;
                    let mut lit = if px < 144.0 { 0.6 } else if y < top + 1.0 { 0.5 } else { 0.0 };
                    if on && (px - 142.0).floor() as i32 % 3 == 1 && (y - top).floor() as i32 % 3 == 1 && y > top + 1.0 {
                        lit = 0.3;
                    }
                    for &cx in &[145.0f32, 153.5, 162.0] {
                        let dx = px - cx;
                        let dy = y - top;
                        if (dx / 1.7).powi(2) + (dy / 2.2).powi(2) <= 1.0 && dy < 0.0 {
                            on = true;
                            lit = if dx < -0.5 { 0.6 } else { 0.0 };
                        }
                        if dx.abs() < 0.5 && dy < -2.2 && dy > -3.2 {
                            on = true;
                            lit = 0.3;
                        }
                    }
                    if on {
                        put(&mut bg_r, &mut bg_g, &mut bg_b, &mut dep, &mut flo, x, r, fort_col(lit), HILL + 0.04, 0.04);
                    }
                }
            }
        }

        let mut hands: Vec<(f32, f32, f32)> = Vec::new();
        let wall = |bg_r: &mut [f32], bg_g: &mut [f32], bg_b: &mut [f32], dep: &mut [f32], flo: &mut [f32], x: i32, r: i32, c: [f32; 3], light: f32, haze: f32, d: f32| {
            let hz = haze_at((x as f32 + 0.5) * INV_S);
            put(bg_r, bg_g, bg_b, dep, flo, x, r, [mix(c[0] * light, hz[0], haze), mix(c[1] * light, hz[1], haze), mix(c[2] * light, hz[2], haze)], d, 0.04);
        };

        // Hawa Mahal
        let hawa_mahal = |bg_r: &mut [f32], bg_g: &mut [f32], bg_b: &mut [f32], dep: &mut [f32], flo: &mut [f32], cx: i32, base: i32, d: f32| {
            let spans = [17i32, 17, 15, 11, 6];
            let pink = [0.95, 0.5, 0.42];
            let trim = [1.0, 0.86, 0.74];
            for (tier, &hw) in spans.iter().enumerate() {
                let t_top = base - 4 * (tier as i32 + 1);
                let up = if tier + 1 < spans.len() { spans[tier + 1] } else { -1 };
                let x0 = ((cx - hw) as f32 * SCALE).floor() as i32;
                let x1 = ((cx + hw) as f32 * SCALE).ceil() as i32;
                let r0 = ((t_top - 1) as f32 * SCALE).floor() as i32;
                let r1 = ((t_top + 4) as f32 * SCALE).ceil() as i32;
                for x in x0..x1 {
                    let px = (x as f32 + 0.5) * INV_S;
                    let lx = (px - (cx - hw) as f32).floor() as i32;
                    for r in r0..r1 {
                        let y = (r as f32 + 0.5) * INV_S;
                        let tr = y - t_top as f32;
                        if tr >= -1.0 && tr < 0.0 {
                            if (px - cx as f32).abs() > up as f32 && lx % 3 == 1 {
                                wall(bg_r, bg_g, bg_b, dep, flo, x, r, trim, 0.9, 0.1, d);
                            }
                        } else if tr >= 0.0 && tr < 4.0 {
                            let tri = tr.floor() as i32;
                            if tri == 0 {
                                wall(bg_r, bg_g, bg_b, dep, flo, x, r, trim, 1.0, 0.1, d);
                            } else if tri == 3 {
                                wall(bg_r, bg_g, bg_b, dep, flo, x, r, pink, 0.26, 0.1, d);
                            } else if lx % 2 == 1 {
                                wall(bg_r, bg_g, bg_b, dep, flo, x, r, trim, if tri == 1 { 1.0 } else { 0.8 }, 0.1, d);
                            } else {
                                wall(bg_r, bg_g, bg_b, dep, flo, x, r, pink, 0.3, 0.1, d);
                            }
                        }
                    }
                }
            }
            let ct = base - 4 * spans.len() as i32;
            for r in ((ct - 5) as f32 * SCALE).floor() as i32..(ct as f32 * SCALE).ceil() as i32 {
                let y = (r as f32 + 0.5) * INV_S;
                for x in ((cx - 4) as f32 * SCALE).floor() as i32..((cx + 4) as f32 * SCALE).ceil() as i32 {
                    let px = (x as f32 + 0.5) * INV_S;
                    if y < (ct - 4) as f32 {
                        if (px - cx as f32).abs() < 0.5 {
                            wall(bg_r, bg_g, bg_b, dep, flo, x, r, trim, 0.9, 0.1, d);
                        }
                    } else if y < ct as f32 && (px - cx as f32).abs() <= (y - (ct - 4) as f32) * 1.2 + 0.6 {
                        let is_base = y >= (ct - 1) as f32;
                        wall(bg_r, bg_g, bg_b, dep, flo, x, r, if is_base { trim } else { pink }, if is_base { 1.0 } else { 0.7 }, 0.1, d);
                    }
                }
            }
        };

        for (li, l) in LAYERS.iter().enumerate() {
            if li == 4 {
                hawa_mahal(&mut bg_r, &mut bg_g, &mut bg_b, &mut dep, &mut flo, 108, 93, 0.8);
            }
            let rp = [1i32, 1, 2, 2, 3][li];
            let mut x0 = -2 - (hash(li as i32, 99) * 6.0).floor() as i32;
            let mut bi = 0i32;
            while x0 < 202 {
                let s = li as i32 * 1000 + bi;
                let w = (l.wmin + hash(s, 1) * (l.wmax - l.wmin)).round() as i32;
                let h = (l.hmin + hash(s, 2) * (l.hmax - l.hmin)).round() as i32;
                let top = l.base - h;
                let pick = hash(s, 3);
                let pc = PLASTER[if pick < 0.6 { 0 } else if pick < 0.85 { 1 } else if pick < 0.95 { 2 } else { 3 }];
                let tone = 0.92 + 0.12 * hash(s, 5);
                let roof = [mix(pc[0], 1.0, 0.3) * tone, mix(pc[1], 0.84, 0.3) * tone, mix(pc[2], 0.72, 0.3) * tone];
                let face = [pc[0] * tone, pc[1] * tone, pc[2] * tone];
                let kangura = li >= 1 && hash(s, 4) < 0.65;
                let px = if li <= 2 { 3 } else { 4 };
                let py = if li <= 2 { 4 } else { 5 };
                let ww = if li == 4 { 2 } else { 1 };
                let wh = if li >= 3 { 3 } else { 2 };
                let r_start = ((top - if kangura { if li == 4 { 2 } else { 1 } } else { 0 }).max(0) as f32 * SCALE).floor() as i32;
                let px0 = (x0.max(0) as f32 * SCALE).floor() as i32;
                let px1 = ((x0 + w).min(200) as f32 * SCALE).ceil().min(W as f32) as i32;
                for r in r_start..H as i32 {
                    let y = (r as f32 + 0.5) * INV_S;
                    let ly_f = y - top as f32;
                    let ly = ly_f.floor() as i32;
                    let fy = ly - rp;
                    for x in px0..px1 {
                        let cx_f = (x as f32 + 0.5) * INV_S;
                        let lx = (cx_f - x0 as f32).floor() as i32;
                        let mut light = 0.72f32;
                        let mut c = face;
                        if lx >= w - 1 && li >= 1 && ly >= 0 {
                            wall(&mut bg_r, &mut bg_g, &mut bg_b, &mut dep, &mut flo, x, r, face, 0.12, l.haze * 0.5, l.d);
                            continue;
                        }
                        if ly < 0 {
                            let skip = if li == 4 { lx % 4 >= 2 } else if li == 3 { lx % 3 == 2 } else { lx % 2 == 1 };
                            if skip {
                                continue;
                            }
                            light = 1.1;
                        } else if fy < 0 {
                            c = roof;
                            light = (if ly == 0 { 1.05 } else { 0.85 }) - 0.05 * li as f32;
                        } else if fy < 1 {
                            light = if li < 2 { 0.8 } else { 1.25 };
                        } else if fy < 2 {
                            light *= 0.5;
                        } else {
                            if lx < 1 && li >= 2 {
                                light *= 1.3;
                            } else if lx >= w - 2 {
                                light *= 0.6;
                            }
                            light *= 1.0 - 0.8 * smooth(2.0, 9.0, fy as f32);
                            if li >= 3 && lx >= 1 && lx < w - 1 && fy >= 3 && (lx - 1) % px < ww && (fy - 3) % py < wh
                                && hash(s * 7 + (lx - 1) / px, (fy - 3) / py) > 0.5
                            {
                                light *= 0.35;
                            }
                        }
                        let extra = if fy < 1 { 0.25 * (-(cx_f - SUN_X).abs() / 45.0).exp() } else { 0.0 };
                        wall(&mut bg_r, &mut bg_g, &mut bg_b, &mut dep, &mut flo, x, r, c, light + extra, l.haze, l.d);
                        if fy >= 2 && x >= 0 && r >= 0 {
                            flo[(r as usize) * W + (x as usize)] = 0.0;
                        }
                    }
                }
                if li >= 2 && w >= 7 && hash(s, 12) < 0.4 {
                    let mw = li as i32 + 1;
                    let mh = li as i32;
                    let mx = x0 + 1 + (hash(s, 14) * (w - mw - 2) as f32).floor() as i32;
                    for r in ((top - mh) as f32 * SCALE).floor() as i32..(top as f32 * SCALE).ceil() as i32 {
                        let ly = ((r as f32 + 0.5) * INV_S).floor() as i32;
                        for x in (mx as f32 * SCALE).floor() as i32..((mx + mw) as f32 * SCALE).ceil() as i32 {
                            let lx = ((x as f32 + 0.5) * INV_S).floor() as i32;
                            wall(&mut bg_r, &mut bg_g, &mut bg_b, &mut dep, &mut flo, x, r, roof, if ly == top - mh { 1.1 } else if lx == mx { 0.6 } else { 0.42 }, l.haze, l.d);
                        }
                    }
                }
                if li >= 2 && w >= 6 && hash(s, 13) < 0.45 {
                    let tw = if li == 4 { 3 } else { 2 };
                    let th = li as i32 - 1;
                    let tx = x0 + w - tw - 1 - (hash(s, 15) * 3.0).floor() as i32;
                    for r in ((top - th) as f32 * SCALE).floor() as i32..(top as f32 * SCALE).ceil() as i32 {
                        for x in (tx as f32 * SCALE).floor() as i32..((tx + tw) as f32 * SCALE).ceil() as i32 {
                            put(&mut bg_r, &mut bg_g, &mut bg_b, &mut dep, &mut flo, x, r, [0.1, 0.08, 0.12], l.d, 0.02);
                        }
                    }
                }
                if li >= 1 && w >= 5 && hash(s, 6) < l.chh {
                    let cw = [0.0f32, 3.0, 4.0, 6.0, 8.0][li];
                    let cx = x0 as f32 + w as f32 * (0.25 + 0.5 * hash(s, 7));
                    let ch = (cw * 0.75).round().max(1.0);
                    let rr = cw / 2.0 + 0.3;
                    let slab = top as f32 - ch - 1.0;
                    for r in ((slab - rr * 1.1 - 2.0) * SCALE).floor() as i32..(top as f32 * SCALE).ceil() as i32 {
                        for x in ((cx - rr - 1.0) * SCALE).floor() as i32..=((cx + rr + 1.0) * SCALE).ceil() as i32 {
                            let y = (r as f32 + 0.5) * INV_S;
                            let px_f = (x as f32 + 0.5) * INV_S;
                            let dx = px_f - cx;
                            let mut light = -1.0f32;
                            if y >= top as f32 - ch && dx.abs() <= cw / 2.0 {
                                light = if dx.abs() > cw / 2.0 - 1.0 || cw < 3.0 { 0.75 } else { 0.12 };
                            } else if y >= slab && y < top as f32 - ch && dx.abs() <= cw / 2.0 + 0.7 {
                                light = 1.15;
                            } else if y < slab && (dx / rr).powi(2) + ((y - slab) / (rr * 0.95)).powi(2) <= 1.0 {
                                light = 0.6 + 0.5 * clamp01(-dx / rr + 0.3);
                            } else if y < slab && dx.abs() < 0.5 && y > slab - rr * 0.95 - 1.1 {
                                light = 0.9;
                            }
                            if light < 0.0 || x < 0 || x >= W as i32 || r < 0 {
                                continue;
                            }
                            let hz = haze_at(px_f);
                            let c = [light, 0.84 * light, 0.72 * light];
                            put(&mut bg_r, &mut bg_g, &mut bg_b, &mut dep, &mut flo, x, r, [mix(c[0], hz[0], l.haze), mix(c[1], hz[1], l.haze), mix(c[2], hz[2], l.haze)], l.d, 0.04);
                        }
                    }
                }
                if l.size >= 2 && w >= 5 {
                    let n = if li == 4 && w > 20 { 2 } else { 1 };
                    for j in 0..n {
                        if hash(s, 40 + j) > l.fig {
                            continue;
                        }
                        let fx = (x0 as f32 + 2.0 + (j as f32 + hash(s, 42 + j)) / n as f32 * (w - 4) as f32).round() as i32;
                        if fx < 3 || fx > 197 {
                            continue;
                        }
                        let fs = s * 3 + j;
                        let cloth = CLOTH[(hash(fs, 31) * CLOTH.len() as f32).floor() as usize];
                        let skin = [0.32, 0.18, 0.16];
                        let legs = if hash(fs, 32) < 0.5 { [0.92, 0.9, 0.86] } else { [0.3, 0.18, 0.24] };
                        let rtop = top + rp;
                        let mut put_fig = |ox: i32, oy: i32, c: [f32; 3]| {
                            let x0p = ((fx + ox) as f32 * SCALE).floor() as i32;
                            let x1p = ((fx + ox + 1) as f32 * SCALE).floor() as i32;
                            let r0p = ((rtop + oy) as f32 * SCALE).floor() as i32;
                            let r1p = ((rtop + oy + 1) as f32 * SCALE).floor() as i32;
                            for rr in r0p..=r1p {
                                for xx in x0p..=x1p {
                                    put(&mut bg_r, &mut bg_g, &mut bg_b, &mut dep, &mut flo, xx, rr, c, l.d + 0.01, 0.1);
                                }
                            }
                        };
                        let hand_off: (f32, f32) = if l.size == 2 {
                            for &(ox, oy, c) in &[(0, -3, skin), (0, -2, cloth), (0, -1, legs), (-1, -3, cloth)] {
                                put_fig(ox, oy, c);
                            }
                            (-1.0, -4.0)
                        } else if l.size == 3 {
                            for &(ox, oy, c) in &[
                                (0, -5, skin), (0, -4, cloth), (0, -3, cloth), (1, -4, cloth),
                                (0, -2, legs), (0, -1, legs), (-1, -5, cloth), (-2, -6, skin),
                            ] {
                                put_fig(ox, oy, c);
                            }
                            (-2.0, -6.5)
                        } else {
                            for &(ox, oy, c) in &[
                                (0, -8, skin), (1, -8, skin), (0, -7, skin), (1, -7, skin),
                                (0, -6, cloth), (1, -6, cloth), (0, -5, cloth), (1, -5, cloth),
                                (0, -4, cloth), (1, -4, cloth), (0, -3, cloth), (1, -3, cloth),
                                (2, -5, cloth), (2, -4, cloth),
                                (0, -2, legs), (0, -1, legs), (1, -2, legs), (1, -1, legs),
                                (-1, -6, cloth), (-2, -7, cloth), (-3, -8, skin),
                            ] {
                                put_fig(ox, oy, c);
                            }
                            (-3.0, -8.5)
                        };
                        hands.push((fx as f32 + hand_off.0 + 0.5, rtop as f32 + hand_off.1, l.d + 0.01));
                    }
                }
                x0 += w;
                bi += 1;
            }
        }

        let make_kite = |seed: i32, x: f32, y: f32, z: f32| -> Kite {
            let a = (hash(seed, 1) * PAPER.len() as f32).floor() as usize;
            let mut b = (hash(seed, 2) * PAPER.len() as f32).floor() as usize;
            if b == a {
                b = (b + 3) % PAPER.len();
            }
            let h = 1.8 + 6.4 * z.powf(1.5);
            Kite {
                x,
                y,
                z,
                h,
                w: h * (0.8 + 0.08 * hash(seed, 3)),
                a_col: PAPER[a],
                b_col: PAPER[b],
                lit_a: [0.0; 3],
                lit_b: [0.0; 3],
                design: (hash(seed, 4) * 6.0).floor() as usize,
                tilt: -0.12 + 0.24 * hash(seed, 5),
                amp: 0.4 + 1.6 * z,
                w1: 0.5 + 0.7 * hash(seed, 6),
                w2: 0.7 + 0.9 * hash(seed, 7),
                p1: hash(seed, 8) * 6.28,
                p2: hash(seed, 9) * 6.28,
                dive: hash(seed, 10) < 0.12,
                cut: 0.0,
                period: 0.0,
                drop: 0.0,
                hand: None,
                tail: if z > 0.55 && hash(seed, 11) < 0.6 { 14.0 + 26.0 * z } else { 0.0 },
            }
        };

        let mut kites: Vec<Kite> = Vec::new();
        let room = |kites: &[Kite], x: f32, y: f32, z: f32| -> bool {
            let h = 1.8 + 6.4 * z.powf(1.5);
            if (x - SUN_X).hypot(y - SUN_Y) < SUN_R + h + 3.0 {
                return false;
            }
            if y > ridge_s(x) - h - 2.0 || y < h - 2.0 {
                return false;
            }
            for k in kites {
                if (k.x - x).hypot((k.y - y) * 0.8) < (k.h + h) * 1.05 + 4.0 {
                    return false;
                }
            }
            true
        };

        let hero: [(f32, f32, f32, usize, usize, usize); 6] = [
            (30.0, 15.0, 1.08, 0, 2, 2),
            (152.0, 12.0, 0.98, 3, 9, 1),
            (96.0, 28.0, 0.8, 5, 2, 0),
            (182.0, 40.0, 0.86, 6, 9, 5),
            (74.0, 8.0, 0.72, 2, 8, 3),
            (124.0, 34.0, 0.62, 1, 4, 1),
        ];
        for (i, &(x, y, z, a, b, design)) in hero.iter().enumerate() {
            let mut k = make_kite(900 + i as i32, x, y, z);
            k.a_col = PAPER[a];
            k.b_col = PAPER[b];
            k.design = design;
            k.dive = i == 2;
            kites.push(k);
        }
        for (i, &(hx, hy, hd)) in hands.iter().enumerate() {
            let ii = i as i32;
            let z = 0.2 + 0.55 * hd + (hash(ii, 51) - 0.5) * 0.2;
            let alt = 14.0 + hash(ii, 52) * 46.0;
            let x = hx - (6.0 + hash(ii, 53) * 34.0) * (0.5 + z);
            let y = (hy - 10.0).min(HZ - 2.0 - alt * (0.3 + 0.75 * z));
            if !room(&kites, x, y, z) {
                continue;
            }
            let mut k = make_kite(500 + ii, x, y, z);
            k.hand = Some([hx, hy, hd]);
            kites.push(k);
        }
        for i in 0..2000 {
            if kites.len() >= 66 {
                break;
            }
            let ii = i as i32;
            let z = 0.04 + 0.7 * hash(ii, 61).powf(1.6);
            let alt = 6.0 + hash(ii, 62) * 72.0;
            let y = HZ - 3.0 - alt * (0.3 + 0.8 * z);
            let x = 2.0 + hash(ii, 63) * 196.0;
            if room(&kites, x, y, z) {
                kites.push(make_kite(ii, x, y, z));
            }
        }
        for i in 0..6 {
            let ii = i as i32;
            let mut k = make_kite(1200 + ii, 15.0 + ii as f32 * 33.0 + hash(ii, 71) * 14.0, 0.0, 0.45 + 0.35 * hash(ii, 72));
            k.cut = 1.2 + hash(ii, 73) * 1.6;
            k.period = 13.0 + hash(ii, 74) * 7.0;
            k.drop = hash(ii, 75);
            k.tail = 14.0;
            kites.push(k);
        }
        kites.sort_by(|a, b| a.z.partial_cmp(&b.z).unwrap_or(std::cmp::Ordering::Equal));
        for k in &mut kites {
            let d = (k.x - SUN_X).hypot(k.y - SUN_Y);
            let g = (-d / 22.0).exp();
            let f = |c: [f32; 3]| -> [f32; 3] {
                [c[0] * (0.8 + 0.3 * g) + 0.3 * g, c[1] * (0.8 + 0.3 * g) + 0.24 * g, c[2] * (0.8 + 0.3 * g) + 0.1 * g]
            };
            k.lit_a = f(k.a_col);
            k.lit_b = f(k.b_col);
        }

        let mut birds = Vec::with_capacity(12);
        for i in 0..12 {
            let ii = i as i32;
            birds.push(Bird {
                x: i as f32 * 5.0 + hash(ii, 81) * 6.0,
                y: 33.0 + hash(ii, 82) * 9.0 + (i % 3) as f32 * 2.0,
                p: hash(ii, 84) * 6.28,
                circle: i >= 9,
                r: 8.0 + hash(ii, 85) * 9.0,
            });
        }

        let mut bg_cells = vec![0u8; N * 4];
        for r in 0..H {
            let bayer_row = (r & 3) * 4;
            for x in 0..W {
                let k = r * W + x;
                let cr = bg_r[k];
                let cg = bg_g[k];
                let cb = bg_b[k];
                let floor = flo[k];
                let peak = cr.max(cg).max(cb).max(1e-4);
                let level = clamp01(floor + (1.0 - floor) * fast_pow085(peak) * 0.95);
                let dither = BAYER[bayer_row + (x & 3)];
                write_halftone_cell_peak(&mut bg_cells, k, cr, cg, cb, peak, level, dither, &lut);
            }
        }

        let r_buf = bg_r.clone();
        let g_buf = bg_g.clone();
        let b_buf = bg_b.clone();
        let f_buf = flo.clone();

        Self {
            lut,
            bg_r,
            bg_g,
            bg_b,
            sk_r,
            sk_g,
            sk_b,
            dep,
            flo,
            bg_cells,
            kites,
            birds,
            r_buf,
            g_buf,
            b_buf,
            f_buf,
            dirty: Vec::with_capacity(4096),
            dirty_stamp: vec![0u32; N],
            frame_id: 1,
        }
    }

    #[inline(always)]
    fn mark_dirty(&mut self, k: usize) {
        if self.dirty_stamp[k] != self.frame_id {
            self.dirty_stamp[k] = self.frame_id;
            self.dirty.push(k);
        }
    }

    #[inline(always)]
    fn blend(&mut self, k: usize, c0: f32, c1: f32, c2: f32, a: f32) {
        self.mark_dirty(k);
        self.r_buf[k] += (c0 - self.r_buf[k]) * a;
        self.g_buf[k] += (c1 - self.g_buf[k]) * a;
        self.b_buf[k] += (c2 - self.b_buf[k]) * a;
    }

    fn draw_string(&mut self, x0: f32, y0: f32, d0: f32, x1: f32, y1: f32, d1: f32, fade_out: bool, z: f32) {
        let len = (x1 - x0).hypot(y1 - y0);
        let n = (len * 1.4 * SCALE).ceil() as i32;
        if n <= 0 {
            return;
        }
        let sag = 0.07 * len;
        let mut last: isize = -1;
        for i in 0..=n {
            let s = i as f32 / n as f32;
            let x = mix(x0, x1, s);
            let y = mix(y0, y1, s) + sag * 4.0 * s * (1.0 - s);
            let ix = (x * SCALE).floor() as i32;
            let iy = (y * SCALE).floor() as i32;
            if ix < 0 || ix >= W as i32 || iy < 0 || iy >= H as i32 {
                continue;
            }
            let k = (iy as usize) * W + (ix as usize);
            if k as isize == last {
                continue;
            }
            last = k as isize;
            if self.dep[k] >= mix(d0, d1, s) {
                continue;
            }
            let seen = if fade_out {
                1.0 - s
            } else {
                smooth(0.15, 0.03, s).max(smooth(0.5, 0.8, s))
            };
            let a = (0.3 + 0.3 * z) * seen;
            if a < 0.05 {
                continue;
            }
            self.mark_dirty(k);
            self.r_buf[k] *= 1.0 - a;
            self.g_buf[k] *= 1.0 - a;
            self.b_buf[k] *= 1.0 - a;
            self.f_buf[k] = self.f_buf[k].min(0.04);
        }
    }

    fn draw_kite(&mut self, ki: usize, cx: f32, cy: f32, ang: f32, fl: f32, t: f32) {
        let h = self.kites[ki].h;
        let w = self.kites[ki].w;
        let z = self.kites[ki].z;
        let design = self.kites[ki].design;
        let p1 = self.kites[ki].p1;
        let a_col = self.kites[ki].lit_a;
        let b_col = self.kites[ki].lit_b;
        let hz = (1.0 - z.min(1.0)).powf(1.4) * 0.25;

        if h < 1.7 {
            let ix = (cx * SCALE).floor() as i32;
            let iy = (cy * SCALE).floor() as i32;
            if ix < 0 || ix >= W as i32 || iy < 0 || iy >= H as i32 - 1 {
                return;
            }
            let k = (iy as usize) * W + (ix as usize);
            if self.dep[k] < z {
                self.blend(k, mix(a_col[0], self.sk_r[k], hz), mix(a_col[1], self.sk_g[k], hz), mix(a_col[2], self.sk_b[k], hz), 1.0);
                self.f_buf[k] = 0.3;
            }
            if h > 1.3 && self.dep[k + W] < z {
                self.blend(k + W, b_col[0], b_col[1], b_col[2], 0.4);
            }
            return;
        }
        let ca = fast_cos(ang);
        let sa = fast_sin(ang);
        let tri = if h > 1.8 { 0.26 * h + 0.5 } else { 0.0 };
        let tl = if h > 5.5 { h * 0.55 } else { 0.0 };
        let rad = ((h + tri + tl).max(w) + 1.5).ceil();
        let big = h >= 2.6;
        let edge = (w * fl).min(h).max(0.7);
        let r0 = ((cy - rad) * SCALE).floor().max(0.0) as usize;
        let r1 = ((cy + rad) * SCALE).ceil().min((H - 1) as f32) as usize;
        let x0 = ((cx - rad) * SCALE).floor().max(0.0) as usize;
        let x1 = ((cx + rad) * SCALE).ceil().min((W - 1) as f32) as usize;

        for r in r0..=r1 {
            for x in x0..=x1 {
                let k = r * W + x;
                if self.dep[k] >= z {
                    continue;
                }
                let dx = (x as f32 + 0.5) * INV_S - cx;
                let dy = (r as f32 + 0.5) * INV_S - cy;
                let u = (dx * ca + dy * sa) / fl;
                let v = -dx * sa + dy * ca;
                let q = u.abs() / w + v.abs() / if v < 0.0 { h * 0.92 } else { h };
                if q <= 1.0 + 0.3 / edge {
                    let two = match design {
                        0 => v < -0.38 * h,
                        1 => u > 0.0,
                        2 => u * u + (v + 0.05 * h).powi(2) < (0.36 * w).powi(2),
                        3 => v.abs() < 0.2 * h,
                        4 => v > 0.0,
                        _ => q > 0.72,
                    };
                    let c = if two { b_col } else { a_col };
                    let mut s = 1.0f32;
                    if big {
                        if u.abs() < 0.4 && v > -h * 0.9 {
                            s = 0.72;
                        }
                        let bow = -0.15 * h + 0.32 * h * (u / w).powi(2);
                        if h >= 4.0 && (v - bow).abs() < 0.42 {
                            s = s.min(0.76);
                        }
                    }
                    self.blend(k, mix(c[0] * s, self.sk_r[k], hz), mix(c[1] * s, self.sk_g[k], hz), mix(c[2] * s, self.sk_b[k], hz), 1.0);
                    self.f_buf[k] = 0.24;
                    continue;
                }
                let tv = v - h;
                let mut tc = false;
                if tri > 0.0 && tv > -0.3 && tv < tri && (u * fl).abs() <= 0.35 + tv * 0.75 {
                    tc = true;
                } else if tl > 0.0 && tv > 0.0 && tv < tri + tl {
                    for &side in &[-1.0f32, 1.0] {
                        let uc = side * (0.3 + tv * 0.18) + 0.6 * (tv * 0.6 - t * 7.0 + p1 + side).sin();
                        if (u * fl - uc).abs() < 0.45 {
                            tc = true;
                        }
                    }
                }
                if tc {
                    self.blend(k, mix(b_col[0], self.sk_r[k], hz), mix(b_col[1], self.sk_g[k], hz), mix(b_col[2], self.sk_b[k], hz), 1.0);
                    self.f_buf[k] = 0.24;
                }
            }
        }
    }

    pub fn render(&mut self, t: f32, cells: &mut [u8]) {
        self.frame_id = self.frame_id.wrapping_add(1);
        if self.frame_id == 0 {
            self.dirty_stamp.fill(0);
            self.frame_id = 1;
        }
        cells.copy_from_slice(&self.bg_cells);

        let mut bird_drawn = false;
        for i in 0..self.kites.len() {
            let z = self.kites[i].z;
            if !bird_drawn && z > 0.6 {
                bird_drawn = true;
                for bi in 0..self.birds.len() {
                    let b = &self.birds[bi];
                    let (bx, by, cells_arr): (f32, f32, &[(i32, i32)]) = if b.circle {
                        let a = t * 0.3 + b.p;
                        let tip = if fast_sin(a) > 0.0 { 1 } else { 0 };
                        let cx = 152.0 + b.r * 1.8 * fast_cos(a);
                        let cy = 24.0 + b.r * 0.5 * fast_sin(a);
                        if tip == 1 {
                            (cx, cy, &[(0, 0), (-1, 0), (1, 0), (-2, 0), (2, 0), (-3, 1), (3, 0), (0, 1)])
                        } else {
                            (cx, cy, &[(0, 0), (-1, 0), (1, 0), (-2, 0), (2, 0), (-3, 0), (3, 1), (0, 1)])
                        }
                    } else {
                        let cx = (b.x + 75.0 + t * 4.5).rem_euclid(280.0) - 50.0;
                        let cy = b.y + 1.2 * fast_sin(t * 0.8 + b.p);
                        let flap = fast_sin(t * 10.0 + b.p);
                        if flap > 0.3 {
                            (cx, cy, &[(0, 0), (-1, 0), (1, 0), (-2, -1), (2, -1)])
                        } else if flap < -0.3 {
                            (cx, cy, &[(0, 0), (-1, 0), (1, 0), (-2, 1), (2, 1)])
                        } else {
                            (cx, cy, &[(0, 0), (-1, 0), (1, 0), (-2, 0), (2, 0)])
                        }
                    };
                    let ix = (bx * SCALE).floor() as i32;
                    let iy = (by * SCALE).floor() as i32;
                    for &(ox, oy) in cells_arr {
                        let x = ix + ox;
                        let y = iy + oy;
                        if x < 0 || x >= W as i32 || y < 0 || y >= H as i32 {
                            continue;
                        }
                        let k = (y as usize) * W + (x as usize);
                        if self.dep[k] >= 0.6 {
                            continue;
                        }
                        self.blend(k, 0.07, 0.05, 0.1, 1.0);
                        self.f_buf[k] = 0.0;
                    }
                }
            }

            let k_cut = self.kites[i].cut;
            let k_period = self.kites[i].period;
            let k_drop = self.kites[i].drop;
            let k_x = self.kites[i].x;
            let k_y = self.kites[i].y;
            let k_p1 = self.kites[i].p1;
            let k_p2 = self.kites[i].p2;
            let k_amp = self.kites[i].amp;
            let k_w1 = self.kites[i].w1;
            let k_w2 = self.kites[i].w2;
            let k_tilt = self.kites[i].tilt;
            let k_dive = self.kites[i].dive;
            let k_hand = self.kites[i].hand;
            let k_tail = self.kites[i].tail;

            let (cx, cy, ang, fl) = if k_cut != 0.0 {
                let ph = (t / k_period + k_drop).rem_euclid(1.0);
                let cx = k_x + 10.0 * fast_sin(ph * 7.0 + k_p1) - ph * 26.0;
                let cy = -14.0 + ph * 96.0;
                let ang = t * k_cut + k_p2;
                let fl = fast_cos(t * k_cut * 0.7 + k_p1).abs().max(0.22);
                self.draw_string(cx, cy, z, cx + 9.0 + 3.0 * fast_sin(t * 3.0 + k_p1), cy - 14.0, z, true, z);
                (cx, cy, ang, fl)
            } else {
                let sw = fast_sin(t * k_w1 + k_p1);
                let sw2 = fast_sin(t * k_w2 + k_p2);
                let mut cx = k_x + k_amp * sw;
                let mut cy = k_y + 0.6 * k_amp * sw2;
                let mut ang = k_tilt + 0.2 * fast_sin(t * k_w1 * 1.3 + k_p1 + 1.0);
                if k_dive {
                    let a = t * 0.9 + k_p2;
                    cx += (2.0 + 4.0 * z) * fast_sin(a);
                    cy += (1.2 + 2.5 * z) * fast_sin(2.0 * a);
                    ang += 0.45 * fast_cos(a);
                }
                if let Some([hx, hy, hd]) = k_hand {
                    self.draw_string(hx, hy, hd, cx, cy, z, false, z);
                } else if k_tail > 0.0 {
                    self.draw_string(cx, cy, z, cx + k_tail * 0.42, cy + k_tail, z, true, z);
                }
                (cx, cy, ang, 1.0f32)
            };
            self.draw_kite(i, cx, cy, ang, fl, t);
        }

        for &k in &self.dirty {
            let r = k / W;
            let x = k - r * W;
            let cr = self.r_buf[k];
            let cg = self.g_buf[k];
            let cb = self.b_buf[k];
            let floor = self.f_buf[k];
            let peak = cr.max(cg).max(cb).max(1e-4);
            let level = clamp01(floor + (1.0 - floor) * fast_pow085(peak) * 0.95);
            let dither = BAYER[(r & 3) * 4 + (x & 3)];
            write_halftone_cell_peak(cells, k, cr, cg, cb, peak, level, dither, &self.lut);
            self.r_buf[k] = self.bg_r[k];
            self.g_buf[k] = self.bg_g[k];
            self.b_buf[k] = self.bg_b[k];
            self.f_buf[k] = self.flo[k];
        }
        self.dirty.clear();
    }
}
