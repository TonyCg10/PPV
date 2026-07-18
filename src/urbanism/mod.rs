//! Urbanism vertical slice — the fine (0.25 km) area grid over Cuba.
//!
//! This is the shared foundation for BOTH pillars of the design:
//!   - liquid painting (assign cells to areas/divisions by painting), and
//!   - country-scale logistics (connectivity over the painted network).
//!
//! Phase 2a M1: zoning is AREAS AS OBJECTS (director/06-areas-system.md).
//! An Area is a named entity (kind: Ciudad/Económica/Recursos/Puerto,
//! traits, division, growth mode); cells reference it via an `area_id`
//! layer painted exactly like divisions. The old `Zone` enum survives ONLY
//! as a per-cell derived view feeding the legacy 1 Hz sim (connectivity,
//! supply, growth) until the M-growth milestone replaces it.
//!
//! Loop: keys 1-4 select (or create) an area of each kind, 5 = road,
//! E = erase, left-drag paints into the ACTIVE area. Every second:
//! connected components over City∪Road cells; Farms/Ports adjacent to a
//! component supply it; supplied cities GROW into adjacent land (growth
//! inherits the area), unsupplied cities tint red. Water rules come from
//! the real map: areas need land, ports need a water neighbor, roads over
//! water are bridges.

use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::window::PrimaryWindow;

use crate::camera::{MouseCamState, StrategyCamera};

mod carve;
mod demo;
mod grid;
mod model;
mod roads;
mod sim;
mod undo;

pub use carve::*;
use demo::*;
pub use grid::*;
pub use model::*;
pub use roads::*;
pub use sim::*;
pub use undo::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    /// Carve a boundary for the ACTIVE area (vertex placement, 2b).
    Area,
    /// Draw a vector road stroke.
    Road,
    /// M14: draw a RAIL stroke — same verb, second mode (cheap to run,
    /// huge capacity, 5x the build cost).
    Rail,
    Erase,
    /// Paint cells into the ACTIVE division (liquid-map admin layer).
    Division,
    /// Paint cells into the ACTIVE partition — the SAME verb one political
    /// level down (director/08).
    Partition,
    /// Click the map to select an area (convert/develop panel) or, on bare
    /// partition land, the partition.
    Select,
}

// === M4: brush, placement rules, undo ==========================================

/// Brush diameter in cells (1 / 3 / 7). B cycles; UI buttons select.
#[derive(Resource)]
pub struct BrushSize(pub usize);

pub const BRUSH_SIZES: [usize; 3] = [1, 3, 7];

/// M0.5 frontier "pin point" (Toni): when ON, a polygon vertex placed near
/// an existing frontier CLAVA (snaps) exactly onto that cell-edge interface
/// — the shared border of two partitions/divisions, or the coast. Lets you
/// carve a new partition out of another and trace the exact shared frontier
/// with cell precision (no slivers, no stealing the neighbour). Toggle: F /
/// the "Iman" button. On by default; drawing far from any border is free.
#[derive(Resource)]
pub struct SnapMode(pub bool);

/// Disc of cell offsets for a brush diameter (soft edges come from the
/// smooth-paint shader, not the stamp).
fn brush_offsets(size: usize) -> Vec<(i32, i32)> {
    let r = (size / 2) as i32;
    let r2 = r * r + 1; // +1 rounds the disc (full 3x3 at r=1)
    let mut v = Vec::new();
    for dy in -r..=r {
        for dx in -r..=r {
            if dx * dx + dy * dy <= r2 {
                v.push((dx, dy));
            }
        }
    }
    v
}

// === 2b: polygon boundary tool ===================================================

#[derive(Resource)]
pub struct PaintTool(pub Tool);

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

/// UI toolbar buttons.
#[derive(Component)]
enum UiTool {
    Tool(Tool),
    /// "+ <kind>": create a new area of this kind and start carving it.
    /// (Urbana/Puerto — Economica goes through NewEconomica, exploit-first.)
    NewArea(AreaKind),
    /// M0.5: "+ Economica" asks WHICH exploit up front — the new area is
    /// born with it, its acceptance glow lights, and carving clips to
    /// qualifying cells.
    NewEconomica(Exploit),
    /// M0.5 assist flagship: next map click proposes the boundary of the
    /// connected qualifying region under the cursor (proposes, never does).
    Wand,
    /// M0.5 frontier "pin point": toggle the snap-to-border magnet.
    SnapToggle,
    NewDivision,
    /// "+ Particion": create a Municipio partition and start painting it.
    NewPartition,
    /// Brush diameter selector (1 / 3 / 7 cells; also stamp radius in km).
    Brush(usize),
    /// Next click stamps this preset boundary shape.
    Stamp(StampShape),
    /// Expand the SELECTED area: switch to the Area tool with it as the
    /// carve target (a polygon touching it adds its free cells). The same
    /// thing Alt+clic arms, as a visible button on the select panel.
    Expand,
    /// Convert the selected area to this kind.
    Convert(AreaKind),
    /// Develop the selected Recursos area into this exploitation.
    DoExploit(Exploit),
    /// Pick which suitability overlay glows (the "Guia:" selector).
    Guide(GuideMode),
    /// Toggle the congestion X-marks overlay (independent of GuideMode).
    CongestionToggle,
    /// M8: toggle the all-routes overlay ("Flujos").
    FlowsToggle,
    /// M8: toggle the road-utilization overlay ("Carga").
    LoadToggle,
    /// M8: buy +PORT_CAP_STEP t/day of dock throughput on the selected
    /// Puerto ("Ampliar muelle").
    UpgradePort,
    /// M11: repaint the ACTIVE partition's kind (the economic verb —
    /// Especial/Militar/Autonoma carry modifiers).
    PartitionKindSet(PartitionKind),
    /// M10: national food allocation (Casa/Equilibrio/Exportar).
    FoodPolicySet(crate::market::FoodPolicy),
    /// M12: education budget level (raises literacy, costs daily).
    EduSet(crate::tech::EduLevel),
    /// M12: the ONE national focus niche.
    FocusSet(crate::tech::Focus),
    /// M12: adopt an available technology (treasury + literacy gated).
    AdoptTech(crate::tech::Tech),
    /// M15: toggle the infrastructure-condition overlay ("Estado").
    EstadoToggle,
    /// M15: set the national maintenance budget.
    MaintSet(crate::economy::Maintenance),
    /// M13: toggle the stats/plans panel ("Datos").
    StatsToggle,
    /// M13: plan-builder selections + the publish verb.
    PlanMetricSet(crate::plans::PlanMetric),
    PlanMultSet(u8),
    PlanYearsSet(u8),
    PlanPublish,
}

#[derive(Resource)]
struct UiRefs {
    /// Active-target chip (M0.5): colour square + name of what painting
    /// targets right now. The map is the list — swatch rows died.
    chip_swatch: Entity,
    chip_label: Entity,
    /// Selected-area panel root + its title text.
    panel: Entity,
    panel_label: Entity,
    /// M11: selected-PARTITION panel (kind + modifiers + Tipo buttons).
    ppanel: Entity,
    ppanel_label: Entity,
    /// M12: national-policy panel status line (literacy/edu/focus/tech).
    policy_label: Entity,
    /// M13: stats/plans panel root + its text body.
    spanel: Entity,
    spanel_label: Entity,
    /// Status line (bottom-left, above the toolbar).
    status_label: Entity,
}

#[derive(Resource, Default)]
pub struct EconomyStats {
    pub city_cells: usize,
    pub fed_cells: usize,
    pub farms: usize,
    pub ports: usize,
    pub support: usize,
    pub networks: usize,
}

pub struct UrbanismPlugin;

impl Plugin for UrbanismPlugin {
    fn build(&self, app: &mut App) {
        // PPV_TOOL=partition|division|road|select forces the starting tool
        // (screenshots of the border-emphasis / snap overlays).
        let start_tool = match std::env::var("PPV_TOOL").as_deref() {
            Ok("partition") => Tool::Partition,
            Ok("division") => Tool::Division,
            Ok("road") => Tool::Road,
            Ok("rail") => Tool::Rail,
            Ok("select") => Tool::Select,
            _ => Tool::Area,
        };
        app.insert_resource(ZoneGrid::new())
            .insert_resource(RoadNetwork::default())
            .insert_resource(PaintTool(start_tool))
            .insert_resource(Areas::default())
            .insert_resource(Divisions::default())
            .insert_resource(Partitions::default())
            .insert_resource(BrushSize(1))
            .insert_resource(SnapMode(true))
            .insert_resource(UndoStack::default())
            .insert_resource(DragUndo::default())
            .insert_resource(PendingBoundary::default())
            .insert_resource(BoundaryPreview::default())
            .insert_resource(Deposits::default())
            .insert_resource(HoverExploit::default())
            .insert_resource(GuideMode::default())
            .insert_resource(Status(
                "Listo. Guia (arriba) elige que ilumina el mapa.".into(),
            ))
            .insert_resource(crate::startstate::StartState::default())
            .insert_resource(EconomyStats::default())
            .insert_resource({
                // PPV_SPEED=4|16 starts the sim fast (headless tests fight
                // wall-clock: a covered Wayland window freezes presentation).
                let speed: u32 = std::env::var("PPV_SPEED")
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(1)
                    .clamp(1, 64);
                SimTimer(Timer::from_seconds(1.0 / speed as f32, TimerMode::Repeating))
            })
            .insert_resource(SimSpeed(
                std::env::var("PPV_SPEED")
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(1)
                    .clamp(1, 64),
            ))
            .add_systems(Startup, setup_ui)
            .add_systems(
                Update,
                (
                    build_grid,
                    crate::startstate::load_startstate,
                    select_tool,
                    boundary_keys,
                    ui_buttons,
                    paint_zones,
                    finish_road_stroke,
                    finish_paint_stroke,
                    undo,
                    demo_paint,
                    tick_sim,
                    update_boundary_preview,
                    update_paint_maps,
                    sync_roads,
                )
                    .chain(),
            )
            .add_systems(
                Update,
                (
                    update_title,
                    ui_highlight,
                    cycle_brush,
                    sim_speed_keys,
                    toggle_snap,
                    draw_boundary_preview,
                    draw_rail,
                    update_panel,
                    update_partition_panel,
                    update_policy_panel,
                    update_stats_panel,
                    update_target_chip,
                    update_status_text,
                ),
            );
    }
}

// === GRID BUILD ================================================================

/// Make the latest area of `kind` active, creating one if none exists yet.
/// Shared by keyboard shortcuts and toolbar buttons.
fn activate_area_of_kind(kind: AreaKind, areas: &mut Areas) -> usize {
    match areas.list.iter().rposition(|a| a.kind == kind) {
        Some(idx) => {
            areas.active = Some(idx);
            idx
        }
        None => areas.create(kind),
    }
}

