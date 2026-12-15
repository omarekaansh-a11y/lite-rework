use std::collections::HashMap;
use std::time::Instant;
use windows::core::PCWSTR;
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::{
    AddFontMemResourceEx, CreateCompatibleDC, CreateDIBSection, CreateFontW, DeleteDC,
    DeleteObject, DrawTextW, FillRect, GetStockObject, SelectObject, SetBkMode, SetTextColor,
    BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLACK_BRUSH, CLEARTYPE_QUALITY, DEFAULT_CHARSET,
    DIB_RGB_COLORS, DT_CALCRECT, DT_CENTER, DT_NOCLIP, DT_SINGLELINE, DT_VCENTER,
    FONT_CLIP_PRECISION, FONT_OUTPUT_PRECISION, HBITMAP, HFONT, TRANSPARENT,
};
use windows::Win32::System::SystemInformation::GetLocalTime;

use crate::themes::ThemeInfo;
use crate::weather::{WeatherFetcher, WeatherIcon, WeatherState};

static DOTO_TTF: &[u8] = include_bytes!("../assets/Doto.ttf");

#[derive(Clone)]
struct GlyphMask {
    w: usize,
    h: usize,
    alpha: Vec<u8>,
}

struct FontAtlas {
    glyphs: Vec<GlyphMask>,
}

struct DotoFontSet {
    _font_handle: windows::Win32::Foundation::HANDLE,
    cache: HashMap<(char, i32, i32), GlyphMask>,
}

impl DotoFontSet {
    fn new() -> Self {
        let mut num_fonts: u32 = 0;
        let handle = unsafe {
            AddFontMemResourceEx(
                DOTO_TTF.as_ptr() as *const _,
                DOTO_TTF.len() as u32,
                Some(std::ptr::null()),
                &mut num_fonts,
            )
        };
        Self {
            _font_handle: handle,
            cache: HashMap::new(),
        }
    }

    fn glyph(&mut self, ch: char, px_height: i32, weight: i32) -> &GlyphMask {
        let key = (ch, px_height, weight);
        self.cache
            .entry(key)
            .or_insert_with(|| rasterize_gdi_char("Doto", ch, px_height, weight))
    }
}

