# Económica: delimit-then-decide (one area kind, exploit chosen from a menu)

- **Opened:** 2026-07-18 · **Status:** applied
- **Question:** Toni ("un problema que fui obviando"): Económica should be
  ONE area kind — you delimit the zone, and *selecting it* opens a menu to
  choose what to extract or manufacture, informed by the resource map that
  already exists as cell data. Manufacture (mills) is abstract — buildable
  anywhere. This REVERSES the exploit-first ruling of M0.5 #5 (2026-07-17,
  also Toni, from a play session) — does the reversal survive?

## Discussion

### What exploit-first bought (the case for the status quo, stated
### first-class)

M0.5 #5 made "+ Economica" four exploit-typed buttons so that (1) the
acceptance glow lights WHILE carving — you see where caña accepts before
closing the polygon — and (2) `carve_claims_cell` clips the claim to
qualifying cells (overshoot impossible; best cell auto-seeds). Generic
carving loses carve-time clipping: an Económica polygon can now contain
cells that qualify for nothing.

**Answered by machinery that already ships:** pre-carve inspection is the
Guia selector's Pin mode (any exploit's glow under any tool — built
2026-07-16 precisely for map inspection); post-carve, the choice menu's
hover already previews each exploit's glow (GuideMode Auto hover). And
per-cell develop gating (`Exploit::floor()` on the exploit's own channel)
already means only qualifying cells develop — junk cells simply stay
undeveloped, and the menu can SAY so per option ("Caña: X celdas
califican → Y t/día"). The flow becomes: inspect the resource map →
delimit the zone → decide what it does. Every step already has its tool.

### Why the reversal wins (what 2026-07-17 didn't know)

1. **Exploit-first doesn't scale past 4.** The ruling predates M9: it's
   now 11 exploits + 3 mills. Fourteen "+ Economica" buttons is a broken
   toolbar (the one-row overflow already happened once, 2026-07-16).
2. **The quota wall lacks its verb.** M5.5/M7's open feel-question is
   "does cupo LLENO push you toward OTHER exploits?" — today the only
   response is erase + recarve. Choose-from-menu makes reallocation a
   click on existing areas: **production reallocation becomes the central
   economic verb**, which is exactly what a planned economy does when the
   world market shifts (prima ends, frost, embargo).
3. **Implementation is mostly deletion.** The legacy Convertir+Desarrollar
   select-panel flow was never killed ("still exists for legacy areas").
   The work: promote it to THE flow, delete the exploit-first buttons
   (`UiTool::NewEconomica`), expand the Desarrollar menu to 11 exploits +
   3 mills with per-option viability numbers.

### The shape (v1)

- ONE "+ Economica" button. Carve gates on land + free-land only (like
  Urbana); no exploit clipping at carve time.
- Select panel menu, two sections: **Extraer** (11 exploits; each option
  shows qualifying cells / projected t/día from the area's own cell data;
  deposit-gated options — Niquel/Petroleo/Cantera — gray out unless a
  deposit is in reach; hover = that exploit's glow inside the area) and
  **Manufactura** (Central/Aserradero/Refineria; buildable-avg gate only —
  abstract, anywhere).
- **Switching later is allowed** (the reallocation verb). v1 rule mirrors
  the convert rule: existing development survives only where the new
  exploit qualifies; the rest reverts to undeveloped footprint. With
  M15.5 obras live, a switch can cost obra work (retooling) — natural
  synergy, decided at implementation.
- Deposit glow discs / Guia Pin unchanged (pre-carve inspection).

### Falsifiers

- Feel session: if players carve junk polygons and feel cheated when 60%
  never develops, add a carve-time "mejor uso" composite overlay (best
  exploit per cell) as the default open-polygon guide.
- If reallocation-by-click makes quota walls trivial (flip the whole belt
  to café in a day), the switch cost (obra retooling time) is the knob —
  balance ledger.

## Verdict

Reversal ratified — delimit-then-decide, ONE Económica kind, menu informed
by the resource map, mills abstract/anywhere. The M0.5 #5 objection is
fully answered by shipped machinery (Guia Pin + hover glow + per-cell
develop gating); the quota-reallocation argument is decisive. Recorded as
a reversal, not an erasure: exploit-first was right at 4 exploits and
became wrong at 14.

## Roadmap instructions

1. `dev/phase-4-t0-island-works.md` M15.6: add **step 0 — Económica
   delimit-then-decide rework** (the v1 shape above), landing BEFORE the
   smoke session so smoke tests the new flow, not the dying one.
2. Balance ledger: deposit the switch-cost question (free vs obra
   retooling) when implemented.
3. `CLAUDE.md` §8 pointer updated; §5 stays describing shipped behavior
   until the code changes.
