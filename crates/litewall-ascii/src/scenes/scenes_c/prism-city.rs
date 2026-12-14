use super::common::{
    clamp01, fast_exp, fast_sin, fbm, hash, mix, smooth, write_halftone_fast, PaletteLut, PowLut,
    H, INV_S, N, SCALE, TAU, W,
};

const LOG_W: i32 = 200;
const LOG_H: f32 = 100.0;
const LOOP: f32 = 12.0;
const BANK: usize = 96;
const BANK_F: f32 = 64.0;
const WL: usize = 105;
const WL_F: f32 = 70.0;
const TX: f32 = 100.5;
const SHAFT_HALF: f32 = 7.0;
const HALF: f32 = 10.0;
const SHOULDER: f32 = 37.0;
const APEX: f32 = SHOULDER - HALF * 1.7320508;
const CLOUD_BASE: f32 = 42.0;

const SKY: u8 = 0;
const CLOUD: u8 = 1;
const BACK: u8 = 2;
const FRONT: u8 = 3;
const TOWER: u8 = 4;
const SPIRE: u8 = 5;
const DECK: u8 = 6;
const ARCH: u8 = 7;
const WATER: u8 = 8;

const PALETTE: [u32; 31] = [
    0x111a33, 0x16213f, 0x1c2a50, 0x233463, 0x2b4077, 0x364e8b, 0x445f9f, 0x5874b2, 0x7089c0, 0x8a9cc4,
    0xa3b1cf, 0xc8d2e4, 0xeef1f6, 0xffffff,
    0xffe9ae, 0xffd27c,
    0x4a2a2a, 0x6e3a24, 0x9a4a1c, 0xc85f17, 0xf38020, 0xf8a040, 0xfbc06e, 0xffdca6,
    0x3a3352, 0x544766,
    0x0e1220, 0x1a2030, 0x283044,
    0x9c2a26, 0xff4b3e,
];

#[inline(always)]
fn cloud_dist(x: f32, y: f32) -> f32 {
    let circ = |cx: f32, cy: f32, r: f32| (x - cx).hypot(y - cy) - r;
    let bx = (62.0 - x).max(x - 128.0).max(0.0);
    let by = (32.0 - y).max(0.0);
    let d0 = circ(84.0, 25.0, 17.0)
        .min(circ(114.0, 30.0, 11.0))
        .min(circ(64.0, 35.0, 7.0))
        .min(circ(126.0, 36.0, 6.0))
        .min(bx.hypot(by) - 0.01);
    let d = d0 + (fbm(x * 0.13, y * 0.13, 3) - 0.5) * 3.2 * smooth(CLOUD_BASE, CLOUD_BASE - 6.0, y);
    d.max(y - CLOUD_BASE)
}

struct Block {
    x0: i32,
    x1: i32,
    top: i32,
    kind: i32,
}

pub struct PrismCity {
    lut: PaletteLut,
    pow_lut: PowLut,
    mat: Vec<u8>,
    sr: Vec<f32>,
    sg: Vec<f32>,
    sb: Vec<f32>,
    flo: Vec<f32>,
    flicker_win: Vec<(usize, f32, f32, f32, f32, u8)>,
    edge_cells: Vec<(usize, f32)>,
    stars: Vec<(usize, f32, f32)>,
    reds: Vec<(usize, usize, f32)>,
    ph1: Vec<f32>,
    ph2: Vec<f32>,
    px_sin05: Vec<f32>,
    fr: Vec<f32>,
    fg: Vec<f32>,
    fb: Vec<f32>,
    ff: Vec<f32>,
    lc: Vec<u8>,
    l_row: Vec<f32>,
    l_a: Vec<f32>,
    l_r: Vec<f32>,
    l_g: Vec<f32>,
    l_b: Vec<f32>,
    static_cells: Vec<u8>,
    dirty: Vec<u8>,
    dirty_ks: Vec<usize>,
}

