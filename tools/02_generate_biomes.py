#!/usr/bin/env python3
"""
02 - Global biome classification from Koppen-Geiger.

  koppen_geiger_0p00833333.tif (30 classes, 0=ocean)
  ->  warp to each LOD grid size using MODE resampling (categorical-safe)
  ->  remap 30 Koppen classes -> 15 PPV biome IDs via config.KOPPEN_TO_BIOME
  ->  write biome_global_<grid>.tif (Byte, 0 = ocean)

Consumed by 03_generate_splatmap.py.

Run:  python3 tools/02_generate_biomes.py [regional|micro|all]
"""
import sys
import numpy as np
from osgeo import gdal

import config as C
import tile_utils as T

gdal.UseExceptions()


def run_grid(grid_key):
    grid = C.GRIDS[grid_key]
    w, h = C.grid_global_size(grid)
    if not C.KOPPEN_TIF.exists():
        sys.exit(f"Koppen raster missing: {C.KOPPEN_TIF}")

    koppen_global = C.BUILD / f"koppen_global_{grid_key}.tif"
    print(f"[02] Warp Koppen -> {w}x{h} (mode) ({grid_key})")
    T.warp_global(C.KOPPEN_TIF, koppen_global, w, h, resample="mode",
                  out_type=gdal.GDT_Byte, src_nodata=0, dst_nodata=0)

    print("[02] Remapping Koppen classes -> biome IDs")
    lut = C.koppen_to_biome_lut()
    ds = gdal.Open(str(koppen_global))
    kop = ds.GetRasterBand(1).ReadAsArray()
    biome = lut[kop]  # vectorised class -> biome id

    # Montane overlay: high terrain turns rocky regardless of climate zone
    # (Koppen never produces montane). Needs 01's warped height raster.
    hgt_tif = C.BUILD / f"height_global_{grid_key}.tif"
    if hgt_tif.exists():
        # Keep the dataset alive while reading (GDAL GC gotcha).
        ds_h = gdal.Open(str(hgt_tif))
        elev = ds_h.GetRasterBand(1).ReadAsArray()
        ds_h = None
        montane = (elev > C.MONTANE_ELEV_M) & (biome > 0)
        biome = np.where(montane, C.BIOME_ID["montane"], biome).astype(np.uint8)
        print(f"[02] Montane >{C.MONTANE_ELEV_M:.0f}m: {int(montane.sum())} celdas")
    else:
        print(f"[02] (sin {hgt_tif.name} — ejecuta 01 primero para montane)")

    # Grow land biomes a few cells into the ocean. Koppen's coastline and Natural
    # Earth's coastline (used for the water SDF) don't match to the pixel, so a
    # thin band near the coast would otherwise have biome 0 (ocean -> decodes to
    # BLACK in the shader) while the water SDF still says "land" -> a black ring.
    # Filling that band with the nearest land biome lets the SDF own the coast.
    print(f"[02] Growing land biomes into ocean ({C.BIOME_COAST_GROW}px)")
    for _ in range(C.BIOME_COAST_GROW):
        mask = biome == 0
        if not mask.any():
            break
        fill = biome.copy()
        fill[:-1, :] = np.maximum(fill[:-1, :], biome[1:, :])
        fill[1:, :] = np.maximum(fill[1:, :], biome[:-1, :])
        fill[:, :-1] = np.maximum(fill[:, :-1], biome[:, 1:])
        fill[:, 1:] = np.maximum(fill[:, 1:], biome[:, :-1])
        biome = np.where(mask, fill, biome)

    out = C.BUILD / f"biome_global_{grid_key}.tif"
    drv = gdal.GetDriverByName("GTiff")
    dst = drv.Create(str(out), w, h, 1, gdal.GDT_Byte,
                     options=["TILED=YES", "COMPRESS=LZW", "BIGTIFF=IF_SAFER"])
    dst.SetGeoTransform(ds.GetGeoTransform())
    dst.SetProjection(ds.GetProjection())
    dst.GetRasterBand(1).WriteArray(biome)
    dst.GetRasterBand(1).SetNoDataValue(0)
    dst.FlushCache()
    ds = None; dst = None

    # quick histogram for sanity
    ids, counts = np.unique(biome, return_counts=True)
    names = {v: k for k, v in C.BIOME_ID.items()}
    total = biome.size
    print(f"[02] {grid_key} biome coverage:")
    for i, ct in sorted(zip(ids.tolist(), counts.tolist()), key=lambda x: -x[1]):
        label = "ocean" if i == 0 else names.get(i, f"id{i}")
        print(f"      {label:14s} {100*ct/total:5.1f}%")
    print(f"[02] Wrote {out.name}")


def main():
    which = sys.argv[1] if len(sys.argv) > 1 else "all"
    grids = ["regional", "micro"] if which == "all" else [which]
    for g in grids:
        run_grid(g)


if __name__ == "__main__":
    main()
