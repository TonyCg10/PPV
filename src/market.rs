//! M7 — World Market v1 (phase-4 §M7, shipped 2026-07-18).
//!
//! ONE table prices every good in the game (the "no priced goods outside
//! the market" rule): world SELL price (what the world pays you), world BUY
//! price (sell × spread — the world's cut), per-day export volume caps
//! (M5.5's wall 2 lives here now) and per-CHANNEL import availability.
//!
//! Channels are proto-partners (piece 6): BLOC (cheap, generous — the
//! Soviet line) and GRAY (×2.5 premium, thin — smugglers and neutral
//! flags). The F8 embargo closes the BLOC only: imports degrade to the
//! expensive scarce gray channel, they never zero (the Special Period was
//! expensive scarce fuel, not none). At T1 the channels become agents
//! behind this same interface.
//!
//! Prices are DERIVED from the B2 anchors, not hand-tuned per good:
//!   1. numeraire = 1 pop-day of food, value 1 peso BY DEFINITION;
//!   2. wage = WAGE_K × subsistence (the one dial);
//!   3. world prices = per-good RATIOS in the numeraire, replayed by the
//!      scripted event spine (piece 5) — the pink-sheet drama is data.
//! `tools/11_price_anchors.py` is the B2 spreadsheet: real 1975-ish
//! pink-sheet prices, the compression applied to keep game balance, and a
//! check that THIS file's ratios match its output.
//!
//! Standing import orders (piece 2): per-good policy executed daily by
//! day_tick — M4's fuel auto-buy became the default order on the fuel row
//! ("keep 60 reserve-days"). Imports arrive THROUGH DOCKS (piece 3),
//! consuming the same per-port throughput as exports — importing competes
//! with exporting and losing a port is spatial.

use bevy::prelude::*;

use crate::urbanism::Exploit;

// === B2 ANCHORS (the only tuned numbers — see tools/11_price_anchors.py) =======

/// Anchor 1 — the numeraire: 1 pop-day of food ≡ 1 peso. Every other price
/// is a ratio against this.
pub const SUBSISTENCE_PESOS: f64 = 1.0;
/// Anchor 2 — wage = k × subsistence. THE one tunable dial (T1: k splits
/// by class and becomes political).
pub const WAGE_K: f64 = 2.0;
/// $ per worker per day — the labor content of everything (B2: value
/// theory and pops-as-flow are the same object). Informational at M8
/// (per-área balance, carve projections); charged for real with internal
/// consumption (M10).
pub const WAGE_DAY: f64 = SUBSISTENCE_PESOS * WAGE_K;

/// The world's cut when YOU buy: import price = sell × spread (bloc).
const BUY_SPREAD: f64 = 1.25;
/// Gray-channel premium over the bloc price (embargo economics).
const GRAY_PREMIUM: f64 = 2.5;

// === GOODS =====================================================================

/// Every priced good in the game (M9 expanded the table): the raw
/// exploits, the processed goods their mills emit, food, and fuel.
/// Refinería output is NOT a market good — it lands in the national fuel
/// reserve (import substitution, the T0-extended petróleo note).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Good {
    Cana,
    Cafe,
    Madera,
    Cantera,
    Niquel,
    Tabaco,
    Petroleo,
    Cultivos,
    Azucar,
    Tablones,
    Fuel,
}

pub const NGOODS: usize = 11;
pub const GOODS: [Good; NGOODS] = [
    Good::Cana,
    Good::Cafe,
    Good::Madera,
    Good::Cantera,
    Good::Niquel,
    Good::Tabaco,
    Good::Petroleo,
    Good::Cultivos,
    Good::Azucar,
    Good::Tablones,
    Good::Fuel,
];

