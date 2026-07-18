# 07 — Convertible space: divisions are born partitioned

> **Partially superseded by [08-political-partitions.md](08-political-partitions.md)
> (2026-07-16, same day):** the Recursos reservoir KIND and the
> partition-converts-wholesale Develop verb are dead — resources are cell
> DATA and only Económica areas exploit them. Born-partitioned, boundary
> carving, growth-inside-boundaries, start state and the rendering rule
> all still stand.

Designed with Toni, 2026-07-16 (conversation on top of
[06-areas-system.md](06-areas-system.md) — 06 stays valid; this SUPERSEDES
its implicit "paint areas onto empty land" framing). The trigger was a
problem the paint-on-blank model can't survive: **the finished game starts
on today's real world** — real cities, real ports, real land use — so the
player never gets blank paper. Their verbs must work on land that is
already assigned.

## The model (locked)

```
country
└─ divisions          (partition — politics)
   └─ areas           (partition — function: Ciudad / Puerto / Económica / Recursos)
      └─ exploitations (FUTURE: farms, wood, mines... built inside areas
                        at data-anchored spots)
```

- **A division is always fully partitioned into areas.** At game start:
  its cities (real footprints), its port if geography gave it one,
  economic areas, and — the key piece — **Recursos as the reservoir
  kind**: all remaining land belongs to coarse Recursos areas that are
  *exploitable but empty for now*. There is no empty space, only
  convertible space. Start state also includes the connecting skeleton:
  roads/rail city ↔ port ↔ towns ↔ neighbouring divisions.
- **Areas are a city-builder abstraction at Vic3 grain.** "Food industry",
  never "bread industry"; "basic minerals", never element-by-element. The
  area is the container. Exploitations inside it (future UI) are where
  depth lives, and depth is a knob: add exploitation types, never
  redesign the system. In the UI an Económica area presents its trait as
  the label (an "Industria" area IS Económica + Industrial).
- **Three data layers, one job each:** the AREA is an object (partition
  member); DEPOSITS/suitability are data (mines, forest, arable quality —
  anchors like the harbor sites); an EXPLOITATION is the future object
  built where area and data agree (cane/coffee where terrain allows, wood
  in real forest, mines at real deposits).

## Player verbs

1. **Develop** a Recursos area: choose what it exploits (cane, coffee,
   quarry...) where terrain/deposit data allows.
2. **Convert** an area to a different kind (repartition).
3. **Carve** a new area out of an existing one by DRAWING A BOUNDARY:
   preset shapes (square, star...) or a polygon by connecting points —
   e.g. trace a river down to its lake so the new city can only ever grow
   along the water, because that line was drawn.
4. **Connect** everything: roads/rail/ports stay free-draw strokes — the
   only things genuinely drawn onto geography.

## Growth & the loop

- A carved area **starts empty** and fills INSIDE its boundary over time,
  driven by attractiveness (laws later: incentivise, force, or neither).
  It may never fill — the ghost city and the boom town are the same
  mechanic. Footprint is decided by the boundary; what grows is the
  developed fraction inside it.
- **Connection is the game.** City businesses need supply → found an
  industry area → it needs a resource area, a port (imports) or a land
  frontier → goods flow along the drawn network to the city (sales) or
  out (export). resource → industry → city/port, every arrow a road
  someone drew.
- Road semantics carry design weight later: a highway THROUGH a city eats
  a slow penalty; the bypass ring is a real decision. (Stroke classes /
  speeds — with the trucks work.)

## Rendering rule (art direction survives the total partition)

Undeveloped Recursos renders as **bare painted terrain** — no ink. The
partition is semantically total but the chart stays calm paper. Ink
arrives with development: developed kinds get pigment, exploitations get
marks, boundaries show under an active tool (and later as faint pen on
hover). Carved-but-empty areas render as dashed boundary ink only,
gaining wash as they fill.

## Start-state data (all already on disk or free)

- OSM (`cuba-latest.osm.pbf`): city footprints (landuse=residential),
  towns, ports, quarries, forests, and the road/rail hierarchy
  (motorway/trunk/primary → initial strokes WITH classes).
- ESA WorldCover: cropland/wetland (also fixes the suitability layer's
  Köppen wetland blindness — Zapata).
- Harbor anchors (suitability.rs) should agree with real OSM ports —
  a good validation, not a conflict.

## What already built carries over

Area objects + kinds/traits (gain a vector boundary polygon; the cell
`area_id` layer becomes its rasterization), suitability (now the growth
gradient inside boundaries AND the develop-gate), harbor/deposit anchors,
guides wash, connection cue (desaturated-until-connected IS "you must
connect it"), endpoint snapping, undo. The brush demotes to boundary
surgery at most; its rules/undo plumbing transfers to the polygon tool.

## Decisions (Toni, 2026-07-16)

- **Initial Recursos partition: Voronoi** (seeded around towns), kept if
  the result reads realistic on Matanzas — swap the generator, not the
  model, if it doesn't.
- **Everything is editable at game start.** No protected areas.
- **Zoom reveal: a division shows its internal partition when it fills
  most of the camera view** (viewport-coverage heuristic, "for now" —
  retune by feel).
