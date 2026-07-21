# Balance ledger — deferred tuning notes (spent in M15.6 step 5, not before)

Rules (from the iteration discipline, phase-4-t0 §Roadmap M6+):
- Play sessions and dev observations DEPOSIT notes here; nobody tunes
  numbers mid-course — every new system would invalidate the tuning.
- Each entry: date, observation, suspected knob. No fixes, no code.
- M15.6 step 5 spends the whole ledger in one sitting against the B2
  spreadsheet (after the smoke + feel sessions), then empties it.
  (Renumbered from M15.5 when obras landed in front.)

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
| 2026-07-18 | M15.5 obras deposits: B5 material consts first-guess (road 40 áridos/cell, rail 80+20, dev 35+15); en-obra way = connective-but-gated (full connectivity-gating = v2 question); obras-import availability (bloc 150+80, gray 50+25 t/day) and the bread-before-bricks guard (no imports in the red) are first-guess policy | OBRA_* consts, base_import_avail, the treasury>0 guard |
| 2026-07-18 | M15.6 step 0 deposit: exploit SWITCH (reconversion) is FREE in v1 — if flipping a whole belt to café trivializes the quota wall, the knob is obra retooling time on switch | develop_area switch branch |
| 2026-07-18 | M15.6 step 1 deposit: debt-lite numbers first-guess — interest 10%/yr daily, austerity at -$250k, exit -$50k, morale ×0.85 | DEBT_INTEREST_YR, AUSTERITY_AT/EXIT/MORALE |

## M15.6 step 2 — calibration sweep (2026-07-18, agent, headless PPV_* runs + analytics)

Proposal table: current → proposed → why. NOTHING applied — step 5 tunes
in one sitting after the smoke (step 3) and feel (step 4) sessions.
Measured on the Matanzas demo start (PPV_DEMO PPV_SPEED=16 PPV_LEDGER=1).

