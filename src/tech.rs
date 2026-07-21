//! M12 — tech: adopt + focus v1 (inventory §H, shipped 2026-07-18).
//!
//! World technology arrives on the SAME scripted spine as market events:
//! each tech has an arrival date; from that day it can be ADOPTED for
//! treasury money, gated by national literacy (the education budget is
//! the slider that raises it). Every adoption is map-changing — it moves
//! yields, jobs, port throughput or fuel burn, never an abstract +5%.
//!
//! Focus v1: pick ONE niche (Agro/Industria/Puertos/Energia). Its techs
//! arrive 2 years earlier and cost half, and its goods export at a small
//! premium — the "what does this island BET on" verb.
//!
//! Debug: PPV_TECH=all|mecanizacion,riego,... auto-adopts at start (free);
//! PPV_LIT=<0..1> overrides starting literacy.

use bevy::prelude::*;

use crate::economy::{fmt_money, tick_event, GameClock, Ticker, Treasury};
use crate::market::{day_of, Good};
use crate::urbanism::{say, Exploit, Status};

// === TECHS =====================================================================

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tech {
    Mecanizacion,
    Fertilizantes,
    Contenedores,
    Riego,
    Biotec,
    Renovables,
}

pub const TECHS: [Tech; 6] = [
    Tech::Mecanizacion,
    Tech::Fertilizantes,
    Tech::Contenedores,
    Tech::Riego,
    Tech::Biotec,
    Tech::Renovables,
];

/// The focus niches (focus v1: exactly one, switchable with a warning).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Focus {
    Agro,
    Industria,
    Puertos,
    Energia,
}

pub const FOCI: [Focus; 4] = [Focus::Agro, Focus::Industria, Focus::Puertos, Focus::Energia];

impl Focus {
    pub fn label(self) -> &'static str {
        match self {
            Focus::Agro => "Agro",
            Focus::Industria => "Industria",
            Focus::Puertos => "Puertos",
            Focus::Energia => "Energia",
        }
    }

    /// Goods this focus premium-prices on export (x1.1).
    fn goods(self) -> &'static [Good] {
        match self {
            Focus::Agro => &[Good::Cana, Good::Cafe, Good::Tabaco, Good::Cultivos, Good::Azucar],
            Focus::Industria => &[Good::Tablones, Good::Niquel, Good::Cantera],
            Focus::Puertos => &[], // its edge is tech timing, not price
            Focus::Energia => &[Good::Petroleo],
        }
    }
}

impl Tech {
    pub fn label(self) -> &'static str {
        match self {
            Tech::Mecanizacion => "Mecanizacion",
            Tech::Fertilizantes => "Fertilizantes",
            Tech::Contenedores => "Contenedores",
            Tech::Riego => "Riego",
            Tech::Biotec => "Biotec",
            Tech::Renovables => "Renovables",
        }
    }

    fn idx(self) -> usize {
        TECHS.iter().position(|t| *t == self).unwrap()
    }

    /// World arrival day (the spine; focus shaves 2 years off its niche).
    fn base_day(self) -> u32 {
        match self {
            Tech::Mecanizacion => day_of(1962, 1, 1),
            Tech::Fertilizantes => day_of(1965, 1, 1),
            Tech::Contenedores => day_of(1968, 1, 1),
            Tech::Riego => day_of(1972, 1, 1),
            Tech::Biotec => day_of(1982, 1, 1),
            Tech::Renovables => day_of(1992, 1, 1),
        }
    }

    fn base_cost(self) -> f64 {
        match self {
            Tech::Mecanizacion => 300_000.0,
            Tech::Fertilizantes => 250_000.0,
            Tech::Contenedores => 400_000.0,
            Tech::Riego => 350_000.0,
            Tech::Biotec => 500_000.0,
            Tech::Renovables => 450_000.0,
        }
    }

    /// National literacy required to absorb it (the education gate).
    fn lit_req(self) -> f32 {
        match self {
            Tech::Mecanizacion => 0.65,
            Tech::Fertilizantes => 0.70,
            Tech::Contenedores => 0.75,
            Tech::Riego => 0.75,
            Tech::Biotec => 0.90,
            Tech::Renovables => 0.85,
        }
    }

    fn niche(self) -> Focus {
        match self {
            Tech::Mecanizacion | Tech::Fertilizantes | Tech::Riego => Focus::Agro,
            Tech::Biotec => Focus::Industria,
            Tech::Contenedores => Focus::Puertos,
            Tech::Renovables => Focus::Energia,
        }
    }

    /// What it DOES, for the ticker/status (map-changing, always).
    pub fn desc(self) -> &'static str {
        match self {
            Tech::Mecanizacion => "los campos piden 40% menos obreros",
            Tech::Fertilizantes => "cosechas agricolas +25%",
            Tech::Contenedores => "muelles +50% de capacidad",
            Tech::Riego => "la tierra marginal rinde mas (curva de suelo)",
            Tech::Biotec => "Cafe y Tabaco exportan +20%",
            Tech::Renovables => "la red quema 30% menos fuel",
        }
    }
}

