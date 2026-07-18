# Tier checkpoints — the three games inside PPV

- **Opened:** 2026-07-17 · **Status:** applied (2026-07-17)
- **Question:** Toni wants the game's FINAL GOALS divided into the Tier
  0/1/2 gradient (core-fantasy verdict) as solid checkpoints — "each one
  could be a game itself". What does each checkpoint contain, and how do
  the existing dev/ phases map onto them?

## Framing (Toni, 2026-07-17)

The shipped 2c milestones are HOOKS, not finished features: wallet → the
future market; fuel reserve → trade dependency; pops-as-flow → the
settlement of the future pop system; internal-streets cost gap →
urbanism; no-upkeep → upkeep. Each checkpoint = which hooks deepen +
what's genuinely new + what a stranger holds at the end.

## Proposed checkpoints (agent, pending verdict)

**T0 — "The Island Works" (the logistics game).** World = market only.
- Finish 2c (M4 fuel, M5 pops-as-flow).
- Deepenings: real multi-good prices with movement; RAIL as second mode
  (OSM strokes already load; high-capacity/expensive/inflexible);
  UPKEEP + BREAKAGE (networks decay; dead bridge = event);
  PLANS V1 + STATS UI (self-authored goals — consistent with the M6 move:
  out of 2c, into this checkpoint).
- Game furniture, named EARLY on purpose: save/load, new-game flow, menu,
  stability. Persistence separates a demo from a toy; it is real
  engineering and must not become a late crisis.
- Exit: a stranger downloads it, starts Cuba 1959, plays 2-3 h of
  builder-logistics vs the world market, authors a plan, saves, returns.
  A Steam-demo-shaped object.

**T1 — "You Face the World" (THE game, per the vision).** World acquires
agency.
- Agent countries (data-driven interests/moods/levers), background churn
  (03's unknown), war-as-pressure (blockade/sanctions/intervention),
  pop-lite CLASSES + legitimacy politics, plan TEETH + forced plans (the
  Special Period ships HERE — it needs agents to author it), hurricanes
  (ride T0's breakage machinery), spatial fuel depots.
- Exit: the full fantasy loop — govern the island while Washington and
  Moscow act on you — survives a multi-session campaign. Early-Access-
  shaped.

**T2 — "The World Plays Too" (horizon).** Symmetric AI countries on
their own continuous maps, conquest, liquid-map AI. Sequel-sized; no
further design until T1 ships (per the core-fantasy verdict).

## Contentious placements (argued)

1. **Second country / "play your own country"** → T1, not T0 (depth on
   one island beats shallow breadth; every T0 system tunes against Cuban
   geography). T0 insurance: run the pipeline ONCE on a second region as
   a smoke test (a weekend, ship nothing) so Cuba-isms can't bake into
   tools/.
2. **Hurricanes** → T1 (want breakage machinery + event UI; T0 already
   carries the furniture load). Falsifier to pull them into T0: playtests
   ending "rich and bored" — same trigger as upkeep's.
3. **Phase mapping** → phase 3 (map national) + phase 4 (rescoped) = T0;
   a NEW phase doc for T1; phase 5 = T2. Phase 4 currently mixes tiers
   (holds Tier-1 geopolitics AND upkeep/plans); the rescope splits it on
   the checkpoint line.

## Refinements (Toni, 2026-07-17, second round)

- **Cuba is a TEST BED, not the scope.** "You could play any country at
  any checkpoint." Agent's split, accepted framing: CAPABILITY vs
  CONTENT — the pipeline stays region-generic (capability at every
  checkpoint, insured by the T0 smoke test), but each checkpoint SHIPS a
  curated set: T0 = Cuba (test bed graduates to first playable); T1 = a
  handful of small/mediums curated for drama; T2 = roster opens wide.
- **Great powers are structurally T2** (Toni concedes): playing the USSR
  means playing a country whose decisions move the world; only the T2
  world can be moved. A great-power player in a T1 world = giant in a
  doll's house.
- **Timeline: scripted history as default churn.** Candidate start 1978,
  progressing to 2050+ (start date = open tuning knob, deferred). The
  background world runs SCRIPTED HISTORY as its default: at T0 it's
  backdrop (prices shift), at T1 it's pressure (subsidies thin → 1991 →
  Special Period hits you), at T2 it's contestable (play a non-Yeltsin
  USSR and averting the collapse IS the game). Divergence from history
  grows with tier; past ~the 2020s the script runs out and churn goes
  procedural (the 2050+ continuation for free). Bonus for Cuba: 1978
  gives 13 years to PREPARE for a collapse you suspect is coming —
  better dramaturgy than 1959 + 32 years of waiting.
