# Construction scale: the object-abstraction contract + obras as flow

- **Opened:** 2026-07-18 · **Status:** applied
- **Question:** What does one road / one cell / one stroke *represent*, and
  what paces the player's ability to build? Today filling the map is
  interaction-speed: a 100 km stroke is 2 seconds of drag, a city grows
  6.25 ha/DAY. Toni: "una carretera parece ocupar kilómetros de ancho —
  bien como abstracción, pero hay que definir cuál tamaño es esa
  abstracción y con ello balancear la capacidad de construir."

## Discussion

### The math nobody had done together (agent, session opener)

Cell = 0.25 km → **1 celda = 6.25 ha**. What the shipped systems imply:

| Object | In-game | Real-terms | Verdict |
|---|---|---|---|
| Urbana dev cell | 60 hab | ~960 hab/km² | Plausible (census matched 330k vs 396k) |
| Road ink | cartographic width | "kilómetros de ancho" | Cosmetic — map language, keep |
| Road sim cell | 250 m corridor | right-of-way corridor | Defensible abstraction, keep |
| Road capacity | 250 t/día/cell | ~1/50–1/100 of a real road | Game units, coherent enough |
| Urban growth | 1 celda/día/área | ~23 km²/año per town | **~100× real — the fill driver** |
| A stroke | 100 km in one drag | an intercity highway, instant | Only money gates it |

Diagnosis: **prices got anchors (B2, tools/11) but space and time never
did.** Population ~real, tonnage ~1/3, road capacity ~1/50, land
transformation ~100×. Each system picked its own scale; the player verb
eats territory at a rate that corresponds to nothing.

### Counter-case for the status quo (stated first-class)

M5.5's three walls were BUILT against map-filling — blanketing already
doesn't pay (empty homes, cupo lleno, marginal yield), and money already
gates roads ($3M for 100 km > starting treasury). Maybe the problem is
aesthetic, not mechanical.

**Why it fails:** (1) money stops braking the moment the economy runs a
surplus — late game builds a trans-island highway in a frame; TIME is the
only brake that always works, and construction time doesn't exist. (2) It
breaks the pillar fantasy: if transforming a province is 10 minutes of
interaction, governing feels like painting. The spatial friction IS the
game we said we wanted.

**What survives from the status quo:** the 0.25 km ONE GRID (a corridor
abstraction is fine; regenerating the pipeline for object realism is cost
without fun) and the cartographic ink (presentation, not sim).

### The pacing-lever options

- **(a) Money only** (status quo + higher costs): cheap; fails late game;
  zero spatial texture.
- **(b) Construction as process**: national build rate (X km/día, Y
  celdas/día), visible "en obra" queue. Passive brake — the player only
  *waits*. Agent originally recommended (b) now + (c) later.
- **(c) Construction consumes materials**: obras are demand nodes on the
  existing flow lattice — cantera (áridos) + tablones flow to the site,
  progress ∝ delivered. Endogenous brake: your build speed is your own
  logistics. Also fixes a dangling thread: **cantera and tablones
  currently have no internal consumer** (export-only).

### The fight over (b)-first vs (c)-first

