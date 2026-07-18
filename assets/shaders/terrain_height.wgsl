#import bevy_pbr::{
    mesh_functions,
    forward_io::{Vertex, VertexOutput},
    view_transformations::position_world_to_clip,
}

// Per-chunk elevation tile (R16Unorm, 0..1). Sampled in the vertex stage to
// displace terrain height. Binding 2/3 matches TerrainMaterial in generator.rs.
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var heightmap_texture: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var heightmap_sampler: sampler;

// Water SDF (same tile the fragment stage clips with): used to taper the
// relief down to sea level near the shoreline.
@group(#{MATERIAL_BIND_GROUP}) @binding(8) var water_sdf_texture: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(9) var water_sdf_sampler: sampler;

// Uniform (binding 10) — we only need escala_relieve here, but the struct layout
// must match the fragment shader / Rust TerrainMaterialUniform exactly.
struct TerrainMaterialUniform {
    escala_relieve: f32,
    uv_scale_x: f32,
    uv_scale_y: f32,
    modo_zoom: f32,
    camera_altitude: f32,
    chunk_uv_offset_x: f32,
    chunk_uv_offset_y: f32,
    chunk_uv_scale_x: f32,
    chunk_uv_scale_y: f32,
    _padding1: f32,
    _padding2: f32,
    _padding3: f32,
}
@group(#{MATERIAL_BIND_GROUP}) @binding(10) var<uniform> datos: TerrainMaterialUniform;

// Elevation packing — keep in sync with tools/config.py (ELEV_MIN/ELEV_MAX) and
// lod.rs RELIEF_EXAGGERATION.
const ELEV_MIN: f32 = -11000.0;
const ELEV_RANGE: f32 = 20000.0;  // ELEV_MAX - ELEV_MIN

@vertex
fn vertex(vertex_no_morph: Vertex) -> VertexOutput {
    var out: VertexOutput;
    var vertex = vertex_no_morph;

    let world_from_local = mesh_functions::get_world_from_local(vertex_no_morph.instance_index);

    // --- Height displacement ---------------------------------------------------
    // escala_relieve == 0 on the flat L3 plane (whose heightmap is a white
    // fallback), so this is a no-op there. On LOD chunks it lifts land by
    // elev_km * escala_relieve; ocean is clamped to sea level so the mesh stays
    // flat under the water plane instead of dipping to the abyssal floor.
#ifdef VERTEX_UVS_A
    // Tiles overlap their neighbour by one texel: remap uv 0..1 onto texel
    // centres 0..dims-1 so chunk borders on both sides sample the SAME texel
    // (identical heights -> no cracks between chunks).
    let hm_dims = vec2<f32>(textureDimensions(heightmap_texture));
    let huv = (vertex.uv * (hm_dims - 1.0) + 0.5) / hm_dims;
    let h_raw = textureSampleLevel(heightmap_texture, heightmap_sampler, huv, 0.0).r;
    let elev_m = h_raw * ELEV_RANGE + ELEV_MIN;
    let elev_up_km = max(elev_m, 0.0) * 0.001;
    // Coast taper in WORLD kilometres: flat shore strip, then ramp to full
    // height ~6.5 km inland. The SDF stores distance in ITS OWN texels, so a
    // value-space band would have a different world width at every quadtree
    // level — adjacent tiles of different levels would disagree about height
    // and raise cliff walls along tile borders. Converting to km makes every
    // level agree.
    let sd_dims = vec2<f32>(textureDimensions(water_sdf_texture));
    let suv = (vertex.uv * (sd_dims - 1.0) + 0.5) / sd_dims;
    let sdf = textureSampleLevel(water_sdf_texture, water_sdf_sampler, suv, 0.0).r;
    let sdf_texel_km = (40000.0 * datos.chunk_uv_scale_x) / (sd_dims.x - 1.0);
    let coast_km = (sdf - 0.5) * 48.0 * sdf_texel_km; // 2 * SDF_MAX_DIST_PX
    // Rivers are carved into the same SDF: without the elevation gate the
    // shoreline taper digs 6.5 km canyons through mountains wherever a river
    // crosses them. High terrain keeps its height; rivers become narrow slots.
    let coast_taper_raw = smoothstep(1.0, 6.5, coast_km);
    let elev_gate = smoothstep(300.0, 800.0, elev_m);
    let coast_taper = mix(coast_taper_raw, 1.0, elev_gate);
    let disp = elev_up_km * datos.escala_relieve * coast_taper;
    // OSM land can be thinner than an ETOPO texel (Varadero's spit): where the
    // SDF says land, hold the surface above the water plane even if the
    // heightmap dips below sea level there. Gated on escala_relieve so the
    // flat L3 plane (escala 0) is untouched.
    let land_floor = smoothstep(0.02, 0.35, coast_km) * 0.22
                   * step(0.01, datos.escala_relieve);
    vertex.position.y += max(disp, land_floor);
#endif

#ifdef VERTEX_POSITIONS
    out.world_position = mesh_functions::mesh_position_local_to_world(
        world_from_local, vec4<f32>(vertex.position, 1.0)
    );
    out.position = position_world_to_clip(out.world_position.xyz);
#endif

#ifdef VERTEX_NORMALS
    out.world_normal = mesh_functions::mesh_normal_local_to_world(
        vertex.normal,
        vertex_no_morph.instance_index
    );
#endif

#ifdef VERTEX_UVS_A
    out.uv = vertex.uv;
#endif

#ifdef VERTEX_OUTPUT_INSTANCE_INDEX
    out.instance_index = vertex_no_morph.instance_index;
#endif

    return out;
}
