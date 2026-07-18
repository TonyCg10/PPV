#!/usr/bin/env python3
"""
04 - Water SDF tiles from Natural Earth coastlines.

  ne_10m_admin_0_countries (land polygons)
  ->  rasterize to land mask (1=land, 0=water)
  ->  ComputeProximity twice: distance-to-land and distance-to-water (pixels)
  ->  signed SDF = 0.5 at coast, >0.5 inland, <0.5 offshore  (16-bit)
  ->  slice into tile_rXX_cXX_water_sdf.png  (mode I;16, r00=south)

This also calibrates FLIP_WITHIN_TILE by comparing against the EXISTING
water_sdf tiles (which are positionally correct), so height/splat/water all
share one orientation.

Run:  python3 tools/04_generate_water_sdf.py [regional|micro|all]
"""
import sys
import numpy as np
from osgeo import gdal
from PIL import Image

import config as C
import tile_utils as T

gdal.UseExceptions()


def build_sdf_global(grid_key):
    grid = C.GRIDS[grid_key]
    w, h = C.grid_global_size(grid)

    land_tif = C.BUILD / f"land_{grid_key}.tif"
    print(f"[04] Rasterize land mask -> {w}x{h} ({grid_key})")
    land_ds = T.rasterize(C.NE_COUNTRIES, land_tif, w, h, burn=1, init=0)
    T.osm_land_overwrite(land_ds, w, h)
    land_ds = None  # flush

    dist_land = C.BUILD / f"dist_land_{grid_key}.tif"
    dist_water = C.BUILD / f"dist_water_{grid_key}.tif"
    print("[04] Proximity: distance to land")
    T.proximity(land_tif, dist_land, [1], w, h)
    print("[04] Proximity: distance to water")
    T.proximity(land_tif, dist_water, [0], w, h)

    # Rivers: rasterize major river centerlines (1px lines) to carve into the SDF.
    river_tif = C.BUILD / f"rivers_{grid_key}.tif"
    where = f"scalerank <= {C.RIVER_MAX_SCALERANK}"
    print(f"[04] Rasterize rivers ({where})")
    riv_ds = T.rasterize(C.NE_RIVERS, river_tif, w, h, burn=1, init=0, where=where)
    riv_ds = None

    # signed SDF in blocks to bound memory
    sdf_tif = C.BUILD / f"water_sdf_global_{grid_key}.tif"
    dl = gdal.Open(str(dist_land)); dw = gdal.Open(str(dist_water))
    rv = gdal.Open(str(river_tif)); rvb = rv.GetRasterBand(1)
    drv = gdal.GetDriverByName("GTiff")
    out = drv.Create(str(sdf_tif), w, h, 1, gdal.GDT_UInt16,
                     options=["TILED=YES", "COMPRESS=LZW", "BIGTIFF=IF_SAFER"])
    out.SetGeoTransform(dl.GetGeoTransform())
    out.SetProjection(dl.GetProjection())
    ob = out.GetRasterBand(1)
    blb = dl.GetRasterBand(1); wbb = dw.GetRasterBand(1)

    def dilate(m, it):
        m = m.astype(bool)
        for _ in range(it):
            o = m.copy()
            o[:, :-1] |= m[:, 1:]; o[:, 1:] |= m[:, :-1]
            o[:-1, :] |= m[1:, :]; o[1:, :] |= m[:-1, :]
            m = o
        return m

    maxd = C.SDF_MAX_DIST_PX
    block = 2048
    print("[04] Combining signed SDF (+ rivers)")
    for y in range(0, h, block):
        bh = min(block, h - y)
        d_land = blb.ReadAsArray(0, y, w, bh).astype(np.float32)
        d_water = wbb.ReadAsArray(0, y, w, bh).astype(np.float32)
        signed = d_water - d_land            # + on land, - on water, 0 at coast
        sdf01 = np.clip(0.5 + signed / (2.0 * maxd), 0.0, 1.0)
        # Carve rivers as narrow water channels (only where currently land, so
        # they don't brighten the open sea).
        riv = dilate(rvb.ReadAsArray(0, y, w, bh), C.RIVER_DILATE)
        sdf01 = np.where(riv & (sdf01 > 0.5),
                         np.minimum(sdf01, C.RIVER_SDF_VALUE), sdf01)
        ob.WriteArray((sdf01 * 65535.0 + 0.5).astype(np.uint16), 0, y)
    out.FlushCache()
    rv = None
    dl = None; dw = None; out = None
    return sdf_tif


def run_grid(grid_key):
    grid = C.GRIDS[grid_key]
    sdf_tif = build_sdf_global(grid_key)

    # In-tile orientation is fixed north-up (see tile_utils.FLIP_WITHIN_TILE,
    # derived from Bevy's Plane3d UVs). calibrate_flip() against the OLD tiles is
    # unreliable (they are the "unknown accuracy" set) so it is informational.
    if grid_key == "regional":
        _, s_no, s_fl = T.calibrate_flip(sdf_tif, layer="water_sdf",
                                         grid_key="regional")
        print(f"[04] (info) corr vs old tiles: no-flip={s_no:.3f} flip={s_fl:.3f}; "
              f"using north-up FLIP_WITHIN_TILE={T.FLIP_WITHIN_TILE}")

    n = grid["rows"] * grid["cols"]
    print(f"[04] Slicing {n} water_sdf tiles ({grid['folder']})")
    count = 0

    def encode(arr, fr, c):
        nonlocal count
        Image.fromarray(arr.astype(np.uint16), mode="I;16").save(
            T.tile_name(grid, fr, c, "water_sdf"))
        count += 1
        if count % 128 == 0 or count == n:
            print(f"      {count}/{n}")

    T.for_each_tile(sdf_tif, grid, encode)
    print(f"[04] Done {grid_key}: {count} water_sdf tiles")


def main():
    which = sys.argv[1] if len(sys.argv) > 1 else "all"
    grids = ["regional", "micro"] if which == "all" else [which]
    for g in grids:
        run_grid(g)


if __name__ == "__main__":
    main()