impl Good {
    pub fn label(self) -> &'static str {
        match self {
            Good::Cana => "Cana",
            Good::Cafe => "Cafe",
            Good::Madera => "Madera",
            Good::Cantera => "Cantera",
            Good::Niquel => "Niquel",
            Good::Tabaco => "Tabaco",
            Good::Petroleo => "Petroleo",
            Good::Cultivos => "Cultivos",
            Good::Azucar => "Azucar",
            Good::Tablones => "Tablones",
            Good::Fuel => "Fuel",
        }
    }

    /// The raw good a producing exploit ships. Mills have no raw good —
    /// see `chain()` for what they emit.
    pub fn from_exploit(e: Exploit) -> Good {
        match e {
            Exploit::Cana => Good::Cana,
            Exploit::Cafe => Good::Cafe,
            Exploit::Madera => Good::Madera,
            Exploit::Cantera => Good::Cantera,
            Exploit::Niquel => Good::Niquel,
            Exploit::Tabaco => Good::Tabaco,
            Exploit::Petroleo => Good::Petroleo,
            Exploit::Cultivos => Good::Cultivos,
            // Mills don't produce a raw good; callers gate on is_mill().
            Exploit::Central => Good::Azucar,
            Exploit::Aserradero => Good::Tablones,
            Exploit::Refineria => Good::Fuel,
        }
    }

    pub fn idx(self) -> usize {
        match self {
            Good::Cana => 0,
            Good::Cafe => 1,
            Good::Madera => 2,
            Good::Cantera => 3,
            Good::Niquel => 4,
            Good::Tabaco => 5,
            Good::Petroleo => 6,
            Good::Cultivos => 7,
            Good::Azucar => 8,
            Good::Tablones => 9,
            Good::Fuel => 10,
        }
    }

    /// Anchor 3 — base world price RATIO: subsistence-days per ton
    /// (pink-sheet ratios, game-compressed — tools/11 documents both).
    /// The original four reproduce the M2-tuned $ prices exactly; the M9
    /// additions are ROUGH (iteration discipline: numbers stay rough
    /// until M15.5 spends the balance ledger).
    fn base_ratio(self) -> f64 {
        match self {
            Good::Cana => 120.0,
            Good::Cafe => 400.0,
            Good::Madera => 220.0,
            Good::Cantera => 300.0,
            Good::Niquel => 900.0,
            Good::Tabaco => 800.0,
            Good::Petroleo => 45.0, // heavy Cuban crude, discounted
            Good::Cultivos => 150.0,
            Good::Azucar => 360.0,   // the processed premium: 0.5 t/t at x3
            Good::Tablones => 550.0, // 0.6 t/t at x2.5
            Good::Fuel => 60.0,
        }
    }

    /// M5.5 wall 2, now a market column: t/day the world buys of this good.
    /// Fuel isn't exportable at T0 (refinería output feeds the reserve).
    fn base_export_cap(self) -> f32 {
        match self {
            Good::Cana => 800.0,
            Good::Cafe => 150.0,
            Good::Madera => 300.0,
            Good::Cantera => 500.0,
            Good::Niquel => 120.0,
            Good::Tabaco => 60.0,
            Good::Petroleo => 200.0,
            Good::Cultivos => 400.0,
            Good::Azucar => 500.0,
            Good::Tablones => 200.0,
            Good::Fuel => 0.0,
        }
    }

    /// Import availability t/day per channel (bloc, gray). Fuel and FOOD
    /// (M10: the state buys the ration shortfall) import at T0. M15.6:
    /// construction materials too — the obras bootstrap floor (an island
    /// without quarries builds, expensively; degrade-never-zero). Numbers
    /// first-guess → ledger.
    fn base_import_avail(self) -> (f32, f32) {
        match self {
            Good::Fuel => (400.0, 120.0),
            Good::Cultivos => (800.0, 250.0),
            Good::Cantera => (150.0, 50.0),
            Good::Tablones => (80.0, 25.0),
            _ => (0.0, 0.0),
        }
    }
}

// === M9 CHAINS (one step, flagship #1) =========================================

/// Where a mill's output goes.
#[derive(Clone, Copy, PartialEq)]
pub enum MillOutput {
    /// A market good that trucks mill → port and exports at the premium.
    Market(Good),
    /// Straight into the national fuel reserve (refinería — import
    /// substitution; no second truck leg, the reserve is national).
    FuelReserve,
}

#[derive(Clone, Copy)]
pub struct Chain {
    pub input: Good,
    /// Output tons per input ton.
    pub ratio: f32,
    pub output: MillOutput,
}

/// The one-step chains. A mill is an Económica whose exploit transforms
/// instead of extracts; field→mill→port is the two-leg routing decision.
pub fn chain(e: Exploit) -> Option<Chain> {
    match e {
        Exploit::Central => Some(Chain {
            input: Good::Cana,
            ratio: 0.5,
            output: MillOutput::Market(Good::Azucar),
        }),
        Exploit::Aserradero => Some(Chain {
            input: Good::Madera,
            ratio: 0.6,
            output: MillOutput::Market(Good::Tablones),
        }),
        Exploit::Refineria => Some(Chain {
            input: Good::Petroleo,
            ratio: 0.7,
            output: MillOutput::FuelReserve,
        }),
        _ => None,
    }
}

