# 03 — Open problems that gate the roadmap

Engine-level detail in `CLAUDE.md` §7. Roadmap-relevant summary:

**Diagnosed 2026-07-15, being fixed in [dev/phase-1-map-quality.md](dev/phase-1-map-quality.md):**

- Cuba painted with dry-steppe texture (Köppen Aw and BSh share one biome
  slot) — reads like Mongolia, not the tropics.
- Biome borders blend across only 1 splat texel (~1 km) → pixelated
  staircase edges.
- No slope response in shading (rock texture bound but unused) → cream
  mountains.
- Coast/land features thinner than one SDF texel (Varadero's peninsula)
  can't resolve → blocky, gameplay-relevant coast; needs OSM-sourced
  regional SDF.
- Performance: dev profile + per-frame material re-upload fixed 2026-07-15;
  profile again before further optimization.

**Deferred to [dev/phase-3-map-national.md](dev/phase-3-map-national.md):**

- Textured terrain only below ~430 altitude → whole-Cuba national view is
  the flat political plane.
- Hard dark horizon at the edge of loaded chunks (no fog/fade).
- RELIEF_EXAGGERATION is constant (5.0) — should scale with zoom.
- Water shallow-band world-width varies per quadtree level (cosmetic).

**Known unknowns for T1 ([dev/phase-5-t1-face-the-world.md](dev/phase-5-t1-face-the-world.md)):**

- **Liquid-map AI — DEFERRED TO TIER 2** (2026-07-17,
  [discussion/2026-07-17-core-fantasy-rethink.md](discussion/2026-07-17-core-fantasy-rethink.md)):
  no longer gates phase 4. Geopolitics is asymmetric through Tier 1 —
  foreign countries are aggregate agents, nobody but the player plays the
  continuous map. Liquid-map AI is needed only if Tier 2 (symmetric AI
  countries) or on-map conquest ever happens.
- **Background churn — the Tier-1 unknown that replaces it:** a static
  outside world rots (players smell cardboard in ~20 hours; EU4's replay
  value is a world that changes without you). The aggregate world sim
  needs crude dynamics — blocs shift, coups happen, abstract wars move
  prices and refugees. Must be designed before Tier 1 commits.
- **Watch: Systemic War** (Q4 2026, real rail/road networks instead of
  region mapping) — reassess our differentiation when it ships.
