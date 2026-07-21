# The fiscal circle: born-working start + wage recapture (the "taxes" question)

- **Opened:** 2026-07-18 · **Status:** concluded
- **Question:** Toni: "el juego cae a cero de finanzas apenas inicia —
  pusimos vías, urbanos y puertos pero nada de producción; además falta
  un sistema: impuestos — las pops no pagan nada de lo que se gasta"
  (with the caveat that planned-economy Cuba doesn't really tax: the
  state owns everything, but utilities/agua/electricidad could play that
  role). Two structural holes in the state's books, one observed symptom.

## Discussion

### Hole 1 — the start state is born dead

tools/10 remaps campos as Campo PARTITIONS (undeveloped reservoir), so
the start owns cities, ports and 3,400 road strokes — every standing
bill (wages, admin, maintenance, edu, food imports) — and ZERO producing
Económicas. Real 1959 Matanzas was a sugar powerhouse (~20 centrales
grinding). The inherited state isn't "a country to build" — it's a
post-apocalypse that invoices $0 with all bills running.

**This overrules the step-2 sweep's framing** (row #1 called the
early-game dip "the bootstrap story" and proposed KEEP): what the sweep
measured as tight-but-survivable, play reads as broken-at-start. And
OBRAS made the old math obsolete: ledger #2's "5–6 months runway"
predates M15.5 — standing up production now costs months of materials,
so a burn-only start can no longer bootstrap inside the runway at all.

**Counter-case (stated first-class):** starting from nothing teaches the
systems one at a time; inheriting a running economy dumps complexity on
minute 1. **Why it loses:** (1) the core fantasy is governing a REAL
place — you inherit a running country, not a vacant lot; (2) director/09
names period-accurate start states as the GOAL; (3) pedagogically an
already-flowing economy IS the tutorial — the player sees flows, trucks,
overlays working on day 1 before touching anything (feedback before
systems); (4) a start owning ports+cities+roads but no production isn't
a coherent world under the game's own fiction.

**Shape:** the start state births WORKING production — a share of campo
area born as developed Caña Económica (decided, built — no obras)
clustered around 3–6 mill Económicas (Centrales) placed at plausible
spots (rail junctions in the cane belt; real Matanzas centrales:
Australia, España Republicana, Tinguaro…), everything wired to the
existing OSM network so flows solve on day 1. Target: day-1 net ≈
modest breakeven — a functioning but inefficient planned economy with
room for the player to improve it. First-guess share: ~40% of campo
partition area born planted; exact share + count → balance ledger,
tuned at step 5 against the runway row.

### Hole 2 — "taxes": the missing leg is wage RECAPTURE, not taxation

Agent's reframe, accepted: the game ALREADY models the planned economy's
"tax" — state enterprises' venta flows entirely to the treasury (the
state captures the whole surplus, more than any tax ever would). What's
missing is the RETURN leg: wages leave the treasury to pops and vanish
from the circuit. Historically that money came back — the Soviet
turnover tax (the margin between cost and state retail price) was THE
budget pillar, plus utility tariffs (Toni's agua/electricidad instinct
is exactly this flow). Pops don't pay taxes; **they buy, and the store
belongs to the state.**

**Counter-case:** a return fraction partially neuters the wage bill —
why model wages at all? **Answer:** gross wages and recapture are two
levers with different dynamics — wages scale with employment (asignados),
recapture scales with what pops can BUY (fed factor now; consumer goods,
tariffs, reforms later). The chip ledger shows both lines honestly.
Tuning wages down instead would silently break the B2 wage anchor that
prices mills and area balances.

