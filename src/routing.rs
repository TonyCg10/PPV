//! Phase 2c M1 — terrain-cost routing + corridor preview (SUBSTRATE EXIT
//! GATE: "the foundation is done when the map can answer a terrain-cost
//! query and show it").
//!
//! Cost field per cell from data already loaded: slope (region height
//! raster corners, same derivation as suitability), water crossing (render
//! water SDF — it carves rivers the OSM land mask doesn't know ⇒ bridge
//! premium), biome weights (splat: wetland/forest resist, plains welcome).
//! The strong ROAD DISCOUNT is applied at QUERY time from ZoneGrid (roads
//! change every stroke; the field itself never goes stale).
//!
//! Cheapest path = A* over the 0.25 km grid, never the whole 10M cells:
//! bbox the endpoints with margin; long routes solve on a 4x-coarsened grid
//! first, then refine inside the corridor around the coarse path.
//!
//! UI (the option-b verb): while a road stroke is being dragged, the status
//! line prices the drawn polyline live (terrain-weighted km) and a dashed
//! ghost shows the cheapest corridor between the stroke's endpoints; G
//! adopts the ghost. The pen stays in the player's hand — the game only
//! suggests.
//!
//! Debug: PPV_ROUTE="x0,z0,x1,z1" prints route vs straight-line pricing
//! once the field is ready; PPV_DUMP_COST=path.pgm dumps the field (with
//! the PPV_ROUTE path burned white when both are set).

use bevy::prelude::*;
use std::collections::BinaryHeap;

use crate::camera::StrategyCamera;
use crate::suitability::nearest_biome;
use crate::terrain::region::RegionRasters;
use crate::urbanism::{
    chaikin, image_to_u16, say, terrain_height_at, PaintTool, RoadNetwork, Status, Tool, Zone,
    ZoneGrid, CELL, ELEV_MIN, ELEV_RANGE, X0, Z0,
};

/// Travel multiplier on a road cell (the strong discount: highways make
/// distance cheap). Also the heuristic's per-km floor — keep them equal or
/// A* loses admissibility.
const ROAD_MULT: f32 = 0.3;
/// M14: track flattens terrain even harder — and carries 8x the tonnage
/// (capacity lives in the solver).
const RAIL_MULT: f32 = 0.15;
/// Water crossing = bridge. Expensive, never impossible (roads over water
/// are bridges already in the sim).
const BRIDGE_MULT: f32 = 8.0;
/// Terrain multiplier per biome (suitability BIOME_RGB order): wetlands and
/// mangroves resist hard, forest costs clearing, open ground is free.
const MOVE_W: [f32; 13] = [
    1.6, 1.2, 1.5, 1.4, 1.4, 1.4, 1.0, 1.0, 3.0, 1.2, 1.1, 1.2, 3.5,
];
/// Direct fine A* below this bbox area; above it, coarsen 4x then refine.
const FINE_LIMIT: usize = 160_000;
/// Coarsening factor for long routes.
const COARSE: usize = 4;
/// Corridor half-width around the coarse path, in COARSE cells (3 -> ~3 km
/// each side at 1 km/coarse-cell).
const CORRIDOR_R: i32 = 3;

/// Per-cell terrain cost multiplier, x8 fixed point (1.0 => 8). Water cells
/// hold the bridge premium. Computed once; the road discount stays dynamic.
#[derive(Resource)]
pub struct CostField {
    pub cols: usize,
    pub rows: usize,
    pub mult: Vec<u8>,
}

impl CostField {
    /// Effective travel multiplier: existing roads flatten every terrain
    /// (this is what makes the ghost hug the network).
    #[inline]
    pub fn effective(&self, grid: &ZoneGrid, i: usize) -> f32 {
        // M15: worn infrastructure costs more to run; BROKEN infrastructure
        // is terrain again (the discount is the thing that breaks).
        let wear = grid.wear[i];
        if wear >= crate::urbanism::WEAR_BREAK {
            return self.mult[i] as f32 / 8.0;
        }
        let wf = 1.0 + 1.5 * wear as f32 / crate::urbanism::WEAR_BREAK as f32;
        if grid.rail[i] {
            RAIL_MULT * wf
        } else if grid.zones[i] == Zone::Road {
            ROAD_MULT * wf
        } else {
            self.mult[i] as f32 / 8.0
        }
    }
}

