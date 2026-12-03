# Track: PS5 Stylized-Real AAA Foliage Vertical Slice (GoT Benchmark)

- **Slug:** `aaa-foliage-slice`
- **Program Lane:** `splatterface`
- **Distribution Targets:** `github,web`
- **Locked:** `2026-12-03`
- **Factory Mode (`lane: code`):** `amazon-ergo` (`remote/aiand/amazon-fmr/ergo` — `stadia-testbed` containers, zero OpenRouter)
- **Visual Surface (`lane: visual`):** Interactive Antigravity (`agy`)

## Goal & Feel

Elevate Midori's procedural nature pipeline and live lookdev renderer to **PS5 stylized-real AAA fidelity** (Ghost of Tsushima / Witcher 3 / GTA 6 bar — painterly silhouette readability, deep sunlit canopy volume, zero-alpha 3D geometric wind-swept meadows, and atmospheric lighting), anchored by a single **Ghost of Tsushima–style Hero Vertical Slice**:

- **Hero Trees:** An iconic wind-sculpted coastal/ridge oak (`presets/species/got_windswept_oak.toml`) and a sculptural crimson Japanese maple (`presets/species/got_crimson_maple.toml`) featuring:
  - Biological **space-colonization / phototropic growth** with self-avoiding limbs, directional wind sculpt, intentional **negative-space windows** revealing dark calligraphic branch forks, root buttress flares, branch-collar swelling, and fine outer twig filigree.
  - **3D-baked bough/sprig foliage atlases** (mini 3D twig + 15–30 shaded overlapping leaves baked orthographically into front albedo, underside/back color, crisp normal, cuticle roughness, and subsurface thickness/transmission maps) rather than flat 2D SDF stamping.
  - **Domed/cupped bough cluster meshes** (4–8 tris per cluster) arranged into sculptural sub-canopy puffs, with **baked 3D canopy sky-visibility** (32³ voxel volume + per-vertex sky-visibility AO) and sub-lobe bent canopy normals so outer puffs catch warm golden light while canopy interiors drop into deep cool shadow.
  - **Layered bark weathering/coating mask** (moss on upward/shaded bark faces, base root dirt darkening, lichen patches).
- **Hero Meadow & Stand (`presets/stands/got_tsushima_meadow.toml` + `presets/nature/got_windswept_meadow.toml`):**
  - **Zero-alpha 3D geometric grass blades** (curved 5–7 vert blades at LOD0 → 3-vert blades at LOD1, zero alpha-cutout overdraw) plus **3D geometric pampas plumes (susuki), meadow sedges, and wildflower clumps** with per-vertex stiffness, bend factor, and root-to-tip color gradient.
  - **Ecological niche placement** driven by terrain slope, moisture/drainage, tree-canopy shade, and wind exposure rather than uniform noise scatter.
- **Lookdev Renderer (`apps/desktop/src/FoliageViewport.tsx`):**
  - Coherent **travelling wind-wave gust field** rippling across grass, shrubs, branches, and leaf flutter together (with directional leaf-flip glint).
  - View-dependent **foliage subsurface translucency** + **canopy sky-visibility** ambient shading + **scrolling volumetric cloud shadows** drifting across the meadow/trees + aerial perspective mist + anti-shimmer alpha-to-coverage + filmic AgX/ACES grading.

## Non-Goals / Guardrails

1. **Zero regressions on existing assets (100% opt-in):** All new growth modes, foliage geometries, 3D bough baking, sky-visibility baking, bark coating, and geometric grass/ecology features MUST be opt-in. Existing 68 species presets, 11 nature patches, and 7 stands must keep passing all existing tests (`fixtures`, `species_schema`, `stand_tests`, `wa_engine_features`, `wa_palette`) without altering default behavior.
2. **PS5 real-time budgets (no brute-force 200k-tri trees):**
   - Hero tree LOD0: **18k–45k tris** total (bark + twigs + domed bough clusters); LOD1: **8k–18k tris**; LOD2: **1.5k–4k tris**.
   - Geometric grass blade clumps: **5–7 verts/blade** at LOD0, **3 verts/blade** at LOD1, zero alpha-mask material on blades.
3. **Engine invariants:** Strictly deterministic from `seed`, bounded by `GenerationBudget`, validated with dotted field paths in `Species::validate()`, and documented in `schemas/species.schema.json`.
4. **No photographic textures:** All textures remain 100% deterministically generated in Rust (`midori-core`).
5. **Clean git & compute hygiene:**
   - Never add `Co-Authored-By` lines to git commits (`CLAUDE.md`).
   - Run all Rust/Cargo builds and tests in headless `factory` containers on `stadia-testbed` using `amazon-ergo` (`remote/aiand/amazon-fmr/ergo`, zero OpenRouter). Keep `lane: visual` lookdev and final visual sign-off interactive in `agy`.

## Acceptance Proof

- [ ] **Step 1 (`lane: code`):** `cargo test --workspace` passes; `got_windswept_oak.toml` and `got_crimson_maple.toml` generate deterministically within PS5 tri budgets (18k–45k LOD0) with space-colonization branching, root flares, branch-collar swelling, and negative-space crown windows; all pre-existing preset tests pass unchanged.
- [ ] **Step 2 (`lane: code`):** `cargo test --workspace` passes; 3D bough ortho-baker produces albedo, underside tint, normal, cuticle roughness, thickness/transmission, and bark coating PNGs; domed bough clusters + 32³ canopy sky-visibility export cleanly in glTF 2.0 (`KHR_materials_diffuse_transmission` + `extras.midori.sky_visibility`).
- [ ] **Step 3 (`lane: code`):** `cargo test --workspace` passes; `midori nature` and `midori stand` generate zero-alpha 3D geometric grass/pampas/wildflower prototypes and ecological niche scatter; `midori validate-nature` and `midori validate-stand` pass cleanly on `got_windswept_meadow` and `got_tsushima_meadow`.
- [ ] **Step 4 (`lane: visual`):** `FoliageViewport.tsx` renders the GoT vertical slice live with travelling wind waves, backlit SSS, canopy sky-visibility shading, scrolling cloud shadows, aerial mist, and filmic grading; visual review screenshots (WebGL + Blender Cycles) approved by user against GoT / Valley bar.
- [ ] **Step 5 (`lane: code`):** `midori-wasm` exposes new map/sky-visibility/geometric-grass outputs cleanly, `npm test` + `cargo test --workspace` pass, and Unity/Unreal importers consume the new material & wind metadata without breaking existing imports.
