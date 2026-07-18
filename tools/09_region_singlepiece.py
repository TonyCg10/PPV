#!/usr/bin/env python3
"""
09 - Single-piece region rasters for src/terrain/region.rs.

Tight Cuba-only bounds (= config.REGION, the urbanism grid) instead of the
old quadtree-aligned window: 4.4x fewer wasted ocean pixels buys resolution
where it matters.

  region_height.png     0.25  km/px (I;16, ETOPO bilinear)
  region_splat.png      0.25  km/px (RGBA biomes + OSM beach alpha flag)
  region_water_sdf.png  0.125 km/px (OSM land >= threshold, NE rivers carved,
                                     lightly blurred so the coast ink runs
                                     smooth instead of pixel-stepped)
  region_meta.txt       bounds km + height-raster dims + patch land mask

Pixel centres sit exactly on the region bounds (first texel centre = x0/z0),
matching the engine's (uv*(dims-1)+0.5)/dims sampling.

Run:  python3 tools/09_region_singlepiece.py   (needs 08 first)
"""
import importlib

import numpy as np
from osgeo import gdal, osr
from PIL import Image

import config as C

q7 = importlib.import_module("07_generate_quadtree")

gdal.UseExceptions()

HRES = 0.25   # km/px for height + splat
SRES = 0.125  # km/px for the water SDF (coast shape lives here)
PC, PR = 4, 4  # patch grid (engine culling); (wpx-1) must divide evenly
MARGIN = 48   # SDF margin px so the distance transform is exact at edges

R = C.REGION
W_KM = R["cols"] * R["cell"]
H_KM = R["rows"] * R["cell"]
LON0, LON1 = R["x0"] / C.DEG, (R["x0"] + W_KM) / C.DEG
LAT_N, LAT_S = -R["z0"] / C.DEG, -(R["z0"] + H_KM) / C.DEG


def grid_for(res_km):
    w = int(round(W_KM / res_km)) + 1
    h = int(round(H_KM / res_km)) + 1
    degx = (LON1 - LON0) / (w - 1)
    degy = (LAT_N - LAT_S) / (h - 1)
    return w, h, degx, degy


def edges(degx, degy, w, h, margin=0):
    """outputBounds (pixel edges) for a centre-aligned grid, +margin px."""
    return (LON0 - degx * (0.5 + margin), LAT_S - degy * (0.5 + margin),
            LON1 + degx * (0.5 + margin), LAT_N + degy * (0.5 + margin))


def mem_raster(w, h, gt):
    ds = gdal.GetDriverByName("MEM").Create("", w, h, 1, gdal.GDT_Byte)
    ds.SetGeoTransform(gt)
    srs = osr.SpatialReference()
    srs.ImportFromEPSG(4326)
    ds.SetProjection(srs.ExportToWkt())
    ds.GetRasterBand(1).Fill(0)
    return ds