impl PrismCity {
    pub fn new() -> Self {
        let mut back = Vec::new();
        let mut x = -2i32;
        let mut i = 0i32;
        while x < LOG_W {
            let w = 5 + (hash(i, 1) * 7.0).floor() as i32;
            let dx = (x as f32 - 100.0) / 45.0;
            let top = 55 + (hash(i, 2) * 6.0).floor() as i32 - (7.0 * (-dx * dx).exp()).round() as i32;
            back.push(Block {
                x0: x,
                x1: x + w,
                top,
                kind: if hash(i, 3) < 0.5 { 2 } else { 0 },
            });
            x += w;
            i += 1;
        }
        let mut front = vec![
            Block { x0: 28, x1: 37, top: 41, kind: 0 },
            Block { x0: 59, x1: 67, top: 46, kind: 1 },
            Block { x0: 141, x1: 150, top: 44, kind: 0 },
            Block { x0: 166, x1: 173, top: 39, kind: 1 },
        ];
        x = -3;
        i = 0;
        while x < LOG_W {
            let w = 6 + (hash(i, 11) * 9.0).floor() as i32;
            let mut top = 52 + (hash(i, 12) * 10.0).floor() as i32;
            if x + w > 86 && x < 115 {
                top = top.max(58);
            }
            front.push(Block {
                x0: x,
                x1: x + w,
                top,
                kind: (hash(i, 13) * 3.0).floor() as i32,
            });
            x += w + (hash(i, 14) * 2.0).floor() as i32;
            i += 1;
        }

        let mut mat = vec![0u8; N];
        let mut sr = vec![0.0f32; N];
        let mut sg = vec![0.0f32; N];
        let mut sb = vec![0.0f32; N];
        let mut flo = vec![0.0f32; N];
        let mut win = vec![0.0f32; N];
        let mut edge = vec![-1.0f32; N];
        let mut stars = Vec::new();
        let mut reds = Vec::new();

        let shaft = BANK_F - SHOULDER;
        let side = 2.0 * HALF;
        let path = shaft + side;

        for (bi, b) in front.iter().enumerate() {
            if b.top < 50 && b.top > 0 {
                let bw = b.x1 - b.x0;
                let rx = (((b.x0 + bw / 2) as f32 + 0.5) * SCALE).floor() as i32;
                let rr = ((b.top - 1) as f32 * SCALE + 0.5).floor() as i32;
                if rx >= 0 && rx < W as i32 && rr >= 0 && rr < WL as i32 {
                    reds.push((rx as usize, rr as usize, hash(bi as i32, 12) * 2.0));
                }
            }
        }

        for r in 0..WL {
            let y = (r as f32 + 0.5) * INV_S;
            let v = y / BANK_F;
            for x in 0..W {
                let k = r * W + x;
                let xc = (x as f32 + 0.5) * INV_S;
                let veil = 0.9 + 0.2 * fbm(xc * 0.04, y * 0.07, 3);
                let low = (-(BANK_F - y) / 7.0).exp() * 0.2;
                let mut cr = (0.025 + 0.2 * v * v) * veil + low * 0.75;
                let mut cg = (0.045 + 0.29 * v * v) * veil + low * 0.55;
                let mut cb = (0.12 + 0.48 * v.powf(1.5)) * veil + low * 0.5;
                let mut m = SKY;
                let mut fl = 0.15f32;

                let d = cloud_dist(xc, y);
                if d < 1.2 {
                    let c = smooth(1.2, -1.2, d);
                    let lb = smooth(6.0, CLOUD_BASE, y).powf(1.6);
                    let hx = (xc - 98.0) / 40.0;
                    let hb = (-hx * hx).exp();
                    let puff = fbm(xc * 0.09, y * 0.12, 4) - fbm(xc * 0.09, (y + 2.5) * 0.12, 4);
                    let belly = smooth(CLOUD_BASE - 7.0, CLOUD_BASE - 1.0, y) * 0.25;
                    let b = clamp01(0.1 + 0.8 * lb * (0.55 + 0.45 * hb) + puff + belly);
                    let (kr, kg, kb) = if b < 0.35 {
                        let t = b / 0.35;
                        (mix(0.28, 0.6, t), mix(0.14, 0.27, t), mix(0.16, 0.12, t))
                    } else if b < 0.72 {
                        let t = (b - 0.35) / 0.37;
                        (mix(0.6, 0.95, t), mix(0.27, 0.5, t), 0.12)
                    } else {
                        let t = (b - 0.72) / 0.28;
                        (mix(0.95, 1.0, t), mix(0.5, 0.85, t), mix(0.12, 0.6, t))
                    };
                    let s = 0.35 + 0.65 * b;
                    cr = mix(cr, kr * s, c);
                    cg = mix(cg, kg * s, c);
                    cb = mix(cb, kb * s, c);
                    if c > 0.5 {
                        m = CLOUD;
                    }
                }
                if m == SKY {
                    let hx = (xc - 96.0) / 50.0;
                    let halo = (-d.max(0.0) / 4.5).exp()
                        * (0.08 + 0.22 * smooth(20.0, CLOUD_BASE + 4.0, y))
                        * (-hx * hx).exp();
                    cr += halo;
                    cg += halo * 0.45;
                    cb += halo * 0.12;
                    if y < 26.0 && d > 3.0 && hash(x as i32, r as i32 * 3 + 11) > 0.99 {
                        stars.push((
                            k,
                            1.0 + (hash(x as i32, r as i32) * 3.0).floor(),
                            hash(r as i32, x as i32) * TAU,
                        ));
                    }
                }

                for b in &back {
                    if xc < b.x0 as f32 || xc >= b.x1 as f32 || y < b.top as f32 || y >= BANK_F {
                        continue;
                    }
                    m = BACK;
                    let lx = (xc - b.x0 as f32).floor() as i32;
                    let ry = (y - b.top as f32).floor() as i32;
                    let lk = (b.top + ry) * LOG_W + (b.x0 + lx);
                    cr = 0.06;
                    cg = 0.085;
                    cb = 0.16;
                    if ry == 0 {
                        cr += 0.04;
                        cg += 0.05;
                        cb += 0.08;
                    }
                    if lx == 0 {
                        cr -= 0.02;
                        cg -= 0.025;
                        cb -= 0.04;
                    }
                    let hz = smooth(BANK_F - 14.0, BANK_F, y) * 0.04;
                    cr += hz;
                    cg += hz * 1.1;
                    cb += hz * 1.4;
                    fl = 0.05;
                    if ry >= 2 && ry % 2 == 0 && lx % 2 == 1 && xc < (b.x1 - 1) as f32 {
                        let p = if b.kind == 2 { 0.18 } else { 0.3 };
                        if hash(lk, 4) < p {
                            let sgn = if hash(lk, 5) < 0.3 { -1.0 } else { 1.0 };
                            win[k] = sgn * (0.35 + 0.2 * hash(lk, 6));
                        }
                    }
                }

                for (bi, b) in front.iter().enumerate() {
                    if xc < b.x0 as f32 || xc >= b.x1 as f32 || y < b.top as f32 || y >= BANK_F {
                        continue;
                    }
                    m = FRONT;
                    let lx = (xc - b.x0 as f32).floor() as i32;
                    let ry = (y - b.top as f32).floor() as i32;
                    let lk = (b.top + ry) * LOG_W + (b.x0 + lx);
                    let bw = b.x1 - b.x0;
                    let tone = 0.85 + 0.3 * hash(bi as i32, 31);
                    cr = 0.025 * tone;
                    cg = 0.033 * tone;
                    cb = 0.065 * tone;
                    if ry == 0 {
                        cr += 0.07;
                        cg += 0.09;
                        cb += 0.14;
                    }
                    if lx == bw - 1 {
                        cr += 0.03;
                        cg += 0.04;
                        cb += 0.07;
                    }
                    fl = 0.02;
                    win[k] = 0.0;
                    if ry >= 2 && lx >= 1 && lx < bw - 1 {
                        let lit = if b.kind == 0 {
                            ry % 2 == 0 && lx % 2 == 1 && hash(lk, 7) < 0.4
                        } else if b.kind == 1 {
                            ry % 3 == 0 && hash(bi as i32 * 64 + ry, 8) < 0.4 && hash(lk, 8) < 0.75
                        } else {
                            ry % 2 == 0 && lx % 3 == 1 && hash(lk, 9) < 0.3
                        };
                        if lit {
                            let sgn = if hash(bi as i32, 10) < 0.35 { -1.0 } else { 1.0 };
                            win[k] = sgn * (0.6 + 0.35 * hash(lk, 11));
                        }
                    }
                }

                let dx = (xc - TX).abs();
                if y >= SHOULDER && y < BANK_F && dx <= SHAFT_HALF {
                    m = TOWER;
                    win[k] = 0.0;
                    cr = 0.01;
                    cg = 0.012;
                    cb = 0.022;
                    if xc - TX > SHAFT_HALF - 1.0 {
                        cr += 0.05;
                        cg += 0.07;
                        cb += 0.11;
                    }
                    if (y.floor() as i32) % 4 == 0 {
                        cr += 0.008;
                        cg += 0.01;
                        cb += 0.016;
                    }
                    fl = 0.0;
                    if dx > SHAFT_HALF - 1.0 {
                        edge[k] = (BANK_F - y) / path;
                    }
                }
                if y >= APEX && y < SHOULDER {
                    let hw = ((y - APEX) / (SHOULDER - APEX)) * HALF;
                    if dx <= hw + 0.25 {
                        m = SPIRE;
                        win[k] = 0.0;
                        cr = 0.012;
                        cg = 0.012;
                        cb = 0.02;
                        fl = 0.0;
                        if dx > hw - 1.0 {
                            edge[k] = (shaft + ((SHOULDER - y) / (SHOULDER - APEX)) * side) / path;
                            cr += 0.05;
                            cg += 0.05;
                            cb += 0.065;
                        }
                    }
                }

                if y >= BANK_F {
                    let ax = (xc.floor() as i32).rem_euclid(16);
                    let t = (ax as f32 - 8.5) / 6.5;
                    let crown = BANK_F + 2.2 + 2.6 * t * t;
                    if y < BANK_F + 2.0 || ax < 2 || y < crown {
                        m = DECK;
                        let s = if y < BANK_F + 1.0 {
                            0.1
                        } else {
                            0.03 + 0.015 * fbm(xc * 0.4, y * 0.4, 2)
                        };
                        cr = s * 0.9;
                        cg = s;
                        cb = s * 1.5;
                        fl = 0.02;
                        if ax == 0 && y >= BANK_F + 2.0 && y < BANK_F + 3.0 {
                            cr = 0.95;
                            cg = 0.72;
                            cb = 0.4;
                            fl = 0.3;
                        }
                    } else {
                        m = ARCH;
                        cr = 0.012;
                        cg = 0.016;
                        cb = 0.03;
                        fl = 0.02;
                    }
                }
                mat[k] = m;
                sr[k] = cr;
                sg[k] = cg;
                sb[k] = cb;
                flo[k] = fl;
            }
        }

        let mut ph1 = vec![0.0f32; N];
        let mut ph2 = vec![0.0f32; N];
        for r in WL..H {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..W {
                let px = (x as f32 + 0.5) * INV_S;
                let k = r * W + x;
                mat[k] = WATER;
                ph1[k] = fbm(px * 0.05, y * 0.4, 3) * 9.0;
                ph2[k] = fbm(px * 0.03 + 40.0, y * 0.25, 3) * 7.0;
            }
        }

        let mut flicker_win = Vec::new();
        let mut edge_cells = Vec::new();
        for k in 0..(WL * W) {
            let wv = win[k];
            if wv != 0.0 {
                let s = wv.abs();
                let (wr, wg, wb) = if wv > 0.0 {
                    (s, s * 0.78, s * 0.42)
                } else {
                    (s * 0.82, s * 0.88, s)
                };
                if hash(k as i32, 22) < 0.7 {
                    sr[k] += wr;
                    sg[k] += wg;
                    sb[k] += wb;
                } else {
                    let ph = hash(k as i32, 21) * LOOP;
                    let mut mask = 0u8;
                    for step in 0..4 {
                        if hash(k as i32, 23 + step) < 0.55 {
                            mask |= 1 << step;
                        }
                    }
                    flicker_win.push((k, ph, wr, wg, wb, mask));
                }
            }
            if edge[k] >= 0.0 {
                edge_cells.push((k, edge[k]));
            }
        }
        let mut px_sin05 = vec![0.0f32; W];
        for x in 0..W {
            let px = (x as f32 + 0.5) * INV_S;
            px_sin05[x] = 1.7 * (px * 0.05).sin();
        }

        let lut = PaletteLut::new(&PALETTE);
        let pow_lut = PowLut::new(0.85, 0.95);
        let mut static_cells = vec![0u8; WL * W * 4];
        for r in 0..WL {
            for x in 0..W {
                let k = r * W + x;
                write_halftone_fast(&mut static_cells, &lut, &pow_lut, k, r, x, sr[k], sg[k], sb[k], flo[k], 1.0, false);
            }
        }

        Self {
            lut,
            pow_lut,
            mat,
            sr,
            sg,
            sb,
            flo,
            flicker_win,
            edge_cells,
            stars,
            reds,
            ph1,
            ph2,
            px_sin05,
            fr: vec![0.0f32; N],
            fg: vec![0.0f32; N],
            fb: vec![0.0f32; N],
            ff: vec![0.0f32; N],
            lc: vec![0u8; W],
            l_row: vec![0.0f32; W * 8],
            l_a: vec![0.0f32; W * 8],
            l_r: vec![0.0f32; W * 8],
            l_g: vec![0.0f32; W * 8],
            l_b: vec![0.0f32; W * 8],
            static_cells,
            dirty: vec![0u8; WL * W],
            dirty_ks: Vec::with_capacity(4096),
        }
    }