/// A priced cheapest path: world-space points (cell centres), terrain-
/// weighted cost ("km equivalentes") and raw length.
pub struct Route {
    pub pts: Vec<Vec2>,
    pub cost: f32,
    pub km: f32,
}

/// The corridor suggestion shown while a road stroke is being dragged.
#[derive(Resource, Default)]
pub struct RouteGhost {
    pub route: Option<Route>,
    from: Vec2,
    to: Vec2,
    cooldown: f32,
}

pub struct RoutingPlugin;

impl Plugin for RoutingPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(RouteGhost::default()).add_systems(
            Update,
            (
                compute_cost_field,
                update_route_ghost,
                adopt_ghost,
                draw_route_ghost,
            )
                .chain(),
        );
    }
}

// === COST FIELD ================================================================

fn compute_cost_field(
    mut done: Local<bool>,
    grid: Res<ZoneGrid>,
    rasters: Option<Res<RegionRasters>>,
    images: Res<Assets<Image>>,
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
        println!("[ROUTE] ERROR: raster de altura sin datos CPU");
        *done = true;
        return;
    };
    let Some((wd, wstride)) = image_to_u16(wimg) else {
        println!("[ROUTE] ERROR: SDF de agua sin datos CPU");
        *done = true;
        return;
    };
    let hrows = himg.texture_descriptor.size.height as usize;
    let wrows = wimg.texture_descriptor.size.height as usize;
    let Some(sdata) = simg.data.as_ref() else {
        println!("[ROUTE] ERROR: splat sin datos CPU");
        *done = true;
        return;
    };
    let sstride = simg.texture_descriptor.size.width as usize;
    let srows = simg.texture_descriptor.size.height as usize;
    *done = true;
    let t0 = std::time::Instant::now();

    let (cols, rows) = (grid.cols, grid.rows);
    let elev_at = |c: usize, r: usize| -> f32 {
        let v = hd[r.min(hrows - 1) * hstride + c.min(hstride - 1)];
        v as f32 / 65535.0 * ELEV_RANGE + ELEV_MIN
    };
    let mut mult = vec![8u8; cols * rows];
    for r in 0..rows {
        for c in 0..cols {
            let i = r * cols + c;
            // Wet if MOST of the cell reads water in the render SDF (the SDF
            // knows rivers; a bare majority keeps the coastal land strip out
            // of the bridge premium so shore roads stay cheap).
            let wet = (0..4)
                .filter(|k| {
                    let sx = (2 * c + (k & 1)).min(wstride - 1);
                    let sy = (2 * r + (k >> 1)).min(wrows - 1);
                    wd[sy * wstride + sx] < 32768
                })
                .count()
                >= 2;
            let m = if wet {
                BRIDGE_MULT
            } else {
                // Slope from the cell's corner texels (rise/run, world metres).
                let e00 = elev_at(c, r);
                let e10 = elev_at(c + 1, r);
                let e01 = elev_at(c, r + 1);
                let e11 = elev_at(c + 1, r + 1);
                let emax = e00.max(e10).max(e01).max(e11);
                let emin = e00.min(e10).min(e01).min(e11);
                let slope = (emax - emin) / (CELL * 1000.0);
                let slope_pen = (1.0 + 120.0 * slope * slope).min(12.0);
                let si = r.min(srows - 1) * sstride + c.min(sstride - 1);
                let biome = nearest_biome([sdata[si * 4], sdata[si * 4 + 1], sdata[si * 4 + 2]]);
                (slope_pen * MOVE_W[biome]).clamp(1.0, 30.0)
            };
            mult[i] = (m * 8.0).round().min(255.0) as u8;
        }
    }
    let field = CostField { cols, rows, mult };
    println!(
        "[ROUTE] Campo de coste calculado en {:.2}s ({} celdas)",
        t0.elapsed().as_secs_f32(),
        cols * rows
    );
    debug_route(&field, &grid);
    commands.insert_resource(field);
}

