#!/usr/bin/env python3
"""
10 - Start state for ONE division (Matanzas first).

Implements director/07-convertible-space.md: a division is BORN PARTITIONED.
From the OSM extract (clipped to the division via divisions_cuba.bin):

  - Ciudad areas   landuse=residential, connected components >= MIN_CITY_CELLS,
                   named by the nearest place=city/town/village point
  - Puerto areas   harbour polygons/points on the coast
  - Recursos       subtypes from data: bosque (landuse=forest / natural=wood),
                   humedal (natural=wetland) — components >= MIN_PATCH_CELLS
  - Recursos       the RESERVOIR: every remaining land cell, split by a
                   geodesic VORONOI (multi-source BFS) around town seeds
                   ("Campo de <town>") — exploitable, empty for now
  - deposits       quarry centroids as data anchors (cantera), NOT areas
  - roads/rail     classed polylines in world km (motorway=0 trunk=1
                   primary=2 secondary=3 rail=4), division bbox + margin

Outputs (assets/maps/startstate/):
  matanzas_areas.bin     u16 LE row-major on the REGION grid (0 = none)
  matanzas_areas.txt     id<TAB>kind<TAB>subtype<TAB>developed<TAB>name
  matanzas_roads.txt     class;x,z;x,z;...   (one polyline per line)
  matanzas_deposits.txt  kind<TAB>x<TAB>z

Run:  python3 tools/10_extract_startstate.py
"""
from collections import deque
from pathlib import Path

import numpy as np
from osgeo import gdal, ogr

import config as C

gdal.UseExceptions()
ogr.UseExceptions()

DIVISION_ID = 11  # Matanzas (divisions_cuba.txt)
SLUG = "matanzas"

PBF = C.MAPS / "OSM" / "cuba-latest.osm.pbf"
OUT_DIR = C.MAPS / "startstate"

R = C.REGION
COLS, ROWS, CELL = R["cols"], R["rows"], R["cell"]
X0, Z0 = R["x0"], R["z0"]
DEG = C.DEG
# REGION grid in lon/lat (row 0 = north).
LON0, LAT0 = X0 / DEG, -Z0 / DEG
CELL_DEG = CELL / DEG

MIN_CITY_CELLS = 24    # 1.5 km2 — village specks join the campo (their town names live on as Voronoi seeds)
MIN_PATCH_CELLS = 32   # 2 km2 — forest/wetland patches below this are noise
ROAD_MARGIN_DEG = 0.05


def world(lon, lat):
    return lon * DEG, -lat * DEG


def rasterize_sql(sql, all_touched=True):
    """Rasterize an OSM SQL selection onto the REGION grid (uint8 0/1)."""
    ds = gdal.GetDriverByName("MEM").Create("", COLS, ROWS, 1, gdal.GDT_Byte)
    ds.SetGeoTransform((LON0, CELL_DEG, 0, LAT0, 0, -CELL_DEG))
    gdal.Rasterize(
        ds,
        str(PBF),
        options=gdal.RasterizeOptions(
            burnValues=[1], SQLStatement=sql, allTouched=all_touched
        ),
    )
    return ds.GetRasterBand(1).ReadAsArray().astype(bool)


def components(mask, min_cells):
    """4-connected component labels >= min_cells. Returns list of index arrays."""
    lab = np.zeros(mask.shape, dtype=np.int32)
    out = []
    nxt = 0
    idx = np.argwhere(mask)
    for r0, c0 in idx:
        if lab[r0, c0]:
            continue
        nxt += 1
        lab[r0, c0] = nxt
        q = deque([(r0, c0)])
        cells = [(r0, c0)]
        while q:
            r, c = q.popleft()
            for dr, dc in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                nr, nc = r + dr, c + dc
                if 0 <= nr < ROWS and 0 <= nc < COLS and mask[nr, nc] and not lab[nr, nc]:
                    lab[nr, nc] = nxt
                    q.append((nr, nc))
                    cells.append((nr, nc))
        if len(cells) >= min_cells:
            out.append(np.array(cells))
    return out


def close1(mask):
    """Morphological close, radius 1 (heals 1-cell speckle gaps)."""
    d = mask.copy()
    d[1:, :] |= mask[:-1, :]
    d[:-1, :] |= mask[1:, :]
    d[:, 1:] |= mask[:, :-1]
    d[:, :-1] |= mask[:, 1:]
    e = d.copy()
    e[1:, :] &= d[:-1, :]
    e[:-1, :] &= d[1:, :]
    e[:, 1:] &= d[:, :-1]
    e[:, :-1] &= d[:, 1:]
    return e


