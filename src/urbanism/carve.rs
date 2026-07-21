//! Boundary carving: polygons, stamps, wand, political commits, previews (M15.4).

use super::*;
use bevy::window::PrimaryWindow;
use crate::camera::StrategyCamera;

/// A vertex within this distance of a frontier pins to it (needle range).
const SNAP_FRONTIER_KM: f32 = 0.75;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StampShape {
    Cuadrado,
    Estrella,
}

/// Vertices of the boundary being drawn (Tool::Area is now VERTEX PLACEMENT:
/// click to add points, close near the first point or Enter; Esc cancels;
/// right-click removes the last vertex). `stamp` = next click places a
/// preset shape instead (radius = brush size in km).
#[derive(Resource, Default)]
pub struct PendingBoundary {
    pub pts: Vec<Vec2>,
    pub stamp: Option<StampShape>,
    /// M0.5 wand: the next Area-tool click PROPOSES the boundary of the
    /// connected qualifying region under the cursor (assist flagship —
    /// proposes, never does; Enter/close commits like any polygon).
    pub wand: bool,
}

pub(crate) fn stamp_polygon(shape: StampShape, center: Vec2, r: f32) -> Vec<Vec2> {
    match shape {
        StampShape::Cuadrado => vec![
            center + Vec2::new(-r, -r),
            center + Vec2::new(r, -r),
            center + Vec2::new(r, r),
            center + Vec2::new(-r, r),
        ],
        StampShape::Estrella => (0..10)
            .map(|i| {
                let ang = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::TAU / 10.0;
                let rad = if i % 2 == 0 { r } else { r * 0.45 };
                center + Vec2::new(ang.cos(), ang.sin()) * rad
            })
            .collect(),
    }
}

/// M0.5 wand ceiling: beyond this the "region" is a landscape, not an área.
const WAND_MAX_CELLS: usize = 60_000;
/// How far (in cells) the wand searches for a qualifying start cell — a
/// click on a glowing Puerto anchor disc usually lands on WATER; the
/// footprint it proposes is the coast beside it.
const WAND_SNAP_CELLS: i32 = 20;

/// M0.5 assist flagship: flood the connected QUALIFYING region around the
/// clicked cell (the glowing patch) and trace its outer boundary as a
/// polygon PROPOSAL — the player confirms or adjusts (proposes, never
/// does). Shared by Económica exploits and Puerto anchors: "qualifying"
/// is exactly the carve rule, so proposal == what a commit would claim.
pub(crate) fn wand_propose(
    grid: &ZoneGrid,
    suit: Option<&crate::suitability::Suitability>,
    deposits: &Deposits,
    kind: AreaKind,
    exploit: Option<Exploit>,
    c0: usize,
    r0: usize,
) -> Result<Vec<Vec2>, String> {
    let ok = |c: i32, r: i32| -> bool {
        c >= 0
            && r >= 0
            && (c as usize) < grid.cols
            && (r as usize) < grid.rows
            && carve_claims_cell(grid, suit, deposits, kind, exploit, c as usize, r as usize, false)
    };
    // Find a qualifying seed: the click itself, or the nearest qualifying
    // cell in a growing ring (anchor discs glow over the bay's water).
    let (mut sc, mut sr) = (c0 as i32, r0 as i32);
    if !ok(sc, sr) {
        let mut found = false;
        'search: for rad in 1..=WAND_SNAP_CELLS {
            for dr in -rad..=rad {
                for dc in -rad..=rad {
                    if dr.abs().max(dc.abs()) == rad && ok(c0 as i32 + dc, r0 as i32 + dr) {
                        sc = c0 as i32 + dc;
                        sr = r0 as i32 + dr;
                        found = true;
                        break 'search;
                    }
                }
            }
        }
        if !found {
            return Err(
                "La varita no encuentra celdas aptas ahi — clic dentro de una zona que brilla"
                    .into(),
            );
        }
    }
    // Flood the connected qualifying region (4-neighbour, capped).
    let mut region: std::collections::HashSet<(i32, i32)> = Default::default();
    let mut queue = std::collections::VecDeque::from([(sc, sr)]);
    region.insert((sc, sr));
    while let Some((c, r)) = queue.pop_front() {
        for (dc, dr) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
            let q = (c + dc, r + dr);
            if !region.contains(&q) && ok(q.0, q.1) {
                region.insert(q);
                if region.len() > WAND_MAX_CELLS {
                    return Err(
                        "La zona que brilla es enorme — acota una parte con el poligono a mano"
                            .into(),
                    );
                }
                queue.push_back(q);
            }
        }
    }
    // Trace the outer boundary: walk cell edges keeping the region on the
    // right, emitting a vertex at every turn. Start at the top edge of the
    // topmost-leftmost cell (guaranteed boundary).
    let &(mc, mr) = region.iter().min_by_key(|(c, r)| (*r, *c)).unwrap();
    let in_region = |q: (i32, i32)| region.contains(&q);
    // Forward-left / forward-right cells of the corner just reached, per
    // direction (0 right +c, 1 down +r, 2 left, 3 up).
    let flfr = |q: (i32, i32), dir: usize| -> ((i32, i32), (i32, i32)) {
        match dir {
            0 => ((q.0, q.1 - 1), (q.0, q.1)),
            1 => ((q.0, q.1), (q.0 - 1, q.1)),
            2 => ((q.0 - 1, q.1), (q.0 - 1, q.1 - 1)),
            _ => ((q.0 - 1, q.1 - 1), (q.0, q.1 - 1)),
        }
    };
    let step = [(1i32, 0i32), (0, 1), (-1, 0), (0, -1)];
    let start = (mc, mr);
    let mut corner = start;
    let mut dir = 0usize;
    let mut pts: Vec<(i32, i32)> = Vec::new();
    loop {
        let next = (corner.0 + step[dir].0, corner.1 + step[dir].1);
        let (fl, fr) = flfr(next, dir);
        let ndir = if in_region(fl) {
            (dir + 3) % 4 // turn left
        } else if in_region(fr) {
            dir // straight
        } else {
            (dir + 1) % 4 // turn right
        };
        if ndir != dir {
            pts.push(next);
        }
        corner = next;
        dir = ndir;
        if corner == start && dir == 0 {
            break;
        }
        if pts.len() > 200_000 {
            return Err("La varita se perdio trazando el limite (region degenerada)".into());
        }
    }
    // Decimate long contours: commits re-gate per cell, so a coarser
    // polygon stays truthful — it just costs a few edge cells.
    let cap = 400usize;
    let keep = pts.len().div_ceil(cap).max(1);
    let poly: Vec<Vec2> = pts
        .iter()
        .step_by(keep)
        .map(|&(qc, qr)| Vec2::new(X0 + qc as f32 * CELL, Z0 + qr as f32 * CELL))
        .collect();
    if poly.len() < 3 {
        return Err("La varita no pudo proponer un limite util".into());
    }
    Ok(poly)
}

