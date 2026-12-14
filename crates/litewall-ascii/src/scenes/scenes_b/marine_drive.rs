use super::common::{
    clamp01, fast_exp, fast_pow085, fast_sin, fbm_p, hash, mix, noise, smooth,
    write_halftone_cell_peak, PaletteLut, BAYER, H, INV_S, N, SCALE, W,
};

const HZ: f32 = 40.0;
const HZ_U: usize = 60;
const TIP: f32 = 176.0;
const MOON_X: f32 = 189.0;
const MOON_Y: f32 = 13.0;
const MOON_R: f32 = 4.5;
const MARIA: [[f32; 3]; 3] = [[-1.4, -1.2, 1.6], [1.3, 0.8, 1.4], [-0.6, 2.0, 1.1]];
const SODIUM: [f32; 3] = [1.0, 0.56, 0.18];
const FLICK: usize = 6;
const CW: usize = 1200;

const SKY: u8 = 0;
const WATER: u8 = 1;
const FAR: u8 = 2;
const TOWER: u8 = 3;
const FRONT: u8 = 4;
const ROAD: u8 = 5;
const WALL: u8 = 6;
const POLE: u8 = 7;
const SHIP: u8 = 8;

const PALETTE: [[u8; 3]; 36] = [
    [0x18, 0x21, 0x3f], [0x20, 0x2c, 0x55], [0x2a, 0x39, 0x6d], [0x37, 0x4a, 0x88], [0x4a, 0x60, 0xa2], [0x68, 0x80, 0xbc],
    [0x2c, 0x21, 0x40], [0x3f, 0x2d, 0x58], [0x56, 0x39, 0x6b], [0x6e, 0x4a, 0x7a], [0x8a, 0x5f, 0x88],
    [0x5a, 0x2e, 0x3c], [0x7b, 0x40, 0x4c], [0x9e, 0x58, 0x58],
    [0x55, 0x30, 0x0f], [0x7d, 0x45, 0x15], [0xa9, 0x5c, 0x1b], [0xd2, 0x7a, 0x24], [0xee, 0x96, 0x31], [0xff, 0xb2, 0x46], [0xff, 0xcd, 0x6a], [0xff, 0xe3, 0x9c], [0xff, 0xf2, 0xcf],
    [0xff, 0xff, 0xff], [0xdc, 0xe6, 0xff], [0xa9, 0xbd, 0xe8],
    [0x6a, 0x18, 0x1b], [0xb2, 0x2a, 0x28], [0xff, 0x4b, 0x3e],
    [0x13, 0x2c, 0x38], [0x1c, 0x3f, 0x4f], [0x2a, 0x58, 0x68],
    [0x29, 0x28, 0x3a], [0x3c, 0x3a, 0x4c], [0x56, 0x52, 0x66], [0x79, 0x73, 0x8a],
];

struct Building {
    u0: f32,
    u1: f32,
    floors: i32,
    tone: f32,
    crown: bool,
}

#[inline]
fn shore_f(x: f32) -> f32 {
    50.0 + 34.0 * (1.0 - x / TIP).max(0.0).powf(2.2)
}

#[inline]
fn sc_f(x: f32) -> f32 {
    0.5 + 1.9 * (1.0 - x / TIP).max(0.0).powf(1.5)
}

#[inline]
fn sea_top(x: f32) -> f32 {
    if x <= TIP {
        shore_f(x)
    } else {
        HZ.max(50.0 - (x - TIP) * 1.6)
    }
}

#[inline]
fn wall_top_f(x: f32) -> f32 {
    shore_f(x) - sc_f(x).max(1.0)
}

#[inline]
fn road_top_f(x: f32) -> f32 {
    wall_top_f(x) - (1.5 * sc_f(x)).max(1.0)
}

#[inline]
fn glow_f(x: f32, y: f32) -> f32 {
    let over = 0.5 + 0.5 * smooth(TIP + 24.0, TIP - 16.0, x);
    let h = (HZ - y).max(0.0);
    over * ((-h / 4.0).exp() * 0.5 + (-h / 12.0).exp() * 0.12)
}

pub struct MarineDrive {
    lut: PaletteLut,
    mat: Vec<u8>,
    sr: Vec<f32>,
    sg: Vec<f32>,
    sb: Vec<f32>,
    flo: Vec<f32>,
    lane: Vec<u8>,
    sky_glow: Vec<f32>,
    flick: Vec<(usize, f32, f32, f32, bool, f32, f32)>,
    beacons: Vec<(isize, f32)>,
    lamp_i: Vec<f32>,
    lamp_w: Vec<f32>,
    flick_i: Vec<f32>,
    flick_w: Vec<f32>,
    refl_r: Vec<f32>,
    refl_g: Vec<f32>,
    refl_b: Vec<f32>,
    refl_fl: Vec<f32>,
    cover: Vec<f32>,
    clit: Vec<f32>,
    clear: Vec<f32>,
    u_end: f32,
    nb: usize,
    lane_a: Vec<f32>,
    lane_b: Vec<f32>,
    cars: Vec<(f32, f32, bool)>,
    bin_lo: [usize; W],
    bin_hi: [usize; W],
    col_a: [f32; W],
    col_b: [f32; W],
    bg_cells: Vec<u8>,
    sky_near: Vec<f32>,
    sky_moon_a: Vec<f32>,
    wat_road: Vec<f32>,
}

