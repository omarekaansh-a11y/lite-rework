use super::common::{
    clamp01, fast_pow085, fast_sin, hash, mix, noise2, smooth, PaletteLut, H, INV_S, N,
    SCALE as RES_SCALE, W,
};

const PALETTE: [[u8; 3]; 27] = [
    [0x16, 0x16, 0x16], [0x24, 0x24, 0x24], [0x36, 0x36, 0x36], [0x4a, 0x4a, 0x4a],
    [0x63, 0x63, 0x63], [0x7e, 0x7e, 0x7e], [0x9c, 0x9c, 0x9c], [0xbc, 0xbc, 0xbc],
    [0xdc, 0xdc, 0xdc], [0xff, 0xff, 0xff],
    [0xff, 0x2a, 0x3c], [0x9a, 0x1c, 0x28], [0xff, 0x74, 0x17], [0xa0, 0x4a, 0x10],
    [0xff, 0xdf, 0x2e], [0xa0, 0x8c, 0x1c], [0x38, 0xf5, 0x6a], [0x1f, 0x9a, 0x42],
    [0x24, 0xdc, 0xff], [0x16, 0x87, 0x9e], [0x3a, 0x64, 0xff], [0x23, 0x3f, 0x9e],
    [0x9a, 0x4c, 0xff], [0x5f, 0x2f, 0x9e], [0xff, 0xf4, 0xc8], [0xd4, 0xf6, 0xff],
    [0xff, 0xd2, 0xd6],
];

const INK: [&str; 26] = [
    "                              00",
    "                            000000",
    "                           00000000",
    "                          0000000000",
    "                         000000000000",
    "                        00000000000000",
    "                       0000000000000000",
    "                      000000000000000000",
    "                    0000000000000000000000",
    "                   000000000000000000000000",
    "                  00000000000000000000000000",
    "                 0000000000000000000000000000",
    "                000000000000000000000000000000",
    "               00000000000000000000000000000000",
    "             000000000000000000000000000000000000",
    "            00000000000000000000000000000000000000",
    "           0000000000000000000000000000000000000000",
    "          000000000000000000000000000000000000000000",
    "         00000000000000000000000000000000000000000000",
    "        0000000000000000000000000000000000000000000000",
    "       000000000000000000000000000000000000000000000000",
    "     0000000000000000000000000000000000000000000000000000",
    "    000000000000000000000000000000000000000000000000000000",
    "   00000000000000000000000000000000000000000000000000000000",
    "  0000000000000000000000000000000000000000000000000000000000",
    " 000000000000000000000000000000000000000000000000000000000000",
];

const PRISM_SCALE: f32 = 1.36;
const TOP: f32 = 12.0;
const ENTER: f32 = 0.46;
const LEAVE: f32 = 0.5;
const RED: f32 = 0.05;
const VIOLET: f32 = 0.4;
const DUST: usize = 700;

const BANDS: [[f32; 3]; 7] = [
    [1.0, 0.08, 0.14],
    [1.0, 0.42, 0.04],
    [1.0, 0.88, 0.12],
    [0.2, 1.0, 0.38],
    [0.12, 0.84, 1.0],
    [0.2, 0.36, 1.0],
    [0.6, 0.28, 1.0],
];

#[inline(always)]
fn spectrum(u: f32) -> [f32; 3] {
    let f = clamp01(u) * (BANDS.len() - 1) as f32;
    let i = (f.floor() as usize).min(BANDS.len() - 2);
    let k = f - i as f32;
    let a = BANDS[i];
    let b = BANDS[i + 1];
    [mix(a[0], b[0], k), mix(a[1], b[1], k), mix(a[2], b[2], k)]
}

