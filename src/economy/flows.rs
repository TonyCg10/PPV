//! The flow solve: lattice Dijkstra, routes, congestion, econ test (M15.4).

use super::*;
use bevy::prelude::*;
use std::collections::BinaryHeap;

use crate::market::{
    chain, FoodPolicy, Good, MillOutput, WorldMarket, FEED_PER_TON,
    MILL_IN_PER_CELL, NGOODS, RATION_SHARE, WAGE_DAY,
};
use crate::routing::CostField;
use crate::urbanism::{
    chaikin, AreaKind, Areas, Exploit,
    RoadNetwork, Zone, ZoneGrid, CELL, X0, Z0,
};

// === TUNING (all M2-M5 balance lives here) =====================================

/// Production of one developed Económica cell, tons per game day.
pub(crate) const TONS_PER_CELL: f32 = 1.0;
/// REAL capacity of one road cell, tons per game day. Flow above it queues
/// (curtailed) — congestion on the one road to a port caps exports.
pub(crate) const CAP_PER_CELL: f32 = 250.0;
/// Congestion penalty on saturated cells for re-route passes.
pub(crate) const CONGESTION_PENALTY: f32 = 30.0;
/// Assignment passes (1 = cheapest paths, 2-3 = overflow finds parallels).
pub(crate) const FLOW_PASSES: usize = 3;
/// Wall-seconds between flow solves (income reuses the cached solve between
/// them — the solve is a few Dijkstras over the lattice and the crate runs
/// at opt-level 0 in dev; solving every frame stalled the calendar).
pub(crate) const SOLVE_EVERY_S: f32 = 0.75;

/// Market slot per exploit (world-demand accounting, Good::idx order).
fn exploit_idx(e: Exploit) -> usize {
    Good::from_exploit(e).idx()
}

/// What a route carries.
#[derive(Clone, Copy, PartialEq)]
pub enum Cargo {
    Goods(Exploit),
    /// Commuting workers (M5) — capacity-tons are workers × WORKER_TONS.
    Workers,
    /// M15.5: construction materials (áridos/tablones) hauling to an obra.
    /// Distinct so trucks/overlays tint it and export accounting ignores it.
    Materials(Good),
}

/// One solved flow on the lattice.
pub struct FlowRoute {
    /// Source AreaDef index (field for goods, town for workers).
    pub area: usize,
    /// Destination AreaDef index (port for goods, worksite for workers).
    pub dest: Option<usize>,
    pub cargo: Cargo,
    /// World polyline (cell centres, source -> destination).
    pub pts: Vec<Vec2>,
    /// Cumulative arc length per point (km) — trucks sample this.
    pub cum: Vec<f32>,
    /// Capacity-tons on the road (workers × WORKER_TONS for commutes).
    pub tons: f32,
    /// Terrain-weighted length (km-equivalents) — fuel burns on this.
    pub wkm: f32,
}

impl FlowRoute {
    /// Commute headcount (0 for goods routes) — panel/overlay feedback.
    pub fn workers(&self) -> f32 {
        match self.cargo {
            Cargo::Workers => self.tons / WORKER_TONS,
            Cargo::Goods(_) | Cargo::Materials(_) => 0.0,
        }
    }
}

