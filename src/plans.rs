//! M13 — plans v1 + stats (shipped 2026-07-18).
//!
//! STATS: one sample per game day into a ring buffer (`History`) — the
//! numbers the chip shows, remembered. The stats panel renders them as
//! ASCII sparklines (the UI font is ASCII-subset; block glyphs are tofu).
//!
//! PLANS: a PLAN = metric + target + deadline, authored from BUTTONS
//! (metric row, multiplier, horizon — no text input in this UI), then
//! published, tracked daily and JUDGED at the deadline: CUMPLIDO or
//! FRACASADO on the ticker, verdict kept in the panel. Five-year plans
//! are the theming ("plan quinquenal"); declared-identity speech acts
//! ride this same machinery later (B4).

use bevy::prelude::*;

use crate::economy::{fmt_money, tick_event, FlowState, GameClock, Ticker};
use crate::market::{Good, NGOODS};

// === STATS =====================================================================

pub struct Sample {
    #[allow(dead_code)] // per-good series + date axes arrive with M16 charts
    pub day: u32,
    pub treasury: f32,
    pub income: f32,
    pub neto: f32,
    pub delivered: f32,
    #[allow(dead_code)] // per-good series + date axes arrive with M16 charts
    pub sold: [f32; NGOODS],
    pub population: f32,
    pub fed: f32,
}

/// Daily samples, oldest first (capped at ~40 game years).
#[derive(Resource, Default)]
pub struct History(pub Vec<Sample>);

const HISTORY_CAP: usize = 15_000;

/// One sample per game day (runs after day_tick in the economy chain).
pub fn stats_daily(
    clock: Res<GameClock>,
    flow: Res<FlowState>,
    treasury: Res<crate::economy::Treasury>,
    tech: Res<crate::tech::TechState>,
    mut hist: ResMut<History>,
    mut last_day: Local<u32>,
) {
    if clock.day == *last_day {
        return;
    }
    *last_day = clock.day;
    let neto = flow.income
        - flow.wages
        - flow.admin
        - tech.edu_cost
        - flow.maint_cost
        - flow.spend_food
        - flow.spend_fuel;
    let fed = if flow.food_demand > 0.05 {
        ((flow.food_supplied + flow.food_imported) / flow.food_demand).min(1.0)
    } else {
        1.0
    };
    hist.0.push(Sample {
        day: clock.day,
        treasury: treasury.0 as f32,
        income: flow.income as f32,
        neto: neto as f32,
        delivered: flow.delivered,
        sold: flow.market_sold,
        population: flow.population,
        fed,
    });
    if hist.0.len() > HISTORY_CAP {
        let drop = hist.0.len() - HISTORY_CAP;
        hist.0.drain(0..drop);
    }
}

/// ASCII sparkline over `width` buckets (min..max normalized). The UI
/// font renders accents/blocks as tofu, so the ramp is plain ASCII.
pub fn sparkline(vals: &[f32], width: usize) -> String {
    const RAMP: &[u8] = b" .:-=+*#";
    if vals.is_empty() {
        return String::new();
    }
    let (mut lo, mut hi) = (f32::INFINITY, f32::NEG_INFINITY);
    for &v in vals {
        lo = lo.min(v);
        hi = hi.max(v);
    }
    let span = (hi - lo).max(1e-6);
    let mut out = String::with_capacity(width);
    for k in 0..width {
        let a = k * vals.len() / width;
        let b = (((k + 1) * vals.len()) / width).max(a + 1).min(vals.len());
        let avg: f32 = vals[a..b].iter().sum::<f32>() / (b - a) as f32;
        let t = ((avg - lo) / span * (RAMP.len() - 1) as f32).round() as usize;
        out.push(RAMP[t.min(RAMP.len() - 1)] as char);
    }
    out
}

// === PLANS =====================================================================

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PlanMetric {
    /// Export income, $/day.
    Ingreso,
    /// Total exported tons/day.
    Exporta,
    /// One good's exported tons/day.
    Good(Good),
}

/// The metrics the builder row offers (Azúcar is the done-when's own).
pub const PLAN_METRICS: [PlanMetric; 6] = [
    PlanMetric::Ingreso,
    PlanMetric::Exporta,
    PlanMetric::Good(Good::Azucar),
    PlanMetric::Good(Good::Cana),
    PlanMetric::Good(Good::Cafe),
    PlanMetric::Good(Good::Niquel),
];

pub const PLAN_MULTS: [f32; 3] = [1.25, 1.5, 2.0];
pub const PLAN_YEARS: [u8; 2] = [1, 5];

impl PlanMetric {
    pub fn label(self) -> &'static str {
        match self {
            PlanMetric::Ingreso => "Ingreso",
            PlanMetric::Exporta => "Exporta",
            PlanMetric::Good(g) => g.label(),
        }
    }

    #[allow(dead_code)] // chart axis labels (M16)
    pub fn unit(self) -> &'static str {
        match self {
            PlanMetric::Ingreso => "$/dia",
            _ => "t/dia",
        }
    }

    /// Today's value of the metric.
    pub fn value(self, flow: &FlowState) -> f64 {
        match self {
            PlanMetric::Ingreso => flow.income,
            PlanMetric::Exporta => flow.delivered as f64,
            PlanMetric::Good(g) => flow.market_sold[g.idx()] as f64,
        }
    }

    /// A target floor so "x2 of zero" is still a real goal.
    fn floor(self) -> f64 {
        match self {
            PlanMetric::Ingreso => 10_000.0,
            PlanMetric::Exporta => 100.0,
            PlanMetric::Good(_) => 50.0,
        }
    }
}