| # | Knob | Current | Measured / derived | Proposal | Why |
|---|---|---|---|---|---|
| 1 | Early runway (#2,#10) | START_TREASURY $2.5M | With obras+imports live: dip to −$42k by day 30 (dev charges + import burst), recovery by month 2, then caja parks ~$0 (materials+cash-throttled growth, venta $13k/d at demo scale). Austerity never fires on default start. HAMBRE fires briefly (day ~14) while the till is red | KEEP $2.5M; judge the day-14 HAMBRE blip in the feel session — if it reads as noise, raise start or delay the food order 2 weeks | Tight-but-survivable is the design goal; the dip is the bootstrap story |
| 2 | Obras pacing vs B5 anchor | road 40 t/cell, dev 50 t/cell | 50 km road = 8,000 t áridos → ~6.5–9 months on a dedicated 40 t/d cantera. Municipio transform ≈ 16,000 t → ~13 months. Demo's tiny 24-cell cantera: ~1 road cell/13 days (starved, correct) | KEEP the B5 consts — both anchors land inside their target bands (6–12 mo / 1–2 yr) | First-guess numbers hit the contract; don't touch what's on target |
| 3 | Cantera price ratio (#1) | 300 (M2-era export price) | Real aggregate ≈ $15/t ≈ ratio 5–15; at 300 an import-built dev cell costs ~$23k vs $3k domestic dev charge — 8× penalty reads as absurd, and cantera-as-export rivals café | 300 → ~60, trim export cap 500 → 300 t/d | Obras gave áridos an internal consumer; the export role should shrink. At 60, imported dev cell ≈ $9k ≈ 3× domestic — expensive, not silly |
| 4 | Tablones ratio (#1) | 550 | Chain constraint: ratio × 0.6 must beat Madera 220 → ratio > 367 or the aserradero LOSES money. 550/220 = 2.5× spread ≈ real sawn/roundwood | KEEP 550 | The mill premium constraint binds from below; current value is right |
| 5 | Mill viability vs distance (#1,#5) | Central +$60/t-input net of trivial wages ($0.67/t) | Transport charges the player nothing per-km (only fuel nationally + capacity) → a reachable mill is ~always profitable; distance bites via congestion/quota only | KEEP for T0; revisit if feel session shows mills as no-brainers — knob is chain ratio, not wages | The two-leg DECISION exists (where, not whether); pricing per-km transport is a bigger design change |
| 6 | Rail breakeven (#9) | 5× cost, 8× cap, 0.15 mult | Parallel-roads equivalence: corridor >~1,250 t/d → rail strictly cheaper; <~500 t/d roads win; saturated-road WEAR (Base can't keep up) tips rail earlier on hot corridors | KEEP; demo-scale corridors (250–500 t/d) make rail marginal — correct at national scale | The knob does what M14 intended; verify feel at cane-belt scale |
| 7 | Tech pacing + Biotec gate (#6) | 6 techs ≈ $2.25M; Biotec lit 0.90 | Edu Fuerte drift 0.00015/d → 0.60→0.90 in ~5.5 yr (ledger #6's "2 decades" was a miscalc), reachable ~1965 ≪ Biotec 1982; $2.25M affordable within a few years at demo-scale venta | KEEP costs; consider Biotec lit gate 0.90 → 0.92 or Fuerte drift −20% if the gate should BITE (it currently can't fail) | A gate nobody can miss is dead content — small tighten makes Edu Fuerte a real bet |
| 8 | Plan floors (#8) | Ingreso $10k, good 50 t/d | Demo-scale venta $13k/d → x1.25 plan = $16k target: meaningful. At island scale floors become trivial | KEEP at T0 demo scale; floors need an island-scale pass when the start state extends (open thread) | Floor sanity is scale-relative; island-scale hole is already an open thread |
| 9 | Admin drag (#4) | $0.4/dev-cell/d | $1–2k/d at demo scale — pocket change vs $6k food; Autonoma −40% invisible | KEEP until island scale (10× cells makes it real); feel session judges legibility only | Same scale-relativity as #8 |
| 10 | Food scale (#3) | RATION_SHARE 0.10, FEED 250/t | Comida ≈ $6k/d steady at demo scale — the LARGEST standing bill; drives the whole early arc | KEEP mechanically; the feel session judges whether "food is the budget" reads as intended Cuba texture or as noise | It IS the historical texture; needs a human judgment, not a measurement |
| 11 | Debt-lite numbers (step 1) | 10%/yr, −$250k, ×0.85 | Broke start (PPV_MONEY=1000): AUSTERIDAD fires day ~50, dated; default start never triggers it | KEEP as shipped; feel session checks the morale hit is FELT (empleo dips visibly) | First contact with the mechanic should come from play, not from a spreadsheet |

Sweep verdict: the B5 obras anchors and the debt-lite shape land on
target; the ONE number that must move at step 5 is the Cantera ratio
(#3). Everything else is keep-and-verify-in-feel.

## M15.7 deposits (2026-07-18 — producción heredada + semilla fiscal,
## ruled by Toni; see
## discussion/2026-07-18-fiscal-circle-born-working-start.md.
## NOTE: row #1's "bootstrap story" KEEP is OVERRULED by this ruling —
## re-measure rows #1 and #10 after M15.7 lands.)

| Date | Observation | Suspected knob |
|---|---|---|
| 2026-07-18 | Born-working start: share of campo area born as developed Caña + central count are first-guess (40%, 3–6 centrales); target = day-1 net ≈ modest breakeven. Too much inherited economy → "nothing to do"; too little → the caja-a-cero start returns | tools/10 born-planted share, central count/placement |
| 2026-07-18 | Servicios tariff (agua/electricidad, the tax-system seed) $0.05/housed pop/día is first-guess — taxes ABSTRACT income (only worksite wages are modeled), so it must stay small or it's free money scaling with population; candidate modifier: × fed_factor (empty shelves → uncollectable) noted, not v1 | TARIFF_SERVICIOS, future fed coupling |

## M15.7–M15.9 deposits (2026-07-18/19, shipped)

| Date | Observation | Suspected knob |
|---|---|---|
| 2026-07-19 | M15.7 born share BORN_CANA_SHARE 0.40 → ~73k cane cells + 5 centrales; day-1 economy runs (venta ~$92-240k/d, grows to +$6.68M by day 900) but empleo only ~9% (the born belt out-demands the modeled workforce ~76k) → production runs at ~OUT_FLOOR floor. "Running-but-inefficient" as the ruling wanted, but verify the low-empleo READ isn't confusing; re-measure sweep rows #1 (runway) + #10 (food share) — early months still dip to -$359k before recovery | BORN_CANA_SHARE, CENTRALES count, WORKFORCE_SHARE interaction |
| 2026-07-19 | M15.7 target was "day-1 net ≈ modest breakeven"; measured: net negative first ~2 months (dip -$359k) then clearly viable. Slightly short of day-1 breakeven — tune born share DOWN or starting treasury if the early dip reads as broken in the feel session | BORN_CANA_SHARE, START_TREASURY |
| 2026-07-19 | M15.7ii Servicios tariff $0.05/housed-pop/day → ~$10k/day at Matanzas scale (191k housed). Small vs the wage bill as intended (taxes abstract income). Verify it stays "small utility flow", not free money, when the start state extends to island scale | SERVICIOS_RATE |
| 2026-07-19 | M15.9 burocracia: total adm ~$24k/day at demo scale (offices content-scaled + one active division's GOV_DIV_DAY $400). 8 partitions flagged overloaded from day 1 — small start-state towns (<60 cells) sit in Campo "Municipio X" partitions (Urban content ×2.0 mismatch); mild (towns produce no goods so only admin $ bites, no output penalty). Verify the day-1 BUROCRACIA ticker + 8 overloaded reads as "reform opportunity", not "broken start" | GOV_DIV_DAY, OFFICE_PART_DAY, ADMIN_PER_CELL, mismatch curve |
| 2026-07-19 | M15.9 numbers first-guess: GOV_DIV_DAY $400 / empty $10, OFFICE_PART $4 / empty $0.5, REINFORCE $60/day absorbing 60% of mismatch (K 0.4), OUTPUT_MISMATCH_AT ×1.5 → −15% output. At island scale (15 active divisions) gov cost becomes $6k/day — real. Probe verified three-way response: tolera Campo $84/×2.0, reforzada $120/×1.4, subdivide→Metro $32/×0.7 | GOV_DIV_*, OFFICE_PART_*, REINFORCE_*, OUTPUT_MISMATCH_* |
