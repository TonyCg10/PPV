//! Quadtree terrain streaming.
//!
//! The world is a tile pyramid (tools/07_generate_quadtree.py): level L has
//! 2^(L+1) x 2^L square tiles of (20000/2^L) km. Every frame we walk the tree
//! from the root and select tiles whose size/distance ratio is appropriate;
//! deeper levels exist only where the pipeline generated them (the manifest),
//! elsewhere the parent tile is used — that is how region-only detail (Cuba
//! L6/L7) coexists with global coverage (L0..L5).
//!
//! Inter-level T-junction cracks are hidden with mesh SKIRTS: a ring of edge
//! vertices duplicated at mesh y = -depth. The vertex shader displaces them
//! like their parent edge vertex, so they hang below the surface and fill any
//! gap against the neighbouring tile.

use bevy::asset::RenderAssetUsages;
use bevy::image::{
    ImageAddressMode, ImageFilterMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor,
};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use std::collections::{HashMap, HashSet};

use super::generator::{TerrainMaterial, TerrainMaterialUniform};
use crate::camera::StrategyCamera;

// x5: with per-pixel hillshading carrying relief readability, high exaggeration
// only turns steep real slopes (Escambray scarp ~50°) into 85° cliff walls at
// L7 detail. pub: urbanism.rs uses it for overlay heights.
pub const RELIEF_EXAGGERATION: f32 = 5.0;

// One texture repeat every TEXTURE_TILE_KM of ground, at EVERY level, so the
// perceived ground scale is constant and never pops between levels.
pub const TEXTURE_TILE_KM: f32 = 0.45;

const WORLD_W: f32 = 40000.0;
const WORLD_H: f32 = 20000.0;
const QUAD_MAX_LEVEL: u8 = 7;
// Refine a tile while camera distance < size * REFINE_FACTOR. Larger pushes
// level transitions further from the camera (residual height mismatches
// between levels become sub-pixel) at the cost of more tiles in flight.
const REFINE_FACTOR: f32 = 2.0;

// === COMPONENTS / RESOURCES =====================================================

/// The always-present geopolitical overlay plane (political map + world water).
#[derive(Component)]
pub struct Nivel3Mesh;

/// A quadtree tile address. `row`/`col` count from the NORTH-WEST corner.
#[derive(Component, Debug, Hash, Eq, PartialEq, Clone, Copy)]
pub struct QuadTile {
    pub level: u8,
    pub row: u16,
    pub col: u16,
}

impl QuadTile {
    pub fn size_km(&self) -> f32 {
        WORLD_H / (1u32 << self.level) as f32
    }
    pub fn min_x(&self) -> f32 {
        -WORLD_W / 2.0 + self.col as f32 * self.size_km()
    }
    pub fn min_z(&self) -> f32 {
        -WORLD_H / 2.0 + self.row as f32 * self.size_km()
    }
    /// Tile files are named south-first (GIS convention).
    pub fn file_row(&self) -> u16 {
        (1u16 << self.level) - 1 - self.row
    }
    pub fn layer_path(&self, layer: &str) -> String {
        format!(
            "maps/quad/L{}/tile_r{:03}_c{:03}_{}.png",
            self.level,
            self.file_row(),
            self.col,
            layer
        )
    }
}

/// Tiles that exist on disk, keyed (level, north_row, col).
#[derive(Resource, Default)]
pub struct QuadManifest(pub HashSet<(u8, u16, u16)>);

/// The selection of the current frame — water streaming mirrors it.
#[derive(Resource, Default)]
pub struct SelectedTiles(pub HashSet<QuadTile>);

#[derive(Resource, Default)]
pub struct ChunkCache {
    pub active: HashMap<QuadTile, Entity>,
    /// Set once urbanism::PaintMaps exists and every tile material binds it.
    pub has_paint: bool,
}

#[derive(Resource)]
pub struct MapZoomController {
    pub altitude: f32,
}

impl Default for MapZoomController {
    fn default() -> Self {
        Self { altitude: 800.0 }
    }
}

// === PLUGIN =====================================================================

pub struct TerrainLodPlugin;

