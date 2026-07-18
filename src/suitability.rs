//! Phase 2a M2 — Suitability layer: the map's opinion about every cell.
//!
//! Computed ONCE from data already loaded (region height raster, biome
//! splat, OSM land mask via ZoneGrid) right after the urbanism grid is
//! ready. Four scores per cell, each 0..1:
//!   - buildable: land + low slope + not wetland biome
//!   - farmable:  flatness (stricter) + biome fitness
//!   - harbor:    water sheltered by coast (bay enclosure) + basin + depth,
//!                clustered into ANCHOR SITES (Havana/Santiago must emerge)
//!   - scenic:    OSM beach flag + coast proximity (tourism later)
//!
//! Storage: ONE region-sized RGBA8 image (R=buildable G=farmable B=harbor
//! A=scenic) whose bytes double as the CPU-side score table (u8 — a Vec<f32>
//! per score would cost 160 MB for the 10M-cell grid, and guides/placement
//! rules never need more than 8-bit precision). The image becomes the M3
//! shader wash; `Suitability::score()` serves the M4 placement rules.
//!
//! Debug: PPV_DUMP_SUIT=prefix writes prefix_{build,farm,harbor,scenic}.pgm.

use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::window::PrimaryWindow;

use crate::camera::StrategyCamera;
use crate::terrain::generator::TerrainMaterial;
use crate::terrain::region::{RegionMaterial, RegionRasters};
use crate::urbanism::{
    area_rules_ok, cursor_terrain_point, image_to_u16, AreaKind, Areas, BrushSize, Exploit,
    GuideMode, HoverExploit, PaintTool, SnapMode, Tool, ZoneGrid, CELL, ELEV_MIN, ELEV_RANGE, X0,
    Z0,
};

/// Harbor anchor site: a sheltered bay where Puerto areas will anchor (M3
/// draws ghost circles here; M4 restricts Puerto painting to these radii).
pub struct HarborAnchor {
    pub world: Vec2,
    pub score: f32,
    /// Rough bay extent in km (from the clustered cell count).
    pub radius_km: f32,
}

#[derive(Clone, Copy)]
#[allow(dead_code)] // consumed by M3 guides / M4 placement rules
pub enum Score {
    Buildable = 0,
    Farmable = 1, // = caña (flat cane land)
    Harbor = 2,
    Scenic = 3,
    // Second guide texture (per-exploit acceptance, 2b feedback pass):
    Cafe = 4,    // foothill band + decent soil
    Madera = 5,  // real forest cover (splat biomes)
    Cantera = 6, // real quarry footprints + halo (tools/10 mask)
}

#[derive(Resource)]
#[allow(dead_code)] // guide/anchors consumed by M3 guides / M4 placement rules
pub struct Suitability {
    pub cols: usize,
    pub rows: usize,
    /// RGBA8 per cell: R build, G farm/caña, B harbor, A scenic.
    pub scores: Vec<u8>,
    /// RGBA8 per cell: R café, G madera, B cantera, A unused.
    pub scores2: Vec<u8>,
    /// Packed guide textures for the shader (hatch/glow).
    pub guide: Handle<Image>,
    pub guide2: Handle<Image>,
    pub anchors: Vec<HarborAnchor>,
}

impl Suitability {
    #[allow(dead_code)] // consumed by M3 guides / M4 placement rules
    pub fn score(&self, c: usize, r: usize, which: Score) -> f32 {
        let i = r * self.cols + c;
        let w = which as usize;
        if w < 4 {
            self.scores[i * 4 + w] as f32 / 255.0
        } else {
            self.scores2[i * 4 + (w - 4)] as f32 / 255.0
        }
    }
}

pub struct SuitabilityPlugin;

impl Plugin for SuitabilityPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (compute_suitability, update_guides).chain());
    }
}

