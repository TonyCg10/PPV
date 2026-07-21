//! PPV_DEMO: the scripted demo scene + regression probes (M15.4).

use super::*;

/// PPV_DEMO=1 (2b): exercise the convertible-space loop on the REAL start
/// state — carve a star city on Cárdenas farmland, connect it with a stroke,
/// develop the neighbouring campo as cane. Growth then fills the star over
/// the next ticks if the chain works.
#[allow(clippy::too_many_arguments)]
pub(crate) fn demo_paint(
    mut grid: ResMut<ZoneGrid>,
    mut net: ResMut<RoadNetwork>,
    mut done: Local<bool>,
    mut areas: ResMut<Areas>,
    mut partitions: ResMut<Partitions>,
    mut divisions: ResMut<Divisions>,
    mut undo_stack: ResMut<UndoStack>,
    suit: Option<Res<crate::suitability::Suitability>>,
    deposits: Res<Deposits>,
    startstate: Res<crate::startstate::StartState>,
    mut pending: ResMut<PendingBoundary>,
    mut tool: ResMut<PaintTool>,
    mut treasury: ResMut<crate::economy::Treasury>,
    mut obras: ResMut<crate::economy::Obras>,
    mut status: ResMut<Status>,
) {
    if *done || !grid.ready || std::env::var("PPV_DEMO").is_err() {
        return;
    }
    if !startstate.loaded {
        println!("[URBAN] DEMO 2b necesita el start state (tools/10)");
        *done = true;
        return;
    }
    // The demo carves onto suitability-gated farmland: wait for the layer.
    if suit.is_none() {
        return;
    }
    *done = true;

    // 1. Carve a star-boundary Urbana on the plain SW of Cárdenas. A NEW
    //    area: with the start state loaded, select-latest-of-kind would grab
    //    a real town instead.
    let centre = Vec2::new(-9034.0, -2566.0);
    let ciudad = areas.create(AreaKind::Urbana);
    commit_boundary(
        stamp_polygon(StampShape::Estrella, centre, 3.0),
        ciudad,
        &mut areas,
        &mut grid,
        suit.as_deref(),
        &deposits,
        false,
        &mut undo_stack,
        &mut status,
    );

    // 2. Connect it to Cárdenas with a stroke (endpoints magnet-snap; the
    //    clip rule plugs it into both areas instead of crossing them).
    let added = finalize_road(
        &[
            centre + Vec2::new(0.3, -0.4),
            Vec2::new(-9028.0, -2562.5),
            Vec2::new(-9022.6, -2560.2),
        ],
        &mut net,
        &mut grid,
        &areas,
        false,
    );
    if added > 0 {
        // Demo roads are state setup, not spending — cost 0.
        undo_stack.0.push(UndoAction::Roads { count: added, cost: 0.0 });
    }

    // 3. Political polygon verb (2026-07-17): carve a NEW Municipio by
    //    closed boundary straddling the coast — water clips it alone, and
    //    the cells repaint from their old municipio (repartition, 08).
    let pidx = partitions.create(PartitionKind::Municipio, "Municipio Nuevo".into());
    commit_political_boundary(
        stamp_polygon(StampShape::Cuadrado, Vec2::new(-9042.0, -2560.0), 4.0),
        PoliticalTarget::Partition((pidx + 1) as u16),
        "Municipio Nuevo",
        &mut grid,
        &mut undo_stack,
        &mut status,
    );
    partitions.active = None;

    // 3b. M0.5 follow-up smoke test: carve a NEW DIVISION over the Varadero
    //     peninsula — flipped cells must DROP straddling municipios (the
    //     hierarchy rule) and thin coastal slivers absorb into the claim.
    let didx = divisions.list.len();
    divisions.list.push(DivisionDef {
        name: "Peninsula Demo".into(),
        color: division_color(didx),
    });
    commit_political_boundary(
        stamp_polygon(StampShape::Cuadrado, Vec2::new(-9025.0, -2569.0), 6.0),
        PoliticalTarget::Division((didx + 1) as u16),
        "Peninsula Demo",
        &mut grid,
        &mut undo_stack,
        &mut status,
    );
    divisions.active = None;

    // 3c. M0.5 BUG REPRO (2026-07-17, Toni): carve a test division inland,
    //     then a partition straddling its border whose FIRST vertex is on the
    //     OTHER side (exactly what a snapped vertex does). Majority-vote anchor
    //     must keep the partition in the division it was mostly drawn in, not
    //     spill across into the neighbour ("looks like Matanzas" bug).
    let da = divisions.list.len();
    divisions.list.push(DivisionDef {
        name: "DivPrueba".into(),
        color: division_color(da),
    });
    commit_political_boundary(
        stamp_polygon(StampShape::Cuadrado, Vec2::new(-9085.0, -2558.0), 5.0),
        PoliticalTarget::Division((da + 1) as u16),
        "DivPrueba",
        &mut grid,
        &mut undo_stack,
        &mut status,
    );
    let dprueba = (da + 1) as u16;
    let ptest = partitions.create(PartitionKind::Municipio, "ParticionPrueba".into());
    let ptid = (ptest + 1) as u16;
    commit_political_boundary(
        vec![
            Vec2::new(-9078.0, -2558.0), // FIRST vertex in the neighbour division
            Vec2::new(-9088.0, -2562.0),
            Vec2::new(-9088.0, -2554.0),
            Vec2::new(-9082.0, -2554.0),
            Vec2::new(-9082.0, -2562.0),
        ],
        PoliticalTarget::Partition(ptid),
        "ParticionPrueba",
        &mut grid,
        &mut undo_stack,
        &mut status,
    );
    partitions.active = None;
    let (mut in_div, mut spill) = (0usize, 0usize);
    for i in 0..grid.partition.len() {
        if grid.partition[i] == ptid {
            if grid.division[i] == dprueba {
                in_div += 1;
            } else {
                spill += 1;
            }
        }
    }
    println!(
        "[URBAN] DEMO repro anclaje: {} celdas en DivPrueba, {} derramadas fuera (debe ser 0)",
        in_div, spill
    );
    // Global invariant (director/08): no partition may span two REAL
    // divisions (division 0 = unassigned no-man's-land doesn't count — a
    // coastal municipio legitimately owns un-divisioned cays).
    let mut part_divs: std::collections::HashMap<u16, std::collections::HashSet<u16>> =
        Default::default();
    if let Some((bc0, br0, bc1, br1)) = grid.active {
        for r in br0..=br1 {
            for c in bc0..=bc1 {
                let i = r * grid.cols + c;
                let (p, d) = (grid.partition[i], grid.division[i]);
                if p != 0 && d != 0 {
                    part_divs.entry(p).or_default().insert(d);
                }
            }
        }
    }
    let spanning = part_divs.values().filter(|ds| ds.len() > 1).count();
    println!(
        "[URBAN] DEMO invariante: {} particiones abarcan >1 division real (debe ser 0)",
        spanning
    );

    // 3d. M0.5 BORDER BUG REPRO (2026-07-17, Toni: "creating a new partition
    //     doesn't show the border between"): two ADJACENT partitions whose ids
    //     collide on the alpha id%8 band (8 apart) shared an INVISIBLE seam.
    //     The per-id RGB nudge (id_tint) must give them different colours so
    //     the pen draws it. Assert their stored paint colours differ.
    let adj_a = partitions.create(PartitionKind::Municipio, "AdyacenteA".into());
    commit_political_boundary(
        stamp_polygon(StampShape::Cuadrado, Vec2::new(-9103.0, -2556.0), 3.0),
        PoliticalTarget::Partition((adj_a + 1) as u16),
        "AdyacenteA",
        &mut grid,
        &mut undo_stack,
        &mut status,
    );
    for f in 0..7 {
        partitions.create(PartitionKind::Municipio, format!("relleno{f}"));
    }
    let adj_b = partitions.create(PartitionKind::Municipio, "AdyacenteB".into());
    commit_political_boundary(
        stamp_polygon(StampShape::Cuadrado, Vec2::new(-9097.0, -2556.0), 3.0),
        PoliticalTarget::Partition((adj_b + 1) as u16),
        "AdyacenteB",
        &mut grid,
        &mut undo_stack,
        &mut status,
    );
    partitions.active = None;
    let (ida, idb) = (adj_a + 1, adj_b + 1);
    let (ta, tb) = (id_tint(ida), id_tint(idb));
    let alpha_collide = ida % 8 == idb % 8;
    let rgb_dist = ((ta[0] - tb[0]).powi(2) + (ta[1] - tb[1]).powi(2) + (ta[2] - tb[2]).powi(2)).sqrt();
    println!(
        "[URBAN] DEMO repro borde: ids {} y {} (alpha colisiona: {}), distancia rgb {:.3} (>0.02 dibuja el borde: {})",
        ida, idb, alpha_collide, rgb_dist, rgb_dist > 0.02
    );

    // 3e. Puerto revamp (2026-07-17): a port is now a NORMAL area carved on a
    //     harbor zone, then grown like the rest. Carve a Puerto footprint over
    //     the Matanzas bay anchor (land within the harbor zone, no water) and
    //     confirm it took cells.
    if let Some(s) = suit.as_deref() {
        if let Some(bay) = s
            .anchors
            .iter()
            .find(|a| a.world.distance(Vec2::new(-9063.0, -2560.0)) < 15.0)
        {
            let puerto = areas.create(AreaKind::Puerto);
            commit_boundary(
                stamp_polygon(StampShape::Cuadrado, bay.world, 1.5),
                puerto,
                &mut areas,
                &mut grid,
                Some(s),
                &deposits,
                false,
                &mut undo_stack,
                &mut status,
            );
            let pid = (puerto + 1) as u16;
            let pcells = grid.area.iter().filter(|a| **a == pid).count();
            println!(
                "[URBAN] DEMO repro puerto: {} celdas de puerto delimitadas en la bahia (debe ser >0)",
                pcells
            );
        }
    }

    // 4. Director/08 loop: found an ECONÓMICA over bare campo-partition land
    //    beside the stroke and develop it as cane — only qualifying soil
    //    cells fill (per-cell gate), feeding the network -> the star grows.
    let eco_centre = Vec2::new(-9030.5, -2563.2);
    let eco = areas.create(AreaKind::Economica);
    commit_boundary(
        stamp_polygon(StampShape::Cuadrado, eco_centre, 2.0),
        eco,
        &mut areas,
        &mut grid,
        suit.as_deref(),
        &deposits,
        false,
        &mut undo_stack,
        &mut status,
    );
    develop_area(
        eco,
        Exploit::Cana,
        &mut areas,
        &mut grid,
        suit.as_deref(),
        &deposits,
        &mut treasury,
        &mut status,
    );
    // M15.6 step 0 probe: the RECONVERSION verb (delimit-then-decide) —
    // switch the fresh cane field to Cultivos and back. Development must
    // survive only where the new exploit qualifies (both directions here:
    // farmable soil qualifies for both), and the área must end as Cana so
    // the downstream chain probes (Central -> Azucar) stay valid.
    for flip in [Exploit::Cultivos, Exploit::Cana] {
        develop_area(
            eco,
            flip,
            &mut areas,
            &mut grid,
            suit.as_deref(),
            &deposits,
            &mut treasury,
            &mut status,
        );
    }
    println!(
        "[URBAN] DEMO reconversion: exploit final {:?} (debe ser Cana)",
        areas.list[eco].exploit
    );
    // 5. M0.5 wand smoke test: find real forest near the demo scene, let the
    //    wand PROPOSE its boundary, commit it as a Madera económica — the
    //    whole flood -> contour-trace -> clip-to-qualifying chain in one go.
    if let Some(s) = suit.as_deref() {
        let mut seed = None;
        'find: for r in 128..288 {
            for c in 1760..2000 {
                if carve_claims_cell(
                    &grid,
                    Some(s),
                    &deposits,
                    AreaKind::Economica,
                    Some(Exploit::Madera),
                    c,
                    r,
                    false,
                ) {
                    seed = Some((c, r));
                    break 'find;
                }
            }
        }
        if let Some((c, r)) = seed {
            match wand_propose(&grid, Some(s), &deposits, AreaKind::Economica, Some(Exploit::Madera), c, r)
            {
                Ok(poly) => {
                    println!("[URBAN] DEMO varita: {} vertices propuestos", poly.len());
                    let mad = areas.create(AreaKind::Economica);
                    areas.list[mad].exploit = Some(Exploit::Madera);
                    areas.list[mad].color = Exploit::Madera.color();
                    commit_boundary(
                        poly,
                        mad,
                        &mut areas,
                        &mut grid,
                        suit.as_deref(),
                        &deposits,
                        false,
                        &mut undo_stack,
                        &mut status,
                    );
                }
                Err(e) => println!("[URBAN] DEMO varita fallo: {}", e),
            }
        } else {
            println!("[URBAN] DEMO varita: sin bosque apto en la ventana de prueba");
        }
    }
    // 6. M0.5 snap probe: find a real division frontier, drop a point 0.4 km
    //    off it and confirm snap_to_frontier pins it onto the exact interface.
    'probe: for r in 1..grid.rows - 1 {
        for c in 1..grid.cols - 1 {
            let i = r * grid.cols + c;
            if grid.water[i] || grid.division[i] == 0 {
                continue;
            }
            let j = i + 1;
            if grid.division[j] != 0 && grid.division[j] != grid.division[i] && !grid.water[j] {
                let edge_x = X0 + (c as f32 + 1.0) * CELL;
                let edge_z = Z0 + (r as f32 + 0.5) * CELL;
                let off = Vec2::new(edge_x - 0.4, edge_z + 0.1); // 0.4 km inside
                if let Some(sp) = snap_to_frontier(&grid, off, Tool::Division) {
                    println!(
                        "[URBAN] DEMO iman: punto ({:.2},{:.2}) -> clavado ({:.2},{:.2}), a {:.3} km de la frontera (borde x={:.2})",
                        off.x, off.y, sp.x, sp.y, (sp.x - edge_x).abs(), edge_x
                    );
                }
                break 'probe;
            }
        }
    }
    // 7. M9/M10/M11 DEMO: the chain, the ration and the ZEE.
    //    a) Cultivos field SW of the star city — the ration's local supply.
    let cult = areas.create(AreaKind::Economica);
    areas.list[cult].exploit = Some(Exploit::Cultivos);
    areas.list[cult].color = Exploit::Cultivos.color();
    areas.list[cult].name = format!("{} (Cultivos)", areas.list[cult].name);
    commit_boundary(
        stamp_polygon(StampShape::Cuadrado, centre + Vec2::new(-5.0, 3.0), 2.0),
        cult,
        &mut areas,
        &mut grid,
        suit.as_deref(),
        &deposits,
        false,
        &mut undo_stack,
        &mut status,
    );
    //    b) Central azucarero between the cane campo and Cárdenas — the
    //    two-leg decision made flesh (cana -> central -> puerto as Azucar).
    let central = areas.create(AreaKind::Economica);
    areas.list[central].exploit = Some(Exploit::Central);
    areas.list[central].color = Exploit::Central.color();
    areas.list[central].name = format!("{} (Central)", areas.list[central].name);
    commit_boundary(
        stamp_polygon(StampShape::Cuadrado, centre + Vec2::new(3.0, 1.5), 1.0),
        central,
        &mut areas,
        &mut grid,
        suit.as_deref(),
        &deposits,
        false,
        &mut undo_stack,
        &mut status,
    );
    //    c) Petroleo on the Varadero heavy-crude deposit + a Refineria
    //    beside it (import substitution: crudo -> the fuel reserve).
    let petro = areas.create(AreaKind::Economica);
    areas.list[petro].exploit = Some(Exploit::Petroleo);
    areas.list[petro].color = Exploit::Petroleo.color();
    areas.list[petro].name = format!("{} (Petroleo)", areas.list[petro].name);
    let crude = Vec2::new(-81.25 * 111.11, -23.15 * 111.11);
    commit_boundary(
        stamp_polygon(StampShape::Cuadrado, crude, 2.0),
        petro,
        &mut areas,
        &mut grid,
        suit.as_deref(),
        &deposits,
        false,
        &mut undo_stack,
        &mut status,
    );
    let refi = areas.create(AreaKind::Economica);
    areas.list[refi].exploit = Some(Exploit::Refineria);
    areas.list[refi].color = Exploit::Refineria.color();
    areas.list[refi].name = format!("{} (Refineria)", areas.list[refi].name);
    commit_boundary(
        stamp_polygon(StampShape::Cuadrado, crude + Vec2::new(-2.5, 1.5), 0.8),
        refi,
        &mut areas,
        &mut grid,
        suit.as_deref(),
        &deposits,
        false,
        &mut undo_stack,
        &mut status,
    );
    for (label, ai) in [("cultivos", cult), ("central", central), ("petroleo", petro), ("refineria", refi)] {
        let id = (ai + 1) as u16;
        let n = grid.area.iter().filter(|a| **a == id).count();
        println!("[URBAN] DEMO M9/M10 {}: {} celdas", label, n);
    }
    //    d) M11 probe: the partition under the star city becomes a Zona
    //    Especial — growth there should charge 60% and yield 115%.
    if let Some((pc, pr)) = grid.cell_at_world(centre.x, centre.y) {
        let pid = grid.partition[pr * grid.cols + pc];
        if let Some(pdef) = pid.checked_sub(1).and_then(|p| partitions.list.get_mut(p as usize)) {
            pdef.kind = PartitionKind::Especial;
            pdef.color = partition_color(PartitionKind::Especial);
            println!(
                "[URBAN] DEMO ZEE: particion '{}' ahora Especial (desarrollo -40%, produccion +15%)",
                pdef.name
            );
        }
    }
    //    d2) M15.9 BUROCRACIA probe (pure-function, deterministic): a Campo
    //    office administering 100 urban cells is badly mismatched; the three
    //    responses each measurably move the number. Verifies partition_admin
    //    without a full solve.
    {
        use crate::economy::partition_admin;
        let mixed = [100u32, 0, 0, 0]; // 100 urban cells under...
        let (tol_cost, tol_mm) = partition_admin(PartitionKind::Campo, false, mixed);
        let (inv_cost, inv_mm) = partition_admin(PartitionKind::Campo, true, mixed); // INVEST
        let (sub_cost, sub_mm) = partition_admin(PartitionKind::Metro, false, mixed); // SUBDIVIDE (right kind)
        println!(
            "[URBAN] DEMO BUROCRACIA (100 urb): tolera Campo ${:.0} x{:.2} | reforzada ${:.0} x{:.2} | subdivide->Metro ${:.0} x{:.2}",
            tol_cost, tol_mm, inv_cost, inv_mm, sub_cost, sub_mm
        );
        assert!(sub_mm < tol_mm && inv_mm < tol_mm, "invest+subdivide must beat tolerate");
    }
    // 8. M15.5 OBRAS probe (skipped under PPV_BUILD=instant — nothing gates):
    //    a Cantera on the nearest real quarry deposit, force-developed as
    //    SETUP so it produces áridos from day 1, plus a short ROAD OBRA
    //    fanning out from it. Over the next game days the áridos truck to the
    //    stub and it COMPLETES — [TICKER] OBRA TERMINADA. The star city's
    //    growth cells are obras too now: they need tablones (no aserradero
    //    here) so they read SIN MATERIALES — the endogenous brake, visible.
    if !obras.instant {
        if let Some(dep) = deposits
            .0
            .iter()
            .filter(|(_, _, k)| *k == DepositKind::Cantera)
            .min_by(|a, b| a.1.distance(centre).total_cmp(&b.1.distance(centre)))
            .map(|t| t.1)
        {
            let cant = areas.create(AreaKind::Economica);
            areas.list[cant].exploit = Some(Exploit::Cantera);
            areas.list[cant].color = Exploit::Cantera.color();
            areas.list[cant].name = format!("{} (Cantera)", areas.list[cant].name);
            commit_boundary(
                stamp_polygon(StampShape::Cuadrado, dep, 1.5),
                cant,
                &mut areas,
                &mut grid,
                suit.as_deref(),
                &deposits,
                false,
                &mut undo_stack,
                &mut status,
            );
            let cid = (cant + 1) as u16;
            let mut dev = 0usize;
            for i in 0..grid.area.len() {
                if grid.area[i] == cid {
                    grid.developed[i] = true;
                    dev += 1;
                }
            }
            // A ~3 km road obra stub touching the cantera (materials reach it).
            let mut obra_n = 0usize;
            if let Some((c0, r0)) = grid.cell_at_world(dep.x, dep.y) {
                for dc in 1..=12usize {
                    let c = c0 + dc;
                    if c < grid.cols {
                        grid.mark_way(c, r0, false);
                        obras.queue_way(grid.idx(c, r0), false);
                        obra_n += 1;
                    }
                }
            }
            println!(
                "[URBAN] DEMO obras: Cantera de {} celdas desarrollada + carretera en obra de {} celdas junto al yacimiento (debe TERMINAR con aridos)",
                dev, obra_n
            );
        }
    }
    println!("[URBAN] DEMO 08: estrella urbana + economica de caña sobre el campo");

    // PPV_GHOST: leave an uncommitted stroke/polygon so a screenshot shows
    // the ghost preview that appears BEFORE commit. =road shows the road drag
    // ghost; anything else shows the open-area claim fill.
    match std::env::var("PPV_GHOST").as_deref() {
        Ok("road") => {
            tool.0 = Tool::Road;
            net.stroke = vec![
                Vec2::new(-9082.0, -2554.0),
                Vec2::new(-9078.0, -2552.0),
                Vec2::new(-9074.0, -2553.0),
                Vec2::new(-9070.0, -2550.0),
                Vec2::new(-9066.0, -2551.0),
            ];
            println!("[URBAN] DEMO ghost: trazo de carretera sin soltar para captura");
        }
        Ok(_) => {
            let g = areas.create(AreaKind::Urbana);
            areas.active = Some(g);
            tool.0 = Tool::Area;
            pending.pts = vec![
                Vec2::new(-9082.0, -2556.0),
                Vec2::new(-9074.0, -2556.0),
                Vec2::new(-9074.0, -2549.0),
                Vec2::new(-9082.0, -2549.0),
            ];
            println!("[URBAN] DEMO ghost: poligono de area abierto (sin confirmar) para captura");
        }
        Err(_) => {}
    }

    // Debug: dump the area layer as PGM (area id * 60 for contrast).
    if let Ok(path) = std::env::var("PPV_DUMP_AREAS") {
        let mut buf = format!("P5\n{} {}\n255\n", grid.cols, grid.rows).into_bytes();
        buf.extend(grid.area.iter().map(|a| (*a as usize * 60).min(255) as u8));
        let _ = std::fs::write(&path, buf);
        println!("[URBAN] Area dump -> {}", path);
    }
}

// === SIM TICK: connectivity -> supply -> growth ================================
