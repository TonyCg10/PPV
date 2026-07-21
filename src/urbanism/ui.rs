//! Toolbar + Guia/Capas panels layout, window title (M15.4).

use super::*;
use bevy::ui::RelativeCursorPosition;
use bevy::window::PrimaryWindow;

// === MOVEABLE PANELS ===========================================================
// The corner HUD (toolbar, Guia/Capas, econ chip, ticker, status) stays put;
// the panels that EMERGE or sit mid-edge (select, particion/division rollup,
// policy, Datos, Mercado) can be repositioned. Grab a panel anywhere on its
// body (buttons still click); it follows the cursor 1:1, so the grabbed point
// never leaves the pointer — no clamping needed.

/// Marker: this panel root can be dragged.
#[derive(Component)]
pub(crate) struct DraggablePanel;

/// The active drag: which panel + the cursor last frame (deltas move it 1:1).
/// Read by paint_zones so a drag that wanders onto the map doesn't paint.
#[derive(Resource, Default)]
pub struct PanelDrag {
    pub active: Option<Entity>,
    last: Vec2,
}

/// Move one axis: whichever side is pinned in Px gets nudged. `right`/`bottom`
/// are offsets from the FAR edge, so they move the opposite way to the cursor.
fn nudge_axis(near: &mut Val, far: &mut Val, d: f32) {
    if let Val::Px(v) = *near {
        *near = Val::Px(v + d);
    } else if let Val::Px(v) = *far {
        *far = Val::Px(v - d);
    } else {
        *near = Val::Px(d); // neither pinned: establish a near offset
    }
}

/// Drag the moveable panels. RelativeCursorPosition gives geometry-based
/// hover (a child text node can't steal the hit); ComputedNode.stack_index
/// picks the topmost when panels overlap; a press consumed by a Button is
/// left to that button.
pub(crate) fn drag_panels(
    windows: Query<&Window, With<PrimaryWindow>>,
    buttons: Res<ButtonInput<MouseButton>>,
    btns: Query<&Interaction, With<Button>>,
    panels: Query<(Entity, &ComputedNode, &RelativeCursorPosition), With<DraggablePanel>>,
    mut nodes: Query<&mut Node>,
    mut drag: ResMut<PanelDrag>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    if buttons.just_released(MouseButton::Left) {
        drag.active = None;
        return;
    }
    let Some(cursor) = window.cursor_position() else {
        return;
    };
    // Continue a live drag by the cursor delta.
    if let Some(e) = drag.active {
        if !buttons.pressed(MouseButton::Left) {
            drag.active = None;
            return;
        }
        let d = cursor - drag.last;
        drag.last = cursor;
        if let Ok(node) = nodes.get_mut(e) {
            // Deref the change-detection wrapper ONCE, then take the two
            // disjoint field borrows (Mut<T> can't DerefMut twice at once).
            let node = node.into_inner();
            nudge_axis(&mut node.left, &mut node.right, d.x);
            nudge_axis(&mut node.top, &mut node.bottom, d.y);
        }
        return;
    }
    // Start a drag: a fresh press over a draggable panel, not onto a button.
    if !buttons.just_pressed(MouseButton::Left) {
        return;
    }
    if btns.iter().any(|i| *i == Interaction::Pressed) {
        return; // that click belongs to a button
    }
    if let Some((e, _, _)) = panels
        .iter()
        .filter(|(_, _, rel)| rel.cursor_over())
        .max_by_key(|(_, cn, _)| cn.stack_index())
    {
        drag.active = Some(e);
        drag.last = cursor;
    }
}

