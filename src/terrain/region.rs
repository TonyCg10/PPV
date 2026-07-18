//! Single-piece region renderer (the demo architecture, 2026-07-15).
//!
//! Instead of streaming quadtree tiles, the whole region (Cuba) renders as a
//! fixed grid of same-resolution mesh patches that all sample the SAME three
//! region-wide rasters (height / splat / water SDF, produced by script 07).
//! Same resolution + shared texels at patch borders = edges agree exactly:
//! no seams, no skirts, no LOD pops, no floating mountains — the failure
//! modes of chunked LOD simply cannot occur. Patches exist only for frustum
//! culling; all-ocean patches are skipped at generation time (region_meta).
//!
//! The quadtree streamer (lod.rs) stays in the codebase for the future
//! whole-globe scope; it is disabled whenever region_meta.txt exists.

use bevy::image::{
    ImageAddressMode, ImageFilterMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor,
};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::asset::RenderAssetUsages;
use bevy::camera::primitives::Aabb;
use bevy::render::render_resource::TextureFormat;

use super::generator::{TerrainMaterial, TerrainMaterialUniform};
use super::lod::{MapZoomController, TEXTURE_TILE_KM};
use super::water::{WaterMaterial, WaterUniform};
use crate::urbanism::PaintMaps;

/// Vertex every N raster texels (2 -> ~0.61 km between vertices at L7 res).
const VERTS_EVERY_PX: usize = 2;

pub struct RegionMeta {
    pub x0: f32,
    pub z0: f32,
    pub w: f32,
    pub h: f32,
    pub wpx: usize,
    pub hpx: usize,
    pub pc: usize,
    pub pr: usize,
    pub land: Vec<Vec<bool>>,
}

pub fn region_meta() -> Option<RegionMeta> {
    let root = std::env::var("BEVY_ASSET_ROOT").unwrap_or_else(|_| ".".into());
    let path = std::path::Path::new(&root).join("assets/maps/region/region_meta.txt");
    let s = std::fs::read_to_string(path).ok()?;
    let mut lines = s.lines();
    let head: Vec<f64> = lines
        .next()?
        .split_whitespace()
        .filter_map(|t| t.parse().ok())
        .collect();
    if head.len() != 8 {
        return None;
    }
    let land = lines
        .map(|l| l.trim().chars().map(|c| c == '1').collect())
        .filter(|v: &Vec<bool>| !v.is_empty())
        .collect();
    Some(RegionMeta {
        x0: head[0] as f32,
        z0: head[1] as f32,
        w: head[2] as f32,
        h: head[3] as f32,
        wpx: head[4] as usize,
        hpx: head[5] as usize,
        pc: head[6] as usize,
        pr: head[7] as usize,
        land,
    })
}

/// Shared material for every patch (one bind group for the whole country).
#[derive(Resource)]
pub struct RegionMaterial(pub Handle<TerrainMaterial>);

/// Raster handles shared with the sim (urbanism reads heights from the same
/// image the renderer displaces with — one grid, one source of truth; the
/// suitability layer additionally decodes biomes from the splat).
#[derive(Resource)]
pub struct RegionRasters {
    pub height: Handle<Image>,
    pub splat: Handle<Image>,
    /// Water SDF (0.125 km/px, 0.5 = coast). The harbor suitability scores
    /// SDF-water, not the allTouched sim mask: the mask shreds pocket bays
    /// (Havana!) that the SDF keeps open — and the SDF is what players SEE.
    pub water_sdf: Handle<Image>,
}

