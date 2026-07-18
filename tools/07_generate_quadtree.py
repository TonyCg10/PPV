#!/usr/bin/env python3
"""
07 - Quadtree tile pyramid for continuous LOD streaming.

Level L has 2^(L+1) x 2^L tiles of 512 px payload (513 with the 1-texel
overlap), covering square (20000/2^L) km tiles:
    L0 ~39 km/texel ... L5 ~1.22 km/texel (global)
    L6 ~0.61, L7 ~0.31 km/texel (config.REGION only — Cuba)
The engine falls back to parent tiles where deep levels don't exist.

Layers per tile: height (I;16), splat (RGBA), water_sdf (I;16).
Output: assets/maps/quad/L{n}/tile_r{fr:03d}_c{c:03d}_{layer}.png  (fr south-first)
        assets/maps/quad/quad_manifest.txt  ("level fileRow col" per tile)

L4/L5 re-slice the geobuild global rasters (run 01/02/04 first).
Run:  python3 tools/07_generate_quadtree.py
"""
import glob
import numpy as np
from osgeo import gdal, ogr, osr
from PIL import Image

import config as C
import tile_utils as T

gdal.UseExceptions()
ogr.UseExceptions()

QUAD = C.MAPS / "quad"
TPX = 512
GLOBAL_LEVELS = [0, 1, 2, 3, 4, 5]
REGION_LEVELS = [6, 7]
SDF_MARGIN = 32  # px margin so the distance transform is exact at window edges

manifest = []


def out_dir(level):
    p = QUAD / f"L{level}"
    p.mkdir(parents=True, exist_ok=True)
    return p


def encode_height(arr):
    a = np.nan_to_num(np.asarray(arr, dtype=np.float32), nan=C.ELEV_MIN)
    norm = (a - C.ELEV_MIN) / C.ELEV_RANGE
    return (np.clip(norm, 0.0, 1.0) * 65535.0 + 0.5).astype(np.uint16)


def rgba_lut():
    lut = np.zeros((256, 4), dtype=np.uint8)
    lut[C.OCEAN] = C.BIOME_RGBA["ocean"]
    for name, bid in C.BIOME_ID.items():
        lut[bid] = C.BIOME_RGBA[name]
    return lut


LUT = rgba_lut()
KLUT = C.koppen_to_biome_lut()


def grow(ids, iters):
    for _ in range(iters):
        zero = ids == 0
        if not zero.any():
            break
        g = ids.copy()
        g[:-1, :] = np.maximum(g[:-1, :], ids[1:, :])
        g[1:, :] = np.maximum(g[1:, :], ids[:-1, :])
        g[:, :-1] = np.maximum(g[:, :-1], ids[:, 1:])
        g[:, 1:] = np.maximum(g[:, 1:], ids[:, :-1])
        ids = np.where(zero, g, ids)
    return ids


def dilate(m, it):
    m = m.astype(bool)
    for _ in range(it):
        o = m.copy()
        o[:, :-1] |= m[:, 1:]
        o[:, 1:] |= m[:, :-1]
        o[:-1, :] |= m[1:, :]
        o[1:, :] |= m[:-1, :]
        m = o
    return m


def biomes_from(koppen, elev):
    biome = KLUT[koppen]
    montane = (elev > C.MONTANE_ELEV_M) & (biome > 0)
    biome = np.where(montane, C.BIOME_ID["montane"], biome).astype(np.uint8)
    return grow(biome, C.BIOME_COAST_GROW)


def mem_raster(w, h, gt, dtype=gdal.GDT_Byte):
    ds = gdal.GetDriverByName("MEM").Create("", w, h, 1, dtype)
    ds.SetGeoTransform(gt)
    srs = osr.SpatialReference()
    srs.ImportFromEPSG(4326)
    ds.SetProjection(srs.ExportToWkt())
    ds.GetRasterBand(1).Fill(0)
    return ds


def rasterize_into(ds, shp, burn=1, where=None, layer=None, all_touched=False):
    kw = {"burnValues": [burn], "allTouched": all_touched}
    if where:
        kw["where"] = where
    if layer:
        kw["layers"] = [layer]
    gdal.Rasterize(ds, str(shp), options=gdal.RasterizeOptions(**kw))


