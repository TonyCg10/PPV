#!/usr/bin/env python3
"""
08 - Region land polygons from OSM, with cartographic generalization.

Extracts place=island/islet multipolygons from the region OSM extract and keeps
only islands >= REGION_MIN_ISLAND_KM2 (config). The mainland is just the
biggest island polygon, and attached peninsulas (Varadero/Hicacos) come with it
at full OSM fidelity. Thousands of micro cays are deliberately dropped — the
paper-map art direction abstracts them (see director/05-art-direction.md).

Output: assets/maps/OSM/land_cuba.gpkg (layer 'land'), consumed by 07's region
levels instead of Natural Earth.

Run:  python3 tools/08_extract_osm_land.py
"""
import math

import numpy as np
from osgeo import gdal, ogr, osr

import config as C

gdal.UseExceptions()
ogr.UseExceptions()

SRC = C.MAPS / "OSM" / "cuba-latest.osm.pbf"
OUT = C.OSM_LAND


def main():
    src = ogr.Open(str(SRC))
    lay = src.ExecuteSQL(
        "SELECT osm_id, name FROM multipolygons WHERE place IN ('island','islet')"
    )
    drv = ogr.GetDriverByName("GPKG")
    if OUT.exists():
        OUT.unlink()
    dst = drv.CreateDataSource(str(OUT))
    dl = dst.CreateLayer("land", lay.GetSpatialRef(), ogr.wkbMultiPolygon)
    dl.CreateField(ogr.FieldDefn("name", ogr.OFTString))
    dl.CreateField(ogr.FieldDefn("area_km2", ogr.OFTReal))

    kept, dropped = 0, 0
    for f in lay:
        g = f.GetGeometryRef()
        if g is None:
            continue
        # deg^2 -> km^2 at the region's latitude (good enough for a threshold)
        area = g.GetArea() * 111.0 * 111.0 * math.cos(math.radians(21.5))
        if area < C.REGION_MIN_ISLAND_KM2:
            dropped += 1
            continue
        nf = ogr.Feature(dl.GetLayerDefn())
        nf.SetField("name", f.GetField("name") or "")
        nf.SetField("area_km2", area)
        nf.SetGeometry(g)
        dl.CreateFeature(nf)
        kept += 1
    src.ReleaseResultSet(lay)
    dst = None
    print(f"[08] {kept} islands kept (>= {C.REGION_MIN_ISLAND_KM2} km2), "
          f"{dropped} micro cays abstracted -> {OUT.name}")
    write_sim_mask()


def write_sim_mask():
    """Rasterize the SAME polygons onto the urbanism grid (REGION, 1 km cells,
    row 0 = north) as a u8 land mask. allTouched so sub-cell land (Varadero's
    spit) still counts as paintable land — sim land == painted-map land."""
    R = C.REGION
    w, h = R["cols"], R["rows"]
    lon0 = R["x0"] / C.DEG
    lat_n = -R["z0"] / C.DEG
    degc = R["cell"] / C.DEG
    ds = gdal.GetDriverByName("MEM").Create("", w, h, 1, gdal.GDT_Byte)
    ds.SetGeoTransform([lon0, degc, 0, lat_n, 0, -degc])
    srs = osr.SpatialReference()
    srs.ImportFromEPSG(4326)
    ds.SetProjection(srs.ExportToWkt())
    ds.GetRasterBand(1).Fill(0)
    gdal.Rasterize(ds, str(OUT), options=gdal.RasterizeOptions(
        layers=[C.OSM_LAND_LAYER], burnValues=[1], allTouched=True))
    mask = ds.GetRasterBand(1).ReadAsArray().astype(np.uint8)
    C.OSM_LAND_MASK.write_bytes(mask.tobytes())
    print(f"[08] sim land mask: {int(mask.sum())} land cells "
          f"({100.0 * mask.mean():.0f}%) -> {C.OSM_LAND_MASK.name}")


if __name__ == "__main__":
    main()
