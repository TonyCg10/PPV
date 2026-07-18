#import bevy_pbr::forward_io::VertexOutput
#import bevy_pbr::mesh_view_bindings::globals
#import bevy_pbr::mesh_view_bindings::view

// --- BINDINGS ---
// 0-1: Political map base color
@group(#{MATERIAL_BIND_GROUP}) @binding(0) var base_color_texture: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var base_color_sampler: sampler;

// 2-3: Heightmap (also displaces vertices in terrain_height.wgsl); sampled here
// for per-pixel hillshading — mesh normals stay flat, so without this plains
// and mountainsides get identical lighting.
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var heightmap_texture: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var heightmap_sampler: sampler;

// 8-9: Water SDF (white=land, black=water) — used as alpha clip for LOD chunks
@group(#{MATERIAL_BIND_GROUP}) @binding(8) var water_sdf_texture: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(9) var water_sdf_sampler: sampler;

// 10: Uniform data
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
    // M3 guides: x = channel (0 build 1 farm 2 harbor 3 scenic),
    // y = wash strength, z = ghost-anchor gate, w = unused.
    guide: vec4<f32>,
    // Brush ring: xy = world xz, z = radius km (0 = off), w = validity.
    brush: vec4<f32>,
    // Harbor anchors: xy = world xz, z = radius km, w = active.
    anchors: array<vec4<f32>, 12>,
    // Border emphasis: x = layer (0 off, 1 division, 2 partition), y = strength.
    border_hi: vec4<f32>,
}
@group(#{MATERIAL_BIND_GROUP}) @binding(10) var<uniform> datos: TerrainMaterialUniform;

// 11-12: Biome splatmap
@group(#{MATERIAL_BIND_GROUP}) @binding(11) var splatmap_texture: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(12) var splatmap_sampler: sampler;

// 61-64: painted layer (urbanism zones + divisions), region-sized RGBA maps.
@group(#{MATERIAL_BIND_GROUP}) @binding(61) var zone_map_texture: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(62) var zone_map_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(63) var division_map_texture: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(64) var division_map_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(65) var road_map_texture: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(66) var road_map_sampler: sampler;
// 67-68: suitability guide texture (R build / G farm-caña / B harbor / A scenic).
@group(#{MATERIAL_BIND_GROUP}) @binding(67) var guide_map_texture: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(68) var guide_map_sampler: sampler;
// 69-70: per-exploit guide (R café / G madera / B cantera) — channels 4/5/6.
@group(#{MATERIAL_BIND_GROUP}) @binding(69) var guide2_map_texture: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(70) var guide2_map_sampler: sampler;

// Urbanism region in world km — MUST match src/urbanism.rs X0/Z0/COLS/ROWS.
const REGION_X0: f32 = -9500.0;
const REGION_Z0: f32 = -2622.0;
const REGION_W: f32 = 1334.0;
const REGION_H: f32 = 468.0;
// 2b: partition boundaries reveal when a division fills the viewport
// (director/07 decision) — approximated by altitude for the Matanzas slice.
const REVEAL_ALT: f32 = 300.0;

// --- ANTI-TILING ---------------------------------------------------------------
fn hash21(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.xyx) * 0.1031);
    p3 = p3 + dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

// Smooth low-frequency value noise (drives the per-region texture variation).
fn vnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

// --- SMOOTH PAINT FIELD (graphics pass 2026-07-17) -----------------------------
// The coast is smooth because it is a wide smooth field thresholded sharply in
// screen space; cell-painted areas get the same treatment. A cubic B-spline
// (4x4 texel-centre taps — the paint maps are NEAREST-sampled, so hardware
// bilinear tricks don't apply) turns the per-cell zone data into a C1 field:
// one-cell teeth melt into waves instead of right angles. Three channels:
//   Fpre = premultiplied colour x fill-state weight (the melted gouache)
//   F    = fill-state weight (developed ~0.95, ghost ~0.30 — same curve as the
//          old zfill, so interior washes keep their exact amplitudes)
//   C    = coverage (alpha >= 0.20: ghost/developed/preview; the 36-band bare
//          parcels stay OUT so campo keeps reading as bare paper)
// The fill edge and the area outline are then both drawn from C's 0.45-contour
// (0.45, not 0.5: a single painted cell only reaches ~0.445 under the B-spline
// and must not vanish), so ink and fill agree on one smooth curve by
// construction.
fn bs_w(t: f32) -> vec4<f32> {
    let t2 = t * t;
    let t3 = t2 * t;
    return vec4<f32>(
        (1.0 - 3.0 * t + 3.0 * t2 - t3) / 6.0,
        (4.0 - 6.0 * t2 + 3.0 * t3) / 6.0,
        (1.0 + 3.0 * t + 3.0 * t2 - 3.0 * t3) / 6.0,
        t3 / 6.0);
}
fn zone_fill_state(a: f32) -> f32 {
    // The original zfill transfer, applied PER TAP before smoothing.
    return 0.95 * smoothstep(0.10, 0.55, a);
}

// --- GOUACHE PALETTE (art direction: Tiny Glade x paper chart) -----------------
// Ground colour is PROCEDURAL: hand-picked pigment per biome + washes + light.
// No tiled photo textures — photos read as repeating cloth at map scale and
// fought the style at every zoom (the entire anti-tiling machinery existed
// only to suppress them). Linear-space values (sRGB^2.2).
const PAL_RAINFOREST: vec3<f32> = vec3<f32>(0.0461, 0.1768, 0.0303);
const PAL_TROPIC_DRY: vec3<f32> = vec3<f32>(0.1604, 0.3021, 0.0619);
const PAL_TROPIC_CONIF: vec3<f32> = vec3<f32>(0.0697, 0.2084, 0.0892);
const PAL_TEMP_BROAD: vec3<f32> = vec3<f32>(0.0892, 0.2468, 0.0638);
const PAL_TEMP_CONIF: vec3<f32> = vec3<f32>(0.0824, 0.194, 0.1062);
const PAL_TAIGA: vec3<f32> = vec3<f32>(0.0892, 0.2084, 0.139);
const PAL_SAVANNA: vec3<f32> = vec3<f32>(0.2428, 0.4151, 0.1062);
const PAL_TEMP_GRASS: vec3<f32> = vec3<f32>(0.3112, 0.3686, 0.1332);
const PAL_FLOODED: vec3<f32> = vec3<f32>(0.1062, 0.2508, 0.122);
const PAL_MONTANE: vec3<f32> = vec3<f32>(0.2632, 0.2233, 0.1669);
const PAL_MEDITERRANEAN: vec3<f32> = vec3<f32>(0.3021, 0.3587, 0.0963);
const PAL_DESERT: vec3<f32> = vec3<f32>(0.6941, 0.5295, 0.2195);
const PAL_MANGROVES: vec3<f32> = vec3<f32>(0.0677, 0.259, 0.139);
const PAL_TUNDRA: vec3<f32> = vec3<f32>(0.3158, 0.2468, 0.145);
const PAL_GLACIER: vec3<f32> = vec3<f32>(0.8277, 0.8592, 0.8751);
const PAL_BEACH: vec3<f32> = vec3<f32>(0.8046, 0.6388, 0.3345);
const PAL_ROCK: vec3<f32> = vec3<f32>(0.2716, 0.231, 0.1801);

// Decode one splat texel into 15 normalised biome weights:
// 0 rainforest 1 tropic_dry 2 tropic_conif 3 temp_broad 4 temp_conif 5 taiga
// 6 savanna 7 temp_grass 8 flooded 9 montane 10 mediterranean 11 desert
// 12 mangroves 13 tundra 14 glacier. RGB biomes matched by nearest colour;
// tundra/glacier come from the alpha channel.
// Index 15 = beach flag: alpha ~0.18 marks OSM-mapped real beaches (region
// tiles only) — the sand band renders exclusively there.
fn decode_biome(splat: vec4<f32>) -> array<f32, 16> {
    let raw = splat.rgb;
    let g = step(0.95, splat.a);
    let t = smoothstep(0.3, 0.6, splat.a) * (1.0 - g);
    let land = 1.0 - (t + g);
    let F = 10.0;
    var w: array<f32, 16>;
    w[0]  = max(0.0, 1.0 - distance(raw, vec3<f32>(0.000, 1.000, 0.000)) * F);
    w[1]  = max(0.0, 1.0 - distance(raw, vec3<f32>(0.196, 0.784, 0.000)) * F);
    w[2]  = max(0.0, 1.0 - distance(raw, vec3<f32>(0.000, 0.706, 0.392)) * F);
    w[3]  = max(0.0, 1.0 - distance(raw, vec3<f32>(0.000, 0.588, 0.196)) * F);
    w[4]  = max(0.0, 1.0 - distance(raw, vec3<f32>(0.000, 0.471, 0.314)) * F);
    w[5]  = max(0.0, 1.0 - distance(raw, vec3<f32>(0.000, 0.600, 0.400)) * F);
    w[6]  = max(0.0, 1.0 - distance(raw, vec3<f32>(0.498, 0.498, 0.000)) * F);
    w[7]  = max(0.0, 1.0 - distance(raw, vec3<f32>(0.498, 0.000, 0.498)) * F);
    w[8]  = max(0.0, 1.0 - distance(raw, vec3<f32>(0.000, 0.784, 0.588)) * F);
    w[9]  = max(0.0, 1.0 - distance(raw, vec3<f32>(0.392, 0.392, 0.392)) * F);
    w[10] = max(0.0, 1.0 - distance(raw, vec3<f32>(0.298, 0.698, 0.000)) * F);
    w[11] = max(0.0, 1.0 - distance(raw, vec3<f32>(1.000, 0.000, 0.000)) * F);
    w[12] = max(0.0, 1.0 - distance(raw, vec3<f32>(0.000, 1.000, 0.784)) * F);
    var total = 0.0;
    for (var i = 0; i < 13; i = i + 1) { total = total + w[i]; }
    let inv = 1.0 / max(total, 0.001);
    for (var i = 0; i < 13; i = i + 1) { w[i] = w[i] * inv * land; }
    w[13] = t;
    w[14] = g;
    // Beach flag: alpha band around 0.18 (BEACH_ALPHA in the pipeline).
    w[15] = smoothstep(0.10, 0.16, splat.a) * (1.0 - smoothstep(0.22, 0.28, splat.a));
    return w;
}

@fragment
fn fragment(
    in: VertexOutput,
    @builtin(front_facing) is_front: bool,
) -> @location(0) vec4<f32> {
    // ============================================================
    // 1. UV COMPUTATION
    // ============================================================
    let global_uv = in.uv * vec2<f32>(datos.chunk_uv_scale_x, datos.chunk_uv_scale_y)
                  + vec2<f32>(datos.chunk_uv_offset_x, datos.chunk_uv_offset_y);

    // ============================================================
    // 2. LEVEL 3 (GEOPOLITICAL) — political map only, no alpha clip
    // ============================================================
    if (datos.modo_zoom < 0.5) {
        let political_color = textureSample(base_color_texture, base_color_sampler, global_uv);
        // Detect water by color: if pixel is predominantly blue, make transparent
        // revealing the flat blue water plane underneath
        let is_water = political_color.b > 0.2
                    && political_color.b > political_color.r * 1.5
                    && political_color.b > political_color.g * 1.5;
        let light_dir = normalize(vec3<f32>(0.5, 0.8, 0.3));
        let ndotl = max(dot(normalize(in.world_normal), light_dir), 0.0);
        let ambient = 0.25;
        let lighting = ambient + ndotl * 0.75;
        // Painted tiles now carry the view all the way to national zoom;
        // the political plane only takes over near-orbital altitudes.
        let lod_opacity = smoothstep(1300.0, 1500.0, datos.camera_altitude);
        let final_alpha = select(lod_opacity, 0.0, is_water);
        return vec4<f32>(political_color.rgb * lighting, final_alpha);
    }

    // ============================================================
    // 3. WATER SDF ALPHA CLIP (levels 2/1)
    //    white (1) = land = opaque, black (0) = water = transparent
    // ============================================================
// ============================================================
    // 3. WATER SDF ALPHA CLIP (levels 2/1)
    //    1.0 = deep land, 0.5 = coast, 0.0 = deep water
    // ============================================================
    // Overlapped tiles: remap uv onto texel centres (see terrain_height.wgsl).
    let sd_dims = vec2<f32>(textureDimensions(water_sdf_texture));
    let sdf_uv = (in.uv * (sd_dims - 1.0) + 0.5) / sd_dims;
    let sdf = textureSample(water_sdf_texture, water_sdf_sampler, sdf_uv).r;

    // --- Heightmap gradient & elevation (used by the water clip, beach band,
    // slope-rock blend AND the final hillshade, so computed up front). ---
    let hm_dims = vec2<f32>(textureDimensions(heightmap_texture));
    let hm_texel = 1.0 / hm_dims;
    // Overlapped tiles: uv 0..1 spans texel centres 0..dims-1; the chunk's world
    // extent covers dims-1 texel spans.
    let huv = (in.uv * (hm_dims - 1.0) + 0.5) / hm_dims;
    let chunk_w_km = 40000.0 * datos.chunk_uv_scale_x;
    let chunk_h_km = 20000.0 * datos.chunk_uv_scale_y;
    let texel_km = vec2<f32>(chunk_w_km, chunk_h_km) / (hm_dims - 1.0);
    // World-km taper matching terrain_height.wgsl (level-independent, with the
    // same elevation gate so hillshading agrees with the displaced geometry).
    let sdf_texel_km_t = (40000.0 * datos.chunk_uv_scale_x) / (sd_dims.x - 1.0);
    let taper_raw = smoothstep(1.0, 6.5, (sdf - 0.5) * 48.0 * sdf_texel_km_t);
    let h_center = textureSampleLevel(heightmap_texture, heightmap_sampler, huv, 0.0).r;
    let elev_c_m = h_center * 20000.0 - 11000.0;
    let highland = smoothstep(300.0, 800.0, elev_c_m);
    let taper = mix(taper_raw, 1.0, highland);
    let h_scale = 20.0 * 0.001 * datos.escala_relieve * taper; // ELEV_RANGE km * exagg
    let h_px = textureSampleLevel(heightmap_texture, heightmap_sampler, huv + vec2<f32>(hm_texel.x, 0.0), 0.0).r;
    let h_mx = textureSampleLevel(heightmap_texture, heightmap_sampler, huv - vec2<f32>(hm_texel.x, 0.0), 0.0).r;
    let h_pz = textureSampleLevel(heightmap_texture, heightmap_sampler, huv + vec2<f32>(0.0, hm_texel.y), 0.0).r;
    let h_mz = textureSampleLevel(heightmap_texture, heightmap_sampler, huv - vec2<f32>(0.0, hm_texel.y), 0.0).r;
    let dhdx = (h_px - h_mx) * 1000.0 * h_scale / (2.0 * texel_km.x);
    let dhdz = (h_pz - h_mz) * 1000.0 * h_scale / (2.0 * texel_km.y);
    let up = normalize(vec3<f32>(-dhdx, 1.0, -dhdz));
    // 0 = flat, 1 = vertical (on the exaggerated surface).
    let slope = 1.0 - up.y;

    // Antialias the coastline in screen space: fwidth gives the per-pixel change
    // in the SDF, so the transition is ~1px wide at any zoom (crisp, not stair-
    // stepped) instead of a fixed 0.49..0.51 band that magnifies into blocks.
    // Highland gate: the height taper already refuses to carve river canyons
    // above ~300-800 m — the alpha clip must refuse equally, or carved rivers
    // punch see-through holes in mountains (blue ribbons draped over ridges).
    let coast_aa = max(fwidth(sdf), 0.0015);
    var terrain_alpha = mix(smoothstep(0.5 - coast_aa, 0.5 + coast_aa, sdf), 1.0, highland);

    // DEMO MASK — Cuba alone in open sea: outside the window, land dissolves
    // into water. AABB catches Florida/Jamaica/Cayman/Andros; the diagonal
    // half-plane shaves the SE-Bahamas cays off the NE corner while keeping
    // Cayo Romano. (Remove when the demo scope widens.)
    let wp = in.world_position.xz;
    let in_box = step(-9520.0, wp.x) * step(wp.x, -8180.0)
               * step(-2685.0, wp.y) * step(wp.y, -2160.0);
    let ne_keep = step(-2520.0 + 0.511 * (wp.x + 8650.0), wp.y);
    terrain_alpha = terrain_alpha * in_box * ne_keep;

    // ============================================================
    // 4. LAND RENDERING (14-biome splatmap)
    // ============================================================
    let frag_dist = distance(view.world_position.xyz, in.world_position.xyz);

    // 4a. Splatmap decode — 4-tap manual bilinear over decoded biome WEIGHTS.
    // The splatmap is NEAREST-sampled; hardware-bilinear would blend two biome
    // colours into an unmatched in-between colour -> all weights 0 -> black
    // halos. Instead we sample the 4 surrounding texels, decode each to weights,
    // and bilinearly blend the weights -> smooth boundaries, no dead-zone.
    let sm_dims = vec2<f32>(textureDimensions(splatmap_texture));
    let sm_texel = 1.0 / sm_dims;
    // Boundary jitter: wobble the splat sampling position with world-space
    // noise (a ~2 km meander plus a ~300 m ripple) so km-texel biome borders
    // melt into painted, organic edges instead of a pixel staircase. World-
    // space => both sides of a tile border wobble identically, no seams.
    let jn = (vec2<f32>(
                  vnoise(in.world_position.xz * 0.55),
                  vnoise(in.world_position.xz * 0.55 + vec2<f32>(19.19, 73.7)),
              ) - 0.5)
           + (vec2<f32>(
                  vnoise(in.world_position.xz * 3.1),
                  vnoise(in.world_position.xz * 3.1 + vec2<f32>(7.3, 41.1)),
              ) - 0.5) * 0.5;
    // Overlapped tiles: uv 0..1 spans texel centres 0..dims-1.
    let sm_uvt = in.uv * (sm_dims - 1.0) + jn * 2.8;
    let sm_base = floor(sm_uvt);
    let sm_f = sm_uvt - sm_base;
    let d00 = decode_biome(textureSample(splatmap_texture, splatmap_sampler, (sm_base + vec2<f32>(0.5, 0.5)) * sm_texel));
    let d10 = decode_biome(textureSample(splatmap_texture, splatmap_sampler, (sm_base + vec2<f32>(1.5, 0.5)) * sm_texel));
    let d01 = decode_biome(textureSample(splatmap_texture, splatmap_sampler, (sm_base + vec2<f32>(0.5, 1.5)) * sm_texel));
    let d11 = decode_biome(textureSample(splatmap_texture, splatmap_sampler, (sm_base + vec2<f32>(1.5, 1.5)) * sm_texel));
    var wb: array<f32, 16>;
    for (var i = 0; i < 16; i = i + 1) {
        wb[i] = mix(mix(d00[i], d10[i], sm_f.x), mix(d01[i], d11[i], sm_f.x), sm_f.y);
    }
    let n_rainforest   = wb[0];
    let n_tropic_dry   = wb[1];
    let n_tropic_conif = wb[2];
    let n_temp_broad   = wb[3];
    let n_temp_conif   = wb[4];
    let n_taiga        = wb[5];
    let n_savanna      = wb[6];
    let n_temp_grass   = wb[7];
    let n_flooded      = wb[8];
    let n_montane      = wb[9];
    let n_mediterranean= wb[10];
    let n_desert       = wb[11];
    let n_mangroves    = wb[12];
    let w_tundra_a     = wb[13];
    let w_glacier      = wb[14];

    // 4b. Slot usage: how much each physical texture contributes to this pixel.
    // (Some biomes share a texture via tinting; montane uses the rock slot,
    // tropic_dry and flooded now have their own textures, the coastal band its
    // own beach sand.)
    // World-km distance from the shoreline (negative = offshore). The old
    // SDF-unit band (0.49..0.63) spanned ~2 km inland on coarse tiles, which
    // scattered flagged texels as random sand spots far from the water; in
    // world units the beach hugs the waterline identically at every level.
    let coast_km = (sdf - 0.5) * 48.0 * sdf_texel_km_t;
    let sand_band = (smoothstep(-0.08, 0.03, coast_km) - smoothstep(0.30, 0.55, coast_km)) * 0.9;
    // REAL beaches only: wb[15] is the OSM natural=beach flag baked into the
    // splat alpha (region tiles). No more generic sand on every coast.
    let sand_w = sand_band * wb[15] * step(4.5, datos._padding1);
    // 4d. Blend land pigment from the palette (weights from the splat decode)
    var land_color = vec4<f32>(
        PAL_RAINFOREST    * n_rainforest
      + PAL_TROPIC_DRY    * n_tropic_dry
      + PAL_TROPIC_CONIF  * n_tropic_conif
      + PAL_TEMP_BROAD    * n_temp_broad
      + PAL_TEMP_CONIF    * n_temp_conif
      + PAL_TAIGA         * n_taiga
      + PAL_SAVANNA       * n_savanna
      + PAL_TEMP_GRASS    * n_temp_grass
      + PAL_FLOODED       * n_flooded
      + PAL_MONTANE       * n_montane
      + PAL_MEDITERRANEAN * n_mediterranean
      + PAL_DESERT        * n_desert
      + PAL_MANGROVES     * n_mangroves
      + PAL_TUNDRA        * w_tundra_a
      + PAL_GLACIER       * w_glacier,
        1.0);

    // 4e. Imhof hypsometric tint: highlands dry toward warm pale — the
    // "Swiss Manner" elevation colour ramp, gently.
    let hypso = clamp(elev_c_m / 1400.0, 0.0, 1.0);
    land_color = vec4<f32>(
        mix(land_color.rgb, land_color.rgb * vec3<f32>(1.25, 1.05, 0.72) + vec3<f32>(0.05, 0.035, 0.01), hypso * 0.55),
        1.0);

    // 4f. Slope response: steep faces blend toward rock (the slot was bound
    // but never sampled) and darken slightly — relief reads as terrain with
    // edges instead of cream. Thresholds are on the ×5-exaggerated surface:
    // 0.30 ≈ a real ~20% grade, 0.65 ≈ ~40%.
    // Elevation-gated (no rock on sea-level dunes/spits, where data-resolution
    // cliffs fake steep slopes) and noise-broken (organic patches instead of
    // the height-texel staircase).
    let rock_w = smoothstep(0.30, 0.65, slope) * (1.0 - w_glacier)
               * smoothstep(25.0, 90.0, elev_c_m)
               * (0.55 + 0.65 * vnoise(in.world_position.xz * 1.7));
    land_color = mix(land_color, vec4<f32>(PAL_ROCK, 1.0), min(rock_w, 1.0) * 0.75);

    // 4g. Paper-map mottling: two octaves of low-frequency brightness wash
    // (~20 km and ~3 km) so large same-biome fields read as hand-painted
    // watercolour instead of one flat repeating weave.
    let mottle = mix(0.90, 1.10, vnoise(in.world_position.xz * 0.05))
               * mix(0.95, 1.05, vnoise(in.world_position.xz * 0.33));
    land_color = vec4<f32>(land_color.rgb * mottle, land_color.a);

    // ============================================================
    // 5. COASTAL SAND (procedural, near shoreline at Micro zoom)
    // ============================================================
    // Narrow band hugging the waterline — real beach sand, not desert dune.
    if (sand_w > 0.0) {
        land_color = mix(land_color, vec4<f32>(PAL_BEACH, 1.0), sand_w);
    }

    // ============================================================
    // 5b. PAINTED LAYER (zones + divisions) — ink on the paper.
    // Blended BEFORE lighting, so hillshade/clouds/grain shade the paint with
    // the map (melted in, not floating above), and clipped by terrain_alpha
    // so paint can never overflow the coastline.
    // ============================================================
    let rel = in.world_position.xz - vec2<f32>(REGION_X0, REGION_Z0);
    let ruv = rel / vec2<f32>(REGION_W, REGION_H);
    // _padding2 = 1 only when the real paint maps are bound (see lod.rs).
    if (datos._padding2 > 0.5
        && ruv.x >= 0.0 && ruv.x < 1.0 && ruv.y >= 0.0 && ruv.y < 1.0) {
        // SMOOTH PAINT: the grid is sim data; the render melts it. Same recipe
        // as biome edges — world-noise wobble + alpha-weighted 4-tap bilinear
        // (premultiplied, so empty cells don't darken stroke edges) + a
        // gradient-based ink border. Cells read as brush strokes, not pixels.
        let zdims = vec2<f32>(textureDimensions(zone_map_texture));
        let ztexel = 1.0 / zdims;
        let juv = ruv + jn * ztexel * 1.4;
        let pt = juv * zdims - 0.5;
        let pb = (floor(pt) + 0.5) * ztexel;
        let pf = fract(pt);
        // Screen px per map texel — analytic (fwidth of the LINEAR ruv only;
        // data-dependent fwidth here draws phantoms, see the guide lesson).
        let px_per_texel = ztexel.x / max(fwidth(ruv.x), 1e-7);
        // Partition reveal (director/07): 1 when the division fills the
        // viewport. Gates the partition pen AND fades the division wash out
        // (both colour systems at once was contrast soup — Toni 2026-07-16).
        let reveal = 1.0 - smoothstep(REVEAL_ALT * 0.7, REVEAL_ALT, datos.camera_altitude);

        // --- Divisions: watercolor wash + wobbly pen border ---
        let d00 = textureSampleLevel(division_map_texture, division_map_sampler, pb, 0.0);
        let d10 = textureSampleLevel(division_map_texture, division_map_sampler, pb + vec2<f32>(ztexel.x, 0.0), 0.0);
        let d01 = textureSampleLevel(division_map_texture, division_map_sampler, pb + vec2<f32>(0.0, ztexel.y), 0.0);
        let d11 = textureSampleLevel(division_map_texture, division_map_sampler, pb + ztexel, 0.0);
        let dpre = mix(mix(d00.rgb * d00.a, d10.rgb * d10.a, pf.x),
                       mix(d01.rgb * d01.a, d11.rgb * d11.a, pf.x), pf.y);
        let da = mix(mix(d00.a, d10.a, pf.x), mix(d01.a, d11.a, pf.x), pf.y);
        let dcol = dpre / max(da, 0.001);
        // 0.07 was too shy — neighbouring provinces read identical. The wash
        // VANISHES at partition zoom (the parcel palette takes over there).
        land_color = vec4<f32>(mix(land_color.rgb, dcol, da * 0.13 * (1.0 - reveal)), land_color.a);
        // Border: SCREEN-constant thin pen (~1.5 px) where two ASSIGNED
        // divisions meet — cell-width bands read as pixel staircases up close.
        // M0.5: while the Division tool + snap magnet are live (border_hi.x==1)
        // it becomes a DOUBLE border — one lit line inset into EACH division
        // with a ~1-cell gap on the seam, so you can see which side you pin to.
        let div_emph = f32(abs(datos.border_hi.x - 1.0) < 0.5) * datos.border_hi.y;
        let own_d = textureSampleLevel(division_map_texture, division_map_sampler, juv, 0.0);
        // Division seam field: B-spline coverage of DIFFERENT-division texels.
        // 0.5-contour = the frontier itself; lower iso-levels = curves INSET
        // into this side. Both pens (single + M0.5 double) ride this field —
        // curves, never the cell staircase.
        let dwx = bs_w(pf.x);
        let dwy = bs_w(pf.y);
        var dseam = 0.0;
        for (var j = 0; j < 4; j = j + 1) {
            for (var i = 0; i < 4; i = i + 1) {
                let tc = (pt - pf + vec2<f32>(f32(i) - 1.0, f32(j) - 1.0) + 0.5) * ztexel;
                let s = textureSampleLevel(division_map_texture, division_map_sampler, tc, 0.0);
                dseam = dseam + dwx[i] * dwy[j]
                      * step(0.5, min(own_d.a, s.a)) * step(0.03, distance(own_d.rgb, s.rgb));
            }
        }
        if (div_emph > 0.0) {
            // DOUBLE border: each side draws its own inset iso-line (~0.28
            // level ≈ 0.6 cells in); the gap on the seam emerges because
            // neither side draws near the 0.5 level. Widens as you zoom to
            // pin, exactly like the old ring — but smooth.
            let inset_px = (dseam - 0.28) * 1.7 * px_per_texel;
            let dbl = 1.0 - smoothstep(1.0, 2.4, abs(inset_px));
            // Warm chart-light tinted toward THIS side's division colour, so
            // the two lines carry each division's identity where colours differ.
            let ink = mix(vec3<f32>(1.0, 0.82, 0.15), clamp(own_d.rgb * 1.4, vec3<f32>(0.0), vec3<f32>(1.0)), 0.35);
            land_color = vec4<f32>(mix(land_color.rgb, ink, dbl * div_emph), land_color.a);
        } else {
            let d_div_px = (dseam - 0.5) * 1.7 * px_per_texel;
            let border = 1.0 - smoothstep(1.0, 2.4, abs(d_div_px));
            let border_ink = mix(vec3<f32>(0.10, 0.12, 0.14), dcol, 0.25);
            land_color = vec4<f32>(mix(land_color.rgb, border_ink, border * 0.7), land_color.a);
        }

        // --- Roads: vector strokes via distance field — constant-width ink
        // at every zoom. Drawn UNDER the area fill: roads plug into areas
        // and must never read as crossing them (developed chalk covers any
        // ink overshoot at the plug; real object textures replace this).
        let road_d = textureSampleLevel(road_map_texture, road_map_sampler, ruv, 0.0).r * 0.5;
        // Half-width >= one DF texel (0.125 km) or diagonal strokes alias into
        // dots. Cartographic exaggeration is authentic: maps draw roads wide.
        let road_hw = 0.13;
        let raa = max(fwidth(road_d), 0.0015);
        let road_ink = 1.0 - smoothstep(road_hw - raa, road_hw + raa, road_d);
        land_color = vec4<f32>(mix(land_color.rgb, vec3<f32>(0.17, 0.155, 0.13), road_ink * 0.85), land_color.a);

        // --- Zones: gouache strokes on the SMOOTH PAINT FIELD (see bs_w) ---
        // State-band decodes (parcel tint, pen gates) read the NEAREST texel
        // (own): band detection on interpolated alpha sweeps through foreign
        // bands at every edge and painted phantom rings around areas.
        // B-spline field over 4x4 texel centres around the wobbled uv. The
        // same pass accumulates the SEAM field: coverage of texels holding a
        // DIFFERENT same-class unit than the one under the cursor texel (the
        // part_diff test per tap). Its 0.5-contour IS the smoothed frontier,
        // so the seam pen below draws a curve, not the cell staircase.
        let own = textureSampleLevel(zone_map_texture, zone_map_sampler, juv, 0.0);
        let cls_own = step(0.20, own.a);
        let zbase = floor(juv * zdims - 0.5);
        let zfr = juv * zdims - 0.5 - zbase;
        let zwx = bs_w(zfr.x);
        let zwy = bs_w(zfr.y);
        var f_pre = vec3<f32>(0.0);
        var f_fill = 0.0;
        var f_cov = 0.0;
        var f_seam = 0.0;
        for (var j = 0; j < 4; j = j + 1) {
            for (var i = 0; i < 4; i = i + 1) {
                let tc = (zbase + vec2<f32>(f32(i) - 1.0, f32(j) - 1.0) + 0.5) * ztexel;
                let s = textureSampleLevel(zone_map_texture, zone_map_sampler, tc, 0.0);
                let w = zwx[i] * zwy[j];
                let f = zone_fill_state(s.a);
                f_pre = f_pre + s.rgb * f * w;
                f_fill = f_fill + f * w;
                f_cov = f_cov + step(0.20, s.a) * w;
                let d_t = max(step(0.002, abs(s.a - own.a)), step(0.02, distance(s.rgb, own.rgb)))
                        * step(0.06, max(s.a, own.a))
                        * (1.0 - abs(step(0.20, s.a) - cls_own));
                f_seam = f_seam + d_t * w;
            }
        }
        let zcol = f_pre / max(f_fill, 0.0001);
        // Screen-space signed distance (in px) to the coverage contour. The
        // B-spline spreads a step over ~2 texels => gradient ~0.6/texel; the
        // 1.7 factor converts C-units to texels.
        let d_px = (f_cov - 0.45) * 1.7 * px_per_texel;
        let cover = smoothstep(-1.3, 1.3, d_px);
        // 2b fill curve preserved: state amplitudes ride in F (developed reads
        // solid, ghost reads as a soft wash, bare parcels get nothing) while
        // the EDGE is the crisp smooth contour instead of a 1-texel ramp.
        let zfill = min(f_fill / max(f_cov, 0.05), 0.95) * cover;
        land_color = vec4<f32>(mix(land_color.rgb, zcol, zfill), land_color.a);

        // 2b partition boundary pen, revealed only when the division fills
        // the viewport (REVEAL_ALT heuristic — director/07 decision). M0.5:
        // while the Partition tool + snap magnet are live (border_hi.x==2) the
        // pen THICKENS, LIGHTS UP, and shows regardless of zoom, so the thin
        // shared frontier you're pinning to is unmissable.
        let part_emph = f32(abs(datos.border_hi.x - 2.0) < 0.5) * datos.border_hi.y;
        if (reveal > 0.01 || part_emph > 0.0) {
            // Parcel tint: at partition zoom, undeveloped bare partitions
            // (alpha band ~0.14) take a FAINT wash of their own colour so
            // adjacent campos read as different parcels, not one continuous
            // field. Zoomed out it vanishes back to bare paper (director/07).
            // Band-detected on own.a (nearest), NOT interpolated alpha.
            let parcel = smoothstep(0.06, 0.11, own.a) * (1.0 - smoothstep(0.20, 0.30, own.a));
            land_color = vec4<f32>(
                mix(land_color.rgb, own.rgb, parcel * reveal * 0.18),
                land_color.a);
            // Boundary = any alpha step: colours are one-per-TYPE now, so
            // area identity travels in the alpha ID-JITTER (state band +
            // id%8). One jitter step = 1/255 ≈ 0.004; threshold at half.
            if (part_emph > 0.0) {
                // DOUBLE border while pinning: one lit line inset into EACH
                // partition, gap on the seam — which side you take is visible.
                // Inset iso-line of the seam field (see the division pen).
                let inset_px = (f_seam - 0.28) * 1.7 * px_per_texel;
                let dbl = 1.0 - smoothstep(1.0, 2.4, abs(inset_px));
                let gate = max(reveal, 0.85);
                land_color = vec4<f32>(
                    mix(land_color.rgb, vec3<f32>(1.0, 0.82, 0.15), dbl * gate),
                    land_color.a);
            } else {
                // AREA OUTLINE: ink drawn on the SAME smooth contour as the
                // fill edge (|d_px| band) — the delimitation line and the fill
                // agree on one curve by construction, teeth and all melted.
                let outline = 1.0 - smoothstep(1.1, 2.6, abs(d_px));
                land_color = vec4<f32>(
                    mix(land_color.rgb, vec3<f32>(0.16, 0.18, 0.22), outline * reveal * 0.62),
                    land_color.a);
                // SEAM PEN (partition/parcel frontiers, interior state edges):
                // drawn from the smoothed seam field's 0.5-contour (built in
                // the B-spline pass, class-gated per tap so area-vs-bare
                // edges — the outline's job — never double-draw). Same curve
                // logic as the outline: a wobbly pen line, not a staircase.
                let d_seam_px = (f_seam - 0.5) * 1.7 * px_per_texel;
                let pen = 1.0 - smoothstep(1.0, 2.4, abs(d_seam_px));
                land_color = vec4<f32>(
                    mix(land_color.rgb, vec3<f32>(0.16, 0.18, 0.22), pen * reveal * 0.62),
                    land_color.a);
            }
        }

        // --- Guides (M3 + 2b): two vocabularies, melted in before lighting.
        // HATCH (guide.y) = graphite where a free-form kind scores LOW.
        // GLOW (guide.w) = luminous wash where a gated kind is ACCEPTED
        // ("glow up the zone that accepts a crop" — Toni). Never blocks.
        if (datos.guide.y > 0.001 || datos.guide.w > 0.001) {
            let g4 = textureSampleLevel(guide_map_texture, guide_map_sampler, ruv, 0.0);
            let g5 = textureSampleLevel(guide2_map_texture, guide2_map_sampler, ruv, 0.0);
            // Channel: 0 build, 1 caña, 2 harbor, 3 scenic, 4 café,
            // 5 madera, 6 cantera — each exploit glows ITS OWN places.
            let ch = datos.guide.x;
            var s = g4.r;
            if (ch > 5.5) { s = g5.b; }
            else if (ch > 4.5) { s = g5.g; }
            else if (ch > 3.5) { s = g5.r; }
            else if (ch > 2.5) { s = g4.a; }
            else if (ch > 1.5) { s = g4.b; }
            else if (ch > 0.5) { s = g4.g; }
            // Soil glow: qualifying land lifts toward warm chart-light —
            // GRADED by quality and gentle (in Matanzas nearly the whole
            // plain accepts cane; full-strength glow washed out the paper).
            if (datos.guide.w > 0.001) {
                let q = smoothstep(0.40, 0.72, s);
                let glow_col = vec3<f32>(0.90, 0.84, 0.52);
                land_color = vec4<f32>(
                    mix(land_color.rgb, glow_col, q * datos.guide.w * 0.33),
                    land_color.a);
            }
            let bad = (1.0 - s) * datos.guide.y;
            // 45° pencil lines in world space (~0.35 km period). Screen-space
            // fade: when a line would be subpixel it dissolves into a flat
            // graphite wash instead of moiré.
            let hc = (in.world_position.x - in.world_position.z) / 0.35;
            let haa = fwidth(hc);
            let tri = abs(fract(hc) - 0.5) * 2.0;
            let line = 1.0 - smoothstep(0.35 - haa, 0.35 + haa, tri);
            let vis = 1.0 - smoothstep(0.35, 1.2, haa);
            let hatch = mix(0.45, line, vis);
            // PALE graphite, not dark: low-score land is mostly dark forest/
            // rock pigment, where a dark wash disappears. Chalky pencil reads
            // on both dark and light ground.
            let graphite = vec3<f32>(0.58, 0.58, 0.62);
            land_color = vec4<f32>(
                mix(land_color.rgb, graphite, min(bad * hatch * 0.75, 1.0)),
                land_color.a);
        }

        // --- 2b: anchor GLOW discs — the bays where a port may be placed
        // (harbor radius + margin = the exact placement rule) light up.
        // M0.5 Puerto revamp: a soft fill PLUS a bright RING at the reach
        // edge, so "click a glowing bay" is unmistakable (the old faint fill
        // read as ambient, not as a target).
        if (datos.guide.z > 0.5) {
            var fill = 0.0;
            var ring = 0.0;
            for (var k = 0; k < 12; k = k + 1) {
                let a = datos.anchors[k];
                if (a.w < 0.5) { continue; }
                let reach = a.z + 1.5;                 // radius + ANCHOR_MARGIN_KM
                let d = distance(wp, a.xy);
                fill = max(fill, 1.0 - smoothstep(a.z * 0.4, reach, d));
                // A ring ~0.4 km wide hugging the reach edge (screen-stable-ish).
                ring = max(ring, 1.0 - smoothstep(0.0, 0.5, abs(d - reach)));
            }
            let glow_col = vec3<f32>(0.98, 0.86, 0.42);
            land_color = vec4<f32>(mix(land_color.rgb, glow_col, fill * 0.42), land_color.a);
            land_color = vec4<f32>(mix(land_color.rgb, glow_col, ring * 0.85), land_color.a);
        }
    }

    // ============================================================
    // 6. POLITICAL MAP OVERLAY
    // ============================================================
    let political_color = textureSample(base_color_texture, base_color_sampler, global_uv);
    let zoom_factor = clamp(datos.modo_zoom, 0.0, 1.0);
    let base_color = mix(political_color, land_color, zoom_factor);

    // ============================================================
    // 7. LOD OPACITY CROSSFADE
    // ============================================================
    // Quadtree tiles carry all ground detail; they fade out only at the top,
    // where the geopolitical plane (political map) takes over.
    let lod_opacity = 1.0 - smoothstep(1300.0, 1500.0, datos.camera_altitude);

    // ============================================================
    // 8. LIGHTING
    // ============================================================
    let light_dir = normalize(vec3<f32>(0.5, 0.8, 0.3));

    // Per-pixel hillshade from the heightmap gradient (section 3) — pigment
    // gets its form from light, not from normal-mapped photo grain.
    let final_world_normal = up;

    let ndotl = max(dot(final_world_normal, light_dir), 0.0);
    // Calm-chart light (Tiny Glade softness): generous ambient, gentle
    // diffuse. mood hardens it — war light is steeper and colder.
    let mood = clamp(datos._padding3, 0.0, 1.0);
    let ambient = mix(0.33, 0.22, mood);
    let lighting = ambient + ndotl * mix(0.67, 0.80, mood);
    var final_color = base_color.rgb * lighting;

    // Specular
    let view_dir = normalize(view.world_position.xyz - in.world_position.xyz);
    let half_vec = normalize(light_dir + view_dir);
    // Barely-there specular: broad soft highlights were half the "melted
    // cream" look on hillsides — dry land shouldn't be glossy.
    let ndoth = max(dot(final_world_normal, half_vec), 0.0);
    final_color += pow(ndoth, 150.0) * 0.03;

    // ============================================================
    // 9. PAPER-MAP PASS (art direction: director/05-art-direction.md)
    // ============================================================
    // Ink coastline: a pen stroke hugging the land side of the waterline,
    // held to ~2px on screen at any zoom via fwidth.
    let ink = vec3<f32>(0.13, 0.16, 0.19);
    let ink_w = max(0.09, fwidth(coast_km) * 2.2);
    let ink_line = 1.0 - smoothstep(ink_w * 0.4, ink_w, coast_km);
    final_color = mix(final_color, ink, ink_line * 0.55);

    // M3: brush ring — cursor-centred circle showing brush size; chart ink
    // when the placement is valid, alarm red when not.
    if (datos.brush.z > 0.001) {
        let bd = distance(wp, datos.brush.xy);
        let bw = clamp(fwidth(bd) * 1.6, 0.04, 0.45);
        let bring = 1.0 - smoothstep(bw, bw * 2.2, abs(bd - datos.brush.z));
        let bcol = mix(vec3<f32>(0.55, 0.16, 0.12), vec3<f32>(0.14, 0.20, 0.28), datos.brush.w);
        final_color = mix(final_color, bcol, bring * 0.8);
    }

    // Drifting cloud shadows: slow soft darkness wandering over the land —
    // the diorama's "weather" without a single cloud mesh.
    let cloud = vnoise(in.world_position.xz * 0.004
                       + vec2<f32>(globals.time * 0.8, globals.time * 0.35));
    final_color *= 1.0 - smoothstep(0.58, 0.82, cloud) * 0.14;

    // Paper grain + warm grade: the chart-table light.
    let grain = 0.965 + 0.07 * vnoise(in.world_position.xz * 2.9);
    final_color *= grain;
    final_color *= vec3<f32>(1.045, 1.0, 0.93);

    // Mood grade — "carta en guerra": the chart drains. Desaturated, steel
    // cast, darker. (mood comes from game state; PPV_MOOD to preview.)
    let luma = dot(final_color, vec3<f32>(0.299, 0.587, 0.114));
    let war = mix(vec3<f32>(luma), final_color, 0.5) * vec3<f32>(0.90, 0.95, 1.05) * 0.88;
    final_color = mix(final_color, war, mood);

    // Imhof aerial perspective: distance lifts the land toward pale paper-blue
    // haze — depth cue AND a soft horizon instead of a hard edge.
    let haze_t = smoothstep(300.0, 1500.0, frag_dist) * 0.20;
    final_color = mix(final_color, vec3<f32>(0.55, 0.65, 0.70), haze_t);

    let final_alpha = terrain_alpha * lod_opacity;
    return vec4<f32>(final_color, final_alpha);
}
