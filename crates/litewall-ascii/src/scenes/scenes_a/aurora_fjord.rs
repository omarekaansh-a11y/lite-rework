use super::common::{
    clamp01, fast_exp_neg, fast_pow085, fast_sin, fbm, hash, mix, noise, noise2, smooth,
    PaletteLut, H, INV_S, N, SCALE, W,
};

const PALETTE: [[u8; 3]; 43] = [
    [0x0b, 0x13, 0x22], [0x10, 0x1b, 0x30], [0x16, 0x24, 0x3f], [0x1e, 0x30, 0x50], [0x2a, 0x3f, 0x63],
    [0x0e, 0x3a, 0x33], [0x11, 0x57, 0x3f], [0x16, 0x7a, 0x4c], [0x22, 0xa0, 0x5c], [0x3c, 0xcb, 0x73], [0x7c, 0xf0, 0xa0], [0xc8, 0xff, 0xdc],
    [0x0f, 0x5f, 0x5c], [0x16, 0x87, 0x7f], [0x2c, 0xb5, 0xa6], [0x7f, 0xe6, 0xd6],
    [0x2a, 0x1f, 0x52], [0x43, 0x2b, 0x78], [0x6a, 0x3c, 0x9f], [0x95, 0x58, 0xc6], [0xc4, 0x8a, 0xe4], [0x36, 0x3a, 0x72], [0x4f, 0x55, 0x96], [0x1b, 0x4f, 0x63],
    [0x1a, 0x22, 0x36], [0x28, 0x33, 0x50], [0x3b, 0x4a, 0x6e], [0x56, 0x6a, 0x92], [0x7d, 0x91, 0xb8], [0xa9, 0xba, 0xd9], [0xd6, 0xe0, 0xf2], [0x9f, 0xc9, 0xcf],
    [0x0f, 0x1a, 0x1c], [0x17, 0x31, 0x28], [0x24, 0x49, 0x3a],
    [0x4a, 0x15, 0x17], [0x7c, 0x24, 0x20], [0xb2, 0x3a, 0x2a], [0xd6, 0x5a, 0xa8],
    [0xff, 0xd2, 0x7c], [0xff, 0xb0, 0x4a], [0xff, 0xf2, 0xc4],
    [0xee, 0xf3, 0xff],
];

const WL: usize = 93;
const AIR: u8 = 0;
const NEAR: u8 = 1;
const FAR: u8 = 2;
const SHORE: u8 = 3;
const WALL: u8 = 4;
const ROOF: u8 = 5;
const PANE: u8 = 6;
const TREE: u8 = 7;
const DOOR: u8 = 8;

const CAB: [usize; 2] = [142, 161];
const PANES: [[usize; 2]; 2] = [[145, 148], [156, 159]];
const DOOR_X: [usize; 2] = [150, 152];
const LAMPS: [(f32, f32); 2] = [(147.0, 1.0), (158.0, 0.8)];
const RAYS: usize = 800;

fn range(x: f32, peaks: &[(f32, f32, f32)], seed: f32, rough: f32) -> (f32, f32) {
    let mut m = -99.0f32;
    let mut px = 0.0f32;
    for &(cx, h, s) in peaks {
        let v = h - (x - cx).abs() * s;
        if v > m {
            m = v;
            px = cx;
        }
    }
    let j = rough * (fbm(x * 0.09, seed, 3) - 0.5) + rough * 0.45 * (noise(x * 0.45, seed + 5.0) - 0.5);
    (m + j * (m.max(0.0) / 6.0).min(1.0), px)
}

#[inline(always)]
fn shore_top(x: f32) -> f32 {
    62.0 - 2.2 * smooth(134.0, 140.0, x) * smooth(178.0, 168.0, x) - 0.6 * noise(x * 0.3, 2.0)
}

#[inline(always)]
fn ray_sample(arr: &[f32], u: f32) -> f32 {
    let s = u * 4.0;
    let i_raw = s.floor();
    let f = s - i_raw;
    let i = (i_raw as isize).rem_euclid(RAYS as isize) as usize;
    arr[i] + (arr[i + 1] - arr[i]) * f
}

