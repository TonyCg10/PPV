//! Undo stack: cell records, actions, drag scopes (M15.4).

use super::*;

/// Full restorable state of one cell: (idx, area, zone, division,
/// partition, developed).
pub type CellRecord = (usize, u16, Zone, u16, u16, bool);

pub(crate) fn cell_record(grid: &ZoneGrid, i: usize) -> CellRecord {
    (
        i,
        grid.area[i],
        grid.zones[i],
        grid.division[i],
        grid.partition[i],
        grid.developed[i],
    )
}

/// One undoable player action (a full drag, including its auto-tidy).
pub enum UndoAction {
    Cells(Vec<CellRecord>),
    /// A stroke was added as N clipped path segments (undo pops them all).
    /// M2: undoing refunds what the road cost.
    Roads { count: usize, cost: f64 },
}

#[derive(Resource, Default)]
pub struct UndoStack(pub Vec<UndoAction>);

/// Cell records accumulated during the CURRENT drag; pushed to the stack on
/// release so a drag + its auto-tidy undo as one action.
#[derive(Resource, Default)]
pub struct DragUndo {
    pub(crate) cells: Vec<CellRecord>,
    pub(crate) seen: std::collections::HashSet<usize>,
}

impl DragUndo {
    pub(crate) fn record(&mut self, grid: &ZoneGrid, i: usize) {
        if self.seen.insert(i) {
            self.cells.push(cell_record(grid, i));
        }
    }

}

/// Ctrl+Z: undo the last paint drag or road stroke.
pub(crate) fn undo(
    keys: Res<ButtonInput<KeyCode>>,
    mut undo_stack: ResMut<UndoStack>,
    mut grid: ResMut<ZoneGrid>,
    mut net: ResMut<RoadNetwork>,
    areas: Res<Areas>,
    mut treasury: ResMut<crate::economy::Treasury>,
    mut status: ResMut<Status>,
) {
    let ctrl = keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight);
    if !ctrl || !keys.just_pressed(KeyCode::KeyZ) {
        return;
    }
    match undo_stack.0.pop() {
        Some(UndoAction::Cells(cells)) => {
            let n = cells.len();
            for (i, area, zone, division, partition, developed) in cells {
                grid.area[i] = area;
                grid.zones[i] = zone;
                grid.division[i] = division;
                grid.partition[i] = partition;
                grid.developed[i] = developed;
            }
            grid.dirty = true;
            grid.dirty_div = true;
            say(&mut status, format!("Deshacer: {} celda(s) restauradas", n));
        }
        Some(UndoAction::Roads { count, cost }) => {
            for _ in 0..count {
                let Some(path) = net.paths.pop() else { break };
                net.classes.pop();
                for w in path.windows(2) {
                    let seg = w[1] - w[0];
                    let steps = (seg.length() / 0.1).ceil().max(1.0) as usize;
                    for k in 0..=steps {
                        let q = w[0] + seg * (k as f32 / steps as f32);
                        if let Some((c, r)) = grid.cell_at_world(q.x, q.y) {
                            let i = grid.idx(c, r);
                            grid.unmark_road(i, &areas);
                        }
                    }
                }
            }
            net.rebuild = true;
            net.dirty = true;
            grid.dirty = true;
            treasury.0 += cost;
            say(
                &mut status,
                format!(
                    "Deshacer: carretera eliminada ({} devueltos)",
                    crate::economy::fmt_money(cost)
                ),
            );
        }
        None => say(&mut status, "Nada que deshacer"),
    }
}

// === DEMO (PPV_DEMO=1) =========================================================