def sdf_from_land(land_ds, w, h, rivers=None):
    """Signed distance field 0..1 (0.5 = coast) from a land mask dataset."""
    d_land = mem_raster(w, h, land_ds.GetGeoTransform(), gdal.GDT_Float32)
    d_water = mem_raster(w, h, land_ds.GetGeoTransform(), gdal.GDT_Float32)
    gdal.ComputeProximity(land_ds.GetRasterBand(1), d_land.GetRasterBand(1),
                          ["VALUES=1", "DISTUNITS=PIXEL"])
    gdal.ComputeProximity(land_ds.GetRasterBand(1), d_water.GetRasterBand(1),
                          ["VALUES=0", "DISTUNITS=PIXEL"])
    dl = d_land.GetRasterBand(1).ReadAsArray()
    dw = d_water.GetRasterBand(1).ReadAsArray()
    sdf01 = np.clip(0.5 + (dw - dl) / (2.0 * C.SDF_MAX_DIST_PX), 0.0, 1.0)
    if rivers is not None:
        riv = dilate(rivers, C.RIVER_DILATE)
        sdf01 = np.where(riv & (sdf01 > 0.5),
                         np.minimum(sdf01, C.RIVER_SDF_VALUE), sdf01)
    return (sdf01 * 65535.0 + 0.5).astype(np.uint16)


# --- GLOBAL LEVELS ---------------------------------------------------------------

def global_level(level, etopo_vrt):
    W, H = 1024 * 2 ** level, 512 * 2 ** level
    g = {"rows": 2 ** level, "cols": 2 ** (level + 1), "tile_px": TPX}
    folder = out_dir(level)
    print(f"[07] L{level} global {W}x{H}")

    if level == 4:
        h_tif = C.BUILD / "height_global_regional.tif"
        b_tif = C.BUILD / "biome_global_regional.tif"
        s_tif = C.BUILD / "water_sdf_global_regional.tif"
    elif level == 5:
        h_tif = C.BUILD / "height_global_micro.tif"
        b_tif = C.BUILD / "biome_global_micro.tif"
        s_tif = C.BUILD / "water_sdf_global_micro.tif"
    else:
        h_tif = C.BUILD / f"q_height_L{level}.tif"
        T.warp_global(etopo_vrt, h_tif, W, H, resample="average",
                      out_type=gdal.GDT_Float32)
        k_tif = C.BUILD / f"q_koppen_L{level}.tif"
        T.warp_global(C.KOPPEN_TIF, k_tif, W, H, resample="mode",
                      out_type=gdal.GDT_Byte, src_nodata=0, dst_nodata=0)
        ds_h = gdal.Open(str(h_tif))
        elev = ds_h.GetRasterBand(1).ReadAsArray()
        ds_h = None
        ds_k = gdal.Open(str(k_tif))
        kop = ds_k.GetRasterBand(1).ReadAsArray()
        biome = biomes_from(kop, elev)
        b_tif = C.BUILD / f"q_biome_L{level}.tif"
        drv = gdal.GetDriverByName("GTiff")
        bd = drv.Create(str(b_tif), W, H, 1, gdal.GDT_Byte,
                        options=["TILED=YES", "COMPRESS=LZW"])
        bd.SetGeoTransform(ds_k.GetGeoTransform())
        bd.SetProjection(ds_k.GetProjection())
        bd.GetRasterBand(1).WriteArray(biome)
        bd.FlushCache()
        bd = None
        ds_k = None
        # SDF (no rivers at coarse levels — sub-pixel anyway)
        gt = [C.LON_MIN, 360.0 / W, 0, C.LAT_MAX, 0, -180.0 / H]
        land = mem_raster(W, H, gt)
        rasterize_into(land, C.NE_COUNTRIES)
        T.osm_land_overwrite(land, W, H)
        sdf = sdf_from_land(land, W, H)
        s_tif = C.BUILD / f"q_sdf_L{level}.tif"
        sd = drv.Create(str(s_tif), W, H, 1, gdal.GDT_UInt16,
                        options=["TILED=YES", "COMPRESS=LZW"])
        sd.SetGeoTransform(gt)
        sd.SetProjection(land.GetProjection())
        sd.GetRasterBand(1).WriteArray(sdf)
        sd.FlushCache()
        sd = None

    def enc_h(arr, fr, c):
        Image.fromarray(encode_height(arr), "I;16").save(
            folder / f"tile_r{fr:03d}_c{c:03d}_height.png")

    def enc_b(arr, fr, c):
        Image.fromarray(LUT[arr], "RGBA").save(
            folder / f"tile_r{fr:03d}_c{c:03d}_splat.png")

    def enc_s(arr, fr, c):
        Image.fromarray(arr.astype(np.uint16), "I;16").save(
            folder / f"tile_r{fr:03d}_c{c:03d}_water_sdf.png")
        manifest.append((level, fr, c))

    T.for_each_tile(h_tif, g, enc_h)
    T.for_each_tile(b_tif, g, enc_b)
    T.for_each_tile(s_tif, g, enc_s)


