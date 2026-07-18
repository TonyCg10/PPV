//! The ONE region grid: cell layers, coords, terrain queries (M15.4).

use super::*;
use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::window::PrimaryWindow;
use crate::terrain::lod::RELIEF_EXAGGERATION;

// === REGION: THE one grid — 0.25 km cells covering Cuba =======================
// World mapping: x = lon * 111.111, z = -lat * 111.111 (1 unit ≈ 1 km).
// MERGED 2026-07-15: sim cells, paint texels and the region height raster all
// share this grid (cell (c,r) spans raster texels c..c+1 x r..r+1). Must match
// tools/config.py REGION and the region rasters from tools/09.
pub const X0: f32 = -9500.0; // lon ~ -85.5 (west of Cabo San Antonio)
pub const Z0: f32 = -2622.0; // lat ~ 23.6 (north of Havana)
pub const COLS: usize = 5336; // -> lon ~ -73.5 (east of Punta Maisí)
pub const ROWS: usize = 1872; //  -> lat ~ 19.4 (south of Cabo Cruz)
pub const CELL: f32 = 0.25;

// Elevation packing (keep in sync with tools/config.py + terrain_height.wgsl).
pub const ELEV_MIN: f32 = -11000.0;
pub const ELEV_RANGE: f32 = 20000.0;

/// DERIVED per-cell view for the legacy sim (connectivity/supply/growth).
/// Written when areas are painted; never a player-facing tool anymore.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Zone {
    Empty,
    City,
    Farm,
    Road,
    Port,
}

/// M15: wear at which a network cell BREAKS (loses its discount entirely
/// — a dead bridge is terrain again). Units are wear-points; base decay
/// ~3.6/day breaks an unmaintained road in ~3 years, a saturated one in
/// under one.
pub const WEAR_BREAK: u16 = 4000;

#[derive(Resource)]
pub struct ZoneGrid {
    pub cols: usize,
    pub rows: usize,
    pub zones: Vec<Zone>,
    pub water: Vec<bool>,
    pub fed: Vec<bool>,
    pub terrain_y: Vec<f32>,
    /// Administrative division per cell (0 = none, else DivisionDef index + 1).
    pub division: Vec<u16>,
    /// Political partition per cell (0 = none, else PartitionDef index + 1).
    /// Same liquid layer one level down (director/08).
    pub partition: Vec<u16>,
    /// Functional area per cell (0 = none, else AreaDef index + 1).
    pub area: Vec<u16>,
    /// 2b: is this cell BUILT? Areas are footprints; development fills them.
    /// Undeveloped Recursos renders as bare terrain, undeveloped city-kind as
    /// ghost wash; the sim only counts developed cells.
    pub developed: Vec<bool>,
    /// M14: this cell carries TRACK (rail is a flag over the road lattice:
    /// cheaper to traverse, far higher capacity, expensive to build).
    pub rail: Vec<bool>,
    /// M15: wear per network cell (0 new .. WEAR_BREAK broken). Only
    /// meaningful where roads/rail run; fresh construction resets it.
    pub wear: Vec<u16>,
    /// Bounding box (c0, r0, c1, r1) of every cell that ever held an area or
    /// road — sim ticks and paint rewrites iterate THIS window, not all 10M
    /// cells (full-grid scans every second were a guaranteed stutter).
    pub active: Option<(usize, usize, usize, usize)>,
    pub ready: bool,
    pub dirty: bool,
    /// Divisions layer changed (repaints its own image; it changes rarely).
    pub dirty_div: bool,
}

impl ZoneGrid {
    pub(crate) fn new() -> Self {
        let n = COLS * ROWS;
        Self {
            cols: COLS,
            rows: ROWS,
            zones: vec![Zone::Empty; n],
            water: vec![true; n],
            fed: vec![false; n],
            terrain_y: vec![0.0; n],
            division: vec![0; n],
            partition: vec![0; n],
            area: vec![0; n],
            developed: vec![false; n],
            rail: vec![false; n],
            wear: vec![0; n],
            active: None,
            ready: false,
            dirty: false,
            dirty_div: false,
        }
    }

    /// Grow the active window to include (c, r).
    pub(crate) fn bump_active(&mut self, c: usize, r: usize) {
        self.active = Some(match self.active {
            None => (c, r, c, r),
            Some((c0, r0, c1, r1)) => (c0.min(c), r0.min(r), c1.max(c), r1.max(r)),
        });
    }

