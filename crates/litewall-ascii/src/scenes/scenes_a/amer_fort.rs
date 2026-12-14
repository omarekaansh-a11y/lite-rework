use super::common::{
    clamp01, fast_pow085, fast_sin, fbm, hash, mix, noise2, smooth, PaletteLut, H, INV_S, N,
    SCALE, W,
};

const PALETTE: [[u8; 3]; 31] = [
    [0x0a, 0x12, 0x30], [0x10, 0x1a, 0x40], [0x16, 0x23, 0x4f], [0x1e, 0x2e, 0x62],
    [0x28, 0x3c, 0x78], [0x36, 0x4d, 0x8e], [0x4a, 0x5f, 0x9f], [0x6a, 0x7f, 0xb8],
    [0xc9, 0xd4, 0xee], [0xee, 0xf1, 0xf8], [0xff, 0xf6, 0xdc],
    [0x3a, 0x22, 0x0f], [0x5a, 0x34, 0x15], [0x7d, 0x4a, 0x1c], [0xa0, 0x64, 0x26],
    [0xc2, 0x7f, 0x32], [0xdc, 0x9c, 0x44], [0xec, 0xb8, 0x5c], [0xf6, 0xd0, 0x7e],
    [0xff, 0xe4, 0xa6], [0xff, 0xf1, 0xcc],
    [0x0b, 0x0f, 0x1c], [0x12, 0x18, 0x29], [0x1a, 0x22, 0x36], [0x2a, 0x22, 0x28],
    [0x4a, 0x3a, 0x2c], [0x4c, 0x6e, 0x34], [0x6f, 0x94, 0x48], [0x8f, 0xbf, 0x5a],
    [0xb4, 0xdc, 0x7c], [0xa0, 0x8a, 0x62],
];

const WATER: usize = 93;
const ISLE_TOP: usize = 98;
const ISLE_RIM: usize = 107;
const ISLE_BASE: usize = 113;
const MOON_X: f32 = 172.0;
const MOON_Y: f32 = 13.0;

const AIR: u8 = 0;
const FAR: u8 = 1;
const HILL: u8 = 2;
const STONE: u8 = 3;
const WINDOW: u8 = 4;
const DOME: u8 = 5;
const WALL: u8 = 6;
const LAMP: u8 = 7;
const GARDEN: u8 = 8;
const MOONM: u8 = 9;

#[inline(always)]
fn bump(x: f32, c: f32, w: f32) -> f32 {
    let d = (x - c) / w;
    (-d * d).exp()
}

#[inline(always)]
fn far_top(x: f32) -> f32 {
    33.0 - 21.0 * bump(x, 24.0, 24.0) - 12.0 * bump(x, 184.0, 30.0) - 5.0 * bump(x, 70.0, 14.0)
        - 4.0 * fbm(x * 0.07, 1.3, 3)
}

#[inline(always)]
fn near_top(x: f32) -> f32 {
    62.0 - 40.0 * bump(x, 106.0, 62.0) - 2.0 * fbm(x * 0.12, 4.1, 2)
}

#[inline(always)]
fn sky_h(x: f32) -> f32 {
    far_top(x).min(near_top(x))
}

struct StarCell {
    k: usize,
    r: usize,
    x: usize,
    cr: f32,
    cg: f32,
    cb: f32,
    freq: f32,
    phase: f32,
    amp: f32,
}

struct LampCell {
    k: usize,
    r: usize,
    x: usize,
    cr: f32,
    cg: f32,
    cb: f32,
    freq: f32,
    phase: f32,
    base: f32,
    amp: f32,
    floor: f32,
}

struct WaterCell {
    k: usize,
    r: usize,
    x: usize,
    lx: f32,
    y: f32,
    my: usize,
    wob_amp: f32,
    wob_phase: f32,
    wob2_amp: f32,
    keep_base: f32,
    road_glint: f32,
    cb_base: f32,
    fade: f32,
}

pub struct AmerFort {
    lut: PaletteLut,
    br: Vec<f32>,
    bg: Vec<f32>,
    bb: Vec<f32>,
    static_cells: Vec<u8>,
    stars: Vec<StarCell>,
    lamps: Vec<LampCell>,
    water: Vec<WaterCell>,
}

