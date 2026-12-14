mod common;

#[path = "ocean-sunset.rs"]
mod ocean_sunset;
#[path = "prism-city.rs"]
mod prism_city;
#[path = "saturn-rise.rs"]
mod saturn_rise;
#[path = "snow-train.rs"]
mod snow_train;
#[path = "storm-plains.rs"]
mod storm_plains;
#[path = "taj-dawn.rs"]
mod taj_dawn;
#[path = "tokyo-rain.rs"]
mod tokyo_rain;
#[path = "varanasi-ghats.rs"]
mod varanasi_ghats;
#[path = "volcano-night.rs"]
mod volcano_night;

use common::{H, N, W};

// Glyphs for DOTS = " ·•●":
// index 0 -> '·' (U+00B7)
// index 1 -> '•' (U+2022)
// index 2 -> '●' (U+25CF)
// index 255 -> empty (' ')
static GLYPHS: [u32; 3] = [0x00B7, 0x2022, 0x25CF];

static mut CELLS: [u8; N * 4] = [0u8; N * 4];
static mut CURRENT_ID: u32 = u32::MAX;
static mut ACTIVE_SCENE: Option<Scene> = None;

enum Scene {
    OceanSunset(ocean_sunset::OceanSunset),
    PrismCity(prism_city::PrismCity),
    SaturnRise(saturn_rise::SaturnRise),
    SnowTrain(snow_train::SnowTrain),
    StormPlains(storm_plains::StormPlains),
    TajDawn(taj_dawn::TajDawn),
    TokyoRain(tokyo_rain::TokyoRain),
    VaranasiGhats(varanasi_ghats::VaranasiGhats),
    VolcanoNight(volcano_night::VolcanoNight),
}

impl Scene {
    fn new(id: u32) -> Self {
        match id {
            0 => Scene::OceanSunset(ocean_sunset::OceanSunset::new()),
            1 => Scene::PrismCity(prism_city::PrismCity::new()),
            2 => Scene::SaturnRise(saturn_rise::SaturnRise::new()),
            3 => Scene::SnowTrain(snow_train::SnowTrain::new()),
            4 => Scene::StormPlains(storm_plains::StormPlains::new()),
            5 => Scene::TajDawn(taj_dawn::TajDawn::new()),
            6 => Scene::TokyoRain(tokyo_rain::TokyoRain::new()),
            7 => Scene::VaranasiGhats(varanasi_ghats::VaranasiGhats::new()),
            _ => Scene::VolcanoNight(volcano_night::VolcanoNight::new()),
        }
    }

    fn render(&mut self, t: f32, cells: &mut [u8]) {
        match self {
            Scene::OceanSunset(s) => s.render(t, cells),
            Scene::PrismCity(s) => s.render(t, cells),
            Scene::SaturnRise(s) => s.render(t, cells),
            Scene::SnowTrain(s) => s.render(t, cells),
            Scene::StormPlains(s) => s.render(t, cells),
            Scene::TajDawn(s) => s.render(t, cells),
            Scene::TokyoRain(s) => s.render(t, cells),
            Scene::VaranasiGhats(s) => s.render(t, cells),
            Scene::VolcanoNight(s) => s.render(t, cells),
        }
    }
}

pub fn select_scene(id: u32) {
    let clamped = if id <= 8 { id } else { 0 };
    unsafe {
        if CURRENT_ID != clamped || ACTIVE_SCENE.is_none() {
            ACTIVE_SCENE = Some(Scene::new(clamped));
            CURRENT_ID = clamped;
        }
    }
}

pub fn render(t: f32) {
    unsafe {
        if ACTIVE_SCENE.is_none() {
            ACTIVE_SCENE = Some(Scene::new(0));
            CURRENT_ID = 0;
        }
        if let Some(ref mut scene) = ACTIVE_SCENE {
            let ptr = core::ptr::addr_of_mut!(CELLS) as *mut u8;
            let slice = core::slice::from_raw_parts_mut(ptr, N * 4);
            scene.render(t, slice);
        }
    }
}

pub fn cells_slice() -> &'static [u8] {
    unsafe { core::slice::from_raw_parts(core::ptr::addr_of!(CELLS) as *const u8, N * 4) }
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