impl MarineDrive {
    pub fn new() -> Self {
        let lut = PaletteLut::new(&PALETTE);
        const STEP: f32 = 0.25;
        let n_u = ((TIP + 4.0) / STEP).ceil() as usize + 2;
        let mut u_tab = vec![0.0f32; n_u];
        for i in 1..n_u {
            let x = (i as f32 - 0.5) * STEP;
            let sl = (shore_f(x + 0.05) - shore_f(x - 0.05)) / 0.1;
            u_tab[i] = u_tab[i - 1] + ((1.0 + sl * sl).sqrt() * STEP) / sc_f(x);
        }
        let u_of = |x: f32| -> f32 {
            let f = (x / STEP).clamp(0.0, n_u as f32 - 1.001);
            let i = f as usize;
            u_tab[i] + (u_tab[i + 1] - u_tab[i]) * (f - i as f32)
        };
        let x_of_u = |u: f32| -> f32 {
            let mut lo = 0.0f32;
            let mut hi = TIP;
            for _ in 0..30 {
                let m = (lo + hi) * 0.5;
                if u_of(m) < u {
                    lo = m;
                } else {
                    hi = m;
                }
            }
            (lo + hi) * 0.5
        };
        let u_end = u_of(TIP);

        let mut lamps = Vec::new();
        let mut u = 0.6f32;
        while u < u_end - 0.4 {
            let lx = x_of_u(u);
            let s = sc_f(lx);
            lamps.push((lx, wall_top_f(lx) - 2.4 * s, s));
            u += 3.75;
        }

        let mut blds = Vec::new();
        let mut bu = -4.0f32;
        while bu < u_end {
            let i = blds.len() as i32;
            let w = 7.0 + 7.0 * hash(i, 21);
            let tall = (7.0 * smooth(26.0, 2.0, bu) * (0.6 + 0.4 * hash(i, 26))).round() as i32;
            blds.push(Building {
                u0: bu,
                u1: bu + w,
                floors: 5 + (hash(i, 22) * 4.0).floor() as i32 + tall,
                tone: 0.75 + 0.5 * hash(i, 23),
                crown: hash(i, 24) > 0.45,
            });
            bu += w + 0.4 + 1.8 * hash(i, 25);
        }

        let mut col_u = [0.0f32; W];
        let mut bld_at = [-1i16; W];
        for x in 0..W {
            let xc = (x as f32 + 0.5) * INV_S;
            col_u[x] = u_of(xc);
            if xc > TIP {
                continue;
            }
            for (i, b) in blds.iter().enumerate() {
                if col_u[x] >= b.u0 && col_u[x] < b.u1 {
                    bld_at[x] = i as i16;
                }
            }
        }

        const TOWERS: [(f32, f32, f32, bool); 12] = [
            (24.0, 4.5, 21.0, false),
            (97.0, 2.5, 27.0, true), (107.0, 2.0, 22.0, false), (118.0, 3.0, 30.0, false), (126.0, 2.0, 25.0, true),
            (136.0, 3.0, 23.0, false), (142.5, 2.0, 15.0, true), (149.0, 3.5, 27.0, false), (156.0, 2.5, 19.0, false),
            (162.0, 3.0, 12.0, true), (168.5, 2.5, 21.0, false), (173.0, 2.0, 28.0, true),
        ];

        let mut mat = vec![0u8; N];
        let mut sr = vec![0.0f32; N];
        let mut sg = vec![0.0f32; N];
        let mut sb = vec![0.0f32; N];
        let mut flo = vec![0.0f32; N];
        let mut lane = vec![0u8; N];
        let mut sky_glow = vec![0.0f32; N];
        let mut flick = Vec::new();
        let mut beacons = Vec::new();

        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..W {
                let k = r * W + x;
                let xc = (x as f32 + 0.5) * INV_S;
                if y >= sea_top(xc) {
                    mat[k] = WATER;
                    continue;
                }
                let mut m = SKY;
                let mut cr = 0.0f32;
                let mut cg = 0.0f32;
                let mut cb = 0.0f32;
                let mut fl = 0.15f32;

                let blk = ((xc + 40.0 * fbm_p(xc * 0.02, 5.0, 2, 0.0)) / 3.0).floor() as i32;
                let far_top = HZ - 0.4 - (0.4 + 5.0 * hash(blk, 7).powi(3)) * (0.5 + 0.5 * fbm_p(xc * 0.05, 2.0, 2, 0.0));
                if xc < TIP + 7.0 && y >= far_top {
                    m = FAR;
                    let g = glow_f(xc, HZ - 2.0);
                    cr = 0.03 + 0.05 * g;
                    cg = 0.04 + 0.03 * g;
                    cb = 0.08 + 0.02 * g;
                    if hash(x as i32 * 3 + 1, r as i32 * 7 + 2) < 0.035 {
                        let v = 0.25 + 0.45 * hash(x as i32, r as i32 * 5 + 9);
                        let cool = hash(x as i32 * 5, r as i32) < 0.3;
                        cr += v * if cool { 0.8 } else { 1.0 };
                        cg += v * if cool { 0.85 } else { 0.7 };
                        cb += v * if cool { 1.0 } else { 0.4 };
                    }
                    fl = 0.08;
                }

                for (ti, &(tx, hw, top, warm)) in TOWERS.iter().enumerate() {
                    let dx = xc - tx;
                    if dx.abs() > hw || y < top {
                        continue;
                    }
                    m = TOWER;
                    cr = 0.015;
                    cg = 0.018;
                    cb = 0.035;
                    if dx > hw - 1.0 {
                        cr += 0.04;
                        cg += 0.055;
                        cb += 0.1;
                    }
                    let g = glow_f(xc, y) * 0.2;
                    cr += g * 0.42;
                    cg += g * 0.21;
                    cb += g * 0.1;
                    let fr = (y - top).floor() as i32;
                    if fr == 0 {
                        cr += 0.08;
                        cg += 0.1;
                        cb += 0.16;
                    } else if fr > 0 && fr % 2 == 1 && dx.abs() < hw - 0.5 {
                        let seg = ((xc - tx + hw) / 3.0).floor() as i32;
                        let h = hash(ti as i32 * 17 + seg, (y.floor() as i32) * 13 + 3);
                        if h < 0.5 {
                            let v = 0.4 + 0.3 * hash(ti as i32 * 7 + seg, y.floor() as i32);
                            let cool = if warm { h < 0.1 } else { h > 0.1 };
                            cr += v * if cool { 0.72 } else { 1.0 };
                            cg += v * if cool { 0.84 } else { 0.72 };
                            cb += v * if cool { 1.0 } else { 0.42 };
                        }
                    }
                    if fr == 0 && dx.abs() < 0.6 && top < 20.0 {
                        beacons.push((k as isize - W as isize, ti as f32 * 1.7));
                    }
                    fl = 0.03;
                }

                if xc <= TIP {
                    let s = sc_f(xc);
                    let wt = wall_top_f(xc);
                    let rt = road_top_f(xc);
                    let bi = bld_at[x];
                    if bi >= 0 && y < rt {
                        let b = &blds[bi as usize];
                        let uu = col_u[x] - b.u0;
                        let bw = b.u1 - b.u0;
                        let f = (rt - y) / s;
                        let mut hgt = b.floors as f32 * 1.7 + 1.1;
                        if b.crown && uu > bw * 0.32 && uu < bw * 0.68 {
                            hgt += 1.6;
                        }
                        if f < hgt {
                            m = FRONT;
                            let edge = uu < 0.5 || uu > bw - 0.5;
                            let t0 = b.tone * if edge { 1.35 } else { 1.0 };
                            cr = 0.03 * t0;
                            cg = 0.035 * t0;
                            cb = 0.06 * t0;
                            let up = (-f / 2.0).exp() * 0.16;
                            cr += up * SODIUM[0];
                            cg += up * SODIUM[1];
                            cb += up * SODIUM[2];
                            if f > hgt - 0.6 / s || (f > b.floors as f32 * 1.7 + 0.6 && f < b.floors as f32 * 1.7 + 0.6 + 0.5 / s) {
                                cr += 0.1;
                                cg += 0.13;
                                cb += 0.22;
                            }
                            if uu > bw - 0.7 / s - 0.2 {
                                cr += 0.04;
                                cg += 0.06;
                                cb += 0.12;
                            }
                            let fi = ((f - 0.9) / 1.7).floor() as i32;
                            let ff = (f - 0.9) - fi as f32 * 1.7;
                            let col = ((uu - 0.3) / 1.5).floor() as i32;
                            let cu = uu - 0.3 - col as f32 * 1.5;
                            let fine = s * 1.7 >= 2.6;
                            let in_win = fi >= 0
                                && fi < b.floors
                                && uu > 0.7
                                && uu < bw - 0.7
                                && (!fine || (ff > 0.45 && ff < 1.35 && cu > 0.35 && cu < 1.15));
                            if in_win && !fine {
                                let v = 0.04 + 0.26 * hash(bi as i32 * 13 + (uu / 3.2).floor() as i32, fi * 7 + 1).powi(2);
                                cr += v;
                                cg += v * 0.8;
                                cb += v * 0.55;
                                if hash(x as i32 * 7 + 3, r as i32 * 11) < 0.035 {
                                    cr += 0.4;
                                    cg += 0.36;
                                    cb += 0.28;
                                }
                            } else if in_win {
                                let h = hash(bi as i32 * 97 + col, fi * 31 + 5);
                                if h < 0.3 {
                                    let v = 0.35 + 0.3 * hash(bi as i32 * 13 + col, fi);
                                    let kind = hash(bi as i32 * 7 + col, fi * 3 + 1);
                                    let (wr, wg, wb) = if kind < 0.25 { (0.82, 0.9, 1.0) } else { (1.0, 0.84, 0.58) };
                                    cr += v * wr;
                                    cg += v * wg;
                                    cb += v * wb;
                                    let fk = hash(bi as i32 * 5 + col, fi * 11 + 7);
                                    if fk < 0.07 {
                                        flick.push((k, v * wr, v * wg, v * wb, fk < 0.025, 0.3 + fk * 9.0, fk * 400.0));
                                    }
                                } else {
                                    cr *= 0.7;
                                    cg *= 0.7;
                                    cb *= 0.8;
                                }
                            }
                            fl = 0.03;
                        }
                    }
                    if y >= rt && y < wt {
                        m = ROAD;
                        cr = 0.07;
                        cg = 0.05;
                        cb = 0.05;
                        fl = 0.1;
                        let lf = (y - rt) / (wt - rt);
                        lane[k] = if wt - rt < 1.8 { 3 } else if lf < 0.5 { 1 } else { 2 };
                    } else if y >= wt {
                        m = WALL;
                        cr = 0.1;
                        cg = 0.09;
                        cb = 0.1;
                        fl = 0.1;
                    }
                    for &(lx, ly, ls) in &lamps {
                        if ls > 1.15 && (xc - lx).abs() < 0.5 && y > ly && y < wt {
                            m = POLE;
                            cr = 0.09;
                            cg = 0.08;
                            cb = 0.09;
                            fl = 0.1;
                        }
                    }
                }

                if m == SKY {
                    let v = y / HZ;
                    let g = glow_f(xc, y) * (1.0 + 0.6 * smooth(84.0, 98.0, xc) * smooth(186.0, 174.0, xc))
                        + 0.2 * (-(HZ - y).max(0.0) / 14.0).exp() * smooth(84.0, 104.0, xc) * smooth(188.0, 172.0, xc);
                    let veil = 0.88 + 0.24 * fbm_p(xc * 0.05, y * 0.08, 3, 0.0);
                    let vv = v.powf(1.4);
                    cr = (0.03 + 0.07 * vv) * veil + g * 0.42;
                    cg = (0.05 + 0.12 * vv) * veil + g * 0.22;
                    cb = (0.15 + 0.24 * vv) * veil + g * 0.1;
                    let hzn = (-(HZ - y).max(0.0) / 3.5).exp() * smooth(172.0, 186.0, xc) * 0.16;
                    cr += hzn * 0.6;
                    cg += hzn * 0.7;
                    cb += hzn * 0.95;

                    let dmx = xc - MOON_X;
                    let dmy = y - MOON_Y;
                    let dm = (dmx * dmx + dmy * dmy).sqrt();
                    let halo = (-dm / 22.0).exp() * 0.13 + (-dm / 6.0).exp() * 0.26;
                    cr += halo * 0.9;
                    cg += halo * 0.86;
                    cb += halo * 0.8;
                    let ring = 0.03 * smooth(4.6, 5.6, dm) * smooth(8.5, 6.5, dm);
                    cr -= ring;
                    cg -= ring;
                    cb -= ring * 0.8;
                    if dm < MOON_R {
                        let mut face = 0.9 + 0.1 * fbm_p(xc * 0.6, y * 0.6, 2, 0.0);
                        for &[mx, my, mr] in &MARIA {
                            let d2 = ((dmx - mx).powi(2) + (dmy - my).powi(2)) / (mr * mr);
                            if d2 < 1.0 {
                                face -= 0.14 * (1.0 - d2);
                            }
                        }
                        let a = smooth(MOON_R, MOON_R - 0.8, dm);
                        cr = mix(cr, face, a);
                        cg = mix(cg, face * 0.95, a);
                        cb = mix(cb, face * 0.86, a);
                    }
                    sky_glow[k] = g;
                }
                mat[k] = m;
                sr[k] = cr;
                sg[k] = cg;
                sb[k] = cb;
                flo[k] = fl;
            }
        }

