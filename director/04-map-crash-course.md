# 04 — Map crash course (game dev from zero, using OUR code)

Written for a SaaS full-stack engineer with no game-dev background. Every
concept below exists in this repo; file references point at the real thing.
Read top to bottom once — later sections build on earlier ones.

---

## 1. The mental model shift: request/response → frame loop

A web app sleeps until a request arrives, computes, responds, sleeps again.
A game **redraws the entire screen from scratch ~60 times per second**,
forever. Each redraw is a *frame*, and everything — camera movement, the
1 Hz city sim, deciding which map tiles to show — happens inside that loop.

Bevy (our engine) structures this with **ECS — Entity Component System**.
Think of it as an in-memory relational database:

- **Entity** = a row ID. Nothing more.
- **Component** = a column value attached to a row (`Transform` = position,
  `Mesh3d` = shape, our `TileMeta` = which map tile this is).
- **System** = a query + handler that runs **every frame** (or on a timer):
  "for every entity that has a WaterMaterial, update its camera_altitude
  uniform" — that's literally `update_water_materials` in
  `src/terrain/water.rs`.

So a Bevy "plugin" (e.g. `TerrainPlugin` in `src/terrain/mod.rs`) is just a
module that registers some tables and some per-frame queries. Coming from
SaaS: it's cron jobs at 60 Hz over an in-memory DB.

## 2. Why the world is made of triangles (meshes)

GPUs draw exactly one thing: **triangles**. Everything you've ever seen in a
3D game is triangles with images stretched over them.

A **mesh** is a list of 3D points (**vertices**) plus a list of which triples
form triangles. Our terrain is the simplest possible mesh: a flat grid, like
graph paper — 192×192 squares, each split into 2 triangles (`lod.rs` builds
these). Flat grid… so where do mountains come from? →

## 3. Shaders: code that runs on the GPU

A **shader** is a small program the GPU runs massively in parallel. Two kinds
matter to us, and they map exactly to our two `.wgsl` files:

- **Vertex shader** — runs once *per vertex* (per grid point). It can move
  the point. `assets/shaders/terrain_height.wgsl` reads the elevation image
  and pushes each grid point UP by `elevation × 5.0`. That's it — that's the
  whole trick. Flat graph paper + "raise each point to its real height" =
  Cuba in 3D. The ×5 (`RELIEF_EXAGGERATION`) exists because real Earth is
  shockingly flat at map scale — undramatized, Cuba looks like a pancake.

- **Fragment shader** — runs once *per screen pixel* covered by a triangle.
  It decides the pixel's color. `assets/shaders/terrain_fragment.wgsl` asks
  "what biome is here?" and paints grass/sand/rock accordingly.

Functional-programming analogy: the vertex shader is `map()` over grid
points, the fragment shader is `map()` over pixels. No loops touching
neighbors, no shared state — that's what makes GPUs fast, and also why some
things that sound trivial (blur, "look at the pixel next door") are awkward.

**Textures are not always pictures.** A texture is just a 2D array the GPU
can read fast. We use them as *data*: the heightmap (each pixel = elevation
number), the splatmap (each pixel = biome ID), the water SDF (each pixel =
distance to coastline). Only the ambientCG grass/sand/rock images are
"pictures" in the normal sense.

## 4. Why you can't just load the whole Earth

Do the SaaS-style capacity math. Earth at 90 m per sample is roughly
440,000 × 220,000 samples ≈ **10¹¹ values** — hundreds of GB before you add
color. Your GPU has ~16 GB and a frame budget of 16 milliseconds. Loading
"the map" as one asset is physically impossible.

Every map product ever — Google Maps included — solves it the same way:
**cut the world into tiles, and only load the tiles the camera can see, at
the detail the camera can appreciate.** A mountain 500 km away covers 3
pixels on screen; giving it 100 MB of geometry is pure waste.

That principle is called **LOD — Level of Detail**: near things detailed,
far things coarse. Web analogy: responsive images (`srcset`) — same picture,
resolution chosen by how big it'll actually display.

> **2026-07-15 update:** for the Cuba demo the game switched to a
> **single-piece region renderer** (`src/terrain/region.rs`): one continuous
> mesh (split only for camera culling) sampling region-wide textures — at
> country scale a modern GPU doesn't need tiles, and no tiles means no seams.
> The quadtree below still matters: it returns the day the map is the globe.

## 5. The quadtree: LOD with a data structure you already know

How do you organize "tiles at multiple detail levels"? Recursively:

- **Level 0**: the whole world is 1 tile.
- Split it into 4 quadrants → 4 tiles at **level 1**, each covering ¼ the
  area with the same pixel count — so 2× the detail per km.
- Split each again → level 2… and so on. Every split = 4 children = double
  resolution. That tree-of-fours is a **quadtree**.

You already use one daily: Google Maps zoom levels ARE quadtree levels; the
z/x/y in its tile URLs are (level, column, row). Our version is
`assets/maps/quad/L0..L7` + `quad_manifest.txt`, generated by
`tools/07_generate_quadtree.py`. L0–L5 exist globally; L6–L7 only for Cuba —
which is precisely the "detail where it matters" budget decision.

Each frame, `stream_quad_tiles` in `src/terrain/lod.rs` walks the tree from
the root: *"is the camera close to this tile relative to its size?"*
(`dist < size × 1.4`). Close → recurse into its 4 children (more detail).
Far → stop, render the tile at this level. The result is naturally a ring
pattern: tiny detailed tiles under the camera, huge coarse tiles at the
horizon. It's a spatial index + a CDN cache policy in one structure.

Two real-world consequences you'll hit in our code:

- **Refinement needs all 4 children.** The engine only swaps a parent for
  its children if all 4 exist on disk. That's why the pipeline aligns L6–L7
  tile ranges to complete parents — one missing sibling stalls detail for
  the whole quadrant.
