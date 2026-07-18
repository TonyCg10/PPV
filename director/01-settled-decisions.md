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

7. **Tiered geopolitics; war is pressure until Tier 2** (Toni, 2026-07-17,
   [discussion/2026-07-17-core-fantasy-rethink.md](discussion/2026-07-17-core-fantasy-rethink.md)).
   The core is governing a real place; the world is REQUIRED but
   asymmetric first: Tier 0 world-as-market → Tier 1 world-as-counterpart
   (data-driven agents with interests and levers that act ON you) is THE
   GAME; Tier 2 (symmetric AI countries playing the continuous map) is a
   horizon possibility only after Tier 1 ships fun — a sequel-sized
   expansion, not an increment. War transfers terrain ONLY at Tier 2;
   until then it is pressure and intervention (the §2 conquest mechanism
   stays built, it just activates at Tier 2). Foreign countries live
   behind a stable data interface so the world layer stays swappable.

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
   economic only). Self-declaration exists as a speech act — a standing
   PLAN the world and your pops grade you against; the hypocrisy gap
   (declared vs measured) is diplomatic and domestic leverage, not a
   modifier.

Next: [02-fun-loop.md](02-fun-loop.md)
