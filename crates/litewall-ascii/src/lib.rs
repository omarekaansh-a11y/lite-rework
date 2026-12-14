pub mod renderer;
pub mod scenes;
pub mod themes;
pub mod weather;

use renderer::AsciiCompositor;
use themes::{resolve_scene_index, ThemeInfo, THEMES};

pub struct AsciiWallpaperEngine {
    scene_index: usize,
    compositor: AsciiCompositor,
}

impl AsciiWallpaperEngine {
    pub fn new(spec: &str, width: u32, height: u32) -> Self {
        let scene_index = resolve_scene_index(spec);
        let engine = Self {
            scene_index,
            compositor: AsciiCompositor::new(width, height),
        };
        engine.init_active_scene(width, height);
        engine
    }

    pub fn set_scene(&mut self, index: usize, width: u32, height: u32) {
        self.scene_index = index.min(THEMES.len() - 1);
        self.compositor.resize(width, height);
        self.init_active_scene(width, height);
    }

    pub fn scene_index(&self) -> usize {
        self.scene_index
    }

    pub fn theme(&self) -> &'static ThemeInfo {
        &THEMES[self.scene_index]
    }

    pub fn target_fps(&self) -> u32 {
        if self.scene_index == 0 {
            30
        } else {
            15
        }
    }

    fn init_active_scene(&self, width: u32, height: u32) {
        match self.scene_index {
            0 => {
                // Match index.html dynamic grid sizing for ASCII Knight
                let vh = height.max(1) as f32;
                let vw = width.max(1) as f32;
                let aspect_ratio = 2.0_f32; // CH / CW ~ 2.0
                let rows = ((152.0 * aspect_ratio * (vh / vw)).round() as u32).clamp(119, 260);
                let cols = ((rows as f32 * (1.0 / aspect_ratio) * (vw / vh)).round() as u32).clamp(152, 560);
                let init_cols = ((cols as f32 * 1.5).round() as u32).max(152);
                let init_rows = ((rows as f32 * 1.5).round() as u32).max(119);
                scenes::knight::init(init_cols, init_rows);
            }
            1..=10 => scenes::scenes_a::select_scene((self.scene_index - 1) as u32),
            11..=20 => scenes::scenes_b::select_scene((self.scene_index - 11) as u32),
            21..=29 => scenes::scenes_c::select_scene((self.scene_index - 21) as u32),
            _ => {}
        }
    }

    pub fn render_frame(&mut self, t_secs: f32) -> &[u8] {
        let theme = &THEMES[self.scene_index];
        match self.scene_index {
            0 => {
                scenes::knight::render(t_secs);
                self.compositor.compose(
                    theme,
                    scenes::knight::cells_slice(),
                    scenes::knight::cols(),
                    scenes::knight::rows(),
                    scenes::knight::glyphs(),
                    2.0,
                );
            }
            1..=10 => {
                scenes::scenes_a::render(t_secs);
                self.compositor.compose(
                    theme,
                    scenes::scenes_a::cells_slice(),
                    scenes::scenes_a::cols(),
                    scenes::scenes_a::rows(),
                    scenes::scenes_a::glyphs(),
                    scenes::scenes_a::cell_aspect(),
                );
            }
            11..=20 => {
                scenes::scenes_b::render(t_secs);
                self.compositor.compose(
                    theme,
                    scenes::scenes_b::cells_slice(),
                    scenes::scenes_b::cols(),
                    scenes::scenes_b::rows(),
                    scenes::scenes_b::glyphs(),
                    scenes::scenes_b::cell_aspect(),
                );
            }
            21..=29 => {
                scenes::scenes_c::render(t_secs);
                self.compositor.compose(
                    theme,
                    scenes::scenes_c::cells_slice(),
                    scenes::scenes_c::cols(),
                    scenes::scenes_c::rows(),
                    scenes::scenes_c::glyphs(),
                    scenes::scenes_c::cell_aspect(),
                );
            }
            _ => {}
        }
        self.compositor.pixels()
    }
}