/// PPV_ROUTE="x0,z0,x1,z1": answer the terrain-cost query headless and
/// compare against pricing the straight line — the M1 "done when" probe.
fn debug_route(field: &CostField, grid: &ZoneGrid) {
    let Ok(spec) = std::env::var("PPV_ROUTE") else {
        return;
    };
    let v: Vec<f32> = spec.split(',').filter_map(|s| s.trim().parse().ok()).collect();
    if v.len() != 4 {
        println!("[ROUTE] PPV_ROUTE quiere x0,z0,x1,z1 — leido: {:?}", spec);
        return;
    }
    let (a, b) = (Vec2::new(v[0], v[1]), Vec2::new(v[2], v[3]));
    let t0 = std::time::Instant::now();
    let rt = route(field, grid, a, b);
    let dt = t0.elapsed().as_secs_f32();
    let (skm, scost) = price_polyline(field, grid, &[a, b]);
    match &rt {
        Some(rt) => println!(
            "[ROUTE] ({:.0},{:.0}) -> ({:.0},{:.0}) en {:.2}s: ruta {:.1} km coste {:.1} (x{:.2}) | recta {:.1} km coste {:.1} (x{:.2})",
            a.x, a.y, b.x, b.y, dt, rt.km, rt.cost, rt.cost / rt.km.max(0.01),
            skm, scost, scost / skm.max(0.01)
        ),
        None => println!("[ROUTE] ({:.0},{:.0}) -> ({:.0},{:.0}): SIN RUTA", a.x, a.y, b.x, b.y),
    }
    if let Ok(path) = std::env::var("PPV_DUMP_COST") {
        let mut buf = format!("P5\n{} {}\n255\n", field.cols, field.rows).into_bytes();
        let base = buf.len();
        buf.extend(field.mult.iter().map(|m| (*m).saturating_mul(2).min(250)));
        if let Some(rt) = &rt {
            for p in &rt.pts {
                if let Some((c, r)) = grid.cell_at_world(p.x, p.y) {
                    buf[base + r * field.cols + c] = 255;
                }
            }
        }
        let _ = std::fs::write(&path, buf);
        println!("[ROUTE] Cost dump -> {}", path);
    }
}

// === CHEAPEST PATH =============================================================

/// Price a world polyline against the field (terrain-weighted km). Returns
/// (length km, cost).
pub fn price_polyline(field: &CostField, grid: &ZoneGrid, pts: &[Vec2]) -> (f32, f32) {
    let (mut km, mut cost) = (0.0f32, 0.0f32);
    for w in pts.windows(2) {
        let seg = w[1] - w[0];
        let len = seg.length();
        if len <= 1e-6 {
            continue;
        }
        let steps = (len / 0.2).ceil().max(1.0) as usize;
        let d = len / steps as f32;
        for k in 0..steps {
            let p = w[0] + seg * ((k as f32 + 0.5) / steps as f32);
            let m = grid
                .cell_at_world(p.x, p.y)
                .map(|(c, r)| field.effective(grid, r * grid.cols + c))
                .unwrap_or(1.0);
            km += d;
            cost += d * m;
        }
    }
    (km, cost)
}

