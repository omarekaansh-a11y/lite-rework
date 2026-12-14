use super::common::{
    clamp01, fast_exp, fast_pow085, fast_sin, fbm_py, hash, mix, smooth,
    write_halftone_cell_peak, PaletteLut, BAYER, H, INV_S, N, SCALE, W,
};

const HY: f32 = 50.0;
const HY_R: usize = 75;
const VPX: f32 = 100.0;
const F: f32 = 110.0;
const T: f32 = 12.0;
const V: f32 = 16.0;
const SHUT: f32 = (V / 15.0) * 0.9;
const FAR: f32 = 112.0;
const ROAD_R: f32 = 0.68;
const ROAD_L: f32 = -1.92;
const CENTRE: f32 = -0.62;
const LANE_L: f32 = -1.27;
const POLE_X: f32 = 2.2;
const POLE_GAP: f32 = 24.0;
const POST_GAP: f32 = 12.0;
const DASH: f32 = 1.2;
const DASH_GAP: f32 = 3.0;
const MOON_X: f32 = 158.0;
const MOON_Y: f32 = 14.0;
const MOON_R: f32 = 4.6;
const ONCOMING: [f32; 3] = [9.4, 2.6, 6.0];

const GLYPHS: [&[u8]; 5] = [
    b"101 111 111 111 100",
    b"111 101 010 100 100",
    b"111 101 010 110 100",
    b"101 101 010 100 100",
    b"101 111 010 111 111",
];

const PALETTE: [[u8; 3]; 30] = [
    [0x0d, 0x12, 0x26], [0x14, 0x1b, 0x38], [0x1c, 0x26, 0x4c], [0x26, 0x34, 0x63], [0x34, 0x45, 0x7a],
    [0x4a, 0x5d, 0x96], [0x6b, 0x7f, 0xb3], [0x9a, 0xa8, 0xd0], [0xcd, 0xd5, 0xea], [0xf4, 0xf6, 0xfc],
    [0x2a, 0x1d, 0x45], [0x43, 0x28, 0x5e], [0x64, 0x34, 0x74], [0x8a, 0x46, 0x83],
    [0xb8, 0x5a, 0x78], [0xe0, 0x76, 0x6a], [0xf5, 0x9a, 0x5c], [0xff, 0xc4, 0x77], [0xff, 0xe6, 0xb0],
    [0x16, 0x16, 0x1e], [0x24, 0x23, 0x2d], [0x38, 0x37, 0x44], [0x55, 0x53, 0x5f],
    [0x7a, 0x16, 0x22], [0xd4, 0x2a, 0x32], [0xff, 0x6a, 0x5c],
    [0xd9, 0xb4, 0x4a], [0x3f, 0xd6, 0xc8], [0xff, 0xf4, 0xd8], [0x3a, 0x2a, 0x2a],
];

#[inline]
fn overlap(a0: f32, a1: f32, b0: f32, b1: f32) -> f32 {
    (a1.min(b1) - a0.max(b0)).max(0.0)
}

#[inline]
fn span(u: f32, len: f32, period: f32) -> f32 {
    let k = (u / period).floor();
    k * len + (u - k * period).min(len)
}

fn far_top(x: f32) -> f32 {
    let c = smooth(6.0, 60.0, (x - VPX).abs());
    let ridge = 1.0 - (fbm_py(x * 0.04, 1.3, 5, 0.0) * 2.0 - 1.0).abs();
    HY - 2.5 - (4.0 + 9.0 * c) * ridge * ridge - 2.0 * fbm_py(x * 0.3, 2.2, 2, 0.0)
}

fn near_top(x: f32) -> f32 {
    let c = smooth(26.0, 95.0, (x - VPX).abs());
    let ridge = 1.0 - (fbm_py(x * 0.022, 7.1, 4, 0.0) * 2.0 - 1.0).abs();
    HY + 0.5 - c * (6.0 + 15.0 * ridge)
}

#[derive(Clone, Copy)]
enum Thing {
    Pole(f32),
    Post(f32, bool),
    Motel(f32),
    Sign(f32),
    Ahead(f32),
    Oncoming(f32),
}

