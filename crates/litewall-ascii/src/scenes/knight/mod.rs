mod knight_data;

use core::cell::UnsafeCell;
use core::f32::consts::{FRAC_PI_2, PI, TAU};
use knight_data::{KNIGHT_COLS as KC, KNIGHT_DATA, KNIGHT_ROWS as KR};

const LOOP: f32 = 2.4;
const P2: f32 = 2.0 * LOOP;
const WAVE: f32 = 3.2;
const BREATH: f32 = 0.9;
const SWAY: f32 = 0.7;
const CLOAK: f32 = 3.2;
const GRASS_WIND: f32 = 2.0;
const GRASS_HEIGHT: f32 = 1.7;
const HORIZON: f32 = 0.56;

const KNIGHT_RGB: [f32; 3] = [0.64, 0.66, 0.70];
const KNIGHT_R_U8: u8 = (KNIGHT_RGB[0] * 0.9 * 255.0) as u8; // 146
const KNIGHT_G_U8: u8 = (KNIGHT_RGB[1] * 0.9 * 255.0) as u8; // 151
const KNIGHT_B_U8: u8 = (KNIGHT_RGB[2] * 0.9 * 255.0) as u8; // 160
const KNIGHT_RGB_PACKED: u32 =
    ((KNIGHT_B_U8 as u32) << 24) | ((KNIGHT_G_U8 as u32) << 16) | ((KNIGHT_R_U8 as u32) << 8);

const RED: [f32; 3] = [0.80, 0.09, 0.11];
const RED_255: [f32; 3] = [RED[0] * 255.0, RED[1] * 255.0, RED[2] * 255.0];
const RED_DARK: [f32; 3] = [0.34, 0.02, 0.04];
const RED_DARK_255: [f32; 3] = [
    RED_DARK[0] * 255.0,
    RED_DARK[1] * 255.0,
    RED_DARK[2] * 255.0,
];
const RED_DIFF_255: [f32; 3] = [
    (RED[0] - RED_DARK[0]) * 255.0,
    (RED[1] - RED_DARK[1]) * 255.0,
    (RED[2] - RED_DARK[2]) * 255.0,
];
const GRASS_FAR: [f32; 3] = [0.20, 0.27, 0.26];
const GRASS_NEAR: [f32; 3] = [0.32, 0.50, 0.28];
const GRASS_TIP: [f32; 3] = [0.82, 0.72, 0.40];

// Fluff constant color: k = (0.6 + 0.45 * 0.42) * 255.0 = 201.195
const FLUFF_K: f32 = (0.6 + 0.45 * 0.42) * 255.0;
const FLUFF_R: u8 = (GRASS_TIP[0] * FLUFF_K) as u8;
const FLUFF_G: u8 = (GRASS_TIP[1] * FLUFF_K) as u8;
const FLUFF_B: u8 = (GRASS_TIP[2] * FLUFF_K) as u8;

const LEVELS: [f32; 6] = [0.06, 0.18, 0.32, 0.48, 0.64, 0.80];

static GLYPHS: [u32; 20] = [
    '.' as u32,
    ':' as u32,
    '-' as u32,
    '=' as u32,
    '+' as u32,
    '*' as u32,
    '%' as u32,
    '#' as u32,
    '@' as u32,
    '|' as u32,
    '/' as u32,
    '\\' as u32,
    '\'' as u32,
    ',' as u32,
    '.' as u32,
    '+' as u32,
    'x' as u32,
    'X' as u32,
    '%' as u32,
    '&' as u32,
];

const START: [u8; 7] = [0, 0, 1, 3, 5, 7, 8];
const MASK_CNT: [u32; 7] = [0, 0, 1, 1, 1, 0, 0];
const GRASS0: i8 = 9;
const FABRIC: i8 = 6;

const G_PIPE: i8 = 0;
const G_SLASH: i8 = 1;
const G_BACK: i8 = 2;
const G_TICK: i8 = 3;
const G_COMMA: i8 = 4;
const G_DOT: i8 = 5;

const FLUFF_CELL_DOT: u32 = ((FLUFF_B as u32) << 24)
    | ((FLUFF_G as u32) << 16)
    | ((FLUFF_R as u32) << 8)
    | ((GRASS0 + G_DOT) as u32);
const FLUFF_CELL_FAB: u32 = ((FLUFF_B as u32) << 24)
    | ((FLUFF_G as u32) << 16)
    | ((FLUFF_R as u32) << 8)
    | ((GRASS0 + FABRIC) as u32);

const CLOAK_PAD: usize = 8;
const K_STRIDE: usize = KC + CLOAK_PAD;
const K_PAD_COLS: usize = KC + 1;
const K_PAD_ROWS: usize = KR + 1;
const NP: usize = 22;

const LUT_N: usize = 2048;
const LUT_MASK: usize = LUT_N - 1;
const INV_TAU_LUT: f32 = LUT_N as f32 / TAU;

#[inline(always)]
fn pack_cell_fast(glyph: u8, r: f32, g: f32, b: f32) -> u32 {
    let ru = r as u32;
    let gu = g as u32;
    let bu = b as u32;
    (bu << 24) | (gu << 16) | (ru << 8) | (glyph as u32)
}

#[inline(always)]
fn clamp01(x: f32) -> f32 {
    if x < 0.0 {
        0.0
    } else if x > 1.0 {
        1.0
    } else {
        x
    }
}

#[inline(always)]
fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = clamp01((x - a) / (b - a));
    t * t * (3.0 - 2.0 * t)
}

#[inline(always)]
fn hash3(a: i32, b: i32, c: i32) -> u32 {
    let mut h = (a.wrapping_mul(73856093)
        ^ b.wrapping_mul(19349663)
        ^ c.wrapping_mul(83492791)) as u32;
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    h ^ (h >> 16)
}

#[inline(always)]
fn rnd(k: i32, n: i32) -> f32 {
    (hash3(k, n, 5150) as f64 / 4294967296.0) as f32
}