impl Plugin for TerrainLodPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<MapZoomController>();
        app.init_resource::<QuadManifest>();
        app.init_resource::<SelectedTiles>();
        app.init_resource::<ChunkCache>();
        app.add_systems(Startup, load_manifest);
        // With the single-piece region renderer active, tile streaming is off:
        // one continuous mesh has no LOD borders to disagree at. The streamer
        // stays for the future whole-globe scope.
        if super::region::region_meta().is_some() {
            app.add_systems(Update, (update_altitude, update_terrain_materials).chain());
        } else {
            app.add_systems(
                Update,
                (update_altitude, update_terrain_materials, stream_quad_tiles).chain(),
            );
        }
    }
}

// === SYSTEMS ====================================================================

fn load_manifest(mut manifest: ResMut<QuadManifest>) {
    let root = std::env::var("BEVY_ASSET_ROOT").unwrap_or_else(|_| ".".into());
    let path = std::path::Path::new(&root).join("assets/maps/quad/quad_manifest.txt");
    match std::fs::read_to_string(&path) {
        Ok(s) => {
            for line in s.lines() {
                let mut it = line.split_whitespace();
                let (Some(l), Some(fr), Some(c)) = (it.next(), it.next(), it.next()) else {
                    continue;
                };
                let (Ok(l), Ok(fr), Ok(c)) = (l.parse::<u8>(), fr.parse::<u16>(), c.parse::<u16>())
                else {
                    continue;
                };
                let rows = 1u16 << l;
                manifest.0.insert((l, rows - 1 - fr, c));
            }
            println!("[QUAD] Manifiesto: {} tiles", manifest.0.len());
        }
        Err(_) => println!("[QUAD] Sin quad_manifest.txt — ejecuta tools/07_generate_quadtree.py"),
    }
}

fn update_altitude(
    camera_query: Query<&Transform, With<StrategyCamera>>,
    mut zoom_ctrl: ResMut<MapZoomController>,
) {
    if let Some(cam_tf) = camera_query.iter().next() {
        // Only write on real change: a ResMut write every frame marks the
        // resource changed, defeating the is_changed() gates downstream and
        // forcing every terrain/water material to re-upload each frame.
        if zoom_ctrl.altitude != cam_tf.translation.y {
            zoom_ctrl.altitude = cam_tf.translation.y;
        }
    }
}

fn update_terrain_materials(
    zoom_ctrl: Res<MapZoomController>,
    mut materials: ResMut<Assets<TerrainMaterial>>,
) {
    if !zoom_ctrl.is_changed() {
        return;
    }
    for (_, mat) in materials.iter_mut() {
        mat.datos.camera_altitude = zoom_ctrl.altitude;
    }
}

/// Walk the quadtree, selecting the finest available tiles for the camera.
fn select_into(
    cam: Vec3,
    manifest: &HashSet<(u8, u16, u16)>,
    level: u8,
    row: u16,
    col: u16,
    out: &mut HashSet<QuadTile>,
) {
    let size = WORLD_H / (1u32 << level) as f32;
    let min_x = -WORLD_W / 2.0 + col as f32 * size;
    let min_z = -WORLD_H / 2.0 + row as f32 * size;
    let cx = cam.x.clamp(min_x, min_x + size);
    let cz = cam.z.clamp(min_z, min_z + size);
    let d = ((cam.x - cx).powi(2) + (cam.z - cz).powi(2) + cam.y * cam.y).sqrt();

    if level < QUAD_MAX_LEVEL && d < size * REFINE_FACTOR {
        let (l2, r2, c2) = (level + 1, row * 2, col * 2);
        let kids = [(r2, c2), (r2, c2 + 1), (r2 + 1, c2), (r2 + 1, c2 + 1)];
        if kids.iter().all(|(r, c)| manifest.contains(&(l2, *r, *c))) {
            for (r, c) in kids {
                select_into(cam, manifest, l2, r, c, out);
            }
            return;
        }
    }
    if manifest.contains(&(level, row, col)) {
        out.insert(QuadTile { level, row, col });
    }
}

