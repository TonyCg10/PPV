//! M15.5 — Obras: construcción como flujo (phase-4 §M15.5, the B5 contract
//! in director/discussion/2026-07-18-construction-scale-contract.md).
//!
//! Building stops being instant. Committed road/rail strokes and organic
//! DEVELOPMENT cells enter an **en-obra** state: they become material-demand
//! nodes on the existing flow lattice, exactly the M9 mill-input machinery
//! (per-input Dijkstra, closest source first, consuming lattice capacity —
//! construction traffic congests the network deliberately). Two materials
//! flow in: áridos (from a Cantera) and tablones (from an Aserradero). When
//! a site has received both, it COMPLETES — the cell develops, or the road
//! finally earns its discount and full capacity.
//!
//! The magic "1 celda/día/área" growth rate DIES here: land-transformation
//! speed becomes endogenous (your own logistics), which is the whole answer
//! to "llenar el mapa en muy poco tiempo" at every wealth level.
//!
//! v1 scope (reuse-only, per the ruling):
//!   - DEV obras replace the instant growth-develop in tick_sim; single
//!     "break-ground" seeds (carve auto-seed, the Desarrollar button) stay
//!     instant — política/anchor, not the fill driver.
//!   - ROAD/RAIL obras are created on PLAYER stroke commits. Loader/demo
//!     roads are born built (state setup). An obra way is connective the
//!     moment you draw it (a dirt track) but pays TERRAIN cost and BASE
//!     capacity until paved — the solver gates eff/capn on `building()`.
//!   - Materials come from DOMESTIC Cantera/Aserradero only. Imports through
//!     docks are the spec's falsifier-reactive mitigation (bootstrap
//!     deadlocks) — DEFERRED to the balance pass; a small starting reserve
//!     or dock imports get added there if play shows deadlocks.
//!   - No vehicle/brigade entities, no per-site verbs (the W&R-graveyard
//!     mitigation). A site is a demand node; the solver does the rest.
//!
//! `PPV_BUILD=instant` preserves the headless harness: queue calls apply the
//! effect immediately and never insert a site, so behaviour == pre-M15.5.

use bevy::prelude::*;
use std::collections::HashMap;

use crate::urbanism::{terrain_height_at, ZoneGrid, CELL, X0, Z0};

// === B5 MATTER ANCHORS (first-guess -> balance ledger) =========================
// Game-compressed ~1/100 like road capacity. Priced PER CELL (0.25 km):
// road ~160 t áridos/km => 40/cell; rail ~2x áridos + tablones/km;
// urban/econ dev cell ~50 t (35 áridos + 15 tablones).
pub(crate) const OBRA_ROAD_AR: f32 = 40.0;
pub(crate) const OBRA_RAIL_AR: f32 = 80.0;
pub(crate) const OBRA_RAIL_TB: f32 = 20.0;
pub(crate) const OBRA_DEV_AR: f32 = 35.0;
pub(crate) const OBRA_DEV_TB: f32 = 15.0;

/// What is being built at a site.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ObraKind {
    /// A committed road cell — pays terrain cost + base capacity until paved.
    Road,
    /// A committed rail cell — no rail discount / 8x capacity until laid.
    Rail,
    /// A cell an área wants developed (organic growth; the fill driver).
    Dev,
}

/// One construction site (keyed by grid cell index in `Obras.sites`).
pub struct ObraSite {
    pub kind: ObraKind,
    pub need_ar: f32,
    pub need_tb: f32,
    pub got_ar: f32,
    pub got_tb: f32,
    /// A material source pathed to this site at the last solve (SIN RUTA vs
    /// SIN MATERIALES: reachable-but-dry is a supply problem, not a road one).
    pub reachable: bool,
    /// Tons delivered here at the last solve (the site's t/día).
    pub deliv: f32,
}