#[inline(always)]
fn lerp3(a: [f32; 3], b: [f32; 3], k: f32) -> [f32; 3] {
    let k = clamp01(k);
    [
        a[0] + (b[0] - a[0]) * k,
        a[1] + (b[1] - a[1]) * k,
        a[2] + (b[2] - a[2]) * k,
    ]
}

struct Strand {
    amp: f32,
    ph: f32,
    bx: [f32; 20],
    by: [f32; 20],
    nx: [f32; 20],
    ny: [f32; 20],
    base_w: [f32; 20],
    pts: [[f32; 2]; 20],
    hws: [f32; 20],
    dir_x: f32,
    dir_y: f32,
}

struct Wrap {
    pts: Vec<[f32; 2]>,
    hws: Vec<f32>,
    av: Vec<f32>,
}

struct Particle {
    p: f32,
    s_idx: usize,
    ph0: f32,
    at_idx: usize,
    dist_scale: f32,
    lift_scale: f32,
}

struct Blade {
    bx2: f32,
    h: f32,
    lean0: f32,
    ph: f32,
    ph2: f32,
    step_start: u32,
    step_end: u32,
    br255: f32,
    bg255: f32,
    bb255: f32,
    dr255: f32,
    dg255: f32,
    db255: f32,
    wind_scale: f32,
    sway_scale: f32,
    tip_tint: f32,
    is_far: bool,
    steps_gt_2: bool,
    x60: f32,
    x17: f32,
}

#[derive(Clone, Copy)]
struct BladeStep {
    row_off: u32,
    u: f32,
    u2: f32,
    l0: f32,
    l1: f32,
}

struct Fluff {
    k: usize,
    x0: f32,
    y0: f32,
    laps: f32,
    bob: f32,
    ph: f32,
}

#[derive(Clone, Copy, Default)]
struct SegData {
    ax: f32,
    ay: f32,
    dx: f32,
    dy: f32,
    dx_inv: f32,
    dy_inv: f32,
    hw0: f32,
    dhw: f32,
    av0: f32,
    dav: f32,
    xmin: f32,
    xmax: f32,
    ymin: f32,
    ymax: f32,
    row_qy_term: f32,
}

struct KnightState {
    cols: usize,
    rows: usize,
    kx: i32,
    ky: i32,

    xc: Vec<f32>,
    yr: Vec<f32>,
    cell_hash: Vec<u32>,

    knight_lum: Vec<f32>,
    knight_mask: Vec<u8>,
    cloak_w: Vec<f32>,
    k_c0: Vec<usize>,
    k_c1: Vec<usize>,
    k_cloak_split: Vec<usize>,

    lum: Vec<f32>,
    cells: Vec<u32>,
    sin_lut: [[f32; 2]; LUT_N],

    strands: Vec<Strand>,
    wraps: Vec<Wrap>,
    particles: Vec<Particle>,
    blades: Vec<Blade>,
    blade_steps: Vec<BladeStep>,
    front_from: Option<usize>,
    fluffs: Vec<Fluff>,

    av: [f32; 20],
    s_pow: [f32; 20],
    s_s2: [f32; 20],
    s_s13: [f32; 20],
    s_s26: [f32; 20],
    s_s17: [f32; 20],
    segs: [SegData; 24],
}

impl KnightState {
    fn new(cols: u32, rows: u32) -> Self {
        let cols = (cols as usize).max(1);
        let rows = (rows as usize).max(1);
        let n = cols * rows;

        let kx = ((cols as i32 - KC as i32) as f32 * 0.5).floor() as i32;
        let ky = rows as i32 - KR as i32;

        let mut sin_lut = [[0.0f32; 2]; LUT_N];
        for i in 0..LUT_N {
            let a = ((i as f32 / LUT_N as f32) * TAU).sin();
            let b = (((i + 1) as f32 / LUT_N as f32) * TAU).sin();
            sin_lut[i] = [a, b - a];
        }

        let mut xc = Vec::with_capacity(cols);
        for c in 0..cols {
            xc.push((c as f32 + 0.5) * 0.5);
        }
        let mut yr = Vec::with_capacity(rows);
        for r in 0..rows {
            yr.push(r as f32 + 0.5);
        }

        let mut cell_hash = Vec::with_capacity(n);
        for r in 0..rows {
            for c in 0..cols {
                cell_hash.push(hash3(r as i32, c as i32, 1));
            }
        }

        // Padded knight_lum: (KC + 1) x (KR + 1)
        let mut knight_lum = vec![0.0f32; K_PAD_COLS * K_PAD_ROWS];
        for r in 0..KR {
            for c in 0..KC {
                knight_lum[r * K_PAD_COLS + c] = KNIGHT_DATA[r * KC + c] as f32 / 15.0;
            }
            knight_lum[r * K_PAD_COLS + KC] = knight_lum[r * K_PAD_COLS + KC - 1];
        }
        for c in 0..K_PAD_COLS {
            knight_lum[KR * K_PAD_COLS + c] = knight_lum[(KR - 1) * K_PAD_COLS + c];
        }

        let mut knight_mask = vec![0u8; KC * KR];
        for r in 0..KR {
            for c in 0..KC {
                let mut on = 0u8;
                'outer: for dr in -1i32..=1 {
                    for dc in -2i32..=2 {
                        let rr = r as i32 + dr;
                        let cc = c as i32 + dc;
                        if rr >= 0
                            && rr < KR as i32
                            && cc >= 0
                            && cc < KC as i32
                            && knight_lum[rr as usize * K_PAD_COLS + cc as usize] > 0.08
                        {
                            on = 1;
                            break 'outer;
                        }
                    }
                }
                knight_mask[r * KC + c] = on;
            }
        }