fn select_tool(
    keys: Res<ButtonInput<KeyCode>>,
    mut tool: ResMut<PaintTool>,
    mut areas: ResMut<Areas>,
    mut pending: ResMut<PendingBoundary>,
    mut status: ResMut<Status>,
) {
    // V arms the wand (M0.5): the next Area-tool click proposes the
    // boundary of the connected qualifying region under the cursor.
    if keys.just_pressed(KeyCode::KeyV) {
        pending.wand = !pending.wand;
        if pending.wand {
            tool.0 = Tool::Area;
            say(
                &mut status,
                "Varita armada: clic dentro de una zona que brilla propone su limite",
            );
        } else {
            say(&mut status, "Varita desarmada");
        }
    }
    let kind_key = [
        (KeyCode::Digit1, AreaKind::Urbana),
        (KeyCode::Digit2, AreaKind::Economica),
        (KeyCode::Digit3, AreaKind::Puerto),
    ]
    .into_iter()
    .find(|(k, _)| keys.just_pressed(*k));
    if let Some((_, kind)) = kind_key {
        let idx = activate_area_of_kind(kind, &mut areas);
        if tool.0 != Tool::Area {
            pending.pts.clear(); // a half-drawn polygon never crosses tools
        }
        tool.0 = Tool::Area;
        println!("[URBAN] Área activa: {}", areas.list[idx].name);
        return;
    }
    let new = if keys.just_pressed(KeyCode::Digit4) {
        Some(Tool::Partition)
    } else if keys.just_pressed(KeyCode::Digit5) {
        Some(Tool::Road)
    } else if keys.just_pressed(KeyCode::Digit6) {
        Some(Tool::Division)
    } else if keys.just_pressed(KeyCode::Digit7) {
        Some(Tool::Select)
    } else if keys.just_pressed(KeyCode::KeyE) {
        Some(Tool::Erase)
    } else {
        None
    };
    if let Some(t) = new {
        if tool.0 != t {
            pending.pts.clear();
        }
        tool.0 = t;
        println!("[URBAN] Herramienta: {:?}", t);
    }
}

/// B cycles the brush diameter through 1 / 3 / 7 cells.
fn cycle_brush(keys: Res<ButtonInput<KeyCode>>, mut brush: ResMut<BrushSize>) {
    if keys.just_pressed(KeyCode::KeyB) {
        let i = BRUSH_SIZES.iter().position(|s| *s == brush.0).unwrap_or(0);
        brush.0 = BRUSH_SIZES[(i + 1) % BRUSH_SIZES.len()];
        println!("[URBAN] Pincel: {} celda(s)", brush.0);
    }
}

