//! Treasury + costs, port upgrades, maintenance (moved from economy.rs, M15.4).

use bevy::prelude::*;

use super::ADMIN_PER_CELL;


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

// --- M15 upkeep: everything decays; the budget decides what survives ---
/// Wear points per day on every network cell, just from weather.
pub(crate) const WEAR_BASE: f32 = 3.6;
/// Extra wear per day at 100% load (use it and it wears).
pub(crate) const WEAR_LOAD: f32 = 11.0;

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
    pub(crate) fn rates(self) -> (f64, f32) {
        match self {
            Maintenance::Off => (0.0, 0.0),
            Maintenance::Base => (0.1, 6.0),
            Maintenance::Total => (0.35, 16.0),
        }
    }
}

/// The wallet (M2): one number. You can go broke — then development waits
/// and roads refuse (degrade, never crash).
#[derive(Resource)]
pub struct Treasury(pub f64);

// --- M15.6 step 1: debt-lite (ruled 2026-07-18, Toni: option (b)) ---
// A negative balance is DEBT: it accrues interest (the number visibly
// worsens) and past a limit the state enters AUSTERIDAD — education and
// maintenance are auto-cut to zero-spend behavior and labor morale sags.
// Degrade-never-zero: the country still runs, expensively and short-
// staffed. Full lender-politics (who holds the debt) stays T1.
// All four numbers are FIRST-GUESS → balance ledger.

/// Yearly interest on a negative balance, charged daily.
pub(crate) const DEBT_INTEREST_YR: f64 = 0.10;
/// Debt at which austerity begins (~10 days of early-game fixed bills).
pub(crate) const AUSTERITY_AT: f64 = -250_000.0;
/// Debt must recover ABOVE this to exit (hysteresis — no flicker).
pub(crate) const AUSTERITY_EXIT: f64 = -50_000.0;
/// Labor-supply multiplier while in austerity (the morale hit).
pub(crate) const AUSTERITY_MORALE: f32 = 0.85;

/// Debt state (M15.6 step 1). `interest_today` feeds the chip's ledger
/// line; `austerity` is read by day_tick (maintenance), tech_daily (edu)
/// and the solver (morale).
#[derive(Resource, Default)]
pub struct Debt {
    pub austerity: bool,
    pub interest_today: f64,
}

// --- M15.9: burocracia v1 (political-layers ruling) ------------------------
// The two political layers earn different COST CURVES — that's what makes a
// división not just a big partición: a división is an INSTITUTION (fixed,
// high, pays a whole government regardless of content); a partición is an
// OFFICE (marginal, scales with contained complexity, near-free empty).
// The partition KIND is the specialization contract (mismatch → admin $ +
// output penalty), and the response is three-way under scarcity: subdivide
// (new fixed cost) / invest (Reforzada, recurring) / tolerate (penalties).
// All numbers first-guess → ledger.

/// $/día per división WITH developed content — a provincial government.
pub(crate) const GOV_DIV_DAY: f64 = 400.0;
/// $/día per empty división (the 15 inactive provinces bill nominal).
pub(crate) const GOV_DIV_EMPTY_DAY: f64 = 10.0;
/// Fixed $/día per partición with developed content (the office).
pub(crate) const OFFICE_PART_DAY: f64 = 4.0;
/// Anti-confetti floor: even an empty partición files paperwork.
pub(crate) const OFFICE_PART_EMPTY_DAY: f64 = 0.5;
/// The INVEST response: a reinforced office's fixed daily premium...
pub(crate) const REINFORCE_COST_DAY: f64 = 60.0;
/// ...which shrinks mismatch toward 1: eff = 1 + (m − 1) × this.
pub(crate) const REINFORCE_MISMATCH_K: f32 = 0.4;
/// Effective mismatch at/above this also penalizes the cells' OUTPUT.
pub const OUTPUT_MISMATCH_AT: f32 = 1.5;
pub(crate) const OUTPUT_MISMATCH_MULT: f32 = 0.85;

/// ONE partition's daily admin bill + its weighted effective mismatch.
/// `cells` = developed cells by CONTENT_CLASSES order. THE pricing
/// function — the solver, the panels and the headless probe all go
/// through it, so the three-way response is measurable by construction.
pub fn partition_admin(
    kind: crate::urbanism::PartitionKind,
    reinforced: bool,
    cells: [u32; 4],
) -> (f64, f32) {
    let total: u32 = cells.iter().sum();
    let mut cost = if total > 0 {
        OFFICE_PART_DAY
    } else {
        OFFICE_PART_EMPTY_DAY
    };
    if reinforced {
        cost += REINFORCE_COST_DAY;
    }
    let mut wsum = 0.0f32;
    for (k, &n) in cells.iter().enumerate() {
        if n == 0 {
            continue;
        }
        let mut m = kind.mismatch(crate::urbanism::CONTENT_CLASSES[k]);
        if reinforced {
            m = 1.0 + (m - 1.0) * REINFORCE_MISMATCH_K;
        }
        cost += n as f64 * ADMIN_PER_CELL * m as f64 * kind.admin_mult();
        wsum += m * n as f32;
    }
    (cost, if total > 0 { wsum / total as f32 } else { 1.0 })
}

/// A cell's EFFECTIVE mismatch under its partition (the output-penalty
/// question asks per cell; reinforcement absorbs most of it).
pub(crate) fn cell_mismatch(
    kind: crate::urbanism::PartitionKind,
    reinforced: bool,
    class: crate::urbanism::ContentClass,
) -> f32 {
    let m = kind.mismatch(class);
    if reinforced {
        1.0 + (m - 1.0) * REINFORCE_MISMATCH_K
    } else {
        m
    }
}

// --- M15.7ii: semilla fiscal (fiscal-circle ruling, Toni's refinement) ---
// The SEED of a real tax system: named revenue STREAMS of the form
// rate × base. Cuba is the test country, not the design ceiling — the
// architectural principle recorded now so the system grows without a
// rewrite: **fiscal revenue = f(ownership)**. STATE property surrenders
// its whole surplus (venta → treasury, modeled since M2); PRIVATE property
// (T1+ reforms, other countries) pays taxes instead. An ownership axis on
// areas is the T1+ hook; T0 hardcodes state-owns-all, so v1 ships ONE
// tax-shaped stream: Servicios (agua/electricidad), an abstract utilities
// tariff per HOUSED pop. The rate must stay small — it taxes abstract
// income (only worksite wages are modeled). First-guess → ledger.

/// Servicios (agua/electricidad): $ per housed pop per day.
pub(crate) const SERVICIOS_RATE: f64 = 0.05;

/// The revenue streams (v1: one). `today` is yesterday's collection —
/// the chip's "tarifas" line.
#[derive(Resource)]
pub struct Fiscal {
    pub servicios_rate: f64,
    pub today: f64,
}

impl Default for Fiscal {
    fn default() -> Self {
        Self {
            servicios_rate: SERVICIOS_RATE,
            today: 0.0,
        }
    }
}
