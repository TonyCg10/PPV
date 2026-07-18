# 05 — Art direction: the painted paper map

> **RE-OPENED 2026-07-18** — this was a first draft frozen without
> iteration, not a settled direction. The live argument is in
> `discussion/2026-07-18-art-direction-reopened.md` (color as frame,
> ink as tool-state, pale luminous stage). Treat "settled" claims below
> as draft until that discussion concludes and rewrites this file.

Brief set by Toni, 2026-07-15. Iterated visually in the **Design Lab
artifact** (paper-map style explorer):
https://claude.ai/code/artifact/85989fbd-082d-4f32-a567-dde58e54019b

## The vision

- You are an actual **head of state** — Paradox-family fantasy, PPV mechanics.
- The map is the novel core, so the map IS the art budget: **realistic
  shapes** (real geodata — coasts, ridges, rivers), **stylized material** —
  a painted paper map. Grass, beach, forest read as paper colors, and
  painting (zones, divisions) is the core verb, so the world itself should
  look paintable.
- **Not** low-poly, **not** pixel art, and **not 2.5D** (clarified
  2026-07-15): the world stays **fully 3D** — freely pannable camera, terrain
  in relief, cities that visibly grow vertically as 3D volumes. What we take
  from Octopath Traveler is only the *feel*: painterly surfaces +
  depth-of-field/tilt-shift post so the country reads like a living diorama.
  One phrase: **painted-paper material + diorama camera, on a real 3D world.**
- Strategic bonus: stylization is *cheaper* than realism (shader tricks over
  asset work) and hides data-resolution artifacts that realism exposes.

## Ingredient list (explorer → engine mapping)

| Ingredient | Engine cost | Status |
|---|---|---|
| **Procedural gouache ground (NO photo textures)** | palette consts in shader | ✅ shipped 2026-07-15 — killed the "repeating cloth" look at the root; ambientCG sets retired |
| **Imhof hypsometric tint + aerial haze** | fragment shader | ✅ shipped 2026-07-15 |
| Watercolor wash (mottle) | fragment shader | ✅ shipped 2026-07-15 |
| Soft matte relief shade (no gloss) | fragment shader | ✅ shipped 2026-07-15 |
| Organic melted biome edges | fragment shader | ✅ shipped 2026-07-15 |
| Paper grain overlay | fragment shader, easy | ✅ shipped 2026-07-15 |
| Ink coastline stroke | we HAVE the SDF — easy | ✅ shipped 2026-07-15 |
| Atlas form-lines offshore | SDF bands, easy | ✅ shipped 2026-07-15 |
| Gouache sea (3 pigment bands, matte) | water shader | ✅ shipped 2026-07-15 |
| Cloud shadows drifting over land | fragment shader | ✅ shipped 2026-07-15 |
| Warm chart-table grade | fragment shader | ✅ shipped 2026-07-15 |
| Hachure relief strokes | slope + stripe field, medium | pending decision |
| Forest patches as painted blobs | splat data, easy | pending decision |
| Tilt-shift / DoF diorama | Bevy post-process | ✅ shipped 2026-07-15 — bokeh DoF, focus follows the ground, aperture opens with altitude (tune in camera.rs `update_dof`); PPV_DOF=0 disables |
| Mood shader (serena ↔ guerra) | uniform + grade | ✅ shipped 2026-07-15 (PPV_MOOD preview) |
| Vignette | post-process, easy | pending decision |
| Palette: gouache vivo vs pergamino | tint constants | gouache shipped as default |

## THE DIRECTION — settled 2026-07-15: "Tiny Glade × paper chart"

Toni's exact words: *"tiny glade with paper texture… more or less cute and
most important CALM."* The game is mostly peaceful nation-building, so the
base look is the **serene chart**: Tiny Glade's touchable diorama softness
(warm low sun, gentle contrast, no gloss, soft AO/DoF) laid over a paper
map (grain, ink coast, washes) — the head of state at the chart table on a
good day.

**Mood is a shader state, not a fixed look.** Cozy during war feels wrong,
so the shader carries a `mood` uniform (0 = calm → 1 = conflict):

- **Carta serena (mood 0, default):** everything above — warmth, low
  contrast, pastel-leaning washes.
- **Carta en guerra (mood → 1):** the chart drains — desaturated, steel-cool
  cast, darker, harder light. Later refinements: war-zone pen hatching,
  division ink turning red at contested borders, aged/stained paper in
  ravaged provinces. Trigger comes from game state (war, revolts), and can
  eventually be a per-area mask (the front looks troubled; the peaceful west
  stays serene) — same mask tech as everything else.
- Debug preview today: `PPV_MOOD=0..1` env var.

## Visual north star (in words — the target the explorer can't render)

*You're a head of state leaning over a living chart table — the country is a
hand-painted map that turned out to be real.*

- **National zoom:** sea as three pigment washes (ink abyss / teal shelf /
  turquoise shore) split by a fine white pen stroke + ghost form-lines; land
  as multiple greens with melted paint edges; magenta hand-inked division
  borders; visible paper grain in empty sea; tilt-shift softness at frame
  edges.