        const SHIP_LIGHTS: [(usize, usize, f32, f32, f32); 9] = [
            (184, 35, 1.0, 1.0, 1.0), (190, 34, 1.0, 1.0, 1.0), (185, 37, 1.0, 0.78, 0.45),
            (187, 37, 1.0, 0.8, 0.5), (189, 36, 1.0, 0.82, 0.5), (191, 36, 1.0, 0.8, 0.5),
            (197, 36, 1.0, 1.0, 1.0), (196, 38, 1.0, 0.78, 0.45), (199, 38, 0.95, 0.22, 0.18),
        ];
        for r in (34.0 * SCALE) as usize..(40.0 * SCALE) as usize {
            let yr = (r as f32 + 0.5) * INV_S;
            for x in (180.0 * SCALE) as usize..W {
                let xr = (x as f32 + 0.5) * INV_S;
                let is_hull = (yr >= 38.0 && xr >= 182.0 && xr < 193.0)
                    || (yr >= 37.0 && yr < 38.0 && xr >= 183.0 && xr < 193.0)
                    || (yr >= 35.0 && yr < 37.0 && xr >= 189.0 && xr < 192.0)
                    || (yr >= 35.0 && yr < 37.0 && xr >= 184.0 && xr < 185.0)
                    || (yr >= 38.0 && xr >= 195.0 && xr < 200.0)
                    || (yr >= 37.0 && yr < 38.0 && xr >= 196.0 && xr < 198.0);
                if is_hull {
                    let k = r * W + x;
                    mat[k] = SHIP;
                    sr[k] = 0.002;
                    sg[k] = 0.002;
                    sb[k] = 0.004;
                    flo[k] = 0.0;
                }
            }
        }
        for &(lx, lr, cr, cg, cb) in &SHIP_LIGHTS {
            let x = ((lx as f32 * SCALE).round() as usize).min(W - 1);
            let r = (lr as f32 * SCALE).round() as usize;
            let k = r * W + x;
            mat[k] = SHIP;
            sr[k] = cr;
            sg[k] = cg;
            sb[k] = cb;
            flo[k] = 0.1;
        }

