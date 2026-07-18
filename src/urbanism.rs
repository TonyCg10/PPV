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

use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::window::PrimaryWindow;

use crate::camera::{MouseCamState, StrategyCamera};
use crate::terrain::lod::RELIEF_EXAGGERATION;

// === REGION: THE one grid — 0.25 km cells covering Cuba =======================
// World mapping: x = lon * 111.111, z = -lat * 111.111 (1 unit ≈ 1 km).
// MERGED 2026-07-15: sim cells, paint texels and the region height raster all
// share this grid (cell (c,r) spans raster texels c..c+1 x r..r+1). Must match
// tools/config.py REGION and the region rasters from tools/09.
pub const X0: f32 = -9500.0; // lon ~ -85.5 (west of Cabo San Antonio)
pub const Z0: f32 = -2622.0; // lat ~ 23.6 (north of Havana)
pub const COLS: usize = 5336; // -> lon ~ -73.5 (east of Punta Maisí)
pub const ROWS: usize = 1872; //  -> lat ~ 19.4 (south of Cabo Cruz)
pub const CELL: f32 = 0.25;

// Elevation packing (keep in sync with tools/config.py + terrain_height.wgsl).
pub const ELEV_MIN: f32 = -11000.0;
pub const ELEV_RANGE: f32 = 20000.0;

// Economy tuning: how many city cells one connected source supports.
const FARM_SUPPORT: usize = 6;
const PORT_SUPPORT: usize = 8;

// === DATA MODEL ================================================================

/// DERIVED per-cell view for the legacy sim (connectivity/supply/growth).
/// Written when areas are painted; never a player-facing tool anymore.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Zone {
    Empty,
    City,
    Farm,
    Road,
    Port,
}

/// The three FUNCTIONAL area kinds (director/08): every area is an
/// input→output ledger unit. There is no Recursos kind — resources are
/// cell DATA (suitability/deposits/splat); only Económica exploits them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AreaKind {
    Urbana,
    Economica,
    Puerto,
}

impl AreaKind {
    /// What the legacy sim sees for cells of this area kind. Económica is a
    /// PRODUCER (its developed cells feed networks like farms did).
    pub(crate) fn derived_zone(self) -> Zone {
        match self {
            AreaKind::Urbana => Zone::City,
            AreaKind::Economica => Zone::Farm,
            AreaKind::Puerto => Zone::Port,
        }
    }

    fn label(self) -> &'static str {
        // ASCII only: Bevy's default font renders accents as tofu in UI text.
        match self {
            AreaKind::Urbana => "Urbana",
            AreaKind::Economica => "Economica",
            AreaKind::Puerto => "Puerto",
        }
    }
}

const AREA_KINDS: [AreaKind; 3] = [
    AreaKind::Urbana,
    AreaKind::Economica,
    AreaKind::Puerto,
];

/// POLITICAL partition kinds (director/08): "a division inside the
/// division". Purely political — they gate nothing physical.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum PartitionKind {
    Metro,
    Urbano,
    #[allow(dead_code)] // assignable later (suburb belts)
    Periferico,
    #[default]
    Municipio,
    Campo,
    // M11 — the kinds with TEETH (modifiers-lite, settled #8: every
    // modifier plugs into a mechanism that already exists).
    /// Zona Especial (the SEZ seed, B3): cheaper development, output
    /// bonus — clearing-price-binding territory at T1.
    Especial,
    /// Military district: nothing grows here (bases freeze the map).
    Militar,
    /// Autonomous: lower admin drag (the state spends less running it).
    Autonoma,
}

/// Kinds the panel's "Tipo:" buttons offer (repainting a partition's kind
/// is the M11 economic verb).
pub const PARTITION_KINDS: [PartitionKind; 6] = [
    PartitionKind::Municipio,
    PartitionKind::Campo,
    PartitionKind::Metro,
    PartitionKind::Especial,
    PartitionKind::Militar,
    PartitionKind::Autonoma,
];

impl PartitionKind {
    pub fn label(self) -> &'static str {
        match self {
            PartitionKind::Metro => "Metro",
            PartitionKind::Urbano => "Urbano",
            PartitionKind::Periferico => "Periferico",
            PartitionKind::Municipio => "Municipio",
            PartitionKind::Campo => "Campo",
            PartitionKind::Especial => "Especial",
            PartitionKind::Militar => "Militar",
            PartitionKind::Autonoma => "Autonoma",
        }
    }

    // --- M11 modifiers-lite (concrete mechanisms only) ---
    /// Development cost multiplier (tick_sim growth charges).
    pub fn dev_cost_mult(self) -> f64 {
        match self {
            PartitionKind::Especial => 0.6,
            _ => 1.0,
        }
    }

    /// Production multiplier on every yielding cell inside.
    pub fn output_mult(self) -> f32 {
        match self {
            PartitionKind::Especial => 1.15,
            _ => 1.0,
        }
    }

    /// Military districts freeze development entirely.
    pub fn blocks_growth(self) -> bool {
        self == PartitionKind::Militar
    }

    /// Admin drag multiplier (the daily per-developed-cell running cost).
    pub fn admin_mult(self) -> f64 {
        match self {
            PartitionKind::Autonoma => 0.6,
            _ => 1.0,
        }
    }

    /// One-line modifier summary for the panel.
    pub fn mods_label(self) -> &'static str {
        match self {
            PartitionKind::Especial => "ZEE: desarrollo -40%, produccion +15%",
            PartitionKind::Militar => "distrito militar: nada crece aqui",
            PartitionKind::Autonoma => "autonoma: coste admin -40%",
            _ => "sin modificadores",
        }
    }
}

/// Kind of the partition a cell sits in (0 = none -> None).
pub(crate) fn cell_partition_kind(
    grid: &ZoneGrid,
    partitions: &Partitions,
    i: usize,
) -> Option<PartitionKind> {
    grid.partition[i]
        .checked_sub(1)
        .and_then(|p| partitions.list.get(p as usize))
        .map(|d| d.kind)
}

/// A political partition. Cells reference it by id (index + 1; 0 = none).
/// Renders as bare paper + boundary pen (the old Recursos-reservoir look);
/// modifiers/admin-cost live here later.
pub struct PartitionDef {
    pub name: String,
    pub kind: PartitionKind,
    pub color: [f32; 3],
}

#[derive(Resource, Default)]
pub struct Partitions {
    pub list: Vec<PartitionDef>,
    pub active: Option<usize>,
}

impl Partitions {
    pub(crate) fn create(&mut self, kind: PartitionKind, name: String) -> usize {
        let idx = self.list.len();
        self.list.push(PartitionDef {
            name,
            kind,
            color: partition_color(kind),
        });
        self.active = Some(idx);
        idx
    }
}

/// Faint parcel tints for the partition band (reveal-gated 0.18 wash + pen —
/// partitions are calm paper, never pigment).
pub(crate) fn partition_color(kind: PartitionKind) -> [f32; 3] {
    let (h, s, l) = match kind {
        PartitionKind::Metro => (28.0, 0.22, 0.62),
        PartitionKind::Urbano => (35.0, 0.12, 0.72),
        PartitionKind::Periferico => (48.0, 0.18, 0.62),
        PartitionKind::Municipio => (55.0, 0.30, 0.52),
        PartitionKind::Campo => (55.0, 0.34, 0.50),
        // M11: the teeth kinds read differently on the paper.
        PartitionKind::Especial => (150.0, 0.35, 0.55),
        PartitionKind::Militar => (0.0, 0.25, 0.45),
        PartitionKind::Autonoma => (210.0, 0.25, 0.60),
    };
    let c = Color::hsl(h, s, l).to_linear();
    [c.red, c.green, c.blue]
}

/// How an area expands (director/06 §3). M1 stores it; growth uses it later.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum GrowthMode {
    #[default]
    Organico,
    #[allow(dead_code)] // paid instant expansion arrives with money (06 §3)
    Planificado,
}

/// Uniform economic ledger (director/08): every area is inputs → outputs
/// that ROLL UP to its partition/division. Plain data for now — the flows
/// sim arrives with the trucks work.
#[derive(Clone, Copy, Default)]
#[allow(dead_code)]
pub struct Ledger {
    pub jobs: f32,
    pub output: f32,
    pub upkeep: f32,
}

/// What a developed Económica does. M9: raw exploits (extraction, gated
/// by suitability or deposits) plus MILLS (one-step chains — Económicas
/// that transform a raw good instead of extracting one; see
/// market::chain()).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Exploit {
    Cana,
    Cafe,
    Madera,
    Cantera,
    Niquel,
    Tabaco,
    Petroleo,
    Cultivos,
    // Mills (M9): buildable-gated, transform input -> output.
    Central,
    Aserradero,
    Refineria,
}

pub const RAW_EXPLOITS: [Exploit; 8] = [
    Exploit::Cana,
    Exploit::Cafe,
    Exploit::Madera,
    Exploit::Cantera,
    Exploit::Niquel,
    Exploit::Tabaco,
    Exploit::Petroleo,
    Exploit::Cultivos,
];
pub const MILL_EXPLOITS: [Exploit; 3] =
    [Exploit::Central, Exploit::Aserradero, Exploit::Refineria];

impl Exploit {
    pub fn label(self) -> &'static str {
        // ASCII only (UI font).
        match self {
            Exploit::Cana => "Cana",
            Exploit::Cafe => "Cafe",
            Exploit::Madera => "Madera",
            Exploit::Cantera => "Cantera",
            Exploit::Niquel => "Niquel",
            Exploit::Tabaco => "Tabaco",
            Exploit::Petroleo => "Petroleo",
            Exploit::Cultivos => "Cultivos",
            Exploit::Central => "Central",
            Exploit::Aserradero => "Aserradero",
            Exploit::Refineria => "Refineria",
        }
    }

    pub fn is_mill(self) -> bool {
        crate::market::chain(self).is_some()
    }

    /// Deposit kind this exploit anchors to (mines & wells build only
    /// within DEPOSIT_RADIUS_KM of a matching deposit).
    pub fn deposit_kind(self) -> Option<DepositKind> {
        match self {
            Exploit::Cantera => Some(DepositKind::Cantera),
            Exploit::Niquel => Some(DepositKind::Niquel),
            Exploit::Petroleo => Some(DepositKind::Petroleo),
            _ => None,
        }
    }

    /// Suitability channel whose glow shows where THIS exploit is accepted.
    /// Deposit exploits and mills score on Buildable (their gate is the
    /// deposit radius / free land, not soil).
    pub fn score(self) -> crate::suitability::Score {
        match self {
            Exploit::Cana | Exploit::Tabaco | Exploit::Cultivos => {
                crate::suitability::Score::Farmable
            }
            Exploit::Cafe => crate::suitability::Score::Cafe,
            Exploit::Madera => crate::suitability::Score::Madera,
            Exploit::Cantera => crate::suitability::Score::Cantera,
            Exploit::Niquel
            | Exploit::Petroleo
            | Exploit::Central
            | Exploit::Aserradero
            | Exploit::Refineria => crate::suitability::Score::Buildable,
        }
    }

    /// PER-CELL acceptance floor (director/08): a cell develops this exploit
    /// only if its own channel score reaches the floor — the partition
    /// average died with the wholesale-convert model.
    pub(crate) fn floor(self) -> f32 {
        match self {
            Exploit::Cana | Exploit::Cultivos => FARMABLE_FLOOR,
            Exploit::Tabaco => 0.35, // vega land: pickier than cane
            Exploit::Cafe => 0.20,
            Exploit::Madera => 0.45,
            Exploit::Cantera => 0.50,
            // Deposit exploits: the radius is the gate, terrain barely is.
            Exploit::Niquel | Exploit::Petroleo => 0.10,
            // Mills: plain buildable land.
            Exploit::Central | Exploit::Aserradero | Exploit::Refineria => 0.25,
        }
    }

    /// Ink for developed exploitation cells (linear space).
    pub(crate) fn color(self) -> [f32; 3] {
        match self {
            Exploit::Cana => [0.72, 0.66, 0.22],
            Exploit::Cafe => [0.38, 0.24, 0.16],
            Exploit::Madera => [0.16, 0.34, 0.18],
            Exploit::Cantera => [0.52, 0.50, 0.48],
            Exploit::Niquel => [0.42, 0.48, 0.52],
            Exploit::Tabaco => [0.55, 0.42, 0.18],
            Exploit::Petroleo => [0.22, 0.20, 0.24],
            Exploit::Cultivos => [0.45, 0.62, 0.25],
            Exploit::Central => [0.75, 0.55, 0.40],
            Exploit::Aserradero => [0.50, 0.38, 0.24],
            Exploit::Refineria => [0.38, 0.34, 0.42],
        }
    }
}

/// What a deposit anchor holds (M9: typed — canteras from tools/10, mines
/// and oil fields from real geography, see startstate).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DepositKind {
    Cantera,
    Niquel,
    Petroleo,
}

/// Mines & wells must sit within this many km of a matching deposit.
pub const DEPOSIT_RADIUS_KM: f32 = 6.0;

/// M15: wear at which a network cell BREAKS (loses its discount entirely
/// — a dead bridge is terrain again). Units are wear-points; base decay
/// ~3.6/day breaks an unmaintained road in ~3 years, a saturated one in
/// under one.
pub const WEAR_BREAK: u16 = 4000;

/// Deposit anchors (name, world pos, kind). Data, not areas.
#[derive(Resource, Default)]
pub struct Deposits(pub Vec<(String, Vec2, DepositKind)>);

impl Deposits {
    /// Is this world position inside a matching deposit's reach?
    pub fn in_reach(&self, kind: DepositKind, p: Vec2) -> bool {
        self.0
            .iter()
            .any(|(_, d, k)| *k == kind && d.distance(p) <= DEPOSIT_RADIUS_KM)
    }
}

/// Which Desarrollar button the cursor hovers (drives the glow PREVIEW:
/// hovering Cafe shows café country, Cana shows cane soil, etc.).
#[derive(Resource, Default)]
pub struct HoverExploit(pub Option<Exploit>);

/// Explicit guide-overlay selector (the "Guia:" UI group). Separates WHAT
/// the map explains from WHAT the player is doing: Auto follows the tool
/// context (hover preview / selected area's exploit — never a default crop),
/// Pin shows one exploit's acceptance overlay for pure map inspection, Off
/// silences the glow entirely.
#[derive(Resource, Default, Clone, Copy, PartialEq, Eq)]
pub enum GuideMode {
    #[default]
    Auto,
    Pin(Exploit),
    Off,
}

/// On-screen status line (bottom-left) — every action reports here AND to
/// the terminal ("i need a lot of feedback while i test" — Toni).
#[derive(Resource, Default)]
pub struct Status(pub String);

pub(crate) fn say(status: &mut Status, msg: impl Into<String>) {
    let m = msg.into();
    println!("[URBAN] {}", m);
    status.0 = m;
}

/// Tiny deterministic per-id RGB nudge (~±0.06/channel) baked into the paint
/// map. It's below the visible-tint threshold (bare partitions render at
/// alpha 36, so ~0.06 × 0.06 wash ≈ invisible) but gives the boundary pen a
/// reliable per-object signal: two adjacent partitions/areas that COLLIDE on
/// the alpha id-jitter (the id%8 band is only 8 buckets — the "no border
/// between two partitions" bug) still differ in RGB, so the pen draws the
/// seam. The shader ORs an alpha-step OR an rgb-distance test.
pub(crate) fn id_tint(id: usize) -> [f32; 3] {
    let mut out = [0.0f32; 3];
    for (k, o) in out.iter_mut().enumerate() {
        let mut x = (id as u32)
            .wrapping_mul(2_654_435_761)
            .wrapping_add(k as u32 * 40_503);
        x ^= x >> 15;
        x = x.wrapping_mul(0x2c1b_3c6d);
        x ^= x >> 12;
        *o = ((x % 1024) as f32 / 1024.0 - 0.5) * 0.12;
    }
    out
}

/// Bevy's default font renders accents as tofu in UI text — strip them.
pub(crate) fn ascii_safe(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'á' => 'a', 'é' => 'e', 'í' => 'i', 'ó' => 'o', 'ú' => 'u',
            'ñ' => 'n', 'Á' => 'A', 'É' => 'E', 'Í' => 'I', 'Ó' => 'O',
            'Ú' => 'U', 'Ñ' => 'N', 'ü' => 'u', '—' => '-', '·' => '-',
            c => c,
        })
        .collect()
}

/// A painted, named area object — the divisions mechanism one level down.
/// Cells reference it by id (index + 1; 0 = unassigned).
pub struct AreaDef {
    pub name: String,
    pub kind: AreaKind,
    /// Stackable trait bitflags (Comercial, Turística...). Empty in M1.
    #[allow(dead_code)]
    pub traits: u32,
    /// Division this area belongs to (DivisionDef index + 1). Assigned from
    /// the first painted cell; areas never span divisions (design proposal).
    #[allow(dead_code)]
    pub division_id: u16,
    /// Partition this area belongs to (PartitionDef index + 1). Its ledger
    /// rolls up here — repartitioning moves it (director/08).
    #[allow(dead_code)]
    pub partition_id: u16,
    /// Mixed areas (director/08): an inner área hosted INSIDE another area
    /// (industry in a city…). Base logic only — verbs/UI are future.
    #[allow(dead_code)]
    pub host_area_id: Option<u16>,
    /// Uniform input→output ledger (plain data until the flows sim).
    #[allow(dead_code)]
    pub ledger: Ledger,
    #[allow(dead_code)]
    pub growth: GrowthMode,
    pub color: [f32; 3],
    /// M5: a road stroke touches this area (recomputed at 1 Hz). Unconnected
    /// areas render desaturated — the bridge to the trucks work.
    pub connected: bool,
    /// 08: what an Económica exploits (per-cell gated, progressive fill).
    pub exploit: Option<Exploit>,
    /// 2b: authored boundary polygon (world km), when carved by the player.
    #[allow(dead_code)] // boundary editing comes later
    pub boundary: Option<Vec<Vec2>>,
}

#[derive(Resource, Default)]
pub struct Areas {
    pub list: Vec<AreaDef>,
    pub active: Option<usize>,
}

impl Areas {
    /// Create a new area of `kind`, make it active, return its index.
    fn create(&mut self, kind: AreaKind) -> usize {
        let idx = self.list.len();
        let nth = self.list.iter().filter(|a| a.kind == kind).count();
        self.list.push(AreaDef {
            name: format!("{} {}", kind.label(), nth + 1),
            kind,
            traits: 0,
            division_id: 0,
            partition_id: 0,
            host_area_id: None,
            ledger: Ledger::default(),
            growth: GrowthMode::default(),
            color: kind_color(kind),
            connected: false,
            exploit: None,
            boundary: None,
        });
        self.active = Some(idx);
        idx
    }
}

/// SEMANTIC palette: ONE colour per area TYPE (Toni, 2026-07-16 — like
/// divisions have theirs). Two neighbouring areas of the same type separate
/// via the boundary PEN (id-jitter in the paint alpha), never via colour.
pub(crate) fn kind_color(kind: AreaKind) -> [f32; 3] {
    let (h, s, l) = match kind {
        AreaKind::Urbana => (35.0, 0.10, 0.86),
        AreaKind::Economica => (272.0, 0.45, 0.60),
        AreaKind::Puerto => (210.0, 0.70, 0.53),
    };
    let c = Color::hsl(h, s, l).to_linear();
    [c.red, c.green, c.blue]
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    /// Carve a boundary for the ACTIVE area (vertex placement, 2b).
    Area,
    /// Draw a vector road stroke.
    Road,
    /// M14: draw a RAIL stroke — same verb, second mode (cheap to run,
    /// huge capacity, 5x the build cost).
    Rail,
    Erase,
    /// Paint cells into the ACTIVE division (liquid-map admin layer).
    Division,
    /// Paint cells into the ACTIVE partition — the SAME verb one political
    /// level down (director/08).
    Partition,
    /// Click the map to select an area (convert/develop panel) or, on bare
    /// partition land, the partition.
    Select,
}

// === M4: brush, placement rules, undo ==========================================

/// Brush diameter in cells (1 / 3 / 7). B cycles; UI buttons select.
#[derive(Resource)]
pub struct BrushSize(pub usize);

pub const BRUSH_SIZES: [usize; 3] = [1, 3, 7];

/// M0.5 frontier "pin point" (Toni): when ON, a polygon vertex placed near
/// an existing frontier CLAVA (snaps) exactly onto that cell-edge interface
/// — the shared border of two partitions/divisions, or the coast. Lets you
/// carve a new partition out of another and trace the exact shared frontier
/// with cell precision (no slivers, no stealing the neighbour). Toggle: F /
/// the "Iman" button. On by default; drawing far from any border is free.
#[derive(Resource)]
pub struct SnapMode(pub bool);

/// A vertex within this distance of a frontier pins to it (needle range).
const SNAP_FRONTIER_KM: f32 = 0.75;

/// Disc of cell offsets for a brush diameter (soft edges come from the
/// smooth-paint shader, not the stamp).
fn brush_offsets(size: usize) -> Vec<(i32, i32)> {
    let r = (size / 2) as i32;
    let r2 = r * r + 1; // +1 rounds the disc (full 3x3 at r=1)
    let mut v = Vec::new();
    for dy in -r..=r {
        for dx in -r..=r {
            if dx * dx + dy * dy <= r2 {
                v.push((dx, dy));
            }
        }
    }
    v
}

// === 2b: polygon boundary tool ===================================================

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StampShape {
    Cuadrado,
    Estrella,
}

/// Vertices of the boundary being drawn (Tool::Area is now VERTEX PLACEMENT:
/// click to add points, close near the first point or Enter; Esc cancels;
/// right-click removes the last vertex). `stamp` = next click places a
/// preset shape instead (radius = brush size in km).
#[derive(Resource, Default)]
pub struct PendingBoundary {
    pub pts: Vec<Vec2>,
    pub stamp: Option<StampShape>,
    /// M0.5 wand: the next Area-tool click PROPOSES the boundary of the
    /// connected qualifying region under the cursor (assist flagship —
    /// proposes, never does; Enter/close commits like any polygon).
    pub wand: bool,
}

fn stamp_polygon(shape: StampShape, center: Vec2, r: f32) -> Vec<Vec2> {
    match shape {
        StampShape::Cuadrado => vec![
            center + Vec2::new(-r, -r),
            center + Vec2::new(r, -r),
            center + Vec2::new(r, r),
            center + Vec2::new(-r, r),
        ],
        StampShape::Estrella => (0..10)
            .map(|i| {
                let ang = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::TAU / 10.0;
                let rad = if i % 2 == 0 { r } else { r * 0.45 };
                center + Vec2::new(ang.cos(), ang.sin()) * rad
            })
            .collect(),
    }
}

/// M0.5 wand ceiling: beyond this the "region" is a landscape, not an área.
const WAND_MAX_CELLS: usize = 60_000;
/// How far (in cells) the wand searches for a qualifying start cell — a
/// click on a glowing Puerto anchor disc usually lands on WATER; the
/// footprint it proposes is the coast beside it.
const WAND_SNAP_CELLS: i32 = 20;