**Shape (v1):** daily treasury line "tarifas y ventas" =
`RECAPTURE_SHARE × wages_paid × fed_factor`. First-guess
RECAPTURE_SHARE 0.55 → ledger. The fed_factor coupling is deliberate:
HAMBRE means empty shelves means no retail revenue — the crisis
compounds honestly (and it's the historical money-overhang). Labeled
"tarifas y ventas" in the chip Gastos/ingresos ledger (the utilities
flavor today, the utilities NETWORK later).

**T1 evolution (recorded, not built):** electricity/water as actual
networks on the map (pillar-aligned — a grid layer like roads); the
recapture structure becomes a painted-reform policy surface (B3): raise
tariffs → revenue vs discontent; market reforms change who captures the
margin. "Impuestos" as a named system only makes sense POST-reform —
which is exactly T1's territory.

### Interaction of the two fixes

Born-working raises BOTH venta and wages (more asignados); recapture
then offsets the wage side. Both move the runway → sweep rows #1
(runway) and #10 (food share of budget) must be RE-MEASURED after they
land, before the feel session judges them.

### Falsifiers

- If the born-working start still reads as "nothing to do" (economy runs
  itself), shrink the born share — the gap between inherited and
  potential is the play space.
- If recapture makes wages feel free (net drain trivial), lower
  RECAPTURE_SHARE — the wage bill must still be felt as a real cost of
  employment decisions.

### Toni's refinement (same day — RULED, supersedes the section above
### where they differ)

Two corrections to the agent's framing, promoting the work to its own
milestone **M15.7**:

1. **Taxes must be TAXES, not just recapture.** Cuba is only the test
   country; any other country pays real taxes. So v1 is the SEED of a
   full tax system: named revenue streams of the form rate × base,
   starting with **Servicios (agua/electricidad)** — abstract utilities
   charged per housed pop. The agent's state-enterprise-return framing
   stays correct *as the other revenue form*, because:
2. **PROPERTY is the future axis.** Today the state owns everything —
   its "tax" is capturing the entire surplus (venta → treasury). With
   other countries (and reforms) comes market/private economy: private
   areas TRIBUTE instead of surrendering surplus. Architectural
   principle recorded now so the system grows without a rewrite:
   **fiscal revenue = f(ownership)** — state property yields surplus,
   private property yields taxes. An `ownership` axis on areas is the
   future hook; T0 hardcodes state.

Agent caveat (recorded): a per-pop tariff taxes ABSTRACT income (only
player-worksite wages are modeled — ~5–10k earners of 330k pops), so
the rate must stay small or it becomes free money scaling with
population; realistic for utilities, but the number is ledger-bound and
step-5-tuned. The agent's wage-recapture × fed_factor form dissolves
into this: the tariff stream is the tax-system seed Toni wants, the
fed-coupling idea is noted as a candidate modifier (empty shelves →
uncollectable tariffs) rather than v1.

## Verdict

Both holes are structural, not tunable. **M15.7 (own milestone, ruled):
(i) the start state births production exactly like it births everything
else** (~40% campo area as developed Caña + 3–6 Centrales, born
decided/built, day-1 flows, target modest breakeven); **(ii) the
foundations of a tax system** — named revenue streams (rate × base),
v1 stream = Servicios (agua/electricidad) per housed pop, venta stays
the state-ownership return, revenue = f(ownership) recorded as the
growth axis for T1+ private economy. Lands BEFORE M15.6 steps 3–5 (the
sessions judge the post-15.7 baseline).

## Roadmap instructions

1. `dev/phase-4-t0-island-works.md`: **M15.7 — Producción heredada +
   semilla fiscal** (the two deliverables above), placed after M15.6 in
   the doc but landing BEFORE M15.6 steps 3–5; re-measure sweep rows #1
   and #10 after it lands. M15.6 step 2b is superseded by this
   milestone.
2. `balance-ledger.md`: deposit born-planted share (~40%) + central
   count (3–6) + the Servicios tariff rate (first-guess $0.05/housed
   pop/day) as first-guess rows.
3. `CLAUDE.md` §5/§8 status lines: M15.7 precedes the Toni sessions.
4. T1 notes: utilities become real networks on the map; ownership axis
   + private-economy taxation + B3 tariff/reform politics → phase-5
   when its doc gets the B3 pass.
