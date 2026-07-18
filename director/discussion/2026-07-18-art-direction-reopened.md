# Art direction re-opened: color as frame, not ink

- **Opened:** 2026-07-18 · **Status:** open
- **Question:** Is "Tiny Glade × paper chart" (05, 2026-07-15) actually the
  look, or was it a first draft frozen without iteration? Toni brought a
  reference image (painterly illustration — bleached luminous city, army in
  pale greys, three color-saturated figures, red banner accents) and named
  what hooks him: **colors and brushwork first, light second — and no anime
  anything.**

## The reference image, decoded (technique only)

1. **No black outlines — color is the frame.** Every shape holds because
   one color field meets another at a confident edge. Structure = pigment
   contrast, not ink drawn around things.
2. **Color is attention.** ~5% of pixels carry ~95% of the chroma (blue,
   red, ochre on the figures; red banner accents). The eye goes where the
   saturation is, unforced.
3. **Background = stage, not noise.** The city/army are drained near-white
   but fully *structured* — value blocks, light, depth. Quiet, never flat.
   It exists to put the colored subject in context.
4. **Distance dissolves into LIGHT, not darkness.** Overexposed value
   compression + bloom, not grey fog. (Secondary for Toni but named:
   luminosity, light playing.)
5. Detail follows focus; brush economy everywhere else (six value blocks
   pretending to be architecture; calligraphic grass strokes).

## What this attacks in the shipped look

The current build is **ink-framed**: white coast pen, gradient ink area
outlines, partition/division pen seams, double golden borders, road ink —
the whole 2026-07-17 smooth-paint pass polished exactly the layer this
direction says is the wrong frame. The "map-as-paper-artifact" conceit
(grain, washes, chart-table fantasy) is what put ink everywhere.

**Axis exposed: map-artifact ←→ painted world.** 05 landed hard on
map-artifact. The vision line "a hand-painted map that turned out to be
real" always contained both poles; Toni's eye is at the other pole.

## The argument

**Counter-case (agent, stated first-class):**
- A strategy map is an instrument — borders carry exact information;
  "where precisely does my division end" must be answerable at a glance.
  The image never answers a jurisdiction question.
- Color-meets-color edges degrade for colorblind players and for
  same-type neighbors (two straw campos = no hue contrast available).
- Pale base + DoF + bloom + mottle can compound to mush; the paper grain
  currently *hides* 0.25 km raster artifacts that a cleaner look exposes.

**Resolution that survived the attack:**
- **Ink is a TOOL-STATE, not a world-state.** At rest the map is framed by
  color alone; picking up a political tool / selecting / pinning makes the
  pen appear exactly where precision is needed (M0.5 already gates border
  emphasis on tool+snap — generalize that machinery). The pen is in the
  player's hand, not on the map.
- The control layer was ALREADY designed as a soft influence field —
  color bleeding into color is its honest rendering.
- **Condition (hard requirement):** same-type neighbors must separate by
  value/temperature, not hue alone (one campo warmer, one cooler — the
  image does this in its greys). Also the colorblind mitigation.
- The 2026-07-17 smooth-field edge machinery is exactly how you render
  confident color-meets-color edges — the right tool, built for the
  wrong master.

**Design thesis emerging:** *"The country is a pale luminous stage; your
governance is the color."* Chroma budget spent on the player-authored
layer (area fills, exploit tints, routes, trucks, flags/markers) + the
currently-important (selection, alerts, congestion). The world underneath:
drained 20–30% toward pale, warm-filtered (NOT the image's cool blue-white
— warmth survives from the old direction), fully staged (relief, haze,
light).

**War grade re-opened too:** current mood=1 is "drained, steel-cool,
darker." The image argues war as *bleached overexposure + red ink
accents* — luminous tension instead of murk; stays beautiful in
screenshots. Calm = warm honeyed light; war = harsh white light, red pen.

**Likely dies:** paper grain as identity (subtle canvas tooth at most),
white coast pen (land pigment meets shore turquoise instead), standing
division/partition ink, "chart table" as material metaphor.
**Survives:** everything cartographic that is *informational* —
suitability glows, guide vocabulary, hatch warnings, smooth-field edges,
Imhof tints (they're pale already — this direction converges with Imhof,
not away), diorama post stack, mood uniform.

## Iteration method — REVISED 2026-07-18 (Toni): blockout + paintover

Toni's proposal, superseding the shader-probe plan: build a deliberately
**boring neutral base first** — "not hyperrealistic, that's not my case" —
and iterate the art ON TOP of it by painting over screenshots. This is
the industry-standard blockout/greybox + paintover workflow, and it fixes
the disease that froze the first draft: taste baked into the data
rendering (we polished ink pens that may not survive).

**Agreed shape (after the argument):**

1. **Neutral mode = flat literal colors, NEVER photo textures.** "Dirt,
   grass, sand" as plain constants (grass green / dirt brown / sand tan /
   plain blue water) + simple hillshade. Everything else OFF: mottle,
   grain, washes, ink pens, haze grading, form-lines, cloud shadows.
   Boring like a board-game prototype. Photo-texture realism is the
   graveyard we already escaped (ambientCG retirement, 2026-07-15) — do
   not re-enter it. Mostly implemented by disabling + palette swap; the
   shader consts architecture makes this cheap.
2. **A switchable mode (`PPV_ART=neutral`), not a teardown.** The
   stylized look stays; play sessions continue on it; art features get
   turned back on one at a time, tuned toward the paintover targets.
3. **Primitive 3D objects — the genuinely new machinery** (and the most
   valuable piece): data-driven instanced primitives from existing cell
   data — small varied boxes per developed Urbana cell, cones per forest
   cell, blocks at docks, thin box bridges where roads cross water
   (incidentally fixes the invisible-bridges bug). Ugly on purpose.
   Rationale: half of what Toni loved in the reference is light/color
   sitting on FORMS — you can't art-direct light on a city until a city
   has volume. This is the placement/instancing machinery the scattered-
   mesh future needed anyway; nothing is throwaway. Real cost: a few
   days (new system), vs an afternoon for the palette swap.
4. **The loop:** neutral base → PPV_SHOT the three canonical spots
   (Varadero, Matanzas bay, Cárdenas province zoom) → **Toni paints over
   the screenshots** (any tool, any roughness — color notes count) →
   paintovers become the BINDING art target → shader/post work matches
   the picture instead of chasing adjectives. The color-as-frame /
   pale-stage / tool-state-ink theses from above get tested against
   Toni's own paintings, not argued in words.

## Open questions

- Brushwork in-engine: what carries it at map scale? Candidates: edge
  wobble (have it), directional stroke mottle in fills, dry-brush steep
  faces, scattered calligraphic meshes later (grass/palms — the Tiny
  Glade way). Needs a probe of its own after C.
- Does ANY paper survive (canvas tooth? margin cartouche?) or is the
  material metaphor fully gone?
- Flags/pins as the saturated marker vocabulary (the red banners) — park
  for the board-piece/markers session.
- Falsifier for the whole direction: if Probe C screenshots read as
  washed-out/flat on a normal monitor next to Probe A, or play-session
  border-reading fails without standing ink, the pale-stage thesis loses.

## Verdict

(pending — probes not yet built/judged)

## Roadmap instructions

(pending)
