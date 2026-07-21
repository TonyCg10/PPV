//! Road/rail strokes: SDF stamping, clipping, snapping, sync (M15.4).

use super::*;
use crate::camera::StrategyCamera;

/// Road strokes (world-space polylines): player-drawn + start-state OSM.
/// Cells underneath are marked Zone::Road for the SIM only; the VISUAL is
/// the stroke distance field.
#[derive(Resource, Default)]
pub struct RoadNetwork {
    pub paths: Vec<Vec<Vec2>>,
    /// Class per path: 0 motorway, 1 trunk, 2 primary (player default),
    /// 3 secondary, 4 rail. One entry per path.
    pub classes: Vec<u8>,
    pub stroke: Vec<Vec2>,
    pub dirty: bool,
    /// How many paths are already stamped into the distance field. Adding
    /// strokes stamps only the new ones (restamping all 3400 start-state
    /// polylines per player stroke was a guaranteed hitch)...
    pub stamped: usize,
    /// ...but REMOVING a path still needs the full rebuild.
    pub rebuild: bool,
}

const ROAD_SDF_KM_PER_PX: f32 = 0.125;
const ROAD_SDF_RANGE_KM: f32 = 0.5;

pub(crate) fn road_sdf_dims() -> (usize, usize) {
    (
        (COLS as f32 * CELL / ROAD_SDF_KM_PER_PX) as usize + 1,
        (ROWS as f32 * CELL / ROAD_SDF_KM_PER_PX) as usize + 1,
    )
}

/// Corner-cutting smoothing: turns a jittery hand stroke into a clean curve.
pub(crate) fn chaikin(pts: &[Vec2], iters: usize) -> Vec<Vec2> {
    let mut p = pts.to_vec();
    for _ in 0..iters {
        if p.len() < 3 {
            break;
        }
        let mut out = Vec::with_capacity(p.len() * 2);
        out.push(p[0]);
        for w in p.windows(2) {
            out.push(w[0] * 0.75 + w[1] * 0.25);
            out.push(w[0] * 0.25 + w[1] * 0.75);
        }
        out.push(*p.last().unwrap());
        p = out;
    }
    p
}

/// Roads PLUG INTO Urbana/Puerto areas, they never overlap them (Toni,
/// 2026-07-16): a stroke crossing their fill is clipped into segments that
/// stop at the boundary (the plug). Económica stays crossable — roads
/// thread through cane fields — and partitions are pure politics, always
/// crossable. When real building objects exist, plugs become gates.
fn road_blocked_at(grid: &ZoneGrid, areas: &Areas, p: Vec2) -> bool {
    let Some((c, r)) = grid.cell_at_world(p.x, p.y) else {
        return false;
    };
    match grid.area[r * grid.cols + c] {
        0 => false,
        id => areas
            .list
            .get(id as usize - 1)
            .map(|a| matches!(a.kind, AreaKind::Urbana | AreaKind::Puerto))
            .unwrap_or(false),
    }
}

/// Split a polyline into the sub-polylines that lie OUTSIDE plug-in areas,
/// keeping one boundary-contact point at each transition (the plug).
pub(crate) fn clip_road_to_areas(
    pts: &[Vec2],
    grid: &ZoneGrid,
    areas: &Areas,
) -> Vec<Vec<Vec2>> {
    const STEP: f32 = 0.2;
    let mut out: Vec<Vec<Vec2>> = Vec::new();
    let mut cur: Vec<Vec2> = Vec::new();
    let mut inside = pts
        .first()
        .map(|p| road_blocked_at(grid, areas, *p))
        .unwrap_or(false);
    if let Some(p) = pts.first() {
        if !inside {
            cur.push(*p);
        }
    }
    let mut prev = pts[0];
    for w in pts.windows(2) {
        let seg = w[1] - w[0];
        let steps = (seg.length() / STEP).ceil().max(1.0) as usize;
        for k in 1..=steps {
            let q = w[0] + seg * (k as f32 / steps as f32);
            let blocked = road_blocked_at(grid, areas, q);
            match (inside, blocked) {
                (false, false) => {
                    if k == steps {
                        cur.push(q); // keep original vertices
                    }
                }
                (false, true) => {
                    // Plug at the midpoint of the crossing step — pushing the
                    // first blocked sample overshot ~a cell INTO the area.
                    cur.push((prev + q) * 0.5);
                    if cur.len() >= 2 {
                        out.push(std::mem::take(&mut cur));
                    } else {
                        cur.clear();
                    }
                    inside = true;
                }
                (true, false) => {
                    cur.push((prev + q) * 0.5); // re-emerge at the edge
                    inside = false;
                }
                (true, true) => {}
            }
            prev = q;
        }
    }
    if cur.len() >= 2 {
        out.push(cur);
    }
    out
}