# --- REGION LEVELS ---------------------------------------------------------------

def region_ranges_l6():
    """L6 tile ranges covering config.REGION, aligned to complete L5 parents
    (even start, odd end) so the engine's all-children refinement never stalls
    at the region border. L7 ranges are exactly double these."""
    level = 6
    W, H = 1024 * 2 ** level, 512 * 2 ** level
    degx, degy = 360.0 / W, 180.0 / H
    R = C.REGION
    lon0, lon1 = R["x0"] / C.DEG, (R["x0"] + R["cols"] * R["cell"]) / C.DEG
    lat_n, lat_s = -R["z0"] / C.DEG, -(R["z0"] + R["rows"] * R["cell"]) / C.DEG
    c0 = int((lon0 + 180.0) / degx) // TPX
    c1 = int((lon1 + 180.0) / degx) // TPX
    r0 = int((90.0 - lat_n) / degy) // TPX
    r1 = int((90.0 - lat_s) / degy) // TPX
    c0 -= c0 % 2
    r0 -= r0 % 2
    c1 += 1 - (c1 % 2)
    r1 += 1 - (r1 % 2)
    return r0, r1, c0, c1


def region_level(level, etopo_vrt, r0, r1, c0, c1):
    W, H = 1024 * 2 ** level, 512 * 2 ** level
    degx, degy = 360.0 / W, 180.0 / H
    wpx = (c1 - c0 + 1) * TPX + 1
    hpx = (r1 - r0 + 1) * TPX + 1
    ulx = -180.0 + c0 * TPX * degx
    uly = 90.0 - r0 * TPX * degy
    print(f"[07] L{level} region tiles r{r0}..{r1} c{c0}..{c1} ({wpx}x{hpx}px)")

    M = SDF_MARGIN
    bx0, by1 = ulx - M * degx, uly + M * degy
    bx1, by0 = ulx + (wpx + M) * degx, uly - (hpx + M) * degy
    wm, hm = wpx + 2 * M, hpx + 2 * M

    # Height (bilinear: near/below source resolution) + Koppen (mode)
    h_tif = C.BUILD / f"q_height_L{level}_region.tif"
    gdal.Warp(str(h_tif), str(etopo_vrt), options=gdal.WarpOptions(
        format="GTiff", outputBounds=(ulx, uly - hpx * degy, ulx + wpx * degx, uly),
        width=wpx, height=hpx, dstSRS="EPSG:4326", resampleAlg="bilinear",
        multithread=True, creationOptions=["TILED=YES", "COMPRESS=LZW"]))
    ds_h = gdal.Open(str(h_tif))
    elev = ds_h.GetRasterBand(1).ReadAsArray()
    ds_h = None

    k_tif = C.BUILD / f"q_koppen_L{level}_region.tif"
    gdal.Warp(str(k_tif), str(C.KOPPEN_TIF), options=gdal.WarpOptions(
        format="GTiff", outputBounds=(ulx, uly - hpx * degy, ulx + wpx * degx, uly),
        width=wpx, height=hpx, dstSRS="EPSG:4326", resampleAlg="mode",
        srcNodata=0, dstNodata=0, multithread=True,
        creationOptions=["TILED=YES", "COMPRESS=LZW"]))
    ds_k = gdal.Open(str(k_tif))
    kop = ds_k.GetRasterBand(1).ReadAsArray()
    ds_k = None
    biome = biomes_from(kop, elev)

    # SDF with margin: land + rivers rasterized in the window.
    # Land source: OSM islands >= REGION_MIN_ISLAND_KM2 (script 08) when
    # available — full-fidelity mainland (Varadero!) with micro cays
    # deliberately abstracted. Natural Earth as fallback.
    gt_m = [bx0, degx, 0, by1, 0, -degy]
    land = mem_raster(wm, hm, gt_m)
    if C.OSM_LAND.exists():
        print(f"[07] L{level} land: OSM ({C.OSM_LAND.name}, "
              f">= {C.REGION_MIN_ISLAND_KM2} km2)")
        rasterize_into(land, C.OSM_LAND, layer=C.OSM_LAND_LAYER)
    else:
        rasterize_into(land, C.NE_COUNTRIES)
    rivers = mem_raster(wm, hm, gt_m)
    rasterize_into(rivers, C.NE_RIVERS, where=f"scalerank <= {C.RIVER_MAX_SCALERANK}")
    riv = rivers.GetRasterBand(1).ReadAsArray()
    sdf_m = sdf_from_land(land, wm, hm, rivers=riv)
    sdf = sdf_m[M:M + hpx, M:M + wpx]

    hgt16 = encode_height(elev)
    splat = LUT[biome]

    # Real beaches (OSM natural=beach) -> splat alpha flag. allTouched + 1px
    # dilation because beaches are often narrower than a texel.
    if C.OSM_BEACHES.exists():
        gt_w = [ulx, degx, 0, uly, 0, -degy]
        bds = mem_raster(wpx, hpx, gt_w)
        rasterize_into(bds, C.OSM_BEACHES, layer=C.OSM_BEACHES_LAYER, all_touched=True)
        beach = dilate(bds.GetRasterBand(1).ReadAsArray() > 0, 1)
        sel = beach & (biome > 0) & (splat[..., 3] == 0)
        splat[..., 3] = np.where(sel, C.BEACH_ALPHA, splat[..., 3])
        print(f"[07] L{level} playas OSM: {int(sel.sum())} texeles")
    else:
        print(f"[07] (sin {C.OSM_BEACHES.name} — playas genéricas desactivadas)")

    # (Single-piece region rasters moved to 09_region_singlepiece.py — tight
    # Cuba-only bounds at higher resolution instead of this L5-aligned window.)
    folder = out_dir(level)
    rows_total = 2 ** level
    for rn in range(r0, r1 + 1):
        for c in range(c0, c1 + 1):
            y0, x0 = (rn - r0) * TPX, (c - c0) * TPX
            fr = rows_total - 1 - rn
            sl = (slice(y0, y0 + TPX + 1), slice(x0, x0 + TPX + 1))
            Image.fromarray(hgt16[sl], "I;16").save(
                folder / f"tile_r{fr:03d}_c{c:03d}_height.png")
            Image.fromarray(splat[sl[0], sl[1]], "RGBA").save(
                folder / f"tile_r{fr:03d}_c{c:03d}_splat.png")
            Image.fromarray(sdf[sl], "I;16").save(
                folder / f"tile_r{fr:03d}_c{c:03d}_water_sdf.png")
            manifest.append((level, fr, c))


