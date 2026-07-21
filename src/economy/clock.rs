//! Calendar, pause, and the daily tick (M15.4).

use super::*;
use bevy::prelude::*;

use crate::market::{
    FoodPolicy, Good, ImportOrders, WorldMarket, NGOODS,
};
use crate::routing::CostField;
use crate::urbanism::{
    say, Areas,
    RoadNetwork, SimTimer, Status, ZoneGrid,
};

// === TUNING (all M2-M5 balance lives here) =====================================

// === RESOURCES =================================================================

/// The game calendar. day 0 = 1 Ene 1959. One SimTimer tick = one day, so
/// the existing 8/9/0 speed keys already scale time; Space pauses (the
/// pause gates tick_sim's timer, so growth, flows and income all freeze).
#[derive(Resource)]
pub struct GameClock {
    pub day: u32,
    pub paused: bool,
}

impl Default for GameClock {
    fn default() -> Self {
        // PPV_DAY=<n> starts the calendar mid-history (market-event tests:
        // the M7 spine catch-up replays everything earlier on tick one).
        let day = std::env::var("PPV_DAY")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        Self { day, paused: false }
    }
}

const MONTHS: [(&str, u32); 12] = [
    ("Ene", 31), ("Feb", 28), ("Mar", 31), ("Abr", 30), ("May", 31), ("Jun", 30),
    ("Jul", 31), ("Ago", 31), ("Sep", 30), ("Oct", 31), ("Nov", 30), ("Dic", 31),
];

impl GameClock {
    /// "17 Ene 1959" (ASCII months — the UI font renders accents as tofu).
    pub fn date_string(&self) -> String {
        Self::date_of(self.day)
    }

    /// Date of an arbitrary game day (ticker lines carry their own day).
    pub fn date_of(day: u32) -> String {
        let mut left = day;
        let mut year = 1959u32;
        loop {
            let leap = year % 4 == 0;
            let ylen = if leap { 366 } else { 365 };
            if left < ylen {
                for (m, (name, len)) in MONTHS.iter().enumerate() {
                    let len = len + (leap && m == 1) as u32;
                    if left < len {
                        return format!("{} {} {}", left + 1, name, year);
                    }
                    left -= len;
                }
            }
            left -= ylen;
            year += 1;
        }
    }
}
// === CLOCK + INCOME + FUEL =====================================================

/// Temporary probe: name any frame that stalls (PPV_PERF=1).
pub(crate) fn frame_probe(time: Res<Time>, clock: Res<GameClock>) {
    if std::env::var("PPV_PERF").is_ok() && time.delta_secs() > 0.25 {
        println!(
            "[PERF] frame de {:.0} ms (dia {}, t={:.1}s)",
            time.delta_secs() * 1000.0,
            clock.day,
            time.elapsed_secs()
        );
    }
}

/// Space and the chip's pause button share this toggle.
pub(crate) fn toggle_pause(clock: &mut GameClock, status: &mut Status) {
    clock.paused = !clock.paused;
    say(
        status,
        if clock.paused {
            format!("PAUSA — {} (Espacio reanuda)", clock.date_string())
        } else {
            format!("Reanudado — {}", clock.date_string())
        },
    );
}

pub(crate) fn pause_key(
    keys: Res<ButtonInput<KeyCode>>,
    mut clock: ResMut<GameClock>,
    mut status: ResMut<Status>,
) {
    if keys.just_pressed(KeyCode::Space) {
        toggle_pause(&mut clock, &mut status);
    }
}


