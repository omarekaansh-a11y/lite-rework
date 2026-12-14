use super::common::{
    clamp01, fast_exp, fast_sin, fbm, fbm_wrap, hash, mix, noise, smooth, write_halftone_fast,
    PaletteLut, PowLut, H, INV_S, N, SCALE, W,
};

const LOG_W: f32 = 200.0;
const LOG_H: f32 = 100.0;
const MOON_X: f32 = 152.0;
const MOON_Y: f32 = 15.0;
const MOON_R: f32 = 7.0;
const ROOF_F: f32 = 42.0;
const LAMP_Y: f32 = 47.0;
const SPEED: f32 = 7.0;
const LEN: f32 = 156.0;
const MOUTH: f32 = 185.0;
const PERIOD: f32 = MOUTH + LEN + 40.0;

const CW: usize = 600;
const CH: usize = 60;

const SKY: u8 = 0;
const FAR: u8 = 1;
const STONE: u8 = 2;
const CAP: u8 = 3;
const FRONT: u8 = 4;
const RIVER: u8 = 5;
const PANE: u8 = 6;
const MOUTH_K: u8 = 7;

const PALETTE: [u32; 31] = [
    0x0c1428, 0x121d38, 0x19284a, 0x22345e, 0x2d4374, 0x3b548a, 0x4d68a0, 0x6480b4,
    0x7f99c6, 0x9db3d6, 0xbccde4, 0xd9e4f1, 0xf1f5fb,
    0xffe7b0, 0xffc56e, 0xf29a3c, 0xb8642a, 0x6e3a22,
    0x3e1420, 0x6a1e26, 0x9a2c2e, 0xff4a3d,
    0x0b1a1e, 0x11262a, 0x1a3436, 0x26474a,
    0x1e2230, 0x2c3242, 0x3e4658, 0x586276, 0x7c8698,
];

#[inline]
fn ground_y(x: f32) -> f32 {
    (80.0 + 8.0 * smooth(0.0, 48.0, x))
        .min(88.0 - 39.0 * smooth(104.0, 172.0, x) - 30.0 * smooth(170.0, 200.0, x))
        + 1.6 * (fbm(x * 0.09, 2.3, 3) - 0.5)
}

#[inline]
fn ridge_y(x: f32) -> f32 {
    let d1 = (x - 52.0) / 30.0;
    let d2 = (x - 118.0) / 16.0;
    let d3 = (x - 178.0) / 22.0;
    34.0 - 18.0 * (-d1 * d1).exp() - 9.0 * (-d2 * d2).exp() - 5.0 * (-d3 * d3).exp()
        + 7.0 * (fbm(x * 0.06, 0.5, 4) - 0.5)
        + 2.5 * (fbm(x * 0.3, 4.5, 2) - 0.5)
}

#[inline]
fn woods_y(x: f32) -> f32 {
    76.0 + 6.0 * (fbm(x * 0.04, 7.1, 3) - 0.5) - 6.0 * smooth(40.0, 0.0, x) - 6.0 * smooth(110.0, 160.0, x)
}

#[inline]
fn river_y(x: f32) -> f32 {
    93.5 + 1.8 * (x * 0.045 + 0.6).sin() + 0.8 * (x * 0.13).sin()
}

#[inline]
fn river_w(x: f32) -> f32 {
    2.4 + 0.8 * (x * 0.07 + 2.0).sin()
}

#[inline(always)]
fn pine(px: f32, y: f32, cx: f32, base: f32, h: f32, w: f32) -> u8 {
    let dy = y - (base - h);
    if dy < 0.0 || dy > h {
        return 0;
    }
    let dx = px - cx;
    if dy > h - 1.5 {
        return if dx.abs() < 0.6 { 1 } else { 0 };
    }
    let tiers = (h / 4.0).round().max(2.0);
    let tier = (dy / (h - 1.5)) * tiers;
    let local = tier - tier.floor();
    let hw = w * ((tier.floor() + 0.35 + 0.65 * local) / tiers) + 0.35;
    if dx.abs() > hw {
        return 0;
    }
    let top = local < 0.3 && dx.abs() > hw * 0.35;
    let lee = dx > hw * 0.45 && hash((px * SCALE) as i32 * 3 + 1, (y * SCALE) as i32 * 7) > 0.45;
    if top || lee || dy < 1.2 {
        2
    } else {
        1
    }
}

#[inline(always)]
fn relief(x: f32, y: f32) -> f32 {
    let n = fbm(x * 0.05 + y * 0.03, y * 0.11, 4);
    1.0 - (2.0 * n - 1.0).abs()
}

#[inline]
fn windows(u: f32) -> f32 {
    if u < 0.0 || u >= LEN {
        return 0.0;
    }
    if u < 26.0 {
        return if u > 8.0 && u < 12.0 { 0.4 } else { 0.0 };
    }
    let c = (u - 28.0) % 26.0;
    if u >= 28.0 && c >= 2.0 && c < 22.0 {
        1.0
    } else {
        0.0
    }
}

struct SnowSeed {
    x0: f32,
    y0: f32,
    ph: f32,
    sp: f32,
}

struct SnowLayer {
    fall: f32,
    sway: f32,
    big: bool,
    v: f32,
    front: bool,
    seeds: Vec<SnowSeed>,
}

