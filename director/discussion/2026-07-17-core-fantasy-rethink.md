# Core fantasy rethink — governance game, not grand strategy?

- **Opened:** 2026-07-17 · **Status:** applied (2026-07-17)
- **Question:** Toni re-articulated WHY this game exists, and the fantasy he
  named may not be the one 00-vision.md commits to. What is the core fantasy,
  and what does it demote or promote in the design?

## The fantasy as Toni stated it (2026-07-17, verbatim in spirit)

- Origin: the awe of realizing how much exists in a place barely visible
  from orbit — one province holds thousands of towns, roads, ranches,
  tourism spots. "What about a city builder / Anno-like game but in the
  real world at real sizes?"
- Paradox critique: deep but scripted and stagnant; solved after enough
  hours; static province modifiers are arbitrary (same mountain, penalty
  here, bonus there); Vic3's arable-land/pollution systems are
  province-count artifacts — Cuba as 1 (now 3) provinces is punished by
  data decisions, not geography.
- The emotional core: **the armchair-statesman fantasy** — "actual
  politicians don't make correct decisions; this should be done; what
  better place to test that than a game."
- Democracy 4 is the one future inspiration Toni explicitly keeps (politics).
  War / rival nations were conspicuously ABSENT from the retelling.

## Discussion (the argument so far)

**Three separable components, different evidence:**

