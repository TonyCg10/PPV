use bevy::prelude::*;
use bevy::window::{PresentMode, WindowTheme, WindowResolution, WindowLevel};

pub struct WindowsPlugin;

impl Plugin for WindowsPlugin {
    fn build(&self, app: &mut App) {
        let window_plugin = WindowPlugin {
            primary_window: Some(Window {
                title: "Project Plus Ultra - Motor 2.5D PBR".into(),
                name: Some("plus_ultra_app".into()),
                resolution: WindowResolution::new(1280, 720),
                present_mode: PresentMode::AutoVsync,
                window_theme: Some(WindowTheme::Dark),
                // Debug convenience: keep the window in front so screenshots are
                // reliable regardless of WM stacking.
                window_level: if std::env::var("PPV_TOP").is_ok() { WindowLevel::AlwaysOnTop } else { WindowLevel::Normal },
                ..default()
            }),
            ..default()
        };
        
        app.add_plugins(window_plugin);
    }
}