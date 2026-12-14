use super::common::{
    clamp01, fast_pow085, fast_sin, fbm_p, hash, noise2, smooth, PaletteLut, BAYER, COVER, H,
    INV_S, N, SCALE, W,
};

const PALETTE: [[u8; 3]; 29] = [
    [0x10, 0x10, 0x12], [0x17, 0x17, 0x1a], [0x1f, 0x1f, 0x23], [0x29, 0x29, 0x2e],
    [0x34, 0x34, 0x3a], [0x41, 0x41, 0x48], [0x50, 0x50, 0x58], [0x62, 0x62, 0x6a],
    [0x76, 0x76, 0x7e], [0x8c, 0x8c, 0x93], [0xa4, 0xa4, 0xaa], [0xbd, 0xbd, 0xc2],
    [0xd6, 0xd6, 0xda], [0xec, 0xec, 0xef], [0xff, 0xff, 0xff],
    [0x3a, 0x2a, 0x1c], [0x5a, 0x3c, 0x20], [0x7e, 0x52, 0x24], [0xa8, 0x6a, 0x2a],
    [0xcf, 0x84, 0x33], [0xee, 0x9e, 0x45], [0xff, 0xb8, 0x60], [0xff, 0xcf, 0x88],
    [0xff, 0xe4, 0xb4], [0xff, 0xf3, 0xdc],
    [0xc9, 0xd3, 0xe6], [0x8d, 0x99, 0xb0],
    [0xff, 0x7a, 0x3a], [0xc0, 0x52, 0x2a],
];

const YH: f32 = -260.0;
const YM: f32 = 50.0;
const TILT: f32 = 1.5;
const VOFF: f32 = 6.0;
const CX: f32 = 100.0;
const LS: f32 = 1.9;
const DMAX: usize = 14;
const LC: usize = 64;
const LR: usize = 32;
const MW: usize = 400;

const INK: [&str; 32] = [
    "",
    "          00000000000000000000000000000000000000000000",
    "      000000000000000000000000000000000000000000000000000",
    "     000000000000000000000000000000000000000000000000000000",
    "    00000000000000000000000000000000000000000000000000000000",
    "   0000000000000000000000000000000000000000000000000000000000",
    "  000000000000000000000000000000000000000000000000000000000000",
    "  0000000000000000      0000000000000000      0000000000000000",
    "  0000000000000    000    000000000000    000    0000000000000",
    "  000000000000   0000000   0000000000   0000000   000000000000",
    "  000000000000   0000000   000000000    0000000   000000000000",
    "  0000000000000   000000   000000000    000000   0000000000000",
    "  00000000000000                                00000000000000",
    "  0000000000000000000000    00000000    0000000000000000000000",
    "  0000000000000000000000   000000000    0000000000000000000000",
    "  0000000000000000000000   000000000    0000000000000000000000",
    "  0000000000000000000000   000000000    0000000000000000000000",
    "  0000000000000000000000   000000000    0000000000000000000000",
    "  000000000000000000                        000000000000000000",
    "  00000000000000                                00000000000000",
    "  000000000000    000000   000000000    000000   0000000000000",
    "  000000000000   0000000   0000000000   0000000   000000000000",
    "  000000000000    000000   0000000000   000000    000000000000",
    "  0000000000000     00    000000000000    00    00000000000000",
    "  0000000000000000     000000000000000000     0000000000000000",
    "  00000000000000000000000000000000000000000000000000000000000",
    "   0000000000000000000000000000000000000000000000000000000000",
    "    00000000000000000000000000000000000000000000000000000000",
    "     000000000000000000000000000000000000000000000000000000",
    "       00000000000000000000000000000000000000000000000000",
    "          00000000000000000000000000000000000000000000",
    "",
];

#[inline(always)]
fn scale_at(y: f32) -> f32 {
    (y - YH) / (YM - YH)
}

#[inline(always)]
fn ground_v(y: f32) -> f32 {
    TILT * (YM - YH) * (1.0 - (YM - YH) / (y - YH)) + VOFF
}

