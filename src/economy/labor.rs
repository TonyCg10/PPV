//! Pops, housing, migration, jobs consts (M15.4).

use bevy::prelude::*;


// === TUNING (all M2-M5 balance lives here) =====================================


// --- M5 pops ---
/// People one developed Urbana cell HOUSES (M5.5: capacity, not a mint).
pub(crate) const POP_PER_CELL: f32 = 60.0;
/// Fraction of the population that commutes to work.
pub(crate) const WORKFORCE_SHARE: f32 = 0.4;
/// Jobs demanded per developed cell (pub: the M8 carve projection prices
/// the wage bill before the polygon closes).
pub(crate) const JOBS_ECONOMICA: f32 = 8.0;
pub(crate) const JOBS_PUERTO: f32 = 12.0;
/// Road capacity one commuting worker consumes (bus-share, in tons).
pub(crate) const WORKER_TONS: f32 = 0.1;
/// Nobody commutes further than this (terrain-weighted km; ~40 real km on
/// roads). Beyond it the job stays unfilled — found a town closer.
pub(crate) const COMMUTE_WKM: f32 = 12.0;
/// Output floor with zero workers (degrade, never zero).
pub(crate) const OUT_FLOOR: f32 = 0.35;
// --- M5.5 scale: the three walls ---
/// Start-state cities begin nearly full — the census lives there.
pub(crate) const START_OCCUPANCY: f32 = 0.92;
/// Countryside reservoir at the census, as a fraction of the housed
/// population — the rural-exodus pool that fills new housing (campo
/// people are data, not simulated homes).
pub(crate) const RURAL_RATIO: f32 = 0.8;
/// Demographic growth, ~1%/yr, applied daily.
pub(crate) const POP_GROWTH_YR: f32 = 0.01;
/// Fraction of the (job-pulled, housing-limited) migration potential that
/// moves per day — a demanded new town fills over ~2 months. NOTE: no
/// emigration mechanic — most urban employment is ABSTRACT (only player
/// worksites are modeled), so "workers without a player job" is not
/// unemployment; a drift term drained whole start cities. Over-building
/// is punished by houses that never fill, not by decay.
pub(crate) const MIG_RATE: f32 = 0.04;
/// Urbana growth needs housing PRESSURE: grow only above this occupancy.
pub(crate) const GROW_OCCUPANCY: f32 = 0.80;
/// A new town may seed up to this many developed cells before pressure
/// gates it (a village forms; a city needs migrants).
pub(crate) const SEED_CELLS: f32 = 4.0;

/// M9 mills: jobs per developed mill cell (industry is denser than field).
pub(crate) const JOBS_MILL: f32 = 10.0;
/// M11: $ per developed cell per day of admin drag (Autonoma pays 60%).
pub(crate) const ADMIN_PER_CELL: f64 = 0.4;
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
    /// M15.8: today's migration into cities (Datos panel — the [POB]
    /// terminal line made visible).
    pub migrants_today: f32,
    pub(crate) last_mig_logged: f32,
}