/// Last flow solve + per-day economics (the cache income accrues from).
#[derive(Resource, Default)]
pub struct FlowState {
    pub routes: Vec<FlowRoute>,
    pub produced: f32,
    pub delivered: f32,
    /// $ per game day at the last solve.
    pub income: f64,
    pub congested: usize,
    /// World positions of the saturated cells — the chip's CONGESTION word,
    /// drawn on the map (red pulsing marks) so it points somewhere.
    pub congested_cells: Vec<Vec2>,
    /// Per-area t/day: what it made and what actually reached a port —
    /// the select panel answers "y mi caña, sale?" from these.
    pub produced_by: Vec<f32>,
    pub exported_by: Vec<f32>,
    /// M5 per-area labor: population (Urbana), job demand and assignment
    /// (Económica/Puerto) — the panel's "Empleo X/Y".
    pub pop_by: Vec<f32>,
    pub demand_by: Vec<f32>,
    pub assigned_by: Vec<f32>,
    pub population: f32,
    /// National job fulfillment 0..1 (1.0 when there is no demand).
    pub employment: f32,
    /// M5.5 housing capacity per area (developed Urbana cells × POP_PER_CELL).
    pub housing_by: Vec<f32>,
    /// Unfilled jobs within commute, attributed to the nearest town —
    /// immigration pull.
    pub pull_by: Vec<f32>,
    /// Mean suitability of an área's developed exploit cells (wall 3 —
    /// tons per cell per day before the labor scale).
    pub yield_avg_by: Vec<f32>,
    /// t/day the world REFUSED because the good's quota filled (wall 2) —
    /// "sin comprador", distinct from "sin ruta".
    pub unsold_by: Vec<f32>,
    /// M8: t/day blocked because the destination DOCKS were full — "muelle
    /// lleno", distinct from both of the above (the fix is an upgrade).
    pub portfull_by: Vec<f32>,
    /// M8: per-port throughput ledger (Puerto areas only): capacity and
    /// what exports used of it. Imports (day_tick) consume the leftover.
    pub port_cap_by: Vec<f32>,
    pub port_used_by: Vec<f32>,
    /// M7: tons landed per port TODAY by the import orders (written by
    /// day_tick after the solve, per game day).
    pub import_by: Vec<f32>,
    /// Any port ran out of throughput during assignment.
    pub ports_full: bool,
    /// Per-good market ledger of the last solve: sold vs the world cap
    /// (Good::idx order, NGOODS wide since M9).
    pub market_sold: [f32; NGOODS],
    pub market_cap: [f32; NGOODS],
    /// M8 "Carga" overlay: lattice cells above 25% utilization, with their
    /// load fraction (0.25..1+), capped for the gizmo budget.
    pub load_cells: Vec<(Vec2, f32)>,
    /// M9 mills: input received / output produced per mill area, and the
    /// refinería tons flowing into the national fuel reserve.
    pub mill_in_by: Vec<f32>,
    pub mill_out_by: Vec<f32>,
    pub refined: f32,
    /// M10 food: urban ration demand per town (t/day), internal fed ratio
    /// (imports top it up in day_tick), national totals, and the
    /// informational clearing price (B3 seed).
    pub food_demand_by: Vec<f32>,
    pub fed_by: Vec<f32>,
    pub food_demand: f32,
    pub food_supplied: f32,
    pub food_imported: f32,
    pub clearing_food: f64,
    /// M10: the day's wage bill (charged by day_tick — B2 made real).
    pub wages: f64,
    /// M11: the day's admin drag. M15.9: now the whole burocracia bill —
    /// per-partition offices (content-scaled, mismatch-priced) + the
    /// divisions' fixed institutional costs (gov_cost).
    pub admin: f64,
    /// M15.9 per-partition ledgers (the panel's carga + why-line):
    /// daily office bill, weighted effective mismatch, and developed
    /// cells by CONTENT_CLASSES order.
    pub part_admin_by: Vec<f32>,
    pub part_mismatch_by: Vec<f32>,
    pub part_class_by: Vec<[u32; 4]>,
    /// M15.9: developed cells per división id (index 0 unused).
    pub div_dev_by: Vec<u32>,
    /// M15.9: the divisions' institutional bill (part of `admin`).
    pub gov_cost: f64,
    /// What the import orders actually SPENT today (chip's Gastos line —
    /// the food bill was invisible and read as a frozen treasury).
    pub spend_food: f64,
    pub spend_fuel: f64,
    /// M15.6: the day's imported construction materials bill (obras).
    pub spend_obras: f64,
    /// M15: every network cell (grid index) with its load fraction at the
    /// last solve — the wear pass and the Estado overlay walk this.
    pub net_cells: Vec<(u32, f32)>,
    pub maint_cost: f64,
    /// t of fuel the day's flows burn (M4).
    pub fuel_burn: f32,
    /// A working dock existed at the last solve (tankers need one).
    pub has_dock: bool,
    /// Centroid of each port's developed cells — the "reach a port" glow
    /// aims the hypothetical corridor at the nearest one.
    pub dock_centroids: Vec<(usize, Vec2)>,
    pub(crate) last_solve: f32,
    /// Road-network fingerprint of the last solve (cut/built -> resolve).
    pub(crate) paths_seen: usize,
}
/// PPV_ECON_TEST=cut — the M3 done-when, headless: on game day 6 sever
/// every road stroke around the first GOODS flow's source island; a rural
/// source must strand next tick. A source sharing its island with a port
/// keeps shipping through abstract streets (reported, expected).
pub(crate) fn econ_test_cut(
    clock: Res<GameClock>,
    mut done: Local<bool>,
    mut net: ResMut<RoadNetwork>,
    mut grid: ResMut<ZoneGrid>,
    areas: Res<Areas>,
    flow: Res<FlowState>,
) {
    if *done || clock.day < 6 || std::env::var("PPV_ECON_TEST").as_deref() != Ok("cut") {
        return;
    }
    let Some(first_goods) = flow
        .routes
        .iter()
        .find(|r| matches!(r.cargo, Cargo::Goods(_)))
    else {
        return; // no goods flows solved yet — retry until they exist
    };
    *done = true;
    // Sever ALL access to the source's contiguous AREA-ISLAND (areas have
    // abstract internal streets, so a field glued to a city ships through
    // it — to isolate the source the whole island must lose its roads):
    // flood area cells from the source area, cut strokes in its bbox + 1 km.
    let target = (first_goods.area + 1) as u16;
    let cols = grid.cols;
    let mut stack: Vec<usize> = Vec::new();
    let mut seen: std::collections::HashSet<usize> = Default::default();
    if let Some((bc0, br0, bc1, br1)) = grid.active {
        for r in br0..=br1 {
            for c in bc0..=bc1 {
                let i = r * cols + c;
                if grid.area[i] == target && seen.insert(i) {
                    stack.push(i);
                }
            }
        }
    }
    let (mut min, mut max) = (Vec2::MAX, Vec2::MIN);
    let mut island_port = false;
    while let Some(i) = stack.pop() {
        if seen.len() > 50_000 {
            println!("[ECON] TEST corte: isla demasiado conectada, no se puede aislar");
            return;
        }
        let (c, r) = (i % cols, i / cols);
        let p = Vec2::new(X0 + (c as f32 + 0.5) * CELL, Z0 + (r as f32 + 0.5) * CELL);
        min = min.min(p);
        max = max.max(p);
        if grid.developed[i]
            && grid.area[i].checked_sub(1).is_some_and(|d| {
                areas
                    .list
                    .get(d as usize)
                    .is_some_and(|a| a.kind == AreaKind::Puerto)
            })
        {
            island_port = true;
        }
        for (nc, nr) in grid.neighbors4(c, r) {
            let j = nr * cols + nc;
            // Island = contiguous AREA cells (area id covers roads inside
            // fields too). Bare road cells are excluded — they're what the
            // cut removes, not what it must engulf.
            if grid.area[j] != 0 && seen.insert(j) {
                stack.push(j);
            }
        }
    }
    if island_port {
        // Abstract streets: a source AREA-CONTIGUOUS with a working port
        // ships without any player road — cutting strokes cannot isolate
        // it, and that is CORRECT (Toni 2026-07-17). The cut still runs to
        // show the re-solve; expect the route to shift, not to die.
        println!(
            "[ECON] TEST corte: la fuente comparte isla urbana con un puerto — no aislable cortando carreteras (correcto: calles abstractas)"
        );
    }
    let (min, max) = (min - Vec2::splat(1.0), max + Vec2::splat(1.0));
    let gate = first_goods.pts.first().copied().unwrap_or(Vec2::ZERO);
    let near = |path: &Vec<Vec2>| {
        path.iter()
            .any(|p| p.x >= min.x && p.x <= max.x && p.y >= min.y && p.y <= max.y)
    };
    let mut removed = Vec::new();
    let mut k = 0;
    while k < net.paths.len() {
        if near(&net.paths[k]) {
            removed.push(net.paths.remove(k));
            net.classes.remove(k);
        } else {
            k += 1;
        }
    }
    for path in &removed {
        for w in path.windows(2) {
            let seg = w[1] - w[0];
            let steps = (seg.length() / 0.1).ceil().max(1.0) as usize;
            for s in 0..=steps {
                let q = w[0] + seg * (s as f32 / steps as f32);
                if let Some((c, r)) = grid.cell_at_world(q.x, q.y) {
                    let i = r * grid.cols + c;
                    grid.unmark_road(i, &areas);
                }
            }
        }
    }
    net.rebuild = true;
    net.dirty = true;
    grid.dirty = true;
    println!(
        "[ECON] TEST corte: {} tramo(s) junto a la fuente ({:.0},{:.0}) eliminados el dia {}",
        removed.len(),
        gate.x,
        gate.y,
        clock.day
    );
}

// === THE FLOW SOLVE (M3 goods + M5 labor + M4 burn) ============================

struct MinHeapEntry {
    d: f32,
    i: u32,
}
impl PartialEq for MinHeapEntry {
    fn eq(&self, o: &Self) -> bool {
        self.d == o.d
    }
}
impl Eq for MinHeapEntry {}
impl PartialOrd for MinHeapEntry {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for MinHeapEntry {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        o.d.total_cmp(&self.d)
    }
}

/// Multi-seed Dijkstra over the lattice. `seeds` = (node, tag); the tag
/// (e.g. which town the labor came from) propagates with the wavefront.
/// `nbr` is the precomputed neighbor table (u32::MAX-terminated) — hashmap
/// lookups in this loop were the frame stall.
fn lattice_dijkstra(
    nn: usize,
    seeds: &[(u32, u32)],
    cell_cost: &dyn Fn(u32) -> f32,
    nbr: &[[u32; 4]],
) -> (Vec<f32>, Vec<u32>, Vec<u32>) {
    let mut dist = vec![f32::INFINITY; nn];
    let mut parent = vec![u32::MAX; nn];
    let mut origin = vec![u32::MAX; nn];
    let mut heap = BinaryHeap::new();
    for &(n, tag) in seeds {
        dist[n as usize] = 0.0;
        origin[n as usize] = tag;
        heap.push(MinHeapEntry { d: 0.0, i: n });
    }
    while let Some(MinHeapEntry { d, i }) = heap.pop() {
        if d > dist[i as usize] {
            continue;
        }
        let ci = cell_cost(i);
        for &m in &nbr[i as usize] {
            if m == u32::MAX {
                break;
            }
            let nd = d + CELL * 0.5 * (ci + cell_cost(m));
            if nd < dist[m as usize] {
                dist[m as usize] = nd;
                parent[m as usize] = i;
                origin[m as usize] = origin[i as usize];
                heap.push(MinHeapEntry { d: nd, i: m });
            }
        }
    }
    (dist, parent, origin)
}