/// F toggles the frontier "pin point" magnet (M0.5).
fn toggle_snap(
    keys: Res<ButtonInput<KeyCode>>,
    mut snap: ResMut<SnapMode>,
    mut status: ResMut<Status>,
) {
    if keys.just_pressed(KeyCode::KeyF) {
        snap.0 = !snap.0;
        say(
            &mut status,
            if snap.0 {
                "Iman de fronteras: ON — los vertices se clavan al borde exacto (coste, frontera, particion)"
            } else {
                "Iman de fronteras: OFF — dibujo libre"
            },
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_zones(
    buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    cam_q: Query<(&Camera, &GlobalTransform), With<StrategyCamera>>,
    ctx: (
        ResMut<PaintTool>,
        Res<BrushSize>,
        ResMut<Divisions>,
        Res<MouseCamState>,
        Res<Deposits>,
    ),
    suit: Option<Res<crate::suitability::Suitability>>,
    snap: Res<SnapMode>,
    mut grid: ResMut<ZoneGrid>,
    mut net: ResMut<RoadNetwork>,
    mut areas: ResMut<Areas>,
    mut partitions: ResMut<Partitions>,
    mut drag: ResMut<DragUndo>,
    mut undo_stack: ResMut<UndoStack>,
    mut pending: ResMut<PendingBoundary>,
    ui_interactions: Query<&Interaction>,
    mut status: ResMut<Status>,
) {
    let (mut tool, brush, mut divisions, cam_state, deposits) = ctx;
    if !grid.ready {
        return;
    }
    let left = buttons.pressed(MouseButton::Left);
    // RMB-drag rotates the camera (camera.rs); only a clean right CLICK
    // (released with <4px of travel) is the contextual erase.
    let right_click = buttons.just_released(MouseButton::Right) && cam_state.rmb_drag_px < 4.0;
    if !left && !right_click {
        return;
    }
    // Don't paint the map through the toolbar.
    if ui_interactions.iter().any(|i| *i != Interaction::None) {
        return;
    }
    let Ok((camera, gtf)) = cam_q.single() else {
        return;
    };
    let Some(p) = cursor_terrain_point(&grid, &windows, camera, gtf) else {
        return;
    };
    let Some((c, r)) = grid.cell_at_world(p.x, p.z) else {
        return;
    };

    // M0.5 UNIVERSAL PICK: Alt+clic makes the object under the cursor the
    // active paint target — the map IS the list, swatch rows are gone.
    // Tool-aware: the political tools pick their own layer (you can grab
    // the division UNDER a city); otherwise the most specific thing wins
    // (area > particion > division) and the tool follows the pick.
    let alt = keys.pressed(KeyCode::AltLeft) || keys.pressed(KeyCode::AltRight);
    if alt {
        if buttons.just_pressed(MouseButton::Left) {
            let i = grid.idx(c, r);
            let (aid, pid, did) = (grid.area[i], grid.partition[i], grid.division[i]);
            enum Pick {
                Area(u16),
                Part(u16),
                Div(u16),
            }
            let pick = match tool.0 {
                Tool::Division => (did > 0).then_some(Pick::Div(did)),
                Tool::Partition => (pid > 0).then_some(Pick::Part(pid)),
                _ => {
                    if aid > 0 {
                        Some(Pick::Area(aid))
                    } else if pid > 0 {
                        Some(Pick::Part(pid))
                    } else if did > 0 {
                        Some(Pick::Div(did))
                    } else {
                        None
                    }
                }
            };
            match pick {
                Some(Pick::Area(id)) => {
                    areas.active = Some(id as usize - 1);
                    partitions.active = None;
                    if tool.0 != Tool::Area {
                        pending.pts.clear();
                        tool.0 = Tool::Area;
                    }
                    say(
                        &mut status,
                        format!(
                            "Objetivo: {} (area) — dibuja un poligono que la toque para AMPLIARLA",
                            areas.list[id as usize - 1].name
                        ),
                    );
                }
                Some(Pick::Part(id)) => {
                    partitions.active = Some(id as usize - 1);
                    areas.active = None;
                    if tool.0 != Tool::Partition {
                        pending.pts.clear();
                        tool.0 = Tool::Partition;
                    }
                    say(
                        &mut status,
                        format!(
                            "Objetivo: {} (particion)",
                            partitions.list[id as usize - 1].name
                        ),
                    );
                }
                Some(Pick::Div(id)) => {
                    divisions.active = Some(id as usize - 1);
                    if tool.0 != Tool::Division {
                        pending.pts.clear();
                        tool.0 = Tool::Division;
                    }
                    say(
                        &mut status,
                        format!(
                            "Objetivo: {} (division)",
                            divisions.list[id as usize - 1].name
                        ),
                    );
                }
                None => say(&mut status, "Nada que escoger ahi"),
            }
        }
        return; // Alt reserves the click for picking, never painting
    }

    // Contextual erase: area/erase tools clear the cell, division tool
    // un-assigns. Erasing over a road removes the WHOLE stroke (roads are
    // vector objects). Single-cell and immediately undoable.
    if right_click {
        // Boundary in progress: right-click removes the last vertex (the
        // polygon verb is shared by areas AND the political layers).
        if matches!(tool.0, Tool::Area | Tool::Division | Tool::Partition)
            && !pending.pts.is_empty()
        {
            pending.pts.pop();
            return;
        }
        match tool.0 {
            Tool::Select => {}
            Tool::Division => {
                let i = grid.idx(c, r);
                let rec = cell_record(&grid, i);
                grid.paint_division(c, r, 0);
                if grid.division[i] != rec.3 {
                    undo_stack.0.push(UndoAction::Cells(vec![rec]));
                }
            }
            Tool::Partition => {
                let i = grid.idx(c, r);
                let rec = cell_record(&grid, i);
                grid.paint_partition(c, r, 0);
                if grid.partition[i] != rec.4 {
                    undo_stack.0.push(UndoAction::Cells(vec![rec]));
                }
            }
            _ => {
                let i = grid.idx(c, r);
                if grid.zones[i] == Zone::Road {
                    let hit = Vec2::new(p.x, p.z);
                    let near_hit = |path: &Vec<Vec2>| {
                        path.windows(2).any(|s| {
                            let ab = s[1] - s[0];
                            let t = ((hit - s[0]).dot(ab) / ab.length_squared().max(1e-6))
                                .clamp(0.0, 1.0);
                            (hit - (s[0] + ab * t)).length() < 0.4
                        })
                    };
                    let mut removed: Vec<Vec<Vec2>> = Vec::new();
                    let mut k = 0;
                    while k < net.paths.len() {
                        if near_hit(&net.paths[k]) {
                            removed.push(net.paths.remove(k));
                            net.classes.remove(k);
                            net.rebuild = true;
                        } else {
                            k += 1;
                        }
                    }
                    for path in &removed {
                        for w in path.windows(2) {
                            let seg = w[1] - w[0];
                            let steps = (seg.length() / 0.1).ceil().max(1.0) as usize;
                            for k in 0..=steps {
                                let q = w[0] + seg * (k as f32 / steps as f32);
                                if let Some((cc, rr)) = grid.cell_at_world(q.x, q.y) {
                                    let ii = grid.idx(cc, rr);
                                    grid.unmark_road(ii, &areas);
                                }
                            }
                        }
                    }
                    if !removed.is_empty() {
                        net.dirty = true;
                        grid.dirty = true;
                    }
                } else {
                    let rec = cell_record(&grid, i);
                    grid.erase_cell(c, r);
                    if grid.zones[i] != rec.2 || grid.area[i] != rec.1 {
                        undo_stack.0.push(UndoAction::Cells(vec![rec]));
                    }
                }
            }
        }
        return;
    }

    // Held Shift = deliberate placement against the anchored-kind rules.
    let overridden = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);

    match tool.0 {
        Tool::Division | Tool::Partition => {
            // POLITICAL polygon carving (2026-07-17): same vertex-placement
            // verb as areas — click vertices, close on the 1st (or Enter).
            // Everything inside repaints; coast and frontiers clip alone.
            if !buttons.just_pressed(MouseButton::Left) {
                return;
            }
            let q = Vec2::new(p.x, p.z);
            let target = match tool.0 {
                Tool::Division => match divisions.active {
                    Some(a) => (PoliticalTarget::Division((a + 1) as u16), divisions.list[a].name.clone()),
                    None => {
                        println!("[URBAN] Crea o elige una división primero (+ Division)");
                        return;
                    }
                },
                _ => match partitions.active {
                    Some(a) => (PoliticalTarget::Partition((a + 1) as u16), partitions.list[a].name.clone()),
                    None => {
                        println!("[URBAN] Crea o elige una partición primero (+ Particion)");
                        return;
                    }
                },
            };
            if pending.pts.len() >= 3 && q.distance(pending.pts[0]) < 0.6 {
                let poly = std::mem::take(&mut pending.pts);
                commit_political_boundary(poly, target.0, &target.1, &mut grid, &mut undo_stack, &mut status);
            } else {
                // Pin the vertex to the exact frontier when the magnet is on.
                let v = if snap.0 {
                    snap_to_frontier(&grid, q, tool.0).unwrap_or(q)
                } else {
                    q
                };
                if pending.pts.last().map_or(true, |l| l.distance(v) > 0.1) {
                    pending.pts.push(v);
                }
            }
        }
        Tool::Road | Tool::Rail => {
            // Roads are STROKES: record the drag; finish_road_stroke smooths,
            // stamps the distance field and marks sim cells on release.
            let q = Vec2::new(p.x, p.z);
            if net.stroke.last().map_or(true, |l| l.distance(q) > 0.12) {
                net.stroke.push(q);
            }
        }
        Tool::Area => {
            // 2b: boundary carving — clicks place vertices, not paint.
            if !buttons.just_pressed(MouseButton::Left) {
                return;
            }
            let Some(active) = areas.active else {
                println!("[URBAN] Crea un área primero (+ Ciudad/Economica/...)");
                return;
            };
            // M0.5 wand: propose the boundary of the connected qualifying
            // region under the click — the ghost preview shows the claim,
            // Enter/cerrar accepts, Esc cancels, right-click adjusts.
            if pending.wand {
                pending.wand = false;
                let def = &areas.list[active];
                if def.kind == AreaKind::Urbana {
                    say(
                        &mut status,
                        "La varita sirve para Economica (cultivo) y Puerto — Urbana se dibuja a mano",
                    );
                    return;
                }
                match wand_propose(&grid, suit.as_deref(), &deposits, def.kind, def.exploit, c, r) {
                    Ok(poly) => {
                        pending.pts = poly;
                        say(
                            &mut status,
                            format!(
                                "Varita: limite propuesto para {} — Enter acepta, Esc cancela, clic derecho ajusta",
                                def.name
                            ),
                        );
                    }
                    Err(msg) => say(&mut status, msg),
                }
                return;
            }
            let q = Vec2::new(p.x, p.z);
            if let Some(shape) = pending.stamp.take() {
                let poly = stamp_polygon(shape, q, brush.0 as f32); // brush = km radius
                commit_boundary(
                    poly,
                    active,
                    &mut areas,
                    &mut grid,
                    suit.as_deref(),
                    &deposits,
                    overridden,
                    &mut undo_stack,
                    &mut status,
                );
            } else if pending.pts.len() >= 3 && q.distance(pending.pts[0]) < 0.6 {
                // Click on the first vertex closes the boundary.
                let poly = std::mem::take(&mut pending.pts);
                commit_boundary(
                    poly,
                    active,
                    &mut areas,
                    &mut grid,
                    suit.as_deref(),
                    &deposits,
                    overridden,
                    &mut undo_stack,
                    &mut status,
                );
            } else {
                // Pin the vertex to the exact frontier when the magnet is on.
                let v = if snap.0 {
                    snap_to_frontier(&grid, q, tool.0).unwrap_or(q)
                } else {
                    q
                };
                if pending.pts.last().map_or(true, |l| l.distance(v) > 0.1) {
                    pending.pts.push(v);
                }
            }
        }
        Tool::Select => {
            if buttons.just_pressed(MouseButton::Left) {
                let i0 = grid.idx(c, r);
                let id = grid.area[i0];
                if id > 0 {
                    areas.active = Some(id as usize - 1);
                    partitions.active = None; // one highlight at a time
                    // Rich click feedback: what is it, how big, how developed.
                    let (mut total, mut dev) = (0usize, 0usize);
                    for i in 0..grid.area.len() {
                        if grid.area[i] == id {
                            total += 1;
                            if grid.developed[i] {
                                dev += 1;
                            }
                        }
                    }
                    let a = &areas.list[id as usize - 1];
                    let extra = match a.exploit {
                        Some(e) => format!(" [{}]", e.label()),
                        None => String::new(),
                    };
                    let part = match a.partition_id {
                        0 => String::new(),
                        p => partitions
                            .list
                            .get(p as usize - 1)
                            .map(|d| format!(" en {}", d.name))
                            .unwrap_or_default(),
                    };
                    say(
                        &mut status,
                        format!(
                            "Seleccionada: {} ({:?}{}){} - {} celdas, {:.0}% desarrollada, {}",
                            a.name,
                            a.kind,
                            extra,
                            part,
                            total,
                            100.0 * dev as f32 / total.max(1) as f32,
                            if a.connected { "conectada" } else { "SIN conexion" }
                        ),
                    );
                } else if grid.partition[i0] > 0 {
                    // Bare partition land: select the POLITICAL unit.
                    let pid = grid.partition[i0];
                    areas.active = None;
                    partitions.active = Some(pid as usize - 1);
                    let total = grid.partition.iter().filter(|p| **p == pid).count();
                    let nareas = areas
                        .list
                        .iter()
                        .filter(|a| a.partition_id == pid)
                        .count();
                    let p = &partitions.list[pid as usize - 1];
                    say(
                        &mut status,
                        format!(
                            "Particion: {} ({}) - {} celdas ({:.0} km2), {} areas dentro",
                            p.name,
                            p.kind.label(),
                            total,
                            total as f32 * CELL * CELL,
                            nareas
                        ),
                    );
                } else {
                    areas.active = None;
                    partitions.active = None;
                    say(&mut status, "Nada que seleccionar ahi (terreno sin area ni particion)");
                }
            }
        }
        Tool::Erase => {
            for (dc, dr) in brush_offsets(brush.0) {
                let (nc, nr) = (c as i32 + dc, r as i32 + dr);
                if nc < 0 || nr < 0 || nc >= grid.cols as i32 || nr >= grid.rows as i32 {
                    continue;
                }
                let (nc, nr) = (nc as usize, nr as usize);
                drag.record(&grid, grid.idx(nc, nr));
                grid.erase_cell(nc, nr);
            }
        }
    }
}

/// On release of a Division/Erase drag: push the whole drag as ONE undo
/// action. (Area carving commits its own action in commit_boundary — a
/// polygon fill has no gaps, so the old brush auto-tidy retired with it.)
fn finish_paint_stroke(
    buttons: Res<ButtonInput<MouseButton>>,
    mut drag: ResMut<DragUndo>,
    mut undo_stack: ResMut<UndoStack>,
) {
    if !buttons.just_released(MouseButton::Left) {
        return;
    }
    if !drag.cells.is_empty() {
        undo_stack.0.push(UndoAction::Cells(std::mem::take(&mut drag.cells)));
        if undo_stack.0.len() > 32 {
            undo_stack.0.remove(0);
        }
    }
    drag.seen.clear();
}

// Paint lives in two region-sized RGBA textures sampled by the terrain
// fragment shader — ink on the paper, shaded and clipped with it (no more
// floating overlay quads, no paint overflowing the coastline).
fn paint_image(cols: usize, rows: usize) -> Image {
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

fn update_paint_maps(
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

#[allow(clippy::too_many_arguments)]
fn update_title(
    grid: Res<ZoneGrid>,
    tool: Res<PaintTool>,
    stats: Res<EconomyStats>,
    areas: Res<Areas>,
    divisions: Res<Divisions>,
    brush: Res<BrushSize>,
    speed: Res<SimSpeed>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
) {
    let Ok(mut window) = windows.single_mut() else {
        return;
    };
    let title = if !grid.ready {
        "PPV Cuba — cargando terreno…".to_string()
    } else {
        let tool_name = match tool.0 {
            Tool::Area => match areas.active {
                Some(i) => format!("Área: {}", areas.list[i].name),
                None => "Área (crea una)".to_string(),
            },
            Tool::Road => "Carretera".to_string(),
            Tool::Rail => "Ferrocarril".to_string(),
            Tool::Erase => "Borrar".to_string(),
            Tool::Select => "Elegir".to_string(),
            Tool::Division => match divisions.active {
                Some(i) => format!("División: {}", divisions.list[i].name),
                None => "División (crea una)".to_string(),
            },
            Tool::Partition => "Partición".to_string(),
        };
        format!(
            "PPV Cuba | [1-3]Áreas(límite: clic vértices, cerrar en el 1º) [4]Partición [5]Carretera [6]División [7]Elegir \
             [E]Borrar [B]Pincel [V]Varita [F]Iman [Alt+clic]Escoger objetivo [8/9/0]Velocidad x{} [Shift]Forzar [Ctrl+Z]Deshacer | {} | Pincel: {} | \
             Urbana: {} ({} abastecidas) | Económicas: {} | Puertos: {} | Soporte: {}",
            speed.0, tool_name, brush.0, stats.city_cells, stats.fed_cells, stats.farms, stats.ports, stats.support
        )
    };
    if window.title != title {
        window.title = title;
    }
}

// === UI: bottom toolbar ========================================================

const BTN_BG: Color = Color::srgb(0.17, 0.18, 0.22);
const BTN_BG_NEWDIV: Color = Color::srgb(0.16, 0.28, 0.22);
const BTN_BG_NEWAREA: Color = Color::srgb(0.20, 0.22, 0.30);

fn toolbar_button(p: &mut ChildSpawnerCommands, marker: UiTool, bg: Color, label: &str) {
    p.spawn((
        Button,
        marker,
        Node {
            padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
            ..default()
        },
        BackgroundColor(bg),
    ))
    .with_children(|b| {
        b.spawn((
            Text::new(label),
            TextFont {
                font_size: 13.0,
                ..default()
            },
            TextColor(Color::WHITE),
        ));
    });
}

/// Dim section label inside a toolbar row — one concern per group.
fn group_label(p: &mut ChildSpawnerCommands, label: &str) {
    p.spawn((
        Text::new(label),
        TextFont {
            font_size: 11.0,
            ..default()
        },
        TextColor(Color::srgb(0.52, 0.55, 0.62)),
        Node {
            margin: UiRect::left(Val::Px(10.0)),
            ..default()
        },
    ));
}

fn setup_ui(mut commands: Commands) {
    let mut chip_swatch = None;
    let mut chip_label = None;
    // Bottom-left toolbar: labeled rows, one concern per row (a single
    // flat row overflowed the window once the 16 province swatches loaded).
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(10.0),
                bottom: Val::Px(10.0),
                padding: UiRect::all(Val::Px(8.0)),
                row_gap: Val::Px(6.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Start,
                ..default()
            },
            BackgroundColor(Color::srgba(0.07, 0.08, 0.10, 0.92)),
            // Interaction on the panel itself so hovering it blocks map painting.
            Interaction::default(),
        ))
        .with_children(|col| {
            // Row 0 — ACTIVE TARGET chip (M0.5): the map is the list.
            // Alt+clic picks the area/particion/division under the cursor;
            // this chip is the only place the selection is mirrored in UI.
            col.spawn(Node {
                column_gap: Val::Px(6.0),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|p| {
                group_label(p, "Objetivo:");
                chip_swatch = Some(
                    p.spawn((
                        Node {
                            width: Val::Px(18.0),
                            height: Val::Px(18.0),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.3, 0.3, 0.3, 0.6)),
                    ))
                    .id(),
                );
                chip_label = Some(
                    p.spawn((
                        Text::new("(ninguno — Alt+clic en el mapa)"),
                        TextFont {
                            font_size: 13.0,
                            ..default()
                        },
                        TextColor(Color::WHITE),
                    ))
                    .id(),
                );
            });
            // Row 1 — create areas ("+ <kind>" -> new area -> carve it).
            // Economica asks WHICH exploit up front (M0.5): the choice IS
            // the button, and its acceptance glow lights on creation.
            // M9: mills ("+ Industria") are Económicas that transform.
            col.spawn(Node {
                column_gap: Val::Px(6.0),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|p| {
                group_label(p, "Crear:");
                toolbar_button(p, UiTool::NewArea(AreaKind::Urbana), BTN_BG_NEWAREA, "+ Urbana");
                toolbar_button(p, UiTool::NewArea(AreaKind::Puerto), BTN_BG_NEWAREA, "+ Puerto");
                group_label(p, "+ Industria:");
                for e in MILL_EXPLOITS {
                    toolbar_button(p, UiTool::NewEconomica(e), BTN_BG_NEWAREA, e.label());
                }
            });
            // Row 1b — the raw exploits (M9 grew them past one row's width).
            col.spawn(Node {
                column_gap: Val::Px(6.0),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|p| {
                group_label(p, "+ Economica:");
                for e in RAW_EXPLOITS {
                    toolbar_button(p, UiTool::NewEconomica(e), BTN_BG_NEWAREA, e.label());
                }
            });
            // Row 2 — brush/stamps + the map modes.
            col.spawn(Node {
                column_gap: Val::Px(6.0),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|p| {
                group_label(p, "Pincel:");
                for size in BRUSH_SIZES {
                    toolbar_button(p, UiTool::Brush(size), BTN_BG, &format!("o{}", size));
                }
                toolbar_button(p, UiTool::Stamp(StampShape::Cuadrado), BTN_BG, "Cuadrado");
                toolbar_button(p, UiTool::Stamp(StampShape::Estrella), BTN_BG, "Estrella");
                toolbar_button(p, UiTool::Wand, BTN_BG, "Varita");
                toolbar_button(p, UiTool::SnapToggle, BTN_BG, "Iman");
                group_label(p, "Modo:");
                toolbar_button(p, UiTool::Tool(Tool::Select), BTN_BG, "Elegir");
                toolbar_button(p, UiTool::Tool(Tool::Road), BTN_BG, "Carretera");
                toolbar_button(p, UiTool::Tool(Tool::Rail), BTN_BG, "Ferrocarril");
                toolbar_button(p, UiTool::Tool(Tool::Erase), BTN_BG, "Borrar");
            });
            // Row 3 — the POLITICAL layers (division + partition): same
            // repaint verb at two altitudes (director/08). Existing objects
            // are picked from the MAP (Alt+clic), not from swatch rows.
            col.spawn(Node {
                column_gap: Val::Px(6.0),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|p| {
                group_label(p, "Politica:");
                toolbar_button(p, UiTool::NewPartition, BTN_BG_NEWDIV, "+ Particion");
                toolbar_button(p, UiTool::Tool(Tool::Partition), BTN_BG, "Particion");
                toolbar_button(p, UiTool::NewDivision, BTN_BG_NEWDIV, "+ Division");
                toolbar_button(p, UiTool::Tool(Tool::Division), BTN_BG, "Division");
            });
        });
    // Guide-overlay selector, TOP-left: what the map EXPLAINS is a separate
    // concern from what the player builds — the player chooses the overlay,
    // no more uninvited cane glow.
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(10.0),
                top: Val::Px(10.0),
                padding: UiRect::all(Val::Px(6.0)),
                column_gap: Val::Px(6.0),
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.07, 0.08, 0.10, 0.92)),
            Interaction::default(),
        ))
        .with_children(|p| {
            group_label(p, "Guia:");
            toolbar_button(p, UiTool::Guide(GuideMode::Auto), BTN_BG, "Auto");
            for e in [Exploit::Cana, Exploit::Cafe, Exploit::Madera, Exploit::Cantera] {
                toolbar_button(p, UiTool::Guide(GuideMode::Pin(e)), BTN_BG, e.label());
            }
            toolbar_button(p, UiTool::Guide(GuideMode::Off), BTN_BG, "Off");
            // M8: map overlays as first-class buttons (they stack with any
            // glow — Congestion warns, Flujos/Carga inspect).
            group_label(p, "Capas:");
            toolbar_button(p, UiTool::CongestionToggle, BTN_BG, "Congestion");
            toolbar_button(p, UiTool::FlowsToggle, BTN_BG, "Flujos");
            toolbar_button(p, UiTool::LoadToggle, BTN_BG, "Carga");
            toolbar_button(p, UiTool::EstadoToggle, BTN_BG, "Estado");
            toolbar_button(p, UiTool::StatsToggle, BTN_BG, "Datos");
        });
    // Selected-area panel (bottom-right): name + convert/develop actions.
    let mut panel_label = None;
    let panel = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(10.0),
                bottom: Val::Px(180.0),
                padding: UiRect::all(Val::Px(8.0)),
                row_gap: Val::Px(6.0),
                flex_direction: FlexDirection::Column,
                display: Display::None,
                ..default()
            },
            BackgroundColor(Color::srgba(0.07, 0.08, 0.10, 0.92)),
            Interaction::default(),
        ))
        .with_children(|p| {
            panel_label = Some(
                p.spawn((
                    Text::new("-"),
                    TextFont {
                        font_size: 14.0,
                        ..default()
                    },
                    TextColor(Color::WHITE),
                ))
                .id(),
            );
            p.spawn(Node {
                column_gap: Val::Px(4.0),
                ..default()
            })
            .with_children(|row| {
                toolbar_button(row, UiTool::Expand, BTN_BG_NEWAREA, "Ampliar limite");
                // M8: dock throughput is explicit and purchasable (acts
                // only on a selected Puerto; says so otherwise).
                toolbar_button(row, UiTool::UpgradePort, BTN_BG_NEWAREA, "Ampliar muelle");
            });
            p.spawn(Node {
                column_gap: Val::Px(4.0),
                ..default()
            })
            .with_children(|row| {
                row.spawn((
                    Text::new("Convertir:"),
                    TextFont {
                        font_size: 12.0,
                        ..default()
                    },
                    TextColor(Color::srgb(0.7, 0.7, 0.75)),
                ));
                for kind in AREA_KINDS {
                    toolbar_button(row, UiTool::Convert(kind), BTN_BG, kind.label());
                }
            });
            p.spawn(Node {
                column_gap: Val::Px(4.0),
                ..default()
            })
            .with_children(|row| {
                row.spawn((
                    Text::new("Desarrollar:"),
                    TextFont {
                        font_size: 12.0,
                        ..default()
                    },
                    TextColor(Color::srgb(0.7, 0.7, 0.75)),
                ));
                for e in RAW_EXPLOITS {
                    toolbar_button(row, UiTool::DoExploit(e), BTN_BG, e.label());
                }
            });
            p.spawn(Node {
                column_gap: Val::Px(4.0),
                ..default()
            })
            .with_children(|row| {
                row.spawn((
                    Text::new("Industria:"),
                    TextFont {
                        font_size: 12.0,
                        ..default()
                    },
                    TextColor(Color::srgb(0.7, 0.7, 0.75)),
                ));
                for e in MILL_EXPLOITS {
                    toolbar_button(row, UiTool::DoExploit(e), BTN_BG, e.label());
                }
            });
        })
        .id();
    // M11: selected-partition panel (top-right, under the econ chip):
    // what kind this polygon is, what that DOES, and the Tipo buttons to
    // repaint it — repainting a partition's kind is an economic decision.
    let mut ppanel_label = None;
    let ppanel = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(10.0),
                top: Val::Px(230.0),
                padding: UiRect::all(Val::Px(8.0)),
                row_gap: Val::Px(6.0),
                flex_direction: FlexDirection::Column,
                display: Display::None,
                ..default()
            },
            BackgroundColor(Color::srgba(0.07, 0.08, 0.10, 0.92)),
            Interaction::default(),
        ))
        .with_children(|p| {
            ppanel_label = Some(
                p.spawn((
                    Text::new("-"),
                    TextFont {
                        font_size: 13.0,
                        ..default()
                    },
                    TextColor(Color::WHITE),
                ))
                .id(),
            );
            p.spawn(Node {
                column_gap: Val::Px(4.0),
                flex_wrap: FlexWrap::Wrap,
                row_gap: Val::Px(4.0),
                max_width: Val::Px(340.0),
                ..default()
            })
            .with_children(|row| {
                row.spawn((
                    Text::new("Tipo:"),
                    TextFont {
                        font_size: 12.0,
                        ..default()
                    },
                    TextColor(Color::srgb(0.7, 0.7, 0.75)),
                ));
                for k in PARTITION_KINDS {
                    toolbar_button(row, UiTool::PartitionKindSet(k), BTN_BG, k.label());
                }
            });
        })
        .id();
    // M10/M12: NATIONAL POLICY panel (right, under the partition panel):
    // food allocation, education budget, the focus bet, and the tech list
    // — every national verb as a visible button (Toni's rule).
    let mut policy_label = None;
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(10.0),
                top: Val::Px(360.0),
                padding: UiRect::all(Val::Px(8.0)),
                row_gap: Val::Px(5.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::End,
                ..default()
            },
            BackgroundColor(Color::srgba(0.07, 0.08, 0.10, 0.92)),
            Interaction::default(),
        ))
        .with_children(|col| {
            policy_label = Some(
                col.spawn((
                    Text::new("Politica nacional"),
                    TextFont {
                        font_size: 12.0,
                        ..default()
                    },
                    TextColor(Color::srgb(0.80, 0.82, 0.76)),
                ))
                .id(),
            );
            let row = |col: &mut ChildSpawnerCommands, label: &str, f: &mut dyn FnMut(&mut ChildSpawnerCommands)| {
                col.spawn(Node {
                    column_gap: Val::Px(4.0),
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|r| {
                    group_label(r, label);
                    f(r);
                });
            };
            row(col, "Comida:", &mut |r| {
                for p in [
                    crate::market::FoodPolicy::Casa,
                    crate::market::FoodPolicy::Equilibrio,
                    crate::market::FoodPolicy::Exportar,
                ] {
                    toolbar_button(r, UiTool::FoodPolicySet(p), BTN_BG, p.label());
                }
            });
            row(col, "Educacion:", &mut |r| {
                for e in crate::tech::EDU_LEVELS {
                    toolbar_button(r, UiTool::EduSet(e), BTN_BG, e.label());
                }
            });
            row(col, "Mantenimiento:", &mut |r| {
                for m in crate::economy::MAINT_LEVELS {
                    toolbar_button(r, UiTool::MaintSet(m), BTN_BG, m.label());
                }
            });
            row(col, "Foco:", &mut |r| {
                for f in crate::tech::FOCI {
                    toolbar_button(r, UiTool::FocusSet(f), BTN_BG, f.label());
                }
            });
            row(col, "Tec:", &mut |r| {
                for t in &crate::tech::TECHS[..3] {
                    toolbar_button(r, UiTool::AdoptTech(*t), BTN_BG, t.label());
                }
            });
            row(col, "", &mut |r| {
                for t in &crate::tech::TECHS[3..] {
                    toolbar_button(r, UiTool::AdoptTech(*t), BTN_BG, t.label());
                }
            });
        });
    // M13: STATS + PLANS panel (left, under the ticker; "Datos" toggles).
    // Sparklines of the daily history, the active plans with progress, and
    // the button-built plan draft — author, pursue, be judged.
    let mut spanel_label = None;
    let spanel = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(10.0),
                top: Val::Px(240.0),
                padding: UiRect::all(Val::Px(8.0)),
                row_gap: Val::Px(5.0),
                flex_direction: FlexDirection::Column,
                display: Display::None,
                ..default()
            },
            BackgroundColor(Color::srgba(0.07, 0.08, 0.10, 0.92)),
            Interaction::default(),
        ))
        .with_children(|col| {
            spanel_label = Some(
                col.spawn((
                    Text::new("Datos"),
                    TextFont {
                        font_size: 12.0,
                        ..default()
                    },
                    TextColor(Color::srgb(0.85, 0.86, 0.80)),
                ))
                .id(),
            );
            col.spawn(Node {
                column_gap: Val::Px(4.0),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|r| {
                group_label(r, "Plan:");
                for m in crate::plans::PLAN_METRICS {
                    toolbar_button(r, UiTool::PlanMetricSet(m), BTN_BG, m.label());
                }
            });
            col.spawn(Node {
                column_gap: Val::Px(4.0),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|r| {
                group_label(r, "Meta:");
                for (k, m) in crate::plans::PLAN_MULTS.iter().enumerate() {
                    toolbar_button(r, UiTool::PlanMultSet(k as u8), BTN_BG, &format!("x{}", m));
                }
                group_label(r, "Plazo:");
                for y in crate::plans::PLAN_YEARS {
                    toolbar_button(r, UiTool::PlanYearsSet(y), BTN_BG, &format!("{}a", y));
                }
                toolbar_button(r, UiTool::PlanPublish, BTN_BG_NEWAREA, "Publicar");
            });
        })
        .id();
    // Status line: last action feedback, always visible above the toolbar.
    let status_label = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(10.0),
                bottom: Val::Px(142.0),
                padding: UiRect::axes(Val::Px(8.0), Val::Px(4.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.07, 0.08, 0.10, 0.85)),
        ))
        .with_children(|p| {
            p.spawn((
                Text::new("Listo."),
                TextFont {
                    font_size: 13.0,
                    ..default()
                },
                TextColor(Color::srgb(0.85, 0.88, 0.80)),
            ));
        })
        .id();
    commands.insert_resource(UiRefs {
        chip_swatch: chip_swatch.expect("chip swatch spawned"),
        chip_label: chip_label.expect("chip label spawned"),
        panel,
        panel_label: panel_label.expect("panel label spawned"),
        ppanel,
        ppanel_label: ppanel_label.expect("ppanel label spawned"),
        policy_label: policy_label.expect("policy label spawned"),
        spanel,
        spanel_label: spanel_label.expect("spanel label spawned"),
        status_label,
    });
}

