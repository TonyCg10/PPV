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
pub(crate) fn update_stats_panel(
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

/// M11: show/refresh the selected-partition panel — its kind, what the
/// kind DOES, and how much of the country's admin drag it carries.
pub(crate) fn update_partition_panel(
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
