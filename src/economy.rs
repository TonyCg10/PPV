//! Phase 2c M2-M5 — wallet + calendar + the universal flow machine.
//!
//! M2 (Tier 0-lite): ONE treasury number. Costs are capital only (roads per
//! weighted km via the M1 query — terrain in the wallet — and development
//! per cell; carving stays free, it's politics not concrete). Income =
//! exports: goods that PHYSICALLY reach a Puerto over the road network,
//! sold to one abstract buyer at fixed prices. The game calendar lands
//! here: 1 sim tick = 1 game day, Space pauses, 8/9/0 speeds (SimSpeed).
//!
//! M3 (the universal machine): the flow network IS the cell lattice —
//! every non-Empty cell (areas are city-builder abstracts WITH internal
//! streets; interiors pay terrain cost vs 0.3 on real roads — that gap is
//! the future "internal streets are slow" hook). Edges are 4-adjacency
//! with length-and-terrain cost from the M1 field and a REAL capacity per
//! cell. Solver: multi-seed Dijkstra + greedy assignment along parent
//! chains with per-cell residuals, iterated with a congestion penalty so
//! overflow finds parallel roads. Min-cost-ish, ≤1 Hz — strategy, not
//! traffic sim.
//!
//! M4 (fuel, the Tier-0 geopolitics receptor): ONE national reserve.
//! Consumption ∝ ton-WEIGHTED-km of the solved flows (the mountain route
//! literally burns more than the coast road). Inflow: tankers auto-buy
//! through any working dock while the treasury allows. Low reserve
//! throttles throughput toward a trickle floor — degrade, never zero (the
//! 1991 oxen). F8 / PPV_EMBARGO=<day> stops the tankers: the Special
//! Period smoke test.
//!
//! M5 (pops as flow): developed Económica/Puerto cells demand JOBS;
//! workers are just another cargo commuting on the SAME lattice (they
//! consume road capacity as bus-tons); output scales with fulfillment
//! (floor 0.35) — a far área underperforms until the path shortens, a
//! town grows near it, or the city absorbs it.
//!
//! M5.5 (scale: the three walls — blanketing the map must stop paying):
//! 1. People are a STOCK (`Population`): the first solve takes a census
//!    (start cities born ~92% full + a rural reservoir), then ~1%/yr
//!    demographic growth. Developed Urbana cells are HOUSING; painting
//!    offers empty homes, it no longer mints citizens. Unfilled jobs
//!    within commute of a town PULL slow migration into its free homes;
//!    the unemployed drift back to the countryside. Urbana growth gates
//!    on housing pressure (tick_sim): a town grows past its seed only
//!    while nearly full.
//! 2. The world only buys so much: per-good daily volume caps on the
//!    abstract buyer (M7's cap piece pulled forward). Closest fields fill
//!    the quota first; marginal expansion meets "sin comprador", not a
//!    price. PPV_WORLD=<mult> scales the caps for testing.
//! 3. Marginal land pays marginally: a developed Económica cell yields
//!    its own suitability score in tons — the guide glow IS a value map.
//!
//! Trucks are SAMPLED ANIMATIONS of the solved flows (density ∝ volume,
//! tinted per cargo, worker buses chalk-blue): no vehicle is an entity.
//!
//! M7 (world market): all prices moved into `market::WorldMarket` — sell,
//! buy-per-channel, availability, export caps in ONE table on the B2
//! anchors, moved by the scripted event spine. Fuel imports execute the
//! standing order through DOCK throughput (imports compete with exports);
//! F8 closes the BLOC channel only — the GRAY channel survives at a
//! premium (degrade-never-zero now applies to imports too).
//!
//! M8 (legibility): explicit per-port capacity (PORT_CAP_BASE +
//! upgrades — "Ampliar muelle" on the select panel), `Overlays` (flows /
//! congestion / load) as first-class buttons, and the event `Ticker`
//! (dated one-liners: market events, quota fills, congestion onset,
//! stranded sources, fuel throttles).
//!
//! Debug: PPV_ECON_TEST=cut severs the first goods flow's island on day 6;
//! PPV_CAP / PPV_MONEY / PPV_FUEL / PPV_EMBARGO=<day> / PPV_DAY=<day>
//! (start the calendar mid-history — market-event testing) override knobs;
//! PPV_ECON_DEBUG=1 prints every solved route.

use bevy::prelude::*;
use std::collections::BinaryHeap;

use crate::market::{
    chain, FoodPolicy, Good, ImportOrders, MillOutput, WorldMarket, FEED_PER_TON,
    MILL_IN_PER_CELL, NGOODS, RATION_SHARE, WAGE_DAY,
};
use crate::routing::CostField;
use crate::urbanism::{
    chaikin, say, set_sim_speed, terrain_height_at, AreaKind, Areas, Exploit, PaintTool,
    RoadNetwork, SimSpeed, SimTimer, Status, Tool, Zone, ZoneGrid, CELL, X0, Z0,
};

// === TUNING (all M2-M5 balance lives here) =====================================

pub const START_TREASURY: f64 = 2_500_000.0;
/// $ per M1 weighted km (mult 1 plain -> $30k/km; a bridge km -> $240k).
pub const ROAD_COST_PER_KM: f64 = 30_000.0;
/// M14: rail per M1 weighted km — 5x the road; the capacity justifies it
/// or it doesn't (that's the choice).
pub const RAIL_COST_PER_KM: f64 = 150_000.0;
/// Capacity multiplier of a rail cell over CAP_PER_CELL.
pub const RAIL_CAP_MULT: f32 = 8.0;
/// $ per cell that develops (city growth, exploit fill, develop seed).
pub const DEV_COST_PER_CELL: f64 = 3_000.0;
/// Production of one developed Económica cell, tons per game day.
const TONS_PER_CELL: f32 = 1.0;
/// REAL capacity of one road cell, tons per game day. Flow above it queues
/// (curtailed) — congestion on the one road to a port caps exports.
const CAP_PER_CELL: f32 = 250.0;
/// Congestion penalty on saturated cells for re-route passes.
const CONGESTION_PENALTY: f32 = 30.0;
/// Assignment passes (1 = cheapest paths, 2-3 = overflow finds parallels).
const FLOW_PASSES: usize = 3;
/// Wall-seconds between flow solves (income reuses the cached solve between
/// them — the solve is a few Dijkstras over the lattice and the crate runs
/// at opt-level 0 in dev; solving every frame stalled the calendar).
const SOLVE_EVERY_S: f32 = 0.75;

