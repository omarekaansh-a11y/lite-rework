use super::common::{
    clamp01, fast_cos, fast_exp, fast_sin, fbm, fbm_wrap, hash, mix, noise, smooth, PaletteLut,
    BAYER, H, INV_COVER, INV_S, N, SCALE, W,
};

const LOG_W: f32 = 200.0;
const LOG_H: f32 = 100.0;
const HZ: usize = 96;
const HZ_F: f32 = 64.0;
const SUN_X: f32 = 30.0;
const SUN_Y: f32 = 70.0;
const BASE_F: f32 = 45.0;

const SKY: u8 = 0;
const PLAIN: u8 = 1;
const FIELD: u8 = 2;
const ROAD: u8 = 3;
const HOUSE: u8 = 4;
const ROOF: u8 = 5;
const PANE: u8 = 6;
const TREE: u8 = 7;
const PUMP: u8 = 8;
const BELT: u8 = 9;

const TW: usize = 512;
const GW: usize = 512;
const CW: usize = 400;
const RW: usize = 256;
const FLASH_PERIOD: f32 = 3.1;
const FL_PERIOD: f32 = 1.6;

const PALETTE: [u32; 42] = [
    0x0f0c20, 0x141029, 0x1c1638, 0x261c4a, 0x32235a, 0x40306c, 0x53407e, 0x6a5590, 0x8670a6,
    0x7a6288, 0x9a7890, 0xb98e94,
    0xe6a890, 0xf2bca8, 0xf7d6a8, 0xfbe8c6,
    0xf8b070, 0xe88a4c, 0xc8643a, 0x9a4630, 0x6a3226,
    0xf0c868, 0xd8a447, 0xb7843a, 0x8c6230, 0x5e4226, 0x3a2a1c, 0x261c14,
    0x181a2c, 0x2a3048, 0x3a4260, 0x4f5878, 0x6a7392, 0x8890ae, 0xa2aabd, 0x5d5878, 0x7c7598,
    0xa6a2c8, 0xd6d2fa, 0xf4f2ff,
    0xffe08a, 0xffb84a,
];

const STALK_RGB: [u8; 3] = [0x8c, 0x62, 0x30];

#[inline]
fn dome(dx: f32, dy: f32, r: f32) -> f32 {
    let q = 1.0 - dx * dx - dy * dy;
    if q > 0.0 {
        r * q.sqrt()
    } else {
        0.0
    }
}

#[inline]
fn seg_dist(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let dx = bx - ax;
    let dy = by - ay;
    let denom = dx * dx + dy * dy;
    let k = clamp01(((px - ax) * dx + (py - ay) * dy) / if denom != 0.0 { denom } else { 1.0 });
    let ex = px - ax - dx * k;
    let ey = py - ay - dy * k;
    ex.hypot(ey)
}

#[inline]
fn tower_c(y: f32) -> f32 {
    138.0 + (BASE_F - y) * 0.14
}
#[inline]
fn tower_hw(y: f32) -> f32 {
    23.0 - (BASE_F - y) * 0.08
}
#[inline]
fn anvil_top(x: f32) -> f32 {
    7.5 + 2.5 * smooth(150.0, 210.0, x) + 3.0 * smooth(112.0, 58.0, x)
}
#[inline]
fn anvil_bot(x: f32) -> f32 {
    21.0 - 9.0 * smooth(124.0, 62.0, x) - 7.0 * smooth(152.0, 210.0, x)
}
#[inline]
fn glow_sun(x: f32, y: f32) -> f32 {
    let dx1 = (x - SUN_X) / 48.0;
    let dy1 = (y - SUN_Y) / 10.0;
    let dx2 = (x - SUN_X) / 95.0;
    let dy2 = (y - SUN_Y) / 20.0;
    (-dx1 * dx1 - dy1 * dy1).exp() * 0.9 + (-dx2 * dx2 - dy2 * dy2).exp() * 0.26
}
#[inline]
fn ground_y(x: f32) -> f32 {
    HZ_F + 3.0 - 1.2 * smooth(20.0, 70.0, x) * smooth(110.0, 70.0, x)
}
#[inline]
fn shelf_top(x: f32) -> f32 {
    BASE_F - 2.4 + 1.2 * (noise(x * 0.2, 8.1) - 0.5)
}
#[inline]
fn shelf_bot(x: f32) -> f32 {
    BASE_F + 2.4 + 1.8 * (fbm(x * 0.12, 8.7, 2) - 0.5) - 2.0 * smooth(184.0, 199.0, x) - 2.0 * smooth(114.0, 104.0, x)
}
#[inline]
fn shelf_on(x: f32) -> f32 {
    smooth(103.0, 112.0, x) * smooth(199.0, 190.0, x)
}
#[inline]
fn road_c(p: f32) -> f32 {
    57.0 + 62.0 * p.powf(1.25)
}
#[inline]
fn road_w(p: f32) -> f32 {
    0.6 + 12.0 * p
}

struct Bolt {
    x: f32,
    field: Vec<f32>,
}

struct Flash {
    i: f32,
    bolt_idx: Option<usize>,
    cx: f32,
    cy: f32,
    bolt_on: f32,
    inside: bool,
}

pub struct StormPlains {
    lut: PaletteLut,
    sr: Vec<f32>,
    sg: Vec<f32>,
    sb: Vec<f32>,
    mat: Vec<u8>,
    cloud: Vec<f32>,
    dark: Vec<f32>,
    floor_of: Vec<f32>,
    jit: Vec<f32>,
    wheat: Vec<f32>,
    persp: Vec<f32>,
    field_light: Vec<f32>,
    gust: Vec<f32>,
    streak: Vec<f32>,
    stars: Vec<(usize, f32, f32, f32)>,
    star_buf: Vec<f32>,
    ears: Vec<(f32, i32, f32, f32, i32)>,
    ear: Vec<f32>,
    touched: Vec<usize>,
    shafts: Vec<f32>,
    col_phase: Vec<f32>,
    col_speed: Vec<f32>,
    rain_top: Vec<f32>,
    rain_on: Vec<f32>,
    bolts: Vec<Bolt>,
    hb: f32,
    pump_y: f32,
    static_cells: Vec<u8>,
    is_static_mat: Vec<u8>,
    sky_sun: Vec<f32>,
    ear_sun_w: Vec<f32>,
    row_fade: Vec<f32>,
    lamp_glow: Vec<f32>,
}