/// Input tons per day one developed mill cell can process.
pub const MILL_IN_PER_CELL: f32 = 30.0;

// === M10 FOOD (internal consumption) ===========================================

/// Share of URBAN pop-days the state food program covers (la libreta) —
/// the modeled margin; the rest of eating is abstract, like most urban
/// employment (M5.5 precedent). Campo feeds itself.
pub const RATION_SHARE: f32 = 0.10;
/// Pop-days one ton of cultivos feeds. Internal subsistence value per ton
/// = FEED_PER_TON × numeraire = $250 > the $150 world price: exporting
/// food is worth less than eating it (the allocation dilemma is real).
pub const FEED_PER_TON: f32 = 250.0;

/// M10 allocation policy v1 — who gets the cultivos first.
#[derive(Resource, Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum FoodPolicy {
    /// Feed the cities first; export only the leftover.
    #[default]
    Casa,
    /// Reserve half the harvest for export, feed with the rest.
    Equilibrio,
    /// Fill the export quota first; the cities eat the remainder.
    Exportar,
}

impl FoodPolicy {
    pub fn label(self) -> &'static str {
        match self {
            FoodPolicy::Casa => "Casa",
            FoodPolicy::Equilibrio => "Equilibrio",
            FoodPolicy::Exportar => "Exportar",
        }
    }
}

// === THE TABLE =================================================================

#[derive(Clone, Copy)]
struct GoodRow {
    /// Scripted-event price multiplier over the base ratio (1.0 = base).
    mult: f64,
    avail_bloc: f32,
    avail_gray: f32,
}

/// Piece 1: the goods table. `sell`/`buy`/`avail`/`export_cap` are the
/// four columns; events move `mult` on the scripted spine.
#[derive(Resource)]
pub struct WorldMarket {
    rows: [GoodRow; NGOODS],
    /// PPV_WORLD=<mult> scales export caps (quota testing knob, kept).
    world_mult: f32,
    events: Vec<MarketEvent>,
    fired: usize,
}

impl Default for WorldMarket {
    fn default() -> Self {
        let world_mult = std::env::var("PPV_WORLD")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(1.0);
        Self {
            rows: GOODS.map(|g| {
                let (avail_bloc, avail_gray) = g.base_import_avail();
                GoodRow {
                    mult: 1.0,
                    avail_bloc,
                    avail_gray,
                }
            }),
            world_mult,
            events: script(),
            fired: 0,
        }
    }
}

impl WorldMarket {
    /// What the world pays you per ton, today.
    pub fn sell(&self, g: Good) -> f64 {
        g.base_ratio() * self.rows[g.idx()].mult * SUBSISTENCE_PESOS
    }

    /// What YOU pay per imported ton through a channel.
    pub fn buy(&self, g: Good, gray: bool) -> f64 {
        self.sell(g) * BUY_SPREAD * if gray { GRAY_PREMIUM } else { 1.0 }
    }

    /// Import availability t/day through a channel.
    pub fn avail(&self, g: Good, gray: bool) -> f32 {
        let row = &self.rows[g.idx()];
        if gray { row.avail_gray } else { row.avail_bloc }
    }

    /// Export caps indexed by Good::idx() (PPV_WORLD scales all).
    pub fn export_caps(&self) -> [f32; NGOODS] {
        GOODS.map(|g| g.base_export_cap() * self.world_mult)
    }

    /// M15.8: the scripted-event price multiplier on a good (1.0 = base) —
    /// the Mercado panel marks event-moved prices.
    pub fn event_mult(&self, g: Good) -> f64 {
        self.rows[g.idx()].mult
    }
}

/// M15.8: the Mercado panel toggle ("Mercado" button in Capas) — the
/// spreadsheet the player plays against finally has a UI.
#[derive(Resource, Default)]
pub struct ShowMarket(pub bool);

// === THE SCRIPTED SPINE (piece 5) ==============================================

enum Effect {
    /// Set a good's price multiplier (absolute, not cumulative).
    Price(Good, f64),
    /// The bloc closes for good (1991) — F8 can still toggle the flag, but
    /// history decreed it once.
    BlocCloses,
}

struct MarketEvent {
    day: u32,
    msg: &'static str,
    effects: Vec<Effect>,
}

const MONTH_LEN: [u32; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];