impl Thing {
    fn z(&self) -> f32 {
        match *self {
            Thing::Pole(z)
            | Thing::Post(z, _)
            | Thing::Motel(z)
            | Thing::Sign(z)
            | Thing::Ahead(z)
            | Thing::Oncoming(z) => z,
        }
    }
}

pub struct NightHighway {
    lut: PaletteLut,
    warm: [f32; W],
    sr: Vec<f32>,
    sg: Vec<f32>,
    sb: Vec<f32>,
    sfloor: Vec<f32>,
    stars: Vec<(usize, f32, f32, f32)>,
    g_z: [f32; H],
    g_d: [f32; H],
    g_ez: [f32; H],
    fr: Vec<f32>,
    fg: Vec<f32>,
    fb: Vec<f32>,
    ff: Vec<f32>,
    sky_cells: Vec<u8>,
    dirty: Vec<usize>,
    dirty_stamp: Vec<u32>,
    frame_id: u32,
    things: Vec<Thing>,
}

impl NightHighway {
    pub fn new() -> Self {
        let lut = PaletteLut::new(&PALETTE);
        let mut warm = [0.0f32; W];
        for x in 0..W {
            warm[x] = (-(((x as f32 + 0.5) * INV_S - VPX) / 62.0).powi(2)).exp();
        }

        let mut sr = vec![0.0f32; N];
        let mut sg = vec![0.0f32; N];
        let mut sb = vec![0.0f32; N];
        let mut sfloor = vec![0.0f32; N];
        let mut stars = Vec::new();

        for r in 0..HY_R {
            let y = (r as f32 + 0.5) * INV_S;
            let v = y / HY;
            for x in 0..W {
                let k = r * W + x;
                let xf = (x as f32 + 0.5) * INV_S;
                let wm = warm[x];
                let ft = far_top(xf);
                let above = (ft - y).max(0.0);
                let cool = smooth(0.0, 0.7, v);
                let mut cr = mix(0.005, 0.06, cool);
                let mut cg = mix(0.008, 0.075, cool);
                let mut cb = mix(0.028, 0.2, cool);
                let violet = (-above / 16.0).exp() * (0.5 + 0.5 * wm);
                let rose = (-above / 7.0).exp() * (0.25 + 0.75 * wm);
                let hot = (-above / 3.5).exp() * wm * wm;
                cr += 0.16 * violet + 0.4 * rose * (1.0 - hot) + hot;
                cg += 0.05 * violet + 0.1 * rose * (1.0 - hot) + 0.72 * hot;
                cb += 0.22 * violet + 0.3 * rose * (1.0 - hot) + 0.3 * hot;
                let mut fl = 0.13 * v * v;
                let mut open = true;

                let cl = fbm_py(xf * 0.011, y * 0.16, 4, 0.0) + 0.05 * (xf * 0.02).sin();
                let band = smooth(22.0, 31.0, y) * smooth(46.0, 38.0, y);
                let c = smooth(0.56, 0.7, cl) * band;
                if c > 0.01 {
                    let under = smooth(0.62, 0.5, fbm_py(xf * 0.011, (y + 1.6) * 0.16, 4, 0.0));
                    let glow = (0.35 + 0.65 * wm) * (0.4 + 0.6 * under) * smooth(24.0, 42.0, y);
                    cr = mix(cr, 0.16 + 0.85 * glow, c);
                    cg = mix(cg, 0.1 + 0.36 * glow, c);
                    cb = mix(cb, 0.22 + 0.3 * glow, c);
                    open = c < 0.05;
                }

                let dmx = xf - MOON_X;
                let dmy = y - MOON_Y;
                let dm = (dmx * dmx + dmy * dmy).sqrt();
                let halo = (-dm / 7.0).exp() * 0.22 + (-dm / 22.0).exp() * 0.07;
                cr += halo * 0.8;
                cg += halo * 0.85;
                cb += halo;
                if dm < MOON_R + 0.6 {
                    let inside = smooth(MOON_R + 0.5, MOON_R - 0.5, dm);
                    let ox = dmx - 2.3;
                    let oy = dmy + 1.7;
                    let lit = inside * smooth(MOON_R - 0.6, MOON_R + 0.4, (ox * ox + oy * oy).sqrt());
                    let earth = inside * 0.08;
                    cr = mix(cr, 1.0, lit) + earth * 0.6;
                    cg = mix(cg, 0.95, lit) + earth * 0.7;
                    cb = mix(cb, 0.82, lit) + earth;
                    open = false;
                }

                if y >= ft {
                    let depth = y - ft;
                    let tex = fbm_py(xf * 0.12, y * 0.25, 3, 0.0);
                    let rim = smooth(1.4, 0.0, depth) * wm;
                    let haze = smooth(HY - 4.0, HY, y) * (0.3 + 0.7 * wm);
                    cr = 0.07 + 0.04 * tex + 0.7 * rim + 0.14 * haze;
                    cg = 0.04 + 0.02 * tex + 0.28 * rim + 0.06 * haze;
                    cb = 0.11 + 0.05 * tex + 0.22 * rim + 0.1 * haze;
                    fl = 0.02;
                    open = false;
                }
                let nt = near_top(xf);
                if y >= nt {
                    let tex = fbm_py(xf * 0.2, y * 0.3, 3, 0.0);
                    let rim = smooth(1.2, 0.0, y - nt) * (0.2 + 0.6 * wm);
                    cr = 0.025 + 0.02 * tex + 0.3 * rim;
                    cg = 0.02 + 0.015 * tex + 0.1 * rim;
                    cb = 0.045 + 0.03 * tex + 0.2 * rim;
                    fl = 0.01;
                    open = false;
                }
                sr[k] = cr;
                sg[k] = cg;
                sb[k] = cb;
                sfloor[k] = fl;

                let chance = 0.993 - 0.02 * (1.0 - v) * (1.0 - v);
                if open && v < 0.7 && hash(x as i32, r as i32 * 5 + 3) > chance {
                    let s = (0.55 + 0.45 * hash(r as i32, x as i32 + 9)) * smooth(0.7, 0.2, v) * (1.0 - 0.6 * wm * v);
                    stars.push((k, 1.0 + (hash(x as i32, r as i32) * 5.0).floor(), hash(r as i32 * 3, x as i32) * 6.283, s));
                }
            }
        }

        let mut g_z = [0.0f32; H];
        let mut g_d = [0.0f32; H];
        let mut g_ez = [0.0f32; H];
        for r in HY_R..H {
            let d = (r as f32 + 0.5) * INV_S - HY;
            g_d[r] = d;
            g_z[r] = F / d;
            g_ez[r] = F / (d - 0.5 * INV_S).max(0.05) - F / (d + 0.5 * INV_S);
        }

        let mut sky_cells = vec![0u8; HY_R * W * 4];
        let mut fr = vec![0.0f32; N];
        let mut fg = vec![0.0f32; N];
        let mut fb = vec![0.0f32; N];
        let mut ff = vec![0.0f32; N];
        for r in 0..HY_R {
            let bayer_row = (r & 3) * 4;
            for x in 0..W {
                let k = r * W + x;
                let cr = sr[k];
                let cg = sg[k];
                let cb = sb[k];
                let floor = sfloor[k];
                fr[k] = cr;
                fg[k] = cg;
                fb[k] = cb;
                ff[k] = floor;
                let peak = cr.max(cg).max(cb).max(1e-4);
                let level = clamp01(floor + (1.0 - floor) * fast_pow085(peak) * 0.95);
                let dither = BAYER[bayer_row + (x & 3)];
                write_halftone_cell_peak(&mut sky_cells, k, cr, cg, cb, peak, level, dither, &lut);
            }
        }

        Self {
            lut,
            warm,
            sr,
            sg,
            sb,
            sfloor,
            stars,
            g_z,
            g_d,
            g_ez,
            fr,
            fg,
            fb,
            ff,
            sky_cells,
            dirty: Vec::with_capacity(4096),
            dirty_stamp: vec![0u32; N],
            frame_id: 1,
            things: Vec::with_capacity(64),
        }
    }

