# Balance ledger — deferred tuning notes (spent in M15.5, not before)

Rules (from the iteration discipline, phase-4-t0 §Roadmap M6+):
- Play sessions and dev observations DEPOSIT notes here; nobody tunes
  numbers mid-course — every new system would invalidate the tuning.
- Each entry: date, observation, suspected knob. No fixes, no code.
- M15.5 spends the whole ledger in one sitting against the B2
  spreadsheet, then empties it.

| Date | Observation | Suspected knob |
|---|---|---|
| 2026-07-18 | M9 new-good ratios are first-guess (Niquel 900, Tabaco 800, Petroleo 45, Cultivos 150, Azucar 360, Tablones 550); processed premium ~1.5x per input ton before wages+leg — check mills stay worth building at non-demo distances | tools/11 ratios, chain() ratios |
| 2026-07-18 | Early-game standing costs (wages+admin+food imports+edu) ~$20-25k/day vs small starting income: ~5-6 game months of runway on $2.5M before exports carry. Tight-but-survivable headless; verify feel in play | START_TREASURY, RATION_SHARE, ADMIN_PER_CELL |
| 2026-07-18 | Food scale: RATION_SHARE 0.10 + FEED_PER_TON 250 → Matanzas ration ~76 t/day, ~$14k/day import bill if unplanted. Internal value $250/t > world $150/t (export-food deliberately worse than eating it) | RATION_SHARE, FEED_PER_TON, Cultivos ratio |
| 2026-07-18 | Admin drag $0.4/dev-cell/day ≈ $1.5-2k/day at start scale — Autonoma (−40%) is pocket change today, real at national scale | ADMIN_PER_CELL |
| 2026-07-18 | Mill capacity 30 t/day-in per cell + 10 jobs/cell: a 5-cell central handles 150 t/day — untested at cane-belt scale | MILL_IN_PER_CELL, JOBS_MILL |
| 2026-07-18 | Tech pacing: adopting all six ≈ $2M (forces sequencing, untested); Biotec's 90% literacy gate needs ~2 decades of Edu Fuerte from 0.60 — intended for a 1982 tech, verify it doesn't read as dead content | Tech::base_cost, lit_req, EduLevel::drift |
| 2026-07-18 | Focus bonus (×1.1 export + 2yr/half-cost techs) possibly too weak to FEEL — candidate for more teeth | TechState::price_mult, avail_day/cost |
| 2026-07-18 | M13 plan floors (Ingreso $10k, good 50 t/dia) and mult/plazo presets are first-guess — check a plan can be meaningfully hard without being silly | plans.rs floor(), PLAN_MULTS |
| 2026-07-18 | M14 rail 5x build cost vs 8x capacity + 0.15 mult: untested whether player rail ever beats "more roads" in practice at demo scale | RAIL_COST_PER_KM, RAIL_CAP_MULT, RAIL_MULT |
| 2026-07-18 | M15 wear rates (base 3.6/day, load 11/day, break 4000) target ~3yr quiet / <1yr saturated; Base maintenance $0.1/cell-day ≈ $1.5-2k/day standing bill on the start state — stacked on the other fixed bills, early-game runway shrinks again | WEAR_BASE/LOAD, WEAR_BREAK, Maintenance::rates |
| 2026-07-18 | Fixed bills (sal/adm/edu) charge while broke → visible sovereign DEBT accumulates with no interest or consequence (PPV_MONEY=5000 test: -$161k in 40 days). Honest feedback, toothless mechanic — decide at M15.5 (or M13 plans) whether debt gets interest/limits | day_tick charge order, a future debt mechanic |
