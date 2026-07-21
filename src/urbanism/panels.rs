//! Live text panels: status line, select panel, stats, policy, partition, chip (M15.4).

use super::*;

/// Mirror the Status resource into the on-screen line (ASCII-safe).
pub(crate) fn update_status_text(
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
pub(crate) fn update_panel(
    areas: Res<Areas>,
    flow: Res<crate::economy::FlowState>,
    market: Res<crate::market::WorldMarket>,
    popres: Res<crate::economy::Population>,
    obras: Res<crate::economy::Obras>,
    grid: Res<ZoneGrid>,
    suit: Option<Res<crate::suitability::Suitability>>,
    deposits: Res<Deposits>,
    mut menu: ResMut<ExploitMenu>,
    refs: Res<UiRefs>,
    mut nodes: Query<&mut Node>,
    mut texts: Query<&mut Text>,
) {
    if !areas.is_changed() && !flow.is_changed() && !obras.is_changed() {
        return;
    }
    // M15.6 step 0: keep the Extraer/Manufactura viability in sync with the
    // SELECTION (recomputing 11 channels x N cells every flow solve would
    // scan for nothing — the área's soil doesn't move).
    let menu_target = areas
        .active
        .filter(|&i| areas.list[i].kind == AreaKind::Economica);
    if menu.area != menu_target {
        menu.area = menu_target;
        menu.cells = [0; 11];
        menu.tons = [0.0; 11];
        if let Some(sel) = menu_target {
            let id = (sel + 1) as u16;
            if let Some((bc0, br0, bc1, br1)) = grid.active {
                for r in br0..=br1 {
                    for c in bc0..=bc1 {
                        if grid.area[r * grid.cols + c] != id {
                            continue;
                        }
                        for (k, e) in ALL_EXPLOITS.iter().enumerate() {
                            if !exploit_cell_ok(suit.as_deref(), &deposits, *e, c, r) {
                                continue;
                            }
                            menu.cells[k] += 1;
                            // Extraction projects Σ suitability (what the
                            // census pays); a mill projects grind capacity.
                            menu.tons[k] += if e.is_mill() {
                                crate::market::MILL_IN_PER_CELL
                            } else {
                                suit.as_deref()
                                    .map(|s| s.score(c, r, e.score()))
                                    .unwrap_or(1.0)
                            };
                        }
                    }
                }
            }
        }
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
                        // M15.6 step 0: the informed menu — what THIS soil
                        // offers, per option, before (or instead of) any
                        // flow lines. Undecided área: the menu IS the panel.
                        if menu.area == Some(i) {
                            let fmt_opts = |mills: bool| -> String {
                                let mut opts: Vec<(usize, &Exploit)> = ALL_EXPLOITS
                                    .iter()
                                    .enumerate()
                                    .filter(|(_, e)| e.is_mill() == mills)
                                    .map(|(k, e)| (k, e))
                                    .collect();
                                opts.sort_by(|a, b| menu.tons[b.0].total_cmp(&menu.tons[a.0]));
                                opts.iter()
                                    .filter(|(k, _)| menu.cells[*k] > 0)
                                    .take(4)
                                    .map(|(k, e)| {
                                        format!(
                                            "{} {}c {:.0}t/d",
                                            e.label(),
                                            menu.cells[*k],
                                            menu.tons[*k]
                                        )
                                    })
                                    .collect::<Vec<_>>()
                                    .join("  ")
                            };
                            let ext = fmt_opts(false);
                            let man = fmt_opts(true);
                            if a.exploit.is_none() {
                                label.push_str("\nELIGE USO (celdas aptas, t/dia proyectadas):");
                                label.push_str(&format!(
                                    "\n Extraer: {}",
                                    if ext.is_empty() { "nada apto aqui".into() } else { ext }
                                ));
                                label.push_str(&format!(
                                    "\n Manufactura: {}",
                                    if man.is_empty() { "sin suelo edificable".into() } else { man }
                                ));
                                label.push_str(
                                    "\n (botones abajo; los grises no aplican; hover = brillo)",
                                );
                            } else if !ext.is_empty() || !man.is_empty() {
                                // Decided: one compact line — the menu stays
                                // the reallocation verb when the cupo fills.
                                label.push_str(&format!(
                                    "\nReconvertir: {}{}{}",
                                    ext,
                                    if !ext.is_empty() && !man.is_empty() { "  " } else { "" },
                                    man
                                ));
                            }
                        }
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
                // M15.5: this área's development obras — how much material
                // has arrived and why it might be stalled.
                let id = (i + 1) as u16;
                let (mut cnt, mut got, mut need, mut deliv, mut reach) =
                    (0usize, 0.0f32, 0.0f32, 0.0f32, false);
                for (&iu, s) in &obras.sites {
                    if s.kind != crate::economy::ObraKind::Dev
                        || grid.area.get(iu as usize).copied() != Some(id)
                    {
                        continue;
                    }
                    cnt += 1;
                    got += s.got_ar + s.got_tb;
                    need += s.need_ar + s.need_tb;
                    deliv += s.deliv;
                    reach |= s.reachable;
                }
                if cnt > 0 {
                    label.push_str(&format!(
                        "\nEn obra: {} celda(s), materiales {:.0}/{:.0} t ({:.0} t/dia)",
                        cnt, got, need, deliv
                    ));
                    if deliv <= 0.05 {
                        label.push_str(if reach {
                            "\nSIN MATERIALES: desarrolla una Cantera/Aserradero conectada — importar por muelle es CARO"
                        } else {
                            "\nSIN RUTA de materiales: conecta la obra a una Cantera/Aserradero (tecla 5) — mientras, importa por muelle (caro)"
                        });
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
pub(crate) fn update_stats_panel(
    show: Res<crate::plans::ShowStats>,
    hist: Res<crate::plans::History>,
    plans: Res<crate::plans::Plans>,
    draft: Res<crate::plans::PlanDraft>,
    flow: Res<crate::economy::FlowState>,
    obras: Res<crate::economy::Obras>,
    popres: Res<crate::economy::Population>,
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
    // M15.8: the invisible nationals — the obras queue beyond the chip
    // count, and the population breakdown ([POB] terminal lines on screen).
    if !obras.sites.is_empty() {
        let (mut vias, mut rieles, mut devs) = (0usize, 0usize, 0usize);
        for site in obras.sites.values() {
            match site.kind {
                crate::economy::ObraKind::Road => vias += 1,
                crate::economy::ObraKind::Rail => rieles += 1,
                crate::economy::ObraKind::Dev => devs += 1,
            }
        }
        s.push_str(&format!(
            "
--- OBRAS: {} sitios (via {} / rail {} / desarrollo {})
faltan {:.0} t aridos, {:.0} t tablones",
            obras.sites.len(),
            vias,
            rieles,
            devs,
            obras.shortfall(0),
            obras.shortfall(1)
        ));
    }
    let housed: f32 = flow.pop_by.iter().sum();
    if housed > 0.5 {
        s.push_str(&format!(
            "
--- POBLACION: {:.0}k en ciudades, {:.0}k en el campo
{:+.0} migrantes/dia hacia las ciudades",
            housed / 1000.0,
            popres.rural / 1000.0,
            popres.migrants_today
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

/// M15.8: the Mercado panel — the per-good table (price with event mark,
/// sold vs cap, national production, import channels), the standing
/// orders' executions today, and the embargo state. The spreadsheet the
/// player plays against, on screen. Refreshes ~1 Hz.
pub(crate) fn update_market_panel(
    show: Res<crate::market::ShowMarket>,
    market: Res<crate::market::WorldMarket>,
    flow: Res<crate::economy::FlowState>,
    fuel: Res<crate::economy::FuelReserve>,
    areas: Res<Areas>,
    refs: Res<UiRefs>,
    mut nodes: Query<&mut Node>,
    mut texts: Query<&mut Text>,
    mut tick: Local<u32>,
) {
    *tick = tick.wrapping_add(1);
    if *tick % 30 != 0 && !show.is_changed() {
        return;
    }
    let Ok(mut node) = nodes.get_mut(refs.mpanel) else {
        return;
    };
    if !show.0 {
        node.display = Display::None;
        return;
    }
    node.display = Display::Flex;
    let Ok(mut t) = texts.get_mut(refs.mpanel_label) else {
        return;
    };
    use crate::market::{Good, GOODS};
    // National production per good (the per-área arrays, rolled up).
    let mut prod = [0.0f32; crate::market::NGOODS];
    for (ai, a) in areas.list.iter().enumerate() {
        if let Some(e) = a.exploit {
            prod[Good::from_exploit(e).idx()] +=
                flow.produced_by.get(ai).copied().unwrap_or(0.0);
        }
    }
    let mut s = format!(
        "MERCADO MUNDIAL{}",
        if fuel.embargo {
            " — EMBARGO: solo canal gris (x2.5)"
        } else {
            ""
        }
    );
    s.push_str("\nbien        venta   vendido/cupo   prod    importa b/g");
    for g in GOODS {
        let k = g.idx();
        let cap = flow.market_cap[k];
        let (ab, ag) = (market.avail(g, false), market.avail(g, true));
        if cap <= 0.0 && prod[k] <= 0.0 && ab + ag <= 0.0 {
            continue; // nothing to say about this good today
        }
        let ev = if (market.event_mult(g) - 1.0).abs() > 0.01 { "*" } else { "" };
        s.push_str(&format!(
            "\n{:<10} {:>6}{} {:>6.0}/{:<6.0} {:>6.0}   {}",
            g.label(),
            format!("${:.0}", market.sell(g)),
            ev,
            flow.market_sold[k],
            cap,
            prod[k],
            if ab + ag > 0.0 {
                format!("{:.0}/{:.0} t", ab, ag)
            } else {
                "-".into()
            }
        ));
    }
    s.push_str("\n(* = precio movido por eventos del mundo)");
    s.push_str(&format!(
        "\nORDENES hoy: fuel {}  comida {}  materiales {}",
        crate::economy::fmt_money(flow.spend_fuel),
        crate::economy::fmt_money(flow.spend_food),
        crate::economy::fmt_money(flow.spend_obras)
    ));
    if t.0 != s {
        t.0 = s;
    }
}

/// M12: the policy panel's status line — literacy, education spend,
/// focus, adopted-tech count.
pub(crate) fn update_policy_panel(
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

/// M11 + M15.8: the POLITICAL panel — a partition shows its kind,
/// modifiers and CUENTA (the director/08 rollup-ledger model, displayed
/// at last); with the Division tool a division shows ITS cuenta. Every
/// área homes to a partition/división (partition_id / division_id), so
/// the rollup is a sum over the flow arrays.
pub(crate) fn update_partition_panel(
    partitions: Res<Partitions>,
    divisions: Res<Divisions>,
    tool: Res<PaintTool>,
    areas: Res<Areas>,
    flow: Res<crate::economy::FlowState>,
    refs: Res<UiRefs>,
    mut nodes: Query<&mut Node>,
    mut texts: Query<&mut Text>,
) {
    if !partitions.is_changed()
        && !divisions.is_changed()
        && !tool.is_changed()
        && !flow.is_changed()
    {
        return;
    }
    let Ok(mut node) = nodes.get_mut(refs.ppanel) else {
        return;
    };
    // The rollup ledger: every área whose home id matches, summed.
    let cuenta = |matches: &dyn Fn(&AreaDef) -> bool| -> String {
        let (mut urb, mut eco, mut pto) = (0usize, 0usize, 0usize);
        let (mut pop, mut homes) = (0.0f32, 0.0f32);
        let (mut dem, mut asg) = (0.0f32, 0.0f32);
        let (mut prod, mut exp) = (0.0f32, 0.0f32);
        for (ai, a) in areas.list.iter().enumerate() {
            if !matches(a) {
                continue;
            }
            match a.kind {
                AreaKind::Urbana => urb += 1,
                AreaKind::Economica => eco += 1,
                AreaKind::Puerto => pto += 1,
            }
            pop += flow.pop_by.get(ai).copied().unwrap_or(0.0);
            homes += flow.housing_by.get(ai).copied().unwrap_or(0.0);
            dem += flow.demand_by.get(ai).copied().unwrap_or(0.0);
            asg += flow.assigned_by.get(ai).copied().unwrap_or(0.0);
            prod += flow.produced_by.get(ai).copied().unwrap_or(0.0);
            exp += flow.exported_by.get(ai).copied().unwrap_or(0.0);
        }
        if urb + eco + pto == 0 {
            return "\nCUENTA: sin areas dentro".to_string();
        }
        let mut s = format!(
            "\nCUENTA: {} areas ({} urb, {} eco, {} pto)",
            urb + eco + pto,
            urb,
            eco,
            pto
        );
        if homes > 0.5 {
            s.push_str(&format!("\nPob {:.0} / {:.0} casas", pop, homes));
        }
        if dem > 0.5 {
            s.push_str(&format!(
                "\nEmpleo {:.0}/{:.0}  salarios {}/d",
                asg,
                dem,
                crate::economy::fmt_money(asg as f64 * crate::market::WAGE_DAY)
            ));
        }
        if prod > 0.05 {
            s.push_str(&format!(
                "\nProduce {:.0} t/d, exporta {:.0} t/d",
                prod, exp
            ));
        }
        s
    };
    // With the Division tool, the panel speaks for the DIVISION.
    if tool.0 == Tool::Division {
        if let Some(d) = divisions.active {
            node.display = Display::Flex;
            if let Ok(mut t) = texts.get_mut(refs.ppanel_label) {
                let id = (d + 1) as u16;
                t.0 = format!(
                    "{} - Division{}",
                    ascii_safe(&divisions.list[d].name),
                    cuenta(&|a: &AreaDef| a.division_id == id)
                );
            }
            return;
        }
        node.display = Display::None;
        return;
    }
    match partitions.active {
        Some(p) => {
            node.display = Display::Flex;
            if let Ok(mut t) = texts.get_mut(refs.ppanel_label) {
                let def = &partitions.list[p];
                let id = (p + 1) as u16;
                // M15.9: the burocracia why-line — carga administrativa,
                // effective mismatch, the dominant offending content class.
                let admin = flow.part_admin_by.get(p).copied().unwrap_or(0.0);
                let mm = flow.part_mismatch_by.get(p).copied().unwrap_or(1.0);
                let classes = flow.part_class_by.get(p).copied().unwrap_or([0; 4]);
                let total: u32 = classes.iter().sum();
                let mut buro = format!(
                    "\nBurocracia {}/dia (mezcla x{:.2}{})",
                    crate::economy::fmt_money(admin as f64),
                    mm,
                    if def.reinforced { ", Reforzada" } else { "" }
                );
                if mm > 1.15 && total > 0 {
                    // Name the worst-fit class as a share (the "40% urbano
                    // en particion Campo -> x1.8" the ruling asked for).
                    let worst = crate::urbanism::CONTENT_CLASSES
                        .iter()
                        .enumerate()
                        .filter(|(_, c)| def.kind.mismatch(**c) > 1.05)
                        .max_by_key(|(k, _)| classes[*k]);
                    if let Some((k, c)) = worst {
                        if classes[k] > 0 {
                            buro.push_str(&format!(
                                "\nmezcla: {:.0}% {} en particion {} -> mas admin{}",
                                100.0 * classes[k] as f32 / total as f32,
                                c.label(),
                                def.kind.label(),
                                if mm >= crate::economy::OUTPUT_MISMATCH_AT {
                                    " y -15% produccion"
                                } else {
                                    ""
                                }
                            ));
                            buro.push_str(
                                "\nresponde: subdivide, Reforzada, o tolera (degrada, no bloquea)",
                            );
                        }
                    }
                }
                t.0 = format!(
                    "{} - {}
{}{}{}",
                    ascii_safe(&def.name),
                    def.kind.label(),
                    def.kind.mods_label(),
                    buro,
                    cuenta(&|a: &AreaDef| a.partition_id == id)
                );
            }
        }
        None => node.display = Display::None,
    }
}

/// M0.5: mirror the current paint target into the "Objetivo:" chip — the
/// one UI spot that names what Alt+clic picked / what the tool paints.
pub(crate) fn update_target_chip(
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