    #[inline(always)]
    fn mark_dirty(&mut self, k: usize) {
        if self.dirty_stamp[k] != self.frame_id {
            self.dirty_stamp[k] = self.frame_id;
            self.dirty.push(k);
        }
    }

    fn draw_rect(&mut self, x0: f32, x1: f32, y0: f32, y1: f32, r: f32, g: f32, b: f32, a: f32) {
        let c0 = (x0 * SCALE).floor().max(0.0) as i32;
        let c1 = ((x1 * SCALE).ceil() as i32 - 1).min(W as i32 - 1);
        let r0 = (y0 * SCALE).floor().max(0.0) as i32;
        let r1 = ((y1 * SCALE).ceil() as i32 - 1).min(H as i32 - 1);
        if c0 > c1 || r0 > r1 {
            return;
        }
        for row in r0..=r1 {
            let cy = overlap(row as f32 * INV_S, (row as f32 + 1.0) * INV_S, y0, y1) * SCALE;
            for col in c0..=c1 {
                let k2 = (row as usize) * W + (col as usize);
                let q = a * cy * overlap(col as f32 * INV_S, (col as f32 + 1.0) * INV_S, x0, x1) * SCALE;
                self.mark_dirty(k2);
                self.fr[k2] += (r - self.fr[k2]) * q;
                self.fg[k2] += (g - self.fg[k2]) * q;
                self.fb[k2] += (b - self.fb[k2]) * q;
                self.ff[k2] += (0.02 - self.ff[k2]) * q;
            }
        }
    }