/// M3 — the chart advises: drive the guide uniforms on the shared region
/// material from the selected tool. Suitability wash channel + strength,
/// ghost harbor anchors while Puerto is selected, cursor brush ring with a
/// valid/invalid tint. Writes the material ONLY on real change (a get_mut
/// re-uploads the uniform and re-prepares the bind group).
#[allow(clippy::too_many_arguments)]
fn update_guides(
    suit: Option<Res<Suitability>>,
    region: Option<Res<RegionMaterial>>,
    mut materials: ResMut<Assets<TerrainMaterial>>,
    tool: Res<PaintTool>,
    areas: Res<Areas>,
    grid: Res<ZoneGrid>,
    deposits: Res<crate::urbanism::Deposits>,
    brush_size: Res<BrushSize>,
    hover: Res<HoverExploit>,
    guide_mode: Res<GuideMode>,
    snap: Res<SnapMode>,
    keys: Res<ButtonInput<KeyCode>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    cam_q: Query<(&Camera, &GlobalTransform), With<StrategyCamera>>,
    mut bound: Local<bool>,
) {
    let (Some(suit), Some(region)) = (suit, region) else {
        return;
    };

    // Debug: PPV_GUIDE=urbana|economica|puerto|cana|cafe|madera|cantera
    // forces a kind (and exploit preview) for screenshots.
    let env_guide = std::env::var("PPV_GUIDE").ok();
    let forced_exploit = env_guide.as_deref().and_then(|v| match v {
        "cana" => Some(Exploit::Cana),
        "cafe" => Some(Exploit::Cafe),
        "madera" => Some(Exploit::Madera),
        "cantera" => Some(Exploit::Cantera),
        _ => None,
    });
    let forced_kind = env_guide.as_deref().and_then(|v| match v {
        "urbana" | "ciudad" => Some(AreaKind::Urbana),
        "economica" => Some(AreaKind::Economica),
        "puerto" => Some(AreaKind::Puerto),
        _ => None,
    });
    let active_kind = forced_kind.or(match tool.0 {
        Tool::Area => areas.active.map(|i| areas.list[i].kind),
        _ => None,
    });
    // Which exploit glows — an EXPLICIT reason only, in priority order:
    // env force > hovering a Desarrollar button (transient preview) > the
    // UI "Guia:" pin (map inspection, any tool) > Auto = the selected
    // area's own exploit. Carving or selecting a plain Recursos shows NO
    // glow anymore: the old caña fallback read as a bug (cane soil glowing
    // uninvited); Recursos carving has no soil gate, so it needs no guide.
    let glow_exploit = match *guide_mode {
        GuideMode::Off => None,
        GuideMode::Pin(pinned) => forced_exploit.or(hover.0).or(Some(pinned)),
        GuideMode::Auto => forced_exploit.or(hover.0).or(match tool.0 {
            // M0.5 exploit-first: while CARVING an Económica the exploit's
            // acceptance glow lights too — the boundary clips to it, so the
            // player must see it while drawing (not only when selecting).
            Tool::Select | Tool::Area => areas.active.and_then(|i| areas.list[i].exploit),
            _ => None,
        }),
    };

    // Guide language (Toni, 2026-07-16): HATCH warns free-form kinds away
    // from bad land; GLOW lights up the zones that ACCEPT a gated placement.
    // Each exploit glows ITS OWN acceptance channel: caña 1, café 4,
    // madera 5, cantera 6.
    // x = channel, y = hatch strength, z = harbor-disc gate, w = glow.
    let mut guide = match active_kind {
        Some(AreaKind::Urbana) | Some(AreaKind::Economica) => Vec4::new(0.0, 0.55, 0.0, 0.0),
        Some(AreaKind::Puerto) => Vec4::new(2.0, 0.0, 1.0, 0.0),
        _ => Vec4::ZERO,
    };
    if let Some(e) = glow_exploit {
        // guide.x is shared between hatch and glow, so the exploit overlay
        // replaces the hatch while active (inspection beats the carve warn).
        // M9: Tabaco/Cultivos share the farm-soil channel; deposit exploits
        // (Niquel/Petroleo) and mills glow nothing here — deposits get
        // anchor DISCS below, mills keep the buildable hatch.
        let ch = match e {
            Exploit::Cana | Exploit::Tabaco | Exploit::Cultivos => Some(1.0),
            Exploit::Cafe => Some(4.0),
            Exploit::Madera => Some(5.0),
            Exploit::Cantera => Some(6.0),
            Exploit::Niquel
            | Exploit::Petroleo
            | Exploit::Central
            | Exploit::Aserradero
            | Exploit::Refineria => None,
        };
        if let Some(ch) = ch {
            guide = Vec4::new(ch, 0.0, 0.0, 0.55);
        }
    }

    // Harbor GLOW discs (radius = the placement rule) while Puerto is
    // active. Deposits no longer use discs — the CANTERA channel glows the
    // real quarry footprints instead.
    let mut anchors = [Vec4::ZERO; 12];
    if matches!(active_kind, Some(AreaKind::Puerto)) {
        for (k, slot) in anchors.iter_mut().enumerate() {
            if let Some(a) = suit.anchors.get(k) {
                *slot = Vec4::new(a.world.x, a.world.y, a.radius_km, 1.0);
            }
        }
    } else if let Some(dk) = glow_exploit.and_then(|e| e.deposit_kind()) {
        // M9: mines & wells glow their deposit reach the way ports glow
        // bays — the disc IS the placement rule.
        let mut k = 0;
        for (_, p, kind) in deposits.0.iter() {
            if *kind == dk && k < anchors.len() {
                anchors[k] = Vec4::new(p.x, p.y, crate::urbanism::DEPOSIT_RADIUS_KM, 1.0);
                k += 1;
            }
        }
    }
    guide.z = if anchors[0].w > 0.5 { 1.0 } else { 0.0 };

    // Brush ring at the cursor while an area tool is live: real brush
    // radius, tinted by the FULL placement rules (Shift shows the override).
    let overridden = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    let mut brush = Vec4::ZERO;
    if let Some(kind) = active_kind {
        if let Ok((camera, gtf)) = cam_q.single() {
            if let Some(p) = cursor_terrain_point(&grid, &windows, camera, gtf) {
                if let Some((c, r)) = grid.cell_at_world(p.x, p.z) {
                    let valid = area_rules_ok(&grid, Some(&*suit), c, r, kind, overridden);
                    let radius = (brush_size.0 as f32 * CELL * 0.5).max(0.3);
                    brush = Vec4::new(p.x, p.z, radius, valid as u32 as f32);
                }
            }
        }
    }

    // M0.5 border emphasis: while a POLITICAL polygon tool + the snap magnet
    // are live, the frontier you can pin to thickens and lights up (a thin
    // shared line between two units was invisible). x = layer, y = strength.
    let border_hi = if snap.0 {
        match tool.0 {
            Tool::Division => Vec4::new(1.0, 1.0, 0.0, 0.0),
            Tool::Partition => Vec4::new(2.0, 1.0, 0.0, 0.0),
            _ => Vec4::ZERO,
        }
    } else {
        Vec4::ZERO
    };

    // Immutable pre-check: get_mut flags the asset modified even when we
    // write nothing, which would re-prepare the bind group every frame.
    // The brush position is QUANTIZED (~0.2 km): re-preparing the material
    // on every sub-cell cursor move stuttered while painting.
    let unchanged = materials.get(&region.0).is_some_and(|m| {
        *bound
            && m.datos.guide == guide
            && m.datos.anchors == anchors
            && m.datos.border_hi == border_hi
            && m.datos.brush.zw() == brush.zw()
            && m.datos.brush.xy().distance(brush.xy()) < 0.2
    });
    if unchanged {
        return;
    }
    let Some(mat) = materials.get_mut(&region.0) else {
        return;
    };
    if !*bound {
        mat.guide_map = Some(suit.guide.clone());
        mat.guide_map2 = Some(suit.guide2.clone());
        *bound = true;
        println!(
            "[SUIT] Guías enlazadas al material (canal {:.0}, wash {:.2})",
            guide.x, guide.y
        );
    }
    mat.datos.guide = guide;
    mat.datos.brush = brush;
    mat.datos.anchors = anchors;
    mat.datos.border_hi = border_hi;
}