pub struct CommandCity {
    lut: PaletteLut,
    g_u: Vec<f32>,
    g_v: Vec<f32>,
    base_r: Vec<f32>,
    base_g: Vec<f32>,
    base_b: Vec<f32>,
    floors: Vec<f32>,
    inks: Vec<f32>,
    road_active: Vec<u8>,
    road_dir_pos: Vec<u8>,
    road_p_off: Vec<f32>,
    road_sp: Vec<f32>,
    road_w: Vec<f32>,
    water: Vec<f32>,
    blink: Vec<u8>,
    blink_phase: Vec<f32>,
    mist: Vec<f32>,
    mist_w: Vec<f32>,
    mist_lit: Vec<f32>,
}

impl CommandCity {
    pub fn new() -> Self {
        let mut ink = vec![0.0f32; LC * LR];
        let mut fill = vec![0.0f32; LC * LR];
        for r in 0..LR {
            let line = INK[r].as_bytes();
            let mut a: isize = -1;
            let mut b: isize = -1;
            for (c, &ch) in line.iter().enumerate() {
                if ch != b' ' {
                    if a < 0 {
                        a = c as isize;
                    }
                    b = c as isize;
                }
            }
            for c in 0..LC {
                ink[r * LC + c] = if c < line.len() && line[c] != b' ' { 1.0 } else { 0.0 };
                fill[r * LC + c] = if a >= 0 && (c as isize) >= a && (c as isize) <= b { 1.0 } else { 0.0 };
            }
        }

        let mut comp = vec![-1i32; LC * LR];
        struct Part {
            n: usize,
            c: f32,
            r: f32,
        }
        let mut parts: Vec<Part> = Vec::new();
        let mut stack: Vec<usize> = Vec::new();
        for s in 0..(LC * LR) {
            if ink[s] == 0.0 || comp[s] >= 0 {
                continue;
            }
            let id = parts.len() as i32;
            let mut n = 0usize;
            let mut pc = 0.0f32;
            let mut pr = 0.0f32;
            stack.clear();
            stack.push(s);
            comp[s] = id;
            while let Some(q) = stack.pop() {
                let qc = q % LC;
                let qr = q / LC;
                n += 1;
                pc += qc as f32 + 0.5;
                pr += qr as f32 + 0.5;
                for (dc, dr) in [(1isize, 0isize), (-1, 0), (0, 1), (0, -1)] {
                    let nc = qc as isize + dc;
                    let nr = qr as isize + dr;
                    if nc < 0 || nr < 0 || nc >= LC as isize || nr >= LR as isize {
                        continue;
                    }
                    let o = nr as usize * LC + nc as usize;
                    if ink[o] != 0.0 && comp[o] < 0 {
                        comp[o] = id;
                        stack.push(o);
                    }
                }
            }
            parts.push(Part {
                n,
                c: pc / n as f32,
                r: pr / n as f32,
            });
        }
        parts.sort_by(|a, b| b.n.cmp(&a.n));
        let lcx = parts[1].c;
        let lcy = parts[1].r;
        let gx = |c: f32| (c - lcx) * LS;
        let gy = |r: f32| (r - lcy) * 2.0 * LS;
        let dots: [(f32, f32); 4] = core::array::from_fn(|i| (gx(parts[i + 2].c), gy(parts[i + 2].r)));

        let sample = |g: &[f32], u: f32, v: f32| -> f32 {
            let c = u / LS + lcx - 0.5;
            let r = v / (2.0 * LS) + lcy - 0.5;
            let ci = c.floor() as isize;
            let ri = r.floor() as isize;
            let fc = c - ci as f32;
            let fr = r - ri as f32;
            let at = |cc: isize, rr: isize| -> f32 {
                if cc < 0 || rr < 0 || cc >= LC as isize || rr >= LR as isize {
                    0.0
                } else {
                    g[rr as usize * LC + cc as usize]
                }
            };
            let a = at(ci, ri);
            let b = at(ci + 1, ri);
            let cc = at(ci, ri + 1);
            let d = at(ci + 1, ri + 1);
            a + (b - a) * fc + (cc - a) * fr + (a - b - cc + d) * fc * fr
        };
        let key_at = |u: f32, v: f32| {
            smooth(0.3, 0.7, sample(&fill, u, v)) * (1.0 - smooth(0.3, 0.7, sample(&ink, u, v)))
        };
        let square_at = |u: f32, v: f32| smooth(0.3, 0.7, sample(&fill, u, v));

        let mut rsum = 0.0f32;
        let mut rn = 0usize;
        for &(du, dv) in &dots {
            for dir in [-1.0f32, 1.0] {
                let mut a = -1.0f32;
                let mut b = -1.0f32;
                let mut s = 0.0f32;
                while s < 30.0 {
                    let k = key_at(du + dir * s, dv);
                    if k > 0.5 && a < 0.0 {
                        a = s;
                    }
                    if a >= 0.0 && k <= 0.5 {
                        b = s;
                        break;
                    }
                    s += 0.1;
                }
                if a >= 0.0 && b > a {
                    rsum += (a + b) * 0.5;
                    rn += 1;
                }
            }
        }
        let rmid = rsum / rn as f32;
        let left = dots.iter().map(|d| d.0).fold(f32::INFINITY, f32::min);
        let right = dots.iter().map(|d| d.0).fold(f32::NEG_INFINITY, f32::max);
        let top = dots.iter().map(|d| d.1).fold(f32::INFINITY, f32::min);
        let bottom = dots.iter().map(|d| d.1).fold(f32::NEG_INFINITY, f32::max);
        let bar_x = [left + rmid, right - rmid];
        let bar_y = [top + rmid, bottom - rmid];

        let route = |u: f32, v: f32| -> (f32, f32) {
            let mut bi = 0;
            let mut bd = 1e9f32;
            for i in 0..4 {
                let d = ((u - dots[i].0).powi(2) + (v - dots[i].1).powi(2)).sqrt();
                if d < bd {
                    bd = d;
                    bi = i;
                }
            }
            let (du, dv) = dots[bi];
            let inward = (-du).signum() == (u - du).signum() && (-dv).signum() == (v - dv).signum();
            if !inward && bd < rmid * 1.9 {
                return ((v - dv).atan2(u - du) * rmid + bi as f32 * 97.0, bd - rmid);
            }
            let hy = (v - bar_y[0]).abs().min((v - bar_y[1]).abs());
            let vx = (u - bar_x[0]).abs().min((u - bar_x[1]).abs());
            if hy < vx {
                let by = if (v - bar_y[0]).abs() < (v - bar_y[1]).abs() { bar_y[0] } else { bar_y[1] };
                (u + 300.0, v - by)
            } else {
                let bx = if (u - bar_x[0]).abs() < (u - bar_x[1]).abs() { bar_x[0] } else { bar_x[1] };
                (v + 600.0, u - bx)
            }
        };

        let dr = 0.5f32;
        let du0 = -140.0f32;
        let dv0 = -130.0f32;
        let dw = 560usize;
        let dh = 520usize;
        let mut d_in = vec![0.0f32; dw * dh];
        let mut d_out = vec![0.0f32; dw * dh];
        for j in 0..dh {
            for i in 0..dw {
                let inside = square_at(du0 + (i as f32 + 0.5) * dr, dv0 + (j as f32 + 0.5) * dr) > 0.5;
                d_in[j * dw + i] = if inside { 1e4 } else { 0.0 };
                d_out[j * dw + i] = if inside { 0.0 } else { 1e4 };
            }
        }
        let ca = dr;
        let cb = dr * core::f32::consts::SQRT_2;
        for f in [&mut d_in, &mut d_out] {
            for j in 0..dh {
                for i in 0..dw {
                    let o = j * dw + i;
                    let mut v = f[o];
                    if i > 0 {
                        v = v.min(f[o - 1] + ca);
                    }
                    if j > 0 {
                        v = v.min(f[o - dw] + ca);
                        if i > 0 {
                            v = v.min(f[o - dw - 1] + cb);
                        }
                        if i < dw - 1 {
                            v = v.min(f[o - dw + 1] + cb);
                        }
                    }
                    f[o] = v;
                }
            }
            for j in (0..dh).rev() {
                for i in (0..dw).rev() {
                    let o = j * dw + i;
                    let mut v = f[o];
                    if i < dw - 1 {
                        v = v.min(f[o + 1] + ca);
                    }
                    if j < dh - 1 {
                        v = v.min(f[o + dw] + ca);
                        if i < dw - 1 {
                            v = v.min(f[o + dw + 1] + cb);
                        }
                        if i > 0 {
                            v = v.min(f[o + dw - 1] + cb);
                        }
                    }
                    f[o] = v;
                }
            }
        }
        let edge_at = |u: f32, v: f32| -> f32 {
            let i = (((u - du0) / dr).floor() as isize).clamp(0, (dw - 1) as isize) as usize;
            let j = (((v - dv0) / dr).floor() as isize).clamp(0, (dh - 1) as isize) as usize;
            let o = j * dw + i;
            if d_out[o] > 0.0 { d_out[o] } else { -d_in[o] }
        };

        let blk = 9.5f32;
        let st = 1.6f32;
        let ring = 2.6f32;
        let canal = 7.0f32;
        let mut g_u = vec![0.0f32; N];
        let mut g_v = vec![0.0f32; N];
        let mut key = vec![0.0f32; N];
        let mut sq = vec![0.0f32; N];
        let mut edge = vec![0.0f32; N];
        let mut hgt = vec![0.0f32; N];
        let mut lot = vec![0i32; N];

        for y in 0..H {
            let ly = (y as f32 + 0.5) * INV_S;
            let s = scale_at(ly);
            let v = ground_v(ly);
            for x in 0..W {
                let k = y * W + x;
                let lx = (x as f32 + 0.5) * INV_S;
                let u = (lx - CX) / s;
                g_u[k] = u;
                g_v[k] = v;
                key[k] = key_at(u, v);
                let e = edge_at(u, v);
                edge[k] = e;
                sq[k] = smooth(1.0, -1.0, e);
                if key[k] > 0.08 || (e > -ring - 0.8 && e < canal + 1.5) {
                    continue;
                }
                let bu = (u / blk).floor() as i32;
                let bv = (v / blk).floor() as i32;
                let fu = u - bu as f32 * blk;
                let fv = v - bv as f32 * blk;
                if fu < st || fv < st {
                    continue;
                }
                let split = hash(bu, bv) > 0.5;
                let lu = if fu < if split { blk * 0.55 } else { blk + 1.0 } { 0 } else { 1 };
                let lv = if fv < blk * 0.58 { 0 } else { 1 };
                let id = ((bu + 500) * 1000 + (bv + 500)) * 4 + lu * 2 + lv;
                if (split && (fu - blk * 0.55).abs() < 0.35) || (fv - blk * 0.58).abs() < 0.35 {
                    continue;
                }
                let tall = hash(id, 7);
                let inside = e < 0.0;
                let units = if inside {
                    1.2 + 4.8 * tall * tall + if tall > 0.93 { 4.0 } else { 0.0 }
                } else {
                    0.8 + 3.0 * tall * tall
                };
                lot[k] = id;
                hgt[k] = units * 0.75 * s * SCALE;
            }
        }

        for x in 0..W {
            let mut rows = 99.0f32 * SCALE;
            for y in 0..H {
                let k = y * W + x;
                if key[k] > 0.35 || (edge[k] > -ring && edge[k] < 0.4) {
                    rows = 0.0;
                } else {
                    rows += 1.0;
                }
                if hgt[k] > rows - 0.6 * SCALE {
                    hgt[k] = (rows - 0.6 * SCALE).max(0.0);
                }
            }
        }

        let mut glow = key.clone();
        let mut tmp = vec![0.0f32; N];
        for _ in 0..3 {
            for y in 0..H {
                for x in 0..W {
                    let mut s = 0.0;
                    for d in -4isize..=4 {
                        let xx = (x as isize + d).clamp(0, (W - 1) as isize) as usize;
                        s += glow[y * W + xx];
                    }
                    tmp[y * W + x] = s / 9.0;
                }
            }
            for y in 0..H {
                for x in 0..W {
                    let mut s = 0.0;
                    for d in -3isize..=3 {
                        let yy = (y as isize + d).clamp(0, (H - 1) as isize) as usize;
                        s += tmp[yy * W + x];
                    }
                    glow[y * W + x] = s / 7.0;
                }
            }
        }

        let mut base_r = vec![0.0f32; N];
        let mut base_g = vec![0.0f32; N];
        let mut base_b = vec![0.0f32; N];
        let mut floors = vec![0.0f32; N];
        let mut inks = vec![0.0f32; N];
        let mut road = vec![0.0f32; N];
        let mut r_p = vec![0.0f32; N];
        let mut r_l = vec![0.0f32; N];
        let mut water = vec![0.0f32; N];
        let mut blink = vec![0u8; N];

        for y in 0..H {
            let ly = (y as f32 + 0.5) * INV_S;
            let s = scale_at(ly);
            let far = smooth(26.0, 0.0, ly) * 0.8;
            for x in 0..W {
                let k = y * W + x;
                let mut hit = 0usize;
                let mut at = k;
                for d in (1..=DMAX).rev() {
                    if y + d >= H {
                        continue;
                    }
                    let j = (y + d) * W + x;
                    if hgt[j] >= d as f32 {
                        hit = d;
                        at = j;
                        break;
                    }
                }
                let (mut cr, mut cg, mut cb);
                let mut floor = 0.0f32;
                let mut ink = 1.0f32;
                let warm = if key[k] > 0.08 && hit == 0 { 0.0 } else { glow[k] * 0.22 };
                let dim = 0.25 + 0.75 * sq[at];
                if hit != 0 {
                    let id = lot[at];
                    let face = hgt[at] - hit as f32 >= 1.0 * SCALE;
                    if face {
                        let z = (hit as f32 * INV_S).round() as i32;
                        let lx = (x as f32 * INV_S).floor() as i32;
                        let lit = hash(id.wrapping_mul(31).wrapping_add(lx), z * 7 + 3);
                        let on = ((lx + (id & 1)) % 2 == 0) && lit > 0.5 - 0.2 * sq[at];
                        cr = 0.03;
                        cg = 0.03;
                        cb = 0.035;
                        ink = 0.45;
                        if on {
                            let b = (0.42 + 0.4 * hash(lx * 3 + id, z)) * dim;
                            let cool = hash(id, 9) > 0.55;
                            cr += b * if cool { 0.84 } else { 1.0 };
                            cg += b * if cool { 0.88 } else { 0.84 };
                            cb += b * if cool { 1.0 } else { 0.6 };
                            ink = 0.7 + 0.3 * sq[at];
                            if hash(lx + id.wrapping_mul(5), z * 13) > 0.9 {
                                blink[k] = 1;
                            }
                        }
                    } else {
                        let tone = (0.17 + 0.15 * hash(id, 4)) * dim * (0.8 + 0.2 * (hgt[at] / (3.0 * SCALE)).min(1.0));
                        cr = tone;
                        cg = tone;
                        cb = tone * 1.06;
                        ink = 0.42 + 0.18 * hash(id, 5);
                        if hash(id, 11) > 0.88 && hash(x as i32, y as i32 + id) > 0.8 {
                            cr = 0.8 * dim;
                            cg = 0.8 * dim;
                            cb = 0.86 * dim;
                            ink = 1.0;
                        }
                    }
                } else if key[k] < 0.08 && edge[k] > -ring && edge[k] < 0.4 {
                    let lamp = if (g_u[k] + g_v[k]).rem_euclid(4.0) < 1.2 { 1.0 } else { 0.0 };
                    let b = 0.55 + 0.45 * lamp;
                    cr = b * 0.92;
                    cg = b * 0.94;
                    cb = b;
                    ink = 0.8 + 0.2 * lamp;
                    floor = 0.3;
                } else if key[k] < 0.08 && edge[k] >= 0.4 && edge[k] < canal {
                    cr = 0.008;
                    cg = 0.01;
                    cb = 0.014;
                    water[k] = 0.12 + 0.8 * (-(edge[k] - 0.4) / 1.6).exp();
                    if edge[k] > canal - 0.9 && hash((g_u[k] / 3.0).round() as i32, (g_v[k] / 3.0).round() as i32) > 0.5 {
                        cr = 0.7;
                        cg = 0.52;
                        cb = 0.3;
                    }
                } else if key[k] > 0.08 {
                    let kk = key[k];
                    let (p, l) = route(g_u[k], g_v[k]);
                    r_p[k] = p;
                    r_l[k] = l;
                    road[k] = kk;
                    let kerb = smooth(0.95, 0.55, kk);
                    let lamp = kerb * if p.rem_euclid(4.0) < 1.4 { 1.0 } else { 0.55 };
                    let b = (0.4 + 0.6 * lamp) * smooth(0.08, 0.45, kk);
                    cr = b;
                    cg = b * 0.66;
                    cb = b * 0.32;
                    floor = 0.55 * smooth(0.1, 0.5, kk);
                } else {
                    let u = g_u[k];
                    let v = g_v[k];
                    let fu = u.rem_euclid(blk);
                    let fv = v.rem_euclid(blk);
                    let street = fu < st || fv < st;
                    let base = (if street { 0.05 } else { 0.02 }) * dim;
                    cr = base;
                    cg = base;
                    cb = base * 1.1;
                    ink = 0.5;
                    if fu < st && fv < st && hash((u / blk).floor() as i32, (v / blk).floor() as i32) > 0.3 {
                        cr = 0.8 * dim;
                        cg = 0.6 * dim;
                        cb = 0.34 * dim;
                        ink = 1.0;
                    }
                }
                cr += warm * 0.9;
                cg += warm * 0.6;
                cb += warm * 0.3;
                if warm > 0.02 {
                    ink = (ink + warm * 2.0).min(1.0);
                }
                cr = cr * (1.0 - 0.6 * far) + 0.025 * far;
                cg = cg * (1.0 - 0.6 * far) + 0.025 * far;
                cb = cb * (1.0 - 0.6 * far) + 0.03 * far;
                base_r[k] = cr;
                base_g[k] = cg;
                base_b[k] = cb;
                floors[k] = floor * (0.6 + 0.4 * s);
                inks[k] = ink * (1.0 - 0.3 * far);
            }
        }

        let mut mist = vec![0.0f32; MW * H];
        for y in 0..H {
            let ly = (y as f32 + 0.5) * INV_S;
            for x in 0..MW {
                let n = fbm_p(x as f32 * 0.016, ly * 0.055, 4, MW as f32 * 0.016);
                let band = (0.5 + 0.5 * (ly * 0.09 + 0.6).sin()) * (0.45 + 0.55 * smooth(10.0, 60.0, ly));
                mist[y * MW + x] = smooth(0.45, 0.75, n) * band;
            }
        }

        let mut road_active = vec![0u8; N];
        let mut road_dir_pos = vec![0u8; N];
        let mut road_p_off = vec![0.0f32; N];
        let mut road_sp = vec![0.0f32; N];
        let mut road_w = vec![0.0f32; N];
        let mut blink_phase = vec![0.0f32; N];
        let mut mist_w = vec![0.0f32; N];
        let mut mist_lit = vec![0.0f32; N];

        for y in 0..H {
            for x in 0..W {
                let k = y * W + x;
                let rd = road[k];
                if rd > 0.3 {
                    road_active[k] = 1;
                    let l = r_l[k];
                    let dir_pos = l > 0.0;
                    road_dir_pos[k] = if dir_pos { 1 } else { 0 };
                    let dir_i = if dir_pos { 1i32 } else { -1i32 };
                    let lane = (l.abs() / 1.3).floor() as i32;
                    let off = hash(lane, dir_i + 5) * 40.0;
                    road_p_off[k] = r_p[k] + off;
                    road_sp[k] = 7.0 + 3.0 * hash(lane, dir_i + 9);
                    road_w[k] = smooth(0.3, 0.75, rd);
                }
                blink_phase[k] = x as f32 * INV_S * 1.7 + y as f32 * INV_S * 0.9;
                mist_w[k] = 0.36 - 0.18 * rd;
                mist_lit[k] = 0.2 + glow[k] * 0.6;
            }
        }

        Self {
            lut: PaletteLut::new(&PALETTE),
            g_u,
            g_v,
            base_r,
            base_g,
            base_b,
            floors,
            inks,
            road_active,
            road_dir_pos,
            road_p_off,
            road_sp,
            road_w,
            water,
            blink,
            blink_phase,
            mist,
            mist_w,
            mist_lit,
        }
    }

