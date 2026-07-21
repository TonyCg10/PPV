# Phase 4 — Checkpoint T0: "The Island Works"

(Rescoped 2026-07-17 from the old `phase-4-game.md` per
[../09-tier-checkpoints.md](../09-tier-checkpoints.md); frozen as the
foundation by the 2026-07-19 four-checkpoint ruling. Domestic deepening now
starts in [phase-5-t1-state-works.md](phase-5-t1-state-works.md); named
foreign agency begins in
[phase-6-t2-face-the-world.md](phase-6-t2-face-the-world.md).)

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
- **M15.5 — Obras: construcción como flujo ✅ SHIPPED 2026-07-18**
  (`src/economy/obras.rs` + flows/clock/sim/roads/panels edits; done-when
  verified headless — a road obra builds cell-by-cell from a real Cantera
  flow with dated OBRA TERMINADA ticker events, dev obras starve without
  tablones as OBRAS SIN MATERIALES, PPV_BUILD=instant keeps the harness
  byte-parity. v1 deviations from the sketch, all noted for M15.6: an
  en-obra WAY is connective-but-cost/cap-gated until paved rather than
  fully non-functional [full connectivity-gating is a v2 candidate; the DEV
  brake is full]; materials are DOMESTIC-only [dock imports = the
  bootstrap mitigation, deferred to M15.6 if the feel session shows
  deadlocks]; single break-ground SEEDS stay instant [only growth-fill +
  ways become obras]. B5 material consts are first-guess deposits.)
  (ruled 2026-07-18, Toni:
  "(c) desde el inicio" — full argument + the B5 spatial/temporal
  contract in
  [../discussion/2026-07-18-construction-scale-contract.md](../discussion/2026-07-18-construction-scale-contract.md)):
  building stops being instant — committed road/rail strokes and
  development cells enter an **en-obra** state and become material-demand
  nodes on the existing flow lattice (exactly the M9 mill-input
  machinery: per-input Dijkstra, closest source first, consuming lattice
  capacity — construction traffic congests the network deliberately).
  Materials: áridos (cantera) + tablones — the two export-only goods
  gain their internal consumer; progress ∝ delivered; money charges as
  today; shortfalls import through dock throughput + standing orders
  (degrade-never-zero). The magic "1 celda/día/área" growth rate DIES —
  organic growth cells queue as obras too, so land-transformation speed
  becomes endogenous (your own logistics), answering "llenar el mapa en
  muy poco tiempo" at every wealth level. Politics stays free/instant
  (carving is política, not concrete). NO vehicle/brigade entities, no
  per-site verbs beyond cancel (the W&R-micromanagement mitigation).
  B5 anchors (first-guess → ledger): road ≈ 160 t áridos/km, rail ≈ 2×
  + tablones, dev cell ≈ 50 t (35+15); **pacing anchor: municipio
  transform ≈ 1–2 game years, 50 km road ≈ 6–12 months on healthy
  supply.** Legibility (buttons rule): "Obras" overlay in Capas, site
  hatch, panel lines (llegado/required, t/día, SIN MATERIALES vs SIN
  RUTA), ticker OBRA TERMINADA / OBRAS SIN MATERIALES, chip count.
  `PPV_BUILD=instant` preserves the headless harness. Done when: a
  stroke and a development visibly build over game-time from a real
  cantera/aserradero flow, starve without materials, and finish with a
  dated ticker event; harness green under PPV_BUILD=instant.
