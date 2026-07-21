# 00 — Vision: the game I want to make

**The fantasy: governing a real place** (rewritten 2026-07-17, see
[discussion/2026-07-17-core-fantasy-rethink.md](discussion/2026-07-17-core-fantasy-rethink.md)).
It starts with the shock of scale: a country barely visible from orbit
holds thousands of towns, roads, ranches, fields, tourism coasts. PPV
takes such a place — **real geography, real sizes** (Bevy 0.18 / Rust,
continuous map, no abstracted provinces) — and hands it to you: build
what its politicians never built. A city-builder/Anno impulse at country
scale, fused with grand strategy: **you face your country AND the world.**

- Mountains block movement and make roads expensive.
- Rivers need bridges; coasts are ports; plains are farmland.
- Cities grow cell by cell on the terrain they actually occupy.
- The world reaches you THROUGH the map: an embargo is ships that stop
  arriving at your docks; aid is tankers at a specific pier.
  **Geopolitics you can see from a port.**

Why the continuous map is the differentiator: static provinces punish
real places by data fiat (Vic3's Cuba was ONE province — arable land,
pollution and diversification are province-count artifacts). Here,
modifiers emerge from actual terrain; the same mountain costs what it
costs everywhere.

## Two sims, two resolutions (2026-07-17)

- **Inside your borders:** the continuous map — the highest-resolution
  material substrate on which economy, society and politics meet.
- **Outside:** one stable interface with three fidelity backends: anonymous
  sector, named aggregate counterparts, then symmetric countries promoted by
  sim-LOD when relevant. The interface between inside and outside is SPATIAL:
  trade flows through ports; pressure arrives as ships, prices and people.

## World fidelity arrives in layers

World fidelity and product checkpoints are separate axes
([09-tier-checkpoints.md](09-tier-checkpoints.md)):

| Layer | The world is… | Product checkpoint |
|---|---|---|
| **W0** | an anonymous sector: market, channels, prices, credit boundary and shocks | T0 foundation + T1 domestic State |
| **W1** | named aggregate counterparts that sanction, court, aid, invest and threaten | T2 “You Face the World” |
| **W2** | symmetric countries governing and competing through shared capabilities + sim-LOD | T3 final world |

**War transfers terrain only at W2/T3.** Through W1/T2, war is pressure and
intervention—blockades, sanctions, threats and shocks—never conquest. W1
deepens W0; W2 preserves aggregate actors as its low-fidelity layer.

## One pillar, asymmetric depth (settled 2026-07-19)

**The pillar is spatial governance.** The map is not one minigame beside
economy, politics and society; it is their shared territory, interface and
material memory. Infrastructure and logistics are the player's principal
instrument and receive the highest spatial resolution and most frequent
direct control. The other domains are not decorative: they supply the
viability, authority, human purpose and consequences that prevent the game
from becoming a construction sandbox.

| Domain | Role in the same loop | Intended depth |
|---|---|---|
| Territory, infrastructure & logistics | Where and how government materializes | High spatial resolution; direct, frequent verbs; topology/capacity/construction/upkeep |
| Economy | What is viable, who owns/pays/consumes, what is sacrificed | Strategically complete and causally deep; aggregated by relevant goods, areas, sectors and groups |
| Society | Who works, benefits, loses, moves and organizes | Persistent territorial cohorts; indirect and inertial, not individual people |
| Politics | Who may decide, block and implement, and at what power cost | Consequential actors/institutions/reforms; aggregated and episodic, not a detached slider game |
| Geopolitics | How the world applies opportunity and pressure through the map | W0→W1→W2, asymmetric-first; external actions must land in ports, flows, territory or people |
| War | Territorial pressure, then conquest only when the world can play | Logistics-first; pressure/intervention through W1/T2, terrain transfer at W2/T3 |

The shared causal loop is:

`territory/networks → economy → society → politics → state decisions → territory/networks`.

Depth therefore has four separate dimensions: **resolution** (how much is
represented), **causal depth** (how far effects propagate), **decisional
depth** (how many genuinely different strategies exist), and **attention
density** (how much clicking/UI time it demands). PPV gives every governing
domain high causal and decisional depth, but reserves high resolution and
attention mainly for facts whose topology, localization or microstructure
changes a decision.

The source inspirations are borrowed selectively:

- From Vic3: employment, ownership, income, consumption and interests as
  material causes — not its simulation volume or province artifacts.
- From Democracy 4: delayed effects, winners/losers and changing coalitions —
  not a self-contained national slider optimizer.
- From HOI4: a brutally clear primary instrument — not making every other
  domain a decorative supplier of bonuses.
- From Anno / Workers & Resources / Cities-lite: visible construction and
  flows — lifted to governing scale, without vehicle-by-vehicle micromanagement.

**Compression rule:** if ten variables can become one without changing a
strategy, conflict or spatial consequence, aggregate them. Promote detail only
when it creates a new choice, autonomous behavior or legible tradeoff.

Next: [01-settled-decisions.md](01-settled-decisions.md)
