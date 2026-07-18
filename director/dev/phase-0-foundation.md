# Phase 0 — Foundation ✅ DONE

Verified 2026-07-14/15.

- ✅ Geodata pipeline (`tools/`): ETOPO heightmap, Köppen biomes, Natural
  Earth water SDF + carved rivers, political map, divisions raster, OSM
  beaches (Cuba, `natural=beach` → splat alpha flag).
- ✅ Quadtree tile streaming L0–L7 (L6–L7 Cuba only), skirted meshes, water
  planes mirroring tile selection, biome fragment shader with per-pixel
  hillshading + anti-tiling.
- ✅ Playable urbanism slice on Cuba (1334×468 grid of 1 km cells): paint
  City/Farm/Road/Port/Erase, 1 Hz growth sim (connected components, farm/port
  support, compact city growth, bridges), division layer seeded from real
  admin-1 boundaries, paintable, one UI swatch per province.
- ✅ Camera: exponential zoom-to-cursor, default start = Havana province.

Slice status detail: `CLAUDE.md` §5. Pipeline detail: `tools/README.md`.

Next: [phase-1-map-quality.md](phase-1-map-quality.md)
