//! PaintMaps: the region-sized zone/division images the shader samples (M15.4).

use super::*;
use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

/// Region-sized paint textures sampled by the terrain shader (see
/// terrain_fragment.wgsl section "painted layer"). Created once the grid is
/// ready; lod.rs binds them into every tile material.
#[derive(Resource)]
pub struct PaintMaps {
    pub zones: Handle<Image>,
    pub divisions: Handle<Image>,
    /// R8 distance field (dist/0.5 km) at 0.125 km/px: roads render as
    /// constant-width vector ink, not cell fills.
    pub roads: Handle<Image>,
}

// Paint lives in two region-sized RGBA textures sampled by the terrain
// fragment shader — ink on the paper, shaded and clipped with it (no more
// floating overlay quads, no paint overflowing the coastline).
pub(crate) fn paint_image(cols: usize, rows: usize) -> Image {
    let mut img = Image::new_fill(
        Extent3d {
            width: cols as u32,
            height: rows as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &[0, 0, 0, 0],
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::default(),
    );
    img.sampler = ImageSampler::nearest();
    img
}

pub(crate) fn update_paint_maps(
    mut grid: ResMut<ZoneGrid>,
    areas: Res<Areas>,
    partitions: Res<Partitions>,
    divisions: Res<Divisions>,
    preview: Res<BoundaryPreview>,
    maps: Option<Res<PaintMaps>>,
    mut images: ResMut<Assets<Image>>,
    region: Option<Res<crate::terrain::region::RegionMaterial>>,
    mut terrain_mats: ResMut<Assets<crate::terrain::TerrainMaterial>>,
    mut last_sel: Local<Option<usize>>,
    mut last_part: Local<Option<usize>>,
    mut last_div: Local<Option<usize>>,
) {
    let Some(maps) = maps else { return };
    // Selection changed -> repaint so the highlighted area updates (the
    // click feedback the map itself gives). M0.5 parity: partitions and
    // divisions get the same lift, so all three trigger their repaint.
    if *last_sel != areas.active {
        *last_sel = areas.active;
        grid.dirty = true;
    }
    if *last_part != partitions.active {
        *last_part = partitions.active;
        grid.dirty = true;
    }
    if *last_div != divisions.active {
        *last_div = divisions.active;
        grid.dirty_div = true;
    }
    if !grid.ready || (!grid.dirty && !grid.dirty_div) {
        return;
    }
    let do_zones = grid.dirty;
    let do_divs = grid.dirty_div;
    grid.dirty = false;
    grid.dirty_div = false;
    // Touch the shared terrain material: rewriting the image data alone does
    // not refresh the material's cached bind group, so paint would only show
    // up after the next zoom change re-prepared materials.
    if let Some(region) = region {
        let _ = terrain_mats.get_mut(&region.0);
    }

    if do_zones && let Some(img) = images.get_mut(&maps.zones) {
        if let Some(data) = img.data.as_mut() {
            data.fill(0);
            // Rendering rules (director/07 look, director/08 model): the
            // division is fully partitioned but the paper stays calm. ALPHA
            // encodes state for the shader:
            //   developed area        -> 225 (full ink)
            //   undeveloped area      ->  70 (ghost wash inside the boundary)
            //   bare PARTITION land   ->  36 (boundary pen only, no fill)
            // Roads render from the stroke DF, not as cells. Feeding gates
            // GROWTH only, until the real flows land.
            let (bc0, br0, bc1, br1) = grid.active.unwrap_or((0, 0, 0, 0));
            for i in (br0..=br1)
                .flat_map(|r| (r * grid.cols + bc0)..=(r * grid.cols + bc1))
            {
                let a = grid.area[i] as usize;
                if a == 0 {
                    // No area: political partition renders as pen + faint
                    // reveal-gated parcel tint (the old reservoir look).
                    let p = grid.partition[i] as usize;
                    if p > 0 {
                        if let Some(def) = partitions.list.get(p - 1) {
                            let mut c = def.color;
                            // Per-id RGB nudge so equal-alpha neighbours still
                            // draw a seam (the id%8 collision fix).
                            let t = id_tint(p);
                            for k in 0..3 {
                                c[k] = (c[k] + t[k]).clamp(0.0, 1.0);
                            }
                            let mut alpha = 36u8 + (p % 8) as u8;
                            // M0.5 highlight parity: the SELECTED partition
                            // lifts like the selected area — brighter parcel
                            // ink + an alpha bump into the low fill band
                            // (still below the 70 ghost band, so state
                            // encoding survives).
                            if partitions.active == Some(p - 1) {
                                for k in 0..3 {
                                    c[k] = (c[k] * 1.30 + 0.06).min(1.0);
                                }
                                alpha += 20;
                            }
                            let px = &mut data[i * 4..i * 4 + 4];
                            px[0] = (c[0] * 255.0) as u8;
                            px[1] = (c[1] * 255.0) as u8;
                            px[2] = (c[2] * 255.0) as u8;
                            px[3] = alpha;
                        }
                    }
                    continue;
                }
                let Some(def) = areas.list.get(a - 1) else {
                    continue;
                };
                let mut c = def.color;
                // Per-id RGB nudge (same fix as partitions): same-kind
                // neighbours share a colour, so give the pen an rgb signal too.
                let t = id_tint(a + 4096);
                for k in 0..3 {
                    c[k] = (c[k] + t[k]).clamp(0.0, 1.0);
                }
                // Alpha = state band + ID JITTER (a % 8): colours are
                // one-per-type, so the boundary pen edge-detects on these
                // sub-band alpha steps OR the rgb nudge above.
                let mut alpha = if grid.developed[i] { 225u8 } else { 70u8 }
                    + (a % 8) as u8;
                // M5: unconnected areas wash toward grey until a road touches
                // them (only meaningful where there is visible fill).
                if !def.connected && alpha > 40 {
                    let grey = 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
                    for k in 0..3 {
                        c[k] = c[k] * 0.4 + grey * 0.6;
                    }
                    alpha = alpha.saturating_sub(45);
                }
                // SELECTED area pops: brighter ink + a visible fill lift even
                // on undeveloped Recursos (click feedback on the map itself).
                if areas.active == Some(a - 1) {
                    for k in 0..3 {
                        c[k] = (c[k] * 1.30 + 0.06).min(1.0);
                    }
                    alpha = alpha.saturating_add(22);
                }
                let px = &mut data[i * 4..i * 4 + 4];
                px[0] = (c[0] * 255.0) as u8;
                px[1] = (c[1] * 255.0) as u8;
                px[2] = (c[2] * 255.0) as u8;
                px[3] = alpha;
            }
            // M0.5 ghost preview OVER the committed paint: the open
            // polygon's actual claim as a lifted ghost in the target
            // colour; would-overwrite cells in a warning red. Transient —
            // any repaint without an open polygon erases it.
            let lift = |v: f32| ((v * 1.30 + 0.06).min(1.0) * 255.0) as u8;
            for &i in &preview.claim {
                let px = &mut data[i * 4..i * 4 + 4];
                px[0] = lift(preview.color[0]);
                px[1] = lift(preview.color[1]);
                px[2] = lift(preview.color[2]);
                px[3] = 92;
            }
            for &i in &preview.overwrite {
                let px = &mut data[i * 4..i * 4 + 4];
                px[0] = 217;
                px[1] = 64;
                px[2] = 46;
                px[3] = 140;
            }
        }
    }
    if do_divs && let Some(img) = images.get_mut(&maps.divisions) {
        if let Some(data) = img.data.as_mut() {
            data.fill(0);
            for i in 0..grid.division.len() {
                let d = grid.division[i] as usize;
                if d > 0 {
                    if let Some(def) = divisions.list.get(d - 1) {
                        let mut c = def.color;
                        // M0.5 highlight parity: the SELECTED division's wash
                        // brightens (the wash strength is fixed in-shader, so
                        // the lift travels in the colour).
                        if divisions.active == Some(d - 1) {
                            for k in 0..3 {
                                c[k] = (c[k] * 1.35 + 0.10).min(1.0);
                            }
                        }
                        let px = &mut data[i * 4..i * 4 + 4];
                        px[0] = (c[0] * 255.0) as u8;
                        px[1] = (c[1] * 255.0) as u8;
                        px[2] = (c[2] * 255.0) as u8;
                        px[3] = 255;
                    }
                }
            }
        }
    }
}

// === WINDOW TITLE: tool + economy feedback =====================================
