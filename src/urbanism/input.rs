//! Tools, brush, snap mode, and the paint_zones mouse verb (M15.4).

use super::*;
use bevy::window::PrimaryWindow;
use crate::camera::{MouseCamState, StrategyCamera};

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

pub(crate) fn select_tool(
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
pub(crate) fn cycle_brush(keys: Res<ButtonInput<KeyCode>>, mut brush: ResMut<BrushSize>) {
    if keys.just_pressed(KeyCode::KeyB) {
        let i = BRUSH_SIZES.iter().position(|s| *s == brush.0).unwrap_or(0);
        brush.0 = BRUSH_SIZES[(i + 1) % BRUSH_SIZES.len()];
        println!("[URBAN] Pincel: {} celda(s)", brush.0);
    }
}

/// F toggles the frontier "pin point" magnet (M0.5).
pub(crate) fn toggle_snap(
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
pub(crate) fn paint_zones(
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
        Res<GuideMode>,
        Res<PanelDrag>,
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
    let (mut tool, brush, mut divisions, cam_state, deposits, guide_mode, panel_drag) = ctx;
    if !grid.ready {
        return;
    }
    // A panel drag that wandered off its panel onto the map must not paint.
    if panel_drag.active.is_some() {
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
                // M15.6 step 0: an undecided Económica has no exploit — the
                // wand floods on the Guia PIN instead (pin Madera, wand the
                // forest, decide Madera after). The flood needs SOME channel
                // or free-land floods to the 60k cap.
                let wand_exploit = def.exploit.or(match *guide_mode {
                    GuideMode::Pin(e) => Some(e),
                    _ => None,
                });
                if def.kind == AreaKind::Economica && wand_exploit.is_none() {
                    say(
                        &mut status,
                        "Varita sin canal: fija una Guia (Pin) o decide primero que extrae el area (Elegir > menu)",
                    );
                    return;
                }
                match wand_propose(&grid, suit.as_deref(), &deposits, def.kind, wand_exploit, c, r) {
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
pub(crate) fn finish_paint_stroke(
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