/// Cheapest path between two world points. Direct fine A* when the endpoint
/// bbox is regional; coarse-grid A* + corridor refine for long routes.
pub fn route(field: &CostField, grid: &ZoneGrid, a: Vec2, b: Vec2) -> Option<Route> {
    let (ca, ra) = grid.cell_at_world(a.x, a.y)?;
    let (cb, rb) = grid.cell_at_world(b.x, b.y)?;
    // Bbox with margin: 35% of the crow-flies distance, at least 10 km — a
    // cheap detour can swing wide of the straight line, but never search the
    // whole island for a local road.
    let dist = ((ca as f32 - cb as f32).powi(2) + (ra as f32 - rb as f32).powi(2)).sqrt();
    let margin = (dist * 0.35).max(40.0) as usize;
    let c0 = ca.min(cb).saturating_sub(margin);
    let r0 = ra.min(rb).saturating_sub(margin);
    let c1 = (ca.max(cb) + margin).min(field.cols - 1);
    let r1 = (ra.max(rb) + margin).min(field.rows - 1);
    let (bw, bh) = (c1 - c0 + 1, r1 - r0 + 1);
    let start = (ca - c0, ra - r0);
    let goal = (cb - c0, rb - r0);
    let eff = |c: usize, r: usize| field.effective(grid, (r0 + r) * field.cols + (c0 + c));

    let cells = if bw * bh <= FINE_LIMIT {
        astar(bw, bh, start, goal, CELL, &|c, r| Some(eff(c, r)))?
    } else {
        // Coarse pass: block cost = mean effective of its fine cells, so a
        // road through a block visibly cheapens it and mountains stay dear.
        let (cw, ch) = (bw.div_ceil(COARSE), bh.div_ceil(COARSE));
        let mut sum = vec![0.0f32; cw * ch];
        let mut cnt = vec![0u16; cw * ch];
        for r in 0..bh {
            for c in 0..bw {
                let j = (r / COARSE) * cw + c / COARSE;
                sum[j] += eff(c, r);
                cnt[j] += 1;
            }
        }
        let ccost: Vec<f32> = sum
            .iter()
            .zip(&cnt)
            .map(|(s, n)| s / (*n).max(1) as f32)
            .collect();
        let cpath = astar(
            cw,
            ch,
            (start.0 / COARSE, start.1 / COARSE),
            (goal.0 / COARSE, goal.1 / COARSE),
            CELL * COARSE as f32,
            &|c, r| Some(ccost[r * cw + c]),
        )?;
        // Corridor mask: coarse path dilated by CORRIDOR_R.
        let mut corridor = vec![false; cw * ch];
        for (pc, pr) in &cpath {
            for dr in -CORRIDOR_R..=CORRIDOR_R {
                for dc in -CORRIDOR_R..=CORRIDOR_R {
                    let (nc, nr) = (*pc as i32 + dc, *pr as i32 + dr);
                    if nc >= 0 && nr >= 0 && (nc as usize) < cw && (nr as usize) < ch {
                        corridor[nr as usize * cw + nc as usize] = true;
                    }
                }
            }
        }
        astar(bw, bh, start, goal, CELL, &|c, r| {
            corridor[(r / COARSE) * cw + c / COARSE].then(|| eff(c, r))
        })?
    };

    let pts: Vec<Vec2> = cells
        .iter()
        .map(|(c, r)| {
            Vec2::new(
                X0 + ((c0 + c) as f32 + 0.5) * CELL,
                Z0 + ((r0 + r) as f32 + 0.5) * CELL,
            )
        })
        .collect();
    let (km, cost) = {
        let mut km = 0.0;
        for w in pts.windows(2) {
            km += w[0].distance(w[1]);
        }
        let mut cost = 0.0;
        for w in cells.windows(2) {
            let d = CELL
                * if w[0].0 != w[1].0 && w[0].1 != w[1].1 {
                    std::f32::consts::SQRT_2
                } else {
                    1.0
                };
            cost += d * 0.5 * (eff(w[0].0, w[0].1) + eff(w[1].0, w[1].1));
        }
        (km, cost)
    };
    Some(Route { pts, cost, km })
}

