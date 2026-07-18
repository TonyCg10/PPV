"""
Shared constants for the Project Plus Ultra geodata pipeline.

CRITICAL: The biome RGBA encoding below is derived from the ACTUAL shader
decoder in `assets/shaders/terrain_fragment.wgsl` (section 4a), NOT from the
older `resources_plan.md` sketch (which used a different, incompatible 9-colour
scheme). If you change the shader's biome colours, change them here too.

World is full-globe equirectangular (plate carree):
    lon -180..180, lat -90..90, aspect 2:1.
Row convention for tile FILES: r00 = SOUTH (GIS bottom-to-top). This matches the
`file_row = rows - 1 - chunk.row` inversion already present in lod.rs / water.rs.
"""

from pathlib import Path

# --- Repo layout ---------------------------------------------------------------
REPO = Path(__file__).resolve().parent.parent
ASSETS = REPO / "assets"
MAPS = ASSETS / "maps"
LODS = MAPS / "LODs"

# Source geodata (already downloaded, gitignored under assets/maps/)
ETOPO_DIR = MAPS / "ETOPO"
KOPPEN_TIF = MAPS / "Koppen Geiger" / "koppen_geiger_tif" / "1991_2020" / "koppen_geiger_0p00833333.tif"
NE_DIR = MAPS / "Natural Earth"
NE_COUNTRIES = NE_DIR / "ne_10m_admin_0_countries" / "ne_10m_admin_0_countries.shp"
NE_COASTLINE = NE_DIR / "ne_10m_coastline" / "ne_10m_coastline.shp"
NE_RIVERS = NE_DIR / "ne_10m_rivers_lake_centerlines" / "ne_10m_rivers_lake_centerlines.shp"

# Scratch space for large intermediates (never committed)
BUILD = Path("/tmp/claude-1000/-home-toni-CODIGO-PPVRust/912458f2-4405-4e7d-ae27-3f199bb41dbb/scratchpad/geobuild")

# --- World / projection --------------------------------------------------------
LON_MIN, LON_MAX = -180.0, 180.0
LAT_MIN, LAT_MAX = -90.0, 90.0
# Warp target extent as GDAL -te (xmin ymin xmax ymax)
TE = (LON_MIN, LAT_MIN, LON_MAX, LAT_MAX)

# --- LOD tile grids (must match lod.rs / water.rs stream logic) -----------------
# rows x cols, tile pixel size, on-disk folder.
GRIDS = {
    "regional": {"rows": 8,  "cols": 16, "tile_px": 1024, "folder": "tiles_16x8_1024"},
    "micro":    {"rows": 32, "cols": 64, "tile_px": 512,  "folder": "tiles_64x32_512"},
}

def grid_global_size(grid):
    """Full-globe pixel dimensions (w, h) for a grid."""
    return grid["cols"] * grid["tile_px"], grid["rows"] * grid["tile_px"]

# --- Elevation encoding (16-bit height PNG) ------------------------------------
# ETOPO 2022 is Float32 metres. We linearly pack a fixed range into 0..65535 so
# the shader can reconstruct real metres deterministically.
#   pixel16 = clamp((elev - ELEV_MIN) / (ELEV_MAX - ELEV_MIN), 0, 1) * 65535
#   elev_m  = pixel16 / 65535 * (ELEV_MAX - ELEV_MIN) + ELEV_MIN
# Keep these THREE constants in sync with terrain_height.wgsl.
ELEV_MIN = -11000.0   # Challenger Deep ~ -10935 m
ELEV_MAX = 9000.0     # Everest ~ 8849 m, rounded up
ELEV_RANGE = ELEV_MAX - ELEV_MIN
SEA_LEVEL_U16 = int(round((0.0 - ELEV_MIN) / ELEV_RANGE * 65535))  # 36044

