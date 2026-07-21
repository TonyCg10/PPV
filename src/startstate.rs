//! Real start state under the director/08 model: a division born
//! POLITICALLY partitioned, with functional areas inside.
//!
//! When `assets/maps/startstate/<slug>_areas.{bin,txt}` exist (written by
//! tools/10 for the OLD model), the loader REMAPS them (director/08,
//! decisions 2026-07-16):
//!   - campo Voronoi polygons  -> countryside PARTITIONS (political)
//!   - real city footprints    -> Urbana AREAS (developed)
//!   - ports                   -> Puerto AREAS (developed)
//!   - bosque/humedal objects  -> DISSOLVE into data (the splat/suitability
//!     already hold forest/wet truth; their cells join a partition)
//! Every in-division cell then gets a partition via nearest-partition flood
//! (born partitioned), areas record their containing partition (ledger
//! rollup home), and partitions containing a real city promote to Urbano —
//! the division's largest city seat becomes Metro.
//!
//! Runs right after build_grid, BEFORE any player/demo area exists, so
//! area ids in the raster equal AreaDef index + 1.

use bevy::prelude::*;

use crate::urbanism::{
    kind_color, AreaDef, AreaKind, Areas, Deposits, Exploit, GrowthMode, Ledger,
    PartitionKind, Partitions, RoadNetwork, ZoneGrid,
};

#[derive(Resource, Default)]
pub struct StartState {
    pub loaded: bool,
    /// M15.7: the born-working production pass ran (it waits for the
    /// suitability layer, a few frames after the loader).
    pub production_born: bool,
}

/// What each OLD-model raster id becomes under director/08.
enum Remap {
    Area(usize),      // new AreaDef index
    Partition(usize), // new PartitionDef index
    Dissolve,         // bosque/humedal: pure data now
}

/// A city footprint this large promotes its partition to Urbano (~3.8 km²).
const URBANO_MIN_CELLS: usize = 60;

