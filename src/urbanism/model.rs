//! Data model: areas, partitions, divisions, exploits, deposits, status (M15.4).

use super::*;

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

    pub(crate) fn label(self) -> &'static str {
        // ASCII only: Bevy's default font renders accents as tofu in UI text.
        match self {
            AreaKind::Urbana => "Urbana",
            AreaKind::Economica => "Economica",
            AreaKind::Puerto => "Puerto",
        }
    }
}

pub(crate) const AREA_KINDS: [AreaKind; 3] = [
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
    pub(crate) fn create(&mut self, kind: AreaKind) -> usize {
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
pub(crate) fn division_color(idx: usize) -> [f32; 3] {
    let h = (idx as f32 * 137.508) % 360.0;
    let l = [0.40, 0.63, 0.51][idx % 3];
    let c = Color::hsl(h, 0.72, l).to_linear();
    [c.red, c.green, c.blue]
}