// --- M5 pops ---
/// People one developed Urbana cell HOUSES (M5.5: capacity, not a mint).
pub(crate) const POP_PER_CELL: f32 = 60.0;
/// Fraction of the population that commutes to work.
const WORKFORCE_SHARE: f32 = 0.4;
/// Jobs demanded per developed cell (pub: the M8 carve projection prices
/// the wage bill before the polygon closes).
pub(crate) const JOBS_ECONOMICA: f32 = 8.0;
const JOBS_PUERTO: f32 = 12.0;
/// Road capacity one commuting worker consumes (bus-share, in tons).
const WORKER_TONS: f32 = 0.1;
/// Nobody commutes further than this (terrain-weighted km; ~40 real km on
/// roads). Beyond it the job stays unfilled — found a town closer.
const COMMUTE_WKM: f32 = 12.0;
/// Output floor with zero workers (degrade, never zero).
const OUT_FLOOR: f32 = 0.35;

// --- M4 fuel ---
/// Starting / maximum national reserve, tons (PPV_FUEL overrides start).
const FUEL_START: f64 = 10_000.0;
const FUEL_CAP: f64 = 20_000.0;
/// Fuel burned per ton per WEIGHTED km — terrain is in the tank.
const FUEL_PER_TONWKM: f32 = 0.03;
/// Reserve-days at (or above) which the network runs at 100%.
const FUEL_FULL_DAYS: f64 = 45.0;
/// Throughput floor when the reserve is dry (the 1991 oxen).
const FUEL_FLOOR: f32 = 0.25;

// --- M5.5 scale: the three walls ---
/// Start-state cities begin nearly full — the census lives there.
const START_OCCUPANCY: f32 = 0.92;
/// Countryside reservoir at the census, as a fraction of the housed
/// population — the rural-exodus pool that fills new housing (campo
/// people are data, not simulated homes).
const RURAL_RATIO: f32 = 0.8;
/// Demographic growth, ~1%/yr, applied daily.
const POP_GROWTH_YR: f32 = 0.01;
/// Fraction of the (job-pulled, housing-limited) migration potential that
/// moves per day — a demanded new town fills over ~2 months. NOTE: no
/// emigration mechanic — most urban employment is ABSTRACT (only player
/// worksites are modeled), so "workers without a player job" is not
/// unemployment; a drift term drained whole start cities. Over-building
/// is punished by houses that never fill, not by decay.
const MIG_RATE: f32 = 0.04;
/// Urbana growth needs housing PRESSURE: grow only above this occupancy.
pub(crate) const GROW_OCCUPANCY: f32 = 0.80;
/// A new town may seed up to this many developed cells before pressure
/// gates it (a village forms; a city needs migrants).
pub(crate) const SEED_CELLS: f32 = 4.0;

// --- M8 ports: explicit, upgradeable throughput ---
/// Base t/day one port area handles (exports + imports share it — M7
/// piece 3: the bottleneck is two-directional).
pub const PORT_CAP_BASE: f32 = 500.0;
/// Extra t/day per purchased upgrade ("Ampliar muelle").
pub const PORT_CAP_STEP: f32 = 500.0;
pub const PORT_UPGRADE_COST: f64 = 250_000.0;

/// Purchased dock upgrades, keyed by port AreaDef index.
#[derive(Resource, Default)]
pub struct PortUpgrades(pub std::collections::HashMap<usize, u32>);

pub fn port_cap(upgrades: &PortUpgrades, ai: usize) -> f32 {
    // PPV_PORTCAP overrides the base (dock-saturation testing).
    let base = std::env::var("PPV_PORTCAP")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(PORT_CAP_BASE);
    base + upgrades.0.get(&ai).copied().unwrap_or(0) as f32 * PORT_CAP_STEP
}

/// Market slot per exploit (world-demand accounting, Good::idx order).
fn exploit_idx(e: Exploit) -> usize {
    Good::from_exploit(e).idx()
}

/// M9 mills: jobs per developed mill cell (industry is denser than field).
pub(crate) const JOBS_MILL: f32 = 10.0;
/// M11: $ per developed cell per day of admin drag (Autonoma pays 60%).
pub(crate) const ADMIN_PER_CELL: f64 = 0.4;

// --- M15 upkeep: everything decays; the budget decides what survives ---
/// Wear points per day on every network cell, just from weather.
const WEAR_BASE: f32 = 3.6;
/// Extra wear per day at 100% load (use it and it wears).
const WEAR_LOAD: f32 = 11.0;

/// M15: the national maintenance budget (a policy row — the repair crews
/// you pay for). Base keeps QUIET roads alive forever; heavy corridors
/// outrun it and need Total — or rail, whose 8x capacity keeps load
/// fractions (and therefore wear) low.
#[derive(Resource, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Maintenance {
    Off,
    Base,
    Total,
}

impl Default for Maintenance {
    fn default() -> Self {
        // PPV_MAINT=off|base|total (breakage testing).
        match std::env::var("PPV_MAINT").as_deref() {
            Ok("off") => Maintenance::Off,
            Ok("total") => Maintenance::Total,
            _ => Maintenance::Base,
        }
    }
}

pub const MAINT_LEVELS: [Maintenance; 3] =
    [Maintenance::Off, Maintenance::Base, Maintenance::Total];

impl Maintenance {
    pub fn label(self) -> &'static str {
        match self {
            Maintenance::Off => "Off",
            Maintenance::Base => "Base",
            Maintenance::Total => "Total",
        }
    }

    /// ($ per network cell per day, wear points repaired per day).
    fn rates(self) -> (f64, f32) {
        match self {
            Maintenance::Off => (0.0, 0.0),
            Maintenance::Base => (0.1, 6.0),
            Maintenance::Total => (0.35, 16.0),
        }
    }
}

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

/// The wallet (M2): one number. You can go broke — then development waits
/// and roads refuse (degrade, never crash).
#[derive(Resource)]
pub struct Treasury(pub f64);

/// The national fuel reserve (M4): one number. Flows burn it by
/// ton-weighted-km; tankers refill it through working docks while the
/// treasury allows and no embargo stands. Low reserve throttles the whole
/// network toward FUEL_FLOOR — degrade, never zero.
#[derive(Resource)]
pub struct FuelReserve {
    pub t: f64,
    pub embargo: bool,
    /// Network throughput factor (FUEL_FLOOR..1.0), applied at the solver.
    pub factor: f32,
    /// Yesterday's burn (t/day), for the days-of-reserve estimate.
    pub burn: f32,
    last_logged: f32,
}