impl StormPlains {
    pub fn new() -> Self {
        let mut puffs: Vec<(f32, f32, f32, f32, bool)> = Vec::new();
        let mut seed = 1i32;
        let mut rnd = || {
            let v = hash(seed, 911);
            seed += 1;
            v
        };
        let mut y = BASE_F - 4.5;
        while y > 14.0 {
            let cx = tower_c(y);
            let hw = tower_hw(y);
            let n = ((hw * 2.0) / 11.0).round().max(2.0) as usize;
            for i in 0..n {
                let u = ((i as f32 + 0.5) / n as f32) * 2.0 - 1.0;
                let rr = 7.0 + rnd() * 4.0;
                puffs.push((
                    cx + u * (hw - rr * 0.55) + (rnd() - 0.5) * 3.0,
                    y + (rnd() - 0.5) * 2.0,
                    rr,
                    4.0 * (1.0 - u * u * 0.85).sqrt(),
                    true,
                ));
            }
            y -= 4.4;
        }
        puffs.push((141.0, 8.5, 9.0, 2.0, false));
        puffs.push((133.0, 9.5, 6.0, 1.0, false));
        puffs.push((149.0, 10.0, 6.0, 1.0, false));
        for &(cx, top, w) in &[(104.0f32, 27.0f32, 9.0f32), (89.0, 34.0, 6.5), (77.0, 40.5, 3.8)] {
            let mut yy = BASE_F - w * 0.4;
            while yy > top + w * 0.6 {
                puffs.push((cx + (rnd() - 0.5) * w * 0.6, yy, w * (0.75 + rnd() * 0.2), 1.0, true));
                yy -= w * 0.75;
            }
            puffs.push((cx - w * 0.35, top + w * 0.75, w * 0.62, 1.0, true));
            puffs.push((cx + w * 0.3, top + w * 0.6, w * 0.7, 1.5, true));
            puffs.push((cx, top + w * 0.45, w * 0.55, 2.0, true));
        }
        let mut x_p = 66.0f32;
        while x_p < 126.0 {
            puffs.push((
                x_p,
                BASE_F - 1.8 - rnd() * 1.2,
                3.0 + rnd() * 1.6 + 1.6 * smooth(70.0, 110.0, x_p),
                0.4,
                true,
            ));
            x_p += 3.2 + rnd() * 1.6;
        }

        let sx = W + 4;
        let sy = ((BASE_F + 8.0) * SCALE).ceil() as usize;
        let mut sh = vec![0.0f32; sx * sy];
        let mut anv = vec![0.0f32; sx * sy];
        let mut lip = vec![0.0f32; sx * sy];
        for r in 0..sy {
            let y = (r as f32 + 0.5) * INV_S;
            for i in 0..sx {
                let x = (i as f32 - 2.0 + 0.5) * INV_S;
                let mut tower = 0.0f32;
                let cut = smooth(BASE_F + 1.0, BASE_F - 1.5, y + 1.2 * (noise(x * 0.15, 3.3) - 0.5));
                for &(px, py, pr, pz, flat) in &puffs {
                    let dx = (x - px) / pr;
                    let dy = (y - py) / pr;
                    if dx * dx + dy * dy >= 1.0 {
                        continue;
                    }
                    let v = (pr * 0.6 + pz) * (1.0 - dx * dx - dy * dy).sqrt() * if flat { cut } else { 1.0 };
                    if v > tower {
                        tower = v;
                    }
                }
                let fib = fbm(x * 0.035, y * 0.2, 3) - 0.5;
                let top = anvil_top(x) + 2.2 * fib;
                let bot = anvil_bot(x) - 1.5 * fib - 3.0 * (fbm(x * 0.2, 7.0, 2) - 0.5);
                let mid = (top + bot) / 2.0;
                let half = ((bot - top) / 2.0).max(0.5);
                let mut anvil = dome(0.0, (y - mid) / half, (half * 0.9).min(5.0)) * smooth(58.0, 72.0, x + 6.0 * fib);
                let on_top = if anvil > 0.0 { smooth(top + 3.2, top + 0.6, y) } else { 0.0 };
                if x > 66.0 && x < 128.0 && y > bot - 2.0 && y < bot + 5.0 {
                    let row = ((x - 66.0) / 5.2).floor() as i32;
                    let off = row as f32 * 5.2 + 66.0 + 2.6 + (hash(row, 3) - 0.5) * 1.2;
                    let py = bot + 0.6 + hash(row, 4) * 1.2;
                    anvil = anvil.max(dome((x - off) / 2.7, (y - py) / 2.3, 2.2) * smooth(64.0, 76.0, x) * smooth(130.0, 116.0, x));
                }
                let solid = tower;
                let mut h = solid.max(anvil);
                let a = if anvil > solid { smooth(0.0, 2.0, anvil - solid) } else { 0.0 };
                let billow = fbm(x * 0.22, y * 0.24, 3) - 0.5;
                let sy_c = y * 0.18 + 0.9 * (noise(x * 0.04, 5.5) - 0.5) + x * 0.012;
                let streaky = fbm(x * 0.03 + 0.6 * noise(x * 0.08, y * 0.1), sy_c, 3) - 0.5;
                h += (h / 2.5).min(1.0) * mix(3.0 * billow, 2.2 * streaky, a);
                sh[r * sx + i] = h.max(0.0);
                anv[r * sx + i] = a;
                lip[r * sx + i] = on_top * a;
            }
        }

        let mut sr = vec![0.0f32; N];
        let mut sg = vec![0.0f32; N];
        let mut sb = vec![0.0f32; N];
        let mut mat = vec![0u8; N];
        let mut cloud = vec![0.0f32; N];
        let mut dark = vec![0.0f32; N];
        let mut dark_sky = vec![0.0f32; N];
        let mut floor_of = vec![0.0f32; N];
        let mut jit = vec![0.0f32; N];
        for k in 0..N {
            jit[k] = (hash((k % W) as i32, (k / W) as i32 + 517) - 0.5) * if (k / W) < HZ { 0.16 } else { 0.06 };
        }

        let lx = -0.72f32;
        let ly = -0.3f32;
        let lz = 0.62f32;
        let hw0 = 58.0f32;
        let hb = ground_y(47.0);
        let pump_x = 66.0f32;
        let pump_y = hb - 15.0;

        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..W {
                let k = r * W + x;
                let xf = (x as f32 + 0.5) * INV_S;
                if y < ground_y(xf) {
                    let v = y / HZ_F;
                    let g = glow_sun(xf, y);
                    let east = smooth(60.0, 190.0, xf);
                    let v2 = v.powf(2.2);
                    let veil = 0.9 + 0.2 * fbm(xf * 0.05, y * 0.09, 3);
                    let mut cr = (0.045 + 0.2 * v2 * (1.0 - 0.6 * east)) * veil + 1.0 * g;
                    let mut cg = (0.045 + 0.09 * v2 * (1.0 - 0.5 * east)) * veil + 0.56 * g;
                    let mut cb = (0.16 + 0.13 * v2 * (1.0 - 0.35 * east)) * veil + 0.22 * g;
                    let be = smooth(45.0, 118.0, xf);
                    let band = (-(HZ_F + 2.0 - y) / 11.0).exp() * (1.0 - 0.85 * be) * (1.0 - 0.6 * g);
                    cr += band * mix(0.5, 0.34, be);
                    cg += band * mix(0.26, 0.21, be);
                    cb += band * mix(0.26, 0.3, be);
                    let under = smooth(98.0, 128.0, xf + 8.0 * (noise(y * 0.15, 4.4) - 0.5)) * smooth(BASE_F - 14.0, BASE_F - 1.0, y);
                    let slot = smooth(BASE_F + 1.5, HZ_F - 6.0, y).sqrt() * (0.85 + 0.3 * noise(xf * 0.06, 6.6));
                    cr = mix(cr, mix(0.035, 0.38, slot) * veil, under * 0.92);
                    cg = mix(cg, mix(0.032, 0.3, slot) * veil, under * 0.92);
                    cb = mix(cb, mix(0.075, 0.56, slot) * veil, under * 0.92);
                    dark_sky[k] = under;

                    if r < sy - 1 {
                        let i = x + 2;
                        let j = r * sx + i;
                        let h = sh[j];
                        let c = smooth(0.15, 1.6, h);
                        if c > 0.0 {
                            let up = if r > 0 { sh[j - sx] } else { 0.0 };
                            let dn = sh[j + sx];
                            let gx = (sh[j + 1] - sh[j - 1]) / (2.0 * INV_S);
                            let gy = (dn - up) / (2.0 * INV_S);
                            let nl = (gx * gx + gy * gy + 1.0).sqrt();
                            let nx = -gx / nl;
                            let ny = -gy / nl;
                            let nz = 1.0 / nl;
                            let an = anv[j];
                            let lam = clamp01(nx * lx + ny * ly + nz * lz).powf(1.5);
                            let vis = 1.0 - 0.4 * smooth(22.0, BASE_F - 4.0, y + 5.0 * (noise(xf * 0.12, 2.2) - 0.5));
                            let a = smooth(8.0, BASE_F, y);
                            let nd = (xf - SUN_X) / 110.0;
                            let near = (-nd * nd).exp();
                            let flank = smooth(122.0, 108.0, xf) * (1.0 - an);
                            let s_r = 1.0f32;
                            let s_g = mix(0.84, 0.58, a);
                            let s_b = mix(0.58, 0.45, a);
                            let ej = 8.0 * (fbm(y * 0.14 + xf * 0.02, 21.3, 3) - 0.5);
                            let lee = 1.0
                                - 0.65
                                    * smooth(tower_c(y) - 14.0 + ej, tower_c(y) + tower_hw(y) + 16.0 + ej, xf)
                                    * (1.0 - an)
                                    * smooth(anvil_bot(xf) - 3.0, anvil_bot(xf) + 9.0, y + 5.0 * (noise(xf * 0.15, 21.0) - 0.5))
                                    * if y < BASE_F { 1.0 } else { 0.0 };
                            let sun = lam * vis * lee * (0.95 + 0.4 * near) * (1.0 - 0.3 * flank) * (1.0 - 0.2 * an);
                            let sky_l = 0.55 + 0.45 * (-ny).max(0.0);
                            let bounce = ny.max(0.0) * (0.2 + 0.45 * near) * (1.0 - 0.6 * flank) * (1.0 - 0.5 * an);
                            let occ = 1.0 - 0.35 * smooth(4.0, 22.0, h) * (1.0 - lam);
                            let mut kr = (0.27 * sky_l + s_r * sun + 0.36 * bounce) * occ;
                            let mut kg = (0.2 * sky_l + s_g * sun + 0.16 * bounce) * occ;
                            let mut kb = (0.45 * sky_l + s_b * sun + 0.16 * bounce) * occ;
                            let below = clamp01(ny * 2.2) * an;
                            kr *= 1.0 - 0.42 * below;
                            kg *= 1.0 - 0.46 * below;
                            kb *= 1.0 - 0.3 * below;
                            let rim = lip[j] * smooth(196.0, 120.0, xf) * (0.6 + 0.4 * lam);
                            kr = mix(kr, 0.98, rim * 0.75);
                            kg = mix(kg, 0.86, rim * 0.75);
                            kb = mix(kb, 0.64, rim * 0.75);
                            let low = clamp01(ny * 1.6 + 0.2) * flank;
                            kr = mix(kr, 0.14, low * 0.65);
                            kg = mix(kg, 0.11, low * 0.65);
                            kb = mix(kb, 0.24, low * 0.65);
                            let base = smooth(BASE_F - 4.5, BASE_F - 0.5, y) * (1.0 - an) * (1.0 - 0.3 * near);
                            kr = mix(kr, 0.03, base * 0.9);
                            kg = mix(kg, 0.026, base * 0.9);
                            kb = mix(kb, 0.06, base * 0.9);
                            cr = mix(cr, kr, c);
                            cg = mix(cg, kg, c);
                            cb = mix(cb, kb, c);
                            cloud[k] = c;
                            dark[k] = base * c;
                        }
                    }
                    let on = shelf_on(xf);
                    if on > 0.0 && y > BASE_F - 5.0 && y < BASE_F + 5.0 {
                        let st = shelf_top(xf);
                        let sbt = shelf_bot(xf);
                        let s = smooth(st - 1.0, st + 0.6, y) * smooth(sbt + 0.6, sbt - 0.8, y) * on;
                        if s > 0.0 {
                            let n = fbm(xf * 0.15, y * 0.5, 2);
                            let lit = 0.55 + 0.9 * n * (0.7 + 0.6 * noise(xf * 0.05, y * 1.3)) + 0.9 * smooth(sbt - 1.6, sbt - 0.2, y);
                            cr = mix(cr, 0.06 * lit, s);
                            cg = mix(cg, 0.056 * lit, s);
                            cb = mix(cb, 0.12 * lit, s);
                            cloud[k] = cloud[k].max(s);
                            dark[k] = dark[k].max(s);
                        }
                    }
                    sr[k] = cr;
                    sg[k] = cg;
                    sb[k] = cb;
                    mat[k] = SKY;
                    floor_of[k] = 0.06 - 0.06 * dark_sky[k].max(dark[k]);
                } else {
                    let g = glow_sun(xf, HZ_F + 1.0) * (-(y - HZ_F) / 3.2).exp();
                    mat[k] = if y < HZ_F + 4.0 { PLAIN } else { FIELD };
                    sr[k] = 0.06 + 0.55 * g;
                    sg[k] = 0.045 + 0.3 * g;
                    sb[k] = 0.08 + 0.1 * g;
                    floor_of[k] = 0.06;
                }

                let belt = HZ_F + 2.0 - (1.5 + 2.2 * fbm(xf * 0.3, 2.0, 2)) * smooth(140.0, 150.0, xf) * smooth(196.0, 186.0, xf);
                let belt2 = HZ_F + 2.0 - (1.0 + 1.8 * fbm(xf * 0.35, 9.0, 2)) * smooth(0.0, 4.0, xf) * smooth(18.0, 10.0, xf);
                if y >= belt.min(belt2) && y < HZ_F + 3.0 {
                    mat[k] = BELT;
                }

                let tx = (xf - 31.0) / 8.5;
                let ty = (y - (hb - 10.0)) / 7.0;
                let crown = tx * tx + ty * ty < 1.0 + 0.35 * (fbm(xf * 0.4, y * 0.4, 2) - 0.5);
                if crown || ((xf - 31.5).abs() < 1.0 && y > hb - 6.0 && y < hb + 1.0) {
                    mat[k] = TREE;
                }

                if xf >= 40.0 && xf <= 55.0 && y >= hw0 && y < hb + 1.0 {
                    mat[k] = HOUSE;
                }
                if y >= hw0 - 7.0 && y < hw0 && (xf - 47.5).abs() <= 8.6 - (hw0 - y) * 1.15 {
                    mat[k] = ROOF;
                }
                if xf >= 50.0 && xf <= 52.0 && y >= hw0 - 8.0 && y < hw0 - 3.0 {
                    mat[k] = ROOF;
                }
                if xf >= 36.0 && xf < 40.0 && y >= hb - 4.0 && y < hb - 3.0 {
                    mat[k] = ROOF;
                }
                if xf >= 36.0 && xf < 37.0 && y >= hb - 3.0 && y < hb {
                    mat[k] = HOUSE;
                }
                if xf >= 49.0 && xf <= 52.0 && y >= hw0 + 2.0 && y < hw0 + 5.0 {
                    mat[k] = PANE;
                }
                if xf >= 43.0 && xf <= 45.0 && y >= hw0 + 2.0 && y < hw0 + 4.0 {
                    mat[k] = PANE;
                }

                let py = y - pump_y;
                if py > 2.0 && y < hb + 0.5 {
                    let half = 0.4 + py * 0.11;
                    let dx = xf - pump_x;
                    if (dx.abs() - half).abs() < 0.55 || (dx.abs() < half && (py.floor() as i32) % 4 == 0) {
                        mat[k] = PUMP;
                    }
                }
            }
        }