/// M0.5 assist flagship: flood the connected QUALIFYING region around the
/// clicked cell (the glowing patch) and trace its outer boundary as a
/// polygon PROPOSAL — the player confirms or adjusts (proposes, never
/// does). Shared by Económica exploits and Puerto anchors: "qualifying"
/// is exactly the carve rule, so proposal == what a commit would claim.
fn wand_propose(
    grid: &ZoneGrid,
    suit: Option<&crate::suitability::Suitability>,
    deposits: &Deposits,
    kind: AreaKind,
    exploit: Option<Exploit>,
    c0: usize,
    r0: usize,
) -> Result<Vec<Vec2>, String> {
    let ok = |c: i32, r: i32| -> bool {
        c >= 0
            && r >= 0
            && (c as usize) < grid.cols
            && (r as usize) < grid.rows
            && carve_claims_cell(grid, suit, deposits, kind, exploit, c as usize, r as usize, false)
    };
    // Find a qualifying seed: the click itself, or the nearest qualifying
    // cell in a growing ring (anchor discs glow over the bay's water).
    let (mut sc, mut sr) = (c0 as i32, r0 as i32);
    if !ok(sc, sr) {
        let mut found = false;
        'search: for rad in 1..=WAND_SNAP_CELLS {
            for dr in -rad..=rad {
                for dc in -rad..=rad {
                    if dr.abs().max(dc.abs()) == rad && ok(c0 as i32 + dc, r0 as i32 + dr) {
                        sc = c0 as i32 + dc;
                        sr = r0 as i32 + dr;
                        found = true;
                        break 'search;
                    }
                }
            }
        }
        if !found {
            return Err(
                "La varita no encuentra celdas aptas ahi — clic dentro de una zona que brilla"
                    .into(),
            );
        }
    }
    // Flood the connected qualifying region (4-neighbour, capped).
    let mut region: std::collections::HashSet<(i32, i32)> = Default::default();
    let mut queue = std::collections::VecDeque::from([(sc, sr)]);
    region.insert((sc, sr));
    while let Some((c, r)) = queue.pop_front() {
        for (dc, dr) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
            let q = (c + dc, r + dr);
            if !region.contains(&q) && ok(q.0, q.1) {
                region.insert(q);
                if region.len() > WAND_MAX_CELLS {
                    return Err(
                        "La zona que brilla es enorme — acota una parte con el poligono a mano"
                            .into(),
                    );
                }
                queue.push_back(q);
            }
        }
    }
    // Trace the outer boundary: walk cell edges keeping the region on the
    // right, emitting a vertex at every turn. Start at the top edge of the
    // topmost-leftmost cell (guaranteed boundary).
    let &(mc, mr) = region.iter().min_by_key(|(c, r)| (*r, *c)).unwrap();
    let in_region = |q: (i32, i32)| region.contains(&q);
    // Forward-left / forward-right cells of the corner just reached, per
    // direction (0 right +c, 1 down +r, 2 left, 3 up).
    let flfr = |q: (i32, i32), dir: usize| -> ((i32, i32), (i32, i32)) {
        match dir {
            0 => ((q.0, q.1 - 1), (q.0, q.1)),
            1 => ((q.0, q.1), (q.0 - 1, q.1)),
            2 => ((q.0 - 1, q.1), (q.0 - 1, q.1 - 1)),
            _ => ((q.0 - 1, q.1 - 1), (q.0, q.1 - 1)),
        }
    };
    let step = [(1i32, 0i32), (0, 1), (-1, 0), (0, -1)];
    let start = (mc, mr);
    let mut corner = start;
    let mut dir = 0usize;
    let mut pts: Vec<(i32, i32)> = Vec::new();
    loop {
        let next = (corner.0 + step[dir].0, corner.1 + step[dir].1);
        let (fl, fr) = flfr(next, dir);
        let ndir = if in_region(fl) {
            (dir + 3) % 4 // turn left
        } else if in_region(fr) {
            dir // straight
        } else {
            (dir + 1) % 4 // turn right
        };
        if ndir != dir {
            pts.push(next);
        }
        corner = next;
        dir = ndir;
        if corner == start && dir == 0 {
            break;
        }
        if pts.len() > 200_000 {
            return Err("La varita se perdio trazando el limite (region degenerada)".into());
        }
    }
    // Decimate long contours: commits re-gate per cell, so a coarser
    // polygon stays truthful — it just costs a few edge cells.
    let cap = 400usize;
    let keep = pts.len().div_ceil(cap).max(1);
    let poly: Vec<Vec2> = pts
        .iter()
        .step_by(keep)
        .map(|&(qc, qr)| Vec2::new(X0 + qc as f32 * CELL, Z0 + qr as f32 * CELL))
        .collect();
    if poly.len() < 3 {
        return Err("La varita no pudo proponer un limite util".into());
    }
    Ok(poly)
}