// === Biome decode (CPU twin of decode_biome in terrain_fragment.wgsl) =========
// Palette = tools/config.py BIOME_RGBA (8-bit, exact values in the raster).
// Index here = BIOMES order (0-based); 13/14 tundra/glacier via alpha.

const BIOME_RGB: [[u8; 3]; 13] = [
    [0, 255, 0],     // 0 rainforest
    [50, 200, 0],    // 1 tropic_dry
    [0, 180, 100],   // 2 tropic_conif
    [0, 150, 50],    // 3 temp_broad
    [0, 120, 80],    // 4 temp_conif
    [0, 153, 102],   // 5 taiga
    [127, 127, 0],   // 6 savanna
    [127, 0, 127],   // 7 temp_grass
    [0, 200, 150],   // 8 flooded
    [100, 100, 100], // 9 montane
    [76, 178, 0],    // 10 mediterranean
    [255, 0, 0],     // 11 desert
    [0, 255, 200],   // 12 mangroves
];

/// How much a biome welcomes construction (wetlands say no).
const BUILD_W: [f32; 13] = [
    0.85, 0.95, 0.9, 0.9, 0.9, 0.9, 1.0, 1.0, 0.15, 0.55, 1.0, 0.8, 0.1,
];
/// How much a biome welcomes agriculture (director/06: savanna/grass high,
/// forest medium, wetland low).
const FARM_W: [f32; 13] = [
    0.6, 0.85, 0.5, 0.5, 0.45, 0.4, 1.0, 1.0, 0.15, 0.15, 0.9, 0.1, 0.1,
];
/// How much a biome IS forest (madera acceptance — real tree cover).
const WOOD_W: [f32; 13] = [
    1.0, 0.75, 1.0, 1.0, 1.0, 1.0, 0.15, 0.1, 0.4, 0.3, 0.5, 0.0, 0.6,
];

