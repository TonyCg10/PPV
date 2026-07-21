# 09 — Product checkpoints and world fidelity

Originally settled as three checkpoints on 2026-07-17, then superseded by
the four-checkpoint ruling with Toni on 2026-07-19
([discussion/2026-07-19-tier-checkpoints-reassessment.md](discussion/2026-07-19-tier-checkpoints-reassessment.md)).

PPV now distinguishes **product checkpoints** T0–T3 from **world-fidelity
layers** W0–W2. A checkpoint is a tangible, cumulative game a stranger can
hold and test. A world layer describes how much identity, agency and spatial
simulation exists outside the player's country.

## World-fidelity layers

| Layer | The exterior is… | Product use |
|---|---|---|
| **W0 — anonymous sector** | Market, channels, prices, credit boundary and scripted shocks without named counterpart agency | T0 and T1 |
| **W1 — named counterparts** | Aggregate countries/blocs/organizations with interests, budgets, relationships, memory and levers acting on the player | T2 |
| **W2 — symmetric agency** | Countries govern and compete through shared capabilities; sim-LOD chooses aggregate, strategic or detailed resolution | T3 |

**War transfers terrain only at W2/T3.** Through W1/T2, war is blockade,
sanction, threat, intervention and other pressure. W1 deepens the W0 backend;
W2 retains aggregate countries as its low-fidelity layer instead of replacing
the world model.

## Cross-checkpoint principles

- **One cumulative line, not four branches.** Each checkpoint is shippable
  when reached; development continues forward on the same product.
- **Exit discipline:** once a checkpoint passes its stranger-facing exit
  test, no new system enters it unless it fixes a demonstrated exit blocker.
  Desirable adjacent work moves forward or to backlog.
- **Hypotheses, not equal calendars:** checkpoint size may differ radically.
  T1 is expected to be the largest domestic body of work; T2 may be smaller in
  mechanics while large in content and balance.
- **Spatial-governance depth:** every governing domain must change decisions,
  winners/losers or persistent constraints, but only map-relevant topology,
  localization or microstructure earns high resolution
  ([00-vision.md](00-vision.md) + settled decision 9).
- **Capability vs content:** the pipeline and domestic engines stay
  country-generic. T0 ships Cuba. T1 proves a deep Cuban domestic campaign.
  T2 ships the curated named cast needed to make Cuba face the world. T3 opens
  playable breadth and great powers; high-fidelity scenarios may remain
  curated.
- **Timeline:** candidate start ~1978, progressing to 2050+ (open tuning
  knob). W0 supplies historical price/shock backdrop; W1 turns that history
  into identifiable pressure; W2 makes it contestable. Past the scripted
  horizon, churn becomes procedural.
- **Dates vs data:** period-accurate start states remain THE GOAL;
  modern-OSM themed starts are the honest interim. Keep `era` a future
  pipeline parameter rather than hardcoding the present.

## T0 — “The Island Works” (foundation, W0)

T0 proves that the continuous territory, construction and logistics form a
coherent game. It is **frozen as the current foundation**: shipped domestic
hooks remain, but no new domestic system enters unless the exit test exposes a
real blocker.

- Continuous map, liquid administration, areas and resource data.
- Construction/obras, production chains, roads/rail, capacity/congestion,
  maintenance and breakage.
- Population, employment/migration, food/fuel scarcity, treasury/debt,
  anonymous world market, plans, technology, fiscal/admin seeds and legibility.
- Persistence, menus/stability, finished-not-lavish presentation and a
  second-region pipeline smoke test.

**Exit:** a stranger downloads Cuba, plays for 2–3 hours, builds, understands
spatial consequences, authors a plan, saves and returns without a terminal.
A Steam-demo-shaped object.

## T1 — “The State Works” (domestic game, W0)

T1 proves that governing internally is a complete multi-session game before
the exterior gains names or agency. “Everything domestic” means coverage of a
finite v1 competency matrix, not every possible ministry or procedure.

- Internal market, prices, ownership (state/private/cooperative), enterprise,
  investment and aggregated credit.
- Territorial cohorts/classes, work/income/consumption, services, education,
  migration and organization where they change governing decisions.
