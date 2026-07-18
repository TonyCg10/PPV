use bevy::prelude::*;

mod windows;
mod camera;
mod economy;
mod market;
mod plans;
mod routing;
mod startstate;
mod tech;
mod suitability;
mod terrain;
mod territory;
mod urbanism;

use windows::WindowsPlugin;
use camera::CameraPlugin;
use economy::EconomyPlugin;
use routing::RoutingPlugin;
use suitability::SuitabilityPlugin;
use terrain::TerrainPlugin;
use territory::TerritoryPlugin;
use urbanism::UrbanismPlugin;

fn main() {
    let mut app = App::new();
    // Deep-ocean clear colour: coastline seams (where terrain and water are both
    // semi-transparent for AA) blend into water instead of a dark void.
    app.insert_resource(ClearColor(Color::srgb(0.13, 0.34, 0.47)));
    app.add_plugins(DefaultPlugins.build().disable::<WindowPlugin>())
        .add_plugins(WindowsPlugin)
        .add_plugins(CameraPlugin)
        .add_plugins(TerrainPlugin)
        .add_plugins(TerritoryPlugin)
        .add_plugins(UrbanismPlugin)
        .add_plugins(SuitabilityPlugin)
        .add_plugins(RoutingPlugin)
        .add_plugins(EconomyPlugin);

    // Debug: if PPV_SHOT is set, capture the framebuffer to that path after a
    // short delay (enough for chunks to stream/load) and exit. Robust against
    // window-manager stacking, unlike external screenshotters.
    if std::env::var("PPV_SHOT").is_ok() {
        app.add_systems(Update, debug_screenshot);
    }

    app.run();
}

fn debug_screenshot(
    time: Res<Time>,
    mut commands: Commands,
    mut elapsed: Local<f32>,
    mut shot: Local<bool>,
) {
    let at = std::env::var("PPV_SHOT_T").ok().and_then(|s| s.parse().ok()).unwrap_or(9.0);
    *elapsed += time.delta_secs();
    if !*shot && *elapsed > at {
        if let Ok(path) = std::env::var("PPV_SHOT") {
            use bevy::render::view::screenshot::{save_to_disk, Screenshot};
            eprintln!("[SHOT] capturing to {path} at t={:.1}", *elapsed);
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(path));
            *shot = true;
        }
    }
}