# --- Biome IDs (internal, 0..14) ----------------------------------------------
# 0 is reserved for "ocean / nodata" (hidden under water anyway).
OCEAN = 0
# Grow land biomes this many cells into the ocean so the coastal band has a valid
# biome (the water SDF is the real coastline). Prevents the black coastal ring.
BIOME_COAST_GROW = 8
# Above this elevation, land becomes montane (rock) regardless of climate —
# Koppen alone never emits montane. Uses 01's height_global tif.
MONTANE_ELEV_M = 800.0
BIOMES = [
    "rainforest",     # 1
    "tropic_dry",     # 2
    "tropic_conif",   # 3
    "temp_broad",     # 4
    "temp_conif",     # 5
    "taiga",          # 6
    "savanna",        # 7
    "temp_grass",     # 8
    "flooded",        # 9
    "montane",        # 10
    "mediterranean",  # 11
    "desert",         # 12
    "mangroves",      # 13
    "tundra",         # 14
    "glacier",        # 15
]
BIOME_ID = {name: i + 1 for i, name in enumerate(BIOMES)}

# --- Biome -> RGBA (8-bit) EXACTLY as terrain_fragment.wgsl decodes it ----------
# RGB channels are colour-matched (nearest, radius ~0.1) in the shader.
# Alpha channel is special: shader reads tundra = smoothstep(0.3,0.6,a),
# glacier = step(0.95,a). So tundra needs a in [0.6,0.94], glacier a = 1.0,
# and every RGB-coded land biome needs a = 0 so land_weight stays 1.
def _c(r, g, b):  # shader float -> 8-bit
    return (round(r * 255), round(g * 255), round(b * 255))

BIOME_RGBA = {
    "rainforest":    (*_c(0.000, 1.000, 0.000), 0),
    "tropic_dry":    (*_c(0.196, 0.784, 0.000), 0),
    "tropic_conif":  (*_c(0.000, 0.706, 0.392), 0),
    "temp_broad":    (*_c(0.000, 0.588, 0.196), 0),
    "temp_conif":    (*_c(0.000, 0.471, 0.314), 0),
    "taiga":         (*_c(0.000, 0.600, 0.400), 0),
    "savanna":       (*_c(0.498, 0.498, 0.000), 0),
    "temp_grass":    (*_c(0.498, 0.000, 0.498), 0),
    "flooded":       (*_c(0.000, 0.784, 0.588), 0),
    "montane":       (*_c(0.392, 0.392, 0.392), 0),
    "mediterranean": (*_c(0.298, 0.698, 0.000), 0),
    "desert":        (*_c(1.000, 0.000, 0.000), 0),
    "mangroves":     (*_c(0.000, 1.000, 0.784), 0),
    "tundra":        (0, 0, 0, 179),        # a=0.70 -> full tundra weight
    "glacier":       (255, 255, 255, 255),  # a=1.00 -> glacier weight
    "ocean":         (0, 0, 0, 0),          # hidden under water SDF
}

# --- Koppen-Geiger (Beck et al. 2023, 30 classes) -> PPV biome -----------------
# Integer keys are the pixel values in koppen_geiger_*.tif (0 = ocean/nodata).
KOPPEN_TO_BIOME = {
    1:  "rainforest",     # Af  Tropical rainforest
    2:  "rainforest",     # Am  Tropical monsoon
    3:  "savanna",        # Aw  Tropical savannah
    4:  "desert",         # BWh Arid desert hot
    5:  "desert",         # BWk Arid desert cold
    6:  "savanna",        # BSh Arid steppe hot
    7:  "temp_grass",     # BSk Arid steppe cold
    8:  "mediterranean",  # Csa Temperate dry-summer hot
    9:  "mediterranean",  # Csb Temperate dry-summer warm
    10: "mediterranean",  # Csc Temperate dry-summer cold
    11: "temp_broad",     # Cwa Temperate dry-winter hot
    12: "temp_broad",     # Cwb Temperate dry-winter warm
    13: "temp_conif",     # Cwc Temperate dry-winter cold
    14: "temp_broad",     # Cfa Temperate no-dry hot (humid subtropical)
    15: "temp_broad",     # Cfb Temperate no-dry warm (oceanic)
    16: "temp_conif",     # Cfc Temperate no-dry cold
    17: "temp_conif",     # Dsa Cold dry-summer hot
    18: "temp_conif",     # Dsb Cold dry-summer warm
    19: "taiga",          # Dsc Cold dry-summer cold
    20: "taiga",          # Dsd Cold dry-summer very-cold
    21: "temp_broad",     # Dwa Cold dry-winter hot
    22: "temp_conif",     # Dwb Cold dry-winter warm
    23: "taiga",          # Dwc Cold dry-winter cold
    24: "taiga",          # Dwd Cold dry-winter very-cold
    25: "temp_broad",     # Dfa Cold no-dry hot
    26: "temp_conif",     # Dfb Cold no-dry warm
    27: "taiga",          # Dfc Cold no-dry cold (subarctic)
    28: "taiga",          # Dfd Cold no-dry very-cold
    29: "tundra",         # ET  Polar tundra
    30: "glacier",        # EF  Polar frost
}

