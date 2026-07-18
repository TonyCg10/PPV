# 06 — The Areas system: building a country division by division

Designed with Toni, 2026-07-15. This is the CORE GAME DESIGN — the fun
foundation ("it's actually fun in foundation, doesn't need too much
testing"). It replaces the toy City/Farm/Port cell tools with the real loop.

## The fantasy

Each division feels like a world you compose. The map proposes (terrain,
rivers, bays, deposits), the player disposes (areas, connections, growth),
the country remembers (everything painted persists and interacts).
Hierarchy: **country → divisions (politics) → areas (function) → networks
(connection)**.

## 1. Terrain = opportunity cost (the foundation)

Every cell gets a **suitability score per use**, derived from data we
already have: slope (heightmap), water access (coast SDF), rivers, biome,
elevation, scenic value (beach flag, coast proximity). The same perfect
plain is prime farmland AND the cheapest city site; the river mouth is a
port AND a tourist bay — every placement has a price in foregone
alternatives. Real geography is the content; no scripted spots.

## 2. Areas: kind + traits (mixing without explosion)

An **Area** is a painted, named object (same liquid-map mechanism as
divisions, one level down): belongs to a division, has a KIND and stackable
TRAITS:

| Kind | Placement | Traits (stack freely) |
|---|---|---|
| **Ciudad** (residential base) | free-form | Comercial, Turística, Industrial-ligera |
| **Económica** | free-form | Industrial, Comercial/Mercado, Turística |
| **Recursos** | **anchored**: farms by soil suitability, mines at fixed deposits, forestry in forest biomes | Exportadora, … |
| **Puerto** | **anchored**: harbor candidate sites only (sheltered deep bays — Havana, Santiago; geography-derived) | Comercial, Industrial, Turístico (cruceros/marina) |

Examples: economic district inside a city = Económica painted within Ciudad
(Comercial trait); Varadero = Puerto+Turístico beside Económica+Turística
with Residencial pockets. Anchored kinds make the early game legible (clear
opportunities to connect); free kinds make the late game expressive.

## 3. Growth: organic vs planned

- **Organic**: area expands on its own along suitability gradients when fed,
  connected and demanded. Cheap, slow, natural-looking shapes (grows via the
  smooth-paint blobs — blending is automatic).
- **Planned**: player pays to expand NOW (bigger industrial park, or an
  entire pre-built city). Fast, expensive — and if demand never comes, you
  own a **ghost city**. A failure state you chose: perfect head-of-state
  material.

## 4. Guides: the chart advises (calm planning UX)

Select a tool → the map itself starts advising, in-period:
- **Suitability wash**: soft pencil-shading overlay (surveyor's annotations
  on the chart) showing where this use thrives.
- **Ghost placeholders**: dashed outlines at the best nearby sites ("a city
  would thrive here"); harbor anchors and deposits are always ghosted.
- **Road corridor preview**: pick endpoints → ghost route along the
  terrain-cost-aware path before committing (delivers "road cost by terrain"
  as UX, not punishment).
Guides advise, never block — you can still build your ghost city in a
swamp, deliberately.

## 5. Connection is the spine

Nothing functions unfed/unconnected (roads as vector strokes — shipped;
rail later; ports as network endpoints). Trucks make it legible. Areas give
the network purpose; the network gives areas life.

## Build order (v1 cut — keep every system shallow)

1. **Trucks on road strokes** (connection legibility — already half-built:
   strokes ARE routes).
2. **Suitability layer** (per-cell scores from existing rasters) + the
   suitability wash overlay.
3. **Areas v1**: kinds only (no traits yet), organic growth along
   suitability, harbor anchors for Puerto, deposits stubbed for Recursos.
4. **Planned growth + money** (ghost-city risk).
5. **Traits/mixes + area inspector UI.**
6. Rail, later.

Open questions (decide by playing): how demand is modelled (per-division
population vs global); whether areas can span divisions (proposal: no);
minimum area size; whether guides show numbers or stay purely visual
(proposal: purely visual — calm).
