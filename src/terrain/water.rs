use super::lod::{MapZoomController, QuadTile, SelectedTiles};
use bevy::image::{
    ImageAddressMode, ImageFilterMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor,
};
use bevy::pbr::Material;
use bevy::prelude::*;
use bevy::reflect::TypePath;
use bevy::render::render_resource::{AsBindGroup, ShaderType, TextureFormat};
use bevy::shader::ShaderRef;
use std::collections::HashMap;

// === WATER UNIFORM ===
#[derive(Clone, Default, Debug, ShaderType)]
pub struct WaterUniform {
    pub modo_zoom: f32,
    pub camera_altitude: f32,
    pub uv_scale_x: f32,
    pub uv_scale_y: f32,
    pub chunk_uv_offset_x: f32,
    pub chunk_uv_offset_y: f32,
    pub chunk_uv_scale_x: f32,
    pub chunk_uv_scale_y: f32,
    pub _padding1: f32,
    pub _padding2: f32,
    pub _padding3: f32,
}

// === WATER MATERIAL ===
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct WaterMaterial {
    #[texture(0)]
    #[sampler(1)]
    pub water_sdf: Option<Handle<Image>>,
    #[uniform(2)]
    pub datos: WaterUniform,
}

impl Material for WaterMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/water.wgsl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "shaders/water.wgsl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
}

// === CACHE ===
#[derive(Resource, Default)]
pub struct WaterChunkCache {
    pub active: HashMap<QuadTile, Entity>,
}

// === PLUGIN ===
pub struct WaterPlugin;

impl Plugin for WaterPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<WaterMaterial>::default());
        app.init_resource::<WaterChunkCache>();
        app.add_systems(Startup, spawn_water_plane);
        app.add_systems(Update, update_water_materials);
        app.add_systems(
            Update,
            stream_water_tiles.after(super::lod::stream_quad_tiles),
        );
    }
}

// Keep every water material's camera_altitude in sync with the camera.
fn update_water_materials(
    zoom_ctrl: Res<MapZoomController>,
    mut materials: ResMut<Assets<WaterMaterial>>,
) {
    // iter_mut marks every material changed (full GPU re-upload); only pay
    // that when the altitude actually moved.
    if !zoom_ctrl.is_changed() {
        return;
    }
    for (_, mat) in materials.iter_mut() {
        mat.datos.camera_altitude = zoom_ctrl.altitude;
    }
}

// === STARTUP: GLOBAL FAR-VIEW WATER PLANE ===
fn spawn_water_plane(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<WaterMaterial>>,
) {
    let mesh = Plane3d::default().mesh().size(40000.0, 20000.0).subdivisions(64);

    let material = WaterMaterial {
        water_sdf: None,
        datos: WaterUniform {
            modo_zoom: 0.0,
            camera_altitude: 1000.0,
            uv_scale_x: 1.0,
            uv_scale_y: 1.0,
            chunk_uv_offset_x: 0.0,
            chunk_uv_offset_y: 0.0,
            chunk_uv_scale_x: 1.0,
            chunk_uv_scale_y: 1.0,
            _padding1: 0.0,
            _padding2: 0.0,
            _padding3: 0.0,
        },
    };

    commands.spawn((
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(materials.add(material)),
        // Just below sea level (terrain coast sits at y=0); a bigger gap opens a
        // parallax sliver of clear colour at the shoreline.
        Transform::from_xyz(0.0, -0.02, 0.0),
        crate::terrain::lod::Nivel3Mesh,
    ));
}

// === UPDATE: WATER TILES MIRROR THE TERRAIN QUADTREE SELECTION ===
fn stream_water_tiles(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<WaterMaterial>>,
    selected: Res<SelectedTiles>,
    zoom_ctrl: Res<MapZoomController>,
    mut cache: ResMut<WaterChunkCache>,
) {
    // Coarse levels are covered by the global plane; detailed shoreline water
    // only matters from mid-zoom in.
    let wanted: Vec<QuadTile> = selected
        .0
        .iter()
        .copied()
        .filter(|t| t.level >= 3)
        .collect();

    let current: Vec<QuadTile> = cache.active.keys().copied().collect();
    for tile in current {
        if !wanted.contains(&tile) {
            if let Some(e) = cache.active.remove(&tile) {
                commands.entity(e).despawn();
            }
        }
    }

    for tile in wanted {
        if cache.active.contains_key(&tile) {
            continue;
        }
        let size = tile.size_km();
        let center_x = tile.min_x() + size / 2.0;
        let center_z = tile.min_z() + size / 2.0;

        let sdf_handle: Handle<Image> = asset_server.load_with_settings(
            tile.layer_path("water_sdf"),
            |settings: &mut ImageLoaderSettings| {
                settings.is_srgb = false;
                settings.texture_format = Some(TextureFormat::R16Unorm);
                settings.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                    address_mode_u: ImageAddressMode::ClampToEdge,
                    address_mode_v: ImageAddressMode::ClampToEdge,
                    mag_filter: ImageFilterMode::Linear,
                    min_filter: ImageFilterMode::Linear,
                    ..default()
                });
            },
        );

        let material = WaterMaterial {
            water_sdf: Some(sdf_handle),
            datos: WaterUniform {
                modo_zoom: 2.0,
                camera_altitude: zoom_ctrl.altitude,
                // Wave-noise density: one repeat per ~40 km at every level.
                uv_scale_x: size / 40.0,
                uv_scale_y: size / 40.0,
                chunk_uv_offset_x: (tile.min_x() + 20000.0) / 40000.0,
                chunk_uv_offset_y: (tile.min_z() + 10000.0) / 20000.0,
                chunk_uv_scale_x: size / 40000.0,
                chunk_uv_scale_y: size / 20000.0,
                _padding1: tile.level as f32,
                _padding2: 0.0,
                _padding3: 0.0,
            },
        };

        let entity = commands
            .spawn((
                Mesh3d(meshes.add(Plane3d::default().mesh().size(size, size).subdivisions(16))),
                MeshMaterial3d(materials.add(material)),
                Transform::from_xyz(center_x, -0.02, center_z),
                tile,
            ))
            .id();
        cache.active.insert(tile, entity);
    }
}
