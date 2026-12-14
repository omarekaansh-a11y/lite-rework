mod common;
mod jal_mahal;
mod jungle_falls;
mod kite_festival;
mod kyoto_dusk;
mod lake_pichola;
mod lantern_lake;
mod marine_drive;
mod misty_forest;
mod night_coast;
mod night_highway;

use common::{GLYPHS, H, N, W};
use jal_mahal::JalMahal;
use jungle_falls::JungleFalls;
use kite_festival::KiteFestival;
use kyoto_dusk::KyotoDusk;
use lake_pichola::LakePichola;
use lantern_lake::LanternLake;
use marine_drive::MarineDrive;
use misty_forest::MistyForest;
use night_coast::NightCoast;
use night_highway::NightHighway;

enum Scene {
    JalMahal(JalMahal),
    JungleFalls(JungleFalls),
    KiteFestival(KiteFestival),
    KyotoDusk(KyotoDusk),
    LakePichola(LakePichola),
    LanternLake(LanternLake),
    MarineDrive(MarineDrive),
    MistyForest(MistyForest),
    NightCoast(NightCoast),
    NightHighway(NightHighway),
}

struct State {
    scene_id: u32,
    scene: Option<Scene>,
    cells: Vec<u8>,
}

static mut STATE: State = State {
    scene_id: u32::MAX,
    scene: None,
    cells: Vec::new(),
};

fn ensure_cells(state: &mut State) {
    if state.cells.len() != N * 4 {
        state.cells.resize(N * 4, 255);
    }
}

pub fn select_scene(id: u32) {
    common::init_pow_luts();
    unsafe {
        let state = &mut *std::ptr::addr_of_mut!(STATE);
        ensure_cells(state);
        if state.scene_id == id && state.scene.is_some() {
            return;
        }
        state.scene_id = id;
        state.scene = Some(match id {
            0 => Scene::JalMahal(JalMahal::new()),
            1 => Scene::JungleFalls(JungleFalls::new()),
            2 => Scene::KiteFestival(KiteFestival::new()),
            3 => Scene::KyotoDusk(KyotoDusk::new()),
            4 => Scene::LakePichola(LakePichola::new()),
            5 => Scene::LanternLake(LanternLake::new()),
            6 => Scene::MarineDrive(MarineDrive::new()),
            7 => Scene::MistyForest(MistyForest::new()),
            8 => Scene::NightCoast(NightCoast::new()),
            9 => Scene::NightHighway(NightHighway::new()),
            _ => Scene::JalMahal(JalMahal::new()),
        });
    }
}

pub fn render(t: f32) {
    unsafe {
        let state = &mut *std::ptr::addr_of_mut!(STATE);
        ensure_cells(state);
        if state.scene.is_none() {
            select_scene(0);
        }
        if let Some(scene) = state.scene.as_mut() {
            match scene {
                Scene::JalMahal(s) => s.render(t, &mut state.cells),
                Scene::JungleFalls(s) => s.render(t, &mut state.cells),
                Scene::KiteFestival(s) => s.render(t, &mut state.cells),
                Scene::KyotoDusk(s) => s.render(t, &mut state.cells),
                Scene::LakePichola(s) => s.render(t, &mut state.cells),
                Scene::LanternLake(s) => s.render(t, &mut state.cells),
                Scene::MarineDrive(s) => s.render(t, &mut state.cells),
                Scene::MistyForest(s) => s.render(t, &mut state.cells),
                Scene::NightCoast(s) => s.render(t, &mut state.cells),
                Scene::NightHighway(s) => s.render(t, &mut state.cells),
            }
        }
    }
}

pub fn cells_slice() -> &'static [u8] {
    unsafe {
        let state = &*std::ptr::addr_of!(STATE);
        &state.cells
    }
}

pub fn cols() -> usize {
    W
}

pub fn rows() -> usize {
    H
}

pub fn cell_aspect() -> f32 {
    1.0
}

pub fn fps() -> u32 {
    15
}

pub fn glyphs() -> &'static [u32] {
    &GLYPHS
}