    #[inline]
    pub(crate) fn idx(&self, c: usize, r: usize) -> usize {
        r * self.cols + c
    }

    pub(crate) fn cell_at_world(&self, x: f32, z: f32) -> Option<(usize, usize)> {
        let c = (x - X0) / CELL;
        let r = (z - Z0) / CELL;
        if c < 0.0 || r < 0.0 || c >= self.cols as f32 || r >= self.rows as f32 {
            return None;
        }
        Some((c as usize, r as usize))
    }

    pub(crate) fn neighbors4(&self, c: usize, r: usize) -> Vec<(usize, usize)> {
        let mut v = Vec::with_capacity(4);
        if c > 0 {
            v.push((c - 1, r));
        }
        if c + 1 < self.cols {
            v.push((c + 1, r));
        }
        if r > 0 {
            v.push((c, r - 1));
        }
        if r + 1 < self.rows {
            v.push((c, r + 1));
        }
        v
    }

    /// Paint a division id (0 clears). Land-only, so borders follow coastlines.
    pub(crate) fn paint_division(&mut self, c: usize, r: usize, id: u16) {
        let i = self.idx(c, r);
        if id != 0 && self.water[i] {
            return;
        }
        if self.division[i] != id {
            self.division[i] = id;
            self.dirty_div = true;
        }
    }

    /// Paint a partition id (0 clears) — the division verb one level down.
    /// Lives in the zones paint image, so it flags `dirty`, not `dirty_div`.
    pub(crate) fn paint_partition(&mut self, c: usize, r: usize, id: u16) {
        let i = self.idx(c, r);
        if id != 0 && self.water[i] {
            return;
        }
        if self.partition[i] != id {
            self.partition[i] = id;
            self.dirty = true;
            self.bump_active(c, r);
        }
    }

    /// Would `paint_area` apply here? (Shared with the M3 brush-ring tint.)
    /// ALL kinds need only land now — a Puerto is the LAND half of a port
    /// (Toni: "water for now let's not touch it"); the harbor-zone gate lives
    /// in `area_rules_ok`, not here, so a port can sit back from the water.
    pub(crate) fn can_paint_area(&self, c: usize, r: usize, _kind: AreaKind) -> bool {
        !self.water[self.idx(c, r)]
    }

    /// Paint a cell into an area (id = AreaDef index + 1) and refresh the
    /// derived Zone view. 2b: assignment is a FOOTPRINT — the cell starts
    /// undeveloped (growth/exploitation fills it). Returns whether applied.
    pub(crate) fn paint_area(&mut self, c: usize, r: usize, id: u16, kind: AreaKind) -> bool {
        if !self.can_paint_area(c, r, kind) {
            return false;
        }
        let i = self.idx(c, r);
        // Carves clip at roads/areas now (carve_claims_cell), so a claimed
        // cell is always free ground: the derived zone applies plainly.
        // (Roads drawn OVER a field afterwards still thread it: mark_road
        // claims Farm cells — the asymmetry is the road verb's privilege.)
        let z = kind.derived_zone();
        if self.area[i] != id || self.zones[i] != z {
            self.area[i] = id;
            self.zones[i] = z;
            self.developed[i] = false;
            self.dirty = true;
            self.bump_active(c, r);
        }
        true
    }

    /// Erase a cell: clears area, derived zone and development.
    pub(crate) fn erase_cell(&mut self, c: usize, r: usize) {
        let i = self.idx(c, r);
        if self.zones[i] != Zone::Empty || self.area[i] != 0 || self.developed[i] {
            self.zones[i] = Zone::Empty;
            self.area[i] = 0;
            self.developed[i] = false;
            self.dirty = true;
        }
    }

    /// Mark a cell as road for SIM connectivity (the visual is the stroke
    /// distance field). Claims Empty AND Farm cells (a road through a cane
    /// field threads the network through it — farm adjacency counts all
    /// along the crossing); a road through city-kind stays City (the city IS
    /// the network). Roads over water = bridges.
    /// M14: mark a network cell — road, or rail when `rail` (the rail flag
    /// rides on top of the lattice; it sets even where the zone stays City,
    /// track through a town is still track). New construction is pristine.
    pub(crate) fn mark_way(&mut self, c: usize, r: usize, rail: bool) {
        let i = self.idx(c, r);
        if matches!(self.zones[i], Zone::Empty | Zone::Farm) {
            self.zones[i] = Zone::Road;
            self.dirty = true;
            self.bump_active(c, r);
        }
        if rail {
            self.rail[i] = true;
            self.bump_active(c, r);
        }
        self.wear[i] = 0; // fresh asphalt/track (M15)
    }

