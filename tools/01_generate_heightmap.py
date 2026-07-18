#!/usr/bin/env python3
"""
01 - Heightmap tiles from ETOPO 2022.

  288 ETOPO 15-arcsec surface tiles  ->  VRT mosaic
  ->  warp to full-globe equirectangular at each LOD grid resolution
  ->  pack Float32 metres into 16-bit (ELEV_MIN..ELEV_MAX)
  ->  slice into tile_rXX_cXX_height.png  (mode I;16, r00=south)

Run:  python3 tools/01_generate_heightmap.py [regional|micro|all]
"""
import sys
import glob
import numpy as np
from osgeo import gdal
from PIL import Image

import config as C
import tile_utils as T

gdal.UseExceptions()


def build_vrt():
    T.ensure_build()
    vrt = C.BUILD / "etopo_mosaic.vrt"
    tifs = sorted(glob.glob(str(C.ETOPO_DIR / "*.tif")))
    if not tifs:
        sys.exit(f"No ETOPO tiles found in {C.ETOPO_DIR}")
    print(f"[01] Mosaicking {len(tifs)} ETOPO tiles -> {vrt.name}")
    gdal.BuildVRT(str(vrt), tifs)
    return vrt


def encode_height(arr):
    """Float32 metres -> uint16 packed elevation."""
    a = np.asarray(arr, dtype=np.float32)
    a = np.nan_to_num(a, nan=C.ELEV_MIN)
    norm = (a - C.ELEV_MIN) / C.ELEV_RANGE
    return (np.clip(norm, 0.0, 1.0) * 65535.0 + 0.5).astype(np.uint16)


def run_grid(vrt, grid_key):
    grid = C.GRIDS[grid_key]
    w, h = C.grid_global_size(grid)
    global_tif = C.BUILD / f"height_global_{grid_key}.tif"
    print(f"[01] Warp -> {w}x{h}  ({grid_key})")
    # 'average' when downsampling 450m -> 1.2-2.4 km: bilinear point-samples and
    # aliases (a coastal pixel can grab a mountain-flank value, erasing narrow
    # coastal plains); averaging preserves them.
    T.warp_global(vrt, global_tif, w, h, resample="average",
                  out_type=gdal.GDT_Float32)

    n = grid["rows"] * grid["cols"]
    print(f"[01] Slicing {n} height tiles ({grid['folder']})")
    count = 0

    def encode(arr, fr, c):
        nonlocal count
        u16 = encode_height(arr)
        Image.fromarray(u16, mode="I;16").save(T.tile_name(grid, fr, c, "height"))
        count += 1
        if count % 128 == 0 or count == n:
            print(f"      {count}/{n}")

    T.for_each_tile(global_tif, grid, encode)
    print(f"[01] Done {grid_key}: {count} tiles. Sea level = u16 {C.SEA_LEVEL_U16}")


def main():
    which = sys.argv[1] if len(sys.argv) > 1 else "all"
    vrt = build_vrt()
    grids = ["regional", "micro"] if which == "all" else [which]
    for g in grids:
        run_grid(vrt, g)


if __name__ == "__main__":
    main()
