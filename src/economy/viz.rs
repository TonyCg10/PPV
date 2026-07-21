//! Map drawing: trucks, overlays, export/worker paths (M15.4).

use super::*;
use bevy::prelude::*;

use crate::routing::CostField;
use crate::urbanism::{
    terrain_height_at, AreaKind, Areas, PaintTool, SimSpeed, Tool, Zone, ZoneGrid, CELL, X0, Z0,
};

// === TUNING (all M2-M5 balance lives here) =====================================

// === TRUCKS: sampled animation of the flows ====================================

/// Truck spacing: one truck mark per this many capacity-tons on a route.
const TONS_PER_TRUCK: f32 = 8.0;
/// Visual speed in km per wall second at 1x (scaled by SimSpeed and the
/// fuel factor — trucks are animation, not simulation; a starving network
/// VISIBLY crawls).
const TRUCK_KM_S: f32 = 2.5;

pub(crate) fn draw_trucks(
    time: Res<Time>,
    clock: Res<GameClock>,
    speed: Res<SimSpeed>,
    fuel: Res<FuelReserve>,
    flow: Res<FlowState>,
    grid: Res<ZoneGrid>,
    mut anim: Local<f32>,
    mut gizmos: Gizmos,
) {
    if !grid.ready || flow.routes.is_empty() {
        return;
    }
    if !clock.paused {
        *anim += time.delta_secs() * TRUCK_KM_S * (speed.0 as f32).sqrt() * fuel.factor;
    }
    for route in &flow.routes {
        let len = *route.cum.last().unwrap_or(&0.0);
        if len < 0.5 {
            continue;
        }
        // Cargo-tinted marks (caña golden, madera green, worker buses
        // chalk-blue): ink lightened toward chart-white so it reads as a
        // vehicle, not paint.
        let body = match route.cargo {
            Cargo::Goods(e) => {
                let [er, eg, eb] = e.color();
                Color::srgb(er * 0.35 + 0.62, eg * 0.35 + 0.62, eb * 0.35 + 0.62)
            }
            Cargo::Workers => Color::srgb(0.72, 0.82, 0.95),
            // M15.5: construction hauls read ochre — a different traffic.
            Cargo::Materials(_) => Color::srgb(0.92, 0.68, 0.36),
        };
        let n = ((route.tons / TONS_PER_TRUCK).ceil() as usize).clamp(1, 24);
        for k in 0..n {
            let s = (*anim + len * k as f32 / n as f32) % len;
            // Segment via binary search on the cumulative lengths.
            let j = route.cum.partition_point(|&c| c <= s).min(route.pts.len() - 1);
            let (a, b) = (route.pts[j - 1], route.pts[j]);
            let seg = (route.cum[j] - route.cum[j - 1]).max(1e-5);
            let t = (s - route.cum[j - 1]) / seg;
            let p = a.lerp(b, t);
            let dir = (b - a).normalize_or_zero();
            let h = terrain_height_at(&grid, p.x, p.y) + 0.10;
            // A short bright mark with a heading nose: reads as a vehicle at
            // map scale without being an entity.
            let w = Vec3::new(p.x, h, p.y);
            gizmos.line(
                w - Vec3::new(dir.x, 0.0, dir.y) * 0.10,
                w + Vec3::new(dir.x, 0.0, dir.y) * 0.10,
                body,
            );
            gizmos.line(w, w + Vec3::Y * 0.06, body);
        }
    }
}

/// M8: map overlays as first-class UI — one resource, one button each in
/// the Guia panel (independent of GuideMode: they stack with any glow).
/// Congestion defaults ON (feedback first); flows/load are inspection
/// views the player summons.
#[derive(Resource)]
pub struct Overlays {
    pub congestion: bool,
    /// ALL solved routes, cargo-tinted — the whole circulatory system.
    pub flows: bool,
    /// Road-load ("Carga"): utilization ticks green→red on loaded cells.
    pub load: bool,
    /// M15 "Estado": wear ticks yellow→red, broken cells dark X.
    pub estado: bool,
    /// M15.5 "Obras": construction-site hatch, dim→warm with progress.
    /// Default ON — building is the new core loop, show it unprompted.
    pub obras: bool,
}

impl Default for Overlays {
    fn default() -> Self {
        Self {
            congestion: true,
            flows: false,
            load: false,
            estado: false,
            obras: true,
        }
    }
}