impl ObraSite {
    fn new(kind: ObraKind) -> Self {
        let (need_ar, need_tb) = match kind {
            ObraKind::Road => (OBRA_ROAD_AR, 0.0),
            ObraKind::Rail => (OBRA_RAIL_AR, OBRA_RAIL_TB),
            ObraKind::Dev => (OBRA_DEV_AR, OBRA_DEV_TB),
        };
        Self {
            kind,
            need_ar,
            need_tb,
            got_ar: 0.0,
            got_tb: 0.0,
            reachable: false,
            deliv: 0.0,
        }
    }

    pub fn done(&self) -> bool {
        self.got_ar >= self.need_ar - 0.01 && self.got_tb >= self.need_tb - 0.01
    }

    /// Fraction complete over both materials (overlay tint / panel %).
    pub fn progress(&self) -> f32 {
        let need = self.need_ar + self.need_tb;
        if need <= 0.0 {
            return 1.0;
        }
        ((self.got_ar + self.got_tb) / need).clamp(0.0, 1.0)
    }
}

/// Every live construction site. Sparse (a handful of cells at a time), so a
/// HashMap keyed by cell index — its keys double as the "spoken-for" set that
/// stops growth from re-queuing a cell already en obra.
#[derive(Resource, Default)]
pub struct Obras {
    pub sites: HashMap<u32, ObraSite>,
    /// PPV_BUILD=instant: build is instant (harness parity). Queue calls
    /// apply the effect and never insert a site.
    pub instant: bool,
}

impl Obras {
    pub fn from_env() -> Self {
        Self {
            sites: HashMap::new(),
            instant: std::env::var("PPV_BUILD").as_deref() == Ok("instant"),
        }
    }

    /// Is this cell a ROAD/RAIL obra (function gated until paved)? DEV obras
    /// don't gate the lattice — their cell is already a terrain-cost node.
    #[inline]
    pub fn building(&self, i: usize) -> bool {
        matches!(
            self.sites.get(&(i as u32)).map(|s| s.kind),
            Some(ObraKind::Road) | Some(ObraKind::Rail)
        )
    }

    /// Queue an organic development cell (tick_sim growth). Instant mode (or
    /// an already-queued cell) short-circuits — the caller charged the
    /// capital either way.
    pub fn queue_dev(&mut self, grid: &mut ZoneGrid, i: usize) {
        if self.instant {
            grid.developed[i] = true;
            grid.dirty = true;
            return;
        }
        self.sites
            .entry(i as u32)
            .or_insert_with(|| ObraSite::new(ObraKind::Dev));
    }

    /// Queue a road/rail cell (player stroke commit). The cell is already
    /// Zone::Road (a dirt track) — the obra only gates its discount/capacity.
    pub fn queue_way(&mut self, i: usize, rail: bool) {
        if self.instant {
            return; // already functional; nothing to gate
        }
        self.sites.entry(i as u32).or_insert_with(|| {
            ObraSite::new(if rail { ObraKind::Rail } else { ObraKind::Road })
        });
    }

    pub fn len(&self) -> usize {
        self.sites.len()
    }

    pub fn is_empty(&self) -> bool {
        self.sites.is_empty()
    }

    /// Undelivered material across the queue (mat 0 = áridos, 1 = tablones)
    /// — what the M15.6 import order would buy today.
    pub fn shortfall(&self, mat: usize) -> f32 {
        self.sites
            .values()
            .map(|s| {
                if mat == 0 {
                    (s.need_ar - s.got_ar).max(0.0)
                } else {
                    (s.need_tb - s.got_tb).max(0.0)
                }
            })
            .sum()
    }

