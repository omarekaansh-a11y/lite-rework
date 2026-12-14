use super::common::{
    clamp01, fast_exp, fast_sin, fbm, fbm_wrap, hash, mix, noise, smooth, write_halftone_fast,
    PaletteLut, PowLut, H, INV_S, N, PI, SCALE, W,
};

const LOG_H: f32 = 100.0;

const CX: f32 = 100.0;
const RIM: f32 = 40.0;
const BASE: f32 = 86.0;
const HIGH: f32 = BASE - RIM;
const SPAN: f32 = 32.0;
const PLAIN: f32 = 76.0;
const SHORE: f32 = 81.0;

const SKY: u8 = 0;
const ROCK: u8 = 1;
const LAKE: u8 = 2;

const PH: usize = 160;
const ARCS: usize = 34;
const SPARKS: usize = 110;
const GRAV: f32 = 50.0;

const PALETTE: [u32; 31] = [
    0x5a1a10, 0x7a2410, 0x982e0e, 0xb8380b, 0xd4480b, 0xea5e10, 0xf77a18, 0xff9628,
    0xffb244, 0xffcc63, 0xffe28c, 0xfff3c0, 0xfffcec,
    0x4a3a37, 0x63504b, 0x7d6863, 0x98827b, 0xb39d94, 0xcdb9af,
    0x8a4a3a, 0xa85a40, 0xc87048,
    0x3c4258, 0x5d6280, 0x8a90b4, 0xb4b9dc, 0xdfe2f7, 0xb9a8ff, 0xf4f0ff,
    0x1a1012, 0x2c1a18,
];

const RIVERS: [[f32; 7]; 5] = [
    [41.5, 75.0, -0.55, -0.5, 1.0, 0.09, 0.3],
    [41.5, 77.0, 0.45, 0.32, 1.0, 0.08, 2.1],
    [42.0, 80.0, -0.08, -0.22, 1.3, 0.06, 4.0],
    [43.0, 70.0, 0.15, 0.7, 0.8, 0.07, 5.2],
    [45.0, 73.0, -0.3, -0.85, 0.75, 0.05, 1.4],
];

#[inline(always)]
fn cone_y(x: f32) -> f32 {
    let d = (x - CX).abs();
    if d < 6.0 {
        let t = d / 6.0;
        RIM + 0.9 * (1.0 - t * t) - 0.6
    } else {
        BASE - HIGH / (1.0 + ((d - 6.0) / SPAN).powf(1.6))
            + 1.4 * (fbm(x * 0.13, 1.3, 3) - 0.5) * smooth(6.0, 20.0, d)
    }
}

#[inline(always)]
fn reach(y: f32) -> f32 {
    let f = (BASE - y) / HIGH;
    if f >= 1.0 {
        6.0
    } else if f <= 0.05 {
        95.0
    } else {
        (6.0 + SPAN * (1.0 / f - 1.0).powf(1.0 / 1.6)).min(95.0)
    }
}

#[inline(always)]
fn plume_x(y: f32) -> f32 {
    let d = RIM - y;
    CX + 0.01 * d * d
}

#[inline(always)]
fn plume_w(y: f32) -> f32 {
    8.0 + 27.0 * ((RIM - y).max(0.0) / RIM).powf(0.55) + 16.0 * smooth(14.0, -3.0, y)
}

struct Spark {
    vx: f32,
    vy: f32,
    period: f32,
    off: f32,
    x0: f32,
}

pub struct VolcanoNight {
    lut: PaletteLut,
    pow_lut: PowLut,
    mat: Vec<u8>,
    rock: Vec<f32>,
    crack: Vec<f32>,
    phase: Vec<f32>,
    shore_at: Vec<f32>,
    top_at: Vec<f32>,
    riv_id: Vec<u8>,
    riv_s: Vec<f32>,
    riv_a: Vec<f32>,
    riv_k: Vec<f32>,
    riv_glow: Vec<f32>,
    tex_a: Vec<f32>,
    tex_b: Vec<f32>,
    haze: Vec<f32>,
    sp: Vec<Spark>,
    r_buf: Vec<f32>,
    g_buf: Vec<f32>,
    b_buf: Vec<f32>,
    fade_at: Vec<f32>,
    add_r: Vec<f32>,
    add_g: Vec<f32>,
    add_b: Vec<f32>,
    bolt_cells: [i32; 128],
    sr: Vec<f32>,
    sg: Vec<f32>,
    sb: Vec<f32>,
    sky_glow: Vec<f32>,
    vg_arr: Vec<f32>,
    stars: Vec<(usize, f32, f32, f32)>,
}