/// M5: magnet-snap a stroke endpoint to the road network or an area edge
/// within `SNAP_KM` — connections should click into place, not near-miss.
const SNAP_KM: f32 = 0.5;

fn snap_endpoint(p: Vec2, net: &RoadNetwork, grid: &ZoneGrid) -> Vec2 {
    let snapped = snap_endpoint_inner(p, net, grid);
    if snapped.distance(p) > 0.05 {
        println!(
            "[URBAN] Snap: ({:.2},{:.2}) -> ({:.2},{:.2})",
            p.x, p.y, snapped.x, snapped.y
        );
    }
    snapped
}

fn snap_endpoint_inner(p: Vec2, net: &RoadNetwork, grid: &ZoneGrid) -> Vec2 {
    // Prefer an existing road vertex (network continuity)...
    let mut best: Option<(f32, Vec2)> = None;
    for path in &net.paths {
        for v in path {
            let d = v.distance(p);
            if d < SNAP_KM && best.map_or(true, |(bd, _)| d < bd) {
                best = Some((d, *v));
            }
        }
    }
    if let Some((_, v)) = best {
        return v;
    }
    // ...then the centre of a nearby area cell (endpoint kisses the area).
    let rad = (SNAP_KM / CELL).ceil() as i32;
    if let Some((c, r)) = grid.cell_at_world(p.x, p.y) {
        let mut best: Option<(f32, Vec2)> = None;
        for dr in -rad..=rad {
            for dc in -rad..=rad {
                let (nc, nr) = (c as i32 + dc, r as i32 + dr);
                if nc < 0 || nr < 0 || nc >= grid.cols as i32 || nr >= grid.rows as i32 {
                    continue;
                }
                if grid.area[nr as usize * grid.cols + nc as usize] == 0 {
                    continue;
                }
                let centre = Vec2::new(
                    X0 + (nc as f32 + 0.5) * CELL,
                    Z0 + (nr as f32 + 0.5) * CELL,
                );
                let d = centre.distance(p);
                if d < SNAP_KM && best.map_or(true, |(bd, _)| d < bd) {
                    best = Some((d, centre));
                }
            }
        }
        if let Some((_, v)) = best {
            return v;
        }
    }
    p
}

/// Finish a stroke: snap its endpoints, smooth it, CLIP it against
/// city-kind areas (roads plug in, never overlap), mark sim cells under the
/// surviving segments, store them. Returns how many paths were added.
/// Stamp one road polyline into the sim grid, 4-CONNECTED: when two
/// consecutive samples land in DIAGONAL cells an orthogonal bridge cell is
/// marked too, so the flow lattice (4-adjacency) never breaks where the
/// road ink looks continuous — an unbridged diagonal renders as one road
/// but red-gaps every route across it ("roads not well consolidated",
/// play session 2026-07-18). Shared by player strokes AND the start-state
/// loader.
pub(crate) fn stamp_road_cells(grid: &mut ZoneGrid, path: &[Vec2], rail: bool) {
    let mut prev_cell: Option<(usize, usize)> = None;
    for w in path.windows(2) {
        let seg = w[1] - w[0];
        let steps = (seg.length() / 0.1).ceil().max(1.0) as usize;
        for i in 0..=steps {
            let p = w[0] + seg * (i as f32 / steps as f32);
            if let Some((c, r)) = grid.cell_at_world(p.x, p.y) {
                if let Some((pc, pr)) = prev_cell {
                    if pc != c && pr != r {
                        grid.mark_way(pc, r, rail);
                    }
                }
                grid.mark_way(c, r, rail);
                prev_cell = Some((c, r));
            }
        }
    }
}