        let mut cloak_w = vec![0.0f32; KR * K_STRIDE];
        for r in 0..KR {
            let rf = r as f32;
            let rw = smoothstep(12.0, 22.0, rf)
                * (1.0 - smoothstep(96.0, 106.0, rf))
                * (0.6 + 0.4 * smoothstep(40.0, 90.0, rf));
            for c in 0..K_STRIDE {
                cloak_w[r * K_STRIDE + c] =
                    smoothstep(KC as f32 * 0.63, KC as f32 * 0.97, c as f32) * rw;
            }
        }

        let mut k_c0 = vec![K_STRIDE; KR];
        let mut k_c1 = vec![0usize; KR];
        let mut k_cloak_split = vec![0usize; KR];
        for r in 0..KR {
            let mut min_c = K_STRIDE;
            let mut max_c = 0usize;
            let r_lo = r.saturating_sub(2);
            let r_hi = (r + 2).min(KR - 1);
            for rr in r_lo..=r_hi {
                for c in 0..KC {
                    if knight_mask[rr * KC + c] != 0 {
                        let c_lo = c.saturating_sub(2);
                        let c_hi = (c + 6).min(K_STRIDE);
                        if c_lo < min_c {
                            min_c = c_lo;
                        }
                        if c_hi > max_c {
                            max_c = c_hi;
                        }
                    }
                }
            }
            if min_c < max_c {
                k_c0[r] = min_c;
                k_c1[r] = max_c;
                let mut split = max_c;
                for c in min_c..max_c {
                    if cloak_w[r * K_STRIDE + c] > 0.0 {
                        split = c;
                        break;
                    }
                }
                k_cloak_split[r] = split;
            }
        }

        let ox = kx as f32 * 0.5;
        let oy = ky as f32;

        let mut av = [0.0f32; 20];
        let mut s_pow = [0.0f32; 20];
        let mut s_s2 = [0.0f32; 20];
        let mut s_s13 = [0.0f32; 20];
        let mut s_s26 = [0.0f32; 20];
        let mut s_s17 = [0.0f32; 20];
        for i in 0..20 {
            let s = i as f32 / 19.0;
            av[i] = s;
            s_pow[i] = s.powf(1.35);
            s_s2[i] = 0.35 * s * s;
            s_s13[i] = TAU * 1.3 * s;
            s_s26[i] = TAU * 2.6 * s;
            s_s17[i] = TAU * 1.7 * s;
        }

        let strand_defs: [([f32; 2], [f32; 2], [f32; 2], f32, f32, f32); 4] = [
            ([42.0, 24.0], [55.0, 17.0], [75.0, 8.5], 4.6, 0.9, 0.0),
            ([40.0, 26.0], [56.0, 24.0], [77.0, 30.0], 5.6, 1.0, 1.9),
            ([47.0, 20.0], [60.0, 12.0], [78.0, 4.0], 1.1, 1.3, 0.9),
            ([52.0, 29.0], [64.0, 32.0], [79.0, 38.0], 1.3, 1.2, 2.7),
        ];

        let mut strands = Vec::with_capacity(4);
        for &(r0, c0, t0, width, amp, ph) in &strand_defs {
            let r = [r0[0] + ox, r0[1] + oy];
            let cp = [c0[0] + ox, c0[1] + oy];
            let t = [t0[0] + ox, t0[1] + oy];
            let mut bx = [0.0f32; 20];
            let mut by = [0.0f32; 20];
            let mut nx = [0.0f32; 20];
            let mut ny = [0.0f32; 20];
            let mut base_w = [0.0f32; 20];
            for i in 0..20 {
                let s = i as f32 / 19.0;
                let u = 1.0 - s;
                bx[i] = u * u * r[0] + 2.0 * u * s * cp[0] + s * s * t[0];
                by[i] = u * u * r[1] + 2.0 * u * s * cp[1] + s * s * t[1];
                let tx = 2.0 * u * (cp[0] - r[0]) + 2.0 * s * (t[0] - cp[0]);
                let ty = 2.0 * u * (cp[1] - r[1]) + 2.0 * s * (t[1] - cp[1]);
                let tl = tx.hypot(ty) + 1e-9;
                nx[i] = -ty / tl;
                ny[i] = tx / tl;
                base_w[i] = width
                    * (0.7 + 0.3 * (PI * (s * 1.2).min(1.0)).sin())
                    * (1.0 - 0.25 * s);
            }
            let dx = t[0] - cp[0];
            let dy = t[1] - cp[1];
            let dl = dx.hypot(dy) + 1e-9;
            strands.push(Strand {
                amp,
                ph,
                bx,
                by,
                nx,
                ny,
                base_w,
                pts: [[0.0; 2]; 20],
                hws: [0.0; 20],
                dir_x: dx / dl,
                dir_y: dy / dl,
            });
        }

        let wrap_defs: [(&[[f32; 2]], &[f32]); 2] = [
            (
                &[
                    [24.5, 27.0],
                    [27.0, 29.5],
                    [31.0, 30.5],
                    [35.0, 28.5],
                    [39.0, 26.0],
                ],
                &[3.2, 3.6, 3.4, 3.2, 3.0],
            ),
            (&[[30.0, 30.0], [31.5, 32.5], [33.0, 33.6]], &[1.8, 1.5, 1.0]),
        ];
        let mut wraps = Vec::with_capacity(2);
        for &(pts_in, hws_in) in &wrap_defs {
            let pts: Vec<[f32; 2]> = pts_in.iter().map(|p| [p[0] + ox, p[1] + oy]).collect();
            let hws = hws_in.to_vec();
            let len = pts.len();
            let av_w: Vec<f32> = (0..len).map(|k| k as f32 / (len - 1) as f32).collect();
            wraps.push(Wrap { pts, hws, av: av_w });
        }

        let mut particles = Vec::with_capacity(NP);
        for p in 0..NP {
            let pi = p as i32;
            particles.push(Particle {
                p: p as f32,
                s_idx: p % 4,
                ph0: p as f32 / NP as f32,
                at_idx: (14 + (hash3(pi, 2, 9) % 6) as usize).min(19),
                dist_scale: 6.0 + 10.0 * rnd(pi, 3),
                lift_scale: 2.0 + 4.0 * rnd(pi, 4),
            });
        }