    fn draw_box(&mut self, xa: f32, xb: f32, ha: f32, hb: f32, z: f32, r: f32, g: f32, b: f32, a: f32) {
        let d = F / z;
        let dp = F / (z + SHUT * 0.35);
        let x0 = VPX + xa * d;
        let x1 = VPX + xb * d;
        let p0 = VPX + xa * dp;
        let p1 = VPX + xb * dp;
        let u0 = x0.min(p0);
        let u1 = x1.max(p1);
        self.draw_rect(
            u0,
            u1,
            HY + (1.0 - hb) * d,
            HY + (1.0 - ha) * d,
            r,
            g,
            b,
            a * ((x1 - x0 + 0.3) / (u1 - u0 + 0.3)).min(1.0),
        );
    }

    fn draw_glow(&mut self, cx: f32, cy: f32, core: f32, rad: f32, streak: f32, r: f32, g: f32, b: f32, s: f32) {
        let reach = rad * 4.0 + streak;
        let c0 = ((cx - reach) * SCALE).floor().max(0.0) as i32;
        let c1 = ((cx + reach) * SCALE).ceil().min((W - 1) as f32) as i32;
        let r0 = ((cy - rad * 4.0) * SCALE).floor().max(0.0) as i32;
        let r1 = ((cy + rad * 4.0) * SCALE).ceil().min((H - 1) as f32) as i32;
        if c0 > c1 || r0 > r1 {
            return;
        }
        let inv_rad = -1.0 / rad;
        let inv_streak = if streak > 0.0 { -1.0 / streak } else { 0.0 };
        for row in r0..=r1 {
            let dy = (row as f32 + 0.5) * INV_S - cy;
            let dy_exp = if streak > 0.0 { fast_exp(-dy.abs() / 0.7) * 0.35 } else { 0.0 };
            for col in c0..=c1 {
                let dx = (col as f32 + 0.5) * INV_S - cx;
                let dd = (dx * dx + dy * dy).sqrt();
                let mut e = smooth(core + 0.7, core - 0.3, dd) * 1.2 + fast_exp(dd * inv_rad) * 0.55;
                if streak > 0.0 {
                    e += dy_exp * fast_exp(dx.abs() * inv_streak);
                }
                e *= s;
                let k2 = (row as usize) * W + (col as usize);
                self.mark_dirty(k2);
                self.fr[k2] += r * e;
                self.fg[k2] += g * e;
                self.fb[k2] += b * e;
            }
        }
    }