/// Flat grid mesh with a skirt ring: edge vertices duplicated `skirt` below,
/// sharing the edge UV, so the displaced surface gets a downward apron that
/// hides cracks against neighbours at other levels.
fn tile_mesh(size: f32, subdiv: usize, skirt: f32) -> Mesh {
    let n = subdiv + 1;
    let step = size / subdiv as f32;
    let half = size / 2.0;

    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(n * n + 4 * n);
    let mut uvs: Vec<[f32; 2]> = Vec::with_capacity(n * n + 4 * n);
    let mut normals: Vec<[f32; 3]> = Vec::with_capacity(n * n + 4 * n);
    let mut indices: Vec<u32> = Vec::new();

    for j in 0..n {
        for i in 0..n {
            positions.push([-half + i as f32 * step, 0.0, -half + j as f32 * step]);
            uvs.push([i as f32 / subdiv as f32, j as f32 / subdiv as f32]);
            normals.push([0.0, 1.0, 0.0]);
        }
    }
    let idx = |i: usize, j: usize| (j * n + i) as u32;
    for j in 0..subdiv {
        for i in 0..subdiv {
            let (a, b, c, d) = (idx(i, j), idx(i + 1, j), idx(i, j + 1), idx(i + 1, j + 1));
            indices.extend_from_slice(&[a, c, d, a, d, b]);
        }
    }

    // Skirt: duplicate each border vertex at y = -skirt and stitch quads
    // (both windings so culling never hides them).
    let mut ring: Vec<(u32, u32)> = Vec::new(); // (top index, bottom index)
    let border: Vec<(usize, usize)> = (0..n)
        .map(|i| (i, 0))
        .chain((1..n).map(|j| (n - 1, j)))
        .chain((0..n - 1).rev().map(|i| (i, n - 1)))
        .chain((1..n - 1).rev().map(|j| (0, j)))
        .collect();
    for &(i, j) in &border {
        let top = idx(i, j);
        let p = positions[top as usize];
        positions.push([p[0], -skirt, p[2]]);
        uvs.push(uvs[top as usize]);
        normals.push([0.0, 1.0, 0.0]);
        ring.push((top, (positions.len() - 1) as u32));
    }
    for k in 0..ring.len() {
        let (t0, b0) = ring[k];
        let (t1, b1) = ring[(k + 1) % ring.len()];
        indices.extend_from_slice(&[t0, b0, b1, t0, b1, t1]);
        indices.extend_from_slice(&[t0, b1, b0, t0, t1, b1]);
    }

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

fn load_r16(asset_server: &AssetServer, path: String) -> Handle<Image> {
    asset_server.load_with_settings(path, |settings: &mut ImageLoaderSettings| {
        settings.is_srgb = false;
        settings.texture_format = Some(TextureFormat::R16Unorm);
        settings.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
            address_mode_u: ImageAddressMode::ClampToEdge,
            address_mode_v: ImageAddressMode::ClampToEdge,
            mag_filter: ImageFilterMode::Linear,
            min_filter: ImageFilterMode::Linear,
            ..default()
        });
    })
}