impl Default for FuelReserve {
    fn default() -> Self {
        let t = std::env::var("PPV_FUEL")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(FUEL_START);
        Self {
            t,
            embargo: false,
            factor: 1.0,
            burn: 0.0,
            last_logged: 1.0,
        }
    }
}

/// M5.5 wall 1: people are a STOCK. The first flow solve takes the census
/// (start cities born at START_OCCUPANCY + a rural reservoir); afterwards
/// only births and migration change the numbers. Painting Urbana offers
/// EMPTY HOMES — pops move in slowly, toward jobs, or not at all.
#[derive(Resource, Default)]
pub struct Population {
    pub init: bool,
    /// People living in each area (index = AreaDef; Urbana only).
    pub housed: Vec<f32>,
    /// M10: yesterday's fed ratio per Urbana (internal + imports, 0..1).
    /// Hungry towns supply weaker labor and stall growth — never zero.
    pub fed_prev: Vec<f32>,
    /// The countryside reservoir — migration source (rural exodus) and
    /// overflow sink (the unemployed drift back).
    pub rural: f64,
    last_mig_logged: f32,
}

/// M8: the event ticker — dated one-liners for everything that used to
/// live only in the terminal ("bridge out"-class news: market events,
/// quota fills, congestion onset, stranded sources, fuel throttles).
/// Newest last; the UI shows the tail.
#[derive(Resource, Default)]
pub struct Ticker(pub Vec<(u32, String)>);

pub fn tick_event(ticker: &mut Ticker, day: u32, msg: impl Into<String>) {
    let msg = msg.into();
    println!("[TICKER] {}: {}", GameClock::date_of(day), msg);
    ticker.0.push((day, msg));
    if ticker.0.len() > 40 {
        let drop = ticker.0.len() - 40;
        ticker.0.drain(0..drop);
    }
}

/// What a route carries.
#[derive(Clone, Copy, PartialEq)]
pub enum Cargo {
    Goods(Exploit),
    /// Commuting workers (M5) — capacity-tons are workers × WORKER_TONS.
    Workers,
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
            Cargo::Goods(_) => 0.0,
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
    /// M11: the day's admin drag (developed cells x rate x partition mult).
    pub admin: f64,
    /// What the import orders actually SPENT today (chip's Gastos line —
    /// the food bill was invisible and read as a frozen treasury).
    pub spend_food: f64,
    pub spend_fuel: f64,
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
    last_solve: f32,
    /// Road-network fingerprint of the last solve (cut/built -> resolve).
    paths_seen: usize,
}

pub struct EconomyPlugin;

impl Plugin for EconomyPlugin {
    fn build(&self, app: &mut App) {
        // PPV_MONEY overrides the starting treasury (broke-state testing).
        let start_money = std::env::var("PPV_MONEY")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(START_TREASURY);
        app.insert_resource(GameClock::default())
            .insert_resource(Treasury(start_money))
            .insert_resource(FuelReserve::default())
            .insert_resource(FlowState::default())
            .insert_resource(Population::default())
            .insert_resource(Overlays::default())
            .insert_resource(Ticker::default())
            .insert_resource(WorldMarket::default())
            .insert_resource(ImportOrders::default())
            .insert_resource(PortUpgrades::default())
            .insert_resource(FoodPolicy::default())
            .insert_resource(Maintenance::default())
            .insert_resource(crate::plans::History::default())
            .insert_resource(crate::plans::Plans::default())
            .insert_resource(crate::plans::PlanDraft::default())
            .insert_resource(crate::plans::ShowStats::default())
            .insert_resource(crate::tech::TechState::default())
            .add_systems(Startup, setup_econ_ui)
            .add_systems(
                Update,
                (
                    frame_probe,
                    pause_key,
                    time_buttons,
                    embargo_key,
                    day_tick,
                    crate::market::market_events,
                    crate::tech::tech_daily,
                    crate::plans::stats_daily,
                    crate::plans::plans_daily,
                    econ_test_cut,
                    draw_trucks,
                    draw_congestion,
                    draw_flows,
                    draw_load,
                    draw_wear,
                    draw_worker_paths,
                    draw_export_path,
                    update_econ_ui,
                    update_ticker_ui,
                )
                    .chain()
                    .after(crate::urbanism::tick_sim),
            );
    }
}

// === CLOCK + INCOME + FUEL =====================================================

/// Temporary probe: name any frame that stalls (PPV_PERF=1).
fn frame_probe(time: Res<Time>, clock: Res<GameClock>) {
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
fn toggle_pause(clock: &mut GameClock, status: &mut Status) {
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

fn pause_key(
    keys: Res<ButtonInput<KeyCode>>,
    mut clock: ResMut<GameClock>,
    mut status: ResMut<Status>,
) {
    if keys.just_pressed(KeyCode::Space) {
        toggle_pause(&mut clock, &mut status);
    }
}

/// F8 — the embargo toggle (M4 debug lever / Special Period smoke test):
/// tankers stop, the reserve drains at the pace of your own logistics.
fn embargo_key(
    keys: Res<ButtonInput<KeyCode>>,
    clock: Res<GameClock>,
    mut fuel: ResMut<FuelReserve>,
    mut ticker: ResMut<Ticker>,
    mut status: ResMut<Status>,
) {
    if keys.just_pressed(KeyCode::F8) {
        fuel.embargo = !fuel.embargo;
        tick_event(
            &mut ticker,
            clock.day,
            if fuel.embargo {
                "EMBARGO: el canal del bloque se cierra (queda el canal gris, caro y escaso)"
            } else {
                "Embargo levantado: el canal del bloque reabre"
            },
        );
        say(
            &mut status,
            if fuel.embargo {
                format!(
                    "EMBARGO: solo canal GRIS (x2.5, escaso) — reserva {:.0} t, quema {:.0} t/dia",
                    fuel.t, fuel.burn
                )
            } else {
                "Embargo levantado: el canal barato del bloque reabre".to_string()
            },
        );
    }
}

/// Advances the calendar on the SAME timer tick_sim just ticked (we run
/// after it in the frame): 1 tick = 1 day. Accrues the day's income from
/// the cached flow solve, burns and buys fuel, and re-solves flows at most
/// every SOLVE_EVERY_S (immediately when the road network changed — a cut
/// must show next tick).
#[allow(clippy::too_many_arguments)]
fn day_tick(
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
    ),
    mut ticker: ResMut<Ticker>,
    mut embargo_fired: Local<bool>,
    mut edges: Local<TickerEdges>,
) {
    let (market, orders, upgrades, policy, partitions, techst, maint) = market;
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
            solve_flows(
                &grid,
                &areas,
                f,
                suit.as_deref(),
                fuel.factor,
                day,
                &market,
                &upgrades,
                *policy,
                &partitions,
                &techst,
                &mut flow,
                &mut pop,
            );
            flow.last_solve = now;
            flow.paths_seen = net.paths.len();
        }
    }
    treasury.0 += flow.income;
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
    let (maint_rate, maint_recov) = maint.rates();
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
}

