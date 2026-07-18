# Feature stack — the five fights + fuel & plans

- **Opened:** 2026-07-17 · **Status:** applied (2026-07-17)
- **Question:** with the new vision (core-fantasy-rethink) and the code as
  it stands, what are the consequence-layer features and their shapes?

## Framing

The code has nouns (divisions/partitions/areas/exploits/roads/ports/
suitability) and verbs (carve/develop/connect/repaint). What's missing is
one category: CONSEQUENCES. The agreed order routing → wallet → trucks →
inspector is a consequence stack; these are the forks inside each layer.

## Decisions (Toni, 2026-07-17)

1. **Roads: draw-first, engine-assists.** Player draws freehand (the pen
   is the game's tactile identity); the engine PRICES the stroke live and
   shows a dashed cheaper-corridor ghost; optional snap-to-ghost.
   Toni's principle, adopted GAME-WIDE for every future assist:
   **"you can do your own, but the game always helps you"** — suggest,
   never do.
2. **Wallet: capital costs only now (A); upkeep (B) is the COMMITTED
   upgrade goal, not a maybe.** Build costs terrain-priced via the
   routing query; development per cell; income = exports through ports to
   one abstract buyer. Future B: everything needs upkeep, things BREAK
   (a dead bridge is a logistics event; hurricanes later = forced mass
   breakage along a track). Falsifier for adding upkeep early: playtest
   ends rich and bored.
3. **Trucks: flow-graph, not agents.** No dispatch office — vehicles move
   alone as sampled animations of solved flows. HARD requirement:
   capacity is real (congestion on the one road to a port actually caps
   exports), or trucks are decoration.
4. **Pops: after flows.** Pop v1 = a logistic input that FLOWS (workers
   commute on the same graph). The spatial dilemma to preserve: distant
   industrial area → you owe workers a short path, or found a town, or
   mix económica+urbana. Vic3-POP-LITE (classes/culture/religion) is
   FUTURE; agent's recorded caution: commit only to CLASS (spatial
   gameplay: housing/commuting) — culture/religion wait for a country
   where they'd create map decisions (Cuba is fairly homogeneous).
5. **Goals: PLAYER-AUTHORED PLANS, not designer missions** (Toni's idea,
   the most original system in the project). Production stats UI →
   allocation sliders (internal market / pop subsidy / export) → publish
   a commitment like a political campaign: "I will create X jobs, X
   profit exporting X of Y". Theming: five-year plans.

## New system: fuel as national reserve (Toni, from fight 3)

- ONE number that couples everything: consumption ∝ ton-km of flows →
  distance and terrain literally burn fuel (mountain route costs more
  reserve than the coast road — the pillar again).
- Its INFLOW is spatial: fuel arrives on tankers at specific docks → the
  fuel gauge is the Tier-0 geopolitics receptor built into logistics; an
  embargo hurts with zero diplomacy code (the Special Period as a
  mechanic).
- Upgrade path: fuel becomes just another cargo on the flow-graph
  (depots, distribution) — spatial fuel later, national pool v1.
- **Agent's counter-case, pending Toni's yes:** hard-empty reserve = the
  W&R death spiral (no fuel → no exports → no money → no fuel).
  Proposed design rule: **scarcity DEGRADES, never zeroes** — low reserve
  slows flows and shrinks capacity; empty falls back to a trickle (the
  1991 oxen, literally). Player survives collapse ugly-and-slow, never
  stares at a frozen map.

## Architecture consequence (from decisions 3+4 + fuel)

**The flow-graph is the universal machine:** goods flow to ports, pops
flow to jobs, fuel flows from docks — three cargo types, ONE system.
Build once; much of the future feature list becomes configuration.

## Plans: shape + failure mode

- Failure mode (agent): blank-canvas goal systems get ignored — a plan is
  only a mechanic with TEETH. The teeth are POLITICAL CAPITAL: deliver →
  legitimacy; miss → pressure. Plans become the interface to the future
  Democracy-4-ish politics layer, and later to geopolitics (a trade deal
  = a plan whose counterparty is a foreign agent). Scenario content
  collapses into the same system (the Special Period = a plan the
  situation forces on you).
- **Proposed v1 (pending Toni's yes):** plan = metric + target + deadline
  chosen from the stats UI; game tracks progress and renders a VERDICT at
  the deadline. Sliders-as-simulator and consequences are the upgrade
  path.

## Anti-feature list (guarding scope — all wait behind a fun playtest)

No politics levers, no mixed-area UI, no depletion, no taxes, no second
country, no war anything, no multiplayer. Tourism deliberately parked:
scenic suitability data exists but its DECISION isn't found yet.

## Verdict

Concluded 2026-07-17. Both open items accepted by Toni ("with these ideas
let's write the roadmap"): the fuel rule **scarcity degrades, never
zeroes**, and **plan v1 = metric + target + deadline + tracked verdict**.
Together with fights 1–5 this fixes the consequence stack:
play-session baseline → routing/corridor (exit gate) → wallet + calendar
→ flow-graph + trucks → fuel reserve → pops as flow → plans + stats UI.
Two game-wide design rules adopted: "you can do your own, but the game
always helps you" and "scarcity degrades, never zeroes".

**AMENDED 2026-07-17 (Toni, after M1–M3 shipped):** plans v1 + stats UI
(the fight-5 outcome) moved OUT of phase-2c into phase 4 — plans are
political machinery and 2c is logistics. Agent objection recorded in
phase-2c: if the validation play session ends "works but why care", the
missing self-authored goal is the first suspect.

## Roadmap instructions (APPLIED 2026-07-17)

1. **NEW [../dev/phase-2c-consequences.md](../dev/phase-2c-consequences.md)**
   — the full milestone plan (M0–M6) with per-milestone done-when
   criteria, both design rules, and the explicit not-in-this-phase list.
2. **dev/phase-2-fun-loop.md** — build order now points at phase-2c.
3. **dev/phase-4-game.md** — committed upgrades recorded: upkeep +
   breakage (hurricanes as mass breakage), spatial fuel, pop-lite
   (class-first), plan teeth (political capital, sliders, forced plans as
   the scenario system).
4. **CLAUDE.md** §8 pointer updated to phase-2c.