/// The chip's CONGESTION word, pointed at the map: every saturated cell
/// of the last solve gets a pulsing warning-red X slightly above the
/// terrain — "THESE road stretches are full; build a parallel one".
pub(crate) fn draw_congestion(
    time: Res<Time>,
    show: Res<Overlays>,
    flow: Res<FlowState>,
    grid: Res<ZoneGrid>,
    mut gizmos: Gizmos,
) {
    if !show.congestion || !grid.ready || flow.congested_cells.is_empty() {
        return;
    }
    let pulse = 0.16 + 0.07 * (time.elapsed_secs() * 4.0).sin().abs();
    let red = Color::srgb(0.95, 0.25, 0.18);
    for p in &flow.congested_cells {
        let h = terrain_height_at(&grid, p.x, p.y) + 0.14;
        let c = Vec3::new(p.x, h, p.y);
        gizmos.line(
            c + Vec3::new(-pulse, 0.0, -pulse),
            c + Vec3::new(pulse, 0.0, pulse),
            red,
        );
        gizmos.line(
            c + Vec3::new(-pulse, 0.0, pulse),
            c + Vec3::new(pulse, 0.0, -pulse),
            red,
        );
    }
}

/// M8 "Flujos" overlay: EVERY solved route drawn cargo-tinted at once —
/// the country's circulatory system without selecting anything. Goods
/// routes carry their exploit ink, worker buses the chalk blue.
pub(crate) fn draw_flows(
    show: Res<Overlays>,
    flow: Res<FlowState>,
    grid: Res<ZoneGrid>,
    mut gizmos: Gizmos,
) {
    if !show.flows || !grid.ready {
        return;
    }
    for rt in &flow.routes {
        let color = match rt.cargo {
            Cargo::Goods(e) => {
                let [er, eg, eb] = e.color();
                Color::srgba(er * 0.5 + 0.45, eg * 0.5 + 0.45, eb * 0.5 + 0.45, 0.75)
            }
            Cargo::Workers => Color::srgba(0.55, 0.72, 0.95, 0.55),
            Cargo::Materials(_) => Color::srgba(0.92, 0.68, 0.36, 0.7),
        };
        for w in rt.pts.windows(2) {
            let a = Vec3::new(w[0].x, terrain_height_at(&grid, w[0].x, w[0].y) + 0.12, w[0].y);
            let b = Vec3::new(w[1].x, terrain_height_at(&grid, w[1].x, w[1].y) + 0.12, w[1].y);
            gizmos.line(a, b, color);
        }
    }
}

/// M8 "Carga" overlay: network condition as utilization — a short tick on
/// every cell above 25% load, green through amber to red at saturation.
/// (True CONDITION/decay arrives with M15 upkeep; until then load is the
/// honest health signal the solver actually knows.)
pub(crate) fn draw_load(
    show: Res<Overlays>,
    flow: Res<FlowState>,
    grid: Res<ZoneGrid>,
    mut gizmos: Gizmos,
) {
    if !show.load || !grid.ready || flow.load_cells.is_empty() {
        return;
    }
    for &(p, frac) in &flow.load_cells {
        let t = ((frac - 0.25) / 0.75).clamp(0.0, 1.0);
        let color = Color::srgb(0.25 + 0.70 * t, 0.75 - 0.50 * t, 0.20);
        let h = terrain_height_at(&grid, p.x, p.y) + 0.12;
        let c = Vec3::new(p.x, h, p.y);
        gizmos.line(c + Vec3::new(-0.11, 0.0, 0.0), c + Vec3::new(0.11, 0.0, 0.0), color);
        gizmos.line(c, c + Vec3::Y * (0.05 + 0.10 * t), color);
    }
}