fn point_in_poly(p: Vec2, poly: &[Vec2]) -> bool {
    let mut inside = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[j]);
        if (a.y > p.y) != (b.y > p.y)
            && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x)
        {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// M0.5 frontier snap: nearest point on a snappable border (the cell-edge
/// INTERFACE between two differently-owned cells) to `p`, within
/// SNAP_FRONTIER_KM. Which borders count depends on the polygon tool —
/// coast is a wall for all; Division snaps to division frontiers, Partition
/// to partition+division frontiers, Area to area+partition frontiers. The
/// interface sits on cell edges, so a vertex pinned there splits the two
/// sides exactly when the commit rasterizes on cell centres (the "double
/// border": your side's cells in, the neighbour's out — no sliver, no
/// theft). Cheap: a ±(range+1) cell window around the cursor.
pub(crate) fn snap_to_frontier(grid: &ZoneGrid, p: Vec2, tool: Tool) -> Option<Vec2> {
    let (c0, r0) = grid.cell_at_world(p.x, p.y)?;
    let (cols, rows) = (grid.cols, grid.rows);
    let rad = (SNAP_FRONTIER_KM / CELL).ceil() as i32 + 1;
    // Is the edge between land cells i and j a frontier this tool traces?
    let is_frontier = |i: usize, j: usize| -> bool {
        if grid.water[i] != grid.water[j] {
            return true; // coast — a wall for every tool
        }
        if grid.water[i] || grid.water[j] {
            return false;
        }
        match tool {
            Tool::Division => grid.division[i] != grid.division[j],
            Tool::Partition => {
                grid.partition[i] != grid.partition[j] || grid.division[i] != grid.division[j]
            }
            _ => grid.area[i] != grid.area[j] || grid.partition[i] != grid.partition[j],
        }
    };
    let mut best: Option<(f32, Vec2)> = None;
    let mut consider = |a: Vec2, b: Vec2| {
        let ab = b - a;
        let t = ((p - a).dot(ab) / ab.length_squared().max(1e-9)).clamp(0.0, 1.0);
        let cp = a + ab * t;
        let d = cp.distance(p);
        if d <= SNAP_FRONTIER_KM && best.map_or(true, |(bd, _)| d < bd) {
            best = Some((d, cp));
        }
    };
    for dr in -rad..=rad {
        for dc in -rad..=rad {
            let (c, r) = (c0 as i32 + dc, r0 as i32 + dr);
            if c < 0 || r < 0 || c >= cols as i32 || r >= rows as i32 {
                continue;
            }
            let (c, r) = (c as usize, r as usize);
            let i = r * cols + c;
            // Vertical interface with the east neighbour (x = right cell edge).
            if c + 1 < cols && is_frontier(i, i + 1) {
                let ex = X0 + (c as f32 + 1.0) * CELL;
                let z = Z0 + r as f32 * CELL;
                consider(Vec2::new(ex, z), Vec2::new(ex, z + CELL));
            }
            // Horizontal interface with the south neighbour (z = bottom edge).
            if r + 1 < rows && is_frontier(i, i + cols) {
                let ez = Z0 + (r as f32 + 1.0) * CELL;
                let x = X0 + c as f32 * CELL;
                consider(Vec2::new(x, ez), Vec2::new(x + CELL, ez));
            }
        }
    }
    best.map(|(_, v)| v)
}

/// Rasterize a closed boundary into the ACTIVE area: every cell whose centre
/// lies inside AND passes the placement rules is assigned (undeveloped —
/// growth fills footprints). One undo action for the whole carve.
#[allow(clippy::too_many_arguments)]
pub(crate) fn commit_boundary(
    poly: Vec<Vec2>,
    active: usize,
    areas: &mut Areas,
    grid: &mut ZoneGrid,
    suit: Option<&crate::suitability::Suitability>,
    deposits: &Deposits,
    overridden: bool,
    undo_stack: &mut UndoStack,
    status: &mut Status,
) {
    if poly.len() < 3 {
        return;
    }
    let kind = areas.list[active].kind;
    let exploit = areas.list[active].exploit;
    // Carving with an EXISTING area as target EXPANDS it (Alt+clic picks
    // the target; own cells skip, new free cells join) — report it as
    // such, the old "delimitada" read like a new area every time.
    let expanding = areas.list[active].partition_id != 0
        || areas.list[active].division_id != 0
        || areas.list[active].boundary.is_some();
    let id = (active + 1) as u16;
    let (mut min, mut max) = (poly[0], poly[0]);
    for p in &poly {
        min = min.min(*p);
        max = max.max(*p);
    }
    let c0 = (((min.x - X0) / CELL).floor().max(0.0)) as usize;
    let r0 = (((min.y - Z0) / CELL).floor().max(0.0)) as usize;
    let c1 = ((((max.x - X0) / CELL).ceil()) as usize).min(COLS - 1);
    let r1 = ((((max.y - Z0) / CELL).ceil()) as usize).min(ROWS - 1);
    let mut records = Vec::new();
    let mut painted = 0usize;
    // Exploit-first Económica (M0.5): the best qualifying cell breaks
    // ground as the instant seed; growth fills the rest (director/08).
    let mut best_seed: Option<(usize, f32)> = None;
    for r in r0..=r1 {
        for c in c0..=c1 {
            let centre = Vec2::new(X0 + (c as f32 + 0.5) * CELL, Z0 + (r as f32 + 0.5) * CELL);
            if !point_in_poly(centre, &poly) {
                continue;
            }
            if !carve_claims_cell(grid, suit, deposits, kind, exploit, c, r, overridden) {
                continue;
            }
            let i = r * grid.cols + c;
            records.push(cell_record(grid, i));
            if grid.paint_area(c, r, id, kind) {
                painted += 1;
                if let (Some(e), Some(s)) = (exploit, suit) {
                    let sc = s.score(c, r, e.score());
                    if best_seed.map_or(true, |(_, b)| sc > b) {
                        best_seed = Some((i, sc));
                    }
                }
            } else {
                records.pop();
            }
        }
    }
    if painted > 0 {
        if areas.list[active].division_id == 0 {
            let i = records[0].0;
            areas.list[active].division_id = grid.division[i];
        }
        // Ledger rollup home (director/08): the partition under the first
        // painted cell owns this area until repartitioned.
        if areas.list[active].partition_id == 0 {
            let i = records[0].0;
            areas.list[active].partition_id = grid.partition[i];
        }
        areas.list[active].boundary = Some(poly);
        // Seed the exploit (M0.5 exploit-first): the mill breaks ground on
        // the best soil; tick_sim grows the rest once connected.
        if let Some((i, _)) = best_seed {
            grid.developed[i] = true;
        }
        undo_stack.0.push(UndoAction::Cells(records));
        if undo_stack.0.len() > 32 {
            undo_stack.0.remove(0);
        }
        let msg = match (expanding, exploit) {
            (true, Some(e)) => format!(
                "{} ampliada: +{} celdas aptas para {} ({:.0} km2 nuevas)",
                areas.list[active].name,
                painted,
                e.label(),
                painted as f32 * CELL * CELL
            ),
            (true, None) => format!(
                "{} ampliada: +{} celdas ({:.0} km2 nuevas) — creceran dentro del nuevo limite",
                areas.list[active].name,
                painted,
                painted as f32 * CELL * CELL
            ),
            (false, Some(e)) => format!(
                "{} delimitada: {} celdas aptas para {} ({:.0} km2) — recortada a lo que acepta, crecera al conectarla",
                areas.list[active].name,
                painted,
                e.label(),
                painted as f32 * CELL * CELL
            ),
            (false, None) => format!(
                "{} delimitada: {} celdas ({:.0} km2) — vacía, crecerá dentro del límite al conectarla",
                areas.list[active].name,
                painted,
                painted as f32 * CELL * CELL
            ),
        };
        say(status, msg);
    } else if exploit.is_some() {
        say(
            status,
            "El límite no encierra ninguna celda apta para el cultivo (mira el brillo de la guia)",
        );
    } else {
        say(
            status,
            "El límite no encierra ninguna celda libre (¿agua, carretera u otra área?)",
        );
    }
}

/// A political repaint target: the SAME closed-polygon verb at both
/// altitudes (director/08 — "redrawing is the division verb one level down").
#[derive(Clone, Copy)]
pub(crate) enum PoliticalTarget {
    Division(u16),
    Partition(u16),
}

/// How far (in cells) a leftover sliver may sit from the fresh claim and
/// still be absorbed — covers the 1-3 cell "fine line" a hand-drawn
/// polygon leaves against a wall it almost reached.
const ABSORB_DIST: usize = 3;

/// After a political repaint: absorb THIN leftovers of other units pinched
/// between the fresh claim and a wall — coast, frontier, another unit —
/// that the polygon didn't quite reach ("the tool left a fine line",
/// M0.5 play session). A leftover component is absorbed only when ALL of
/// it lies within ABSORB_DIST of the claim AND it has no same-unit body
/// beyond that reach; chunky remainders never move. Absorbed cells join
/// `records`, so the whole commit stays one undo action.
fn absorb_thin_leftovers(
    grid: &mut ZoneGrid,
    target: PoliticalTarget,
    anchor_div: u16,
    claim: &[usize],
    records: &mut Vec<CellRecord>,
) -> usize {
    use std::collections::{HashMap, HashSet, VecDeque};
    let (cols, rows) = (grid.cols, grid.rows);
    let (tid, is_part) = match target {
        PoliticalTarget::Division(id) => (id, false),
        PoliticalTarget::Partition(id) => (id, true),
    };
    // A cell the absorption may consider: land, not ours, and (for
    // partitions) inside the anchor division — we never absorb across the
    // frontier.
    let value = |g: &ZoneGrid, i: usize| if is_part { g.partition[i] } else { g.division[i] };
    let member = |g: &ZoneGrid, i: usize| -> bool {
        !g.water[i] && value(g, i) != tid && (!is_part || g.division[i] == anchor_div)
    };
    let nb = |i: usize| -> [Option<usize>; 4] {
        let (c, r) = (i % cols, i / cols);
        [
            (c > 0).then(|| i - 1),
            (c + 1 < cols).then(|| i + 1),
            (r > 0).then(|| i - cols),
            (r + 1 < rows).then(|| i + cols),
        ]
    };
    // Depth-limited multi-source BFS from the claim over candidate cells.
    let mut dist: HashMap<usize, usize> = HashMap::new();
    let mut q = VecDeque::new();
    for &i in claim {
        for n in nb(i).into_iter().flatten() {
            if member(grid, n) && !dist.contains_key(&n) {
                dist.insert(n, 1);
                q.push_back(n);
            }
        }
    }
    while let Some(i) = q.pop_front() {
        let d = dist[&i];
        if d >= ABSORB_DIST {
            continue;
        }
        for n in nb(i).into_iter().flatten() {
            if member(grid, n) && !dist.contains_key(&n) {
                dist.insert(n, d + 1);
                q.push_back(n);
            }
        }
    }
    // Component test PER ORIGINAL OWNER: a sliver of unit V is absorbed
    // only if no V-cell of the component connects onward to unreached
    // V-body (a big municipio stays; the strip pinched against the wall
    // doesn't).
    let mut seen: HashSet<usize> = HashSet::new();
    let mut absorbed = 0usize;
    let cells: Vec<usize> = dist.keys().copied().collect();
    for &s in &cells {
        if seen.contains(&s) {
            continue;
        }
        let v = value(grid, s);
        let mut comp = vec![s];
        seen.insert(s);
        let mut open = false;
        let mut k = 0;
        while k < comp.len() {
            let i = comp[k];
            k += 1;
            for n in nb(i).into_iter().flatten() {
                if !member(grid, n) || value(grid, n) != v {
                    continue;
                }
                if dist.contains_key(&n) {
                    if seen.insert(n) {
                        comp.push(n);
                    }
                } else {
                    open = true; // reaches same-unit body beyond the strip
                }
            }
        }
        if open {
            continue;
        }
        for &i in &comp {
            records.push(cell_record(grid, i));
            let (c, r) = (i % cols, i / cols);
            match target {
                PoliticalTarget::Division(_) => grid.paint_division(c, r, tid),
                PoliticalTarget::Partition(_) => grid.paint_partition(c, r, tid),
            }
            absorbed += 1;
        }
    }
    absorbed
}

/// Rasterize a closed boundary into a POLITICAL layer: every LAND cell whose
/// centre lies inside repaints to the target — the coast clips naturally
/// (water never takes political paint). A partition polygon additionally
/// clips at the FRONTIER: only cells of the division under the first vertex
/// flip, so a sloppy loop over the border stays inside your division.
pub(crate) fn commit_political_boundary(
    poly: Vec<Vec2>,
    target: PoliticalTarget,
    name: &str,
    grid: &mut ZoneGrid,
    undo_stack: &mut UndoStack,
    status: &mut Status,
) {
    if poly.len() < 3 {
        return;
    }
    let (mut min, mut max) = (poly[0], poly[0]);
    for p in &poly {
        min = min.min(*p);
        max = max.max(*p);
    }
    let c0 = (((min.x - X0) / CELL).floor().max(0.0)) as usize;
    let r0 = (((min.y - Z0) / CELL).floor().max(0.0)) as usize;
    let c1 = ((((max.x - X0) / CELL).ceil()) as usize).min(COLS - 1);
    let r1 = ((((max.y - Z0) / CELL).ceil()) as usize).min(ROWS - 1);
    let mut inside: Vec<(usize, usize)> = Vec::new();
    for r in r0..=r1 {
        for c in c0..=c1 {
            let centre = Vec2::new(X0 + (c as f32 + 0.5) * CELL, Z0 + (r as f32 + 0.5) * CELL);
            if point_in_poly(centre, &poly) && !grid.water[r * grid.cols + c] {
                inside.push((c, r));
            }
        }
    }
    if inside.is_empty() {
        say(status, "El limite no encierra tierra (¿solo agua?)");
        return;
    }
    let mut records = Vec::new();
    let (mut painted, mut clipped) = (0usize, 0usize);
    let (mut absorbed, mut unparted) = (0usize, 0usize);
    match target {
        PoliticalTarget::Division(id) => {
            for &(c, r) in &inside {
                let i = r * grid.cols + c;
                if grid.division[i] != id {
                    records.push(cell_record(grid, i));
                    grid.paint_division(c, r, id);
                    painted += 1;
                }
            }
            if painted > 0 {
                // Near-miss healing: thin strips of other divisions pinched
                // between the new border and a wall join the claim.
                let claim: Vec<usize> =
                    inside.iter().map(|&(c, r)| r * grid.cols + c).collect();
                absorbed = absorb_thin_leftovers(grid, target, 0, &claim, &mut records);
                // HIERARCHY HOLDS (director/08): a partition never spans two
                // divisions. A flipped cell drops a partition whose body
                // stays outside (bare paper — repartitioning is the verb);
                // a partition fully engulfed travels with its cells.
                let flipped: Vec<usize> = records.iter().map(|rec| rec.0).collect();
                let pids: std::collections::HashSet<u16> = flipped
                    .iter()
                    .map(|&i| grid.partition[i])
                    .filter(|p| *p != 0)
                    .collect();
                if !pids.is_empty() {
                    let mut straddle: std::collections::HashSet<u16> = Default::default();
                    if let Some((ac0, ar0, ac1, ar1)) = grid.active {
                        for r in ar0..=ar1 {
                            for c in ac0..=ac1 {
                                let i = r * grid.cols + c;
                                let p = grid.partition[i];
                                if p != 0 && grid.division[i] != id && pids.contains(&p) {
                                    straddle.insert(p);
                                }
                            }
                        }
                    }
                    for &i in &flipped {
                        if straddle.contains(&grid.partition[i]) {
                            grid.partition[i] = 0;
                            unparted += 1;
                        }
                    }
                    if unparted > 0 {
                        grid.dirty = true;
                    }
                }
            }
        }
        PoliticalTarget::Partition(id) => {
            // Frontier clip: anchor division = the one holding the MAJORITY of
            // the polygon's interior land. The first vertex is unreliable — the
            // snap magnet pins it onto a frontier (division borders are snap
            // targets for the Partition tool), so it can land on the WRONG side
            // and drag the whole partition into the neighbour division (the
            // "looks like Matanzas" bug). Majority = where you actually drew it.
            let mut div_votes: std::collections::HashMap<u16, usize> = Default::default();
            for &(c, r) in &inside {
                let d = grid.division[r * grid.cols + c];
                if d != 0 {
                    *div_votes.entry(d).or_insert(0) += 1;
                }
            }
            let anchor = div_votes
                .iter()
                .max_by_key(|(_, n)| **n)
                .map(|(d, _)| *d)
                .unwrap_or(0);
            for &(c, r) in &inside {
                let i = r * grid.cols + c;
                if grid.division[i] != anchor {
                    clipped += 1;
                    continue;
                }
                if grid.partition[i] != id {
                    records.push(cell_record(grid, i));
                    grid.paint_partition(c, r, id);
                    painted += 1;
                }
            }
            if painted > 0 {
                let claim: Vec<usize> = inside
                    .iter()
                    .map(|&(c, r)| r * grid.cols + c)
                    .filter(|&i| grid.partition[i] == id)
                    .collect();
                absorbed = absorb_thin_leftovers(grid, target, anchor, &claim, &mut records);
            }
        }
    }
    if painted == 0 {
        say(status, "El limite no cambia ninguna celda");
        return;
    }
    undo_stack.0.push(UndoAction::Cells(records));
    if undo_stack.0.len() > 32 {
        undo_stack.0.remove(0);
    }
    let mut extra = String::new();
    if absorbed > 0 {
        extra += &format!(", +{} en rendijas absorbidas contra el muro", absorbed);
    }
    if clipped > 0 {
        extra += &format!(", la frontera recorto {}", clipped);
    }
    if unparted > 0 {
        extra += &format!(
            "; {} celdas quedan sin particion (sus municipios siguen fuera — reparticiona)",
            unparted
        );
    }
    say(
        status,
        format!(
            "{}: {} celdas repintadas ({:.0} km2; la costa recorta sola{})",
            name,
            painted,
            painted as f32 * CELL * CELL,
            extra
        ),
    );
}

/// Caña wants at least this much farmable suitability PER CELL
/// (Exploit::floor — the develop/growth gate under director/08).
pub const FARMABLE_FLOOR: f32 = 0.30;
/// Puerto must sit within anchor radius + this margin (km).
pub const ANCHOR_MARGIN_KM: f32 = 1.5;

/// Would a boundary carve claim this cell? Physical placement rules plus
/// (M0.5) the exploit acceptance clip for exploit-first Económicas: the
/// polygon ∩ acceptance mask — a sloppy circle around the coffee hills
/// yields exactly the coffee cells, overshoot impossible. SHARED by
/// commit_boundary, the ghost preview and the wand so they never disagree.
pub(crate) fn carve_claims_cell(
    grid: &ZoneGrid,
    suit: Option<&crate::suitability::Suitability>,
    deposits: &Deposits,
    kind: AreaKind,
    exploit: Option<Exploit>,
    c: usize,
    r: usize,
    overridden: bool,
) -> bool {
    // Areas build on FREE land only (play session 2026-07-18, Toni: "it
    // should not build above existing roads or areas") — occupied cells
    // clip out of the claim exactly like water/frontier walls do, so
    // overdrawing an existing area or a road stays safe. Erase first if
    // you really want the ground back.
    let i = r * grid.cols + c;
    if grid.area[i] != 0 || grid.zones[i] == Zone::Road {
        return false;
    }
    if !area_rules_ok(grid, suit, c, r, kind, overridden) {
        return false;
    }
    if kind == AreaKind::Economica {
        if let Some(e) = exploit {
            // A DECIDED área (expansion, wand) still clips to its exploit —
            // the shared per-cell rule (score floor + deposit reach).
            // M15.6: a fresh delimit-then-decide área has exploit None and
            // carves on free land alone; the wall moved to develop/growth.
            return exploit_cell_ok(suit, deposits, e, c, r);
        }
    }
    true
}

/// M0.5 ghost preview: the ACTUAL claim of the open polygon — cells that
/// survive water/rules/frontier/exploit clipping (`claim`) and cells the
/// polygon covers but that are OCCUPIED by another area or a road
/// (`overwrite`, rendered warning-red: "won't build here" — carves clip
/// at occupied ground since 2026-07-18). Recomputed per vertex placement,
/// not per mouse move.
#[derive(Resource, Default)]
pub struct BoundaryPreview {
    pub claim: Vec<usize>,
    pub overwrite: Vec<usize>,
    pub color: [f32; 3],
}

/// Full per-kind placement rule. `can_paint_area` covers the physical
/// floor (land, coast); Puerto additionally anchors to harbor sites.
/// Urbana/Económica carve FREE on land — for Económica the exploit gate is
/// PER CELL at develop/growth time (director/08), so the boundary can be
/// generous without lying. Override key bypasses everything except land.
pub(crate) fn area_rules_ok(
    grid: &ZoneGrid,
    suit: Option<&crate::suitability::Suitability>,
    c: usize,
    r: usize,
    kind: AreaKind,
    overridden: bool,
) -> bool {
    if !grid.can_paint_area(c, r, kind) {
        return false;
    }
    if overridden {
        return true;
    }
    match (kind, suit) {
        (AreaKind::Puerto, Some(s)) => {
            let p = Vec2::new(X0 + (c as f32 + 0.5) * CELL, Z0 + (r as f32 + 0.5) * CELL);
            s.anchors
                .iter()
                .any(|a| a.world.distance(p) <= a.radius_km + ANCHOR_MARGIN_KM)
        }
        _ => true,
    }
}


/// Enter commits the pending boundary (for whichever polygon tool is live —
/// area, division or partition), Escape abandons it.
#[allow(clippy::too_many_arguments)]
pub(crate) fn boundary_keys(
    keys: Res<ButtonInput<KeyCode>>,
    tool: Res<PaintTool>,
    mut pending: ResMut<PendingBoundary>,
    mut areas: ResMut<Areas>,
    divisions: Res<Divisions>,
    partitions: Res<Partitions>,
    mut grid: ResMut<ZoneGrid>,
    mut undo_stack: ResMut<UndoStack>,
    suit: Option<Res<crate::suitability::Suitability>>,
    deposits: Res<Deposits>,
    mut status: ResMut<Status>,
) {
    if keys.just_pressed(KeyCode::Escape) {
        pending.pts.clear();
        pending.stamp = None;
        pending.wand = false;
        return;
    }
    if keys.just_pressed(KeyCode::Enter) && pending.pts.len() >= 3 {
        let poly = std::mem::take(&mut pending.pts);
        match tool.0 {
            Tool::Area => {
                if let Some(active) = areas.active {
                    let overridden =
                        keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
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
                }
            }
            Tool::Division => {
                if let Some(a) = divisions.active {
                    let name = divisions.list[a].name.clone();
                    commit_political_boundary(
                        poly,
                        PoliticalTarget::Division((a + 1) as u16),
                        &name,
                        &mut grid,
                        &mut undo_stack,
                        &mut status,
                    );
                }
            }
            Tool::Partition => {
                if let Some(a) = partitions.active {
                    let name = partitions.list[a].name.clone();
                    commit_political_boundary(
                        poly,
                        PoliticalTarget::Partition((a + 1) as u16),
                        &name,
                        &mut grid,
                        &mut undo_stack,
                        &mut status,
                    );
                }
            }
            _ => {}
        }
    }
}

/// Ink preview of the boundary being drawn: lines between placed vertices,
/// a live segment to the cursor, and a closing hint back to the start.
pub(crate) fn draw_boundary_preview(
    pending: Res<PendingBoundary>,
    grid: Res<ZoneGrid>,
    tool: Res<PaintTool>,
    snap: Res<SnapMode>,
    net: Res<RoadNetwork>,
    windows: Query<&Window, With<PrimaryWindow>>,
    cam_q: Query<(&Camera, &GlobalTransform), With<StrategyCamera>>,
    mut gizmos: Gizmos,
) {
    if !grid.ready {
        return;
    }
    let lift = |p: Vec2| Vec3::new(p.x, terrain_height_at(&grid, p.x, p.y) + 0.12, p.y);
    // ROAD ghost: while the stroke is being dragged, show its smoothed path so
    // you see the road before releasing (roads commit on release, not Enter).
    if matches!(tool.0, Tool::Road | Tool::Rail) && net.stroke.len() >= 2 {
        let sm = chaikin(&net.stroke, 2);
        let road_ink = Color::srgb(0.95, 0.82, 0.30);
        for w in sm.windows(2) {
            gizmos.line(lift(w[0]) + Vec3::Y * 0.05, lift(w[1]) + Vec3::Y * 0.05, road_ink);
        }
    }
    let is_poly = matches!(tool.0, Tool::Area | Tool::Division | Tool::Partition);
    // Below is the polygon preview; run even with no vertices so the pin marker
    // shows where the FIRST click lands (a polygon tool must be active).
    if pending.pts.is_empty() && !is_poly {
        return;
    }
    let ink = Color::srgb(0.16, 0.22, 0.35);
    for w in pending.pts.windows(2) {
        gizmos.line(lift(w[0]), lift(w[1]), ink);
    }
    let cursor = cam_q
        .single()
        .ok()
        .and_then(|(camera, gtf)| cursor_terrain_point(&grid, &windows, camera, gtf));
    if let Some(cp) = cursor {
        let raw = Vec2::new(cp.x, cp.z);
        // Preview the SAME pin the click will place: snapped to the frontier
        // when the magnet is on and a border is in needle range.
        let snapped = (snap.0 && is_poly)
            .then(|| snap_to_frontier(&grid, raw, tool.0))
            .flatten();
        let q = snapped.unwrap_or(raw);
        if let Some(last) = pending.pts.last() {
            gizmos.line(lift(*last), lift(q), ink.with_alpha(0.6));
            if pending.pts.len() >= 3 {
                gizmos.line(lift(q), lift(pending.pts[0]), ink.with_alpha(0.25));
            }
        }
        // The "pin point": a bright needle + crosshair exactly on the
        // frontier the vertex will clavar to (nothing when free-drawing).
        if let Some(sp) = snapped {
            let pin = Color::srgb(1.0, 0.82, 0.15);
            let s = 0.22;
            gizmos.line(lift(sp + Vec2::new(-s, 0.0)), lift(sp + Vec2::new(s, 0.0)), pin);
            gizmos.line(lift(sp + Vec2::new(0.0, -s)), lift(sp + Vec2::new(0.0, s)), pin);
            let base = lift(sp);
            gizmos.line(base, base + Vec3::Y * 0.6, pin);
        }
    }
    for p in &pending.pts {
        let c = lift(*p);
        gizmos.line(c - Vec3::Y * 0.06, c + Vec3::Y * 0.2, ink);
    }
}

/// M0.5: recompute the ghost preview of the OPEN polygon's actual claim.
/// For AREAS the live cursor is appended as a provisional closing vertex, so
/// the fill forms as you move — you SEE the claim before pressing Enter. A
/// signature (vertices + target + quantized cursor) gates the work; divisions/
/// partitions stay per-vertex (their claims are huge — no per-move recompute).
#[allow(clippy::too_many_arguments)]
pub(crate) fn update_boundary_preview(
    pending: Res<PendingBoundary>,
    tool: Res<PaintTool>,
    areas: Res<Areas>,
    divisions: Res<Divisions>,
    partitions: Res<Partitions>,
    keys: Res<ButtonInput<KeyCode>>,
    suit: Option<Res<crate::suitability::Suitability>>,
    deposits: Res<Deposits>,
    windows: Query<&Window, With<PrimaryWindow>>,
    cam_q: Query<(&Camera, &GlobalTransform), With<StrategyCamera>>,
    mut grid: ResMut<ZoneGrid>,
    mut preview: ResMut<BoundaryPreview>,
    flow: Res<crate::economy::FlowState>,
    market: Res<crate::market::WorldMarket>,
    mut status: ResMut<Status>,
    mut sig: Local<u64>,
) {
    use std::hash::{Hash, Hasher};
    if !grid.ready {
        return;
    }
    let overridden = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    // AREA live ghost: the cursor is a provisional closing vertex so the fill
    // tracks the mouse. Quantized to ~0.25 km so it recomputes per cell, not
    // per pixel. Only for Tool::Area (small bbox) — never div/partition.
    let cursor = (tool.0 == Tool::Area)
        .then(|| {
            cam_q
                .single()
                .ok()
                .and_then(|(cam, gtf)| cursor_terrain_point(&grid, &windows, cam, gtf))
                .map(|p| Vec2::new(p.x, p.z))
        })
        .flatten();
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for p in &pending.pts {
        p.x.to_bits().hash(&mut h);
        p.y.to_bits().hash(&mut h);
    }
    if let Some(cur) = cursor {
        ((cur.x / CELL) as i32).hash(&mut h);
        ((cur.y / CELL) as i32).hash(&mut h);
    }
    std::mem::discriminant(&tool.0).hash(&mut h);
    areas.active.hash(&mut h);
    partitions.active.hash(&mut h);
    divisions.active.hash(&mut h);
    overridden.hash(&mut h);
    let s = h.finish();
    if s == *sig {
        return;
    }
    *sig = s;
    let had = !preview.claim.is_empty() || !preview.overwrite.is_empty();
    preview.claim.clear();
    preview.overwrite.clear();
    // The effective polygon: for areas, placed vertices + the cursor (so 2
    // placed + cursor already previews a triangle before the 3rd click).
    let mut eff = pending.pts.clone();
    if let Some(cur) = cursor {
        if eff.len() >= 2 && eff.last().map_or(true, |l| l.distance(cur) > 0.05) {
            eff.push(cur);
        }
    }
    let poly = &eff;
    if poly.len() >= 3 {
        let (mut min, mut max) = (poly[0], poly[0]);
        for p in poly {
            min = min.min(*p);
            max = max.max(*p);
        }
        let c0 = (((min.x - X0) / CELL).floor().max(0.0)) as usize;
        let r0 = (((min.y - Z0) / CELL).floor().max(0.0)) as usize;
        let c1 = ((((max.x - X0) / CELL).ceil()) as usize).min(COLS - 1);
        let r1 = ((((max.y - Z0) / CELL).ceil()) as usize).min(ROWS - 1);
        let inside = |c: usize, r: usize| {
            point_in_poly(
                Vec2::new(X0 + (c as f32 + 0.5) * CELL, Z0 + (r as f32 + 0.5) * CELL),
                poly,
            )
        };
        match tool.0 {
            Tool::Area => {
                if let Some(active) = areas.active {
                    let def = &areas.list[active];
                    let (kind, exploit) = (def.kind, def.exploit);
                    let id = (active + 1) as u16;
                    preview.color = def.color;
                    for r in r0..=r1 {
                        for c in c0..=c1 {
                            if !inside(c, r) {
                                continue;
                            }
                            let i = r * grid.cols + c;
                            // Occupied ground (another area / a road) clips
                            // out of the claim — show it red so the clip is
                            // never a surprise. Own cells just skip.
                            if (grid.area[i] != 0 && grid.area[i] != id)
                                || grid.zones[i] == Zone::Road
                            {
                                preview.overwrite.push(i);
                            } else if grid.area[i] == 0
                                && carve_claims_cell(
                                    &grid,
                                    suit.as_deref(),
                                    &deposits,
                                    kind,
                                    exploit,
                                    c,
                                    r,
                                    overridden,
                                )
                            {
                                preview.claim.push(i);
                            }
                        }
                    }
                }
            }
            Tool::Division => {
                if let Some(a) = divisions.active {
                    preview.color = divisions.list[a].color;
                    let id = (a + 1) as u16;
                    for r in r0..=r1 {
                        for c in c0..=c1 {
                            let i = r * grid.cols + c;
                            if inside(c, r) && !grid.water[i] && grid.division[i] != id {
                                preview.claim.push(i);
                            }
                        }
                    }
                }
            }
            Tool::Partition => {
                if let Some(a) = partitions.active {
                    preview.color = partitions.list[a].color;
                    let id = (a + 1) as u16;
                    // Frontier clip, same MAJORITY anchor as the commit (a
                    // snapped first vertex can sit on the wrong division).
                    let mut div_votes: std::collections::HashMap<u16, usize> = Default::default();
                    for r in r0..=r1 {
                        for c in c0..=c1 {
                            let i = r * grid.cols + c;
                            if inside(c, r) && !grid.water[i] {
                                let d = grid.division[i];
                                if d != 0 {
                                    *div_votes.entry(d).or_insert(0) += 1;
                                }
                            }
                        }
                    }
                    let anchor = div_votes
                        .iter()
                        .max_by_key(|(_, n)| **n)
                        .map(|(d, _)| *d)
                        .unwrap_or(0);
                    for r in r0..=r1 {
                        for c in c0..=c1 {
                            let i = r * grid.cols + c;
                            if inside(c, r)
                                && !grid.water[i]
                                && grid.partition[i] != id
                                && (anchor == 0 || grid.division[i] == anchor)
                            {
                                preview.claim.push(i);
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
    // M8: carve-time profit projection — the warn half of "the game never
    // says no". While an area polygon is open, the status line prices the
    // CURRENT claim: tons at today's world price minus the B2 wage bill,
    // plus the development capital, quota-aware. Recomputes only when the
    // claim does (the signature guard above).
    if tool.0 == Tool::Area && !preview.claim.is_empty() {
        if let Some(def) = areas.active.and_then(|a| areas.list.get(a)) {
            let n = preview.claim.len();
            let dev = n as f64 * crate::economy::DEV_COST_PER_CELL;
            let dev_s = crate::economy::fmt_money(dev);
            let msg = match (def.kind, def.exploit) {
                (AreaKind::Economica, Some(e)) => {
                    let tons: f32 = preview
                        .claim
                        .iter()
                        .map(|&i| {
                            suit.as_deref()
                                .map(|s| s.score(i % grid.cols, i / grid.cols, e.score()))
                                .unwrap_or(1.0)
                        })
                        .sum();
                    let mi = crate::market::Good::from_exploit(e).idx();
                    let quota_rem =
                        (market.export_caps()[mi] - flow.market_sold[mi]).max(0.0);
                    let sellable = tons.min(quota_rem);
                    let venta =
                        sellable as f64 * market.sell(crate::market::Good::from_exploit(e));
                    let salarios =
                        n as f64 * crate::economy::JOBS_ECONOMICA as f64 * crate::market::WAGE_DAY;
                    let bal = venta - salarios;
                    let mut m = format!(
                        "Proyectado {}: {} celdas, {:.0} t/dia -> {}/dia (venta {} - salarios {}; desarrollo {})",
                        e.label(),
                        n,
                        tons,
                        crate::economy::fmt_money(bal),
                        crate::economy::fmt_money(venta),
                        crate::economy::fmt_money(salarios),
                        dev_s
                    );
                    if sellable < tons - 0.5 {
                        m.push_str(&format!(
                            " — CUPO: solo {:.0} t con comprador",
                            sellable
                        ));
                    }
                    m
                }
                // M15.6 step 0: an undecided Económica projects its SIZE;
                // the profit numbers arrive with the menu choice (Elegir).
                (AreaKind::Economica, None) => format!(
                    "Proyectado: {} celdas ({:.0} km2) — al cerrar, Elegir abre el menu de usos con lo que este suelo acepta",
                    n,
                    n as f32 * CELL * CELL
                ),
                (AreaKind::Urbana, _) => format!(
                    "Proyectado: {} celdas — casas para {:.0} (desarrollo {}; se llenan con migracion)",
                    n,
                    n as f32 * crate::economy::POP_PER_CELL,
                    dev_s
                ),
                (AreaKind::Puerto, _) => format!(
                    "Proyectado: {} celdas de muelle (desarrollo {}; capacidad {:.0} t/dia al operar)",
                    n,
                    dev_s,
                    crate::economy::PORT_CAP_BASE
                ),
            };
            if !msg.is_empty() {
                status.0 = msg; // live pricing, no terminal spam (M1 pattern)
            }
        }
    }
    if had || !preview.claim.is_empty() || !preview.overwrite.is_empty() {
        grid.dirty = true;
    }
}