/// PPV_ECON_TEST=cut — the M3 done-when, headless: on game day 6 sever
/// every road stroke around the first GOODS flow's source island; a rural
/// source must strand next tick. A source sharing its island with a port
/// keeps shipping through abstract streets (reported, expected).
fn econ_test_cut(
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
fn solve_flows(
    grid: &ZoneGrid,
    areas: &Areas,
    field: &CostField,
    suit: Option<&crate::suitability::Suitability>,
    fuel_factor: f32,
    day: u32,
    market: &WorldMarket,
    upgrades: &PortUpgrades,
    policy: FoodPolicy,
    partitions: &crate::urbanism::Partitions,
    tech: &crate::tech::TechState,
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
                // M11: the cell's partition speaks — output bonus (ZEE)
                // and the daily admin drag both live here.
                let pk = crate::urbanism::cell_partition_kind(grid, partitions, i);
                flow.admin += ADMIN_PER_CELL * pk.map(|k| k.admin_mult()).unwrap_or(1.0);
                if def.kind == AreaKind::Economica {
                    if let Some(e) = def.exploit {
                        // Mills don't harvest — their capacity is cells, not soil.
                        if !e.is_mill() {
                            let m = pk.map(|k| k.output_mult()).unwrap_or(1.0);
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
    let eff: Vec<f32> = cells.iter().map(|&i| field.effective(grid, i)).collect();
    // M14: per-NODE capacity — rail cells carry RAIL_CAP_MULT x the road
    // cap (the whole point of paying 5x to build them).
    let capn: Vec<f32> = cells
        .iter()
        .map(|&i| if grid.rail[i] { cap * RAIL_CAP_MULT } else { cap })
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
                supply[ai] = people * WORKFORCE_SHARE * hunger;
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

// === TRUCKS: sampled animation of the flows ====================================

/// Truck spacing: one truck mark per this many capacity-tons on a route.
const TONS_PER_TRUCK: f32 = 8.0;
/// Visual speed in km per wall second at 1x (scaled by SimSpeed and the
/// fuel factor — trucks are animation, not simulation; a starving network
/// VISIBLY crawls).
const TRUCK_KM_S: f32 = 2.5;

fn draw_trucks(
    time: Res<Time>,
    clock: Res<GameClock>,
    speed: Res<SimSpeed>,
    fuel: Res<FuelReserve>,
    flow: Res<FlowState>,
    grid: Res<ZoneGrid>,
    mut anim: Local<f32>,
    mut gizmos: Gizmos,
) {
    if !grid.ready || flow.routes.is_empty() {
        return;
    }
    if !clock.paused {
        *anim += time.delta_secs() * TRUCK_KM_S * (speed.0 as f32).sqrt() * fuel.factor;
    }
    for route in &flow.routes {
        let len = *route.cum.last().unwrap_or(&0.0);
        if len < 0.5 {
            continue;
        }
        // Cargo-tinted marks (caña golden, madera green, worker buses
        // chalk-blue): ink lightened toward chart-white so it reads as a
        // vehicle, not paint.
        let body = match route.cargo {
            Cargo::Goods(e) => {
                let [er, eg, eb] = e.color();
                Color::srgb(er * 0.35 + 0.62, eg * 0.35 + 0.62, eb * 0.35 + 0.62)
            }
            Cargo::Workers => Color::srgb(0.72, 0.82, 0.95),
        };
        let n = ((route.tons / TONS_PER_TRUCK).ceil() as usize).clamp(1, 24);
        for k in 0..n {
            let s = (*anim + len * k as f32 / n as f32) % len;
            // Segment via binary search on the cumulative lengths.
            let j = route.cum.partition_point(|&c| c <= s).min(route.pts.len() - 1);
            let (a, b) = (route.pts[j - 1], route.pts[j]);
            let seg = (route.cum[j] - route.cum[j - 1]).max(1e-5);
            let t = (s - route.cum[j - 1]) / seg;
            let p = a.lerp(b, t);
            let dir = (b - a).normalize_or_zero();
            let h = terrain_height_at(&grid, p.x, p.y) + 0.10;
            // A short bright mark with a heading nose: reads as a vehicle at
            // map scale without being an entity.
            let w = Vec3::new(p.x, h, p.y);
            gizmos.line(
                w - Vec3::new(dir.x, 0.0, dir.y) * 0.10,
                w + Vec3::new(dir.x, 0.0, dir.y) * 0.10,
                body,
            );
            gizmos.line(w, w + Vec3::Y * 0.06, body);
        }
    }
}

/// M8: map overlays as first-class UI — one resource, one button each in
/// the Guia panel (independent of GuideMode: they stack with any glow).
/// Congestion defaults ON (feedback first); flows/load are inspection
/// views the player summons.
#[derive(Resource)]
pub struct Overlays {
    pub congestion: bool,
    /// ALL solved routes, cargo-tinted — the whole circulatory system.
    pub flows: bool,
    /// Road-load ("Carga"): utilization ticks green→red on loaded cells.
    pub load: bool,
    /// M15 "Estado": wear ticks yellow→red, broken cells dark X.
    pub estado: bool,
}

impl Default for Overlays {
    fn default() -> Self {
        Self {
            congestion: true,
            flows: false,
            load: false,
            estado: false,
        }
    }
}

/// The chip's CONGESTION word, pointed at the map: every saturated cell
/// of the last solve gets a pulsing warning-red X slightly above the
/// terrain — "THESE road stretches are full; build a parallel one".
fn draw_congestion(
    time: Res<Time>,
    show: Res<Overlays>,
    flow: Res<FlowState>,
    grid: Res<ZoneGrid>,
    mut gizmos: Gizmos,
) {
    if !show.congestion || !grid.ready || flow.congested_cells.is_empty() {
        return;
    }
    let pulse = 0.16 + 0.07 * (time.elapsed_secs() * 4.0).sin().abs();
    let red = Color::srgb(0.95, 0.25, 0.18);
    for p in &flow.congested_cells {
        let h = terrain_height_at(&grid, p.x, p.y) + 0.14;
        let c = Vec3::new(p.x, h, p.y);
        gizmos.line(
            c + Vec3::new(-pulse, 0.0, -pulse),
            c + Vec3::new(pulse, 0.0, pulse),
            red,
        );
        gizmos.line(
            c + Vec3::new(-pulse, 0.0, pulse),
            c + Vec3::new(pulse, 0.0, -pulse),
            red,
        );
    }
}

/// M8 "Flujos" overlay: EVERY solved route drawn cargo-tinted at once —
/// the country's circulatory system without selecting anything. Goods
/// routes carry their exploit ink, worker buses the chalk blue.
fn draw_flows(
    show: Res<Overlays>,
    flow: Res<FlowState>,
    grid: Res<ZoneGrid>,
    mut gizmos: Gizmos,
) {
    if !show.flows || !grid.ready {
        return;
    }
    for rt in &flow.routes {
        let color = match rt.cargo {
            Cargo::Goods(e) => {
                let [er, eg, eb] = e.color();
                Color::srgba(er * 0.5 + 0.45, eg * 0.5 + 0.45, eb * 0.5 + 0.45, 0.75)
            }
            Cargo::Workers => Color::srgba(0.55, 0.72, 0.95, 0.55),
        };
        for w in rt.pts.windows(2) {
            let a = Vec3::new(w[0].x, terrain_height_at(&grid, w[0].x, w[0].y) + 0.12, w[0].y);
            let b = Vec3::new(w[1].x, terrain_height_at(&grid, w[1].x, w[1].y) + 0.12, w[1].y);
            gizmos.line(a, b, color);
        }
    }
}

/// M8 "Carga" overlay: network condition as utilization — a short tick on
/// every cell above 25% load, green through amber to red at saturation.
/// (True CONDITION/decay arrives with M15 upkeep; until then load is the
/// honest health signal the solver actually knows.)
fn draw_load(
    show: Res<Overlays>,
    flow: Res<FlowState>,
    grid: Res<ZoneGrid>,
    mut gizmos: Gizmos,
) {
    if !show.load || !grid.ready || flow.load_cells.is_empty() {
        return;
    }
    for &(p, frac) in &flow.load_cells {
        let t = ((frac - 0.25) / 0.75).clamp(0.0, 1.0);
        let color = Color::srgb(0.25 + 0.70 * t, 0.75 - 0.50 * t, 0.20);
        let h = terrain_height_at(&grid, p.x, p.y) + 0.12;
        let c = Vec3::new(p.x, h, p.y);
        gizmos.line(c + Vec3::new(-0.11, 0.0, 0.0), c + Vec3::new(0.11, 0.0, 0.0), color);
        gizmos.line(c, c + Vec3::Y * (0.05 + 0.10 * t), color);
    }
}

/// M15 "Estado" overlay: infrastructure condition — a tick per network
/// cell past 30% wear, yellow through red; BROKEN cells draw a dark
/// pulsing X (that's your dead bridge).
fn draw_wear(
    time: Res<Time>,
    show: Res<Overlays>,
    flow: Res<FlowState>,
    grid: Res<ZoneGrid>,
    mut gizmos: Gizmos,
) {
    if !show.estado || !grid.ready || flow.net_cells.is_empty() {
        return;
    }
    let brk = crate::urbanism::WEAR_BREAK as f32;
    let pulse = 0.14 + 0.06 * (time.elapsed_secs() * 3.0).sin().abs();
    let mut drawn = 0;
    for &(iu, _) in &flow.net_cells {
        let i = iu as usize;
        let w = grid.wear[i] as f32 / brk;
        if w < 0.3 {
            continue;
        }
        drawn += 1;
        if drawn > 9000 {
            break; // gizmo budget
        }
        let (c, r) = (i % grid.cols, i / grid.cols);
        let p = Vec2::new(
            crate::urbanism::X0 + (c as f32 + 0.5) * crate::urbanism::CELL,
            crate::urbanism::Z0 + (r as f32 + 0.5) * crate::urbanism::CELL,
        );
        let h = terrain_height_at(&grid, p.x, p.y) + 0.13;
        let ctr = Vec3::new(p.x, h, p.y);
        if w >= 1.0 {
            let dark = Color::srgb(0.25, 0.12, 0.10);
            gizmos.line(ctr + Vec3::new(-pulse, 0.0, -pulse), ctr + Vec3::new(pulse, 0.0, pulse), dark);
            gizmos.line(ctr + Vec3::new(-pulse, 0.0, pulse), ctr + Vec3::new(pulse, 0.0, -pulse), dark);
        } else {
            let t = ((w - 0.3) / 0.7).clamp(0.0, 1.0);
            let color = Color::srgb(0.85, 0.75 - 0.55 * t, 0.15);
            gizmos.line(ctr + Vec3::new(-0.10, 0.0, 0.04), ctr + Vec3::new(0.10, 0.0, -0.04), color);
        }
    }
}

/// Commute glow with the Select tool: a worksite (Económica/Puerto) shows
/// where its workers COME FROM; an Urbana shows where its workers GO.
/// Chalk-blue double stroke (the bus colour), diamond on the "other" end —
/// the labor twin of the gold export glow.
fn draw_worker_paths(
    tool: Res<PaintTool>,
    areas: Res<Areas>,
    flow: Res<FlowState>,
    grid: Res<ZoneGrid>,
    mut gizmos: Gizmos,
) {
    if tool.0 != Tool::Select || !grid.ready {
        return;
    }
    let Some(ai) = areas.active else { return };
    let Some(def) = areas.list.get(ai) else { return };
    let lift = |p: Vec2, dy: f32| Vec3::new(p.x, terrain_height_at(&grid, p.x, p.y) + dy, p.y);
    let blue = Color::srgb(0.55, 0.76, 0.98);
    for rt in &flow.routes {
        if !matches!(rt.cargo, Cargo::Workers) {
            continue;
        }
        // Routes run town -> worksite. Which end is "the other place"?
        let other_end = match def.kind {
            AreaKind::Urbana if rt.area == ai => rt.pts.last(), // my workers go THERE
            AreaKind::Economica | AreaKind::Puerto if rt.dest == Some(ai) => rt.pts.first(),
            _ => continue,
        };
        for w in rt.pts.windows(2) {
            gizmos.line(lift(w[0], 0.16), lift(w[1], 0.16), blue);
            gizmos.line(lift(w[0], 0.09), lift(w[1], 0.09), blue.with_alpha(0.45));
        }
        if let Some(&p) = other_end {
            diamond(&mut gizmos, lift(p, 0.20), 0.4, blue);
        }
    }
}

// === EXPORT-PATH GLOW: "does my caña reach a port, and where does it fail?" ===

/// Small diamond marker (the dock end of a glowing path).
fn diamond(gizmos: &mut Gizmos, c: Vec3, r: f32, color: Color) {
    let pts = [
        c + Vec3::new(r, 0.0, 0.0),
        c + Vec3::new(0.0, 0.0, r),
        c + Vec3::new(-r, 0.0, 0.0),
        c + Vec3::new(0.0, 0.0, -r),
    ];
    for k in 0..4 {
        gizmos.line(pts[k], pts[(k + 1) % 4], color);
    }
}

/// With the Select tool on an Económica: glow its path to the port.
/// Exporting -> its ACTUAL routes in gold, dock marked. Stranded -> the
/// hypothetical M1 cheapest corridor to the NEAREST dock, teal where the
/// lattice already exists and RED across empty terrain — the red stretch
/// IS the road the player must draw ("visual proof of where it didn't
/// reach", Toni 2026-07-18).
#[allow(clippy::too_many_arguments)]
fn draw_export_path(
    tool: Res<PaintTool>,
    areas: Res<Areas>,
    flow: Res<FlowState>,
    grid: Res<ZoneGrid>,
    field: Option<Res<CostField>>,
    mut cache: Local<Option<(usize, f32, Option<crate::routing::Route>)>>,
    mut gizmos: Gizmos,
) {
    if tool.0 != Tool::Select || !grid.ready {
        return;
    }
    let Some(ai) = areas.active else {
        *cache = None;
        return;
    };
    let Some(def) = areas.list.get(ai) else { return };
    if def.kind != AreaKind::Economica || def.exploit.is_none() {
        return;
    }
    let lift = |p: Vec2, dy: f32| Vec3::new(p.x, terrain_height_at(&grid, p.x, p.y) + dy, p.y);
    let exported = flow.exported_by.get(ai).copied().unwrap_or(0.0);
    if exported > 0.0 {
        // ACTUAL routes: a double-stroked gold glow, dock diamond at the end.
        let gold = Color::srgb(1.0, 0.85, 0.35);
        for rt in flow
            .routes
            .iter()
            .filter(|r| r.area == ai && matches!(r.cargo, Cargo::Goods(_)))
        {
            for w in rt.pts.windows(2) {
                gizmos.line(lift(w[0], 0.18), lift(w[1], 0.18), gold);
                gizmos.line(lift(w[0], 0.10), lift(w[1], 0.10), gold.with_alpha(0.45));
            }
            if let Some(&end) = rt.pts.last() {
                diamond(&mut gizmos, lift(end, 0.22), 0.4, gold);
            }
        }
        return;
    }
    if flow.produced_by.get(ai).copied().unwrap_or(0.0) <= 0.0 {
        return; // nothing produced yet — nothing to trace
    }
    // STRANDED: hypothetical corridor. Cached per (area, last solve).
    let Some(field) = field.as_deref() else { return };
    let stale = cache
        .as_ref()
        .map_or(true, |(a, t, _)| *a != ai || *t != flow.last_solve);
    if stale {
        let route = hypothetical_route(&grid, ai, &flow, field);
        *cache = Some((ai, flow.last_solve, route));
    }
    let Some((_, _, Some(rt))) = cache.as_ref() else {
        return;
    };
    let net_c = Color::srgb(0.25, 0.72, 0.60);
    let gap_c = Color::srgb(0.95, 0.30, 0.20);
    for w in rt.pts.windows(2) {
        let mid = (w[0] + w[1]) * 0.5;
        let gap = grid
            .cell_at_world(mid.x, mid.y)
            .map_or(true, |(c, r)| grid.zones[r * grid.cols + c] == Zone::Empty);
        if gap {
            // The missing link: double-stroked warning red.
            gizmos.line(lift(w[0], 0.18), lift(w[1], 0.18), gap_c);
            gizmos.line(lift(w[0], 0.10), lift(w[1], 0.10), gap_c);
        } else {
            gizmos.line(lift(w[0], 0.14), lift(w[1], 0.14), net_c);
        }
    }
    if let Some(&end) = rt.pts.last() {
        diamond(&mut gizmos, lift(end, 0.22), 0.4, net_c);
    }
}

/// M1 cheapest corridor from the área's developed heart to the nearest
/// dock centroid (crosses any terrain — that's the point: it shows the
/// gap the lattice can't cross today).
fn hypothetical_route(
    grid: &ZoneGrid,
    ai: usize,
    flow: &FlowState,
    field: &CostField,
) -> Option<crate::routing::Route> {
    let Some((bc0, br0, bc1, br1)) = grid.active else {
        return None;
    };
    let cols = grid.cols;
    let id = (ai + 1) as u16;
    // Centroid of the área's developed cells, then its closest own cell.
    let (mut sum, mut cnt) = (Vec2::ZERO, 0u32);
    for r in br0..=br1 {
        for c in bc0..=bc1 {
            let i = r * cols + c;
            if grid.area[i] == id && grid.developed[i] {
                sum += Vec2::new(X0 + (c as f32 + 0.5) * CELL, Z0 + (r as f32 + 0.5) * CELL);
                cnt += 1;
            }
        }
    }
    if cnt == 0 {
        return None;
    }
    let start = sum / cnt as f32;
    let dock = flow
        .dock_centroids
        .iter()
        .min_by(|(_, a), (_, b)| a.distance(start).total_cmp(&b.distance(start)))
        .map(|(_, p)| *p)?;
    crate::routing::route(field, grid, start, dock)
}

// === UI: the national ledger chip (top-right) ==================================

#[derive(Resource)]
struct EconUiRefs {
    date: Entity,
    money: Entity,
    flows: Entity,
    /// The daily LEDGER line: every fixed bill + import spend -> neto
    /// (the food bill used to be invisible and the treasury read frozen).
    costs: Entity,
    pops: Entity,
    fuel: Entity,
    /// The pause button's label ("||" running / ">" paused).
    pause_txt: Entity,
    /// M8 ticker panel root (hidden while empty) + its text lines,
    /// newest first.
    ticker_root: Entity,
    ticker_lines: Vec<Entity>,
}

/// Lines the ticker panel shows at once.
const TICKER_LINES: usize = 6;

/// Time-control buttons on the calendar chip: << slower (down the 1/4/16
/// ladder, then pause), pause/play toggle, >> faster (resume, then up).
#[derive(Component, Clone, Copy, PartialEq)]
enum TimeBtn {
    Slower,
    Pause,
    Faster,
}

/// Same ladder as the 8/9/0 keys.
const SPEED_STEPS: [u32; 3] = [1, 4, 16];

const TIME_BTN_BG: Color = Color::srgba(0.18, 0.19, 0.22, 0.9);

pub(crate) fn fmt_money(v: f64) -> String {
    let (sign, v) = if v < 0.0 { ("-", -v) } else { ("", v) };
    if v >= 1e6 {
        format!("{}${:.2}M", sign, v / 1e6)
    } else if v >= 1e3 {
        format!("{}${:.0}k", sign, v / 1e3)
    } else {
        format!("{}${:.0}", sign, v)
    }
}

/// "84k" / "1.2M" — quantities without the peso sign.
fn fmt_qty(v: f32) -> String {
    if v >= 1e6 {
        format!("{:.1}M", v / 1e6)
    } else if v >= 1e3 {
        format!("{:.1}k", v / 1e3)
    } else {
        format!("{:.0}", v)
    }
}

fn setup_econ_ui(mut commands: Commands) {
    let mut date = None;
    let mut money = None;
    let mut flows = None;
    let mut costs = None;
    let mut pops = None;
    let mut fuel = None;
    let mut pause_txt = None;
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(12.0),
                top: Val::Px(12.0),
                padding: UiRect::all(Val::Px(8.0)),
                row_gap: Val::Px(3.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::End,
                ..default()
            },
            BackgroundColor(Color::srgba(0.07, 0.08, 0.10, 0.92)),
            Interaction::default(),
        ))
        .with_children(|col| {
            let line = |col: &mut ChildSpawnerCommands, size: f32, color: Color| {
                col.spawn((
                    Text::new(""),
                    TextFont {
                        font_size: size,
                        ..default()
                    },
                    TextColor(color),
                ))
                .id()
            };
            date = Some(line(col, 13.0, Color::srgb(0.85, 0.85, 0.80)));
            // Time controls: << slower | pause/play | faster >>.
            col.spawn(Node {
                flex_direction: FlexDirection::Row,
                column_gap: Val::Px(4.0),
                ..default()
            })
            .with_children(|row| {
                let mut btn = |which: TimeBtn, label: &str| -> Entity {
                    let mut txt = None;
                    row.spawn((
                        Button,
                        which,
                        Node {
                            padding: UiRect::axes(Val::Px(9.0), Val::Px(2.0)),
                            ..default()
                        },
                        BackgroundColor(TIME_BTN_BG),
                    ))
                    .with_children(|b| {
                        txt = Some(
                            b.spawn((
                                Text::new(label),
                                TextFont {
                                    font_size: 12.0,
                                    ..default()
                                },
                                TextColor(Color::srgb(0.85, 0.85, 0.80)),
                            ))
                            .id(),
                        );
                    });
                    txt.unwrap()
                };
                btn(TimeBtn::Slower, "<<");
                pause_txt = Some(btn(TimeBtn::Pause, "||"));
                btn(TimeBtn::Faster, ">>");
            });
            money = Some(line(col, 16.0, Color::WHITE));
            flows = Some(line(col, 12.0, Color::srgb(0.70, 0.75, 0.70)));
            costs = Some(line(col, 12.0, Color::srgb(0.80, 0.68, 0.60)));
            pops = Some(line(col, 12.0, Color::srgb(0.70, 0.73, 0.78)));
            fuel = Some(line(col, 12.0, Color::srgb(0.78, 0.72, 0.62)));
        });
    // M8 event ticker: dated one-liners under the Guia panel (top-left).
    // Hidden until the first event; newest line on top, older ones dim.
    let mut ticker_lines = Vec::new();
    let ticker_root = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(10.0),
                top: Val::Px(48.0),
                padding: UiRect::all(Val::Px(6.0)),
                row_gap: Val::Px(2.0),
                flex_direction: FlexDirection::Column,
                display: Display::None,
                ..default()
            },
            BackgroundColor(Color::srgba(0.07, 0.08, 0.10, 0.80)),
            Interaction::default(),
        ))
        .with_children(|col| {
            for k in 0..TICKER_LINES {
                let dim = 1.0 - k as f32 * 0.13;
                ticker_lines.push(
                    col.spawn((
                        Text::new(""),
                        TextFont {
                            font_size: 11.0,
                            ..default()
                        },
                        TextColor(Color::srgb(0.85 * dim, 0.86 * dim, 0.80 * dim)),
                    ))
                    .id(),
                );
            }
        })
        .id();
    commands.insert_resource(EconUiRefs {
        date: date.unwrap(),
        money: money.unwrap(),
        flows: flows.unwrap(),
        costs: costs.unwrap(),
        pops: pops.unwrap(),
        fuel: fuel.unwrap(),
        pause_txt: pause_txt.unwrap(),
        ticker_root,
        ticker_lines,
    });
}

