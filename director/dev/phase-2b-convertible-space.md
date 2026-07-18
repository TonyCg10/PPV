# Phase 2b — Convertible space ✅ SLICE SHIPPED 2026-07-16 (Matanzas)

All four milestones below landed in one push (tools/10 +
src/startstate.rs + urbanism.rs 2b rework + shader pen/reveal). Verified
end-to-end via PPV_DEMO on the real start state: star city carved on
Cárdenas farmland → stroke snapped to Cárdenas → "Campo de El Castillito"
developed as caña → growth ticks filling the star. Notes vs plan:
- Growth's whole-network capacity check was removed (start-state scale
  froze it); the boundary is the cap until trucks bring real flows.
- Old unfed-red tint retired; supply gates growth only.
- No WorldCover needed: OSM alone carried the slice (wetlands included).
- Exit criterion (the Matanzas play session) is PENDING — Toni's hands.
- Post-slice polish (same day): roads PLUG into city-kind areas (clip on
  both player strokes and OSM loader; partitions remain crossable — future
  building objects will auto-connect at plugs); stutter fixes (incremental
  road-DF stamping, bbox'd sim + paint rewrites, persistent comp buffer,
  quantized brush uniform); contrast pass (division lightness cycling +
  stronger wash/border, wide campo colour spread + reveal-gated parcel
  tint + darker partition pen).

Implements [../07-convertible-space.md](../07-convertible-space.md) on top
of the shipped 2a stack. Sits BETWEEN 2a (painting revamp) and phase-2
trucks — so the fun-loop phase lands on a real skeleton (real Matanzas,
real roads) instead of demo blobs. 2a's exit play-session still gates
entry: brush/wash/snap feel transfers directly to boundary-drawing feel.

## M1 — Polygon boundary tool

Areas become vector-boundary objects: draw a closed polygon by connecting
points (click vertices, close on first point or double-click), or stamp a
preset shape (square, star; scale/rotate before commit). Enclosed cells
assign to the new area (`area_id` layer = rasterization of the polygon);
existing M4 rules/undo/validity plumbing transfers. Brush demotes to
boundary surgery (or hides). Boundary renders as crisp pen ink (the
division-border recipe, player-authored).
DoD: carve the river-lake city — trace a polygon along a river to its
lake, commit, area assigns exactly inside the line, undoable.

## M2 — Growth inside the boundary

Carved areas start EMPTY (dashed boundary ink only). A fill fraction
grows over time — gated on connected (M5 cue) and fed, spreading along
the suitability gradient inside the boundary; paint wash intensity =
fill. May stall at any fraction (attractiveness laws come much later).
DoD: the carved city visibly fills from its road gate along good land;
disconnect it and growth stops.

## M3 — Real start state (Matanzas is the test)

New pipeline script (tools/10): OSM city footprints/towns/ports/quarries/
forests + road-rail hierarchy (with stroke classes) + WorldCover cropland/
wetland → a division born partitioned: Ciudad/Puerto areas at real spots,
the Recursos reservoir split by VORONOI around towns (decision in 07 —
judge realism on Matanzas, swap generator not model if it reads wrong),
initial RoadNetwork strokes. Partition boundaries reveal when a division
fills most of the viewport (07 decision).
WorldCover also patches suitability's wetland blindness (Zapata).
DoD: zoom into Matanzas at game start — real city, real port (agreeing
with the harbor anchor), towns, connecting roads; the countryside is
Recursos-empty rendering as calm bare terrain.

## M4 — Develop & convert verbs (thin slice)

Select a Recursos area → develop: pick an exploitation the data allows
(cane/coffee by suitability, wood in forest, quarry at deposits — stub
depth: one or two types). Convert: reassign an area's kind. Both feed the
existing derived-zone sim until trucks replace it.
DoD: turn a Matanzas Recursos area into cane, convert another into
Económica-Industrial, chain resource → industry → city over real roads
(sim components, pre-trucks).

**Exit criterion:** the Matanzas session from 07 — carve a city bounded
by real geography, connect it off the real network, found an industry fed
by a developed resource area — all on the real start state. Then trucks
([phase-2-fun-loop.md](phase-2-fun-loop.md)) animate the flows.