pub(crate) fn nearest_biome(rgb: [u8; 3]) -> usize {
    let mut best = 0;
    let mut best_d = i32::MAX;
    for (i, p) in BIOME_RGB.iter().enumerate() {
        let d = (0..3)
            .map(|k| (rgb[k] as i32 - p[k] as i32).pow(2))
            .sum::<i32>();
        if d < best_d {
            best_d = d;
            best = i;
        }
    }
    best
}

// === Harbor scoring (full resolution + summed-area tables) =====================
// Coarse grids are a trap here: Cuba's pocket bays (Havana, Santiago) are
// only a few cells wide, and majority-downsampling erases the bay before it
// can be scored. Full res with SAT window queries is exact AND fast.

/// Enclosure window half-size in cells (4 km: tight enough that a short pocket bay like Havana reads enclosed).
const ENC_R: usize = 16;
/// Basin window half-size (2 km: rivers are thin, real bays hold water here).
const BASIN_R: usize = 8;
/// Keep at most this many anchor sites, best first.
const MAX_ANCHORS: usize = 12;
/// Ocean flood may cross this much land (in 0.25 km cells): Cuba's pocket
/// bays (Havana 2.0 km, Cienfuegos 1.5 km, Santiago/Nuevitas 0.75 km —
/// measured) have entrance channels NARROWER than a sim cell, so allTouched
/// rasterization seals them; a porous flood reopens them.
const OCEAN_LAND_BUDGET: u32 = 10;
/// Two anchors closer than this merge into the stronger one (km).
const ANCHOR_MIN_SEP_KM: f32 = 20.0;

/// Known Cuban harbor bays, for the debug printout only (world x, z, name).
const KNOWN_BAYS: [(f32, f32, &str); 12] = [
    (-9148.0, -2570.0, "La Habana"),
    (-9194.0, -2556.0, "Mariel"),
    (-9240.0, -2551.0, "Bahia Honda"),
    (-9061.0, -2561.0, "Matanzas"),
    (-9019.0, -2559.0, "Cardenas"),
    (-8939.0, -2459.0, "Cienfuegos"),
    (-8582.0, -2394.0, "Nuevitas"),
    (-8511.0, -2355.0, "Puerto Padre"),
    (-8413.0, -2309.0, "Nipe"),
    (-8432.0, -2220.0, "Santiago"),
    (-8350.0, -2211.0, "Guantanamo"),
    (-8569.0, -2260.0, "Manzanillo"),
];

