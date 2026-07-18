//! The national fuel reserve + embargo (M15.4).

use super::*;
use bevy::prelude::*;

use crate::urbanism::{
    say, Status,
};

// === TUNING (all M2-M5 balance lives here) =====================================


// --- M4 fuel ---
/// Starting / maximum national reserve, tons (PPV_FUEL overrides start).
pub(crate) const FUEL_START: f64 = 10_000.0;
pub(crate) const FUEL_CAP: f64 = 20_000.0;
/// Fuel burned per ton per WEIGHTED km — terrain is in the tank.
pub(crate) const FUEL_PER_TONWKM: f32 = 0.03;
/// Reserve-days at (or above) which the network runs at 100%.
pub(crate) const FUEL_FULL_DAYS: f64 = 45.0;
/// Throughput floor when the reserve is dry (the 1991 oxen).
pub(crate) const FUEL_FLOOR: f32 = 0.25;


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
    pub(crate) last_logged: f32,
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

/// F8 — the embargo toggle (M4 debug lever / Special Period smoke test):
/// tankers stop, the reserve drains at the pace of your own logistics.
pub(crate) fn embargo_key(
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
