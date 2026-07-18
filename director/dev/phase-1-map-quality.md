# Phase 1 — Map quality & performance ▶ CURRENT

Reprioritized 2026-07-15 after playtesting at Varadero/national zoom: the map
IS the pitch, and right now it reads wrong (dry-steppe Cuba, staircase biome
borders, cream mountains, unresolvable Varadero) and runs badly. Each item
below has a **diagnosed root cause** — none of this is vague polish.

## 1. Tropical Cuba, not Mongolia (biome color) — HIGH

**Root cause:** `tools/config.py` maps Köppen class 3 (**Aw — tropical
savanna**, most of Cuba's land) and class 6 (**BSh — hot arid steppe**,
actual Mongolia territory) to the SAME `savanna` biome, and
`src/terrain/generator.rs` gives that slot the dry-tan
`Warm Steppe/Ground037` texture.

**Fix:** separate tropical from arid — give Aw a lush green tropical slot
(new slot or retexture; `Dry Forest Floor/Ground023` = tropic_dry already
exists for the dry-season look, rainforest for Af/Am). Keep BSh on dry
steppe. Regenerate splats (`07_generate_quadtree.py`). Verify: Cuba reads
green from national zoom, PPV_SHOT at Havana.

## 2. De-pixelate biome borders — ✅ SHADER PART DONE (2026-07-15)

Was: 4-tap bilinear = 1-texel staircase. Fixed with world-space noise jitter
on the splat sampling position (2 octaves, ±~2.8 texels) — borders now melt
into organic painted edges (verified at Varadero + close zoom). Remaining
lever if ever needed: higher-res region splat from ESA WorldCover 10 m.

## 3. Mountains with definition, not cream — ✅ DONE (2026-07-15)

Slope is now computed from the heightmap gradient: steep faces blend toward
the rock texture (finally sampled) and specular was cut 0.12→0.03 (the gloss
was half the cream). Verified at Sierra Maestra — rocky faces, green tops.
Same pass also fixed: **rivers punching see-through holes in mountains**
(alpha clip now respects the 300–800 m elevation gate like the height taper),
**beach spots inland** (sand band is now world-km, hugging the waterline),
**fabric look** (photo detail 0.5→0.35 near + paper-map brightness mottle),
and **chunk cracks** (skirt min 1.0→2.5). Extreme-close-zoom geometry is
still soft/terraced — that's heightmap resolution, needs procedural detail
(later, with the OSM/quadtree work).

## 4. Varadero must be playable (coast resolution) — ✅ RENDER SIDE DONE (2026-07-15)

Region L6–L7 water SDF now rasterizes from **OSM island polygons**
(`08_extract_osm_land.py` → `land_cuba.gpkg`): mainland at full fidelity
(the whole Hicacos peninsula curves as one continuous shape, verified
in-game), islands ≥ 10 km² kept, ~1260 micro cays **abstracted by design**
(cartographic generalization — see 05-art-direction). terrain_height.wgsl
gained a `land_floor` so thin OSM land stands above the water plane where
ETOPO missed it.

**Completed 2026-07-15 (part 2):** every SDF source (all quadtree levels +
old grids) now consumes the same OSM land via `osm_land_overwrite` — the
LOD-border cliff walls are gone. The sim grid reads `land_mask_cuba.bin`
(same polygons, allTouched): sim land == visible land, Varadero is
paintable. And the paint layer moved INTO the terrain shader (PaintMaps
textures): zones/divisions are ink on the paper — shaded with the map,
clipped by the coastline, no floating quads, no overflow.

## 5c. Coast resolution & paint latency — ✅ DONE (2026-07-15, round 2)

Dropping the quadtree freed the raster budget: script 09 regenerates the
region on tight Cuba bounds — height/splat 0.25 km/px, water SDF
**0.125 km/px** + light blur. Verified: Varadero renders as a real curved
strip with its lagoon, Santiago de Cuba's bay entrance is OPEN, coastlines
are smooth pen curves. Also fixed paint appearing only after camera moves
(bind-group staleness: paint updates now touch the shared material).

