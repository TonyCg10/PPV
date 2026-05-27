use bevy::prelude::*;

mod windows;
mod camera;
mod terrain;

use windows::WindowsPlugin;
use camera::CameraPlugin;
use terrain::TerrainPlugin;

fn main() {
    App::new()
        // Core Bevy features minus default window setups
        .add_plugins(DefaultPlugins.build().disable::<WindowPlugin>())
        // Custom project architecture modules
        .add_plugins(WindowsPlugin)
        .add_plugins(CameraPlugin)
        .add_plugins(TerrainPlugin)
        .run();
}