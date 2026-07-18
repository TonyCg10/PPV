use bevy::math::Isometry3d;
use bevy::prelude::*;

const WORLD_W: f32 = 40_000.0;
const WORLD_H: f32 = 20_000.0;
const GRID_COLS: usize = 4096;
const GRID_ROWS: usize = 2048;
const CELL_W: f32 = WORLD_W / GRID_COLS as f32;
const CELL_H: f32 = WORLD_H / GRID_ROWS as f32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FactionId(pub u16);

impl FactionId {
    pub const NONE: Self = Self(0);
}

#[derive(Debug, Clone, Copy, Default)]
struct ControlCell(u32);

impl ControlCell {
    const UNCLAIMED: Self = Self(0);

    fn new(faction: FactionId, influence: u16) -> Self {
        Self(((faction.0 as u32) << 16) | (influence as u32))
    }

    fn faction(&self) -> FactionId {
        FactionId((self.0 >> 16) as u16)
    }

    fn influence(&self) -> u16 {
        (self.0 & 0xFFFF) as u16
    }
}

#[derive(Resource)]
pub struct ControlGrid {
    cells: Vec<ControlCell>,
}

impl ControlGrid {
    fn new() -> Self {
        Self {
            cells: vec![ControlCell::UNCLAIMED; GRID_COLS * GRID_ROWS],
        }
    }

    fn index(col: usize, row: usize) -> usize {
        row * GRID_COLS + col
    }

    fn world_to_grid(world_x: f32, world_z: f32) -> (usize, usize) {
        let col = ((world_x + WORLD_W * 0.5) / CELL_W) as isize;
        let row = ((world_z + WORLD_H * 0.5) / CELL_H) as isize;
        (
            col.clamp(0, GRID_COLS as isize - 1) as usize,
            row.clamp(0, GRID_ROWS as isize - 1) as usize,
        )
    }

    fn grid_to_world(col: usize, row: usize) -> (f32, f32) {
        (
            col as f32 * CELL_W - WORLD_W * 0.5 + CELL_W * 0.5,
            row as f32 * CELL_H - WORLD_H * 0.5 + CELL_H * 0.5,
        )
    }

    pub fn query(&self, world_x: f32, world_z: f32) -> (FactionId, u16) {
        let (col, row) = Self::world_to_grid(world_x, world_z);
        let c = self.cells[Self::index(col, row)];
        (c.faction(), c.influence())
    }

    pub fn apply_influence(&mut self, world_x: f32, world_z: f32, radius: f32, faction: FactionId) {
        let cell_radius = (radius / CELL_W.min(CELL_H)).ceil() as usize;
        let (center_col, center_row) = Self::world_to_grid(world_x, world_z);
        let radius_sq = (radius * radius) as f64;

        let min_col = center_col.saturating_sub(cell_radius);
        let max_col = (center_col + cell_radius).min(GRID_COLS - 1);
        let min_row = center_row.saturating_sub(cell_radius);
        let max_row = (center_row + cell_radius).min(GRID_ROWS - 1);

        for row in min_row..=max_row {
            for col in min_col..=max_col {
                let (cx, cz) = Self::grid_to_world(col, row);
                let dx = (cx - world_x) as f64;
                let dz = (cz - world_z) as f64;
                let dist_sq = dx * dx + dz * dz;

                if dist_sq <= radius_sq {
                    let t = 1.0 - (dist_sq / radius_sq).sqrt() as f32;
                    let influence = (t * 65535.0) as u16;
                    let cell = ControlCell::new(faction, influence);
                    let idx = Self::index(col, row);
                    if cell.influence() > self.cells[idx].influence()
                        || self.cells[idx].faction() == FactionId::NONE
                    {
                        self.cells[idx] = cell;
                    }
                }
            }
        }
    }

    fn clear_all(&mut self) {
        self.cells.fill(ControlCell::UNCLAIMED);
    }
}

#[derive(Component)]
pub struct InfluenceNode {
    pub faction: FactionId,
    pub radius: f32,
}

pub struct TerritoryPlugin;