/// UI toolbar buttons.
#[derive(Component)]
pub(crate) enum UiTool {
    Tool(Tool),
    /// "+ <kind>": create a new area of this kind and start carving it.
    /// M15.6 step 0 (delimit-then-decide): Economica creates EMPTY too —
    /// carve gates on free land only; selecting it opens the Extraer/
    /// Manufactura menu informed by the área's own cell data. The M0.5
    /// exploit-first buttons died here (right at 4 exploits, wrong at 14).
    NewArea(AreaKind),
    /// M0.5 assist flagship: next map click proposes the boundary of the
    /// connected qualifying region under the cursor (proposes, never does).
    Wand,
    /// M0.5 frontier "pin point": toggle the snap-to-border magnet.
    SnapToggle,
    NewDivision,
    /// "+ Particion": create a Municipio partition and start painting it.
    NewPartition,
    /// Brush diameter selector (1 / 3 / 7 cells; also stamp radius in km).
    Brush(usize),
    /// Next click stamps this preset boundary shape.
    Stamp(StampShape),
    /// Expand the SELECTED area: switch to the Area tool with it as the
    /// carve target (a polygon touching it adds its free cells). The same
    /// thing Alt+clic arms, as a visible button on the select panel.
    Expand,
    /// Convert the selected area to this kind.
    Convert(AreaKind),
    /// Develop the selected Recursos area into this exploitation.
    DoExploit(Exploit),
    /// Pick which suitability overlay glows (the "Guia:" selector).
    Guide(GuideMode),
    /// Toggle the congestion X-marks overlay (independent of GuideMode).
    CongestionToggle,
    /// M8: toggle the all-routes overlay ("Flujos").
    FlowsToggle,
    /// M8: toggle the road-utilization overlay ("Carga").
    LoadToggle,
    /// M8: buy +PORT_CAP_STEP t/day of dock throughput on the selected
    /// Puerto ("Ampliar muelle").
    UpgradePort,
    /// M11: repaint the ACTIVE partition's kind (the economic verb —
    /// Especial/Militar/Autonoma carry modifiers).
    PartitionKindSet(PartitionKind),
    /// M15.9: the INVEST response — reinforce the active partition's
    /// office (absorbs most of the kind-mismatch penalty for a daily fee).
    AdminReinforce(bool),
    /// M10: national food allocation (Casa/Equilibrio/Exportar).
    FoodPolicySet(crate::market::FoodPolicy),
    /// M12: education budget level (raises literacy, costs daily).
    EduSet(crate::tech::EduLevel),
    /// M12: the ONE national focus niche.
    FocusSet(crate::tech::Focus),
    /// M12: adopt an available technology (treasury + literacy gated).
    AdoptTech(crate::tech::Tech),
    /// M15: toggle the infrastructure-condition overlay ("Estado").
    EstadoToggle,
    /// M15.5: toggle the construction-sites overlay ("Obras").
    ObrasToggle,
    /// M15: set the national maintenance budget.
    MaintSet(crate::economy::Maintenance),
    /// M13: toggle the stats/plans panel ("Datos").
    StatsToggle,
    /// M15.8: toggle the world-market panel ("Mercado").
    MarketToggle,
    /// M13: plan-builder selections + the publish verb.
    PlanMetricSet(crate::plans::PlanMetric),
    PlanMultSet(u8),
    PlanYearsSet(u8),
    PlanPublish,
}

#[derive(Resource)]
pub(crate) struct UiRefs {
    /// Active-target chip (M0.5): colour square + name of what painting
    /// targets right now. The map is the list — swatch rows died.
    pub(crate) chip_swatch: Entity,
    pub(crate) chip_label: Entity,
    /// Selected-area panel root + its title text.
    pub(crate) panel: Entity,
    pub(crate) panel_label: Entity,
    /// M11: selected-PARTITION panel (kind + modifiers + Tipo buttons).
    pub(crate) ppanel: Entity,
    pub(crate) ppanel_label: Entity,
    /// M12: national-policy panel status line (literacy/edu/focus/tech).
    pub(crate) policy_label: Entity,
    /// M13: stats/plans panel root + its text body.
    pub(crate) spanel: Entity,
    pub(crate) spanel_label: Entity,
    /// M15.8: world-market panel root + text body ("Mercado").
    pub(crate) mpanel: Entity,
    pub(crate) mpanel_label: Entity,
    /// Status line (bottom-left, above the toolbar).
    pub(crate) status_label: Entity,
}

