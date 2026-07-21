//! Urbanism vertical slice — the fine (0.25 km) area grid over Cuba.
//!
//! This is the shared foundation for BOTH pillars of the design:
//!   - liquid painting (assign cells to areas/divisions by painting), and
//!   - country-scale logistics (connectivity over the painted network).
//!
//! Phase 2a M1: zoning is AREAS AS OBJECTS (director/06-areas-system.md).
//! An Area is a named entity (kind: Ciudad/Económica/Recursos/Puerto,
//! traits, division, growth mode); cells reference it via an `area_id`
//! layer painted exactly like divisions. The old `Zone` enum survives ONLY
//! as a per-cell derived view feeding the legacy 1 Hz sim (connectivity,
//! supply, growth) until the M-growth milestone replaces it.
//!
//! Loop: keys 1-4 select (or create) an area of each kind, 5 = road,
//! E = erase, left-drag paints into the ACTIVE area. Every second:
//! connected components over City∪Road cells; Farms/Ports adjacent to a
//! component supply it; supplied cities GROW into adjacent land (growth
//! inherits the area), unsupplied cities tint red. Water rules come from
//! the real map: areas need land, ports need a water neighbor, roads over
//! water are bridges.

use bevy::prelude::*;


mod carve;
mod demo;
mod actions;
mod grid;
mod input;
mod model;
mod paint;
mod panels;
mod roads;
mod sim;
mod ui;
mod undo;

pub use carve::*;
use demo::*;
use actions::*;
pub use grid::*;
pub use input::*;
pub use model::*;
pub use paint::*;
use panels::*;
pub use roads::*;
pub use sim::*;
pub use ui::*;
pub use undo::*;

pub struct UrbanismPlugin;

impl Plugin for UrbanismPlugin {
    fn build(&self, app: &mut App) {
        // PPV_TOOL=partition|division|road|select forces the starting tool
        // (screenshots of the border-emphasis / snap overlays).
        let start_tool = match std::env::var("PPV_TOOL").as_deref() {
            Ok("partition") => Tool::Partition,
            Ok("division") => Tool::Division,
            Ok("road") => Tool::Road,
            Ok("rail") => Tool::Rail,
            Ok("select") => Tool::Select,
            _ => Tool::Area,
        };
        app.insert_resource(ZoneGrid::new())
            .insert_resource(RoadNetwork::default())
            .insert_resource(PaintTool(start_tool))
            .insert_resource(Areas::default())
            .insert_resource(Divisions::default())
            .insert_resource(Partitions::default())
            .insert_resource(BrushSize(1))
            .insert_resource(SnapMode(true))
            .insert_resource(UndoStack::default())
            .insert_resource(DragUndo::default())
            .insert_resource(PendingBoundary::default())
            .insert_resource(BoundaryPreview::default())
            .insert_resource(Deposits::default())
            .insert_resource(HoverExploit::default())
            .insert_resource(ExploitMenu::default())
            .insert_resource(PanelDrag::default())
            .insert_resource(GuideMode::default())
            .insert_resource(Status(
                "Listo. Guia (arriba) elige que ilumina el mapa.".into(),
            ))
            .insert_resource(crate::startstate::StartState::default())
            .insert_resource(EconomyStats::default())
            .insert_resource({
                // PPV_SPEED=4|16 starts the sim fast (headless tests fight
                // wall-clock: a covered Wayland window freezes presentation).
                let speed: u32 = std::env::var("PPV_SPEED")
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(1)
                    .clamp(1, 64);
                SimTimer(Timer::from_seconds(1.0 / speed as f32, TimerMode::Repeating))
            })
            .insert_resource(SimSpeed(
                std::env::var("PPV_SPEED")
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(1)
                    .clamp(1, 64),
            ))
            .add_systems(Startup, setup_ui)
            .add_systems(
                Update,
                (
                    build_grid,
                    crate::startstate::load_startstate,
                    select_tool,
                    boundary_keys,
                    ui_buttons,
                    drag_panels,
                    paint_zones,
                    finish_road_stroke,
                    finish_paint_stroke,
                    undo,
                    demo_paint,
                    crate::startstate::birth_production,
                    tick_sim,
                    update_boundary_preview,
                    update_paint_maps,
                    sync_roads,
                )
                    .chain(),
            )
            .add_systems(
                Update,
                (
                    update_title,
                    ui_highlight,
                    cycle_brush,
                    sim_speed_keys,
                    toggle_snap,
                    draw_boundary_preview,
                    draw_rail,
                    update_panel,
                    update_partition_panel,
                    update_policy_panel,
                    update_stats_panel,
                    update_market_panel,
                    update_target_chip,
                    update_status_text,
                ),
            );
    }
}

// === GRID BUILD ================================================================
