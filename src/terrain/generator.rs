use bevy::prelude::*;
use bevy::reflect::TypePath;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use bevy::pbr::Material;
use bevy::image::{ImageLoaderSettings, ImageSampler, ImageAddressMode, ImageSamplerDescriptor};

// === CUSTOM TERRAIN MATERIAL ===
#[derive(Clone, Default, Debug, ShaderType)]
pub struct TerrainMaterialUniform {
    pub escala_relieve: f32,
    pub uv_scale_x: f32,
    pub uv_scale_y: f32,
    pub modo_zoom: f32,
    pub camera_altitude: f32,
    pub chunk_uv_offset_x: f32,
    pub chunk_uv_offset_y: f32,
    pub chunk_uv_scale_x: f32,
    pub chunk_uv_scale_y: f32,
    pub _padding1: f32,
    pub _padding2: f32,
    pub _padding3: f32,
    // --- Phase 2a M3 guides (suitability wash, ghost anchors, brush ring) ---
    /// x = guide channel (0 build, 1 farm, 2 harbor, 3 scenic),
    /// y = wash strength (0 = off), z = ghost-anchor gate, w = unused.
    pub guide: Vec4,
    /// Brush ring: x,y = world x,z; z = radius km (0 = off); w = 1 valid.
    pub brush: Vec4,
    /// Harbor anchor sites: x,y = world x,z; z = radius km; w = 1 active.
    pub anchors: [Vec4; 12],
    /// M0.5 border emphasis while a political polygon tool + snap magnet are
    /// live: x = layer (0 off, 1 division, 2 partition), y = strength. Makes
    /// the frontier you can pin to THICK and lit (Toni: "two partitions share
    /// one very small line — thicker, and gets light when selected + pinning").
    pub border_hi: Vec4,
}

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct TerrainMaterial {
    // 0: Political Map (global base)
        #[texture(0)] #[sampler(1)] pub base_color_texture: Option<Handle<Image>>,

    // 2: Heightmap (per-chunk 16-bit elevation, R16Unorm). None on the L3 plane.
    #[texture(2)] #[sampler(3)] pub heightmap: Option<Handle<Image>>,

    // 8: Water mask (per-chunk SDF tiles for LOD levels)
    #[texture(8)] #[sampler(9)] pub water_mask: Option<Handle<Image>>,

    // 10: Uniform
    #[uniform(10)] pub datos: TerrainMaterialUniform,

    // 11: Splatmap
    #[texture(11)] #[sampler(12)] pub splatmap: Option<Handle<Image>>,

    // 61-64: painted layer (urbanism zones + divisions) — region-sized RGBA
    // maps from urbanism::PaintMaps, sampled by world position in the shader.
    #[texture(61)] #[sampler(62)] pub zone_map: Option<Handle<Image>>,
    #[texture(63)] #[sampler(64)] pub division_map: Option<Handle<Image>>,
    // 65-66: road stroke distance field (vector roads, constant-width ink).
    #[texture(65)] #[sampler(66)] pub road_map: Option<Handle<Image>>,
    // 67-68: suitability guide (R build / G farm-caña / B harbor / A scenic),
    // bound by suitability::update_guides; hatch/glow gated by datos.guide.
    #[texture(67)] #[sampler(68)] pub guide_map: Option<Handle<Image>>,
    // 69-70: per-exploit guide (R café / G madera / B cantera).
    #[texture(69)] #[sampler(70)] pub guide_map2: Option<Handle<Image>>,
}

impl Material for TerrainMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/terrain_height.wgsl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "shaders/terrain_fragment.wgsl".into()
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
}

// === SPAWN FUNCTION ===
pub fn spawn_terrain_pbr(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<TerrainMaterial>>,
) {
    println!(" [TERRAIN] Iniciando spawn del terreno...");

    // === CREAR MALLA ===
    let global_scale_multiplier = 20.0;
    let dimension_x = 2000.0 * global_scale_multiplier;
    let dimension_z = 1000.0 * global_scale_multiplier;
    let subdivisions = 512;
    println!(" [TERRAIN] Malla: {}x{} con {} subdivisiones", dimension_x, dimension_z, subdivisions);

    let malla_plano = Plane3d::default()
        .mesh()
        .size(dimension_x, dimension_z)
        .subdivisions(subdivisions);

    let mesh_handle = meshes.add(malla_plano);

    // Ground colour is procedural (gouache palette in terrain_fragment.wgsl) —
    // no photo textures. See director/05-art-direction.md.

    // Political map
    println!(" [TERRAIN] Cargando textura mapa politico...");
    // Pipeline-generated 8k political map (blue ocean so the L3 shader's water
    // test fires; the old web 8k had black oceans). Regenerate via
    // tools/05_generate_political.py.
    let political_map_handle: Handle<Image> = asset_server.load_with_settings(
        "maps/international_political.png",
        |settings: &mut ImageLoaderSettings| {
            settings.is_srgb = true;
            settings.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                address_mode_u: ImageAddressMode::ClampToEdge,
                address_mode_v: ImageAddressMode::ClampToEdge,
                ..Default::default()
            });
        },
    );

    // === CREAR MATERIAL (Nivel 3 — geopolitical, political map only) ===
    println!(" [TERRAIN] Creando TerrainMaterial para nivel 3...");
    let material = TerrainMaterial {
        base_color_texture: Some(political_map_handle.clone()),
        heightmap: None,
        water_mask: None,
        splatmap: None,

        zone_map: None,
        division_map: None,
        road_map: None,
        guide_map: None,
        guide_map2: None,

        datos: TerrainMaterialUniform {
            // L3 global plane is flat: 0 disables vertex displacement (its
            // heightmap is None -> a white fallback that would otherwise spike).
            escala_relieve: 0.0,
            uv_scale_x: 50.0,
            uv_scale_y: 25.0,
            modo_zoom: 0.0,
            camera_altitude: 1000.0,
            chunk_uv_offset_x: 0.0,
            chunk_uv_offset_y: 0.0,
            chunk_uv_scale_x: 1.0,
            chunk_uv_scale_y: 1.0,
            _padding1: 0.0,
            _padding2: 0.0,
            _padding3: 0.0,
            ..default()
        },
    };

    let material_handle = materials.add(material);

    // === SPAWNEAR ===
    println!(" [TERRAIN] Spawneando entidad de terreno...");
    commands.spawn((
        Mesh3d(mesh_handle),
        MeshMaterial3d(material_handle),
        Transform::from_xyz(0.0, 0.0, 0.0),
        crate::terrain::lod::Nivel3Mesh,
    ));

    println!(" [TERRAIN] Terreno spawneado exitosamente.");
}