        let h0 = rows as f32 * HORIZON;
        let n_blades = ((cols as f32) * 5.5).round() as usize;
        struct RawBlade {
            x: f32,
            y: f32,
            h: f32,
            lean0: f32,
            ph: f32,
            bc: [f32; 3],
            depth: f32,
            tint: f32,
        }
        let mut raw_blades = Vec::with_capacity(n_blades);
        for k in 0..n_blades {
            let ki = k as i32;
            let depth = rnd(ki, 1).powf(0.75);
            let x = rnd(ki, 2) * cols as f32 * 0.5;
            let y = h0 + depth * (rows as f32 + 3.0 - h0);
            let h = (0.8 + 10.0 * GRASS_HEIGHT * depth * depth)
                * (0.45 + 1.0 * rnd(ki, 3).powf(1.4))
                * (0.8 + 0.2 * GRASS_HEIGHT);
            let lean0 = 0.15 + (rnd(ki, 4) - 0.5) * 0.35;
            let ph = rnd(ki, 5) * TAU;
            let tint = rnd(ki, 6);
            let bc = lerp3(GRASS_FAR, GRASS_NEAR, depth);
            raw_blades.push(RawBlade {
                x,
                y,
                h,
                lean0,
                ph,
                bc,
                depth,
                tint,
            });
        }
        raw_blades.sort_by(|a, b| a.y.total_cmp(&b.y));
        let front_from = raw_blades.iter().position(|b| b.y > rows as f32 - 4.0);

        let mut blades = Vec::with_capacity(n_blades);
        let mut blade_steps = Vec::with_capacity(n_blades * 8);
        let rows_i = rows as i32;
        for (k, rb) in raw_blades.into_iter().enumerate() {
            let mut h = rb.h;
            if let Some(ff) = front_from {
                if k >= ff && h > 10.0 {
                    h = 10.0;
                }
            }
            let steps = (h.round() as usize).max(1);
            let inv_steps = 1.0 / steps as f32;
            let lum_base = 0.12 + 0.32 * rb.depth;
            let step_start = blade_steps.len() as u32;
            for s in 0..=steps {
                let u = s as f32 * inv_steps;
                let r = (rb.y - h * u).floor() as i32;
                if r < 0 || r >= rows_i {
                    continue;
                }
                let u2 = u * u;
                let lu = lum_base * (0.7 + 0.3 * u);
                blade_steps.push(BladeStep {
                    row_off: (r as usize * cols) as u32,
                    u,
                    u2,
                    l0: lu * 0.75,
                    l1: lu * 0.7 * u,
                });
            }
            let step_end = blade_steps.len() as u32;
            blades.push(Blade {
                bx2: rb.x * 2.0,
                h,
                lean0: rb.lean0,
                ph: rb.ph,
                ph2: rb.ph * 1.7,
                step_start,
                step_end,
                br255: rb.bc[0] * 255.0,
                bg255: rb.bc[1] * 255.0,
                bb255: rb.bc[2] * 255.0,
                dr255: (GRASS_TIP[0] - rb.bc[0]) * 255.0,
                dg255: (GRASS_TIP[1] - rb.bc[1]) * 255.0,
                db255: (GRASS_TIP[2] - rb.bc[2]) * 255.0,
                wind_scale: 0.6 + 0.6 * rb.depth,
                sway_scale: 0.5 + rb.depth,
                tip_tint: 0.25 + 0.35 * rb.tint,
                is_far: rb.depth < 0.1,
                steps_gt_2: steps > 2,
                x60: rb.x / 60.0,
                x17: TAU * (rb.x / 17.0) + 1.3,
            });
        }

        let n_fluff = ((cols as f32) / 3.5).round() as usize;
        let mut fluffs = Vec::with_capacity(n_fluff);
        for k in 0..n_fluff {
            let ki = k as i32;
            fluffs.push(Fluff {
                k,
                x0: rnd(ki, 11) * cols as f32 * 0.5,
                y0: h0 * (0.25 + 0.95 * rnd(ki, 12)),
                laps: (1 + (k % 2)) as f32,
                bob: 1.0 + 3.0 * rnd(ki, 13),
                ph: rnd(ki, 14) * TAU,
            });
        }

