# discussion/ — the thinking space

Where ideas get argued BEFORE they cost code: market analyses, art
direction, feature evaluations, "is this good / worth implementing?".
Nothing in this folder is a commitment — `dev/` holds the build roadmap
and only settled work goes there.

## Rules of engagement (for the AGENT, binding — Toni, 2026-07-17)

When a session starts or turns into a discussion, **never just agree**.
Agreement that wasn't earned by surviving objections is noise. The actual
meaning of a discussion:

1. **Argue the counter-case first-class.** Every idea gets its strongest
   objection stated plainly: failure modes, hidden costs, who tried this
   and died (name names — the genre has a graveyard), what breaks at
   scale, what the player actually feels.
2. **Bring ideas, not just verdicts.** Variations, cheaper versions,
   inversions, "what if the opposite", adjacent mechanics from other
   genres. A discussion that only evaluates Toni's input is half a
   discussion.
3. **Loop it.** Propose → attack → revise → attack again. An idea that
   comes out unchanged was not discussed; iterate until it changes shape
   or its survival is explained.
4. **Test against the pillar.** Every proposal answers: does this change a
   spatial-governance decision? Give systems enough causal depth to alter the
   plan, but argue for the lowest resolution that preserves the strategy,
   conflict and territorial consequence.
5. **Name what would change the verdict.** Evidence, play-test result,
   market event — a conclusion without a falsifier is an opinion.
6. **Disagreeing with Toni is part of the job.** State it, argue it,
   and if overruled, record the objection in the doc — future-us needs
   to know it was raised. Then commit fully to the decision.

Honest "this is a bad idea because X" beats polite "great idea, and also
X". The doc records the fight, not just the winner.

## Lifecycle

1. **Open** a doc: `YYYY-MM-DD-<topic>.md` (date = when the discussion
   started). Capture the question honestly, including the case against.
2. **Discuss** — in-session with the agent, or notes over time. Update the
   same doc; it's a living argument, not a transcript.
3. **Conclude** with a verdict and a **Roadmap instructions** section:
   the exact changes to make in `dev/` phases and/or the numbered design
   docs (00–08…). "No change — validates current plan" is a valid
   instruction and worth recording.
4. **Apply** the instructions, then set the header to `applied`. The
   discussion stays as the record of WHY.

## Template

```markdown
# <Topic>

- **Opened:** YYYY-MM-DD · **Status:** open | concluded | applied
- **Question:** one sentence.

## Discussion
(the argument, both sides, evidence)

## Verdict
(what we believe now, and how confident)

## Roadmap instructions
(exact edits to dev/ or the design docs; or "No change — validates X")
```

## Index

| Doc | Status | One-liner |
|---|---|---|
| [2026-07-16-market-position.md](2026-07-16-market-position.md) | applied | Is PPV differentiated enough vs Paradox & the genre? Yes — validates the plan |
| [2026-07-17-core-fantasy-rethink.md](2026-07-17-core-fantasy-rethink.md) | applied | What's the core fantasy? Governing a real place + tiered asymmetric geopolitics; war/conquest → Tier 2; routing = substrate exit gate |
| [2026-07-17-feature-stack.md](2026-07-17-feature-stack.md) | applied | The consequence features: draw-first roads, wallet, flow-graph, fuel reserve, pops as flow, player-authored plans → dev/phase-2c |
| [2026-07-17-t0-mechanics-inventory.md](2026-07-17-t0-mechanics-inventory.md) | applied | The full T0 mechanics universe (A-I) + price anchors (B2), painted reform (B3), configurations-not-classes (B4→settled #8), adopt/master/lead tech (H) → dev/phase-4 M6+ roadmap |
| [2026-07-17-tier-checkpoints.md](2026-07-17-tier-checkpoints.md) | applied (superseded) | Original three-checkpoint split; superseded by the 2026-07-19 four-checkpoint ruling |
| [2026-07-18-art-direction-reopened.md](2026-07-18-art-direction-reopened.md) | open | 05 was a frozen draft, not settled — color as frame/attention, ink as tool-state, pale luminous stage; in-engine probes pending |
| [2026-07-18-construction-scale-contract.md](2026-07-18-construction-scale-contract.md) | applied | What does a road/cell/stroke represent + what paces building? B5 space/time anchors + obras consume cantera/tablones as lattice flows → dev/phase-4 M15.5 (balance pass → M15.6) |
| [2026-07-18-economica-delimit-then-decide.md](2026-07-18-economica-delimit-then-decide.md) | applied | Económica = ONE kind: delimit the zone, choose extract/manufacture from an informed menu; reverses M0.5 #5 exploit-first (right at 4 exploits, wrong at 14); reallocation = the quota wall's missing verb → phase-4 M15.6 step 0 |
| [2026-07-18-political-layers-burocracia.md](2026-07-18-political-layers-burocracia.md) | applied | Partitions are noise + copy-paste of divisions — saved by different cost curves (división = fixed institution; partición = content-scaled admin + kind-as-specialization contract); → M15.8 Legibilidad II + M15.9 Burocracia v1; división-scoped policies + AI-governor delegation = T1 |
| [2026-07-18-fiscal-circle-born-working-start.md](2026-07-18-fiscal-circle-born-working-start.md) | applied | Caja-a-cero at start = two structural holes: start state must be born WORKING (~40% campos planted + 3–6 centrales) + a real TAX-system seed (Servicios tariff per pop; revenue = f(ownership) — state yields surplus, future private property yields taxes) → phase-4 M15.7 |
| [2026-07-19-tier-checkpoints-reassessment.md](2026-07-19-tier-checkpoints-reassessment.md) | applied | Four product checkpoints T0–T3 over world layers W0–W2: foundation, domestic State, named exterior, symmetric final world |
| [2026-07-19-spatial-governance-depth.md](2026-07-19-spatial-governance-depth.md) | applied | Pillar reframed as spatial governance: logistics is the granular instrument; economy, society and politics are causal/decisionally deep but deliberately compressed |