impl VolcanoNight {
    pub fn new() -> Self {
        let mut mat = vec![0u8; N];
        let mut rock = vec![0.0f32; N];
        let mut crack = vec![0.0f32; N];
        let mut phase = vec![0.0f32; N];
        let mut shore_at = vec![0.0f32; W];
        let mut top_at = vec![0.0f32; W];

        for x in 0..W {
            let px = (x as f32 + 0.5) * INV_S;
            shore_at[x] = SHORE + 2.0 * (fbm(px * 0.045, 9.0, 3) - 0.5) * 2.0 + 0.7 * noise(px * 0.3, 2.0);
            top_at[x] = cone_y(px).min(PLAIN + 1.6 * (fbm(px * 0.06, 5.0, 3) - 0.5));
        }

        let cell_pt = |i: i32, j: i32| -> (f32, f32) {
            (i as f32 + hash(i, j * 7 + 1), j as f32 + hash(i * 3 + 5, j))
        };

        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..W {
                let px = (x as f32 + 0.5) * INV_S;
                let k = r * W + x;
                if y >= shore_at[x] {
                    mat[k] = LAKE;
                } else if y >= top_at[x] {
                    mat[k] = ROCK;
                    let sgn = if px < CX { -1.0 } else { 1.0 };
                    rock[k] = 0.55 * fbm(px * 0.3 + y * 0.04 * sgn * 3.0, y * 0.07, 3)
                        + 0.45 * fbm(px * 0.5, y * 0.5, 2);
                    if y > PLAIN - 3.0 {
                        let sx = px / 7.0;
                        let sy = (y - PLAIN) / 2.6 + 40.0;
                        let ix = sx.floor() as i32;
                        let iy = sy.floor() as i32;
                        let mut f1 = 9.0f32;
                        let mut f2 = 9.0f32;
                        for j in (iy - 1)..=(iy + 1) {
                            for i in (ix - 1)..=(ix + 1) {
                                let (cpx, cpy) = cell_pt(i, j);
                                let d = (cpx - sx).hypot(cpy - sy);
                                if d < f1 {
                                    f2 = f1;
                                    f1 = d;
                                } else if d < f2 {
                                    f2 = d;
                                }
                            }
                        }
                        let near = smooth(PLAIN - 3.0, PLAIN + 3.0, y);
                        crack[k] = smooth(0.16, 0.02, f2 - f1) * near * (0.4 + 0.6 * fbm(px * 0.08, y * 0.2, 2));
                        phase[k] = fbm(px * 0.05, y * 0.1, 2) * 12.0;
                    }
                }
            }
        }

        let mut riv_id = vec![255u8; N];
        let mut riv_s = vec![0.0f32; N];
        let mut riv_a = vec![0.0f32; N];
        let mut riv_k = vec![0.0f32; N];
        let mut riv_glow = vec![0.0f32; N];

