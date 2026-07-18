#!/usr/bin/env python3
"""
Stitch generated tiles back into a small north-up world preview so orientation
and data quality can be eyeballed. Reassembly uses the ENGINE convention
(display north row d -> file_row = rows-1-d, tiles north-up), i.e. exactly how
lod.rs maps chunk rows to files.

  python3 tools/verify_preview.py [regional|micro]
Outputs PNGs into the scratch build dir.
"""
import sys
import numpy as np
from PIL import Image
import config as C
import tile_utils as T

DS = 8  # downsample factor per tile


def stitch(grid_key, layer, mode):
    grid = C.GRIDS[grid_key]
    rows, cols, tpx = grid["rows"], grid["cols"], grid["tile_px"]
    small = tpx // DS
    if mode == "RGBA":
        canvas = Image.new("RGB", (cols * small, rows * small), (10, 10, 30))
    else:
        canvas = Image.new("L", (cols * small, rows * small), 0)
    for d in range(rows):                 # d=0 => north => top
        file_row = rows - 1 - d
        for c in range(cols):
            p = T.tile_name(grid, file_row, c, layer)
            if not p.exists():
                continue
            im = Image.open(p)
            if mode == "L":
                im = im.convert("I").point(lambda x: x * (255.0 / 65535.0)).convert("L")
            else:
                im = im.convert("RGB")
            im = im.resize((small, small), Image.BILINEAR)
            canvas.paste(im, (c * small, d * small))
    out = C.BUILD / f"preview_{grid_key}_{layer}.png"
    canvas.save(out)
    print(f"[preview] {out}")
    return out


def main():
    grid = sys.argv[1] if len(sys.argv) > 1 else "regional"
    T.ensure_build()
    stitch(grid, "splat", "RGBA")
    stitch(grid, "height", "L")
    stitch(grid, "water_sdf", "L")


if __name__ == "__main__":
    main()
