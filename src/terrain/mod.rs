use bevy::prelude::*;
use self::generator::ExtensionTerreno;
use bevy::pbr::{ExtendedMaterial};

pub mod generator;

pub struct TerrainPlugin;

impl Plugin for TerrainPlugin {
    fn build(&self, app: &mut App) {
        // Register the extended material pipeline into Bevy's render graph
        app.add_plugins(MaterialPlugin::<ExtendedMaterial<StandardMaterial, ExtensionTerreno>>::default());
        app.add_systems(Startup, generator::spawn_terrain_pbr);
    }
}