pub struct AuroraFjord {
    lut: PaletteLut,
    mat: Vec<u8>,
    sr: Vec<f32>,
    sg: Vec<f32>,
    sb: Vec<f32>,
    rec: Vec<f32>,
    rim: Vec<f32>,
    lamp_land: Vec<f32>,
    haze: Vec<f32>,
    star: Vec<f32>,
    gap: [u8; H],
    eave: f32,
    base_a: [f32; W],
    tall_a: [f32; W],
    env_a: [f32; W],
    base_b: [f32; W],
    env_b: [f32; W],
    rays_a: Vec<f32>,
    rays_b: Vec<f32>,
    r_buf: Vec<f32>,
    g_buf: Vec<f32>,
    b_buf: Vec<f32>,
    light_x: [f32; W],
    base_a_static: [f32; W],
    env_a_w: [f32; W],
    env_b_w: [f32; W],
    y_ag: [f32; WL],
    y_smooth_8: [f32; WL],
    sky_r: Vec<f32>,
    sky_g: Vec<f32>,
    sky_b: Vec<f32>,
    star_freq: Vec<f32>,
    star_phase: Vec<f32>,
    star_amp: Vec<f32>,
    static_cells: Vec<u8>,
    is_static: Vec<u8>,
    w_deep: [f32; H],
    w_fade: [f32; H],
    lamp_w_glint: Vec<f32>,
}