/// Game-day number of a calendar date (day 0 = 1 Ene 1959, GameClock's
/// epoch — keep the leap rule in sync with economy::GameClock).
pub(crate) fn day_of(year: u32, month: usize, day: u32) -> u32 {
    let mut d = 0u32;
    for y in 1959..year {
        d += if y % 4 == 0 { 366 } else { 365 };
    }
    let leap = year % 4 == 0;
    for m in 0..month - 1 {
        d += MONTH_LEN[m] + (leap && m == 1) as u32;
    }
    d + day - 1
}

/// History as data: price shifts and channel conditions keyed to game
/// dates. The tech timeline (§H) plugs into this same spine later.
fn script() -> Vec<MarketEvent> {
    vec![
        MarketEvent {
            day: day_of(1960, 7, 1),
            msg: "La URSS compra la zafra con prima: Cana x1.6",
            effects: vec![Effect::Price(Good::Cana, 1.6)],
        },
        MarketEvent {
            day: day_of(1973, 10, 17),
            msg: "Crisis del petroleo: Fuel x2.8",
            effects: vec![Effect::Price(Good::Fuel, 2.8)],
        },
        MarketEvent {
            day: day_of(1977, 7, 1),
            msg: "Helada en Brasil: Cafe x2.0",
            effects: vec![Effect::Price(Good::Cafe, 2.0)],
        },
        MarketEvent {
            day: day_of(1981, 1, 1),
            msg: "El cafe se normaliza: Cafe x1.2",
            effects: vec![Effect::Price(Good::Cafe, 1.2)],
        },
        MarketEvent {
            day: day_of(1986, 1, 1),
            msg: "Contra-shock petrolero: Fuel x1.4",
            effects: vec![Effect::Price(Good::Fuel, 1.4)],
        },
        MarketEvent {
            day: day_of(1991, 1, 1),
            msg: "CAE EL BLOQUE: fin de la prima azucarera, el canal barato se cierra — PERIODO ESPECIAL",
            effects: vec![Effect::Price(Good::Cana, 1.0), Effect::BlocCloses],
        },
    ]
}

/// Fires due events once the calendar reaches them (runs after day_tick).
/// PPV_DAY=<n> starts the clock mid-history: the catch-up loop replays
/// every earlier event on the first tick so state is consistent.
pub fn market_events(
    clock: Res<crate::economy::GameClock>,
    mut market: ResMut<WorldMarket>,
    mut fuel: ResMut<crate::economy::FuelReserve>,
    mut ticker: ResMut<crate::economy::Ticker>,
    mut status: ResMut<crate::urbanism::Status>,
) {
    while market.fired < market.events.len() && clock.day >= market.events[market.fired].day {
        let i = market.fired;
        market.fired += 1;
        let (day, msg) = (market.events[i].day, market.events[i].msg);
        let effects = std::mem::take(&mut market.events[i].effects);
        for e in &effects {
            match e {
                Effect::Price(g, m) => market.rows[g.idx()].mult = *m,
                Effect::BlocCloses => fuel.embargo = true,
            }
        }
        market.events[i].effects = effects;
        crate::economy::tick_event(&mut ticker, day, format!("MERCADO: {}", msg));
        crate::urbanism::say(&mut status, format!("MERCADO: {}", msg));
    }
}

// === STANDING IMPORT ORDERS (piece 2) ==========================================

/// A per-good import policy the game executes daily, overridable. Only
/// fuel ships at T0; the struct is the shape every good will use.
pub struct ImportOrder {
    /// Keep the stock at this many days of consumption...
    pub target_days: f64,
    /// ...but never let the target fall below this floor (a cold-start
    /// burn of ~0 would otherwise never buy).
    pub min_stock: f64,
    /// Daily spending ceiling for this order.
    pub max_spend_day: f64,
}

#[derive(Resource)]
pub struct ImportOrders {
    pub fuel: Option<ImportOrder>,
    /// M10: buy the urban ration SHORTFALL daily (no stock — food is eaten
    /// the day it lands). None = the cities eat only what the map delivers.
    pub food: Option<ImportOrder>,
}

impl Default for ImportOrders {
    fn default() -> Self {
        // M4's auto-buy, restated as policy: hold ~60 days of burn (above
        // the 45-day full-throughput threshold) instead of topping the tank.
        Self {
            fuel: Some(ImportOrder {
                target_days: 60.0,
                min_stock: 6_000.0,
                max_spend_day: f64::INFINITY,
            }),
            food: Some(ImportOrder {
                target_days: 0.0, // unused for food (daily shortfall buy)
                min_stock: 0.0,
                max_spend_day: f64::INFINITY,
            }),
        }
    }
}