- **Dates vs data (honest flag):** start states are built from
  present-day OSM — a "1978" start is THEMED, not historical.
  Recommended permanent posture (c): PPV is a COUNTERFACTUAL about a
  real place, not a historical simulation — geography is real, history
  is a stage set. Period start states become optional someday-content,
  never a debt. Same framing that survived Letter IV's credibility trap.

## Verdict (Toni, 2026-07-17)

1. **Dates vs data: (b) IS THE GOAL** — period-accurate start states,
   eventually. Modern-OSM themed starts are the honest interim; "era"
   stays a future parameter of the start-state pipeline, never hardcoded.
   (Agent objection recorded: per-era content cost + accuracy-audit
   surface. Overruled — a goal, not a debt.)
2. **T0 is a REAL downloadable demo game:** menus, settings, save/load,
   new-game flow AND a finished presentation layer — today's build is
   "dev raw... a backstage": no objects, textures, postprocessing,
   animations, music, effects. All of that enters T0 scope. (Agent
   note: biggest T0 line item for a solo dev; mitigation = the
   asset-light painted-map art direction + licensed audio. Bar:
   finished, not lavish.)
3. **Hurricanes at T1** confirmed (falsifier: rich-and-bored playtests
   pull them into T0).
4. **Phase mapping** resolved by the agent (Toni delegated): phase-4 →
   T0 doc, phase-5 → T1 doc, new phase-6 → T2 doc, 09 = authoritative
   map.
5. **M4 + M5 are pending** — phase-2c doc already matches; no edit.

Plus the second-round refinements above (Cuba = test bed;
capability-vs-content roster; great powers structurally T2; scripted
history as default churn, start ~1978 → 2050+, date = open knob).

## Roadmap instructions (APPLIED 2026-07-17)

1. **NEW [../09-tier-checkpoints.md](../09-tier-checkpoints.md)** — the
   authoritative map: three shippable checkpoints, cross-checkpoint
   principles (capability vs content, great powers = T2, scripted
   history as churn, dates-vs-data posture), dev/ mapping table.
2. **dev/phase-4-game.md → [../dev/phase-4-t0-island-works.md](../dev/phase-4-t0-island-works.md)**
   — T0 completion: real market, rail, upkeep+breakage, plans v1 + stats,
   presentation layer, game furniture, pipeline smoke test. Exit: the
   Steam-demo-shaped object. (Tier-1 content moved out.)
3. **dev/phase-5-horizon.md → [../dev/phase-5-t1-face-the-world.md](../dev/phase-5-t1-face-the-world.md)**
   — T1: agent world, churn, war-as-pressure, pop classes + legitimacy,
   plan teeth + Special Period, hurricanes, depots, urbanism polish,
   roster work. Exit: multi-session campaign, Early-Access-shaped.
4. **NEW [../dev/phase-6-t2-horizon.md](../dev/phase-6-t2-horizon.md)** —
   T2: symmetric AI, liquid-map AI, conquest, great powers
   (save-the-USSR flagship). Undesigned until T1 ships.
5. Links updated: director/README.md tree, 03-open-problems (unknowns
   retargeted to T1/phase-5), phase-3 Next pointer, phase-2c M6 pointer.
   CLAUDE.md §8 points at 09.