impl AuroraFjord {
    pub fn new() -> Self {
        let left: [(f32, f32, f32); 4] = [(25.0, 38.0, 1.3), (6.0, 29.0, 0.9), (50.0, 25.0, 1.0), (72.0, 13.0, 0.6)];
        let right: [(f32, f32, f32); 4] = [(172.0, 30.0, 1.15), (194.0, 24.0, 0.85), (151.0, 16.0, 1.0), (212.0, 22.0, 0.6)];
        let distant: [(f32, f32, f32); 4] = [(100.0, 10.0, 0.5), (119.0, 12.0, 0.55), (86.0, 7.0, 0.45), (134.0, 8.0, 0.5)];

        let mut mat = vec![AIR; N];
        let mut sr = vec![0.0f32; N];
        let mut sg = vec![0.0f32; N];
        let mut sb = vec![0.0f32; N];
        let mut rec = vec![0.0f32; N];
        let mut rim = vec![0.0f32; N];

        let mut near_top = [0.0f32; W];
        let mut far_top = [0.0f32; W];
        let mut peak_x = [0.0f32; W];
        for x in 0..W {
            let lx = (x as f32 + 0.5) * INV_S;
            let (hl, pl) = range(lx, &left, 3.1, 4.0);
            let (hr, pr) = range(lx, &right, 7.7, 4.0);
            let (hd, _) = range(lx, &distant, 11.3, 2.2);
            near_top[x] = 62.0 - hl.max(hr).max(0.0);
            peak_x[x] = if hl > hr { pl } else { pr };
            far_top[x] = 62.0 - hd.max(0.0);
        }

        let cab_base = 62.0 - 2.2;
        for r in 0..WL {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..W {
                let k = r * W + x;
                let lx = (x as f32 + 0.5) * INV_S;
                if y >= near_top[x] {
                    mat[k] = NEAR;
                    let px = peak_x[x];
                    let side = lx - px;
                    let depth = y - near_top[x];
                    let height = 62.0 - near_top[x];
                    let ridge = px + (depth + 1.0) * 0.6 * (noise(y * 0.1, px) - 0.5);
                    let inward = if px < 100.0 { 1.0 } else { -1.0 };
                    let face = smooth(-4.0, 4.0, (lx - ridge) * inward);
                    let u = lx - 0.5 + depth * 0.45 * if side > 0.0 { 1.0 } else if side < 0.0 { -1.0 } else { 1.0 };
                    let rib = |v: f32| fbm(v * 0.13, px * 0.37, 3);
                    let grad = (rib(u + 1.0) - rib(u - 1.0)) * 7.0 * inward;
                    let reach = 3.0 + height * (0.62 + 0.42 * rib(u + 40.0));
                    let streak = smooth(0.56, 0.64, fbm(u * 0.32, y * 0.035 + px, 3)) * smooth(1.0, 5.0, depth);
                    let cx = lx - 152.0;
                    let wood = 62.0 - 18.5 + 9.0 * (cx / 19.0) * (cx / 19.0) + 1.5 * (noise(lx * 0.7, 9.0) - 0.5)
                        - 2.6 * hash(x as i32, 77) * if (x & 1) != 0 { 1.0 } else { 0.3 };
                    let snow = smooth(reach + 1.6, reach - 1.6, depth) * (1.0 - smooth(59.0, 61.5, y)) * (1.0 - 0.5 * streak);
                    let lit = clamp01(0.35 + 0.55 * face + grad * 0.5);
                    let rv = 0.75 + 0.5 * fbm(lx * 0.4, y * 0.4, 2);
                    let rr = (0.05 + 0.03 * lit) * rv;
                    let rg = (0.065 + 0.035 * lit) * rv;
                    let rb = (0.11 + 0.05 * lit) * rv;
                    let s = 0.34 + 0.66 * lit.powf(1.5);
                    sr[k] = mix(rr, 0.62 * s + 0.04, snow);
                    sg[k] = mix(rg, 0.7 * s + 0.05, snow);
                    sb[k] = mix(rb, 0.86 * s + 0.09, snow);
                    rec[k] = snow * (0.25 + 0.75 * lit) + 0.06;
                    rim[k] = smooth(2.2, 0.3, depth) * 0.5;
                    if y > wood && cx > -14.0 - 2.0 * hash(r as i32, 3) && cx < 13.0 + 2.0 * hash(r as i32, 4) {
                        mat[k] = TREE;
                        let h = hash((x * 13 + r) as i32, 5);
                        sr[k] = 0.02 + 0.03 * h;
                        sg[k] = 0.045 + 0.045 * h;
                        sb[k] = 0.06 + 0.04 * h;
                        rec[k] = 0.05;
                        rim[k] = smooth(wood + 1.6, wood + 0.2, y) * (0.7 + 0.3 * h);
                    }
                } else if y >= far_top[x] {
                    mat[k] = FAR;
                    let depth = y - far_top[x];
                    let snow = smooth(0.5, 0.62, fbm(lx * 0.18, y * 0.25, 3) * 0.6 + (1.0 - depth / 7.0) * 0.55);
                    let lit = 0.5 + 0.3 * (noise(lx * 0.25, y * 0.1) - 0.5);
                    sr[k] = mix(0.075, 0.22 * lit + 0.12, snow);
                    sg[k] = mix(0.1, 0.27 * lit + 0.15, snow);
                    sb[k] = mix(0.17, 0.36 * lit + 0.24, snow);
                    rec[k] = 0.2 + 0.3 * snow;
                }
                if lx > 132.0 && lx < 180.0 && y >= shore_top(lx) {
                    mat[k] = SHORE;
                    let f = 0.6 + 0.3 * fbm(lx * 0.3, y * 0.5, 2);
                    sr[k] = 0.26 * f;
                    sg[k] = 0.3 * f;
                    sb[k] = 0.42 * f;
                    rec[k] = 0.4;
                    rim[k] = 0.0;
                }
            }
        }

        let spruce = |mat: &mut [u8], sr: &mut [f32], sg: &mut [f32], sb: &mut [f32], rec: &mut [f32], rim: &mut [f32], tx: f32, th: f32, tw: f32, tb: f32, check_solid: bool, check_cabin: bool| {
            let r0 = (((tb - th) * SCALE).floor() as isize).max(0) as usize;
            for r in r0..WL {
                let y = (r as f32 + 0.5) * INV_S;
                let dy = y - (tb - th);
                if dy < 0.0 || y >= tb + 0.5 {
                    continue;
                }
                let tier = (dy + th * 0.3) / 1.8;
                let w = (dy / th) * tw * (0.7 + 0.45 * (tier - tier.floor())) + 0.35;
                let x0 = (((tx - tw - 1.0) * SCALE).floor() as isize).max(0) as usize;
                let x1 = (((tx + tw + 1.0) * SCALE).ceil() as isize).min((W - 1) as isize) as usize;
                for x in x0..=x1 {
                    let k = r * W + x;
                    let ex = (x as f32 + 0.5) * INV_S - tx;
                    let m = mat[k];
                    let blocked = if check_solid {
                        m == WALL || m == ROOF || m == PANE || m == DOOR || m == SHORE
                    } else if check_cabin {
                        m == WALL || m == ROOF || m == PANE || m == DOOR
                    } else {
                        false
                    };
                    if ex.abs() > w || blocked {
                        continue;
                    }
                    mat[k] = TREE;
                    let h = hash((x * 13 + r) as i32, 5);
                    let s = if ex < 0.0 { 0.7 } else { 0.3 };
                    sr[k] = 0.02 + 0.03 * s * h;
                    sg[k] = 0.04 + 0.05 * s;
                    sb[k] = 0.055 + 0.045 * s;
                    rec[k] = 0.05;
                    let side_rim = if ex < 0.0 && ex < -w + 1.0 { 0.45 * smooth(th, 0.0, dy) } else { 0.0 };
                    rim[k] = smooth(1.6, 0.2, dy).max(side_rim);
                }
            }
        };

        let mut x = -1.0f32;
        while x < 202.0 {
            let h = hash((x * 7.0).floor() as i32, 21);
            let open = smooth(96.0, 80.0, x) + smooth(122.0, 136.0, x);
            let on_shelf = x > 132.0 && x < 180.0;
            if open > 0.05 && !(x > 136.0 && x < 166.0) {
                let th = (3.2
                    + hash((x * 3.0).floor() as i32, 5) * 3.0
                    + if hash((x * 5.0).floor() as i32, 8) > 0.7 { 2.4 } else { 0.0 })
                    * open.min(1.0)
                    * if on_shelf { 0.7 } else { 1.0 };
                if th > 1.5 {
                    spruce(
                        &mut mat, &mut sr, &mut sg, &mut sb, &mut rec, &mut rim,
                        x + hash(x.floor() as i32, 2),
                        th,
                        1.0 + hash(x.floor() as i32, 4) * 0.6,
                        if on_shelf { shore_top(x) - 0.4 } else { 62.3 },
                        on_shelf,
                        false,
                    );
                }
            }
            x += 2.0 + 2.2 * h;
        }

        let eave = cab_base - 7.0;
        let roof_top = eave - 8.0;
        let chim = CAB[1] - 5;
        let chim_top = eave - 8.5;
        let cab_x0 = ((CAB[0] as f32 - 3.0) * SCALE).floor() as usize;
        let cab_x1 = ((CAB[1] as f32 + 4.0) * SCALE).ceil() as usize;
        for r in 0..WL {
            let y = (r as f32 + 0.5) * INV_S;
            for x in cab_x0..=cab_x1 {
                let k = r * W + x;
                let lx = (x as f32 + 0.5) * INV_S;
                let cx = (CAB[0] + CAB[1] + 1) as f32 / 2.0;
                if lx >= CAB[0] as f32 && lx <= CAB[1] as f32 + 1.0 && y >= eave && y < cab_base + 0.5 {
                    mat[k] = WALL;
                    let boards = if (y.floor() as i32 & 1) != 0 { 0.82 } else { 1.0 };
                    let s = (0.5 + 0.5 * ((CAB[1] as f32 + 0.5 - lx) / (CAB[1] - CAB[0]) as f32)) * boards;
                    sr[k] = 0.7 * s;
                    sg[k] = 0.14 * s;
                    sb[k] = 0.11 * s;
                    rim[k] = 0.0;
                    for &[a, b] in &PANES {
                        if lx >= a as f32 && lx <= (b + 1) as f32 && y >= eave + 1.5 && y < cab_base - 2.0 {
                            mat[k] = PANE;
                        }
                    }
                    if lx >= DOOR_X[0] as f32 && lx <= (DOOR_X[1] + 1) as f32 && y >= eave + 1.5 {
                        mat[k] = DOOR;
                        sr[k] = 0.16;
                        sg[k] = 0.06;
                        sb[k] = 0.05;
                    }
                }
                let half = 12.5 - (eave - y) * 1.45;
                if y >= roof_top && y < eave && (lx - cx).abs() <= half {
                    mat[k] = ROOF;
                    let snowy = y < eave - 1.0;
                    let s = 0.78 + 0.22 * ((cx - lx) / 12.0);
                    if snowy {
                        sr[k] = 0.78 * s;
                        sg[k] = 0.84 * s;
                        sb[k] = 0.96 * s;
                    } else {
                        sr[k] = 0.12;
                        sg[k] = 0.05;
                        sb[k] = 0.06;
                    }
                    rec[k] = if snowy { 0.5 } else { 0.0 };
                    rim[k] = 0.0;
                }
                if lx >= chim as f32 && lx <= (chim + 2) as f32 && y >= chim_top && y < eave - 4.0 {
                    mat[k] = WALL;
                    let s = if lx < (chim + 1) as f32 { 1.0 } else { 0.55 };
                    sr[k] = 0.2 * s;
                    sg[k] = 0.21 * s;
                    sb[k] = 0.27 * s;
                    rim[k] = 0.0;
                }
            }
        }

        for &(tx, th) in &[(134.0, 7.0), (137.8, 10.0), (166.5, 9.0), (170.0, 6.0), (174.5, 8.0)] {
            spruce(&mut mat, &mut sr, &mut sg, &mut sb, &mut rec, &mut rim, tx, th, 2.2, shore_top(tx) + 0.5, false, true);
        }

        let mut lamp_land = vec![0.0f32; WL * W];
        for r in 0..WL {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..W {
                let k = r * W + x;
                let m = mat[k];
                if m == PANE || m == WALL || m == ROOF || m == DOOR {
                    continue;
                }
                let mut g = 0.0;
                let px = (x as f32 + 0.5) * INV_S;
                for &(lx, s) in &LAMPS {
                    let wx = px - lx;
                    let wy = y - (cab_base - 2.5);
                    let d = (wx * wx * 0.6 + wy * wy * 2.2).sqrt();
                    g += s * (-d / 5.5).exp() * 0.6;
                }
                let mult = if m == AIR {
                    0.3
                } else if m == TREE {
                    0.4
                } else {
                    0.75 + 0.5 * hash(x as i32, (r + 31) as i32)
                };
                lamp_land[k] = g * mult;
            }
        }

        let mut haze = vec![0.0f32; WL * W];
        for k in 0..(WL * W) {
            haze[k] = fbm(
                ((k % W) as f32 + 0.5) * INV_S * 0.04,
                ((k / W) as f32 + 0.5) * INV_S * 0.07,
                3,
            );
        }
        let mut star = vec![0.0f32; WL * W];
        for k in 0..(WL * W) {
            let h = hash((k % W) as i32, (k / W + 101) as i32);
            if h > 0.986 {
                star[k] = 0.35 + (h - 0.986) * 45.0;
            }
        }
        let mut gap = [0u8; H];
        for r in WL..H {
            gap[r] = if hash(r as i32, 404) < 0.3 { 1 } else { 0 };
        }

        let lut = PaletteLut::new(&PALETTE);
        let mut base_a_static = [0.0f32; W];
        let mut env_a_w = [0.0f32; W];
        let mut env_b_w = [0.0f32; W];
        for x in 0..W {
            let lx = (x as f32 + 0.5) * INV_S;
            let u = lx / 200.0;
            base_a_static[x] = 5.0
                + 40.0 * ((u / 0.6).min(1.0) * core::f32::consts::FRAC_PI_2).sin().powf(1.5)
                - 13.0 * smooth(0.6, 0.95, u);
            env_a_w[x] = smooth(0.0, 0.2, u) * smooth(0.98, 0.72, u);
            env_b_w[x] = smooth(0.45, 0.7, u) * smooth(1.05, 0.85, u);
        }

        let mut y_ag = [0.0f32; WL];
        let mut y_smooth_8 = [0.0f32; WL];
        for r in 0..WL {
            let y = (r as f32 + 0.5) * INV_S;
            y_ag[r] = (-(62.0 - y) / 10.0).exp();
            y_smooth_8[r] = smooth(0.0, 8.0, y);
        }

        let mut w_deep = [1.0f32; H];
        let mut w_fade = [1.0f32; H];
        for r in WL..H {
            let y = (r as f32 + 0.5) * INV_S;
            let dw = y - 62.0;
            w_deep[r] = mix(1.0, 0.45, dw / 38.0);
            w_fade[r] = smooth(103.0, 88.0, y);
        }

        let mut sky_r = vec![0.0f32; WL * W];
        let mut sky_g = vec![0.0f32; WL * W];
        let mut sky_b = vec![0.0f32; WL * W];
        let mut star_freq = vec![0.0f32; WL * W];
        let mut star_phase = vec![0.0f32; WL * W];
        let mut star_amp = vec![0.0f32; WL * W];
        let mut r_buf = vec![0.0f32; WL * W];
        let mut g_buf = vec![0.0f32; WL * W];
        let mut b_buf = vec![0.0f32; WL * W];
        let mut static_cells = vec![255u8; N * 4];
        let mut is_static = vec![0u8; N];

        for r in 0..WL {
            let y = (r as f32 + 0.5) * INV_S;
            let v = y / 62.0;
            let v2 = v * v;
            for x in 0..W {
                let k = r * W + x;
                let lx = (x as f32 + 0.5) * INV_S;
                let hz = 0.85 + 0.3 * haze[k];
                sky_r[k] = (0.025 + 0.03 * v2) * hz;
                sky_g[k] = (0.04 + 0.07 * v2) * hz;
                sky_b[k] = (0.1 + 0.11 * v2) * hz;
                let st = star[k];
                if st > 0.0 {
                    star_freq[k] = 1.3 + 3.0 * hash(x as i32, r as i32);
                    star_phase[k] = 6.28 * hash(r as i32, x as i32);
                    star_amp[k] = st * smooth(60.0, 30.0, y);
                }
                let m = mat[k];
                if m != AIR
                    && rec[k] == 0.0
                    && rim[k] == 0.0
                    && m != PANE
                    && !(m == DOOR && lx >= DOOR_X[1] as f32 && y > eave + 1.0)
                    && lamp_land[k] == 0.0
                {
                    is_static[k] = 1;
                    let cr = sr[k];
                    let cg = sg[k];
                    let cb = sb[k];
                    r_buf[k] = cr;
                    g_buf[k] = cg;
                    b_buf[k] = cb;
                    let floor = if m == NEAR { 0.05 } else if m == TREE { 0.04 } else { 0.06 };
                    let peak = cr.max(cg).max(cb).max(1e-4);
                    let level = clamp01(floor + (1.0 - floor) * fast_pow085(peak) * 0.95);
                    lut.write_halftone(&mut static_cells, k, r, x, cr, cg, cb, level, peak);
                }
            }
        }

        let mut lamp_w_glint = vec![0.0f32; (H - WL) * W];
        for r in WL..H {
            let y = (r as f32 + 0.5) * INV_S;
            let dw = y - 62.0;
            if dw < 14.0 {
                let edw = (-dw / 8.0).exp();
                let lw = 1.0 + dw * 0.1;
                for x in 0..W {
                    let lx = (x as f32 + 0.5) * INV_S;
                    if lx > 138.0 && lx < 166.0 {
                        let mut sum = 0.0f32;
                        for &(llx, s) in &LAMPS {
                            let q = (lx - llx) / lw;
                            sum += (-q * q).exp() * edw * s * 1.6;
                        }
                        lamp_w_glint[(r - WL) * W + x] = sum;
                    }
                }
            }
        }

        Self {
            lut,
            mat,
            sr,
            sg,
            sb,
            rec,
            rim,
            lamp_land,
            haze,
            star,
            gap,
            eave,
            base_a: [0.0; W],
            tall_a: [0.0; W],
            env_a: [0.0; W],
            base_b: [0.0; W],
            env_b: [0.0; W],
            rays_a: vec![0.0; RAYS + 2],
            rays_b: vec![0.0; RAYS + 2],
            r_buf,
            g_buf,
            b_buf,
            light_x: [0.0; W],
            base_a_static,
            env_a_w,
            env_b_w,
            y_ag,
            y_smooth_8,
            sky_r,
            sky_g,
            sky_b,
            star_freq,
            star_phase,
            star_amp,
            static_cells,
            is_static,
            w_deep,
            w_fade,
            lamp_w_glint,
        }
    }