pub fn spawn_region(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<TerrainMaterial>>,
    mut water_materials: ResMut<Assets<WaterMaterial>>,
    zoom_ctrl: Res<MapZoomController>,
) {
    let Some(meta) = region_meta() else {
        return;
    };

    // Chart mood: 0 = carta serena (calm, default), 1 = carta en guerra.
    // Driven by game state eventually; PPV_MOOD previews it today.
    let mood: f32 = std::env::var("PPV_MOOD")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.0);

    let r16 = |path: &str| -> Handle<Image> {
        asset_server.load_with_settings(path.to_string(), |s: &mut ImageLoaderSettings| {
            s.is_srgb = false;
            s.texture_format = Some(TextureFormat::R16Unorm);
            s.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                address_mode_u: ImageAddressMode::ClampToEdge,
                address_mode_v: ImageAddressMode::ClampToEdge,
                mag_filter: ImageFilterMode::Linear,
                min_filter: ImageFilterMode::Linear,
                ..default()
            });
        })
    };
    let height = r16("maps/region/region_height.png");
    let sdf = r16("maps/region/region_water_sdf.png");
    let splat: Handle<Image> = asset_server.load_with_settings(
        "maps/region/region_splat.png",
        |s: &mut ImageLoaderSettings| {
            s.is_srgb = false;
            s.texture_format = Some(TextureFormat::Rgba8Unorm);
            // NEAREST: biomes are decoded by nearest colour in the shader.
            s.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                address_mode_u: ImageAddressMode::ClampToEdge,
                address_mode_v: ImageAddressMode::ClampToEdge,
                mag_filter: ImageFilterMode::Nearest,
                min_filter: ImageFilterMode::Nearest,
                ..default()
            });
        },
    );
    commands.insert_resource(RegionRasters {
        height: height.clone(),
        splat: splat.clone(),
        water_sdf: sdf.clone(),
    });

    let chunk_uv_scale_x = meta.w / 40000.0;
    let chunk_uv_scale_y = meta.h / 20000.0;
    let mat = TerrainMaterial {
        base_color_texture: None,
        heightmap: Some(height),
        water_mask: Some(sdf.clone()),
        splatmap: Some(splat),
        zone_map: None,
        division_map: None,
        road_map: None,
        guide_map: None,
        guide_map2: None,
        datos: TerrainMaterialUniform {
            escala_relieve: super::lod::RELIEF_EXAGGERATION,
            uv_scale_x: (40000.0 / TEXTURE_TILE_KM) * chunk_uv_scale_x,
            uv_scale_y: (20000.0 / TEXTURE_TILE_KM) * chunk_uv_scale_y,
            modo_zoom: 2.0,
            camera_altitude: zoom_ctrl.altitude,
            chunk_uv_offset_x: (meta.x0 + 20000.0) / 40000.0,
            chunk_uv_offset_y: (meta.z0 + 10000.0) / 20000.0,
            chunk_uv_scale_x,
            chunk_uv_scale_y,
            _padding1: 7.0, // raster is L7-resolution (beach band gate >= 5)
            _padding2: 0.0, // paint maps not bound yet
            _padding3: mood,
            ..default()
        },
    };
    let mat_handle = materials.add(mat);
    commands.insert_resource(RegionMaterial(mat_handle.clone()));

    // Same-resolution patch grid; ocean-only patches were dropped by the
    // pipeline. Patch borders share raster texels -> identical edge heights.
    let patch_w = meta.w / meta.pc as f32;
    let patch_h = meta.h / meta.pr as f32;
    let px_per_patch_x = (meta.wpx - 1) / meta.pc;
    let px_per_patch_y = (meta.hpx - 1) / meta.pr;
    let mut patches = 0;
    for pr in 0..meta.pr {
        for pc in 0..meta.pc {
            if !meta.land[pr][pc] {
                continue;
            }
            let mesh = patch_mesh(&meta, pc, pr, px_per_patch_x, px_per_patch_y);
            let cx = meta.x0 + (pc as f32 + 0.5) * patch_w;
            let cz = meta.z0 + (pr as f32 + 0.5) * patch_h;
            commands.spawn((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(mat_handle.clone()),
                Transform::from_xyz(cx, 0.0, cz),
                // Mesh is flat at y=0 and displaced in the vertex shader; the
                // auto AABB would cull visible mountains. Inflate vertically.
                Aabb {
                    center: bevy::math::Vec3A::new(0.0, 20.0, 0.0),
                    half_extents: bevy::math::Vec3A::new(
                        patch_w * 0.5 + 1.0,
                        25.0,
                        patch_h * 0.5 + 1.0,
                    ),
                },
            ));
            patches += 1;
        }
    }

    // One region-wide water plane (bands, form-lines, foam); the global far
    // plane + ClearColor cover the open ocean beyond.
    let water = WaterMaterial {
        water_sdf: Some(sdf),
        datos: WaterUniform {
            modo_zoom: 2.0,
            camera_altitude: zoom_ctrl.altitude,
            uv_scale_x: meta.w / 40.0,
            uv_scale_y: meta.h / 40.0,
            chunk_uv_offset_x: (meta.x0 + 20000.0) / 40000.0,
            chunk_uv_offset_y: (meta.z0 + 10000.0) / 20000.0,
            chunk_uv_scale_x,
            chunk_uv_scale_y,
            _padding1: 7.0,
            _padding2: 0.0,
            _padding3: mood,
        },
    };
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(meta.w, meta.h).subdivisions(64))),
        MeshMaterial3d(water_materials.add(water)),
        Transform::from_xyz(meta.x0 + meta.w / 2.0, -0.02, meta.z0 + meta.h / 2.0),
    ));

    println!(
        "[REGION] Pieza única: {} parches de {:.0}x{:.0} km, malla continua sin costuras",
        patches, patch_w, patch_h
    );
}

