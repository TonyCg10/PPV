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

mod clock;
mod flows;
mod fuel;
mod labor;
mod obras;
mod panel;
mod treasury;
mod viz;

pub use clock::*;
pub use flows::*;
pub use fuel::*;
pub use labor::*;
pub use obras::*;
pub use panel::*;
pub use treasury::*;
pub use viz::*;

use bevy::prelude::*;

use crate::market::{
    FoodPolicy, ImportOrders, WorldMarket,
};

// === TUNING (all M2-M5 balance lives here) =====================================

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
            .insert_resource(Obras::from_env())
            .insert_resource(Debt::default())
            .insert_resource(Fiscal::default())
            .insert_resource(Ticker::default())
            .insert_resource(WorldMarket::default())
            .insert_resource(crate::market::ShowMarket::default())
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
                    // The daily logic, strictly ordered (day_tick before the
                    // events that read its solve). Nested to stay under Bevy's
                    // 20-element system-tuple ceiling now the draws grew.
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
                    )
                        .chain(),
                    // The map/UI draws — order-independent among themselves,
                    // all after the logic group.
                    (
                        draw_trucks,
                        draw_congestion,
                        draw_flows,
                        draw_load,
                        draw_wear,
                        draw_obras,
                        draw_worker_paths,
                        draw_export_path,
                        update_econ_ui,
                        update_ticker_ui,
                    ),
                )
                    .chain()
                    .after(crate::urbanism::tick_sim),
            );
    }
}