#[derive(Resource, Default)]
pub struct EconomyStats {
    pub city_cells: usize,
    pub fed_cells: usize,
    pub farms: usize,
    pub ports: usize,
    pub support: usize,
    pub networks: usize,
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn update_title(
    grid: Res<ZoneGrid>,
    tool: Res<PaintTool>,
    stats: Res<EconomyStats>,
    areas: Res<Areas>,
    divisions: Res<Divisions>,
    brush: Res<BrushSize>,
    speed: Res<SimSpeed>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
) {
    let Ok(mut window) = windows.single_mut() else {
        return;
    };
    let title = if !grid.ready {
        "PPV Cuba — cargando terreno…".to_string()
    } else {
        let tool_name = match tool.0 {
            Tool::Area => match areas.active {
                Some(i) => format!("Área: {}", areas.list[i].name),
                None => "Área (crea una)".to_string(),
            },
            Tool::Road => "Carretera".to_string(),
            Tool::Rail => "Ferrocarril".to_string(),
            Tool::Erase => "Borrar".to_string(),
            Tool::Select => "Elegir".to_string(),
            Tool::Division => match divisions.active {
                Some(i) => format!("División: {}", divisions.list[i].name),
                None => "División (crea una)".to_string(),
            },
            Tool::Partition => "Partición".to_string(),
        };
        format!(
            "PPV Cuba | [1-3]Áreas(límite: clic vértices, cerrar en el 1º) [4]Partición [5]Carretera [6]División [7]Elegir \
             [E]Borrar [B]Pincel [V]Varita [F]Iman [Alt+clic]Escoger objetivo [8/9/0]Velocidad x{} [Shift]Forzar [Ctrl+Z]Deshacer | {} | Pincel: {} | \
             Urbana: {} ({} abastecidas) | Económicas: {} | Puertos: {} | Soporte: {}",
            speed.0, tool_name, brush.0, stats.city_cells, stats.fed_cells, stats.farms, stats.ports, stats.support
        )
    };
    if window.title != title {
        window.title = title;
    }
}

// === UI: bottom toolbar ========================================================

pub(crate) const BTN_BG: Color = Color::srgb(0.17, 0.18, 0.22);
pub(crate) const BTN_BG_NEWDIV: Color = Color::srgb(0.16, 0.28, 0.22);
pub(crate) const BTN_BG_NEWAREA: Color = Color::srgb(0.20, 0.22, 0.30);
/// M15.6 step 0: menu options with nothing to offer here (0 qualifying
/// cells / deposit out of reach) render dimmed — grayed out, still visible.
pub(crate) const BTN_BG_DISABLED: Color = Color::srgb(0.11, 0.11, 0.13);

fn toolbar_button(p: &mut ChildSpawnerCommands, marker: UiTool, bg: Color, label: &str) {
    p.spawn((
        Button,
        marker,
        Node {
            padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
            ..default()
        },
        BackgroundColor(bg),
    ))
    .with_children(|b| {
        b.spawn((
            Text::new(label),
            TextFont {
                font_size: 13.0,
                ..default()
            },
            TextColor(Color::WHITE),
        ));
    });
}

/// Dim section label inside a toolbar row — one concern per group.
fn group_label(p: &mut ChildSpawnerCommands, label: &str) {
    p.spawn((
        Text::new(label),
        TextFont {
            font_size: 11.0,
            ..default()
        },
        TextColor(Color::srgb(0.52, 0.55, 0.62)),
        Node {
            margin: UiRect::left(Val::Px(10.0)),
            ..default()
        },
    ));
}

pub(crate) fn setup_ui(mut commands: Commands) {
    let mut chip_swatch = None;
    let mut chip_label = None;
    // Bottom-left toolbar: labeled rows, one concern per row (a single
    // flat row overflowed the window once the 16 province swatches loaded).
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(10.0),
                bottom: Val::Px(10.0),
                padding: UiRect::all(Val::Px(8.0)),
                row_gap: Val::Px(6.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Start,
                ..default()
            },
            BackgroundColor(Color::srgba(0.07, 0.08, 0.10, 0.92)),
            // Interaction on the panel itself so hovering it blocks map painting.
            Interaction::default(),
        ))
        .with_children(|col| {
            // Row 0 — ACTIVE TARGET chip (M0.5): the map is the list.
            // Alt+clic picks the area/particion/division under the cursor;
            // this chip is the only place the selection is mirrored in UI.
            col.spawn(Node {
                column_gap: Val::Px(6.0),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|p| {
                group_label(p, "Objetivo:");
                chip_swatch = Some(
                    p.spawn((
                        Node {
                            width: Val::Px(18.0),
                            height: Val::Px(18.0),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.3, 0.3, 0.3, 0.6)),
                    ))
                    .id(),
                );
                chip_label = Some(
                    p.spawn((
                        Text::new("(ninguno — Alt+clic en el mapa)"),
                        TextFont {
                            font_size: 13.0,
                            ..default()
                        },
                        TextColor(Color::WHITE),
                    ))
                    .id(),
                );
            });
            // Row 1 — create areas ("+ <kind>" -> new area -> carve it).
            // M15.6 step 0: ONE "+ Economica" (delimit-then-decide) — the
            // exploit/mill choice moved to the select panel's informed menu.
            col.spawn(Node {
                column_gap: Val::Px(6.0),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|p| {
                group_label(p, "Crear:");
                toolbar_button(p, UiTool::NewArea(AreaKind::Urbana), BTN_BG_NEWAREA, "+ Urbana");
                toolbar_button(p, UiTool::NewArea(AreaKind::Economica), BTN_BG_NEWAREA, "+ Economica");
                toolbar_button(p, UiTool::NewArea(AreaKind::Puerto), BTN_BG_NEWAREA, "+ Puerto");
            });
            // Row 2 — brush/stamps + the map modes.
            col.spawn(Node {
                column_gap: Val::Px(6.0),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|p| {
                group_label(p, "Pincel:");
                for size in BRUSH_SIZES {
                    toolbar_button(p, UiTool::Brush(size), BTN_BG, &format!("o{}", size));
                }
                toolbar_button(p, UiTool::Stamp(StampShape::Cuadrado), BTN_BG, "Cuadrado");
                toolbar_button(p, UiTool::Stamp(StampShape::Estrella), BTN_BG, "Estrella");
                toolbar_button(p, UiTool::Wand, BTN_BG, "Varita");
                toolbar_button(p, UiTool::SnapToggle, BTN_BG, "Iman");
                group_label(p, "Modo:");
                toolbar_button(p, UiTool::Tool(Tool::Select), BTN_BG, "Elegir");
                toolbar_button(p, UiTool::Tool(Tool::Road), BTN_BG, "Carretera");
                toolbar_button(p, UiTool::Tool(Tool::Rail), BTN_BG, "Ferrocarril");
                toolbar_button(p, UiTool::Tool(Tool::Erase), BTN_BG, "Borrar");
            });
            // Row 3 — the POLITICAL layers (division + partition): same
            // repaint verb at two altitudes (director/08). Existing objects
            // are picked from the MAP (Alt+clic), not from swatch rows.
            col.spawn(Node {
                column_gap: Val::Px(6.0),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|p| {
                group_label(p, "Politica:");
                toolbar_button(p, UiTool::NewPartition, BTN_BG_NEWDIV, "+ Particion");
                toolbar_button(p, UiTool::Tool(Tool::Partition), BTN_BG, "Particion");
                toolbar_button(p, UiTool::NewDivision, BTN_BG_NEWDIV, "+ Division");
                toolbar_button(p, UiTool::Tool(Tool::Division), BTN_BG, "Division");
            });
        });
    // Guide-overlay selector, TOP-left: what the map EXPLAINS is a separate
    // concern from what the player builds — the player chooses the overlay,
    // no more uninvited cane glow.
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(10.0),
                top: Val::Px(10.0),
                padding: UiRect::all(Val::Px(6.0)),
                column_gap: Val::Px(6.0),
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.07, 0.08, 0.10, 0.92)),
            Interaction::default(),
        ))
        .with_children(|p| {
            group_label(p, "Guia:");
            toolbar_button(p, UiTool::Guide(GuideMode::Auto), BTN_BG, "Auto");
            for e in [Exploit::Cana, Exploit::Cafe, Exploit::Madera, Exploit::Cantera] {
                toolbar_button(p, UiTool::Guide(GuideMode::Pin(e)), BTN_BG, e.label());
            }
            toolbar_button(p, UiTool::Guide(GuideMode::Off), BTN_BG, "Off");
            // M8: map overlays as first-class buttons (they stack with any
            // glow — Congestion warns, Flujos/Carga inspect).
            group_label(p, "Capas:");
            toolbar_button(p, UiTool::CongestionToggle, BTN_BG, "Congestion");
            toolbar_button(p, UiTool::FlowsToggle, BTN_BG, "Flujos");
            toolbar_button(p, UiTool::LoadToggle, BTN_BG, "Carga");
            toolbar_button(p, UiTool::EstadoToggle, BTN_BG, "Estado");
            toolbar_button(p, UiTool::ObrasToggle, BTN_BG, "Obras");
            toolbar_button(p, UiTool::StatsToggle, BTN_BG, "Datos");
            toolbar_button(p, UiTool::MarketToggle, BTN_BG, "Mercado");
        });
    // Selected-area panel (bottom-right): name + convert/develop actions.
    let mut panel_label = None;
    let panel = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(10.0),
                bottom: Val::Px(180.0),
                padding: UiRect::all(Val::Px(8.0)),
                row_gap: Val::Px(6.0),
                flex_direction: FlexDirection::Column,
                display: Display::None,
                ..default()
            },
            BackgroundColor(Color::srgba(0.07, 0.08, 0.10, 0.92)),
            Interaction::default(),
        ))
        .with_children(|p| {
            panel_label = Some(
                p.spawn((
                    Text::new("-"),
                    TextFont {
                        font_size: 14.0,
                        ..default()
                    },
                    TextColor(Color::WHITE),
                ))
                .id(),
            );
            p.spawn(Node {
                column_gap: Val::Px(4.0),
                ..default()
            })
            .with_children(|row| {
                toolbar_button(row, UiTool::Expand, BTN_BG_NEWAREA, "Ampliar limite");
                // M8: dock throughput is explicit and purchasable (acts
                // only on a selected Puerto; says so otherwise).
                toolbar_button(row, UiTool::UpgradePort, BTN_BG_NEWAREA, "Ampliar muelle");
            });
            p.spawn(Node {
                column_gap: Val::Px(4.0),
                ..default()
            })
            .with_children(|row| {
                row.spawn((
                    Text::new("Convertir:"),
                    TextFont {
                        font_size: 12.0,
                        ..default()
                    },
                    TextColor(Color::srgb(0.7, 0.7, 0.75)),
                ));
                for kind in AREA_KINDS {
                    toolbar_button(row, UiTool::Convert(kind), BTN_BG, kind.label());
                }
            });
            p.spawn(Node {
                column_gap: Val::Px(4.0),
                ..default()
            })
            .with_children(|row| {
                row.spawn((
                    Text::new("Extraer:"),
                    TextFont {
                        font_size: 12.0,
                        ..default()
                    },
                    TextColor(Color::srgb(0.7, 0.7, 0.75)),
                ));
                for e in RAW_EXPLOITS {
                    toolbar_button(row, UiTool::DoExploit(e), BTN_BG, e.label());
                }
            });
            p.spawn(Node {
                column_gap: Val::Px(4.0),
                ..default()
            })
            .with_children(|row| {
                row.spawn((
                    Text::new("Manufactura:"),
                    TextFont {
                        font_size: 12.0,
                        ..default()
                    },
                    TextColor(Color::srgb(0.7, 0.7, 0.75)),
                ));
                for e in MILL_EXPLOITS {
                    toolbar_button(row, UiTool::DoExploit(e), BTN_BG, e.label());
                }
            });
        })
        .id();
    // M11: selected-partition panel (top-right, under the econ chip):
    // what kind this polygon is, what that DOES, and the Tipo buttons to
    // repaint it — repainting a partition's kind is an economic decision.
    let mut ppanel_label = None;
    let ppanel = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(10.0),
                top: Val::Px(230.0),
                padding: UiRect::all(Val::Px(8.0)),
                row_gap: Val::Px(6.0),
                flex_direction: FlexDirection::Column,
                display: Display::None,
                ..default()
            },
            BackgroundColor(Color::srgba(0.07, 0.08, 0.10, 0.92)),
            Interaction::default(),
        ))
        .with_children(|p| {
            ppanel_label = Some(
                p.spawn((
                    Text::new("-"),
                    TextFont {
                        font_size: 13.0,
                        ..default()
                    },
                    TextColor(Color::WHITE),
                ))
                .id(),
            );
            p.spawn(Node {
                column_gap: Val::Px(4.0),
                flex_wrap: FlexWrap::Wrap,
                row_gap: Val::Px(4.0),
                max_width: Val::Px(340.0),
                ..default()
            })
            .with_children(|row| {
                row.spawn((
                    Text::new("Tipo:"),
                    TextFont {
                        font_size: 12.0,
                        ..default()
                    },
                    TextColor(Color::srgb(0.7, 0.7, 0.75)),
                ));
                for k in PARTITION_KINDS {
                    toolbar_button(row, UiTool::PartitionKindSet(k), BTN_BG, k.label());
                }
            });
            // M15.9: the three-way burocracia response — subdivide is a
            // repaint, tolerate is doing nothing; INVEST is this row.
            p.spawn(Node {
                column_gap: Val::Px(4.0),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|row| {
                group_label(row, "Admin:");
                toolbar_button(row, UiTool::AdminReinforce(false), BTN_BG, "Base");
                toolbar_button(row, UiTool::AdminReinforce(true), BTN_BG, "Reforzada");
            });
        })
        .id();
    // M10/M12: NATIONAL POLICY panel (right, under the partition panel):
    // food allocation, education budget, the focus bet, and the tech list
    // — every national verb as a visible button (Toni's rule).
    let mut policy_label = None;
    let policy_panel = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(10.0),
                top: Val::Px(360.0),
                padding: UiRect::all(Val::Px(8.0)),
                row_gap: Val::Px(5.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::End,
                ..default()
            },
            BackgroundColor(Color::srgba(0.07, 0.08, 0.10, 0.92)),
            Interaction::default(),
        ))
        .with_children(|col| {
            policy_label = Some(
                col.spawn((
                    Text::new("Politica nacional"),
                    TextFont {
                        font_size: 12.0,
                        ..default()
                    },
                    TextColor(Color::srgb(0.80, 0.82, 0.76)),
                ))
                .id(),
            );
            let row = |col: &mut ChildSpawnerCommands, label: &str, f: &mut dyn FnMut(&mut ChildSpawnerCommands)| {
                col.spawn(Node {
                    column_gap: Val::Px(4.0),
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|r| {
                    group_label(r, label);
                    f(r);
                });
            };
            row(col, "Comida:", &mut |r| {
                for p in [
                    crate::market::FoodPolicy::Casa,
                    crate::market::FoodPolicy::Equilibrio,
                    crate::market::FoodPolicy::Exportar,
                ] {
                    toolbar_button(r, UiTool::FoodPolicySet(p), BTN_BG, p.label());
                }
            });
            row(col, "Educacion:", &mut |r| {
                for e in crate::tech::EDU_LEVELS {
                    toolbar_button(r, UiTool::EduSet(e), BTN_BG, e.label());
                }
            });
            row(col, "Mantenimiento:", &mut |r| {
                for m in crate::economy::MAINT_LEVELS {
                    toolbar_button(r, UiTool::MaintSet(m), BTN_BG, m.label());
                }
            });
            row(col, "Foco:", &mut |r| {
                for f in crate::tech::FOCI {
                    toolbar_button(r, UiTool::FocusSet(f), BTN_BG, f.label());
                }
            });
            row(col, "Tec:", &mut |r| {
                for t in &crate::tech::TECHS[..3] {
                    toolbar_button(r, UiTool::AdoptTech(*t), BTN_BG, t.label());
                }
            });
            row(col, "", &mut |r| {
                for t in &crate::tech::TECHS[3..] {
                    toolbar_button(r, UiTool::AdoptTech(*t), BTN_BG, t.label());
                }
            });
        })
        .id();
    // M13: STATS + PLANS panel (left, under the ticker; "Datos" toggles).
    // Sparklines of the daily history, the active plans with progress, and
    // the button-built plan draft — author, pursue, be judged.
    let mut spanel_label = None;
    let spanel = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(10.0),
                top: Val::Px(240.0),
                padding: UiRect::all(Val::Px(8.0)),
                row_gap: Val::Px(5.0),
                flex_direction: FlexDirection::Column,
                display: Display::None,
                ..default()
            },
            BackgroundColor(Color::srgba(0.07, 0.08, 0.10, 0.92)),
            Interaction::default(),
        ))
        .with_children(|col| {
            spanel_label = Some(
                col.spawn((
                    Text::new("Datos"),
                    TextFont {
                        font_size: 12.0,
                        ..default()
                    },
                    TextColor(Color::srgb(0.85, 0.86, 0.80)),
                ))
                .id(),
            );
            col.spawn(Node {
                column_gap: Val::Px(4.0),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|r| {
                group_label(r, "Plan:");
                for m in crate::plans::PLAN_METRICS {
                    toolbar_button(r, UiTool::PlanMetricSet(m), BTN_BG, m.label());
                }
            });
            col.spawn(Node {
                column_gap: Val::Px(4.0),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|r| {
                group_label(r, "Meta:");
                for (k, m) in crate::plans::PLAN_MULTS.iter().enumerate() {
                    toolbar_button(r, UiTool::PlanMultSet(k as u8), BTN_BG, &format!("x{}", m));
                }
                group_label(r, "Plazo:");
                for y in crate::plans::PLAN_YEARS {
                    toolbar_button(r, UiTool::PlanYearsSet(y), BTN_BG, &format!("{}a", y));
                }
                toolbar_button(r, UiTool::PlanPublish, BTN_BG_NEWAREA, "Publicar");
            });
        })
        .id();
    // M15.8: WORLD MARKET panel ("Mercado" toggles): the per-good table —
    // prices (event-marked), sold vs cap, import channels — plus the
    // standing orders and what they executed today. The spreadsheet the
    // player plays against, on screen at last.
    let mut mpanel_label = None;
    let mpanel = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(360.0),
                top: Val::Px(240.0),
                padding: UiRect::all(Val::Px(8.0)),
                flex_direction: FlexDirection::Column,
                display: Display::None,
                ..default()
            },
            BackgroundColor(Color::srgba(0.07, 0.08, 0.10, 0.92)),
            Interaction::default(),
        ))
        .with_children(|col| {
            mpanel_label = Some(
                col.spawn((
                    Text::new("Mercado"),
                    TextFont {
                        font_size: 12.0,
                        ..default()
                    },
                    TextColor(Color::srgb(0.85, 0.86, 0.80)),
                ))
                .id(),
            );
        })
        .id();
    // Status line: last action feedback, always visible above the toolbar.
    let status_label = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(10.0),
                bottom: Val::Px(142.0),
                padding: UiRect::axes(Val::Px(8.0), Val::Px(4.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.07, 0.08, 0.10, 0.85)),
        ))
        .with_children(|p| {
            p.spawn((
                Text::new("Listo."),
                TextFont {
                    font_size: 13.0,
                    ..default()
                },
                TextColor(Color::srgb(0.85, 0.88, 0.80)),
            ));
        })
        .id();
    // Make the emerging/mid-edge panels moveable (the corner HUD stays put).
    // RelativeCursorPosition needs to share the entity with the panel's Node.
    for e in [panel, ppanel, policy_panel, spanel, mpanel] {
        commands
            .entity(e)
            .insert((DraggablePanel, RelativeCursorPosition::default()));
    }
    commands.insert_resource(UiRefs {
        chip_swatch: chip_swatch.expect("chip swatch spawned"),
        chip_label: chip_label.expect("chip label spawned"),
        panel,
        panel_label: panel_label.expect("panel label spawned"),
        ppanel,
        ppanel_label: ppanel_label.expect("ppanel label spawned"),
        policy_label: policy_label.expect("policy label spawned"),
        spanel,
        spanel_label: spanel_label.expect("spanel label spawned"),
        mpanel,
        mpanel_label: mpanel_label.expect("mpanel label spawned"),
        status_label,
    });
}