/// Min-heap entry ordered by f (reversed for BinaryHeap).
struct Open {
    f: f32,
    i: u32,
}
impl PartialEq for Open {
    fn eq(&self, o: &Self) -> bool {
        self.f == o.f
    }
}
impl Eq for Open {}
impl PartialOrd for Open {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Open {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        o.f.total_cmp(&self.f)
    }
}

/// 8-connected A* over a bbox window. `cost_at` returns the cell's travel
/// multiplier or None for blocked (corridor restriction). Heuristic = octile
/// distance x ROAD_MULT (the cheapest any km can ever be) — admissible, so
/// the ghost is the real cheapest corridor, not a greedy guess.
fn astar(
    w: usize,
    h: usize,
    start: (usize, usize),
    goal: (usize, usize),
    cell_km: f32,
    cost_at: &dyn Fn(usize, usize) -> Option<f32>,
) -> Option<Vec<(usize, usize)>> {
    cost_at(start.0, start.1)?;
    cost_at(goal.0, goal.1)?;
    let n = w * h;
    let idx = |c: usize, r: usize| r * w + c;
    let heur = |c: usize, r: usize| -> f32 {
        let dx = (c as f32 - goal.0 as f32).abs();
        let dy = (r as f32 - goal.1 as f32).abs();
        let (lo, hi) = if dx < dy { (dx, dy) } else { (dy, dx) };
        (hi + (std::f32::consts::SQRT_2 - 1.0) * lo) * cell_km * ROAD_MULT
    };
    let mut g = vec![f32::INFINITY; n];
    let mut came = vec![u32::MAX; n];
    let mut closed = vec![false; n];
    let mut heap = BinaryHeap::new();
    g[idx(start.0, start.1)] = 0.0;
    heap.push(Open {
        f: heur(start.0, start.1),
        i: idx(start.0, start.1) as u32,
    });
    const DIRS: [(i32, i32); 8] = [
        (1, 0),
        (-1, 0),
        (0, 1),
        (0, -1),
        (1, 1),
        (1, -1),
        (-1, 1),
        (-1, -1),
    ];
    while let Some(Open { i, .. }) = heap.pop() {
        let i = i as usize;
        if closed[i] {
            continue;
        }
        closed[i] = true;
        let (c, r) = (i % w, i / w);
        if (c, r) == goal {
            let mut path = vec![(c, r)];
            let mut j = i;
            while came[j] != u32::MAX {
                j = came[j] as usize;
                path.push((j % w, j / w));
            }
            path.reverse();
            return Some(path);
        }
        let mc = cost_at(c, r).unwrap_or(f32::INFINITY);
        for (dc, dr) in DIRS {
            let (nc, nr) = (c as i32 + dc, r as i32 + dr);
            if nc < 0 || nr < 0 || nc >= w as i32 || nr >= h as i32 {
                continue;
            }
            let (nc, nr) = (nc as usize, nr as usize);
            let j = idx(nc, nr);
            if closed[j] {
                continue;
            }
            let Some(mn) = cost_at(nc, nr) else { continue };
            let d = cell_km
                * if dc != 0 && dr != 0 {
                    std::f32::consts::SQRT_2
                } else {
                    1.0
                };
            let ng = g[i] + d * 0.5 * (mc + mn);
            if ng < g[j] {
                g[j] = ng;
                came[j] = i as u32;
                heap.push(Open {
                    f: ng + heur(nc, nr),
                    i: j as u32,
                });
            }
        }
    }
    None
}

// === THE OPTION-B VERB: live pricing + corridor ghost while drawing ============