pub fn stream_quad_tiles(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<TerrainMaterial>>,
    manifest: Res<QuadManifest>,
    mut selected: ResMut<SelectedTiles>,
    zoom_ctrl: Res<MapZoomController>,
    camera_query: Query<&GlobalTransform, With<StrategyCamera>>,
    mut cache: ResMut<ChunkCache>,
    paint_maps: Option<Res<crate::urbanism::PaintMaps>>,
) {
    let Some(cam_tf) = camera_query.iter().next() else {
        return;
    };
    if manifest.0.is_empty() {
        return;
    }
    let cam = cam_tf.translation();

    // Once the paint maps exist, respawn everything so every tile material
    // binds them (tiles spawned earlier have a None binding baked in).
    if paint_maps.is_some() && !cache.has_paint {
        for (_, e) in cache.active.drain() {
            commands.entity(e).despawn();
        }
        cache.has_paint = true;
    }

    let mut desired: HashSet<QuadTile> = HashSet::new();
    select_into(cam, &manifest.0, 0, 0, 0, &mut desired);
    select_into(cam, &manifest.0, 0, 0, 1, &mut desired);

    // DEMO SCOPE: Cuba alone in open sea. Only tiles touching the region bbox
    // (with a generous sea margin) stream; everywhere else the global water
    // plane + ClearColor read as endless ocean.
    const DEMO_X0: f32 = -9950.0;
    const DEMO_X1: f32 = -7750.0;
    const DEMO_Z0: f32 = -3050.0;
    const DEMO_Z1: f32 = -1730.0;
    desired.retain(|t| {
        let s = t.size_km();
        t.min_x() < DEMO_X1 && t.min_x() + s > DEMO_X0
            && t.min_z() < DEMO_Z1 && t.min_z() + s > DEMO_Z0
    });

    // Despawn tiles no longer selected.
    let current: Vec<QuadTile> = cache.active.keys().copied().collect();
    for tile in current {
        if !desired.contains(&tile) {
            if let Some(e) = cache.active.remove(&tile) {
                commands.entity(e).despawn();
            }
        }
    }

    // Spawn new tiles.
    for tile in desired.iter().copied() {
        if cache.active.contains_key(&tile) {
            continue;
        }
        let size = tile.size_km();
        let center_x = tile.min_x() + size / 2.0;
        let center_z = tile.min_z() + size / 2.0;

        let subdiv = match tile.level {
            0..=3 => 64,
            _ => 128,
        };
        // Just enough to cover inter-level sampling mismatch. Oversized skirts
        // (the old 2% of tile size) became visible cliff walls: tan "sea
        // cliffs" hanging below coastlines and striped ramparts on mountains.
        // Min raised 1.0 -> 2.5: on ×5-exaggerated slopes adjacent levels can
        // disagree by >1 unit, which opened visible cracks between chunks.
        let skirt = (size * 0.004).clamp(2.5, 10.0);
        let mesh = tile_mesh(size, subdiv, skirt);

        let splat_handle: Handle<Image> = asset_server.load_with_settings(
            tile.layer_path("splat"),
            |settings: &mut ImageLoaderSettings| {
                settings.is_srgb = false;
                settings.texture_format = Some(TextureFormat::Rgba8Unorm);
                // NEAREST: the fragment shader decodes biomes by nearest colour;
                // hardware blending would create unmatched in-between colours.
                settings.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                    address_mode_u: ImageAddressMode::ClampToEdge,
                    address_mode_v: ImageAddressMode::ClampToEdge,
                    mag_filter: ImageFilterMode::Nearest,
                    min_filter: ImageFilterMode::Nearest,
                    ..default()
                });
            },
        );
        let water_handle = load_r16(&asset_server, tile.layer_path("water_sdf"));
        let height_handle = load_r16(&asset_server, tile.layer_path("height"));

        let chunk_uv_scale_x = size / WORLD_W;
        let chunk_uv_scale_y = size / WORLD_H;
        let chunk_uv_offset_x = (tile.min_x() + WORLD_W / 2.0) / WORLD_W;
        let chunk_uv_offset_y = (tile.min_z() + WORLD_H / 2.0) / WORLD_H;
        let base_uv_x = WORLD_W / TEXTURE_TILE_KM;
        let base_uv_y = WORLD_H / TEXTURE_TILE_KM;

        let mat = TerrainMaterial {
            base_color_texture: None,
            heightmap: Some(height_handle),
            water_mask: Some(water_handle),
            splatmap: Some(splat_handle),
            zone_map: paint_maps.as_ref().map(|p| p.zones.clone()),
            division_map: paint_maps.as_ref().map(|p| p.divisions.clone()),
            road_map: paint_maps.as_ref().map(|p| p.roads.clone()),
            guide_map: None,
            guide_map2: None,
            datos: TerrainMaterialUniform {
                escala_relieve: RELIEF_EXAGGERATION,
                uv_scale_x: base_uv_x * chunk_uv_scale_x,
                uv_scale_y: base_uv_y * chunk_uv_scale_y,
                modo_zoom: 2.0,
                camera_altitude: zoom_ctrl.altitude,
                chunk_uv_offset_x,
                chunk_uv_offset_y,
                chunk_uv_scale_x,
                chunk_uv_scale_y,
                _padding1: tile.level as f32, // tile level (sand band gate)
                // 1.0 once the real paint maps are bound (a None binding falls
                // back to a white texture, which would read as painted-white).
                _padding2: if paint_maps.is_some() { 1.0 } else { 0.0 },
                _padding3: 0.0,
                ..default()
            },
        };

        let entity = commands
            .spawn((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(materials.add(mat)),
                Transform::from_xyz(center_x, 0.0, center_z),
                tile,
            ))
            .id();
        cache.active.insert(tile, entity);
    }

    selected.0 = desired;
}
