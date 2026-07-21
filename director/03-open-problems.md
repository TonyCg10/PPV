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

**Known unknowns beyond T0 (remapped 2026-07-19):**

- **T1 domestic power transition**
  ([dev/phase-5-t1-state-works.md](dev/phase-5-t1-state-works.md)): is
  removal from power a lose state, endless pressure, or continuation as the
  successor State? Resolve when legitimacy/power is designed; the answer must
  work across regime configurations rather than impose one election template.
- **T1 completeness boundary:** the finite competency matrix + integrated
  crisis exit is settled, but each family still needs its own design. Reopen
  scope if the matrix expands without changing the exit test.
- **Background churn — T2's central unknown**
  ([dev/phase-6-t2-face-the-world.md](dev/phase-6-t2-face-the-world.md)):
  a static outside world rots. Named aggregate actors need crude autonomous
  dynamics—blocs shift, coups and abstract wars move prices/people—without
  prematurely running detailed countries.
- **Liquid-map AI — T3's central unknown**
  ([dev/phase-7-t3-world-plays-too.md](dev/phase-7-t3-world-plays-too.md)):
  symmetric agency and conquest require AI over player-drawn political
  geography. Retire risk before T2 exits with a bounded headless country spike
  plus aggregate↔detail conservation tests; do not simulate the whole world at
  0.25 km.
- **Watch: Systemic War** (Q4 2026, real rail/road networks instead of
  region mapping) — reassess our differentiation when it ships.
