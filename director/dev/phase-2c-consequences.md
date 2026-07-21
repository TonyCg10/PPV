# Phase 2c — Consequences (the game arrives)

Created 2026-07-17 from two applied discussions:
[../discussion/2026-07-17-core-fantasy-rethink.md](../discussion/2026-07-17-core-fantasy-rethink.md)
(tiered geopolitics, routing = substrate exit gate) and
[../discussion/2026-07-17-feature-stack.md](../discussion/2026-07-17-feature-stack.md)
(the five fights, fuel reserve, player-authored plans).

The code has nouns and verbs; this phase adds the missing category:
**consequences**. Each milestone consumes the one before it — do not
reorder. Two design rules govern everything here:

> **"You can do your own, but the game always helps you"** — every assist
> suggests, never does.
> **"Scarcity degrades, never zeroes"** — shortage slows the country,
> nothing ever freezes.
> **"The game never says no — the world says no"** (added 2026-07-18
> with M5.5): no fences, no hard limits on player action. Bad ideas
> (the gigafarm) are ALLOWED, warned about beforehand (projections in
> the ghost preview), punished economically by the world's walls, and
> EXPLAINED afterwards (per-área ledger: why it bleeds). Failure is a
> wall, not a pit — painful decade, never unrecoverable save.
> Corollaries (Toni, 2026-07-18 — "a run recovered into a splendor era
> is more gratifying than a dead run"): **failure leaves BONES, not
> craters** — sunk capital loses money, never matter; roads/houses/
> cleared land from a failed bet stay reusable and Convertir is the
> redemption verb (decay/demolition must never delete accumulated
> structure, only profitability). And **recovery must be EARNED** — the
> floor guarantees survival, not comeback; the way back is reallocation
> under harsher scarcity, paid in decisions, never in wall-clock (if a
> playtest shows passive recovery, that's a design bug).

---

## M0 — The pending play session (BEFORE any code)

30 minutes in Matanzas as it stands. Write down where boredom hits and
what hand reached for a missing verb. This is the baseline the fun test
at the end is measured against. Zero code.

**✅ PLAYED 2026-07-17.** Findings: all UI/feedback, none touching the
M1+ design → M0.5 below.

## M0.5 — UX tune (from the M0 findings; ships BEFORE M1)

**✅ SHIPPED 2026-07-17** (all six, same day). Keys: 8/9/0 sim speed,
Alt+clic universal pick, V wand; "+ Economica" is now four exploit
buttons; the "Objetivo:" chip replaced every swatch row. Implementation
notes live in CLAUDE.md §5. Exit: play session against these, then M1.

Build order cheapest-first; items 5+6 share one mechanism (build once).

1. **Selection highlight parity** — selecting a partition or division
   brightens its cells exactly like the selected-area lift (same paint-
   alpha trick, one more consumer).
2. **Sim-speed multiplier** — 1×/4×/16× keys shrinking the 1 Hz tick
   interval, so growth is watchable. Deliberately NOT the calendar (M2
   builds that properly; don't build time twice).
3. **Universal pick replaces swatch lists** — the map IS the list:
   Alt+click / Pick mode makes the division/partition/area under the
   cursor the active paint target; ONE "active target" chip (name +
   color) + "+ new" button; per-object swatch rows die (they already
   overflowed once at ~100 partitions). Colors stay as map identity,
   not as the selection mechanism.
4. **Ghost preview before commit** — while a polygon is open, show the
   ACTUAL claim: cells that survive water/division clipping as a filled
   ghost, cells that would OVERWRITE existing areas in a warning tint.
   Recompute per vertex placement, not per mouse-move. (Softens the
   accepted-raw "carving overwrites" rule: still allowed, never a
   surprise.)
5. **Económica: exploit-first + clip-to-qualifying + wand** — "+
   Económica" asks WHICH exploit up front → its glow channel lights (the
   hover-preview machinery, reused) → the carved polygon claims ONLY
   qualifying cells (polygon ∩ acceptance mask — same intersection trick
   as the water clip): a sloppy circle around the coffee hills yields
   exactly the coffee cells, overshoot impossible. Plus the assist
   flagship: WAND-click inside a glowing patch PROPOSES the boundary of
   that connected qualifying region — player confirms or adjusts
   (proposes, never does).
6. **Puerto snap** — same mechanism: Puerto carving clips to
   anchor-radius coast cells; clicking a glowing anchor disc proposes a
   sensible footprint outright.
   **AMENDED IN PLAY (2026-07-17, Toni):** a port is a combo of land and
   water; the water half is deferred (arrives with the flows/trucks work).
   Final form: Puerto = the LAND half, a NORMAL area — carved/wand-proposed
   like the others, grows within its footprint (buildable score, connection
   alone) — whose ONE special rule is the spawn gate: cells must sit inside
   a glowing harbor-anchor zone. No water-neighbour requirement. A brief
   click-to-place experiment was tried and rejected the same day.

## M1 — Terrain-cost routing + corridor preview  ★ SUBSTRATE EXIT GATE

*"The foundation is done when the map can answer a terrain-cost query and
show it."*

**✅ SHIPPED 2026-07-17** (`src/routing.rs`; implementation notes in
CLAUDE.md §5). All four bullets landed as designed: cost field (slope² +
biome weights + SDF bridge premium, road discount applied at query time so
it never goes stale), bboxed A* with 4×-coarsen-then-corridor-refine, live
stroke pricing in the status line, dashed corridor ghost with **G** to
adopt (the pen stays in the player's hand). Done-when verified: Matanzas →
Cienfuegos straight over the hills prices ×1.50/km vs the cheapest
corridor's ×0.51/km (it rides the existing road network and skirts the
Escambray). Exit: confirm G-adopt feel in the validation play session.

- **Cost field** per cell from data that already exists: slope (already
  derived from region-height corners in `suitability.rs`), water crossing
  (SDF < land threshold ⇒ bridge premium), wetland/forest biome weights
  (splat), and a strong discount along existing road cells (travel is
  cheap where roads are).
- **Cheapest path** between two points over the 0.25 km grid. Reality
  check at 5336×1872: never search the whole grid — bbox the endpoints
  with margin; for long routes, solve on a 4×-coarsened grid then refine
  inside the corridor. (Same shape as the sim's `grid.active` bbox trick.)
- **UI (the option-b verb):** while drawing a stroke, the status line
  prices the drawn polyline live (cost × km, terrain-weighted); a dashed
  ink ghost shows the cheapest corridor between the stroke's endpoints;
  one key snaps to the ghost. The pen stays in the player's hand.
- **Done when:** drawing Matanzas → Cienfuegos over the hills visibly
  costs more than the coast route, and the ghost hugs the valleys.

## M2 — Wallet + calendar (T0/W0 foundation-lite)

**✅ SHIPPED 2026-07-17, together with M3** (`src/economy.rs`; notes in
CLAUDE.md §5): treasury + capital costs (roads priced by the M1 query,
development per cell, carving free), income = goods that physically reach
a Puerto (implemented THROUGH M3's flows — reaches-a-port fell out of the
solver instead of upgrading the binary connectivity), calendar (1 tick =
1 day, 1 Ene 1959, Espacio pausa, 8/9/0 speeds), no upkeep. Done-when
verified headless: PPV_MONEY=8000 goes broke (growth stalls with "Sin
fondos", recovers on export income); no port route ⇒ $0/dia.

- **Treasury** (one number). Costs: roads per km, priced by M1's query;
  development per cell. Carving stays free (it's politics, not concrete).
- **Income = exports:** a developed Económica/Puerto earns exploit output
  × price ONLY if a road path reaches a Puerto (upgrade today's binary
  connectivity to reaches-a-port). One abstract buyer, fixed prices per
  good (caña/café/madera/cantera).
- **Game calendar** lands here (settled decision #6 wants it anyway):
  date display, pause/speeds; income accrues per game-day, not per wall
  second.
- **NO upkeep yet** — capital costs only. Upkeep + breakage is committed
  for phase 4 (falsifier to pull it earlier: playtests end rich + bored).
- **Done when:** you can go broke, and ports visibly matter.

## M3 — Flow-graph v1 + trucks (visualization of working flows)

**✅ SHIPPED 2026-07-17, together with M2** (`src/economy.rs`). One
deliberate deviation from the sketch below: the graph is the CELL lattice
(every non-Empty cell, 4-adjacency), not a stroke-junction graph — one
source of truth with the sim. **Amended in the first live play session
(Toni): areas are city-builder abstracts WITH internal streets**, so all
area interiors are traversable; they pay terrain cost (~×1.0-1.6/km) vs
×0.3 on real roads — that gap is the hook for the future "internal
streets are slow + logistic problems" mechanic. Roads buy CHEAP capacity,
not existence. Capacity per cell (250 t/day), multi-sink Dijkstra +
3-pass congestion reroute, trucks as sampled marks ∝ volume.
Done-when verified headless: cutting the source's roads on day 6 ⇒ day 7
exports/income = 0 (next tick); with PPV_CAP=6 the saturated route (22
congested cells) spawns a parallel second route and exports keep growing.
Live-mouse checks (road charge on a real drag, G-adopt, truck feel) are
queued for the validation play session.

**The universal machine** — built once for goods, reused by fuel (M4) and
pops (M5): three cargo types, one system.

- **Graph** from road strokes: nodes at plugs/junctions, edges with
  length-and-terrain cost (M1) and a CAPACITY. Capacity is REAL: flow
  above it caps throughput — and therefore income. Congestion on the one
  road to Mariel must actually cap exports, or trucks are decoration.
- **Flows:** sources (developed Económica, per area) → sinks (Puertos),
  min-cost assignment on a slow tick (≤1 Hz; this is strategy, not
  traffic sim).
- **Trucks are sampled animations of the flow** — density ∝ volume. No
  vehicle is an entity; there is no dispatch office. (Side effect: moving
  trucks over water finally reveal bridges — the invisible-bridge issue
  gets its first visual answer for free.)
- **Done when:** cutting the only road to a port drops income next tick;
  building a parallel road relieves congestion and income recovers.

## M4 — Fuel: the national reserve

**✅ SHIPPED 2026-07-18, together with M5** (`src/economy.rs`; notes in
CLAUDE.md §5). Consumption = ton-WEIGHTED-km of every solved flow
(terrain in the tank), tankers auto-buy through working docks, low
reserve throttles all deliveries + truck speed toward the 0.25 floor.
F8 / PPV_EMBARGO=<day> stops the tankers. Done-when verified headless:
embargo from day 1 with a 150 t reserve → factor glides 1.00→0.25 with
log narration, exports sag but never zero (26 of 206 t/day at the
floor), employment sags with it. "Route around" = the wkm term: shorter
or flatter routes burn less.

The Tier-0 geopolitics receptor built directly into logistics.

- **One number.** Consumption ∝ ton-km of M3 flows — distance and terrain
  literally burn reserve (the mountain route costs more fuel than the
  coast road). Inflow: imports auto-bought through a Puerto while the
  treasury allows — the world reaches you through docks.
- **Degrade, never zero:** reserve low ⇒ network capacity/speed scale
  down; reserve empty ⇒ trickle floor (the 1991 oxen). No frozen map, no
  W&R death spiral.
- **Embargo toggle** (env var / debug button): tankers stop. This is the
  Special Period smoke test and the first taste of W1/T2 pressure.
- **Done when:** flipping the embargo mid-game produces a visible,
  survivable national slowdown that the player can route around.

## M5 — Pops as flow (labor)

**✅ SHIPPED 2026-07-18, together with M4** (`src/economy.rs`).
Population = developed Urbana cells × 60 (displayed in the chip +
panel); worksites demand jobs (Económica 8/cell, Puerto 12/cell);
workers are a second cargo on the M3 lattice (0.1 t of road capacity
each, commute cutoff 12 weighted km), chalk-blue bus marks; output =
cells × (0.35 + 0.65 × fulfillment), and a short-staffed port scales
the income of the goods it handles. Verified headless: towns staff
their own ports and the demo fields, per-area "Empleo X/Y" in the
select panel, national employment in the chip and day log. The
distant-area DILEMMA (underperform until path shortens / town founded
near / mixed into the city) has its mechanism in; its FEEL is queued
for the exit-gate play session.

- Urbana population = developed cells × constant (displayed since M2,
  inert until now). Developed Económica/Puerto cells demand JOBS; workers
  are a cargo commuting on the M3 graph; output scales with fulfillment.
- **Done when:** the distant-industrial-area dilemma reproduces — a far
  área underperforms until the player shortens the path, founds a town
  near it, or mixes económica into the city.
- Vic3-pop-lite (class first; culture/religion only where they'd create
  map decisions) stays phase-4+ (see feature-stack discussion).

## M5.5 — Scale: the three walls (added 2026-07-18, Toni: "you can fill
## all the map with areas and that's unrealistic and kills all the fun —
## this is actually a deep feature")

**✅ SHIPPED 2026-07-18** (`src/economy.rs` `Population` + solver changes,
growth gate in `urbanism.rs` tick_sim). (1) People are a stock: first
solve = census (start cities born 92% full + rural reservoir ×0.8 —
Matanzas lands at ~330k vs ~396k real 1953), ~1%/yr growth, painting
offers EMPTY homes; unfilled jobs within commute PULL slow migration
(≈4%/day of the housing-limited potential) from the rural pool into the
nearest town with free homes (one extra Dijkstra seeded from every town,
so empty new towns attract); Urbana growth gates on occupancy ≥80% past
a 4-cell seed. NO emigration mechanic — most urban employment is
abstract (only player worksites are modeled), so "workers without a
player job" isn't unemployment; a drift term drained whole start cities
in testing. (2) World quota per good (caña 800 / café 150 / madera 300 /
cantera 500 t/day, PPV_WORLD=<mult> scales): unsold tons don't truck,
areas report "SIN COMPRADOR" (distinct from "SIN RUTA"), chip says CUPO.
(3) Yield = the cell's own suitability score in tons (panel shows
"Rendimiento del suelo X%") — the guide glow is now a value map.
Verified headless: census conserved through 150 game days; PPV_CAP=5
makes commutes saturate → migration ramps 0→55/day then decays as towns
staff; PPV_WORLD=0.01 → "cupo mundial LLENO: Cana (N t sin vender)" by
day 12; demo star city seeds 4 cells then stalls awaiting migrants.

Diagnosis: the map fills because NOTHING IS FINITE — painting a city
MINTS people (pop = cells × 60) and the world buys UNLIMITED tons at
fixed prices. With infinite workers and buyers, blanketing Cuba is the
correct strategy. The fix is scarcity, not caps:

1. **People are a STOCK, not a paint effect (the deep fix):** national
   population loaded from the start state (real numbers), growing
   demographically (~1%/yr). Developed Urbana = HOUSING capacity
   (cells × 60); pops fill housing by SLOW migration toward jobs/food/
   connection. Painting offers empty houses; it no longer creates
   citizens. Labor becomes a hard national budget and M5's
   employment-scaled output becomes the limiter it was meant to be.
2. **The world only buys so much:** per-good daily volume caps on the
   abstract buyer (M7's cap piece pulled forward as constants). Marginal
   expansion hits demand saturation — the Soviet sugar QUOTA was the
   market.
3. **Marginal land pays marginally:** yield per cell ∝ suitability score
   (not just gated by it). Best land first; the guide glow becomes a
   VALUE map.

**Explicitly NOT:** hard area-count caps or km² limits — gamey, and they
punish carving (politics stays free; empty boundaries are harmless
ambition/plans). Over-development must yield empty houses, unsold sugar
and idle fields — degrade-never-zero applied to expansion; the map
teaches the lesson. Sequenced BEFORE M6: the validation session can't
judge fun while mindless blanketing is dominant.

## ~~M6 — Plans v1 + the stats UI~~ → MOVED TO PHASE 4 (2026-07-17, Toni)

Plans are POLITICAL machinery (promises, verdicts, legitimacy) and phase
2c is logistics — the whole plans-v1 block (stats panel, metric + target
+ deadline + verdict, five-year-plan theming) now lives in
[phase-4-t0-island-works.md](phase-4-t0-island-works.md) with its teeth. Recorded objection
(agent): fight 5 concluded the fun test wants a self-authored reason to
care — if the validation session ends "it works but why do I care", the
missing goal is the first suspect and plans-v1 is the answer waiting in
phase 4.

---

## Exit gate (finally testable)

The [02-fun-loop.md](../02-fun-loop.md) definition — 30 fun minutes — now
with actual pressure: terrain in the wallet (M1+M2), goods physically
moving (M3), the world at the docks (M4). Compare against the M0 baseline
notes.

## Explicitly NOT in this phase

Player-authored plans + stats UI (→ phase 4), upkeep/breakage, spatial
fuel depots, pop classes, politics levers, mixed-area UI, depletion,
taxes, second country, war anything, tourism (scenic data exists; its
DECISION is still unfound). All parked in phase 4+ or the feature-stack
discussion doc.

Next: [phase-3-map-national.md](phase-3-map-national.md)
