//! Button dispatch + area verbs: convert, develop, highlight (M15.4).

use super::*;

#[allow(clippy::too_many_arguments)]
pub(crate) fn ui_buttons(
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
        ResMut<crate::market::ShowMarket>,
    ),
) {
    let (mut treasury, mut overlays, mut upgrades, mut maint) = econ;
    let (mut food_policy, mut techst, mut ticker, clock) = natl;
    let (mut plans, mut draft, mut show_stats, flowres, mut show_market) = plansets;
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
                let msg = match kind {
                    AreaKind::Puerto => {
                        let n = suit.as_ref().map(|s| s.anchors.len()).unwrap_or(0);
                        format!(
                            "Nuevo puerto: {} — dibuja su limite DENTRO de una bahía que BRILLA ({} disponibles); crece como las demás",
                            areas.list[idx].name, n
                        )
                    }
                    // M15.6 step 0: delimit-then-decide — the exploit choice
                    // moved to the select panel, informed by the área's own
                    // cell data (Guia Pin inspects the map before carving).
                    AreaKind::Economica => format!(
                        "Nueva economica: {} — delimita en tierra libre; al Elegirla decides que extrae o fabrica (Guia = inspeccion previa)",
                        areas.list[idx].name
                    ),
                    AreaKind::Urbana => format!(
                        "Nueva area: {} — dibuja su limite (clic vertices, cerrar en el 1o)",
                        areas.list[idx].name
                    ),
                };
                say(&mut status, msg);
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
            UiTool::MarketToggle => {
                show_market.0 = !show_market.0;
                say(
                    &mut status,
                    if show_market.0 {
                        "Mercado: ON — precios, cupos, canales y ordenes de importacion del dia"
                    } else {
                        "Mercado: OFF"
                    },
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
            UiTool::ObrasToggle => {
                overlays.obras = !overlays.obras;
                say(
                    &mut status,
                    if overlays.obras {
                        "Obras: ON — marcas ocre = celdas en construccion (gris = sin materiales)"
                    } else {
                        "Obras: OFF"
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
            UiTool::AdminReinforce(on) => match partitions.active {
                None => say(
                    &mut status,
                    "Elige una particion primero (Alt+clic con la herramienta Particion)",
                ),
                Some(p) => {
                    partitions.list[p].reinforced = *on;
                    let name = partitions.list[p].name.clone();
                    say(
                        &mut status,
                        if *on {
                            format!(
                                "{}: oficina REFORZADA (+{}/dia) — absorbe casi toda la penalizacion por mezcla de tipo",
                                name,
                                crate::economy::fmt_money(crate::economy::REINFORCE_COST_DAY)
                            )
                        } else {
                            format!("{}: oficina Base — paga solo lo que su tipo administra bien", name)
                        },
                    );
                }
            },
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
pub(crate) fn develop_area(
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
    for &i in &cells {
        let (c, r) = (i % grid.cols, i / grid.cols);
        // M15.6: ONE per-cell rule (score floor + deposit reach) — the
        // deposit wall moved here from carve time (delimit-then-decide).
        if !exploit_cell_ok(suit, deposits, e, c, r) {
            continue;
        }
        let sc = suit.map(|s| s.score(c, r, e.score())).unwrap_or(1.0);
        qualified += 1;
        if best.map_or(true, |(_, b)| sc > b) {
            best = Some((i, sc));
        }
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
    // M15.6 step 0: SWITCHING a decided área is the reallocation verb (the
    // quota wall's missing answer — cupo LLENO now has a click response).
    // Development survives only where the NEW exploit qualifies; the rest
    // reverts to undeveloped footprint (with obras live, regrowing it costs
    // materials again — natural retooling friction). The switch itself is
    // free in v1; the retooling-cost question is a ledger deposit.
    let old = areas.list[idx].exploit.filter(|o| *o != e);
    if let Some(old_e) = old {
        let (mut kept, mut reverted) = (0usize, 0usize);
        for &i in &cells {
            if !grid.developed[i] {
                continue;
            }
            let ok = exploit_cell_ok(suit, deposits, e, i % grid.cols, i / grid.cols);
            if ok {
                kept += 1;
            } else {
                grid.developed[i] = false;
                reverted += 1;
            }
        }
        let a = &mut areas.list[idx];
        a.exploit = Some(e);
        a.color = e.color();
        grid.dirty = true;
        say(
            status,
            format!(
                "{} reconvertida: {} -> {} — {} celdas siguen desarrolladas, {} vuelven a solar ({}/{} aptas; creceran de nuevo)",
                name,
                old_e.label(),
                e.label(),
                kept,
                reverted,
                qualified,
                cells.len()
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
pub(crate) fn ui_highlight(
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
    show_market_res: Res<crate::market::ShowMarket>,
    menu: Res<ExploitMenu>,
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
            UiTool::NewArea(_) => (BTN_BG_NEWAREA, false),
            // Lit while the Area tool is armed (that IS expand mode when the
            // target already exists).
            UiTool::Expand => (BTN_BG_NEWAREA, tool.0 == Tool::Area),
            UiTool::NewDivision => (BTN_BG_NEWDIV, false),
            UiTool::Brush(size) => (BTN_BG, brush.0 == *size),
            UiTool::Wand => (BTN_BG, pending.wand),
            UiTool::SnapToggle => (BTN_BG, snap.0),
            UiTool::Stamp(_) | UiTool::Convert(_) => (BTN_BG, false),
            // M15.6 step 0: the Extraer/Manufactura menu grays out options
            // with nothing to offer on the selected área (0 qualifying
            // cells — bad soil or deposit out of reach). update_panel keeps
            // the ExploitMenu viability in sync with the selection.
            UiTool::DoExploit(e) => (
                if menu.area.is_some() && menu.cells[menu_idx(*e)] == 0 {
                    BTN_BG_DISABLED
                } else {
                    BTN_BG
                },
                false,
            ),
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
            UiTool::AdminReinforce(on) => (
                BTN_BG,
                partitions_res
                    .active
                    .is_some_and(|p| partitions_res.list[p].reinforced == *on),
            ),
            UiTool::EstadoToggle => (BTN_BG, overlays.estado),
            UiTool::ObrasToggle => (BTN_BG, overlays.obras),
            UiTool::StatsToggle => (BTN_BG, show_stats_res.0),
            UiTool::MarketToggle => (BTN_BG, show_market_res.0),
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