        let mut lamp_i = vec![0.0f32; N];
        let mut lamp_w = vec![0.0f32; N];
        let mut flick_i = vec![0.0f32; N];
        let mut flick_w = vec![0.0f32; N];
        let mut refl_r = vec![0.0f32; N];
        let mut refl_g = vec![0.0f32; N];
        let mut refl_b = vec![0.0f32; N];
        let mut refl_fl = vec![0.0f32; N];

        for (j, &(lx, ly, s)) in lamps.iter().enumerate() {
            let core = 0.34 + 0.3 * s;
            let halo = 0.4 + 0.4 * s;
            let spill = 1.2 + 1.5 * s;
            let rad = (spill * 3.2).ceil();
            let r_start = ((ly - rad) * SCALE).floor().max(0.0) as usize;
            let r_end = ((ly + rad) * SCALE).ceil().min(H as f32) as usize;
            let x_start = ((lx - rad) * SCALE).floor().max(0.0) as usize;
            let x_end = ((lx + rad) * SCALE).ceil().min(W as f32) as usize;
            for r in r_start..r_end {
                let py = (r as f32 + 0.5) * INV_S;
                for x in x_start..x_end {
                    let k = r * W + x;
                    if mat[k] == WATER {
                        continue;
                    }
                    let dx = (x as f32 + 0.5) * INV_S - lx;
                    let dy = py - ly;
                    let d = (dx * dx + dy * dy).sqrt();
                    let c = (-(d / core).powi(2)).exp() * 2.2;
                    let iv = c * 0.7 + (-d / halo).exp() * 0.24 + (-d / spill).exp() * 0.02;
                    let hv = c * 0.3;
                    if j == FLICK {
                        flick_i[k] += iv;
                        flick_w[k] += hv;
                    } else {
                        lamp_i[k] += iv;
                        lamp_w[k] += hv;
                    }
                }
            }
            let sy = shore_f(lx);
            let wj = 0.4 + 0.7 * s;
            let len = 2.0 + 8.0 * s;
            for r in (sy * SCALE).floor() as usize..H {
                let dy = (r as f32 + 0.5) * INV_S - sy;
                if dy < 0.0 {
                    continue;
                }
                let a = (-dy / (len * 1.7)).exp() * (0.3 + 0.15 * s) * smooth(-0.5, 1.5, dy);
                if a < 0.004 {
                    break;
                }
                let xs = ((lx - 3.0 * wj - 1.0) * SCALE).floor().max(0.0) as usize;
                let xe = ((lx + 3.0 * wj + 1.0) * SCALE).ceil().min(W as f32) as usize;
                for x in xs..xe {
                    let k = r * W + x;
                    if mat[k] != WATER {
                        continue;
                    }
                    let g = a * (-(((x as f32 + 0.5) * INV_S - lx) / wj).powi(2)).exp();
                    if j == FLICK {
                        refl_fl[k] += g;
                    } else {
                        refl_r[k] += g * SODIUM[0];
                        refl_g[k] += g * SODIUM[1];
                        refl_b[k] += g * SODIUM[2];
                    }
                }
            }
        }
        for k in 0..N {
            let m = mat[k];
            if m == WATER || m == SKY {
                continue;
            }
            sr[k] += lamp_i[k] * SODIUM[0] + lamp_w[k];
            sg[k] += lamp_i[k] * SODIUM[1] + lamp_w[k] * 0.95;
            sb[k] += lamp_i[k] * SODIUM[2] + lamp_w[k] * 0.8;
        }