        for r in (HZ + 4)..H {
            let y = (r as f32 + 0.5) * INV_S;
            let p = (y - HZ_F) / (LOG_H - HZ_F);
            for x in 0..W {
                let px = (x as f32 + 0.5) * INV_S;
                let k = r * W + x;
                if mat[k] != FIELD {
                    continue;
                }
                if (px - road_c(p)).abs() < road_w(p) + 0.6 * (noise(px * 0.3, y * 0.3) - 0.5) {
                    mat[k] = ROAD;
                }
            }
        }

        let vx = 57.0f32;
        let mut wheat = vec![0.0f32; H * TW];
        let mut persp = vec![0.0f32; N];
        for r in HZ..H {
            let y = (r as f32 + 0.5) * INV_S;
            let p = (y - HZ_F) / (LOG_H - HZ_F);
            for u in 0..TW {
                wheat[r * TW + u] = fbm_wrap(u as f32 * 0.55, y * (0.5 - 0.42 * p), 3, (TW as f32 * 0.55) as i32, 0);
            }
            for x in 0..W {
                let px = (x as f32 + 0.5) * INV_S;
                persp[r * W + x] = ((px - vx) * 24.0) / (y + 1.5 - HZ_F) + 256.0;
            }
        }

        let mut field_light = vec![0.0f32; N];
        for r in HZ..H {
            let y = (r as f32 + 0.5) * INV_S;
            let p = (y - HZ_F) / (LOG_H - HZ_F);
            for x in 0..W {
                let px = (x as f32 + 0.5) * INV_S;
                let sd = (px - SUN_X) / 100.0;
                let sun_w = (-sd * sd).exp();
                let east = smooth(80.0, 130.0, px + 10.0 * p);
                let fore = 1.0 - 0.6 * smooth(LOG_H - 22.0, LOG_H - 2.0, y);
                field_light[r * W + x] = (0.72 + 0.45 * sun_w) * (1.0 - 0.35 * east) * fore;
            }
        }