def load_places(src, bbox):
    """place points inside bbox -> [(name, rank, cell_r, cell_c)]."""
    out = []
    lay = src.ExecuteSQL(
        "SELECT name, place FROM points WHERE place IN ('city','town','village')"
    )
    lay.SetSpatialFilterRect(*bbox)
    for f in lay:
        g = f.GetGeometryRef()
        name = f.GetField("name") or "?"
        rank = {"city": 0, "town": 1, "village": 2}[f.GetField("place")]
        c = int((g.GetX() - LON0) / CELL_DEG)
        r = int((LAT0 - g.GetY()) / CELL_DEG)
        if 0 <= r < ROWS and 0 <= c < COLS:
            out.append((name, rank, r, c))
    src.ReleaseResultSet(lay)
    return out


def nearest_place(places, cells, max_rank=2):
    """Name a component by its closest place point (prefer city > town)."""
    cy, cx = cells.mean(axis=0)
    best, best_d = None, 1e18
    for name, rank, r, c in places:
        if rank > max_rank:
            continue
        d = (r - cy) ** 2 + (c - cx) ** 2 + rank * 400.0  # mild rank bias
        if d < best_d:
            best, best_d = name, d
    return best or "?"


def main():
    OUT_DIR.mkdir(exist_ok=True)
    div = np.fromfile(C.DIVISIONS_BIN, dtype="<u2").reshape(ROWS, COLS)
    land = np.fromfile(C.OSM_LAND_MASK, dtype=np.uint8).reshape(ROWS, COLS) > 0
    dmask = (div == DIVISION_ID) & land
    print(f"[10] {SLUG}: {dmask.sum()} celdas de tierra en la división")
    rr, cc = np.where(dmask)
    bbox = (
        LON0 + (cc.min() - 4) * CELL_DEG,
        LAT0 - (rr.max() + 4) * CELL_DEG,
        LON0 + (cc.max() + 4) * CELL_DEG,
        LAT0 - (rr.min() - 4) * CELL_DEG,
    )

    src = ogr.Open(str(PBF))
    places = load_places(src, bbox)
    print(f"[10] {len(places)} lugares con nombre")

    areas = np.zeros((ROWS, COLS), dtype=np.uint16)
    defs = []  # (kind, subtype, developed, name)

    def new_area(kind, subtype, developed, name, cells):
        defs.append((kind, subtype, developed, name))
        aid = len(defs)
        areas[cells[:, 0], cells[:, 1]] = aid
        return aid

    # --- Puerto (first: wins overlaps with residential) ------------------------
    port = rasterize_sql(
        "SELECT osm_id FROM multipolygons WHERE landuse IN ('harbour','port') "
        "OR other_tags LIKE '%\"harbour\"%'"
    )
    lay = src.ExecuteSQL(
        "SELECT osm_id FROM points WHERE other_tags LIKE '%\"harbour\"%'"
    )
    lay.SetSpatialFilterRect(*bbox)
    for f in lay:
        g = f.GetGeometryRef()
        c = int((g.GetX() - LON0) / CELL_DEG)
        r = int((LAT0 - g.GetY()) / CELL_DEG)
        port[max(0, r - 1) : r + 2, max(0, c - 1) : c + 2] = True
    src.ReleaseResultSet(lay)
    port &= dmask
    for cells in components(port, 2):
        name = "Puerto de " + nearest_place(places, cells, max_rank=1)
        new_area("puerto", "", 1, name, cells)

    # --- Ciudad ----------------------------------------------------------------
    resi = rasterize_sql(
        "SELECT osm_id FROM multipolygons WHERE landuse='residential'"
    )
    resi = close1(resi) & dmask & (areas == 0)
    city_comps = components(resi, MIN_CITY_CELLS)
    city_comps.sort(key=len, reverse=True)
    for cells in city_comps:
        new_area("ciudad", "", 1, nearest_place(places, cells), cells)

    # --- Recursos: bosque / humedal ---------------------------------------------
    for sql, subtype, label in [
        (
            "SELECT osm_id FROM multipolygons WHERE landuse='forest' OR \"natural\"='wood'",
            "bosque",
            "Bosque de ",
        ),
        (
            "SELECT osm_id FROM multipolygons WHERE \"natural\"='wetland'",
            "humedal",
            "Humedal de ",
        ),
    ]:
        m = close1(rasterize_sql(sql)) & dmask & (areas == 0)
        for cells in components(m, MIN_PATCH_CELLS):
            name = label + nearest_place(places, cells)
            new_area("recursos", subtype, 0, name, cells)

    # --- Recursos reservoir: geodesic Voronoi around towns ----------------------
    reservoir = dmask & (areas == 0)
    seeds = [
        (name, r, c)
        for name, rank, r, c in places
        if rank <= 2 and dmask[r, c]
    ]
    if not seeds:
        seeds = [("Campo", rr[0], cc[0])]
    seed_ids = {}
    owner = np.zeros((ROWS, COLS), dtype=np.int32)
    q = deque()
    for name, r, c in seeds:
        sid = seed_ids.setdefault((name, r, c), len(seed_ids) + 1)
        if reservoir[r, c] and not owner[r, c]:
            owner[r, c] = sid
            q.append((r, c))
    # Seeds inside cities etc. still claim reservoir: start from nearest
    # reservoir ring around each unplaced seed.
    for (name, r, c), sid in seed_ids.items():
        if owner[r, c]:
            continue
        for rad in range(1, 200):
            done = False
            for dr in range(-rad, rad + 1):
                for dc in range(-rad, rad + 1):
                    if max(abs(dr), abs(dc)) != rad:
                        continue
                    nr, nc = r + dr, c + dc
                    if 0 <= nr < ROWS and 0 <= nc < COLS and reservoir[nr, nc] and not owner[nr, nc]:
                        owner[nr, nc] = sid
                        q.append((nr, nc))
                        done = True
                        break
                if done:
                    break
            if done:
                break
    while q:
        r, c = q.popleft()
        o = owner[r, c]
        for dr, dc in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            nr, nc = r + dr, c + dc
            if 0 <= nr < ROWS and 0 <= nc < COLS and reservoir[nr, nc] and not owner[nr, nc]:
                owner[nr, nc] = o
                q.append((nr, nc))
    sid_to_aid = {}
    names_by_sid = {sid: name for (name, _, _), sid in seed_ids.items()}
    for sid in sorted(names_by_sid):
        cells = np.argwhere(owner == sid)
        if len(cells) == 0:
            continue
        aid = new_area("recursos", "campo", 0, "Campo de " + names_by_sid[sid], cells)
        sid_to_aid[sid] = aid
    # Orphan reservoir cells (unreached pockets) join area 0 -> engine treats
    # as unassigned; count them for honesty.
    orphans = int((reservoir & (owner == 0)).sum())

    # --- Anti border-gore: absorb tiny RECURSOS fragments -------------------------
    # Connected Recursos fragments smaller than ABSORB_CELLS merge into the
    # dominant neighbouring area (micro forest islands, Voronoi slivers,
    # speck enclaves). Ciudad/Puerto keep their small real footprints —
    # ports are legitimately a few cells. Then drop defs left empty.
    ABSORB_CELLS = 64  # 4 km2
    visited = np.zeros((ROWS, COLS), dtype=bool)
    for r0_, c0_ in np.argwhere(areas > 0):
        if visited[r0_, c0_]:
            continue
        aid = areas[r0_, c0_]
        q = deque([(r0_, c0_)])
        visited[r0_, c0_] = True
        frag = [(r0_, c0_)]
        border_votes = {}
        while q:
            r, c = q.popleft()
            for dr, dc in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                nr, nc = r + dr, c + dc
                if not (0 <= nr < ROWS and 0 <= nc < COLS):
                    continue
                v = areas[nr, nc]
                if v == aid:
                    if not visited[nr, nc]:
                        visited[nr, nc] = True
                        q.append((nr, nc))
                        frag.append((nr, nc))
                elif v != 0:
                    border_votes[v] = border_votes.get(v, 0) + 1
        if (
            len(frag) < ABSORB_CELLS
            and border_votes
            and defs[aid - 1][0] == "recursos"
        ):
            winner = max(border_votes, key=border_votes.get)
            for r, c in frag:
                areas[r, c] = winner
    # Renumber: drop empty defs, keep ids dense.
    used = sorted(set(areas[areas > 0].ravel().tolist()))
    remap = {old: new + 1 for new, old in enumerate(used)}
    lut = np.zeros(len(defs) + 1, dtype=np.uint16)
    for old, new in remap.items():
        lut[old] = new
    areas = lut[areas]
    defs = [defs[old - 1] for old in used]
    print(f"[10] Anti border-gore: {len(remap)} áreas tras absorber fragmentos <{ABSORB_CELLS} celdas")

    # --- Deposits (data anchors) + REAL quarry footprints -------------------------
    # Points feed the develop rule (deposit inside area?); the rasterized
    # polygon mask (with 2-cell halo) feeds the CANTERA suitability channel,
    # so the glow marks the real place, not an abstract circle.
    dep_lines = []
    lay = src.ExecuteSQL("SELECT osm_id FROM multipolygons WHERE landuse='quarry'")
    lay.SetSpatialFilterRect(*bbox)
    for f in lay:
        g = f.GetGeometryRef().Centroid()
        c = int((g.GetX() - LON0) / CELL_DEG)
        r = int((LAT0 - g.GetY()) / CELL_DEG)
        if 0 <= r < ROWS and 0 <= c < COLS and dmask[r, c]:
            x, z = world(g.GetX(), g.GetY())
            dep_lines.append(f"cantera\t{x:.2f}\t{z:.2f}")
    src.ReleaseResultSet(lay)
    quarry = rasterize_sql(
        "SELECT osm_id FROM multipolygons WHERE landuse='quarry'"
    ) & dmask
    for _ in range(2):  # ~0.5 km halo so small pits are visible/paintable
        d = quarry.copy()
        d[1:, :] |= quarry[:-1, :]
        d[:-1, :] |= quarry[1:, :]
        d[:, 1:] |= quarry[:, :-1]
        d[:, :-1] |= quarry[:, 1:]
        quarry = d & dmask
    (quarry.astype(np.uint8) * 255).tofile(OUT_DIR / f"{SLUG}_canteras.bin")

    # --- Roads + rail -------------------------------------------------------------
    road_lines = []
    classes = {"motorway": 0, "trunk": 1, "primary": 2, "secondary": 3}
    lay = src.ExecuteSQL(
        "SELECT highway FROM lines WHERE highway IN "
        "('motorway','trunk','primary','secondary')"
    )
    lay.SetSpatialFilterRect(
        bbox[0] - ROAD_MARGIN_DEG, bbox[1] - ROAD_MARGIN_DEG,
        bbox[2] + ROAD_MARGIN_DEG, bbox[3] + ROAD_MARGIN_DEG,
    )
    def emit(geom, cls):
        g = geom.SimplifyPreserveTopology(0.002)  # ~200 m
        gs = [g.GetGeometryRef(i) for i in range(g.GetGeometryCount())] or [g]
        for part in gs:
            pts = [world(part.GetX(i), part.GetY(i)) for i in range(part.GetPointCount())]
            if len(pts) >= 2:
                road_lines.append(
                    f"{cls};" + ";".join(f"{x:.2f},{z:.2f}" for x, z in pts)
                )
    for f in lay:
        emit(f.GetGeometryRef(), classes[f.GetField("highway")])
    src.ReleaseResultSet(lay)
    lay = src.ExecuteSQL("SELECT osm_id FROM lines WHERE railway='rail'")
    lay.SetSpatialFilterRect(
        bbox[0] - ROAD_MARGIN_DEG, bbox[1] - ROAD_MARGIN_DEG,
        bbox[2] + ROAD_MARGIN_DEG, bbox[3] + ROAD_MARGIN_DEG,
    )
    for f in lay:
        emit(f.GetGeometryRef(), 4)
    src.ReleaseResultSet(lay)

    # --- Write --------------------------------------------------------------------
    areas.astype("<u2").tofile(OUT_DIR / f"{SLUG}_areas.bin")
    with open(OUT_DIR / f"{SLUG}_areas.txt", "w") as fh:
        fh.write(f"# division {DIVISION_ID}\n")
        for i, (kind, subtype, dev, name) in enumerate(defs):
            fh.write(f"{i + 1}\t{kind}\t{subtype}\t{dev}\t{name}\n")
    (OUT_DIR / f"{SLUG}_roads.txt").write_text("\n".join(road_lines) + "\n")
    (OUT_DIR / f"{SLUG}_deposits.txt").write_text("\n".join(dep_lines) + "\n")

    kinds = {}
    for kind, subtype, _, _ in defs:
        kinds[kind + (":" + subtype if subtype else "")] = (
            kinds.get(kind + (":" + subtype if subtype else ""), 0) + 1
        )
    print(f"[10] {len(defs)} áreas: {kinds}")
    print(f"[10] {len(road_lines)} polilíneas (carretera+rail), "
          f"{len(dep_lines)} canteras, {orphans} celdas huérfanas")
    print(f"[10] -> {OUT_DIR}/{SLUG}_*.{{bin,txt}}")


if __name__ == "__main__":
    main()