// === THE COMPUTE PASS ==========================================================

#[allow(clippy::too_many_arguments)]
fn compute_suitability(
    mut done: Local<bool>,
    grid: Res<ZoneGrid>,
    rasters: Option<Res<RegionRasters>>,
    mut images: ResMut<Assets<Image>>,
    mut commands: Commands,
) {
    if *done || !grid.ready {
        return;
    }
    let Some(rasters) = rasters else { return };
    let (Some(himg), Some(simg), Some(wimg)) = (
        images.get(&rasters.height),
        images.get(&rasters.splat),
        images.get(&rasters.water_sdf),
    ) else {
        return;
    };
    let Some((hd, hstride)) = image_to_u16(himg) else {
        println!("[SUIT] ERROR: raster de altura sin datos CPU");
        *done = true;
        return;
    };
    let Some((wd, wstride)) = image_to_u16(wimg) else {
        println!("[SUIT] ERROR: SDF de agua sin datos CPU");
        *done = true;
        return;
    };
    let wrows_sdf = wimg.texture_descriptor.size.height as usize;
    let hrows = himg.texture_descriptor.size.height as usize;
    let Some(sdata) = simg.data.as_ref().cloned() else {
        println!("[SUIT] ERROR: splat sin datos CPU");
        *done = true;
        return;
    };
    let sstride = simg.texture_descriptor.size.width as usize;
    let srows = simg.texture_descriptor.size.height as usize;
    *done = true;
    let t0 = std::time::Instant::now();

    let (cols, rows) = (grid.cols, grid.rows);
    let n = cols * rows;
    let elev_at = |c: usize, r: usize| -> f32 {
        let v = hd[r.min(hrows - 1) * hstride + c.min(hstride - 1)];
        v as f32 / 65535.0 * ELEV_RANGE + ELEV_MIN
    };

    // --- Pass 1: coast distance (multi-source BFS over land, in cells) --------
    let mut coast_d = vec![u16::MAX; n];
    let mut queue = std::collections::VecDeque::new();
    for r in 0..rows {
        for c in 0..cols {
            let i = r * cols + c;
            if grid.water[i] {
                continue;
            }
            let coastal = [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)].iter().any(|&(dx, dy)| {
                let (nc, nr) = (c as i32 + dx, r as i32 + dy);
                nc < 0
                    || nr < 0
                    || nc >= cols as i32
                    || nr >= rows as i32
                    || grid.water[nr as usize * cols + nc as usize]
            });
            if coastal {
                coast_d[i] = 0;
                queue.push_back(i);
            }
        }
    }
    while let Some(i) = queue.pop_front() {
        let (c, r) = (i % cols, i / cols);
        let d = coast_d[i];
        for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
            let (nc, nr) = (c as i32 + dx, r as i32 + dy);
            if nc < 0 || nr < 0 || nc >= cols as i32 || nr >= rows as i32 {
                continue;
            }
            let j = nr as usize * cols + nc as usize;
            if !grid.water[j] && coast_d[j] == u16::MAX {
                coast_d[j] = d + 1;
                queue.push_back(j);
            }
        }
    }

    // --- Pass 2: harbor (full res, SDF-water) -----------------------------------
    // Water for HARBOR purposes comes from the render water SDF (< 0.5 =
    // water), NOT the allTouched sim mask: allTouched rasterization shreds
    // convoluted pocket bays (Havana keeps ~20 speckle cells of an ~80 cell
    // basin). The SDF speckles them too (narrow arms at 0.125 km/px), so a
    // cell counts as water if ANY of its 2x2 SDF texels is water — that
    // half-texel dilation heals the speckle and re-opens every entrance
    // channel (measured: all pocket bays reach the ocean at flood cost 0).
    let swater: Vec<bool> = (0..n)
        .map(|i| {
            let (c, r) = (i % cols, i / cols);
            (0..4).any(|k| {
                let sx = (2 * c + (k & 1)).min(wstride - 1);
                let sy = (2 * r + (k >> 1)).min(wrows_sdf - 1);
                wd[sy * wstride + sx] < 32768
            })
        })
        .collect();
    // Ocean connectivity, POROUS: 0-1 BFS from border water where stepping
    // onto land costs 1 cell of budget. Inland lakes never anchor, but
    // pocket bays behind sealed sub-cell channels do.
    let mut land_cost = vec![u32::MAX; n];
    let mut dq = std::collections::VecDeque::new();
    for r in 0..rows {
        for c in 0..cols {
            if (r == 0 || c == 0 || r == rows - 1 || c == cols - 1) && swater[r * cols + c] {
                land_cost[r * cols + c] = 0;
                dq.push_back(r * cols + c);
            }
        }
    }
    while let Some(i) = dq.pop_front() {
        let (c, r) = (i % cols, i / cols);
        let d = land_cost[i];
        for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
            let (nc, nr) = (c as i32 + dx, r as i32 + dy);
            if nc < 0 || nr < 0 || nc >= cols as i32 || nr >= rows as i32 {
                continue;
            }
            let j = nr as usize * cols + nc as usize;
            let nd = d + if swater[j] { 0 } else { 1 };
            if nd < land_cost[j] && nd <= OCEAN_LAND_BUDGET {
                land_cost[j] = nd;
                if nd == d {
                    dq.push_front(j);
                } else {
                    dq.push_back(j);
                }
            }
        }
    }
    // Summed-area table of land cells: any-size window land counts in O(1).
    let sw = cols + 1;
    let mut sat = vec![0u32; sw * (rows + 1)];
    for r in 0..rows {
        for c in 0..cols {
            sat[(r + 1) * sw + c + 1] = sat[r * sw + c + 1] + sat[(r + 1) * sw + c]
                - sat[r * sw + c]
                + !swater[r * cols + c] as u32;
        }
    }
    // Land cells inside the clamped window; out-of-bounds counts as water
    // (off-region = open sea), handled by keeping the FULL window area in the
    // caller's denominator.
    let land_in = |c: usize, r: usize, hr: usize| -> u32 {
        let (c0, r0) = (c.saturating_sub(hr), r.saturating_sub(hr));
        let (c1, r1) = ((c + hr).min(cols - 1), (r + hr).min(rows - 1));
        sat[(r1 + 1) * sw + c1 + 1] + sat[r0 * sw + c0] - sat[r0 * sw + c1 + 1]
            - sat[(r1 + 1) * sw + c0]
    };
    // Shelter score per ocean-reachable water cell: enclosure (land fraction,
    // 6 km window) above the ~0.5 of a straight coast, times basin water
    // (2 km window — kills thin rivers), times a mild depth weight (ETOPO
    // bays are shallow after average-resampling; never a hard gate).
    let enc_area = (2 * ENC_R + 1).pow(2) as f32;
    let basin_area = (2 * BASIN_R + 1).pow(2) as f32;
    let mut hscore = vec![0.0f32; n];
    for r in 0..rows {
        for c in 0..cols {
            let i = r * cols + c;
            if !swater[i] || land_cost[i] == u32::MAX {
                continue;
            }
            let enclosure = land_in(c, r, ENC_R) as f32 / enc_area;
            let enc = ((enclosure - 0.45) / 0.35).clamp(0.0, 1.0);
            if enc <= 0.0 {
                continue;
            }
            // Normalized against a SMALL real bay (Havana ~0.30 water in the
            // 4 km window; rivers ~0.12) — /0.5 buried Havana below the
            // anchor threshold. Depth stays a mild tiebreaker only: ETOPO's
            // average-resample fills the deep pocket bays with land.
            let basin = (1.0 - land_in(c, r, BASIN_R) as f32 / basin_area) / 0.3;
            let depth = 0.75 + 0.25 * (-elev_at(c, r) / 15.0).clamp(0.0, 1.0);
            hscore[i] = enc * basin.clamp(0.0, 1.0) * depth;
        }
    }

    // --- Anchor sites: cluster top-scoring cells --------------------------------
    let max_score = hscore.iter().cloned().fold(0.0f32, f32::max);
    let thresh = max_score * 0.55;
    let mut visited = vec![false; n];
    let mut anchors: Vec<HarborAnchor> = Vec::new();
    if max_score > 0.0 {
        for start in 0..n {
            if visited[start] || hscore[start] < thresh {
                continue;
            }
            // Flood the cluster, tracking its peak cell and size.
            let mut stack = vec![start];
            visited[start] = true;
            let (mut peak, mut peak_s, mut cells) = (start, hscore[start], 0usize);
            while let Some(i) = stack.pop() {
                cells += 1;
                if hscore[i] > peak_s {
                    peak = i;
                    peak_s = hscore[i];
                }
                let (c, r) = (i % cols, i / cols);
                for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                    let (nc, nr) = (c as i32 + dx, r as i32 + dy);
                    if nc < 0 || nr < 0 || nc >= cols as i32 || nr >= rows as i32 {
                        continue;
                    }
                    let j = nr as usize * cols + nc as usize;
                    if !visited[j] && hscore[j] >= thresh {
                        visited[j] = true;
                        stack.push(j);
                    }
                }
            }
            let (pc, pr) = (peak % cols, peak / cols);
            let world = Vec2::new(
                X0 + (pc as f32 + 0.5) * CELL,
                Z0 + (pr as f32 + 0.5) * CELL,
            );
            anchors.push(HarborAnchor {
                world,
                score: peak_s,
                // Cluster area in km² -> equivalent-circle radius.
                radius_km: (cells as f32 * CELL * CELL / std::f32::consts::PI)
                    .sqrt()
                    .max(1.5),
            });
        }
        anchors.sort_by(|a, b| b.score.total_cmp(&a.score));
        // Merge near-duplicates into the stronger site.
        let mut kept: Vec<HarborAnchor> = Vec::new();
        for a in anchors {
            if kept
                .iter()
                .all(|k| k.world.distance(a.world) >= ANCHOR_MIN_SEP_KM)
            {
                kept.push(a);
            }
            if kept.len() >= MAX_ANCHORS {
                break;
            }
        }
        anchors = kept;
    }
    for (i, a) in anchors.iter().enumerate() {
        let name = KNOWN_BAYS
            .iter()
            .find(|(x, z, _)| Vec2::new(*x, *z).distance(a.world) < 15.0)
            .map(|(_, _, n)| *n)
            .unwrap_or("?");
        println!(
            "[SUIT] Ancla puerto #{}: ({:.0}, {:.0}) score {:.2} r~{:.1} km [{}]",
            i + 1,
            a.world.x,
            a.world.y,
            a.score,
            a.radius_km,
            name
        );
    }

    // --- Pass 3: full-res scores, packed RGBA8 --------------------------------
    // Real quarry footprints (tools/10 mask) feed the CANTERA channel: the
    // glow marks the actual place, not an abstract circle.
    let root = std::env::var("BEVY_ASSET_ROOT").unwrap_or_else(|_| ".".into());
    let mut quarry_mask = vec![0u8; 0];
    if let Ok(entries) = std::fs::read_dir(
        std::path::Path::new(&root).join("assets/maps/startstate"),
    ) {
        for e in entries.flatten() {
            if e.file_name().to_string_lossy().ends_with("_canteras.bin") {
                if let Ok(raw) = std::fs::read(e.path()) {
                    if raw.len() == n {
                        if quarry_mask.is_empty() {
                            quarry_mask = raw;
                        } else {
                            for (a, b) in quarry_mask.iter_mut().zip(&raw) {
                                *a = (*a).max(*b);
                            }
                        }
                    }
                }
            }
        }
    }
    let mut scores = vec![0u8; n * 4];
    let mut scores2 = vec![0u8; n * 4];
    for r in 0..rows {
        for c in 0..cols {
            let i = r * cols + c;
            let px = &mut scores[i * 4..i * 4 + 4];
            px[2] = (hscore[i] * 255.0) as u8;
            if grid.water[i] {
                continue; // buildable/farmable/scenic are land concepts
            }
            // Slope from the cell's 4 corner texels (world-truth heights;
            // terrain_y is exaggerated+clamped, so re-derive from raw metres).
            let e00 = elev_at(c, r);
            let e10 = elev_at(c + 1, r);
            let e01 = elev_at(c, r + 1);
            let e11 = elev_at(c + 1, r + 1);
            let emax = e00.max(e10).max(e01).max(e11);
            let emin = e00.min(e10).min(e01).min(e11);
            let slope = (emax - emin) / (CELL * 1000.0); // rise/run
            // Splat texel for this cell (raster texel (c,r) = cell corner;
            // nearest is fine at equal resolution).
            let si = r.min(srows - 1) * sstride + c.min(sstride - 1);
            let srgb = [sdata[si * 4], sdata[si * 4 + 1], sdata[si * 4 + 2]];
            let sa = sdata[si * 4 + 3];
            let biome = nearest_biome(srgb);
            // Tundra/glacier alpha coding never triggers in Cuba; the beach
            // flag band (~46) does.
            let beach = (26..=71).contains(&sa);

            let flat_build = (1.0 - slope / 0.35).clamp(0.0, 1.0);
            let flat_farm = (1.0 - slope / 0.18).clamp(0.0, 1.0);
            px[0] = (flat_build * BUILD_W[biome] * 255.0) as u8;
            px[1] = (flat_farm * FARM_W[biome] * 255.0) as u8;
            let coast_km = coast_d[i] as f32 * CELL;
            let scenic = if beach {
                1.0
            } else {
                (1.0 - coast_km / 3.0).clamp(0.0, 1.0) * 0.6
            };
            px[3] = (scenic * 255.0) as u8;
            // Per-exploit channels (2b): each crop/resource glows ITS place.
            let px2 = &mut scores2[i * 4..i * 4 + 4];
            let elev = (e00 + e11) * 0.5;
            // Café: foothill band (60-800 m) with decent soil; tolerates
            // slopes cane won't (coffee country = hills, not plains).
            let band = ((elev - 60.0) / 90.0).clamp(0.0, 1.0)
                * (1.0 - ((elev - 600.0) / 300.0).clamp(0.0, 1.0));
            let slope_ok = (1.0 - (slope - 0.35).max(0.0) / 0.30).clamp(0.0, 1.0);
            px2[0] = (FARM_W[biome].max(0.4) * band * slope_ok * 255.0) as u8;
            // Madera: real tree cover from the splat.
            px2[1] = (WOOD_W[biome] * 255.0) as u8;
            // Cantera: real quarry footprint + halo.
            px2[2] = quarry_mask.get(i).copied().unwrap_or(0);
        }
    }

    // --- Debug dumps -----------------------------------------------------------
    if let Ok(prefix) = std::env::var("PPV_DUMP_SUIT") {
        for (ch, name) in [(0, "build"), (1, "farm"), (2, "harbor"), (3, "scenic")] {
            let mut buf = format!("P5\n{} {}\n255\n", cols, rows).into_bytes();
            buf.extend((0..n).map(|i| scores[i * 4 + ch]));
            let path = format!("{}_{}.pgm", prefix, name);
            let _ = std::fs::write(&path, buf);
            println!("[SUIT] Dump -> {}", path);
        }
    }

    // --- Guide textures (shader samples one channel per selected tool) ---------
    let mk_guide = |data: Vec<u8>| {
        let mut img = Image::new(
            Extent3d {
                width: cols as u32,
                height: rows as u32,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            data,
            TextureFormat::Rgba8Unorm,
            RenderAssetUsages::default(),
        );
        img.sampler = ImageSampler::linear(); // scalar channels: smooth wash
        img
    };
    let guide = images.add(mk_guide(scores.clone()));
    let guide2 = images.add(mk_guide(scores2.clone()));

    println!(
        "[SUIT] Idoneidad calculada en {:.1}s: {} anclas de puerto, max harbor {:.2}",
        t0.elapsed().as_secs_f32(),
        anchors.len(),
        max_score
    );
    commands.insert_resource(Suitability {
        cols,
        rows,
        scores,
        scores2,
        guide,
        guide2,
        anchors,
    });
}