#[inline(always)]
fn seg(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> (f32, f32) {
    let dx = bx - ax;
    let dy = by - ay;
    let s = clamp01(((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy));
    let ex = ax + dx * s - px;
    let ey = ay + dy * s - py;
    ((ex * ex + ey * ey).sqrt(), s)
}

struct Mote {
    mx: f32,
    my: f32,
    vx: f32,
    vy: f32,
    ph: f32,
    tw: f32,
}

struct TopCell {
    k: usize,
    r: usize,
    x: usize,
    xf: f32,
    yf: f32,
    has_beam: bool,
    beam_core: f32,
    beam_halo: f32,
    beam_s: f32,
    has_fan: bool,
    fan_u: f32,
    fan_r: f32,
    fan_w: f32,
    fan_sr: f32,
    fan_sg: f32,
    fan_sb: f32,
    fan_edge: f32,
    spot_base: f32,
    exit_base: f32,
    c: f32,
    py: f32,
    sheen: f32,
    inner: f32,
    ghost: f32,
    tint: f32,
    rim_e: f32,
    rim_near: f32,
    rim_top: f32,
}

struct FloorCell {
    k: usize,
    r: usize,
    x: usize,
    row_m: usize,
    fall: f32,
    h0: f32,
    spill_r: f32,
    spill_g: f32,
    spill_b: f32,
}

pub struct BlackPrism {
    lut: PaletteLut,
    floor_row: usize,
    by: f32,
    motes: Vec<Mote>,
    spark: Vec<f32>,
    spark_dirty: Vec<usize>,
    r_buf: Vec<f32>,
    g_buf: Vec<f32>,
    b_buf: Vec<f32>,
    blank_cells: Vec<u8>,
    top_cells: Vec<TopCell>,
    floor_cells: Vec<FloorCell>,
    floor_wob: Vec<isize>,
}

impl BlackPrism {
    pub fn new() -> Self {
        let gh = INK.len();
        let gw = INK.iter().map(|l| l.len()).max().unwrap_or(0);
        let mut c0 = gw;
        let mut c1 = 0usize;
        for l in &INK {
            for (c, ch) in l.bytes().enumerate() {
                if ch != b' ' {
                    c0 = c0.min(c);
                    c1 = c1.max(c);
                }
            }
        }
        let at = |c: isize, r: isize| -> f32 {
            if r >= 0 && (r as usize) < gh && c >= 0 {
                let line = INK[r as usize].as_bytes();
                let cu = c as usize;
                if cu < line.len() && line[cu] != b' ' {
                    return 1.0;
                }
            }
            0.0
        };
        let bilinear = |gx: f32, gy: f32| -> f32 {
            let x = gx - 0.5;
            let y = gy - 0.5;
            let xi = x.floor() as isize;
            let yi = y.floor() as isize;
            let fx = x - xi as f32;
            let fy = y - yi as f32;
            let a = at(xi, yi);
            let b = at(xi + 1, yi);
            let c = at(xi, yi + 1);
            let d = at(xi + 1, yi + 1);
            a + (b - a) * fx + (c - a) * fy + (a - b - c + d) * fx * fy
        };

        let left = 200.0 / 2.0 - ((c1 + 1 - c0) as f32 * PRISM_SCALE) / 2.0;
        let base = TOP + (gh as f32) * 2.0 * PRISM_SCALE;
        let floor_row = (base * RES_SCALE).round() as usize;

        let mut cov = vec![0.0f32; N];
        for r in 0..H {
            let py = (r as f32 + 0.5) * INV_S;
            for x in 0..W {
                let px = (x as f32 + 0.5) * INV_S;
                let mut s = 0.0;
                for j in -1..=1 {
                    for i in -1..=1 {
                        let gx = c0 as f32 + ((px + i as f32 * 0.9) - left) / PRISM_SCALE;
                        let gy = ((py + j as f32 * 1.1) - TOP) / (2.0 * PRISM_SCALE);
                        s += bilinear(gx, gy);
                    }
                }
                cov[r * W + x] = smooth(0.38, 0.62, s / 9.0);
            }
        }

        let mut rim = vec![0.0f32; N];
        for r in 1..(H - 1) {
            for x in 1..(W - 1) {
                let k = r * W + x;
                let gx = cov[k + 1] - cov[k - 1];
                let gy = cov[k + W] - cov[k - W];
                rim[k] = clamp01((gx * gx + gy * gy).sqrt() * 1.25 * RES_SCALE);
            }
        }

        let ax = 100.0;
        let ay = TOP;
        let lx = left;
        let rx = 200.0 - left;
        let by = base;
        let ex = mix(ax, lx, ENTER);
        let ey = mix(ay, by, ENTER);
        let xx = mix(ax, rx, LEAVE);
        let xy = mix(ay, by, LEAVE);
        let sx = -4.0f32;
        let sy = ey + 21.0;
        let bx = mix(ex, xx, 0.62);
        let bby = by - 1.0;

        let mut beam_d = vec![0.0f32; N];
        let mut beam_s = vec![0.0f32; N];
        let mut inner = vec![0.0f32; N];
        let mut ghost = vec![0.0f32; N];
        let mut fan_u = vec![-1.0f32; N];
        let mut fan_r = vec![0.0f32; N];
        let mut sheen = vec![0.0f32; N];

        let beam_len = ((ex - sx).powi(2) + (ey - sy).powi(2)).sqrt();
        let l_norm = ((by - ay).powi(2) + (ax - lx).powi(2)).sqrt();
        let r_norm = ((by - ay).powi(2) + (rx - ax).powi(2)).sqrt();

        for r in 0..H {
            let py = (r as f32 + 0.5) * INV_S;
            for x in 0..W {
                let k = r * W + x;
                let px = (x as f32 + 0.5) * INV_S;
                let (d, s) = seg(px, py, sx, sy, ex, ey);
                beam_d[k] = d;
                beam_s[k] = s * beam_len;
                let (di, si) = seg(px, py, ex, ey, xx, xy);
                let w_i = di / (1.0 + si * 0.8);
                inner[k] = (-w_i * w_i).exp();
                let (d1, _) = seg(px, py, ex, ey, bx, bby);
                let (d2, _) = seg(px, py, bx, bby, xx + 2.0, xy + 9.0);
                let w_g = d1.min(d2) / 0.8;
                ghost[k] = (-w_g * w_g).exp();

                let d_l = ((px - ax) * (by - ay) + (py - ay) * (ax - lx)) / l_norm;
                let d_r = ((rx - ax) * (py - ay) - (px - ax) * (by - ay)) / r_norm;
                let d_b = by - py;
                let edge = d_l.min(d_r).min(d_b);
                let up = smooth(by, ay + 10.0, py);
                let echo = (-((d_l - 6.0) / 0.8).powi(2)).exp() + 0.6 * (-((d_r - 6.0) / 0.8).powi(2)).exp();
                sheen[k] = (-edge / 1.4).exp() * 0.07
                    + echo * up * 0.16
                    + (-((d_b - 5.0) / 0.8).powi(2)).exp() * 0.06;

                let fx = px - xx;
                let fy = py - xy;
                if fx > -2.0 && py < base {
                    let a = fy.atan2(fx);
                    fan_u[k] = (a - RED) / (VIOLET - RED);
                    fan_r[k] = (fx * fx + fy * fy).sqrt();
                }
            }
        }

        let mut motes = Vec::with_capacity(DUST);
        for i in 0..DUST {
            let ii = i as i32;
            motes.push(Mote {
                mx: hash(ii, 1) * 200.0,
                my: hash(ii, 2) * base,
                vx: 0.6 + hash(ii, 3) * 2.4,
                vy: (hash(ii, 4) - 0.5) * 1.2,
                ph: hash(ii, 5) * 6.28,
                tw: 1.0 + hash(ii, 6) * 3.0,
            });
        }

        let lut = PaletteLut::new(&PALETTE);
        let mut blank_cells = vec![0u8; N * 4];
        for k in 0..N {
            blank_cells[k * 4] = 255;
        }

        let mut top_cells = Vec::new();
        for r in 0..floor_row {
            let yf = (r as f32 + 0.5) * INV_S;
            for x in 0..W {
                let k = r * W + x;
                let xf = (x as f32 + 0.5) * INV_S;
                let c = cov[k];
                let bd = beam_d[k];
                let bs = beam_s[k];
                let has_beam = bd < 30.0;
                let (beam_core, beam_halo) = if has_beam {
                    let s_w = smooth(0.0, 6.0, bs) * (1.0 - c * 0.9);
                    ((-(bd / 1.45).powi(2)).exp() * 1.3 * s_w, (-bd / 2.2).exp() * 0.3 * s_w)
                } else {
                    (0.0, 0.0)
                };

                let u = fan_u[k];
                let d = fan_r[k];
                let has_fan = u > -0.3 && u < 1.3 && c < 0.9;
                let (fan_w, fan_sr, fan_sg, fan_sb, fan_edge) = if has_fan {
                    let band = smooth(-0.05, 0.04, u) * smooth(1.05, 0.96, u);
                    let [sr, sg, sb] = spectrum(u);
                    let fw = if band > 0.0 {
                        band * (0.75 + 0.35 * (-d / 30.0).exp()) * smooth(0.0, 4.0, d) * (1.0 - c)
                    } else {
                        0.0
                    };
                    let fe = (-0.0f32.max(-u).max(u - 1.0) * 12.0).exp() * (1.0 - band) * 0.12 * smooth(0.0, 10.0, d) * (1.0 - c);
                    (fw, sr, sg, sb, fe)
                } else {
                    (0.0, 0.0, 0.0, 0.0, 0.0)
                };

                let de = ((xf - ex).powi(2) + (yf - ey).powi(2)).sqrt();
                let dx = ((xf - xx).powi(2) + (yf - xy).powi(2)).sqrt();
                let spot_base = (-de / 2.2).exp() * 1.1 + (-de / 7.0).exp() * 0.08;
                let exit_base = (-dx / 2.0).exp() * 0.7 + (-dx / 7.0).exp() * 0.08;
                let rim_e = rim[k];

                if !has_beam && !has_fan && c <= 0.01 && rim_e <= 0.02 && spot_base + exit_base < 1e-4 {
                    continue;
                }

                let (rim_near, rim_top) = if rim_e > 0.02 {
                    let near = (-de / 16.0).exp() * 0.5 + (-dx / 16.0).exp() * 0.35;
                    let da = ((xf - ax).powi(2) + (yf - ay).powi(2)).sqrt();
                    let top = (-da / 10.0).exp() * 0.25;
                    (near, top)
                } else {
                    (0.0, 0.0)
                };

                let py = (yf - ay) / (by - ay);
                let tint = smooth(0.4, 1.0, (xf - ex) / (xx - ex)) * inner[k] * 0.25;

                top_cells.push(TopCell {
                    k,
                    r,
                    x,
                    xf,
                    yf,
                    has_beam,
                    beam_core,
                    beam_halo,
                    beam_s: bs,
                    has_fan,
                    fan_u: u,
                    fan_r: d,
                    fan_w,
                    fan_sr,
                    fan_sg,
                    fan_sb,
                    fan_edge,
                    spot_base,
                    exit_base,
                    c,
                    py,
                    sheen: sheen[k],
                    inner: inner[k],
                    ghost: ghost[k],
                    tint,
                    rim_e,
                    rim_near,
                    rim_top,
                });
            }
        }

        let mut floor_cells = Vec::with_capacity((H - floor_row) * W);
        for r in floor_row..H {
            let below_r = r - floor_row;
            let below = below_r as f32 * INV_S;
            let row_m = (floor_row - 1 - below_r) * W;
            let fall = 0.6 * (-below / 10.0).exp();
            let e_below = (-below / 4.0).exp();
            for x in 0..W {
                let k = r * W + x;
                let xf = (x as f32 + 0.5) * INV_S;
                let h0 = if below_r == 0 {
                    let q = (xf - ax) / 60.0;
                    0.1 + 0.25 * (-q * q).exp()
                } else {
                    0.0
                };
                let (spill_r, spill_g, spill_b) = if xf > xx {
                    let u = clamp01((xf - xx) / (200.0 - xx));
                    let [sr, sg, sb] = spectrum(0.55 + 0.45 * u);
                    let spill = 0.13 * smooth(0.0, 0.25, u) * e_below;
                    (sr * spill, sg * spill, sb * spill)
                } else {
                    (0.0, 0.0, 0.0)
                };
                floor_cells.push(FloorCell {
                    k,
                    r,
                    x,
                    row_m,
                    fall,
                    h0,
                    spill_r,
                    spill_g,
                    spill_b,
                });
            }
        }

        Self {
            lut,
            floor_row,
            by,
            motes,
            spark: vec![0.0; N],
            spark_dirty: Vec::with_capacity(DUST),
            r_buf: vec![0.0; N],
            g_buf: vec![0.0; N],
            b_buf: vec![0.0; N],
            blank_cells,
            top_cells,
            floor_cells,
            floor_wob: vec![0; H - floor_row],
        }
    }

    pub fn render(&mut self, t: f32, cells: &mut [u8]) {
        cells.copy_from_slice(&self.blank_cells);

        for &idx in &self.spark_dirty {
            unsafe {
                *self.spark.get_unchecked_mut(idx) = 0.0;
            }
        }
        self.spark_dirty.clear();

        let pulse = 0.84 + 0.16 * fast_sin(t * 1.6);
        let wf = 200.0f32;
        let ff = self.by;
        for m in &self.motes {
            let x = (m.mx + m.vx * t + 2.0 * fast_sin(t * 0.4 + m.ph)).rem_euclid(wf);
            let y = (m.my + m.vy * t + 1.5 * fast_sin(t * 0.3 + m.ph * 2.0)).rem_euclid(ff);
            let rx = (x * RES_SCALE).floor() as usize;
            let ry = (y * RES_SCALE).floor() as usize;
            if rx < W && ry < H {
                let k = ry * W + rx;
                let a = 0.5 + 0.5 * fast_sin(t * m.tw + m.ph);
                let s = a * a * a;
                unsafe {
                    let sp = self.spark.get_unchecked_mut(k);
                    if *sp == 0.0 {
                        self.spark_dirty.push(k);
                    }
                    if s > *sp {
                        *sp = s;
                    }
                }
            }
        }

        let t70 = t * 7.0;
        let t05 = t * 0.5;
        let t09 = t * 0.9;
        let t50 = t * 5.0;

        for tc in &self.top_cells {
            let k = tc.k;
            let mut lr = 0.0f32;
            let mut lg = 0.0f32;
            let mut lb = 0.0f32;

            if tc.has_beam {
                let wave = 0.85 + 0.15 * fast_sin(tc.beam_s * 0.16 - t70);
                let v = (tc.beam_core * wave + tc.beam_halo) * pulse;
                lr += v;
                lg += v;
                lb += v * 1.02;
            }

            if tc.has_fan {
                if tc.fan_w > 0.0 {
                    let shimmer = 0.82
                        + 0.18 * noise2(tc.fan_u * 16.0 + t05, tc.fan_r * 0.05 - t09)
                        + 0.08 * fast_sin(tc.fan_r * 0.32 - t50 + tc.fan_u * 4.0);
                    let v = tc.fan_w * shimmer * pulse;
                    lr += tc.fan_sr * v;
                    lg += tc.fan_sg * v;
                    lb += tc.fan_sb * v;
                }
                if tc.fan_edge > 0.0 {
                    lr += tc.fan_sr * tc.fan_edge;
                    lg += tc.fan_sg * tc.fan_edge;
                    lb += tc.fan_sb * tc.fan_edge;
                }
            }

            let spot = tc.spot_base * pulse;
            let exit = tc.exit_base * pulse;
            lr += spot + exit;
            lg += spot + exit * 0.97;
            lb += spot + exit * 0.95;

            let mut cr = lr;
            let mut cg = lg;
            let mut cbl = lb;

            let sp = unsafe { *self.spark.get_unchecked(k) };
            if sp > 0.0 {
                let lp = lr.max(lg).max(lb);
                if lp > 0.02 {
                    let s = sp * (lp * 4.0).min(1.0) * 1.4;
                    let n = 1.0 / lp.max(1e-3);
                    cr += s * (0.5 + 0.5 * lr * n);
                    cg += s * (0.5 + 0.5 * lg * n);
                    cbl += s * (0.5 + 0.5 * lb * n);
                }
            }

            if tc.c > 0.01 {
                let drift = 0.5 + 0.5 * fast_sin(t05 + (tc.xf - tc.yf) * 0.04);
                let g = 0.012 * tc.py
                    + tc.sheen * (0.5 + 0.5 * drift)
                    + tc.inner * 0.55 * pulse
                    + tc.ghost * 0.08;
                cr += tc.c * (g + tc.tint * 0.3);
                cg += tc.c * (g + tc.tint * 0.15);
                cbl += tc.c * (g + tc.tint * 0.45);
            }

            if tc.rim_e > 0.02 {
                let v = tc.rim_e * (0.62 + tc.rim_near * pulse + tc.rim_top);
                cr += v;
                cg += v;
                cbl += v;
            }

            unsafe {
                *self.r_buf.get_unchecked_mut(k) = cr;
                *self.g_buf.get_unchecked_mut(k) = cg;
                *self.b_buf.get_unchecked_mut(k) = cbl;
            }

            let peak = cr.max(cg).max(cbl).max(1e-4);
            let level = clamp01(fast_pow085(peak) * 0.95);
            self.lut.write_halftone(cells, k, tc.r, tc.x, cr, cg, cbl, level, peak);
        }

        let t20 = t * 2.0;
        for r in self.floor_row..H {
            let yf = (r as f32 + 0.5) * INV_S;
            self.floor_wob[r - self.floor_row] = (0.7 * RES_SCALE * fast_sin(yf * 1.7 + t20)).round() as isize;
        }

        for fc in &self.floor_cells {
            let wob = unsafe { *self.floor_wob.get_unchecked(fc.r - self.floor_row) };
            let xi = fc.x as isize;
            let x0 = (xi - 1 + wob).clamp(0, (W - 1) as isize) as usize;
            let x1 = (xi + 1 + wob).clamp(0, (W - 1) as isize) as usize;
            let xc = (xi + wob).clamp(0, (W - 1) as isize) as usize;
            let m = fc.row_m;
            let f4 = fc.fall * 0.25;
            unsafe {
                let mut cr = (*self.r_buf.get_unchecked(m + x0)
                    + 2.0 * *self.r_buf.get_unchecked(m + xc)
                    + *self.r_buf.get_unchecked(m + x1))
                    * f4
                    + fc.h0
                    + fc.spill_r * pulse;
                let mut cg = (*self.g_buf.get_unchecked(m + x0)
                    + 2.0 * *self.g_buf.get_unchecked(m + xc)
                    + *self.g_buf.get_unchecked(m + x1))
                    * f4
                    + fc.h0
                    + fc.spill_g * pulse;
                let mut cbl = (*self.b_buf.get_unchecked(m + x0)
                    + 2.0 * *self.b_buf.get_unchecked(m + xc)
                    + *self.b_buf.get_unchecked(m + x1))
                    * f4
                    + fc.h0
                    + fc.spill_b * pulse;
                let peak = cr.max(cg).max(cbl).max(1e-4);
                let level = clamp01(fast_pow085(peak) * 0.95);
                if level > 0.01 {
                    self.lut.write_halftone(cells, fc.k, fc.r, fc.x, cr, cg, cbl, level, peak);
                }
            }
        }
    }
}