        for &(lx, _, cr, cg, cb) in &SHIP_LIGHTS {
            let px_s = (lx as f32 * SCALE).round() as i32;
            for r in HZ_U..(HZ_U + (14.0 * SCALE) as usize) {
                let a = (-((r as f32 + 0.5) * INV_S - HZ) / 5.0).exp() * 0.35;
                for dx in -1i32..=1 {
                    let xx = px_s + dx;
                    if xx < 0 || xx >= W as i32 {
                        continue;
                    }
                    let k = r * W + xx as usize;
                    if mat[k] != WATER {
                        continue;
                    }
                    let g = a * (-(dx * dx) as f32 * 2.5).exp();
                    refl_r[k] += g * cr;
                    refl_g[k] += g * cg;
                    refl_b[k] += g * cb;
                }
            }
        }

        for r in 0..H {
            let py = (r as f32 + 0.5) * INV_S;
            for x in 0..W {
                let k = r * W + x;
                if mat[k] != WATER {
                    continue;
                }
                let px = (x as f32 + 0.5) * INV_S;
                let sy = sea_top(px);
                let d = py - sy;
                let mut ar = 0.0f32;
                let mut ag = 0.0f32;
                let mut ab = 0.0f32;
                let mut n = 0;
                for o in 0..3 {
                    let ym = ((sy - d * 0.55 - 0.3 - o as f32 * 0.7) * SCALE - 0.5).floor() as i32;
                    if ym < 0 {
                        continue;
                    }
                    let q = (ym as usize) * W + x;
                    if mat[q] == WATER {
                        continue;
                    }
                    n += 1;
                    if mat[q] == SKY {
                        ar += sr[q];
                        ag += sg[q];
                        ab += sb[q];
                    } else if mat[q] == TOWER || mat[q] == SHIP {
                        ar += (sr[q] - 0.25).max(0.0) * 0.6;
                        ag += (sg[q] - 0.25).max(0.0) * 0.6;
                        ab += (sb[q] - 0.25).max(0.0) * 0.6;
                    }
                }
                let a = 0.32 * (-d / 30.0).exp();
                if n > 0 {
                    let inv = a / n as f32;
                    refl_r[k] += ar * inv;
                    refl_g[k] += ag * inv;
                    refl_b[k] += ab * inv;
                }
                if px <= TIP + 4.0 {
                    let sh = 0.025 * (-d / 5.0).exp() * smooth(TIP + 4.0, TIP - 6.0, px);
                    refl_r[k] += sh * SODIUM[0];
                    refl_g[k] += sh * SODIUM[1];
                    refl_b[k] += sh * SODIUM[2];
                }
            }
        }

