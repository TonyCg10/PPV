# Political layers: why partitions exist + burocracia (and Legibilidad II)

- **Opened:** 2026-07-18 · **Status:** applied
- **Question:** Toni: partitions "no cumplen ninguna función, son puro
  ruido" — he wants each division to be a small manageable country, but
  partitions are "un copia y pega de las divisiones": if bureaucracy
  cost applies at any level, why not just draw a tiny division (real
  La Habana province) instead of a small municipio? What justifies TWO
  political layers mechanically?

## Discussion

### It IS written (answering "no sé si está escrito")

director/08 §"Repartitioning & admin cost" (2026-07-16) contains exactly
the complexity-scaling sketch: admin cost scales with CONTENT, not area;
an empty countryside partition is cheap, the same land wrapping a
metropolis piles penalties; outgrowing pressures a redraw — marked
"the need for this is a much later feature; the verb exists day one."
Today's diagnosis confirms the "much later" gap: verb without incentive
= paint. M11's kinds (Especial/Militar/Autonoma) are weak modifiers;
the 08 rollup-ledger model (AreaDef.Ledger + partition_id) exists as
DATA and is displayed nowhere.

### The copy-paste objection is real — and 08 makes it worse

08 says "each political level gets its own levers… same pattern repeated
per level". If both levels are the same mechanism at different scales,
they are structurally the same object and one recursive layer suffices.
The right question is not "what do partitions do?" but **"what makes a
division NOT just a big partition?"** — no mechanical answer = kill a
layer.

### The answer that saves both layers: different cost curve, different
### question

|  | División | Partición |
|---|---|---|
| Is | An INSTITUTION (a government) | An administrative OFFICE |
| Cost | **FIXED per unit, high** — every división pays a provincial government regardless of content | **MARGINAL** (Toni's sketch) — scales with contained complexity, near-free when empty |
| Answers | "¿Quién DECIDE?" — policy scope (budgets, priorities; future: mandates) | "¿Quién ADMINISTRA?" — capacity + specialization |
| Count | Few, expensive, delegable | Many, cheap, specialized |

Tiny-province La Habana stops being a hole and becomes the priced
decision: a whole government in exchange for policy autonomy over one
city — literally why Cuba split Ciudad de La Habana in 1976. The
copy-paste dissolves because the layers answer different questions.

### Specialization: kinds stop being labels

Partition kinds (Metro/Urbano/Municipio/Campo + M11's) become the
**specialization contract**: content matching the kind administers
cheaply; mismatch piles penalties → invest bureaucracy, or redraw.
Repartitioning becomes the recurring economic verb 08 promised.

### The two traps (counter-case to the sketch)

1. **No counterweight → optimal play is maximal subdivision** (noise
   again, as confetti). The fixed institutional cost per unit (small
   for partitions, large for divisions) is the counterweight: an
   optimal granularity emerges and SHIFTS as the economy grows —
   administrative reform becomes recurring and self-limiting.
2. **Chore risk:** if "overloaded → subdivide" is always right, it's
   busywork. The decision must be three-way under scarcity: subdivide
   (new fixed cost) vs invest bureaucracy (recurring) vs tolerate
   penalties (free, degrades). The world prices; never says no.

### Delegation (recorded for T1)

"Cada división un pequeño país" scales badly for one human — Toni's own
answer: AI governors. The mandate format already shipped: M13 plans
(metric + target + deadline + verdict). Delegating a división at T1 =
handing its governor a plan and judging it at the deadline. No new
delegation interface needs design.

### Feedback before systems → RULED into its own milestone

Half of "puro ruido" cures without new mechanics: SHOW the rollup
ledgers. Toni ruled (2026-07-18): **legibility is its own M15.x** —
the deficit is general ("hay muchos datos que no son visibles o
difíciles, y es precisamente lo que un juego de este estilo menos
necesita"). M8 was the first legibility pack; everything since
(M9→M15.7) accumulated invisible data. → **M15.8 Legibilidad II.**

## Verdict

- **RULED (Toni):** M15.8 — Legibilidad II, own milestone, lands before
  the M15.6 smoke/feel sessions (they should judge with the new eyes).
- **RULED (Toni, same day): burocracia goes NOW as M15.9** — "sino
  partitions no tendrían sentido hasta T1". v1 shape = fixed
  institutional cost per división (empty divisions bill nominal) +
  content-scaled admin per partición + kind-as-specialization-contract
  (mismatch → admin $ + output penalty, existing levers) + three-way
  response (subdivide / invest "Admin: Base/Reforzada" / tolerate) +
  small fixed cost per partición (anti-confetti counterweight).
- **Fork resolved by agent (veto-able): división-scoped policies wait
  for T1** — without an AI governor to delegate to, per-división
  policies are exactly the micromanage weight Toni flagged; the
  copy-paste objection is answered by the cost curve, not by policies.
  Delegation = T1, rides M13 plan machinery as mandates.

## Roadmap instructions

1. `dev/phase-4-t0-island-works.md`: **M15.8 — Legibilidad II** ✅
   written; **M15.9 — Burocracia v1** ✅ written (before M16 so the
   political data model exists before the save format ships).
2. `balance-ledger.md`: deposit GOV_DIV, OFFICE_PART, mismatch curve +
   output-penalty numbers when M15.9 ships (first-guess at
   implementation).
3. `CLAUDE.md` §5/§8 status lines updated.