fn patch_mesh(meta: &RegionMeta, pc: usize, pr: usize, ppx: usize, ppy: usize) -> Mesh {
    let nx = ppx / VERTS_EVERY_PX + 1;
    let ny = ppy / VERTS_EVERY_PX + 1;
    let patch_w = meta.w / meta.pc as f32;
    let patch_h = meta.h / meta.pr as f32;
    let (hw, hh) = (patch_w / 2.0, patch_h / 2.0);

    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(nx * ny);
    let mut uvs: Vec<[f32; 2]> = Vec::with_capacity(nx * ny);
    let mut normals: Vec<[f32; 3]> = Vec::with_capacity(nx * ny);
    let mut indices: Vec<u32> = Vec::with_capacity((nx - 1) * (ny - 1) * 6);

    for j in 0..ny {
        for i in 0..nx {
            positions.push([
                -hw + patch_w * i as f32 / (nx - 1) as f32,
                0.0,
                -hh + patch_h * j as f32 / (ny - 1) as f32,
            ]);
            // GLOBAL uv over the whole region raster: adjacent patches sample
            // the exact same texels along shared borders.
            let gpx = (pc * ppx + i * VERTS_EVERY_PX) as f32;
            let gpy = (pr * ppy + j * VERTS_EVERY_PX) as f32;
            uvs.push([gpx / (meta.wpx - 1) as f32, gpy / (meta.hpx - 1) as f32]);
            normals.push([0.0, 1.0, 0.0]);
        }
    }
    let idx = |i: usize, j: usize| (j * nx + i) as u32;
    for j in 0..ny - 1 {
        for i in 0..nx - 1 {
            let (a, b, c, d) = (idx(i, j), idx(i + 1, j), idx(i, j + 1), idx(i + 1, j + 1));
            indices.extend_from_slice(&[a, c, d, a, d, b]);
        }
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

/// Bind the urbanism paint maps into the shared material once they exist.
pub fn bind_paint_maps(
    paint: Option<Res<PaintMaps>>,
    region: Option<Res<RegionMaterial>>,
    mut materials: ResMut<Assets<TerrainMaterial>>,
    mut done: Local<bool>,
) {
    if *done {
        return;
    }
    let (Some(paint), Some(region)) = (paint, region) else {
        return;
    };
    if let Some(mat) = materials.get_mut(&region.0) {
        mat.zone_map = Some(paint.zones.clone());
        mat.division_map = Some(paint.divisions.clone());
        mat.road_map = Some(paint.roads.clone());
        mat.datos._padding2 = 1.0;
        *done = true;
    }
}
