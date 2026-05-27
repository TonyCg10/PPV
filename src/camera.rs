use bevy::prelude::*;
use bevy::light::{CascadeShadowConfigBuilder, GlobalAmbientLight}; 

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(GlobalAmbientLight {
            color: Color::linear_rgb(0.8, 0.8, 1.0),
            brightness: 500.0,
            ..default()
        });

        app.add_systems(Startup, inicializar_camara);
    }
}

fn inicializar_camara(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        Msaa::Sample4,
        Transform::from_xyz(0.0, 500.0, 600.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    commands.spawn((
        DirectionalLight {
            illuminance: 4500.0, 
            shadows_enabled: true,
            ..default()
        },
        CascadeShadowConfigBuilder {
            maximum_distance: 2000.0, 
            ..default()
        }
        .build(),
        Transform::from_rotation(Quat::from_euler(
            EulerRot::XYZ,
            -std::f32::consts::FRAC_PI_4, 
            std::f32::consts::FRAC_PI_4,  
            0.0,
        )),
    ));
}