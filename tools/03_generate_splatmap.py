#!/usr/bin/env python3
"""
03 - Biome splatmap tiles (RGBA) from the global biome-ID raster.

  biome_global_<grid>.tif (Byte IDs)
  ->  map each biome ID -> RGBA using config.BIOME_RGBA
      (colours/alpha are EXACTLY what terrain_fragment.wgsl decodes)
  ->  slice into tile_rXX_cXX_splat.png  (RGBA, r00=south)

Run 02_generate_biomes.py first.
Run:  python3 tools/03_generate_splatmap.py [regional|micro|all]
"""
import sys
import numpy as np
from PIL import Image
from osgeo import gdal

import config as C
import tile_utils as T

gdal.UseExceptions()


def build_rgba_lut():
    """256 x 4 uint8 lookup: biome ID -> RGBA."""
    lut = np.zeros((256, 4), dtype=np.uint8)
    lut[C.OCEAN] = C.BIOME_RGBA["ocean"]
    for name, bid in C.BIOME_ID.items():
        lut[bid] = C.BIOME_RGBA[name]
    return lut


def run_grid(grid_key, rgba_lut):
    grid = C.GRIDS[grid_key]
    global_tif = C.BUILD / f"biome_global_{grid_key}.tif"
    if not global_tif.exists():
        sys.exit(f"Missing {global_tif} — run 02_generate_biomes.py first")

    n = grid["rows"] * grid["cols"]
    print(f"[03] Slicing {n} splat tiles ({grid['folder']})")
    count = 0

    def encode(arr, fr, c):
        nonlocal count
        rgba = rgba_lut[arr]  # (tpx, tpx, 4)
        Image.fromarray(rgba, mode="RGBA").save(T.tile_name(grid, fr, c, "splat"))
        count += 1
        if count % 128 == 0 or count == n:
            print(f"      {count}/{n}")

    T.for_each_tile(global_tif, grid, encode)
    print(f"[03] Done {grid_key}: {count} splat tiles")


def main():
    which = sys.argv[1] if len(sys.argv) > 1 else "all"
    rgba_lut = build_rgba_lut()
    grids = ["regional", "micro"] if which == "all" else [which]
    for g in grids:
        run_grid(g, rgba_lut)


if __name__ == "__main__":
    main()