/// Advances the calendar on the SAME timer tick_sim just ticked (we run
/// after it in the frame): 1 tick = 1 day. Accrues the day's income from
/// the cached flow solve, burns and buys fuel, and re-solves flows at most
/// every SOLVE_EVERY_S (immediately when the road network changed — a cut
/// must show next tick).
#[allow(clippy::too_many_arguments)]
pub(crate) fn day_tick(
    time: Res<Time>,
    timer: Res<SimTimer>,
    mut clock: ResMut<GameClock>,
    mut treasury: ResMut<Treasury>,
    mut fuel: ResMut<FuelReserve>,
    mut flow: ResMut<FlowState>,
    mut pop: ResMut<Population>,
    mut grid: ResMut<ZoneGrid>,
    areas: Res<Areas>,
    net: Res<RoadNetwork>,
    field: Option<Res<CostField>>,
    suit: Option<Res<crate::suitability::Suitability>>,
    market: (
        Res<WorldMarket>,
        Res<ImportOrders>,
        Res<PortUpgrades>,
        Res<FoodPolicy>,
        Res<crate::urbanism::Partitions>,
        Res<crate::tech::TechState>,
        Res<Maintenance>,
        (
            ResMut<Obras>,
            ResMut<Debt>,
            ResMut<Fiscal>,
            Res<crate::urbanism::Divisions>,
        ),
    ),
    mut ticker: ResMut<Ticker>,
    mut embargo_fired: Local<bool>,
    mut edges: Local<TickerEdges>,
) {
    let (market, orders, upgrades, policy, partitions, techst, maint, extras) = market;
    let (mut obras, mut debt, mut fiscal, divisions) = extras;
    if clock.paused || !grid.ready || !timer.0.just_finished() {
        return;
    }
    clock.day += 1;
    if std::env::var("PPV_PERF").is_ok() && clock.day % 5 == 0 {
        println!("[PERF] dia {} a t={:.1}s", clock.day, time.elapsed_secs());
    }
    // PPV_EMBARGO=<day>: decree the embargo mid-game, headless.
    if !*embargo_fired {
        if let Some(d) = std::env::var("PPV_EMBARGO")
            .ok()
            .and_then(|v| v.parse::<u32>().ok())
        {
            if clock.day >= d {
                *embargo_fired = true;
                fuel.embargo = true;
                println!("[FUEL] EMBARGO decretado el dia {}", clock.day);
            }
        } else {
            *embargo_fired = true;
        }
    }
    // Re-solve when stale or the network changed (a cut road must show on
    // the NEXT tick; between solves income accrues from the cache).
    let now = time.elapsed_secs();
    if now - flow.last_solve >= SOLVE_EVERY_S || flow.paths_seen != net.paths.len() {
        if let Some(f) = field.as_deref() {
            let day = clock.day;
            // M15.6 debt-lite: austerity saps crew morale (labor only —
            // goods still move; the country works sad, not stopped).
            let morale = if debt.austerity { AUSTERITY_MORALE } else { 1.0 };
            solve_flows(
                &grid,
                &areas,
                f,
                suit.as_deref(),
                fuel.factor,
                morale,
                day,
                &market,
                &upgrades,
                *policy,
                &partitions,
                &divisions,
                &techst,
                &mut obras,
                &mut flow,
                &mut pop,
            );
            flow.last_solve = now;
            flow.paths_seen = net.paths.len();
            // M15.5: apply any obra the materials just finished. A completed
            // road/dev cell changes routing (or opens new growth) — force a
            // re-solve next tick so the country feels it.
            let (built, starving) = finalize_obras(&mut obras, &mut grid);
            if built > 0 {
                flow.last_solve = 0.0;
                tick_event(
                    &mut ticker,
                    clock.day,
                    format!("OBRA TERMINADA: {} celda(s) construida(s)", built),
                );
            }
            let starving = starving && !obras.is_empty();
            if starving && !edges.obras_starving {
                tick_event(
                    &mut ticker,
                    clock.day,
                    format!(
                        "OBRAS SIN MATERIALES: {} obra(s) esperan aridos/tablones — desarrolla una Cantera/Aserradero conectada",
                        obras.len()
                    ),
                );
            }
            edges.obras_starving = starving;
        }
    }
    treasury.0 += flow.income;
    // M15.7ii: the Servicios stream collects with the day's income — rate ×
    // base (housed pops). The other revenue form is venta itself (state
    // ownership surrenders the whole surplus); see treasury.rs Fiscal.
    fiscal.today = flow.pop_by.iter().sum::<f32>() as f64 * fiscal.servicios_rate;
    treasury.0 += fiscal.today;
    // M10: the wage bill is real (B2) — every assigned worker earns
    // WAGE_DAY daily. Broke still pays (the deficit shows in the chip);
    // scarcity bites through development stalls, not unpaid crews.
    treasury.0 -= flow.wages;
    // M11: running the country costs — admin drag per developed cell,
    // discounted inside Autonoma partitions.
    treasury.0 -= flow.admin;
    // M12: education charges HERE, with the other fixed bills, BEFORE the
    // import orders spend whatever remains — otherwise the treasury parks
    // at exactly -edu_cost every day and reads as a frozen bug (Toni,
    // 2026-07-18). tech_daily computes the cost; this is the one charge.
    treasury.0 -= techst.edu_cost;
    // M15: the repair crews bill per network cell, with the fixed costs.
    // M15.6 debt-lite: AUSTERIDAD auto-cuts the crews to zero-spend (the
    // roads decay while the debt stands — neglect is the interest in kind).
    let (maint_rate, maint_recov) = if debt.austerity {
        Maintenance::Off.rates()
    } else {
        maint.rates()
    };
    // PPV_WEAR=<mult> accelerates decay (breakage testing).
    let wear_mult: f32 = std::env::var("PPV_WEAR")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1.0);
    flow.maint_cost = flow.net_cells.len() as f64 * maint_rate;
    treasury.0 -= flow.maint_cost;
    // The wear pass: weather + load minus the crews. Crossing WEAR_BREAK
    // kills the cell's discount — a dead bridge is a logistics event.
    {
        let mut broke_cells = 0usize;
        let mut bridge = false;
        let mut first: Option<usize> = None;
        for k in 0..flow.net_cells.len() {
            let (iu, frac) = flow.net_cells[k];
            let i = iu as usize;
            let w0 = grid.wear[i];
            let delta = (WEAR_BASE + WEAR_LOAD * frac.min(1.5)) * wear_mult - maint_recov;
            let w1 = ((w0 as f32 + delta).clamp(0.0, 60_000.0)) as u16;
            grid.wear[i] = w1;
            if w0 < crate::urbanism::WEAR_BREAK && w1 >= crate::urbanism::WEAR_BREAK {
                broke_cells += 1;
                if grid.water[i] {
                    bridge = true;
                }
                if first.is_none() {
                    first = Some(i);
                }
            }
        }
        if broke_cells > 0 {
            let where_s = first
                .map(|i| {
                    let (c, r) = (i % grid.cols, i / grid.cols);
                    format!(
                        " cerca de ({:.0},{:.0})",
                        crate::urbanism::X0 + c as f32 * crate::urbanism::CELL,
                        crate::urbanism::Z0 + r as f32 * crate::urbanism::CELL
                    )
                })
                .unwrap_or_default();
            tick_event(
                &mut ticker,
                clock.day,
                if bridge {
                    format!(
                        "PUENTE ROTO{} — {} celda(s) pierden la via; las rutas se recalculan",
                        where_s, broke_cells
                    )
                } else {
                    format!(
                        "VIA ROTA por desgaste{} — {} celda(s); sube Mantenimiento o reconstruye",
                        where_s, broke_cells
                    )
                },
            );
            flow.last_solve = 0.0; // routes must feel it on the next solve
        }
    }

    // --- M5.5: demography + migration (people are a stock, paint is homes) --
    if pop.init {
        let rday = POP_GROWTH_YR / 365.0;
        pop.rural *= 1.0 + rday as f64;
        let mut migrants = 0.0f32;
        let towns = pop.housed.len().min(flow.housing_by.len());
        for ai in 0..towns {
            let cap = flow.housing_by[ai];
            if cap <= 0.0 && pop.housed[ai] <= 0.0 {
                continue;
            }
            // Births fill homes; overflow spills to the countryside.
            let grown = pop.housed[ai] * (1.0 + rday);
            pop.housed[ai] = grown.min(cap);
            pop.rural += (grown - pop.housed[ai]).max(0.0) as f64;
            // Unfilled jobs within commute PULL migrants into free homes.
            let free = (cap - pop.housed[ai]).max(0.0);
            let want = flow.pull_by.get(ai).copied().unwrap_or(0.0) / WORKFORCE_SHARE;
            let come = (free.min(want) * MIG_RATE).clamp(0.0, pop.rural as f32);
            if come > 0.0 {
                pop.housed[ai] += come;
                pop.rural -= come as f64;
                migrants += come;
            }
        }
        pop.migrants_today = migrants;
        if std::env::var("PPV_ECON_DEBUG").is_ok() && migrants > 0.0 {
            println!(
                "[POB:DBG] dia {}: {:.1} migrantes, rural {:.0}, casas {:.0}/{:.0}",
                clock.day,
                migrants,
                pop.rural,
                flow.pop_by.iter().sum::<f32>(),
                flow.housing_by.iter().sum::<f32>()
            );
        }
        if (migrants - pop.last_mig_logged).abs() > (pop.last_mig_logged * 0.5).max(5.0) {
            pop.last_mig_logged = migrants;
            println!(
                "[POB] dia {}: {:.0} migrante(s)/dia hacia las ciudades (rural {:.0})",
                clock.day, migrants, pop.rural
            );
        }
    }

    // --- M4→M7: burn, execute the standing import orders, throttle ---------
    fuel.burn = flow.fuel_burn;
    fuel.t = (fuel.t - flow.fuel_burn as f64).max(0.0);
    // Imports arrive THROUGH DOCKS, on the throughput exports left free
    // today (M7 piece 3 — the port bottleneck is two-directional).
    flow.import_by = vec![0.0; flow.port_cap_by.len()];
    flow.spend_food = 0.0;
    flow.spend_fuel = 0.0;
    let mut port_free: Vec<(usize, f32)> = (0..flow.port_cap_by.len())
        .filter(|&ai| flow.port_cap_by[ai] > 0.0)
        .map(|ai| (ai, (flow.port_cap_by[ai] - flow.port_used_by[ai]).max(0.0)))
        .collect();
    port_free.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut docks_choked = false;
    if let Some(order) = &orders.fuel {
        let target = (fuel.burn as f64 * order.target_days)
            .max(order.min_stock)
            .min(FUEL_CAP);
        if fuel.t < target && flow.has_dock {
            let mut want = (target - fuel.t) as f32;
            let mut spend_left = order.max_spend_day;
            // Channel condition, not zero (piece 4): the embargo closes the
            // BLOC; the GRAY channel survives, thin and at a premium.
            for gray in [false, true] {
                if !gray && fuel.embargo {
                    continue;
                }
                let price = market.buy(Good::Fuel, gray);
                let mut avail = market.avail(Good::Fuel, gray);
                for (ai, free) in port_free.iter_mut() {
                    if want <= 0.5 || avail <= 0.5 {
                        break;
                    }
                    let afford = ((treasury.0.min(spend_left)) / price).max(0.0) as f32;
                    let lot = want.min(avail).min(*free).min(afford);
                    if lot <= 0.0 {
                        continue;
                    }
                    treasury.0 -= lot as f64 * price;
                    flow.spend_fuel += lot as f64 * price;
                    spend_left -= lot as f64 * price;
                    fuel.t += lot as f64;
                    want -= lot;
                    avail -= lot;
                    *free -= lot;
                    flow.import_by[*ai] += lot;
                }
            }
            // Still short with sellers willing = the DOCKS are the wall.
            if want > 1.0 && port_free.iter().all(|(_, f)| *f <= 1.0) {
                docks_choked = true;
            }
        }
    }
    // M9: the refineria's output lands in the reserve — import substitution
    // (crudo propio instead of tanker dollars).
    if flow.refined > 0.05 {
        fuel.t = (fuel.t + flow.refined as f64).min(FUEL_CAP);
    }

    // --- M10: food imports fill the ration shortfall through the docks ----
    flow.food_imported = 0.0;
    let food_short: f32 = (0..flow.food_demand_by.len())
        .map(|ai| flow.food_demand_by[ai] * (1.0 - flow.fed_by[ai]).max(0.0))
        .sum();
    if food_short > 0.05 && flow.has_dock && orders.food.is_some() {
        let order = orders.food.as_ref().unwrap();
        let mut want = food_short;
        let mut spend_left = order.max_spend_day;
        for gray in [false, true] {
            if !gray && fuel.embargo {
                continue; // the embargo closes the BLOC for everything
            }
            let price = market.buy(Good::Cultivos, gray);
            let mut avail = market.avail(Good::Cultivos, gray);
            for (ai, free) in port_free.iter_mut() {
                if want <= 0.5 || avail <= 0.5 {
                    break;
                }
                let afford = ((treasury.0.min(spend_left)) / price).max(0.0) as f32;
                let lot = want.min(avail).min(*free).min(afford);
                if lot <= 0.0 {
                    continue;
                }
                treasury.0 -= lot as f64 * price;
                flow.spend_food += lot as f64 * price;
                spend_left -= lot as f64 * price;
                want -= lot;
                avail -= lot;
                *free -= lot;
                flow.import_by[*ai] += lot;
                flow.food_imported += lot;
            }
        }
        // Ration still short with sellers willing and docks free: the CASH
        // is the wall — say so (the invisible food bill read as a bug).
        if want > 0.5
            && treasury.0 < market.buy(Good::Cultivos, true)
            && port_free.iter().any(|(_, f)| *f > 1.0)
        {
            if !edges.food_cash {
                tick_event(
                    &mut ticker,
                    clock.day,
                    format!(
                        "SIN DIVISAS: la caja limita la racion — la comida se compra con lo que sobra ({} hoy)",
                        fmt_money(flow.spend_food)
                    ),
                );
            }
            edges.food_cash = true;
        } else {
            edges.food_cash = false;
        }
    }
    // Fed ratio including imports (allocated pro-rata to unmet demand);
    // yesterday's ratio drives today's labor strength and growth gates.
    let imp_ratio = if food_short > 0.05 {
        (flow.food_imported / food_short).min(1.0)
    } else {
        0.0
    };
    if pop.fed_prev.len() < flow.food_demand_by.len() {
        pop.fed_prev.resize(flow.food_demand_by.len(), 1.0);
    }
    let mut fed_pop = 0.0f32;
    let mut hungry_pop = 0.0f32;
    for ai in 0..flow.food_demand_by.len() {
        if flow.food_demand_by[ai] > 0.001 {
            let fed = (flow.fed_by[ai] + (1.0 - flow.fed_by[ai]) * imp_ratio).clamp(0.0, 1.0);
            pop.fed_prev[ai] = fed;
            let people = flow.pop_by.get(ai).copied().unwrap_or(0.0);
            fed_pop += people * fed;
            hungry_pop += people * (1.0 - fed);
        }
    }
    let national_fed = if fed_pop + hungry_pop > 0.5 {
        fed_pop / (fed_pop + hungry_pop)
    } else {
        1.0
    };
    // B3 seed: the informational clearing price — administered $ stays,
    // the REAL price of food shows what scarcity would charge.
    let supplied = flow.food_supplied + flow.food_imported;
    flow.clearing_food = if flow.food_demand > 0.05 {
        market.sell(Good::Cultivos)
            * ((flow.food_demand / supplied.max(0.05)) as f64)
                .powf(0.7)
                .clamp(0.5, 3.0)
    } else {
        market.sell(Good::Cultivos)
    };
    let hungry = national_fed < 0.85;
    if hungry && !edges.hungry {
        tick_event(
            &mut ticker,
            clock.day,
            format!(
                "HAMBRE: la racion urbana cae al {:.0}% (precio real de la comida {})",
                national_fed * 100.0,
                fmt_money(flow.clearing_food)
            ),
        );
    }
    edges.hungry = hungry;
    // Days of reserve at today's burn -> network throughput factor.
    let days = if fuel.burn > 0.05 {
        fuel.t / fuel.burn as f64
    } else {
        FUEL_FULL_DAYS
    };
    fuel.factor = (FUEL_FLOOR as f64 + (1.0 - FUEL_FLOOR as f64) * (days / FUEL_FULL_DAYS))
        .clamp(FUEL_FLOOR as f64, 1.0) as f32;
    if std::env::var("PPV_ECON_DEBUG").is_ok() {
        println!(
            "[FUEL:DBG] dia {}: reserva {:.1} t, quema {:.2} t/dia, dias {:.0}, factor {:.2}",
            clock.day, fuel.t, fuel.burn, days, fuel.factor
        );
    }
    if (fuel.factor - fuel.last_logged).abs() >= 0.03 {
        fuel.last_logged = fuel.factor;
        println!(
            "[FUEL] dia {}: reserva {:.0} t ({:.0} dias al ritmo actual), red al {:.0}%{}",
            clock.day,
            fuel.t,
            days.min(999.0),
            fuel.factor * 100.0,
            if fuel.embargo { " — EMBARGO" } else { "" }
        );
    }

    // --- M15.6: obras material imports (the bootstrap floor) ---------------
    // The sweep falsified domestic-only v1 on the DEFAULT start (dev obras
    // need tablones; tablones need an aserradero; the aserradero's madera
    // field needs tablones to grow — circular). The spec's own mitigation:
    // shortfalls import through dock throughput and the M7 channels —
    // expensive (weigh the ratios vs a $3k dev cell) but never zero. An
    // island without quarries builds; a domestic cantera is strictly
    // cheaper. Imported tons land at the docks and fill sites abstractly
    // (nearly-done first) — the map decision stays with the domestic flow.
    flow.spend_obras = 0.0;
    // Bread before bricks: the construction program is discretionary — it
    // never buys on debt (the ration and fuel orders run first each day and
    // spend from a till obras can only touch while it is in the black).
    if !obras.is_empty() && flow.has_dock && treasury.0 > 0.0 {
        for (mat, good) in [(0usize, Good::Cantera), (1usize, Good::Tablones)] {
            let mut want = obras.shortfall(mat);
            if want <= 0.5 {
                continue;
            }
            let mut bought = 0.0f32;
            for gray in [false, true] {
                if !gray && fuel.embargo {
                    continue; // the embargo closes the BLOC for everything
                }
                let price = market.buy(good, gray);
                let mut avail = market.avail(good, gray);
                for (ai, free) in port_free.iter_mut() {
                    if want <= 0.5 || avail <= 0.5 {
                        break;
                    }
                    let afford = (treasury.0 / price).max(0.0) as f32;
                    let lot = want.min(avail).min(*free).min(afford);
                    if lot <= 0.0 {
                        continue;
                    }
                    treasury.0 -= lot as f64 * price;
                    flow.spend_obras += lot as f64 * price;
                    want -= lot;
                    avail -= lot;
                    *free -= lot;
                    flow.import_by[*ai] += lot;
                    bought += lot;
                }
            }
            if bought > 0.0 {
                obras.import_fill(mat, bought);
            }
        }
    }

    // --- M15.6 step 1: debt-lite (ruled 2026-07-18, option b) --------------
    // After ALL the day's spending: a negative balance accrues interest
    // (the number visibly worsens) and past AUSTERITY_AT the state enters
    // AUSTERIDAD (edu/maintenance auto-cut, morale hit) until it recovers
    // above AUSTERITY_EXIT. Ticker announces both transitions.
    debt.interest_today = if treasury.0 < 0.0 {
        let interest = -treasury.0 * DEBT_INTEREST_YR / 365.0;
        treasury.0 -= interest;
        interest
    } else {
        0.0
    };
    if !debt.austerity && treasury.0 < AUSTERITY_AT {
        debt.austerity = true;
        tick_event(
            &mut ticker,
            clock.day,
            format!(
                "AUSTERIDAD: la deuda pasa de {} — educacion y mantenimiento se cortan, la moral cae ({}% obreros)",
                fmt_money(AUSTERITY_AT),
                (AUSTERITY_MORALE * 100.0) as i32
            ),
        );
    } else if debt.austerity && treasury.0 > AUSTERITY_EXIT {
        debt.austerity = false;
        tick_event(
            &mut ticker,
            clock.day,
            "Fin de la AUSTERIDAD: la deuda vuelve a niveles manejables — presupuestos restaurados",
        );
    }

    // PPV_LEDGER=1 — the balance-pass measurement probe: one national
    // ledger line per game month (the M15.6 calibration sweep reads these;
    // the chip shows the same numbers live).
    if clock.day % 30 == 0 && std::env::var("PPV_LEDGER").is_ok() {
        println!(
            "[LEDGER] dia {}: caja {} | venta {}/d tarifas {} sal {} adm {} edu {} mant {} comida {} fuel {} matimport {} interes {} | obras {} empleo {:.0}%",
            clock.day,
            fmt_money(treasury.0),
            fmt_money(flow.income),
            fmt_money(fiscal.today),
            fmt_money(flow.wages),
            fmt_money(flow.admin),
            fmt_money(techst.edu_cost),
            fmt_money(flow.maint_cost),
            fmt_money(flow.spend_food),
            fmt_money(flow.spend_fuel),
            fmt_money(flow.spend_obras),
            fmt_money(debt.interest_today),
            obras.len(),
            flow.employment * 100.0
        );
    }

    // --- M8: the ticker reports TRANSITIONS, not states --------------------
    let day = clock.day;
    if docks_choked && !edges.docks_choked {
        tick_event(
            &mut ticker,
            day,
            "Muelles saturados: la importacion de fuel no cabe — amplia un puerto",
        );
    }
    edges.docks_choked = docks_choked;
    for k in 0..NGOODS {
        let full = flow.market_cap[k] > 0.0 && flow.market_sold[k] >= flow.market_cap[k] - 0.5;
        if full && !edges.quota_full[k] {
            tick_event(
                &mut ticker,
                day,
                format!("Cupo mundial LLENO: {}", crate::market::GOODS[k].label()),
            );
        }
        edges.quota_full[k] = full;
    }
    let congested = flow.congested > 0;
    if congested && !edges.congested {
        tick_event(
            &mut ticker,
            day,
            format!("CONGESTION: {} celdas de carretera saturadas", flow.congested),
        );
    }
    edges.congested = congested;
    let stranded = (0..flow.produced_by.len())
        .filter(|&ai| {
            flow.produced_by[ai] > 0.0
                && flow.exported_by[ai] <= 0.01
                && flow.unsold_by[ai] <= 0.01
                && flow.portfull_by[ai] <= 0.01
        })
        .count();
    if stranded > edges.stranded {
        tick_event(
            &mut ticker,
            day,
            format!("{} fuente(s) SIN RUTA al puerto", stranded),
        );
    }
    edges.stranded = stranded;
    let ports_full = flow.ports_full;
    if ports_full && !edges.ports_full {
        tick_event(
            &mut ticker,
            day,
            "MUELLE LLENO: exportaciones frenadas por capacidad portuaria",
        );
    }
    edges.ports_full = ports_full;
    let throttled = fuel.factor < 0.95;
    if throttled && !edges.fuel_throttled {
        tick_event(
            &mut ticker,
            day,
            format!("Reserva de fuel baja: red al {:.0}%", fuel.factor * 100.0),
        );
    }
    edges.fuel_throttled = throttled;
    // M15.9: how many offices tipped into the output-penalty band — the
    // recurring "reform your administration" nudge (transition only).
    let overloaded = flow
        .part_mismatch_by
        .iter()
        .filter(|&&m| m >= OUTPUT_MISMATCH_AT)
        .count();
    if overloaded > edges.overloaded_parts {
        tick_event(
            &mut ticker,
            day,
            format!(
                "BUROCRACIA: {} particion(es) sobrecargadas por mezcla de tipo — subdivide, Reforzada, o tolera",
                overloaded
            ),
        );
    }
    edges.overloaded_parts = overloaded;
}

/// Last tick's booleans — the ticker only speaks when something CHANGES.
#[derive(Default)]
pub struct TickerEdges {
    quota_full: [bool; NGOODS],
    hungry: bool,
    food_cash: bool,
    congested: bool,
    stranded: usize,
    ports_full: bool,
    fuel_throttled: bool,
    docks_choked: bool,
    obras_starving: bool,
    /// M15.9: count of partitions in the output-penalty band.
    overloaded_parts: usize,
}