- **~600 altitude cutoff.** Above that camera height we don't stream 3D
  tiles at all and show the flat political-map plane instead
  (`generator.rs` L3 plane). Raising that ceiling is a roadmap item
  (phase-2), and now you know what it actually means: let the tree walk
  terminate at coarser levels instead of switching to a picture.

## 6. Seams and skirts: the tax on cutting the world up

Two adjacent tiles at *different* LOD levels don't share vertices — the
detailed one bends where the coarse one goes straight, leaving a pixel-wide
crack of void (a **T-junction**). Classic fix, and ours: every tile mesh gets
a **skirt** — its edges extrude slightly downward, like a tablecloth hanging
off a table, hiding any gap behind it. Cheap, invisible, done (`lod.rs`).

Same family of problem: two tiles sampling the same border must read the
*same* texel or a colored seam appears. Our tiles are 513/1025 px (one texel
of overlap with the neighbor) for exactly this reason. Regenerate tiles
without overlap → blue seam lines return (see CLAUDE.md §4).

## 7. The splatmap: painting biomes by data

We can't ship a photo of Earth (storage, and it looks awful up close —
Google's satellite view is blurry mush at street level). Instead:

- The **splatmap** is a low-res data texture where each pixel encodes "this
  square km is rainforest / desert / taiga…" (14 biomes in RGB + flags in
  alpha, e.g. the OSM beach flag). Generated from real climate data
  (Köppen-Geiger) by the pipeline.
- The fragment shader decodes it and paints each screen pixel with a
  **tileable close-up texture** for that biome (the ambientCG sets in
  `assets/textures/`).

So: crisp grass blades at street level from a 2 KB-per-tile biome map.
Data + procedural detail instead of stored pixels — this trade (tiny data,
shader does the work) is *the* recurring pattern in map rendering.

Gotcha worth understanding once (CLAUDE.md §6 records the scar): the GPU's
default "blur between pixels" sampling (bilinear) is poison for *data*
textures — blending biome ID 3 with biome ID 7 gives ID 5, a different biome,
not a mix. Data textures are sampled NEAREST (exact pixel), and smoothing is
done manually *after* decoding.

## 8. The water SDF: distance instead of a yes/no mask

A naive water map ("pixel = land or sea") gives staircase coastlines.
Instead each pixel stores **how far it is from the coastline** — negative
seaward, 0.5 at the exact coast, positive inland. That's a **Signed Distance
Field (SDF)**.

Why distance beats yes/no: thresholds and gradients become free. "Shallow
water tint near shore" = `distance in [0.4, 0.5]`. "Flat beach strip" =
`[0.50, 0.53]`. Smooth anti-aliased coastline = interpolate across the 0.5
boundary. Rivers are *carved into* this field by the pipeline (a river is
just a thin channel of "negative distance" inland). Files:
`tools/04_generate_water_sdf.py`, consumed by all three shaders.

The actual water surface is dumb on purpose: flat blue planes at y = -0.02
(`src/terrain/water.rs`) that mirror the terrain tile layout. Terrain dips
below the plane → looks like sea. The SDF does all the visual finesse.

## 9. Render map vs. sim grid — two worlds, deliberately

The pretty 3D terrain (quadtree, shaders) and the *game* (urbanism grid in
`src/urbanism.rs`) are **separate representations of the same geography**:

- Render side: meshes + textures, resolution varies with camera, exists only
  to be looked at.
- Sim side: a plain 1334×468 Rust array, 1 cell = 1 km of Cuba, fixed
  resolution, exists to run game rules (city growth, roads, ports).

They only agree because both were generated from the same source data, and
the sim grid reads the render tiles' height/water at build time. Keeping sim
separate from render is a core game-architecture pattern — the sim must be
cheap, deterministic, and identical regardless of where the camera looks
(same instinct as keeping business logic out of your React components).

That's also why the overlay quads (painted cells) have their own gotchas
(CLAUDE.md §6): they're sim-world objects that must be *drawn onto* a
render-world surface whose vertices only exist every ~10 units.

## 10. Coordinates, so you never get lost

- World units ≈ km: `x = lon × 111.11`, `z = −lat × 111.11`. North = −Z.
  (111.11 km ≈ 1 degree of latitude on Earth.)
- `y` = up (altitude). Camera at y ≈ 600 → country view; y ≈ 35 → beach.
- Row conventions bite: tiles are north-up internally, but files on disk are
  named south-first (`tile_r00` = southernmost). When something renders
  upside-down, it's ALWAYS this.

## Glossary (one-liners)

| Term | Meaning |
|---|---|
| Frame | One full redraw of the screen (~60/s) |
| ECS | Entities (rows) + Components (columns) + Systems (per-frame queries) |
| Mesh | Triangle list; our terrain = subdivided flat grid |
| Vertex / fragment shader | GPU fn per grid-point (moves it) / per pixel (colors it) |
| Uniform | A parameter passed from CPU code into a shader (e.g. camera altitude) |
| Texture | 2D array on the GPU — picture OR data |
| Heightmap | Data texture: pixel = elevation |
| Splatmap | Data texture: pixel = biome ID + flags |
| SDF | Data texture: pixel = signed distance to a shape (our coastline) |
| LOD | Less detail for far things |
| Quadtree | Recursive 4-way tile split; LOD as a tree (Google Maps zoom levels) |
| Skirt | Downward edge flap on a tile mesh hiding cracks between LOD levels |
| T-junction | The crack a skirt hides |
| Streaming | Loading/unloading tiles at runtime as the camera moves |
| NEAREST vs bilinear | Exact-pixel vs blurred sampling; data textures need NEAREST |