        let mut gust = vec![0.0f32; GW * (H - HZ)];
        for r in HZ..H {
            let y = (r as f32 + 0.5) * INV_S;
            for u in 0..GW {
                gust[(r - HZ) * GW + u] = smooth(0.4, 0.7, fbm_wrap(u as f32 * 0.025, y * 0.16, 3, (GW as f32 * 0.025) as i32, 0));
            }
        }

        let mut streak = vec![0.0f32; CW * HZ];
        for r in 0..HZ {
            let y = (r as f32 + 0.5) * INV_S;
            for u in 0..CW {
                let n = fbm_wrap(u as f32 * 0.02, y * 0.2, 4, (CW as f32 * 0.02) as i32, 0);
                streak[r * CW + u] = smooth(0.64, 0.8, n) * smooth(40.0, 46.0, y) * smooth(HZ_F - 3.0, 52.0, y);
            }
        }

        let mut stars = Vec::new();
        for r in 0..42 {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..150 {
                let px = (x as f32 + 0.5) * INV_S;
                if hash(x, r * 5 + 3) > 0.986 && cloud[r as usize * W + x as usize] < 0.05 {
                    stars.push((
                        r as usize * W + x as usize,
                        hash(x, r) * 6.28,
                        1.0 + hash(r, x) * 2.5,
                        0.85 * (1.0 - y / 28.0) * (1.0 - px / 130.0),
                    ));
                }
            }
        }

