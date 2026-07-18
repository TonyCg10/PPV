# T0 mechanics inventory — the administrator's full day job

- **Opened:** 2026-07-17 · **Status:** applied (2026-07-18)
- **Question:** the full list of mechanics that LOGICALLY belong to
  checkpoint T0 ("The Island Works") — everything that makes sense for a
  player administrating a country whose world is only a market.

Tags: ✅ shipped · 🔨 committed (phase-2c / phase-4-t0 docs) ·
💡 proposed HERE (not yet written into any dev doc) · ✋ not-T0.

## A. Governing space
- ✅ Carving at all three levels, repartition, snap/wand/ghost (M0.5 verb set).
- 💡 **Modifiers-lite for division/partition kinds** (SEZ cheaper dev /
  output bonus; Military blocks growth; Autonomous lower admin drag) —
  the fun-loop definition demands divisions "mean something"; kinds are
  dead data today. Domestic-economic only, no politics.
- 💡 Admin cost by content (08's repartition incentive) — candidate, may
  stay T1; the only pressure that ever makes you re-draw partitions.

## B. Land & production
- ✅ Areas, 4 exploits, per-cell gating, growth, degrade-never-zero.
- 💡 More goods: tabaco + **níquel** (Moa — Cuba's real #1 export;
  mountain extraction makes bad terrain valuable). Same machinery.
- 💡 **ONE-STEP PRODUCTION CHAINS (flagship #1):** caña→central→azúcar,
  madera→aserradero, níquel→refinería. Hard cap at one step, Anno-lite.
  Processed premium on the world market ⇒ every chain = a two-leg
  routing decision (field→mill→port; where does the mill go?).
  Multiplies map decisions without deepening the economy model.
- ✋ Mixed-area UI (host relation stays base logic only).
- 💡 **Turismo — the parked decision, found:** a REVERSE flow (visitors
  arrive at Puerto/airport, flow OUT to scenic coast; scenic score +
  real beach data already exist; income scales with hotel development
  AND route quality). 💡 Airport = Puerto-like area, different gate.

## B2. Price theory — the three anchors (added same day; Toni: "how much
## is the base price of something? what's the base product? how do we
## calculate work?")

Rejected: hand-tuned price tables (don't scale, incoherent under change)
and emergent market sim (Vic3's unstable tarpit; fights PLANNING, which
is the fantasy). Adopted: **derived prices from three anchors — nothing
else is tuned:**

1. **Numeraire = 1 pop-day of food** (the subsistence unit), value 1 BY
   DEFINITION. Water is not modeled at T0 (inside the abstraction).
2. **Wage = k × subsistence**, k ≈ 2 = the ONE tunable dial. T1: k
   differentiates by class and becomes political.
3. **World price RATIOS are real historical data** (World Bank pink
   sheet etc., 1978→present), expressed in the numeraire and replayed by
   the scripted timeline. Sugar '78, the '91 collapse, nickel's battery
   boom — the world market's drama is a CSV. The Soviet sugar subsidy IS
   a price-ratio distortion; the Special Period = the fake price
   reverting to the real one.

**Work:** labor content = pop-days per ton, per exploit, modulated by
cell suitability (later tech/mechanization) — literally M5's jobs
demand; value theory and pops-as-flow are the same object. Costs are
recursive: primary = labor × wage; manufactured = Σ inputs + mill labor
× wage; delivered = + freight from the flow-graph (ton-km over real
terrain). **Profit = world price − delivered cost ⇒ comparative
advantage EMERGES FROM THE MAP** (price differentials are spatial — the
pillar in an accountant's hat).

**Domestic prices are not simulated — the player IS the price-setter**
(planned economy): administered prices + subsidies via the allocation
sliders; underpay → production degrades (never zeroes); subsidize →
treasury bleeds. The tension between YOUR administered prices and the
world's real ones is the game. Mispricing → shortages → black market is
a T1 mechanic in waiting.

## B3. Economic system as a painted policy axis (added same day; Toni:
## "T0 = planned economy to test the theories; T1 = shifts to internal
## market as political/economic reform + a lite supply/demand system?")

Confirmed, with the shape sharpened:

- **The date is already right:** 1978 = Deng's reform year; Đổi Mới '86;
  Mariel SEZ 2013 — "do you do a Deng or stay Fidel?" is THE dramatic
  question of a 1978→2050 planned economy, handed to us by the timeline.
- **Reform = handing the pen to the invisible hand.** T0's core verb
  (paint everything yourself) IS the planned economy. In reformed
  territory, private investment auto-develops what's PROFITABLE
  (profitability = B2's world-price − delivered-cost; the growth
  machinery already knows how to develop cells — reform changes who
  pulls the trigger). Trade-off: CONTROL vs EFFICIENCY — market builds
  faster and taxably, but where IT wants. Player becomes regulator
  (zoning = partition modifiers, taxes, incentives).
- **Reform is PAINTED, not toggled (the crown jewel):** the SEZ
  partition kind (already in data; teeth via modifiers-lite) is the
  mechanism — China's transition was geographic (Shenzhen = market in a
  polygon). Paint a SEZ → inside, the clearing price binds and private
  development runs; outside, administered prices + the pen. Mixed
  economy = a map with both colors, visible from altitude. Border
  arbitrage + SEZ-wage migration = T1 problems, all spatial.
- **"Lite supply/demand" guard-rail:** NO order books/agents. ONE
  deterministic formula: clearing price = unit cost × f(demand/supply),
  f smooth and clamped (~×0.5..×3), from numbers the flows already
  produce. **Compute it at T0 already, non-binding:** shown as "the real
  price" next to the administered one; the GAP = shortage/black-market
  intensity (a meter at T0, a mechanic at T1). Reform at T1 = the
  clearing price starts BINDING inside painted territory — tiny code
  step, enormous game meaning.
- **Ladder:** T0 administered + informational clearing price + SEZ
  modifiers-lite → T1 reform painting, private auto-dev, class
  winners/losers, black market, patron reactions (Moscow frowns,
  Washington sniffs) → T2 the world's ideological map in play.

## B4. Ideology: configurations, not classes (added same day; Toni: "in
## reality you can have a one-party authoritarian country with strong
## socialist politics, zones planned and zones market... ideologies are
## a CUBE of axes, not a left-right line" — a founding motivation)

→ Canonized as **settled decision #8** in 01-settled-decisions.md.

- **Composition over inheritance** (the SaaS framing): Vic3 = you ARE
  `class CommunistState`, modifiers from type, ruling = completing the
  type's checklist. PPV = a country is the SUM of concrete mechanisms;
  "communist" is a description someone applies to a configuration.
  China is the proof no class system can produce.
- **The rule:** no mechanic ever reads the ideology label. Labels =
  outputs; modifiers only from concrete mechanisms (the political twin
  of tech's "no tech without a map change").
- **The cube arrives axis by axis, mechanics first:** economic axis is
  ALREADY real at T0 (share of economy under administered vs clearing
  prices — painted, measurable from the map). Political axis (how power
  is contested) + social axis ship WITH the T1 politics system. Never
  build the cube UI before its coordinates exist.
- **Self-declaration is a speech act = a standing PLAN:** "we are a
  socialist republic" is cheap talk the world and your pops grade you
  against — same machinery as plans/promises. **The hypocrisy gap**
  (declared vs measured configuration) is the emergent mechanic: small
  gap = normal politics; large gap = leverage for patrons, opponents,
  reformers. At T1 agents read BOTH coordinates (embargo reacts to your
  label; investors react to your painted reality — the China treatment).
- **Pillar check:** the economic axis is visible from altitude (B3's two
  colors); future axes held to the same bar — political mechanics must
  land on the map or don't ship. Ideology becomes something you SURVEY.

## C. Moving things
- ✅ Roads, routing+ghost, flow-graph w/ real capacity, congestion,
  trucks. 🔨 Rail, fuel reserve (M4), upkeep+breakage.
- 💡 Port capacity explicit + upgradeable (readable bottleneck).
- 💡 **Cabotage** (coastal shipping between own ports — mode #3 on the
  same graph; island-shaped; needs fuel). Lean: T0-extended, since rail
  already teaches "second mode" and the port water-half was deferred.

## D. People
- 🔨 Pops as labor flow (M5); population from developed cells.
- 💡 **INTERNAL CONSUMPTION (flagship #2):** pops demand food (new
  cultivos good; consumer goods later). Without it every flow drains to
  the coast (network = export tree); with it, internal flows appear and
  the network becomes a WEB. Also the mechanical foundation for Toni's
  allocation slider (keep-home-subsidized vs export) — sliders only mean
  something when pops consume. Underfed cities slow, never die.
- ✋ Migration, classes, culture — T1.

## E. Money
- ✅ Treasury, capital costs. 🔨 Moving prices, embargo-as-price-shock.
- 💡 Taxes-lite (small per-pop trickle from Urbana — 08's ledger,
  minimal form). Candidate.
- 💡 Loans, simple (rescue valve vs broke soft-lock). Low priority.

## F. Knowing & deciding
- ✅ Calendar/pause/speeds. 🔨 Stats UI, plans v1 (+ sliders → need D).
- 💡 **Map modes/overlays as first-class UI** (flows, congestion,
  network condition, suitability, price-distance) — the board must
  answer questions; half exist as debug guides.
- 💡 **Event ticker/feed** ("bridge out", "congestión", "plan 60%",
  "sugar −30%") — unscheduled anywhere; the mechanic that makes every
  other mechanic FELT.

## H. Technology (added same day — Toni: "a country needs a literate pop
## to research new and better techs")

Counter-case argued first (agent): a Civ/Vic3 research TREE is a
pillar-hazard — aspatial modifier soup, a second game loop competing
with the map, huge content burden. And small countries don't research
the frontier; they ADOPT. Agreed shape:

- 💡 **Tech-ADOPTION on the scripted timeline (T0):** world tech appears
  with history (containerization, mechanization, computers, renewables,
  the battery boom that re-prices níquel in the 2020s-40s). Player
  chooses WHEN/WHETHER to adopt: costs treasury, gated by a national
  LITERACY threshold (Toni's gate, kept), often an infrastructure
  prerequisite. No tree, no research points — the UI is the timeline we
  already have. ~10-15 adoptions across 1978-2050.
- **Pillar rule:** *a tech that doesn't change what you build or WHERE
  doesn't ship.* Containerize → capacity jumps only in REBUILT harbors
  (old ports obsolesce — spatial reshuffle); mechanized caña → fewer
  workers/cell (labor freed... or unemployed); refinery tech → unlocks
  the níquel chain; highways → new road class in routing costs;
  irrigation → farmable mask expands. Flat % buffs banned.
- 💡 **Literacy T0-lite:** ONE national number moved by an education
  allocation slider (slots into plans: "95% literacy by 1985" — the 1961
  literacy campaign is the theme gift) + schooling reaching connected
  Urbana pops.
**REFINED same day (Toni's counter: Taiwan mastered chips without
inventing them; Cuba built world-class biotech; a small country CAN bet
everything on one niche — e.g. renovables — and LEAD it). Adopt-or-invent
was a false binary. THREE RUNGS:**

1. **ADOPT** — buy from the world's shelf (everything above; the
   baseline rung).
2. **MASTER** — concentrate brains + budget into ONE niche until the
   world NEEDS you (TSMC chips; Cuba biotech — the Polo Científico is a
   real, carve-able place; Cuba exporting doctors). Mastery is SPATIAL:
   universities + campus/cluster areas, educated pops concentrated,
   specialized chains. Reward: premium exports + LEVERAGE (doctors-for-
   oil is a real Tier-1 lever Cuba played).
3. **LEAD** — the focused niche BEATS THE SCRIPTED TIMELINE: renewables
   scripted to mature ~2010s, your 90s bet arrives first ⇒ MONOPOLY
   WINDOW (premium, the world's buyers at your ports) until the script
   catches up. World-shaping without simulating anyone else's labs —
   fully asymmetric, T1-compatible.

**Constraint reconciling both arguments:** breadth is the privilege of
great powers; depth is available to anyone. Small country = ONE focus
slot (a second, painfully). USSR at T2 researches wide.

**The sugar trap (design gift):** the focus mechanic's shadow is Cuba's
own history — sugar monoculture, one buyer, 1991. A mastered niche can
crash (demand moves, patron vanishes, window closes); the moving world
market IS the balancing system. Power and danger from the same verb.

- **Tier placement:** T0 = adoption + **focus v1** (pick niche, fund via
  allocation sliders, earlier/cheaper adoption + export premium in it —
  national-level numbers only). T1 = full mastery (spatial education,
  clusters, educated class, niche leverage as diplomacy, tech denial —
  the embargo was always a technology embargo, Soviet vs Western lines —
  and the beat-the-timeline monopoly window). T2 = breadth research for
  great powers.

## I. EEZ — the sea as second board (added same day; Toni: "very future
## idea that I consider funny but is just a thinking")

Sea platforms, ocean resource exploration, fisheries, even ocean
urbanization. NOT T0 — parked as a design seed with real merit:

- **Structural virtue:** half the map is water and currently decoration;
  the EEZ doubles the game board with zero new countries. Cuba's EEZ
  (~350k km²) is bigger than the island.
- **Mechanically it's the areas system, WET:** the EEZ is a division you
  don't draw (law draws it at 200 nm); platforms = Puerto-like areas on
  water cells; fishery = Económica exploit with a fish-stock suitability
  channel (shelf depth from ETOPO bathymetry — data already in the
  pipeline); oil fields = deposit anchors (Cuba really leased its
  deepwater Gulf blocks in the 2010s — concessions-as-diplomacy, a
  ready-made Tier-1 lever).
- **Convergence with H:** the renovables focus-bet materializes ON the
  EEZ as offshore wind. Overfishing ties to the parked depletion knob.
  Floating urbanization = late-timeline tech adoption (2040s+), not
  day-one fantasy.
- **Placement:** T1-extended at the earliest (rights disputes, foreign
  trawlers, concessions are agent-world material). Precursors already
  planned: cabotage, the port water-half.

## G. Explicitly NOT T0 (leakage guard)
Agents, diplomacy, legitimacy, plan teeth, pop classes, hurricanes, war,
elections, spatial fuel depots, electricity grids (on-pillar but
expensive — T1+ debate), depletion, second country beyond smoke test.

## Recommended cut line (agent)
- **T0-core:** all ✅/🔨 + chains + internal consumption + modifiers-lite
  + overlays + ticker + port capacity + níquel/tabaco + tech-adoption
  lite + focus v1 (pick-your-niche) w/ national literacy (section H).
- **T0-extended** (only if the demo needs meat; else T1): turismo +
  airport, cabotage, taxes-lite, loans, admin cost.
- Defended hardest: **chains** and **consumption** — the difference
  between an export-pipeline screensaver and administrating a country.

## Verdict

**Concluded 2026-07-18** (Toni, via the M6+ roadmap request after M4+M5
shipped): the recommended cut line is ACCEPTED — T0-core (both
flagships, modifiers-lite, overlays+ticker, port capacity, new goods,
tech adopt+focus v1, plus B2 anchors / B3 painted-reform seed / B4
configurations principle) enters the build order; T0-extended (turismo/
airport, cabotage, taxes-lite, loans, admin cost, petróleo) stays parked
unless play sessions demand meat; EEZ (§I) parked at T1-extended.
World Market v1 (designed 2026-07-18 from M4's fuel seed) leads the
order — the tech timeline rides its event spine.

## Roadmap instructions (APPLIED 2026-07-18)

Folded into **dev/phase-4-t0-island-works.md** as the M6+ roadmap
(numbering continues from phase-2c): M6 validation play session (the 2c
exit gate) → M7 World Market v1 + B2 spreadsheet → M8 legibility pack →
M9 goods & chains → M10 internal consumption → M11 political-economy
lite → M12 tech adopt+focus → M13 plans v1 + stats → M14 rail → M15
upkeep+breakage → M16 presentation → M17 furniture + smoke test → T0
exit (the Steam-demo-shaped object). B4 canonized as settled decision
#8. Ordering rules recorded: feedback before systems; play every 2-3
milestones; order after M8 reshuffles by play findings.