#[allow(clippy::too_many_arguments)]
pub fn load_startstate(
    mut state: Local<Option<()>>,
    mut grid: ResMut<ZoneGrid>,
    mut areas: ResMut<Areas>,
    mut partitions: ResMut<Partitions>,
    mut net: ResMut<RoadNetwork>,
    mut deposits: ResMut<Deposits>,
    mut flag: ResMut<StartState>,
) {
    if state.is_some() || !grid.ready {
        return;
    }
    *state = Some(());
    let root = std::env::var("BEVY_ASSET_ROOT").unwrap_or_else(|_| ".".into());
    let dir = std::path::Path::new(&root).join("assets/maps/startstate");
    let Ok(entries) = std::fs::read_dir(&dir) else {
        println!("[START] Sin start state ({}). Mapa virgen.", dir.display());
        return;
    };
    let mut slugs: Vec<String> = entries
        .filter_map(|e| {
            let name = e.ok()?.file_name().into_string().ok()?;
            name.strip_suffix("_areas.txt").map(str::to_string)
        })
        .collect();
    slugs.sort();
    if slugs.is_empty() {
        return;
    }
    if !areas.list.is_empty() {
        println!("[START] ERROR: ya existen áreas — el start state debe cargar primero");
        return;
    }

    for slug in &slugs {
        // --- Definitions: remap OLD kinds to the 08 model ----------------------
        let txt = std::fs::read_to_string(dir.join(format!("{slug}_areas.txt")))
            .unwrap_or_default();
        let mut remap: Vec<Remap> = Vec::new();
        let mut developed_flags = Vec::new();
        for line in txt.lines() {
            if line.starts_with('#') || line.trim().is_empty() {
                continue;
            }
            let f: Vec<&str> = line.split('\t').collect();
            if f.len() < 5 {
                continue;
            }
            let dev = f[3] == "1";
            developed_flags.push(dev);
            let name = f[4].to_string();
            match (f[1], f[2]) {
                ("ciudad", _) | ("puerto", _) | ("economica", _) => {
                    let kind = match f[1] {
                        "ciudad" => AreaKind::Urbana,
                        "puerto" => AreaKind::Puerto,
                        _ => AreaKind::Economica,
                    };
                    remap.push(Remap::Area(areas.list.len()));
                    areas.list.push(AreaDef {
                        name,
                        kind,
                        traits: 0,
                        division_id: 0,
                        partition_id: 0,
                        host_area_id: None,
                        ledger: Ledger::default(),
                        growth: GrowthMode::Organico,
                        color: kind_color(kind),
                        connected: false,
                        exploit: None,
                        boundary: None,
                    });
                }
                ("recursos", "campo") => {
                    // Campo Voronoi -> countryside partition. "Campo de X"
                    // reads as the municipality of X.
                    let pname = name
                        .strip_prefix("Campo de ")
                        .map(|b| format!("Municipio {}", b))
                        .unwrap_or(name);
                    remap.push(Remap::Partition(partitions.list.len()));
                    partitions.create(PartitionKind::Campo, pname);
                }
                _ => remap.push(Remap::Dissolve), // bosque / humedal -> data
            }
        }
        partitions.active = None;

        // --- Cell raster: areas + direct partitions ----------------------------
        let n = grid.cols * grid.rows;
        let raw = match std::fs::read(dir.join(format!("{slug}_areas.bin"))) {
            Ok(raw) if raw.len() == n * 2 => raw,
            _ => {
                println!("[START] {slug}_areas.bin ausente o de tamaño incorrecto");
                continue;
            }
        };
        // Track the division this start state lives in (majority vote of its
        // raster cells) — the partition flood must stop at ITS borders.
        let mut div_votes: std::collections::HashMap<u16, usize> = Default::default();
        for i in 0..n {
            let v = u16::from_le_bytes([raw[i * 2], raw[i * 2 + 1]]);
            if v == 0 {
                continue;
            }
            let (c, r) = (i % grid.cols, i / grid.cols);
            *div_votes.entry(grid.division[i]).or_insert(0) += 1;
            match remap.get(v as usize - 1) {
                Some(Remap::Area(idx)) => {
                    let def = &areas.list[*idx];
                    grid.area[i] = (*idx + 1) as u16;
                    grid.zones[i] = def.kind.derived_zone();
                    grid.developed[i] = developed_flags[(v - 1) as usize];
                }
                Some(Remap::Partition(idx)) => {
                    grid.partition[i] = (*idx + 1) as u16;
                }
                Some(Remap::Dissolve) | None => {}
            }
            grid.bump_active(c, r);
        }
        let dom_div = div_votes
            .iter()
            .max_by_key(|(_, cnt)| **cnt)
            .map(|(d, _)| *d)
            .unwrap_or(0);

        // --- Born partitioned (director/08): EVERY land cell of the division
        // gets a partition. Multi-source BFS from every partition-assigned
        // cell over ALL division land — not just raster-tagged cells: tools/10
        // left id-0 holes (river marshes, absorbed fragments) that must not
        // stay orphan ("terreno sin particion" is illegal inside a loaded
        // division). Water and other divisions stop the flood; division-0
        // coastal slivers are absorbed.
        let mut queue = std::collections::VecDeque::new();
        for i in 0..n {
            if grid.partition[i] != 0 {
                queue.push_back(i);
            }
        }
        while let Some(i) = queue.pop_front() {
            let (c, r) = (i % grid.cols, i / grid.cols);
            let pid = grid.partition[i];
            for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                let (nc, nr) = (c as i32 + dx, r as i32 + dy);
                if nc < 0 || nr < 0 || nc >= grid.cols as i32 || nr >= grid.rows as i32 {
                    continue;
                }
                let j = nr as usize * grid.cols + nc as usize;
                if grid.partition[j] == 0
                    && !grid.water[j]
                    && (grid.division[j] == dom_div || grid.division[j] == 0)
                {
                    grid.partition[j] = pid;
                    let (jc, jr) = (j % grid.cols, j / grid.cols);
                    grid.bump_active(jc, jr);
                    queue.push_back(j);
                }
            }
        }
        let orphans = (0..n)
            .filter(|&i| !grid.water[i] && grid.division[i] == dom_div && grid.partition[i] == 0)
            .count();
        if orphans > 0 {
            // Second pass for land the flood can't WALK to: cays. Ownership
            // propagates ACROSS water (carrier array, nothing assigned to
            // water) and claims only this division's land — the nearest
            // coastal municipio administers its offshore islands.
            let mut owner: Vec<u16> = grid.partition.clone();
            let mut queue: std::collections::VecDeque<usize> =
                (0..n).filter(|&i| owner[i] != 0).collect();
            while let Some(i) = queue.pop_front() {
                let (c, r) = (i % grid.cols, i / grid.cols);
                for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                    let (nc, nr) = (c as i32 + dx, r as i32 + dy);
                    if nc < 0 || nr < 0 || nc >= grid.cols as i32 || nr >= grid.rows as i32 {
                        continue;
                    }
                    let j = nr as usize * grid.cols + nc as usize;
                    if owner[j] == 0 {
                        owner[j] = owner[i];
                        if !grid.water[j]
                            && grid.division[j] == dom_div
                            && grid.partition[j] == 0
                        {
                            grid.partition[j] = owner[i];
                            let (jc, jr) = (j % grid.cols, j / grid.cols);
                            grid.bump_active(jc, jr);
                        }
                        queue.push_back(j);
                    }
                }
            }
        }
        let orphans_after = (0..n)
            .filter(|&i| !grid.water[i] && grid.division[i] == dom_div && grid.partition[i] == 0)
            .count();
        println!(
            "[START] {slug}: division {} totalmente particionada ({} -> {} celdas huerfanas)",
            dom_div, orphans, orphans_after
        );

        // --- Areas learn their partition (ledger rollup home) ------------------
        // Majority partition over the footprint; also promote partitions
        // that contain a real city (Urbano; the largest city seat -> Metro).
        let mut area_part_votes: Vec<std::collections::HashMap<u16, usize>> =
            vec![Default::default(); areas.list.len()];
        let mut area_cells = vec![0usize; areas.list.len()];
        for i in 0..n {
            let a = grid.area[i] as usize;
            if a > 0 && grid.partition[i] > 0 {
                *area_part_votes[a - 1].entry(grid.partition[i]).or_insert(0) += 1;
            }
            if a > 0 {
                area_cells[a - 1] += 1;
            }
        }
        let mut biggest_city: Option<(usize, usize)> = None; // (area idx, cells)
        for (ai, votes) in area_part_votes.iter().enumerate() {
            // M15.8: the división rollup ledger needs every área homed —
            // loaded areas belong to the start state's dominant division.
            if areas.list[ai].division_id == 0 {
                areas.list[ai].division_id = dom_div;
            }
            if let Some((&pid, _)) = votes.iter().max_by_key(|(_, cnt)| **cnt) {
                areas.list[ai].partition_id = pid;
                if areas.list[ai].kind == AreaKind::Urbana {
                    if area_cells[ai] >= URBANO_MIN_CELLS {
                        let p = &mut partitions.list[pid as usize - 1];
                        if p.kind == PartitionKind::Campo {
                            p.kind = PartitionKind::Urbano;
                            p.color = crate::urbanism::partition_color(p.kind);
                        }
                    }
                    if biggest_city.map_or(true, |(_, cells)| area_cells[ai] > cells) {
                        biggest_city = Some((ai, area_cells[ai]));
                    }
                }
            }
        }
        if let Some((ai, _)) = biggest_city {
            let pid = areas.list[ai].partition_id;
            if pid > 0 {
                let p = &mut partitions.list[pid as usize - 1];
                p.kind = PartitionKind::Metro;
                p.color = crate::urbanism::partition_color(p.kind);
                println!("[START] Metro: {} (sede {})", p.name, areas.list[ai].name);
            }
        }

        // --- Roads + rail as strokes --------------------------------------------
        if let Ok(rtxt) = std::fs::read_to_string(dir.join(format!("{slug}_roads.txt"))) {
            for line in rtxt.lines() {
                let mut it = line.split(';');
                let Some(cls) = it.next().and_then(|c| c.parse::<u8>().ok()) else {
                    continue;
                };
                let pts: Vec<Vec2> = it
                    .filter_map(|p| {
                        let (x, z) = p.split_once(',')?;
                        Some(Vec2::new(x.parse().ok()?, z.parse().ok()?))
                    })
                    .collect();
                if pts.len() < 2 {
                    continue;
                }
                // Roads PLUG INTO Urbana/Puerto areas, never overlap them:
                // real OSM roads run through towns, so clip them into
                // segments that stop at each boundary (player-stroke rule).
                // stamp_road_cells bridges diagonal steps so the lattice is
                // 4-connected everywhere the ink is (red-gap fix).
                for seg_pts in crate::urbanism::clip_road_to_areas(&pts, &grid, &areas) {
                    // M14: OSM class 4 = railway — the second mode loads
                    // with the start state (Cuba's rail net is real 1959).
                    crate::urbanism::stamp_road_cells(&mut grid, &seg_pts, cls == 4);
                    net.paths.push(seg_pts);
                    net.classes.push(cls);
                }
            }
        }

        // --- Deposits ------------------------------------------------------------
        if let Ok(dtxt) = std::fs::read_to_string(dir.join(format!("{slug}_deposits.txt"))) {
            for line in dtxt.lines() {
                let f: Vec<&str> = line.split('\t').collect();
                if f.len() == 3 {
                    if let (Ok(x), Ok(z)) = (f[1].parse(), f[2].parse()) {
                        deposits.0.push((
                            f[0].to_string(),
                            Vec2::new(x, z),
                            crate::urbanism::DepositKind::Cantera,
                        ));
                    }
                }
            }
        }
        // M9: mineral & oil deposits from REAL geography (tools/10 only
        // extracts OSM quarries; nickel laterites and the heavy-crude belt
        // are literature-known sites — world = lon*111.11 / -lat*111.11).
        for (name, lon, lat, kind) in [
            ("Moa (laterita)", -74.94f32, 20.66f32, crate::urbanism::DepositKind::Niquel),
            ("Nicaro (laterita)", -75.55, 20.71, crate::urbanism::DepositKind::Niquel),
            ("Varadero (crudo pesado)", -81.25, 23.15, crate::urbanism::DepositKind::Petroleo),
            ("Boca de Jaruco (crudo)", -81.90, 23.16, crate::urbanism::DepositKind::Petroleo),
        ] {
            deposits.0.push((
                name.to_string(),
                Vec2::new(lon * 111.11, -lat * 111.11),
                kind,
            ));
        }
        println!(
            "[START] {slug}: {} áreas + {} particiones políticas, {} trazos, {} yacimientos",
            areas.list.len(),
            partitions.list.len(),
            net.paths.len(),
            deposits.0.len()
        );
    }

    flag.loaded = true;
    grid.dirty = true;
    net.dirty = true;
}