    pub fn render(&mut self, t: f32, cells: &mut [u8]) {
        self.frame_id = self.frame_id.wrapping_add(1);
        if self.frame_id == 0 {
            self.dirty_stamp.fill(0);
            self.frame_id = 1;
        }
        let tt = t.rem_euclid(T);
        let cam = V * tt;
        let ahead = 15.0 + 4.0 * fast_sin((tt / T) * std::f32::consts::TAU);
        let mut cars: [f32; 3] = [0.0; 3];
        let mut n_cars = 0usize;
        for &t0 in &ONCOMING {
            let z = FAR - (V + 16.0) * (tt - t0).rem_euclid(T);
            if z > 0.7 {
                cars[n_cars] = z;
                n_cars += 1;
            }
        }
        let sign = FAR - V * (tt + 6.1).rem_euclid(T);

        cells[..HY_R * W * 4].copy_from_slice(&self.sky_cells);

        for si in 0..self.stars.len() {
            let (k, rate, ph, str_s) = self.stars[si];
            let tw = 0.55 + 0.45 * fast_sin((tt / T) * std::f32::consts::TAU * rate * 3.0 + ph);
            let s = str_s * tw;
            self.mark_dirty(k);
            self.fr[k] = self.fr[k].max(s * 0.9);
            self.fg[k] = self.fg[k].max(s * 0.93);
            self.fb[k] = self.fb[k].max(s);
        }

        for r in HY_R..H {
            let d = self.g_d[r];
            let z = self.g_z[r];
            let ez = self.g_ez[r];
            let cw = 1.0 / d;
            let cw_px = cw * INV_S;
            let inv_cw_px = 1.0 / cw_px;
            let w0 = z - ez / 2.0 + cam - SHUT;
            let w1 = z + ez / 2.0 + cam;
            let dash = (span(w1, DASH, DASH_GAP) - span(w0, DASH, DASH_GAP)) / (w1 - w0);
            let beam_z = smooth(1.2, 3.5, z) / (1.0 + (z / 13.0).powi(2));
            let sheen = fast_exp(-d / 2.4);
            let tex_amp = smooth(1.0, 9.0, d);
            let zw = (z + cam) * 0.125;
            let zw_i = ((zw * 10.0) as i32) % 240;
            let inv_w1 = 1.0 / (0.5 + 0.045 * z);
            let inv_w2 = 1.0 / (1.6 + 0.12 * z);
            let mut car_inv_w = [0.0f32; 3];
            let mut car_amp = [0.0f32; 3];
            let mut active_cars = 0usize;
            for ci in 0..n_cars {
                let cz = cars[ci];
                if z < cz {
                    let dz = cz - z;
                    car_inv_w[active_cars] = 1.0 / (0.45 + 0.13 * dz);
                    car_amp[active_cars] = smooth(0.0, 1.5, dz) / (1.0 + (dz / 9.0).powi(2)) * smooth(FAR, 70.0, cz);
                    active_cars += 1;
                }
            }
            let ahead_red_amp = if z < ahead {
                let dz = ahead - z;
                (1.0 / (0.06 + 0.012 * dz), fast_exp(-dz / 2.2) * 0.7)
            } else {
                (0.0, 0.0)
            };
            let row_off = r * W;
            let bayer_row = (r & 3) * 4;

            for x in 0..W {
                let k = row_off + x;
                let cap_x = ((x as f32 + 0.5) * INV_S - VPX) * cw;
                let wm = self.warm[x];
                let road = cap_x > ROAD_L && cap_x < ROAD_R;
                let b1 = cap_x * inv_w1;
                let b2 = cap_x * inv_w2;
                let mut beam = beam_z * (fast_exp(-b1 * b1) + 0.25 * fast_exp(-b2 * b2));
                if z > ahead && cap_x.abs() < 0.55 {
                    beam *= 0.15;
                }
                let mut lr = 0.16 + beam;
                let mut lg = 0.15 + 0.92 * beam;
                let mut lb = 0.26 + 0.7 * beam;
                for ci in 0..active_cars {
                    let wd = (cap_x - LANE_L) * car_inv_w[ci];
                    let wash = fast_exp(-wd * wd) * car_amp[ci];
                    lr += 0.75 * wash;
                    lg += 0.8 * wash;
                    lb += 0.95 * wash;
                }
                let (mut cr, mut cg, mut cb) = if road {
                    let grit = 0.85 + 0.3 * hash(x as i32 * 7 + r as i32, zw_i) * tex_amp;
                    let a = 0.16 * grit;
                    (
                        a * lr + sheen * (0.5 * wm + 0.12),
                        a * lg + sheen * (0.24 * wm + 0.08),
                        a * lb + sheen * (0.22 * wm + 0.16),
                    )
                } else {
                    let tex = smooth(0.4, 0.72, fbm_py(cap_x * 5.0, zw, 2, 24.0));
                    let a = 0.012 + 0.22 * tex * tex * (0.3 + 0.7 * tex_amp);
                    let l = (lr + lg + lb) * (1.0 / 3.0);
                    (
                        a * (l * 1.05 + 0.3 * beam) + sheen * 0.3 * wm,
                        a * (l * 0.72 + 0.2 * beam) + sheen * 0.13 * wm,
                        a * (l * 0.9 + 0.05 * beam) + sheen * 0.16 * wm,
                    )
                };

                let lo = cap_x - cw_px * 0.5;
                let hi = cap_x + cw_px * 0.5;
                let yel = overlap(lo, hi, CENTRE - 0.05, CENTRE + 0.05) * inv_cw_px * dash;
                let wht = (overlap(lo, hi, ROAD_R - 0.04, ROAD_R + 0.04) + overlap(lo, hi, ROAD_L - 0.04, ROAD_L + 0.04)) * inv_cw_px;
                let back = 0.22 + 1.6 * (lr - 0.16) + 0.25 * sheen;
                if yel > 0.0 {
                    cr = mix(cr, 1.0 * back, yel);
                    cg = mix(cg, 0.72 * back, yel);
                    cb = mix(cb, 0.24 * back, yel);
                }
                if wht > 0.0 {
                    cr = mix(cr, 0.85 * back, wht);
                    cg = mix(cg, 0.86 * back, wht);
                    cb = mix(cb, 0.92 * back, wht);
                }
                if ahead_red_amp.1 > 0.0 {
                    let r1 = (cap_x - 0.36) * ahead_red_amp.0;
                    let r2 = (cap_x + 0.36) * ahead_red_amp.0;
                    let red = (fast_exp(-r1 * r1) + fast_exp(-r2 * r2)) * ahead_red_amp.1;
                    cr += red;
                    cg += red * 0.12;
                    cb += red * 0.12;
                }
                self.fr[k] = cr;
                self.fg[k] = cg;
                self.fb[k] = cb;
                let floor = if road { 0.03 } else { 0.02 };
                self.ff[k] = floor;
                let peak = cr.max(cg).max(cb).max(1e-4);
                let level = clamp01(floor + (1.0 - floor) * fast_pow085(peak) * 0.95);
                let dither = BAYER[bayer_row + (x & 3)];
                write_halftone_cell_peak(cells, k, cr, cg, cb, peak, level, dither, &self.lut);
            }
        }

        for &xw in &[POLE_X - 0.45, POLE_X + 0.45] {
            for x in (VPX * SCALE + 3.0) as usize..W {
                let dx = (x as f32 + 0.5) * INV_S - VPX;
                let z = (F * xw) / dx;
                if z > FAR {
                    continue;
                }
                let u = (z + cam - 3.0).rem_euclid(POLE_GAP) / POLE_GAP;
                let h = 5.6 - 2.4 * u * (1.0 - u);
                let yw = HY + ((1.0 - h) * dx) / xw;
                let thick = 0.55 * (1.0 + ((1.0 - h) / xw).powi(2)).sqrt();
                let r0 = ((yw - thick) * SCALE).floor().max(0.0) as usize;
                let r1 = (((yw + thick) * SCALE).ceil() as usize).min(HY_R + (20.0 * SCALE) as usize).min(H - 1);
                for r in r0..=r1 {
                    let a = clamp01(1.0 - ((r as f32 + 0.5) * INV_S - yw).abs() / thick) * 0.85;
                    let k = r * W + x;
                    self.mark_dirty(k);
                    self.fr[k] = mix(self.fr[k], 0.03, a);
                    self.fg[k] = mix(self.fg[k], 0.025, a);
                    self.fb[k] = mix(self.fb[k], 0.05, a);
                    self.ff[k] = mix(self.ff[k], 0.0, a);
                }
            }
        }

        self.things.clear();
        for &(xp, off, gap, kind) in &[
            (ROAD_R + 0.3, 0.0, POST_GAP, 0),
            (ROAD_L - 0.3, 6.0, POST_GAP, 1),
            (POLE_X, 3.0, POLE_GAP, 2),
        ] {
            let mut z = (off - cam).rem_euclid(gap);
            while z < FAR {
                if z >= 0.7 {
                    if kind == 2 {
                        self.things.push(Thing::Pole(z));
                    } else {
                        self.things.push(Thing::Post(z, kind == 0));
                    }
                }
                z += gap;
            }
        }
        if sign > 0.7 {
            self.things.push(Thing::Motel(sign + 3.0));
            self.things.push(Thing::Sign(sign));
        }
        self.things.push(Thing::Ahead(ahead));
        for ci in 0..n_cars {
            self.things.push(Thing::Oncoming(cars[ci]));
        }
        self.things.sort_by(|a, b| b.z().partial_cmp(&a.z()).unwrap_or(std::cmp::Ordering::Equal));

        for ti in 0..self.things.len() {
            match self.things[ti] {
                Thing::Pole(z) => {
                    self.draw_box(POLE_X - 0.12, POLE_X + 0.12, 0.0, 6.3, z, 0.008, 0.006, 0.012, 1.0);
                    self.draw_box(POLE_X - 0.6, POLE_X + 0.6, 5.5, 5.66, z, 0.008, 0.006, 0.012, 1.0);
                }
                Thing::Post(z, right) => {
                    let xp = if right { ROAD_R + 0.3 } else { ROAD_L - 0.3 };
                    let lit = clamp01(7.0 / z) * if right { 1.0 } else { 0.7 };
                    self.draw_box(xp - 0.035, xp + 0.035, 0.0, 0.5, z, 0.06 + 0.26 * lit, 0.06 + 0.25 * lit, 0.08 + 0.24 * lit, 1.0);
                    let s = 0.25 + 1.1 * lit;
                    self.draw_box(
                        xp - 0.04,
                        xp + 0.04,
                        0.37,
                        0.47,
                        z,
                        s,
                        s * if right { 0.9 } else { 0.62 },
                        s * if right { 0.75 } else { 0.2 },
                        1.0,
                    );
                }
                Thing::Motel(mz) => {
                    let d = F / mz;
                    let x0 = VPX + 7.0 * d;
                    let x1 = VPX + 14.0 * d;
                    let y0 = HY + (1.0 - 1.3) * d;
                    let y1 = HY + d;
                    self.draw_rect(x0, x1, y0, y1, 0.06, 0.05, 0.08, 1.0);
                    for i in 0..6 {
                        if i == 4 {
                            continue;
                        }
                        let wx = x0 + ((i as f32 + 0.3) / 6.0) * (x1 - x0);
                        self.draw_rect(wx, wx + 0.5 * (x1 - x0) / 6.0, y0 + 0.35 * (y1 - y0), y0 + 0.6 * (y1 - y0), 1.0, 0.7, 0.35, 0.9);
                    }
                }
                Thing::Sign(sz) => {
                    let d = F / sz;
                    self.draw_box(4.6, 4.72, 0.0, 2.4, sz, 0.05, 0.04, 0.06, 1.0);
                    let x0 = VPX + 3.0 * d;
                    let x1 = VPX + 6.3 * d;
                    let y0 = HY + (1.0 - 3.6) * d;
                    let y1 = HY + (1.0 - 2.4) * d;
                    let bw = x1 - x0;
                    let c0 = (x0 * SCALE).floor().max(0.0) as i32;
                    let c1 = ((x1 * SCALE).ceil() as i32 - 1).min(W as i32 - 1);
                    let r0 = (y0 * SCALE).floor().max(0.0) as i32;
                    let r1 = ((y1 * SCALE).ceil() as i32 - 1).min(H as i32 - 1);
                    for r in r0..=r1 {
                        for x in c0..=c1 {
                            let k = (r as usize) * W + (x as usize);
                            let u = (((x as f32 + 0.5) * INV_S - x0) / bw) * 22.0 - 1.5;
                            let v = (((r as f32 + 0.5) * INV_S - y0) / (y1 - y0)) * 8.0 - 1.5;
                            let (mut cr, mut cg, mut cb) = (0.1f32, 0.04f32, 0.1f32);
                            if bw < 9.0 {
                                cr = 1.0;
                                cg = 0.4;
                                cb = 0.5;
                            } else if u < -0.8 || u > 19.8 || v < -0.8 || v > 5.8 {
                                cr = 0.3;
                                cg = 0.95;
                                cb = 0.88;
                            } else if u >= 0.0 && v >= 0.0 && u < 19.0 && v < 5.0 {
                                let col = u.floor() as usize;
                                let lit = col % 4 != 3 && GLYPHS[v.floor() as usize][col] == b'1';
                                if lit {
                                    cr = 1.0;
                                    cg = 0.32;
                                    cb = 0.38;
                                }
                            }
                            let a = overlap(x as f32 * INV_S, (x as f32 + 1.0) * INV_S, x0, x1)
                                * overlap(r as f32 * INV_S, (r as f32 + 1.0) * INV_S, y0, y1)
                                * SCALE
                                * SCALE;
                            self.mark_dirty(k);
                            self.fr[k] = mix(self.fr[k], cr, a);
                            self.fg[k] = mix(self.fg[k], cg, a);
                            self.fb[k] = mix(self.fb[k], cb, a);
                            self.ff[k] = mix(self.ff[k], 0.15, a);
                        }
                    }
                    let fade = smooth(FAR, 85.0, sz);
                    self.draw_glow((x0 + x1) * 0.5, (y0 + y1) * 0.5, 0.0, 1.5 + bw * 0.35, 0.0, 1.0, 0.3, 0.45, 0.35 * fade);
                }
                Thing::Ahead(az) => {
                    let lit = clamp01(11.0 / az);
                    self.draw_box(-0.46, 0.46, 0.12, 0.62, az, 0.12 + 0.4 * lit, 0.12 + 0.37 * lit, 0.15 + 0.3 * lit, 1.0);
                    self.draw_box(-0.32, 0.32, 0.62, 0.95, az, 0.05, 0.05, 0.08, 1.0);
                    self.draw_box(-0.46, 0.46, 0.0, 0.12, az, 0.02, 0.02, 0.03, 1.0);
                    self.draw_box(-0.43, -0.29, 0.44, 0.54, az, 1.0, 0.2, 0.18, 1.0);
                    self.draw_box(0.29, 0.43, 0.44, 0.54, az, 1.0, 0.2, 0.18, 1.0);
                }
                Thing::Oncoming(cz) => {
                    let s = smooth(40.0, 20.0, cz);
                    self.draw_box(LANE_L - 0.46, LANE_L + 0.46, 0.08, 0.6, cz, 0.04, 0.04, 0.06, s);
                    self.draw_box(LANE_L - 0.32, LANE_L + 0.32, 0.6, 0.92, cz, 0.03, 0.03, 0.05, s);
                }
            }
        }

        {
            let d = F / ahead;
            for &sx in &[-0.36f32, 0.36] {
                self.draw_glow(VPX + sx * d, HY + (1.0 - 0.49) * d, 0.07 * d, 0.8 + 0.12 * d, 0.0, 1.0, 0.15, 0.12, 0.6);
            }
        }
        for ci in 0..n_cars {
            let cz = cars[ci];
            let d = F / cz;
            let fade = smooth(FAR, 80.0, cz);
            let near = clamp01(4.0 / cz);
            for &sx in &[-0.33f32, 0.33] {
                self.draw_glow(VPX + (LANE_L + sx) * d, HY + (1.0 - 0.34) * d, 0.06 * d, 0.7 + 0.03 * d, 2.0 + 0.5 * d, 1.0, 0.96, 0.85, fade * (0.75 + 0.5 * near));
            }
        }

        for i in 0..self.dirty.len() {
            let k = self.dirty[i];
            let r = k / W;
            let x = k - r * W;
            let cr = self.fr[k];
            let cg = self.fg[k];
            let cb = self.fb[k];
            let floor = self.ff[k];
            let peak = cr.max(cg).max(cb).max(1e-4);
            let level = clamp01(floor + (1.0 - floor) * fast_pow085(peak) * 0.95);
            let dither = BAYER[(r & 3) * 4 + (x & 3)];
            write_halftone_cell_peak(cells, k, cr, cg, cb, peak, level, dither, &self.lut);
            if r < HY_R {
                self.fr[k] = self.sr[k];
                self.fg[k] = self.sg[k];
                self.fb[k] = self.sb[k];
                self.ff[k] = self.sfloor[k];
            }
        }
        self.dirty.clear();
    }
}