        let mut cover = vec![0.0f32; CW * HZ_U];
        let mut clit = vec![0.0f32; CW * HZ_U];
        let density = |x: f32, y: f32| -> f32 {
            let q = fbm_p(x * 0.01, y * 0.05, 3, 8.0);
            let d = fbm_p(x * 0.025 + q * 2.6, y * 0.07 + q * 1.3, 5, 20.0);
            let yb = y + 14.0 * (fbm_p(x * 0.005 + 3.0, 7.0, 2, 4.0) - 0.5);
            d + 0.05 * smooth(2.0, 14.0, yb) - 0.1 * smooth(6.0, 0.0, y) - 0.1 * smooth(22.0, HZ - 4.0, yb)
        };
        for r in 0..HZ_U {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..CW {
                let xf = (x as f32 + 0.5) * INV_S;
                let d = density(xf, y);
                cover[r * CW + x] = smooth(0.47, 0.62, d) * 0.9;
                clit[r * CW + x] = clamp01(0.5 + (d - density(xf - 1.0, y + 2.5)) * 9.0 - (d - 0.6) * 1.4);
            }
        }

        let mut clear = vec![0.0f32; N];
        for k in 0..N {
            let x = ((k % W) as f32 + 0.5) * INV_S;
            let y = ((k / W) as f32 + 0.5) * INV_S;
            clear[k] = 1.0 - 0.9 * smooth(84.0, 96.0, x) * smooth(186.0, 176.0, x) * smooth(20.0, 28.0, y);
        }

        const BIN: f32 = 0.2;
        const U0: f32 = -6.0;
        let nb = ((u_end + 12.0) / BIN).ceil() as usize;
        let mut cars = Vec::with_capacity(26);
        for i in 0..26 {
            cars.push((hash(i, 51) * (u_end + 12.0), 4.2 + 1.6 * hash(i, 52), (i & 1) != 0));
        }
        let mut bin_lo = [0usize; W];
        let mut bin_hi = [0usize; W];
        for x in 0..W {
            bin_lo[x] = ((u_of(x as f32 * INV_S) - U0) / BIN).floor().max(0.0) as usize;
            bin_hi[x] = (((u_of((x as f32 + 1.0) * INV_S) - U0) / BIN).floor().max(bin_lo[x] as f32) as usize).min(nb - 1);
        }

