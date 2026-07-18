#!/usr/bin/env python3
"""
05 - Political map (16K) from Natural Earth countries.

  ne_10m_admin_0_countries (MAPCOLOR13 field, 1..13)
  ->  rasterize country colour index (0 = ocean)
  ->  map index -> atlas palette (no blue-dominant land colours)
  ->  ocean background = blue (so the L3 shader's water test fires)
  ->  write assets/maps/international_political_16k.png (RGB)

Run:  python3 tools/05_generate_political.py
"""
import numpy as np
from osgeo import gdal
from PIL import Image

import config as C
import tile_utils as T

gdal.UseExceptions()


def main():
    w, h = C.POLITICAL_W, C.POLITICAL_H
    idx_tif = C.BUILD / "political_idx.tif"
    print(f"[05] Rasterize MAPCOLOR13 -> {w}x{h}")
    ds = T.rasterize(C.NE_COUNTRIES, idx_tif, w, h,
                     attribute="MAPCOLOR13", init=0, out_type=gdal.GDT_Byte)
    idx = ds.GetRasterBand(1).ReadAsArray()
    ds = None

    print("[05] Applying palette")
    rgb = np.zeros((h, w, 3), dtype=np.uint8)
    rgb[:] = C.OCEAN_RGB  # ocean everywhere first
    for i, color in C.POLITICAL_PALETTE.items():
        rgb[idx == i] = color

    C.POLITICAL_OUT.parent.mkdir(parents=True, exist_ok=True)
    Image.fromarray(rgb, mode="RGB").save(C.POLITICAL_OUT)
    land = int((idx > 0).sum())
    print(f"[05] Wrote {C.POLITICAL_OUT.name}  ({100*land/idx.size:.1f}% land)")
    print("[05] NOTE: generator.rs still loads international_political_8k.png — "
          "point it at the 16k file to use this.")


if __name__ == "__main__":
    main()