fn point_in_poly(p: Vec2, poly: &[Vec2]) -> bool {
    let mut inside = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[j]);
        if (a.y > p.y) != (b.y > p.y)
            && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x)
        {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// M0.5 frontier snap: nearest point on a snappable border (the cell-edge
/// INTERFACE between two differently-owned cells) to `p`, within
/// SNAP_FRONTIER_KM. Which borders count depends on the polygon tool —
/// coast is a wall for all; Division snaps to division frontiers, Partition
/// to partition+division frontiers, Area to area+partition frontiers. The
/// interface sits on cell edges, so a vertex pinned there splits the two
/// sides exactly when the commit rasterizes on cell centres (the "double
/// border": your side's cells in, the neighbour's out — no sliver, no
/// theft). Cheap: a ±(range+1) cell window around the cursor.
fn snap_to_frontier(grid: &ZoneGrid, p: Vec2, tool: Tool) -> Option<Vec2> {
    let (c0, r0) = grid.cell_at_world(p.x, p.y)?;
    let (cols, rows) = (grid.cols, grid.rows);
    let rad = (SNAP_FRONTIER_KM / CELL).ceil() as i32 + 1;
    // Is the edge between land cells i and j a frontier this tool traces?
    let is_frontier = |i: usize, j: usize| -> bool {
        if grid.water[i] != grid.water[j] {
            return true; // coast — a wall for every tool
        }
        if grid.water[i] || grid.water[j] {
            return false;
        }
        match tool {
            Tool::Division => grid.division[i] != grid.division[j],
            Tool::Partition => {
                grid.partition[i] != grid.partition[j] || grid.division[i] != grid.division[j]
            }
            _ => grid.area[i] != grid.area[j] || grid.partition[i] != grid.partition[j],
        }
    };
    let mut best: Option<(f32, Vec2)> = None;
    let mut consider = |a: Vec2, b: Vec2| {
        let ab = b - a;
        let t = ((p - a).dot(ab) / ab.length_squared().max(1e-9)).clamp(0.0, 1.0);
        let cp = a + ab * t;
        let d = cp.distance(p);
        if d <= SNAP_FRONTIER_KM && best.map_or(true, |(bd, _)| d < bd) {
            best = Some((d, cp));
        }
    };
    for dr in -rad..=rad {
        for dc in -rad..=rad {
            let (c, r) = (c0 as i32 + dc, r0 as i32 + dr);
            if c < 0 || r < 0 || c >= cols as i32 || r >= rows as i32 {
                continue;
            }
            let (c, r) = (c as usize, r as usize);
            let i = r * cols + c;
            // Vertical interface with the east neighbour (x = right cell edge).
            if c + 1 < cols && is_frontier(i, i + 1) {
                let ex = X0 + (c as f32 + 1.0) * CELL;
                let z = Z0 + r as f32 * CELL;
                consider(Vec2::new(ex, z), Vec2::new(ex, z + CELL));
            }
            // Horizontal interface with the south neighbour (z = bottom edge).
            if r + 1 < rows && is_frontier(i, i + cols) {
                let ez = Z0 + (r as f32 + 1.0) * CELL;
                let x = X0 + c as f32 * CELL;
                consider(Vec2::new(x, ez), Vec2::new(x + CELL, ez));
            }
        }
    }
    best.map(|(_, v)| v)
}

/// Rasterize a closed boundary into the ACTIVE area: every cell whose centre
/// lies inside AND passes the placement rules is assigned (undeveloped —
/// growth fills footprints). One undo action for the whole carve.
#[allow(clippy::too_many_arguments)]
fn commit_boundary(
    poly: Vec<Vec2>,
    active: usize,
    areas: &mut Areas,
    grid: &mut ZoneGrid,
    suit: Option<&crate::suitability::Suitability>,
    deposits: &Deposits,
    overridden: bool,
    undo_stack: &mut UndoStack,
    status: &mut Status,
) {
    if poly.len() < 3 {
        return;
    }
    let kind = areas.list[active].kind;
    let exploit = areas.list[active].exploit;
    // Carving with an EXISTING area as target EXPANDS it (Alt+clic picks
    // the target; own cells skip, new free cells join) — report it as
    // such, the old "delimitada" read like a new area every time.
    let expanding = areas.list[active].partition_id != 0
        || areas.list[active].division_id != 0
        || areas.list[active].boundary.is_some();
    let id = (active + 1) as u16;
    let (mut min, mut max) = (poly[0], poly[0]);
    for p in &poly {
        min = min.min(*p);
        max = max.max(*p);
    }
    let c0 = (((min.x - X0) / CELL).floor().max(0.0)) as usize;
    let r0 = (((min.y - Z0) / CELL).floor().max(0.0)) as usize;
    let c1 = ((((max.x - X0) / CELL).ceil()) as usize).min(COLS - 1);
    let r1 = ((((max.y - Z0) / CELL).ceil()) as usize).min(ROWS - 1);
    let mut records = Vec::new();
    let mut painted = 0usize;
    // Exploit-first Económica (M0.5): the best qualifying cell breaks
    // ground as the instant seed; growth fills the rest (director/08).
    let mut best_seed: Option<(usize, f32)> = None;
    for r in r0..=r1 {
        for c in c0..=c1 {
            let centre = Vec2::new(X0 + (c as f32 + 0.5) * CELL, Z0 + (r as f32 + 0.5) * CELL);
            if !point_in_poly(centre, &poly) {
                continue;
            }
            if !carve_claims_cell(grid, suit, deposits, kind, exploit, c, r, overridden) {
                continue;
            }
            let i = r * grid.cols + c;
            records.push(cell_record(grid, i));
            if grid.paint_area(c, r, id, kind) {
                painted += 1;
                if let (Some(e), Some(s)) = (exploit, suit) {
                    let sc = s.score(c, r, e.score());
                    if best_seed.map_or(true, |(_, b)| sc > b) {
                        best_seed = Some((i, sc));
                    }
                }
            } else {
                records.pop();
            }
        }
    }
    if painted > 0 {
        if areas.list[active].division_id == 0 {
            let i = records[0].0;
            areas.list[active].division_id = grid.division[i];
        }
        // Ledger rollup home (director/08): the partition under the first
        // painted cell owns this area until repartitioned.
        if areas.list[active].partition_id == 0 {
            let i = records[0].0;
            areas.list[active].partition_id = grid.partition[i];
        }
        areas.list[active].boundary = Some(poly);
        // Seed the exploit (M0.5 exploit-first): the mill breaks ground on
        // the best soil; tick_sim grows the rest once connected.
        if let Some((i, _)) = best_seed {
            grid.developed[i] = true;
        }
        undo_stack.0.push(UndoAction::Cells(records));
        if undo_stack.0.len() > 32 {
            undo_stack.0.remove(0);
        }
        let msg = match (expanding, exploit) {
            (true, Some(e)) => format!(
                "{} ampliada: +{} celdas aptas para {} ({:.0} km2 nuevas)",
                areas.list[active].name,
                painted,
                e.label(),
                painted as f32 * CELL * CELL
            ),
            (true, None) => format!(
                "{} ampliada: +{} celdas ({:.0} km2 nuevas) — creceran dentro del nuevo limite",
                areas.list[active].name,
                painted,
                painted as f32 * CELL * CELL
            ),
            (false, Some(e)) => format!(
                "{} delimitada: {} celdas aptas para {} ({:.0} km2) — recortada a lo que acepta, crecera al conectarla",
                areas.list[active].name,
                painted,
                e.label(),
                painted as f32 * CELL * CELL
            ),
            (false, None) => format!(
                "{} delimitada: {} celdas ({:.0} km2) — vacía, crecerá dentro del límite al conectarla",
                areas.list[active].name,
                painted,
                painted as f32 * CELL * CELL
            ),
        };
        say(status, msg);
    } else if exploit.is_some() {
        say(
            status,
            "El límite no encierra ninguna celda apta para el cultivo (mira el brillo de la guia)",
        );
    } else {
        say(
            status,
            "El límite no encierra ninguna celda libre (¿agua, carretera u otra área?)",
        );
    }
}

/// A political repaint target: the SAME closed-polygon verb at both
/// altitudes (director/08 — "redrawing is the division verb one level down").
#[derive(Clone, Copy)]
enum PoliticalTarget {
    Division(u16),
    Partition(u16),
}

/// How far (in cells) a leftover sliver may sit from the fresh claim and
/// still be absorbed — covers the 1-3 cell "fine line" a hand-drawn
/// polygon leaves against a wall it almost reached.
const ABSORB_DIST: usize = 3;

/// After a political repaint: absorb THIN leftovers of other units pinched
/// between the fresh claim and a wall — coast, frontier, another unit —
/// that the polygon didn't quite reach ("the tool left a fine line",
/// M0.5 play session). A leftover component is absorbed only when ALL of
/// it lies within ABSORB_DIST of the claim AND it has no same-unit body
/// beyond that reach; chunky remainders never move. Absorbed cells join
/// `records`, so the whole commit stays one undo action.
fn absorb_thin_leftovers(
    grid: &mut ZoneGrid,
    target: PoliticalTarget,
    anchor_div: u16,
    claim: &[usize],
    records: &mut Vec<CellRecord>,
) -> usize {
    use std::collections::{HashMap, HashSet, VecDeque};
    let (cols, rows) = (grid.cols, grid.rows);
    let (tid, is_part) = match target {
        PoliticalTarget::Division(id) => (id, false),
        PoliticalTarget::Partition(id) => (id, true),
    };
    // A cell the absorption may consider: land, not ours, and (for
    // partitions) inside the anchor division — we never absorb across the
    // frontier.
    let value = |g: &ZoneGrid, i: usize| if is_part { g.partition[i] } else { g.division[i] };
    let member = |g: &ZoneGrid, i: usize| -> bool {
        !g.water[i] && value(g, i) != tid && (!is_part || g.division[i] == anchor_div)
    };
    let nb = |i: usize| -> [Option<usize>; 4] {
        let (c, r) = (i % cols, i / cols);
        [
            (c > 0).then(|| i - 1),
            (c + 1 < cols).then(|| i + 1),
            (r > 0).then(|| i - cols),
            (r + 1 < rows).then(|| i + cols),
        ]
    };
    // Depth-limited multi-source BFS from the claim over candidate cells.
    let mut dist: HashMap<usize, usize> = HashMap::new();
    let mut q = VecDeque::new();
    for &i in claim {
        for n in nb(i).into_iter().flatten() {
            if member(grid, n) && !dist.contains_key(&n) {
                dist.insert(n, 1);
                q.push_back(n);
            }
        }
    }
    while let Some(i) = q.pop_front() {
        let d = dist[&i];
        if d >= ABSORB_DIST {
            continue;
        }
        for n in nb(i).into_iter().flatten() {
            if member(grid, n) && !dist.contains_key(&n) {
                dist.insert(n, d + 1);
                q.push_back(n);
            }
        }
    }
    // Component test PER ORIGINAL OWNER: a sliver of unit V is absorbed
    // only if no V-cell of the component connects onward to unreached
    // V-body (a big municipio stays; the strip pinched against the wall
    // doesn't).
    let mut seen: HashSet<usize> = HashSet::new();
    let mut absorbed = 0usize;
    let cells: Vec<usize> = dist.keys().copied().collect();
    for &s in &cells {
        if seen.contains(&s) {
            continue;
        }
        let v = value(grid, s);
        let mut comp = vec![s];
        seen.insert(s);
        let mut open = false;
        let mut k = 0;
        while k < comp.len() {
            let i = comp[k];
            k += 1;
            for n in nb(i).into_iter().flatten() {
                if !member(grid, n) || value(grid, n) != v {
                    continue;
                }
                if dist.contains_key(&n) {
                    if seen.insert(n) {
                        comp.push(n);
                    }
                } else {
                    open = true; // reaches same-unit body beyond the strip
                }
            }
        }
        if open {
            continue;
        }
        for &i in &comp {
            records.push(cell_record(grid, i));
            let (c, r) = (i % cols, i / cols);
            match target {
                PoliticalTarget::Division(_) => grid.paint_division(c, r, tid),
                PoliticalTarget::Partition(_) => grid.paint_partition(c, r, tid),
            }
            absorbed += 1;
        }
    }
    absorbed
}

/// Rasterize a closed boundary into a POLITICAL layer: every LAND cell whose
/// centre lies inside repaints to the target — the coast clips naturally
/// (water never takes political paint). A partition polygon additionally
/// clips at the FRONTIER: only cells of the division under the first vertex
/// flip, so a sloppy loop over the border stays inside your division.
fn commit_political_boundary(
    poly: Vec<Vec2>,
    target: PoliticalTarget,
    name: &str,
    grid: &mut ZoneGrid,
    undo_stack: &mut UndoStack,
    status: &mut Status,
) {
    if poly.len() < 3 {
        return;
    }
    let (mut min, mut max) = (poly[0], poly[0]);
    for p in &poly {
        min = min.min(*p);
        max = max.max(*p);
    }
    let c0 = (((min.x - X0) / CELL).floor().max(0.0)) as usize;
    let r0 = (((min.y - Z0) / CELL).floor().max(0.0)) as usize;
    let c1 = ((((max.x - X0) / CELL).ceil()) as usize).min(COLS - 1);
    let r1 = ((((max.y - Z0) / CELL).ceil()) as usize).min(ROWS - 1);
    let mut inside: Vec<(usize, usize)> = Vec::new();
    for r in r0..=r1 {
        for c in c0..=c1 {
            let centre = Vec2::new(X0 + (c as f32 + 0.5) * CELL, Z0 + (r as f32 + 0.5) * CELL);
            if point_in_poly(centre, &poly) && !grid.water[r * grid.cols + c] {
                inside.push((c, r));
            }
        }
    }
    if inside.is_empty() {
        say(status, "El limite no encierra tierra (¿solo agua?)");
        return;
    }
    let mut records = Vec::new();
    let (mut painted, mut clipped) = (0usize, 0usize);
    let (mut absorbed, mut unparted) = (0usize, 0usize);
    match target {
        PoliticalTarget::Division(id) => {
            for &(c, r) in &inside {
                let i = r * grid.cols + c;
                if grid.division[i] != id {
                    records.push(cell_record(grid, i));
                    grid.paint_division(c, r, id);
                    painted += 1;
                }
            }
            if painted > 0 {
                // Near-miss healing: thin strips of other divisions pinched
                // between the new border and a wall join the claim.
                let claim: Vec<usize> =
                    inside.iter().map(|&(c, r)| r * grid.cols + c).collect();
                absorbed = absorb_thin_leftovers(grid, target, 0, &claim, &mut records);
                // HIERARCHY HOLDS (director/08): a partition never spans two
                // divisions. A flipped cell drops a partition whose body
                // stays outside (bare paper — repartitioning is the verb);
                // a partition fully engulfed travels with its cells.
                let flipped: Vec<usize> = records.iter().map(|rec| rec.0).collect();
                let pids: std::collections::HashSet<u16> = flipped
                    .iter()
                    .map(|&i| grid.partition[i])
                    .filter(|p| *p != 0)
                    .collect();
                if !pids.is_empty() {
                    let mut straddle: std::collections::HashSet<u16> = Default::default();
                    if let Some((ac0, ar0, ac1, ar1)) = grid.active {
                        for r in ar0..=ar1 {
                            for c in ac0..=ac1 {
                                let i = r * grid.cols + c;
                                let p = grid.partition[i];
                                if p != 0 && grid.division[i] != id && pids.contains(&p) {
                                    straddle.insert(p);
                                }
                            }
                        }
                    }
                    for &i in &flipped {
                        if straddle.contains(&grid.partition[i]) {
                            grid.partition[i] = 0;
                            unparted += 1;
                        }
                    }
                    if unparted > 0 {
                        grid.dirty = true;
                    }
                }
            }
        }
        PoliticalTarget::Partition(id) => {
            // Frontier clip: anchor division = the one holding the MAJORITY of
            // the polygon's interior land. The first vertex is unreliable — the
            // snap magnet pins it onto a frontier (division borders are snap
            // targets for the Partition tool), so it can land on the WRONG side
            // and drag the whole partition into the neighbour division (the
            // "looks like Matanzas" bug). Majority = where you actually drew it.
            let mut div_votes: std::collections::HashMap<u16, usize> = Default::default();
            for &(c, r) in &inside {
                let d = grid.division[r * grid.cols + c];
                if d != 0 {
                    *div_votes.entry(d).or_insert(0) += 1;
                }
            }
            let anchor = div_votes
                .iter()
                .max_by_key(|(_, n)| **n)
                .map(|(d, _)| *d)
                .unwrap_or(0);
            for &(c, r) in &inside {
                let i = r * grid.cols + c;
                if grid.division[i] != anchor {
                    clipped += 1;
                    continue;
                }
                if grid.partition[i] != id {
                    records.push(cell_record(grid, i));
                    grid.paint_partition(c, r, id);
                    painted += 1;
                }
            }
            if painted > 0 {
                let claim: Vec<usize> = inside
                    .iter()
                    .map(|&(c, r)| r * grid.cols + c)
                    .filter(|&i| grid.partition[i] == id)
                    .collect();
                absorbed = absorb_thin_leftovers(grid, target, anchor, &claim, &mut records);
            }
        }
    }
    if painted == 0 {
        say(status, "El limite no cambia ninguna celda");
        return;
    }
    undo_stack.0.push(UndoAction::Cells(records));
    if undo_stack.0.len() > 32 {
        undo_stack.0.remove(0);
    }
    let mut extra = String::new();
    if absorbed > 0 {
        extra += &format!(", +{} en rendijas absorbidas contra el muro", absorbed);
    }
    if clipped > 0 {
        extra += &format!(", la frontera recorto {}", clipped);
    }
    if unparted > 0 {
        extra += &format!(
            "; {} celdas quedan sin particion (sus municipios siguen fuera — reparticiona)",
            unparted
        );
    }
    say(
        status,
        format!(
            "{}: {} celdas repintadas ({:.0} km2; la costa recorta sola{})",
            name,
            painted,
            painted as f32 * CELL * CELL,
            extra
        ),
    );
}

/// Caña wants at least this much farmable suitability PER CELL
/// (Exploit::floor — the develop/growth gate under director/08).
pub const FARMABLE_FLOOR: f32 = 0.30;
/// Puerto must sit within anchor radius + this margin (km).
pub const ANCHOR_MARGIN_KM: f32 = 1.5;

/// Would a boundary carve claim this cell? Physical placement rules plus
/// (M0.5) the exploit acceptance clip for exploit-first Económicas: the
/// polygon ∩ acceptance mask — a sloppy circle around the coffee hills
/// yields exactly the coffee cells, overshoot impossible. SHARED by
/// commit_boundary, the ghost preview and the wand so they never disagree.
pub(crate) fn carve_claims_cell(
    grid: &ZoneGrid,
    suit: Option<&crate::suitability::Suitability>,
    deposits: &Deposits,
    kind: AreaKind,
    exploit: Option<Exploit>,
    c: usize,
    r: usize,
    overridden: bool,
) -> bool {
    // Areas build on FREE land only (play session 2026-07-18, Toni: "it
    // should not build above existing roads or areas") — occupied cells
    // clip out of the claim exactly like water/frontier walls do, so
    // overdrawing an existing area or a road stays safe. Erase first if
    // you really want the ground back.
    let i = r * grid.cols + c;
    if grid.area[i] != 0 || grid.zones[i] == Zone::Road {
        return false;
    }
    if !area_rules_ok(grid, suit, c, r, kind, overridden) {
        return false;
    }
    if kind == AreaKind::Economica {
        if let Some(e) = exploit {
            // M9: mines & wells clip to their deposit's reach — the map
            // says where a mina/pozo can exist, the polygon just asks.
            if let Some(dk) = e.deposit_kind() {
                let p = Vec2::new(X0 + (c as f32 + 0.5) * CELL, Z0 + (r as f32 + 0.5) * CELL);
                if !deposits.in_reach(dk, p) {
                    return false;
                }
            }
            if let Some(s) = suit {
                return s.score(c, r, e.score()) >= e.floor();
            }
        }
    }
    true
}

/// M0.5 ghost preview: the ACTUAL claim of the open polygon — cells that
/// survive water/rules/frontier/exploit clipping (`claim`) and cells the
/// polygon covers but that are OCCUPIED by another area or a road
/// (`overwrite`, rendered warning-red: "won't build here" — carves clip
/// at occupied ground since 2026-07-18). Recomputed per vertex placement,
/// not per mouse move.
#[derive(Resource, Default)]
pub struct BoundaryPreview {
    pub claim: Vec<usize>,
    pub overwrite: Vec<usize>,
    pub color: [f32; 3],
}

/// Full per-kind placement rule. `can_paint_area` covers the physical
/// floor (land, coast); Puerto additionally anchors to harbor sites.
/// Urbana/Económica carve FREE on land — for Económica the exploit gate is
/// PER CELL at develop/growth time (director/08), so the boundary can be
/// generous without lying. Override key bypasses everything except land.
pub(crate) fn area_rules_ok(
    grid: &ZoneGrid,
    suit: Option<&crate::suitability::Suitability>,
    c: usize,
    r: usize,
    kind: AreaKind,
    overridden: bool,
) -> bool {
    if !grid.can_paint_area(c, r, kind) {
        return false;
    }
    if overridden {
        return true;
    }
    match (kind, suit) {
        (AreaKind::Puerto, Some(s)) => {
            let p = Vec2::new(X0 + (c as f32 + 0.5) * CELL, Z0 + (r as f32 + 0.5) * CELL);
            s.anchors
                .iter()
                .any(|a| a.world.distance(p) <= a.radius_km + ANCHOR_MARGIN_KM)
        }
        _ => true,
    }
}


/// Full restorable state of one cell: (idx, area, zone, division,
/// partition, developed).
pub type CellRecord = (usize, u16, Zone, u16, u16, bool);

fn cell_record(grid: &ZoneGrid, i: usize) -> CellRecord {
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
    cells: Vec<CellRecord>,
    seen: std::collections::HashSet<usize>,
}

impl DragUndo {
    fn record(&mut self, grid: &ZoneGrid, i: usize) {
        if self.seen.insert(i) {
            self.cells.push(cell_record(grid, i));
        }
    }

}

#[derive(Resource)]
pub struct PaintTool(pub Tool);

/// A player-created administrative division. Cells reference it by id
/// (index + 1; 0 = unassigned). Later this is where kind/modifiers live
/// (autonomy, special economic zone, military district...).
pub struct DivisionDef {
    pub name: String,
    pub color: [f32; 3],
}

#[derive(Resource, Default)]
pub struct Divisions {
    pub list: Vec<DivisionDef>,
    pub active: Option<usize>,
}

/// Golden-angle hue walk + cycling lightness: neighbouring division ids get
/// far-apart hues AND different lightness — hue alone at one lightness read
/// as "all the same wash" on the paper (contrast fix, 2026-07-16).
fn division_color(idx: usize) -> [f32; 3] {
    let h = (idx as f32 * 137.508) % 360.0;
    let l = [0.40, 0.63, 0.51][idx % 3];
    let c = Color::hsl(h, 0.72, l).to_linear();
    [c.red, c.green, c.blue]
}

#[derive(Resource)]
pub struct ZoneGrid {
    pub cols: usize,
    pub rows: usize,
    pub zones: Vec<Zone>,
    pub water: Vec<bool>,
    pub fed: Vec<bool>,
    pub terrain_y: Vec<f32>,
    /// Administrative division per cell (0 = none, else DivisionDef index + 1).
    pub division: Vec<u16>,
    /// Political partition per cell (0 = none, else PartitionDef index + 1).
    /// Same liquid layer one level down (director/08).
    pub partition: Vec<u16>,
    /// Functional area per cell (0 = none, else AreaDef index + 1).
    pub area: Vec<u16>,
    /// 2b: is this cell BUILT? Areas are footprints; development fills them.
    /// Undeveloped Recursos renders as bare terrain, undeveloped city-kind as
    /// ghost wash; the sim only counts developed cells.
    pub developed: Vec<bool>,
    /// M14: this cell carries TRACK (rail is a flag over the road lattice:
    /// cheaper to traverse, far higher capacity, expensive to build).
    pub rail: Vec<bool>,
    /// M15: wear per network cell (0 new .. WEAR_BREAK broken). Only
    /// meaningful where roads/rail run; fresh construction resets it.
    pub wear: Vec<u16>,
    /// Bounding box (c0, r0, c1, r1) of every cell that ever held an area or
    /// road — sim ticks and paint rewrites iterate THIS window, not all 10M
    /// cells (full-grid scans every second were a guaranteed stutter).
    pub active: Option<(usize, usize, usize, usize)>,
    pub ready: bool,
    pub dirty: bool,
    /// Divisions layer changed (repaints its own image; it changes rarely).
    pub dirty_div: bool,
}

impl ZoneGrid {
    fn new() -> Self {
        let n = COLS * ROWS;
        Self {
            cols: COLS,
            rows: ROWS,
            zones: vec![Zone::Empty; n],
            water: vec![true; n],
            fed: vec![false; n],
            terrain_y: vec![0.0; n],
            division: vec![0; n],
            partition: vec![0; n],
            area: vec![0; n],
            developed: vec![false; n],
            rail: vec![false; n],
            wear: vec![0; n],
            active: None,
            ready: false,
            dirty: false,
            dirty_div: false,
        }
    }

    /// Grow the active window to include (c, r).
    pub(crate) fn bump_active(&mut self, c: usize, r: usize) {
        self.active = Some(match self.active {
            None => (c, r, c, r),
            Some((c0, r0, c1, r1)) => (c0.min(c), r0.min(r), c1.max(c), r1.max(r)),
        });
    }

    #[inline]
    fn idx(&self, c: usize, r: usize) -> usize {
        r * self.cols + c
    }

    pub(crate) fn cell_at_world(&self, x: f32, z: f32) -> Option<(usize, usize)> {
        let c = (x - X0) / CELL;
        let r = (z - Z0) / CELL;
        if c < 0.0 || r < 0.0 || c >= self.cols as f32 || r >= self.rows as f32 {
            return None;
        }
        Some((c as usize, r as usize))
    }

    pub(crate) fn neighbors4(&self, c: usize, r: usize) -> Vec<(usize, usize)> {
        let mut v = Vec::with_capacity(4);
        if c > 0 {
            v.push((c - 1, r));
        }
        if c + 1 < self.cols {
            v.push((c + 1, r));
        }
        if r > 0 {
            v.push((c, r - 1));
        }
        if r + 1 < self.rows {
            v.push((c, r + 1));
        }
        v
    }

    /// Paint a division id (0 clears). Land-only, so borders follow coastlines.
    fn paint_division(&mut self, c: usize, r: usize, id: u16) {
        let i = self.idx(c, r);
        if id != 0 && self.water[i] {
            return;
        }
        if self.division[i] != id {
            self.division[i] = id;
            self.dirty_div = true;
        }
    }

    /// Paint a partition id (0 clears) — the division verb one level down.
    /// Lives in the zones paint image, so it flags `dirty`, not `dirty_div`.
    fn paint_partition(&mut self, c: usize, r: usize, id: u16) {
        let i = self.idx(c, r);
        if id != 0 && self.water[i] {
            return;
        }
        if self.partition[i] != id {
            self.partition[i] = id;
            self.dirty = true;
            self.bump_active(c, r);
        }
    }

    /// Would `paint_area` apply here? (Shared with the M3 brush-ring tint.)
    /// ALL kinds need only land now — a Puerto is the LAND half of a port
    /// (Toni: "water for now let's not touch it"); the harbor-zone gate lives
    /// in `area_rules_ok`, not here, so a port can sit back from the water.
    pub(crate) fn can_paint_area(&self, c: usize, r: usize, _kind: AreaKind) -> bool {
        !self.water[self.idx(c, r)]
    }

    /// Paint a cell into an area (id = AreaDef index + 1) and refresh the
    /// derived Zone view. 2b: assignment is a FOOTPRINT — the cell starts
    /// undeveloped (growth/exploitation fills it). Returns whether applied.
    fn paint_area(&mut self, c: usize, r: usize, id: u16, kind: AreaKind) -> bool {
        if !self.can_paint_area(c, r, kind) {
            return false;
        }
        let i = self.idx(c, r);
        // Carves clip at roads/areas now (carve_claims_cell), so a claimed
        // cell is always free ground: the derived zone applies plainly.
        // (Roads drawn OVER a field afterwards still thread it: mark_road
        // claims Farm cells — the asymmetry is the road verb's privilege.)
        let z = kind.derived_zone();
        if self.area[i] != id || self.zones[i] != z {
            self.area[i] = id;
            self.zones[i] = z;
            self.developed[i] = false;
            self.dirty = true;
            self.bump_active(c, r);
        }
        true
    }

    /// Erase a cell: clears area, derived zone and development.
    fn erase_cell(&mut self, c: usize, r: usize) {
        let i = self.idx(c, r);
        if self.zones[i] != Zone::Empty || self.area[i] != 0 || self.developed[i] {
            self.zones[i] = Zone::Empty;
            self.area[i] = 0;
            self.developed[i] = false;
            self.dirty = true;
        }
    }

    /// Mark a cell as road for SIM connectivity (the visual is the stroke
    /// distance field). Claims Empty AND Farm cells (a road through a cane
    /// field threads the network through it — farm adjacency counts all
    /// along the crossing); a road through city-kind stays City (the city IS
    /// the network). Roads over water = bridges.
    /// M14: mark a network cell — road, or rail when `rail` (the rail flag
    /// rides on top of the lattice; it sets even where the zone stays City,
    /// track through a town is still track). New construction is pristine.
    pub(crate) fn mark_way(&mut self, c: usize, r: usize, rail: bool) {
        let i = self.idx(c, r);
        if matches!(self.zones[i], Zone::Empty | Zone::Farm) {
            self.zones[i] = Zone::Road;
            self.dirty = true;
            self.bump_active(c, r);
        }
        if rail {
            self.rail[i] = true;
            self.bump_active(c, r);
        }
        self.wear[i] = 0; // fresh asphalt/track (M15)
    }

    /// Un-road a cell (stroke removed/undone): restore the derived zone of
    /// whatever area still owns it, not bare Empty.
    pub(crate) fn unmark_road(&mut self, i: usize, areas: &Areas) {
        self.rail[i] = false;
        if self.zones[i] != Zone::Road {
            return;
        }
        self.zones[i] = match self.area[i] {
            0 => Zone::Empty,
            id => areas
                .list
                .get(id as usize - 1)
                .map(|a| a.kind.derived_zone())
                .unwrap_or(Zone::Empty),
        };
        self.dirty = true;
    }
}

/// Region-sized paint textures sampled by the terrain shader (see
/// terrain_fragment.wgsl section "painted layer"). Created once the grid is
/// ready; lod.rs binds them into every tile material.
#[derive(Resource)]
pub struct PaintMaps {
    pub zones: Handle<Image>,
    pub divisions: Handle<Image>,
    /// R8 distance field (dist/0.5 km) at 0.125 km/px: roads render as
    /// constant-width vector ink, not cell fills.
    pub roads: Handle<Image>,
}

/// Road strokes (world-space polylines): player-drawn + start-state OSM.
/// Cells underneath are marked Zone::Road for the SIM only; the VISUAL is
/// the stroke distance field.
#[derive(Resource, Default)]
pub struct RoadNetwork {
    pub paths: Vec<Vec<Vec2>>,
    /// Class per path: 0 motorway, 1 trunk, 2 primary (player default),
    /// 3 secondary, 4 rail. One entry per path.
    pub classes: Vec<u8>,
    pub stroke: Vec<Vec2>,
    pub dirty: bool,
    /// How many paths are already stamped into the distance field. Adding
    /// strokes stamps only the new ones (restamping all 3400 start-state
    /// polylines per player stroke was a guaranteed hitch)...
    pub stamped: usize,
    /// ...but REMOVING a path still needs the full rebuild.
    pub rebuild: bool,
}

const ROAD_SDF_KM_PER_PX: f32 = 0.125;
const ROAD_SDF_RANGE_KM: f32 = 0.5;

fn road_sdf_dims() -> (usize, usize) {
    (
        (COLS as f32 * CELL / ROAD_SDF_KM_PER_PX) as usize + 1,
        (ROWS as f32 * CELL / ROAD_SDF_KM_PER_PX) as usize + 1,
    )
}

/// Corner-cutting smoothing: turns a jittery hand stroke into a clean curve.
pub(crate) fn chaikin(pts: &[Vec2], iters: usize) -> Vec<Vec2> {
    let mut p = pts.to_vec();
    for _ in 0..iters {
        if p.len() < 3 {
            break;
        }
        let mut out = Vec::with_capacity(p.len() * 2);
        out.push(p[0]);
        for w in p.windows(2) {
            out.push(w[0] * 0.75 + w[1] * 0.25);
            out.push(w[0] * 0.25 + w[1] * 0.75);
        }
        out.push(*p.last().unwrap());
        p = out;
    }
    p
}

/// Roads PLUG INTO Urbana/Puerto areas, they never overlap them (Toni,
/// 2026-07-16): a stroke crossing their fill is clipped into segments that
/// stop at the boundary (the plug). Económica stays crossable — roads
/// thread through cane fields — and partitions are pure politics, always
/// crossable. When real building objects exist, plugs become gates.
fn road_blocked_at(grid: &ZoneGrid, areas: &Areas, p: Vec2) -> bool {
    let Some((c, r)) = grid.cell_at_world(p.x, p.y) else {
        return false;
    };
    match grid.area[r * grid.cols + c] {
        0 => false,
        id => areas
            .list
            .get(id as usize - 1)
            .map(|a| matches!(a.kind, AreaKind::Urbana | AreaKind::Puerto))
            .unwrap_or(false),
    }
}

/// Split a polyline into the sub-polylines that lie OUTSIDE plug-in areas,
/// keeping one boundary-contact point at each transition (the plug).
pub(crate) fn clip_road_to_areas(
    pts: &[Vec2],
    grid: &ZoneGrid,
    areas: &Areas,
) -> Vec<Vec<Vec2>> {
    const STEP: f32 = 0.2;
    let mut out: Vec<Vec<Vec2>> = Vec::new();
    let mut cur: Vec<Vec2> = Vec::new();
    let mut inside = pts
        .first()
        .map(|p| road_blocked_at(grid, areas, *p))
        .unwrap_or(false);
    if let Some(p) = pts.first() {
        if !inside {
            cur.push(*p);
        }
    }
    let mut prev = pts[0];
    for w in pts.windows(2) {
        let seg = w[1] - w[0];
        let steps = (seg.length() / STEP).ceil().max(1.0) as usize;
        for k in 1..=steps {
            let q = w[0] + seg * (k as f32 / steps as f32);
            let blocked = road_blocked_at(grid, areas, q);
            match (inside, blocked) {
                (false, false) => {
                    if k == steps {
                        cur.push(q); // keep original vertices
                    }
                }
                (false, true) => {
                    // Plug at the midpoint of the crossing step — pushing the
                    // first blocked sample overshot ~a cell INTO the area.
                    cur.push((prev + q) * 0.5);
                    if cur.len() >= 2 {
                        out.push(std::mem::take(&mut cur));
                    } else {
                        cur.clear();
                    }
                    inside = true;
                }
                (true, false) => {
                    cur.push((prev + q) * 0.5); // re-emerge at the edge
                    inside = false;
                }
                (true, true) => {}
            }
            prev = q;
        }
    }
    if cur.len() >= 2 {
        out.push(cur);
    }
    out
}

/// M5: magnet-snap a stroke endpoint to the road network or an area edge
/// within `SNAP_KM` — connections should click into place, not near-miss.
const SNAP_KM: f32 = 0.5;

fn snap_endpoint(p: Vec2, net: &RoadNetwork, grid: &ZoneGrid) -> Vec2 {
    let snapped = snap_endpoint_inner(p, net, grid);
    if snapped.distance(p) > 0.05 {
        println!(
            "[URBAN] Snap: ({:.2},{:.2}) -> ({:.2},{:.2})",
            p.x, p.y, snapped.x, snapped.y
        );
    }
    snapped
}

fn snap_endpoint_inner(p: Vec2, net: &RoadNetwork, grid: &ZoneGrid) -> Vec2 {
    // Prefer an existing road vertex (network continuity)...
    let mut best: Option<(f32, Vec2)> = None;
    for path in &net.paths {
        for v in path {
            let d = v.distance(p);
            if d < SNAP_KM && best.map_or(true, |(bd, _)| d < bd) {
                best = Some((d, *v));
            }
        }
    }
    if let Some((_, v)) = best {
        return v;
    }
    // ...then the centre of a nearby area cell (endpoint kisses the area).
    let rad = (SNAP_KM / CELL).ceil() as i32;
    if let Some((c, r)) = grid.cell_at_world(p.x, p.y) {
        let mut best: Option<(f32, Vec2)> = None;
        for dr in -rad..=rad {
            for dc in -rad..=rad {
                let (nc, nr) = (c as i32 + dc, r as i32 + dr);
                if nc < 0 || nr < 0 || nc >= grid.cols as i32 || nr >= grid.rows as i32 {
                    continue;
                }
                if grid.area[nr as usize * grid.cols + nc as usize] == 0 {
                    continue;
                }
                let centre = Vec2::new(
                    X0 + (nc as f32 + 0.5) * CELL,
                    Z0 + (nr as f32 + 0.5) * CELL,
                );
                let d = centre.distance(p);
                if d < SNAP_KM && best.map_or(true, |(bd, _)| d < bd) {
                    best = Some((d, centre));
                }
            }
        }
        if let Some((_, v)) = best {
            return v;
        }
    }
    p
}

/// Finish a stroke: snap its endpoints, smooth it, CLIP it against
/// city-kind areas (roads plug in, never overlap), mark sim cells under the
/// surviving segments, store them. Returns how many paths were added.
/// Stamp one road polyline into the sim grid, 4-CONNECTED: when two
/// consecutive samples land in DIAGONAL cells an orthogonal bridge cell is
/// marked too, so the flow lattice (4-adjacency) never breaks where the
/// road ink looks continuous — an unbridged diagonal renders as one road
/// but red-gaps every route across it ("roads not well consolidated",
/// play session 2026-07-18). Shared by player strokes AND the start-state
/// loader.
pub(crate) fn stamp_road_cells(grid: &mut ZoneGrid, path: &[Vec2], rail: bool) {
    let mut prev_cell: Option<(usize, usize)> = None;
    for w in path.windows(2) {
        let seg = w[1] - w[0];
        let steps = (seg.length() / 0.1).ceil().max(1.0) as usize;
        for i in 0..=steps {
            let p = w[0] + seg * (i as f32 / steps as f32);
            if let Some((c, r)) = grid.cell_at_world(p.x, p.y) {
                if let Some((pc, pr)) = prev_cell {
                    if pc != c && pr != r {
                        grid.mark_way(pc, r, rail);
                    }
                }
                grid.mark_way(c, r, rail);
                prev_cell = Some((c, r));
            }
        }
    }
}

fn finalize_road(
    points: &[Vec2],
    net: &mut RoadNetwork,
    grid: &mut ZoneGrid,
    areas: &Areas,
    rail: bool,
) -> usize {
    if points.len() < 2 {
        return 0;
    }
    let mut points = points.to_vec();
    let last = points.len() - 1;
    points[0] = snap_endpoint(points[0], net, grid);
    points[last] = snap_endpoint(points[last], net, grid);
    let path = chaikin(&points, 2);
    let segments = clip_road_to_areas(&path, grid, areas);
    let added = segments.len();
    for path in segments {
        stamp_road_cells(grid, &path, rail);
        net.paths.push(path);
        // Player roads are "primary"; rail is class 4 like the OSM lines.
        net.classes.push(if rail { 4 } else { 2 });
    }
    if added > 0 {
        net.dirty = true;
        grid.dirty = true;
    }
    added
}

/// Stamp strokes into the road distance field. Incremental: only paths
/// added since the last stamp; removals force a full rebuild.
fn sync_roads(
    mut net: ResMut<RoadNetwork>,
    maps: Option<Res<PaintMaps>>,
    mut images: ResMut<Assets<Image>>,
    region: Option<Res<crate::terrain::region::RegionMaterial>>,
    mut terrain_mats: ResMut<Assets<crate::terrain::TerrainMaterial>>,
) {
    let Some(maps) = maps else { return };
    if !net.dirty {
        return;
    }
    net.dirty = false;
    let (w, h) = road_sdf_dims();
    let Some(img) = images.get_mut(&maps.roads) else { return };
    let Some(data) = img.data.as_mut() else { return };
    let from = if net.rebuild {
        data.fill(255);
        0
    } else {
        net.stamped
    };
    net.rebuild = false;
    for path in &net.paths[from..] {
        for seg in path.windows(2) {
            let (a, b) = (seg[0], seg[1]);
            let pad = ROAD_SDF_RANGE_KM;
            let min = a.min(b) - Vec2::splat(pad);
            let max = a.max(b) + Vec2::splat(pad);
            let px0 = (((min.x - X0) / ROAD_SDF_KM_PER_PX).floor().max(0.0)) as usize;
            let py0 = (((min.y - Z0) / ROAD_SDF_KM_PER_PX).floor().max(0.0)) as usize;
            let px1 = (((max.x - X0) / ROAD_SDF_KM_PER_PX).ceil() as usize).min(w - 1);
            let py1 = (((max.y - Z0) / ROAD_SDF_KM_PER_PX).ceil() as usize).min(h - 1);
            let ab = b - a;
            let len2 = ab.length_squared().max(1e-6);
            for py in py0..=py1 {
                for px in px0..=px1 {
                    let p = Vec2::new(
                        X0 + px as f32 * ROAD_SDF_KM_PER_PX,
                        Z0 + py as f32 * ROAD_SDF_KM_PER_PX,
                    );
                    let t = ((p - a).dot(ab) / len2).clamp(0.0, 1.0);
                    let d = (p - (a + ab * t)).length();
                    let enc = ((d / ROAD_SDF_RANGE_KM) * 255.0).min(255.0) as u8;
                    let i = py * w + px;
                    if enc < data[i] {
                        data[i] = enc;
                    }
                }
            }
        }
    }
    net.stamped = net.paths.len();
    if let Some(region) = region {
        let _ = terrain_mats.get_mut(&region.0);
    }
}

/// A finished drag becomes a road stroke (runs even if the cursor ended off
/// the map or over UI). M2: the stroke is PRICED by the M1 query (terrain
/// in the wallet) — without funds it refuses; building deducts; undo
/// refunds. Loader/demo roads go through finalize_road directly and stay
/// free (state setup, not spending).
#[allow(clippy::too_many_arguments)]
fn finish_road_stroke(
    buttons: Res<ButtonInput<MouseButton>>,
    tool: Res<PaintTool>,
    mut net: ResMut<RoadNetwork>,
    mut grid: ResMut<ZoneGrid>,
    areas: Res<Areas>,
    mut undo_stack: ResMut<UndoStack>,
    field: Option<Res<crate::routing::CostField>>,
    mut treasury: ResMut<crate::economy::Treasury>,
    mut status: ResMut<Status>,
) {
    if buttons.just_released(MouseButton::Left) {
        let had = !net.stroke.is_empty();
        let pts = std::mem::take(&mut net.stroke);
        if pts.len() < 2 {
            return;
        }
        // M14: the same verb builds either mode; rail pays 5x per weighted
        // km — high capacity is expensive, that IS the choice.
        let rail = tool.0 == Tool::Rail;
        let per_km = if rail {
            crate::economy::RAIL_COST_PER_KM
        } else {
            crate::economy::ROAD_COST_PER_KM
        };
        let mode = if rail { "ferrocarril" } else { "carretera" };
        // Price what will be built (the smoothed stroke) BEFORE building it.
        let cost = field
            .as_deref()
            .map(|f| {
                let (_, wkm) = crate::routing::price_polyline(f, &grid, &chaikin(&pts, 2));
                wkm as f64 * per_km
            })
            .unwrap_or(0.0);
        if cost > treasury.0 {
            say(
                &mut status,
                format!(
                    "Sin fondos: ese {} cuesta {} y la caja tiene {}",
                    mode,
                    crate::economy::fmt_money(cost),
                    crate::economy::fmt_money(treasury.0)
                ),
            );
            return;
        }
        let added = finalize_road(&pts, &mut net, &mut grid, &areas, rail);
        if added > 0 {
            treasury.0 -= cost;
            undo_stack.0.push(UndoAction::Roads { count: added, cost });
            say(
                &mut status,
                format!(
                    "{} trazado: {} tramo(s), coste {}{}",
                    if rail { "Ferrocarril" } else { "Carretera" },
                    added,
                    crate::economy::fmt_money(cost),
                    if added > 1 { " (recortado al entrar en areas)" } else { "" }
                ),
            );
        } else if had {
            say(&mut status, "El trazo quedo entero dentro de un area: nada que construir");
        }
    }
}

/// UI toolbar buttons.
#[derive(Component)]
enum UiTool {
    Tool(Tool),
    /// "+ <kind>": create a new area of this kind and start carving it.
    /// (Urbana/Puerto — Economica goes through NewEconomica, exploit-first.)
    NewArea(AreaKind),
    /// M0.5: "+ Economica" asks WHICH exploit up front — the new area is
    /// born with it, its acceptance glow lights, and carving clips to
    /// qualifying cells.
    NewEconomica(Exploit),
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
    /// M15: set the national maintenance budget.
    MaintSet(crate::economy::Maintenance),
    /// M13: toggle the stats/plans panel ("Datos").
    StatsToggle,
    /// M13: plan-builder selections + the publish verb.
    PlanMetricSet(crate::plans::PlanMetric),
    PlanMultSet(u8),
    PlanYearsSet(u8),
    PlanPublish,
}

#[derive(Resource)]
struct UiRefs {
    /// Active-target chip (M0.5): colour square + name of what painting
    /// targets right now. The map is the list — swatch rows died.
    chip_swatch: Entity,
    chip_label: Entity,
    /// Selected-area panel root + its title text.
    panel: Entity,
    panel_label: Entity,
    /// M11: selected-PARTITION panel (kind + modifiers + Tipo buttons).
    ppanel: Entity,
    ppanel_label: Entity,
    /// M12: national-policy panel status line (literacy/edu/focus/tech).
    policy_label: Entity,
    /// M13: stats/plans panel root + its text body.
    spanel: Entity,
    spanel_label: Entity,
    /// Status line (bottom-left, above the toolbar).
    status_label: Entity,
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

/// Path-halving union-find (tick_sim's area-island connection pass).
fn uf_find(parent: &mut [u16], mut x: u16) -> u16 {
    while parent[x as usize] != x {
        parent[x as usize] = parent[parent[x as usize] as usize];
        x = parent[x as usize];
    }
    x
}

#[derive(Resource)]
pub struct SimTimer(pub Timer);

/// M0.5: sim-speed multiplier over the 1 Hz tick (keys 8/9/0 = 1x/4x/16x)
/// so growth is watchable. Deliberately NOT the game calendar — M2 builds
/// time properly; this only shrinks the tick interval.
#[derive(Resource)]
pub struct SimSpeed(pub u32);

const SIM_SPEEDS: [(KeyCode, u32); 3] = [
    (KeyCode::Digit8, 1),
    (KeyCode::Digit9, 4),
    (KeyCode::Digit0, 16),
];

/// ONE place changes the sim speed (8/9/0 keys AND the chip's << >>
/// buttons): sets the multiplier, shrinks the tick interval, reports.
pub(crate) fn set_sim_speed(
    mult: u32,
    speed: &mut SimSpeed,
    timer: &mut SimTimer,
    status: &mut Status,
) {
    if speed.0 == mult {
        return;
    }
    speed.0 = mult;
    timer
        .0
        .set_duration(std::time::Duration::from_secs_f32(1.0 / mult as f32));
    say(status, format!("Velocidad de simulacion: x{}", mult));
}

fn sim_speed_keys(
    keys: Res<ButtonInput<KeyCode>>,
    mut speed: ResMut<SimSpeed>,
    mut timer: ResMut<SimTimer>,
    mut status: ResMut<Status>,
) {
    for (key, mult) in SIM_SPEEDS {
        if keys.just_pressed(key) {
            set_sim_speed(mult, &mut speed, &mut timer, &mut status);
        }
    }
}

// === PLUGIN ====================================================================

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
                    paint_zones,
                    finish_road_stroke,
                    finish_paint_stroke,
                    undo,
                    demo_paint,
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
                    update_target_chip,
                    update_status_text,
                ),
            );
    }
}