/// M15 "Estado" overlay: infrastructure condition — a tick per network
/// cell past 30% wear, yellow through red; BROKEN cells draw a dark
/// pulsing X (that's your dead bridge).
pub(crate) fn draw_wear(
    time: Res<Time>,
    show: Res<Overlays>,
    flow: Res<FlowState>,
    grid: Res<ZoneGrid>,
    mut gizmos: Gizmos,
) {
    if !show.estado || !grid.ready || flow.net_cells.is_empty() {
        return;
    }
    let brk = crate::urbanism::WEAR_BREAK as f32;
    let pulse = 0.14 + 0.06 * (time.elapsed_secs() * 3.0).sin().abs();
    let mut drawn = 0;
    for &(iu, _) in &flow.net_cells {
        let i = iu as usize;
        let w = grid.wear[i] as f32 / brk;
        if w < 0.3 {
            continue;
        }
        drawn += 1;
        if drawn > 9000 {
            break; // gizmo budget
        }
        let (c, r) = (i % grid.cols, i / grid.cols);
        let p = Vec2::new(
            crate::urbanism::X0 + (c as f32 + 0.5) * crate::urbanism::CELL,
            crate::urbanism::Z0 + (r as f32 + 0.5) * crate::urbanism::CELL,
        );
        let h = terrain_height_at(&grid, p.x, p.y) + 0.13;
        let ctr = Vec3::new(p.x, h, p.y);
        if w >= 1.0 {
            let dark = Color::srgb(0.25, 0.12, 0.10);
            gizmos.line(ctr + Vec3::new(-pulse, 0.0, -pulse), ctr + Vec3::new(pulse, 0.0, pulse), dark);
            gizmos.line(ctr + Vec3::new(-pulse, 0.0, pulse), ctr + Vec3::new(pulse, 0.0, -pulse), dark);
        } else {
            let t = ((w - 0.3) / 0.7).clamp(0.0, 1.0);
            let color = Color::srgb(0.85, 0.75 - 0.55 * t, 0.15);
            gizmos.line(ctr + Vec3::new(-0.10, 0.0, 0.04), ctr + Vec3::new(0.10, 0.0, -0.04), color);
        }
    }
}

/// Commute glow with the Select tool: a worksite (Económica/Puerto) shows
/// where its workers COME FROM; an Urbana shows where its workers GO.
/// Chalk-blue double stroke (the bus colour), diamond on the "other" end —
/// the labor twin of the gold export glow.
pub(crate) fn draw_worker_paths(
    tool: Res<PaintTool>,
    areas: Res<Areas>,
    flow: Res<FlowState>,
    grid: Res<ZoneGrid>,
    mut gizmos: Gizmos,
) {
    if tool.0 != Tool::Select || !grid.ready {
        return;
    }
    let Some(ai) = areas.active else { return };
    let Some(def) = areas.list.get(ai) else { return };
    let lift = |p: Vec2, dy: f32| Vec3::new(p.x, terrain_height_at(&grid, p.x, p.y) + dy, p.y);
    let blue = Color::srgb(0.55, 0.76, 0.98);
    for rt in &flow.routes {
        if !matches!(rt.cargo, Cargo::Workers) {
            continue;
        }
        // Routes run town -> worksite. Which end is "the other place"?
        let other_end = match def.kind {
            AreaKind::Urbana if rt.area == ai => rt.pts.last(), // my workers go THERE
            AreaKind::Economica | AreaKind::Puerto if rt.dest == Some(ai) => rt.pts.first(),
            _ => continue,
        };
        for w in rt.pts.windows(2) {
            gizmos.line(lift(w[0], 0.16), lift(w[1], 0.16), blue);
            gizmos.line(lift(w[0], 0.09), lift(w[1], 0.09), blue.with_alpha(0.45));
        }
        if let Some(&p) = other_end {
            diamond(&mut gizmos, lift(p, 0.20), 0.4, blue);
        }
    }
}

// === EXPORT-PATH GLOW: "does my caña reach a port, and where does it fail?" ===

/// Small diamond marker (the dock end of a glowing path).
fn diamond(gizmos: &mut Gizmos, c: Vec3, r: f32, color: Color) {
    let pts = [
        c + Vec3::new(r, 0.0, 0.0),
        c + Vec3::new(0.0, 0.0, r),
        c + Vec3::new(-r, 0.0, 0.0),
        c + Vec3::new(0.0, 0.0, -r),
    ];
    for k in 0..4 {
        gizmos.line(pts[k], pts[(k + 1) % 4], color);
    }
}