    #[inline(always)]
    fn glow(&mut self, lx: f32, ly: f32, rad: f32, a: f32, gr: f32, gg: f32, gb: f32, skip_tower: bool) {
        let n = (rad * 3.0).ceil();
        let r0 = ((ly - n) * SCALE).floor().max(0.0) as usize;
        let r1 = (((ly + n) * SCALE).ceil() as usize).min(WL);
        let x0 = ((lx - n) * SCALE).floor().max(0.0) as usize;
        let x1 = (((lx + n) * SCALE).ceil() as usize).min(W);
        let inv_rad = 1.0 / rad;
        for r in r0..r1 {
            let py = (r as f32 + 0.5) * INV_S;
            for x in x0..x1 {
                let k = r * W + x;
                if skip_tower && (self.mat[k] == TOWER || self.mat[k] == SPIRE) {
                    continue;
                }
                let dd = ((x as f32 + 0.5) * INV_S - lx).hypot(py - ly);
                let g = a * fast_exp(-dd * inv_rad);
                self.fr[k] += g * gr;
                self.fg[k] += g * gg;
                self.fb[k] += g * gb;
                if self.dirty[k] == 0 {
                    self.dirty[k] = 1;
                    self.dirty_ks.push(k);
                }
            }
        }
    }

    pub fn render(&mut self, t: f32, cells: &mut [u8]) {
        let tl = t.rem_euclid(LOOP);
        let run = (tl % 4.0) / 1.6;
        let ft = ((tl % 4.0) - 1.75) / 0.35;
        let flare = fast_exp(-ft * ft);
        let blink: f32 = if tl % 1.5 < 0.3 { 1.0 } else { 0.15 };
        let head = ((tl / LOOP) * 300.0 + 130.0) % 300.0 - 10.0;
        let train = 4 * 13 - 1;
        let w1 = (TAU * 3.0) / LOOP;
        let w2 = (TAU * 2.0) / LOOP;

        let wl_n = WL * W;
        self.ff.copy_from_slice(&self.flo);
        self.fr[..wl_n].copy_from_slice(&self.sr[..wl_n]);
        self.fg[..wl_n].copy_from_slice(&self.sg[..wl_n]);
        self.fb[..wl_n].copy_from_slice(&self.sb[..wl_n]);

        self.dirty_ks.clear();
        for &(k, ph, wr, wg, wb, mask) in &self.flicker_win {
            let step = (((tl + ph) * (1.0 / 3.0)).floor() as i32 & 3) as u8;
            if (mask >> step) & 1 != 0 {
                self.fr[k] += wr;
                self.fg[k] += wg;
                self.fb[k] += wb;
                if self.dirty[k] == 0 {
                    self.dirty[k] = 1;
                    self.dirty_ks.push(k);
                }
            }
        }
        if run < 1.5 {
            let hold = if run <= 1.0 { 1.0 } else { smooth(1.5, 1.0, run) };
            for &(k, e) in &self.edge_cells {
                let g = if e <= run {
                    0.3 + 0.7 * fast_exp(-(run - e) * 10.0)
                } else {
                    let et = (e - run) * 40.0;
                    fast_exp(-et * et)
                } * hold;
                self.fr[k] += g;
                self.fg[k] += g;
                self.fb[k] += g;
                if self.dirty[k] == 0 {
                    self.dirty[k] = 1;
                    self.dirty_ks.push(k);
                }
            }
        }

        for &(k, rate, ph) in &self.stars {
            let s = 0.35 + 0.3 * fast_sin((TAU * rate * tl) / LOOP * 3.0 + ph);
            self.fr[k] = self.fr[k].max(s * 0.9);
            self.fg[k] = self.fg[k].max(s * 0.93);
            self.fb[k] = self.fb[k].max(s);
            if self.dirty[k] == 0 {
                self.dirty[k] = 1;
                self.dirty_ks.push(k);
            }
        }

        let n_reds = self.reds.len();
        for idx in 0..n_reds {
            let (x, r, ph) = self.reds[idx];
            if (tl + ph) % 2.0 < 0.45 {
                let k = r * W + x;
                self.fr[k] = 1.0;
                self.fg[k] = 0.3;
                self.fb[k] = 0.25;
                if self.dirty[k] == 0 {
                    self.dirty[k] = 1;
                    self.dirty_ks.push(k);
                }
                self.glow((x as f32 + 0.5) * INV_S, (r as f32 + 0.5) * INV_S, 1.2, 0.35, 1.0, 0.25, 0.2, false);
            }
        }

        let x_start = ((head - train as f32) * SCALE).floor().max(0.0) as usize;
        let x_end = (((head + 1.0) * SCALE).ceil() as usize).min(W);
        for x in x_start..x_end {
            let px = (x as f32 + 0.5) * INV_S;
            let u = (head - px).floor() as i32;
            if u < 0 || u >= train || u % 13 == 12 {
                continue;
            }
            let c = u % 13;
            for r in (BANK - 6)..BANK {
                let k = r * W + x;
                let y = (r as f32 + 0.5) * INV_S;
                let row = ((y - (BANK_F - 4.0)).floor() as i32).clamp(0, 3);
                let (mut cr, mut cg, mut cb) = if row == 0 {
                    (0.2, 0.23, 0.3)
                } else if row == 3 {
                    (0.04, 0.05, 0.08)
                } else if c > 0 && c < 11 && c % 3 != 0 {
                    (0.8, 0.68, 0.45)
                } else {
                    (0.12, 0.14, 0.2)
                };
                if u == 0 && row == 2 {
                    cr = 1.0;
                    cg = 1.0;
                    cb = 1.0;
                }
                self.fr[k] = cr;
                self.fg[k] = cg;
                self.fb[k] = cb;
                self.ff[k] = 0.1;
                if self.dirty[k] == 0 {
                    self.dirty[k] = 1;
                    self.dirty_ks.push(k);
                }
            }
        }
        if head >= 0.0 && head < LOG_W as f32 + 6.0 {
            self.glow(head + 1.0, BANK_F - 1.5, 2.2, 0.45, 1.0, 0.95, 0.85, false);
        }

        let bk = ((APEX - 1.0) * SCALE).floor() as usize * W + (TX * SCALE).floor() as usize;
        let bv = blink.max(flare);
        self.fr[bk] += bv;
        self.fg[bk] += bv;
        self.fb[bk] += bv;
        if self.dirty[bk] == 0 {
            self.dirty[bk] = 1;
            self.dirty_ks.push(bk);
        }
        self.glow(TX, APEX - 0.5, 1.4 + 2.2 * flare, 0.3 * blink + 0.75 * flare, 1.0, 0.98, 0.95, true);

        self.lc.fill(0);
        let cloud_base_r = (CLOUD_BASE * SCALE) as usize;
        for x in 0..W {
            let px = (x as f32 + 0.5) * INV_S;
            let mut r = WL - 1;
            while r > cloud_base_r && self.lc[x] < 8 {
                let k = r * W + x;
                let train_here = r >= BANK - 6 && head - px >= 0.0 && head - px < train as f32;
                if (self.mat[k] != SKY && self.mat[k] != CLOUD) || train_here {
                    let pk = self.fr[k].max(self.fg[k]).max(self.fb[k]);
                    if pk >= 0.45 {
                        let i = x * 8 + self.lc[x] as usize;
                        self.lc[x] += 1;
                        self.l_row[i] = (r as f32 + 0.5) * INV_S;
                        self.l_a[i] = (0.55 * (pk - 0.3).min(0.8)) / pk;
                        self.l_r[i] = self.fr[k];
                        self.l_g[i] = self.fg[k];
                        self.l_b[i] = self.fb[k];
                    }
                }
                r -= 1;
            }
        }
        {
            let x = (TX * SCALE).floor() as usize;
            let idx = (self.lc[x] as usize).min(7);
            let i = x * 8 + idx;
            self.lc[x] = (self.lc[x] + 1).min(8);
            self.l_row[i] = APEX - 1.0;
            self.l_a[i] = 0.5 * bv + 0.2;
            self.l_r[i] = 1.0;
            self.l_g[i] = 1.0;
            self.l_b[i] = 1.0;
        }

        for r in WL..H {
            let y = (r as f32 + 0.5) * INV_S;
            let d = y - WL_F;
            let src = WL_F - 0.5 - d * 2.1 - d * d * 0.015;
            let near = d / (LOG_H - WL_F);
            let sy0 = ((src * SCALE).round() as i32).clamp(0, WL as i32 - 1) as usize * W;
            let sy1 = (((src - 1.2) * SCALE).round() as i32).clamp(0, WL as i32 - 1) as usize * W;
            let sy2 = (((src - 2.4) * SCALE).round() as i32).clamp(0, WL as i32 - 1) as usize * W;
            let haze = fast_exp(-d / 2.2) * 0.06;
            let cr_base = 0.045 - 0.015 * near;
            let cg_base = 0.085 - 0.025 * near;
            let cb_base = 0.2 - 0.06 * near;
            let wob_amp = 0.6 + 2.6 * near;
            let l_near = 0.85 - 0.3 * near;
            let y13 = y * 1.3 - w1 * tl;
            let y07 = -y * 0.7 + w2 * tl;
            let y08 = y * 0.8 - w1 * 2.0 * tl;
            let y037 = y * 0.37 + w2 * tl;
            let y11 = y * 1.1 - w1 * 2.0 * tl;

            for x in 0..W {
                let px = (x as f32 + 0.5) * INV_S;
                let k = r * W + x;
                let w = 0.55 * fast_sin(px * 0.09 + y13 + self.ph1[k])
                    + 0.45 * fast_sin(px * 0.04 + y07 + self.ph2[k]);
                let swell = 0.5 + 0.45 * w;
                let mut cr = cr_base * swell;
                let mut cg = cg_base * swell;
                let mut cb = cb_base * swell;
                let wob = (0.55 * fast_sin(y08 + self.px_sin05[x])
                    + 0.45 * fast_sin(y037 + px * 0.03))
                    * wob_amp;
                let sx = (((px + wob) * SCALE).round() as i32).clamp(0, W as i32 - 1) as usize;
                let mut rr = self.fr[sy0 + sx] + self.fr[sy1 + sx] + self.fr[sy2 + sx];
                let mut gg = self.fg[sy0 + sx] + self.fg[sy1 + sx] + self.fg[sy2 + sx];
                let mut bb = self.fb[sy0 + sx] + self.fb[sy1 + sx] + self.fb[sy2 + sx];
                let dash = 0.3 + 0.9 * smooth(-0.2, 0.6, fast_sin(y11 + self.ph2[k]));
                let ma = 0.16 * (0.5 + 0.5 * swell + 0.3 * dash);
                rr *= ma;
                gg *= ma;
                bb *= ma;
                let start = sx * 8;
                let end = start + self.lc[sx] as usize;
                for i in start..end {
                    let dm = (WL_F - self.l_row[i]) * (1.0 / 2.1);
                    let g = self.l_a[i]
                        * dash
                        * smooth(-1.5, dm * 0.4 + 0.5, d)
                        * fast_exp(-(d - dm).max(0.0) * (1.0 / 9.0))
                        * l_near;
                    rr += self.l_r[i] * g;
                    gg += self.l_g[i] * g;
                    bb += self.l_b[i] * g;
                }
                let kill = 1.0 - 0.85 * clamp01((rr - bb) * 3.0);
                cr = cr * kill + rr + haze * 0.7;
                cg = cg * kill + gg + haze * 0.85;
                cb = cb * kill + bb + haze;
                self.fr[k] = cr;
                self.fg[k] = cg;
                self.fb[k] = cb;
                self.ff[k] = 0.14;
            }
        }

        cells[..wl_n * 4].copy_from_slice(&self.static_cells);
        for &k in &self.dirty_ks {
            self.dirty[k] = 0;
            let r = k / W;
            let x = k - r * W;
            write_halftone_fast(
                cells,
                &self.lut,
                &self.pow_lut,
                k,
                r,
                x,
                self.fr[k],
                self.fg[k],
                self.fb[k],
                self.ff[k],
                1.0,
                false,
            );
        }
        for r in WL..H {
            let fade = smooth(LOG_H, LOG_H - 16.0, (r as f32 + 0.5) * INV_S);
            for x in 0..W {
                let k = r * W + x;
                write_halftone_fast(
                    cells,
                    &self.lut,
                    &self.pow_lut,
                    k,
                    r,
                    x,
                    self.fr[k],
                    self.fg[k],
                    self.fb[k],
                    self.ff[k],
                    fade,
                    false,
                );
            }
        }
    }
}