/// Build a route's display data from a lattice path.
fn route_geometry(path: &[u32], cells: &[usize], cols: usize) -> (Vec<Vec2>, Vec<f32>) {
    let pts: Vec<Vec2> = path
        .iter()
        .map(|&n| {
            let i = cells[n as usize];
            Vec2::new(
                X0 + ((i % cols) as f32 + 0.5) * CELL,
                Z0 + ((i / cols) as f32 + 0.5) * CELL,
            )
        })
        .collect();
    let pts = chaikin(&pts, 1);
    let mut cum = Vec::with_capacity(pts.len());
    let mut s = 0.0f32;
    for (k, p) in pts.iter().enumerate() {
        if k > 0 {
            s += p.distance(pts[k - 1]);
        }
        cum.push(s);
    }
    (pts, cum)
}

/// The daily solve: labor commutes first (fulfillment scales production),
/// then goods to the docks, both sharing per-cell capacity; fuel factor
/// throttles every delivery (M4). M5.5: labor supply comes from the
/// Population STOCK, goods sell against per-good world caps, and a cell
/// yields its suitability score. See module docs for shape.
#[allow(clippy::too_many_arguments)]
pub(crate) fn solve_flows(
    grid: &ZoneGrid,
    areas: &Areas,
    field: &CostField,
    suit: Option<&crate::suitability::Suitability>,
    fuel_factor: f32,
    // M15.6 debt-lite: labor-supply multiplier (austerity morale, 1.0 normal).
    morale: f32,
    day: u32,
    market: &WorldMarket,
    upgrades: &PortUpgrades,
    policy: FoodPolicy,
    partitions: &crate::urbanism::Partitions,
    divisions: &crate::urbanism::Divisions,
    tech: &crate::tech::TechState,
    obras: &mut Obras,
    flow: &mut FlowState,
    pop: &mut Population,
) {
    let t_solve = std::time::Instant::now();
    // PPV_CAP overrides the per-cell capacity (congestion testing).
    let cap: f32 = std::env::var("PPV_CAP")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(CAP_PER_CELL);
    let (prev_del, prev_inc) = (flow.delivered, flow.income);
    let na = areas.list.len();
    flow.routes.clear();
    flow.produced = 0.0;
    flow.delivered = 0.0;
    flow.income = 0.0;
    flow.congested = 0;
    flow.congested_cells.clear();
    flow.fuel_burn = 0.0;
    flow.produced_by = vec![0.0; na];
    flow.exported_by = vec![0.0; na];
    flow.pop_by = vec![0.0; na];
    flow.demand_by = vec![0.0; na];
    flow.assigned_by = vec![0.0; na];
    flow.population = 0.0;
    flow.employment = 1.0;
    flow.housing_by = vec![0.0; na];
    flow.pull_by = vec![0.0; na];
    flow.yield_avg_by = vec![0.0; na];
    flow.unsold_by = vec![0.0; na];
    flow.portfull_by = vec![0.0; na];
    flow.port_cap_by = vec![0.0; na];
    flow.port_used_by = vec![0.0; na];
    flow.ports_full = false;
    flow.market_cap = market.export_caps();
    flow.market_sold = [0.0; NGOODS];
    flow.load_cells.clear();
    flow.mill_in_by = vec![0.0; na];
    flow.mill_out_by = vec![0.0; na];
    flow.refined = 0.0;
    flow.food_demand_by = vec![0.0; na];
    flow.fed_by = vec![0.0; na];
    flow.food_demand = 0.0;
    flow.food_supplied = 0.0;
    flow.wages = 0.0;
    flow.admin = 0.0;
    flow.part_admin_by = vec![0.0; partitions.list.len()];
    flow.part_mismatch_by = vec![1.0; partitions.list.len()];
    flow.part_class_by = vec![[0u32; 4]; partitions.list.len()];
    flow.div_dev_by = vec![0; divisions.list.len() + 1];
    flow.gov_cost = 0.0;
    flow.has_dock = false;
    flow.dock_centroids.clear();
    let Some((bc0, br0, bc1, br1)) = grid.active else {
        return;
    };
    let cols = grid.cols;

    // -- Lattice: EVERY non-empty cell (abstract internal streets — see
    //    module docs). Interiors pay terrain cost; roads pay 0.3.
    let mut node_of: std::collections::HashMap<usize, u32> = Default::default();
    let mut cells: Vec<usize> = Vec::new();
    for r in br0..=br1 {
        for c in bc0..=bc1 {
            let i = r * cols + c;
            if grid.zones[i] != Zone::Empty {
                node_of.insert(i, cells.len() as u32);
                cells.push(i);
            }
        }
    }
    if cells.is_empty() {
        return;
    }
    let nn = cells.len();

    // -- Area census: developed counts, entry nodes (own cells), dock sinks.
    const GATE_R: i32 = 2;
    let mut is_dock = vec![false; nn];
    let mut entries: Vec<Vec<u32>> = vec![Vec::new(); na];
    let mut developed_cells = vec![0usize; na];
    // Wall 3: a cell yields its own suitability score, not a flat ton —
    // marginal land pays marginally; the guide glow is a value map.
    let mut yield_sum = vec![0.0f32; na];
    let mut dock_sum: std::collections::HashMap<usize, (Vec2, u32)> = Default::default();
    for r in br0..=br1 {
        for c in bc0..=bc1 {
            let i = r * cols + c;
            let id = grid.area[i];
            if id == 0 {
                continue;
            }
            let ai = id as usize - 1;
            let Some(def) = areas.list.get(ai) else { continue };
            if grid.developed[i] {
                developed_cells[ai] += 1;
                // M15.9 burocracia: the cell's CONTENT CLASS meets its
                // partition's specialization contract. Class counts feed
                // the office pricing after the loop; a badly mismatched
                // cell also produces less (the output penalty).
                let class = match def.kind {
                    AreaKind::Urbana => crate::urbanism::ContentClass::Urban,
                    AreaKind::Puerto => crate::urbanism::ContentClass::Port,
                    AreaKind::Economica => {
                        if def.exploit.is_some_and(|e| e.is_mill()) {
                            crate::urbanism::ContentClass::Industry
                        } else {
                            crate::urbanism::ContentClass::Agro
                        }
                    }
                };
                let class_idx = crate::urbanism::CONTENT_CLASSES
                    .iter()
                    .position(|k| *k == class)
                    .unwrap();
                let pi = grid.partition[i] as usize;
                let mut m_eff = 1.0f32;
                if pi > 0 && pi <= partitions.list.len() {
                    flow.part_class_by[pi - 1][class_idx] += 1;
                    let p = &partitions.list[pi - 1];
                    m_eff = cell_mismatch(p.kind, p.reinforced, class);
                } else {
                    // Unpartitioned ground: the old flat drag, no contract.
                    flow.admin += ADMIN_PER_CELL;
                }
                let d = grid.division[i] as usize;
                if d > 0 && d < flow.div_dev_by.len() {
                    flow.div_dev_by[d] += 1;
                }
                let pk = crate::urbanism::cell_partition_kind(grid, partitions, i);
                if def.kind == AreaKind::Economica {
                    if let Some(e) = def.exploit {
                        // Mills don't harvest — their capacity is cells, not soil.
                        if !e.is_mill() {
                            let mut m = pk.map(|k| k.output_mult()).unwrap_or(1.0);
                            // M15.9: an overloaded office administers badly.
                            if m_eff >= OUTPUT_MISMATCH_AT {
                                m *= OUTPUT_MISMATCH_MULT;
                            }
                            let s0 = suit.map(|s| s.score(c, r, e.score())).unwrap_or(1.0);
                            // M12: Riego/Fertilizantes move the yield curve.
                            yield_sum[ai] += tech.yield_score(e, s0) * m;
                        }
                    }
                }
                if def.kind == AreaKind::Puerto {
                    if let Some(&n) = node_of.get(&i) {
                        is_dock[n as usize] = true;
                    }
                    let e = dock_sum.entry(ai).or_insert((Vec2::ZERO, 0));
                    e.0 += Vec2::new(X0 + (c as f32 + 0.5) * CELL, Z0 + (r as f32 + 0.5) * CELL);
                    e.1 += 1;
                }
            }
            if let Some(&n) = node_of.get(&i) {
                entries[ai].push(n);
            }
        }
    }
    flow.dock_centroids = dock_sum
        .into_iter()
        .map(|(ai, (sum, cnt))| (ai, sum / cnt as f32))
        .collect();
    // M15.9: price the political layers. Every OFFICE bills through THE
    // pricing function (partition_admin — panels and the headless probe
    // use the same one); every INSTITUTION with developed content pays a
    // whole provincial government, the empty ones a nominal registry.
    for (pi, p) in partitions.list.iter().enumerate() {
        let (cost, mm) = partition_admin(p.kind, p.reinforced, flow.part_class_by[pi]);
        flow.part_admin_by[pi] = cost as f32;
        flow.part_mismatch_by[pi] = mm;
        flow.admin += cost;
    }
    for d in 1..flow.div_dev_by.len() {
        flow.gov_cost += if flow.div_dev_by[d] > 0 {
            GOV_DIV_DAY
        } else {
            GOV_DIV_EMPTY_DAY
        };
    }
    flow.admin += flow.gov_cost;
    // M8: explicit port throughput — only WORKING ports (developed dock
    // cells) have capacity; exports fill it first, imports take the rest.
    for &(ai, _) in &flow.dock_centroids {
        // M12: Contenedores multiply every dock.
        flow.port_cap_by[ai] = port_cap(upgrades, ai) * tech.port_cap_mult();
    }
    // Quay-gate forgiveness: road cells near a developed dock sink too.
    for (n, &i) in cells.iter().enumerate() {
        if grid.zones[i] != Zone::Road || is_dock[n] {
            continue;
        }
        let (c, r) = ((i % cols) as i32, (i / cols) as i32);
        'scan: for dr in -GATE_R..=GATE_R {
            for dc in -GATE_R..=GATE_R {
                let (nc, nr) = (c + dc, r + dr);
                if nc < 0 || nr < 0 || nc >= cols as i32 || nr >= grid.rows as i32 {
                    continue;
                }
                let j = nr as usize * cols + nc as usize;
                let port = grid.area[j].checked_sub(1).is_some_and(|d| {
                    grid.developed[j]
                        && areas
                            .list
                            .get(d as usize)
                            .is_some_and(|a| a.kind == AreaKind::Puerto)
                });
                if port {
                    is_dock[n] = true;
                    break 'scan;
                }
            }
        }
    }
    flow.has_dock = is_dock.iter().any(|s| *s);

    // Neighbor table + per-node base cost, computed ONCE per solve.
    let mut nbr = vec![[u32::MAX; 4]; nn];
    for (n, &i) in cells.iter().enumerate() {
        let (c, r) = (i % cols, i / cols);
        let mut k = 0;
        for (nc, nr) in grid.neighbors4(c, r) {
            if let Some(&m) = node_of.get(&(nr * cols + nc)) {
                nbr[n][k] = m;
                k += 1;
            }
        }
    }
    // M15.5: an en-obra way is a dirt track — it routes, but pays TERRAIN
    // cost (no road/rail discount) and BASE capacity (no rail 8x) until the
    // materials pave it. field.mult is the raw terrain multiplier (x8 fixed).
    let eff: Vec<f32> = cells
        .iter()
        .map(|&i| {
            if obras.building(i) {
                field.mult[i] as f32 / 8.0
            } else {
                field.effective(grid, i)
            }
        })
        .collect();
    // M14: per-NODE capacity — rail cells carry RAIL_CAP_MULT x the road
    // cap (the whole point of paying 5x to build them). M15.5: not until laid.
    let capn: Vec<f32> = cells
        .iter()
        .map(|&i| if grid.rail[i] && !obras.building(i) { cap * RAIL_CAP_MULT } else { cap })
        .collect();
    let mut load = vec![0.0f32; nn];

    // === M5 LABOR: towns supply workers, worksites demand them =============
    // M5.5 wall 1: the workforce comes from the Population STOCK, not from
    // paint. The first solve IS the census: start-state cities begin nearly
    // full, everything painted later starts empty.
    if pop.housed.len() < na {
        pop.housed.resize(na, 0.0);
    }
    if pop.fed_prev.len() < na {
        pop.fed_prev.resize(na, 1.0);
    }
    if !pop.init {
        let mut urb = 0.0f64;
        for ai in 0..na {
            if areas.list[ai].kind == AreaKind::Urbana {
                pop.housed[ai] = developed_cells[ai] as f32 * POP_PER_CELL * START_OCCUPANCY;
                urb += pop.housed[ai] as f64;
            }
        }
        pop.rural = urb * RURAL_RATIO as f64;
        pop.init = true;
        println!(
            "[POB] censo inicial: {:.0} en ciudades + {:.0} en el campo = {:.0}",
            urb,
            pop.rural,
            urb + pop.rural
        );
    }
    let mut supply = vec![0.0f32; na];
    for ai in 0..na {
        match areas.list[ai].kind {
            AreaKind::Urbana => {
                flow.housing_by[ai] = developed_cells[ai] as f32 * POP_PER_CELL;
                // Erased homes strand nobody — they leave for the campo.
                if pop.housed[ai] > flow.housing_by[ai] {
                    pop.rural += (pop.housed[ai] - flow.housing_by[ai]) as f64;
                    pop.housed[ai] = flow.housing_by[ai];
                }
                let people = pop.housed[ai];
                flow.pop_by[ai] = people;
                flow.population += people;
                // M10: a hungry town sends weaker crews (0.5 floor — the
                // ration shortfall slows the country, never stops it).
                let hunger = 0.5 + 0.5 * pop.fed_prev.get(ai).copied().unwrap_or(1.0);
                // M15.6: austerity morale scales the whole workforce.
                supply[ai] = people * WORKFORCE_SHARE * hunger * morale;
            }
            AreaKind::Economica if areas.list[ai].exploit.is_some() => {
                let e = areas.list[ai].exploit.unwrap();
                let jobs = if e.is_mill() { JOBS_MILL } else { JOBS_ECONOMICA };
                // M12: Mecanizacion frees field labor.
                flow.demand_by[ai] = developed_cells[ai] as f32 * jobs * tech.jobs_mult(e);
            }
            AreaKind::Puerto => {
                flow.demand_by[ai] = developed_cells[ai] as f32 * JOBS_PUERTO;
            }
            _ => {}
        }
    }
    let mut demand_rem = flow.demand_by.clone();
    // 4 passes (was 2): each pass adds at most ONE commute route per
    // worksite, so a huge field could starve at 2 routes while workers
    // and parallel roads existed — congestion penalties reroute passes
    // 2+ exactly like goods (play session 2026-07-18, "empleo 19%").
    for pass in 0..4 {
        // Reseed each pass from towns that still have workers — a dry town
        // hands the wavefront to the next one.
        let seeds: Vec<(u32, u32)> = (0..na)
            .filter(|&ai| supply[ai] > 0.5)
            .flat_map(|ai| entries[ai].iter().map(move |&n| (n, ai as u32)))
            .collect();
        if seeds.is_empty() || demand_rem.iter().all(|&d| d <= 0.5) {
            break;
        }
        let cell_cost = |n: u32| -> f32 {
            let base = eff[n as usize];
            if pass > 0 && load[n as usize] >= capn[n as usize] {
                base * CONGESTION_PENALTY
            } else {
                base
            }
        };
        let (dist, parent, origin) = lattice_dijkstra(nn, &seeds, &cell_cost, &nbr);
        let best_entry = |ai: usize| -> Option<u32> {
            entries[ai]
                .iter()
                .copied()
                .filter(|&n| dist[n as usize] <= COMMUTE_WKM)
                .min_by(|a, b| dist[*a as usize].total_cmp(&dist[*b as usize]))
        };
        let mut order: Vec<usize> = (0..na)
            .filter(|&ai| demand_rem[ai] > 0.5 && !entries[ai].is_empty())
            .collect();
        order.sort_by(|&a, &b| {
            let da = best_entry(a).map(|n| dist[n as usize]).unwrap_or(f32::INFINITY);
            let db = best_entry(b).map(|n| dist[n as usize]).unwrap_or(f32::INFINITY);
            da.total_cmp(&db)
        });
        let mut progress = false;
        for ai in order {
            let Some(entry) = best_entry(ai) else { continue };
            let town = origin[entry as usize] as usize;
            // Walk worksite -> town along the parent chain.
            let mut path = vec![entry];
            let mut n = entry;
            while parent[n as usize] != u32::MAX {
                n = parent[n as usize];
                path.push(n);
            }
            let residual_workers = path
                .iter()
                .map(|&n| (capn[n as usize] - load[n as usize]) / WORKER_TONS)
                .fold(f32::INFINITY, f32::min);
            let workers = demand_rem[ai]
                .min(supply[town])
                .min(residual_workers.max(0.0))
                * fuel_factor;
            if workers <= 0.5 {
                continue;
            }
            for &n in &path {
                load[n as usize] += workers * WORKER_TONS;
            }
            demand_rem[ai] -= workers;
            supply[town] -= workers;
            flow.assigned_by[ai] += workers;
            path.reverse(); // trucks ride town -> worksite
            let (pts, cum) = route_geometry(&path, &cells, cols);
            flow.routes.push(FlowRoute {
                area: town,
                dest: Some(ai),
                cargo: Cargo::Workers,
                pts,
                cum,
                tons: workers * WORKER_TONS,
                wkm: dist[entry as usize],
            });
            progress = true;
        }
        if !progress {
            break;
        }
    }
    // National headcount includes the countryside reservoir.
    flow.population += pop.rural as f32;
    // M5.5: leftover demand within commute of SOME town = that town's
    // migration PULL (one extra Dijkstra seeded from every town with homes,
    // so empty new towns attract too — they had no workers to seed the
    // labor pass).
    if demand_rem.iter().any(|&d| d > 0.5) {
        let seeds: Vec<(u32, u32)> = (0..na)
            .filter(|&ai| areas.list[ai].kind == AreaKind::Urbana && developed_cells[ai] > 0)
            .flat_map(|ai| entries[ai].iter().map(move |&n| (n, ai as u32)))
            .collect();
        if !seeds.is_empty() {
            let cell_cost = |n: u32| eff[n as usize];
            let (dist, _, origin) = lattice_dijkstra(nn, &seeds, &cell_cost, &nbr);
            for ai in 0..na {
                if demand_rem[ai] <= 0.5 {
                    continue;
                }
                let best = entries[ai]
                    .iter()
                    .copied()
                    .filter(|&n| dist[n as usize] <= COMMUTE_WKM)
                    .min_by(|a, b| dist[*a as usize].total_cmp(&dist[*b as usize]));
                if let Some(n) = best {
                    flow.pull_by[origin[n as usize] as usize] += demand_rem[ai];
                }
            }
        }
    }
    let total_demand: f32 = flow.demand_by.iter().sum();
    if total_demand > 0.5 {
        flow.employment = flow.assigned_by.iter().sum::<f32>() / total_demand;
    }
    // M10: the wage bill is REAL now (B2) — day_tick charges it daily.
    flow.wages = flow.assigned_by.iter().sum::<f32>() as f64 * WAGE_DAY;
    let fulfill = |ai: usize| -> f32 {
        if flow.demand_by[ai] > 0.5 {
            (flow.assigned_by[ai] / flow.demand_by[ai]).min(1.0)
        } else {
            1.0
        }
    };

    // === M3 GOODS: fields -> docks, production scaled by fulfillment =======
    // M5.5 wall 3: tons = Σ suitability of the developed cells, not a count.
    for ai in 0..na {
        if areas.list[ai].kind == AreaKind::Economica && areas.list[ai].exploit.is_some() {
            let scale = OUT_FLOOR + (1.0 - OUT_FLOOR) * fulfill(ai);
            flow.produced_by[ai] = yield_sum[ai] * TONS_PER_CELL * scale;
            if developed_cells[ai] > 0 {
                flow.yield_avg_by[ai] = yield_sum[ai] / developed_cells[ai] as f32;
            }
        }
    }
    flow.produced = flow.produced_by.iter().sum();
    static NET_ONCE: std::sync::Once = std::sync::Once::new();
    NET_ONCE.call_once(|| {
        println!(
            "[ECON] red: {} celdas ({} de rail), {} muelles, {} fuentes con acceso, produce {:.0} t/dia, pob {:.0}",
            nn,
            capn.iter().filter(|&&c| c > cap).count(),
            is_dock.iter().filter(|s| **s).count(),
            entries
                .iter()
                .enumerate()
                .filter(|(ai, e)| !e.is_empty() && flow.produced_by[*ai] > 0.0)
                .count(),
            flow.produced,
            flow.population
        );
    });
    let mut remaining = flow.produced_by.clone();

    // === M10 FOOD: cultivos feed the cities BEFORE anything exports ========
    // Urban ration demand = housed x RATION_SHARE pop-days (the state food
    // program margin; the rest of eating stays abstract — module docs).
    let mut food_rem = vec![0.0f32; na];
    for ai in 0..na {
        if areas.list[ai].kind == AreaKind::Urbana && pop.housed[ai] > 0.5 {
            flow.food_demand_by[ai] = pop.housed[ai] * RATION_SHARE / FEED_PER_TON;
            food_rem[ai] = flow.food_demand_by[ai];
        }
    }
    flow.food_demand = flow.food_demand_by.iter().sum();
    // Allocation policy v1: the export channel RESERVES a slice of the
    // harvest before the cities eat — never all of it (degrade rule).
    let reserve = match policy {
        FoodPolicy::Casa => 0.0,
        FoodPolicy::Equilibrio => 0.5,
        FoodPolicy::Exportar => 0.85,
    };
    let mut food_avail: Vec<f32> = (0..na)
        .map(|ai| {
            if areas.list[ai].exploit == Some(Exploit::Cultivos) {
                remaining[ai] * (1.0 - reserve)
            } else {
                0.0
            }
        })
        .collect();
    if food_avail.iter().any(|&t| t > 0.05) && food_rem.iter().any(|&d| d > 0.05) {
        for pass in 0..2 {
            let seeds: Vec<(u32, u32)> = (0..na)
                .filter(|&ai| food_rem[ai] > 0.05)
                .flat_map(|ai| entries[ai].iter().map(move |&n| (n, ai as u32)))
                .collect();
            if seeds.is_empty() || food_avail.iter().all(|&t| t <= 0.05) {
                break;
            }
            let cell_cost = |n: u32| -> f32 {
                let base = eff[n as usize];
                if pass > 0 && load[n as usize] >= capn[n as usize] {
                    base * CONGESTION_PENALTY
                } else {
                    base
                }
            };
            let (dist, parent, origin) = lattice_dijkstra(nn, &seeds, &cell_cost, &nbr);
            let best_entry = |ai: usize| -> Option<u32> {
                entries[ai]
                    .iter()
                    .copied()
                    .filter(|&n| dist[n as usize].is_finite())
                    .min_by(|a, b| dist[*a as usize].total_cmp(&dist[*b as usize]))
            };
            let mut order: Vec<usize> = (0..na)
                .filter(|&ai| food_avail[ai] > 0.05 && !entries[ai].is_empty())
                .collect();
            order.sort_by(|&a, &b| {
                let da = best_entry(a).map(|n| dist[n as usize]).unwrap_or(f32::INFINITY);
                let db = best_entry(b).map(|n| dist[n as usize]).unwrap_or(f32::INFINITY);
                da.total_cmp(&db)
            });
            let mut progress = false;
            for ai in order {
                let Some(entry) = best_entry(ai) else { continue };
                let town = origin[entry as usize] as usize;
                let mut path = vec![entry];
                let mut n2 = entry;
                while parent[n2 as usize] != u32::MAX {
                    n2 = parent[n2 as usize];
                    path.push(n2);
                }
                let residual = path
                    .iter()
                    .map(|&n| capn[n as usize] - load[n as usize])
                    .fold(f32::INFINITY, f32::min);
                let tons = food_avail[ai]
                    .min(food_rem[town])
                    .min(residual.max(0.0))
                    * fuel_factor;
                if tons <= 0.05 {
                    continue;
                }
                for &n in &path {
                    load[n as usize] += tons;
                }
                food_avail[ai] -= tons;
                remaining[ai] -= tons;
                food_rem[town] -= tons;
                flow.food_supplied += tons;
                path.reverse(); // trucks ride field -> town
                let (pts, cum) = route_geometry(&path, &cells, cols);
                flow.routes.push(FlowRoute {
                    area: ai,
                    dest: Some(town),
                    cargo: Cargo::Goods(Exploit::Cultivos),
                    pts,
                    cum,
                    tons,
                    wkm: dist[entry as usize],
                });
                progress = true;
            }
            if !progress {
                break;
            }
        }
    }
    for ai in 0..na {
        if flow.food_demand_by[ai] > 0.001 {
            flow.fed_by[ai] = 1.0 - food_rem[ai] / flow.food_demand_by[ai];
        }
    }

    // === M9 MILLS: raw goods route to their mill before raw export =========
    // The processing premium makes the mill the better buyer; leftovers
    // (no mill, mill full, mill unreachable) export raw as before.
    let mut mill_cap_rem: Vec<f32> = (0..na)
        .map(|ai| {
            if areas.list[ai].kind == AreaKind::Economica
                && areas.list[ai].exploit.is_some_and(|e| e.is_mill())
            {
                developed_cells[ai] as f32 * MILL_IN_PER_CELL
            } else {
                0.0
            }
        })
        .collect();
    for mill_e in [Exploit::Central, Exploit::Aserradero, Exploit::Refineria] {
        let ch = chain(mill_e).unwrap();
        let any_src = (0..na).any(|ai| {
            remaining[ai] > 0.05
                && areas.list[ai]
                    .exploit
                    .is_some_and(|e| !e.is_mill() && Good::from_exploit(e) == ch.input)
        });
        let any_mill = (0..na)
            .any(|ai| areas.list[ai].exploit == Some(mill_e) && mill_cap_rem[ai] > 0.5);
        if !any_src || !any_mill {
            continue;
        }
        for pass in 0..2 {
            let seeds: Vec<(u32, u32)> = (0..na)
                .filter(|&ai| areas.list[ai].exploit == Some(mill_e) && mill_cap_rem[ai] > 0.5)
                .flat_map(|ai| entries[ai].iter().map(move |&n| (n, ai as u32)))
                .collect();
            if seeds.is_empty() {
                break;
            }
            let cell_cost = |n: u32| -> f32 {
                let base = eff[n as usize];
                if pass > 0 && load[n as usize] >= capn[n as usize] {
                    base * CONGESTION_PENALTY
                } else {
                    base
                }
            };
            let (dist, parent, origin) = lattice_dijkstra(nn, &seeds, &cell_cost, &nbr);
            let best_entry = |ai: usize| -> Option<u32> {
                entries[ai]
                    .iter()
                    .copied()
                    .filter(|&n| dist[n as usize].is_finite())
                    .min_by(|a, b| dist[*a as usize].total_cmp(&dist[*b as usize]))
            };
            let mut order: Vec<usize> = (0..na)
                .filter(|&ai| {
                    remaining[ai] > 0.05
                        && areas.list[ai]
                            .exploit
                            .is_some_and(|e| !e.is_mill() && Good::from_exploit(e) == ch.input)
                        && !entries[ai].is_empty()
                })
                .collect();
            order.sort_by(|&a, &b| {
                let da = best_entry(a).map(|n| dist[n as usize]).unwrap_or(f32::INFINITY);
                let db = best_entry(b).map(|n| dist[n as usize]).unwrap_or(f32::INFINITY);
                da.total_cmp(&db)
            });
            let mut progress = false;
            for ai in order {
                let Some(entry) = best_entry(ai) else { continue };
                let mill = origin[entry as usize] as usize;
                let mut path = vec![entry];
                let mut n2 = entry;
                while parent[n2 as usize] != u32::MAX {
                    n2 = parent[n2 as usize];
                    path.push(n2);
                }
                let residual = path
                    .iter()
                    .map(|&n| capn[n as usize] - load[n as usize])
                    .fold(f32::INFINITY, f32::min);
                let tons = remaining[ai]
                    .min(mill_cap_rem[mill])
                    .min(residual.max(0.0))
                    * fuel_factor;
                if tons <= 0.05 {
                    continue;
                }
                for &n in &path {
                    load[n as usize] += tons;
                }
                remaining[ai] -= tons;
                mill_cap_rem[mill] -= tons;
                flow.mill_in_by[mill] += tons;
                path.reverse(); // trucks ride field -> mill
                let (pts, cum) = route_geometry(&path, &cells, cols);
                flow.routes.push(FlowRoute {
                    area: ai,
                    dest: Some(mill),
                    cargo: Cargo::Goods(areas.list[ai].exploit.unwrap()),
                    pts,
                    cum,
                    tons,
                    wkm: dist[entry as usize],
                });
                progress = true;
            }
            if !progress {
                break;
            }
        }
    }
    // Mill outputs: input x ratio, scaled by the mill's staffing. Market
    // outputs join the export pool AT THE MILL (the second leg of the
    // two-leg decision); the refineria feeds the national reserve directly.
    for ai in 0..na {
        if flow.mill_in_by[ai] > 0.0 {
            let e = areas.list[ai].exploit.unwrap();
            let ch = chain(e).unwrap();
            let scale = OUT_FLOOR + (1.0 - OUT_FLOOR) * fulfill(ai);
            let out = flow.mill_in_by[ai] * ch.ratio * scale;
            flow.mill_out_by[ai] = out;
            flow.produced_by[ai] = out; // the panel's "produce"
            match ch.output {
                MillOutput::Market(_) => remaining[ai] = out,
                MillOutput::FuelReserve => flow.refined += out,
            }
        }
    }

    // === M15.5 OBRAS: domestic materials build the en-obra cells ===========
    // Áridos (Cantera) + tablones (Aserradero) route to construction sites
    // on the SAME lattice, closest site first, consuming capacity — building
    // congests the network deliberately. Obras eat their material BEFORE the
    // export loop, so the two once-export-only goods gain their internal
    // consumer (the dangling thread the contract named). Sites complete in
    // day_tick once BOTH materials have arrived.
    if !obras.sites.is_empty() {
        for s in obras.sites.values_mut() {
            s.reachable = false;
            s.deliv = 0.0;
        }
        // (material index 0=áridos 1=tablones, source exploit, good).
        let materials: [(usize, Exploit, Good); 2] = [
            (0, Exploit::Cantera, Good::Cantera),
            (1, Exploit::Aserradero, Good::Tablones),
        ];
        for (mat, src_e, good) in materials {
            let need_of = |s: &ObraSite| {
                if mat == 0 {
                    s.need_ar - s.got_ar
                } else {
                    s.need_tb - s.got_tb
                }
            };
            let src_ready = |remaining: &[f32]| {
                (0..na).any(|ai| remaining[ai] > 0.05 && areas.list[ai].exploit == Some(src_e))
            };
            if !src_ready(&remaining) {
                continue;
            }
            // Two passes: the congestion penalty reroutes around saturation,
            // exactly like mills/goods (one pass adds one route per site).
            for _pass in 0..2 {
                let seeds: Vec<(u32, u32)> = obras
                    .sites
                    .iter()
                    .filter(|(_, s)| need_of(s) > 0.05)
                    .filter_map(|(&iu, _)| node_of.get(&(iu as usize)).map(|&n| (n, n)))
                    .collect();
                if seeds.is_empty() || !src_ready(&remaining) {
                    break;
                }
                let cell_cost = |n: u32| -> f32 {
                    let base = eff[n as usize];
                    if load[n as usize] >= capn[n as usize] {
                        base * CONGESTION_PENALTY
                    } else {
                        base
                    }
                };
                let (dist, parent, origin) = lattice_dijkstra(nn, &seeds, &cell_cost, &nbr);
                let best_entry = |ai: usize| -> Option<u32> {
                    entries[ai]
                        .iter()
                        .copied()
                        .filter(|&n| dist[n as usize].is_finite())
                        .min_by(|a, b| dist[*a as usize].total_cmp(&dist[*b as usize]))
                };
                let mut order: Vec<usize> = (0..na)
                    .filter(|&ai| {
                        remaining[ai] > 0.05
                            && areas.list[ai].exploit == Some(src_e)
                            && !entries[ai].is_empty()
                    })
                    .collect();
                order.sort_by(|&a, &b| {
                    let da = best_entry(a).map(|n| dist[n as usize]).unwrap_or(f32::INFINITY);
                    let db = best_entry(b).map(|n| dist[n as usize]).unwrap_or(f32::INFINITY);
                    da.total_cmp(&db)
                });
                let mut progress = false;
                for ai in order {
                    let Some(entry) = best_entry(ai) else { continue };
                    let site_cell = cells[origin[entry as usize] as usize] as u32;
                    // Reachable regardless of whether tons actually flow (the
                    // SIN RUTA vs SIN MATERIALES distinction for the panel).
                    let need = match obras.sites.get_mut(&site_cell) {
                        Some(s) => {
                            s.reachable = true;
                            need_of(s)
                        }
                        None => continue,
                    };
                    if need <= 0.05 {
                        continue;
                    }
                    // Walk source entry -> site along the parent chain.
                    let mut path = vec![entry];
                    let mut n = entry;
                    while parent[n as usize] != u32::MAX {
                        n = parent[n as usize];
                        path.push(n);
                    }
                    let residual = path
                        .iter()
                        .map(|&n| capn[n as usize] - load[n as usize])
                        .fold(f32::INFINITY, f32::min);
                    let tons = remaining[ai].min(need).min(residual.max(0.0)) * fuel_factor;
                    if tons <= 0.05 {
                        continue;
                    }
                    for &n in &path {
                        load[n as usize] += tons;
                    }
                    remaining[ai] -= tons;
                    if let Some(s) = obras.sites.get_mut(&site_cell) {
                        if mat == 0 {
                            s.got_ar += tons;
                        } else {
                            s.got_tb += tons;
                        }
                        s.deliv += tons;
                    }
                    path.reverse(); // trucks ride source -> site
                    let (pts, cum) = route_geometry(&path, &cells, cols);
                    flow.routes.push(FlowRoute {
                        area: ai,
                        dest: None,
                        cargo: Cargo::Materials(good),
                        pts,
                        cum,
                        tons,
                        wkm: dist[entry as usize],
                    });
                    progress = true;
                }
                if !progress {
                    break;
                }
            }
        }
    }

    // === EXPORTS ===========================================================
    // Wall 2: per-good residual world demand. Closest fields (assigned
    // first) fill the quota; the marginal field finds no buyer. Since M9
    // mill areas sit in `remaining` with their OUTPUT good (from_exploit
    // maps a mill to what it emits), so the same loop prices the premium.
    let mut market_rem = flow.market_cap;
    // A route to a dock existed at all (attribution: portfull vs stranded).
    let mut reachable = vec![false; na];
    if remaining.iter().any(|&t| t > 0.05) && flow.has_dock {
        for pass in 0..FLOW_PASSES {
            if remaining.iter().all(|&t| t <= 0.0) {
                break;
            }
            // Reroute passes only help around SATURATED cells — with none,
            // the leftover is stranded and more Dijkstras change nothing.
            if pass > 0 && !load.iter().zip(&capn).any(|p| *p.0 >= *p.1) {
                break;
            }
            let cell_cost = |n: u32| -> f32 {
                let base = eff[n as usize];
                if pass > 0 && load[n as usize] >= capn[n as usize] {
                    base * CONGESTION_PENALTY
                } else {
                    base
                }
            };
            let seeds: Vec<(u32, u32)> = (0..nn as u32).filter(|&n| is_dock[n as usize]).map(|n| (n, n)).collect();
            let (dist, parent, _) = lattice_dijkstra(nn, &seeds, &cell_cost, &nbr);
            let best_entry = |ai: usize| -> Option<u32> {
                entries[ai]
                    .iter()
                    .copied()
                    .filter(|&n| dist[n as usize].is_finite())
                    .min_by(|a, b| dist[*a as usize].total_cmp(&dist[*b as usize]))
            };
            let mut order: Vec<usize> = (0..na)
                .filter(|&ai| remaining[ai] > 0.0 && !entries[ai].is_empty())
                .collect();
            order.sort_by(|&a, &b| {
                let da = best_entry(a).map(|n| dist[n as usize]).unwrap_or(f32::INFINITY);
                let db = best_entry(b).map(|n| dist[n as usize]).unwrap_or(f32::INFINITY);
                da.total_cmp(&db)
            });
            for ai in order {
                let Some(entry) = best_entry(ai) else { continue };
                reachable[ai] = true;
                let mut path = vec![entry];
                let mut n = entry;
                while !is_dock[n as usize] {
                    n = parent[n as usize];
                    if n == u32::MAX {
                        break;
                    }
                    path.push(n);
                }
                if n == u32::MAX {
                    continue;
                }
                let residual = path
                    .iter()
                    .map(|&n| capn[n as usize] - load[n as usize])
                    .fold(f32::INFINITY, f32::min);
                // The dock this route ends on (a sink is either a port cell
                // or a road gate near one — scan the gate window). Needed
                // BEFORE the assignment now: dock throughput caps it (M8).
                let end = cells[*path.last().unwrap() as usize];
                let port_at = |j: usize| {
                    grid.area[j].checked_sub(1).map(|d| d as usize).filter(|&d| {
                        areas
                            .list
                            .get(d)
                            .is_some_and(|a| a.kind == AreaKind::Puerto)
                    })
                };
                let mut dest = port_at(end);
                if dest.is_none() {
                    let (ec, er) = ((end % cols) as i32, (end / cols) as i32);
                    'find: for dr in -GATE_R..=GATE_R {
                        for dc in -GATE_R..=GATE_R {
                            let (nc, nr) = (ec + dc, er + dr);
                            if nc < 0 || nr < 0 || nc >= cols as i32 || nr >= grid.rows as i32 {
                                continue;
                            }
                            if let Some(d) = port_at(nr as usize * cols + nc as usize) {
                                dest = Some(d);
                                break 'find;
                            }
                        }
                    }
                }
                let exploit = areas.list[ai].exploit.unwrap_or(Exploit::Cana);
                let mi = exploit_idx(exploit);
                // Unsold goods don't truck: the quota caps the assignment.
                let want = remaining[ai]
                    .min(residual.max(0.0))
                    .min(market_rem[mi].max(0.0))
                    * fuel_factor;
                // M8: nor do goods a full dock can't handle.
                let port_rem = dest
                    .map(|d| (flow.port_cap_by[d] - flow.port_used_by[d]).max(0.0))
                    .unwrap_or(f32::INFINITY);
                let tons = want.min(port_rem);
                if want > 0.5 && port_rem <= 0.5 {
                    flow.ports_full = true;
                }
                if tons <= 0.0 {
                    continue; // saturated path/dock or full quota
                }
                for &n in &path {
                    load[n as usize] += tons;
                }
                remaining[ai] -= tons;
                market_rem[mi] -= tons;
                flow.market_sold[mi] += tons;
                let (pts, cum) = route_geometry(&path, &cells, cols);
                // A short-staffed dock handles cargo worse (M5 on ports):
                // income scales with the PORT's fulfillment, floored.
                let handling = dest
                    .map(|d| OUT_FLOOR + (1.0 - OUT_FLOOR) * fulfill(d))
                    .unwrap_or(1.0);
                if let Some(d) = dest {
                    flow.port_used_by[d] += tons;
                }
                let good = Good::from_exploit(exploit);
                flow.delivered += tons;
                // M12: Biotec/focus premiums ride on the world price.
                flow.income +=
                    tons as f64 * market.sell(good) * tech.price_mult(good) * handling as f64;
                flow.exported_by[ai] += tons;
                flow.routes.push(FlowRoute {
                    area: ai,
                    dest,
                    cargo: Cargo::Goods(exploit),
                    pts,
                    cum,
                    tons,
                    wkm: dist[entry as usize],
                });
            }
        }
    }
    flow.congested = load.iter().zip(&capn).filter(|p| *p.0 >= *p.1).count();
    flow.congested_cells = (0..nn)
        .filter(|&n| load[n] >= capn[n])
        .take(4000) // gizmo budget; congestion is localized in practice
        .map(|n| {
            let i = cells[n];
            Vec2::new(
                X0 + ((i % cols) as f32 + 0.5) * CELL,
                Z0 + ((i / cols) as f32 + 0.5) * CELL,
            )
        })
        .collect();
    // M8 "Carga" overlay data: cells above 25% utilization, load fraction.
    flow.load_cells = (0..nn)
        .filter(|&n| load[n] > capn[n] * 0.25)
        .take(8000) // gizmo budget
        .map(|n| {
            let i = cells[n];
            (
                Vec2::new(
                    X0 + ((i % cols) as f32 + 0.5) * CELL,
                    Z0 + ((i / cols) as f32 + 0.5) * CELL,
                ),
                load[n] / capn[n],
            )
        })
        .collect();
    // M15: the wear pass needs EVERY network cell with its utilization.
    flow.net_cells = (0..nn)
        .filter(|&n| {
            let i = cells[n];
            grid.zones[i] == Zone::Road || grid.rail[i]
        })
        .map(|n| (cells[n] as u32, load[n] / capn[n]))
        .collect();
    // Leftover attribution — three DIFFERENT walls, three messages:
    // quota full = UNSOLD (the world said no); reachable but docks full =
    // MUELLE LLENO (upgrade the port); otherwise stranded (the map said no).
    for ai in 0..na {
        if remaining[ai] > 0.01 {
            if let Some(e) = areas.list[ai].exploit {
                if market_rem[exploit_idx(e)] <= 0.01 {
                    flow.unsold_by[ai] = remaining[ai];
                } else if reachable[ai] && flow.ports_full {
                    flow.portfull_by[ai] = remaining[ai];
                }
            }
        }
    }

    // === M4: the day's flows burn reserve by ton-weighted-km ===============
    // M12: Renovables shave the whole network's burn.
    flow.fuel_burn = flow
        .routes
        .iter()
        .map(|r| r.tons * r.wkm * FUEL_PER_TONWKM)
        .sum::<f32>()
        * tech.fuel_burn_mult();
    let ms = t_solve.elapsed().as_secs_f32() * 1000.0;
    if ms > 50.0 {
        println!("[ECON] SOLVE LENTO: {:.0} ms ({} nodos, {} rutas)", ms, nn, flow.routes.len());
    }

    // PPV_ECON_DEBUG=1: every solve prints its routes.
    if std::env::var("PPV_ECON_DEBUG").is_ok() {
        for rt in &flow.routes {
            let (a, b) = (
                rt.pts.first().copied().unwrap_or_default(),
                rt.pts.last().copied().unwrap_or_default(),
            );
            println!(
                "[ECON:DBG] dia {} {} [{}]: {:.1} t, {:.1} km ({:.1} wkm), ({:.1},{:.1}) -> ({:.1},{:.1}) dest {:?}",
                day,
                areas.list[rt.area].name,
                match rt.cargo {
                    Cargo::Goods(e) => e.label(),
                    Cargo::Workers => "obreros",
                    Cargo::Materials(g) => g.label(),
                },
                rt.tons,
                rt.cum.last().copied().unwrap_or(0.0),
                rt.wkm,
                a.x, a.y, b.x, b.y,
                rt.dest.and_then(|d| areas.list.get(d)).map(|p| p.name.as_str())
            );
        }
    }
    // Sources that produced but moved NOTHING — named culprits (an area
    // blocked by the full quota is "sin comprador", not "sin ruta").
    let stranded_names: Vec<&str> = (0..na)
        .filter(|&ai| {
            flow.produced_by[ai] > 0.0
                && remaining[ai] >= flow.produced_by[ai] - 0.01
                && flow.unsold_by[ai] <= 0.01
                && flow.portfull_by[ai] <= 0.01
        })
        .map(|ai| areas.list[ai].name.as_str())
        .collect();
    let stranded = stranded_names.len();
    let quota_full: Vec<String> = (0..NGOODS)
        .filter(|&k| flow.market_cap[k] > 0.0 && flow.market_sold[k] >= flow.market_cap[k] - 0.5)
        .map(|k| {
            let unsold: f32 = (0..na)
                .filter(|&ai| {
                    areas.list[ai].exploit.map(exploit_idx) == Some(k) && flow.unsold_by[ai] > 0.0
                })
                .map(|ai| flow.unsold_by[ai])
                .sum();
            format!("{} ({:.0} t sin vender)", crate::market::GOODS[k].label(), unsold)
        })
        .collect();
    // Change-gated log: one line when the economy actually moved.
    if (flow.delivered - prev_del).abs() > 0.5 || (flow.income - prev_inc).abs() > 1.0 {
        println!(
            "[ECON] dia {}: produce {:.0} t/dia, exporta {:.0} t/dia, ingreso {}/dia ({} rutas{}{}{})",
            day,
            flow.produced,
            flow.delivered,
            fmt_money(flow.income),
            flow.routes.len(),
            if total_demand > 0.5 {
                format!(", empleo {:.0}%", flow.employment * 100.0)
            } else {
                String::new()
            },
            if flow.congested > 0 {
                format!(", {} celdas CONGESTION", flow.congested)
            } else {
                String::new()
            },
            if stranded > 0 {
                format!(
                    ", {} fuente(s) sin ruta: {}",
                    stranded,
                    stranded_names
                        .iter()
                        .take(4)
                        .copied()
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            } else {
                String::new()
            }
        );
        if !quota_full.is_empty() {
            println!(
                "[ECON] dia {}: cupo mundial LLENO: {}",
                day,
                quota_full.join(", ")
            );
        }
    }
}