pub struct SnowTrain {
    lut: PaletteLut,
    pow_lut: PowLut,
    kind: Vec<u8>,
    br: Vec<f32>,
    bg: Vec<f32>,
    bb: Vec<f32>,
    flo: Vec<f32>,
    static_cells: Vec<u8>,
    sky_near: Vec<f32>,
    moon_face: Vec<f32>,
    moon_sm: Vec<f32>,
    stars: Vec<(usize, f32, f32, f32)>,
    river_road: Vec<f32>,
    river_lit_env: Vec<f32>,
    chimneys: Vec<(f32, f32)>,
    cloud: Vec<f32>,
    layers: Vec<SnowLayer>,
    back: Vec<f32>,
    front: Vec<f32>,
}

impl SnowTrain {
    pub fn new() -> Self {
        let mut kind = vec![0u8; N];
        let mut br = vec![0.0f32; N];
        let mut bg = vec![0.0f32; N];
        let mut bb = vec![0.0f32; N];
        let mut flo = vec![0.0f32; N];

        let mut set = |k: usize, kd: u8, r: f32, g: f32, b: f32, f: f32| {
            kind[k] = kd;
            br[k] = r;
            bg[k] = g;
            bb[k] = b;
            flo[k] = f;
        };

        let mut g_arr = vec![0.0f32; W + 1];
        let mut r_arr = vec![0.0f32; W + 1];
        let mut b_arr = vec![0.0f32; W + 1];
        for x in 0..=W {
            let px = (x as f32 + 0.5) * INV_S;
            g_arr[x] = ground_y(px);
            r_arr[x] = ridge_y(px);
            b_arr[x] = woods_y(px);
        }

        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            let v = y / 50.0;
            for x in 0..W {
                let px = (x as f32 + 0.5) * INV_S;
                let k = r * W + x;
                let dmx = px - MOON_X;
                let dmy = y - MOON_Y;
                let dm = dmx.hypot(dmy);
                let halo = (-dm / 26.0).exp() * 0.3 + (-dm / 10.0).exp() * 0.4;
                let veil = 0.88 + 0.24 * fbm(px * 0.05, y * 0.08, 3);
                set(
                    k,
                    SKY,
                    (0.015 + 0.06 * v * v) * veil + 0.26 * halo,
                    (0.025 + 0.08 * v * v) * veil + 0.31 * halo,
                    (0.06 + 0.15 * v * v) * veil + 0.38 * halo,
                    0.04,
                );

                if y >= r_arr[x] {
                    let depth = y - r_arr[x];
                    let fall = (r_arr[(x + 4).min(W)] - r_arr[x.saturating_sub(4)]) / (8.0 * INV_S);
                    let h0 = relief(px, y);
                    let face = clamp01(0.45 + fall * 1.6 + 5.0 * (h0 - relief(px + 1.3, y - 0.9)));
                    let streak = noise(px * 0.3 + y * 0.12, y * 0.05);
                    let rim = smooth(2.0, 0.0, depth) * 0.45;
                    let s = ((0.16 + 0.95 * face * face) * (0.7 + 0.45 * streak) + rim) * (1.0 - 0.75 * smooth(7.0, 22.0, depth));
                    let mist = smooth(36.0, 52.0, y);
                    set(
                        k,
                        FAR,
                        mix(0.52 * s, 0.3, mist * 0.92),
                        mix(0.62 * s, 0.38, mist * 0.92),
                        mix(0.88 * s, 0.57, mist * 0.92),
                        0.12,
                    );
                }
                if y >= b_arr[x] {
                    let fleck = if hash(x as i32 * 5 + 3, r as i32 * 9 + 1) > 0.8 { 1.0 } else { 0.0 };
                    let deep = smooth(b_arr[x], b_arr[x] + 10.0, y);
                    let n = fbm(px * 0.2, y * 0.3, 2);
                    let m = 0.5 * (1.0 - deep);
                    set(
                        k,
                        FAR,
                        mix(0.03 + 0.2 * fleck * n, 0.2, m),
                        mix(0.06 + 0.25 * fleck * n, 0.26, m),
                        mix(0.09 + 0.36 * fleck * n, 0.4, m),
                        0.05,
                    );
                }
            }
        }