- **Province zoom:** matte hills with warm sun and violet shadows; roads as
  ink lines with truck "beads"; farms as combed gouache squares; cities as
  3D white/terracotta volumes rising from the paper, placed like board
  pieces.
- **Varadero:** one confident 20 km brushstroke of pale gold between two
  blues, hotels as white brush-dab towers — the postcard shot.
- **Mountains:** proud exaggerated paper-relief, dry-brush rock on steep
  faces, drifting cloud shadows (scrolled noise), teal ink rivers.
- **The hand:** division paint sweeps a wash that "dries" into ink; roads
  draw behind the cursor; unexplored territory = blank paper with pencil
  hatching (steal: Civ VI).
- **The light:** Octopath's real secret is the post stack — DoF, gentle
  bloom, warm grade, vignette. Bevy has all four.

References (non-pixel): Octopath 2 (post stack), Civ VI (sketch fog,
readability), Dorfromantik (diorama serenity), Total War campaign maps
(strategic-map-is-the-world), Northgard (zone readability).

The beauty = **real 3D relief + matte painterly material + diorama post** —
the explorer only tests composition; it cannot show lighting, DoF, or relief.

## Reference board (web research, 2026-07-15)

What to steal from each — mapped to what our shader/engine can actually do:

| Reference | What it is | Steal this | Engine cost |
|---|---|---|---|
| **Total War: Shogun 2** campaign map ([ArtStation](https://www.artstation.com/artwork/XBVPY0)) | Country as a period painting on a table | The "map is an artifact of the state" fantasy; **world edge fades into the chart's paper margin** (fixes our water-plane-edge issue elegantly); seasonal tints | shader + palette |
| **Civilization VI** fog of war ([lexdev case study](https://lexdev.net/tutorials/case_studies/civilization_fogofwar.html)) | Unexplored = blank parchment; explored = pen-and-ink map style | Knowledge mask with **noise-modulated edges** (compute mask + perlin edge — we already use this recipe); dual "real vs hand-drawn" texture variants | mask texture + shader, medium |
| **Eduard Imhof / "Swiss Manner"** ([SOCKS](https://socks-studio.com/2015/01/21/the-map-as-an-artistic-territory-relief-shading-works-and-studies-by-eduard-imhof/), [eduard.earth](https://eduard.earth/)) | The greatest painted-relief cartography ever made | **Hypsometric tints** (land color shifts with elevation) + **aerial perspective** (valleys warm/dark, peaks pale/bluish), oblique NW light, soft violet shadows | fragment shader, easy — HIGH impact |
| **Carto** ([Steam](https://store.steampowered.com/app/1172450/Carto/)) | Cozy hand-drawn map as a playable object | Map-as-toy charm; borders as drawn/stitched lines; UI as map marginalia | UI direction |
| **Tiny Glade / Townscaper** ([Steam](https://steamcommunity.com/app/2198150)) | The modern diorama look | "Touchable" softness: gentle AO, warm sun, no harsh contrast, DoF — the post stack we already planned | Bevy post-fx |
| **Okami** (sumi-e ink, [technique thread](https://gamedev.net/forums/topic/435358-the-shading-of-ps2-game-okami/435358/)) | Living ink painting | **Ink line width varying like brush pressure** (noise-modulated coast stroke width); restraint: full sumi-e is too strong for us | 1 line of WGSL |
| Portolan charts / old atlases | Real historical cartography | Form-lines (✅ shipped), rhumb lines, compass rose at sea, cartouche labels | decor, easy |

**Priority order for us:** (1) Imhof hypsometric tints + aerial perspective —
biggest beauty-per-line-of-shader available; (2) chart-margin world edge à la
Shogun 2 — turns the demo boundary into a feature; (3) diorama post stack;
(4) brush-pressure ink; (5) Civ-style knowledge mask when fog-of-war becomes
a mechanic.

## Shape realism & selective abstraction (settled 2026-07-15)

Material realism is sacrificed; **shape realism is the budget priority** —
but selectively, via *cartographic generalization* (what real mapmakers do):

- **Gameplay-relevant micro-geography must exist**: Singapore, Fiji,
  Varadero-class peninsulas — any small place a player can meaningfully own,
  zone, or fight over.
- **Gameplay-irrelevant complexity gets abstracted**: Norwegian fjord
  crenellation, the thousands of empty Arctic Canada islands — simplified
  into clean painterly curves. The paper-map style makes this a feature,
  not a compromise.
- **Mechanism (already proven)**: the quadtree only *builds* fine tiles for
  chosen regions (today: L6–L7 = Cuba only). Importance comes from data —
  island area threshold OR population (GHS-POP) / ports / capitals (OSM,
  Natural Earth) — never hand-listed. Design details belong to a future
  session; the decision that it works this way is settled.

## Process

Compose the recipe in the explorer (presets: Atlas antiguo / Gouache vivo /
Diorama 2.5D, then per-ingredient toggles). When a recipe is approved, the
checked ingredients become `terrain_fragment.wgsl` features + Bevy post-fx,
and this file records the final recipe as settled.