/// Farm-ish exploits (Mecanizacion/Fertilizantes/Riego bite here).
fn is_farm(e: Exploit) -> bool {
    matches!(
        e,
        Exploit::Cana | Exploit::Cafe | Exploit::Tabaco | Exploit::Cultivos
    )
}

// === EDUCATION =================================================================

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum EduLevel {
    Off,
    #[default]
    Base,
    Fuerte,
}

pub const EDU_LEVELS: [EduLevel; 3] = [EduLevel::Off, EduLevel::Base, EduLevel::Fuerte];

impl EduLevel {
    pub fn label(self) -> &'static str {
        match self {
            EduLevel::Off => "Off",
            EduLevel::Base => "Base",
            EduLevel::Fuerte => "Fuerte",
        }
    }

    /// $ per person per day (the education budget).
    fn cost_per_pop(self) -> f64 {
        match self {
            EduLevel::Off => 0.0,
            EduLevel::Base => 0.005,
            EduLevel::Fuerte => 0.015,
        }
    }

    /// Daily literacy drift and its ceiling.
    fn drift(self) -> (f32, f32) {
        match self {
            EduLevel::Off => (-0.00002, 0.55), // neglect decays slowly
            EduLevel::Base => (0.00005, 0.90),
            EduLevel::Fuerte => (0.00015, 1.0), // the literacy-campaign lever
        }
    }
}

// === STATE =====================================================================

#[derive(Resource)]
pub struct TechState {
    pub adopted: [bool; 6],
    /// Spine pointer: techs [0..announced) have been announced.
    announced: usize,
    pub focus: Option<Focus>,
    pub literacy: f32,
    pub edu: EduLevel,
    /// Yesterday's education spend (chip/panel display).
    pub edu_cost: f64,
}

impl Default for TechState {
    fn default() -> Self {
        let literacy = std::env::var("PPV_LIT")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0.60); // Cuba 1959-ish
        let mut adopted = [false; 6];
        if let Ok(v) = std::env::var("PPV_TECH") {
            for (k, t) in TECHS.iter().enumerate() {
                if v == "all" || v.to_lowercase().contains(&t.label().to_lowercase()) {
                    adopted[k] = true;
                }
            }
        }
        Self {
            adopted,
            announced: 0,
            focus: None,
            literacy,
            edu: EduLevel::default(),
            edu_cost: 0.0,
        }
    }
}

impl TechState {
    pub fn has(&self, t: Tech) -> bool {
        self.adopted[t.idx()]
    }

    /// Arrival day for THIS country (focus pulls its niche 2 years early).
    pub fn avail_day(&self, t: Tech) -> u32 {
        let base = t.base_day();
        if self.focus == Some(t.niche()) {
            base.saturating_sub(730)
        } else {
            base
        }
    }

    /// Adoption cost for THIS country (focus halves its niche).
    pub fn cost(&self, t: Tech) -> f64 {
        t.base_cost() * if self.focus == Some(t.niche()) { 0.5 } else { 1.0 }
    }

    // --- effects, queried by the solver ---
    /// Jobs multiplier per exploit (Mecanizacion frees field labor).
    pub fn jobs_mult(&self, e: Exploit) -> f32 {
        if self.has(Tech::Mecanizacion) && is_farm(e) {
            0.6
        } else {
            1.0
        }
    }

    /// Suitability score -> effective yield curve (Riego lifts marginal
    /// land) times flat bonuses (Fertilizantes) — map-changing: WHERE it
    /// pays to plant moves.
    pub fn yield_score(&self, e: Exploit, s: f32) -> f32 {
        let mut s = if self.has(Tech::Riego) && is_farm(e) {
            s.powf(0.7)
        } else {
            s
        };
        if self.has(Tech::Fertilizantes) && is_farm(e) {
            s *= 1.25;
        }
        s
    }

    pub fn port_cap_mult(&self) -> f32 {
        if self.has(Tech::Contenedores) {
            1.5
        } else {
            1.0
        }
    }