    pub fn render(&mut self, t: f32, cells: &mut [u8]) {
        let drift = t * 2.2;
        let mut mist_ix = [0usize; W];
        let mut mist_ix1 = [0usize; W];
        let mut mist_fx = [0.0f32; W];
        for x in 0..W {
            let sx = (x as f32 + 0.5) * INV_S + drift;
            let fl = sx.floor();
            let ix = (fl as isize).rem_euclid(MW as isize) as usize;
            mist_ix[x] = ix;
            mist_ix1[x] = (ix + 1) % MW;
            mist_fx[x] = sx - fl;
        }
        let t07 = t * 0.7;
        let t03 = t * 0.3;
        let t08 = t * 0.8;

        for y in 0..H {
            let mist_row = y * MW;
            let bayer_row = (y & 3) << 2;
            for x in 0..W {
                let k = y * W + x;
                unsafe {
                    let mut cr = *self.base_r.get_unchecked(k);
                    let mut cg = *self.base_g.get_unchecked(k);
                    let mut cb = *self.base_b.get_unchecked(k);
                    let mut floor = *self.floors.get_unchecked(k);
                    let mut ink = *self.inks.get_unchecked(k);

                    if *self.road_active.get_unchecked(k) != 0 {
                        let dir_pos = *self.road_dir_pos.get_unchecked(k) != 0;
                        let dir = if dir_pos { 1.0f32 } else { -1.0f32 };
                        let ph = (*self.road_p_off.get_unchecked(k) - dir * t * *self.road_sp.get_unchecked(k)).rem_euclid(13.0);
                        if ph < 7.0 {
                            let a = if dir_pos { ph * (1.0 / 7.0) } else { 1.0 - ph * (1.0 / 7.0) };
                            let b = (a * a * 1.3).min(1.0) * *self.road_w.get_unchecked(k);
                            if dir_pos {
                                cr += (1.0 - cr) * b;
                                cg += (0.97 - cg) * b;
                                cb += (0.9 - cb) * b;
                            } else {
                                cr += (1.0 - cr) * b;
                                cg += (0.34 - cg) * b;
                                cb += (0.2 - cb) * b;
                            }
                        }
                    }
                    let wat = *self.water.get_unchecked(k);
                    if wat > 0.0 {
                        let w = noise2(*self.g_u.get_unchecked(k) * 0.45 + t03, *self.g_v.get_unchecked(k) * 1.2 - t08);
                        let sh = smooth(0.58, 0.85, w) * wat * 0.75;
                        cr += sh * 0.9;
                        cg += sh * 0.88;
                        cb += sh * 0.84;
                    }
                    if *self.blink.get_unchecked(k) != 0 {
                        let on = if fast_sin(t07 + *self.blink_phase.get_unchecked(k)) > -0.2 { 1.0 } else { 0.15 };
                        cr *= on;
                        cg *= on;
                        cb *= on;
                    }
                    let ix = *mist_ix.get_unchecked(x);
                    let ix1 = *mist_ix1.get_unchecked(x);
                    let fx = *mist_fx.get_unchecked(x);
                    let m0 = *self.mist.get_unchecked(mist_row + ix);
                    let m1 = *self.mist.get_unchecked(mist_row + ix1);
                    let m = (m0 + (m1 - m0) * fx) * *self.mist_w.get_unchecked(k);
                    if m > 0.005 {
                        let lit = *self.mist_lit.get_unchecked(k);
                        cr = cr * (1.0 - m) + m * (lit + 0.1);
                        cg = cg * (1.0 - m) + m * (lit * 0.85 + 0.1);
                        cb = cb * (1.0 - m) + m * (lit * 0.7 + 0.11);
                        floor += m * 0.3;
                        ink += (0.6 - ink) * m * 1.5;
                    }

                    let peak = cr.max(cg).max(cb).max(1e-4);
                    let level = clamp01(floor + (1.0 - floor) * fast_pow085(peak) * 0.95);
                    let step = ((level * 3.0 + *BAYER.get_unchecked(bayer_row | (x & 3))).round() as i32)
                        .clamp(0, 3) as usize;
                    let out_off = k * 4;
                    if step == 0 {
                        *cells.get_unchecked_mut(out_off) = 255;
                        *cells.get_unchecked_mut(out_off + 1) = 0;
                        *cells.get_unchecked_mut(out_off + 2) = 0;
                        *cells.get_unchecked_mut(out_off + 3) = 0;
                    } else {
                        let want = ((level + 0.06) / *COVER.get_unchecked(step)).min(1.0);
                        let s = ((0.3 + 0.7 * want) / peak) * ink;
                        let [pr, pg, pb] = self.lut.nearest_rgb(cr * s, cg * s, cb * s);
                        *cells.get_unchecked_mut(out_off) = (step - 1) as u8;
                        *cells.get_unchecked_mut(out_off + 1) = pr;
                        *cells.get_unchecked_mut(out_off + 2) = pg;
                        *cells.get_unchecked_mut(out_off + 3) = pb;
                    }
                }
            }
        }
    }
}
