"""
Shared GDAL + tiling helpers for the PPV geodata pipeline.

All rasters are produced as full-globe equirectangular (EPSG:4326), north-up
(row 0 = lat +90). Tiling then re-orders bands into the r00=SOUTH file naming
the engine expects, with an optional in-tile vertical flip (see FLIP_WITHIN_TILE)
that is calibrated once against the existing water_sdf tiles.
"""

import os
import numpy as np
from osgeo import gdal, osr
import config as C

gdal.UseExceptions()
gdal.SetConfigOption("GDAL_NUM_THREADS", "ALL_CPUS")

# Orientation of tile pixels *within* a tile. Row FILES are south-first (handled
# by band_top()). Within a tile, Bevy 0.18 Plane3d generates UV v = tz with the
# vertex z running -half..+half (bevy_mesh primitives/dim3/plane.rs:115-118), so
# v=0 is at -Z. The engine treats -Z as north, therefore v=0 (texture top row)
# must be NORTH => plain north-up tiles, NO in-tile flip.
FLIP_WITHIN_TILE = False


def ensure_build():
    C.BUILD.mkdir(parents=True, exist_ok=True)
    return C.BUILD


def warp_global(src, dst_tif, w, h, resample="bilinear", out_type=gdal.GDT_Float32,
                src_nodata=None, dst_nodata=None):
    """Warp/resample any source to a full-globe EPSG:4326 GeoTIFF of size w x h."""
    ensure_build()
    opts = gdal.WarpOptions(
        format="GTiff",
        outputBounds=C.TE,                # (xmin, ymin, xmax, ymax)
        width=w, height=h,
        dstSRS="EPSG:4326",
        resampleAlg=resample,
        srcNodata=src_nodata,
        dstNodata=dst_nodata,
        multithread=True,
        creationOptions=["TILED=YES", "COMPRESS=LZW", "BIGTIFF=IF_SAFER"],
    )
    gdal.Warp(str(dst_tif), str(src), options=opts)
    return str(dst_tif)


def rasterize(shp, dst_tif, w, h, burn=None, attribute=None, init=0,
              out_type=gdal.GDT_Byte, where=None, layer=None):
    """Rasterize a vector layer to a full-globe EPSG:4326 GeoTIFF."""
    ensure_build()
    ds = gdal.GetDriverByName("GTiff").Create(
        str(dst_tif), w, h, 1, out_type,
        options=["TILED=YES", "COMPRESS=LZW", "BIGTIFF=IF_SAFER"],
    )
    # north-up geotransform over the whole globe
    ds.SetGeoTransform([C.LON_MIN, (C.LON_MAX - C.LON_MIN) / w, 0,
                        C.LAT_MAX, 0, -(C.LAT_MAX - C.LAT_MIN) / h])
    srs = osr.SpatialReference()
    srs.ImportFromEPSG(4326)
    ds.SetProjection(srs.ExportToWkt())
    band = ds.GetRasterBand(1)
    band.Fill(init)
    kw = {}
    if burn is not None:
        kw["burnValues"] = [burn]
    if attribute is not None:
        kw["attribute"] = attribute
    if where is not None:
        kw["where"] = where
    opts = gdal.RasterizeOptions(layers=layer, **kw) if layer else gdal.RasterizeOptions(**kw)
    gdal.Rasterize(ds, str(shp), options=opts)
    ds.FlushCache()
    return ds  # keep open for immediate ReadAsArray, or reopen later


def osm_land_overwrite(land_ds, w, h):
    """Replace the land mask inside config.REGION's window with the OSM island
    polygons (script 08). EVERY SDF source must run through this or quadtree
    levels disagree about the coastline and raise cliff walls at LOD borders.
    NOTE: the window is cleared first, so non-OSM land inside it (Haiti's west
    tip) vanishes at these levels — consistent everywhere, hidden by the demo
    mask. No-op when land_cuba.gpkg doesn't exist."""
    if not C.OSM_LAND.exists():
        return
    R = C.REGION
    lon0, lon1 = R["x0"] / C.DEG, (R["x0"] + R["cols"] * R["cell"]) / C.DEG
    lat_n, lat_s = -R["z0"] / C.DEG, -(R["z0"] + R["rows"] * R["cell"]) / C.DEG
    px0 = max(0, int((lon0 - C.LON_MIN) / (C.LON_MAX - C.LON_MIN) * w))
    px1 = min(w, int((lon1 - C.LON_MIN) / (C.LON_MAX - C.LON_MIN) * w) + 1)
    py0 = max(0, int((C.LAT_MAX - lat_n) / (C.LAT_MAX - C.LAT_MIN) * h))
    py1 = min(h, int((C.LAT_MAX - lat_s) / (C.LAT_MAX - C.LAT_MIN) * h) + 1)
    if px1 <= px0 or py1 <= py0:
        return
    import numpy as np
    band = land_ds.GetRasterBand(1)
    band.WriteArray(np.zeros((py1 - py0, px1 - px0), dtype=np.uint8), px0, py0)
    gdal.Rasterize(land_ds, str(C.OSM_LAND), options=gdal.RasterizeOptions(
        layers=[C.OSM_LAND_LAYER], burnValues=[1], allTouched=True))
    land_ds.FlushCache()


