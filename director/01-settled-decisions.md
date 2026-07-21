# 01 — Settled design decisions (do not re-litigate)

Engine-level canonical details live in `CLAUDE.md` §1; this is the design
record.

1. **The map IS the game board** — height/biome/river/coast data become
   terrain rules, not decoration.

2. **Liquid map, not static provinces** — two layers over one cell grid:
   - *Control* — soft influence field (`territory.rs`), good for war
     frontiers.
   - *Administration* — a `division_id` per cell that the owner **paints**.
     Divisions are dynamic objects (name, kind: Autonomous/SEZ/Military…,
     modifiers). Win a war → cells flip owner → repaint into your divisions.

3. **Two sim resolutions (sim-LOD):** strategic ~10 km/cell (whole world,
   always) + urbanism ~1 km/cell (active region only). A "province" ≈ 100 km²
   ≈ 100 cells at 1 km. Cell size is the fun-vs-realism knob.

4. **Detail floor:** global ~90 m base + on-demand OSM for the active region
   + procedural below that. Quadtree/slippy tiles are the delivery mechanism.

5. **Fun-loop-first.** The last iteration died polishing a pretty Earth — the
   beauty was never the novel feature. Scope: ONE small country (**Cuba**,
   camera starts on Havana province) until the paint-a-division /
   move-a-resource loop is proven fun. Committed to Bevy/Rust — no more
   engine switches.

6. **Real-time, Paradox-style — NOT turn-based** (Toni, 2026-07-16).
   Continuous simulation with pause and speed controls, like Vic3/HOI4.
   Growth, flows and construction advance with game time. (The urbanism
   sim's 1 Hz cadence is an implementation tick, not a "turn" — don't
   read game design into it.)

7. **Layered world fidelity; war transfers terrain only at W2/T3**
   (Toni, 2026-07-17, revised 2026-07-19;
   [discussion/2026-07-19-tier-checkpoints-reassessment.md](discussion/2026-07-19-tier-checkpoints-reassessment.md)).
   The core is governing a real place; the world is REQUIRED but asymmetric
   first. W0 = anonymous market/channels/shocks (T0+T1); W1 = named aggregate
   counterparts with interests, budgets, memory and levers acting ON you
   (T2); W2 = countries governing and competing through shared capabilities
   plus sim-LOD (T3). War is pressure/intervention through W1/T2; terrain
   transfer and conquest activate only at W2/T3. The outside world lives
   behind one stable interface: W1 deepens W0 and W2 keeps aggregates as its
   low-fidelity backend rather than replacing earlier layers.

8. **Countries are CONFIGURATIONS, not classes** (Toni, 2026-07-17 —
   "one of the biggest reasons I wanted to create this game";
   [discussion/2026-07-17-t0-mechanics-inventory.md](discussion/2026-07-17-t0-mechanics-inventory.md)
   §B4). There are NO ideology types, no government-form checklists, no
   Vic3-style label modifiers. A country is the sum of its concrete
   mechanisms: painted planned-vs-market territory (B3), how power
   changes hands, what pops may do. **No mechanic may ever read the
   ideology label; labels are outputs, never inputs — modifiers only
   come from concrete mechanisms.** Ideology space is a cube
   (economic/political/social axes), each axis MEASURED from actual
   state, assembled one axis at a time as its mechanics ship (T0:
   economic seed; T1: complete domestic mechanisms). Self-declaration exists
   as a speech act — a standing
   PLAN the world and your pops grade you against; the hypocrisy gap
   (declared vs measured) is diplomatic and domestic leverage, not a
   modifier.

9. **One integrated pillar: SPATIAL GOVERNANCE; asymmetric depth**
   (Toni, 2026-07-19,
   [discussion/2026-07-19-spatial-governance-depth.md](discussion/2026-07-19-spatial-governance-depth.md)).
   This supersedes the older wording “one deep pillar, every other system
   shallow.” The continuous map plus infrastructure/logistics remain the
   highest-resolution substrate and the player's main direct instrument, but
   economy, society and politics are strategically complete, causally deep
   engines of viability, distribution and authority—not modifiers decorating
   a construction sandbox. Their representation is deliberately compressed:
   areas/sectors/cohorts/organizations instead of every firm, person or
   politician; episodic high-impact decisions instead of independent
   micromanagement loops. High causal and decisional depth in every governing
   domain; high resolution and attention only where topology, localization or
   microstructure creates a new territorial/governing decision.

   Inclusion tests: removing a domain must change the territorial optimum; a
   perfect network cannot erase insolvency, social incapacity or political
   resistance (and macro policy cannot erase geography); major works and
   reforms must cross economic, social, political and spatial layers; and any
   detail that can be compressed without changing a choice is aggregated.

10. **Four PRODUCT checkpoints over three WORLD layers** (Toni, 2026-07-19,
    [discussion/2026-07-19-tier-checkpoints-reassessment.md](discussion/2026-07-19-tier-checkpoints-reassessment.md)).
    T0 “The Island Works” = frozen territorial/logistics foundation at W0;
    T1 “The State Works” = finite, strategically complete domestic government
    at W0; T2 “You Face the World” = named aggregate counterparts at W1; T3
    “The World Plays Too” = the FINAL symmetric-world objective at W2. These
    are one cumulative product line, not equal-duration branches. Once a
    checkpoint passes its stranger-facing exit, new systems move forward
    unless they fix a demonstrated exit blocker. T3 is no longer an optional
    sequel horizon; its detailed design waits, but its architectural risks are
    retired continuously through generic IDs/actions, a stable aggregate
    backend, sim-LOD conservation and bounded headless AI probes.

Next: [02-fun-loop.md](02-fun-loop.md)