/// Mirror the Status resource into the on-screen line (ASCII-safe).
fn update_status_text(
    status: Res<Status>,
    refs: Res<UiRefs>,
    children: Query<&Children>,
    mut texts: Query<&mut Text>,
) {
    if !status.is_changed() {
        return;
    }
    let Ok(kids) = children.get(refs.status_label) else {
        return;
    };
    for kid in kids {
        if let Ok(mut t) = texts.get_mut(*kid) {
            t.0 = ascii_safe(&status.0);
        }
    }
}

/// Show/refresh the selected-area panel. M3: the panel answers "y mi
/// caña, sale?" — per-area export status from the last flow solve.
fn update_panel(
    areas: Res<Areas>,
    flow: Res<crate::economy::FlowState>,
    market: Res<crate::market::WorldMarket>,
    popres: Res<crate::economy::Population>,
    refs: Res<UiRefs>,
    mut nodes: Query<&mut Node>,
    mut texts: Query<&mut Text>,
) {
    if !areas.is_changed() && !flow.is_changed() {
        return;
    }
    let Ok(mut node) = nodes.get_mut(refs.panel) else {
        return;
    };
    match areas.active {
        Some(i) => {
            node.display = Display::Flex;
            if let Ok(mut t) = texts.get_mut(refs.panel_label) {
                let a = &areas.list[i];
                let extra = match a.exploit {
                    Some(e) => format!(" [{}]", e.label()),
                    None => String::new(),
                };
                let mut label = format!("{} - {:?}{}", ascii_safe(&a.name), a.kind, extra);
                let empleo = |label: &mut String| {
                    let dem = flow.demand_by.get(i).copied().unwrap_or(0.0);
                    if dem > 0.5 {
                        let asg = flow.assigned_by.get(i).copied().unwrap_or(0.0);
                        label.push_str(&format!("\nEmpleo {:.0}/{:.0} obreros", asg, dem));
                    }
                };
                // Commute names: a worksite lists the towns its workers
                // come FROM, an Urbana the worksites they go TO (the blue
                // glow on the map draws the same routes).
                let commutes = |label: &mut String, incoming: bool| {
                    let mut agg: Vec<(usize, f32)> = Vec::new();
                    for rt in &flow.routes {
                        let w = rt.workers();
                        if w <= 0.5 {
                            continue;
                        }
                        let other = if incoming {
                            if rt.dest != Some(i) {
                                continue;
                            }
                            rt.area
                        } else {
                            if rt.area != i {
                                continue;
                            }
                            match rt.dest {
                                Some(d) => d,
                                None => continue,
                            }
                        };
                        match agg.iter_mut().find(|(o, _)| *o == other) {
                            Some((_, sum)) => *sum += w,
                            None => agg.push((other, w)),
                        }
                    }
                    if agg.is_empty() {
                        return;
                    }
                    agg.sort_by(|a, b| b.1.total_cmp(&a.1));
                    let names: Vec<String> = agg
                        .iter()
                        .take(3)
                        .filter_map(|(o, w)| {
                            areas
                                .list
                                .get(*o)
                                .map(|a| format!("{} ({:.0})", ascii_safe(&a.name), w))
                        })
                        .collect();
                    let extra = if agg.len() > 3 {
                        format!(" +{} mas", agg.len() - 3)
                    } else {
                        String::new()
                    };
                    label.push_str(&format!(
                        "\nObreros {}: {}{}",
                        if incoming { "de" } else { "a" },
                        names.join(", "),
                        extra
                    ));
                };
                match a.kind {
                    AreaKind::Economica => {
                        let prod = flow.produced_by.get(i).copied().unwrap_or(0.0);
                        let exp = flow.exported_by.get(i).copied().unwrap_or(0.0);
                        let unsold = flow.unsold_by.get(i).copied().unwrap_or(0.0);
                        // M5.5 wall 3: the land's value, cell-averaged.
                        let ya = flow.yield_avg_by.get(i).copied().unwrap_or(0.0);
                        if ya > 0.0 {
                            label.push_str(&format!("\nRendimiento del suelo {:.0}%", ya * 100.0));
                        }
                        // M9: a mill's ledger — what it grinds and emits.
                        if let Some(e) = a.exploit.filter(|e| e.is_mill()) {
                            let ch = crate::market::chain(e).unwrap();
                            let inn = flow.mill_in_by.get(i).copied().unwrap_or(0.0);
                            let out = flow.mill_out_by.get(i).copied().unwrap_or(0.0);
                            label.push_str(&format!(
                                "\nMuele {:.0} t/dia de {} -> {:.0} t/dia{}",
                                inn,
                                ch.input.label(),
                                out,
                                if matches!(ch.output, crate::market::MillOutput::FuelReserve) {
                                    " (a la reserva de fuel)"
                                } else {
                                    ""
                                }
                            ));
                            if inn <= 0.05 {
                                label.push_str(
                                    "\nSIN INSUMO: ningun campo conectado le llega - acercalo o traza carretera",
                                );
                            }
                        }
                        // M10: internal deliveries — the web made legible.
                        let fed_t: f32 = flow
                            .routes
                            .iter()
                            .filter(|r| {
                                r.area == i
                                    && matches!(
                                        r.cargo,
                                        crate::economy::Cargo::Goods(Exploit::Cultivos)
                                    )
                                    && r.dest
                                        .and_then(|d| areas.list.get(d))
                                        .is_some_and(|d| d.kind == AreaKind::Urbana)
                            })
                            .map(|r| r.tons)
                            .sum();
                        if fed_t > 0.05 {
                            label.push_str(&format!("\nAlimenta ciudades: {:.0} t/dia", fed_t));
                        }
                        if exp > 0.0 {
                            let dest = flow
                                .routes
                                .iter()
                                .find(|r| {
                                    r.area == i
                                        && matches!(r.cargo, crate::economy::Cargo::Goods(_))
                                        && r.dest.is_some()
                                })
                                .and_then(|r| r.dest)
                                .and_then(|d| areas.list.get(d))
                                .map(|p| format!(" -> {}", ascii_safe(&p.name)))
                                .unwrap_or_default();
                            label.push_str(&format!(
                                "\nExporta {:.0}/{:.0} t/dia{}",
                                exp, prod, dest
                            ));
                            if unsold > 0.0 {
                                label.push_str(&format!(
                                    "\nSIN COMPRADOR para {:.0} t/dia - el cupo mundial esta lleno",
                                    unsold
                                ));
                            }
                        } else if unsold > 0.0 {
                            // M5.5 wall 2: the world said no, not the map.
                            label.push_str(
                                "\nSIN COMPRADOR - el cupo mundial de este producto esta lleno",
                            );
                        }
                        // A reserve mill (refinería) never exports — its
                        // output IS the import it replaces; no SIN RUTA.
                        let reserve_mill = a.exploit.is_some_and(|e| {
                            matches!(
                                crate::market::chain(e).map(|c| c.output),
                                Some(crate::market::MillOutput::FuelReserve)
                            )
                        });
                        if exp > 0.0 || unsold > 0.0 {
                            // handled above
                        } else if flow.portfull_by.get(i).copied().unwrap_or(0.0) > 0.0 {
                            // M8: the docks said no — a different fix.
                            label.push_str(
                                "\nMUELLE LLENO en destino - amplia el puerto (Ampliar muelle)",
                            );
                        } else if prod > 0.0 && !reserve_mill {
                            label.push_str(
                                "\nSIN RUTA al puerto - la linea ROJA marca el tramo que falta (tecla 5 lo traza)",
                            );
                        }
                        // M8/M10: the área's daily ledger on the B2 anchors
                        // — venta real (or the import bill a reserve mill
                        // avoids) minus the wage bill (charged since M10).
                        if let Some(e) = a.exploit {
                            let asg = flow.assigned_by.get(i).copied().unwrap_or(0.0);
                            let (venta, venta_lbl) = if reserve_mill {
                                (
                                    flow.mill_out_by.get(i).copied().unwrap_or(0.0) as f64
                                        * market.buy(crate::market::Good::Fuel, false),
                                    "ahorro imports",
                                )
                            } else {
                                (
                                    exp as f64
                                        * market.sell(crate::market::Good::from_exploit(e)),
                                    "venta",
                                )
                            };
                            let salarios = asg as f64 * crate::market::WAGE_DAY;
                            if prod > 0.0 || asg > 0.0 {
                                label.push_str(&format!(
                                    "\nBalance {}/dia ({} {} - salarios {})",
                                    crate::economy::fmt_money(venta - salarios),
                                    venta_lbl,
                                    crate::economy::fmt_money(venta),
                                    crate::economy::fmt_money(salarios)
                                ));
                            }
                        }
                        empleo(&mut label);
                        commutes(&mut label, true);
                        // Low fulfillment: say WHY jobs go unfilled and what
                        // to do (the labor wall is opaque without this).
                        let dem = flow.demand_by.get(i).copied().unwrap_or(0.0);
                        let asg = flow.assigned_by.get(i).copied().unwrap_or(0.0);
                        if dem > 0.5 && asg < dem * 0.5 {
                            label.push_str(
                                "\nFaltan obreros: viven lejos o sin casas libres cerca - pinta Urbana cerca; X rojas = congestion",
                            );
                        }
                    }
                    AreaKind::Puerto => {
                        // M8: explicit throughput — exports and imports
                        // share it (M7 piece 3); SATURADO points at the
                        // Ampliar muelle button.
                        let cap = flow.port_cap_by.get(i).copied().unwrap_or(0.0);
                        if cap > 0.0 {
                            let used = flow.port_used_by.get(i).copied().unwrap_or(0.0);
                            let imp = flow.import_by.get(i).copied().unwrap_or(0.0);
                            label.push_str(&format!(
                                "\nMuelle {:.0} t/dia: exporta {:.0}, importa {:.0}",
                                cap, used, imp
                            ));
                            if used + imp >= cap - 1.0 {
                                label.push_str(&format!(
                                    "\nSATURADO - Ampliar muelle (+{:.0} t/dia, {})",
                                    crate::economy::PORT_CAP_STEP,
                                    crate::economy::fmt_money(crate::economy::PORT_UPGRADE_COST)
                                ));
                            }
                        } else {
                            label.push_str(
                                "\nMuelle sin desarrollar: sin capacidad todavia (crece al conectar)",
                            );
                        }
                        let recv: f32 = flow
                            .routes
                            .iter()
                            .filter(|r| {
                                r.dest == Some(i)
                                    && matches!(r.cargo, crate::economy::Cargo::Goods(_))
                            })
                            .map(|r| r.tons)
                            .sum();
                        if recv > 0.0 {
                            label.push_str(&format!("\nRecibe {:.0} t/dia", recv));
                        }
                        empleo(&mut label);
                        commutes(&mut label, true);
                    }
                    AreaKind::Urbana => {
                        // M5.5: homes vs people — empty houses read here.
                        let pop = flow.pop_by.get(i).copied().unwrap_or(0.0);
                        let homes = flow.housing_by.get(i).copied().unwrap_or(0.0);
                        if homes > 0.0 {
                            label.push_str(&format!(
                                "\nPoblacion {:.0} / {:.0} casas ({:.0}%)",
                                pop,
                                homes,
                                pop / homes * 100.0
                            ));
                        }
                        // M10: the town's ration — internal deliveries plus
                        // imports (yesterday's blended ratio).
                        let need = flow.food_demand_by.get(i).copied().unwrap_or(0.0);
                        if need > 0.001 {
                            let fed = popres
                                .fed_prev
                                .get(i)
                                .copied()
                                .unwrap_or(1.0);
                            label.push_str(&format!(
                                "\nRacion {:.0}% (necesita {:.1} t/dia de cultivos)",
                                fed * 100.0,
                                need
                            ));
                            if fed < 0.85 {
                                label.push_str(
                                    "\nHAMBRE: obreros debiles y crecimiento parado - siembra Cultivos cerca o importa",
                                );
                            }
                        }
                        commutes(&mut label, false);
                    }
                }
                t.0 = label;
            }
        }
        None => node.display = Display::None,
    }
}