/// Visit every cell a road polyline covers (0.1 km steps + the orthogonal
/// bridge on diagonal steps — the same walk as stamp_road_cells), collecting
/// their grid indices. Used to enrol a freshly committed PLAYER stroke as
/// obras (loader/demo roads call finalize_road directly and stay instant).
pub(crate) fn road_cells(grid: &ZoneGrid, path: &[Vec2], out: &mut Vec<usize>) {
    let mut prev_cell: Option<(usize, usize)> = None;
    for w in path.windows(2) {
        let seg = w[1] - w[0];
        let steps = (seg.length() / 0.1).ceil().max(1.0) as usize;
        for i in 0..=steps {
            let p = w[0] + seg * (i as f32 / steps as f32);
            if let Some((c, r)) = grid.cell_at_world(p.x, p.y) {
                if let Some((pc, pr)) = prev_cell {
                    if pc != c && pr != r {
                        out.push(grid.idx(pc, r));
                    }
                }
                out.push(grid.idx(c, r));
                prev_cell = Some((c, r));
            }
        }
    }
}

pub(crate) fn finalize_road(
    points: &[Vec2],
    net: &mut RoadNetwork,
    grid: &mut ZoneGrid,
    areas: &Areas,
    rail: bool,
) -> usize {
    if points.len() < 2 {
        return 0;
    }
    let mut points = points.to_vec();
    let last = points.len() - 1;
    points[0] = snap_endpoint(points[0], net, grid);
    points[last] = snap_endpoint(points[last], net, grid);
    let path = chaikin(&points, 2);
    let segments = clip_road_to_areas(&path, grid, areas);
    let added = segments.len();
    for path in segments {
        stamp_road_cells(grid, &path, rail);
        net.paths.push(path);
        // Player roads are "primary"; rail is class 4 like the OSM lines.
        net.classes.push(if rail { 4 } else { 2 });
    }
    if added > 0 {
        net.dirty = true;
        grid.dirty = true;
    }
    added
}

/// Stamp strokes into the road distance field. Incremental: only paths
/// added since the last stamp; removals force a full rebuild.
pub(crate) fn sync_roads(
    mut net: ResMut<RoadNetwork>,
    maps: Option<Res<PaintMaps>>,
    mut images: ResMut<Assets<Image>>,
    region: Option<Res<crate::terrain::region::RegionMaterial>>,
    mut terrain_mats: ResMut<Assets<crate::terrain::TerrainMaterial>>,
) {
    let Some(maps) = maps else { return };
    if !net.dirty {
        return;
    }
    net.dirty = false;
    let (w, h) = road_sdf_dims();
    let Some(img) = images.get_mut(&maps.roads) else { return };
    let Some(data) = img.data.as_mut() else { return };
    let from = if net.rebuild {
        data.fill(255);
        0
    } else {
        net.stamped
    };
    net.rebuild = false;
    for path in &net.paths[from..] {
        for seg in path.windows(2) {
            let (a, b) = (seg[0], seg[1]);
            let pad = ROAD_SDF_RANGE_KM;
            let min = a.min(b) - Vec2::splat(pad);
            let max = a.max(b) + Vec2::splat(pad);
            let px0 = (((min.x - X0) / ROAD_SDF_KM_PER_PX).floor().max(0.0)) as usize;
            let py0 = (((min.y - Z0) / ROAD_SDF_KM_PER_PX).floor().max(0.0)) as usize;
            let px1 = (((max.x - X0) / ROAD_SDF_KM_PER_PX).ceil() as usize).min(w - 1);
            let py1 = (((max.y - Z0) / ROAD_SDF_KM_PER_PX).ceil() as usize).min(h - 1);
            let ab = b - a;
            let len2 = ab.length_squared().max(1e-6);
            for py in py0..=py1 {
                for px in px0..=px1 {
                    let p = Vec2::new(
                        X0 + px as f32 * ROAD_SDF_KM_PER_PX,
                        Z0 + py as f32 * ROAD_SDF_KM_PER_PX,
                    );
                    let t = ((p - a).dot(ab) / len2).clamp(0.0, 1.0);
                    let d = (p - (a + ab * t)).length();
                    let enc = ((d / ROAD_SDF_RANGE_KM) * 255.0).min(255.0) as u8;
                    let i = py * w + px;
                    if enc < data[i] {
                        data[i] = enc;
                    }
                }
            }
        }
    }
    net.stamped = net.paths.len();
    if let Some(region) = region {
        let _ = terrain_mats.get_mut(&region.0);
    }
}