fn rasterize_gdi_char(face: &str, ch: char, px_height: i32, weight: i32) -> GlyphMask {
    unsafe {
        let hdc = CreateCompatibleDC(None);
        let mut face_buf = [0u16; 32];
        for (i, u) in face.encode_utf16().take(31).enumerate() {
            face_buf[i] = u;
        }
        let hfont: HFONT = CreateFontW(
            -px_height,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            FONT_OUTPUT_PRECISION(0),
            FONT_CLIP_PRECISION(0),
            CLEARTYPE_QUALITY,
            0,
            PCWSTR(face_buf.as_ptr()),
        );
        let old_font = SelectObject(hdc, hfont.into());
        let mut text = [0u16; 2];
        let len = ch.encode_utf16(&mut text).len();

        let mut rc = RECT {
            left: 0,
            top: 0,
            right: px_height * 2,
            bottom: px_height * 2,
        };
        let _ = DrawTextW(hdc, &mut text[..len], &mut rc, DT_CALCRECT | DT_SINGLELINE | DT_NOCLIP);
        let w = (rc.right - rc.left).max(1) as usize;
        let h = (rc.bottom - rc.top).max(px_height).max(1) as usize;

        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w as i32,
                biHeight: -(h as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let hbmp: HBITMAP =
            CreateDIBSection(Some(hdc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0).unwrap_or_default();
        let mut alpha = vec![0u8; w * h];
        if !hbmp.is_invalid() && !bits.is_null() {
            let old_bmp = SelectObject(hdc, hbmp.into());
            let fill_rc = RECT {
                left: 0,
                top: 0,
                right: w as i32,
                bottom: h as i32,
            };
            let _ = FillRect(hdc, &fill_rc, windows::Win32::Graphics::Gdi::HBRUSH(GetStockObject(BLACK_BRUSH).0));
            SetBkMode(hdc, TRANSPARENT);
            SetTextColor(hdc, windows::Win32::Foundation::COLORREF(0x00FF_FFFF));
            let mut draw_rc = fill_rc;
            let _ = DrawTextW(
                hdc,
                &mut text[..len],
                &mut draw_rc,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOCLIP,
            );
            let px = std::slice::from_raw_parts(bits as *const u8, w * h * 4);
            for i in 0..(w * h) {
                let b = px[i * 4] as u16;
                let g = px[i * 4 + 1] as u16;
                let r = px[i * 4 + 2] as u16;
                alpha[i] = ((r + g + b) / 3) as u8;
            }
            SelectObject(hdc, old_bmp);
            let _ = DeleteObject(hbmp.into());
        }
        SelectObject(hdc, old_font);
        let _ = DeleteObject(hfont.into());
        let _ = DeleteDC(hdc);
        GlyphMask { w, h, alpha }
    }
}

fn rasterize_circle_glyph(cw: usize, ch: usize, radius_ratio: f32) -> GlyphMask {
    let mut alpha = vec![0u8; cw * ch];
    let cx = cw as f32 * 0.5;
    let cy = ch as f32 * 0.5;
    let r = (cw.min(ch) as f32) * radius_ratio;
    for y in 0..ch {
        for x in 0..cw {
            let dx = (x as f32 + 0.5) - cx;
            let dy = (y as f32 + 0.5) - cy;
            let d = (dx * dx + dy * dy).sqrt();
            let a = (r + 0.65 - d).clamp(0.0, 1.0);
            alpha[y * cw + x] = (a * 255.0).round() as u8;
        }
    }
    GlyphMask { w: cw, h: ch, alpha }
}

struct OdoSlot {
    prev: char,
    curr: char,
    changed_at: Instant,
}

impl OdoSlot {
    fn new(ch: char) -> Self {
        Self {
            prev: ch,
            curr: ch,
            changed_at: Instant::now() - std::time::Duration::from_secs(2),
        }
    }

    fn update(&mut self, next: char) {
        if self.curr != next {
            self.prev = self.curr;
            self.curr = next;
            self.changed_at = Instant::now();
        }
    }

    fn progress(&self) -> f32 {
        let dt = self.changed_at.elapsed().as_secs_f32();
        (dt / 0.52).clamp(0.0, 1.0)
    }
}

struct ScrimCache {
    theme_index: usize,
    width: usize,
    height: usize,
    x0: usize,
    x1: usize,
    y0: usize,
    y1: usize,
    alphas: Vec<u8>,
}

pub struct AsciiCompositor {
    width: usize,
    height: usize,
    bgra: Vec<u8>,
    fg_rgb: Vec<u8>,
    fg_alpha: Vec<u8>,
    bloom_1: Vec<u8>,
    bloom_2: Vec<u8>,
    bloom_3: Vec<u8>,
    doto: DotoFontSet,
    atlas_cache: HashMap<(u32, usize, usize), FontAtlas>,
    scrim_cache: Option<ScrimCache>,
    weather: WeatherFetcher,
    odo_slots: HashMap<String, Vec<OdoSlot>>,
}

impl AsciiCompositor {
    pub fn new(width: u32, height: u32) -> Self {
        let w = width.max(1) as usize;
        let h = height.max(1) as usize;
        let n = w * h;
        Self {
            width: w,
            height: h,
            bgra: vec![0; n * 4],
            fg_rgb: vec![0; n * 3],
            fg_alpha: vec![0; n],
            bloom_1: Vec::new(),
            bloom_2: Vec::new(),
            bloom_3: Vec::new(),
            doto: DotoFontSet::new(),
            atlas_cache: HashMap::new(),
            scrim_cache: None,
            weather: WeatherFetcher::new(),
            odo_slots: HashMap::new(),
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        let w = width.max(1) as usize;
        let h = height.max(1) as usize;
        if self.width == w && self.height == h {
            return;
        }
        self.width = w;
        self.height = h;
        let n = w * h;
        self.bgra.resize(n * 4, 0);
        self.fg_rgb.resize(n * 3, 0);
        self.fg_alpha.resize(n, 0);
    }

    pub fn pixels(&self) -> &[u8] {
        &self.bgra
    }

    fn ensure_atlas(&mut self, glyphs: &[u32], cw: usize, ch: usize, is_dots: bool) -> &FontAtlas {
        let key = (glyphs.len() as u32, cw, ch);
        self.atlas_cache.entry(key).or_insert_with(|| {
            let mut masks = Vec::with_capacity(glyphs.len());
            if is_dots && glyphs.len() == 3 {
                masks.push(rasterize_circle_glyph(cw, ch, 0.14));
                masks.push(rasterize_circle_glyph(cw, ch, 0.25));
                masks.push(rasterize_circle_glyph(cw, ch, 0.40));
            } else {
                let font_px = ((ch as f32 * 0.92).min(cw as f32 / 0.60)).max(8.0).round() as i32;
                for &cp in glyphs {
                    let c = char::from_u32(cp).unwrap_or(' ');
                    let mut gm = rasterize_gdi_char("Consolas", c, font_px, 400);
                    // Resample/center into cw x ch
                    let mut centered = vec![0u8; cw * ch];
                    let ox = (cw as isize - gm.w as isize) / 2;
                    let oy = (ch as isize - gm.h as isize) / 2;
                    for y in 0..gm.h {
                        let dy = y as isize + oy;
                        if dy < 0 || dy >= ch as isize {
                            continue;
                        }
                        for x in 0..gm.w {
                            let dx = x as isize + ox;
                            if dx < 0 || dx >= cw as isize {
                                continue;
                            }
                            centered[dy as usize * cw + dx as usize] = gm.alpha[y * gm.w + x];
                        }
                    }
                    gm.w = cw;
                    gm.h = ch;
                    gm.alpha = centered;
                    masks.push(gm);
                }
            }
            FontAtlas { glyphs: masks }
        })
    }

    pub fn compose(
        &mut self,
        theme: &ThemeInfo,
        cells: &[u8],
        cols: usize,
        rows: usize,
        glyphs: &[u32],
        cell_aspect: f32,
    ) {
        let vw = self.width;
        let vh = self.height;
        if cols == 0 || rows == 0 || cells.len() < cols * rows * 4 {
            return;
        }

        // Compute cover/contain viewport mapping matching webgl-ascii.js
        let view_aspect = vw as f32 / vh as f32;
        let grid_aspect = cols as f32 / (rows as f32 * cell_aspect);
        let (scale_x, scale_y) = if theme.cover {
            if view_aspect > grid_aspect {
                (1.0, grid_aspect / view_aspect)
            } else {
                (view_aspect / grid_aspect, 1.0)
            }
        } else if view_aspect > grid_aspect {
            (view_aspect / grid_aspect, 1.0)
        } else {
            (1.0, grid_aspect / view_aspect)
        };

        let draw_w = vw as f32 / scale_x;
        let draw_h = vh as f32 / scale_y;
        let origin_x = (vw as f32 - draw_w) * 0.5;
        let origin_y = (vh as f32 - draw_h) * 0.5;
        let cw = (draw_w / cols as f32).ceil().max(2.0) as usize;
        let ch = (draw_h / rows as f32).ceil().max(2.0) as usize;

        let is_dots = glyphs == [0x00B7, 0x2022, 0x25CF];
        let _ = self.ensure_atlas(glyphs, cw.min(32), ch.min(32), is_dots);
        let atlas_cw = cw.min(32);
        let atlas_ch = ch.min(32);

        // Clear background with fast u32 fill
        let use_bloom = theme.bloom > 0.0;
        let bg = theme.ground;
        let bg_u32 = u32::from_le_bytes([bg[2], bg[1], bg[0], 255]);
        let bgra_u32 = unsafe {
            std::slice::from_raw_parts_mut(self.bgra.as_mut_ptr() as *mut u32, vw * vh)
        };
        bgra_u32.fill(bg_u32);
        if use_bloom {
            self.fg_rgb.fill(0);
            self.fg_alpha.fill(0);
        }

        let atlas = &self.atlas_cache[&(glyphs.len() as u32, atlas_cw, atlas_ch)];

        for row in 0..rows {
            let py0 = (origin_y + (row as f32 / rows as f32) * draw_h).floor() as isize;
            let py1 = (origin_y + ((row + 1) as f32 / rows as f32) * draw_h).floor() as isize;
            let cell_h = (py1 - py0).max(1) as usize;
            if py1 <= 0 || py0 >= vh as isize {
                continue;
            }
            for col in 0..cols {
                let idx = (row * cols + col) * 4;
                let g_idx = cells[idx] as usize;
                if g_idx >= atlas.glyphs.len() {
                    continue;
                }
                let r = cells[idx + 1] as u16;
                let g = cells[idx + 2] as u16;
                let b = cells[idx + 3] as u16;
                if r == 0 && g == 0 && b == 0 {
                    continue;
                }

                let px0 = (origin_x + (col as f32 / cols as f32) * draw_w).floor() as isize;
                let px1 = (origin_x + ((col + 1) as f32 / cols as f32) * draw_w).floor() as isize;
                let cell_w = (px1 - px0).max(1) as usize;
                if px1 <= 0 || px0 >= vw as isize {
                    continue;
                }

                let mask = &atlas.glyphs[g_idx];
                let y_start = 0.max(-py0) as usize;
                let y_end = cell_h.min((vh as isize - py0) as usize);
                let x_start = 0.max(-px0) as usize;
                let x_end = cell_w.min((vw as isize - px0) as usize);

                for dy in y_start..y_end {
                    let sy = (dy * mask.h) / cell_h;
                    let dst_y = (py0 + dy as isize) as usize;
                    for dx in x_start..x_end {
                        let sx = (dx * mask.w) / cell_w;
                        let a = mask.alpha[sy * mask.w + sx] as u16;
                        if a == 0 {
                            continue;
                        }
                        let dst_idx = dst_y * vw + (px0 + dx as isize) as usize;
                        if use_bloom {
                            let inv = 256 - a;
                            let f3 = dst_idx * 3;
                            self.fg_rgb[f3] = ((r * a + self.fg_rgb[f3] as u16 * inv) >> 8) as u8;
                            self.fg_rgb[f3 + 1] = ((g * a + self.fg_rgb[f3 + 1] as u16 * inv) >> 8) as u8;
                            self.fg_rgb[f3 + 2] = ((b * a + self.fg_rgb[f3 + 2] as u16 * inv) >> 8) as u8;
                            self.fg_alpha[dst_idx] = self.fg_alpha[dst_idx].max(a as u8);
                        } else {
                            let p = dst_idx * 4;
                            let inv = 256 - a;
                            self.bgra[p] = ((b * a + self.bgra[p] as u16 * inv) >> 8) as u8;
                            self.bgra[p + 1] = ((g * a + self.bgra[p + 1] as u16 * inv) >> 8) as u8;
                            self.bgra[p + 2] = ((r * a + self.bgra[p + 2] as u16 * inv) >> 8) as u8;
                        }
                    }
                }
            }
        }

        if use_bloom {
            self.apply_bloom(theme.bloom);
        }

        self.draw_clock_and_weather(theme);
    }

    fn apply_bloom(&mut self, intensity: f32) {
        let w = self.width;
        let h = self.height;
        let w1 = (w / 2).max(1);
        let h1 = (h / 2).max(1);
        let w2 = (w1 / 2).max(1);
        let h2 = (h1 / 2).max(1);
        let w3 = (w2 / 2).max(1);
        let h3 = (h2 / 2).max(1);

        self.bloom_1.resize(w1 * h1 * 3, 0);
        self.bloom_2.resize(w2 * h2 * 3, 0);
        self.bloom_3.resize(w3 * h3 * 3, 0);

        // Downsample fg_rgb -> bloom_1 (2x2 box)
        for y in 0..h1 {
            let sy = (y * 2).min(h - 1);
            let sy1 = (sy + 1).min(h - 1);
            for x in 0..w1 {
                let sx = (x * 2).min(w - 1);
                let sx1 = (sx + 1).min(w - 1);
                for c in 0..3 {
                    let sum = self.fg_rgb[(sy * w + sx) * 3 + c] as u16
                        + self.fg_rgb[(sy * w + sx1) * 3 + c] as u16
                        + self.fg_rgb[(sy1 * w + sx) * 3 + c] as u16
                        + self.fg_rgb[(sy1 * w + sx1) * 3 + c] as u16;
                    self.bloom_1[(y * w1 + x) * 3 + c] = (sum >> 2) as u8;
                }
            }
        }
        downsample_rgb(&self.bloom_1, w1, h1, &mut self.bloom_2, w2, h2);
        downsample_rgb(&self.bloom_2, w2, h2, &mut self.bloom_3, w3, h3);

        // Composite fg + bloom * intensity over ground bgra
        let scale = (intensity * 256.0) as i32;
        for y in 0..h {
            let y3 = (y * h3 / h).min(h3 - 1);
            for x in 0..w {
                let x3 = (x * w3 / w).min(w3 - 1);
                let i = y * w + x;
                let a = self.fg_alpha[i] as i32;
                let inv = 255 - a;
                let b3 = (y3 * w3 + x3) * 3;
                let p = i * 4;

                let fg_r = self.fg_rgb[i * 3] as i32;
                let fg_g = self.fg_rgb[i * 3 + 1] as i32;
                let fg_b = self.fg_rgb[i * 3 + 2] as i32;

                let bl_r = (self.bloom_3[b3] as i32 * scale) >> 8;
                let bl_g = (self.bloom_3[b3 + 1] as i32 * scale) >> 8;
                let bl_b = (self.bloom_3[b3 + 2] as i32 * scale) >> 8;

                let base_b = (self.bgra[p] as i32 * inv) / 255;
                let base_g = (self.bgra[p + 1] as i32 * inv) / 255;
                let base_r = (self.bgra[p + 2] as i32 * inv) / 255;

                self.bgra[p] = (base_b + (fg_b * a) / 255 + bl_b).clamp(0, 255) as u8;
                self.bgra[p + 1] = (base_g + (fg_g * a) / 255 + bl_g).clamp(0, 255) as u8;
                self.bgra[p + 2] = (base_r + (fg_r * a) / 255 + bl_r).clamp(0, 255) as u8;
            }
        }
    }

    fn draw_clock_and_weather(&mut self, theme: &ThemeInfo) {
        let st = unsafe { GetLocalTime() };
        let vw = self.width as f32;
        let vh = self.height as f32;

        let left_x = (vw * 0.036).clamp(24.0, 70.0);
        let bottom_y = vh - (vh * 0.087).clamp(24.0, 96.0);

        let time_px = (vw * 0.076).clamp(56.0, 110.0).round() as i32;
        let day_px = (vw * 0.0135).clamp(14.0, 18.0).round() as i32;
        let date_px = (vw * 0.014).clamp(14.0, 19.0).round() as i32;
        let weather_px = (vw * 0.0125).clamp(13.0, 16.0).round() as i32;
        let year_px = (vw * 0.0115).clamp(12.0, 15.0).round() as i32;
        let ampm_px = (time_px as f32 * 0.24).round() as i32;

        // Vertical layout from bottom up
        let year_y = bottom_y - year_px as f32;
        let weather_y = year_y - 6.0 - weather_px as f32;
        let date_y = weather_y - 8.0 - date_px as f32;
        let time_y = date_y - 4.0 - (time_px as f32 * 0.92);
        let day_y = time_y + 4.0 - day_px as f32;

        // Radial scrim behind clock (cached per theme & resolution)
        if theme.shadow.opacity > 0.01 {
            let cx = left_x + time_px as f32 * 1.65;
            let cy = (day_y + bottom_y) * 0.5;
            let rx = (time_px as f32 * 2.7) * theme.shadow.sx;
            let ry = ((bottom_y - day_y) * 0.95 + 60.0) * theme.shadow.sy;
            self.draw_radial_scrim(theme.index, cx, cy, rx, ry, &theme.shadow);
        }

        let days = ["SUNDAY", "MONDAY", "TUESDAY", "WEDNESDAY", "THURSDAY", "FRIDAY", "SATURDAY"];
        let months = [
            "JANUARY", "FEBRUARY", "MARCH", "APRIL", "MAY", "JUNE",
            "JULY", "AUGUST", "SEPTEMBER", "OCTOBER", "NOVEMBER", "DECEMBER",
        ];
        let day_name = days[(st.wDayOfWeek as usize).min(6)];
        let month_name = months[((st.wMonth as usize).saturating_sub(1)).min(11)];

        // 1. "// DAY"
        let mut x = left_x as i32;
        x = self.draw_doto_text("//", x, day_y as i32, day_px, 700, [224, 36, 40], 230, 0.18);
        x += (day_px as f32 * 0.35) as i32;
        self.draw_odo_text("day", day_name, x, day_y as i32, day_px, 600, [232, 236, 245], 210, 0.18);

        // 2. "HH : MM AM"
        let h24 = st.wHour;
        let is_pm = h24 >= 12;
        let h12 = match h24 % 12 {
            0 => 12,
            v => v,
        };
        let hh = format!("{:02}", h12);
        let mm = format!("{:02}", st.wMinute);

        let mut tx = left_x as i32;
        tx = self.draw_odo_text("hh", &hh, tx, time_y as i32, time_px, 700, [244, 246, 250], 255, 0.04);

        // Pulsing two-dot colon
        let phase = st.wMilliseconds as f32 / 1000.0;
        let pulse = 0.575 + 0.375 * (phase * std::f32::consts::TAU).cos();
        let dot_r = (time_px as f32 * 0.048).max(2.0);
        let colon_w = (time_px as f32 * 0.24) as i32;
        let dot_cx = tx + colon_w / 2;
        let dot_gap = (time_px as f32 * 0.15) as i32;
        let dot_cy = time_y as i32 + (time_px as f32 * 0.48) as i32;
        let colon_alpha = (pulse * 235.0).round() as u8;
        self.draw_filled_circle(dot_cx as f32, (dot_cy - dot_gap) as f32, dot_r, [244, 246, 250], colon_alpha);
        self.draw_filled_circle(dot_cx as f32, (dot_cy + dot_gap) as f32, dot_r, [244, 246, 250], colon_alpha);
        tx += colon_w;

        tx = self.draw_odo_text("mm", &mm, tx, time_y as i32, time_px, 700, [244, 246, 250], 255, 0.04);
        tx += (time_px as f32 * 0.12) as i32;
        let ampm = if is_pm { "PM" } else { "AM" };
        let ampm_y = time_y as i32 + time_px - ampm_px - (time_px / 10);
        self.draw_doto_text(ampm, tx, ampm_y, ampm_px, 600, [225, 230, 240], 175, 0.14);

        // 3. "DD MONTH"
        let date_str = format!("{} {}", st.wDay, month_name);
        self.draw_odo_text("date", &date_str, left_x as i32, date_y as i32, date_px, 600, [232, 236, 245], 210, 0.15);

        // 4. Weather icon + temp + condition
        let w_state: WeatherState = self.weather.snapshot();
        let mut wx = left_x as i32;
        self.draw_weather_icon(
            w_state.icon,
            wx as f32 + weather_px as f32 * 0.55,
            weather_y + weather_px as f32 * 0.52,
            weather_px as f32 * 0.52,
            [232, 236, 245],
            200,
        );
        wx += (weather_px as f32 * 1.45) as i32;
        let w_text = match w_state.temp_c {
            Some(t) => format!("{}° {}", t, w_state.label),
            None => w_state.label.to_string(),
        };
        self.draw_odo_text("weather", &w_text, wx, weather_y as i32, weather_px, 600, [232, 236, 245], 195, 0.14);

        // 5. "YYYY"
        let year_str = format!("{}", st.wYear);
        self.draw_odo_text("year", &year_str, left_x as i32, year_y as i32, year_px, 600, [225, 230, 240], 160, 0.20);
    }

    fn draw_radial_scrim(
        &mut self,
        theme_index: usize,
        cx: f32,
        cy: f32,
        rx: f32,
        ry: f32,
        shadow: &crate::themes::ClockShadow,
    ) {
        let needs_rebuild = match &self.scrim_cache {
            Some(c) => c.theme_index != theme_index || c.width != self.width || c.height != self.height,
            None => true,
        };
        if needs_rebuild {
            let x0 = (cx - rx).floor().max(0.0) as usize;
            let x1 = (cx + rx).ceil().min(self.width as f32) as usize;
            let y0 = (cy - ry).floor().max(0.0) as usize;
            let y1 = (cy + ry).ceil().min(self.height as f32) as usize;
            let inv_rx = 1.0 / rx.max(1.0);
            let inv_ry = 1.0 / ry.max(1.0);
            let bw = x1.saturating_sub(x0);
            let bh = y1.saturating_sub(y0);
            let mut alphas = vec![0u8; bw * bh];
            for y in y0..y1 {
                let dy = (y as f32 - cy) * inv_ry;
                let dy2 = dy * dy;
                for x in x0..x1 {
                    let dx = (x as f32 - cx) * inv_rx;
                    let d = (dx * dx + dy2).sqrt();
                    if d >= 1.0 {
                        continue;
                    }
                    let a = if d < 0.42 {
                        let t = d / 0.42;
                        shadow.core + (shadow.mid_a - shadow.core) * t
                    } else if d < 0.72 {
                        let t = (d - 0.42) / 0.30;
                        shadow.mid_a + (shadow.edge_a - shadow.mid_a) * t
                    } else {
                        let t = (d - 0.72) / 0.28;
                        shadow.edge_a * (1.0 - t)
                    };
                    alphas[(y - y0) * bw + (x - x0)] =
                        ((a * shadow.opacity).clamp(0.0, 1.0) * 255.0) as u8;
                }
            }
            self.scrim_cache = Some(ScrimCache {
                theme_index,
                width: self.width,
                height: self.height,
                x0,
                x1,
                y0,
                y1,
                alphas,
            });
        }

        if let Some(cache) = &self.scrim_cache {
            let bw = cache.x1.saturating_sub(cache.x0);
            for y in cache.y0..cache.y1 {
                let row_off = (y - cache.y0) * bw;
                for x in cache.x0..cache.x1 {
                    let alpha = cache.alphas[row_off + (x - cache.x0)] as u16;
                    if alpha == 0 {
                        continue;
                    }
                    let inv = 256 - alpha;
                    let p = (y * self.width + x) * 4;
                    self.bgra[p] = ((10 * alpha + self.bgra[p] as u16 * inv) >> 8) as u8;
                    self.bgra[p + 1] = ((6 * alpha + self.bgra[p + 1] as u16 * inv) >> 8) as u8;
                    self.bgra[p + 2] = ((4 * alpha + self.bgra[p + 2] as u16 * inv) >> 8) as u8;
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_doto_text(
        &mut self,
        text: &str,
        mut x: i32,
        y: i32,
        px_height: i32,
        weight: i32,
        rgb: [u8; 3],
        alpha: u8,
        letter_spacing_em: f32,
    ) -> i32 {
        let extra = (px_height as f32 * letter_spacing_em).round() as i32;
        for ch in text.chars() {
            let gm = self.doto.glyph(ch, px_height, weight).clone();
            if ch != ' ' {
                self.blit_mask(&gm, x, y, rgb, alpha, None);
            }
            x += gm.w as i32 + extra;
        }
        x
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_odo_text(
        &mut self,
        key: &str,
        text: &str,
        mut x: i32,
        y: i32,
        px_height: i32,
        weight: i32,
        rgb: [u8; 3],
        alpha: u8,
        letter_spacing_em: f32,
    ) -> i32 {
        let chars: Vec<char> = text.chars().collect();
        let slots = self.odo_slots.entry(key.to_string()).or_default();
        if slots.len() != chars.len() {
            *slots = chars.iter().map(|&c| OdoSlot::new(c)).collect();
        } else {
            for (slot, &c) in slots.iter_mut().zip(chars.iter()) {
                slot.update(c);
            }
        }

        let extra = (px_height as f32 * letter_spacing_em).round() as i32;
        let slot_snapshots: Vec<(char, char, f32)> = slots
            .iter()
            .map(|s| (s.prev, s.curr, s.progress()))
            .collect();

        for (prev_c, curr_c, p) in slot_snapshots {
            let gm_curr = self.doto.glyph(curr_c, px_height, weight).clone();
            let slot_w = gm_curr.w as i32;
            let slot_h = gm_curr.h as i32;
            if p >= 0.999 {
                if curr_c != ' ' {
                    self.blit_mask(&gm_curr, x, y, rgb, alpha, None);
                }
            } else {
                // cubic-bezier(0.16, 1, 0.3, 1) approximation: 1 - (1 - p)^3
                let ease = 1.0 - (1.0 - p).powi(3);
                let clip = (y, y + slot_h);
                if prev_c != ' ' {
                    let gm_prev = self.doto.glyph(prev_c, px_height, weight).clone();
                    let out_y = y + (ease * slot_h as f32) as i32;
                    let out_a = ((1.0 - p) * alpha as f32) as u8;
                    self.blit_mask(&gm_prev, x, out_y, rgb, out_a, Some(clip));
                }
                if curr_c != ' ' {
                    let in_y = y - ((1.0 - ease) * slot_h as f32) as i32;
                    let in_a = (p.min(1.0) * alpha as f32) as u8;
                    self.blit_mask(&gm_curr, x, in_y, rgb, in_a, Some(clip));
                }
            }
            x += slot_w + extra;
        }
        x
    }

    fn blit_mask(
        &mut self,
        mask: &GlyphMask,
        x0: i32,
        y0: i32,
        rgb: [u8; 3],
        alpha_mul: u8,
        clip_y: Option<(i32, i32)>,
    ) {
        let (cy0, cy1) = clip_y.unwrap_or((0, self.height as i32));
        let y_min = cy0.max(0);
        let y_max = cy1.min(self.height as i32);

        for sy in 0..mask.h {
            let dy = y0 + sy as i32;
            if dy < y_min || dy >= y_max {
                continue;
            }
            for sx in 0..mask.w {
                let dx = x0 + sx as i32;
                if dx < 0 || dx >= self.width as i32 {
                    continue;
                }
                let ma = mask.alpha[sy * mask.w + sx] as u16;
                if ma == 0 {
                    continue;
                }
                let a = (ma * alpha_mul as u16) / 255;
                if a == 0 {
                    continue;
                }
                let inv = 255 - a;
                let p = (dy as usize * self.width + dx as usize) * 4;
                self.bgra[p] = ((rgb[2] as u16 * a + self.bgra[p] as u16 * inv) / 255) as u8;
                self.bgra[p + 1] = ((rgb[1] as u16 * a + self.bgra[p + 1] as u16 * inv) / 255) as u8;
                self.bgra[p + 2] = ((rgb[0] as u16 * a + self.bgra[p + 2] as u16 * inv) / 255) as u8;
            }
        }
    }

    fn draw_filled_circle(&mut self, cx: f32, cy: f32, r: f32, rgb: [u8; 3], alpha_mul: u8) {
        let x0 = (cx - r - 1.0).floor().max(0.0) as usize;
        let x1 = (cx + r + 1.0).ceil().min(self.width as f32) as usize;
        let y0 = (cy - r - 1.0).floor().max(0.0) as usize;
        let y1 = (cy + r + 1.0).ceil().min(self.height as f32) as usize;
        for y in y0..y1 {
            let dy = y as f32 + 0.5 - cy;
            for x in x0..x1 {
                let dx = x as f32 + 0.5 - cx;
                let d = (dx * dx + dy * dy).sqrt();
                let cov = (r + 0.6 - d).clamp(0.0, 1.0);
                if cov <= 0.0 {
                    continue;
                }
                let a = (cov * alpha_mul as f32) as u16;
                let inv = 255 - a;
                let p = (y * self.width + x) * 4;
                self.bgra[p] = ((rgb[2] as u16 * a + self.bgra[p] as u16 * inv) / 255) as u8;
                self.bgra[p + 1] = ((rgb[1] as u16 * a + self.bgra[p + 1] as u16 * inv) / 255) as u8;
                self.bgra[p + 2] = ((rgb[0] as u16 * a + self.bgra[p + 2] as u16 * inv) / 255) as u8;
            }
        }
    }

    fn draw_weather_icon(&mut self, icon: WeatherIcon, cx: f32, cy: f32, r: f32, rgb: [u8; 3], alpha: u8) {
        match icon {
            WeatherIcon::Sun => {
                self.draw_filled_circle(cx, cy, r * 0.45, rgb, alpha);
            }
            WeatherIcon::Moon => {
                self.draw_filled_circle(cx, cy, r * 0.50, rgb, alpha);
                self.draw_filled_circle(cx + r * 0.25, cy - r * 0.15, r * 0.42, [12, 14, 22], alpha);
            }
            WeatherIcon::Partly => {
                self.draw_filled_circle(cx - r * 0.25, cy - r * 0.25, r * 0.30, rgb, alpha);
                self.draw_filled_circle(cx + r * 0.10, cy + r * 0.15, r * 0.38, rgb, alpha);
                self.draw_filled_circle(cx - r * 0.20, cy + r * 0.22, r * 0.28, rgb, alpha);
            }
            WeatherIcon::Cloud | WeatherIcon::Fog => {
                self.draw_filled_circle(cx, cy, r * 0.38, rgb, alpha);
                self.draw_filled_circle(cx - r * 0.32, cy + r * 0.14, r * 0.28, rgb, alpha);
                self.draw_filled_circle(cx + r * 0.32, cy + r * 0.14, r * 0.26, rgb, alpha);
            }
            WeatherIcon::Rain | WeatherIcon::Snow | WeatherIcon::Thunder => {
                self.draw_filled_circle(cx, cy - r * 0.15, r * 0.36, rgb, alpha);
                self.draw_filled_circle(cx - r * 0.28, cy, r * 0.24, rgb, alpha);
                self.draw_filled_circle(cx + r * 0.28, cy, r * 0.24, rgb, alpha);
                let accent = if matches!(icon, WeatherIcon::Thunder) {
                    [245, 200, 80]
                } else {
                    rgb
                };
                self.draw_filled_circle(cx - r * 0.20, cy + r * 0.52, (r * 0.11).max(1.5), accent, alpha);
                self.draw_filled_circle(cx + r * 0.18, cy + r * 0.52, (r * 0.11).max(1.5), accent, alpha);
            }
        }
    }
}

fn downsample_rgb(src: &[u8], sw: usize, sh: usize, dst: &mut [u8], dw: usize, dh: usize) {
    for y in 0..dh {
        let sy = (y * 2).min(sh - 1);
        let sy1 = (sy + 1).min(sh - 1);
        for x in 0..dw {
            let sx = (x * 2).min(sw - 1);
            let sx1 = (sx + 1).min(sw - 1);
            for c in 0..3 {
                let sum = src[(sy * sw + sx) * 3 + c] as u16
                    + src[(sy * sw + sx1) * 3 + c] as u16
                    + src[(sy1 * sw + sx) * 3 + c] as u16
                    + src[(sy1 * sw + sx1) * 3 + c] as u16;
                dst[(y * dw + x) * 3 + c] = (sum >> 2) as u8;
            }
        }
    }
}
