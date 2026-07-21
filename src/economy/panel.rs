//! The national ledger chip, ticker UI, time buttons (M15.4).

use super::*;
use bevy::prelude::*;

use crate::market::NGOODS;
use crate::urbanism::{
    set_sim_speed, SimSpeed, SimTimer, Status,
};

// === TUNING (all M2-M5 balance lives here) =====================================

// === UI: the national ledger chip (top-right) ==================================

#[derive(Resource)]
pub(crate) struct EconUiRefs {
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
pub(crate) enum TimeBtn {
    Slower,
    Pause,
    Faster,
}

/// Same ladder as the 8/9/0 keys.
const SPEED_STEPS: [u32; 3] = [1, 4, 16];

const TIME_BTN_BG: Color = Color::srgba(0.18, 0.19, 0.22, 0.9);

pub fn fmt_money(v: f64) -> String {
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

pub(crate) fn setup_econ_ui(mut commands: Commands) {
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
pub(crate) fn update_ticker_ui(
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
pub(crate) fn time_buttons(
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

pub(crate) fn update_econ_ui(
    clock: Res<GameClock>,
    treasury: Res<Treasury>,
    speed: Res<SimSpeed>,
    fuel: Res<FuelReserve>,
    flow: Res<FlowState>,
    obras: Res<Obras>,
    debt: Res<Debt>,
    fiscal: Res<Fiscal>,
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
    // M15.6 debt-lite: the number in the red announces its state.
    set(
        refs.money,
        if debt.austerity {
            format!("{}  AUSTERIDAD", fmt_money(treasury.0))
        } else {
            fmt_money(treasury.0)
        },
    );
    let mut flows_line = if flow.produced > 0.0 {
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
        };
    // M15.5: how many cells are under construction right now (the pacing
    // brake made visible — building costs time, not just money).
    if !obras.is_empty() {
        flows_line.push_str(&format!("  Obras {}", obras.len()));
    }
    set(refs.flows, flows_line);
    // The DAILY LEDGER: venta minus every standing bill and the import
    // spend = neto operativo. Import orders buy with whatever remains, so
    // a booming export line with neto ~$0 means "the ration is eating the
    // budget" — say it in numbers, not as a frozen treasury.
    let neto = flow.income + fiscal.today
        - flow.wages
        - flow.admin
        - tech.edu_cost
        - flow.maint_cost
        - flow.spend_food
        - flow.spend_fuel
        - flow.spend_obras
        - debt.interest_today;
    set(
        refs.costs,
        if flow.income > 0.0
            || flow.wages > 0.0
            || flow.spend_food > 0.0
            || flow.spend_fuel > 0.0
        {
            // M15.7ii: the tax-shaped income opens the line — the ledger
            // reads ingresos -> gastos -> neto in one sweep.
            let mut s = format!(
                "tarifas +{}  Gastos/dia: sal {}  adm {}  edu {}  mant {}",
                fmt_money(fiscal.today),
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
            if flow.spend_obras > 0.5 {
                s.push_str(&format!("  obras {}", fmt_money(flow.spend_obras)));
            }
            if debt.interest_today > 0.5 {
                s.push_str(&format!("  interes {}", fmt_money(debt.interest_today)));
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