- **M15.6 — The balance pass** (execution plan 2026-07-18, from the 11
  ledger entries + the obras deposits; agent runs the measurements, Toni
  rules and plays; renumbered from M15.5 when obras landed in front):
  0. **Económica delimit-then-decide rework ✅ SHIPPED 2026-07-18**
     (ruled 2026-07-18, reverses M0.5 #5 — argument in
     [../discussion/2026-07-18-economica-delimit-then-decide.md](../discussion/2026-07-18-economica-delimit-then-decide.md)):
     ONE "+ Economica" button, carve gates on land/free-land only; the
     select panel opens the choice — **Extraer** (8 exploits) /
     **Manufactura** (3 mills), each showing qualifying cells +
     projected t/día from the área's cell data (`ExploitMenu`, cached
     per selection), zero-viability options grayed out, hover = glow
     preview. Switching allowed (the reallocation verb): development
     survives only where the new exploit qualifies (verified headless —
     Cana↔Cultivos round-trip probe in PPV_DEMO); switch cost free in
     v1 → ledger. The per-cell deposit wall MOVED from carve time to ONE
     shared rule (`exploit_cell_ok`: score floor + deposit reach) used
     by develop, growth, switch-survival and the menu — carving no
     longer knows the exploit. Wand keys off the área's exploit or the
     Guia Pin. `UiTool::NewEconomica` deleted.
  1. **Rule DEBT ✅ RULED + SHIPPED 2026-07-18 — Toni chose (b)
     debt-lite:** interest on negative balance (10%/yr daily) + an
     AUSTERIDAD state past −$250k (hysteresis exit −$50k): edu and
     maintenance auto-cut to zero-spend behavior, labor morale ×0.85,
     dated ticker transitions, chip shows AUSTERIDAD + the interest
     line. Numbers first-guess → ledger. Verified headless:
     PPV_MONEY=1000 fires dated AUSTERIDAD at day ~50; default start
     never triggers it. Full lender-politics stays T1.
  2. **Headless calibration sweep ✅ DONE 2026-07-18** (agent; PROPOSAL
     TABLE — current → proposed → why — appended to
     [balance-ledger.md](balance-ledger.md), nothing applied): obras
     pacing lands INSIDE the B5 bands (50 km road ≈ 6.5–9 mo, municipio
     ≈ 13 mo on a 40 t/d cantera); runway = dip to −$42k then
     materials-throttled growth at caja ~$0; Biotec gate reachable by
     ~1965 (the "2 decades" ledger note was a miscalc); the ONE number
     that must move at step 5 is the Cantera ratio (300 → ~60).
     **Falsifier hit, fixed in-milestone per the contract's own
     mitigation:** domestic-only obras DEADLOCKED the default start
     (dev cells need tablones → aserradero → madera field → tablones,
     circular; venta flatlined $399/d) — obras material IMPORTS through
     dock throughput + M7 channels shipped (Cantera bloc 150/gray 50,
     Tablones 80/25 t/d; nearly-done sites fill first; "bread before
     bricks": no material imports while the treasury is in the red).
     Verified: venta ramps $399 → $13k/d, queue drains, ration recovers.
  2b. ~~The fiscal circle~~ **SUPERSEDED same day → M15.7** (Toni
     promoted it to its own milestone and reframed the fiscal side:
     taxes as a real tax-system SEED, not just recapture — see M15.7
     below and the discussion doc).
  3. **Smoke session FIRST** (ruled 2026-07-18, split from the feel
     session — construction-scale-contract doc, open thread closed):
     ~30 min mechanical pass clicking every never-live-verified
     interaction ONCE (rail stroke by hand, plan buttons, tech adopts,
     Tipo/Comida/Foco rows, Ampliar muelle, overlay toggles
     Flujos/Carga/Estado/Datos, time-chip buttons, hand-placed mill,
     G-adopt, plus M15.5's new Obras overlay/panel). No judging, just
     works/broken; bugs → fix NOW, then move on. Keeps the feel data
     clean — a broken button mid-feel turns tuning into debugging.
  4. **Feel session** (Toni, live, on verified UI): early-game
     tightness (#2), focus teeth (#7 — does the niche bet FEEL like a
     bet?), admin drag legibility (#4), food ration texture (#3), wear
     pacing dread (#10), obras pacing vs the B5 anchor (does building
     feel like governing, not waiting?).
  5. **Apply + lock:** tune in one sitting against the proposal table,
     re-run the harness, empty the ledger, update tools/11 so the
     spreadsheet stays the source of truth.
  Done when: a full playthrough's economy feels neither trivial nor
  punitive, the debt ruling is recorded, and the ledger is empty.
- **M15.7 — Producción heredada + semilla fiscal ✅ SHIPPED 2026-07-19**
  (ruled 2026-07-18, Toni — supersedes M15.6 step 2b; argument + refinement in
  [../discussion/2026-07-18-fiscal-circle-born-working-start.md](../discussion/2026-07-18-fiscal-circle-born-working-start.md);
  OVERRULES sweep row #1's "bootstrap story" KEEP. **Numbered after
  M15.6 but LANDS BEFORE its steps 3–5** — the smoke/feel sessions
  judge the post-15.7 baseline; re-measure sweep rows #1/#10 after):
  1. **The start state births production exactly like it births
     everything else** (Toni: "iniciar con zonas economicas como mismo
     se inicia con lo demas"): tools/10 + startstate.rs birth ~40%
     (first-guess → ledger) of campo area as developed Caña Económicas
     around 3–6 Central mills at plausible cane-belt spots (real
     Matanzas centrales as placement hints), born decided and BUILT (no
     obras), wired to the OSM network so flows solve on day 1. Target:
     day-1 net ≈ modest breakeven — a running-but-inefficient planned
     economy the player improves. The burn-only start stopped being
     viable when obras made the production ramp cost months.
  2. **Foundations of a TAX system** (Cuba is the test country, not the
     design ceiling — the system must generalize to countries with real
     taxation): named revenue STREAMS of the form rate × base. v1
     stream: **Servicios (agua/electricidad)** — abstract utilities
     tariff per housed pop (first-guess $0.05/pop/día → ledger; must
     stay small: it taxes abstract income, only worksite wages are
     modeled). Venta remains the OTHER revenue form — the state-
     ownership return. Architectural principle recorded now:
     **fiscal revenue = f(ownership)** — state property yields surplus,
     private property yields taxes; an ownership axis on areas is the
     T1+ hook (private economy in other countries / reforms), T0
     hardcodes state-owns-all. Chip ledger line "impuestos/tarifas";
     ticker on stream changes. Future: utilities become real networks
     on the map; B3 painted reform makes rates a policy surface.
  - **SHIPPED 2026-07-19:** (i) `startstate::birth_production` — once the
    suitability layer exists, ~40% of campo land (BORN_CANA_SHARE) is born
    as developed Caña Económicas around 5 Central mills snapped to real
    Matanzas cane-belt spots (Australia/Tinguaro/España Republicana/Smith
    Comas/Santa Amalia), decided+built, day-1 flows. Measured: venta
    $92→240k/d, grows to +$6.68M by day 900 (the old start invoiced $0).
    Opts out under PPV_ECON_TEST (the cut harness needs a small island).
    (ii) `Fiscal` resource (treasury.rs): the Servicios stream =
    SERVICIOS_RATE $0.05 × housed pops (~$10k/d), collected with income;
    "tarifas" line on the chip Gastos ledger + LEDGER probe. Principle
    `fiscal revenue = f(ownership)` recorded — venta stays the state-
    ownership return, T1 adds an ownership axis + private-property taxes.
    Re-measure of sweep rows #1/#10 deposited (early dip -$359k then
    viable; empleo ~9% = the "inefficient planned economy" texture).
- **M15.8 — Legibilidad II ✅ SHIPPED 2026-07-19** (ruled 2026-07-18, Toni: "hay muchos datos
  que no son visibles o difíciles, y es precisamente lo que un juego de
  este estilo menos necesita" — argument in
  [../discussion/2026-07-18-political-layers-burocracia.md](../discussion/2026-07-18-political-layers-burocracia.md);
  lands BEFORE M15.6 steps 3–5 so the sessions judge with the new
  eyes): the second legibility pack — M8 was the first, and everything
  shipped since (M9→M15.7) accumulated invisible data. Start with an
  AUDIT (every number the sim tracks → where is it visible?), then
  surface the gaps. Known candidates: **political rollup ledgers**
  (partición/división panels show their cuenta — income, wages,
  employment, areas contained; the 08 data model displayed at last),
  **a WorldMarket panel** (prices, caps, channels, active events — the
  spreadsheet the player plays against has no UI), **obras queue
  overview** (national list beyond the chip count), **import orders
  panel** (fuel/food/materials standing orders + what executed today),
  **per-good production/export table** (beyond aggregate chip lines),
  **population/migration breakdown** (rural reservoir, flows — today
  terminal-only [POB] lines). Buttons rule applies: every new view is
  a visible button. Done when: the audit list is empty or explicitly
  deferred, and a feel session never needs the terminal to answer
  "¿qué está pasando?".
  - **SHIPPED 2026-07-19:** a "Mercado" panel (per-good table — price with
    event mark, sold/cap, national production, import channels — plus the
    day's fuel/food/materials orders); Datos panel grew an OBRAS block
    (sites by kind + material shortfall) and a POBLACION block (city/rural
    split + migrants/day, the [POB] terminal lines on screen); and the
    political panel now shows the director/08 ROLLUP LEDGER — a partition's
    (or, with the Division tool, a division's) cuenta: areas contained,
    pop/homes, empleo+wages, produce/exporta. Every área now homes to a
    division (loaded ones → dominant division) so the rollup is complete.
- **M15.9 — Burocracia v1 ✅ SHIPPED 2026-07-19** (RULED 2026-07-18, Toni: "burocracia debe
  ir ahora porque sino partitions no tendrían sentido hasta T1" —
  argument in
  [../discussion/2026-07-18-political-layers-burocracia.md](../discussion/2026-07-18-political-layers-burocracia.md);
  before M16 so the political data model exists before the save format
  ships): the political layers earn their mechanics through existing
  levers (settled #8).
  - **División = institution:** fixed cost per división with developed
    content ($/día each, first-guess → ledger; empty divisions bill
    nominal so the 15 inactive provinces don't drown the demo scale).
    Makes tiny-división-La-Habana a priced choice, and answers the
    copy-paste objection: different cost CURVE, not different size.
  - **Partición = office:** ADMIN_PER_CELL flat drag replaced by
    content-scaled cost — grows with developed cells + areas inside,
    multiplied by KIND MISMATCH: partition kind is the specialization
    contract (Campo administers rural cheap, chokes on urban dev;
    Metro/Urbano inverse; Puerto-heavy content wants Urbano; mills
    count as industry). Effects: admin $ + output penalty (both levers
    exist since M10/M11). Small fixed cost per partición too (the
    anti-confetti counterweight).
  - **Three-way response under scarcity:** subdivide (new fixed cost) /
    invest ("Admin: Base/Reforzada" row on the partition panel, M11's
    Tipo-buttons pattern) / tolerate (penalties, degrade-never-zero).
  - **Legibility rides M15.8's panels:** carga administrativa +
    efficiency % + why-line ("mezcla: 40% urbano en partición Campo →
    ×1.8") on the partition rollup panel; ticker on efficiency-band
    transitions.
  - **División-scoped policies ("pequeño país") = T1**, with AI-governor
    delegation riding M13 plan machinery as mandates — without a
    governor to delegate to, per-división policies are the micromanage
    weight Toni flagged. Recorded, not built.
  - Done when: an over-mixed partition visibly penalizes, each of the
    three responses measurably works (headless probe), and the
    partition panel explains WHY in one line.
  - **SHIPPED 2026-07-19:** `partition_admin` (treasury.rs) is THE pricing
    function (solver + panel + probe share it): office = fixed
    OFFICE_PART_DAY + Σ cells × ADMIN_PER_CELL × kind.mismatch(class) ×
    admin_mult; institution = GOV_DIV_DAY per division with content, empty
    ones nominal. `PartitionKind::mismatch(ContentClass)` is the
    specialization contract (Campo cheap on agro/×2.0 on urban, Metro the
    inverse…); effective mismatch ≥ OUTPUT_MISMATCH_AT ×1.5 also cuts cell
    output ×0.85. Three-way response: subdivide (repaint kind), INVEST
    ("Admin: Base/Reforzada" row → `reinforced`, +$60/d absorbing 60% of
    the penalty), tolerate (degrade). Panel why-line ("mezcla: X% urbano en
    particion Campo → mas admin y −15% produccion") + ticker on the
    overloaded-count edge. Probe verified all three move the number
    (tolera $84/×2.0, reforzada $120/×1.4, subdivide→Metro $32/×0.7).
    División-scoped policies + AI-governor delegation remain T1.
- **M16 — Save/load** (rescoped 2026-07-18 — the one heavy furniture
  item, alone on purpose): serialize the whole sim — grid layers (10M
  cells × several u8/u16 layers → compress; render images REGENERATE
  from data, don't save them), areas/partitions/divisions, road/rail
  strokes, economy+market+tech+plans+wear state, calendar. **Save
  format carries a version field from day one** (T0 ships saves that
  must survive patches). Before freezing the schema, reserve/version the
  forward contracts from director/09: `CountryId`; separate owner/operator/
  allocation axes; stable IDs for actors/policies/goods/territories; typed
  fiscal and trade-flow records; a stable anonymous-exterior interface; and
  serializable actions usable later by UI/scripts/AI. **Hooks only**—do not
  implement T1/T2/T3 systems inside M16. Autosave on interval. Done when:
  quit at year 1975 mid-crisis, relaunch, continue, nothing lost, and the
  schema can add later-country data without redefining existing records.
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
  6. **Channels are proto-partners:** at T2/W1 bloc/gray become agents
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

Next: [phase-5-t1-state-works.md](phase-5-t1-state-works.md)
