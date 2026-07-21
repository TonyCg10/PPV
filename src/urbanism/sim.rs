//! The 1 Hz sim tick: growth, connection islands, timers (M15.4).

use super::*;

// Economy tuning: how many city cells one connected source supports.
const FARM_SUPPORT: usize = 6;
const PORT_SUPPORT: usize = 8;

// === DATA MODEL ================================================================

/// Path-halving union-find (tick_sim's area-island connection pass).
fn uf_find(parent: &mut [u16], mut x: u16) -> u16 {
    while parent[x as usize] != x {
        parent[x as usize] = parent[parent[x as usize] as usize];
        x = parent[x as usize];
    }
    x
}

#[derive(Resource)]
pub struct SimTimer(pub Timer);

/// M0.5: sim-speed multiplier over the 1 Hz tick (keys 8/9/0 = 1x/4x/16x)
/// so growth is watchable. Deliberately NOT the game calendar — M2 builds
/// time properly; this only shrinks the tick interval.
#[derive(Resource)]
pub struct SimSpeed(pub u32);

const SIM_SPEEDS: [(KeyCode, u32); 3] = [
    (KeyCode::Digit8, 1),
    (KeyCode::Digit9, 4),
    (KeyCode::Digit0, 16),
];

/// ONE place changes the sim speed (8/9/0 keys AND the chip's << >>
/// buttons): sets the multiplier, shrinks the tick interval, reports.
pub(crate) fn set_sim_speed(
    mult: u32,
    speed: &mut SimSpeed,
    timer: &mut SimTimer,
    status: &mut Status,
) {
    if speed.0 == mult {
        return;
    }
    speed.0 = mult;
    timer
        .0
        .set_duration(std::time::Duration::from_secs_f32(1.0 / mult as f32));
    say(status, format!("Velocidad de simulacion: x{}", mult));
}

pub(crate) fn sim_speed_keys(
    keys: Res<ButtonInput<KeyCode>>,
    mut speed: ResMut<SimSpeed>,
    mut timer: ResMut<SimTimer>,
    mut status: ResMut<Status>,
) {
    for (key, mult) in SIM_SPEEDS {
        if keys.just_pressed(key) {
            set_sim_speed(mult, &mut speed, &mut timer, &mut status);
        }
    }
}

// === PLUGIN ====================================================================

