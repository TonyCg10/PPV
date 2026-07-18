# 08 — Political partitions: resources are data, only Económica exploits

Designed with Toni, 2026-07-16 (second session — the first Desarrollar
play-test exposed the flaw). This SUPERSEDES two pieces of
[07-convertible-space.md](07-convertible-space.md): **Recursos as a
reservoir area kind** and the **partition-converts-wholesale develop
verb**. Everything else in 07 stands: divisions born partitioned,
boundary carving, growth inside boundaries, real OSM start state, the
bare-paper rendering rule.

## The trigger (a real bug that is really a model bug)

Carve a huge partition, Desarrollar → Madera: the ENTIRE partition
converts to wood exploitation even though real forest covers a small
corner of it. `develop_area` gates on the partition AVERAGE and then
flips every cell — wholesale conversion cannot survive big partitions.
The fix is not a better gate. The fix is admitting that "resource area"
is the wrong object: **resources are finite and static — they are DATA
on cells** (forest cover, arable soil, deposits, harbors), not something
a player can declare into existence by drawing a boundary around land.

## The model (locked)

```
country                (Paradox-level management: laws, budget — future)
└─ division            (political: province / state / autonomy)
   └─ partition        (political: metro, urban, peripheral,
                        municipality, countryside — "a division inside
                        the division")
      └─ area          (functional: Urbana / Puerto / Económica —
                        ALL are input→output LEDGER units)
         └─ inner económica (MIXED areas: industry, business, tourism…
            growing INSIDE a host area — future UI, base logic day one)
```

- **One mechanism, three political levels.** Division gameplay we already
  have; a partition is the SAME liquid-map layer one level down (a u16
  id per cell that the owner paints/repaints, objects with name, kind,
  modifiers). You play at country, division, or partition zoom.
- **Partition kinds are political/urbanistic** (metro, urban, peripheral,
  municipality, countryside...), NEVER economic. There is no Recursos
  kind at any level.
- **Areas live inside partitions** and are functional: Urbana (was
  Ciudad), Puerto, Económica.
- **Every area is the SAME economic object: inputs → outputs → profit.**
  The kinds differ only in their default ledger: Urbana holds citizens
  who work and pay taxes; Puerto turns trade flows into commerce;
  Económica exploits resources (cane soil, real forest, quarry deposits
  — the suitability/deposit/splat data, checked PER CELL under its
  footprint), manufactures, or provides services. Output scales with
  what is actually inside the footprint — a wood área over half a forest
  yields half a forest, never "the whole partition is wood". Every
  ledger (I/O requirements, jobs, logistics/infra demands, benefits)
  rolls up to the containing partition and division. The rich economic
  UI is FUTURE; at data level it is one object + its flows.
- **Areas can be MIXED (future UI, base logic day one).** Click an
  Urbana and grow an económica INSIDE it — industry, business, tourism…
  — and the same for Puerto and Económica hosts. An inner área is just
  an area whose HOST is another area instead of raw partition land: its
  cells must stay inside the host footprint, and its ledger contributes
  through the host. Base logic = a uniform ledger on every area + an
  optional host relation (parent area id); the verbs and UI come later.
- **Undeveloped land is not an area.** It is land: terrain + resource
  data, the potential the map shows through guides. The 07 rendering
  rule survives unchanged — calm bare paper until development earns ink.

## Repartitioning & admin cost (same verb as divisions)

Repainting a partition IS the division repaint mechanism one level down —
already built, no new tech. What's future is the INCENTIVE to use it:

- **Admin cost scales with content, not area.** A huge empty countryside
  partition is cheap to administer; the same land wrapped around a
  metropolis piles administration penalties. A city that outgrows its
  partition PRESSURES the player to redraw — grant it more land, or
  split it out as its own metro partition. (The need for this is a much
  later feature; the verb exists day one.)
