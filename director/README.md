# director/ — Vision & Roadmap for PPV (Project Plus Ultra)

**This folder is the single source of truth for WHAT this game is trying to
become and in WHAT ORDER we get there.** `CLAUDE.md` (repo root) stays the
operational doc — code map, build instructions, hard-won lessons, slice
status. When the roadmap changes, it changes HERE and nowhere else.

Two sub-folders, two speeds (2026-07-17):

- **`dev/`** — the BUILD roadmap: phased, ordered, actionable. What gets
  implemented and in what order. Only settled work lives here.
- **`discussion/`** — the THINKING space: market analyses, art-direction
  debates, feature evaluations, "is this worth building?". Nothing here is
  a commitment. When a discussion concludes, its **Roadmap instructions**
  section says exactly what to change in `dev/` (and/or the numbered
  design docs) — apply it, then mark the discussion applied.

Last update: **2026-07-19**.

## File hierarchy

```
director/
├── README.md                        ← you are here (index + guiding rule)
├── 00-vision.md                     The game I want to make
├── 01-settled-decisions.md          Design decisions — do not re-litigate
├── 02-fun-loop.md                   Definition of "the fun loop is proven"
├── 03-open-problems.md              Known problems that gate the roadmap
├── 04-map-crash-course.md           Game-dev-from-zero primer on OUR map tech
├── 05-art-direction.md              Painted paper map + calm diorama brief
├── 06-areas-system.md               THE CORE DESIGN: areas, traits, growth,
│                                    guides — building a country by divisions
├── 07-convertible-space.md          Divisions born PARTITIONED: boundary-
│                                    carving, real start state (supersedes 06's
│                                    blank-paper framing; its Recursos kind +
│                                    wholesale develop are superseded by 08)
├── 08-political-partitions.md       Partitions are POLITICAL (country →
│                                    division → partition); resources are cell
│                                    DATA; only Económica areas develop/exploit
├── 09-tier-checkpoints.md           THE FINAL GOALS: four product checkpoints
│                                    T0–T3 over world layers W0–W2
├── dev/                             THE BUILD ROADMAP (settled, ordered)
│   ├── phase-0-foundation.md        ✅ DONE — pipeline, streaming, slice
│   ├── phase-1-map-quality.md       ✅ DONE — painted paper map shipped
│   ├── phase-2a-painting-revamp.md  ✅ M1-M5 SHIPPED 2026-07-16 — exit
│   │                                  session PLAYED 2026-07-17
│   ├── phase-2b-convertible-space.md ✅ SLICE SHIPPED 2026-07-16 (Matanzas);
│   │                                  MIGRATED to director/08 model
│   │                                  2026-07-16/17; validated in M6 (2026-07-18)
│   ├── phase-2-fun-loop.md          Prove the loop (areas design, trucks)
│   ├── phase-2c-consequences.md     ✅ M0-M5 ALL SHIPPED by 2026-07-18
│   │                                  (routing/wallet/flows/fuel/pops)
│   ├── phase-3-map-national.md      The map at national scale (T0 support)
│   ├── phase-4-t0-island-works.md   CHECKPOINT T0 — M5.5-M15.9 SHIPPED
│   │                                  (2026-07-18/19); M15.6 smoke/feel +
│   │                                  M16 save/load + M17 menus PENDING
│   ├── phase-5-t1-state-works.md    CHECKPOINT T1 — domestic State: internal
│   │                                  economy/society/politics/reforms
│   ├── phase-6-t2-face-the-world.md CHECKPOINT T2 — named exterior: agents,
│   │                                  churn, pressure, Special Period
│   └── phase-7-t3-world-plays-too.md CHECKPOINT T3 FINAL — symmetric AI,
│                                      sim-LOD, conquest, great powers
└── discussion/                      THE THINKING SPACE (nothing committed)
    ├── README.md                    How discussions work + template
    └── 2026-07-16-market-position.md Market/industry analysis of the idea
        (+ dated 2026-07-17 docs — see discussion/README.md index)
```

## Guiding rule

> **Every feature must serve spatial governance through the
> map-as-game-board.** Infrastructure and logistics are the highest-resolution
> substrate and the player's main direct instrument. Economy, society and
> politics must be causally deep enough to change the governing plan, but
> remain aggregated wherever extra micro-detail creates no new territorial or
> governing decision. When in doubt, build the smallest model that produces a
> new choice on the map, a real winner and loser, or a persistent constraint.

## Related docs (outside this folder)

| File | Role |
|---|---|
| `CLAUDE.md` | Operational: code map, build/run, pipeline notes, lessons, slice status |
| `tools/README.md` | Geodata pipeline usage |
| `geodata_sources.md` | Dataset research reference (still good) |
| `resources_plan.md` | ⚠️ STALE execution plan (Phase 0, already done). Its status table and splat encoding are wrong. Trust `tools/config.py` + `terrain_fragment.wgsl`. |
