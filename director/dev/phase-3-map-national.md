# Phase 3 — The map at national scale

Rendering/streaming upgrades that make the proven loop *feel* like the pitch.
(Close-zoom quality — biome color/blend, mountains, coast resolution — moved
up to [phase-1-map-quality.md](phase-1-map-quality.md).)

- **Raise the textured-terrain altitude ceiling** so whole-Cuba national zoom
  shows real terrain, not the flat political plane (today it flips at ~430
  altitude — `lod.rs` hysteresis).
- **Distance fog / fade** at the edge of loaded chunks (kill the hard dark
  horizon).
- **Quadtree + OSM streaming for the active region**: real roads become the
  logistics graph, real buildings become real estate; procedural detail below
  the ~90 m floor.
- **Zoom-scaled relief exaggeration** — dramatic at national zoom, ~real up
  close (currently constant 5.0).

Next: [phase-4-t0-island-works.md](phase-4-t0-island-works.md)