        let mut x_cur = -2.0f32;
        while x_cur < LOG_W + 2.0 {
            let cx = x_cur + hash((x_cur * 7.0) as i32, 22);
            let base = woods_y(cx) + 3.0;
            let h = 4.0 + hash((cx * 11.0) as i32, 23) * 5.0;
            let w = 1.3 + hash((cx * 5.0) as i32, 24) * 1.0;
            let r0 = ((base - h) * SCALE).floor().max(0.0) as usize;
            let r1 = (((base + 1.0) * SCALE).ceil() as usize).min(H);
            let x0 = ((cx - w - 1.0) * SCALE).floor().max(0.0) as usize;
            let x1 = (((cx + w + 1.0) * SCALE).ceil() as usize).min(W);
            for r in r0..r1 {
                let y = (r as f32 + 0.5) * INV_S;
                for xx in x0..x1 {
                    let p = pine((xx as f32 + 0.5) * INV_S, y, cx, base, h, w);
                    if p == 0 {
                        continue;
                    }
                    let m = 0.45f32;
                    if p == 2 {
                        set(r * W + xx, FAR, mix(0.32, 0.22, m), mix(0.4, 0.28, m), mix(0.58, 0.42, m), 0.1);
                    } else {
                        set(r * W + xx, FAR, mix(0.05, 0.2, m * 0.6), mix(0.09, 0.26, m * 0.6), mix(0.11, 0.4, m * 0.6), 0.08);
                    }
                }
            }
            x_cur += 1.6 + hash((x_cur * 13.0) as i32, 21) * 1.8;
        }

        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..W {
                let px = (x as f32 + 0.5) * INV_S;
                let k = r * W + x;
                let g = g_arr[x];
                if px < 176.0 && y >= 49.0 && y < g + 0.5 {
                    let i = ((px - 8.0) / 20.0).round();
                    let dx = px - (8.0 + 20.0 * i);
                    let hw = 7.0 - (y - 66.0).max(0.0) * 0.05;
                    let dy66 = y - 66.0;
                    let open = y > 59.0 && (if y < 66.0 { dx * dx + dy66 * dy66 < 49.0 } else { dx.abs() < hw });
                    if !open {
                        let course = ((y - 49.0) / 3.0).floor() as i32;
                        let bx = ((px + (course & 1) as f32 * 3.0) / 6.0).floor() as i32;
                        let mortar = (y - 49.0).rem_euclid(3.0) < 0.7
                            || (px + (course & 1) as f32 * 3.0).rem_euclid(6.0) < 0.7;
                        let mut s = 0.55 + 0.4 * hash(bx, course) + 0.25 * fbm(px * 0.3, y * 0.3, 2);
                        if mortar {
                            s *= 0.6;
                        }
                        let ring = y > 57.0 && y < 67.0 && dx.hypot(dy66) < 9.2 && dx.abs() < 9.0;
                        if ring {
                            s *= 1.3;
                        }
                        let lim = if y < 66.0 { (49.0 - dy66 * dy66).max(0.0).sqrt() } else { hw };
                        if y >= 59.0 && dx.abs() > lim - 0.1 && dx < 0.0 && dx > -hw - 1.5 {
                            s *= 1.6;
                        }
                        let mist = smooth(62.0, 92.0, y) * 0.2;
                        let mut cr = mix(0.07 * s, 0.16, mist);
                        let mut cg = mix(0.085 * s, 0.2, mist);
                        let mut cb = mix(0.13 * s, 0.3, mist);
                        let mut kd = STONE;
                        if y < 50.0 {
                            let n = 0.85 + 0.15 * hash(x as i32, 77);
                            cr = 0.62 * n;
                            cg = 0.7 * n;
                            cb = 0.86 * n;
                            kd = CAP;
                        } else if (y >= 53.0 && y < 54.0) || (y >= 66.0 && y < 67.0) {
                            let n = if hash(x as i32 * 3, r as i32) > 0.3 { 1.0 } else { 0.5 };
                            cr = 0.5 * n;
                            cg = 0.58 * n;
                            cb = 0.76 * n;
                        } else if y >= 54.0 && y < 55.0 {
                            cr *= 0.45;
                            cg *= 0.45;
                            cb *= 0.5;
                        }
                        set(k, kd, cr, cg, cb, if kd == CAP { 0.12 } else { 0.03 });
                    }
                }
                if y >= g {
                    let slope = (g_arr[(x + 1).min(W)] - g) * SCALE;
                    let face = clamp01(0.5 + slope * 1.4);
                    let crest = (-(y - g) / 2.5).exp() * 0.18;
                    let ripple = 0.06 * (px * 0.35 + y * 1.1 + fbm(px * 0.05, y * 0.05, 2) * 9.0).sin();
                    let s = 0.12 + 0.24 * fbm(px * 0.07, y * 0.12, 4) + 0.34 * face + 1.8 * crest + ripple;
                    set(k, FRONT, 0.42 * s, 0.53 * s, 0.82 * s, 0.1);
                    let ry = river_y(px);
                    let rw = river_w(px);
                    if (y - ry).abs() < rw && y > g + 2.0 {
                        let n = fbm(px * 0.12, y * 0.7, 3);
                        let crack = if (noise(px * 0.22, y * 0.9) - 0.5).abs() < 0.035 { 0.18 } else { 0.0 };
                        let edge = smooth(rw, rw - 1.2, (y - ry).abs());
                        set(
                            k,
                            RIVER,
                            (0.2 + 0.16 * n + crack) * edge + 0.4 * (1.0 - edge),
                            (0.28 + 0.2 * n + crack) * edge + 0.46 * (1.0 - edge),
                            (0.44 + 0.24 * n + crack) * edge + 0.62 * (1.0 - edge),
                            0.16,
                        );
                    }
                    if y > 98.0 + 1.5 * noise(px * 0.1, 3.0) {
                        set(k, FRONT, 0.22, 0.27, 0.4, 0.12);
                    }
                }
                if px >= 174.0 && px < 189.0 && y >= 35.0 && y < 53.0 {
                    let dx = px - 181.5;
                    let dy45 = y - 45.0;
                    let open = (if y >= 45.0 { dx.abs() < 4.5 } else { dx * dx + dy45 * dy45 < 20.25 }) && y < 52.5;
                    if open {
                        set(k, MOUTH_K, 0.015, 0.015, 0.03, 0.0);
                    } else if y < 36.0 {
                        set(k, CAP, 0.62, 0.7, 0.86, 0.12);
                    } else {
                        let ring = dx.hypot(dy45) < 6.2 && y < 46.0;
                        let mortar = (y - 35.0).rem_euclid(3.0) < 0.7
                            || (px + ((y / 3.0) as i32 & 1) as f32 * 3.0).rem_euclid(5.0) < 0.7;
                        let s = (0.5 + 0.3 * hash((px / 4.0) as i32, (y / 3.0) as i32))
                            * (if mortar { 0.75 } else { 1.0 })
                            * (if ring { 1.2 } else { 1.0 });
                        set(k, STONE, 0.21 * s, 0.24 * s, 0.32 * s, 0.12);
                    }
                }
            }
        }

        let mut chimneys = Vec::new();
        let mut panes = Vec::new();
        for &(x0, w) in &[(115usize, 10usize), (128, 9), (141, 10)] {
            let mut base_f = 0.0f32;
            let px0 = (x0 as f32 * SCALE).floor() as usize;
            let px1 = (((x0 + w) as f32 + 1.0) * SCALE).ceil() as usize;
            for x in px0..=px1.min(W) {
                base_f = base_f.max(g_arr[x]);
            }
            let base = base_f.round() + 1.0;
            let r0 = ((base - 9.0) * SCALE).floor().max(0.0) as usize;
            let r1 = ((base * SCALE).ceil() as usize).min(H - 1);
            let xp0 = ((x0 as f32 - 1.0) * SCALE).floor().max(0.0) as usize;
            let xp1 = (((x0 + w + 1) as f32 + 1.0) * SCALE).ceil() as usize;
            for r in r0..=r1 {
                let y = (r as f32 + 0.5) * INV_S;
                for x in xp0..=xp1.min(W - 1) {
                    let px = (x as f32 + 0.5) * INV_S;
                    let k = r * W + x;
                    if y > base - 5.0 && px >= x0 as f32 && px <= (x0 + w) as f32 + 1.0 {
                        let s = 0.6 + 0.4 * hash(x as i32, r as i32 * 3);
                        set(k, FRONT, 0.06 * s, 0.065 * s, 0.09 * s, 0.02);
                        let lx = (px - x0 as f32).floor() as i32;
                        if (lx == 2 || lx == 3 || lx == w as i32 - 3 || lx == w as i32 - 2)
                            && y >= base - 3.5
                            && y <= base - 1.5
                        {
                            set(k, PANE, 1.0, 0.74, 0.34, 0.3);
                            panes.push((px, y));
                        }
                        if y >= base - 0.5 && hash(x as i32, 91) > 0.4 {
                            set(k, FRONT, 0.5, 0.58, 0.78, 0.2);
                        }
                    } else if y <= base - 5.0 {
                        let half = (w as f32 / 2.0 + 1.5) * ((y - (base - 9.0)) / 4.5);
                        let cx = x0 as f32 + w as f32 / 2.0 + 0.5;
                        if (px - cx).abs() <= half {
                            let lit = if px > cx { 1.0 } else { 0.82 };
                            set(k, FRONT, 0.84 * lit, 0.89 * lit, 1.0 * lit, 0.3);
                            if y > base - 6.0 {
                                set(k, FRONT, 0.05, 0.05, 0.08, 0.02);
                            }
                        }
                    }
                }
            }
            let cx_f = (x0 + w - 2) as f32 + 0.5;
            let cx = (cx_f * SCALE).floor() as usize;
            let cr0 = ((base - 10.0) * SCALE).floor() as usize;
            let cr1 = ((base - 7.0) * SCALE).floor() as usize;
            for r in cr0..cr1 {
                set(r * W + cx, FRONT, 0.14, 0.1, 0.1, 0.08);
            }
            set(cr0 * W + cx, FRONT, 0.6, 0.68, 0.86, 0.2);
            chimneys.push((cx_f, base - 10.0));
        }

        let mut trees: Vec<(f32, f32, f32, f32)> = Vec::new();
        let mut plant = |from: f32, to: f32, gap: f32, h_min: f32, h_max: f32, seed: i32| {
            let mut x = from;
            while x < to {
                if !(x > 114.0 && x < 156.0) {
                    let h = h_min + hash((x * 3.0) as i32, seed + 1) * (h_max - h_min);
                    let idx = ((x * SCALE).round() as i32).clamp(0, W as i32) as usize;
                    trees.push((x, g_arr[idx] + 1.5, h, h * 0.36));
                }
                x += gap + hash((x * 7.0) as i32, seed) * gap;
            }
        };
        plant(26.0, 70.0, 3.5, 6.0, 11.0, 40);
        plant(102.0, 174.0, 3.0, 6.0, 12.0, 50);
        plant(189.0, 203.0, 3.0, 8.0, 14.0, 60);
        for i in 0..150 {
            let x = hash(i, 71) * 206.0 - 3.0;
            let idx = ((x * SCALE).round() as i32).clamp(0, W as i32) as usize;
            let g = g_arr[idx];
            let base = g + 4.0 + hash(i, 72) * (93.0 - g);
            if base > 91.0
                || (x > 108.0 && x < 156.0 && base < g + 14.0)
                || (x < 96.0 && x > 40.0)
                || (x > 170.0 && x < 192.0 && base < 56.0)
            {
                continue;
            }
            let h = 5.0 + hash(i, 73) * 5.0;
            trees.push((x, base, h, h * 0.38));
        }
        trees.push((112.0, g_arr[(112.0 * SCALE) as usize] + 1.5, 12.0, 4.2));
        trees.push((158.0, g_arr[(158.0 * SCALE) as usize] + 1.5, 10.0, 3.6));
        trees.push((161.0, g_arr[(161.0 * SCALE) as usize] + 1.5, 13.0, 4.5));
        trees.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
        trees.push((8.0, 104.0, 40.0, 11.0));
        trees.push((25.0, 103.0, 28.0, 8.0));
        trees.push((-2.0, 102.0, 22.0, 7.0));

        for &(cx, base, h, w) in &trees {
            let big = h > 20.0;
            let r0 = ((base - h) * SCALE).floor().max(0.0) as usize;
            let r1 = (((base + 1.0) * SCALE).ceil() as usize).min(H);
            let x0 = ((cx - w - 1.0) * SCALE).floor().max(0.0) as usize;
            let x1 = (((cx + w + 1.0) * SCALE).ceil() as usize).min(W);
            for r in r0..r1 {
                let y = (r as f32 + 0.5) * INV_S;
                for x in x0..x1 {
                    let p = pine((x as f32 + 0.5) * INV_S, y, cx, base, h, w);
                    if p == 0 {
                        continue;
                    }
                    let k = r * W + x;
                    if p == 2 {
                        let s = if big { 0.75 } else { 0.9 + 0.2 * hash(x as i32, r as i32) };
                        set(k, FRONT, 0.66 * s, 0.74 * s, 0.94 * s, 0.2);
                    } else {
                        let s = if big { 0.5 } else { 0.7 + 0.5 * hash(x as i32 * 3, r as i32) };
                        set(k, FRONT, 0.04 * s, 0.1 * s, 0.11 * s, 0.05);
                    }
                }
            }
        }

        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 150..240 {
                let px_cell = (x as f32 + 0.5) * INV_S;
                let k = r * W + x;
                if kind[k] != FRONT || bb[k] < 0.15 {
                    continue;
                }
                let mut a = 0.0f32;
                for &(px, py) in &panes {
                    let d = (px_cell - px).hypot((y - py) * 1.3);
                    a += (-d / 1.5).exp() * 0.2;
                }
                br[k] += a;
                bg[k] += a * 0.6;
                bb[k] += a * 0.22;
            }
        }

        let mut cloud = vec![0.0f32; CW * CH];
        for r in 0..CH {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..CW {
                let q = fbm_wrap(x as f32 * 0.006, y * 0.04, 3, (CW as f32 * 0.006) as i32, 0);
                let d = fbm_wrap(x as f32 * 0.014 + q * 2.0, y * 0.09 + q, 5, (CW as f32 * 0.014) as i32, 0);
                cloud[r * CW + x] =
                    smooth(0.5, 0.68, d + 0.06 * (y * 0.35).sin()) * smooth(2.0, 10.0, y) * smooth(40.0, 24.0, y);
            }
        }

        let specs = [
            (420usize, 2.4f32, 0.7f32, false, 0.24f32, false),
            (200, 5.0, 1.3, false, 0.55, true),
            (60, 9.5, 2.4, true, 0.95, true),
        ];
        let layers = specs
            .iter()
            .enumerate()
            .map(|(li, &(n, fall, sway, big, v, front))| SnowLayer {
                fall,
                sway,
                big,
                v,
                front,
                seeds: (0..n)
                    .map(|i| SnowSeed {
                        x0: hash(i as i32, li as i32 * 31 + 1) * LOG_W,
                        y0: hash(i as i32, li as i32 * 31 + 2) * (LOG_H + 6.0),
                        ph: hash(i as i32, li as i32 * 31 + 3) * 6.28,
                        sp: 0.6 + hash(i as i32, li as i32 * 31 + 4) * 0.8,
                    })
                    .collect(),
            })
            .collect();

        let lut = PaletteLut::new(&PALETTE);
        let pow_lut = PowLut::new(0.85, 0.95);
        let mut static_cells = vec![0u8; N * 4];
        let mut sky_near = vec![0.0f32; N];
        let mut moon_face = vec![0.0f32; N];
        let mut moon_sm = vec![0.0f32; N];
        let mut stars = Vec::new();
        let mut river_road = vec![0.0f32; N];
        let mut river_lit_env = vec![0.0f32; N];

        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            let fade = if y > 92.0 {
                smooth(LOG_H + 2.0, LOG_H - 8.0, y)
            } else {
                1.0
            };
            for x in 0..W {
                let px = (x as f32 + 0.5) * INV_S;
                let k = r * W + x;
                let m = kind[k];
                write_halftone_fast(&mut static_cells, &lut, &pow_lut, k, r, x, br[k], bg[k], bb[k], flo[k], fade, false);
                if m == SKY {
                    let dm = (px - MOON_X).hypot(y - MOON_Y);
                    sky_near[k] = (-dm / 24.0).exp();
                    if dm < MOON_R {
                        moon_face[k] = 0.84 + 0.16 * fbm(px * 0.45, y * 0.45, 2);
                        moon_sm[k] = smooth(MOON_R, MOON_R - 1.0, dm);
                    } else if hash(x as i32, r as i32 * 3 + 11) > 0.984 {
                        let freq = 1.5 + hash(x as i32, r as i32) * 3.0;
                        let phase = hash(r as i32, x as i32) * 6.28;
                        let falloff = smooth(48.0, 18.0, y);
                        stars.push((k, freq, phase, falloff));
                    }
                } else if m == RIVER {
                    let rd = (px - MOON_X) / 5.0;
                    river_road[k] = (-rd * rd).exp();
                    river_lit_env[k] = (0.35 + 0.65 * noise(px * 0.5, y * 1.8))
                        * smooth(river_w(px) + 0.3, 0.5, (y - river_y(px)).abs());
                }
            }
        }

        Self {
            lut,
            pow_lut,
            kind,
            br,
            bg,
            bb,
            flo,
            static_cells,
            sky_near,
            moon_face,
            moon_sm,
            stars,
            river_road,
            river_lit_env,
            chimneys,
            cloud,
            layers,
            back: vec![0.0f32; N],
            front: vec![0.0f32; N],
        }
    }

    #[inline(always)]
    fn put_flake(buf: &mut [f32], x: i32, r: i32, v: f32) {
        if r < 0 || r >= H as i32 {
            return;
        }
        let xi = x.rem_euclid(W as i32) as usize;
        let k = r as usize * W + xi;
        if v > buf[k] {
            buf[k] = v;
        }
    }

    pub fn render(&mut self, t: f32, cells: &mut [u8]) {
        let f_pos = MOUTH - (SPEED * t + 135.0).rem_euclid(PERIOD);
        let drift = t * 1.1;
        self.back.fill(0.0);
        self.front.fill(0.0);

        for l in &self.layers {
            let buf = if l.front { &mut self.front } else { &mut self.back };
            for s in &l.seeds {
                let y = (s.y0 + l.fall * s.sp * t).rem_euclid(LOG_H + 6.0) - 3.0;
                let x = s.x0 - 0.4 * l.fall * s.sp * t + l.sway * fast_sin(t * 0.9 * s.sp + s.ph);
                let xi = (x * SCALE).round() as i32;
                let ri = (y * SCALE).round() as i32;
                Self::put_flake(buf, xi, ri, l.v);
                if l.big {
                    Self::put_flake(buf, xi - 1, ri, l.v * 0.45);
                    Self::put_flake(buf, xi + 1, ri, l.v * 0.45);
                    Self::put_flake(buf, xi, ri - 1, l.v * 0.45);
                    Self::put_flake(buf, xi, ri + 1, l.v * 0.45);
                }
            }
        }

        let t3_i = (t * 3.0) as i32;
        let beam_active_global = f_pos < MOUTH + 30.0;
        let lx = f_pos.min(176.0);
        let lamp_vis = if f_pos < 177.0 { 1.0 } else { 0.0 };
        let f_pos_lt_mouth = if f_pos < MOUTH { 1.0 } else { 0.0 };
        let mut ch_row: [(f32, f32, f32); 16] = [(0.0, 0.0, 0.0); 16];

        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            let fade = if y > 92.0 {
                smooth(LOG_H + 2.0, LOG_H - 8.0, y)
            } else {
                1.0
            };
            let in_train_y = y >= ROOF_F && y < 49.0;
            let ly = if in_train_y { (y - ROOF_F).floor() as i32 } else { 0 };
            let in_beam_y = beam_active_global && y > 28.0 && y < 66.0;
            let in_spill_y = y > 34.0 && y < 52.0;
            let spill_y_fac = if y >= 49.0 && y < 50.0 {
                0.35
            } else if y < ROOF_F {
                fast_exp(-(ROOF_F - y) * (1.0 / 2.2)) * 0.12
            } else {
                0.0
            };
            let in_chim_y = y > 24.0 && y < 80.0;
            let mut n_ch = 0usize;
            if in_chim_y {
                for &(sx, sy) in &self.chimneys {
                    let up = sy - y;
                    if up >= 0.0 && up <= 30.0 {
                        let cx = sx - up * 0.3 - up * up * 0.012
                            + 2.4 * (noise(up * 0.15 - t * 0.6, sx) - 0.5) * (up * (1.0 / 6.0)).min(1.0);
                        let inv_wd = 1.0 / (0.9 + up * 0.2);
                        let up_exp = fast_exp(-up * (1.0 / 13.0));
                        ch_row[n_ch] = (cx, inv_wd, up_exp);
                        n_ch += 1;
                    }
                }
            }
            let dy_lamp = y - LAMP_Y - 0.5;
            let r_lt_ch = r < CH;
            let row_cw = r * CW;

            for x in 0..W {
                let k = r * W + x;
                let m = self.kind[k];
                let flake_front = self.front[k];
                let flake_back = if m == SKY || m == FAR { self.back[k] } else { 0.0 };
                let flake = flake_front.max(flake_back);
                let px = (x as f32 + 0.5) * INV_S;
                let u = px - f_pos;
                let may_train = in_train_y && u >= 0.0 && u < LEN && px < MOUTH && (m == SKY || m == FAR || m == MOUTH_K);
                let may_beam = in_beam_y && m != FRONT && !(m == STONE && px >= 174.0) && (px < lx + 12.0);
                let may_spill = in_spill_y && px < MOUTH && spill_y_fac > 0.0 && u >= -2.0 && u < LEN + 2.0;
                let may_chim = n_ch > 0 && px > 70.0 && px < 152.0;

                if m != SKY
                    && m != RIVER
                    && m != PANE
                    && flake == 0.0
                    && !may_train
                    && !may_beam
                    && !may_spill
                    && !may_chim
                {
                    let off = k * 4;
                    unsafe {
                        let dst = cells.as_mut_ptr().add(off);
                        let src = self.static_cells.as_ptr().add(off);
                        core::ptr::copy_nonoverlapping(src, dst, 4);
                    }
                    continue;
                }
                let mut cr = self.br[k];
                let mut cg = self.bg[k];
                let mut cbl = self.bb[k];
                let mut floor = self.flo[k];

                if m == SKY {
                    let mut c = 0.0f32;
                    if r_lt_ch {
                        let sx = px + drift;
                        let ix_f = sx.floor();
                        let fx = sx - ix_f;
                        let ix = (ix_f as i32).rem_euclid(CW as i32) as usize;
                        let i0 = row_cw + ix;
                        let i1 = row_cw + if ix + 1 < CW { ix + 1 } else { 0 };
                        c = self.cloud[i0] + (self.cloud[i1] - self.cloud[i0]) * fx;
                    }
                    if self.moon_sm[k] > 0.0 {
                        let face = self.moon_face[k];
                        let a = (1.0 - c * 0.55) * self.moon_sm[k];
                        cr = mix(cr, 0.97 * face, a);
                        cg = mix(cg, 0.97 * face, a);
                        cbl = mix(cbl, 1.0 * face, a);
                    }
                    if c > 0.01 {
                        let near = self.sky_near[k];
                        let b = 0.35 + 0.9 * near;
                        let a = c * (0.6 + 0.35 * near);
                        cr = mix(cr, 0.32 * b + 0.06, a);
                        cg = mix(cg, 0.38 * b + 0.07, a);
                        cbl = mix(cbl, 0.52 * b + 0.12, a);
                    }
                } else if m == RIVER {
                    let road = self.river_road[k];
                    let spark = if hash(x as i32 * 7 + t3_i, r as i32 * 5) > 0.93 { 1.0 } else { 0.0 };
                    let rv = road * (0.25 + 0.6 * spark);
                    cr += rv;
                    cg += road * (0.28 + 0.6 * spark);
                    cbl += road * (0.32 + 0.6 * spark);
                    let u = px - f_pos;
                    if px < MOUTH {
                        let pane = if (u - 30.0).rem_euclid(4.0) < 2.6 { 1.0 } else { 0.25 };
                        let lit = windows(u) * pane * self.river_lit_env[k];
                        cr += 0.95 * lit;
                        cg += 0.6 * lit;
                        cbl += 0.22 * lit;
                        let ld = (u + 10.0) * (1.0 / 9.0);
                        let lamp = fast_exp(-ld * ld) * 0.5 * f_pos_lt_mouth;
                        cr += lamp;
                        cg += lamp * 0.9;
                        cbl += lamp * 0.7;
                    }
                } else if m == PANE {
                    let g = 0.85 + 0.15 * fast_sin(t * 2.3 + px * 1.7);
                    cr = g;
                    cg = 0.72 * g;
                    cbl = 0.32 * g;
                }

                let u = px - f_pos;
                if in_train_y && u >= 0.0 && u < LEN && px < MOUTH && (m == SKY || m == FAR || m == MOUTH_K) {
                    let mut tr = -1.0f32;
                    let mut tg = 0.0f32;
                    let mut tb = 0.0f32;
                    if u < 26.0 {
                        let nose = (6 - ly) as f32 * 0.85;
                        if u >= nose {
                            let s = if ly == 1 { 1.25 } else { 1.0 };
                            tr = 0.46 * s;
                            tg = 0.09 * s;
                            tb = 0.1 * s;
                            if ly == 0 {
                                tr = 0.66;
                                tg = 0.73;
                                tb = 0.9;
                            }
                            if (ly == 1 || ly == 2) && u < nose + 3.5 {
                                tr = 0.12;
                                tg = 0.1;
                                tb = 0.14;
                            }
                            if ly >= 1 && ly <= 3 && u > 8.5 && u < 11.5 {
                                tr = 0.8;
                                tg = 0.52;
                                tb = 0.22;
                            }
                            if ly == 4 {
                                tr = 0.62;
                                tg = 0.56;
                                tb = 0.5;
                            }
                            if ly == 5 && u < 1.6 {
                                tr = 1.0;
                                tg = 0.97;
                                tb = 0.85;
                            }
                        }
                    } else if u >= 28.0 {
                        let c = (u - 28.0) % 26.0;
                        if c < 24.0 {
                            tr = 0.42;
                            tg = 0.08;
                            tb = 0.09;
                            if ly == 1 {
                                tr = 0.54;
                                tg = 0.11;
                                tb = 0.12;
                            }
                            if ly == 0 {
                                if c < 0.9 || c > 23.1 {
                                    tr = -1.0;
                                } else {
                                    tr = 0.66;
                                    tg = 0.73;
                                    tb = 0.9;
                                }
                            } else if (ly == 2 || ly == 3) && c >= 2.0 && c < 22.0 && (c - 2.0) % 4.0 < 2.6 {
                                let wi = ((u - 28.0) * 0.25).floor() as i32;
                                let dim = if hash(wi, 5) < 0.12 { 0.45 } else { 1.0 };
                                let who = if hash(wi, 6) < 0.3 && ly == 3 && (c - 2.0) % 4.0 < 1.3 { 0.55 } else { 1.0 };
                                let g = (0.9 + 0.1 * fast_sin(t * 1.3 + wi as f32)) * dim * who;
                                tr = g;
                                tg = 0.72 * g;
                                tb = 0.34 * g;
                            } else if ly == 4 {
                                tr = 0.62;
                                tg = 0.56;
                                tb = 0.5;
                            } else if ly >= 5 {
                                tr = 0.24;
                                tg = 0.05;
                                tb = 0.07;
                            }
                            if u > LEN - 1.5 && ly == 5 {
                                tr = 1.0;
                                tg = 0.25;
                                tb = 0.2;
                            }
                        } else if ly == 4 || ly == 5 {
                            tr = 0.04;
                            tg = 0.04;
                            tb = 0.06;
                        }
                    }
                    if tr >= 0.0 {
                        let dark = if m == MOUTH_K || px > 176.0 { 0.35 } else { 1.0 };
                        cr = tr * dark;
                        cg = tg * dark;
                        cbl = tb * dark;
                        floor = 0.1;
                    }
                }

                let mut beam = 0.0f32;
                if in_beam_y && m != FRONT && !(m == STONE && px >= 174.0) {
                    let a = lx - px;
                    if a > 0.0 {
                        let sp = 0.8 + a * 0.2;
                        let py = y - LAMP_Y - 0.5 - a * 0.03;
                        let p1 = py / sp;
                        let p2 = py / (sp * 2.6);
                        beam = fast_exp(-a * (1.0 / 60.0))
                            * (fast_exp(-p1 * p1) + 0.18 * fast_exp(-p2 * p2))
                            * (1.0 - fast_exp(-a * 0.5));
                    }
                    let glow = if lamp_vis > 0.0 {
                        let d = (px - f_pos).hypot(dy_lamp);
                        fast_exp(-d * (1.0 / 1.6)) * 0.8 + fast_exp(-d * (1.0 / 7.0)) * 0.25
                    } else {
                        0.0
                    };
                    let on = beam * (if m == CAP { 1.2 } else { 0.6 }) + glow;
                    cr += on;
                    cg += on * 0.92;
                    cbl += on * 0.74;
                }

                let mut spill = 0.0f32;
                if in_spill_y && px < MOUTH && spill_y_fac > 0.0 {
                    let wu = windows(u) + 0.5 * (windows(u - 2.0) + windows(u + 2.0));
                    if wu > 0.0 {
                        spill = wu * spill_y_fac;
                        cr += spill;
                        cg += spill * 0.62;
                        cbl += spill * 0.26;
                    }
                }

                if n_ch > 0 && px > 70.0 && px < 152.0 {
                    let mut s = 0.0f32;
                    let n_val = 0.45 + 0.55 * noise(px * 0.22 + t * 0.4, y * 0.3 + t * 0.9);
                    for ci in 0..n_ch {
                        let (cx, inv_wd, up_exp) = ch_row[ci];
                        let dxw = (px - cx) * inv_wd;
                        s += fast_exp(-dxw * dxw) * up_exp * n_val;
                    }
                    if s > 0.01 {
                        let a = (s * 1.4).min(0.8);
                        cr = mix(cr, 0.56, a);
                        cg = mix(cg, 0.6, a);
                        cbl = mix(cbl, 0.74, a);
                    }
                }

                if flake > 0.0 {
                    let hot = beam * 4.0 + spill * 3.0;
                    cr += flake * (0.62 + hot);
                    cg += flake * (0.68 + hot * 0.86);
                    cbl += flake * (0.82 + hot * 0.6);
                }

                write_halftone_fast(cells, &self.lut, &self.pow_lut, k, r, x, cr, cg, cbl, floor, fade, false);
            }
        }

        for &(k, freq, phase, falloff) in &self.stars {
            let r = k / W;
            let x = k - r * W;
            let px = (x as f32 + 0.5) * INV_S;
            let c = if r < CH {
                let sx = px + drift;
                let ix_f = sx.floor();
                let fx = sx - ix_f;
                let ix = (ix_f as i32).rem_euclid(CW as i32) as usize;
                let i0 = r * CW + ix;
                let i1 = r * CW + if ix + 1 < CW { ix + 1 } else { 0 };
                self.cloud[i0] + (self.cloud[i1] - self.cloud[i0]) * fx
            } else {
                0.0
            };
            if c < 0.1 {
                let y = (r as f32 + 0.5) * INV_S;
                let u = px - f_pos;
                if y >= ROOF_F && y < 49.0 && u >= 0.0 && u < LEN && px < MOUTH {
                    continue;
                }
                let tw = 0.6 + 0.4 * fast_sin(t * freq + phase);
                let s = (0.45 + 0.5 * tw) * falloff;
                let cr = self.br[k].max(s * 0.9);
                let cg = self.bg[k].max(s * 0.93);
                let cbl = self.bb[k].max(s);
                write_halftone_fast(cells, &self.lut, &self.pow_lut, k, r, x, cr, cg, cbl, self.flo[k], 1.0, false);
            }
        }
    }
}