def scan_existing_manifest(levels):
    """Rebuild manifest entries for levels we are NOT regenerating by scanning
    the tile files already on disk (region-only mode)."""
    import re
    pat = re.compile(r"tile_r(\d+)_c(\d+)_water_sdf\.png$")
    for level in levels:
        for p in sorted((QUAD / f"L{level}").glob("*_water_sdf.png")):
            m = pat.search(p.name)
            if m:
                manifest.append((level, int(m.group(1)), int(m.group(2))))


def main():
    import sys
    region_only = len(sys.argv) > 1 and sys.argv[1] == "region"
    T.ensure_build()
    vrt = C.BUILD / "etopo_mosaic.vrt"
    if not vrt.exists():
        tifs = sorted(glob.glob(str(C.ETOPO_DIR / "*.tif")))
        gdal.BuildVRT(str(vrt), tifs)
    if region_only:
        scan_existing_manifest(GLOBAL_LEVELS)
        print(f"[07] region-only: {len(manifest)} global tiles kept from disk")
    else:
        for level in GLOBAL_LEVELS:
            global_level(level, vrt)
    r0, r1, c0, c1 = region_ranges_l6()
    region_level(6, vrt, r0, r1, c0, c1)
    region_level(7, vrt, r0 * 2, r1 * 2 + 1, c0 * 2, c1 * 2 + 1)
    QUAD.mkdir(parents=True, exist_ok=True)
    with open(QUAD / "quad_manifest.txt", "w") as fh:
        for (l, fr, c) in manifest:
            fh.write(f"{l} {fr} {c}\n")
    print(f"[07] {len(manifest)} tiles en el manifiesto")


if __name__ == "__main__":
    main()