/// M13: the stats/plans panel body — sparklines of the last game year,
/// active plans with live progress, the draft line, the last verdict.
#[allow(clippy::too_many_arguments)]
fn update_stats_panel(
    show: Res<crate::plans::ShowStats>,
    hist: Res<crate::plans::History>,
    plans: Res<crate::plans::Plans>,
    draft: Res<crate::plans::PlanDraft>,
    flow: Res<crate::economy::FlowState>,
    refs: Res<UiRefs>,
    mut nodes: Query<&mut Node>,
    mut texts: Query<&mut Text>,
    mut tick: Local<u32>,
) {
    // Cheap change gate: redraw at most ~1 Hz worth of frames.
    *tick = tick.wrapping_add(1);
    if *tick % 30 != 0 && !show.is_changed() {
        return;
    }
    let Ok(mut node) = nodes.get_mut(refs.spanel) else {
        return;
    };
    if !show.0 {
        node.display = Display::None;
        return;
    }
    node.display = Display::Flex;
    let Ok(mut t) = texts.get_mut(refs.spanel_label) else {
        return;
    };
    let n = hist.0.len();
    let win = n.min(365);
    let tail = &hist.0[n - win..];
    let line = |name: &str, cur: String, vals: Vec<f32>| -> String {
        format!("{:9} {:>10}  {}", name, cur, crate::plans::sparkline(&vals, 24))
    };
    let mut s = format!("DATOS ({} dias)", win);
    if win > 0 {
        let last = tail.last().unwrap();
        s.push('\n');
        s.push_str(&line(
            "Caja",
            crate::economy::fmt_money(last.treasury as f64),
            tail.iter().map(|x| x.treasury).collect(),
        ));
        s.push('\n');
        s.push_str(&line(
            "Ingreso",
            format!("{}/d", crate::economy::fmt_money(last.income as f64)),
            tail.iter().map(|x| x.income).collect(),
        ));
        s.push('\n');
        s.push_str(&line(
            "Neto",
            format!("{}/d", crate::economy::fmt_money(last.neto as f64)),
            tail.iter().map(|x| x.neto).collect(),
        ));
        s.push('\n');
        s.push_str(&line(
            "Exporta",
            format!("{:.0} t/d", last.delivered),
            tail.iter().map(|x| x.delivered).collect(),
        ));
        s.push('\n');
        s.push_str(&line(
            "Poblacion",
            format!("{:.0}k", last.population / 1000.0),
            tail.iter().map(|x| x.population).collect(),
        ));
        s.push('\n');
        s.push_str(&line(
            "Comida",
            format!("{:.0}%", last.fed * 100.0),
            tail.iter().map(|x| x.fed).collect(),
        ));
    }
    if !plans.active.is_empty() {
        s.push_str("
--- PLANES ---");
        for p in &plans.active {
            let now = p.metric.value(&flow);
            let pct = if p.target > 0.0 { now / p.target * 100.0 } else { 0.0 };
            s.push_str(&format!(
                "
{} — {} de {} ({:.0}%)",
                ascii_safe(&p.name),
                crate::plans::fmt_target(p.metric, now),
                crate::plans::fmt_target(p.metric, p.target),
                pct
            ));
        }
    }
    if let Some(v) = &plans.last_verdict {
        s.push_str(&format!("
{}", ascii_safe(v)));
    }
    s.push_str(&format!(
        "
Borrador: {} x{} en {} ano(s) — Publicar lo lanza",
        draft.metric.label(),
        draft.mult,
        draft.years
    ));
    if t.0 != s {
        t.0 = s;
    }
}

/// M12: the policy panel's status line — literacy, education spend,
/// focus, adopted-tech count.
fn update_policy_panel(
    tech: Res<crate::tech::TechState>,
    policy: Res<crate::market::FoodPolicy>,
    refs: Res<UiRefs>,
    mut texts: Query<&mut Text>,
) {
    if !tech.is_changed() && !policy.is_changed() {
        return;
    }
    if let Ok(mut t) = texts.get_mut(refs.policy_label) {
        let n = tech.adopted.iter().filter(|a| **a).count();
        let s = format!(
            "Alfab {:.0}%  Edu {} (-{}/dia)  Foco {}  Tec {}/6  Comida: {}",
            tech.literacy * 100.0,
            tech.edu.label(),
            crate::economy::fmt_money(tech.edu_cost),
            tech.focus.map(|f| f.label()).unwrap_or("(sin)"),
            n,
            policy.label(),
        );
        if t.0 != s {
            t.0 = s;
        }
    }
}

/// M11: show/refresh the selected-partition panel — its kind, what the
/// kind DOES, and how much of the country's admin drag it carries.
fn update_partition_panel(
    partitions: Res<Partitions>,
    refs: Res<UiRefs>,
    mut nodes: Query<&mut Node>,
    mut texts: Query<&mut Text>,
) {
    if !partitions.is_changed() {
        return;
    }
    let Ok(mut node) = nodes.get_mut(refs.ppanel) else {
        return;
    };
    match partitions.active {
        Some(p) => {
            node.display = Display::Flex;
            if let Ok(mut t) = texts.get_mut(refs.ppanel_label) {
                let def = &partitions.list[p];
                t.0 = format!(
                    "{} - {}
{}",
                    ascii_safe(&def.name),
                    def.kind.label(),
                    def.kind.mods_label()
                );
            }
        }
        None => node.display = Display::None,
    }
}

/// M0.5: mirror the current paint target into the "Objetivo:" chip — the
/// one UI spot that names what Alt+clic picked / what the tool paints.
fn update_target_chip(
    tool: Res<PaintTool>,
    areas: Res<Areas>,
    divisions: Res<Divisions>,
    partitions: Res<Partitions>,
    refs: Res<UiRefs>,
    mut bgs: Query<&mut BackgroundColor>,
    mut texts: Query<&mut Text>,
) {
    let (color, label) = match tool.0 {
        Tool::Division => match divisions.active {
            Some(i) => (
                Some(divisions.list[i].color),
                format!("Division: {}", divisions.list[i].name),
            ),
            None => (None, "Division: (+ Division o Alt+clic)".into()),
        },
        Tool::Partition => match partitions.active {
            Some(i) => (
                Some(partitions.list[i].color),
                format!(
                    "Particion: {} ({})",
                    partitions.list[i].name,
                    partitions.list[i].kind.label()
                ),
            ),
            None => (None, "Particion: (+ Particion o Alt+clic)".into()),
        },
        _ => match areas.active {
            Some(i) => {
                let a = &areas.list[i];
                let extra = a
                    .exploit
                    .map(|e| format!(" [{}]", e.label()))
                    .unwrap_or_default();
                (Some(a.color), format!("Area: {}{}", a.name, extra))
            }
            None => (None, "(ninguno — Alt+clic en el mapa)".into()),
        },
    };
    if let Ok(mut bg) = bgs.get_mut(refs.chip_swatch) {
        let new = match color {
            Some(c) => Color::linear_rgb(c[0], c[1], c[2]),
            None => Color::srgba(0.3, 0.3, 0.3, 0.6),
        };
        if bg.0 != new {
            bg.0 = new;
        }
    }
    if let Ok(mut t) = texts.get_mut(refs.chip_label) {
        let label = ascii_safe(&label);
        if t.0 != label {
            t.0 = label;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn ui_buttons(
    interactions: Query<(&Interaction, &UiTool), (Changed<Interaction>, With<Button>)>,
    mut tool: ResMut<PaintTool>,
    mut areas: ResMut<Areas>,
    mut divisions: ResMut<Divisions>,
    mut partitions: ResMut<Partitions>,
    mut brush: ResMut<BrushSize>,
    mut pending: ResMut<PendingBoundary>,
    mut grid: ResMut<ZoneGrid>,
    suit: Option<Res<crate::suitability::Suitability>>,
    deposits: Res<Deposits>,
    mut status: ResMut<Status>,
    mut guide_mode: ResMut<GuideMode>,
    mut snap: ResMut<SnapMode>,
    econ: (
        ResMut<crate::economy::Treasury>,
        ResMut<crate::economy::Overlays>,
        ResMut<crate::economy::PortUpgrades>,
        ResMut<crate::economy::Maintenance>,
    ),
    natl: (
        ResMut<crate::market::FoodPolicy>,
        ResMut<crate::tech::TechState>,
        ResMut<crate::economy::Ticker>,
        Res<crate::economy::GameClock>,
    ),
    plansets: (
        ResMut<crate::plans::Plans>,
        ResMut<crate::plans::PlanDraft>,
        ResMut<crate::plans::ShowStats>,
        Res<crate::economy::FlowState>,
    ),
) {
    let (mut treasury, mut overlays, mut upgrades, mut maint) = econ;
    let (mut food_policy, mut techst, mut ticker, clock) = natl;
    let (mut plans, mut draft, mut show_stats, flowres) = plansets;
    for (interaction, ui_tool) in &interactions {
        if *interaction != Interaction::Pressed {
            continue;
        }
        match ui_tool {
            UiTool::Stamp(shape) => {
                pending.stamp = Some(*shape);
                pending.pts.clear();
                tool.0 = Tool::Area;
                println!("[URBAN] Sello {:?}: siguiente clic lo coloca (radio {} km)", shape, brush.0);
            }
            UiTool::Wand => {
                pending.wand = true;
                pending.pts.clear();
                tool.0 = Tool::Area;
                say(
                    &mut status,
                    "Varita: clic dentro de una zona que brilla propone su limite (Enter acepta)",
                );
            }
            UiTool::SnapToggle => {
                snap.0 = !snap.0;
                say(
                    &mut status,
                    if snap.0 {
                        "Iman de fronteras: ON — los vertices se clavan al borde exacto"
                    } else {
                        "Iman de fronteras: OFF — dibujo libre"
                    },
                );
            }
            UiTool::Expand => {
                if let Some(i) = areas.active {
                    pending.pts.clear();
                    pending.stamp = None;
                    pending.wand = false;
                    tool.0 = Tool::Area;
                    let msg = format!(
                        "Ampliar {}: dibuja un poligono que la toque — las celdas libres nuevas se suman (Enter cierra, Esc cancela)",
                        areas.list[i].name
                    );
                    say(&mut status, msg);
                } else {
                    say(&mut status, "Elige un area primero (Elegir o Alt+clic)");
                }
            }
            UiTool::Convert(kind) => {
                if let Some(i) = areas.active {
                    convert_area(i, *kind, &mut areas, &mut grid, &mut status);
                }
            }
            UiTool::DoExploit(e) => {
                if let Some(i) = areas.active {
                    develop_area(
                        i,
                        *e,
                        &mut areas,
                        &mut grid,
                        suit.as_deref(),
                        &deposits,
                        &mut treasury,
                        &mut status,
                    );
                }
            }
            UiTool::Tool(t) => {
                if tool.0 != *t {
                    pending.pts.clear();
                }
                tool.0 = *t;
                println!("[URBAN] Herramienta: {:?}", t);
            }
            UiTool::NewArea(kind) => {
                let idx = areas.create(*kind);
                if tool.0 != Tool::Area {
                    pending.pts.clear();
                }
                tool.0 = Tool::Area;
                let msg = if *kind == AreaKind::Puerto {
                    let n = suit.as_ref().map(|s| s.anchors.len()).unwrap_or(0);
                    format!(
                        "Nuevo puerto: {} — dibuja su limite DENTRO de una bahía que BRILLA ({} disponibles); crece como las demás",
                        areas.list[idx].name, n
                    )
                } else {
                    format!(
                        "Nueva area: {} — dibuja su limite (clic vertices, cerrar en el 1o)",
                        areas.list[idx].name
                    )
                };
                say(&mut status, msg);
            }
            UiTool::NewEconomica(e) => {
                // Exploit-first (M0.5): the area is born knowing WHAT it
                // exploits; its acceptance glow lights and carving clips to
                // qualifying cells — overshoot impossible.
                let idx = areas.create(AreaKind::Economica);
                areas.list[idx].exploit = Some(*e);
                areas.list[idx].color = e.color();
                areas.list[idx].name = format!("{} ({})", areas.list[idx].name, e.label());
                if tool.0 != Tool::Area {
                    pending.pts.clear();
                }
                tool.0 = Tool::Area;
                say(
                    &mut status,
                    format!(
                        "Nueva economica de {}: el brillo marca lo que acepta; el limite se recorta solo (V = varita)",
                        e.label()
                    ),
                );
            }
            UiTool::Brush(size) => {
                brush.0 = *size;
                println!("[URBAN] Pincel: {} celda(s)", size);
            }
            UiTool::Guide(mode) => {
                *guide_mode = *mode;
                let msg = match mode {
                    GuideMode::Auto => {
                        "Guia: Auto — brilla el cultivo de la seleccion o del boton Desarrollar"
                            .to_string()
                    }
                    GuideMode::Pin(e) => {
                        format!("Guia: {} — brillan las zonas que lo aceptan", e.label())
                    }
                    GuideMode::Off => "Guias apagadas".to_string(),
                };
                say(&mut status, msg);
            }
            UiTool::CongestionToggle => {
                overlays.congestion = !overlays.congestion;
                say(
                    &mut status,
                    if overlays.congestion {
                        "Congestion: ON — X rojas = celdas de carretera saturadas (construye una paralela)"
                    } else {
                        "Congestion: OFF"
                    },
                );
            }
            UiTool::FlowsToggle => {
                overlays.flows = !overlays.flows;
                say(
                    &mut status,
                    if overlays.flows {
                        "Flujos: ON — todas las rutas del pais, tintadas por carga (azul = obreros)"
                    } else {
                        "Flujos: OFF"
                    },
                );
            }
            UiTool::LoadToggle => {
                overlays.load = !overlays.load;
                say(
                    &mut status,
                    if overlays.load {
                        "Carga: ON — marcas verde->rojo = uso de cada tramo (rojo = al limite)"
                    } else {
                        "Carga: OFF"
                    },
                );
            }
            UiTool::UpgradePort => {
                let target = areas
                    .active
                    .filter(|&i| areas.list[i].kind == AreaKind::Puerto);
                match target {
                    None => say(
                        &mut status,
                        "Elige un Puerto primero (Elegir o Alt+clic) para ampliar su muelle",
                    ),
                    Some(i) => {
                        if treasury.0 < crate::economy::PORT_UPGRADE_COST {
                            say(
                                &mut status,
                                format!(
                                    "Sin fondos: ampliar el muelle cuesta {}",
                                    crate::economy::fmt_money(crate::economy::PORT_UPGRADE_COST)
                                ),
                            );
                        } else {
                            treasury.0 -= crate::economy::PORT_UPGRADE_COST;
                            *upgrades.0.entry(i).or_insert(0) += 1;
                            let cap = crate::economy::port_cap(&upgrades, i);
                            say(
                                &mut status,
                                format!(
                                    "{}: muelle ampliado a {:.0} t/dia (-{})",
                                    areas.list[i].name,
                                    cap,
                                    crate::economy::fmt_money(crate::economy::PORT_UPGRADE_COST)
                                ),
                            );
                        }
                    }
                }
            }
            UiTool::NewDivision => {
                let idx = divisions.list.len();
                let color = division_color(idx);
                divisions.list.push(DivisionDef {
                    name: format!("Division {}", idx + 1),
                    color,
                });
                divisions.active = Some(idx);
                if tool.0 != Tool::Division {
                    pending.pts.clear();
                }
                tool.0 = Tool::Division;
                say(
                    &mut status,
                    format!(
                        "Nueva division {} — dibuja el limite POR ENCIMA del agua: la costa recorta sola",
                        idx + 1
                    ),
                );
            }
            UiTool::StatsToggle => {
                show_stats.0 = !show_stats.0;
                say(
                    &mut status,
                    if show_stats.0 {
                        "Datos: ON — series del ultimo ano y planes activos (el panel construye planes con botones)"
                    } else {
                        "Datos: OFF"
                    },
                );
            }
            UiTool::PlanMetricSet(m) => {
                draft.metric = *m;
                say(
                    &mut status,
                    format!(
                        "Borrador de plan: {} x{} en {} ano(s) — Publicar lo lanza",
                        draft.metric.label(),
                        draft.mult,
                        draft.years
                    ),
                );
            }
            UiTool::PlanMultSet(k) => {
                draft.mult = crate::plans::PLAN_MULTS[*k as usize];
                say(
                    &mut status,
                    format!(
                        "Borrador de plan: {} x{} en {} ano(s)",
                        draft.metric.label(),
                        draft.mult,
                        draft.years
                    ),
                );
            }
            UiTool::PlanYearsSet(y) => {
                draft.years = *y;
                say(
                    &mut status,
                    format!(
                        "Borrador de plan: {} x{} en {} ano(s){}",
                        draft.metric.label(),
                        draft.mult,
                        draft.years,
                        if *y >= 5 { " (quinquenal)" } else { "" }
                    ),
                );
            }
            UiTool::PlanPublish => {
                let msg = crate::plans::publish_plan(
                    &draft,
                    &flowres,
                    &clock,
                    &mut plans,
                    &mut ticker,
                );
                say(&mut status, msg);
            }
            UiTool::EstadoToggle => {
                overlays.estado = !overlays.estado;
                say(
                    &mut status,
                    if overlays.estado {
                        "Estado: ON — marcas amarillo->rojo = desgaste; X oscura = via ROTA"
                    } else {
                        "Estado: OFF"
                    },
                );
            }
            UiTool::MaintSet(m) => {
                *maint = *m;
                say(
                    &mut status,
                    match m {
                        crate::economy::Maintenance::Off => {
                            "Mantenimiento OFF: todo se degrada — las vias quietas duran ~3 anos, las cargadas menos de uno"
                        }
                        crate::economy::Maintenance::Base => {
                            "Mantenimiento BASE: las vias tranquilas aguantan; los corredores cargados se desgastan igual"
                        }
                        crate::economy::Maintenance::Total => {
                            "Mantenimiento TOTAL: las cuadrillas cubren casi todo (y cuestan por celda de via)"
                        }
                    },
                );
            }
            UiTool::FoodPolicySet(p) => {
                *food_policy = *p;
                say(
                    &mut status,
                    match p {
                        crate::market::FoodPolicy::Casa => {
                            "Comida: CASA — las ciudades comen primero, se exporta el sobrante"
                        }
                        crate::market::FoodPolicy::Equilibrio => {
                            "Comida: EQUILIBRIO — mitad reservada a exportar, mitad a la racion"
                        }
                        crate::market::FoodPolicy::Exportar => {
                            "Comida: EXPORTAR — el cupo primero; la racion come lo que queda (el hambre frena obreros y crecimiento)"
                        }
                    },
                );
            }
            UiTool::EduSet(e) => {
                techst.edu = *e;
                say(
                    &mut status,
                    format!(
                        "Educacion {}: alfabetizacion {} (hoy {:.0}%)",
                        e.label(),
                        match e {
                            crate::tech::EduLevel::Off => "decae lentamente",
                            crate::tech::EduLevel::Base => "sube despacio",
                            crate::tech::EduLevel::Fuerte => "sube rapido (campana)",
                        },
                        techst.literacy * 100.0
                    ),
                );
            }
            UiTool::FocusSet(f) => {
                let switching = techst.focus.is_some() && techst.focus != Some(*f);
                techst.focus = Some(*f);
                say(
                    &mut status,
                    format!(
                        "Foco nacional: {} — sus tecnologias llegan 2 anos antes a mitad de precio y sus bienes exportan +10%{}",
                        f.label(),
                        if switching { " (cambiado: el foco anterior pierde su ventaja)" } else { "" }
                    ),
                );
            }
            UiTool::AdoptTech(t) => {
                crate::tech::try_adopt(
                    *t,
                    &mut techst,
                    &clock,
                    &mut treasury,
                    &mut ticker,
                    &mut status,
                );
            }
            UiTool::PartitionKindSet(k) => {
                match partitions.active {
                    None => say(
                        &mut status,
                        "Elige una particion primero (Alt+clic con la herramienta Particion)",
                    ),
                    Some(p) => {
                        partitions.list[p].kind = *k;
                        partitions.list[p].color = partition_color(*k);
                        grid.dirty = true;
                        let msg = format!(
                            "{} ahora es {} — {}",
                            partitions.list[p].name,
                            k.label(),
                            k.mods_label()
                        );
                        say(&mut status, msg);
                    }
                }
            }
            UiTool::NewPartition => {
                let n = partitions.list.len() + 1;
                let idx = partitions
                    .create(PartitionKind::Municipio, format!("Municipio {}", n));
                if tool.0 != Tool::Partition {
                    pending.pts.clear();
                }
                tool.0 = Tool::Partition;
                say(
                    &mut status,
                    format!(
                        "Nueva particion: {} — dibuja el limite POR ENCIMA del agua y la frontera: se recorta solo",
                        partitions.list[idx].name
                    ),
                );
            }
        }
    }
}

// === 2b: convert & develop verbs ================================================

/// Convert the area to another kind: derived zones rewrite and development
/// resets — a cane field converted to city is a plan, not a city.
fn convert_area(
    idx: usize,
    kind: AreaKind,
    areas: &mut Areas,
    grid: &mut ZoneGrid,
    status: &mut Status,
) {
    let old_kind = areas.list[idx].kind;
    if old_kind == kind {
        say(status, format!("{} ya es {:?}", areas.list[idx].name, kind));
        return;
    }
    let id = (idx + 1) as u16;
    let z = kind.derived_zone();
    for i in 0..grid.area.len() {
        if grid.area[i] == id {
            if grid.zones[i] != Zone::Road {
                grid.zones[i] = z;
            }
            grid.developed[i] = false;
        }
    }
    let a = &mut areas.list[idx];
    a.kind = kind;
    a.exploit = None;
    a.color = kind_color(kind);
    grid.dirty = true;
    let msg = format!(
        "{} convertida: {:?} -> {:?} (desarrollo reiniciado)",
        a.name, old_kind, kind
    );
    say(status, msg);
}

/// Assign an exploit to an Económica area — PER CELL (director/08): each
/// cell of the footprint qualifies (or not) on the exploit's own acceptance
/// channel, so "a wood área over half a forest yields half a forest". No
/// wholesale conversion: the single best qualifying cell breaks ground as
/// the seed, and growth fills the rest progressively (tick_sim). Feedback
/// always says how much of the footprint qualifies and why a denial denies.
fn develop_area(
    idx: usize,
    e: Exploit,
    areas: &mut Areas,
    grid: &mut ZoneGrid,
    suit: Option<&crate::suitability::Suitability>,
    deposits: &Deposits,
    treasury: &mut crate::economy::Treasury,
    status: &mut Status,
) {
    let a = &areas.list[idx];
    if a.kind != AreaKind::Economica {
        say(
            status,
            format!("{} es {:?}: solo Economica se desarrolla", a.name, a.kind),
        );
        return;
    }
    let id = (idx + 1) as u16;
    let cells: Vec<usize> = (0..grid.area.len())
        .filter(|&i| grid.area[i] == id)
        .collect();
    if cells.is_empty() {
        say(status, format!("{} no tiene celdas", a.name));
        return;
    }
    let name = a.name.clone();
    // Per-cell qualification on the exploit's own channel; the best cell
    // becomes the instant seed (the mill breaks ground where the data is
    // best). Cantera additionally requires a real deposit anchor inside.
    let mut qualified = 0usize;
    let mut best: Option<(usize, f32)> = None;
    if let Some(s) = suit {
        for &i in &cells {
            let sc = s.score(i % grid.cols, i / grid.cols, e.score());
            if sc >= e.floor() {
                qualified += 1;
                if best.map_or(true, |(_, b)| sc > b) {
                    best = Some((i, sc));
                }
            }
        }
    } else {
        qualified = cells.len();
        best = cells.first().map(|&i| (i, 1.0));
    }
    if let Some(dk) = e.deposit_kind() {
        // M9: mines/wells need a matching deposit within reach of the
        // footprint (canteras kept their suitability-channel gate too).
        let has = cells.iter().any(|&i| {
            let p = Vec2::new(
                X0 + ((i % grid.cols) as f32 + 0.5) * CELL,
                Z0 + ((i / grid.cols) as f32 + 0.5) * CELL,
            );
            deposits.in_reach(dk, p)
        });
        if !has {
            say(
                status,
                format!("{} NO acepta {}: no hay yacimiento al alcance", name, e.label()),
            );
            return;
        }
    }
    if qualified == 0 {
        say(
            status,
            format!(
                "{} NO acepta {}: ninguna celda alcanza el {:.0}% (mira la guia {})",
                name,
                e.label(),
                e.floor() * 100.0,
                e.label()
            ),
        );
        return;
    }
    // M2: breaking ground costs capital (one seed cell; growth charges the
    // rest per cell as it fills).
    if treasury.0 < crate::economy::DEV_COST_PER_CELL {
        say(
            status,
            format!(
                "Sin fondos para desarrollar {} (cuesta {} por celda)",
                name,
                crate::economy::fmt_money(crate::economy::DEV_COST_PER_CELL)
            ),
        );
        return;
    }
    if let Some((i, _)) = best {
        treasury.0 -= crate::economy::DEV_COST_PER_CELL;
        grid.developed[i] = true; // the seed
    }
    let a = &mut areas.list[idx];
    a.exploit = Some(e);
    a.color = e.color();
    grid.dirty = true;
    say(
        status,
        format!(
            "{} desarrolla {}: {}/{} celdas aptas ({:.0} km2) — crecera desde la mejor al conectar",
            name,
            e.label(),
            qualified,
            cells.len(),
            qualified as f32 * CELL * CELL
        ),
    );
}

/// Active tool gets a lighter button; hovering brightens slightly.
fn ui_highlight(
    tool: Res<PaintTool>,
    brush: Res<BrushSize>,
    guide_mode: Res<GuideMode>,
    pending: Res<PendingBoundary>,
    snap: Res<SnapMode>,
    overlays: Res<crate::economy::Overlays>,
    partitions_res: Res<Partitions>,
    food_policy: Res<crate::market::FoodPolicy>,
    techst: Res<crate::tech::TechState>,
    maint_res: Res<crate::economy::Maintenance>,
    draft_res: Res<crate::plans::PlanDraft>,
    show_stats_res: Res<crate::plans::ShowStats>,
    mut hover: ResMut<HoverExploit>,
    mut buttons: Query<(&UiTool, &Interaction, &mut BackgroundColor), With<Button>>,
) {
    // Track which Desarrollar button is hovered (drives the glow preview).
    let hovered = buttons
        .iter()
        .find_map(|(t, i, _)| match (t, i) {
            (UiTool::DoExploit(e), Interaction::Hovered | Interaction::Pressed) => Some(*e),
            _ => None,
        });
    if hover.0 != hovered {
        hover.0 = hovered;
    }
    for (ui_tool, interaction, mut bg) in &mut buttons {
        let (base, active) = match ui_tool {
            UiTool::Tool(t) => (BTN_BG, tool.0 == *t),
            UiTool::NewArea(_) | UiTool::NewEconomica(_) => (BTN_BG_NEWAREA, false),
            // Lit while the Area tool is armed (that IS expand mode when the
            // target already exists).
            UiTool::Expand => (BTN_BG_NEWAREA, tool.0 == Tool::Area),
            UiTool::NewDivision => (BTN_BG_NEWDIV, false),
            UiTool::Brush(size) => (BTN_BG, brush.0 == *size),
            UiTool::Wand => (BTN_BG, pending.wand),
            UiTool::SnapToggle => (BTN_BG, snap.0),
            UiTool::Stamp(_) | UiTool::Convert(_) | UiTool::DoExploit(_) => (BTN_BG, false),
            UiTool::NewPartition => (BTN_BG_NEWDIV, false),
            UiTool::Guide(m) => (BTN_BG, *m == *guide_mode),
            UiTool::CongestionToggle => (BTN_BG, overlays.congestion),
            UiTool::FlowsToggle => (BTN_BG, overlays.flows),
            UiTool::LoadToggle => (BTN_BG, overlays.load),
            UiTool::UpgradePort => (BTN_BG_NEWAREA, false),
            UiTool::PartitionKindSet(k) => (
                BTN_BG,
                partitions_res
                    .active
                    .is_some_and(|p| partitions_res.list[p].kind == *k),
            ),
            UiTool::EstadoToggle => (BTN_BG, overlays.estado),
            UiTool::StatsToggle => (BTN_BG, show_stats_res.0),
            UiTool::PlanMetricSet(m) => (BTN_BG, draft_res.metric == *m),
            UiTool::PlanMultSet(k) => (
                BTN_BG,
                (draft_res.mult - crate::plans::PLAN_MULTS[*k as usize]).abs() < 0.01,
            ),
            UiTool::PlanYearsSet(y) => (BTN_BG, draft_res.years == *y),
            UiTool::PlanPublish => (BTN_BG_NEWAREA, false),
            UiTool::MaintSet(m) => (BTN_BG, *m == *maint_res),
            UiTool::FoodPolicySet(p) => (BTN_BG, *p == *food_policy),
            UiTool::EduSet(e) => (BTN_BG, techst.edu == *e),
            UiTool::FocusSet(f) => (BTN_BG, techst.focus == Some(*f)),
            UiTool::AdoptTech(t) => (BTN_BG, techst.has(*t)),
        };
        let color = if active {
            base.lighter(0.18)
        } else if *interaction == Interaction::Hovered {
            base.lighter(0.08)
        } else {
            base
        };
        *bg = BackgroundColor(color);
    }
}