        for (id, &[y0, y1, f0, f1, wm, amp, ph]) in RIVERS.iter().enumerate() {
            let mut pts: Vec<[f32; 4]> = Vec::new();
            let mut s = 0.0f32;
            let mut lx = 0.0f32;
            let mut ly = 0.0f32;
            let mut y = y0;
            while y <= y1 {
                let k = (y - y0) / (y1 - y0);
                let f = f0 + (f1 - f0) * smooth(0.0, 1.0, k)
                    + amp * (k * PI * 4.0 + ph).sin()
                    + 0.05 * (noise(k * 7.0, id as f32 * 7.0) - 0.5);
                let x = CX + f * reach(y);
                if !pts.is_empty() {
                    s += (x - lx).hypot(y - ly);
                }
                pts.push([x, y, s, k]);
                lx = x;
                ly = y;
                y += 0.25;
            }
            let r0 = ((y0 - 3.0) * SCALE).floor().max(0.0) as usize;
            let r1 = (((y1 + 5.0) * SCALE).ceil() as usize).min(H);
            for r in r0..r1 {
                let y = (r as f32 + 0.5) * INV_S;
                for x in 0..W {
                    let k = r * W + x;
                    if mat[k] != ROCK {
                        continue;
                    }
                    let px_cell = (x as f32 + 0.5) * INV_S;
                    let mut bd = 1e9f32;
                    let mut bi = 0usize;
                    for (i, p) in pts.iter().enumerate() {
                        if (p[1] - y).abs() > 7.0 {
                            continue;
                        }
                        let dx = p[0] - px_cell;
                        let dy = p[1] - y;
                        let d = dx * dx + dy * dy;
                        if d < bd {
                            bd = d;
                            bi = i;
                        }
                    }
                    if bd > 1e8 {
                        continue;
                    }
                    let px = pts[bi][0];
                    let ps = pts[bi][2];
                    let pk = pts[bi][3];
                    let d = bd.sqrt();
                    let hw = (0.55 + 1.3 * pk + 1.4 * smooth(0.85, 1.0, pk)) * wm;
                    let heat = 1.0 - 0.55 * pk;
                    riv_glow[k] = riv_glow[k].max((-(d - hw).max(0.0) / 2.2).exp() * heat);
                    if d < hw && (riv_id[k] == 255 || d / hw < riv_a[k].abs()) {
                        riv_id[k] = id as u8;
                        riv_s[k] = ps;
                        riv_a[k] = if px_cell < px { -1.0 } else { 1.0 } * (d / hw);
                        riv_k[k] = pk;
                    }
                }
            }
        }

        let mut tex_a = vec![0.0f32; W * PH];
        let mut tex_b = vec![0.0f32; W * PH];
        for r in 0..PH {
            for x in 0..W {
                let px = (x as f32 + 0.5) * INV_S;
                let q = fbm_wrap(px * 0.03, r as f32 * 0.03, 3, 0, (PH as f32 * 0.03) as i32);
                tex_a[r * W + x] = fbm_wrap(px * 0.07 + q * 1.5, r as f32 * 0.07, 4, 0, (PH as f32 * 0.07) as i32);
                tex_b[r * W + x] = fbm_wrap(px * 0.12 + 40.0, r as f32 * 0.12, 3, 0, (PH as f32 * 0.12) as i32);
            }
        }

        let mut haze = vec![0.0f32; N];
        for k in 0..N {
            let px = ((k % W) as f32 + 0.5) * INV_S;
            let py = ((k / W) as f32 + 0.5) * INV_S;
            haze[k] = fbm(px * 0.04, py * 0.07, 3);
        }

        let sp = (0..(ARCS + SPARKS))
            .map(|i| Spark {
                vx: (hash(i as i32, 1) - 0.5) * 2.0,
                vy: hash(i as i32, 2),
                period: 2.6 + 1.4 * hash(i as i32, 3),
                off: hash(i as i32, 4) * 10.0,
                x0: (hash(i as i32, 5) - 0.5) * 4.0,
            })
            .collect();

        let mut fade_at = vec![1.0f32; N];
        for k in 0..N {
            if mat[k] == LAKE {
                let r = k / W;
                fade_at[k] = smooth(LOG_H + 6.0, LOG_H - 6.0, (r as f32 + 0.5) * INV_S);
            }
        }

