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

- **Inside your borders:** the continuous map — deep. The pillar.
- **Outside:** countries as aggregate, DATA-DRIVEN agents (interests,
  moods, levers — never hardcoded) with crude background dynamics so the
  world changes without you. The interface between the two sims is
  SPATIAL: trade flows through ports, pressure arrives as ships, prices,
  people.

## Geopolitics arrives in tiers (build order = tier order)

| Tier | The world is… | Status |
|---|---|---|
| 0 | a market: prices, buyers, embargo = shock | first pressure system |
| 1 | a counterpart: agents that sanction, court, aid, threaten — acting ON you, asymmetrically | **THE GAME** |
| 2 | symmetric players: AI countries playing PPV on their own continuous maps | horizon only; priced as a sequel-sized expansion, not an increment |

**War transfers terrain only at Tier 2.** Through Tier 1, war is pressure
and intervention — blockades, threats, shocks — never conquest.

## Inspirations — blended *shallowly* on purpose

| System | Inspiration | Depth |
|---|---|---|
| Infrastructure & logistics | (the novel pillar) | **DEEP — the game** |
| Construction & urbanism | Anno / Workers & Resources / Cities-lite | shallow expression of the map |
| Economy | world market + Vic3 as ANTI-model (province artifacts) | shallow expression of the map |
| Politics | Democracy 4 (its politics, NOT its one-country isolation) | shallow expression of the map |
| Geopolitics | tiered, asymmetric-first (see above) | shallow until Tier 2 earns depth |
| War | pressure/intervention until Tier 2 | shallow expression of the map |

**One deep pillar:** infrastructure & logistics on the continuous map.
Every other system exists to make the spatial layer matter. If a system
can stay shallow and still feed the map, it stays shallow.

Next: [01-settled-decisions.md](01-settled-decisions.md)