/// A finished drag becomes a road stroke (runs even if the cursor ended off
/// the map or over UI). M2: the stroke is PRICED by the M1 query (terrain
/// in the wallet) — without funds it refuses; building deducts; undo
/// refunds. Loader/demo roads go through finalize_road directly and stay
/// free (state setup, not spending).
#[allow(clippy::too_many_arguments)]
pub(crate) fn finish_road_stroke(
    buttons: Res<ButtonInput<MouseButton>>,
    tool: Res<PaintTool>,
    mut net: ResMut<RoadNetwork>,
    mut grid: ResMut<ZoneGrid>,
    areas: Res<Areas>,
    mut undo_stack: ResMut<UndoStack>,
    field: Option<Res<crate::routing::CostField>>,
    mut treasury: ResMut<crate::economy::Treasury>,
    mut obras: ResMut<crate::economy::Obras>,
    mut status: ResMut<Status>,
) {
    if buttons.just_released(MouseButton::Left) {
        let had = !net.stroke.is_empty();
        let pts = std::mem::take(&mut net.stroke);
        if pts.len() < 2 {
            return;
        }
        // M14: the same verb builds either mode; rail pays 5x per weighted
        // km — high capacity is expensive, that IS the choice.
        let rail = tool.0 == Tool::Rail;
        let per_km = if rail {
            crate::economy::RAIL_COST_PER_KM
        } else {
            crate::economy::ROAD_COST_PER_KM
        };
        let mode = if rail { "ferrocarril" } else { "carretera" };
        // Price what will be built (the smoothed stroke) BEFORE building it.
        let cost = field
            .as_deref()
            .map(|f| {
                let (_, wkm) = crate::routing::price_polyline(f, &grid, &chaikin(&pts, 2));
                wkm as f64 * per_km
            })
            .unwrap_or(0.0);
        if cost > treasury.0 {
            say(
                &mut status,
                format!(
                    "Sin fondos: ese {} cuesta {} y la caja tiene {}",
                    mode,
                    crate::economy::fmt_money(cost),
                    crate::economy::fmt_money(treasury.0)
                ),
            );
            return;
        }
        let added = finalize_road(&pts, &mut net, &mut grid, &areas, rail);
        if added > 0 {
            treasury.0 -= cost;
            // M15.5: the committed way enters en-obra — a dirt track that
            // routes but pays terrain cost + base capacity until materials
            // (aridos, +tablones for rail) pave it. Instant mode no-ops.
            let start = net.paths.len() - added;
            let mut cells = Vec::new();
            for k in start..net.paths.len() {
                road_cells(&grid, &net.paths[k], &mut cells);
            }
            let obra_cells = cells.len();
            for i in cells {
                obras.queue_way(i, rail);
            }
            undo_stack.0.push(UndoAction::Roads { count: added, cost });
            if !obras.instant && obra_cells > 0 {
                say(
                    &mut status,
                    format!(
                        "{} en obra: {} tramo(s), {} celda(s) piden aridos{} (coste {}) — conecta una Cantera{}",
                        if rail { "Ferrocarril" } else { "Carretera" },
                        added,
                        obra_cells,
                        if rail { "/tablones" } else { "" },
                        crate::economy::fmt_money(cost),
                        if rail { " y un Aserradero" } else { "" }
                    ),
                );
            } else {
                say(
                    &mut status,
                    format!(
                        "{} trazado: {} tramo(s), coste {}{}",
                        if rail { "Ferrocarril" } else { "Carretera" },
                        added,
                        crate::economy::fmt_money(cost),
                        if added > 1 { " (recortado al entrar en areas)" } else { "" }
                    ),
                );
            }
        } else if had {
            say(&mut status, "El trazo quedo entero dentro de un area: nada que construir");
        }
    }
}

/// M14: rail renders as dark track lines over the road ink (the road DF
/// has no mode channel; real track art belongs to M16 presentation).
/// Altitude-gated so the gizmo bill only exists near the ground.
pub(crate) fn draw_rail(
    net: Res<RoadNetwork>,
    grid: Res<ZoneGrid>,
    cam_q: Query<&GlobalTransform, With<StrategyCamera>>,
    mut gizmos: Gizmos,
) {
    if !grid.ready {
        return;
    }
    let Ok(tf) = cam_q.single() else { return };
    if tf.translation().y > 700.0 {
        return;
    }
    let dark = Color::srgb(0.24, 0.21, 0.18);
    for (path, cls) in net.paths.iter().zip(&net.classes) {
        if *cls != 4 {
            continue;
        }
        for w in path.windows(2) {
            let a = Vec3::new(w[0].x, terrain_height_at(&grid, w[0].x, w[0].y) + 0.06, w[0].y);
            let b = Vec3::new(w[1].x, terrain_height_at(&grid, w[1].x, w[1].y) + 0.06, w[1].y);
            gizmos.line(a, b, dark);
        }
    }
}