def main():
    out = C.MAPS / "region"
    out.mkdir(parents=True, exist_ok=True)
    vrt = C.BUILD / "etopo_mosaic.vrt"

    # --- Height + biomes (0.25 km/px) ------------------------------------
    wpx, hpx, degx, degy = grid_for(HRES)
    bounds = edges(degx, degy, wpx, hpx)
    h_tif = C.BUILD / "sp_height.tif"
    gdal.Warp(str(h_tif), str(vrt), options=gdal.WarpOptions(
        format="GTiff", outputBounds=bounds, width=wpx, height=hpx,
        dstSRS="EPSG:4326", resampleAlg="bilinear", multithread=True,
        creationOptions=["TILED=YES", "COMPRESS=LZW"]))
    ds_h = gdal.Open(str(h_tif))
    elev = ds_h.GetRasterBand(1).ReadAsArray()
    ds_h = None

    k_tif = C.BUILD / "sp_koppen.tif"
    gdal.Warp(str(k_tif), str(C.KOPPEN_TIF), options=gdal.WarpOptions(
        format="GTiff", outputBounds=bounds, width=wpx, height=hpx,
        dstSRS="EPSG:4326", resampleAlg="mode", srcNodata=0, dstNodata=0,
        multithread=True, creationOptions=["TILED=YES", "COMPRESS=LZW"]))
    ds_k = gdal.Open(str(k_tif))
    kop = ds_k.GetRasterBand(1).ReadAsArray()
    ds_k = None
    biome = q7.biomes_from(kop, elev)
    splat = q7.LUT[biome]

    if C.OSM_BEACHES.exists():
        gt_h = [LON0 - degx / 2, degx, 0, LAT_N + degy / 2, 0, -degy]
        bds = mem_raster(wpx, hpx, gt_h)
        q7.rasterize_into(bds, C.OSM_BEACHES, layer=C.OSM_BEACHES_LAYER,
                          all_touched=True)
        beach = q7.dilate(bds.GetRasterBand(1).ReadAsArray() > 0, 1)
        sel = beach & (biome > 0) & (splat[..., 3] == 0)
        splat[..., 3] = np.where(sel, C.BEACH_ALPHA, splat[..., 3])
        print(f"[09] playas OSM: {int(sel.sum())} texeles")

    Image.fromarray(q7.encode_height(elev), "I;16").save(out / "region_height.png")
    Image.fromarray(splat, "RGBA").save(out / "region_splat.png")

    # --- Water SDF (0.125 km/px, OSM land, rivers, smoothing) ------------
    swx, swy, sdegx, sdegy = grid_for(SRES)
    wm, hm = swx + 2 * MARGIN, swy + 2 * MARGIN
    gt_m = [LON0 - sdegx * (0.5 + MARGIN), sdegx, 0,
            LAT_N + sdegy * (0.5 + MARGIN), 0, -sdegy]
    land = mem_raster(wm, hm, gt_m)
    if C.OSM_LAND.exists():
        q7.rasterize_into(land, C.OSM_LAND, layer=C.OSM_LAND_LAYER)
        print(f"[09] tierra: OSM >= {C.REGION_MIN_ISLAND_KM2} km2")
    else:
        q7.rasterize_into(land, C.NE_COUNTRIES)
    rivers = mem_raster(wm, hm, gt_m)
    q7.rasterize_into(rivers, C.NE_RIVERS,
                      where=f"scalerank <= {C.RIVER_MAX_SCALERANK}")
    riv = q7.dilate(rivers.GetRasterBand(1).ReadAsArray() > 0, 2)

    d_land = gdal.GetDriverByName("MEM").Create("", wm, hm, 1, gdal.GDT_Float32)
    d_land.SetGeoTransform(gt_m)
    d_water = gdal.GetDriverByName("MEM").Create("", wm, hm, 1, gdal.GDT_Float32)
    d_water.SetGeoTransform(gt_m)
    gdal.ComputeProximity(land.GetRasterBand(1), d_land.GetRasterBand(1),
                          ["VALUES=1", "DISTUNITS=PIXEL"])
    gdal.ComputeProximity(land.GetRasterBand(1), d_water.GetRasterBand(1),
                          ["VALUES=0", "DISTUNITS=PIXEL"])
    dl = d_land.GetRasterBand(1).ReadAsArray()
    dw = d_water.GetRasterBand(1).ReadAsArray()
    sdf01 = np.clip(0.5 + (dw - dl) / (2.0 * C.SDF_MAX_DIST_PX), 0.0, 1.0)
    sdf01 = np.where(riv & (sdf01 > 0.5),
                     np.minimum(sdf01, C.RIVER_SDF_VALUE), sdf01)
    # Light 3x3 box blur: rounds raster staircase corners into smooth pen
    # curves (the coast ink follows the 0.5 iso-line).
    k = sdf01.copy()
    for ax, sh in ((0, 1), (0, -1), (1, 1), (1, -1)):
        k += np.roll(sdf01, sh, axis=ax)
    for sh in ((1, 1), (1, -1), (-1, 1), (-1, -1)):
        k += np.roll(sdf01, sh, axis=(0, 1))
    sdf01 = k / 9.0
    sdf = sdf01[MARGIN:MARGIN + swy, MARGIN:MARGIN + swx]
    Image.fromarray((sdf * 65535.0 + 0.5).astype(np.uint16), "I;16").save(
        out / "region_water_sdf.png")

    # --- Meta + patch land mask ------------------------------------------
    ph, pw = swy // PR, swx // PC
    lines = []
    for pr in range(PR):
        row = ""
        for pc in range(PC):
            s = sdf[pr * ph:(pr + 1) * ph + 1, pc * pw:(pc + 1) * pw + 1]
            row += "1" if (s > 0.47).any() else "0"
        lines.append(row)
    with open(out / "region_meta.txt", "w") as fh:
        fh.write(f"{R['x0']} {R['z0']} {W_KM} {H_KM} {wpx} {hpx} {PC} {PR}\n")
        fh.write("\n".join(lines) + "\n")
    print(f"[09] height/splat {wpx}x{hpx} ({HRES} km/px), "
          f"sdf {swx}x{swy} ({SRES} km/px), "
          f"{sum(r.count('1') for r in lines)}/{PC * PR} parches con tierra")


if __name__ == "__main__":
    main()