    /// Distribute IMPORTED tons across sites, nearly-done first (finish
    /// what's closest to opening). Bumps `deliv` so the SIN MATERIALES
    /// edge stays honest on import-fed days. Deterministic order.
    pub fn import_fill(&mut self, mat: usize, mut tons: f32) {
        let mut order: Vec<u32> = self.sites.keys().copied().collect();
        order.sort_by(|a, b| {
            let rem = |i: &u32| {
                let s = &self.sites[i];
                s.need_ar - s.got_ar + s.need_tb - s.got_tb
            };
            rem(a).total_cmp(&rem(b)).then(a.cmp(b))
        });
        for i in order {
            if tons <= 0.01 {
                break;
            }
            let Some(s) = self.sites.get_mut(&i) else { continue };
            let need = if mat == 0 {
                s.need_ar - s.got_ar
            } else {
                s.need_tb - s.got_tb
            };
            let lot = need.clamp(0.0, tons);
            if lot <= 0.0 {
                continue;
            }
            if mat == 0 {
                s.got_ar += lot;
            } else {
                s.got_tb += lot;
            }
            s.deliv += lot;
            tons -= lot;
        }
    }
}

/// Apply every completed site and drop it: DEV -> the cell develops; ROAD/
/// RAIL -> ungating earns the discount + full capacity (the cell was already
/// Zone::Road/rail). Returns (completed count, any site still starving).
/// Called from day_tick after the solve (it holds grid + ticker).
pub fn finalize_obras(obras: &mut Obras, grid: &mut ZoneGrid) -> (usize, bool) {
    let mut done_cells: Vec<u32> = Vec::new();
    let mut starving = false;
    for (&i, s) in obras.sites.iter() {
        if s.done() {
            done_cells.push(i);
        } else if s.deliv <= 0.01 {
            // Pending but got nothing this solve: SIN MATERIALES (or SIN RUTA).
            starving = true;
        }
    }
    let completed = done_cells.len();
    for i in done_cells {
        if let Some(s) = obras.sites.remove(&i) {
            let iu = i as usize;
            match s.kind {
                ObraKind::Dev => {
                    grid.developed[iu] = true;
                    grid.dirty = true;
                }
                // The way was connective all along; completion just resets
                // wear (fresh asphalt/track) so it starts pristine.
                ObraKind::Road | ObraKind::Rail => {
                    grid.wear[iu] = 0;
                    grid.dirty = true;
                }
            }
        }
    }
    (completed, starving)
}

/// "Obras" overlay: a hatch tick per construction site, dim-to-bright with
/// progress (a graphite start climbing to warm chart-light near done), so
/// building reads on the map without selecting anything. Bounded gizmo bill.
pub(crate) fn draw_obras(
    show: Res<super::Overlays>,
    obras: Res<Obras>,
    grid: Res<ZoneGrid>,
    mut gizmos: Gizmos,
) {
    if !show.obras || !grid.ready || obras.is_empty() {
        return;
    }
    let mut drawn = 0;
    for (&iu, s) in obras.sites.iter() {
        drawn += 1;
        if drawn > 8000 {
            break; // gizmo budget
        }
        let i = iu as usize;
        let (c, r) = (i % grid.cols, i / grid.cols);
        let p = Vec2::new(X0 + (c as f32 + 0.5) * CELL, Z0 + (r as f32 + 0.5) * CELL);
        let h = terrain_height_at(&grid, p.x, p.y) + 0.13;
        let ctr = Vec3::new(p.x, h, p.y);
        // Starving sites (no delivery) read cool grey; supplied ones warm up.
        let t = s.progress();
        let color = if s.deliv <= 0.01 {
            Color::srgb(0.55, 0.55, 0.52)
        } else {
            Color::srgb(0.72 + 0.24 * t, 0.60 + 0.18 * t, 0.30)
        };
        // A small construction "cross-hatch" caret (distinct from the wear X).
        gizmos.line(ctr + Vec3::new(-0.09, 0.0, 0.06), ctr + Vec3::new(0.09, 0.0, 0.06), color);
        gizmos.line(ctr + Vec3::new(0.0, 0.0, 0.06), ctr + Vec3::new(0.0, 0.0, -0.06), color);
    }
}