def proximity(src_ds_or_path, dst_tif, target_values, w, h):
    """Per-pixel distance (in pixels) to the nearest pixel whose value is in
    target_values. Returns a Float32 GeoTIFF path."""
    ensure_build()
    if isinstance(src_ds_or_path, (str, os.PathLike)):
        src = gdal.Open(str(src_ds_or_path))
    else:
        src = src_ds_or_path
    dst = gdal.GetDriverByName("GTiff").Create(
        str(dst_tif), w, h, 1, gdal.GDT_Float32,
        options=["TILED=YES", "COMPRESS=LZW", "BIGTIFF=IF_SAFER"],
    )
    dst.SetGeoTransform(src.GetGeoTransform())
    dst.SetProjection(src.GetProjection())
    vals = ",".join(str(v) for v in target_values)
    gdal.ComputeProximity(src.GetRasterBand(1), dst.GetRasterBand(1),
                          [f"VALUES={vals}", "DISTUNITS=PIXEL"])
    dst.FlushCache()
    return str(dst_tif)


def band_top(fr, rows, tile_px):
    """Global north-up pixel row offset for tile FILE-row `fr` (fr=0 => south)."""
    band_from_north = rows - 1 - fr
    return band_from_north * tile_px


def for_each_tile(global_tif, grid, encode, flip=None):
    """Read each tile window from a north-up global GeoTIFF and hand the
    (north-up) tile array to `encode(fr, c) -> None`. Windowed reads keep memory
    to a single tile. `encode` receives the possibly-flipped array via `arr`.

    Tiles OVERLAP by one texel on the east/south edges (tile = tpx+1 square):
    adjacent tiles share their border texel, and the engine remaps chunk UVs so
    both sides of a chunk boundary sample the SAME value. Without this, chunks
    disagreed about border heights -> visible cracks and shading seams.

    encode signature: encode(arr, fr, c)
    """
    if flip is None:
        flip = FLIP_WITHIN_TILE
    rows, cols, tpx = grid["rows"], grid["cols"], grid["tile_px"]
    W, H = cols * tpx, rows * tpx
    ds = gdal.Open(str(global_tif))
    band = ds.GetRasterBand(1)
    for fr in range(rows):
        top = band_top(fr, rows, tpx)
        h = min(tpx + 1, H - top)
        for c in range(cols):
            left = c * tpx
            w = min(tpx + 1, W - left)
            arr = band.ReadAsArray(left, top, w, h)
            if w < tpx + 1 or h < tpx + 1:
                # Global east/south edge: duplicate the last row/col.
                arr = np.pad(arr, ((0, tpx + 1 - h), (0, tpx + 1 - w)), mode="edge")
            if flip:
                arr = arr[::-1, :]
            encode(arr, fr, c)
    ds = None


def read_window(global_tif, xoff, yoff, xsize, ysize):
    ds = gdal.Open(str(global_tif))
    arr = ds.GetRasterBand(1).ReadAsArray(xoff, yoff, xsize, ysize)
    ds = None
    return arr


def out_folder(grid):
    p = C.LODS / grid["folder"]
    p.mkdir(parents=True, exist_ok=True)
    return p


def tile_name(grid, fr, c, layer):
    return out_folder(grid) / f"tile_r{fr:02d}_c{c:02d}_{layer}.png"


def calibrate_flip(new_global_tif, layer="water_sdf", grid_key="regional", sample=None):
    """Compare a freshly-built global raster against the EXISTING reference tiles
    to decide FLIP_WITHIN_TILE. Returns (best_flip, score_noflip, score_flip).

    Correlates a handful of tiles that contain coastline (mid-range values) under
    both in-tile orientations and picks the higher-agreement one.
    """
    from PIL import Image
    grid = C.GRIDS[grid_key]
    rows, cols, tpx = grid["rows"], grid["cols"], grid["tile_px"]
    ds = gdal.Open(str(new_global_tif))
    band = ds.GetRasterBand(1)
    folder = C.LODS / grid["folder"]

    if sample is None:
        # a spread of tiles likely to straddle coastlines
        sample = [(2, 3), (3, 7), (4, 10), (5, 12), (2, 8), (5, 5)]

    def corr(a, b):
        a = a.astype(np.float64).ravel(); b = b.astype(np.float64).ravel()
        if a.size != b.size:
            # reference tiles from an older run may differ by the 1-texel
            # overlap (512 vs 513); calibration is informational only.
            m = min(a.size, b.size)
            a, b = a[:m], b[:m]
        a -= a.mean(); b -= b.mean()
        d = np.sqrt((a * a).sum() * (b * b).sum())
        return float((a * b).sum() / d) if d > 1e-9 else 0.0

    s_no = s_fl = 0.0; n = 0
    for (fr, c) in sample:
        ref_path = folder / f"tile_r{fr:02d}_c{c:02d}_{layer}.png"
        if not ref_path.exists():
            continue
        ref = np.asarray(Image.open(ref_path)).astype(np.float64)
        top = band_top(fr, rows, tpx)
        mine = band.ReadAsArray(c * tpx, top, tpx, tpx).astype(np.float64)
        # normalise both to 0..1 for scale-independent comparison
        def norm(x):
            lo, hi = np.percentile(x, 1), np.percentile(x, 99)
            return np.clip((x - lo) / max(hi - lo, 1e-6), 0, 1)
        refn = norm(ref)
        s_no += corr(norm(mine), refn)
        s_fl += corr(norm(mine[::-1, :]), refn)
        n += 1
    ds = None
    if n == 0:
        return FLIP_WITHIN_TILE, 0.0, 0.0
    return (s_fl > s_no), s_no / n, s_fl / n
