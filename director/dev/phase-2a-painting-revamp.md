# Phase 2a — Painting & placement revamp ▶ CURRENT

Toni, 2026-07-15: *"right now it's literally a paper where you just paint —
that makes a mess of placement and connections. Revamp and tune that
first."* This sub-roadmap turns free-painting into GUIDED composition (the
first pillar of [../06-areas-system.md](../06-areas-system.md)). Fresh-
session note: read CLAUDE.md §5 + director/06 first; everything below builds
on the shipped stack — one 0.25 km grid (`src/urbanism.rs`), smooth paint
maps (`PaintMaps`: zones/divisions RGBA + road stroke DF), vector road
strokes (`RoadNetwork`), single-piece renderer (`src/terrain/region.rs`),
paint rendering in `terrain_fragment.wgsl` section 5b.

## M1 — Areas as objects (data model + minimal UI) ✅ DONE 2026-07-15

Replace cell-enum zoning with **Area entities** (the divisions mechanism,
one level down): `AreaDef { name, kind: Ciudad|Economica|Recursos|Puerto,
traits: bitflags (empty in M1), division_id, growth: Organico|Planificado }`
+ a per-cell `area_id` layer painted like divisions. Toolbar: "+ Área" →
pick kind → paint into the ACTIVE area; area list swatches; rename later.
Zone enum survives only as a derived view for the old sim until M-growth.
DoD: create three areas of different kinds, paint them, colours/kind render
distinctly via the smooth-paint path.

**Shipped:** toolbar has one "+ <kind>" creator per kind, keys 1–4
select-or-create the latest area of a kind, per-area swatches (kind hue +
wobble). Sim growth inherits the grown-from cell's area (organic growth
already extends the AREA). Verified with PPV_DEMO (3 kinds painted, data
checked via PPV_DUMP_AREAS, colours distinct in-game). Note for M3/M4: a
1-cell Puerto is nearly invisible under the shore stroke — anchors fix it.

## M2 — Suitability layer (the map's opinion) ✅ DONE 2026-07-16

Per-cell scores computed once in `build_grid` from data already loaded:
- `buildable`: land + low slope (heightmap corners) + not wetland biome.
- `farmable`: flatness + biome (savanna/grass high, forest medium, wetland low).
- `harbor`: water cells scored by shelter (enclosure of coast SDF) + depth,
  clustered into ANCHOR SITES (Havana/Santiago bays must emerge top-tier).
- `scenic`: beach flag + coast proximity (tourism later).
Stored as Vec<f32> + packed into ONE RGBA guide texture (channel per score).
DoD: PPV_DUMP-style debug export confirms sane maps; Havana + Santiago are
the top harbor anchors.

**Shipped** as `src/suitability.rs` (own module, runs once after grid+rasters
load, ~0.3 s). Deviations that matter: scores stored as u8 (the RGBA image
bytes ARE the table; Vec<f32> ×4 = 160 MB at 10M cells) with
`Suitability::score()` returning f32. Harbor needed three hard-won moves —
score SDF-water not the allTouched sim mask (it shreds pocket bays), full-res
SAT windows not a coarse grid (majority-downsampling erases Havana before it
can score), porous ocean flood (entrance channels are sub-cell). 12 anchors,
all real bays, Havana + Santiago both emerge untouched by hand. Ranking note:
score orders by pure shelter geometry, so the huge eastern lagoon bays
outrank tiny-but-legendary Havana (#11 of 12) — presence is what M3/M4
consume; revisit ranking only if ghost-anchor prominence ever uses it.
Caveat for later: Cuba's splat has no flooded biome (Köppen is climate-only),
so Zapata swamp reads buildable/farmable — wants a land-cover raster
(ESA WorldCover) in the pipeline someday.

## M3 — Guides: the chart advises ✅ DONE 2026-07-16

**Shipped:** guide texture + uniforms (guide/brush/anchors) on the shared
region material; `suitability::update_guides` drives them from the selected
tool with change-gated writes. Wash = PALE graphite hatching where the score
is LOW (dark graphite vanished on dark forest pigment — hard-won); 45° lines
melt to flat wash when subpixel. Puerto keeps wash off and shows dashed ink
anchor circles instead; brush ring tints red on invalid cells. PPV_GUIDE
env forces a kind for screenshots. Mine-deposit ghosts still stubbed (no
deposits exist yet).

- Tool/kind selected → **suitability wash** overlay: pencil-shading style
  (new shader ingredient sampling the guide texture channel, gated by a
  uniform; only while painting — calm, purely visual, no numbers).
- **Ghost anchors**: harbor sites (and stub mine deposits) always drawn as
  dashed ink circles when Puerto/Recursos selected.
- **Brush ring**: cursor-centred circle (uniform-driven shader ring) showing
  brush size and valid/invalid tint.
DoD: selecting Ciudad visibly shades good city land; Puerto shows the bay
anchors; painting against the guide still allowed (advise, never block).

## M4 — Painting feel & rules ✅ CODE-COMPLETE 2026-07-16 (feel needs play)

**Shipped:** brush 1/3/7 cells (B cycles, o1/o3/o7 buttons, ring resizes);
rules — land always, Puerto within anchor radius + 1.5 km, Recursos needs
farmable ≥ 0.30, Shift overrides everything but land (deliberate bad
placement); Ctrl+Z undoes the last drag (paint + its auto-tidy as ONE
action) or road stroke; auto-tidy closes gaps with ≥3 same-area neighbours
in two passes on release. NOT undoable yet: right-click road-stroke
removal. The "feels tidy" DoD verdict belongs to a real play session.

- Brush sizes (1/3/7 cells, keys or UI), soft edges by default.
- Placement rules per kind: areas only on land; Puerto only within an anchor
  radius; Recursos-farm needs farmable floor (override with a held key =
  deliberate bad placement, per design).
- Undo: last stroke/area paint action (roads already erase per stroke).
- Auto-tidy: painting the same area over a gap ≤1 cell closes it (no
  swiss-cheese areas); tiny orphan blobs (<N cells) get absorbed or warned.
DoD: composing city+farm+port on the Havana coast feels tidy by default;
making a mess requires intent.

## M5 — Connection feedback (bridge to trucks) ✅ DONE 2026-07-16

**Shipped:** stroke endpoints magnet-snap (0.5 km) to road vertices first,
then area-cell centres (verified: demo endpoints offset 0.4 km get pulled
onto the city/port); unconnected areas render desaturated-grey at lower
alpha until a stroke vertex lands on/beside one of their cells (recomputed
at 1 Hz in tick_sim). Trucks can now read `RoadNetwork.paths` + area
touch-points as routes. Shader lesson from the ghost/brush rings: never
call fwidth inside non-uniform control flow — phantom dotted circles.

- Road stroke endpoints magnet-snap to areas and existing roads (~0.5 km).
- Areas render a subtle "unconnected" cue (desaturated wash or dashed ring)
  until a road stroke touches them.
- (Sets up trucks: `RoadNetwork.paths` + area endpoints = routes.)
DoD: the Havana composition reads connected/unconnected at a glance.

**Exit criterion for 2a:** a 10-minute session placing areas + roads around
Havana produces a composition that LOOKS planned (guided, tidy, connected)
without the player fighting the tools. Then → trucks
([phase-2-fun-loop.md](phase-2-fun-loop.md) step 1).