/// Mirror the Ticker resource into its panel (newest first).
fn update_ticker_ui(
    ticker: Res<Ticker>,
    refs: Res<EconUiRefs>,
    mut nodes: Query<&mut Node>,
    mut texts: Query<&mut Text>,
) {
    if !ticker.is_changed() {
        return;
    }
    if let Ok(mut node) = nodes.get_mut(refs.ticker_root) {
        node.display = if ticker.0.is_empty() {
            Display::None
        } else {
            Display::Flex
        };
    }
    for (k, &line) in refs.ticker_lines.iter().enumerate() {
        let msg = ticker
            .0
            .iter()
            .rev()
            .nth(k)
            .map(|(day, m)| {
                crate::urbanism::ascii_safe(&format!("{} - {}", GameClock::date_of(*day), m))
            })
            .unwrap_or_default();
        if let Ok(mut t) = texts.get_mut(line) {
            if t.0 != msg {
                t.0 = msg;
            }
        }
    }
}

/// Clicks on the chip's time buttons. Slower walks DOWN the 1/4/16 ladder
/// and pauses below x1; Faster resumes from pause, then walks UP; the
/// middle button is the Space toggle. Hover/press tint the button.
fn time_buttons(
    mut btns: Query<(&Interaction, &TimeBtn, &mut BackgroundColor), Changed<Interaction>>,
    mut clock: ResMut<GameClock>,
    mut speed: ResMut<SimSpeed>,
    mut timer: ResMut<SimTimer>,
    mut status: ResMut<Status>,
) {
    for (it, which, mut bg) in &mut btns {
        *bg = BackgroundColor(match it {
            Interaction::Pressed => Color::srgba(0.46, 0.42, 0.28, 0.95),
            Interaction::Hovered => Color::srgba(0.30, 0.31, 0.35, 0.95),
            Interaction::None => TIME_BTN_BG,
        });
        if *it != Interaction::Pressed {
            continue;
        }
        match which {
            TimeBtn::Pause => toggle_pause(&mut clock, &mut status),
            TimeBtn::Faster => {
                if clock.paused {
                    toggle_pause(&mut clock, &mut status);
                } else if let Some(&next) = SPEED_STEPS.iter().find(|&&s| s > speed.0) {
                    set_sim_speed(next, &mut speed, &mut timer, &mut status);
                }
            }
            TimeBtn::Slower => {
                if clock.paused {
                    continue; // already at the bottom of the ladder
                }
                match SPEED_STEPS.iter().rev().find(|&&s| s < speed.0) {
                    Some(&next) => set_sim_speed(next, &mut speed, &mut timer, &mut status),
                    None => toggle_pause(&mut clock, &mut status),
                }
            }
        }
    }
}

