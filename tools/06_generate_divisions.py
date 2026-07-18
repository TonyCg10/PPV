#!/usr/bin/env python3
"""
06 - Base administrative divisions from Natural Earth admin-1.

  ne_10m_admin_1_states_provinces (admin = config.DIVISIONS_COUNTRY)
  ->  rasterize each province onto the urbanism cell grid (id = index + 1)
  ->  grow ids a few cells over unassigned coastline (engine masks to land)
  ->  divisions_cuba.bin  (u16 little-endian, row-major, row 0 = north)
      divisions_cuba.txt  ("id<TAB>name" per line, UTF-8)

The engine (src/urbanism.rs build_grid) loads both files at startup and seeds
the liquid-map division layer with the real provinces.

Run:  python3 tools/06_generate_divisions.py
"""
import numpy as np
from osgeo import gdal, ogr, osr

import config as C

gdal.UseExceptions()
ogr.UseExceptions()


def main():
    R = C.REGION
    w, h = R["cols"], R["rows"]
    lon0 = R["x0"] / C.DEG
    lat0 = -R["z0"] / C.DEG  # north edge
    px = R["cell"] / C.DEG

    src = ogr.Open(str(C.NE_ADMIN1))
    lyr = src.GetLayer()
    lyr.SetAttributeFilter(f"admin = '{C.DIVISIONS_COUNTRY}'")
    feats = sorted((f.GetField("name"), f.GetField("ne_id")) for f in lyr)
    if not feats:
        raise SystemExit(f"[06] No admin-1 features for {C.DIVISIONS_COUNTRY}")
    print(f"[06] {len(feats)} provincias de {C.DIVISIONS_COUNTRY}")

    ds = gdal.GetDriverByName("MEM").Create("", w, h, 1, gdal.GDT_UInt16)
    ds.SetGeoTransform([lon0, px, 0, lat0, 0, -px])
    srs = osr.SpatialReference()
    srs.ImportFromEPSG(4326)
    ds.SetProjection(srs.ExportToWkt())
    ds.GetRasterBand(1).Fill(0)

    for i, (name, ne_id) in enumerate(feats):
        gdal.Rasterize(
            ds,
            str(C.NE_ADMIN1),
            options=gdal.RasterizeOptions(
                burnValues=[i + 1],
                where=f"ne_id = {ne_id}",
                allTouched=True,
            ),
        )
    ids = ds.GetRasterBand(1).ReadAsArray()

    # Grow over unassigned cells so coastal cells that are land in the engine's
    # water mask (but fall outside the polygons) still get a province.
    for _ in range(C.DIVISIONS_GROW):
        zero = ids == 0
        if not zero.any():
            break
        grown = ids.copy()
        grown[:-1, :] = np.maximum(grown[:-1, :], ids[1:, :])
        grown[1:, :] = np.maximum(grown[1:, :], ids[:-1, :])
        grown[:, :-1] = np.maximum(grown[:, :-1], ids[:, 1:])
        grown[:, 1:] = np.maximum(grown[:, 1:], ids[:, :-1])
        ids = np.where(zero, grown, ids)

    ids.astype("<u2").tofile(C.DIVISIONS_BIN)
    with open(C.DIVISIONS_TXT, "w", encoding="utf-8") as fh:
        for i, (name, _) in enumerate(feats):
            fh.write(f"{i + 1}\t{name}\n")

    covered = int((ids > 0).sum())
    print(f"[06] Escrito {C.DIVISIONS_BIN.name} ({w}x{h} u16) + {C.DIVISIONS_TXT.name}")
    print(f"[06] {100.0 * covered / ids.size:.1f}% de celdas con provincia")
    for i, (name, _) in enumerate(feats):
        print(f"      {i + 1:2d} {name} ({int((ids == i + 1).sum())} celdas)")


if __name__ == "__main__":
    main()