impl AmerFort {
    pub fn new() -> Self {
        let mut mat = vec![AIR; N];
        let mut shade = vec![0.0f32; N];
        let mut set = |x: i32, r: i32, m: u8, s: f32| {
            if x < 0 || x >= W as i32 || r < 0 || r >= H as i32 {
                return;
            }
            let k = (r as usize) * W + (x as usize);
            mat[k] = m;
            shade[k] = s;
        };

        for r in 0..WATER {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..W {
                let lx = (x as f32 + 0.5) * INV_S;
                if y >= near_top(lx) {
                    set(x as i32, r as i32, HILL, fbm(lx * 0.3, y * 0.3, 3));
                } else if y >= far_top(lx) {
                    set(x as i32, r as i32, FAR, fbm(lx * 0.25, y * 0.25, 2));
                }
            }
        }

        for x in 0..W {
            let lx = (x as f32 + 0.5) * INV_S;
            if lx > 60.0 && lx < 152.0 {
                continue;
            }
            let top = sky_h(lx);
            let r0 = (top * SCALE).floor() as i32;
            let far = if lx < 60.0 {
                smooth(60.0, 20.0, lx)
            } else {
                smooth(152.0, 190.0, lx)
            };
            set(x as i32, r0, WALL, 0.75 - 0.3 * far);
            set(x as i32, r0 - 1, WALL, 0.85 - 0.3 * far);
            if (lx.floor() as i32) % 2 == 0 {
                set(x as i32, r0 - 2, WALL, 0.7 - 0.3 * far);
            }
        }

        let towers: [(i32, f32); 9] = [
            (6, 1.0), (15, 1.0), (24, 2.4), (36, 1.2), (47, 1.0),
            (158, 1.0), (172, 1.2), (185, 1.6), (196, 1.0),
        ];
        for &(tx, s) in &towers {
            let tx_p = (tx as f32 * SCALE).round() as i32;
            let base = (sky_h(tx as f32 + 0.5) * SCALE).floor() as i32;
            let hw = (s * SCALE).round() as i32;
            let ht = ((2.0 + s * 2.0) * SCALE).round() as i32;
            for r in (base - ht)..=base {
                for x in (tx_p - hw)..=(tx_p + hw) {
                    set(x, r, WALL, 0.75 + 0.25 * ((x - tx_p + hw) as f32 / (2 * hw + 1) as f32));
                }
            }
            for x in (tx_p - hw + 1)..=(tx_p + hw - 1) {
                set(x, base - ht - 1, DOME, 0.8);
            }
            set(tx_p, base - ht - 1 - if s > 2.0 { 1 } else { 0 }, DOME, 0.9);
            set(tx_p, base - ((ht as f32) * 0.5).round() as i32, LAMP, 0.8);
        }

        {
            let base = (sky_h(24.5) * SCALE).floor() as i32;
            for r in (base - 6)..=base {
                for x in 24..=48 {
                    let lx = (x as f32 + 0.5) * INV_S;
                    if r >= (sky_h(lx) * SCALE).floor() as i32 - 6 {
                        set(x, r, WALL, 0.6 + 0.2 * hash(x, r));
                    }
                }
            }
            for x in (25..=47).step_by(4) {
                set(x, base - 3, LAMP, 0.6);
            }
        }

        {
            let mut line = |x0: f32, y0: f32, x1: f32, y1: f32, s: f32| {
                let (x0, y0, x1, y1) = (x0 * SCALE, y0 * SCALE, x1 * SCALE, y1 * SCALE);
                let n = ((x1 - x0).abs().ceil() as i32 * 2).max(1);
                for i in 0..=n {
                    let k = i as f32 / n as f32;
                    let x = mix(x0, x1, k).round() as i32;
                    let y = mix(y0, y1, k).round() as i32;
                    set(x, y, WALL, s);
                    set(x, y + 1, WALL, s * 0.8);
                    if ((x as f32 * INV_S).floor() as i32) % 2 == 0 {
                        set(x, y - 1, WALL, s * 0.9);
                    }
                }
            };
            line(70.0, 33.0, 47.0, sky_h(47.5) - 1.0, 0.8);
            line(162.0, 41.0, 158.0, sky_h(158.5) - 1.0, 0.75);
            line(38.0, 55.0, 60.0, 50.0, 0.9);
            line(150.0, 52.0, 168.0, 55.0, 0.8);
        }

        let blocks: [(i32, i32, i32, i32, &[i32], i32, f32); 6] = [
            (30, 176, 56, 62, &[58], 6, 0.45),
            (62, 150, 41, 51, &[44], 7, 0.3),
            (70, 102, 32, 41, &[35], 4, 0.58),
            (104, 142, 24, 41, &[27, 33], 4, 0.62),
            (150, 162, 40, 52, &[43], 4, 0.4),
            (48, 62, 45, 52, &[47], 4, 0.5),
        ];
        for &(x0, x1, top, bot, rows, gap, tone) in &blocks {
            let px0 = (x0 as f32 * SCALE).round() as i32;
            let px1 = (x1 as f32 * SCALE).round() as i32;
            let ptop = (top as f32 * SCALE).round() as i32;
            let pbot = (bot as f32 * SCALE).round() as i32;
            let pgap = (gap as f32 * SCALE).round() as i32;
            for r in ptop..pbot {
                for x in px0..px1 {
                    let rel = (r - ptop) as f32 / (pbot - ptop) as f32;
                    let mut s = tone
                        + 0.3 * rel
                        + 0.06 * (fbm(x as f32 * INV_S * 0.4, r as f32 * INV_S * 0.4, 2) - 0.5);
                    if r == ptop {
                        s = 1.05;
                    } else if r == ptop + 1 {
                        s *= 0.7;
                    }
                    if (x - px0) % pgap == 0 {
                        s += 0.08;
                    }
                    if x == px0 {
                        s *= 0.75;
                    }
                    set(x, r, STONE, s);
                }
            }
            for x in (px0..px1).step_by(3) {
                set(x, ptop - 1, STONE, 0.95);
            }
            for &wr in rows {
                let pwr = (wr as f32 * SCALE).round() as i32;
                let mut x = px0 + 3;
                while x + 3 < px1 {
                    let lit = hash(x, pwr) > 0.86;
                    let v1 = if lit { 0.9 } else { 0.25 };
                    let v2 = if lit { 1.0 } else { 0.15 };
                    set(x, pwr, WINDOW, v1);
                    set(x + 1, pwr, WINDOW, v1);
                    set(x, pwr + 1, WINDOW, v2);
                    set(x + 1, pwr + 1, WINDOW, v2);
                    set(x, pwr - 1, STONE, 1.05);
                    set(x + 1, pwr - 1, STONE, 1.05);
                    set(x, pwr + 2, STONE, 1.1);
                    set(x + 1, pwr + 2, STONE, 1.1);
                    x += pgap;
                }
            }
        }

        let bastions: [(f32, f32, i32); 4] = [
            (31.0, 3.5, 53), (70.0, 3.0, 54), (118.0, 3.0, 54), (175.0, 3.5, 53),
        ];
        for &(cx, hw, top) in &bastions {
            let ptop = (top as f32 * SCALE).round() as i32;
            for r in ptop..(WATER as i32) {
                for x in (((cx - hw) * SCALE).floor() as i32)..=(((cx + hw) * SCALE).ceil() as i32) {
                    let d = ((x as f32 + 0.5) * INV_S - cx) / hw;
                    if d.abs() > 1.0 {
                        continue;
                    }
                    set(x, r, STONE, 0.7 + 0.35 * (1.0 - d * d).sqrt() - 0.15 * d);
                }
            }
        }

        let chhatris: [(i32, i32, f32); 14] = [
            (74, 32, 2.2), (84, 32, 2.0), (93, 32, 2.0), (100, 32, 2.2),
            (108, 24, 2.2), (116, 24, 2.0), (123, 24, 4.0), (131, 24, 2.0), (139, 24, 2.2),
            (153, 40, 2.0), (160, 40, 2.0), (55, 45, 2.0), (31, 53, 2.4), (175, 53, 2.4),
        ];
        for &(cx, base, rad) in &chhatris {
            let cx_p = (cx as f32 * SCALE).round() as i32;
            let base_p = (base as f32 * SCALE).round() as i32;
            let pw = ((rad + 0.4) * SCALE).round() as i32;
            let ph_log = if rad > 3.0 { 1 } else { 2 };
            let ph = (ph_log as f32 * SCALE).round() as i32;
            for r in (base_p - ph)..base_p {
                for x in (cx_p - pw)..=(cx_p + pw) {
                    if rad < 3.0 && (x - cx_p + pw).rem_euclid(3) == 1 {
                        set(x, r, WINDOW, 0.3);
                    } else {
                        set(x, r, STONE, 0.95);
                    }
                }
            }
            for x in (cx_p - pw - 1)..=(cx_p + pw + 1) {
                set(x, base_p - ph - 1, STONE, 1.1);
            }
            let dy0 = (base - ph_log) as f32 - 1.5;
            for r in (((dy0 - rad * 1.1) * SCALE).floor() as i32)..=((dy0 * SCALE).floor() as i32) {
                let y = (r as f32 + 0.5) * INV_S;
                for x in (((cx as f32 - rad) * SCALE).floor() as i32)..=(((cx as f32 + rad) * SCALE).ceil() as i32) {
                    let dx = ((x as f32 + 0.5) * INV_S - cx as f32) / rad;
                    let dy = (dy0 - y) / (rad * 1.05);
                    if dx * dx + dy * dy <= 1.0 && dy >= 0.0 {
                        set(x, r, DOME, 0.75 + 0.3 * (1.0 - dy) - 0.2 * dx);
                    }
                }
            }
            set(cx_p, ((dy0 - rad * 1.1) * SCALE).floor() as i32 - 1, DOME, 1.0);
        }

        for lx in (37..170).step_by(3) {
            set((lx as f32 * SCALE).round() as i32, WATER as i32 - 1, LAMP, 1.0);
        }

        for r in ISLE_TOP..ISLE_BASE {
            let k = (r - ISLE_TOP) as f32 / (ISLE_RIM - ISLE_TOP) as f32;
            let x0 = ((56.0 - 12.0 * k.min(1.0)) * SCALE).round() as i32;
            let x1 = ((98.0 + 12.0 * k.min(1.0)) * SCALE).round() as i32;
            let cx_p = (77.0 * SCALE).round() as i32;
            for x in x0..=x1 {
                if r < ISLE_RIM {
                    let u = ((x as f32 + 0.5) * INV_S - 77.0) / (0.7 + 0.3 * k);
                    let v = ((r - ISLE_TOP) as f32 * INV_S) * 2.6;
                    let d1 = (u + v).rem_euclid(10.0);
                    let d2 = (u - v).rem_euclid(10.0);
                    let path = d1 < 0.8 || d2 < 0.8 || r == ISLE_TOP || x == x0 || x == x1 || (x - cx_p).abs() <= 1;
                    set(
                        x,
                        r as i32,
                        if path { WALL } else { GARDEN },
                        if path { 0.8 + 0.2 * k } else { hash(x, r as i32) },
                    );
                } else if r == ISLE_RIM {
                    set(x, r as i32, STONE, 1.1);
                } else {
                    let is_win = ((x as f32 * INV_S).round() as i32).rem_euclid(5) == 2;
                    set(
                        x,
                        r as i32,
                        if is_win { WINDOW } else { STONE },
                        if is_win { 0.2 } else { 0.75 + 0.15 * ((r - ISLE_RIM) as f32) / 3.0 },
                    );
                }
            }
            if r == ISLE_RIM - 1 {
                for x in (x0..=x1).step_by(6) {
                    set(x, r as i32, LAMP, 0.9);
                }
            }
        }

        let mut glow = vec![0.0f32; N];
        for k in 0..N {
            glow[k] = if mat[k] == STONE || mat[k] == DOME { 1.0 } else { 0.0 };
        }
        let mut tmp = vec![0.0f32; N];
        for _ in 0..3 {
            for r in 0..H {
                for x in 0..W {
                    let mut s = 0.0;
                    let mut n = 0;
                    for d in -9..=9 {
                        let xx = x as isize + d;
                        if xx >= 0 && xx < W as isize {
                            s += glow[r * W + xx as usize];
                            n += 1;
                        }
                    }
                    tmp[r * W + x] = s / n as f32;
                }
            }
            for r in 0..H {
                for x in 0..W {
                    let mut s = 0.0;
                    let mut n = 0;
                    for d in -9..=9 {
                        let rr = r as isize + d;
                        if rr >= 0 && rr < H as isize {
                            s += tmp[rr as usize * W + x];
                            n += 1;
                        }
                    }
                    glow[r * W + x] = s / n as f32;
                }
            }
        }

        let mut br = vec![0.0f32; N];
        let mut bg = vec![0.0f32; N];
        let mut bb = vec![0.0f32; N];
        for r in 0..ISLE_BASE {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..W {
                let k = r * W + x;
                let lx = (x as f32 + 0.5) * INV_S;
                let s = shade[k];
                let g = glow[k];
                let (mut cr, mut cg, mut cb) = (0.0f32, 0.0f32, 0.0f32);
                match mat[k] {
                    AIR => {
                        if r >= WATER {
                            continue;
                        }
                        let v = y / 62.0;
                        let dmx = lx - MOON_X;
                        let dmy = y - MOON_Y;
                        let dm = (dmx * dmx + dmy * dmy).sqrt();
                        let halo = (-dm / 14.0).exp() * 0.22;
                        let veil = 0.9 + 0.2 * fbm(lx * 0.04, y * 0.07, 3);
                        cr = (0.012 + 0.04 * v * v) * veil + 0.6 * halo + 0.3 * g * g;
                        cg = (0.025 + 0.06 * v * v) * veil + 0.7 * halo + 0.17 * g * g;
                        cb = (0.1 + 0.14 * v * v) * veil + 0.9 * halo + 0.06 * g * g;
                        let inside = smooth(5.6, 5.0, dm);
                        let ox = lx - (MOON_X - 2.2);
                        let oy = y - (MOON_Y - 1.6);
                        let cut = smooth(4.6, 5.4, (ox * ox + oy * oy).sqrt());
                        let a = inside * cut;
                        if a > 0.01 {
                            mat[k] = MOONM;
                            cr = mix(cr, 1.0, a);
                            cg = mix(cg, 0.97, a);
                            cb = mix(cb, 0.86, a);
                        }
                    }
                    FAR => {
                        cr = 0.02 + 0.02 * s + 0.15 * g;
                        cg = 0.025 + 0.025 * s + 0.09 * g;
                        cb = 0.06 + 0.03 * s + 0.03 * g;
                    }
                    HILL => {
                        cr = 0.03 + 0.04 * s + 0.3 * g;
                        cg = 0.03 + 0.03 * s + 0.17 * g;
                        cb = 0.05 + 0.03 * s + 0.05 * g;
                    }
                    STONE => {
                        if s < 0.7 {
                            let t = s / 0.7;
                            cr = mix(0.32, 0.86, t);
                            cg = mix(0.17, 0.56, t);
                            cb = mix(0.06, 0.24, t);
                        } else {
                            let t = (s - 0.7) / 0.4;
                            cr = mix(0.86, 1.0, t);
                            cg = mix(0.56, 0.86, t);
                            cb = mix(0.24, 0.55, t);
                        }
                    }
                    DOME => {
                        cr = 0.75 + 0.25 * s;
                        cg = 0.5 + 0.38 * s;
                        cb = 0.2 + 0.32 * s;
                    }
                    WINDOW => {
                        if s > 0.8 {
                            cr = 1.0;
                            cg = 0.78;
                            cb = 0.42;
                        } else {
                            cr = 0.2 + 0.2 * s;
                            cg = 0.08 + 0.08 * s;
                            cb = 0.04;
                        }
                    }
                    WALL => {
                        cr = 0.78 * s;
                        cg = 0.52 * s;
                        cb = 0.24 * s;
                    }
                    LAMP => {
                        cr = 1.0;
                        cg = 0.9 * s + 0.05;
                        cb = 0.6 * s;
                    }
                    GARDEN => {
                        cr = 0.13 + 0.08 * s;
                        cg = 0.26 + 0.14 * s;
                        cb = 0.07 + 0.04 * s;
                    }
                    _ => {}
                }
                br[k] = cr;
                bg[k] = cg;
                bb[k] = cb;
            }
        }

        let lut = PaletteLut::new(&PALETTE);
        let mut static_cells = vec![255u8; N * 4];
        let mut stars = Vec::new();
        let mut lamps = Vec::new();
        let mut water = Vec::new();

        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..W {
                let k = r * W + x;
                let lx = (x as f32 + 0.5) * INV_S;
                let cr = br[k];
                let cg = bg[k];
                let cb = bb[k];
                let m = mat[k];

                if r < WATER || (r < ISLE_BASE && m != AIR) {
                    let floor = if m == AIR {
                        0.04
                    } else if m == FAR || m == HILL {
                        0.0
                    } else if m == GARDEN {
                        0.1
                    } else {
                        0.2
                    };
                    let peak = cr.max(cg).max(cb).max(1e-4);
                    let level = clamp01(floor + (1.0 - floor) * fast_pow085(peak) * 0.95);
                    lut.write_halftone(&mut static_cells, k, r, x, cr, cg, cb, level, peak);

                    if m == AIR && y < 46.0 {
                        let dmx = lx - MOON_X;
                        let dmy = y - MOON_Y;
                        if dmx * dmx + dmy * dmy > 64.0 && hash(x as i32, (r * 3 + 7) as i32) > 0.984 {
                            stars.push(StarCell {
                                k,
                                r,
                                x,
                                cr,
                                cg,
                                cb,
                                freq: 1.3 + hash(x as i32, r as i32) * 3.0,
                                phase: hash(r as i32, x as i32) * 6.28,
                                amp: smooth(46.0, 14.0, y),
                            });
                        }
                    } else if m == LAMP {
                        lamps.push(LampCell {
                            k,
                            r,
                            x,
                            cr,
                            cg,
                            cb,
                            freq: 4.0,
                            phase: lx * 1.7,
                            base: 0.85,
                            amp: 0.15,
                            floor: 0.2,
                        });
                    } else if m == WINDOW && cr > 0.9 {
                        lamps.push(LampCell {
                            k,
                            r,
                            x,
                            cr,
                            cg,
                            cb,
                            freq: 2.5,
                            phase: lx * 0.9 + y,
                            base: 0.9,
                            amp: 0.1,
                            floor: 0.2,
                        });
                    }
                } else {
                    let below = r >= ISLE_BASE;
                    let d = y - 62.0;
                    let v = d / 38.0;
                    let on_isle = below && r < ISLE_BASE + 8 && mat[(2 * ISLE_BASE - 1 - r) * W + x] != AIR;
                    let my = if on_isle {
                        2 * ISLE_BASE - 1 - r
                    } else {
                        (2 * WATER).saturating_sub(1 + r)
                    };
                    let hug = if !on_isle && r < ISLE_TOP && lx >= 54.0 && lx <= 100.0 {
                        0.25
                    } else {
                        1.0
                    };
                    let q = (lx - MOON_X) / (2.0 + d * 0.25);
                    water.push(WaterCell {
                        k,
                        r,
                        x,
                        lx,
                        y,
                        my,
                        wob_amp: 0.5 + 0.06 * d,
                        wob_phase: y * 1.25 + 1.7 * noise2(lx * 0.05, y * 0.3),
                        wob2_amp: 0.6 * (1.0 + 0.05 * d),
                        keep_base: (if on_isle { 0.45 } else { 0.55 - 0.2 * v }) * hug,
                        road_glint: (-q * q).exp() * 0.6,
                        cb_base: 0.06 - 0.02 * v,
                        fade: smooth(100.0, 82.0, y),
                    });
                }
            }
        }