## 5d. One grid + smooth paint — ✅ DONE (2026-07-15, round 3)

Toni's calls, both implemented: (1) **merge the grids** — sim, paint and the
region height raster now share ONE 0.25 km grid (5336×1872); the old fixed
tile grids are pipeline-only artifacts; a coarser war/troops grid can be
layered later. (2) **Smoothness is a render property, not a data property**
— paint cells melt in the shader exactly like biome edges (noise wobble +
premultiplied bilinear + gradient ink borders), so zones read as brush
strokes and divisions as watercolor washes with hand-drawn pen borders.
Varadero is 2–4 cells wide (paintable), camera zooms to 3 km altitude.
Deferred: roads as real polyline strokes (with the trucks milestone);
in-place dirty-cell paint updates if 10M-cell rebuilds ever hitch.

## 5e. Roads are VECTOR STROKES now — ✅ DONE (2026-07-15)

Toni hit the wall predicted earlier: a road painted as cells can never look
like a road (staircase, eats Varadero). Rethought, not patched: dragging the
road tool records a world-space polyline → Chaikin-smoothed → stamped into a
125 m/px distance field → rendered as constant-width ink with screen-space AA
(the coastline trick). Cells under the stroke are marked Zone::Road for SIM
connectivity only. Right-click erases the whole stroke (roads are objects).
Also: division borders became screen-constant thin pens drawn only between
assigned divisions, and slope-rock is elevation-gated + noise-broken (no more
dark staircase on dune spits). Bonus: the stroke paths ARE the future truck
routes — the trucks milestone starts half-built.

## 5b. Chunk seams — ✅ SOLVED BY ARCHITECTURE (2026-07-15)

After repeated seam bugs (cliff walls, floating mountains, striped skirts),
the demo dropped chunked LOD entirely — Toni's call: *"no need of chunks;
render the map in one piece."* `src/terrain/region.rs` renders Cuba as ~18
same-resolution patches (frustum culling only) sampling three region-wide
rasters; borders share texels, so seams are **structurally impossible**.
~1.2M vertices — trivial for target hardware. The quadtree streamer stays
dormant for the future whole-globe scope, where a clipmap-style approach
should replace it. Verified: low-oblique and national views are clean.

## 6. PAPER-MAP DEMO — ✅ SHIPPED (2026-07-15)

"Cuba alone, painted" is in the build: quadtree fades raised to 1300–1500 so
the whole island renders as painted terrain at national zoom; demo tile
filter + shader mask dissolve Florida/Jamaica/Bahamas into open sea; art
pass shipped = ink coastline, atlas form-lines, 3-band gouache sea, matte
water, paper grain, drifting cloud shadows, warm grade. Verified via
PPV_SHOT at national zoom, Varadero, and Sierra Maestra. Next art step:
tilt-shift/DoF post-processing (the diorama camera).

## 5. Performance — HIGH (quick wins DONE, then profile)

- ✅ **`[profile.dev]` added to Cargo.toml** — there was none, so `cargo run`
  shipped an unoptimized debug build of all of Bevy (the #1 cause on good
  hardware). Deps now build at opt-level 3, our code at 1. First rebuild is
  slow; cached after.
- ✅ **Per-frame material re-upload fixed** — `update_water_materials`
  touched every water material every frame, and `update_altitude` wrote the
  zoom resource unconditionally, defeating the terrain gate too. Both now
  fire only when altitude actually changes.
- ⬜ **Profile before optimizing further.** Candidates if still slow: one
  material per tile re-binds ~30 textures each (share material, per-tile
  uniform); fragment shader worst-case taps; mesh building on the main
  thread at 128×128 verts per new tile (hitch on zoom, not FPS).

**Exit criterion:** a PPV_SHOT flyover Havana → Varadero where Cuba reads
tropical, borders look organic, mountains have edges, the peninsula is a
peninsula, and the game holds a smooth framerate while panning.

Next: [phase-2-fun-loop.md](phase-2-fun-loop.md)