pub struct Plan {
    pub metric: PlanMetric,
    #[allow(dead_code)] // "progress since publication" display (M16)
    pub base: f64,
    pub target: f64,
    pub deadline: u32,
    pub name: String,
}

#[derive(Resource, Default)]
pub struct Plans {
    pub active: Vec<Plan>,
    /// The most recent verdict line (stays in the panel).
    pub last_verdict: Option<String>,
}

pub const MAX_PLANS: usize = 3;

/// The builder row's current selections (buttons, not text input).
#[derive(Resource)]
pub struct PlanDraft {
    pub metric: PlanMetric,
    pub mult: f32,
    pub years: u8,
}

impl Default for PlanDraft {
    fn default() -> Self {
        Self {
            metric: PlanMetric::Good(Good::Azucar),
            mult: 1.5,
            years: 5,
        }
    }
}

/// Stats/plans panel visibility ("Datos" button; PPV_STATS=1 opens it
/// at start for screenshots).
#[derive(Resource)]
pub struct ShowStats(pub bool);

impl Default for ShowStats {
    fn default() -> Self {
        Self(std::env::var("PPV_STATS").is_ok())
    }
}

/// Publish the draft (called from ui_buttons). Returns the status line.
pub fn publish_plan(
    draft: &PlanDraft,
    flow: &FlowState,
    clock: &GameClock,
    plans: &mut Plans,
    ticker: &mut Ticker,
) -> String {
    if plans.active.len() >= MAX_PLANS {
        return format!(
            "Ya hay {} planes activos — espera un veredicto antes de publicar otro",
            MAX_PLANS
        );
    }
    let base = draft.metric.value(flow);
    let target = (base * draft.mult as f64).max(draft.metric.floor());
    let deadline = clock.day + draft.years as u32 * 365;
    let name = format!(
        "{}: {} {} para {}",
        if draft.years >= 5 { "Plan quinquenal" } else { "Plan anual" },
        draft.metric.label(),
        fmt_target(draft.metric, target),
        GameClock::date_of(deadline)
    );
    tick_event(ticker, clock.day, format!("PUBLICADO {}", name));
    let status = format!(
        "{} (hoy {})",
        name,
        fmt_target(draft.metric, base)
    );
    plans.active.push(Plan {
        metric: draft.metric,
        base,
        target,
        deadline,
        name,
    });
    status
}

pub fn fmt_target(metric: PlanMetric, v: f64) -> String {
    match metric {
        PlanMetric::Ingreso => format!("{}/dia", fmt_money(v)),
        _ => format!("{:.0} t/dia", v),
    }
}

/// Daily tracking + the VERDICT at each deadline.
pub fn plans_daily(
    clock: Res<GameClock>,
    flow: Res<FlowState>,
    mut plans: ResMut<Plans>,
    mut ticker: ResMut<Ticker>,
    mut last_day: Local<u32>,
    mut env_done: Local<bool>,
) {
    if clock.day == *last_day {
        return;
    }
    *last_day = clock.day;
    // PPV_PLAN="Metrica,mult,dias" — publish a plan headless on day 2
    // (verdict testing without a mouse), e.g. "Azucar,1.5,15".
    if !*env_done && clock.day >= 2 {
        *env_done = true;
        if let Ok(v) = std::env::var("PPV_PLAN") {
            let f: Vec<&str> = v.split(',').collect();
            if f.len() == 3 {
                let metric = PLAN_METRICS
                    .iter()
                    .find(|m| m.label().eq_ignore_ascii_case(f[0]))
                    .copied();
                if let (Some(metric), Ok(mult), Ok(days)) =
                    (metric, f[1].parse::<f64>(), f[2].parse::<u32>())
                {
                    let base = metric.value(&flow);
                    let target = (base * mult).max(metric.floor());
                    let deadline = clock.day + days;
                    let name = format!(
                        "Plan de prueba: {} {} para {}",
                        metric.label(),
                        fmt_target(metric, target),
                        GameClock::date_of(deadline)
                    );
                    tick_event(&mut ticker, clock.day, format!("PUBLICADO {}", name));
                    plans.active.push(Plan {
                        metric,
                        base,
                        target,
                        deadline,
                        name,
                    });
                }
            }
        }
    }
    let day = clock.day;
    let mut verdicts = Vec::new();
    plans.active.retain(|p| {
        if day < p.deadline {
            return true;
        }
        let now = p.metric.value(&flow);
        let pct = if p.target > 0.0 { now / p.target * 100.0 } else { 100.0 };
        let v = if now >= p.target {
            format!(
                "PLAN CUMPLIDO: {} — logrado {} ({:.0}%)",
                p.name,
                fmt_target(p.metric, now),
                pct
            )
        } else {
            format!(
                "PLAN FRACASADO: {} — quedo en {} ({:.0}%)",
                p.name,
                fmt_target(p.metric, now),
                pct
            )
        };
        verdicts.push(v);
        false
    });
    for v in verdicts {
        tick_event(&mut ticker, day, v.clone());
        plans.last_verdict = Some(v);
    }
}