#[allow(clippy::too_many_arguments)]
fn update_route_ghost(
    time: Res<Time>,
    tool: Res<PaintTool>,
    net: Res<RoadNetwork>,
    grid: Res<ZoneGrid>,
    field: Option<Res<CostField>>,
    mut ghost: ResMut<RouteGhost>,
    mut status: ResMut<Status>,
) {
    let Some(field) = field else { return };
    ghost.cooldown = (ghost.cooldown - time.delta_secs()).max(0.0);
    if tool.0 != Tool::Road || net.stroke.len() < 2 || !grid.ready {
        if ghost.route.is_some() {
            ghost.route = None;
        }
        return;
    }
    let from = net.stroke[0];
    let to = *net.stroke.last().unwrap();
    let stale =
        ghost.route.is_none() || ghost.from.distance(from) > 0.3 || ghost.to.distance(to) > 0.3;
    if stale && ghost.cooldown <= 0.0 {
        ghost.route = route(&field, &grid, from, to);
        ghost.from = from;
        ghost.to = to;
        ghost.cooldown = 0.2;
    }
    // Live pricing of what finalize would actually build (the smoothed
    // stroke). Written straight to the status line — say() would spam the
    // terminal at frame rate.
    let (km, cost) = price_polyline(&field, &grid, &chaikin(&net.stroke, 2));
    let mut msg = format!(
        "Trazo: {:.1} km, coste {:.0} (x{:.1} terreno)",
        km,
        cost,
        cost / km.max(0.01)
    );
    match &ghost.route {
        Some(rt) => msg.push_str(&format!(
            " | Ruta barata: {:.1} km, coste {:.0} - G la adopta",
            rt.km, rt.cost
        )),
        None => msg.push_str(" | sin ruta sugerida"),
    }
    status.0 = msg;
}

/// G mid-drag replaces the stroke with the suggested corridor (the assist
/// suggests; adopting it is one deliberate key, never automatic).
fn adopt_ghost(
    keys: Res<ButtonInput<KeyCode>>,
    tool: Res<PaintTool>,
    ghost: Res<RouteGhost>,
    mut net: ResMut<RoadNetwork>,
    mut status: ResMut<Status>,
) {
    if !keys.just_pressed(KeyCode::KeyG) || tool.0 != Tool::Road || net.stroke.len() < 2 {
        return;
    }
    let Some(rt) = &ghost.route else {
        say(&mut status, "No hay ruta sugerida que adoptar");
        return;
    };
    net.stroke = rt.pts.clone();
    say(
        &mut status,
        format!(
            "Trazo ajustado a la ruta barata ({:.1} km, coste {:.0}) - suelta para construir",
            rt.km, rt.cost
        ),
    );
}

/// Dashed ink ghost of the cheapest corridor, lifted onto the terrain.
fn draw_route_ghost(
    ghost: Res<RouteGhost>,
    tool: Res<PaintTool>,
    grid: Res<ZoneGrid>,
    cam_q: Query<&Transform, With<StrategyCamera>>,
    mut gizmos: Gizmos,
) {
    if tool.0 != Tool::Road || !grid.ready {
        return;
    }
    let Some(rt) = &ghost.route else { return };
    if rt.pts.len() < 2 {
        return;
    }
    // Decimate long routes so the gizmo pass stays bounded, then smooth the
    // cell staircase into pen curves.
    let stride = (rt.pts.len() / 900).max(1);
    let mut pts: Vec<Vec2> = rt.pts.iter().copied().step_by(stride).collect();
    if *pts.last().unwrap() != *rt.pts.last().unwrap() {
        pts.push(*rt.pts.last().unwrap());
    }
    let sm = chaikin(&pts, 2);
    // Dash length scales with altitude so the pattern reads at any zoom.
    let alt = cam_q.single().map(|t| t.translation.y).unwrap_or(50.0);
    let dash = (alt * 0.012).clamp(0.3, 6.0);
    let ink = Color::srgb(0.15, 0.62, 0.52);
    let lift = |p: Vec2| Vec3::new(p.x, terrain_height_at(&grid, p.x, p.y) + 0.15, p.y);
    let mut s = 0.0f32;
    for w in sm.windows(2) {
        if (s % (dash * 1.6)) < dash {
            gizmos.line(lift(w[0]), lift(w[1]), ink);
        }
        s += w[0].distance(w[1]);
    }
}
