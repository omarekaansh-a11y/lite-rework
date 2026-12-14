use super::common::{
    clamp01, fast_exp, fast_pow115, fast_sin, fast_cos, fbm_p, hash, mix, noise, smooth,
    write_halftone_cell_peak, PaletteLut, BAYER, H, INV_S, N, SCALE, W,
};

const WATER: f32 = 62.0;
const WATER_R: usize = 93;
const SUN_X: f32 = 148.0;
const SUN_Y: f32 = 30.0;
const MW: usize = 720;

const PALETTE: [[u8; 3]; 29] = [
    [0x3e, 0x4a, 0x6b], [0x56, 0x62, 0x8a], [0x71, 0x80, 0xa6], [0x8e, 0x9c, 0xc0],
    [0xaa, 0xb6, 0xd4], [0xc6, 0xcf, 0xe3], [0xe2, 0xe7, 0xf1],
    [0x6b, 0x4a, 0x66], [0x8a, 0x5f, 0x7c], [0xa8, 0x78, 0x91], [0xc8, 0x95, 0xa6],
    [0xe2, 0xb4, 0xbd], [0xf2, 0xd0, 0xd0],
    [0xff, 0xf3, 0xd6], [0xff, 0xe3, 0xa6], [0xf6, 0xc8, 0x7a], [0xe8, 0xa8, 0x65],
    [0xc9, 0x85, 0x52],
    [0x5a, 0x3e, 0x3a], [0x7d, 0x58, 0x48], [0xa4, 0x7a, 0x5e], [0xc9, 0x9d, 0x78],
    [0xe4, 0xc2, 0x9c],
    [0x2a, 0x2f, 0x45], [0x3a, 0x35, 0x50], [0x4d, 0x46, 0x60],
    [0x4a, 0x32, 0x26], [0x6e, 0x4a, 0x32],
    [0xfb, 0xfa, 0xf7],
];

struct Bird {
    x0: f32,
    y0: f32,
    v: f32,
    ph: f32,
    span: i32,
    low: bool,
}

pub struct JalMahal {
    lut: PaletteLut,
    sr: Vec<f32>,
    sg: Vec<f32>,
    sb: Vec<f32>,
    solid: Vec<u8>,
    mist: Vec<f32>,
    band: [f32; H],
    sky_cells: Vec<u8>,
    birds: Vec<Bird>,
    fr: Vec<f32>,
    fg: Vec<f32>,
    fb: Vec<f32>,
    dirty_sky: Vec<usize>,
}

#[inline(always)]
fn sky_at(y: f32) -> [f32; 3] {
    let v = clamp01(y / WATER);
    if v < 0.45 {
        let k = smooth(0.0, 0.45, v);
        [mix(0.4, 0.86, k), mix(0.47, 0.62, k), mix(0.68, 0.68, k)]
    } else {
        let k = smooth(0.45, 0.95, v);
        [mix(0.86, 1.0, k), mix(0.62, 0.84, k), mix(0.68, 0.6, k)]
    }
}

#[inline]
fn hump(x: f32, c: f32, w: f32) -> f32 {
    let d = (x - c) / w;
    (-d * d).exp()
}

#[inline]
fn ridge_top(idx: usize, x: f32) -> f32 {
    match idx {
        0 => 45.0 - 15.0 * hump(x, 32.0, 30.0) - 9.0 * hump(x, 98.0, 22.0) - 6.0 * hump(x, 188.0, 18.0) - 4.0 * hump(x, 138.0, 12.0) - 3.0 * fbm_p(x * 0.09, 1.3, 3, 0.0),
        1 => 52.0 - 9.0 * hump(x, 8.0, 20.0) - 7.0 * hump(x, 62.0, 16.0) - 6.0 * hump(x, 172.0, 15.0) - 2.5 * fbm_p(x * 0.11, 4.1, 3, 0.0),
        _ => 58.5 - 3.0 * hump(x, 36.0, 28.0) - 3.0 * hump(x, 152.0, 24.0) - 1.6 * fbm_p(x * 0.14, 7.7, 3, 0.0),
    }
}

const RIDGE_TONE: [[f32; 3]; 3] = [
    [0.5, 0.5, 0.68],
    [0.36, 0.34, 0.52],
    [0.24, 0.2, 0.3],
];

