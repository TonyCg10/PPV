#!/usr/bin/env python3
"""B2 price-anchor spreadsheet (M7) — the ONE place the market table's
numbers are derived and checked.

The three anchors (director/discussion/2026-07-17-t0-mechanics-inventory.md
§B2 — nothing else is tuned):

  1. numeraire  = 1 pop-day of food, value 1 peso BY DEFINITION
  2. wage       = WAGE_K x subsistence (k = 2, the one dial)
  3. world prices = per-good RATIOS in the numeraire, from real
     pink-sheet-class data, replayed by the scripted event spine

Real reference ratios (World Bank pink sheet / FAO, mid-1970s, order-of-
magnitude): with subsistence ~$1/day, raw sugar ~$180/t, arabica coffee
~$3,400/t, sawnwood ~$130/t, crushed aggregates ~$8/t, crude ~$90/t.
Raw ratios span 425:1 (coffee:cantera) — unplayable: one good dominates
every decision. The GAME ratios compress the spread (roughly a 0.4-power
flattening, then hand-rounding to the M2-tuned values the whole 2c
balance was verified against). The ORDERING is preserved where it matters
for play (cafe > cantera > madera > cana per ton; cana wins on volume);
cantera is deliberately priced above its real ratio — construction
mineral demand is abstracted into the export row at T0.

The scripted spine (src/market.rs `script()`) replays the pink-sheet
DRAMA as multipliers on these bases: the Soviet sugar premium (x1.6,
1960->1991), the 1973 oil shock (x2.8), the 1977 Brazil frost (cafe
x2.0), the 1986 counter-shock, the 1991 collapse. The Special Period IS
the fake price reverting to the real one.

Run it to (re)print the table and CHECK that src/market.rs still matches:
    python3 tools/11_price_anchors.py
"""

import re
import sys
from pathlib import Path

# Anchor 1+2
SUBSISTENCE_PESOS = 1.0
WAGE_K = 2.0

# good: (real $/t reference, game ratio in numeraire/t,
#        export cap t/day, import avail bloc/gray t/day)
# M9 additions (rough numbers — balance ledger, spent at M15.5):
#   Niquel  real ~$4500/t laterite-grade -> compressed 900
#   Tabaco  real ~$2000/t leaf           -> compressed 800
#   Petroleo heavy Cuban crude, quality-discounted vs Fuel
#   Cultivos staples ~$150/t; INTERNAL value = FEED_PER_TON x numeraire
#            = $250/t > world price (exporting food is worth less than
#            eating it — the allocation dilemma is priced in)
#   Azucar/Tablones: processed premiums (x3 at 0.5 t/t, x2.5 at 0.6 t/t)
GOODS = {
    "Cana":     (180.0,  120.0, 800.0, (0.0,   0.0)),
    "Cafe":     (3400.0, 400.0, 150.0, (0.0,   0.0)),
    "Madera":   (130.0,  220.0, 300.0, (0.0,   0.0)),
    "Cantera":  (8.0,    300.0, 500.0, (0.0,   0.0)),
    "Niquel":   (4500.0, 900.0, 120.0, (0.0,   0.0)),
    "Tabaco":   (2000.0, 800.0, 60.0,  (0.0,   0.0)),
    "Petroleo": (70.0,   45.0,  200.0, (0.0,   0.0)),
    "Cultivos": (150.0,  150.0, 400.0, (800.0, 250.0)),
    "Azucar":   (450.0,  360.0, 500.0, (0.0,   0.0)),
    "Tablones": (320.0,  550.0, 200.0, (0.0,   0.0)),
    "Fuel":     (90.0,   60.0,  0.0,   (400.0, 120.0)),
}

BUY_SPREAD = 1.25
GRAY_PREMIUM = 2.5


def main() -> int:
    wage = WAGE_K * SUBSISTENCE_PESOS
    print(f"anchors: numeraire = {SUBSISTENCE_PESOS} peso/pop-day, "
          f"wage = {WAGE_K} x subsistence = ${wage}/worker/day")
    print(f"spread: buy = sell x {BUY_SPREAD}; gray channel x {GRAY_PREMIUM}\n")
    hdr = f"{'good':8} {'real $/t':>9} {'ratio':>6} {'sell $/t':>9} " \
          f"{'buy bloc':>9} {'buy gray':>9} {'exp cap':>8} {'imp b/g':>10}"
    print(hdr)
    print("-" * len(hdr))
    for name, (real, ratio, cap, (ab, ag)) in GOODS.items():
        sell = ratio * SUBSISTENCE_PESOS
        print(f"{name:8} {real:9.0f} {ratio:6.0f} {sell:9.0f} "
              f"{sell * BUY_SPREAD:9.0f} {sell * BUY_SPREAD * GRAY_PREMIUM:9.0f} "
              f"{cap:8.0f} {ab:5.0f}/{ag:.0f}")

    # Check src/market.rs against this sheet (the Rust table is what runs;
    # this file is where its numbers come from).
    src = (Path(__file__).parent.parent / "src" / "market.rs").read_text()
    ok = True

    def expect(pattern: str, desc: str) -> None:
        nonlocal ok
        if not re.search(pattern, src):
            ok = False
            print(f"MISMATCH: {desc} not found in src/market.rs ({pattern})")

    for name, (_, ratio, cap, (ab, ag)) in GOODS.items():
        expect(rf"Good::{name} => {ratio:.1f}", f"{name} ratio {ratio:.0f}")
        expect(rf"Good::{name} => {cap:.1f}", f"{name} export cap {cap:.0f}")
        if ab > 0 or ag > 0:
            expect(rf"Good::{name} => \({ab:.1f}, {ag:.1f}\)",
                   f"{name} import availability")
    expect(rf"WAGE_K: f64 = {WAGE_K}", f"WAGE_K {WAGE_K}")
    expect(rf"SUBSISTENCE_PESOS: f64 = {SUBSISTENCE_PESOS}", "numeraire")
    expect(rf"BUY_SPREAD: f64 = {BUY_SPREAD}", "buy spread")
    expect(rf"GRAY_PREMIUM: f64 = {GRAY_PREMIUM}", "gray premium")

    print("\nsrc/market.rs " + ("MATCHES the sheet." if ok else "DIVERGES — fix one of them."))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