/// With the Select tool on an Económica: glow its path to the port.
/// Exporting -> its ACTUAL routes in gold, dock marked. Stranded -> the
/// hypothetical M1 cheapest corridor to the NEAREST dock, teal where the
/// lattice already exists and RED across empty terrain — the red stretch
/// IS the road the player must draw ("visual proof of where it didn't
/// reach", Toni 2026-07-18).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_export_path(
    tool: Res<PaintTool>,
    areas: Res<Areas>,
    flow: Res<FlowState>,
    grid: Res<ZoneGrid>,
    field: Option<Res<CostField>>,
    mut cache: Local<Option<(usize, f32, Option<crate::routing::Route>)>>,
    mut gizmos: Gizmos,
) {
    if tool.0 != Tool::Select || !grid.ready {
        return;
    }
    let Some(ai) = areas.active else {
        *cache = None;
        return;
    };
    let Some(def) = areas.list.get(ai) else { return };
    if def.kind != AreaKind::Economica || def.exploit.is_none() {
        return;
    }
    let lift = |p: Vec2, dy: f32| Vec3::new(p.x, terrain_height_at(&grid, p.x, p.y) + dy, p.y);
    let exported = flow.exported_by.get(ai).copied().unwrap_or(0.0);
    if exported > 0.0 {
        // ACTUAL routes: a double-stroked gold glow, dock diamond at the end.
        let gold = Color::srgb(1.0, 0.85, 0.35);
        for rt in flow
            .routes
            .iter()
            .filter(|r| r.area == ai && matches!(r.cargo, Cargo::Goods(_)))
        {
            for w in rt.pts.windows(2) {
                gizmos.line(lift(w[0], 0.18), lift(w[1], 0.18), gold);
                gizmos.line(lift(w[0], 0.10), lift(w[1], 0.10), gold.with_alpha(0.45));
            }
            if let Some(&end) = rt.pts.last() {
                diamond(&mut gizmos, lift(end, 0.22), 0.4, gold);
            }
        }
        return;
    }
    if flow.produced_by.get(ai).copied().unwrap_or(0.0) <= 0.0 {
        return; // nothing produced yet — nothing to trace
    }
    // STRANDED: hypothetical corridor. Cached per (area, last solve).
    let Some(field) = field.as_deref() else { return };
    let stale = cache
        .as_ref()
        .map_or(true, |(a, t, _)| *a != ai || *t != flow.last_solve);
    if stale {
        let route = hypothetical_route(&grid, ai, &flow, field);
        *cache = Some((ai, flow.last_solve, route));
    }
    let Some((_, _, Some(rt))) = cache.as_ref() else {
        return;
    };
    let net_c = Color::srgb(0.25, 0.72, 0.60);
    let gap_c = Color::srgb(0.95, 0.30, 0.20);
    for w in rt.pts.windows(2) {
        let mid = (w[0] + w[1]) * 0.5;
        let gap = grid
            .cell_at_world(mid.x, mid.y)
            .map_or(true, |(c, r)| grid.zones[r * grid.cols + c] == Zone::Empty);
        if gap {
            // The missing link: double-stroked warning red.
            gizmos.line(lift(w[0], 0.18), lift(w[1], 0.18), gap_c);
            gizmos.line(lift(w[0], 0.10), lift(w[1], 0.10), gap_c);
        } else {
            gizmos.line(lift(w[0], 0.14), lift(w[1], 0.14), net_c);
        }
    }
    if let Some(&end) = rt.pts.last() {
        diamond(&mut gizmos, lift(end, 0.22), 0.4, net_c);
    }
}

/// M1 cheapest corridor from the área's developed heart to the nearest
/// dock centroid (crosses any terrain — that's the point: it shows the
/// gap the lattice can't cross today).
fn hypothetical_route(
    grid: &ZoneGrid,
    ai: usize,
    flow: &FlowState,
    field: &CostField,
) -> Option<crate::routing::Route> {
    let Some((bc0, br0, bc1, br1)) = grid.active else {
        return None;
    };
    let cols = grid.cols;
    let id = (ai + 1) as u16;
    // Centroid of the área's developed cells, then its closest own cell.
    let (mut sum, mut cnt) = (Vec2::ZERO, 0u32);
    for r in br0..=br1 {
        for c in bc0..=bc1 {
            let i = r * cols + c;
            if grid.area[i] == id && grid.developed[i] {
                sum += Vec2::new(X0 + (c as f32 + 0.5) * CELL, Z0 + (r as f32 + 0.5) * CELL);
                cnt += 1;
            }
        }
    }
    if cnt == 0 {
        return None;
    }
    let start = sum / cnt as f32;
    let dock = flow
        .dock_centroids
        .iter()
        .min_by(|(_, a), (_, b)| a.distance(start).total_cmp(&b.distance(start)))
        .map(|(_, p)| *p)?;
    crate::routing::route(field, grid, start, dock)
}