fn update_econ_ui(
    clock: Res<GameClock>,
    treasury: Res<Treasury>,
    speed: Res<SimSpeed>,
    fuel: Res<FuelReserve>,
    flow: Res<FlowState>,
    tech: Res<crate::tech::TechState>,
    refs: Res<EconUiRefs>,
    mut texts: Query<&mut Text>,
) {
    let mut set = |e: Entity, s: String| {
        if let Ok(mut t) = texts.get_mut(e) {
            if t.0 != s {
                t.0 = s;
            }
        }
    };
    set(
        refs.date,
        if clock.paused {
            format!("PAUSA  {}", clock.date_string())
        } else {
            format!("{}  x{}", clock.date_string(), speed.0)
        },
    );
    // The pause button shows the ACTION: "||" while running, ">" paused.
    set(
        refs.pause_txt,
        if clock.paused { ">" } else { "||" }.to_string(),
    );
    set(refs.money, fmt_money(treasury.0));
    set(
        refs.flows,
        if flow.produced > 0.0 {
            // M5.5: name the goods whose world quota is full — the chip
            // must say WHY more fields no longer mean more income.
            let full: Vec<&str> = (0..NGOODS)
                .filter(|&k| {
                    flow.market_cap[k] > 0.0 && flow.market_sold[k] >= flow.market_cap[k] - 0.5
                })
                .map(|k| crate::market::GOODS[k].label())
                .collect();
            format!(
                "Exporta {:.0} t/dia  venta +{}/dia{}{}",
                flow.delivered,
                fmt_money(flow.income),
                if flow.congested > 0 { "  CONGESTION" } else { "" },
                if full.is_empty() {
                    String::new()
                } else {
                    format!("  CUPO {}", full.join("/"))
                }
            )
        } else {
            "Sin produccion (desarrolla una Economica)".to_string()
        },
    );
    // The DAILY LEDGER: venta minus every standing bill and the import
    // spend = neto operativo. Import orders buy with whatever remains, so
    // a booming export line with neto ~$0 means "the ration is eating the
    // budget" — say it in numbers, not as a frozen treasury.
    let neto = flow.income
        - flow.wages
        - flow.admin
        - tech.edu_cost
        - flow.maint_cost
        - flow.spend_food
        - flow.spend_fuel;
    set(
        refs.costs,
        if flow.income > 0.0
            || flow.wages > 0.0
            || flow.spend_food > 0.0
            || flow.spend_fuel > 0.0
        {
            let mut s = format!(
                "Gastos/dia: sal {}  adm {}  edu {}  mant {}",
                fmt_money(flow.wages),
                fmt_money(flow.admin),
                fmt_money(tech.edu_cost),
                fmt_money(flow.maint_cost)
            );
            if flow.spend_food > 0.5 {
                s.push_str(&format!("  comida {}", fmt_money(flow.spend_food)));
            }
            if flow.spend_fuel > 0.5 {
                s.push_str(&format!("  fuel {}", fmt_money(flow.spend_fuel)));
            }
            s.push_str(&format!(
                "  ->  neto {}{}/dia",
                if neto >= 0.0 { "+" } else { "" },
                fmt_money(neto)
            ));
            s
        } else {
            String::new()
        },
    );
    set(
        refs.pops,
        if flow.population > 0.0 {
            let mut s = format!("Pob {}", fmt_qty(flow.population));
            // M5.5: occupancy — empty houses are the over-building signal.
            let housing: f32 = flow.housing_by.iter().sum();
            let housed: f32 = flow.pop_by.iter().sum();
            if housing > 0.5 {
                s.push_str(&format!("  Casas {:.0}%", housed / housing * 100.0));
            }
            let jobs: f32 = flow.demand_by.iter().sum();
            if jobs > 0.5 {
                s.push_str(&format!("  Empleo {:.0}%", flow.employment * 100.0));
            }
            // M10: the ration line — fed share of the urban population,
            // with the informational clearing price when scarcity bites.
            if flow.food_demand > 0.05 {
                let supplied = flow.food_supplied + flow.food_imported;
                let fed = (supplied / flow.food_demand).min(1.0);
                s.push_str(&format!("  Comida {:.0}%", fed * 100.0));
                if fed < 0.999 {
                    s.push_str(&format!(" (real {})", fmt_money(flow.clearing_food)));
                }
            }
            s
        } else {
            String::new()
        },
    );
    let days = if fuel.burn > 0.05 {
        (fuel.t / fuel.burn as f64).min(999.0)
    } else {
        999.0
    };
    set(
        refs.fuel,
        format!(
            "{}Fuel {} t ({:.0} d)  red {:.0}%",
            if fuel.embargo { "EMBARGO (canal gris) — " } else { "" },
            fmt_qty(fuel.t as f32),
            days,
            fuel.factor * 100.0
        ),
    );
}
