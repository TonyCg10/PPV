#import bevy_pbr::{
    mesh_functions,
    forward_io::{Vertex, VertexOutput},
    view_transformations::position_world_to_clip,
    mesh_view_bindings::{globals, view},
}

// --- VERTEX SHADER ---
@vertex
fn vertex(vertex_no_morph: Vertex) -> VertexOutput {
    var out: VertexOutput;
    var vertex = vertex_no_morph;
    let world_from_local = mesh_functions::get_world_from_local(vertex_no_morph.instance_index);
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

// --- FRAGMENT SHADER BINDINGS ---
@group(#{MATERIAL_BIND_GROUP}) @binding(0) var water_sdf_texture: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var water_sdf_sampler: sampler;

struct WaterUniform {
    modo_zoom: f32,
    camera_altitude: f32,
    uv_scale_x: f32,
    uv_scale_y: f32,
    chunk_uv_offset_x: f32,
    chunk_uv_offset_y: f32,
    chunk_uv_scale_x: f32,
    chunk_uv_scale_y: f32,
    _padding1: f32,
    _padding2: f32,
    _padding3: f32,
}
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var<uniform> datos: WaterUniform;

// --- FRAGMENT SHADER ---
@fragment
fn fragment(
    in: VertexOutput,
    @builtin(front_facing) is_front: bool,
) -> @location(0) vec4<f32> {
    let global_uv = in.uv * vec2<f32>(datos.chunk_uv_scale_x, datos.chunk_uv_scale_y)
                  + vec2<f32>(datos.chunk_uv_offset_x, datos.chunk_uv_offset_y);
    let tiled_uv = in.uv * vec2<f32>(datos.uv_scale_x, datos.uv_scale_y);
    let t = globals.time;

    // ============================================================
    // LEVEL 3 (GEOPOLITICAL) — flat stylized blue
    // ============================================================
    if (datos.modo_zoom < 0.5) {
        let light_dir = normalize(vec3<f32>(0.5, 0.8, 0.3));
        let ndotl = max(dot(normalize(in.world_normal), light_dir), 0.0);
        let ambient = 0.25;
        let lighting = ambient + ndotl * 0.75;
        let flat_color = vec3<f32>(0.05, 0.30, 0.55);
        let opacity = smoothstep(1300.0, 1500.0, datos.camera_altitude);
        return vec4<f32>(flat_color * lighting, opacity);
    }

    // ============================================================
    // LEVELS 2/1 — realistic water with coastal interaction
    // ============================================================

    // Sample water SDF (invert: black=land, white=water in files means sdf is actually distance-to-water)

    // Overlapped tiles: remap uv onto texel centres so chunk borders agree.
    let sd_dims = vec2<f32>(textureDimensions(water_sdf_texture));
    let sdf_uv = (in.uv * (sd_dims - 1.0) + 0.5) / sd_dims;
    var sdf = textureSample(water_sdf_texture, water_sdf_sampler, sdf_uv).r;

    // DEMO MASK — must mirror terrain_fragment.wgsl: outside the Cuba window
    // the sea reads as open deep water (no ghost shallow halos around the
    // masked-out islands).
    let wp = in.world_position.xz;
    let in_box = step(-9520.0, wp.x) * step(wp.x, -8180.0)
               * step(-2685.0, wp.y) * step(wp.y, -2160.0);
    let ne_keep = step(-2520.0 + 0.511 * (wp.x + 8650.0), wp.y);
    sdf = sdf * in_box * ne_keep;

    // Water opaque below 0.5 (sea), transparent above (land). Antialias the edge
    // in screen space with fwidth so the coastline stays crisp at any zoom.
    let coast_aa = max(fwidth(sdf), 0.0015);
    let water_alpha = smoothstep(0.5 + coast_aa, 0.5 - coast_aa, sdf);

    // Gentle wave shimmer (kept subtle: pigment, not ocean simulation)
    let water_uv = in.uv * 150.0;
    let wave1 = sin(water_uv.x * 1.5 + t * 0.8) * cos(water_uv.y * 1.5 + t * 0.6);
    let wave2 = sin(water_uv.x * 3.0 - t * 2.0) * cos(water_uv.y * 3.0 - t * 1.8);
    let combined_wave = (wave1 * 0.06 + wave2 * 0.03) * 0.4;
    let water_normal = normalize(vec3<f32>(combined_wave, combined_wave * 0.7, 1.0));

    // --- Paper-map sea: three gouache washes instead of a smooth gradient.
    // Depth quantized into pigment bands with soft (wet-edge) transitions.
    let depth_factor = smoothstep(0.5, 0.0, sdf);
    let t3 = depth_factor * 3.0;
    let band = (floor(t3) + smoothstep(0.3, 0.7, fract(t3))) / 3.0;
    let shallow_color = vec3<f32>(0.34, 0.74, 0.77);
    let mid_color     = vec3<f32>(0.10, 0.44, 0.57);
    let deep_color    = vec3<f32>(0.04, 0.20, 0.36);
    var water_body_color = mix(shallow_color, mid_color, clamp(band * 2.0, 0.0, 1.0));
    water_body_color = mix(water_body_color, deep_color, clamp(band * 2.0 - 1.0, 0.0, 1.0));

    // Atlas form-lines: thin ink strokes parallel to the coast, fading seaward
    // (world-km so every LOD level draws them at the same place).
    let sdf_texel_km = (40000.0 * datos.chunk_uv_scale_x) / (sd_dims.x - 1.0);
    let d_km = (0.5 - sdf) * 48.0 * sdf_texel_km;
    let sea_ink = vec3<f32>(0.10, 0.22, 0.30);
    let lw = max(0.06, fwidth(d_km) * 1.6);
    var form = (1.0 - smoothstep(0.0, lw, abs(d_km - 0.9))) * 0.45;
    form += (1.0 - smoothstep(0.0, lw, abs(d_km - 2.2))) * 0.30;
    form += (1.0 - smoothstep(0.0, lw, abs(d_km - 4.4))) * 0.18;
    water_body_color = mix(water_body_color, sea_ink, form);

    // Shoreline: a crisp white pen highlight at the waterline.
    let foam = smoothstep(0.46, 0.50, sdf) * smoothstep(0.54, 0.50, sdf);
    let water_final_color = mix(water_body_color, vec3<f32>(1.0), foam * 0.8);

    // Detailed shoreline water fades out at the top, where the global flat
    // plane + geopolitical view take over.
    let lod_opacity = 1.0 - smoothstep(1300.0, 1500.0, datos.camera_altitude);
    let final_alpha = water_alpha * lod_opacity;

    // Lighting
    let light_dir = normalize(vec3<f32>(0.5, 0.8, 0.3));
    let up = normalize(in.world_normal);
    let tangent = normalize(cross(vec3<f32>(0.0, 0.0, 1.0), up));
    let bitangent = cross(up, tangent);
    let final_normal = normalize(
        tangent * water_normal.x + bitangent * water_normal.y + up * water_normal.z
    );
    let ndotl = max(dot(final_normal, light_dir), 0.0);
    let ambient = 0.25;
    let lighting = ambient + ndotl * 0.75;

    var final_color = water_final_color * lighting;

    // Matte pigment, not glossy ocean: a whisper of sparkle and sky, no mirror.
    let view_dir = normalize(view.world_position.xyz - in.world_position.xyz);
    let half_vec = normalize(light_dir + view_dir);
    let ndoth = max(dot(final_normal, half_vec), 0.0);
    let specular = pow(ndoth, 150.0) * 0.10;

    let fresnel = pow(1.0 - max(dot(final_normal, view_dir), 0.0), 4.0);
    let sky_color = vec3<f32>(0.3, 0.6, 0.9);
    let sky_reflection = sky_color * fresnel * 0.12;

    final_color += vec3<f32>(specular) + sky_reflection;
    // Same warm chart-table grade as the terrain.
    final_color *= vec3<f32>(1.03, 1.0, 0.95);

    // Mood grade (matches terrain_fragment): war drains the sea too.
    let mood = clamp(datos._padding3, 0.0, 1.0);
    let luma = dot(final_color, vec3<f32>(0.299, 0.587, 0.114));
    let war = mix(vec3<f32>(luma), final_color, 0.5) * vec3<f32>(0.88, 0.94, 1.04) * 0.85;
    final_color = mix(final_color, war, mood);

    return vec4<f32>(final_color, final_alpha);
}
