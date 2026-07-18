# Phase 4 — Checkpoint T0: "The Island Works"

(Rescoped 2026-07-17 from the old `phase-4-game.md` per
[../09-tier-checkpoints.md](../09-tier-checkpoints.md) — its Tier-1
content moved to [phase-5-t1-face-the-world.md](phase-5-t1-face-the-world.md).)

**The first shippable game:** Cuba, world-as-market, pure domestic
builder-logistics. Everything here assumes phase 2c is done (M4 fuel,
M5 pops) and phase 3 (map at national scale) lands alongside.

## Roadmap M6+ (the T0 build order, 2026-07-18 — numbering continues
## from phase-2c; sources: the mechanics-inventory discussion A-I/B2-B4
## and the World Market design below)

Ordering rules: feedback before systems (the M0 lesson); every 2-3
milestones end with a play session; order after M8 may be reshuffled by
what play finds.

**Iteration discipline (Toni's question, 2026-07-18 — "finish T0 solid
first vs iterate mid-course?"):** drive the line M5.5→M17 WITHOUT
mid-course redesign or rebalancing — design is frozen (settled docs),
numbers stay rough until systems stop moving. But play sessions STAY
(they're the steering wheel; skipping validation is how the pretty-Earth
mistake happens again). What a session may produce: bugs → fix NOW;
balance notes → the **balance ledger** (`director/dev/balance-ledger.md`,
touch nothing); design doubts → discussion doc, acted on ONLY if they
block the next milestone. The ledger is spent all at once in M15.5.

- **M5.5 — Scale: the three walls ✅ SHIPPED 2026-07-18** (lives in
  phase-2c, see its shipped block — finite population stock +
  migration-into-housing, world volume caps pulled forward from M7,
  yield ∝ suitability). Shipped BEFORE M6 as required: the validation
  session can't judge fun while map-blanketing is dominant.
- **M6 — Validation play session ✅ PASSED 2026-07-18 (Toni).** The 2c
  exit gate is cleared; the build continues on this roadmap.
- **M7 — World Market v1 ✅ SHIPPED 2026-07-18** (`src/market.rs`; the
  six-piece design below) **+ the B2 spreadsheet**
  (`tools/11_price_anchors.py`: three anchors, pink-sheet reference
  ratios, game compression, and a check that market.rs matches). All
  three done-whens verified headless: fuel imports ride the table
  through dock throughput on a standing order (keep 60 burn-days), F8
  degrades to the GRAY channel (×2.5, thin) instead of zeroing — the
  PPV_EMBARGO test now holds the reserve at min-stock on expensive gray
  purchases — and every priced good lives in the ONE `WorldMarket`
  table (economy's price()/world_caps()/FUEL_PRICE are gone). The
  scripted spine replays 1960→1991 (sugar prima, oil shocks, frost,
  CAE EL BLOQUE); PPV_DAY warps the calendar for testing.
- **M8 — Legibility pack ✅ SHIPPED 2026-07-18:** map overlays as
  first-class buttons ("Capas:" — Congestion / Flujos all-routes /
  Carga utilization; suitability was already the Guia row), event
  ticker (dated transitions panel: market events, cupo LLENO,
  congestion onset, MUELLE LLENO, fuel throttles, embargo), explicit
  upgradeable port capacity (500 t/day base + $250k "Ampliar muelle"
  button; solver clamps by destination dock; third leftover attribution
  MUELLE LLENO next to SIN COMPRADOR / SIN RUTA), per-área Balance
  line (venta − salarios on the B2 wage, informational until M10) with
  the WHY lines, and the carve-time projection in the status line
  ("Proyectado: N celdas, X t/dia -> ±$/dia", quota-aware). Screenshot-
  verified; live button pokes belong to the next play session. Network
  CONDITION (decay) intentionally deferred to M15 — Carga shows load,
  the honest signal the solver knows today.
- **M9 — Goods & chains (flagship #1) ✅ SHIPPED 2026-07-18:**
  níquel/tabaco/petróleo/cultivos exploits (mines/wells DEPOSIT-gated on
  real geography — Moa/Nicaro, Varadero/Boca de Jaruco — with glow
  discs) + ONE-step chains as mill Económicas (central azucarero x0.5
  premium, aserradero x0.6, refinería → the FUEL RESERVE, import
  substitution). Done-when verified headless: the demo's caña routes to
  a Central which ships Azúcar to Puerto de Varadero — a real two-leg
  route on the lattice; mill placement trades field-leg vs port-leg.
- **M10 — Internal consumption (flagship #2) ✅ SHIPPED 2026-07-18:**
  cultivos feed an urban RATION (housed × 10% pop-days, the state
  program margin — the rest of eating stays abstract, M5.5-style);
  internal farm→city flows solve before exports; allocation policy v1
  as three buttons (Casa/Equilibrio/Exportar — reserves 0/50/85%, never
  100%); the shortfall imports daily through dock throughput and the
  M7 channels; hunger scales town labor (0.5 floor) and gates Urbana
  growth; clearing price computed and shown as INFORMATION (B3 seed).
  Wages AND admin drag now charge the treasury daily (B2 made real).
  Verified: internal routes feed two towns; broke+embargo → "HAMBRE:
  racion al 2% (precio real $450 vs $150)" and the country limps on.
- **M11 — Political economy lite ✅ SHIPPED 2026-07-18:** partition
  kinds Especial (dev −40%, output +15% — the SEZ seed), Militar
  (blocks all development), Autonoma (admin drag −40%), all through
  mechanisms that already exist (settled #8). A partition PANEL (kind,
  modifiers, "Tipo:" buttons) makes repainting the kind the economic
  verb. Division-kind modifiers deferred until divisions earn teeth.
- **M12 — Tech: adopt + focus v1 ✅ SHIPPED 2026-07-18 (src/tech.rs):**
  6 techs on the M7 spine (1962→1992), adoption gated by treasury +
  literacy; education budget (Off/Base/Fuerte) drifts literacy from
  0.60; every adoption map-changing (jobs, yield curve — Riego lifts
  MARGINAL land, port capacity, prices, fuel burn); focus = ONE niche,
  2 years earlier + half cost + export ×1.1. Policy panel gives every
  national verb a button. Done-when: adopting Riego/Fertilizantes
  visibly moves where planting pays (verified via PPV_TECH=all yield
  deltas); live button pokes belong to the next play session.
- **M13 — Plans v1 + stats UI ✅ SHIPPED 2026-07-18 (src/plans.rs):**
  daily stats history + ASCII-sparkline "Datos" panel (caja, ingreso,
  neto, exporta, poblacion, comida over the last game year); a PLAN =
  metric + target + deadline built from BUTTONS (metric x multiplier x
  plazo; 5a = "plan quinquenal"), published to the ticker, tracked live
  with progress %, VERDICT at deadline (CUMPLIDO/FRACASADO + achieved
  %). Done-when verified headless: an azúcar plan authored, pursued and
  judged (both verdicts exercised via PPV_PLAN). B4 speech acts ride
  this machinery later.
- **M14 — Rail ✅ SHIPPED 2026-07-18:** the second mode on the lattice —
  OSM railways load as rail cells with the start state (5231 in
  Matanzas); the Ferrocarril tool draws more at 5x road cost. Rail =
  0.15 effective mult + 8x per-cell capacity (solver is per-node-cap
  now); low load fractions also mean low M15 wear — rail answers both
  congestion and decay on a cane belt. Legibility: dark track lines,
  live stroke pricing, Carga/Estado overlays. Real track art waits for
  M16.
- **M15 — Upkeep + breakage ✅ SHIPPED 2026-07-18:** per-cell wear =
  weather + load, minus the Mantenimiento budget (Off/Base/Total policy
  row billing per network cell — Base keeps quiet roads alive forever,
  heavy corridors outrun it and want Total or rail). Past the threshold
  a cell loses its discount: "VIA ROTA"/"PUENTE ROTO cerca de (x,z)" on
  the ticker and routes recalculate — neglect has geography. Estado
  overlay shows wear and broken cells; rebuilding resets wear.
  Buildings/areas don't decay yet (network-first scope; revisit if play
  ends rich-and-bored anyway).
- **M15.4 — The refactor ✅ SHIPPED 2026-07-18** (done as specced, four
  commits: economy, then urbanism in three passes; behavior verified
  identical via the env-var harness log-diffed against a pre-refactor
  baseline + a normalized-line purity diff — zero code lines changed.
  Deviations from the sketch below: economy's day_tick lives in
  clock.rs (it IS the day); urbanism's "ui" file became ui/panels/
  actions to stay under 1.5k lines; demo_paint got its own demo.rs;
  largest file is carve.rs at 1.2k. Nothing found for the ledger —
  no wrong foundations surfaced during the move.):** split the two
  organic monoliths — urbanism.rs (6.3k lines) → `src/urbanism/{grid,
  model, carve, roads, paint, sim, undo, input, ui, mod}`; economy.rs
  (3k) → `src/economy/{clock, treasury, flows, labor, fuel, viz, panel,
  mod}`. Philosophy: ECS separation follows DATA, not call stacks — one
  concern = one file of {resources + owning systems}, plugin-wired; NO
  SaaS layering/traits/repositories. Discipline: pure moves only (finds
  → ledger, never fixed inline); one extraction per commit, game runs
  after each; regression = the env-var harness (PPV_DEMO/ECON_TEST/
  ROUTE/PLAN/WEAR runs) log-diffed against a pre-refactor baseline.
  Order: economy first (warm-up), urbanism in three passes. Done when:
  no file over ~1.5k lines, behavior identical, CLAUDE.md §2 code map
  updated. The newer modules (routing/market/tech/plans/suitability)
  are already right-sized — leave them.
- **M15.5 — The balance pass:** spend the accumulated balance ledger in
  one sitting, with the B2 spreadsheet as the tuning table — after the
  last system (M15), before furniture. Balance once at the right moment
  instead of twelve times at wrong ones. Includes ruling on the flagged
  DEBT question (fixed bills while broke accumulate consequence-free —
  interest/limits or accept). Done when: a full playthrough's economy
  feels neither trivial nor punitive and the ledger is empty.
- **M16 — Save/load** (rescoped 2026-07-18 — the one heavy furniture
  item, alone on purpose): serialize the whole sim — grid layers (10M
  cells × several u8/u16 layers → compress; render images REGENERATE
  from data, don't save them), areas/partitions/divisions, road/rail
  strokes, economy+market+tech+plans+wear state, calendar. **Save
  format carries a version field from day one** (T0 ships saves that
  must survive patches). Autosave on interval. Done when: quit at year
  1975 mid-crisis, relaunch, continue, nothing lost.
- **M17 — Menus + stability:** main menu (Continuar/Nueva/Cargar/
  Opciones/Salir), settings (video/audio/keybind display), pause menu,
  confirm-quit, minimal new-game flow, stability/performance pass + the
  pipeline smoke test (below). Done when: a stranger can launch, play,
  quit and return without touching a terminal or an env var.
- **Presentation & art → STANDALONE ROADMAP** (2026-07-18, Toni):
  [roadmap-art-presentation.md](roadmap-art-presentation.md) — objects,
  postprocessing, animations, audio, UI skin. Organized separately,
  **but it still gates the T0 exit** (the checkpoint bar is "everything
  a downloaded game should have," including finished art).

## World Market v1 design (M7 detail — designed 2026-07-18, SHIPPED the
## same day in src/market.rs; the tech timeline rides the same spine):

- **The six pieces:**
  1. **Goods table** (`WorldMarket` resource): per good — world sell
     price, world BUY price (the spread = the world's cut), import
     availability, per-day volume caps. Data-driven; the export price
     consts + fuel's $60/t in economy.rs move INTO it. No priced goods
     outside the market from now on; B2 anchors replace the numbers
     later.
  2. **Standing import orders:** per-good policy ("keep fuel at 45
     reserve-days, max $X/day") executed daily by the game, overridable
     — M4's auto-buy becomes the default order on the fuel row.
  3. **Imports arrive through docks physically**, consuming the same
     per-dock throughput as exports (importing COMPETES with exporting;
     the port bottleneck is two-directional). Reserve stays national;
     arrival is per-dock so port loss is spatial.
  4. **Embargo = channel condition, not zero:** BLOC channel (cheap,
     generous — Soviet line / Venezuela) + GRAY channel (×2-3 premium,
     thin). Embargo closes the bloc, the gray survives — fixes M4's F8
     zeroing tanker inflow (degrade-never-zero applies to imports too;
     the Special Period was expensive scarce fuel, not none).
  5. **Scripted-events spine:** market events keyed to game dates (price
     shifts, embargo on/off, the Soviet sugar-subsidy distortion that
     ENDS in 1991). The tech timeline (inventory §H) plugs into this
     same spine later.
  6. **Channels are proto-partners:** at T1 bloc/gray become agents
     behind the same table interface (settled swappable-world-layer).
  - T0-extended note: a **petróleo** exploit (Varadero heavy crude is
    real) partially offsetting imports — import dependence as a map
    decision.
Multi-good prices MOVING on the scripted backdrop = M7's spine playing
out over the years; still one abstract world, no agents at T0. (Rail,
upkeep and plans details live in their milestones M14/M15/M13 above;
teeth/legitimacy stay T1.)

## Pipeline smoke test (inside M17)

- **A second region through tools/** (a weekend, ship nothing): prove
  the pipeline turns the crank without Cuba-isms. Era stays a future
  parameter of the start-state pipeline (period-accurate starts are the
  (b) GOAL per 09; modern-OSM themed starts are the interim).

## Exit — the checkpoint

A stranger downloads it, starts Cuba, plays 2–3 hours of
builder-logistics against the world market, authors a plan, saves,
returns. **A Steam-demo-shaped object.**

Next: [phase-5-t1-face-the-world.md](phase-5-t1-face-the-world.md)