// === GRID BUILD ================================================================

// Texel data + row stride of a 16-bit image (the region height raster).
pub(crate) fn image_to_u16(img: &Image) -> Option<(Vec<u16>, usize)> {
    let data = img.data.as_ref()?;
    let stride = img.texture_descriptor.size.width as usize;
    Some((
        data.chunks_exact(2)
            .map(|b| u16::from_le_bytes([b[0], b[1]]))
            .collect(),
        stride,
    ))
}

// Wait for the region height raster (loaded by terrain::region), then build
// THE grid: heights from the raster corners of each cell, land/water from the
// OSM mask. One grid — no more parallel tile grids.
fn build_grid(
    mut grid: ResMut<ZoneGrid>,
    rasters: Option<Res<crate::terrain::region::RegionRasters>>,
    mut images: ResMut<Assets<Image>>,
    mut divisions: ResMut<Divisions>,
    mut commands: Commands,
) {
    if grid.ready {
        return;
    }
    let Some(rasters) = rasters else { return };
    let Some(himg) = images.get(&rasters.height) else { return };
    let raster_rows = himg.texture_descriptor.size.height as usize;
    let Some((hd, stride)) = image_to_u16(himg) else {
        println!("[URBAN] ERROR: raster de altura sin datos CPU");
        grid.ready = true;
        return;
    };

    for r in 0..grid.rows {
        for c in 0..grid.cols {
            let i = r * grid.cols + c;
            // Conservative height: max of the cell's 4 corner texels, so ray
            // picking never lands under the displaced surface.
            let mut e16 = 0u16;
            for dy in 0..=1usize {
                for dx in 0..=1usize {
                    let sx = (c + dx).min(stride - 1);
                    let sy = (r + dy).min(raster_rows - 1);
                    e16 = e16.max(hd[sy * stride + sx]);
                }
            }
            let elev_m = e16 as f32 / 65535.0 * ELEV_RANGE + ELEV_MIN;
            grid.terrain_y[i] = elev_m.max(0.0) * 0.001 * RELIEF_EXAGGERATION;
        }
    }

    // Authoritative land/water from the SAME OSM polygons the render uses
    // (tools/08, allTouched): sim land == painted-map land, and sub-texel
    // features like Varadero's spit stay paintable.
    let root = std::env::var("BEVY_ASSET_ROOT").unwrap_or_else(|_| ".".into());
    let mask_path = std::path::Path::new(&root).join("assets/maps/land_mask_cuba.bin");
    match std::fs::read(&mask_path) {
        Ok(mask) if mask.len() == grid.cols * grid.rows => {
            for i in 0..mask.len() {
                grid.water[i] = mask[i] == 0;
            }
            println!("[URBAN] Máscara de tierra OSM aplicada");
        }
        _ => println!("[URBAN] ERROR: falta land_mask_cuba.bin (tools/08) — todo agua"),
    }

    let land = grid.water.iter().filter(|w| !**w).count();
    grid.ready = true;
    grid.dirty = true;
    let (rw, rh) = road_sdf_dims();
    let mut road_img = Image::new_fill(
        Extent3d {
            width: rw as u32,
            height: rh as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &[255],
        TextureFormat::R8Unorm,
        RenderAssetUsages::default(),
    );
    road_img.sampler = ImageSampler::linear();
    commands.insert_resource(PaintMaps {
        zones: images.add(paint_image(COLS, ROWS)),
        divisions: images.add(paint_image(COLS, ROWS)),
        roads: images.add(road_img),
    });
    println!(
        "[URBAN] Grid único {}x{} ({} km/celda): {} celdas de tierra ({:.0}%)",
        grid.cols, grid.rows, CELL, land,
        100.0 * land as f32 / (grid.cols * grid.rows) as f32
    );

    // Seed the division layer with real provinces from Natural Earth admin-1
    // (generated by tools/06_generate_divisions.py). Player repaints from there.
    let bin_path = std::path::Path::new(&root).join("assets/maps/divisions_cuba.bin");
    let txt_path = std::path::Path::new(&root).join("assets/maps/divisions_cuba.txt");
    match (
        std::fs::read(&bin_path),
        std::fs::read_to_string(&txt_path),
    ) {
        (Ok(raw), Ok(names)) if divisions.list.is_empty() => {
            let n = grid.cols * grid.rows;
            if raw.len() != n * 2 {
                println!(
                    "[URBAN] divisions_cuba.bin: tamaño {} != {} — regenera con tools/06",
                    raw.len(),
                    n * 2
                );
            } else {
                for (i, line) in names.lines().enumerate() {
                    let name = line.split('\t').nth(1).unwrap_or(line).trim().to_string();
                    let color = division_color(i);
                    divisions.list.push(DivisionDef { name, color });
                }
                let max_id = divisions.list.len() as u16;
                for i in 0..n {
                    let id = u16::from_le_bytes([raw[i * 2], raw[i * 2 + 1]]);
                    if id != 0 && id <= max_id && !grid.water[i] {
                        grid.division[i] = id;
                    }
                }
                grid.dirty_div = true;
                println!(
                    "[URBAN] Divisiones base: {} provincias (Natural Earth)",
                    divisions.list.len()
                );
            }
        }
        _ => println!("[URBAN] Sin divisiones base (ejecuta tools/06_generate_divisions.py)"),
    }

    // Debug: dump the land/water mask as a PGM to compare against the tiles.
    if let Ok(path) = std::env::var("PPV_DUMP_MASK") {
        let mut buf = format!("P5\n{} {}\n255\n", grid.cols, grid.rows).into_bytes();
        buf.extend(grid.water.iter().map(|w| if *w { 0u8 } else { 255u8 }));
        let _ = std::fs::write(&path, buf);
        println!("[URBAN] Mask dump -> {}", path);
    }
}

// === INPUT =====================================================================

/// Make the latest area of `kind` active, creating one if none exists yet.
/// Shared by keyboard shortcuts and toolbar buttons.
fn activate_area_of_kind(kind: AreaKind, areas: &mut Areas) -> usize {
    match areas.list.iter().rposition(|a| a.kind == kind) {
        Some(idx) => {
            areas.active = Some(idx);
            idx
        }
        None => areas.create(kind),
    }
}

fn select_tool(
    keys: Res<ButtonInput<KeyCode>>,
    mut tool: ResMut<PaintTool>,
    mut areas: ResMut<Areas>,
    mut pending: ResMut<PendingBoundary>,
    mut status: ResMut<Status>,
) {
    // V arms the wand (M0.5): the next Area-tool click proposes the
    // boundary of the connected qualifying region under the cursor.
    if keys.just_pressed(KeyCode::KeyV) {
        pending.wand = !pending.wand;
        if pending.wand {
            tool.0 = Tool::Area;
            say(
                &mut status,
                "Varita armada: clic dentro de una zona que brilla propone su limite",
            );
        } else {
            say(&mut status, "Varita desarmada");
        }
    }
    let kind_key = [
        (KeyCode::Digit1, AreaKind::Urbana),
        (KeyCode::Digit2, AreaKind::Economica),
        (KeyCode::Digit3, AreaKind::Puerto),
    ]
    .into_iter()
    .find(|(k, _)| keys.just_pressed(*k));
    if let Some((_, kind)) = kind_key {
        let idx = activate_area_of_kind(kind, &mut areas);
        if tool.0 != Tool::Area {
            pending.pts.clear(); // a half-drawn polygon never crosses tools
        }
        tool.0 = Tool::Area;
        println!("[URBAN] Área activa: {}", areas.list[idx].name);
        return;
    }
    let new = if keys.just_pressed(KeyCode::Digit4) {
        Some(Tool::Partition)
    } else if keys.just_pressed(KeyCode::Digit5) {
        Some(Tool::Road)
    } else if keys.just_pressed(KeyCode::Digit6) {
        Some(Tool::Division)
    } else if keys.just_pressed(KeyCode::Digit7) {
        Some(Tool::Select)
    } else if keys.just_pressed(KeyCode::KeyE) {
        Some(Tool::Erase)
    } else {
        None
    };
    if let Some(t) = new {
        if tool.0 != t {
            pending.pts.clear();
        }
        tool.0 = t;
        println!("[URBAN] Herramienta: {:?}", t);
    }
}

/// B cycles the brush diameter through 1 / 3 / 7 cells.
fn cycle_brush(keys: Res<ButtonInput<KeyCode>>, mut brush: ResMut<BrushSize>) {
    if keys.just_pressed(KeyCode::KeyB) {
        let i = BRUSH_SIZES.iter().position(|s| *s == brush.0).unwrap_or(0);
        brush.0 = BRUSH_SIZES[(i + 1) % BRUSH_SIZES.len()];
        println!("[URBAN] Pincel: {} celda(s)", brush.0);
    }
}

/// F toggles the frontier "pin point" magnet (M0.5).
fn toggle_snap(
    keys: Res<ButtonInput<KeyCode>>,
    mut snap: ResMut<SnapMode>,
    mut status: ResMut<Status>,
) {
    if keys.just_pressed(KeyCode::KeyF) {
        snap.0 = !snap.0;
        say(
            &mut status,
            if snap.0 {
                "Iman de fronteras: ON — los vertices se clavan al borde exacto (coste, frontera, particion)"
            } else {
                "Iman de fronteras: OFF — dibujo libre"
            },
        );
    }
}

/// Enter commits the pending boundary (for whichever polygon tool is live —
/// area, division or partition), Escape abandons it.
#[allow(clippy::too_many_arguments)]
fn boundary_keys(
    keys: Res<ButtonInput<KeyCode>>,
    tool: Res<PaintTool>,
    mut pending: ResMut<PendingBoundary>,
    mut areas: ResMut<Areas>,
    divisions: Res<Divisions>,
    partitions: Res<Partitions>,
    mut grid: ResMut<ZoneGrid>,
    mut undo_stack: ResMut<UndoStack>,
    suit: Option<Res<crate::suitability::Suitability>>,
    deposits: Res<Deposits>,
    mut status: ResMut<Status>,
) {
    if keys.just_pressed(KeyCode::Escape) {
        pending.pts.clear();
        pending.stamp = None;
        pending.wand = false;
        return;
    }
    if keys.just_pressed(KeyCode::Enter) && pending.pts.len() >= 3 {
        let poly = std::mem::take(&mut pending.pts);
        match tool.0 {
            Tool::Area => {
                if let Some(active) = areas.active {
                    let overridden =
                        keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
                    commit_boundary(
                        poly,
                        active,
                        &mut areas,
                        &mut grid,
                        suit.as_deref(),
                        &deposits,
                        overridden,
                        &mut undo_stack,
                        &mut status,
                    );
                }
            }
            Tool::Division => {
                if let Some(a) = divisions.active {
                    let name = divisions.list[a].name.clone();
                    commit_political_boundary(
                        poly,
                        PoliticalTarget::Division((a + 1) as u16),
                        &name,
                        &mut grid,
                        &mut undo_stack,
                        &mut status,
                    );
                }
            }
            Tool::Partition => {
                if let Some(a) = partitions.active {
                    let name = partitions.list[a].name.clone();
                    commit_political_boundary(
                        poly,
                        PoliticalTarget::Partition((a + 1) as u16),
                        &name,
                        &mut grid,
                        &mut undo_stack,
                        &mut status,
                    );
                }
            }
            _ => {}
        }
    }
}

/// Ink preview of the boundary being drawn: lines between placed vertices,
/// a live segment to the cursor, and a closing hint back to the start.
fn draw_boundary_preview(
    pending: Res<PendingBoundary>,
    grid: Res<ZoneGrid>,
    tool: Res<PaintTool>,
    snap: Res<SnapMode>,
    net: Res<RoadNetwork>,
    windows: Query<&Window, With<PrimaryWindow>>,
    cam_q: Query<(&Camera, &GlobalTransform), With<StrategyCamera>>,
    mut gizmos: Gizmos,
) {
    if !grid.ready {
        return;
    }
    let lift = |p: Vec2| Vec3::new(p.x, terrain_height_at(&grid, p.x, p.y) + 0.12, p.y);
    // ROAD ghost: while the stroke is being dragged, show its smoothed path so
    // you see the road before releasing (roads commit on release, not Enter).
    if matches!(tool.0, Tool::Road | Tool::Rail) && net.stroke.len() >= 2 {
        let sm = chaikin(&net.stroke, 2);
        let road_ink = Color::srgb(0.95, 0.82, 0.30);
        for w in sm.windows(2) {
            gizmos.line(lift(w[0]) + Vec3::Y * 0.05, lift(w[1]) + Vec3::Y * 0.05, road_ink);
        }
    }
    let is_poly = matches!(tool.0, Tool::Area | Tool::Division | Tool::Partition);
    // Below is the polygon preview; run even with no vertices so the pin marker
    // shows where the FIRST click lands (a polygon tool must be active).
    if pending.pts.is_empty() && !is_poly {
        return;
    }
    let ink = Color::srgb(0.16, 0.22, 0.35);
    for w in pending.pts.windows(2) {
        gizmos.line(lift(w[0]), lift(w[1]), ink);
    }
    let cursor = cam_q
        .single()
        .ok()
        .and_then(|(camera, gtf)| cursor_terrain_point(&grid, &windows, camera, gtf));
    if let Some(cp) = cursor {
        let raw = Vec2::new(cp.x, cp.z);
        // Preview the SAME pin the click will place: snapped to the frontier
        // when the magnet is on and a border is in needle range.
        let snapped = (snap.0 && is_poly)
            .then(|| snap_to_frontier(&grid, raw, tool.0))
            .flatten();
        let q = snapped.unwrap_or(raw);
        if let Some(last) = pending.pts.last() {
            gizmos.line(lift(*last), lift(q), ink.with_alpha(0.6));
            if pending.pts.len() >= 3 {
                gizmos.line(lift(q), lift(pending.pts[0]), ink.with_alpha(0.25));
            }
        }
        // The "pin point": a bright needle + crosshair exactly on the
        // frontier the vertex will clavar to (nothing when free-drawing).
        if let Some(sp) = snapped {
            let pin = Color::srgb(1.0, 0.82, 0.15);
            let s = 0.22;
            gizmos.line(lift(sp + Vec2::new(-s, 0.0)), lift(sp + Vec2::new(s, 0.0)), pin);
            gizmos.line(lift(sp + Vec2::new(0.0, -s)), lift(sp + Vec2::new(0.0, s)), pin);
            let base = lift(sp);
            gizmos.line(base, base + Vec3::Y * 0.6, pin);
        }
    }
    for p in &pending.pts {
        let c = lift(*p);
        gizmos.line(c - Vec3::Y * 0.06, c + Vec3::Y * 0.2, ink);
    }
}

/// M0.5: recompute the ghost preview of the OPEN polygon's actual claim.
/// For AREAS the live cursor is appended as a provisional closing vertex, so
/// the fill forms as you move — you SEE the claim before pressing Enter. A
/// signature (vertices + target + quantized cursor) gates the work; divisions/
/// partitions stay per-vertex (their claims are huge — no per-move recompute).
#[allow(clippy::too_many_arguments)]
fn update_boundary_preview(
    pending: Res<PendingBoundary>,
    tool: Res<PaintTool>,
    areas: Res<Areas>,
    divisions: Res<Divisions>,
    partitions: Res<Partitions>,
    keys: Res<ButtonInput<KeyCode>>,
    suit: Option<Res<crate::suitability::Suitability>>,
    deposits: Res<Deposits>,
    windows: Query<&Window, With<PrimaryWindow>>,
    cam_q: Query<(&Camera, &GlobalTransform), With<StrategyCamera>>,
    mut grid: ResMut<ZoneGrid>,
    mut preview: ResMut<BoundaryPreview>,
    flow: Res<crate::economy::FlowState>,
    market: Res<crate::market::WorldMarket>,
    mut status: ResMut<Status>,
    mut sig: Local<u64>,
) {
    use std::hash::{Hash, Hasher};
    if !grid.ready {
        return;
    }
    let overridden = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    // AREA live ghost: the cursor is a provisional closing vertex so the fill
    // tracks the mouse. Quantized to ~0.25 km so it recomputes per cell, not
    // per pixel. Only for Tool::Area (small bbox) — never div/partition.
    let cursor = (tool.0 == Tool::Area)
        .then(|| {
            cam_q
                .single()
                .ok()
                .and_then(|(cam, gtf)| cursor_terrain_point(&grid, &windows, cam, gtf))
                .map(|p| Vec2::new(p.x, p.z))
        })
        .flatten();
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for p in &pending.pts {
        p.x.to_bits().hash(&mut h);
        p.y.to_bits().hash(&mut h);
    }
    if let Some(cur) = cursor {
        ((cur.x / CELL) as i32).hash(&mut h);
        ((cur.y / CELL) as i32).hash(&mut h);
    }
    std::mem::discriminant(&tool.0).hash(&mut h);
    areas.active.hash(&mut h);
    partitions.active.hash(&mut h);
    divisions.active.hash(&mut h);
    overridden.hash(&mut h);
    let s = h.finish();
    if s == *sig {
        return;
    }
    *sig = s;
    let had = !preview.claim.is_empty() || !preview.overwrite.is_empty();
    preview.claim.clear();
    preview.overwrite.clear();
    // The effective polygon: for areas, placed vertices + the cursor (so 2
    // placed + cursor already previews a triangle before the 3rd click).
    let mut eff = pending.pts.clone();
    if let Some(cur) = cursor {
        if eff.len() >= 2 && eff.last().map_or(true, |l| l.distance(cur) > 0.05) {
            eff.push(cur);
        }
    }
    let poly = &eff;
    if poly.len() >= 3 {
        let (mut min, mut max) = (poly[0], poly[0]);
        for p in poly {
            min = min.min(*p);
            max = max.max(*p);
        }
        let c0 = (((min.x - X0) / CELL).floor().max(0.0)) as usize;
        let r0 = (((min.y - Z0) / CELL).floor().max(0.0)) as usize;
        let c1 = ((((max.x - X0) / CELL).ceil()) as usize).min(COLS - 1);
        let r1 = ((((max.y - Z0) / CELL).ceil()) as usize).min(ROWS - 1);
        let inside = |c: usize, r: usize| {
            point_in_poly(
                Vec2::new(X0 + (c as f32 + 0.5) * CELL, Z0 + (r as f32 + 0.5) * CELL),
                poly,
            )
        };
        match tool.0 {
            Tool::Area => {
                if let Some(active) = areas.active {
                    let def = &areas.list[active];
                    let (kind, exploit) = (def.kind, def.exploit);
                    let id = (active + 1) as u16;
                    preview.color = def.color;
                    for r in r0..=r1 {
                        for c in c0..=c1 {
                            if !inside(c, r) {
                                continue;
                            }
                            let i = r * grid.cols + c;
                            // Occupied ground (another area / a road) clips
                            // out of the claim — show it red so the clip is
                            // never a surprise. Own cells just skip.
                            if (grid.area[i] != 0 && grid.area[i] != id)
                                || grid.zones[i] == Zone::Road
                            {
                                preview.overwrite.push(i);
                            } else if grid.area[i] == 0
                                && carve_claims_cell(
                                    &grid,
                                    suit.as_deref(),
                                    &deposits,
                                    kind,
                                    exploit,
                                    c,
                                    r,
                                    overridden,
                                )
                            {
                                preview.claim.push(i);
                            }
                        }
                    }
                }
            }
            Tool::Division => {
                if let Some(a) = divisions.active {
                    preview.color = divisions.list[a].color;
                    let id = (a + 1) as u16;
                    for r in r0..=r1 {
                        for c in c0..=c1 {
                            let i = r * grid.cols + c;
                            if inside(c, r) && !grid.water[i] && grid.division[i] != id {
                                preview.claim.push(i);
                            }
                        }
                    }
                }
            }
            Tool::Partition => {
                if let Some(a) = partitions.active {
                    preview.color = partitions.list[a].color;
                    let id = (a + 1) as u16;
                    // Frontier clip, same MAJORITY anchor as the commit (a
                    // snapped first vertex can sit on the wrong division).
                    let mut div_votes: std::collections::HashMap<u16, usize> = Default::default();
                    for r in r0..=r1 {
                        for c in c0..=c1 {
                            let i = r * grid.cols + c;
                            if inside(c, r) && !grid.water[i] {
                                let d = grid.division[i];
                                if d != 0 {
                                    *div_votes.entry(d).or_insert(0) += 1;
                                }
                            }
                        }
                    }
                    let anchor = div_votes
                        .iter()
                        .max_by_key(|(_, n)| **n)
                        .map(|(d, _)| *d)
                        .unwrap_or(0);
                    for r in r0..=r1 {
                        for c in c0..=c1 {
                            let i = r * grid.cols + c;
                            if inside(c, r)
                                && !grid.water[i]
                                && grid.partition[i] != id
                                && (anchor == 0 || grid.division[i] == anchor)
                            {
                                preview.claim.push(i);
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
    // M8: carve-time profit projection — the warn half of "the game never
    // says no". While an area polygon is open, the status line prices the
    // CURRENT claim: tons at today's world price minus the B2 wage bill,
    // plus the development capital, quota-aware. Recomputes only when the
    // claim does (the signature guard above).
    if tool.0 == Tool::Area && !preview.claim.is_empty() {
        if let Some(def) = areas.active.and_then(|a| areas.list.get(a)) {
            let n = preview.claim.len();
            let dev = n as f64 * crate::economy::DEV_COST_PER_CELL;
            let dev_s = crate::economy::fmt_money(dev);
            let msg = match (def.kind, def.exploit) {
                (AreaKind::Economica, Some(e)) => {
                    let tons: f32 = preview
                        .claim
                        .iter()
                        .map(|&i| {
                            suit.as_deref()
                                .map(|s| s.score(i % grid.cols, i / grid.cols, e.score()))
                                .unwrap_or(1.0)
                        })
                        .sum();
                    let mi = crate::market::Good::from_exploit(e).idx();
                    let quota_rem =
                        (market.export_caps()[mi] - flow.market_sold[mi]).max(0.0);
                    let sellable = tons.min(quota_rem);
                    let venta =
                        sellable as f64 * market.sell(crate::market::Good::from_exploit(e));
                    let salarios =
                        n as f64 * crate::economy::JOBS_ECONOMICA as f64 * crate::market::WAGE_DAY;
                    let bal = venta - salarios;
                    let mut m = format!(
                        "Proyectado {}: {} celdas, {:.0} t/dia -> {}/dia (venta {} - salarios {}; desarrollo {})",
                        e.label(),
                        n,
                        tons,
                        crate::economy::fmt_money(bal),
                        crate::economy::fmt_money(venta),
                        crate::economy::fmt_money(salarios),
                        dev_s
                    );
                    if sellable < tons - 0.5 {
                        m.push_str(&format!(
                            " — CUPO: solo {:.0} t con comprador",
                            sellable
                        ));
                    }
                    m
                }
                (AreaKind::Urbana, _) => format!(
                    "Proyectado: {} celdas — casas para {:.0} (desarrollo {}; se llenan con migracion)",
                    n,
                    n as f32 * crate::economy::POP_PER_CELL,
                    dev_s
                ),
                (AreaKind::Puerto, _) => format!(
                    "Proyectado: {} celdas de muelle (desarrollo {}; capacidad {:.0} t/dia al operar)",
                    n,
                    dev_s,
                    crate::economy::PORT_CAP_BASE
                ),
                _ => String::new(),
            };
            if !msg.is_empty() {
                status.0 = msg; // live pricing, no terminal spam (M1 pattern)
            }
        }
    }
    if had || !preview.claim.is_empty() || !preview.overwrite.is_empty() {
        grid.dirty = true;
    }
}

/// Height of the displaced terrain at a world position (0 outside the region /
/// over open sea — matches the vertex shader, which clamps sea floor to 0).
pub(crate) fn terrain_height_at(grid: &ZoneGrid, x: f32, z: f32) -> f32 {
    match grid.cell_at_world(x, z) {
        Some((c, r)) => grid.terrain_y[r * grid.cols + c],
        None => 0.0,
    }
}

/// Cursor ray intersected with the DISPLACED terrain, not the y=0 plane.
/// With relief exaggeration a flat-plane pick misses by kilometres at tilted
/// camera angles; this marches the ray against the CPU heightfield and
/// bisects the crossing, so you paint the cell you are actually pointing at.
pub(crate) fn cursor_terrain_point(
    grid: &ZoneGrid,
    windows: &Query<&Window, With<PrimaryWindow>>,
    camera: &Camera,
    gtf: &GlobalTransform,
) -> Option<Vec3> {
    let window = windows.iter().next()?;
    let cursor = window.cursor_position()?;
    let ray = camera.viewport_to_world(gtf, cursor).ok()?;
    let origin = ray.origin;
    let dir = *ray.direction;
    if dir.y >= -1e-4 {
        return None;
    }
    // The ground plane (y=0) is the far bound: terrain_y is always >= 0.
    let t_ground = -origin.y / dir.y;
    let steps = 256;
    let mut t_prev = 0.0f32;
    for i in 1..=steps {
        let t = t_ground * (i as f32) / (steps as f32);
        let p = origin + dir * t;
        if p.y <= terrain_height_at(grid, p.x, p.z) {
            let (mut lo, mut hi) = (t_prev, t);
            for _ in 0..12 {
                let m = 0.5 * (lo + hi);
                let pm = origin + dir * m;
                if pm.y <= terrain_height_at(grid, pm.x, pm.z) {
                    hi = m;
                } else {
                    lo = m;
                }
            }
            return Some(origin + dir * (0.5 * (lo + hi)));
        }
        t_prev = t;
    }
    Some(origin + dir * t_ground)
}

#[allow(clippy::too_many_arguments)]
fn paint_zones(
    buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    cam_q: Query<(&Camera, &GlobalTransform), With<StrategyCamera>>,
    ctx: (
        ResMut<PaintTool>,
        Res<BrushSize>,
        ResMut<Divisions>,
        Res<MouseCamState>,
        Res<Deposits>,
    ),
    suit: Option<Res<crate::suitability::Suitability>>,
    snap: Res<SnapMode>,
    mut grid: ResMut<ZoneGrid>,
    mut net: ResMut<RoadNetwork>,
    mut areas: ResMut<Areas>,
    mut partitions: ResMut<Partitions>,
    mut drag: ResMut<DragUndo>,
    mut undo_stack: ResMut<UndoStack>,
    mut pending: ResMut<PendingBoundary>,
    ui_interactions: Query<&Interaction>,
    mut status: ResMut<Status>,
) {
    let (mut tool, brush, mut divisions, cam_state, deposits) = ctx;
    if !grid.ready {
        return;
    }
    let left = buttons.pressed(MouseButton::Left);
    // RMB-drag rotates the camera (camera.rs); only a clean right CLICK
    // (released with <4px of travel) is the contextual erase.
    let right_click = buttons.just_released(MouseButton::Right) && cam_state.rmb_drag_px < 4.0;
    if !left && !right_click {
        return;
    }
    // Don't paint the map through the toolbar.
    if ui_interactions.iter().any(|i| *i != Interaction::None) {
        return;
    }
    let Ok((camera, gtf)) = cam_q.single() else {
        return;
    };
    let Some(p) = cursor_terrain_point(&grid, &windows, camera, gtf) else {
        return;
    };
    let Some((c, r)) = grid.cell_at_world(p.x, p.z) else {
        return;
    };

    // M0.5 UNIVERSAL PICK: Alt+clic makes the object under the cursor the
    // active paint target — the map IS the list, swatch rows are gone.
    // Tool-aware: the political tools pick their own layer (you can grab
    // the division UNDER a city); otherwise the most specific thing wins
    // (area > particion > division) and the tool follows the pick.
    let alt = keys.pressed(KeyCode::AltLeft) || keys.pressed(KeyCode::AltRight);
    if alt {
        if buttons.just_pressed(MouseButton::Left) {
            let i = grid.idx(c, r);
            let (aid, pid, did) = (grid.area[i], grid.partition[i], grid.division[i]);
            enum Pick {
                Area(u16),
                Part(u16),
                Div(u16),
            }
            let pick = match tool.0 {
                Tool::Division => (did > 0).then_some(Pick::Div(did)),
                Tool::Partition => (pid > 0).then_some(Pick::Part(pid)),
                _ => {
                    if aid > 0 {
                        Some(Pick::Area(aid))
                    } else if pid > 0 {
                        Some(Pick::Part(pid))
                    } else if did > 0 {
                        Some(Pick::Div(did))
                    } else {
                        None
                    }
                }
            };
            match pick {
                Some(Pick::Area(id)) => {
                    areas.active = Some(id as usize - 1);
                    partitions.active = None;
                    if tool.0 != Tool::Area {
                        pending.pts.clear();
                        tool.0 = Tool::Area;
                    }
                    say(
                        &mut status,
                        format!(
                            "Objetivo: {} (area) — dibuja un poligono que la toque para AMPLIARLA",
                            areas.list[id as usize - 1].name
                        ),
                    );
                }
                Some(Pick::Part(id)) => {
                    partitions.active = Some(id as usize - 1);
                    areas.active = None;
                    if tool.0 != Tool::Partition {
                        pending.pts.clear();
                        tool.0 = Tool::Partition;
                    }
                    say(
                        &mut status,
                        format!(
                            "Objetivo: {} (particion)",
                            partitions.list[id as usize - 1].name
                        ),
                    );
                }
                Some(Pick::Div(id)) => {
                    divisions.active = Some(id as usize - 1);
                    if tool.0 != Tool::Division {
                        pending.pts.clear();
                        tool.0 = Tool::Division;
                    }
                    say(
                        &mut status,
                        format!(
                            "Objetivo: {} (division)",
                            divisions.list[id as usize - 1].name
                        ),
                    );
                }
                None => say(&mut status, "Nada que escoger ahi"),
            }
        }
        return; // Alt reserves the click for picking, never painting
    }

    // Contextual erase: area/erase tools clear the cell, division tool
    // un-assigns. Erasing over a road removes the WHOLE stroke (roads are
    // vector objects). Single-cell and immediately undoable.
    if right_click {
        // Boundary in progress: right-click removes the last vertex (the
        // polygon verb is shared by areas AND the political layers).
        if matches!(tool.0, Tool::Area | Tool::Division | Tool::Partition)
            && !pending.pts.is_empty()
        {
            pending.pts.pop();
            return;
        }
        match tool.0 {
            Tool::Select => {}
            Tool::Division => {
                let i = grid.idx(c, r);
                let rec = cell_record(&grid, i);
                grid.paint_division(c, r, 0);
                if grid.division[i] != rec.3 {
                    undo_stack.0.push(UndoAction::Cells(vec![rec]));
                }
            }
            Tool::Partition => {
                let i = grid.idx(c, r);
                let rec = cell_record(&grid, i);
                grid.paint_partition(c, r, 0);
                if grid.partition[i] != rec.4 {
                    undo_stack.0.push(UndoAction::Cells(vec![rec]));
                }
            }
            _ => {
                let i = grid.idx(c, r);
                if grid.zones[i] == Zone::Road {
                    let hit = Vec2::new(p.x, p.z);
                    let near_hit = |path: &Vec<Vec2>| {
                        path.windows(2).any(|s| {
                            let ab = s[1] - s[0];
                            let t = ((hit - s[0]).dot(ab) / ab.length_squared().max(1e-6))
                                .clamp(0.0, 1.0);
                            (hit - (s[0] + ab * t)).length() < 0.4
                        })
                    };
                    let mut removed: Vec<Vec<Vec2>> = Vec::new();
                    let mut k = 0;
                    while k < net.paths.len() {
                        if near_hit(&net.paths[k]) {
                            removed.push(net.paths.remove(k));
                            net.classes.remove(k);
                            net.rebuild = true;
                        } else {
                            k += 1;
                        }
                    }
                    for path in &removed {
                        for w in path.windows(2) {
                            let seg = w[1] - w[0];
                            let steps = (seg.length() / 0.1).ceil().max(1.0) as usize;
                            for k in 0..=steps {
                                let q = w[0] + seg * (k as f32 / steps as f32);
                                if let Some((cc, rr)) = grid.cell_at_world(q.x, q.y) {
                                    let ii = grid.idx(cc, rr);
                                    grid.unmark_road(ii, &areas);
                                }
                            }
                        }
                    }
                    if !removed.is_empty() {
                        net.dirty = true;
                        grid.dirty = true;
                    }
                } else {
                    let rec = cell_record(&grid, i);
                    grid.erase_cell(c, r);
                    if grid.zones[i] != rec.2 || grid.area[i] != rec.1 {
                        undo_stack.0.push(UndoAction::Cells(vec![rec]));
                    }
                }
            }
        }
        return;
    }

    // Held Shift = deliberate placement against the anchored-kind rules.
    let overridden = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);

    match tool.0 {
        Tool::Division | Tool::Partition => {
            // POLITICAL polygon carving (2026-07-17): same vertex-placement
            // verb as areas — click vertices, close on the 1st (or Enter).
            // Everything inside repaints; coast and frontiers clip alone.
            if !buttons.just_pressed(MouseButton::Left) {
                return;
            }
            let q = Vec2::new(p.x, p.z);
            let target = match tool.0 {
                Tool::Division => match divisions.active {
                    Some(a) => (PoliticalTarget::Division((a + 1) as u16), divisions.list[a].name.clone()),
                    None => {
                        println!("[URBAN] Crea o elige una división primero (+ Division)");
                        return;
                    }
                },
                _ => match partitions.active {
                    Some(a) => (PoliticalTarget::Partition((a + 1) as u16), partitions.list[a].name.clone()),
                    None => {
                        println!("[URBAN] Crea o elige una partición primero (+ Particion)");
                        return;
                    }
                },
            };
            if pending.pts.len() >= 3 && q.distance(pending.pts[0]) < 0.6 {
                let poly = std::mem::take(&mut pending.pts);
                commit_political_boundary(poly, target.0, &target.1, &mut grid, &mut undo_stack, &mut status);
            } else {
                // Pin the vertex to the exact frontier when the magnet is on.
                let v = if snap.0 {
                    snap_to_frontier(&grid, q, tool.0).unwrap_or(q)
                } else {
                    q
                };
                if pending.pts.last().map_or(true, |l| l.distance(v) > 0.1) {
                    pending.pts.push(v);
                }
            }
        }
        Tool::Road | Tool::Rail => {
            // Roads are STROKES: record the drag; finish_road_stroke smooths,
            // stamps the distance field and marks sim cells on release.
            let q = Vec2::new(p.x, p.z);
            if net.stroke.last().map_or(true, |l| l.distance(q) > 0.12) {
                net.stroke.push(q);
            }
        }
        Tool::Area => {
            // 2b: boundary carving — clicks place vertices, not paint.
            if !buttons.just_pressed(MouseButton::Left) {
                return;
            }
            let Some(active) = areas.active else {
                println!("[URBAN] Crea un área primero (+ Ciudad/Economica/...)");
                return;
            };
            // M0.5 wand: propose the boundary of the connected qualifying
            // region under the click — the ghost preview shows the claim,
            // Enter/cerrar accepts, Esc cancels, right-click adjusts.
            if pending.wand {
                pending.wand = false;
                let def = &areas.list[active];
                if def.kind == AreaKind::Urbana {
                    say(
                        &mut status,
                        "La varita sirve para Economica (cultivo) y Puerto — Urbana se dibuja a mano",
                    );
                    return;
                }
                match wand_propose(&grid, suit.as_deref(), &deposits, def.kind, def.exploit, c, r) {
                    Ok(poly) => {
                        pending.pts = poly;
                        say(
                            &mut status,
                            format!(
                                "Varita: limite propuesto para {} — Enter acepta, Esc cancela, clic derecho ajusta",
                                def.name
                            ),
                        );
                    }
                    Err(msg) => say(&mut status, msg),
                }
                return;
            }
            let q = Vec2::new(p.x, p.z);
            if let Some(shape) = pending.stamp.take() {
                let poly = stamp_polygon(shape, q, brush.0 as f32); // brush = km radius
                commit_boundary(
                    poly,
                    active,
                    &mut areas,
                    &mut grid,
                    suit.as_deref(),
                    &deposits,
                    overridden,
                    &mut undo_stack,
                    &mut status,
                );
            } else if pending.pts.len() >= 3 && q.distance(pending.pts[0]) < 0.6 {
                // Click on the first vertex closes the boundary.
                let poly = std::mem::take(&mut pending.pts);
                commit_boundary(
                    poly,
                    active,
                    &mut areas,
                    &mut grid,
                    suit.as_deref(),
                    &deposits,
                    overridden,
                    &mut undo_stack,
                    &mut status,
                );
            } else {
                // Pin the vertex to the exact frontier when the magnet is on.
                let v = if snap.0 {
                    snap_to_frontier(&grid, q, tool.0).unwrap_or(q)
                } else {
                    q
                };
                if pending.pts.last().map_or(true, |l| l.distance(v) > 0.1) {
                    pending.pts.push(v);
                }
            }
        }
        Tool::Select => {
            if buttons.just_pressed(MouseButton::Left) {
                let i0 = grid.idx(c, r);
                let id = grid.area[i0];
                if id > 0 {
                    areas.active = Some(id as usize - 1);
                    partitions.active = None; // one highlight at a time
                    // Rich click feedback: what is it, how big, how developed.
                    let (mut total, mut dev) = (0usize, 0usize);
                    for i in 0..grid.area.len() {
                        if grid.area[i] == id {
                            total += 1;
                            if grid.developed[i] {
                                dev += 1;
                            }
                        }
                    }
                    let a = &areas.list[id as usize - 1];
                    let extra = match a.exploit {
                        Some(e) => format!(" [{}]", e.label()),
                        None => String::new(),
                    };
                    let part = match a.partition_id {
                        0 => String::new(),
                        p => partitions
                            .list
                            .get(p as usize - 1)
                            .map(|d| format!(" en {}", d.name))
                            .unwrap_or_default(),
                    };
                    say(
                        &mut status,
                        format!(
                            "Seleccionada: {} ({:?}{}){} - {} celdas, {:.0}% desarrollada, {}",
                            a.name,
                            a.kind,
                            extra,
                            part,
                            total,
                            100.0 * dev as f32 / total.max(1) as f32,
                            if a.connected { "conectada" } else { "SIN conexion" }
                        ),
                    );
                } else if grid.partition[i0] > 0 {
                    // Bare partition land: select the POLITICAL unit.
                    let pid = grid.partition[i0];
                    areas.active = None;
                    partitions.active = Some(pid as usize - 1);
                    let total = grid.partition.iter().filter(|p| **p == pid).count();
                    let nareas = areas
                        .list
                        .iter()
                        .filter(|a| a.partition_id == pid)
                        .count();
                    let p = &partitions.list[pid as usize - 1];
                    say(
                        &mut status,
                        format!(
                            "Particion: {} ({}) - {} celdas ({:.0} km2), {} areas dentro",
                            p.name,
                            p.kind.label(),
                            total,
                            total as f32 * CELL * CELL,
                            nareas
                        ),
                    );
                } else {
                    areas.active = None;
                    partitions.active = None;
                    say(&mut status, "Nada que seleccionar ahi (terreno sin area ni particion)");
                }
            }
        }
        Tool::Erase => {
            for (dc, dr) in brush_offsets(brush.0) {
                let (nc, nr) = (c as i32 + dc, r as i32 + dr);
                if nc < 0 || nr < 0 || nc >= grid.cols as i32 || nr >= grid.rows as i32 {
                    continue;
                }
                let (nc, nr) = (nc as usize, nr as usize);
                drag.record(&grid, grid.idx(nc, nr));
                grid.erase_cell(nc, nr);
            }
        }
    }
}

/// On release of a Division/Erase drag: push the whole drag as ONE undo
/// action. (Area carving commits its own action in commit_boundary — a
/// polygon fill has no gaps, so the old brush auto-tidy retired with it.)
fn finish_paint_stroke(
    buttons: Res<ButtonInput<MouseButton>>,
    mut drag: ResMut<DragUndo>,
    mut undo_stack: ResMut<UndoStack>,
) {
    if !buttons.just_released(MouseButton::Left) {
        return;
    }
    if !drag.cells.is_empty() {
        undo_stack.0.push(UndoAction::Cells(std::mem::take(&mut drag.cells)));
        if undo_stack.0.len() > 32 {
            undo_stack.0.remove(0);
        }
    }
    drag.seen.clear();
}

/// Ctrl+Z: undo the last paint drag or road stroke.
fn undo(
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


/// PPV_DEMO=1 (2b): exercise the convertible-space loop on the REAL start
/// state — carve a star city on Cárdenas farmland, connect it with a stroke,
/// develop the neighbouring campo as cane. Growth then fills the star over
/// the next ticks if the chain works.
#[allow(clippy::too_many_arguments)]
fn demo_paint(
    mut grid: ResMut<ZoneGrid>,
    mut net: ResMut<RoadNetwork>,
    mut done: Local<bool>,
    mut areas: ResMut<Areas>,
    mut partitions: ResMut<Partitions>,
    mut divisions: ResMut<Divisions>,
    mut undo_stack: ResMut<UndoStack>,
    suit: Option<Res<crate::suitability::Suitability>>,
    deposits: Res<Deposits>,
    startstate: Res<crate::startstate::StartState>,
    mut pending: ResMut<PendingBoundary>,
    mut tool: ResMut<PaintTool>,
    mut treasury: ResMut<crate::economy::Treasury>,
    mut status: ResMut<Status>,
) {
    if *done || !grid.ready || std::env::var("PPV_DEMO").is_err() {
        return;
    }
    if !startstate.loaded {
        println!("[URBAN] DEMO 2b necesita el start state (tools/10)");
        *done = true;
        return;
    }
    // The demo carves onto suitability-gated farmland: wait for the layer.
    if suit.is_none() {
        return;
    }
    *done = true;

    // 1. Carve a star-boundary Urbana on the plain SW of Cárdenas. A NEW
    //    area: with the start state loaded, select-latest-of-kind would grab
    //    a real town instead.
    let centre = Vec2::new(-9034.0, -2566.0);
    let ciudad = areas.create(AreaKind::Urbana);
    commit_boundary(
        stamp_polygon(StampShape::Estrella, centre, 3.0),
        ciudad,
        &mut areas,
        &mut grid,
        suit.as_deref(),
        &deposits,
        false,
        &mut undo_stack,
        &mut status,
    );

    // 2. Connect it to Cárdenas with a stroke (endpoints magnet-snap; the
    //    clip rule plugs it into both areas instead of crossing them).
    let added = finalize_road(
        &[
            centre + Vec2::new(0.3, -0.4),
            Vec2::new(-9028.0, -2562.5),
            Vec2::new(-9022.6, -2560.2),
        ],
        &mut net,
        &mut grid,
        &areas,
        false,
    );
    if added > 0 {
        // Demo roads are state setup, not spending — cost 0.
        undo_stack.0.push(UndoAction::Roads { count: added, cost: 0.0 });
    }

    // 3. Political polygon verb (2026-07-17): carve a NEW Municipio by
    //    closed boundary straddling the coast — water clips it alone, and
    //    the cells repaint from their old municipio (repartition, 08).
    let pidx = partitions.create(PartitionKind::Municipio, "Municipio Nuevo".into());
    commit_political_boundary(
        stamp_polygon(StampShape::Cuadrado, Vec2::new(-9042.0, -2560.0), 4.0),
        PoliticalTarget::Partition((pidx + 1) as u16),
        "Municipio Nuevo",
        &mut grid,
        &mut undo_stack,
        &mut status,
    );
    partitions.active = None;

    // 3b. M0.5 follow-up smoke test: carve a NEW DIVISION over the Varadero
    //     peninsula — flipped cells must DROP straddling municipios (the
    //     hierarchy rule) and thin coastal slivers absorb into the claim.
    let didx = divisions.list.len();
    divisions.list.push(DivisionDef {
        name: "Peninsula Demo".into(),
        color: division_color(didx),
    });
    commit_political_boundary(
        stamp_polygon(StampShape::Cuadrado, Vec2::new(-9025.0, -2569.0), 6.0),
        PoliticalTarget::Division((didx + 1) as u16),
        "Peninsula Demo",
        &mut grid,
        &mut undo_stack,
        &mut status,
    );
    divisions.active = None;

    // 3c. M0.5 BUG REPRO (2026-07-17, Toni): carve a test division inland,
    //     then a partition straddling its border whose FIRST vertex is on the
    //     OTHER side (exactly what a snapped vertex does). Majority-vote anchor
    //     must keep the partition in the division it was mostly drawn in, not
    //     spill across into the neighbour ("looks like Matanzas" bug).
    let da = divisions.list.len();
    divisions.list.push(DivisionDef {
        name: "DivPrueba".into(),
        color: division_color(da),
    });
    commit_political_boundary(
        stamp_polygon(StampShape::Cuadrado, Vec2::new(-9085.0, -2558.0), 5.0),
        PoliticalTarget::Division((da + 1) as u16),
        "DivPrueba",
        &mut grid,
        &mut undo_stack,
        &mut status,
    );
    let dprueba = (da + 1) as u16;
    let ptest = partitions.create(PartitionKind::Municipio, "ParticionPrueba".into());
    let ptid = (ptest + 1) as u16;
    commit_political_boundary(
        vec![
            Vec2::new(-9078.0, -2558.0), // FIRST vertex in the neighbour division
            Vec2::new(-9088.0, -2562.0),
            Vec2::new(-9088.0, -2554.0),
            Vec2::new(-9082.0, -2554.0),
            Vec2::new(-9082.0, -2562.0),
        ],
        PoliticalTarget::Partition(ptid),
        "ParticionPrueba",
        &mut grid,
        &mut undo_stack,
        &mut status,
    );
    partitions.active = None;
    let (mut in_div, mut spill) = (0usize, 0usize);
    for i in 0..grid.partition.len() {
        if grid.partition[i] == ptid {
            if grid.division[i] == dprueba {
                in_div += 1;
            } else {
                spill += 1;
            }
        }
    }
    println!(
        "[URBAN] DEMO repro anclaje: {} celdas en DivPrueba, {} derramadas fuera (debe ser 0)",
        in_div, spill
    );
    // Global invariant (director/08): no partition may span two REAL
    // divisions (division 0 = unassigned no-man's-land doesn't count — a
    // coastal municipio legitimately owns un-divisioned cays).
    let mut part_divs: std::collections::HashMap<u16, std::collections::HashSet<u16>> =
        Default::default();
    if let Some((bc0, br0, bc1, br1)) = grid.active {
        for r in br0..=br1 {
            for c in bc0..=bc1 {
                let i = r * grid.cols + c;
                let (p, d) = (grid.partition[i], grid.division[i]);
                if p != 0 && d != 0 {
                    part_divs.entry(p).or_default().insert(d);
                }
            }
        }
    }
    let spanning = part_divs.values().filter(|ds| ds.len() > 1).count();
    println!(
        "[URBAN] DEMO invariante: {} particiones abarcan >1 division real (debe ser 0)",
        spanning
    );

    // 3d. M0.5 BORDER BUG REPRO (2026-07-17, Toni: "creating a new partition
    //     doesn't show the border between"): two ADJACENT partitions whose ids
    //     collide on the alpha id%8 band (8 apart) shared an INVISIBLE seam.
    //     The per-id RGB nudge (id_tint) must give them different colours so
    //     the pen draws it. Assert their stored paint colours differ.
    let adj_a = partitions.create(PartitionKind::Municipio, "AdyacenteA".into());
    commit_political_boundary(
        stamp_polygon(StampShape::Cuadrado, Vec2::new(-9103.0, -2556.0), 3.0),
        PoliticalTarget::Partition((adj_a + 1) as u16),
        "AdyacenteA",
        &mut grid,
        &mut undo_stack,
        &mut status,
    );
    for f in 0..7 {
        partitions.create(PartitionKind::Municipio, format!("relleno{f}"));
    }
    let adj_b = partitions.create(PartitionKind::Municipio, "AdyacenteB".into());
    commit_political_boundary(
        stamp_polygon(StampShape::Cuadrado, Vec2::new(-9097.0, -2556.0), 3.0),
        PoliticalTarget::Partition((adj_b + 1) as u16),
        "AdyacenteB",
        &mut grid,
        &mut undo_stack,
        &mut status,
    );
    partitions.active = None;
    let (ida, idb) = (adj_a + 1, adj_b + 1);
    let (ta, tb) = (id_tint(ida), id_tint(idb));
    let alpha_collide = ida % 8 == idb % 8;
    let rgb_dist = ((ta[0] - tb[0]).powi(2) + (ta[1] - tb[1]).powi(2) + (ta[2] - tb[2]).powi(2)).sqrt();
    println!(
        "[URBAN] DEMO repro borde: ids {} y {} (alpha colisiona: {}), distancia rgb {:.3} (>0.02 dibuja el borde: {})",
        ida, idb, alpha_collide, rgb_dist, rgb_dist > 0.02
    );

    // 3e. Puerto revamp (2026-07-17): a port is now a NORMAL area carved on a
    //     harbor zone, then grown like the rest. Carve a Puerto footprint over
    //     the Matanzas bay anchor (land within the harbor zone, no water) and
    //     confirm it took cells.
    if let Some(s) = suit.as_deref() {
        if let Some(bay) = s
            .anchors
            .iter()
            .find(|a| a.world.distance(Vec2::new(-9063.0, -2560.0)) < 15.0)
        {
            let puerto = areas.create(AreaKind::Puerto);
            commit_boundary(
                stamp_polygon(StampShape::Cuadrado, bay.world, 1.5),
                puerto,
                &mut areas,
                &mut grid,
                Some(s),
                &deposits,
                false,
                &mut undo_stack,
                &mut status,
            );
            let pid = (puerto + 1) as u16;
            let pcells = grid.area.iter().filter(|a| **a == pid).count();
            println!(
                "[URBAN] DEMO repro puerto: {} celdas de puerto delimitadas en la bahia (debe ser >0)",
                pcells
            );
        }
    }

    // 4. Director/08 loop: found an ECONÓMICA over bare campo-partition land
    //    beside the stroke and develop it as cane — only qualifying soil
    //    cells fill (per-cell gate), feeding the network -> the star grows.
    let eco_centre = Vec2::new(-9030.5, -2563.2);
    let eco = areas.create(AreaKind::Economica);
    commit_boundary(
        stamp_polygon(StampShape::Cuadrado, eco_centre, 2.0),
        eco,
        &mut areas,
        &mut grid,
        suit.as_deref(),
        &deposits,
        false,
        &mut undo_stack,
        &mut status,
    );
    develop_area(
        eco,
        Exploit::Cana,
        &mut areas,
        &mut grid,
        suit.as_deref(),
        &deposits,
        &mut treasury,
        &mut status,
    );
    // 5. M0.5 wand smoke test: find real forest near the demo scene, let the
    //    wand PROPOSE its boundary, commit it as a Madera económica — the
    //    whole flood -> contour-trace -> clip-to-qualifying chain in one go.
    if let Some(s) = suit.as_deref() {
        let mut seed = None;
        'find: for r in 128..288 {
            for c in 1760..2000 {
                if carve_claims_cell(
                    &grid,
                    Some(s),
                    &deposits,
                    AreaKind::Economica,
                    Some(Exploit::Madera),
                    c,
                    r,
                    false,
                ) {
                    seed = Some((c, r));
                    break 'find;
                }
            }
        }
        if let Some((c, r)) = seed {
            match wand_propose(&grid, Some(s), &deposits, AreaKind::Economica, Some(Exploit::Madera), c, r)
            {
                Ok(poly) => {
                    println!("[URBAN] DEMO varita: {} vertices propuestos", poly.len());
                    let mad = areas.create(AreaKind::Economica);
                    areas.list[mad].exploit = Some(Exploit::Madera);
                    areas.list[mad].color = Exploit::Madera.color();
                    commit_boundary(
                        poly,
                        mad,
                        &mut areas,
                        &mut grid,
                        suit.as_deref(),
                        &deposits,
                        false,
                        &mut undo_stack,
                        &mut status,
                    );
                }
                Err(e) => println!("[URBAN] DEMO varita fallo: {}", e),
            }
        } else {
            println!("[URBAN] DEMO varita: sin bosque apto en la ventana de prueba");
        }
    }
    // 6. M0.5 snap probe: find a real division frontier, drop a point 0.4 km
    //    off it and confirm snap_to_frontier pins it onto the exact interface.
    'probe: for r in 1..grid.rows - 1 {
        for c in 1..grid.cols - 1 {
            let i = r * grid.cols + c;
            if grid.water[i] || grid.division[i] == 0 {
                continue;
            }
            let j = i + 1;
            if grid.division[j] != 0 && grid.division[j] != grid.division[i] && !grid.water[j] {
                let edge_x = X0 + (c as f32 + 1.0) * CELL;
                let edge_z = Z0 + (r as f32 + 0.5) * CELL;
                let off = Vec2::new(edge_x - 0.4, edge_z + 0.1); // 0.4 km inside
                if let Some(sp) = snap_to_frontier(&grid, off, Tool::Division) {
                    println!(
                        "[URBAN] DEMO iman: punto ({:.2},{:.2}) -> clavado ({:.2},{:.2}), a {:.3} km de la frontera (borde x={:.2})",
                        off.x, off.y, sp.x, sp.y, (sp.x - edge_x).abs(), edge_x
                    );
                }
                break 'probe;
            }
        }
    }
    // 7. M9/M10/M11 DEMO: the chain, the ration and the ZEE.
    //    a) Cultivos field SW of the star city — the ration's local supply.
    let cult = areas.create(AreaKind::Economica);
    areas.list[cult].exploit = Some(Exploit::Cultivos);
    areas.list[cult].color = Exploit::Cultivos.color();
    areas.list[cult].name = format!("{} (Cultivos)", areas.list[cult].name);
    commit_boundary(
        stamp_polygon(StampShape::Cuadrado, centre + Vec2::new(-5.0, 3.0), 2.0),
        cult,
        &mut areas,
        &mut grid,
        suit.as_deref(),
        &deposits,
        false,
        &mut undo_stack,
        &mut status,
    );
    //    b) Central azucarero between the cane campo and Cárdenas — the
    //    two-leg decision made flesh (cana -> central -> puerto as Azucar).
    let central = areas.create(AreaKind::Economica);
    areas.list[central].exploit = Some(Exploit::Central);
    areas.list[central].color = Exploit::Central.color();
    areas.list[central].name = format!("{} (Central)", areas.list[central].name);
    commit_boundary(
        stamp_polygon(StampShape::Cuadrado, centre + Vec2::new(3.0, 1.5), 1.0),
        central,
        &mut areas,
        &mut grid,
        suit.as_deref(),
        &deposits,
        false,
        &mut undo_stack,
        &mut status,
    );
    //    c) Petroleo on the Varadero heavy-crude deposit + a Refineria
    //    beside it (import substitution: crudo -> the fuel reserve).
    let petro = areas.create(AreaKind::Economica);
    areas.list[petro].exploit = Some(Exploit::Petroleo);
    areas.list[petro].color = Exploit::Petroleo.color();
    areas.list[petro].name = format!("{} (Petroleo)", areas.list[petro].name);
    let crude = Vec2::new(-81.25 * 111.11, -23.15 * 111.11);
    commit_boundary(
        stamp_polygon(StampShape::Cuadrado, crude, 2.0),
        petro,
        &mut areas,
        &mut grid,
        suit.as_deref(),
        &deposits,
        false,
        &mut undo_stack,
        &mut status,
    );
    let refi = areas.create(AreaKind::Economica);
    areas.list[refi].exploit = Some(Exploit::Refineria);
    areas.list[refi].color = Exploit::Refineria.color();
    areas.list[refi].name = format!("{} (Refineria)", areas.list[refi].name);
    commit_boundary(
        stamp_polygon(StampShape::Cuadrado, crude + Vec2::new(-2.5, 1.5), 0.8),
        refi,
        &mut areas,
        &mut grid,
        suit.as_deref(),
        &deposits,
        false,
        &mut undo_stack,
        &mut status,
    );
    for (label, ai) in [("cultivos", cult), ("central", central), ("petroleo", petro), ("refineria", refi)] {
        let id = (ai + 1) as u16;
        let n = grid.area.iter().filter(|a| **a == id).count();
        println!("[URBAN] DEMO M9/M10 {}: {} celdas", label, n);
    }
    //    d) M11 probe: the partition under the star city becomes a Zona
    //    Especial — growth there should charge 60% and yield 115%.
    if let Some((pc, pr)) = grid.cell_at_world(centre.x, centre.y) {
        let pid = grid.partition[pr * grid.cols + pc];
        if let Some(pdef) = pid.checked_sub(1).and_then(|p| partitions.list.get_mut(p as usize)) {
            pdef.kind = PartitionKind::Especial;
            pdef.color = partition_color(PartitionKind::Especial);
            println!(
                "[URBAN] DEMO ZEE: particion '{}' ahora Especial (desarrollo -40%, produccion +15%)",
                pdef.name
            );
        }
    }
    println!("[URBAN] DEMO 08: estrella urbana + economica de caña sobre el campo");

    // PPV_GHOST: leave an uncommitted stroke/polygon so a screenshot shows
    // the ghost preview that appears BEFORE commit. =road shows the road drag
    // ghost; anything else shows the open-area claim fill.
    match std::env::var("PPV_GHOST").as_deref() {
        Ok("road") => {
            tool.0 = Tool::Road;
            net.stroke = vec![
                Vec2::new(-9082.0, -2554.0),
                Vec2::new(-9078.0, -2552.0),
                Vec2::new(-9074.0, -2553.0),
                Vec2::new(-9070.0, -2550.0),
                Vec2::new(-9066.0, -2551.0),
            ];
            println!("[URBAN] DEMO ghost: trazo de carretera sin soltar para captura");
        }
        Ok(_) => {
            let g = areas.create(AreaKind::Urbana);
            areas.active = Some(g);
            tool.0 = Tool::Area;
            pending.pts = vec![
                Vec2::new(-9082.0, -2556.0),
                Vec2::new(-9074.0, -2556.0),
                Vec2::new(-9074.0, -2549.0),
                Vec2::new(-9082.0, -2549.0),
            ];
            println!("[URBAN] DEMO ghost: poligono de area abierto (sin confirmar) para captura");
        }
        Err(_) => {}
    }

    // Debug: dump the area layer as PGM (area id * 60 for contrast).
    if let Ok(path) = std::env::var("PPV_DUMP_AREAS") {
        let mut buf = format!("P5\n{} {}\n255\n", grid.cols, grid.rows).into_bytes();
        buf.extend(grid.area.iter().map(|a| (*a as usize * 60).min(255) as u8));
        let _ = std::fs::write(&path, buf);
        println!("[URBAN] Area dump -> {}", path);
    }
}

// === SIM TICK: connectivity -> supply -> growth ================================

pub(crate) fn tick_sim(
    time: Res<Time>,
    mut timer: ResMut<SimTimer>,
    mut grid: ResMut<ZoneGrid>,
    mut stats: ResMut<EconomyStats>,
    mut areas: ResMut<Areas>,
    suit: Option<Res<crate::suitability::Suitability>>,
    clock: Res<crate::economy::GameClock>,
    mut treasury: ResMut<crate::economy::Treasury>,
    flow: Res<crate::economy::FlowState>,
    pop: Res<crate::economy::Population>,
    partitions: Res<Partitions>,
    mut comp_buf: Local<Vec<u32>>,
) {
    if !grid.ready || clock.paused {
        return; // paused freezes the timer -> growth, days and income halt
    }
    timer.0.tick(time.delta());
    if !timer.0.just_finished() {
        return;
    }
    // Everything below runs ONLY inside the active window (see bump_active).
    let Some((bc0, br0, bc1, br1)) = grid.active else {
        return;
    };

    // "Connected" is DATA, not stroke geometry (2026-07-18 play session:
    // the old check sampled stroke VERTICES, so an area touching a road
    // mid-segment read disconnected until an unrelated action added
    // vertices nearby — the two-stars bug). An area is connected when its
    // ISLAND — areas glued together across shared cell edges, the abstract
    // internal streets of the flow lattice — contains or touches any Road
    // CELL. So a cane field carved against a connected city is connected
    // THROUGH it, exactly like the solver already ships it.
    let na_c = areas.list.len();
    let mut uf_parent: Vec<u16> = (0..na_c as u16).collect();
    let mut road_touch = vec![false; na_c];
    {
        let cols_c = grid.cols;
        for r in br0..=br1 {
            for c in bc0..=bc1 {
                let i = r * cols_c + c;
                let id = grid.area[i];
                if id == 0 || id as usize > na_c {
                    continue;
                }
                let ai = id as usize - 1;
                if grid.zones[i] == Zone::Road {
                    road_touch[ai] = true; // a road threads this area
                }
                for (nc, nr) in grid.neighbors4(c, r) {
                    let j = nr * cols_c + nc;
                    if grid.zones[j] == Zone::Road {
                        road_touch[ai] = true;
                    }
                    let jd = grid.area[j];
                    if jd != 0 && jd != id && jd as usize <= na_c {
                        let (a, b) = (
                            uf_find(&mut uf_parent, ai as u16),
                            uf_find(&mut uf_parent, jd - 1),
                        );
                        if a != b {
                            uf_parent[a as usize] = b;
                        }
                    }
                }
            }
        }
    }
    let mut island_road = vec![false; na_c];
    for ai in 0..na_c {
        if road_touch[ai] {
            let g = uf_find(&mut uf_parent, ai as u16) as usize;
            island_road[g] = true;
        }
    }
    for ai in 0..na_c {
        let t = island_road[uf_find(&mut uf_parent, ai as u16) as usize];
        let a = &mut areas.list[ai];
        if a.connected != t {
            a.connected = t;
            grid.dirty = true;
        }
    }

    let (cols, rows) = (grid.cols, grid.rows);
    let n = cols * rows;

    // 1. Connected components over City ∪ Road (4-neighbor), inside the
    //    active window, reusing one persistent buffer (allocating 40 MB per
    //    tick was half the stutter on its own).
    const NONE: u32 = u32::MAX;
    if comp_buf.len() != n {
        *comp_buf = vec![NONE; n];
    }
    let comp = &mut *comp_buf;
    for r in br0..=br1 {
        comp[r * cols + bc0..=r * cols + bc1].fill(NONE);
    }
    let mut ncomp: u32 = 0;
    let mut queue = Vec::new();
    for r in br0..=br1 {
        for c in bc0..=bc1 {
            let start = r * cols + c;
            if comp[start] != NONE || !matches!(grid.zones[start], Zone::City | Zone::Road) {
                continue;
            }
            comp[start] = ncomp;
            queue.push(start);
            while let Some(i) = queue.pop() {
                let (c, r) = (i % cols, i / cols);
                for (nc, nr) in grid.neighbors4(c, r) {
                    let j = nr * cols + nc;
                    if comp[j] == NONE && matches!(grid.zones[j], Zone::City | Zone::Road) {
                        comp[j] = ncomp;
                        queue.push(j);
                    }
                }
            }
            ncomp += 1;
        }
    }

    // 2. Attribute DEVELOPED farms/ports to adjacent components; count
    //    developed city cells (2b: footprints don't produce, development does).
    let k = ncomp as usize;
    let mut farms = vec![0usize; k];
    let mut ports = vec![0usize; k];
    let mut cities = vec![0usize; k];
    for r in br0..=br1 {
        for c in bc0..=bc1 {
            let i = r * cols + c;
            match grid.zones[i] {
                Zone::City => {
                    if grid.developed[i] {
                        cities[comp[i] as usize] += 1;
                    }
                }
                Zone::Farm | Zone::Port => {
                    if !grid.developed[i] {
                        continue;
                    }
                    let mut seen = [NONE; 4];
                    let mut m = 0;
                    for (nc, nr) in grid.neighbors4(c, r) {
                        let cid = comp[nr * cols + nc];
                        if cid != NONE && !seen[..m].contains(&cid) {
                            seen[m] = cid;
                            m += 1;
                            if grid.zones[i] == Zone::Farm {
                                farms[cid as usize] += 1;
                            } else {
                                ports[cid as usize] += 1;
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }

    // 3. Supply flags on developed city cells + 4. GROWTH INSIDE BOUNDARIES:
    //    footprints never expand — a connected area develops one of its own
    //    undeveloped cells per tick, seeded at road touch points, spreading
    //    along developed neighbours. Urbana ranks by buildable and needs
    //    supply on its network; Económica (director/08) develops ONLY cells
    //    whose own exploit-channel score reaches the floor — the footprint
    //    can be generous, the data decides what actually grows. ONE window
    //    pass total (a pass per area was 231 × the work — the old stutter).
    let na = areas.list.len();
    let mut area_comp: Vec<Option<u32>> = vec![None; na];
    let mut best: Vec<Option<(usize, f32)>> = vec![None; na];
    for r in br0..=br1 {
        for c in bc0..=bc1 {
            let i = r * cols + c;
            grid.fed[i] = false;
            let id = grid.area[i];
            if id == 0 || !matches!(grid.zones[i], Zone::City | Zone::Farm | Zone::Port) {
                continue;
            }
            let ai = id as usize - 1;
            if grid.developed[i] {
                if grid.zones[i] == Zone::City {
                    let kk = comp[i];
                    if kk != NONE {
                        if farms[kk as usize] > 0 || ports[kk as usize] > 0 {
                            grid.fed[i] = true;
                        }
                        if area_comp[ai].is_none() {
                            area_comp[ai] = Some(kk);
                        }
                    }
                }
                continue;
            }
            let def = &areas.list[ai];
            let cell_score = match def.kind {
                // Urbana AND Puerto grow on buildable land (a port is the LAND
                // half of a port now — it develops its footprint like a town).
                AreaKind::Urbana | AreaKind::Puerto => suit
                    .as_ref()
                    .map(|s| s.score(c, r, crate::suitability::Score::Buildable))
                    .unwrap_or(0.5),
                AreaKind::Economica => {
                    let Some(e) = def.exploit else { continue };
                    let sc = suit
                        .as_ref()
                        .map(|s| s.score(c, r, e.score()))
                        .unwrap_or(1.0);
                    if sc < e.floor() {
                        continue; // this cell never grows this exploit
                    }
                    sc
                }
            };
            if !def.connected {
                continue;
            }
            let mut dev_neigh = 0.0f32;
            let mut road_neigh = false;
            for (nc, nr) in grid.neighbors4(c, r) {
                let j = nr * cols + nc;
                if grid.zones[j] == Zone::Road {
                    road_neigh = true;
                    if area_comp[ai].is_none() && comp[j] != NONE {
                        area_comp[ai] = Some(comp[j]);
                    }
                }
                if grid.area[j] == id && grid.developed[j] {
                    dev_neigh += 1.0;
                }
            }
            if dev_neigh == 0.0 && !road_neigh {
                continue; // development spreads; it doesn't teleport
            }
            let score = dev_neigh * 2.0 + if road_neigh { 1.5 } else { 0.0 } + cell_score;
            if best[ai].map_or(true, |(_, bs)| score > bs) {
                best[ai] = Some((i, score));
            }
        }
    }
    let mut grew = 0usize;
    let mut broke = 0usize;
    for ai in 0..na {
        // Slice rule: the BOUNDARY is the cap (director/07 — footprints are
        // authored). Urbana growth needs supply somewhere on its network;
        // Económica IS the supply, so connection alone grows it.
        let Some((j, _)) = best[ai] else { continue };
        let ok = match areas.list[ai].kind {
            AreaKind::Urbana => {
                let supplied = area_comp[ai]
                    .map(|kk| farms[kk as usize] > 0 || ports[kk as usize] > 0)
                    .unwrap_or(false);
                // M5.5 wall 1: homes need PEOPLE wanting in. A town seeds a
                // few cells, then grows only while nearly FULL — migration
                // (jobs pull, slow) is the throttle, not the boundary.
                let pressure = !pop.init
                    || flow.housing_by.get(ai).is_none_or(|&cap| {
                        cap < crate::economy::POP_PER_CELL * crate::economy::SEED_CELLS
                            || pop
                                .housed
                                .get(ai)
                                .is_some_and(|&h| h >= cap * crate::economy::GROW_OCCUPANCY)
                    });
                // M10: a hungry town doesn't expand (slows, never zeroes —
                // the existing houses stay; only NEW ground waits).
                let fed = pop.fed_prev.get(ai).copied().unwrap_or(1.0) >= 0.7;
                supplied && pressure && fed
            }
            // Económica and Puerto grow on connection alone (a port IS
            // infrastructure — it develops its footprint once a road reaches it).
            AreaKind::Economica | AreaKind::Puerto => true,
        };
        if ok {
            // M11: the cell's partition speaks — a military district
            // freezes development; a Zona Especial discounts it.
            let pk = cell_partition_kind(&grid, &partitions, j);
            if pk.is_some_and(|k| k.blocks_growth()) {
                continue;
            }
            // M2: development costs capital. Broke -> the cell WAITS (scarcity
            // degrades, never zeroes — nothing un-develops, growth just stalls).
            let cost = crate::economy::DEV_COST_PER_CELL
                * pk.map(|k| k.dev_cost_mult()).unwrap_or(1.0);
            if treasury.0 < cost {
                broke += 1;
                continue;
            }
            treasury.0 -= cost;
            grid.developed[j] = true;
            grew += 1;
        }
    }
    if grew > 0 {
        grid.dirty = true;
        println!("[URBAN] Crecimiento: +{} celda(s) desarrollada(s)", grew);
    }
    if broke > 0 {
        println!(
            "[ECON] Sin fondos: {} celda(s) esperan desarrollo (caja {})",
            broke,
            crate::economy::fmt_money(treasury.0)
        );
    }

    // 5. Stats + redraw (colors depend on fed flags).
    stats.city_cells = cities.iter().sum();
    stats.fed_cells = grid.fed.iter().filter(|f| **f).count();
    stats.farms = farms.iter().sum();
    stats.ports = ports.iter().sum();
    stats.support = stats.farms * FARM_SUPPORT + stats.ports * PORT_SUPPORT;
    stats.networks = k;
    if stats.city_cells + stats.farms + stats.ports > 0 {
        grid.dirty = true;
    }
}

// === OVERLAY RENDERING =========================================================

// Paint lives in two region-sized RGBA textures sampled by the terrain
// fragment shader — ink on the paper, shaded and clipped with it (no more
// floating overlay quads, no paint overflowing the coastline).
fn paint_image(cols: usize, rows: usize) -> Image {
    let mut img = Image::new_fill(
        Extent3d {
            width: cols as u32,
            height: rows as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &[0, 0, 0, 0],
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::default(),
    );
    img.sampler = ImageSampler::nearest();
    img
}

fn update_paint_maps(
    mut grid: ResMut<ZoneGrid>,
    areas: Res<Areas>,
    partitions: Res<Partitions>,
    divisions: Res<Divisions>,
    preview: Res<BoundaryPreview>,
    maps: Option<Res<PaintMaps>>,
    mut images: ResMut<Assets<Image>>,
    region: Option<Res<crate::terrain::region::RegionMaterial>>,
    mut terrain_mats: ResMut<Assets<crate::terrain::TerrainMaterial>>,
    mut last_sel: Local<Option<usize>>,
    mut last_part: Local<Option<usize>>,
    mut last_div: Local<Option<usize>>,
) {
    let Some(maps) = maps else { return };
    // Selection changed -> repaint so the highlighted area updates (the
    // click feedback the map itself gives). M0.5 parity: partitions and
    // divisions get the same lift, so all three trigger their repaint.
    if *last_sel != areas.active {
        *last_sel = areas.active;
        grid.dirty = true;
    }
    if *last_part != partitions.active {
        *last_part = partitions.active;
        grid.dirty = true;
    }
    if *last_div != divisions.active {
        *last_div = divisions.active;
        grid.dirty_div = true;
    }
    if !grid.ready || (!grid.dirty && !grid.dirty_div) {
        return;
    }
    let do_zones = grid.dirty;
    let do_divs = grid.dirty_div;
    grid.dirty = false;
    grid.dirty_div = false;
    // Touch the shared terrain material: rewriting the image data alone does
    // not refresh the material's cached bind group, so paint would only show
    // up after the next zoom change re-prepared materials.
    if let Some(region) = region {
        let _ = terrain_mats.get_mut(&region.0);
    }

    if do_zones && let Some(img) = images.get_mut(&maps.zones) {
        if let Some(data) = img.data.as_mut() {
            data.fill(0);
            // Rendering rules (director/07 look, director/08 model): the
            // division is fully partitioned but the paper stays calm. ALPHA
            // encodes state for the shader:
            //   developed area        -> 225 (full ink)
            //   undeveloped area      ->  70 (ghost wash inside the boundary)
            //   bare PARTITION land   ->  36 (boundary pen only, no fill)
            // Roads render from the stroke DF, not as cells. Feeding gates
            // GROWTH only, until the real flows land.
            let (bc0, br0, bc1, br1) = grid.active.unwrap_or((0, 0, 0, 0));
            for i in (br0..=br1)
                .flat_map(|r| (r * grid.cols + bc0)..=(r * grid.cols + bc1))
            {
                let a = grid.area[i] as usize;
                if a == 0 {
                    // No area: political partition renders as pen + faint
                    // reveal-gated parcel tint (the old reservoir look).
                    let p = grid.partition[i] as usize;
                    if p > 0 {
                        if let Some(def) = partitions.list.get(p - 1) {
                            let mut c = def.color;
                            // Per-id RGB nudge so equal-alpha neighbours still
                            // draw a seam (the id%8 collision fix).
                            let t = id_tint(p);
                            for k in 0..3 {
                                c[k] = (c[k] + t[k]).clamp(0.0, 1.0);
                            }
                            let mut alpha = 36u8 + (p % 8) as u8;
                            // M0.5 highlight parity: the SELECTED partition
                            // lifts like the selected area — brighter parcel
                            // ink + an alpha bump into the low fill band
                            // (still below the 70 ghost band, so state
                            // encoding survives).
                            if partitions.active == Some(p - 1) {
                                for k in 0..3 {
                                    c[k] = (c[k] * 1.30 + 0.06).min(1.0);
                                }
                                alpha += 20;
                            }
                            let px = &mut data[i * 4..i * 4 + 4];
                            px[0] = (c[0] * 255.0) as u8;
                            px[1] = (c[1] * 255.0) as u8;
                            px[2] = (c[2] * 255.0) as u8;
                            px[3] = alpha;
                        }
                    }
                    continue;
                }
                let Some(def) = areas.list.get(a - 1) else {
                    continue;
                };
                let mut c = def.color;
                // Per-id RGB nudge (same fix as partitions): same-kind
                // neighbours share a colour, so give the pen an rgb signal too.
                let t = id_tint(a + 4096);
                for k in 0..3 {
                    c[k] = (c[k] + t[k]).clamp(0.0, 1.0);
                }
                // Alpha = state band + ID JITTER (a % 8): colours are
                // one-per-type, so the boundary pen edge-detects on these
                // sub-band alpha steps OR the rgb nudge above.
                let mut alpha = if grid.developed[i] { 225u8 } else { 70u8 }
                    + (a % 8) as u8;
                // M5: unconnected areas wash toward grey until a road touches
                // them (only meaningful where there is visible fill).
                if !def.connected && alpha > 40 {
                    let grey = 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
                    for k in 0..3 {
                        c[k] = c[k] * 0.4 + grey * 0.6;
                    }
                    alpha = alpha.saturating_sub(45);
                }
                // SELECTED area pops: brighter ink + a visible fill lift even
                // on undeveloped Recursos (click feedback on the map itself).
                if areas.active == Some(a - 1) {
                    for k in 0..3 {
                        c[k] = (c[k] * 1.30 + 0.06).min(1.0);
                    }
                    alpha = alpha.saturating_add(22);
                }
                let px = &mut data[i * 4..i * 4 + 4];
                px[0] = (c[0] * 255.0) as u8;
                px[1] = (c[1] * 255.0) as u8;
                px[2] = (c[2] * 255.0) as u8;
                px[3] = alpha;
            }
            // M0.5 ghost preview OVER the committed paint: the open
            // polygon's actual claim as a lifted ghost in the target
            // colour; would-overwrite cells in a warning red. Transient —
            // any repaint without an open polygon erases it.
            let lift = |v: f32| ((v * 1.30 + 0.06).min(1.0) * 255.0) as u8;
            for &i in &preview.claim {
                let px = &mut data[i * 4..i * 4 + 4];
                px[0] = lift(preview.color[0]);
                px[1] = lift(preview.color[1]);
                px[2] = lift(preview.color[2]);
                px[3] = 92;
            }
            for &i in &preview.overwrite {
                let px = &mut data[i * 4..i * 4 + 4];
                px[0] = 217;
                px[1] = 64;
                px[2] = 46;
                px[3] = 140;
            }
        }
    }
    if do_divs && let Some(img) = images.get_mut(&maps.divisions) {
        if let Some(data) = img.data.as_mut() {
            data.fill(0);
            for i in 0..grid.division.len() {
                let d = grid.division[i] as usize;
                if d > 0 {
                    if let Some(def) = divisions.list.get(d - 1) {
                        let mut c = def.color;
                        // M0.5 highlight parity: the SELECTED division's wash
                        // brightens (the wash strength is fixed in-shader, so
                        // the lift travels in the colour).
                        if divisions.active == Some(d - 1) {
                            for k in 0..3 {
                                c[k] = (c[k] * 1.35 + 0.10).min(1.0);
                            }
                        }
                        let px = &mut data[i * 4..i * 4 + 4];
                        px[0] = (c[0] * 255.0) as u8;
                        px[1] = (c[1] * 255.0) as u8;
                        px[2] = (c[2] * 255.0) as u8;
                        px[3] = 255;
                    }
                }
            }
        }
    }
}

// === WINDOW TITLE: tool + economy feedback =====================================

#[allow(clippy::too_many_arguments)]
fn update_title(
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

const BTN_BG: Color = Color::srgb(0.17, 0.18, 0.22);
const BTN_BG_NEWDIV: Color = Color::srgb(0.16, 0.28, 0.22);
const BTN_BG_NEWAREA: Color = Color::srgb(0.20, 0.22, 0.30);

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

fn setup_ui(mut commands: Commands) {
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
            // Economica asks WHICH exploit up front (M0.5): the choice IS
            // the button, and its acceptance glow lights on creation.
            // M9: mills ("+ Industria") are Económicas that transform.
            col.spawn(Node {
                column_gap: Val::Px(6.0),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|p| {
                group_label(p, "Crear:");
                toolbar_button(p, UiTool::NewArea(AreaKind::Urbana), BTN_BG_NEWAREA, "+ Urbana");
                toolbar_button(p, UiTool::NewArea(AreaKind::Puerto), BTN_BG_NEWAREA, "+ Puerto");
                group_label(p, "+ Industria:");
                for e in MILL_EXPLOITS {
                    toolbar_button(p, UiTool::NewEconomica(e), BTN_BG_NEWAREA, e.label());
                }
            });
            // Row 1b — the raw exploits (M9 grew them past one row's width).
            col.spawn(Node {
                column_gap: Val::Px(6.0),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|p| {
                group_label(p, "+ Economica:");
                for e in RAW_EXPLOITS {
                    toolbar_button(p, UiTool::NewEconomica(e), BTN_BG_NEWAREA, e.label());
                }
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
            toolbar_button(p, UiTool::StatsToggle, BTN_BG, "Datos");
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
                    Text::new("Desarrollar:"),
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
                    Text::new("Industria:"),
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
        })
        .id();
    // M10/M12: NATIONAL POLICY panel (right, under the partition panel):
    // food allocation, education budget, the focus bet, and the tech list
    // — every national verb as a visible button (Toni's rule).
    let mut policy_label = None;
    commands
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
        });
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
        status_label,
    });
}

/// M14: rail renders as dark track lines over the road ink (the road DF
/// has no mode channel; real track art belongs to M16 presentation).
/// Altitude-gated so the gizmo bill only exists near the ground.
fn draw_rail(
    net: Res<RoadNetwork>,
    grid: Res<ZoneGrid>,
    cam_q: Query<&GlobalTransform, With<StrategyCamera>>,
    mut gizmos: Gizmos,
) {
    if !grid.ready {
        return;
    }
    let Ok(tf) = cam_q.single() else { return };
    if tf.translation().y > 700.0 {
        return;
    }
    let dark = Color::srgb(0.24, 0.21, 0.18);
    for (path, cls) in net.paths.iter().zip(&net.classes) {
        if *cls != 4 {
            continue;
        }
        for w in path.windows(2) {
            let a = Vec3::new(w[0].x, terrain_height_at(&grid, w[0].x, w[0].y) + 0.06, w[0].y);
            let b = Vec3::new(w[1].x, terrain_height_at(&grid, w[1].x, w[1].y) + 0.06, w[1].y);
            gizmos.line(a, b, dark);
        }
    }
}

/// Mirror the Status resource into the on-screen line (ASCII-safe).
fn update_status_text(
    status: Res<Status>,
    refs: Res<UiRefs>,
    children: Query<&Children>,
    mut texts: Query<&mut Text>,
) {
    if !status.is_changed() {
        return;
    }
    let Ok(kids) = children.get(refs.status_label) else {
        return;
    };
    for kid in kids {
        if let Ok(mut t) = texts.get_mut(*kid) {
            t.0 = ascii_safe(&status.0);
        }
    }
}

/// Show/refresh the selected-area panel. M3: the panel answers "y mi
/// caña, sale?" — per-area export status from the last flow solve.
fn update_panel(
    areas: Res<Areas>,
    flow: Res<crate::economy::FlowState>,
    market: Res<crate::market::WorldMarket>,
    popres: Res<crate::economy::Population>,
    refs: Res<UiRefs>,
    mut nodes: Query<&mut Node>,
    mut texts: Query<&mut Text>,
) {
    if !areas.is_changed() && !flow.is_changed() {
        return;
    }
    let Ok(mut node) = nodes.get_mut(refs.panel) else {
        return;
    };
    match areas.active {
        Some(i) => {
            node.display = Display::Flex;
            if let Ok(mut t) = texts.get_mut(refs.panel_label) {
                let a = &areas.list[i];
                let extra = match a.exploit {
                    Some(e) => format!(" [{}]", e.label()),
                    None => String::new(),
                };
                let mut label = format!("{} - {:?}{}", ascii_safe(&a.name), a.kind, extra);
                let empleo = |label: &mut String| {
                    let dem = flow.demand_by.get(i).copied().unwrap_or(0.0);
                    if dem > 0.5 {
                        let asg = flow.assigned_by.get(i).copied().unwrap_or(0.0);
                        label.push_str(&format!("\nEmpleo {:.0}/{:.0} obreros", asg, dem));
                    }
                };
                // Commute names: a worksite lists the towns its workers
                // come FROM, an Urbana the worksites they go TO (the blue
                // glow on the map draws the same routes).
                let commutes = |label: &mut String, incoming: bool| {
                    let mut agg: Vec<(usize, f32)> = Vec::new();
                    for rt in &flow.routes {
                        let w = rt.workers();
                        if w <= 0.5 {
                            continue;
                        }
                        let other = if incoming {
                            if rt.dest != Some(i) {
                                continue;
                            }
                            rt.area
                        } else {
                            if rt.area != i {
                                continue;
                            }
                            match rt.dest {
                                Some(d) => d,
                                None => continue,
                            }
                        };
                        match agg.iter_mut().find(|(o, _)| *o == other) {
                            Some((_, sum)) => *sum += w,
                            None => agg.push((other, w)),
                        }
                    }
                    if agg.is_empty() {
                        return;
                    }
                    agg.sort_by(|a, b| b.1.total_cmp(&a.1));
                    let names: Vec<String> = agg
                        .iter()
                        .take(3)
                        .filter_map(|(o, w)| {
                            areas
                                .list
                                .get(*o)
                                .map(|a| format!("{} ({:.0})", ascii_safe(&a.name), w))
                        })
                        .collect();
                    let extra = if agg.len() > 3 {
                        format!(" +{} mas", agg.len() - 3)
                    } else {
                        String::new()
                    };
                    label.push_str(&format!(
                        "\nObreros {}: {}{}",
                        if incoming { "de" } else { "a" },
                        names.join(", "),
                        extra
                    ));
                };
                match a.kind {
                    AreaKind::Economica => {
                        let prod = flow.produced_by.get(i).copied().unwrap_or(0.0);
                        let exp = flow.exported_by.get(i).copied().unwrap_or(0.0);
                        let unsold = flow.unsold_by.get(i).copied().unwrap_or(0.0);
                        // M5.5 wall 3: the land's value, cell-averaged.
                        let ya = flow.yield_avg_by.get(i).copied().unwrap_or(0.0);
                        if ya > 0.0 {
                            label.push_str(&format!("\nRendimiento del suelo {:.0}%", ya * 100.0));
                        }
                        // M9: a mill's ledger — what it grinds and emits.
                        if let Some(e) = a.exploit.filter(|e| e.is_mill()) {
                            let ch = crate::market::chain(e).unwrap();
                            let inn = flow.mill_in_by.get(i).copied().unwrap_or(0.0);
                            let out = flow.mill_out_by.get(i).copied().unwrap_or(0.0);
                            label.push_str(&format!(
                                "\nMuele {:.0} t/dia de {} -> {:.0} t/dia{}",
                                inn,
                                ch.input.label(),
                                out,
                                if matches!(ch.output, crate::market::MillOutput::FuelReserve) {
                                    " (a la reserva de fuel)"
                                } else {
                                    ""
                                }
                            ));
                            if inn <= 0.05 {
                                label.push_str(
                                    "\nSIN INSUMO: ningun campo conectado le llega - acercalo o traza carretera",
                                );
                            }
                        }
                        // M10: internal deliveries — the web made legible.
                        let fed_t: f32 = flow
                            .routes
                            .iter()
                            .filter(|r| {
                                r.area == i
                                    && matches!(
                                        r.cargo,
                                        crate::economy::Cargo::Goods(Exploit::Cultivos)
                                    )
                                    && r.dest
                                        .and_then(|d| areas.list.get(d))
                                        .is_some_and(|d| d.kind == AreaKind::Urbana)
                            })
                            .map(|r| r.tons)
                            .sum();
                        if fed_t > 0.05 {
                            label.push_str(&format!("\nAlimenta ciudades: {:.0} t/dia", fed_t));
                        }
                        if exp > 0.0 {
                            let dest = flow
                                .routes
                                .iter()
                                .find(|r| {
                                    r.area == i
                                        && matches!(r.cargo, crate::economy::Cargo::Goods(_))
                                        && r.dest.is_some()
                                })
                                .and_then(|r| r.dest)
                                .and_then(|d| areas.list.get(d))
                                .map(|p| format!(" -> {}", ascii_safe(&p.name)))
                                .unwrap_or_default();
                            label.push_str(&format!(
                                "\nExporta {:.0}/{:.0} t/dia{}",
                                exp, prod, dest
                            ));
                            if unsold > 0.0 {
                                label.push_str(&format!(
                                    "\nSIN COMPRADOR para {:.0} t/dia - el cupo mundial esta lleno",
                                    unsold
                                ));
                            }
                        } else if unsold > 0.0 {
                            // M5.5 wall 2: the world said no, not the map.
                            label.push_str(
                                "\nSIN COMPRADOR - el cupo mundial de este producto esta lleno",
                            );
                        }
                        // A reserve mill (refinería) never exports — its
                        // output IS the import it replaces; no SIN RUTA.
                        let reserve_mill = a.exploit.is_some_and(|e| {
                            matches!(
                                crate::market::chain(e).map(|c| c.output),
                                Some(crate::market::MillOutput::FuelReserve)
                            )
                        });
                        if exp > 0.0 || unsold > 0.0 {
                            // handled above
                        } else if flow.portfull_by.get(i).copied().unwrap_or(0.0) > 0.0 {
                            // M8: the docks said no — a different fix.
                            label.push_str(
                                "\nMUELLE LLENO en destino - amplia el puerto (Ampliar muelle)",
                            );
                        } else if prod > 0.0 && !reserve_mill {
                            label.push_str(
                                "\nSIN RUTA al puerto - la linea ROJA marca el tramo que falta (tecla 5 lo traza)",
                            );
                        }
                        // M8/M10: the área's daily ledger on the B2 anchors
                        // — venta real (or the import bill a reserve mill
                        // avoids) minus the wage bill (charged since M10).
                        if let Some(e) = a.exploit {
                            let asg = flow.assigned_by.get(i).copied().unwrap_or(0.0);
                            let (venta, venta_lbl) = if reserve_mill {
                                (
                                    flow.mill_out_by.get(i).copied().unwrap_or(0.0) as f64
                                        * market.buy(crate::market::Good::Fuel, false),
                                    "ahorro imports",
                                )
                            } else {
                                (
                                    exp as f64
                                        * market.sell(crate::market::Good::from_exploit(e)),
                                    "venta",
                                )
                            };
                            let salarios = asg as f64 * crate::market::WAGE_DAY;
                            if prod > 0.0 || asg > 0.0 {
                                label.push_str(&format!(
                                    "\nBalance {}/dia ({} {} - salarios {})",
                                    crate::economy::fmt_money(venta - salarios),
                                    venta_lbl,
                                    crate::economy::fmt_money(venta),
                                    crate::economy::fmt_money(salarios)
                                ));
                            }
                        }
                        empleo(&mut label);
                        commutes(&mut label, true);
                        // Low fulfillment: say WHY jobs go unfilled and what
                        // to do (the labor wall is opaque without this).
                        let dem = flow.demand_by.get(i).copied().unwrap_or(0.0);
                        let asg = flow.assigned_by.get(i).copied().unwrap_or(0.0);
                        if dem > 0.5 && asg < dem * 0.5 {
                            label.push_str(
                                "\nFaltan obreros: viven lejos o sin casas libres cerca - pinta Urbana cerca; X rojas = congestion",
                            );
                        }
                    }
                    AreaKind::Puerto => {
                        // M8: explicit throughput — exports and imports
                        // share it (M7 piece 3); SATURADO points at the
                        // Ampliar muelle button.
                        let cap = flow.port_cap_by.get(i).copied().unwrap_or(0.0);
                        if cap > 0.0 {
                            let used = flow.port_used_by.get(i).copied().unwrap_or(0.0);
                            let imp = flow.import_by.get(i).copied().unwrap_or(0.0);
                            label.push_str(&format!(
                                "\nMuelle {:.0} t/dia: exporta {:.0}, importa {:.0}",
                                cap, used, imp
                            ));
                            if used + imp >= cap - 1.0 {
                                label.push_str(&format!(
                                    "\nSATURADO - Ampliar muelle (+{:.0} t/dia, {})",
                                    crate::economy::PORT_CAP_STEP,
                                    crate::economy::fmt_money(crate::economy::PORT_UPGRADE_COST)
                                ));
                            }
                        } else {
                            label.push_str(
                                "\nMuelle sin desarrollar: sin capacidad todavia (crece al conectar)",
                            );
                        }
                        let recv: f32 = flow
                            .routes
                            .iter()
                            .filter(|r| {
                                r.dest == Some(i)
                                    && matches!(r.cargo, crate::economy::Cargo::Goods(_))
                            })
                            .map(|r| r.tons)
                            .sum();
                        if recv > 0.0 {
                            label.push_str(&format!("\nRecibe {:.0} t/dia", recv));
                        }
                        empleo(&mut label);
                        commutes(&mut label, true);
                    }
                    AreaKind::Urbana => {
                        // M5.5: homes vs people — empty houses read here.
                        let pop = flow.pop_by.get(i).copied().unwrap_or(0.0);
                        let homes = flow.housing_by.get(i).copied().unwrap_or(0.0);
                        if homes > 0.0 {
                            label.push_str(&format!(
                                "\nPoblacion {:.0} / {:.0} casas ({:.0}%)",
                                pop,
                                homes,
                                pop / homes * 100.0
                            ));
                        }
                        // M10: the town's ration — internal deliveries plus
                        // imports (yesterday's blended ratio).
                        let need = flow.food_demand_by.get(i).copied().unwrap_or(0.0);
                        if need > 0.001 {
                            let fed = popres
                                .fed_prev
                                .get(i)
                                .copied()
                                .unwrap_or(1.0);
                            label.push_str(&format!(
                                "\nRacion {:.0}% (necesita {:.1} t/dia de cultivos)",
                                fed * 100.0,
                                need
                            ));
                            if fed < 0.85 {
                                label.push_str(
                                    "\nHAMBRE: obreros debiles y crecimiento parado - siembra Cultivos cerca o importa",
                                );
                            }
                        }
                        commutes(&mut label, false);
                    }
                }
                t.0 = label;
            }
        }
        None => node.display = Display::None,
    }
}

/// M13: the stats/plans panel body — sparklines of the last game year,
/// active plans with live progress, the draft line, the last verdict.
#[allow(clippy::too_many_arguments)]
fn update_stats_panel(
    show: Res<crate::plans::ShowStats>,
    hist: Res<crate::plans::History>,
    plans: Res<crate::plans::Plans>,
    draft: Res<crate::plans::PlanDraft>,
    flow: Res<crate::economy::FlowState>,
    refs: Res<UiRefs>,
    mut nodes: Query<&mut Node>,
    mut texts: Query<&mut Text>,
    mut tick: Local<u32>,
) {
    // Cheap change gate: redraw at most ~1 Hz worth of frames.
    *tick = tick.wrapping_add(1);
    if *tick % 30 != 0 && !show.is_changed() {
        return;
    }
    let Ok(mut node) = nodes.get_mut(refs.spanel) else {
        return;
    };
    if !show.0 {
        node.display = Display::None;
        return;
    }
    node.display = Display::Flex;
    let Ok(mut t) = texts.get_mut(refs.spanel_label) else {
        return;
    };
    let n = hist.0.len();
    let win = n.min(365);
    let tail = &hist.0[n - win..];
    let line = |name: &str, cur: String, vals: Vec<f32>| -> String {
        format!("{:9} {:>10}  {}", name, cur, crate::plans::sparkline(&vals, 24))
    };
    let mut s = format!("DATOS ({} dias)", win);
    if win > 0 {
        let last = tail.last().unwrap();
        s.push('\n');
        s.push_str(&line(
            "Caja",
            crate::economy::fmt_money(last.treasury as f64),
            tail.iter().map(|x| x.treasury).collect(),
        ));
        s.push('\n');
        s.push_str(&line(
            "Ingreso",
            format!("{}/d", crate::economy::fmt_money(last.income as f64)),
            tail.iter().map(|x| x.income).collect(),
        ));
        s.push('\n');
        s.push_str(&line(
            "Neto",
            format!("{}/d", crate::economy::fmt_money(last.neto as f64)),
            tail.iter().map(|x| x.neto).collect(),
        ));
        s.push('\n');
        s.push_str(&line(
            "Exporta",
            format!("{:.0} t/d", last.delivered),
            tail.iter().map(|x| x.delivered).collect(),
        ));
        s.push('\n');
        s.push_str(&line(
            "Poblacion",
            format!("{:.0}k", last.population / 1000.0),
            tail.iter().map(|x| x.population).collect(),
        ));
        s.push('\n');
        s.push_str(&line(
            "Comida",
            format!("{:.0}%", last.fed * 100.0),
            tail.iter().map(|x| x.fed).collect(),
        ));
    }
    if !plans.active.is_empty() {
        s.push_str("
--- PLANES ---");
        for p in &plans.active {
            let now = p.metric.value(&flow);
            let pct = if p.target > 0.0 { now / p.target * 100.0 } else { 0.0 };
            s.push_str(&format!(
                "
{} — {} de {} ({:.0}%)",
                ascii_safe(&p.name),
                crate::plans::fmt_target(p.metric, now),
                crate::plans::fmt_target(p.metric, p.target),
                pct
            ));
        }
    }
    if let Some(v) = &plans.last_verdict {
        s.push_str(&format!("
{}", ascii_safe(v)));
    }
    s.push_str(&format!(
        "
Borrador: {} x{} en {} ano(s) — Publicar lo lanza",
        draft.metric.label(),
        draft.mult,
        draft.years
    ));
    if t.0 != s {
        t.0 = s;
    }
}

/// M12: the policy panel's status line — literacy, education spend,
/// focus, adopted-tech count.
fn update_policy_panel(
    tech: Res<crate::tech::TechState>,
    policy: Res<crate::market::FoodPolicy>,
    refs: Res<UiRefs>,
    mut texts: Query<&mut Text>,
) {
    if !tech.is_changed() && !policy.is_changed() {
        return;
    }
    if let Ok(mut t) = texts.get_mut(refs.policy_label) {
        let n = tech.adopted.iter().filter(|a| **a).count();
        let s = format!(
            "Alfab {:.0}%  Edu {} (-{}/dia)  Foco {}  Tec {}/6  Comida: {}",
            tech.literacy * 100.0,
            tech.edu.label(),
            crate::economy::fmt_money(tech.edu_cost),
            tech.focus.map(|f| f.label()).unwrap_or("(sin)"),
            n,
            policy.label(),
        );
        if t.0 != s {
            t.0 = s;
        }
    }
}

/// M11: show/refresh the selected-partition panel — its kind, what the
/// kind DOES, and how much of the country's admin drag it carries.
fn update_partition_panel(
    partitions: Res<Partitions>,
    refs: Res<UiRefs>,
    mut nodes: Query<&mut Node>,
    mut texts: Query<&mut Text>,
) {
    if !partitions.is_changed() {
        return;
    }
    let Ok(mut node) = nodes.get_mut(refs.ppanel) else {
        return;
    };
    match partitions.active {
        Some(p) => {
            node.display = Display::Flex;
            if let Ok(mut t) = texts.get_mut(refs.ppanel_label) {
                let def = &partitions.list[p];
                t.0 = format!(
                    "{} - {}
{}",
                    ascii_safe(&def.name),
                    def.kind.label(),
                    def.kind.mods_label()
                );
            }
        }
        None => node.display = Display::None,
    }
}

/// M0.5: mirror the current paint target into the "Objetivo:" chip — the
/// one UI spot that names what Alt+clic picked / what the tool paints.
fn update_target_chip(
    tool: Res<PaintTool>,
    areas: Res<Areas>,
    divisions: Res<Divisions>,
    partitions: Res<Partitions>,
    refs: Res<UiRefs>,
    mut bgs: Query<&mut BackgroundColor>,
    mut texts: Query<&mut Text>,
) {
    let (color, label) = match tool.0 {
        Tool::Division => match divisions.active {
            Some(i) => (
                Some(divisions.list[i].color),
                format!("Division: {}", divisions.list[i].name),
            ),
            None => (None, "Division: (+ Division o Alt+clic)".into()),
        },
        Tool::Partition => match partitions.active {
            Some(i) => (
                Some(partitions.list[i].color),
                format!(
                    "Particion: {} ({})",
                    partitions.list[i].name,
                    partitions.list[i].kind.label()
                ),
            ),
            None => (None, "Particion: (+ Particion o Alt+clic)".into()),
        },
        _ => match areas.active {
            Some(i) => {
                let a = &areas.list[i];
                let extra = a
                    .exploit
                    .map(|e| format!(" [{}]", e.label()))
                    .unwrap_or_default();
                (Some(a.color), format!("Area: {}{}", a.name, extra))
            }
            None => (None, "(ninguno — Alt+clic en el mapa)".into()),
        },
    };
    if let Ok(mut bg) = bgs.get_mut(refs.chip_swatch) {
        let new = match color {
            Some(c) => Color::linear_rgb(c[0], c[1], c[2]),
            None => Color::srgba(0.3, 0.3, 0.3, 0.6),
        };
        if bg.0 != new {
            bg.0 = new;
        }
    }
    if let Ok(mut t) = texts.get_mut(refs.chip_label) {
        let label = ascii_safe(&label);
        if t.0 != label {
            t.0 = label;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn ui_buttons(
    interactions: Query<(&Interaction, &UiTool), (Changed<Interaction>, With<Button>)>,
    mut tool: ResMut<PaintTool>,
    mut areas: ResMut<Areas>,
    mut divisions: ResMut<Divisions>,
    mut partitions: ResMut<Partitions>,
    mut brush: ResMut<BrushSize>,
    mut pending: ResMut<PendingBoundary>,
    mut grid: ResMut<ZoneGrid>,
    suit: Option<Res<crate::suitability::Suitability>>,
    deposits: Res<Deposits>,
    mut status: ResMut<Status>,
    mut guide_mode: ResMut<GuideMode>,
    mut snap: ResMut<SnapMode>,
    econ: (
        ResMut<crate::economy::Treasury>,
        ResMut<crate::economy::Overlays>,
        ResMut<crate::economy::PortUpgrades>,
        ResMut<crate::economy::Maintenance>,
    ),
    natl: (
        ResMut<crate::market::FoodPolicy>,
        ResMut<crate::tech::TechState>,
        ResMut<crate::economy::Ticker>,
        Res<crate::economy::GameClock>,
    ),
    plansets: (
        ResMut<crate::plans::Plans>,
        ResMut<crate::plans::PlanDraft>,
        ResMut<crate::plans::ShowStats>,
        Res<crate::economy::FlowState>,
    ),
) {
    let (mut treasury, mut overlays, mut upgrades, mut maint) = econ;
    let (mut food_policy, mut techst, mut ticker, clock) = natl;
    let (mut plans, mut draft, mut show_stats, flowres) = plansets;
    for (interaction, ui_tool) in &interactions {
        if *interaction != Interaction::Pressed {
            continue;
        }
        match ui_tool {
            UiTool::Stamp(shape) => {
                pending.stamp = Some(*shape);
                pending.pts.clear();
                tool.0 = Tool::Area;
                println!("[URBAN] Sello {:?}: siguiente clic lo coloca (radio {} km)", shape, brush.0);
            }
            UiTool::Wand => {
                pending.wand = true;
                pending.pts.clear();
                tool.0 = Tool::Area;
                say(
                    &mut status,
                    "Varita: clic dentro de una zona que brilla propone su limite (Enter acepta)",
                );
            }
            UiTool::SnapToggle => {
                snap.0 = !snap.0;
                say(
                    &mut status,
                    if snap.0 {
                        "Iman de fronteras: ON — los vertices se clavan al borde exacto"
                    } else {
                        "Iman de fronteras: OFF — dibujo libre"
                    },
                );
            }
            UiTool::Expand => {
                if let Some(i) = areas.active {
                    pending.pts.clear();
                    pending.stamp = None;
                    pending.wand = false;
                    tool.0 = Tool::Area;
                    let msg = format!(
                        "Ampliar {}: dibuja un poligono que la toque — las celdas libres nuevas se suman (Enter cierra, Esc cancela)",
                        areas.list[i].name
                    );
                    say(&mut status, msg);
                } else {
                    say(&mut status, "Elige un area primero (Elegir o Alt+clic)");
                }
            }
            UiTool::Convert(kind) => {
                if let Some(i) = areas.active {
                    convert_area(i, *kind, &mut areas, &mut grid, &mut status);
                }
            }
            UiTool::DoExploit(e) => {
                if let Some(i) = areas.active {
                    develop_area(
                        i,
                        *e,
                        &mut areas,
                        &mut grid,
                        suit.as_deref(),
                        &deposits,
                        &mut treasury,
                        &mut status,
                    );
                }
            }
            UiTool::Tool(t) => {
                if tool.0 != *t {
                    pending.pts.clear();
                }
                tool.0 = *t;
                println!("[URBAN] Herramienta: {:?}", t);
            }
            UiTool::NewArea(kind) => {
                let idx = areas.create(*kind);
                if tool.0 != Tool::Area {
                    pending.pts.clear();
                }
                tool.0 = Tool::Area;
                let msg = if *kind == AreaKind::Puerto {
                    let n = suit.as_ref().map(|s| s.anchors.len()).unwrap_or(0);
                    format!(
                        "Nuevo puerto: {} — dibuja su limite DENTRO de una bahía que BRILLA ({} disponibles); crece como las demás",
                        areas.list[idx].name, n
                    )
                } else {
                    format!(
                        "Nueva area: {} — dibuja su limite (clic vertices, cerrar en el 1o)",
                        areas.list[idx].name
                    )
                };
                say(&mut status, msg);
            }
            UiTool::NewEconomica(e) => {
                // Exploit-first (M0.5): the area is born knowing WHAT it
                // exploits; its acceptance glow lights and carving clips to
                // qualifying cells — overshoot impossible.
                let idx = areas.create(AreaKind::Economica);
                areas.list[idx].exploit = Some(*e);
                areas.list[idx].color = e.color();
                areas.list[idx].name = format!("{} ({})", areas.list[idx].name, e.label());
                if tool.0 != Tool::Area {
                    pending.pts.clear();
                }
                tool.0 = Tool::Area;
                say(
                    &mut status,
                    format!(
                        "Nueva economica de {}: el brillo marca lo que acepta; el limite se recorta solo (V = varita)",
                        e.label()
                    ),
                );
            }
            UiTool::Brush(size) => {
                brush.0 = *size;
                println!("[URBAN] Pincel: {} celda(s)", size);
            }
            UiTool::Guide(mode) => {
                *guide_mode = *mode;
                let msg = match mode {
                    GuideMode::Auto => {
                        "Guia: Auto — brilla el cultivo de la seleccion o del boton Desarrollar"
                            .to_string()
                    }
                    GuideMode::Pin(e) => {
                        format!("Guia: {} — brillan las zonas que lo aceptan", e.label())
                    }
                    GuideMode::Off => "Guias apagadas".to_string(),
                };
                say(&mut status, msg);
            }
            UiTool::CongestionToggle => {
                overlays.congestion = !overlays.congestion;
                say(
                    &mut status,
                    if overlays.congestion {
                        "Congestion: ON — X rojas = celdas de carretera saturadas (construye una paralela)"
                    } else {
                        "Congestion: OFF"
                    },
                );
            }
            UiTool::FlowsToggle => {
                overlays.flows = !overlays.flows;
                say(
                    &mut status,
                    if overlays.flows {
                        "Flujos: ON — todas las rutas del pais, tintadas por carga (azul = obreros)"
                    } else {
                        "Flujos: OFF"
                    },
                );
            }
            UiTool::LoadToggle => {
                overlays.load = !overlays.load;
                say(
                    &mut status,
                    if overlays.load {
                        "Carga: ON — marcas verde->rojo = uso de cada tramo (rojo = al limite)"
                    } else {
                        "Carga: OFF"
                    },
                );
            }
            UiTool::UpgradePort => {
                let target = areas
                    .active
                    .filter(|&i| areas.list[i].kind == AreaKind::Puerto);
                match target {
                    None => say(
                        &mut status,
                        "Elige un Puerto primero (Elegir o Alt+clic) para ampliar su muelle",
                    ),
                    Some(i) => {
                        if treasury.0 < crate::economy::PORT_UPGRADE_COST {
                            say(
                                &mut status,
                                format!(
                                    "Sin fondos: ampliar el muelle cuesta {}",
                                    crate::economy::fmt_money(crate::economy::PORT_UPGRADE_COST)
                                ),
                            );
                        } else {
                            treasury.0 -= crate::economy::PORT_UPGRADE_COST;
                            *upgrades.0.entry(i).or_insert(0) += 1;
                            let cap = crate::economy::port_cap(&upgrades, i);
                            say(
                                &mut status,
                                format!(
                                    "{}: muelle ampliado a {:.0} t/dia (-{})",
                                    areas.list[i].name,
                                    cap,
                                    crate::economy::fmt_money(crate::economy::PORT_UPGRADE_COST)
                                ),
                            );
                        }
                    }
                }
            }
            UiTool::NewDivision => {
                let idx = divisions.list.len();
                let color = division_color(idx);
                divisions.list.push(DivisionDef {
                    name: format!("Division {}", idx + 1),
                    color,
                });
                divisions.active = Some(idx);
                if tool.0 != Tool::Division {
                    pending.pts.clear();
                }
                tool.0 = Tool::Division;
                say(
                    &mut status,
                    format!(
                        "Nueva division {} — dibuja el limite POR ENCIMA del agua: la costa recorta sola",
                        idx + 1
                    ),
                );
            }
            UiTool::StatsToggle => {
                show_stats.0 = !show_stats.0;
                say(
                    &mut status,
                    if show_stats.0 {
                        "Datos: ON — series del ultimo ano y planes activos (el panel construye planes con botones)"
                    } else {
                        "Datos: OFF"
                    },
                );
            }
            UiTool::PlanMetricSet(m) => {
                draft.metric = *m;
                say(
                    &mut status,
                    format!(
                        "Borrador de plan: {} x{} en {} ano(s) — Publicar lo lanza",
                        draft.metric.label(),
                        draft.mult,
                        draft.years
                    ),
                );
            }
            UiTool::PlanMultSet(k) => {
                draft.mult = crate::plans::PLAN_MULTS[*k as usize];
                say(
                    &mut status,
                    format!(
                        "Borrador de plan: {} x{} en {} ano(s)",
                        draft.metric.label(),
                        draft.mult,
                        draft.years
                    ),
                );
            }
            UiTool::PlanYearsSet(y) => {
                draft.years = *y;
                say(
                    &mut status,
                    format!(
                        "Borrador de plan: {} x{} en {} ano(s){}",
                        draft.metric.label(),
                        draft.mult,
                        draft.years,
                        if *y >= 5 { " (quinquenal)" } else { "" }
                    ),
                );
            }
            UiTool::PlanPublish => {
                let msg = crate::plans::publish_plan(
                    &draft,
                    &flowres,
                    &clock,
                    &mut plans,
                    &mut ticker,
                );
                say(&mut status, msg);
            }
            UiTool::EstadoToggle => {
                overlays.estado = !overlays.estado;
                say(
                    &mut status,
                    if overlays.estado {
                        "Estado: ON — marcas amarillo->rojo = desgaste; X oscura = via ROTA"
                    } else {
                        "Estado: OFF"
                    },
                );
            }
            UiTool::MaintSet(m) => {
                *maint = *m;
                say(
                    &mut status,
                    match m {
                        crate::economy::Maintenance::Off => {
                            "Mantenimiento OFF: todo se degrada — las vias quietas duran ~3 anos, las cargadas menos de uno"
                        }
                        crate::economy::Maintenance::Base => {
                            "Mantenimiento BASE: las vias tranquilas aguantan; los corredores cargados se desgastan igual"
                        }
                        crate::economy::Maintenance::Total => {
                            "Mantenimiento TOTAL: las cuadrillas cubren casi todo (y cuestan por celda de via)"
                        }
                    },
                );
            }
            UiTool::FoodPolicySet(p) => {
                *food_policy = *p;
                say(
                    &mut status,
                    match p {
                        crate::market::FoodPolicy::Casa => {
                            "Comida: CASA — las ciudades comen primero, se exporta el sobrante"
                        }
                        crate::market::FoodPolicy::Equilibrio => {
                            "Comida: EQUILIBRIO — mitad reservada a exportar, mitad a la racion"
                        }
                        crate::market::FoodPolicy::Exportar => {
                            "Comida: EXPORTAR — el cupo primero; la racion come lo que queda (el hambre frena obreros y crecimiento)"
                        }
                    },
                );
            }
            UiTool::EduSet(e) => {
                techst.edu = *e;
                say(
                    &mut status,
                    format!(
                        "Educacion {}: alfabetizacion {} (hoy {:.0}%)",
                        e.label(),
                        match e {
                            crate::tech::EduLevel::Off => "decae lentamente",
                            crate::tech::EduLevel::Base => "sube despacio",
                            crate::tech::EduLevel::Fuerte => "sube rapido (campana)",
                        },
                        techst.literacy * 100.0
                    ),
                );
            }
            UiTool::FocusSet(f) => {
                let switching = techst.focus.is_some() && techst.focus != Some(*f);
                techst.focus = Some(*f);
                say(
                    &mut status,
                    format!(
                        "Foco nacional: {} — sus tecnologias llegan 2 anos antes a mitad de precio y sus bienes exportan +10%{}",
                        f.label(),
                        if switching { " (cambiado: el foco anterior pierde su ventaja)" } else { "" }
                    ),
                );
            }
            UiTool::AdoptTech(t) => {
                crate::tech::try_adopt(
                    *t,
                    &mut techst,
                    &clock,
                    &mut treasury,
                    &mut ticker,
                    &mut status,
                );
            }
            UiTool::PartitionKindSet(k) => {
                match partitions.active {
                    None => say(
                        &mut status,
                        "Elige una particion primero (Alt+clic con la herramienta Particion)",
                    ),
                    Some(p) => {
                        partitions.list[p].kind = *k;
                        partitions.list[p].color = partition_color(*k);
                        grid.dirty = true;
                        let msg = format!(
                            "{} ahora es {} — {}",
                            partitions.list[p].name,
                            k.label(),
                            k.mods_label()
                        );
                        say(&mut status, msg);
                    }
                }
            }
            UiTool::NewPartition => {
                let n = partitions.list.len() + 1;
                let idx = partitions
                    .create(PartitionKind::Municipio, format!("Municipio {}", n));
                if tool.0 != Tool::Partition {
                    pending.pts.clear();
                }
                tool.0 = Tool::Partition;
                say(
                    &mut status,
                    format!(
                        "Nueva particion: {} — dibuja el limite POR ENCIMA del agua y la frontera: se recorta solo",
                        partitions.list[idx].name
                    ),
                );
            }
        }
    }
}

// === 2b: convert & develop verbs ================================================

/// Convert the area to another kind: derived zones rewrite and development
/// resets — a cane field converted to city is a plan, not a city.
fn convert_area(
    idx: usize,
    kind: AreaKind,
    areas: &mut Areas,
    grid: &mut ZoneGrid,
    status: &mut Status,
) {
    let old_kind = areas.list[idx].kind;
    if old_kind == kind {
        say(status, format!("{} ya es {:?}", areas.list[idx].name, kind));
        return;
    }
    let id = (idx + 1) as u16;
    let z = kind.derived_zone();
    for i in 0..grid.area.len() {
        if grid.area[i] == id {
            if grid.zones[i] != Zone::Road {
                grid.zones[i] = z;
            }
            grid.developed[i] = false;
        }
    }
    let a = &mut areas.list[idx];
    a.kind = kind;
    a.exploit = None;
    a.color = kind_color(kind);
    grid.dirty = true;
    let msg = format!(
        "{} convertida: {:?} -> {:?} (desarrollo reiniciado)",
        a.name, old_kind, kind
    );
    say(status, msg);
}

/// Assign an exploit to an Económica area — PER CELL (director/08): each
/// cell of the footprint qualifies (or not) on the exploit's own acceptance
/// channel, so "a wood área over half a forest yields half a forest". No
/// wholesale conversion: the single best qualifying cell breaks ground as
/// the seed, and growth fills the rest progressively (tick_sim). Feedback
/// always says how much of the footprint qualifies and why a denial denies.
fn develop_area(
    idx: usize,
    e: Exploit,
    areas: &mut Areas,
    grid: &mut ZoneGrid,
    suit: Option<&crate::suitability::Suitability>,
    deposits: &Deposits,
    treasury: &mut crate::economy::Treasury,
    status: &mut Status,
) {
    let a = &areas.list[idx];
    if a.kind != AreaKind::Economica {
        say(
            status,
            format!("{} es {:?}: solo Economica se desarrolla", a.name, a.kind),
        );
        return;
    }
    let id = (idx + 1) as u16;
    let cells: Vec<usize> = (0..grid.area.len())
        .filter(|&i| grid.area[i] == id)
        .collect();
    if cells.is_empty() {
        say(status, format!("{} no tiene celdas", a.name));
        return;
    }
    let name = a.name.clone();
    // Per-cell qualification on the exploit's own channel; the best cell
    // becomes the instant seed (the mill breaks ground where the data is
    // best). Cantera additionally requires a real deposit anchor inside.
    let mut qualified = 0usize;
    let mut best: Option<(usize, f32)> = None;
    if let Some(s) = suit {
        for &i in &cells {
            let sc = s.score(i % grid.cols, i / grid.cols, e.score());
            if sc >= e.floor() {
                qualified += 1;
                if best.map_or(true, |(_, b)| sc > b) {
                    best = Some((i, sc));
                }
            }
        }
    } else {
        qualified = cells.len();
        best = cells.first().map(|&i| (i, 1.0));
    }
    if let Some(dk) = e.deposit_kind() {
        // M9: mines/wells need a matching deposit within reach of the
        // footprint (canteras kept their suitability-channel gate too).
        let has = cells.iter().any(|&i| {
            let p = Vec2::new(
                X0 + ((i % grid.cols) as f32 + 0.5) * CELL,
                Z0 + ((i / grid.cols) as f32 + 0.5) * CELL,
            );
            deposits.in_reach(dk, p)
        });
        if !has {
            say(
                status,
                format!("{} NO acepta {}: no hay yacimiento al alcance", name, e.label()),
            );
            return;
        }
    }
    if qualified == 0 {
        say(
            status,
            format!(
                "{} NO acepta {}: ninguna celda alcanza el {:.0}% (mira la guia {})",
                name,
                e.label(),
                e.floor() * 100.0,
                e.label()
            ),
        );
        return;
    }
    // M2: breaking ground costs capital (one seed cell; growth charges the
    // rest per cell as it fills).
    if treasury.0 < crate::economy::DEV_COST_PER_CELL {
        say(
            status,
            format!(
                "Sin fondos para desarrollar {} (cuesta {} por celda)",
                name,
                crate::economy::fmt_money(crate::economy::DEV_COST_PER_CELL)
            ),
        );
        return;
    }
    if let Some((i, _)) = best {
        treasury.0 -= crate::economy::DEV_COST_PER_CELL;
        grid.developed[i] = true; // the seed
    }
    let a = &mut areas.list[idx];
    a.exploit = Some(e);
    a.color = e.color();
    grid.dirty = true;
    say(
        status,
        format!(
            "{} desarrolla {}: {}/{} celdas aptas ({:.0} km2) — crecera desde la mejor al conectar",
            name,
            e.label(),
            qualified,
            cells.len(),
            qualified as f32 * CELL * CELL
        ),
    );
}

/// Active tool gets a lighter button; hovering brightens slightly.
fn ui_highlight(
    tool: Res<PaintTool>,
    brush: Res<BrushSize>,
    guide_mode: Res<GuideMode>,
    pending: Res<PendingBoundary>,
    snap: Res<SnapMode>,
    overlays: Res<crate::economy::Overlays>,
    partitions_res: Res<Partitions>,
    food_policy: Res<crate::market::FoodPolicy>,
    techst: Res<crate::tech::TechState>,
    maint_res: Res<crate::economy::Maintenance>,
    draft_res: Res<crate::plans::PlanDraft>,
    show_stats_res: Res<crate::plans::ShowStats>,
    mut hover: ResMut<HoverExploit>,
    mut buttons: Query<(&UiTool, &Interaction, &mut BackgroundColor), With<Button>>,
) {
    // Track which Desarrollar button is hovered (drives the glow preview).
    let hovered = buttons
        .iter()
        .find_map(|(t, i, _)| match (t, i) {
            (UiTool::DoExploit(e), Interaction::Hovered | Interaction::Pressed) => Some(*e),
            _ => None,
        });
    if hover.0 != hovered {
        hover.0 = hovered;
    }
    for (ui_tool, interaction, mut bg) in &mut buttons {
        let (base, active) = match ui_tool {
            UiTool::Tool(t) => (BTN_BG, tool.0 == *t),
            UiTool::NewArea(_) | UiTool::NewEconomica(_) => (BTN_BG_NEWAREA, false),
            // Lit while the Area tool is armed (that IS expand mode when the
            // target already exists).
            UiTool::Expand => (BTN_BG_NEWAREA, tool.0 == Tool::Area),
            UiTool::NewDivision => (BTN_BG_NEWDIV, false),
            UiTool::Brush(size) => (BTN_BG, brush.0 == *size),
            UiTool::Wand => (BTN_BG, pending.wand),
            UiTool::SnapToggle => (BTN_BG, snap.0),
            UiTool::Stamp(_) | UiTool::Convert(_) | UiTool::DoExploit(_) => (BTN_BG, false),
            UiTool::NewPartition => (BTN_BG_NEWDIV, false),
            UiTool::Guide(m) => (BTN_BG, *m == *guide_mode),
            UiTool::CongestionToggle => (BTN_BG, overlays.congestion),
            UiTool::FlowsToggle => (BTN_BG, overlays.flows),
            UiTool::LoadToggle => (BTN_BG, overlays.load),
            UiTool::UpgradePort => (BTN_BG_NEWAREA, false),
            UiTool::PartitionKindSet(k) => (
                BTN_BG,
                partitions_res
                    .active
                    .is_some_and(|p| partitions_res.list[p].kind == *k),
            ),
            UiTool::EstadoToggle => (BTN_BG, overlays.estado),
            UiTool::StatsToggle => (BTN_BG, show_stats_res.0),
            UiTool::PlanMetricSet(m) => (BTN_BG, draft_res.metric == *m),
            UiTool::PlanMultSet(k) => (
                BTN_BG,
                (draft_res.mult - crate::plans::PLAN_MULTS[*k as usize]).abs() < 0.01,
            ),
            UiTool::PlanYearsSet(y) => (BTN_BG, draft_res.years == *y),
            UiTool::PlanPublish => (BTN_BG_NEWAREA, false),
            UiTool::MaintSet(m) => (BTN_BG, *m == *maint_res),
            UiTool::FoodPolicySet(p) => (BTN_BG, *p == *food_policy),
            UiTool::EduSet(e) => (BTN_BG, techst.edu == *e),
            UiTool::FocusSet(f) => (BTN_BG, techst.focus == Some(*f)),
            UiTool::AdoptTech(t) => (BTN_BG, techst.has(*t)),
        };
        let color = if active {
            base.lighter(0.18)
        } else if *interaction == Interaction::Hovered {
            base.lighter(0.08)
        } else {
            base
        };
        *bg = BackgroundColor(color);
    }
}