# Lookup table: koppen value (0..30) -> biome ID (0..15). Index 0 = ocean.
def koppen_to_biome_lut():
    import numpy as np
    lut = np.zeros(256, dtype=np.uint8)
    for kval, biome in KOPPEN_TO_BIOME.items():
        lut[kval] = BIOME_ID[biome]
    return lut

# --- Political map --------------------------------------------------------------
# 8k (not 16k): 16384-wide decodes ~512 MB and takes >10s to load in Bevy,
# leaving the L3 plane blank. 8k loads fast and is plenty for the geo view.
POLITICAL_W, POLITICAL_H = 8192, 4096
POLITICAL_OUT = MAPS / "international_political.png"
# 13 distinct land colours indexed by NE MAPCOLOR13 (1..13). None are blue-
# dominant, so the L3 shader's blue-channel water test never fires on land.
POLITICAL_PALETTE = {
    1:  (196, 106,  92),
    2:  (206, 160,  92),
    3:  (170, 190, 110),
    4:  (120, 180, 120),
    5:  (110, 185, 165),
    6:  (150, 165, 140),
    7:  (210, 180, 130),
    8:  (200, 145, 120),
    9:  (185, 150, 170),
    10: (170, 175, 130),
    11: (215, 200, 140),
    12: (190, 130, 110),
    13: (155, 190, 150),
}
# Ocean background: blue-dominant so the shader flags it as water.
OCEAN_RGB = (20, 60, 120)

# --- Urbanism region + base divisions (must match src/urbanism.rs) --------------
DEG = 111.111  # world units per degree (engine: x = lon * 111.111)
REGION = {"x0": -9500.0, "z0": -2622.0, "cols": 5336, "rows": 1872, "cell": 0.25}
NE_ADMIN1 = NE_DIR / "ne_10m_admin_1_states_provinces" / "ne_10m_admin_1_states_provinces.shp"
DIVISIONS_COUNTRY = "Cuba"
DIVISIONS_BIN = MAPS / "divisions_cuba.bin"   # u16 LE, rows*cols, row 0 = north
DIVISIONS_TXT = MAPS / "divisions_cuba.txt"   # "id<TAB>name" per line
DIVISIONS_GROW = 8  # cells to grow ids over unassigned coast (engine masks to land)

# Region land from OSM (script 08): mainland + islands >= threshold; micro cays
# are deliberately abstracted (paper-map art direction). Used by 07 region
# levels instead of Natural Earth when the file exists.
OSM_LAND = MAPS / "OSM" / "land_cuba.gpkg"
OSM_LAND_LAYER = "land"
REGION_MIN_ISLAND_KM2 = 10.0
# u8 land mask on the urbanism grid (REGION cols x rows, row 0 = north,
# allTouched) — the sim's authoritative land/water, same polygons as render.
OSM_LAND_MASK = MAPS / "land_mask_cuba.bin"

# Real beaches (OSM natural=beach), rasterized into region-tile splat ALPHA as
# BEACH_ALPHA so the shader draws sand only on actually-mapped beaches.
OSM_BEACHES = MAPS / "OSM" / "beaches_cuba.gpkg"
OSM_BEACHES_LAYER = "beaches"
BEACH_ALPHA = 46  # 0.18 — outside tundra (0.3-0.6) and glacier (>0.95) ranges

# --- SDF (water) ---------------------------------------------------------------
# Coastline gradient half-width in pixels of the global raster. The signed
# distance is squashed into 0..1 with 0.5 = coastline.
SDF_MAX_DIST_PX = 24.0

# Rivers: carve Natural Earth river centerlines into the water SDF as narrow
# water channels (value < 0.5 so the water shader renders them). Include all
# 1473 major world rivers (scalerank<=RIVER_MAX_SCALERANK). RIVER_DILATE widens
# the 1px rasterized lines so they're visible.
RIVER_MAX_SCALERANK = 9
RIVER_SDF_VALUE = 0.30
RIVER_DILATE = 1