pub(crate) fn tick_sim(
    time: Res<Time>,
    mut timer: ResMut<SimTimer>,
    mut grid: ResMut<ZoneGrid>,
    mut stats: ResMut<EconomyStats>,
    mut areas: ResMut<Areas>,
    suit: Option<Res<crate::suitability::Suitability>>,
    clock: Res<crate::economy::GameClock>,
    mut treasury: ResMut<crate::economy::Treasury>,
    flow: Res<crate::economy::FlowState>,
    pop: Res<crate::economy::Population>,
    partitions: Res<Partitions>,
    deposits: Res<Deposits>,
    mut obras: ResMut<crate::economy::Obras>,
    mut comp_buf: Local<Vec<u32>>,
) {
    if !grid.ready || clock.paused {
        return; // paused freezes the timer -> growth, days and income halt
    }
    timer.0.tick(time.delta());
    if !timer.0.just_finished() {
        return;
    }
    // Everything below runs ONLY inside the active window (see bump_active).
    let Some((bc0, br0, bc1, br1)) = grid.active else {
        return;
    };

    // "Connected" is DATA, not stroke geometry (2026-07-18 play session:
    // the old check sampled stroke VERTICES, so an area touching a road
    // mid-segment read disconnected until an unrelated action added
    // vertices nearby — the two-stars bug). An area is connected when its
    // ISLAND — areas glued together across shared cell edges, the abstract
    // internal streets of the flow lattice — contains or touches any Road
    // CELL. So a cane field carved against a connected city is connected
    // THROUGH it, exactly like the solver already ships it.
    let na_c = areas.list.len();
    let mut uf_parent: Vec<u16> = (0..na_c as u16).collect();
    let mut road_touch = vec![false; na_c];
    {
        let cols_c = grid.cols;
        for r in br0..=br1 {
            for c in bc0..=bc1 {
                let i = r * cols_c + c;
                let id = grid.area[i];
                if id == 0 || id as usize > na_c {
                    continue;
                }
                let ai = id as usize - 1;
                if grid.zones[i] == Zone::Road {
                    road_touch[ai] = true; // a road threads this area
                }
                for (nc, nr) in grid.neighbors4(c, r) {
                    let j = nr * cols_c + nc;
                    if grid.zones[j] == Zone::Road {
                        road_touch[ai] = true;
                    }
                    let jd = grid.area[j];
                    if jd != 0 && jd != id && jd as usize <= na_c {
                        let (a, b) = (
                            uf_find(&mut uf_parent, ai as u16),
                            uf_find(&mut uf_parent, jd - 1),
                        );
                        if a != b {
                            uf_parent[a as usize] = b;
                        }
                    }
                }
            }
        }
    }
    let mut island_road = vec![false; na_c];
    for ai in 0..na_c {
        if road_touch[ai] {
            let g = uf_find(&mut uf_parent, ai as u16) as usize;
            island_road[g] = true;
        }
    }
    for ai in 0..na_c {
        let t = island_road[uf_find(&mut uf_parent, ai as u16) as usize];
        let a = &mut areas.list[ai];
        if a.connected != t {
            a.connected = t;
            grid.dirty = true;
        }
    }

    let (cols, rows) = (grid.cols, grid.rows);
    let n = cols * rows;

    // 1. Connected components over City ∪ Road (4-neighbor), inside the
    //    active window, reusing one persistent buffer (allocating 40 MB per
    //    tick was half the stutter on its own).
    const NONE: u32 = u32::MAX;
    if comp_buf.len() != n {
        *comp_buf = vec![NONE; n];
    }
    let comp = &mut *comp_buf;
    for r in br0..=br1 {
        comp[r * cols + bc0..=r * cols + bc1].fill(NONE);
    }
    let mut ncomp: u32 = 0;
    let mut queue = Vec::new();
    for r in br0..=br1 {
        for c in bc0..=bc1 {
            let start = r * cols + c;
            if comp[start] != NONE || !matches!(grid.zones[start], Zone::City | Zone::Road) {
                continue;
            }
            comp[start] = ncomp;
            queue.push(start);
            while let Some(i) = queue.pop() {
                let (c, r) = (i % cols, i / cols);
                for (nc, nr) in grid.neighbors4(c, r) {
                    let j = nr * cols + nc;
                    if comp[j] == NONE && matches!(grid.zones[j], Zone::City | Zone::Road) {
                        comp[j] = ncomp;
                        queue.push(j);
                    }
                }
            }
            ncomp += 1;
        }
    }

    // 2. Attribute DEVELOPED farms/ports to adjacent components; count
    //    developed city cells (2b: footprints don't produce, development does).
    let k = ncomp as usize;
    let mut farms = vec![0usize; k];
    let mut ports = vec![0usize; k];
    let mut cities = vec![0usize; k];
    for r in br0..=br1 {
        for c in bc0..=bc1 {
            let i = r * cols + c;
            match grid.zones[i] {
                Zone::City => {
                    if grid.developed[i] {
                        cities[comp[i] as usize] += 1;
                    }
                }
                Zone::Farm | Zone::Port => {
                    if !grid.developed[i] {
                        continue;
                    }
                    let mut seen = [NONE; 4];
                    let mut m = 0;
                    for (nc, nr) in grid.neighbors4(c, r) {
                        let cid = comp[nr * cols + nc];
                        if cid != NONE && !seen[..m].contains(&cid) {
                            seen[m] = cid;
                            m += 1;
                            if grid.zones[i] == Zone::Farm {
                                farms[cid as usize] += 1;
                            } else {
                                ports[cid as usize] += 1;
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }

    // 3. Supply flags on developed city cells + 4. GROWTH INSIDE BOUNDARIES:
    //    footprints never expand — a connected area develops one of its own
    //    undeveloped cells per tick, seeded at road touch points, spreading
    //    along developed neighbours. Urbana ranks by buildable and needs
    //    supply on its network; Económica (director/08) develops ONLY cells
    //    whose own exploit-channel score reaches the floor — the footprint
    //    can be generous, the data decides what actually grows. ONE window
    //    pass total (a pass per area was 231 × the work — the old stutter).
    let na = areas.list.len();
    let mut area_comp: Vec<Option<u32>> = vec![None; na];
    let mut best: Vec<Option<(usize, f32)>> = vec![None; na];
    for r in br0..=br1 {
        for c in bc0..=bc1 {
            let i = r * cols + c;
            grid.fed[i] = false;
            let id = grid.area[i];
            if id == 0 || !matches!(grid.zones[i], Zone::City | Zone::Farm | Zone::Port) {
                continue;
            }
            let ai = id as usize - 1;
            if grid.developed[i] {
                if grid.zones[i] == Zone::City {
                    let kk = comp[i];
                    if kk != NONE {
                        if farms[kk as usize] > 0 || ports[kk as usize] > 0 {
                            grid.fed[i] = true;
                        }
                        if area_comp[ai].is_none() {
                            area_comp[ai] = Some(kk);
                        }
                    }
                }
                continue;
            }
            // M15.5: a cell already en obra is spoken for — don't re-queue it
            // (the growth "front" advances only as sites complete).
            if obras.sites.contains_key(&(i as u32)) {
                continue;
            }
            let def = &areas.list[ai];
            let cell_score = match def.kind {
                // Urbana AND Puerto grow on buildable land (a port is the LAND
                // half of a port now — it develops its footprint like a town).
                AreaKind::Urbana | AreaKind::Puerto => suit
                    .as_ref()
                    .map(|s| s.score(c, r, crate::suitability::Score::Buildable))
                    .unwrap_or(0.5),
                AreaKind::Economica => {
                    let Some(e) = def.exploit else { continue };
                    // M15.6: the ONE per-cell rule (score floor + deposit
                    // reach) — carving no longer clips to the exploit
                    // (delimit-then-decide), so growth holds the wall.
                    if !exploit_cell_ok(suit.as_deref(), &deposits, e, c, r) {
                        continue; // this cell never grows this exploit
                    }
                    suit.as_ref()
                        .map(|s| s.score(c, r, e.score()))
                        .unwrap_or(1.0)
                }
            };
            if !def.connected {
                continue;
            }
            let mut dev_neigh = 0.0f32;
            let mut road_neigh = false;
            for (nc, nr) in grid.neighbors4(c, r) {
                let j = nr * cols + nc;
                if grid.zones[j] == Zone::Road {
                    road_neigh = true;
                    if area_comp[ai].is_none() && comp[j] != NONE {
                        area_comp[ai] = Some(comp[j]);
                    }
                }
                if grid.area[j] == id && grid.developed[j] {
                    dev_neigh += 1.0;
                }
            }
            if dev_neigh == 0.0 && !road_neigh {
                continue; // development spreads; it doesn't teleport
            }
            let score = dev_neigh * 2.0 + if road_neigh { 1.5 } else { 0.0 } + cell_score;
            if best[ai].map_or(true, |(_, bs)| score > bs) {
                best[ai] = Some((i, score));
            }
        }
    }
    let mut grew = 0usize;
    let mut broke = 0usize;
    for ai in 0..na {
        // Slice rule: the BOUNDARY is the cap (director/07 — footprints are
        // authored). Urbana growth needs supply somewhere on its network;
        // Económica IS the supply, so connection alone grows it.
        let Some((j, _)) = best[ai] else { continue };
        let ok = match areas.list[ai].kind {
            AreaKind::Urbana => {
                let supplied = area_comp[ai]
                    .map(|kk| farms[kk as usize] > 0 || ports[kk as usize] > 0)
                    .unwrap_or(false);
                // M5.5 wall 1: homes need PEOPLE wanting in. A town seeds a
                // few cells, then grows only while nearly FULL — migration
                // (jobs pull, slow) is the throttle, not the boundary.
                let pressure = !pop.init
                    || flow.housing_by.get(ai).is_none_or(|&cap| {
                        cap < crate::economy::POP_PER_CELL * crate::economy::SEED_CELLS
                            || pop
                                .housed
                                .get(ai)
                                .is_some_and(|&h| h >= cap * crate::economy::GROW_OCCUPANCY)
                    });
                // M10: a hungry town doesn't expand (slows, never zeroes —
                // the existing houses stay; only NEW ground waits).
                let fed = pop.fed_prev.get(ai).copied().unwrap_or(1.0) >= 0.7;
                supplied && pressure && fed
            }
            // Económica and Puerto grow on connection alone (a port IS
            // infrastructure — it develops its footprint once a road reaches it).
            AreaKind::Economica | AreaKind::Puerto => true,
        };
        if ok {
            // M11: the cell's partition speaks — a military district
            // freezes development; a Zona Especial discounts it.
            let pk = cell_partition_kind(&grid, &partitions, j);
            if pk.is_some_and(|k| k.blocks_growth()) {
                continue;
            }
            // M2: development costs capital. Broke -> the cell WAITS (scarcity
            // degrades, never zeroes — nothing un-develops, growth just stalls).
            let cost = crate::economy::DEV_COST_PER_CELL
                * pk.map(|k| k.dev_cost_mult()).unwrap_or(1.0);
            if treasury.0 < cost {
                broke += 1;
                continue;
            }
            treasury.0 -= cost;
            // M15.5: the capital commits now (as before), but the cell no
            // longer develops for free — it becomes an obra that materials
            // must build (the "1 celda/dia" driver dies). Instant mode
            // (PPV_BUILD=instant) develops it here, preserving the harness.
            obras.queue_dev(&mut grid, j);
            grew += 1;
        }
    }
    if grew > 0 {
        grid.dirty = true;
        if obras.instant {
            println!("[URBAN] Crecimiento: +{} celda(s) desarrollada(s)", grew);
        } else {
            println!("[URBAN] Obras: +{} celda(s) en construccion", grew);
        }
    }
    if broke > 0 {
        println!(
            "[ECON] Sin fondos: {} celda(s) esperan desarrollo (caja {})",
            broke,
            crate::economy::fmt_money(treasury.0)
        );
    }

    // 5. Stats + redraw (colors depend on fed flags).
    stats.city_cells = cities.iter().sum();
    stats.fed_cells = grid.fed.iter().filter(|f| **f).count();
    stats.farms = farms.iter().sum();
    stats.ports = ports.iter().sum();
    stats.support = stats.farms * FARM_SUPPORT + stats.ports * PORT_SUPPORT;
    stats.networks = k;
    if stats.city_cells + stats.farms + stats.ports > 0 {
        grid.dirty = true;
    }
}

// === OVERLAY RENDERING =========================================================