    pub fn fuel_burn_mult(&self) -> f32 {
        if self.has(Tech::Renovables) {
            0.7
        } else {
            1.0
        }
    }

    /// Export price multiplier (Biotec premium + the focus premium).
    pub fn price_mult(&self, g: Good) -> f64 {
        let mut m = 1.0;
        if self.has(Tech::Biotec) && matches!(g, Good::Cafe | Good::Tabaco) {
            m *= 1.2;
        }
        if let Some(f) = self.focus {
            if f.goods().contains(&g) {
                m *= 1.1;
            }
        }
        m
    }
}

// === SYSTEMS ===================================================================

/// Daily: announce arriving techs on the ticker, spend the education
/// budget, drift literacy. Runs after day_tick in the economy chain.
pub fn tech_daily(
    clock: Res<GameClock>,
    flow: Res<crate::economy::FlowState>,
    debt: Res<crate::economy::Debt>,
    mut tech: ResMut<TechState>,
    mut ticker: ResMut<Ticker>,
    mut last_day: Local<u32>,
) {
    if clock.day == *last_day {
        return;
    }
    *last_day = clock.day;
    // Announcements (sorted by THIS country's avail_day, focus included).
    loop {
        let next = TECHS
            .iter()
            .filter(|t| !tech.adopted[t.idx()])
            .map(|&t| (tech.avail_day(t), t))
            .filter(|(d, t)| *d <= clock.day && t.idx() >= tech.announced)
            .min_by_key(|(d, _)| *d);
        // announced tracks a simple high-water mark on idx; good enough
        // because base days are ordered by idx.
        match next {
            Some((_, t)) if t.idx() >= tech.announced => {
                tech.announced = t.idx() + 1;
                tick_event(
                    &mut ticker,
                    clock.day,
                    format!(
                        "TECNOLOGIA disponible: {} — {} ({}, alfab. {:.0}%)",
                        t.label(),
                        t.desc(),
                        fmt_money(tech.cost(t)),
                        t.lit_req() * 100.0
                    ),
                );
            }
            _ => break,
        }
    }
    // Education: price and drift. The CHARGE happens in day_tick with the
    // other fixed bills (before imports spend the rest) so the treasury's
    // daily floor is an honest $0. M15.6 debt-lite: AUSTERIDAD auto-cuts
    // the budget to Off behavior (no spend, literacy decays) — the chosen
    // level is remembered and resumes when the debt recovers.
    let edu = if debt.austerity { EduLevel::Off } else { tech.edu };
    let pop = flow.population as f64;
    tech.edu_cost = pop * edu.cost_per_pop();
    let (rate, ceil) = edu.drift();
    if rate >= 0.0 {
        tech.literacy = (tech.literacy + rate).min(ceil.max(tech.literacy));
    } else {
        tech.literacy = (tech.literacy + rate).max(ceil.min(tech.literacy));
    }
}

/// The "Adoptar" verb (called from ui_buttons): pay, gate, apply, report.
#[allow(clippy::too_many_arguments)]
pub fn try_adopt(
    t: Tech,
    tech: &mut TechState,
    clock: &GameClock,
    treasury: &mut Treasury,
    ticker: &mut Ticker,
    status: &mut Status,
) {
    if tech.has(t) {
        say(status, format!("{} ya esta adoptada", t.label()));
        return;
    }
    let avail = tech.avail_day(t);
    if clock.day < avail {
        say(
            status,
            format!(
                "{} aun no existe en el mundo (llega ~{})",
                t.label(),
                GameClock::date_of(avail)
            ),
        );
        return;
    }
    if tech.literacy < t.lit_req() {
        say(
            status,
            format!(
                "{} necesita alfabetizacion {:.0}% (hoy {:.0}%) — sube Educacion",
                t.label(),
                t.lit_req() * 100.0,
                tech.literacy * 100.0
            ),
        );
        return;
    }
    let cost = tech.cost(t);
    if treasury.0 < cost {
        say(
            status,
            format!("Sin fondos: {} cuesta {}", t.label(), fmt_money(cost)),
        );
        return;
    }
    treasury.0 -= cost;
    tech.adopted[t.idx()] = true;
    tick_event(
        &mut *ticker,
        clock.day,
        format!("ADOPTADA {}: {}", t.label(), t.desc()),
    );
    say(
        status,
        format!("{} adoptada (-{}): {}", t.label(), fmt_money(cost), t.desc()),
    );
}
