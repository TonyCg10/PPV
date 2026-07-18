use bevy::prelude::*;
use bevy::pbr::MaterialPlugin;

pub mod generator;
pub mod lod;
pub mod region;
pub mod water;

pub use generator::TerrainMaterial;

pub struct TerrainPlugin;

impl Plugin for TerrainPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<TerrainMaterial>::default());
        app.add_plugins(lod::TerrainLodPlugin);
        app.add_plugins(water::WaterPlugin);
        app.add_systems(Startup, generator::spawn_terrain_pbr);
        // Single-piece region renderer (demo architecture): replaces tile
        // streaming whenever the region rasters exist (see region.rs).
        if region::region_meta().is_some() {
            app.add_systems(
                Startup,
                region::spawn_region.after(generator::spawn_terrain_pbr),
            );
            app.add_systems(Update, region::bind_paint_maps);
        }
    }
}