- Fiscal/financial government: typed revenues/spending, debt consequences,
  budgets and state capacity.
- Political organizations configured by the country—parties, factions,
  unions, military, business and civic bodies—plus coalitions, legitimacy and
  regime-specific power change.
- Laws and reforms with negotiation, implementation, resistance, spatial
  winners/losers and persistent effects.
- Territorial delegation, division-scoped mandates, plan teeth, spatial
  stocks/services and integrated domestic crises.
- The exterior remains the anonymous W0 accounting sector.

A competency family counts as covered only when it has a governing verb, real
cost, observable result, identifiable winners/losers, political feedback and
at least two configurations produced by mechanisms rather than ideology
labels.

**Exit:** a multi-session campaign supports at least two viable
political-economic configurations, a disputed reform with spatial
winners/losers, an endogenous crisis and a real legitimacy/power cycle without
named foreign intervention.

## T2 — “You Face the World” (counterpart game, W1)

T2 completes the original fantasy of governing the country while the world
acts on it. The W0 sector decomposes into named, data-driven aggregate actors.

- Countries, blocs and organizations with interests, budgets, relationships,
  memory and explicable actions.
- Bilateral trade, credit, aid, investment, technology and treaties.
- Sanctions, blockades, threats, intervention, migration/refugees and
  background churn; no terrain-transfer conquest.
- Every external action lands through spatial interfaces—ports, flows,
  projects, depots, territory or people.
- The Special Period emerges from identifiable actor relationships and
  decisions rather than only a dated modifier.

**Exit:** patron, rival and alternative partners pursue goals, remember the
player and materially alter visible flows through a multi-session campaign.

## T3 — “The World Plays Too” (final symmetric world, W2)

T3 is the **final product objective**, not an optional sequel horizon.
Detailed product design waits for evidence from earlier checkpoints, while
technical risks are retired continuously.

- AI countries use the same capability/action model as the player to plan,
  build, reform, trade, pressure and wage logistical war.
- Sim-LOD keeps the world active at aggregate/strategic resolution and
  promotes relevant regions to the detailed continuous map; transitions
  conserve stocks, ownership and flows.
- Markets and diplomacy emerge from countries acting on one another.
- War gains fronts, supply and terrain transfer: cells flip control/owner and
  are repainted into the winner's administration.
- Great powers become playable; saving or transforming the USSR and changing
  1991 are flagship emergent possibilities. The roster opens wide.

**Exit:** a stable multi-decade world where small and great powers govern,
compete and alter history, and aggregate↔detail transitions preserve state.

## Architectural insurance

Before T0 freezes its save format, record forward-compatible hooks:
`CountryId`; ownership/operator/allocation axes; versioned actor, policy,
good and territory IDs; typed fiscal/trade flows; a stable external-sector
interface; and serializable actions usable later by UI, scripts and AI. These
are contracts, not premature T1 systems.

Before T2 closes: every external interaction carries `WorldActorId`,
bilateral relationship and memory; aggregate and detailed countries share a
capability/action interface; an unshipped headless spike lets one small AI
country make domestic/logistics decisions; and aggregate↔detail conservation
is tested.

## Falsifiers

Reopen this structure if T0 needs another major domestic system to sustain
2–3 coherent hours; T1 cannot sustain meaningful domestic strategies with W0;
the W0/W1 backend cannot survive detailed countries; the T1 competency matrix
expands without changing its exit; or a bounded spatial-AI spike cannot make
useful decisions under sim-LOD.

## dev/ mapping

| Checkpoint | dev/ docs |
|---|---|
| T0 | [dev/phase-2c-consequences.md](dev/phase-2c-consequences.md) + [dev/phase-3-map-national.md](dev/phase-3-map-national.md) + [dev/phase-4-t0-island-works.md](dev/phase-4-t0-island-works.md) |
| T1 | [dev/phase-5-t1-state-works.md](dev/phase-5-t1-state-works.md) |
| T2 | [dev/phase-6-t2-face-the-world.md](dev/phase-6-t2-face-the-world.md) |
| T3 | [dev/phase-7-t3-world-plays-too.md](dev/phase-7-t3-world-plays-too.md) |
