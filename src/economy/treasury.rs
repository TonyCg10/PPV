//! Treasury + costs, port upgrades, maintenance (moved from economy.rs, M15.4).

use bevy::prelude::*;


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