fn fort_top(x: f32) -> f32 {
    if x < 6.0 || x > 60.0 {
        return 1e9;
    }
    let base = ridge_top(0, x);
    let m = ((x - 6.0).rem_euclid(13.0) - 6.5).abs();
    let bastion = if m > 5.0 { 3.0 } else { 1.6 };
    base - bastion
}

impl JalMahal {
    pub fn new() -> Self {
        let lut = PaletteLut::new(&PALETTE);
        let mut sr = vec![0.0f32; WATER_R * W];
        let mut sg = vec![0.0f32; WATER_R * W];
        let mut sb = vec![0.0f32; WATER_R * W];
        let mut solid = vec![0u8; WATER_R * W];

        for r in 0..WATER_R {
            let y = (r as f32 + 0.5) * INV_S;
            let [s_r, s_g, s_b] = sky_at(y);
            for x in 0..W {
                let k = r * W + x;
                let xf = (x as f32 + 0.5) * INV_S;
                let dx = xf - SUN_X;
                let dy = y - SUN_Y;
                let ds = (dx * dx + dy * dy).sqrt();
                let glow = (-ds / 34.0).exp() * 0.3 + (-ds / 11.0).exp() * 0.45;
                let streak = 0.08 * (fbm_p(xf * 0.025, y * 0.3, 3, 0.0) - 0.5);
                let mut cr = s_r + glow * 0.6 + streak;
                let mut cg = s_g + glow * 0.48 + streak * 0.9;
                let mut cb = s_b + glow * 0.2 + streak;

                let cl = smooth(0.56, 0.74, fbm_p(xf * 0.012, y * 0.32, 4, 0.0))
                    * smooth(8.0, 16.0, y)
                    * smooth(38.0, 28.0, y);
                if cl > 0.0 {
                    let warm = (-ds / 40.0).exp();
                    cr = mix(cr, 1.0, cl * 0.55);
                    cg = mix(cg, 0.76 + 0.12 * warm, cl * 0.55);
                    cb = mix(cb, 0.74 - 0.1 * warm, cl * 0.55);
                }
                if ds < 7.5 {
                    let a = smooth(7.5, 6.2, ds);
                    cr = mix(cr, 1.0, a);
                    cg = mix(cg, 0.9 + 0.08 * smooth(7.0, 0.0, ds), a);
                    cb = mix(cb, 0.6 + 0.3 * smooth(7.0, 0.0, ds), a);
                }
                for i in (0..3).rev() {
                    let t0 = ridge_top(i, xf);
                    if y < t0 {
                        continue;
                    }
                    let lit = 0.06 * (fbm_p(xf * 0.12, y * 0.2, 3, 0.0) - 0.5) + 0.05 * smooth(t0 + 2.5, t0, y);
                    let h = smooth(t0 + 2.0, t0 + 12.0, y) * 0.5;
                    cr = mix(RIDGE_TONE[i][0] + lit, s_r + glow * 0.4, h);
                    cg = mix(RIDGE_TONE[i][1] + lit, s_g + glow * 0.32, h);
                    cb = mix(RIDGE_TONE[i][2] + lit, s_b + glow * 0.15, h);
                    break;
                }
                let ft = fort_top(xf);
                if y >= ft && y < ridge_top(0, xf) + 0.5 && y < ridge_top(1, xf) {
                    if !(y < ft + 0.8 && (xf.floor() as i32) % 3 == 0) {
                        cr = 0.72;
                        cg = 0.56;
                        cb = 0.62;
                    }
                }
                sr[k] = cr;
                sg[k] = cg;
                sb[k] = cb;
            }
        }

        const STONE: [f32; 3] = [1.0, 0.76, 0.58];
        const SHADE: [f32; 3] = [0.6, 0.42, 0.42];
        const HOLE: [f32; 3] = [0.2, 0.13, 0.19];
        const DOME: [f32; 3] = [1.0, 0.9, 0.74];

        let paint = |sr: &mut [f32], sg: &mut [f32], sb: &mut [f32], solid: &mut [u8], x: i32, r: i32, c: [f32; 3], s: f32| {
            if x < 0 || x >= W as i32 || r < 0 || r >= WATER_R as i32 {
                return;
            }
            let k = (r as usize) * W + (x as usize);
            sr[k] = c[0] * s;
            sg[k] = c[1] * s;
            sb[k] = c[2] * s;
            solid[k] = 1;
        };

        let l_edge = 64.0f32;
        let r_edge = 136.0f32;
        let roof = 47.0f32;
        for r in 60..WATER_R {
            let y = (r as f32 + 0.5) * INV_S;
            for x in ((l_edge - 2.0) * SCALE).floor() as i32..=((r_edge + 2.0) * SCALE).ceil() as i32 {
                let fx = (x as f32 + 0.5) * INV_S;
                let grain = 0.94 + 0.08 * hash(x * 3, r as i32 * 7);
                if y >= roof - 2.0 && y < roof - 0.5 && fx >= l_edge && fx <= r_edge && (fx.floor() as i32) % 3 != 0 {
                    paint(&mut sr, &mut sg, &mut sb, &mut solid, x, r as i32, STONE, 0.95 * grain);
                }
                if y >= roof - 0.5 && y < roof + 1.0 && fx >= l_edge - 1.5 && fx <= r_edge + 1.5 {
                    paint(&mut sr, &mut sg, &mut sb, &mut solid, x, r as i32, DOME, 0.98);
                }
                if y < roof + 1.0 || fx < l_edge || fx > r_edge {
                    continue;
                }
                let mut c = STONE;
                let mut s = grain * (0.9 + 0.1 * smooth(l_edge, r_edge, fx));
                if fx < l_edge + 4.0 {
                    c = SHADE;
                    s = grain;
                }
                if (53.0..54.2).contains(&y) {
                    c = DOME;
                    s = 0.95;
                }
                let up = (fx - l_edge - 6.0).rem_euclid(4.5) - 2.25;
                if (48.6..52.6).contains(&y) && fx > l_edge + 5.0 && fx < r_edge - 4.0 && up.abs() < 1.05 && y > 49.4 + up * up * 0.5 {
                    c = HOLE;
                    s = 1.0;
                }
                let lo = (fx - l_edge - 7.0).rem_euclid(6.0) - 3.0;
                if y >= 55.2 && fx > l_edge + 5.0 && fx < r_edge - 4.0 && lo.abs() < 1.5 && y > 56.2 + lo * lo * 0.45 {
                    c = HOLE;
                    s = 0.9;
                }
                if y >= 54.2 && lo.abs() > 2.6 && fx > l_edge + 5.0 {
                    s *= 1.06;
                }
                if y > WATER - 2.0 {
                    s *= 0.62;
                }
                paint(&mut sr, &mut sg, &mut sb, &mut solid, x, r as i32, c, s);
            }
        }

        let chhatri = |sr: &mut [f32], sg: &mut [f32], sb: &mut [f32], solid: &mut [u8], cx: f32, base: f32, sc: f32, far: f32| {
            let drum_h = 7.0 * sc;
            let hw = 3.6 * sc;
            let eave = 4.9 * sc;
            let dome_h = 6.6 * sc;
            let dome_w = 4.3 * sc;
            let eave_y = base - drum_h;
            let dome_base = eave_y - 1.2 * sc;
            let r_start = ((dome_base - dome_h - 4.0 * sc) * SCALE).floor() as i32;
            let r_end = (base * SCALE).ceil() as i32;
            let x_start = ((cx - eave - 1.0) * SCALE).floor() as i32;
            let x_end = ((cx + eave + 1.0) * SCALE).ceil() as i32;
            for r in r_start..r_end {
                let y = (r as f32 + 0.5) * INV_S;
                for x in x_start..=x_end {
                    let dx = (x as f32 + 0.5) * INV_S - cx;
                    let mut col: Option<[f32; 3]> = None;
                    let mut s = 1.0f32;
                    if y >= eave_y && y < base && dx.abs() <= hw {
                        let face = if dx < -hw * 0.45 {
                            0.72
                        } else if dx > hw * 0.45 {
                            1.02
                        } else {
                            0.92
                        };
                        col = Some(STONE);
                        s = face;
                        let open = dx.abs() < 0.9 * sc + 0.15 && y > eave_y + 2.0 * sc + dx * dx * 0.4;
                        if open && y < base - 0.8 {
                            col = Some(HOLE);
                            s = 1.0;
                        }
                        if (dx.abs() - hw * 0.45).abs() < 0.3 {
                            s *= 0.88;
                        }
                    } else if y >= eave_y - 1.2 * sc && y < eave_y && dx.abs() <= eave - (eave_y - y) * 0.6 {
                        col = Some(DOME);
                        let sgn = if dx > 0.0 { 1.0 } else if dx < 0.0 { -1.0 } else { 0.0 };
                        s = 0.9 + 0.08 * sgn;
                    } else if y < dome_base && y >= dome_base - dome_h {
                        let v = (dome_base - y) / dome_h;
                        let w = dome_w
                            * (1.0 - v.powf(1.6)).max(0.0).sqrt()
                            * (0.88 + 0.22 * ((v * 2.2).min(1.0) * std::f32::consts::PI * 0.5).sin());
                        if dx.abs() <= w {
                            col = Some(DOME);
                            s = 0.78 + 0.26 * (dx / w.max(0.5)) * 0.5 + 0.2 * v;
                        }
                    } else if y < dome_base - dome_h && y >= dome_base - dome_h - 3.4 * sc && dx.abs() < 0.55 {
                        col = Some([0.98, 0.82, 0.5]);
                        s = 1.0;
                    }
                    if let Some(c) = col {
                        let sky = sky_at(y);
                        paint(
                            sr, sg, sb, solid,
                            x,
                            r,
                            [
                                mix(c[0] * s, sky[0], far),
                                mix(c[1] * s, sky[1], far),
                                mix(c[2] * s, sky[2], far),
                            ],
                            1.0,
                        );
                    }
                }
            }
        };

        chhatri(&mut sr, &mut sg, &mut sb, &mut solid, 83.0, roof - 1.5, 0.85, 0.22);
        chhatri(&mut sr, &mut sg, &mut sb, &mut solid, 117.0, roof - 1.5, 0.85, 0.22);
        for r in 51..71 {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 132..=168 {
                let dx = (x as f32 + 0.5) * INV_S - 100.0;
                let roof_top = 37.0 + 2.4 * (dx / 11.0) * (dx / 11.0);
                if y >= 41.0 && y < roof - 1.5 && dx.abs() <= 9.0 {
                    let bay = (dx + 9.0).rem_euclid(6.0) - 3.0;
                    let open = bay.abs() < 1.3 && y > 42.4 + bay * bay * 0.45;
                    paint(
                        &mut sr, &mut sg, &mut sb, &mut solid,
                        x,
                        r as i32,
                        if open { HOLE } else { STONE },
                        if open { 1.0 } else if dx < -6.0 { 0.78 } else { 0.96 },
                    );
                } else if y >= roof_top && y < 41.0 && dx.abs() <= 11.0 {
                    paint(&mut sr, &mut sg, &mut sb, &mut solid, x, r as i32, DOME, 0.86 + 0.08 * (dx / 11.0) + 0.08 * (41.0 - y) / 4.0);
                }
            }
        }
        chhatri(&mut sr, &mut sg, &mut sb, &mut solid, 67.5, roof - 1.5, 1.0, 0.0);
        chhatri(&mut sr, &mut sg, &mut sb, &mut solid, 132.5, roof - 1.5, 1.0, 0.0);

        let mut mist = vec![0.0f32; MW * H];
        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..MW {
                mist[r * MW + x] = smooth(0.44, 0.72, fbm_p((x as f32 * INV_S) * 0.02, y * 0.14, 4, MW as f32 * INV_S * 0.02));
            }
        }
        let mut band = [0.0f32; H];
        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            let d0 = (y - WATER) / 4.5;
            let d1 = (y - 51.0) / 3.0;
            let d2 = (y - 40.0) / 3.5;
            band[r] = 0.95 * (-d0 * d0).exp() + 0.6 * (-d1 * d1).exp() + 0.3 * (-d2 * d2).exp();
        }

        let mut birds = Vec::with_capacity(18);
        for i in 0..9 {
            birds.push(Bird {
                x0: 40.0 + i as f32 * 6.0 + hash(i, 1) * 4.0,
                y0: 14.0 + (i - 4).abs() as f32 * 2.2 + hash(i, 2) * 1.5,
                v: 4.2,
                ph: hash(i, 3) * 6.28,
                span: 2,
                low: false,
            });
        }
        for i in 0..4 {
            birds.push(Bird {
                x0: 160.0 + i as f32 * 9.0,
                y0: 22.0 + hash(i, 4) * 6.0,
                v: 3.1,
                ph: hash(i, 5) * 6.28,
                span: 2,
                low: false,
            });
        }
        for i in 0..5 {
            birds.push(Bird {
                x0: i as f32 * 14.0 + hash(i, 6) * 6.0,
                y0: 67.0 + hash(i, 7) * 5.0,
                v: 6.5,
                ph: hash(i, 8) * 6.28,
                span: 3,
                low: true,
            });
        }

        let mut sky_cells = vec![0u8; WATER_R * W * 4];
        let mut fr = vec![0.0f32; N];
        let mut fg = vec![0.0f32; N];
        let mut fb = vec![0.0f32; N];
        for r in 0..WATER_R {
            for x in 0..W {
                let k = r * W + x;
                let cr = sr[k];
                let cg = sg[k];
                let cb = sb[k];
                fr[k] = cr;
                fg[k] = cg;
                fb[k] = cb;
                let peak = cr.max(cg).max(cb).max(1e-4);
                let level = clamp01(fast_pow115(clamp01((peak - 0.18) / 0.78)));
                let dither = BAYER[(r & 3) * 4 + (x & 3)];
                write_halftone_cell_peak(&mut sky_cells, k, cr, cg, cb, peak, level, dither, &lut);
            }
        }

        Self {
            lut,
            sr,
            sg,
            sb,
            solid,
            mist,
            band,
            sky_cells,
            birds,
            fr,
            fg,
            fb,
            dirty_sky: Vec::with_capacity(256),
        }
    }

    #[inline(always)]
    fn set_px(&mut self, cells: &mut [u8], x: f32, r: f32, c: [f32; 3], a: f32) {
        let xi = (x * SCALE).round() as i32;
        let ri = (r * SCALE).round() as i32;
        if xi < 0 || xi >= W as i32 || ri < 0 || ri >= H as i32 {
            return;
        }
        let ru = ri as usize;
        let xu = xi as usize;
        let k = ru * W + xu;
        if ru < WATER_R {
            self.dirty_sky.push(k);
        }
        let cr = mix(self.fr[k], c[0], a);
        let cg = mix(self.fg[k], c[1], a);
        let cb = mix(self.fb[k], c[2], a);
        self.fr[k] = cr;
        self.fg[k] = cg;
        self.fb[k] = cb;
        let fade = if ru <= 117 { 1.0 } else { smooth(100.0, 78.0, (ru as f32 + 0.5) * INV_S) };
        let peak = cr.max(cg).max(cb).max(1e-4);
        let level = fast_pow115(clamp01((peak - 0.18) / 0.78)) * fade;
        let dither = BAYER[(ru & 3) * 4 + (xu & 3)];
        write_halftone_cell_peak(cells, k, cr, cg, cb, peak, level, dither, &self.lut);
    }

    pub fn render(&mut self, t: f32, cells: &mut [u8]) {
        let drift = t * 1.6 * SCALE;
        cells[..WATER_R * W * 4].copy_from_slice(&self.sky_cells);

        for r in 0..WATER_R {
            let b = self.band[r];
            if b <= 0.01 {
                continue;
            }
            let mo = (drift * (0.6 + 0.4 * b)).floor() as i32;
            let row_off = r * W;
            let mist_off = r * MW;
            let bayer_row = (r & 3) * 4;
            for x in 0..W {
                let mx = (x as i32 - mo).rem_euclid(MW as i32) as usize;
                let mv = self.mist[mist_off + mx] * b;
                if mv > 0.01 {
                    let k = row_off + x;
                    let a = mv * if self.solid[k] != 0 { 0.4 } else { 0.75 };
                    let cr = mix(self.sr[k], 0.98, a);
                    let cg = mix(self.sg[k], 0.86, a);
                    let cb = mix(self.sb[k], 0.86, a);
                    let peak = cr.max(cg).max(cb).max(1e-4);
                    let level = fast_pow115(clamp01((peak - 0.18) / 0.78));
                    let dither = BAYER[bayer_row + (x & 3)];
                    write_halftone_cell_peak(cells, k, cr, cg, cb, peak, level, dither, &self.lut);
                }
            }
        }

        let t015 = t * 0.15;
        let t09 = t * 0.9;
        let t03 = t * 0.3;
        let t16 = t * 1.6;
        let t005 = t * 0.05;
        let t06 = t * 0.6;
        let t04 = t * 0.4;
        let t12 = t * 1.2;

        for r in WATER_R..H {
            let y = (r as f32 + 0.5) * INV_S;
            let d = y - WATER;
            let b = self.band[r];
            let mo = (drift * (0.6 + 0.4 * b)).floor() as i32;
            let amp = 0.15 + d * 0.07;
            let amp3 = amp * 3.0;
            let w_y = 0.3 + d * 0.05;
            let dim_base = 0.86 - 0.12 * smooth(0.0, 38.0, d);
            let edge = if d < 1.0 { 0.14 } else { 0.0 };
            let ln_amp = 0.04 + 0.08 * smooth(0.0, 30.0, d);
            let inv_path_w = 1.0 / (4.0 + d * 0.45);
            let fade = smooth(100.0, 78.0, y);
            let row_off = r * W;
            let mist_off = r * MW;
            let bayer_row = (r & 3) * 4;
            let d07 = d * 0.7 - t09;
            let d16 = d * 1.6 - t16;
            let d24 = d * 2.4 - t06;
            let d14 = d * 1.4 - t12;

            for x in 0..W {
                let k = row_off + x;
                let xf = (x as f32 + 0.5) * INV_S;
                let w = noise(xf * 0.05 + t015, d07) - 0.5
                    + 0.5 * (noise(xf * 0.16 - t03, d16) - 0.5);
                let sx = ((xf + w * amp3) * SCALE - 0.5).round().clamp(0.0, (W - 1) as f32) as usize;
                let sr_idx = ((WATER - d + w * w_y) * SCALE - 0.5)
                    .round()
                    .clamp(0.0, (WATER_R - 1) as f32) as usize;
                let j = sr_idx * W + sx;
                let dim = dim_base * if self.solid[j] != 0 { 0.8 } else { 1.0 };
                let mut cr = self.sr[j] * dim + 0.07 + edge;
                let mut cg = self.sg[j] * dim + 0.02 + edge;
                let mut cb = self.sb[j] * dim + 0.02 + edge * 1.1;

                let line = noise(xf * 0.03 - t005, d24);
                let ln = (smooth(0.6, 0.85, line) - smooth(0.4, 0.15, line) * 0.7) * ln_amp;
                cr += ln;
                cg += ln;
                cb += ln * 1.1;

                let pd = (xf - SUN_X - w * 2.0) * inv_path_w;
                let path = fast_exp(-pd * pd);
                let glint = smooth(0.55, 0.82, noise(xf * 0.3 + t04, d14)) * path;
                cr += 0.55 * glint + 0.2 * path;
                cg += 0.45 * glint + 0.15 * path;
                cb += 0.22 * glint + 0.04 * path;

                let mx = (x as i32 - mo).rem_euclid(MW as i32) as usize;
                let mv = self.mist[mist_off + mx] * b;
                if mv > 0.01 {
                    let a = mv * 0.75;
                    cr = mix(cr, 0.98, a);
                    cg = mix(cg, 0.86, a);
                    cb = mix(cb, 0.86, a);
                }
                self.fr[k] = cr;
                self.fg[k] = cg;
                self.fb[k] = cb;
                let peak = cr.max(cg).max(cb).max(1e-4);
                let level = fast_pow115(clamp01((peak - 0.18) / 0.78)) * fade;
                let dither = BAYER[bayer_row + (x & 3)];
                write_halftone_cell_peak(cells, k, cr, cg, cb, peak, level, dither, &self.lut);
            }
        }

        let bx = 158.0 + 4.0 * fast_sin(t * 0.08);
        let by = 79.0 + 0.4 * fast_sin(t * 1.3);
        const WOOD: [f32; 3] = [0.24, 0.15, 0.12];
        const WOOD2: [f32; 3] = [0.4, 0.26, 0.18];
        const MAN: [f32; 3] = [0.2, 0.15, 0.19];

        for ring in 0..2 {
            let rad = (t * 1.4 + ring as f32 * 4.5).rem_euclid(9.0) + 1.0;
            for a in 0..90 {
                let ang = (a as f32 / 90.0) * std::f32::consts::TAU;
                self.set_px(
                    cells,
                    bx - 9.0 + fast_cos(ang) * rad * 2.0,
                    by + 5.0 + fast_sin(ang) * rad * 0.4,
                    [0.98, 0.9, 0.86],
                    0.6 * (1.0 - rad / 10.0),
                );
            }
        }
        for i in -18..=18 {
            let fi = i as f32 * INV_S;
            let rise = (fi.abs() / 12.0).powi(3) * 3.2;
            self.set_px(cells, bx + fi, by - rise, WOOD2, 1.0);
            if fi.abs() < 11.5 {
                self.set_px(cells, bx + fi, by + 1.0 - rise * 0.3, WOOD, 1.0);
            }
            if fi.abs() < 9.5 {
                self.set_px(cells, bx + fi, by + 2.0, WOOD, 1.0);
            }
            if fi.abs() < 10.0 && hash(i + (t * 4.0).floor() as i32, 9) > 0.3 {
                self.set_px(cells, bx + fi + fast_sin(t * 2.0 + fi) * 0.6, by + 4.0, [0.32, 0.26, 0.32], 0.7);
            }
        }
        for j in 0..14 {
            let fj = j as f32 * INV_S;
            self.set_px(cells, bx + 3.0, by - 1.0 - fj, MAN, 1.0);
            if fj > 1.0 && fj < 7.0 {
                self.set_px(cells, bx + 4.0, by - 1.0 - fj, MAN, 1.0);
            }
        }
        self.set_px(cells, bx + 5.0, by - 6.0, MAN, 1.0);
        self.set_px(cells, bx + 6.0, by - 7.0, MAN, 1.0);
        self.set_px(cells, bx + 3.0, by - 11.0, MAN, 1.0);
        self.set_px(cells, bx + 4.0, by - 11.0, MAN, 1.0);
        self.set_px(cells, bx + 3.0, by - 12.0, [0.9, 0.3, 0.28], 1.0);
        self.set_px(cells, bx + 4.0, by - 12.0, [0.9, 0.3, 0.28], 1.0);
        for j in 0..36 {
            let fj = j as f32 * INV_S;
            self.set_px(cells, bx + 8.0 - fj * 0.7, by - 13.0 + fj * 0.85, [0.3, 0.22, 0.18], 1.0);
        }

        for bi in 0..self.birds.len() {
            let b_x0 = self.birds[bi].x0;
            let b_y0 = self.birds[bi].y0;
            let b_v = self.birds[bi].v;
            let b_ph = self.birds[bi].ph;
            let b_span = self.birds[bi].span;
            let b_low = self.birds[bi].low;

            let x = (b_x0 + b_v * t).rem_euclid(260.0) - 30.0;
            let f = fast_sin(t * if b_low { 7.0 } else { 5.0 } + b_ph);
            let y = b_y0 + 0.8 * fast_sin(t * 0.7 + b_ph);
            let ink = if b_low { [1.0, 0.99, 0.96] } else { [0.3, 0.27, 0.36] };
            self.set_px(cells, x, y, ink, 1.0);
            let steps = (b_span as f32 * SCALE).round() as i32;
            for i in 1..=steps {
                let fi = i as f32 * INV_S;
                let lift = -f * fi * 0.7 + if i == steps { 0.3 } else { 0.0 };
                self.set_px(cells, x - fi, y + lift, ink, 1.0);
                self.set_px(cells, x + fi, y + lift, ink, 1.0);
            }
            if b_low {
                self.set_px(cells, x + 1.0, y + 0.6, ink, 1.0);
                self.set_px(cells, x + 2.0, y + 0.4, [0.95, 0.75, 0.3], 1.0);
                if y + 6.0 < 100.0 {
                    self.set_px(cells, x, y + 5.0, [0.9, 0.88, 0.88], 0.45);
                }
            }
        }

        for &k in &self.dirty_sky {
            self.fr[k] = self.sr[k];
            self.fg[k] = self.sg[k];
            self.fb[k] = self.sb[k];
        }
        self.dirty_sky.clear();
    }
}
