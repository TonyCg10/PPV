use bevy::prelude::*;
use bevy::window::{PresentMode, WindowTheme, WindowResolution};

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
                ..default()
            }),
            ..default()
        };
        
        app.add_plugins(window_plugin);
    }
}