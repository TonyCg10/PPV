# 09 — Tier checkpoints: the three games inside PPV

Concluded with Toni 2026-07-17
([discussion/2026-07-17-tier-checkpoints.md](discussion/2026-07-17-tier-checkpoints.md)).
The game's final goals divide into the Tier 0/1/2 gradient from the
core-fantasy verdict — **each checkpoint is a shippable game in itself**,
and each is defined the same way: which HOOKS deepen (the 2c milestones
are hooks, not finished features), what is genuinely NEW, and what a
stranger holds at the end.

## Cross-checkpoint principles

- **Capability vs content:** the pipeline stays region-generic at every
  checkpoint (any country is POSSIBLE); each checkpoint SHIPS a curated
  set. T0 = Cuba (the test bed graduates to first playable). T1 = a
  handful of small/mediums curated for drama. T2 = the roster opens wide.
- **Great powers are structurally T2:** playing the USSR means playing a
  country whose decisions move the world — only the T2 world can be
  moved. A great-power player in a T1 world is a giant in a doll's house.
- **Timeline — scripted history as default churn:** candidate start
  ~1978 progressing to 2050+ (start date = open tuning knob). The
  background world runs scripted history: backdrop at T0 (prices move),
  pressure at T1 (subsidies thin → 1991 → the Special Period hits you),
  contestable at T2 (a non-Yeltsin USSR averting the collapse IS the
  game). Divergence from history grows with tier; past ~the 2020s the
  script runs out and churn goes procedural.
- **Dates vs data:** period-accurate start states are **(b) THE GOAL**
  (Toni, 2026-07-17); modern-OSM themed starts are the honest interim.
  Tooling rule now: keep "era" a future parameter of the start-state
  pipeline, never hardcode the present. (Recorded objection: per-era
  content cost + accuracy-audit surface; overruled — goal, not debt.)

## T0 — "The Island Works" (the logistics game)

World = market only; the game is domestic. Cuba.

- Finish phase 2c: **M4 fuel reserve, M5 pops-as-flow** (pending).
- Hook deepenings: real multi-good prices with movement; **rail** as the
  second mode (OSM strokes already load; high-capacity, expensive,
  inflexible); **upkeep + breakage** (networks decay; a dead bridge is a
  logistics event); **plans v1 + stats UI** (self-authored goals).
- **Presentation layer** (Toni: the current build is "dev raw — a
  backstage"): objects/scattered meshes (the Tiny Glade way), finished
  art pass on the painted-map direction, postprocessing, animations,
  music, sound effects, UI skin. Bar: FINISHED, not lavish — the
  asset-light art direction is the budget control; license audio.
- **Game furniture:** menu, settings, save/load, new-game flow,
  stability. Persistence separates a demo from a toy.
- **Pipeline smoke test** on a second region (a weekend, ship nothing) —
  insurance against Cuba-isms baking into tools/.
- **Exit:** a stranger downloads it, starts Cuba, plays 2–3 hours of
  builder-logistics against the world market, authors a plan, saves,
  returns. A Steam-demo-shaped object.

## T1 — "You Face the World" (THE game, per the vision)

The world acquires agency — asymmetric, nobody else plays the map.

- Agent countries (data-driven interests/moods/levers), **background
  churn** running the scripted-history timeline as pressure,
  war-as-pressure (blockade, sanctions, intervention).
- **Pop-lite classes** + legitimacy politics; **plan teeth** (political
  capital) + forced plans — the **Special Period scenario ships here**
  (it needs agents to author it). Hurricanes (ride T0's breakage
  machinery; falsifier to pull into T0: playtests end rich-and-bored).
  Spatial fuel depots (stockpiles become diplomacy).
- **Roster work:** the curated small/medium countries — start-state
  extraction per country, GHS-POP city seeds, global-scale coast data,
  strategic sim-LOD if bigger countries demand it.
- **Exit:** the full fantasy — govern the island while Washington and
  Moscow act on you — survives a multi-session campaign. Early Access.

## T2 — "The World Plays Too" (horizon)

- Symmetric AI countries playing PPV on their own continuous maps;
  requires **liquid-map AI**. War transfers terrain (conquest = cells
  flip → repaint, the long-dormant mechanism activates).
- **Great powers playable** — the save-the-USSR fantasy is the flagship
  scenario. Roster opens wide.
- Priced as sequel-sized; designed only after T1 ships (core-fantasy
  verdict). No further detail on purpose.

## dev/ mapping

| Checkpoint | dev/ docs |
|---|---|
| T0 | [dev/phase-2c-consequences.md](dev/phase-2c-consequences.md) (M4+M5 pending) + [dev/phase-3-map-national.md](dev/phase-3-map-national.md) + [dev/phase-4-t0-island-works.md](dev/phase-4-t0-island-works.md) |
| T1 | [dev/phase-5-t1-face-the-world.md](dev/phase-5-t1-face-the-world.md) |
| T2 | [dev/phase-6-t2-horizon.md](dev/phase-6-t2-horizon.md) |