    /// Un-road a cell (stroke removed/undone): restore the derived zone of
    /// whatever area still owns it, not bare Empty.
    pub(crate) fn unmark_road(&mut self, i: usize, areas: &Areas) {
        self.rail[i] = false;
        if self.zones[i] != Zone::Road {
            return;
        }
        self.zones[i] = match self.area[i] {
            0 => Zone::Empty,
            id => areas
                .list
                .get(id as usize - 1)
                .map(|a| a.kind.derived_zone())
                .unwrap_or(Zone::Empty),
        };
        self.dirty = true;
    }
}

// Texel data + row stride of a 16-bit image (the region height raster).
pub(crate) fn image_to_u16(img: &Image) -> Option<(Vec<u16>, usize)> {
    let data = img.data.as_ref()?;
    let stride = img.texture_descriptor.size.width as usize;
    Some((
        data.chunks_exact(2)
            .map(|b| u16::from_le_bytes([b[0], b[1]]))
            .collect(),
        stride,
    ))
}

// Wait for the region height raster (loaded by terrain::region), then build
// THE grid: heights from the raster corners of each cell, land/water from the
// OSM mask. One grid — no more parallel tile grids.
pub(crate) fn build_grid(
    mut grid: ResMut<ZoneGrid>,
    rasters: Option<Res<crate::terrain::region::RegionRasters>>,
    mut images: ResMut<Assets<Image>>,
    mut divisions: ResMut<Divisions>,
    mut commands: Commands,
) {
    if grid.ready {
        return;
    }
    let Some(rasters) = rasters else { return };
    let Some(himg) = images.get(&rasters.height) else { return };
    let raster_rows = himg.texture_descriptor.size.height as usize;
    let Some((hd, stride)) = image_to_u16(himg) else {
        println!("[URBAN] ERROR: raster de altura sin datos CPU");
        grid.ready = true;
        return;
    };

    for r in 0..grid.rows {
        for c in 0..grid.cols {
            let i = r * grid.cols + c;
            // Conservative height: max of the cell's 4 corner texels, so ray
            // picking never lands under the displaced surface.
            let mut e16 = 0u16;
            for dy in 0..=1usize {
                for dx in 0..=1usize {
                    let sx = (c + dx).min(stride - 1);
                    let sy = (r + dy).min(raster_rows - 1);
                    e16 = e16.max(hd[sy * stride + sx]);
                }
            }
            let elev_m = e16 as f32 / 65535.0 * ELEV_RANGE + ELEV_MIN;
            grid.terrain_y[i] = elev_m.max(0.0) * 0.001 * RELIEF_EXAGGERATION;
        }
    }

    // Authoritative land/water from the SAME OSM polygons the render uses
    // (tools/08, allTouched): sim land == painted-map land, and sub-texel
    // features like Varadero's spit stay paintable.
    let root = std::env::var("BEVY_ASSET_ROOT").unwrap_or_else(|_| ".".into());
    let mask_path = std::path::Path::new(&root).join("assets/maps/land_mask_cuba.bin");
    match std::fs::read(&mask_path) {
        Ok(mask) if mask.len() == grid.cols * grid.rows => {
            for i in 0..mask.len() {
                grid.water[i] = mask[i] == 0;
            }
            println!("[URBAN] Máscara de tierra OSM aplicada");
        }
        _ => println!("[URBAN] ERROR: falta land_mask_cuba.bin (tools/08) — todo agua"),
    }

    let land = grid.water.iter().filter(|w| !**w).count();
    grid.ready = true;
    grid.dirty = true;
    let (rw, rh) = road_sdf_dims();
    let mut road_img = Image::new_fill(
        Extent3d {
            width: rw as u32,
            height: rh as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &[255],
        TextureFormat::R8Unorm,
        RenderAssetUsages::default(),
    );
    road_img.sampler = ImageSampler::linear();
    commands.insert_resource(PaintMaps {
        zones: images.add(paint_image(COLS, ROWS)),
        divisions: images.add(paint_image(COLS, ROWS)),
        roads: images.add(road_img),
    });
    println!(
        "[URBAN] Grid único {}x{} ({} km/celda): {} celdas de tierra ({:.0}%)",
        grid.cols, grid.rows, CELL, land,
        100.0 * land as f32 / (grid.cols * grid.rows) as f32
    );

    // Seed the division layer with real provinces from Natural Earth admin-1
    // (generated by tools/06_generate_divisions.py). Player repaints from there.
    let bin_path = std::path::Path::new(&root).join("assets/maps/divisions_cuba.bin");
    let txt_path = std::path::Path::new(&root).join("assets/maps/divisions_cuba.txt");
    match (
        std::fs::read(&bin_path),
        std::fs::read_to_string(&txt_path),
    ) {
        (Ok(raw), Ok(names)) if divisions.list.is_empty() => {
            let n = grid.cols * grid.rows;
            if raw.len() != n * 2 {
                println!(
                    "[URBAN] divisions_cuba.bin: tamaño {} != {} — regenera con tools/06",
                    raw.len(),
                    n * 2
                );
            } else {
                for (i, line) in names.lines().enumerate() {
                    let name = line.split('\t').nth(1).unwrap_or(line).trim().to_string();
                    let color = division_color(i);
                    divisions.list.push(DivisionDef { name, color });
                }
                let max_id = divisions.list.len() as u16;
                for i in 0..n {
                    let id = u16::from_le_bytes([raw[i * 2], raw[i * 2 + 1]]);
                    if id != 0 && id <= max_id && !grid.water[i] {
                        grid.division[i] = id;
                    }
                }
                grid.dirty_div = true;
                println!(
                    "[URBAN] Divisiones base: {} provincias (Natural Earth)",
                    divisions.list.len()
                );
            }
        }
        _ => println!("[URBAN] Sin divisiones base (ejecuta tools/06_generate_divisions.py)"),
    }

    // Debug: dump the land/water mask as a PGM to compare against the tiles.
    if let Ok(path) = std::env::var("PPV_DUMP_MASK") {
        let mut buf = format!("P5\n{} {}\n255\n", grid.cols, grid.rows).into_bytes();
        buf.extend(grid.water.iter().map(|w| if *w { 0u8 } else { 255u8 }));
        let _ = std::fs::write(&path, buf);
        println!("[URBAN] Mask dump -> {}", path);
    }
}

// === INPUT =====================================================================

/// Height of the displaced terrain at a world position (0 outside the region /
/// over open sea — matches the vertex shader, which clamps sea floor to 0).
pub(crate) fn terrain_height_at(grid: &ZoneGrid, x: f32, z: f32) -> f32 {
    match grid.cell_at_world(x, z) {
        Some((c, r)) => grid.terrain_y[r * grid.cols + c],
        None => 0.0,
    }
}

/// Cursor ray intersected with the DISPLACED terrain, not the y=0 plane.
/// With relief exaggeration a flat-plane pick misses by kilometres at tilted
/// camera angles; this marches the ray against the CPU heightfield and
/// bisects the crossing, so you paint the cell you are actually pointing at.
pub(crate) fn cursor_terrain_point(
    grid: &ZoneGrid,
    windows: &Query<&Window, With<PrimaryWindow>>,
    camera: &Camera,
    gtf: &GlobalTransform,
) -> Option<Vec3> {
    let window = windows.iter().next()?;
    let cursor = window.cursor_position()?;
    let ray = camera.viewport_to_world(gtf, cursor).ok()?;
    let origin = ray.origin;
    let dir = *ray.direction;
    if dir.y >= -1e-4 {
        return None;
    }
    // The ground plane (y=0) is the far bound: terrain_y is always >= 0.
    let t_ground = -origin.y / dir.y;
    let steps = 256;
    let mut t_prev = 0.0f32;
    for i in 1..=steps {
        let t = t_ground * (i as f32) / (steps as f32);
        let p = origin + dir * t;
        if p.y <= terrain_height_at(grid, p.x, p.z) {
            let (mut lo, mut hi) = (t_prev, t);
            for _ in 0..12 {
                let m = 0.5 * (lo + hi);
                let pm = origin + dir * m;
                if pm.y <= terrain_height_at(grid, pm.x, pm.z) {
                    hi = m;
                } else {
                    lo = m;
                }
            }
            return Some(origin + dir * (0.5 * (lo + hi)));
        }
        t_prev = t;
    }
    Some(origin + dir * t_ground)
}