- **Redrawing moves nothing physical — it moves LEDGERS.** Resources are
  unowned cell data: a forest in the transferred land stays where
  geography put it. What changes hands are the developed AREAS on those
  cells, and an área is an accounting unit: its input/output
  requirements, jobs, logistics/infrastructure demands and benefits all
  ROLL UP to the partition and division that contain it. Redraw a
  boundary over a developed económica and the old container loses those
  numbers, the new one gains them — same country, but this is exactly
  what makes one partition rich and its neighbour poor, and what creates
  division-level disparities at country zoom. Repartitioning is an
  economic decision wearing political clothes. (Implication for the data
  model: aggregate stats are computed PER POLITICAL UNIT by summing the
  areas inside; areas need partition_id alongside division_id.)
- **Each political level gets its own levers** (future): country-level
  mechanics like free intramarket vs controlled market; divisions and
  partitions get analogous policy knobs at their scale. Same pattern —
  one mechanism per concern, repeated per level.

## What dies / what survives

Dies:
- `AreaKind::Recursos` and land-cover-as-areas (bosque / humedal / campo
  objects). Forest and wetland truth lives in the splat + suitability
  data, where it always was.
- Develop-the-whole-partition (average gate, wholesale cell flip).
- The campo Voronoi reservoir as AREAS — it may survive as countryside
  PARTITIONS (the polygons are still good).

Survives (re-aimed, not rebuilt):
- Boundary carving — now carves partitions AND urban/económica areas.
- Suitability + deposits + guides: they were always the data layer; now
  they are THE resource system and the per-cell develop gate.
- Growth inside boundaries, connection cue, endpoint snapping, undo.
- Start state (tools/10): same extracted polygons, new roles — real
  cities → Urbana areas inside urban/metro partitions; ports → Puerto;
  forests/wetlands → pure data (already in the splat); campo Voronoi →
  countryside partitions; roads/rail unchanged.

## Migration sketch (order, not schedule)

1. **Data model:** a partition layer (u16 per cell, like divisions) with
   political kinds; `AreaKind` shrinks to Urbana / Puerto / Económica;
   `Exploit` moves onto Económica areas; every `AreaDef` gains the
   uniform ledger fields (inputs, outputs, jobs, logistics demands —
   plain data, no sim yet), a `partition_id`, and an optional
   `host_area_id` for mixed areas.
2. **Start-state remap** (tools/10 + startstate.rs): emit partitions and
   areas per the new roles above.
3. **Develop verb:** found an Económica area (carve it inside a
   partition), choose its exploit — gated and filled PER CELL by the
   acceptance data (the per-exploit glow channels already compute this).
4. **UI:** selectors follow the hierarchy (division / partition / area),
   same separated-concerns layout as the Guia panel.

## Decisions (Toni, 2026-07-16 — sync review on the Matanzas example)

- **City anatomy:** a city (Cárdenas) is an Urbana AREA (real footprint)
  inside an urban/metro PARTITION that is bigger than the footprint. The
  partition carries only political modifiers; founding a city = carving
  an Urbana area. Partitions never gate anything physical.
- **Start-state remap confirmed:** bosque/humedal objects dissolve into
  cell data (the splat already holds it); campo Voronoi polygons become
  countryside partitions; real city footprints → Urbana areas; ports →
  Puerto areas.
- **Depletion is a later knob.** "Finite and static" means the LOCATION
  is fixed by data; for now output is steady. Mines running out / forest
  shrinking is a future dial, not day-one scope.
- **Económica fills progressively** inside its boundary, like cities:
  qualifying cells develop over time, seeded at road touch points —
  development earns ink gradually (no instant fill).

## Guiding-rule check

The map decides more, not less: WHERE the forest, soil and deposits sit
now determines where Económica areas are worth founding — the player
looks at the terrain (through the guides) and commits a boundary to it.
Politics (partitions) and economics (areas over data) stop being the
same object, which is exactly the separation the country/division layer
already proved.