        let mut ears = Vec::new();
        let mut ex = 2.0f32;
        while ex < LOG_W {
            let xi = ex as i32;
            ears.push((
                ex,
                (8.0 + hash(xi * 3, 61) * 12.0) as i32,
                hash(xi * 7, 62) * 6.28,
                hash(xi * 5, 63) * 6.0,
                5 + if hash(xi, 64) > 0.5 { 1 } else { 0 },
            ));
            ex += 5.0 + hash(xi, 60) * 4.0;
        }

        let mut shafts = vec![0.0f32; RW];
        for u in 0..RW {
            shafts[u] = smooth(0.47, 0.57, fbm_wrap(u as f32 * 0.09375, 0.5, 2, 24, 0));
        }
        let mut col_phase = vec![0.0f32; W];
        let mut col_speed = vec![0.0f32; W];
        let mut rain_top = vec![0.0f32; W];
        let mut rain_on = vec![0.0f32; W];
        for x in 0..W {
            let px = (x as f32 + 0.5) * INV_S;
            col_phase[x] = hash(x as i32, 77) * 40.0;
            col_speed[x] = 22.0 + hash(x as i32, 78) * 14.0;
            rain_top[x] = shelf_bot(px) - 1.5;
            rain_on[x] = smooth(106.0, 118.0, px) * smooth(198.0, 186.0, px);
        }

        let mut bolts = Vec::new();
        for i in 0..4 {
            let mut segs: Vec<(f32, f32, f32, f32, f32)> = Vec::new();
            fn walk(
                segs: &mut Vec<(f32, f32, f32, f32, f32)>,
                i: i32,
                mut x: f32,
                mut y: f32,
                len: f32,
                lean: f32,
                depth: i32,
            ) {
                let mut s = 0;
                while (s as f32) < len && y < HZ_F + 2.0 {
                    let nx = x + (hash(i * 97 + s, depth * 13 + 41) - 0.5) * 3.2 + lean;
                    let ny = y + 0.9 + hash(i * 31 + s, depth + 42) * 1.3;
                    segs.push((x, y, nx, ny, depth as f32));
                    if depth == 0 && hash(i * 7 + s, 43) > 0.84 {
                        walk(segs, i, nx, ny, 3.0 + hash(s, i) * 5.0, (hash(s, i + 9) - 0.5) * 2.4, 1);
                    }
                    x = nx;
                    y = ny;
                    s += 1;
                }
            }
            walk(&mut segs, i, 122.0 + hash(i, 40) * 34.0, BASE_F - 4.0, 40.0, (hash(i, 44) - 0.5) * 0.8, 0);
            let mut field = vec![99.0f32; N];
            for r in 37..(HZ + 6) {
                let y = (r as f32 + 0.5) * INV_S;
                for x2 in 120..W {
                    let px = (x2 as f32 + 0.5) * INV_S;
                    let mut m = 99.0f32;
                    for &(ax, ay, bx, by, dep) in &segs {
                        if (px - ax).abs() > 14.0 && (px - bx).abs() > 14.0 {
                            continue;
                        }
                        let d = seg_dist(px, y, ax, ay, bx, by) + dep * 0.5;
                        if d < m {
                            m = d;
                        }
                    }
                    field[r * W + x2] = m;
                }
            }
            bolts.push(Bolt { x: segs[0].0, field });
        }