        let lut = PaletteLut::new(&PALETTE);
        let pow_lut = PowLut::new(0.85, 0.95);
        let mut sr = vec![0.0f32; N];
        let mut sg = vec![0.0f32; N];
        let mut sb = vec![0.0f32; N];
        let mut sky_glow = vec![0.0f32; N];
        let mut vg_arr = vec![0.0f32; N];
        let mut stars = Vec::new();
        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            let v = y / PLAIN;
            let gy = (y - RIM - 12.0) / 38.0;
            let warm = smooth(0.0, RIM + 20.0, y);
            let v6 = v.powi(6);
            for x in 0..W {
                let px_cell = (x as f32 + 0.5) * INV_S;
                let k = r * W + x;
                let dcx = px_cell - CX;
                let dcy = (y - RIM + 1.0) * 1.4;
                let dc = (dcx * dcx + dcy * dcy).sqrt();
                let vg = (-dc / 1.4).exp() * 1.3 + (-dc / 5.0).exp() * 0.2;
                vg_arr[k] = vg;
                let m = mat[k];
                if m == SKY {
                    let veil = 0.85 + 0.3 * haze[k];
                    let gx = dcx / 66.0;
                    let glow = 0.5 * (-(gx * gx + gy * gy) * 2.2).exp() + 0.16 * (-dc / 14.0).exp() + 0.2 * v6;
                    sky_glow[k] = glow;
                    sr[k] = (0.005 + glow) * veil;
                    sg[k] = (0.005 + glow * (0.1 + 0.22 * warm)) * veil;
                    sb[k] = (0.012 + glow * 0.05) * veil;
                    if hash(x as i32, r as i32 * 3 + 11) > 0.982 {
                        let freq = 1.5 + hash(x as i32, r as i32) * 3.0;
                        let phase = hash(r as i32, x as i32) * 6.28;
                        let falloff = smooth(0.25, 0.04, glow) * smooth(PLAIN - 4.0, 20.0, y);
                        if falloff > 0.0 {
                            stars.push((k, freq, phase, falloff));
                        }
                    }
                } else if m == ROCK {
                    let s = rock[k];
                    let rg = riv_glow[k];
                    let up = (-dc / 6.0).exp() * 0.9 + (-dc / 22.0).exp() * 0.06;
                    let brow = smooth(top_at[x] + 1.4, top_at[x], y) * 0.55 * (-dc / 90.0).exp();
                    let lit = (rg * 0.22 + rg * rg * 0.3 + up + brow) * (0.4 + 0.9 * s);
                    sr[k] = 0.012 + 0.04 * s + lit * 0.9;
                    sg[k] = 0.01 + 0.024 * s + lit * 0.22;
                    sb[k] = 0.012 + 0.024 * s + lit * 0.05;
                }
            }
        }

        Self {
            lut,
            pow_lut,
            mat,
            rock,
            crack,
            phase,
            shore_at,
            top_at,
            riv_id,
            riv_s,
            riv_a,
            riv_k,
            riv_glow,
            tex_a,
            tex_b,
            haze,
            sp,
            r_buf: vec![0.0f32; N],
            g_buf: vec![0.0f32; N],
            b_buf: vec![0.0f32; N],
            fade_at,
            add_r: vec![0.0f32; N],
            add_g: vec![0.0f32; N],
            add_b: vec![0.0f32; N],
            bolt_cells: [0; 128],
            sr,
            sg,
            sb,
            sky_glow,
            vg_arr,
            stars,
        }
    }

    #[inline(always)]
    fn sample(tex: &[f32], x: f32, y: f32) -> f32 {
        let yi = y.floor() as i32;
        let fy = y - yi as f32;
        let r0 = yi.rem_euclid(PH as i32) as usize;
        let r1 = (r0 + 1) % PH;
        let xi = ((x * SCALE).floor() as i32).clamp(0, W as i32 - 1) as usize;
        tex[r0 * W + xi] + (tex[r1 * W + xi] - tex[r0 * W + xi]) * fy
    }

    #[inline(always)]
    fn splat(&mut self, x: f32, y: f32, a: f32, cr: f32, cg: f32, cb: f32) {
        let xi = (x * SCALE).round() as i32;
        let yi = (y * SCALE).round() as i32;
        if xi < 0 || xi >= W as i32 || yi < 0 || yi >= H as i32 {
            return;
        }
        let k = yi as usize * W + xi as usize;
        if self.mat[k] == LAKE {
            return;
        }
        if cr * a > self.add_r[k] {
            self.add_r[k] = cr * a;
            self.add_g[k] = cg * a;
            self.add_b[k] = cb * a;
        }
    }

    pub fn render(&mut self, t: f32, cells: &mut [u8]) {
        self.add_r.fill(0.0);
        self.add_g.fill(0.0);
        self.add_b.fill(0.0);

        let surge = 0.65 + 0.35 * fast_sin(t * 1.3) * fast_sin(t * 0.47 + 1.0);
        for i in 0..self.sp.len() {
            let s_vx = self.sp[i].vx;
            let s_vy = self.sp[i].vy;
            let s_period = self.sp[i].period;
            let s_off = self.sp[i].off;
            let s_x0 = self.sp[i].x0;
            let tt = t + s_off;
            let n = (tt / s_period).floor() as i32;
            let tau = tt - n as f32 * s_period;
            let arc = i < ARCS;
            let kick = (0.82 + 0.3 * hash(i as i32, n + 99)) * (0.8 + 0.25 * surge);
            let vy = (if arc { 30.0 + 18.0 * s_vy } else { 18.0 + 24.0 * s_vy }) * kick;
            let vx = (if arc {
                (0.35 + 0.65 * s_vx.abs()) * s_vx.signum() * 20.0
            } else {
                s_vx * 11.0
            }) * kick
                + 1.0;
            let life = (2.0 * vy) / GRAV + 0.7;
            if tau > life {
                continue;
            }
            let tail = if arc { 0.34 } else { 0.04 };
            let steps = if arc { 26 } else { 2 };
            for j in 0..=steps {
                let u = tau - (j as f32 / steps as f32) * tail;
                if u < 0.0 {
                    break;
                }
                let x = CX + s_x0 + vx * u;
                let y = RIM - 0.8 - vy * u + 0.5 * GRAV * u * u;
                if y > cone_y(x) + 1.5 {
                    continue;
                }
                let age = u / life;
                let f = j as f32 / steps as f32;
                let a = (1.0 - 0.75 * f) * (1.0 - 0.5 * age) * if arc { 1.1 } else { 0.75 };
                self.splat(
                    x,
                    y,
                    a,
                    1.0,
                    mix(0.95, 0.35, (age + f * 0.6).min(1.0)),
                    mix(0.65, 0.04, (age * 1.4 + f).min(1.0)),
                );
            }
        }

        let slot = (t / 0.3).floor() as i32;
        let sf = t / 0.3 - slot as f32;
        let mut bolt = 0.0f32;
        let mut bx = 0.0f32;
        let mut by = 0.0f32;
        let mut bolt_len = 0usize;
        if hash(slot, 77) > 0.8 {
            bolt = if sf < 0.15 {
                1.0
            } else if sf < 0.3 {
                0.25
            } else if sf < 0.5 {
                0.85
            } else {
                (0.85 - (sf - 0.5) * 2.0).max(0.0)
            };
            let mut y = 4.0 + hash(slot, 3) * 8.0;
            let mut x = plume_x(y) + (hash(slot, 4) - 0.5) * plume_w(y) * 1.1;
            let len = (10.0 + hash(slot, 5) * 12.0) as i32;
            bx = x;
            by = y + len as f32 / 2.0;
            let branch_at = 3 + (hash(slot, 6) * 5.0).floor() as i32;
            let mut brx = 0.0f32;
            let mut bry = 0.0f32;
            let mut has_br = false;
            for i in 0..len {
                let nx = x + (hash(slot * 31 + i, 8) - 0.5) * 3.2;
                let ny = y + 1.0;
                for q in 0..=2 {
                    if bolt_len < self.bolt_cells.len() {
                        let qf = q as f32 / 2.0;
                        let xi = (mix(x, nx, qf) * SCALE).round() as i32;
                        let yi = (mix(y, ny, qf) * SCALE).round() as i32;
                        if xi >= 0 && xi < W as i32 && yi >= 0 && yi < H as i32 {
                            self.bolt_cells[bolt_len] = xi + yi * W as i32;
                            bolt_len += 1;
                        }
                    }
                }
                x = nx;
                y = ny;
                if i == branch_at {
                    brx = x;
                    bry = y;
                    has_br = true;
                }
            }
            if has_br {
                for i in 0..6 {
                    brx += if hash(slot, 40 + i) < 0.5 { 1.3 } else { -1.3 };
                    bry += 0.8;
                    if bolt_len < self.bolt_cells.len() {
                        let xi = (brx * SCALE).round() as i32;
                        let yi = (bry * SCALE).round() as i32;
                        if xi >= 0 && xi < W as i32 && yi >= 0 && yi < H as i32 {
                            self.bolt_cells[bolt_len] = xi + yi * W as i32;
                            bolt_len += 1;
                        }
                    }
                }
            }
        }

        let rise = t * 3.2;
        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            let in_plume_y = y < RIM + 1.0;
            let (px_p, pw_p, up_p, heat_p, young_p, fire_y_p, fire_g_p, sm_y_p) = if in_plume_y {
                let up = RIM - y;
                let heat = fast_exp(-up * 0.1) * 0.6 + 0.16 * fast_exp(-up * (1.0 / 30.0));
                let young = 0.3 + 0.7 * smooth(RIM - 4.0, RIM - 20.0, y);
                let fire_y = 0.45 + 0.55 * smooth(RIM - 2.0, RIM - 12.0, y);
                let fire_g = 0.18 + 0.25 * fast_exp(-up * (1.0 / 6.0));
                let pw = plume_w(y) * (1.0 + 0.13 * fast_sin((y + rise) * 0.42) + 0.07 * fast_sin((y + rise) * 0.9 + 2.0));
                (plume_x(y), pw, up, heat, young, fire_y, fire_g, smooth(-1.0, 3.0, y))
            } else {
                (0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0)
            };
            let inv_pw = 1.0 / pw_p;
            let row_w = r * W;

            for x in 0..W {
                let px_cell = (x as f32 + 0.5) * INV_S;
                let k = row_w + x;
                let m = self.mat[k];
                let mut cr;
                let mut cg;
                let mut cb;

                if m == SKY {
                    cr = self.sr[k];
                    cg = self.sg[k];
                    cb = self.sb[k];
                    let mut c = 0.0f32;
                    if in_plume_y {
                        let e = 1.0 - (px_cell - px_p).abs() * inv_pw;
                        if e > -0.5 {
                            let a = Self::sample(&self.tex_a, px_cell, y + rise);
                            let b = Self::sample(&self.tex_b, px_cell - t * 1.5, y + rise * 1.6);
                            let d = 0.65 * a + 0.35 * b;
                            c = smooth(0.0, 0.2, e + (a - 0.5) * 2.5 + (b - 0.5) * 0.7) * sm_y_p;
                            if c > 0.01 {
                                let below = 0.65 * Self::sample(&self.tex_a, px_cell, y + 3.5 + rise)
                                    + 0.35 * Self::sample(&self.tex_b, px_cell - t * 1.5, y + 3.5 + rise * 1.6);
                                let lb = clamp01(0.45 + (d - below) * 13.0);
                                let l2 = lb * lb;
                                let body = (0.15 + 0.5 * l2) * (0.7 + 0.3 * clamp01(e * 2.0)) * young_p;
                                let fire = heat_p * (0.2 + 1.1 * l2) * fire_y_p;
                                let mut pr = body + fire * 0.95;
                                let mut pg = body * 0.86 + fire * fire_g_p;
                                let mut pb = body * 0.8 + fire * 0.05;
                                if bolt > 0.0 {
                                    let dl = (px_cell - bx).hypot((y - by) * 0.8);
                                    let l_val = bolt * (fast_exp(-dl * 0.2) * 0.6 + fast_exp(-dl * 0.0625) * 0.22) * (0.3 + 0.9 * lb);
                                    pr += 0.7 * l_val;
                                    pg += 0.66 * l_val;
                                    pb += 0.95 * l_val;
                                }
                                let al = (c * 1.15).min(1.0);
                                cr = mix(cr, pr, al);
                                cg = mix(cg, pg, al);
                                cb = mix(cb, pb, al);
                            }
                        }
                    }
                    if c < 0.05 && hash(x as i32, r as i32 * 3 + 11) > 0.982 {
                        let tw = 0.6 + 0.4 * fast_sin(t * (1.5 + hash(x as i32, r as i32) * 3.0) + hash(r as i32, x as i32) * 6.28);
                        let s = (0.35 + 0.5 * tw) * smooth(0.25, 0.04, self.sky_glow[k]) * smooth(PLAIN - 4.0, 20.0, y);
                        cr = cr.max(s * 0.85);
                        cg = cg.max(s * 0.87);
                        cb = cb.max(s);
                    }
                    let _ = up_p;
                } else if m == ROCK {
                    cr = self.sr[k];
                    cg = self.sg[k];
                    cb = self.sb[k];
                    let id = self.riv_id[k];
                    if id != 255 {
                        let a = self.riv_a[k];
                        let kk = self.riv_k[k];
                        let sv = self.riv_s[k];
                        let id_f = id as f32;
                        let heat = clamp01(
                            (1.0 - 0.75 * a * a) * (1.0 - 0.5 * kk)
                                + 0.2 * (noise(sv * 0.9 - t * 4.5, a * 2.0 + id_f * 9.0) - 0.5),
                        );
                        let h2 = heat * heat;
                        let mut lr = 0.75 + 0.3 * heat;
                        let mut lg = 0.12 + 0.75 * h2;
                        let mut lb = 0.02 + 0.35 * h2 * h2;
                        let pn = noise(sv * 0.32 - t * 0.95, a * 1.3 + id_f * 13.0) * 0.7
                            + noise(sv * 0.8 - t * 2.4, a * 2.6 + id_f * 5.0) * 0.3;
                        let th = 0.6 - 0.22 * kk + 0.12 * a * a;
                        let plate = smooth(th, th + 0.05, pn);
                        let seam = smooth(th - 0.05, th, pn) * (1.0 - plate);
                        let dark = 0.13 + 0.12 * noise(sv * 1.5 - t * 0.95 * 4.7, a * 4.0);
                        lr = mix(lr, dark, plate) + seam * 0.3;
                        lg = mix(lg, dark * 0.3, plate) + seam * 0.15;
                        lb = mix(lb, dark * 0.2, plate);
                        let edge = smooth(1.0, 0.75, a.abs());
                        cr = mix(cr, lr, edge);
                        cg = mix(cg, lg, edge);
                        cb = mix(cb, lb, edge);
                    } else if self.crack[k] > 0.01 {
                        let pulse = 0.55 + 0.45 * fast_sin(t * 0.9 + self.phase[k]);
                        let g = self.crack[k] * pulse * (0.5 + self.riv_glow[k]);
                        cr += 0.75 * g;
                        cg += 0.18 * g;
                        cb += 0.03 * g;
                    }
                } else {
                    let sh = self.shore_at[x];
                    let depth = y - sh;
                    let w = noise(px_cell * 0.05 + t * 0.15, y * 0.9 - t * 0.9) * 0.6
                        + noise(px_cell * 0.15 - t * 0.3, y * 1.6 - t * 1.6) * 0.4;
                    let sx = (((px_cell + (w - 0.5) * 4.0) * SCALE).round() as i32).clamp(1, W as i32 - 2) as usize;
                    let sy = (((sh - depth * 3.0 - 1.0 - (w - 0.5) * 4.0) * SCALE).round() as i32)
                        .clamp(0, ((self.shore_at[sx] * SCALE).floor() as i32 - 1).max(0)) as usize;
                    let sk = sy * W + sx;
                    let band = 0.3 + 1.1 * smooth(0.35, 0.7, w);
                    let dim = 1.05 * (1.0 - depth * (1.0 / 45.0));
                    let rr = 0.5 * self.r_buf[sk] + 0.25 * (self.r_buf[sk - 1] + self.r_buf[sk + 1]);
                    let rg = 0.5 * self.g_buf[sk] + 0.25 * (self.g_buf[sk - 1] + self.g_buf[sk + 1]);
                    let rb = 0.5 * self.b_buf[sk] + 0.25 * (self.b_buf[sk - 1] + self.b_buf[sk + 1]);
                    cr = 0.01 + rr * band * dim;
                    cg = 0.01 + rg * band * dim * 0.9;
                    cb = 0.02 + rb * band * dim * 0.9;
                    let lip = smooth(1.5, 0.0, depth);
                    cr *= 1.0 - 0.7 * lip;
                    cg *= 1.0 - 0.7 * lip;
                    cb *= 1.0 - 0.7 * lip;
                }

                if m != LAKE {
                    let vg = self.vg_arr[k];
                    cr += vg + self.add_r[k];
                    cg += vg * 0.55 + self.add_g[k];
                    cb += vg * 0.18 + self.add_b[k];
                }
                self.r_buf[k] = cr;
                self.g_buf[k] = cg;
                self.b_buf[k] = cb;
            }
        }

        for idx in 0..bolt_len {
            let c = self.bolt_cells[idx];
            if c < 0 || (c as usize) >= N {
                continue;
            }
            let cu = c as usize;
            if self.mat[cu] != SKY {
                continue;
            }
            let v = (bolt * 1.4).min(1.0);
            self.r_buf[cu] = mix(self.r_buf[cu], 0.92, v);
            self.g_buf[cu] = mix(self.g_buf[cu], 0.9, v);
            self.b_buf[cu] = mix(self.b_buf[cu], 1.0, v);
        }

        for r in 0..H {
            for x in 0..W {
                let k = r * W + x;
                let cr = (self.r_buf[k] - 0.025).max(0.0);
                let cg = (self.g_buf[k] - 0.025).max(0.0);
                let cbl = (self.b_buf[k] - 0.025).max(0.0);
                write_halftone_fast(
                    cells,
                    &self.lut,
                    &self.pow_lut,
                    k,
                    r,
                    x,
                    cr,
                    cg,
                    cbl,
                    0.0,
                    self.fade_at[k],
                    false,
                );
            }
        }
    }
}