Agent's case for (b)-first: (c) is a new system after the design freeze;
(b) is mere pacing tuning; ship the balance pass sooner. **Toni overruled:
"quiero la (c) desde el inicio."** His case, which the agent accepts as
stronger on reflection: (b)→(c) means paying the pacing calibration
TWICE (M15.6 would tune (b)'s rates, then (c) would invalidate them —
exactly the mid-course-rebalance mistake the iteration discipline
exists to prevent); and (c)-v1 is barely bigger than (b) because the
machinery already exists (M9 mills are demand-nodes-with-inputs; an obra
is a mill whose output is infrastructure). The freeze exists to prevent
drift, not to force building the wrong thing twice — and this blocks the
next milestone (the balance pass would calibrate a construction economy
that doesn't exist yet), which is the ONE sanctioned reason to act on a
design doubt. *(Agent objection recorded per rules-of-engagement #6;
overruled; committed.)*

### Objections to (c) itself (must be answered by the design)

1. **W&R graveyard — micromanagement hell.** Mitigation: NO vehicle/brigade
   entities, no per-site verbs beyond cancel. A site is a demand node; the
   solver does the rest. Trucks stay sampled animation.
2. **Bootstrap chicken-and-egg:** building the first road to a stranded
   cantera needs materials that need roads. Mitigations: the OSM start
   network is born built; materials are IMPORTABLE through docks via the
   M7 channels (degrade-never-zero — an island without quarries builds,
   expensively); short obras reachable through the abstract-street lattice
   work without new roads.
3. **Dead time — waiting for materials with nothing to do.** This is the
   falsifier to watch (below).
4. **Harness breakage:** every headless test assumes instant build.
   `PPV_BUILD=instant` preserves the regression harness.

### Pillar test

"Does this make the player look at the terrain and decide?" — strongest
pass of any T0 candidate: where is my cantera, which route will the
aggregate ride, does building the road congest the road I'm building
from. Construction becomes a flow problem ON the map, not a menu.

## Verdict

**(c) from the start — construcción como flujo — preceded by a written
spatial/temporal anchors contract ("B5") that the balance pass then tunes
against.** Confidence: high on the mechanism (pure reuse of shipped
machinery), low on every number (first-guess → balance ledger, spent in
the renumbered balance pass).

### The B5 contract (anchors — numbers are first-guess, ledger-bound)

- **Space:** 1 celda = 6.25 ha. Urbana dev cell ≈ 60 hab (implicit,
  census-validated). Road/rail cell = a 250 m transport corridor. Ink
  width is presentation.
- **Time:** 1 tick = 1 día (unchanged). **Pacing anchor: transforming a
  municipio ≈ 1–2 game years; a 50 km intercity road ≈ 6–12 game months
  on healthy supply.** THE number the feel session tunes.
- **Matter (game-compressed ~1/100 like road capacity):** road ≈ 160 t
  áridos/km; rail ≈ 2× áridos + tablones/km; urban/econ dev cell ≈ 50 t
  (35 áridos + 15 tablones). Derived so a modest dedicated cantera
  (~40 t/día) meets the pacing anchor; sanity vs real (~15,000 t/km
  highway) ≈ 1/100, coherent with the capacity compression.
- **Growth:** the magic "1 celda/día/área" DIES — organic growth cells
  enter obra like everything else; the growth rate becomes
  materials-throttled (endogenous), not a constant.
- **Politics stays free:** carving boundaries/partitions/divisions remains
  instant and free (política, not concrete). Only roads, rail and
  development become obras.

### Obras v1 shape (reuse-only)

En-obra state on committed strokes + development cells → sites are
material-demand nodes exactly like mill inputs (per-input Dijkstra,
closest source first, consuming lattice capacity — construction traffic
congests the network, deliberately). Progress = delivered/required;
money charges as today (the wage abstraction). Imports fill shortfalls
through dock throughput + standing orders. Obreros-at-obras (commuted
labor gating build speed) is a NOTED v2 candidate, not v1. Legibility
per the buttons rule: "Obras" overlay in Capas, site hatch on the map,
select-panel lines (llegado/required, t/día, SIN MATERIALES vs SIN
RUTA), ticker OBRA TERMINADA / OBRAS SIN MATERIALES, chip count.
`PPV_BUILD=instant` for the harness.

### Falsifiers (rule 5)

- Feel session shows waiting-as-dead-time (nothing to decide while obras
  run) → add a priority verb, or retreat to (b) rates as floor under (c).
- Bootstrap deadlocks common in normal play → add a small national
  "acopio" starting buffer.
- Obras traffic makes congestion unreadable → constructions get their own
  truck tint / toggle.

## Open threads (raised this session, NOT ruled — do not treat as settled)

- **Debt ruling** (ledger #11): agent argues (a) "unpaid bill =
  undelivered service that day" over the drafted (b) interest+austerity;
  pending Toni, first step of the balance pass.
- ~~**Smoke-vs-feel split**~~ — **RULED 2026-07-18 (Toni: sí), applied:**
  the balance pass now runs a ~30-min mechanical smoke session (click
  every never-live-verified interaction once, bugs → fix NOW) BEFORE the
  feel session, so feel data stays clean. Phase-4 M15.6 steps 3/4.
- **Island-scale start state hole:** no milestone extends the start state
  from Matanzas to whole Cuba, but T0's exit says "starts Cuba"; the
  fixed-value knobs (treasury, world caps, tech costs) can only be final-
  tuned at that scale.

## Roadmap instructions

1. `dev/phase-4-t0-island-works.md`: insert **M15.5 — Obras: construcción
   como flujo** (the v1 shape + B5 contract above) BEFORE the balance
   pass; renumber the balance pass **M15.5 → M15.6** and add to its
   sweep: obras pacing measurement against the B5 anchor (municipio
   transform time, 50 km road time). Obras ships with first-guess
   numbers deposited to the balance ledger like every other system.
2. `CLAUDE.md` §5 header + §8: next = M15.5 obras, M15.6 balance pass,
   then M16.
3. This doc's Open threads stay open — resolve inside M15.6 step 1
   (debt) and its session structure (smoke split, island scale).