        let mut bg_cells = vec![0u8; N * 4];
        let mut sky_near = vec![0.0f32; N];
        let mut sky_moon_a = vec![0.0f32; N];
        let mut wat_road = vec![0.0f32; N];
        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            let bayer_row = (r & 3) * 4;
            for x in 0..W {
                let k = r * W + x;
                let px = (x as f32 + 0.5) * INV_S;
                let m = mat[k];
                if m == SKY {
                    let dmx = px - MOON_X;
                    let dmy = y - MOON_Y;
                    let dm = (dmx * dmx + dmy * dmy).sqrt();
                    sky_near[k] = (-dm / 16.0).exp();
                    sky_moon_a[k] = smooth(MOON_R, MOON_R + 4.0, dm) * (1.0 - 0.8 * smooth(27.0, 37.0, y));
                } else if m == WATER {
                    let rd = (px - MOON_X) / (0.8 + (y - HZ) * 0.12);
                    wat_road[k] = (-rd * rd).exp();
                } else if m != ROAD && flick_i[k] == 0.0 {
                    let cr = sr[k];
                    let cg = sg[k];
                    let cb = sb[k];
                    let floor = flo[k];
                    let peak = cr.max(cg).max(cb).max(1e-4);
                    let level = clamp01(floor + (1.0 - floor) * fast_pow085(peak) * 0.95);
                    let dither = BAYER[bayer_row + (x & 3)];
                    write_halftone_cell_peak(&mut bg_cells, k, cr, cg, cb, peak, level, dither, &lut);
                }
            }
        }

        Self {
            lut,
            mat,
            sr,
            sg,
            sb,
            flo,
            lane,
            sky_glow,
            flick,
            beacons,
            lamp_i,
            lamp_w,
            flick_i,
            flick_w,
            refl_r,
            refl_g,
            refl_b,
            refl_fl,
            cover,
            clit,
            clear,
            u_end,
            nb,
            lane_a: vec![0.0; nb],
            lane_b: vec![0.0; nb],
            cars,
            bin_lo,
            bin_hi,
            col_a: [0.0; W],
            col_b: [0.0; W],
            bg_cells,
            sky_near,
            sky_moon_a,
            wat_road,
        }
    }

    pub fn render(&mut self, t: f32, cells: &mut [u8]) {
        let drift = t * 1.3 * SCALE;
        let drift_i = drift.floor() as usize;
        let drift_f = drift - drift_i as f32;

        self.lane_a.fill(0.0);
        self.lane_b.fill(0.0);
        let span = self.u_end + 12.0;
        for &(p0, v, dir) in &self.cars {
            let p = (p0 + if dir { -v } else { v } * t).rem_euclid(span);
            let head = (p / 0.2).floor() as i32;
            let into = if dir { &mut self.lane_b } else { &mut self.lane_a };
            for i in 0..26i32 {
                let b = if dir { head + i } else { head - i };
                if b < 0 || b >= self.nb as i32 {
                    continue;
                }
                let e = fast_exp(-(i as f32) / 7.0) * if i < 2 { 1.3 } else { 0.85 };
                let bu = b as usize;
                if e > into[bu] {
                    into[bu] = e;
                }
            }
        }
        for x in 0..W {
            let mut a = 0.0f32;
            let mut b = 0.0f32;
            for i in self.bin_lo[x]..=self.bin_hi[x] {
                a = a.max(self.lane_a[i]);
                b = b.max(self.lane_b[i]);
            }
            self.col_a[x] = a;
            self.col_b[x] = b;
        }

        let sputter = fast_sin(t * 0.7) > 0.45;
        let lamp_on = if sputter {
            if hash((t * 9.0).floor() as i32, 77) > 0.45 { 1.0 } else { 0.15 }
        } else {
            1.0
        };

        cells.copy_from_slice(&self.bg_cells);

        let t01 = t * 0.1;
        let t05 = t * 0.5;
        let t02 = t * 0.2;
        let t10 = t * 1.0;
        let t03 = t * 0.3;
        let t14 = t * 1.4;
        let t07 = t * 0.7;
        let t13 = t * 1.3;

        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            let v_wat = (y - HZ) / (100.0 - HZ);
            let wob_amp = 1.4 + 4.5 * v_wat;
            let wat_fade = smooth(106.0, 92.0, y);
            let y_05 = y * 0.5 - t05;
            let y_10 = y * 1.0 - t10;
            let y_14 = y * 1.4 - t14;
            let y_32 = y * 0.32 - t07;
            let y_85 = y * 0.85 - t13;
            let row_off = r * W;
            let row_c = r * CW;
            let bayer_row = (r & 3) * 4;

            for x in 0..W {
                let k = row_off + x;
                let m = self.mat[k];
                if m != SKY && m != WATER && m != ROAD && self.flick_i[k] == 0.0 {
                    continue;
                }
                let px = (x as f32 + 0.5) * INV_S;
                let mut cr = self.sr[k];
                let mut cg = self.sg[k];
                let mut cb = self.sb[k];
                let mut floor = self.flo[k];
                let mut fade = 1.0f32;

                if m == SKY {
                    let ix = x + drift_i;
                    let i0 = row_c + (ix % CW);
                    let i1 = row_c + ((ix + 1) % CW);
                    let c = (self.cover[i0] + (self.cover[i1] - self.cover[i0]) * drift_f) * self.clear[k];
                    if c > 0.01 {
                        let l = self.clit[i0] + (self.clit[i1] - self.clit[i0]) * drift_f;
                        let g = self.sky_glow[k];
                        let near = self.sky_near[k];
                        let b = clamp01(0.1 + l * (0.42 + 0.9 * g + 0.5 * near));
                        let (kr, kg, kb) = if b < 0.5 {
                            (mix(0.05, 0.22, b * 2.0), mix(0.06, 0.26, b * 2.0), mix(0.15, 0.44, b * 2.0))
                        } else {
                            (mix(0.22, 0.9, b * 2.0 - 1.0), mix(0.26, 0.88, b * 2.0 - 1.0), mix(0.44, 0.92, b * 2.0 - 1.0))
                        };
                        let a = (c * 1.1).min(1.0) * self.sky_moon_a[k];
                        cr = mix(cr, kr, a);
                        cg = mix(cg, kg, a);
                        cb = mix(cb, kb, a);
                    } else if y < HZ - 14.0 && hash(x as i32, r as i32 * 3 + 11) > 0.993 {
                        let tw = 0.3 + 0.2 * fast_sin(t * (1.3 + hash(x as i32, r as i32) * 2.5) + hash(r as i32, x as i32) * 6.28);
                        cr = cr.max(tw * 0.9);
                        cg = cg.max(tw * 0.9);
                        cb = cb.max(tw);
                    }
                    let li = self.lamp_i[k];
                    let lw = self.lamp_w[k];
                    cr += li * SODIUM[0] + lw;
                    cg += li * SODIUM[1] + lw * 0.95;
                    cb += li * SODIUM[2] + lw * 0.8;
                    floor = 0.14;
                } else if m == WATER {
                    let w = 0.6 * noise(px * 0.06 + t01, y_05)
                        + 0.4 * noise(px * 0.18 - t02, y_10);
                    let swell = 0.45 + 0.95 * w;
                    let open = 0.85 + 0.3 * (px / 200.0);
                    cr = (0.05 - 0.01 * v_wat) * swell * open;
                    cg = (0.095 - 0.015 * v_wat) * swell * open;
                    cb = (0.23 - 0.03 * v_wat) * swell * open;

                    let road = self.wat_road[k];
                    let glint = smooth(0.52, 0.8, 0.45 * w + 0.55 * noise(px * 0.3 + t03, y_14)) * road;
                    cr += 0.9 * glint + 0.03 * road;
                    cg += 0.88 * glint + 0.035 * road;
                    cb += 0.8 * glint + 0.05 * road;

                    let wob = (noise(px * 0.05 + 7.0, y_32) - 0.5) * wob_amp;
                    let sx = ((px + wob) * SCALE - 0.5).clamp(0.0, W as f32 - 1.001);
                    let sx_i = sx as usize;
                    let fx = sx - sx_i as f32;
                    let i0 = row_off + sx_i;
                    let dash = 0.45 + 0.9 * smooth(0.2, 0.55, noise(px * 0.16 + 3.0, y_85));
                    let fl = (self.refl_fl[i0] + (self.refl_fl[i0 + 1] - self.refl_fl[i0]) * fx) * dash * lamp_on;
                    let rr = (self.refl_r[i0] + (self.refl_r[i0 + 1] - self.refl_r[i0]) * fx) * dash + fl * SODIUM[0];
                    let rg = (self.refl_g[i0] + (self.refl_g[i0 + 1] - self.refl_g[i0]) * fx) * dash + fl * SODIUM[1];
                    let rb = (self.refl_b[i0] + (self.refl_b[i0 + 1] - self.refl_b[i0]) * fx) * dash + fl * SODIUM[2];
                    let kill = 1.0 - 0.9 * clamp01((rr - rb) * 3.0);
                    cr = cr * kill + rr;
                    cg = cg * kill + rg;
                    cb = cb * kill + rb;
                    floor = 0.16;
                    fade = wat_fade;
                } else if m == ROAD {
                    let l = self.lane[k];
                    let a = if (l & 1) != 0 { self.col_a[x] } else { 0.0 };
                    let b = if (l & 2) != 0 { self.col_b[x] } else { 0.0 };
                    cr += a * 0.8 + b * 1.0;
                    cg += a * 0.1 + b * 0.9;
                    cb += a * 0.08 + b * 0.72;
                }

                if m != WATER {
                    let f = self.flick_i[k] * lamp_on;
                    let fw = self.flick_w[k] * lamp_on;
                    if f != 0.0 {
                        cr += f * SODIUM[0] + fw;
                        cg += f * SODIUM[1] + fw * 0.95;
                        cb += f * SODIUM[2] + fw * 0.8;
                    }
                }

                let peak = cr.max(cg).max(cb).max(1e-4);
                let level = clamp01(floor + (1.0 - floor) * fast_pow085(peak) * 0.95) * fade;
                let dither = BAYER[bayer_row + (x & 3)];
                write_halftone_cell_peak(cells, k, cr, cg, cb, peak, level, dither, &self.lut);
            }
        }

        for &(k, wr, wg, wb, kind, rate, ph) in &self.flick {
            let (cr, cg, cb) = if kind {
                let f = 0.5 + 0.5 * fast_sin(t * 11.0 + ph) * fast_sin(t * 4.3 + ph * 2.0);
                ((self.sr[k] - wr + f * wr * 0.45).max(0.0), (self.sg[k] - wg + f * wr * 0.6).max(0.0), (self.sb[k] - wb + f * wr).max(0.0))
            } else {
                let f = if fast_sin(t * rate * 0.5 + ph) > -0.6 { 1.0 } else { 0.0 };
                ((self.sr[k] - wr * (1.0 - f)).max(0.0), (self.sg[k] - wg * (1.0 - f)).max(0.0), (self.sb[k] - wb * (1.0 - f)).max(0.0))
            };
            let r = k / W;
            let x = k - r * W;
            let peak = cr.max(cg).max(cb).max(1e-4);
            let level = clamp01(0.08 + (1.0 - 0.08) * fast_pow085(peak) * 0.95);
            let dither = BAYER[(r & 3) * 4 + (x & 3)];
            write_halftone_cell_peak(cells, k, cr, cg, cb, peak, level, dither, &self.lut);
        }

        for &(k_s, ph) in &self.beacons {
            if k_s < 0 {
                continue;
            }
            let k = k_s as usize;
            let on = fast_sin(t * 2.4 + ph) > 0.3;
            let (cr, cg, cb): (f32, f32, f32) = if on { (1.0, 0.2, 0.15) } else { (0.3, 0.06, 0.05) };
            let r = k / W;
            let x = k - r * W;
            let peak = cr.max(cg).max(cb).max(1e-4);
            let level = clamp01(0.1 + (1.0 - 0.1) * fast_pow085(peak) * 0.95);
            let dither = BAYER[(r & 3) * 4 + (x & 3)];
            write_halftone_cell_peak(cells, k, cr, cg, cb, peak, level, dither, &self.lut);
        }
    }
}