impl Plugin for TerritoryPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(ControlGrid::new());
        app.add_systems(Startup, spawn_test_nodes);
        app.add_systems(Update, update_control_grid);
        app.add_systems(PostUpdate, draw_influence_gizmos);
    }
}

fn spawn_test_nodes(mut commands: Commands) {
    commands.spawn((
        Name::new("TestClaim_Red"),
        InfluenceNode {
            faction: FactionId(1),
            radius: 3000.0,
        },
        Transform::from_xyz(-5000.0, 0.0, -2000.0),
    ));

    commands.spawn((
        Name::new("TestClaim_Blue"),
        InfluenceNode {
            faction: FactionId(2),
            radius: 2500.0,
        },
        Transform::from_xyz(3000.0, 0.0, 2000.0),
    ));

    commands.spawn((
        Name::new("TestClaim_Green"),
        InfluenceNode {
            faction: FactionId(3),
            radius: 1200.0,
        },
        Transform::from_xyz(0.0, 0.0, 0.0),
    ));
}

fn update_control_grid(
    mut grid: ResMut<ControlGrid>,
    query: Query<(&InfluenceNode, &Transform)>,
) {
    grid.clear_all();
    for (node, transform) in query.iter() {
        grid.apply_influence(
            transform.translation.x,
            transform.translation.z,
            node.radius,
            node.faction,
        );
    }
}

fn draw_influence_gizmos(
    grid: Res<ControlGrid>,
    camera_query: Query<&Transform, With<crate::camera::StrategyCamera>>,
    mut gizmos: Gizmos,
) {
    let Some(cam_tf) = camera_query.iter().next() else {
        return;
    };

    let altitude = cam_tf.translation.y;
    // Debug influence overlay: hide it on the geopolitical view (it read as
    // stray squares over the ocean). Only show when zoomed into regional/micro.
    if altitude > 300.0 {
        return;
    }
    let skip = if altitude > 150.0 { 8 } else { 2 };

    let cam_x = cam_tf.translation.x;
    let cam_z = cam_tf.translation.z;
    let view_range = altitude * 1.5;

    let min_col = (((cam_x - view_range) + WORLD_W * 0.5) / CELL_W) as isize;
    let max_col = (((cam_x + view_range) + WORLD_W * 0.5) / CELL_W) as isize;
    let min_row = (((cam_z - view_range) + WORLD_H * 0.5) / CELL_H) as isize;
    let max_row = (((cam_z + view_range) + WORLD_H * 0.5) / CELL_H) as isize;

    let min_col = min_col.clamp(0, GRID_COLS as isize - 1) as usize;
    let max_col = max_col.clamp(0, GRID_COLS as isize - 1) as usize;
    let min_row = min_row.clamp(0, GRID_ROWS as isize - 1) as usize;
    let max_row = max_row.clamp(0, GRID_ROWS as isize - 1) as usize;

    let faction_colors: [(FactionId, Srgba); 4] = [
        (FactionId::NONE, Srgba::NONE),
        (FactionId(1), Srgba::new(0.8, 0.15, 0.15, 0.6)),
        (FactionId(2), Srgba::new(0.15, 0.3, 0.85, 0.6)),
        (FactionId(3), Srgba::new(0.15, 0.75, 0.3, 0.6)),
    ];

    for row in (min_row..=max_row).step_by(skip) {
        for col in (min_col..=max_col).step_by(skip) {
            let cell = grid.cells[ControlGrid::index(col, row)];
            let faction = cell.faction();
            if faction == FactionId::NONE {
                continue;
            }
            let color = faction_colors
                .iter()
                .find(|(f, _)| *f == faction)
                .map(|(_, c)| *c)
                .unwrap_or(Srgba::new(0.5, 0.3, 0.5, 0.5));

            let (wx, wz) = ControlGrid::grid_to_world(col, row);
            let alpha = (cell.influence() as f32 / 65535.0) * 0.3 + 0.1;
            let final_color = Color::srgba(color.red, color.green, color.blue, alpha);
            gizmos.rect(
                Isometry3d::from_translation(Vec3::new(wx, 0.15, wz)),
                Vec2::new(CELL_W * skip as f32, CELL_H * skip as f32),
                final_color,
            );
        }
    }
}