        Self {
            lut,
            br,
            bg,
            bb,
            static_cells,
            stars,
            lamps,
            water,
        }
    }

    pub fn render(&mut self, t: f32, cells: &mut [u8]) {
        cells.copy_from_slice(&self.static_cells);

        for st in &self.stars {
            let tw = 0.55 + 0.45 * fast_sin(t * st.freq + st.phase);
            let s = (0.45 + 0.55 * tw) * st.amp;
            let cr = st.cr.max(s * 0.9);
            let cg = st.cg.max(s * 0.93);
            let cb = st.cb.max(s);
            let peak = cr.max(cg).max(cb).max(1e-4);
            let level = clamp01(0.04 + 0.96 * fast_pow085(peak) * 0.95);
            self.lut.write_halftone(cells, st.k, st.r, st.x, cr, cg, cb, level, peak);
        }

        for lm in &self.lamps {
            let f = lm.base + lm.amp * fast_sin(t * lm.freq + lm.phase);
            let cr = lm.cr * f;
            let cg = lm.cg * f;
            let cb = lm.cb * f;
            let peak = cr.max(cg).max(cb).max(1e-4);
            let level = clamp01(lm.floor + (1.0 - lm.floor) * fast_pow085(peak) * 0.95);
            self.lut.write_halftone(cells, lm.k, lm.r, lm.x, cr, cg, cb, level, peak);
        }

        let birds: [(f32, f32, f32, f32); 5] = [
            (20.0, 18.0, 6.0, 9.0),
            (70.0, 12.0, 4.5, 7.0),
            (120.0, 20.0, 5.5, 8.0),
            (160.0, 9.0, 3.8, 6.0),
            (40.0, 8.0, 5.0, 10.0),
        ];
        let span = 230.0f32;
        for &(bx0, by0, sp, fl) in &birds {
            let bx = (((bx0 + sp * t).rem_euclid(span) - 15.0) * SCALE).round() as i32;
            let by = ((by0 + 2.0 * fast_sin(t * 0.7 + bx0)) * SCALE).round() as i32;
            let up = if fast_sin(t * fl + bx0) > 0.0 { 1 } else { 0 };
            let offsets = [(0, 0), (-1, -up), (1, -up), (-2, up - 1), (2, up - 1)];
            for (dx, dy) in offsets {
                let x = bx + dx;
                let r = by + dy;
                if x >= 0 && x < W as i32 && r >= 0 && r < WATER as i32 {
                    let b = if dx == 0 { 1.0 } else { 0.8 };
                    let cr = 0.55 * b;
                    let cg = 0.4 * b;
                    let cb = 0.3 * b;
                    let peak = cr;
                    let level = clamp01(0.04 + 0.96 * fast_pow085(peak) * 0.95);
                    self.lut.write_halftone(
                        cells,
                        r as usize * W + x as usize,
                        r as usize,
                        x as usize,
                        cr,
                        cg,
                        cb,
                        level,
                        peak,
                    );
                }
            }
        }

        let t21 = t * 2.1;
        let t01 = t * 0.1;
        let t03 = t * 0.3;
        let t005 = t * 0.05;
        let t06 = t * 0.6;
        let t02 = t * 0.2;
        let t05 = t * 0.5;
        let max_sx = (W as f32) - 1.001;

        for w in &self.water {
            let wob = w.wob_amp * fast_sin(w.wob_phase - t21)
                + w.wob2_amp * (noise2(w.lx * 0.03 + t01, w.y * 0.5 - t03) - 0.5);
            let sx = ((w.lx + wob) * SCALE - 0.5).clamp(0.0, max_sx);
            let ix = sx as usize;
            let fx = sx - ix as f32;
            let i0 = w.my * W + ix;
            unsafe {
                let rr = *self.br.get_unchecked(i0)
                    + (*self.br.get_unchecked(i0 + 1) - *self.br.get_unchecked(i0)) * fx;
                let rg = *self.bg.get_unchecked(i0)
                    + (*self.bg.get_unchecked(i0 + 1) - *self.bg.get_unchecked(i0)) * fx;
                let rb = *self.bb.get_unchecked(i0)
                    + (*self.bb.get_unchecked(i0 + 1) - *self.bb.get_unchecked(i0)) * fx;
                let streak = 0.15 + 0.85 * smooth(0.3, 0.7, noise2(w.lx * 0.045 + t005, w.y * 0.8 - t06));
                let keep = w.keep_base * streak;
                let under = 1.0 - (rr * keep * 4.0).min(1.0);
                let glint = smooth(0.72, 0.9, noise2(w.lx * 0.25 - t02, w.y * 1.1 + t05)) * w.road_glint;
                let cr = 0.01 * under + rr * keep + glint * 0.9;
                let cg = 0.02 * under + rg * keep + glint * 0.92;
                let cb = w.cb_base * under + rb * keep + glint;
                let peak = cr.max(cg).max(cb).max(1e-4);
                let level = clamp01(0.07 + 0.93 * fast_pow085(peak) * 0.95) * w.fade;
                self.lut.write_halftone(cells, w.k, w.r, w.x, cr, cg, cb, level, peak);
            }
        }
    }
}