        let lut = PaletteLut::new(&PALETTE);
        let hw0 = 58.0f32;
        let mut sky_sun = vec![0.0f32; W];
        let mut ear_sun_w = vec![0.0f32; W];
        for x in 0..W {
            let px = (x as f32 + 0.5) * INV_S;
            let sd1 = (px - SUN_X) / 80.0;
            sky_sun[x] = (-sd1 * sd1).exp();
            let sd2 = (px - SUN_X) / 120.0;
            ear_sun_w[x] = 0.5 + 0.5 * (-sd2 * sd2).exp();
        }
        let mut row_fade = vec![1.0f32; H];
        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            row_fade[r] = smooth(LOG_H + 10.0, LOG_H - 8.0, y);
        }
        let mut static_cells = vec![0u8; N * 4];
        let mut is_static_mat = vec![0u8; N];
        let mut lamp_glow = vec![0.0f32; N];
        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            let p = (y - HZ_F) / (LOG_H - HZ_F);
            for x in 0..W {
                let px = (x as f32 + 0.5) * INV_S;
                let k = r * W + x;
                let m = mat[k];
                let lx = px - 50.5;
                let ly = y - (hw0 + 3.5);
                if m != PANE && lx * lx + ly * ly < 200.0 {
                    lamp_glow[k] = (-(lx * lx + ly * ly * 2.0).sqrt() / 3.0).exp() * 0.5;
                }
                if m == ROAD {
                    let sd = (px - SUN_X) / 110.0;
                    let sun = 0.5 + 0.5 * (-sd * sd).exp();
                    let rut = if ((px - road_c(p)).abs() - road_w(p) * 0.45).abs() < 0.4 + p * 0.8 {
                        0.6
                    } else {
                        1.0
                    };
                    let l_val = (0.6 + 0.3 * noise(px * 0.5, y * 0.5)) * sun * rut * (1.0 - 0.65 * p);
                    sr[k] = 0.08 + 0.42 * l_val;
                    sg[k] = 0.06 + 0.3 * l_val;
                    sb[k] = 0.07 + 0.26 * l_val;
                    floor_of[k] = 0.05;
                    is_static_mat[k] = 1;
                } else if m == BELT {
                    let h = smooth(130.0, 190.0, px);
                    sr[k] = mix(0.07, 0.1, h);
                    sg[k] = mix(0.05, 0.1, h);
                    sb[k] = mix(0.1, 0.17, h);
                    floor_of[k] = 0.06;
                    is_static_mat[k] = 1;
                } else if m == TREE {
                    let rim = noise(px * 0.6, y * 0.6);
                    sr[k] = 0.06 + 0.06 * rim;
                    sg[k] = 0.04 + 0.03 * rim;
                    sb[k] = 0.07 + 0.04 * rim;
                    floor_of[k] = 0.03;
                    is_static_mat[k] = 1;
                } else if m == HOUSE || m == PUMP {
                    let rim = if m == HOUSE && px < 40.8 { 0.18 } else { 0.0 };
                    sr[k] = 0.07 + rim;
                    sg[k] = 0.05 + rim * 0.55;
                    sb[k] = 0.09 + rim * 0.3;
                    floor_of[k] = 0.03;
                    is_static_mat[k] = 1;
                } else if m == ROOF {
                    sr[k] = 0.1;
                    sg[k] = 0.06;
                    sb[k] = 0.1;
                    floor_of[k] = 0.03;
                    is_static_mat[k] = 1;
                }
                if is_static_mat[k] != 0 {
                    let lg = lamp_glow[k];
                    let cr = sr[k] + lg;
                    let cg = sg[k] + lg * 0.66;
                    let cb = sb[k] + lg * 0.25;
                    let fade = if m == ROAD { row_fade[r] } else { 1.0 };
                    let fl = floor_of[k];
                    let peak = cr.max(cg).max(cb).max(1e-4);
                    let level = clamp01(fl + (1.0 - fl) * peak * 0.97 + jit[k]) * fade;
                    let step = (level * 3.0 + BAYER[(r & 3) * 4 + (x & 3)]).round().clamp(0.0, 3.0) as usize;
                    let off = k * 4;
                    if step == 0 {
                        static_cells[off] = 255;
                    } else {
                        let want = ((level + 0.04) * INV_COVER[step]).min(1.0);
                        let s = (0.14 + 0.86 * want).min(0.45 + 0.8 * level) / peak;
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
            sr,
            sg,
            sb,
            mat,
            cloud,
            dark,
            floor_of,
            jit,
            wheat,
            persp,
            field_light,
            gust,
            streak,
            stars,
            star_buf: vec![0.0f32; N],
            ears,
            ear: vec![0.0f32; N],
            touched: Vec::with_capacity(512),
            shafts,
            col_phase,
            col_speed,
            rain_top,
            rain_on,
            bolts,
            hb,
            pump_y,
            static_cells,
            is_static_mat,
            sky_sun,
            ear_sun_w,
            row_fade,
            lamp_glow,
        }
    }

    fn flash_at(&self, t: f32) -> Option<Flash> {
        let n = (t / FLASH_PERIOD).floor() as i32;
        if n > 0 && hash(n, 50) < 0.25 {
            return None;
        }
        let start = if n == 0 {
            -0.08
        } else {
            n as f32 * FLASH_PERIOD + 0.2 + hash(n, 51) * 1.6
        };
        let l = t - start;
        if l < 0.0 || l > 0.9 {
            return None;
        }
        let mut intensity = 0.0f32;
        let strikes = [0.0, 0.09 + hash(n, 52) * 0.06, 0.32 + hash(n, 53) * 0.2];
        for j in 0..3 {
            if l >= strikes[j] {
                let tau = if j == 0 { 0.09 } else { 0.06 };
                let w = if j == 0 { 1.0 } else { 0.7 - j as f32 * 0.15 };
                intensity += (-(l - strikes[j]) / tau).exp() * w;
            }
        }
        let bolt_idx = if n == 0 || hash(n, 54) > 0.55 {
            Some((n.rem_euclid(4)) as usize)
        } else {
            None
        };
        let cx = if let Some(bi) = bolt_idx {
            self.bolts[bi].x
        } else {
            115.0 + hash(n, 55) * 45.0
        };
        let cy = if bolt_idx.is_some() {
            BASE_F - 8.0
        } else {
            14.0 + hash(n, 56) * 24.0
        };
        Some(Flash {
            i: intensity.min(1.3),
            bolt_idx,
            cx,
            cy,
            bolt_on: if bolt_idx.is_some() && l < 0.5 {
                (intensity * 1.4).min(1.0)
            } else {
                0.0
            },
            inside: false,
        })
    }

    fn flicker_at(&self, t: f32) -> Option<Flash> {
        let n0 = (t / FL_PERIOD).floor() as i32;
        let mut n = n0;
        while n >= n0 - 1 && n >= 0 {
            let l = t - (n as f32 * FL_PERIOD + 0.35 + hash(n, 70) * 0.75);
            if l >= 0.0 && l <= 0.6 {
                let mut intensity = 0.0f32;
                let pulses = [0.0, 0.08 + hash(n, 71) * 0.1, 0.26 + hash(n, 72) * 0.18];
                for j in 0..3 {
                    if l >= pulses[j] {
                        let w = if j == 1 { 0.7 } else if j == 2 { 0.45 } else { 1.0 };
                        intensity += (-(l - pulses[j]) / 0.07).exp() * w;
                    }
                }
                return Some(Flash {
                    i: intensity.min(1.0) * (0.25 + 0.2 * hash(n, 73)),
                    bolt_idx: None,
                    cx: 120.0 + hash(n, 74) * 38.0,
                    cy: 15.0 + hash(n, 75) * 25.0,
                    bolt_on: 0.0,
                    inside: true,
                });
            }
            n -= 1;
        }
        None
    }

    pub fn render(&mut self, t: f32, cells: &mut [u8]) {
        let mut f = self.flash_at(t);
        if let Some(fl) = self.flicker_at(t) {
            if f.as_ref().map_or(true, |cur| cur.i < fl.i) {
                f = Some(fl);
            }
        }
        let intensity = f.as_ref().map_or(0.0, |v| v.i);
        let inside = f.as_ref().map_or(false, |v| v.inside);
        let drift = t * 1.2;
        let shaft_off = t * 0.9;
        let g_off = t * 9.0;

        for &(k, ph, sp, a) in &self.stars {
            self.star_buf[k] = a * (0.55 + 0.45 * fast_sin(t * sp + ph));
        }

        for &k in &self.touched {
            self.ear[k] = 0.0;
        }
        self.touched.clear();
        for &(ex, eh, ph, foot, hl) in &self.ears {
            let gu_idx = (H - 1 - HZ) * GW + ((ex as i32 - (g_off * 1.5).floor() as i32).rem_euclid(GW as i32)) as usize;
            let gu = self.gust[gu_idx];
            let lean = 0.7 + 0.7 * fast_sin(t * 1.7 + ph) + 1.8 * gu;
            let eh_p = (eh as f32 * SCALE).round() as i32;
            let hl_p = (hl as f32 * SCALE).round() as i32;
            let tall = eh_p + hl_p;
            let base_r = (LOG_H + foot) * SCALE;
            for i in 0..tall {
                let y = (base_r - i as f32).round() as i32;
                if y < 0 || y >= H as i32 {
                    continue;
                }
                let q = i as f32 / tall as f32;
                let x = ((ex + lean * q * q) * SCALE).round() as i32;
                if x < 0 || x + 1 >= W as i32 {
                    continue;
                }
                let k = y as usize * W + x as usize;
                if i < eh_p {
                    if self.ear[k] == 0.0 {
                        self.ear[k] = -1.0;
                        self.touched.push(k);
                    }
                } else {
                    let j = i - eh_p;
                    let tip = j == hl_p - 1;
                    let v = if tip {
                        0.55
                    } else if j == 0 {
                        0.7
                    } else {
                        1.0 - 0.18 * (j & 1) as f32
                    };
                    if v > self.ear[k] {
                        self.ear[k] = v;
                        self.touched.push(k);
                    }
                    if !tip && j > 0 && v * 0.82 > self.ear[k + 1] {
                        self.ear[k + 1] = v * 0.82;
                        self.touched.push(k + 1);
                    }
                    if tip && y > 0 {
                        let a = k - W + if lean > 0.5 { 1 } else { 0 };
                        if self.ear[a] < 0.3 {
                            self.ear[a] = 0.3;
                            self.touched.push(a);
                        }
                    }
                }
            }
        }

        let pump_x = 66.0f32;
        let pump_y = self.pump_y;
        let has_flash = intensity > 0.01;
        let t_pane = fast_sin(t * 3.7);

        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            let p = (y - HZ_F) / (LOG_H - HZ_F);
            let fade_row = self.row_fade[r];
            let in_pump_y = y - pump_y > -4.0 && y - pump_y < 4.0;
            let g_off_p = (g_off * (0.5 + p)).floor() as i32;
            let field_amp = 0.9 + 1.4 * p;
            let sway_y = t * 2.1 + y * 0.17;
            let r_lt_hz = r < HZ;
            let row_cw = r * CW;
            let row_tw = r * TW;
            let row_gw = if r >= HZ { (r - HZ) * GW } else { 0 };

            for x in 0..W {
                let k = r * W + x;
                let e = self.ear[k];
                if !has_flash && e == 0.0 && !in_pump_y && self.is_static_mat[k] != 0 {
                    let off = k * 4;
                    cells[off..off + 4].copy_from_slice(&self.static_cells[off..off + 4]);
                    continue;
                }

                let px = (x as f32 + 0.5) * INV_S;
                let m = self.mat[k];
                let mut cr = self.sr[k];
                let mut cg = self.sg[k];
                let mut cb = self.sb[k];
                let mut floor = self.floor_of[k];
                let mut fade = 1.0f32;
                let mut rain = 0.0f32;

                if m == SKY {
                    let c = self.cloud[k];
                    if c < 0.98 && r_lt_hz {
                        let sx = px + drift;
                        let ix_f = sx.floor();
                        let fx = sx - ix_f;
                        let ix = (ix_f as i32).rem_euclid(CW as i32) as usize;
                        let s0 = self.streak[row_cw + ix];
                        let s1 = self.streak[row_cw + if ix + 1 < CW { ix + 1 } else { 0 }];
                        let s = (s0 + (s1 - s0) * fx) * (1.0 - c) * smooth(105.0, 55.0, px) * 0.75;
                        if s > 0.005 {
                            let sun = self.sky_sun[x];
                            cr = mix(cr, 0.5 + 0.5 * sun, s);
                            cg = mix(cg, 0.24 + 0.36 * sun, s);
                            cb = mix(cb, 0.34 + 0.06 * sun, s);
                        }
                        if self.star_buf[k] > 0.0 {
                            let v = self.star_buf[k] * (1.0 - c);
                            cr = cr.max(v * 0.9);
                            cg = cg.max(v * 0.88);
                            cb = cb.max(v);
                        }
                    }
                    let on = self.rain_on[x];
                    if on > 0.0 && y > self.rain_top[x] {
                        let u = px + (y - BASE_F) * 0.42 - shaft_off;
                        let ui = (u.floor() as i32).rem_euclid(RW as i32) as usize;
                        let env = self.shafts[ui] * on * smooth(self.rain_top[x], self.rain_top[x] + 3.0, y) * (1.0 - c * 0.7);
                        if env > 0.01 {
                            let col = (((px + (y - BASE_F) * 0.42) * SCALE).floor() as i32).rem_euclid(W as i32) as usize;
                            let fall = (y * 0.4 - t * self.col_speed[col] * 0.1 + self.col_phase[col] + 1000.0) % 4.0;
                            let lit = if fall < 1.4 { 1.0 } else { 0.0 };
                            rain = env;
                            cr = mix(cr, 0.06 + 0.07 * lit, env * 0.88);
                            cg = mix(cg, 0.065 + 0.075 * lit, env * 0.88);
                            cb = mix(cb, 0.12 + 0.1 * lit, env * 0.88);
                        }
                    }
                } else if m == FIELD || m == PLAIN {
                    let gi = row_gw + ((px.floor() as i32 - g_off_p).rem_euclid(GW as i32)) as usize;
                    let gu = self.gust[gi];
                    if m == FIELD {
                        let g = self.sr[k] - 0.06;
                        let sway = 0.5 * fast_sin(sway_y + px * 0.05) + 2.2 * gu;
                        let u = self.persp[k] + sway;
                        let ui = u.floor() as i32;
                        let uf = u - ui as f32;
                        let a0 = self.wheat[row_tw + (ui & 511) as usize];
                        let a1 = self.wheat[row_tw + ((ui + 1) & 511) as usize];
                        let tex = a0 + (a1 - a0) * uf;
                        let v = clamp01(0.55 + (tex - 0.5) * field_amp);
                        let l_val = (v * 0.7 + 0.4 * gu) * self.field_light[k];
                        cr = 0.04 + 0.7 * l_val + 0.9 * g;
                        cg = 0.03 + 0.48 * l_val + 0.48 * g;
                        cb = 0.035 + 0.18 * l_val + 0.12 * g;
                        fade = fade_row;
                    } else {
                        let v = 0.75 + 0.45 * gu;
                        cr *= v;
                        cg *= v;
                        cb *= v;
                    }
                    floor = 0.05;
                } else if m == ROAD {
                    fade = fade_row;
                } else if m == PANE {
                    let g = 0.88 + 0.12 * fast_sin(t * 2.3 + px) * t_pane;
                    let small = if px < 46.0 { 0.6 } else { 1.0 };
                    cr = g * small;
                    cg = 0.72 * g * small;
                    cb = 0.3 * g * small;
                    floor = 0.3;
                }

                if e > 0.0 {
                    let l_val = e * self.ear_sun_w[x];
                    cr = 0.95 * l_val;
                    cg = 0.68 * l_val;
                    cb = 0.3 * l_val;
                    fade = 1.0;
                    floor = 0.1;
                }

                if in_pump_y {
                    let wx = px - pump_x;
                    if wx > -4.0 && wx < 7.0 {
                        let wy = y - pump_y;
                        let wd = wx.hypot(wy);
                        if wd < 3.6 && wd > 0.4 && (fast_cos((wy.atan2(wx) - t * 1.6) * 8.0) > 0.2 || wd < 1.0) {
                            cr = 0.07;
                            cg = 0.05;
                            cb = 0.09;
                            floor = 0.03;
                        }
                        if wy > -1.0 && wy < 0.6 && wx > 2.0 {
                            cr = 0.07;
                            cg = 0.05;
                            cb = 0.09;
                            floor = 0.03;
                        }
                    }
                }

                let lg = self.lamp_glow[k];
                if lg > 0.0 {
                    cr += lg;
                    cg += lg * 0.66;
                    cb += lg * 0.25;
                }

                if has_flash {
                    if let Some(ref fl) = f {
                        let dx = px - fl.cx;
                        let dy = (y - fl.cy) * 1.3;
                        let dist = dx.hypot(dy);
                        let c = if m == SKY { self.cloud[k] } else { 0.0 };
                        let inner = if inside {
                            fast_exp(-dist * (1.0 / 14.0)) * c * intensity * 2.0
                        } else {
                            fast_exp(-dist * (1.0 / 16.0)) * (0.3 + 0.7 * c) * intensity * 1.3
                        };
                        let back = if m == SKY {
                            (self.dark[k] * 0.5 + rain * 0.8)
                                * fast_exp(-dx.abs() * (1.0 / 34.0))
                                * intensity
                                * if inside { 0.5 } else { 1.0 }
                        } else {
                            0.0
                        };
                        let amb = if inside {
                            0.0
                        } else {
                            intensity * if m == SKY { 0.08 } else { 0.05 }
                        };
                        let lw = inner + back;
                        cr += 0.75 * lw + amb * 0.8;
                        cg += 0.72 * lw + amb * 0.8;
                        cb += 1.0 * lw + amb;
                        if fl.bolt_on > 0.0 {
                            if let Some(bi) = fl.bolt_idx {
                                let d = self.bolts[bi].field[k];
                                if d < 12.0 && (c < 0.6 || y > BASE_F - 1.0) {
                                    let core = smooth(1.1, 0.35, d) * fl.bolt_on;
                                    let glow = (fast_exp(-d * 0.5) * 0.55 + fast_exp(-d * (1.0 / 7.0)) * 0.2) * fl.bolt_on;
                                    cr += core + glow * 0.75;
                                    cg += core + glow * 0.72;
                                    cb += core + glow;
                                }
                            }
                        }
                    }
                }

                let off = k * 4;
                if e < 0.0 {
                    unsafe {
                        *cells.get_unchecked_mut(off) = 0;
                        *cells.get_unchecked_mut(off + 1) = STALK_RGB[0];
                        *cells.get_unchecked_mut(off + 2) = STALK_RGB[1];
                        *cells.get_unchecked_mut(off + 3) = STALK_RGB[2];
                    }
                    continue;
                }

                let peak = cr.max(cg).max(cb).max(1e-4);
                let level = clamp01(floor + (1.0 - floor) * peak * 0.97 + self.jit[k]) * fade;
                let step = (level * 3.0 + BAYER[(r & 3) * 4 + (x & 3)]).round().clamp(0.0, 3.0) as usize;
                if step == 0 {
                    unsafe {
                        *cells.get_unchecked_mut(off) = 255;
                        *cells.get_unchecked_mut(off + 1) = 0;
                        *cells.get_unchecked_mut(off + 2) = 0;
                        *cells.get_unchecked_mut(off + 3) = 0;
                    }
                } else {
                    let want = ((level + 0.04) * INV_COVER[step]).min(1.0);
                    let s = (0.14 + 0.86 * want).min(0.45 + 0.8 * level) / peak;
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