1. **Scale-awe** — commercially validated by MS Flight Simulator ("my house
   is in the game") and the dominance of real-city maps in Cities Skylines
   workshops. The engine's continuous zoom already delivers the core moment.
2. **Systems fairness** — the continuous map structurally fixes the
   province-artifact problem: modifiers emerge from real terrain. This is
   the genuine mechanical differentiator (already in the docs).
3. **Armchair statesman** — EXACT prior art exists: Eversim's Power &
   Revolution (Geopolitical Simulator series). Unusable spreadsheet UI,
   bad reviews, yet 15+ years of niche sales → the demand survives even
   atrocious execution. PPV's angle: govern ON THE MAP, not through menus.

**Traps identified (agent's counter-case):**

- **Credibility trap:** "test what should be done" implies the sim can
  arbitrate correctness — it can't; a sim proves its own assumptions.
  Surviving frame: counterfactual fantasy ("what would you do with this
  land?"), NOT policy simulator. Bonus heat: simulating real Cuba is
  politically charged; the playful-vs-earnest framing decides exposure.
- **Recognition trap:** scale-awe is strongest where the player has
  personal geography. Full form of the fantasy = "any region on Earth" —
  a scope gravity-well. Discipline: Cuba is the proof of the fantasy;
  "your country" is the horizon, never the next step.
- **Drama vacuum:** a peaceful governance game needs a story generator to
  replace war. Workers & Resources uses scarcity cascades. Cuba's native
  candidate: hurricanes — spatial, terrain-interacting, periodically test
  the player's networks. SOME pressure source must exist.

**Consequences if the governance reading wins:**

- War drops from "shallow pillar expression" to "maybe someday / never".
- The phase-4 known unknown "liquid-map AI" (03-open-problems.md) largely
  dissolves — the antagonist is scarcity/terrain/domestic politics, not
  rival generals. Democracy 4-style opposition is promoted to the future
  antagonist engine.
- Inspiration table shifts: Anno / Workers & Resources / Transport Fever
  replace HOI4; Vic3 stays as the anti-model for province artifacts.

**RESOLVED 2026-07-17 (Toni):** the fantasy DOES include geopolitics —
"you face your country and the world too." Democracy 4 is explicitly
disliked for the opposite reason: trapped in one country, no geopolitical
interaction. Pure-governance reading is DEAD; the vision stays hybrid.

**The tier frame (agent, same session) — what "facing the world" can mean:**

- **Tier 0 — world as market:** prices, trade partners, embargo = price
  shock (Anno / Workers & Resources model). Economics, not geopolitics.
- **Tier 1 — world as counterpart:** foreign countries are AGENTS with
  interests and levers (sanction, court, aid-with-strings, threaten) that
  act ON you but don't play their own copy of the game. Asymmetric.
- **Tier 2 — world as symmetric players:** every country paints its own
  continuous map (EU4 model). Resurrects liquid-map AI at max difficulty +
  world-scale data/sim. The graveyard tier for a solo dev.

**Argument on the table:** for a SMALL-country start, Tier 1 IS grand
strategy — small-country geopolitics is asymmetric in reality (Cuba
navigates between giants, it doesn't out-build them). Cuba having no land
borders defers terrain-level war AI for free. Architecture implied: TWO
SIMS at two resolutions — inside the borders the continuous map (deep);
outside, countries as aggregate data with crude background dynamics
(blocs shift, abstract wars move prices/refugees). The interface between
them is SPATIAL: the world reaches the player through the map (embargo =
ships stop arriving at Mariel; aid = tankers at a dock). "Geopolitics you
can see from a port" — vs Democracy 4 / Power & Revolution where the
world is a menu. Showcase-scenario candidate: the Special Period (1991 —
patron collapses, 80% of trade evaporates, networks tested).

**Known cost of Tier 1:** static worlds rot — EU4's replay value is a
world that changes without you. Tier 1 needs background churn or players
smell cardboard in ~20 hours.

**Named falsifier (updated):** if the fantasy requires eventually playing
a GREAT POWER (US/China/Brazil — symmetric geopolitics), Tier 2 is the
true destination and Tier 1 only a staging area — then liquid-map AI is
DEFERRED, not dissolved, and must be written down as the horizon.

## Related earlier thread (same session, unresolved)

Engine-vs-game clarification: what Toni calls "the engine" is the
game-systems substrate on top of Bevy (Paradox analogy: the map system,
not Clausewitz — which was itself extracted from shipped games, not built
first). Proposed substrate exit gate, pending Toni's verdict: **"the map
can answer a terrain-cost query and show it"** (corridor preview / routing
over slope data) — the last load-bearing piece that makes geography
strategic rather than merely legible. Wallet/trucks/ledgers sit ABOVE that
gate as product, not substrate.

## Verdict

**Concluded 2026-07-17 (Toni), one sub-question open.**

The vision is HYBRID, layered as a tier gradient that doubles as build
order:

1. **The core is the governance fantasy on the continuous map** — govern a
   real place at real scale; terrain prices every decision. (The inside
   sim; the pillar; unchanged.)
2. **Geopolitics is required, entering as tiers:** Tier 0 (world as
   market) → Tier 1 (world as asymmetric counterpart with interests and
   levers) is THE GAME. Tier 2 (symmetric AI countries playing PPV) is a
   POSSIBILITY only after Tier 1 is fun and shipped — priced honestly as
   a sequel-sized expansion, not an increment ("improve to Tier 2" is the
   wrong verb; the world layer gets REPLACED, not deepened).
3. **Democracy 4's one-country isolation is explicitly rejected**; its
   politics mechanics remain future inspiration for the domestic layer.
4. **Recorded objection (agent):** "already have a playable game" is half
   true — a playable MAP without pressure is not yet a game; no wrong
   answers = no game. Convergence: Tier 0 is simultaneously the missing
   pressure (money/prices/costs), the reason ports matter, the first
   geopolitics, and the trucks smoke-test. One system, four birds —
   strongest candidate for the first GAME increment after the substrate
   exit gate.

**Architectural insurance (costs nothing, keeps Tier 2 alive):** foreign
countries are data-driven entities (interests, moods, levers as data —
never hardcoded) behind a stable interface, so the Tier-1 world layer is
swappable.

**RESOLVED sub-question — war on the map (Toni, 2026-07-17):** "war as a
transfer of terrain only makes sense at Tier 2; probably even in Tier 1
it should be only pressure and intervention, not actual conquest yet."
→ Conquest lives at Tier 2 / phase 5; through Tier 1 war is pressure and
intervention only. The liquid-map conquest mechanism (cells flip owner →
repaint) stays built and dormant until then.

**Also resolved same session:** Toni accepted the substrate exit gate —
"the foundation is done when the map can answer a terrain-cost query and
show it" (routing + corridor preview) — and the follow-on order: routing
gate → Tier 0-lite wallet → trucks as visualization.

## Roadmap instructions (APPLIED 2026-07-17)

1. **00-vision.md** — REWRITTEN: governance-of-a-real-place fantasy as
   core; two-sims architecture (inside continuous / outside aggregate,
   spatial interface); tier table with build order; war-at-Tier-2-only;
   inspiration table updated (Anno/W&R in, Democracy 4 annotated, Vic3 as
   anti-model, HOI4 dropped).
2. **01-settled-decisions.md** — added decision #7: tiered geopolitics;
   war is pressure until Tier 2; data-driven world layer.
3. **03-open-problems.md** — liquid-map AI deferred to Tier 2 (no longer
   gates phase 4); replaced by the Tier-1 unknown: background churn.
4. **dev/phase-4-game.md** — combat/conquest bullet removed; Tier 0→1
   geopolitics added (asymmetric, Special Period as showcase-scenario
   candidate).
5. **dev/phase-5-horizon.md** — war bullet reframed as Tier 2: symmetric
   AI countries + on-map conquest, requires liquid-map AI, sequel-sized.
6. **dev/phase-2-fun-loop.md** — build order reordered: (1) terrain-cost
   routing + corridor preview as the SUBSTRATE EXIT GATE, (2) Tier 0-lite
   wallet (money, costs, exploit-needs-a-port, one buyer), (3) trucks as
   visualization, (4) inspector UI.