    pub fn render(&mut self, t: f32, cells: &mut [u8]) {
        cells.copy_from_slice(&self.static_cells);

        for x in 0..W {
            let lx = (x as f32 + 0.5) * INV_S;
            self.base_a[x] = self.base_a_static[x]
                + 2.6 * fast_sin(lx * 0.07 - t * 0.55)
                + 1.4 * fast_sin(lx * 0.17 + t * 0.9 + 1.3)
                + 2.2 * fast_sin(lx * 0.22 + t * 1.2)
                + 4.0 * (fbm(lx * 0.015 + t * 0.03, 4.2, 2) - 0.5);
            self.tall_a[x] = 11.0 + 8.0 * fbm(lx * 0.03 - t * 0.05, 1.7, 2);
            self.env_a[x] = self.env_a_w[x] * (0.4 + 0.8 * fbm(lx * 0.022 - t * 0.07, 8.8, 3));
            self.base_b[x] = 14.0
                + 4.0 * fast_sin(lx * 0.035 + t * 0.3 + 2.0)
                + 1.6 * fast_sin(lx * 0.11 - t * 0.7);
            self.env_b[x] = self.env_b_w[x] * (0.25 + 0.5 * fbm(lx * 0.03 + t * 0.05, 3.3, 2));
        }
        for i in 0..=(RAYS + 1) {
            let u = i as f32 / 4.0;
            self.rays_a[i] = 0.14 + fbm(u * 0.6 + t * 0.35, t * 0.12, 3).powf(2.4) * 2.5;
            self.rays_b[i] = 0.1 + fbm(u * 0.45 - t * 0.2, 5.0 + t * 0.1, 3).powf(2.2) * 2.0;
        }
        for x in 0..W {
            let mut s = 0.0;
            for d in (-36..=36).step_by(9) {
                let xx = (x as isize + d).clamp(0, (W - 1) as isize) as usize;
                s += self.env_a[xx] + 0.4 * self.env_b[xx];
            }
            self.light_x[x] = s * (1.0 / 9.0);
        }
        let flick = 0.92 + 0.05 * fast_sin(t * 2.3) + 0.03 * fast_sin(t * 7.1);

        for r in 0..WL {
            let y = (r as f32 + 0.5) * INV_S;
            let y_ag = self.y_ag[r];
            let ys8 = self.y_smooth_8[r];
            for x in 0..W {
                let k = r * W + x;
                if self.is_static[k] != 0 {
                    continue;
                }
                let lx = (x as f32 + 0.5) * INV_S;
                let m = self.mat[k];
                let (mut cr, mut cg, mut cb);
                if m == AIR {
                    cr = self.sky_r[k];
                    cg = self.sky_g[k];
                    cb = self.sky_b[k];
                    let mut a = 0.0f32;
                    let d = self.base_a[x] - y;
                    if d > -4.0 && d < 46.0 {
                        let bend = (self.base_a[(x + 1).min(W - 1)] - self.base_a[x.saturating_sub(1)]).abs();
                        let hc = self.tall_a[x];
                        let lean = ray_sample(&self.rays_a, lx + d * 0.22);
                        let prof = if d < 0.0 {
                            fast_exp_neg(d * d * 0.9)
                        } else {
                            (1.0 - fast_exp_neg((d + 0.4) * 1.1)) * fast_exp_neg(d / hc)
                        };
                        let band = if d < 0.0 {
                            fast_exp_neg(d * d)
                        } else {
                            fast_exp_neg(d * (1.0 / 3.0))
                        };
                        a = (prof * lean + 0.3 * band * (0.55 + 0.45 * lean.min(1.4)))
                            * self.env_a[x]
                            * (1.15 + 0.35 * bend);
                        let up = clamp01(d / (hc * 1.6));
                        let gk = 1.0 - smooth(0.0, 0.5, up);
                        let vk = smooth(0.4, 0.9, up);
                        let tk = 1.0 - gk - vk;
                        cr += a * (0.18 * gk + 0.06 * tk + 0.42 * vk);
                        cg += a * (1.0 * gk + 0.78 * tk + 0.16 * vk);
                        cb += a * (0.48 * gk + 0.7 * tk + 0.75 * vk);
                        let hem = fast_exp_neg((d + 0.6) * (d + 0.6) * 1.2)
                            * smooth(0.3, 0.8, a)
                            * 0.8
                            * (0.45 + 0.55 * lean.min(1.0));
                        cr += hem * 0.95;
                        cg *= 1.0 - 0.55 * (hem * 1.6).min(1.0);
                        cb += hem * 0.4;
                    }
                    let db = self.base_b[x] - y;
                    if db > -3.0 && db < 30.0 {
                        let prof = if db < 0.0 {
                            fast_exp_neg(db * db)
                        } else {
                            (1.0 - fast_exp_neg(db + 0.4)) * fast_exp_neg(db * (1.0 / 9.0))
                        };
                        let b = prof
                            * ray_sample(&self.rays_b, lx + db * 0.18)
                            * self.env_b[x]
                            * 0.85
                            * ys8;
                        let up = clamp01(db * (1.0 / 12.0));
                        cr += b * (0.1 + 0.4 * up);
                        cg += b * (0.75 - 0.5 * up);
                        cb += b * (0.7 + 0.2 * up);
                        a += b;
                    }
                    let below = y - self.base_a[x];
                    let gl = self.env_a[x]
                        * if below > 0.0 {
                            fast_exp_neg(below * (1.0 / 6.0)) * 0.1
                        } else {
                            fast_exp_neg(-below * (1.0 / 8.0)) * 0.18
                        };
                    cr += gl * 0.12;
                    cg += gl * 0.62;
                    cb += gl * 0.52;
                    let ag = y_ag * (0.1 + 0.16 * self.light_x[x]);
                    cg += ag * 0.7;
                    cb += ag * 0.75;
                    cr += ag * 0.2;
                    let amp = self.star_amp[k];
                    if amp > 0.0 {
                        let tw = 0.7 + 0.3 * fast_sin(t * self.star_freq[k] + self.star_phase[k]);
                        let s = amp * tw * clamp01(1.0 - a * 1.6);
                        cr = cr.max(s * 0.9);
                        cg = cg.max(s * 0.94);
                        cb = cb.max(s);
                    }
                } else {
                    cr = self.sr[k];
                    cg = self.sg[k];
                    cb = self.sb[k];
                    let l = self.light_x[x] * self.rec[k];
                    cr += l * 0.03;
                    cg += l * 0.14;
                    cb += l * 0.1;
                    let e = self.rim[k];
                    if e > 0.0 {
                        let q = e * if m == TREE { 0.2 + 0.45 * self.light_x[x] } else { 0.05 + 0.22 * self.light_x[x] };
                        cr += q * 0.25;
                        cg += q * 0.95;
                        cb += q * 0.7;
                    }
                    if m == PANE {
                        let f = flick + 0.04 * fast_sin(t * 5.3 + lx);
                        cr = f;
                        cg = 0.76 * f;
                        cb = 0.38 * f;
                    } else if m == DOOR && lx >= DOOR_X[1] as f32 && y > self.eave + 1.0 {
                        cr = 0.55 * flick;
                        cg = 0.36 * flick;
                        cb = 0.14 * flick;
                    }
                }
                let lg = self.lamp_land[k] * flick;
                if lg > 0.0 {
                    cr += lg;
                    cg += lg * 0.62;
                    cb += lg * 0.26;
                }
                self.r_buf[k] = cr;
                self.g_buf[k] = cg;
                self.b_buf[k] = cb;
                let floor = if m == AIR { 0.1 } else if m == NEAR { 0.05 } else if m == TREE { 0.04 } else { 0.06 };
                let peak = cr.max(cg).max(cb).max(1e-4);
                let level = clamp01(floor + (1.0 - floor) * fast_pow085(peak) * 0.95);
                self.lut.write_halftone(cells, k, r, x, cr, cg, cb, level, peak);
            }
        }

        let t005 = t * 0.05;
        let t035 = t * 0.35;
        let t16 = t * 1.6;
        let t02 = t * 0.2;
        let t15 = t * 1.5;

        for r in WL..H {
            let y = (r as f32 + 0.5) * INV_S;
            let dw = y - 62.0;
            let deep = self.w_deep[r];
            let fade = self.w_fade[r];
            let ry = (WL as isize - 1 - (r as isize - WL as isize) - (0.4 * SCALE * fast_sin(y * 0.9 + t * 0.6)).round() as isize).max(0) as usize;
            let r0 = ry.min(WL - 1) * W;
            let r1 = ry.saturating_sub(1).min(WL - 1) * W;
            let r2 = ry.saturating_sub(2).min(WL - 1) * W;
            let y055 = y * 0.55 - t035;
            let y13 = y * 1.3 + t16;
            let y14 = y * 1.4 - t15;
            let wob_amp = 0.5 + dw * 0.12;
            let has_gap = self.gap[r] != 0;
            let is_wl = r == WL;
            let in_lamp_y = dw < 14.0;
            for x in 0..W {
                let k = r * W + x;
                let lx = (x as f32 + 0.5) * INV_S;
                let wave = noise2(lx * 0.04 + t005, y055);
                let sx = (lx + wob_amp * fast_sin(y13 + wave * 4.0)) * SCALE - 0.5;
                let ix_raw = sx.floor();
                let fx = sx - ix_raw;
                let ix = (ix_raw as isize).clamp(0, (W - 2) as isize) as usize;
                let a0 = r0 + ix;
                let a1 = r1 + ix;
                let a2 = r2 + ix;
                let ms = self.mat[a0];
                let sky = ms == AIR;
                let mut kr = (if sky { 0.55 } else { 0.64 }) * (0.82 + 0.3 * wave) * deep;
                if sky && has_gap && wave < 0.45 {
                    kr *= 0.12;
                }
                if ms == PANE {
                    kr *= 0.4;
                } else if ms == WALL || ms == ROOF || ms == DOOR {
                    kr *= 0.7;
                }
                let gx = 1.0 - fx;
                unsafe {
                    let mut cr = ((*self.r_buf.get_unchecked(a0) * gx + *self.r_buf.get_unchecked(a0 + 1) * fx) * 0.5
                        + (*self.r_buf.get_unchecked(a1) * gx + *self.r_buf.get_unchecked(a1 + 1) * fx) * 0.3
                        + (*self.r_buf.get_unchecked(a2) * gx + *self.r_buf.get_unchecked(a2 + 1) * fx) * 0.2)
                        * kr;
                    let mut cg = ((*self.g_buf.get_unchecked(a0) * gx + *self.g_buf.get_unchecked(a0 + 1) * fx) * 0.5
                        + (*self.g_buf.get_unchecked(a1) * gx + *self.g_buf.get_unchecked(a1 + 1) * fx) * 0.3
                        + (*self.g_buf.get_unchecked(a2) * gx + *self.g_buf.get_unchecked(a2 + 1) * fx) * 0.2)
                        * kr;
                    let mut cb = ((*self.b_buf.get_unchecked(a0) * gx + *self.b_buf.get_unchecked(a0 + 1) * fx) * 0.5
                        + (*self.b_buf.get_unchecked(a1) * gx + *self.b_buf.get_unchecked(a1 + 1) * fx) * 0.3
                        + (*self.b_buf.get_unchecked(a2) * gx + *self.b_buf.get_unchecked(a2 + 1) * fx) * 0.2)
                        * kr;
                    if ms != WALL && ms != DOOR {
                        cr += 0.02;
                        cg += 0.035;
                        cb += 0.065;
                    }
                    if is_wl {
                        let e = 0.3 * (0.3 + 0.7 * smooth(0.25, 0.75, noise2(lx * 0.3, t * 0.4)));
                        cr += e * 0.6;
                        cg += e * 0.85;
                        cb += e;
                    }
                    if in_lamp_y && lx > 138.0 && lx < 166.0 {
                        let gl_b = *self.lamp_w_glint.get_unchecked((r - WL) * W + x);
                        if gl_b > 0.0 {
                            let rip = noise2(lx * 0.5 - t02, y14);
                            let g = gl_b * smooth(0.3, 0.65, rip) * flick;
                            cr += g;
                            cg += g * 0.68;
                            cb += g * 0.28;
                        }
                    }
                    let floor = if sky { 0.07 * deep } else { 0.03 };
                    let peak = cr.max(cg).max(cb).max(1e-4);
                    let level = clamp01(floor + (1.0 - floor) * fast_pow085(peak) * 0.95) * fade;
                    self.lut.write_halftone(cells, k, r, x, cr, cg, cb, level, peak);
                }
            }
        }
    }
}