// === M15.7i — the start births PRODUCTION (fiscal-circle ruling) ===============
// Real 1959 Matanzas was a sugar powerhouse; a start owning cities, ports
// and 3,400 road strokes but ZERO producing Económicas is a post-apocalypse
// that invoices $0 with every bill running (and obras made the burn-only
// bootstrap cost months). So the start births production exactly like it
// births everything else: a share of campo-partition land born as DEVELOPED
// Caña Económicas clustered around real centrales, born decided and BUILT
// (no obras), wired to the already-loaded OSM network — flows solve day 1.

/// Share of campo-partition land born planted (first-guess → ledger; the
/// feel session's "room to improve" knob).
const BORN_CANA_SHARE: f32 = 0.40;

/// Real Matanzas centrales as placement hints (name, lon, lat) — snapped
/// to the best free buildable cell within reach; the cane belt grows
/// around them (closest campos plant first).
const CENTRALES: [(&str, f32, f32); 5] = [
    ("Central Australia", -81.13, 22.56),
    ("Central Tinguaro", -80.95, 22.73),
    ("Central Espana Republicana", -81.01, 22.78),
    ("Central Jose Smith Comas", -81.19, 22.99),
    ("Central Santa Amalia", -81.36, 22.81),
];

/// Runs once the suitability layer exists (a few frames after the loader —
/// planting must gate on the SAME per-cell rule as develop/growth). Placed
/// after demo_paint in the chain so the demo's carves keep their ground.
pub fn birth_production(
    mut grid: ResMut<ZoneGrid>,
    mut areas: ResMut<Areas>,
    partitions: Res<Partitions>,
    deposits: Res<Deposits>,
    suit: Option<Res<crate::suitability::Suitability>>,
    mut flag: ResMut<StartState>,
) {
    if !flag.loaded || flag.production_born || areas.list.is_empty() {
        return;
    }
    // PPV_ECON_TEST=cut needs a controlled small topology to isolate a
    // source island; the born cane belt makes every source part of one
    // giant connected region (the test's own guard fires). The flow-cut
    // harness opts out of inherited production — it verifies M3 routing,
    // not the M15.7 start state (measured separately by the PPV_LEDGER runs).
    if std::env::var("PPV_ECON_TEST").is_ok() {
        flag.production_born = true;
        return;
    }
    let Some(suit_res) = suit else { return };
    flag.production_born = true;
    let suit = Some(&*suit_res);
    let cols = grid.cols;
    let free = |grid: &ZoneGrid, i: usize| {
        !grid.water[i] && grid.area[i] == 0 && grid.zones[i] == crate::urbanism::Zone::Empty
    };
    let new_area = |areas: &mut Areas,
                    name: String,
                    exploit: Exploit,
                    partition_id: u16,
                    division_id: u16|
     -> usize {
        let idx = areas.list.len();
        areas.list.push(AreaDef {
            name,
            kind: AreaKind::Economica,
            traits: 0,
            division_id,
            partition_id,
            host_area_id: None,
            ledger: Ledger::default(),
            growth: GrowthMode::Organico,
            color: exploit.color(),
            connected: false,
            exploit: Some(exploit),
            boundary: None,
        });
        idx
    };

    // --- 1. Centrales: snap each hint to the best free buildable cell
    //        within 6 km, stamp a ~3x3 footprint, born grinding.
    let mut central_pos: Vec<Vec2> = Vec::new();
    let mut born_mills = 0usize;
    for (name, lon, lat) in CENTRALES {
        let hint = Vec2::new(lon * 111.11, -lat * 111.11);
        let Some((hc, hr)) = grid.cell_at_world(hint.x, hint.y) else {
            continue;
        };
        let rad = (6.0 / crate::urbanism::CELL) as i32;
        let mut best: Option<(usize, f32)> = None;
        for dr in -rad..=rad {
            for dc in -rad..=rad {
                let (c, r) = (hc as i32 + dc, hr as i32 + dr);
                if c < 0 || r < 0 || c >= cols as i32 || r >= grid.rows as i32 {
                    continue;
                }
                let (c, r) = (c as usize, r as usize);
                let i = r * cols + c;
                if !free(&grid, i)
                    || !crate::urbanism::exploit_cell_ok(suit, &deposits, Exploit::Central, c, r)
                {
                    continue;
                }
                let sc = suit
                    .map(|s| s.score(c, r, crate::suitability::Score::Buildable))
                    .unwrap_or(1.0)
                    - hint.distance(Vec2::new(
                        crate::urbanism::X0 + (c as f32 + 0.5) * crate::urbanism::CELL,
                        crate::urbanism::Z0 + (r as f32 + 0.5) * crate::urbanism::CELL,
                    )) * 0.02; // prefer near the historical spot
                if best.map_or(true, |(_, b)| sc > b) {
                    best = Some((i, sc));
                }
            }
        }
        let Some((seed, _)) = best else {
            println!("[START] M15.7: sin sitio libre para {} — omitido", name);
            continue;
        };
        let (sc0, sr0) = (seed % cols, seed / cols);
        let idx = new_area(
            &mut areas,
            name.to_string(),
            Exploit::Central,
            grid.partition[seed],
            grid.division[seed],
        );
        for dr in -1i32..=1 {
            for dc in -1i32..=1 {
                let (c, r) = (sc0 as i32 + dc, sr0 as i32 + dr);
                if c < 0 || r < 0 || c >= cols as i32 || r >= grid.rows as i32 {
                    continue;
                }
                let (c, r) = (c as usize, r as usize);
                let i = r * cols + c;
                if free(&grid, i)
                    && crate::urbanism::exploit_cell_ok(suit, &deposits, Exploit::Central, c, r)
                {
                    grid.area[i] = (idx + 1) as u16;
                    grid.zones[i] = crate::urbanism::Zone::Farm;
                    grid.developed[i] = true;
                    grid.bump_active(c, r);
                }
            }
        }
        central_pos.push(Vec2::new(
            crate::urbanism::X0 + (sc0 as f32 + 0.5) * crate::urbanism::CELL,
            crate::urbanism::Z0 + (sr0 as f32 + 0.5) * crate::urbanism::CELL,
        ));
        born_mills += 1;
    }

    // --- 2. The cane belt: campo partitions plant (their qualifying free
    //        cells become ONE developed Caña área each), closest-to-a-
    //        central first, until the born share of campo land is reached.
    let Some((bc0, br0, bc1, br1)) = grid.active else {
        return;
    };
    let np = partitions.list.len();
    let mut cells_by_part: Vec<Vec<usize>> = vec![Vec::new(); np];
    let mut land_by_part = vec![0usize; np];
    let mut centroid = vec![(Vec2::ZERO, 0u32); np];
    for r in br0..=br1 {
        for c in bc0..=bc1 {
            let i = r * cols + c;
            let p = grid.partition[i] as usize;
            if p == 0 || grid.water[i] {
                continue;
            }
            let pi = p - 1;
            if partitions.list[pi].kind != PartitionKind::Campo {
                continue;
            }
            land_by_part[pi] += 1;
            centroid[pi].0 += Vec2::new(
                crate::urbanism::X0 + (c as f32 + 0.5) * crate::urbanism::CELL,
                crate::urbanism::Z0 + (r as f32 + 0.5) * crate::urbanism::CELL,
            );
            centroid[pi].1 += 1;
            if free(&grid, i)
                && crate::urbanism::exploit_cell_ok(suit, &deposits, Exploit::Cana, c, r)
            {
                cells_by_part[pi].push(i);
            }
        }
    }
    let total_land: usize = land_by_part.iter().sum();
    let target = (total_land as f32 * BORN_CANA_SHARE) as usize;
    let near_central = |pi: usize| -> f32 {
        let (sum, cnt) = centroid[pi];
        if cnt == 0 {
            return f32::INFINITY;
        }
        let c = sum / cnt as f32;
        central_pos
            .iter()
            .map(|p| p.distance(c))
            .fold(f32::INFINITY, f32::min)
    };
    let mut order: Vec<usize> = (0..np).filter(|&pi| !cells_by_part[pi].is_empty()).collect();
    order.sort_by(|&a, &b| near_central(a).total_cmp(&near_central(b)));
    let mut planted = 0usize;
    let mut born_fields = 0usize;
    for pi in order {
        if planted >= target {
            break;
        }
        let first = cells_by_part[pi][0];
        let idx = new_area(
            &mut areas,
            format!("Cana de {}", partitions.list[pi].name),
            Exploit::Cana,
            (pi + 1) as u16,
            grid.division[first],
        );
        for &i in &cells_by_part[pi] {
            grid.area[i] = (idx + 1) as u16;
            grid.zones[i] = crate::urbanism::Zone::Farm;
            grid.developed[i] = true;
            planted += 1;
        }
        born_fields += 1;
    }
    grid.dirty = true;
    println!(
        "[START] M15.7: nace produciendo — {} centrales + {} campos de cana ({} celdas, {:.0}% del campo; objetivo {:.0}%)",
        born_mills,
        born_fields,
        planted,
        100.0 * planted as f32 / total_land.max(1) as f32,
        BORN_CANA_SHARE * 100.0
    );
}