        Self {
            cols,
            rows,
            kx,
            ky,
            xc,
            yr,
            cell_hash,
            knight_lum,
            knight_mask,
            cloak_w,
            k_c0,
            k_c1,
            k_cloak_split,
            lum: vec![0.0; n],
            cells: vec![255; n],
            sin_lut,
            strands,
            wraps,
            particles,
            blades,
            blade_steps,
            front_from,
            fluffs,
            av,
            s_pow,
            s_s2,
            s_s13,
            s_s26,
            s_s17,
            segs: [SegData::default(); 24],
        }
    }

    #[inline(always)]
    fn fast_sin_lut(&self, p: f32) -> f32 {
        let i0 = p.floor() as i32;
        let f = p - i0 as f32;
        let idx = (i0 as usize) & LUT_MASK;
        unsafe {
            let e = *self.sin_lut.get_unchecked(idx);
            e[0] + e[1] * f
        }
    }

    #[inline(always)]
    fn fast_sin(&self, x: f32) -> f32 {
        self.fast_sin_lut(x * INV_TAU_LUT)
    }

    #[inline(always)]
    fn fast_cos(&self, x: f32) -> f32 {
        self.fast_sin(x + FRAC_PI_2)
    }

    #[inline(always)]
    fn sample_knight(&self, x: f32, y: f32) -> f32 {
        if x < 0.0 || y < 0.0 || x > (KC - 1) as f32 || y > (KR - 1) as f32 {
            return 0.0;
        }
        let c0 = x as usize;
        let r0 = y as usize;
        let fx = x - c0 as f32;
        let fy = y - r0 as f32;
        let row0 = r0 * K_PAD_COLS + c0;
        let row1 = row0 + K_PAD_COLS;
        unsafe {
            let k00 = *self.knight_lum.get_unchecked(row0);
            let k01 = *self.knight_lum.get_unchecked(row0 + 1);
            let k10 = *self.knight_lum.get_unchecked(row1);
            let k11 = *self.knight_lum.get_unchecked(row1 + 1);
            (k00 + (k01 - k00) * fx) * (1.0 - fy) + (k10 + (k11 - k10) * fx) * fy
        }
    }

    fn brush_cloth(
        &mut self,
        pts: &[[f32; 2]],
        hws: &[f32],
        av: &[f32],
        t: f32,
        k_id: i32,
        tatter: bool,
        ph: f32,
    ) {
        let n = pts.len();
        let ns = n - 1;
        let mut ymin = 1e9f32;
        let mut ymax = -1e9f32;
        let mut maxw = 0.0f32;
        for k in 0..n {
            ymin = ymin.min(pts[k][1]);
            ymax = ymax.max(pts[k][1]);
            maxw = maxw.max(hws[k]);
        }
        for s in 0..ns {
            let ax = pts[s][0];
            let ay = pts[s][1];
            let dx = pts[s + 1][0] - ax;
            let dy = pts[s + 1][1] - ay;
            let pw = hws[s].max(hws[s + 1]) + 1.0;
            let yb = ay + dy;
            let xb = ax + dx;
            let inv_len2 = 1.0 / (dx * dx + dy * dy + 1e-9);
            self.segs[s] = SegData {
                ax,
                ay,
                dx,
                dy,
                dx_inv: dx * inv_len2,
                dy_inv: dy * inv_len2,
                hw0: hws[s],
                dhw: hws[s + 1] - hws[s],
                av0: av[s],
                dav: av[s + 1] - av[s],
                xmin: ax.min(xb) - pw,
                xmax: ax.max(xb) + pw,
                ymin: ay.min(yb) - pw,
                ymax: ay.max(yb) + pw,
                row_qy_term: 0.0,
            };
        }

        let r0 = ((ymin - maxw - 1.0).floor().max(0.0) as usize).min(self.rows);
        let r1 = ((ymax + maxw + 1.0).ceil().max(0.0) as usize).min(self.rows);
        let t_phase = -TAU * (t / LOOP) + ph + FRAC_PI_2;

        let mut active = [SegData::default(); 24];

        for r in r0..r1 {
            let py = unsafe { *self.yr.get_unchecked(r) };
            let mut rx0 = 1e9f32;
            let mut rx1 = -1e9f32;
            let mut n_act = 0usize;
            for s in 0..ns {
                let mut seg = unsafe { *self.segs.get_unchecked(s) };
                if py >= seg.ymin && py <= seg.ymax {
                    seg.row_qy_term = (py - seg.ay) * seg.dy_inv;
                    active[n_act] = seg;
                    n_act += 1;
                    if seg.xmin < rx0 {
                        rx0 = seg.xmin;
                    }
                    if seg.xmax > rx1 {
                        rx1 = seg.xmax;
                    }
                }
            }
            if n_act == 0 || rx0 > rx1 {
                continue;
            }
            // Insertion sort active segments by xmin for sweep-line early exit
            for i in 1..n_act {
                let key = active[i];
                let mut j = i;
                while j > 0 && active[j - 1].xmin > key.xmin {
                    active[j] = active[j - 1];
                    j -= 1;
                }
                active[j] = key;
            }

            let c0 = ((rx0 * 2.0).floor().max(0.0) as usize).min(self.cols);
            let c1 = ((rx1 * 2.0).ceil().max(0.0) as usize).min(self.cols);
            let row_off = r * self.cols;
            let mut first_act = 0usize;

            for c in c0..c1 {
                let px = unsafe { *self.xc.get_unchecked(c) };
                while first_act < n_act && active[first_act].xmax < px {
                    first_act += 1;
                }
                if first_act >= n_act {
                    break;
                }

                let mut best = 1.0f32;
                let mut best_idx = -1i32;
                let mut best_u = 0.0f32;
                for idx in first_act..n_act {
                    let seg = unsafe { active.get_unchecked(idx) };
                    if seg.xmin > px {
                        break;
                    }
                    if seg.xmax < px {
                        continue;
                    }
                    let qx = px - seg.ax;
                    let qy = py - seg.ay;
                    let u = (qx * seg.dx_inv + seg.row_qy_term).clamp(0.0, 1.0);
                    let ex = qx - seg.dx * u;
                    let ey = qy - seg.dy * u;
                    let mut hw = seg.hw0 + seg.dhw * u;
                    if hw < 1e-3 {
                        hw = 1e-3;
                    }
                    let d2 = ex * ex + ey * ey;
                    let hw2 = hw * hw;
                    if d2 < best * hw2 {
                        best = d2 / hw2;
                        best_idx = idx as i32;
                        best_u = u;
                    }
                }
                if best_idx < 0 {
                    continue;
                }
                let seg = unsafe { active.get_unchecked(best_idx as usize) };
                let a = seg.av0 + seg.dav * best_u;
                let q_abs = best.sqrt();

                if tatter {
                    let thr = smoothstep(0.82, 1.0, a);
                    if thr > 0.0 {
                        let cr = seg.dx * (py - seg.ay) - seg.dy * (px - seg.ax);
                        let q = if cr > 0.0 {
                            q_abs
                        } else if cr < 0.0 {
                            -q_abs
                        } else {
                            0.0
                        };
                        let hn = (hash3(
                            (a * 55.0).floor() as i32,
                            ((q + 1.0) * 2.5).floor() as i32,
                            k_id + 7,
                        ) % 1000) as f32
                            * 0.001;
                        if hn < thr * 0.45 {
                            continue;
                        }
                        let hn2 =
                            (hash3((a * 40.0).floor() as i32, k_id, 3) % 1000) as f32 * 0.001;
                        if q_abs > 1.0 - 0.35 * thr * hn2 {
                            continue;
                        }
                    }
                }
                let crest = 0.5 + 0.5 * self.fast_cos(TAU * 1.3 * a + t_phase);
                let across = 0.92 + 0.08 * self.fast_cos(q_abs * PI);
                let rolled = 1.0 - 0.22 * smoothstep(0.72, 1.0, q_abs);
                let l = (0.4 + 0.32 * crest) * across * rolled;
                let lk = clamp01(0.2 + 0.8 * crest);
                let gl = FABRIC + (((l - 0.26) / 0.1).floor() as i32).clamp(0, 4) as i8;
                let k_bright = 0.6 + 0.45 * l;
                let cell_idx = row_off + c;
                unsafe {
                    *self.lum.get_unchecked_mut(cell_idx) = l;
                    *self.cells.get_unchecked_mut(cell_idx) = pack_cell_fast(
                        (GRASS0 + gl) as u8,
                        (RED_DARK_255[0] + RED_DIFF_255[0] * lk) * k_bright,
                        (RED_DARK_255[1] + RED_DIFF_255[1] * lk) * k_bright,
                        (RED_DARK_255[2] + RED_DIFF_255[2] * lk) * k_bright,
                    );
                }
            }
        }
    }

    fn scarf(&mut self, t: f32) {
        for k in 0..self.strands.len() {
            let (ph, amp) = {
                let s = &self.strands[k];
                (s.ph, WAVE * s.amp)
            };
            let w_phase1 = -TAU * (t / LOOP) + ph;
            let w_phase2 = -TAU * (2.0 * t / LOOP) + ph * 1.7;
            let t_phase = -TAU * (t / LOOP) + ph + 1.0;

            let mut pts = [[0.0f32; 2]; 20];
            let mut hws = [0.0f32; 20];
            for i in 0..20 {
                let w1 = self.fast_sin(self.s_s13[i] + w_phase1);
                let w2 = self.fast_sin(self.s_s26[i] + w_phase2);
                let d = amp * (self.s_pow[i] * w1 + self.s_s2[i] * w2);
                let s = &self.strands[k];
                pts[i][0] = s.bx[i] + s.nx[i] * d;
                pts[i][1] = s.by[i] + s.ny[i] * d;
                let twist = 0.78 + 0.22 * self.fast_sin(self.s_s17[i] + t_phase);
                hws[i] = s.base_w[i] * twist;
            }
            self.strands[k].pts = pts;
            self.strands[k].hws = hws;
            let av = self.av;
            self.brush_cloth(&pts, &hws, &av, t, k as i32, true, ph);
        }

        let wob = 0.35 * self.fast_sin(TAU * t / LOOP);
        for k in 0..self.wraps.len() {
            let mut work_buf = [[0.0f32; 2]; 8];
            let mut hws_buf = [0.0f32; 8];
            let mut av_buf = [0.0f32; 8];
            let len = {
                let w = &self.wraps[k];
                let len = w.pts.len();
                for i in 0..len {
                    work_buf[i] = [
                        w.pts[i][0],
                        w.pts[i][1] + wob * self.fast_sin(i as f32 * 1.3 + k as f32),
                    ];
                    hws_buf[i] = w.hws[i];
                    av_buf[i] = w.av[i];
                }
                len
            };
            self.brush_cloth(
                &work_buf[..len],
                &hws_buf[..len],
                &av_buf[..len],
                t,
                9 + k as i32,
                false,
                0.7 + k as f32,
            );
        }

        let t_norm = t / (LOOP * 2.0);
        for p in 0..NP {
            let (s_idx, ph0, at_idx, dist_scale, lift_scale, pf) = {
                let pt = &self.particles[p];
                (pt.s_idx, pt.ph0, pt.at_idx, pt.dist_scale, pt.lift_scale, pt.p)
            };
            let ph = (t_norm + ph0).rem_euclid(1.0);
            let s = &self.strands[s_idx];
            let at = s.pts[at_idx];
            let dist = ph * dist_scale;
            let x = at[0] + s.dir_x * dist + 1.5 * self.fast_sin(TAU * ph * 2.0 + pf);
            let y = at[1] + s.dir_y * dist - ph * lift_scale;
            let c = (x * 2.0).floor() as i32;
            let r = y.floor() as i32;
            if c < 0 || c >= self.cols as i32 || r < 0 || r >= self.rows as i32 {
                continue;
            }
            let i = r as usize * self.cols + c as usize;
            let l = 0.68 * (1.0 - 0.7 * ph) * smoothstep(0.0, 0.08, ph);
            if l > unsafe { *self.lum.get_unchecked(i) } {
                let k_bright = 0.6 + 0.45 * l;
                unsafe {
                    *self.lum.get_unchecked_mut(i) = l;
                    *self.cells.get_unchecked_mut(i) = pack_cell_fast(
                        (GRASS0 + FABRIC) as u8,
                        RED_255[0] * k_bright,
                        RED_255[1] * k_bright,
                        RED_255[2] * k_bright,
                    );
                }
            }
        }
    }

    fn blades(&mut self, t: f32, from: usize, to: usize) {
        let t_norm = t / P2;
        let wt2 = TAU * 2.0 * t_norm;
        let w3 = TAU * 3.0 * t_norm;
        let w5 = TAU * 5.0 * t_norm;
        let cols_u = self.cols as u32;

        for k in from..to {
            let b = unsafe { &*self.blades.as_ptr().add(k) };
            let wave_phase = TAU * (b.x60 - t_norm);
            let g0 = 0.5 + 0.5 * self.fast_sin(wave_phase);
            let gust = g0 * g0 * g0;
            let w = GRASS_WIND * (0.18 + 0.55 * gust + 0.12 * self.fast_sin(b.x17 - wt2));
            let mut lean = b.lean0
                + w * b.wind_scale
                + (0.35 * self.fast_sin(w3 + b.ph) + 0.15 * self.fast_sin(w5 + b.ph2))
                    * b.sway_scale;
            if lean < -1.1 {
                lean = -1.1;
            } else if lean > 1.5 {
                lean = 1.5;
            }
            let s0 = 0.5 + 0.5 * self.fast_sin(wave_phase - 0.3);
            let sheen = s0 * s0 * s0;

            let lean_h2 = lean * b.h * 1.1; // lean * h * 0.55 * 2.0
            let bx2 = b.bx2;
            let tip_tint = b.tip_tint;
            let sheen45 = 0.45 * sheen;
            let br255 = b.br255;
            let bg255 = b.bg255;
            let bb255 = b.bb255;
            let dr255 = b.dr255;
            let dg255 = b.dg255;
            let db255 = b.db255;
            let is_far = b.is_far;
            let steps_gt_2 = b.steps_gt_2;
            let slope_k = 2.2 * lean;

            let s_start = b.step_start as usize;
            let s_end = b.step_end as usize;
            for s in s_start..s_end {
                let st = unsafe { *self.blade_steps.get_unchecked(s) };
                let x2 = bx2 + lean_h2 * st.u2;
                if x2 < 0.0 {
                    continue;
                }
                let c = x2 as usize;
                if c >= cols_u as usize {
                    continue;
                }
                let i = st.row_off as usize + c;
                let l = st.l0 + st.l1 * sheen;
                if l >= unsafe { *self.lum.get_unchecked(i) } {
                    let u = st.u;
                    let slope = slope_k * u;
                    let g = if is_far {
                        if u > 0.5 { G_TICK } else { G_DOT }
                    } else if u > 0.9 && steps_gt_2 {
                        if slope > 0.5 { G_TICK } else { G_COMMA }
                    } else if slope > 0.6 {
                        G_SLASH
                    } else if slope < -0.6 {
                        G_BACK
                    } else {
                        G_PIPE
                    };
                    let mut tk = st.u2 * tip_tint + sheen45 * u;
                    if tk > 1.0 {
                        tk = 1.0;
                    }
                    let k_bright = 0.6 + 0.45 * l;
                    unsafe {
                        *self.lum.get_unchecked_mut(i) = l;
                        *self.cells.get_unchecked_mut(i) = pack_cell_fast(
                            (GRASS0 + g) as u8,
                            (br255 + dr255 * tk) * k_bright,
                            (bg255 + dg255 * tk) * k_bright,
                            (bb255 + db255 * tk) * k_bright,
                        );
                    }
                }
            }
        }
    }

    fn fluff(&mut self, t: f32) {
        let span = self.cols as f32 * 0.5;
        let t_p2 = t / P2;
        let tau_t = TAU * t_p2;
        let cols_u = self.cols as u32;
        let rows_u = self.rows as u32;
        for idx in 0..self.fluffs.len() {
            let f = unsafe { &*self.fluffs.as_ptr().add(idx) };
            let x = (f.x0 + span * f.laps * t_p2).rem_euclid(span);
            let y = f.y0 + f.bob * self.fast_sin(tau_t + f.ph);
            let r = y.floor() as i32;
            let c = (x * 2.0).floor() as i32;
            if (r as u32) >= rows_u || (c as u32) >= cols_u {
                continue;
            }
            let i = r as usize * self.cols + c as usize;
            if unsafe { *self.lum.get_unchecked(i) } < 0.1 {
                unsafe {
                    *self.lum.get_unchecked_mut(i) = 0.42;
                    *self.cells.get_unchecked_mut(i) = if f.k % 3 != 0 {
                        FLUFF_CELL_DOT
                    } else {
                        FLUFF_CELL_FAB
                    };
                }
            }
        }
    }

    fn render(&mut self, t: f32) {
        self.lum.fill(0.0);
        self.cells.fill(255);

        let back_to = self.front_from.unwrap_or(self.blades.len());
        self.blades(t, 0, back_to);
        self.fluff(t);

        let t_loop = t / LOOP;
        let t_p2 = t / P2;
        let breath = BREATH * (0.5 - 0.5 * self.fast_cos(TAU * t_p2));
        let sway = SWAY * self.fast_sin(TAU * t_p2 + 0.8);

        let l0 = LEVELS[0];
        let l1 = LEVELS[1];
        let l2 = LEVELS[2];
        let l3 = LEVELS[3];
        let l4 = LEVELS[4];
        let l5 = LEVELS[5];

        let cols_i = self.cols as i32;
        let rows_i = self.rows as i32;
        let c_clamp_lo = (-self.kx).max(0) as usize;
        let c_clamp_hi = (cols_i - self.kx).max(0) as usize;

        for r in 0..KR {
            let out_r = r as i32 + self.ky;
            if out_r < 0 || out_r >= rows_i {
                continue;
            }
            let c_start = self.k_c0[r].max(c_clamp_lo);
            let c_end = self.k_c1[r].min(c_clamp_hi);
            if c_start >= c_end {
                continue;
            }

            let wgt = smoothstep(KR as f32 * 0.92, KR as f32 * 0.35, r as f32);
            let row_lift = r as f32 + breath * wgt;
            let row_sway = sway * wgt * wgt;
            let out_row_off = out_r as usize * self.cols;

            let c_mid = self.k_cloak_split[r].clamp(c_start, c_end);

            // Fast path: w == 0.0 for c in c_start..c_mid
            if c_start < c_mid && row_lift >= 0.0 && row_lift <= (KR - 1) as f32 {
                let sway_floor = row_sway.floor();
                let sway_fl_i = sway_floor as i32;
                let sway_round_i = row_sway.round() as i32;
                let fx = row_sway - sway_floor;
                let r0_const = row_lift.floor() as usize;
                let fy = row_lift - r0_const as f32;
                let omfx = 1.0 - fx;
                let omfy = 1.0 - fy;
                let w00 = omfx * omfy;
                let w01 = fx * omfy;
                let w10 = omfx * fy;
                let w11 = fx * fy;

                let kr0_off = r0_const * K_PAD_COLS;
                let kr1_off = kr0_off + K_PAD_COLS;
                let mr = row_lift.round() as i32;
                let mr_valid = mr >= 0 && mr < KR as i32;
                let mask_row_off = if mr_valid { mr as usize * KC } else { 0 };

                let c_lo = c_start.max((-sway_fl_i).max(0) as usize);
                let c_hi = c_mid.min((KC as i32 - sway_fl_i).max(0) as usize);
                let out_row_kx = (out_row_off as i32 + self.kx) as usize;

                for c in c_lo..c_hi {
                    let c0 = (c as i32 + sway_fl_i) as usize;
                    let l = unsafe {
                        let k00 = *self.knight_lum.get_unchecked(kr0_off + c0);
                        let k01 = *self.knight_lum.get_unchecked(kr0_off + c0 + 1);
                        let k10 = *self.knight_lum.get_unchecked(kr1_off + c0);
                        let k11 = *self.knight_lum.get_unchecked(kr1_off + c0 + 1);
                        k00 * w00 + k01 * w01 + k10 * w10 + k11 * w11
                    };
                    let i = out_row_kx + c;
                    if l < l0 {
                        if mr_valid {
                            let mc = c as i32 + sway_round_i;
                            if (mc as u32) < KC as u32
                                && unsafe { *self.knight_mask.get_unchecked(mask_row_off + mc as usize) }
                                    != 0
                            {
                                unsafe { *self.lum.get_unchecked_mut(i) = 0.0 };
                            }
                        }
                        continue;
                    }
                    let level = if l < l2 {
                        if l < l1 { 1 } else { 2 }
                    } else if l < l4 {
                        if l < l3 { 3 } else { 4 }
                    } else if l < l5 {
                        5
                    } else {
                        6
                    };
                    let h = unsafe { *self.cell_hash.get_unchecked(i) };
                    let glyph_out = START[level] + (h & MASK_CNT[level]) as u8;
                    unsafe {
                        *self.lum.get_unchecked_mut(i) = l;
                        *self.cells.get_unchecked_mut(i) = KNIGHT_RGB_PACKED | (glyph_out as u32);
                    }
                }
            }

            // Cloak path: w > 0.0 for c in c_mid..c_end
            if c_mid < c_end {
                let row_wave2 = 0.3 * self.fast_sin(TAU * (2.0 * t_loop - r as f32 / 9.0) + 1.1);
                let row_phase1 = t_loop - r as f32 / 22.0;
                let w_row_off = r * K_STRIDE;
                let step1_lut = -(LUT_N as f32 / 45.0);
                let step2_lut = -(LUT_N as f32 / 16.0);
                let mut p1_lut = (row_phase1 - c_mid as f32 / 45.0) * LUT_N as f32;
                let mut p2_lut = (t_loop - c_mid as f32 / 16.0) * LUT_N as f32 + 0.5 * INV_TAU_LUT;

                for c in c_mid..c_end {
                    let w = unsafe { *self.cloak_w.get_unchecked(w_row_off + c) };
                    let dx = CLOAK
                        * w
                        * (0.35 + 0.55 * self.fast_sin_lut(p1_lut) + row_wave2);
                    let dy = 0.35 * CLOAK * w * self.fast_sin_lut(p2_lut);
                    p1_lut += step1_lut;
                    p2_lut += step2_lut;
                    let sx = c as f32 - dx + row_sway;
                    let sy = row_lift - dy;
                    let l = self.sample_knight(sx, sy);
                    let i = out_row_off + (c as i32 + self.kx) as usize;
                    if l < l0 {
                        let mr = sy.round() as i32;
                        let mc = sx.round() as i32;
                        if (mr as u32) < KR as u32
                            && (mc as u32) < KC as u32
                            && unsafe {
                                *self.knight_mask.get_unchecked(mr as usize * KC + mc as usize)
                            } != 0
                        {
                            unsafe { *self.lum.get_unchecked_mut(i) = 0.0 };
                        }
                        continue;
                    }
                    let level = if l < l2 {
                        if l < l1 { 1 } else { 2 }
                    } else if l < l4 {
                        if l < l3 { 3 } else { 4 }
                    } else if l < l5 {
                        5
                    } else {
                        6
                    };
                    let h = unsafe { *self.cell_hash.get_unchecked(i) };
                    let glyph_out = START[level] + (h & MASK_CNT[level]) as u8;
                    unsafe {
                        *self.lum.get_unchecked_mut(i) = l;
                        *self.cells.get_unchecked_mut(i) = KNIGHT_RGB_PACKED | (glyph_out as u32);
                    }
                }
            }
        }

        if let Some(ff) = self.front_from {
            self.blades(t, ff, self.blades.len());
        }
        self.scarf(t);
    }
}

struct StateCell(UnsafeCell<Option<KnightState>>);
unsafe impl Sync for StateCell {}

static STATE: StateCell = StateCell(UnsafeCell::new(None));

pub fn init(cols: u32, rows: u32) {
    unsafe {
        *STATE.0.get() = Some(KnightState::new(cols, rows));
    }
}

pub fn render(t: f32) {
    unsafe {
        if let Some(state) = (*STATE.0.get()).as_mut() {
            state.render(t);
        }
    }
}

pub fn cells_slice() -> &'static [u8] {
    unsafe {
        match (*STATE.0.get()).as_ref() {
            Some(state) => core::slice::from_raw_parts(
                state.cells.as_ptr() as *const u8,
                state.cells.len() * 4,
            ),
            None => &[],
        }
    }
}

pub fn cols() -> usize {
    unsafe {
        match (*STATE.0.get()).as_ref() {
            Some(state) => state.cols,
            None => 0,
        }
    }
}

pub fn rows() -> usize {
    unsafe {
        match (*STATE.0.get()).as_ref() {
            Some(state) => state.rows,
            None => 0,
        }
    }
}

pub fn glyphs() -> &'static [u32] {
    &GLYPHS
}
