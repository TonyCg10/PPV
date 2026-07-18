#!/usr/bin/env python3
"""
Driver: run the full immediate pipeline in order.

  python3 tools/run_all.py [regional|micro|all]   (default: all)

Each stage is independent and idempotent; re-run a single script to redo a layer.
Large intermediates live in a scratch build dir (see config.BUILD) and are never
committed. Final tiles land in assets/maps/LODs/<grid>/ and the 16k political map
in assets/maps/.
"""
import sys
import runpy
import time

STAGES = [
    ("01_generate_heightmap.py", True),
    ("02_generate_biomes.py",    True),
    ("03_generate_splatmap.py",  True),
    ("04_generate_water_sdf.py", True),
    ("05_generate_political.py", False),  # no grid arg
]


def main():
    which = sys.argv[1] if len(sys.argv) > 1 else "all"
    from pathlib import Path
    here = Path(__file__).resolve().parent
    for script, takes_grid in STAGES:
        argv = [script] + ([which] if takes_grid else [])
        print(f"\n{'='*60}\n=== {script} {argv[1:]}\n{'='*60}")
        t0 = time.time()
        sys.argv = argv
        runpy.run_path(str(here / script), run_name="__main__")
        print(f"--- {script} done in {time.time()-t0:.1f}s")


if __name__ == "__main__":
    main()
