# Execution Plan — PS5 Stylized-Real AAA Foliage Vertical Slice (GoT Benchmark)

## Execution Model

- **`lane: code` steps** execute autonomously inside headless Docker containers on `stadia-testbed` via `factory` using **`mode: amazon-ergo`** (`remote/aiand/amazon-fmr/ergo`, zero OpenRouter). Each step commits cleanly onto the track branch (no `Co-Authored-By` lines) with full `cargo test` proof.
- **`lane: visual` steps** execute interactively in Antigravity (`agy`) with live visual inspection against Ghost of Tsushima & `valley.kogus.dev` benchmarks. Step 4A (lookdev shader/atmosphere foundations in `apps/desktop/src/FoliageViewport.tsx`) runs in parallel with Step 1 with zero file overlap, then Step 4B wires in the finished Steps 1–3 assets for final visual sign-off.

---

## Steps

### Step 1 — Biological Space-Colonization Growth, Organic Bark/Junctions & GoT Hero Presets
- **Lane:** `code`
- **Mode:** `amazon-ergo` (`remote/aiand/amazon-fmr/ergo`)
- **Status:** `[x]` (`876eb61` via `factory` job #16)
- **Allowed Files:**
  - `crates/midori-core/src/species.rs`
  - `crates/midori-core/src/generation.rs`
  - `crates/midori-core/src/space_colonization.rs` (new)
  - `crates/midori-core/src/mesh_builder.rs`
  - `crates/midori-core/src/tree.rs`
  - `crates/midori-core/src/lib.rs`
  - `crates/midori-core/tests/space_colonization.rs` (new)
  - `schemas/species.schema.json`
  - `presets/species/got_windswept_oak.toml` (new)
  - `presets/species/got_crimson_maple.toml` (new)
- **Deliverables:**
  1. Add opt-in `GeneratorFamily::SpaceColonization` plus `[growth]` params on `Species` (`attractor_count`, `influence_radius`, `kill_radius`, `step_length`, `phototropism`, `wind_vector`, `wind_strength`, `gravitropism`, `crown_windows` / negative-space carve spheres, `pipe_model_exponent`, `gnarl_frequency`, `gnarl_amplitude`, `twig_density`).
  2. Implement deterministic 3D space-colonization + Leonardo/pipe-model radius propagation (`space_colonization.rs`) bounded by `GenerationBudget` and validated with dotted field paths in `Species::validate()`.
  3. Upgrade `mesh_builder.rs` with opt-in organic bark/junction craft (`root_buttress_count`, `root_buttress_flare`, `root_buttress_height`, `branch_collar_swell` smooth flare at fork bases, organic cross-section fluting) — strictly opt-in so existing presets remain byte-identical.
  4. Author two PS5-budget hero presets: `presets/species/got_windswept_oak.toml` (ancient gnarled wind-sculpted coastal oak, 20k–40k LOD0 tris, open calligraphic limbs) and `presets/species/got_crimson_maple.toml` (sculptural terraced Japanese maple with layered horizontal bough tiers).
  5. Add comprehensive unit & integration tests (`crates/midori-core/tests/space_colonization.rs`) covering determinism, budget enforcement, validation errors, PS5 triangle budgets, and zero regression on existing fixtures.
- **Check Commands:**
  - `cargo test --workspace`
  - `cargo clippy --workspace --all-targets -- -D warnings`
  - `cargo run -p midori-cli -- generate -s presets/species/got_windswept_oak.toml --seed 42 --lod-preset balanced -o /tmp/got_oak.glb --json`
  - `cargo run -p midori-cli -- generate -s presets/species/got_crimson_maple.toml --seed 42 --lod-preset balanced -o /tmp/got_maple.glb --json`

---

### Step 2 — 3D-Baked Bough Atlas, Domed Bough Clusters, Canopy Sky-Visibility & Bark Coating
- **Lane:** `code`
- **Mode:** `amazon-ergo` (`remote/aiand/amazon-fmr/ergo`)
- **Status:** `[x]` (`3ea74e7` via `factory` job #19)
- **Depends On:** Step 1
- **Allowed Files:**
  - `crates/midori-core/src/species.rs`
  - `crates/midori-core/src/bough_baker.rs` (new)
  - `crates/midori-core/src/textures.rs`
  - `crates/midori-core/src/leaves.rs`
  - `crates/midori-core/src/sky_visibility.rs` (new)
  - `crates/midori-core/src/export.rs`
  - `crates/midori-core/src/lib.rs`
  - `crates/midori-cli/src/main.rs`
  - `crates/midori-core/tests/aaa_foliage_maps.rs` (new)
  - `schemas/species.schema.json`
  - `presets/species/got_windswept_oak.toml`
  - `presets/species/got_crimson_maple.toml`
- **Deliverables:**
  1. **3D Bough/Sprig Ortho-Baker (`bough_baker.rs`):** Opt-in procedural 3D twig generator (15–32 individually curved/tilted/overlapping leaves with petioles + woody shoot) orthographically software-rasterized at configurable resolution (default 1024px, up to 2048px) into synchronized RGBA maps: `leaf_albedo` (front), `leaf_back_albedo` (discolorous underside), `leaf_normal` (true 3D leaf+vein tangent normals), `leaf_roughness_transmission` (R=cuticle roughness, G=subsurface thickness/transmission, B=baked micro-AO, A=alpha).
  2. **Bark Weathering & Coating Map (`textures.rs`):** Opt-in `bark_coating` mask (moss on upward/shaded faces, base dirt darkening, lichen patches) + detail scale metadata.
  3. **Domed Bough Cluster Geometry (`leaves.rs`):** Add opt-in `LeafGeometry::DomedBough` — gently cupped 4–8 tri arched cluster meshes arranged into coherent sub-canopy puffs with per-cluster UV variation and sub-lobe bent canopy normals.
  4. **Baked 3D Canopy Sky-Visibility (`sky_visibility.rs`):** Compute a deterministic 32³ 3D canopy optical-depth / sky-visibility grid across the crown bounding box; bake smoothed sky-visibility into vertex `COLOR_0` (or dedicated attribute) AND export compactly in glTF `extras.midori.sky_visibility` (`origin`, `extent`, `side`, base64/buffer).
  5. **glTF 2.0 Botanical Optics (`export.rs`):** Export `KHR_materials_diffuse_transmission` (thickness/transmission map + factor), bark coating/back-albedo extras, and update `got_windswept_oak.toml` + `got_crimson_maple.toml` to enable all Step 2 features.
- **Check Commands:**
  - `cargo test --workspace`
  - `cargo clippy --workspace --all-targets -- -D warnings`
  - `cargo run -p midori-cli -- maps -s presets/species/got_windswept_oak.toml --seed 42 -o /tmp/got_oak_maps`
  - `cargo run -p midori-cli -- generate -s presets/species/got_windswept_oak.toml --seed 42 --textures -o /tmp/got_oak_tex.glb --json`

---

### Step 3 — Zero-Alpha 3D Geometric Meadows, Wildflower/Pampas Clumps & Ecological Niche Scatter
- **Lane:** `code`
- **Mode:** `amazon-ergo` (`remote/aiand/amazon-fmr/ergo`)
- **Status:** `[x]` (`62f449c` via `factory` job #48)
- **Depends On:** Step 2
- **Allowed Files:**
  - `crates/midori-core/src/geometric_meadow.rs` (new)
  - `crates/midori-core/src/nature.rs`
  - `crates/midori-core/src/stand.rs`
  - `crates/midori-core/src/stand_gen.rs`
  - `crates/midori-core/src/lib.rs`
  - `crates/midori-core/tests/geometric_meadow.rs` (new)
  - `presets/nature/got_windswept_meadow.toml` (new)
  - `presets/stands/got_tsushima_meadow.toml` (new)
- **Deliverables:**
  1. **Zero-Alpha 3D Grass & Meadow Flora Generator (`geometric_meadow.rs`):** Deterministically generate true 3D geometric ground flora prototypes (zero alpha-mask material, solid double-sided geometry):
     - Multi-blade curved grass clumps (`5–7` verts per blade at LOD0, `3` verts per blade at LOD1, tapered mid-ribbed profile, per-vertex height `t` / stiffness / tip-color tint in `COLOR_0` + wind phase in `TEXCOORD_1`).
     - Tall arching **pampas / susuki plumes** (curved blades + golden feathery 3D seed plumes — signature GoT silhouette).
     - Low 3D **meadow wildflowers & sedges** (curved stems, serrated basal leaves, radial 3D flower heads).
  2. **Ecological Niche Placement (`nature.rs`, `stand_gen.rs`):** Opt-in ecological niche scoring per scatter point driven by terrain slope, wetness/drainage, canopy shade from placed trees, and wind exposure so species naturally partition into sunlit grassy swells, tall pampas ridges, shaded mossy under-canopy rings, and flower pockets.
  3. **Hero Meadow Presets:** Author `presets/nature/got_windswept_meadow.toml` and `presets/stands/got_tsushima_meadow.toml` combining `got_windswept_oak`, `got_crimson_maple`, and the 3D geometric pampas/grass/wildflower strata.
- **Check Commands:**
  - `cargo test --workspace`
  - `cargo clippy --workspace --all-targets -- -D warnings`
  - `cargo run -p midori-cli -- nature -p presets/nature/got_windswept_meadow.toml -o /tmp/got_meadow && cargo run -p midori-cli -- validate-nature -i /tmp/got_meadow`
  - `cargo run -p midori-cli -- stand -p presets/stands/got_tsushima_meadow.toml -o /tmp/got_stand --tile-size 64 --tile 0,0 && cargo run -p midori-cli -- validate-stand -i /tmp/got_stand`

---

### Step 3B — GoT Meadow & Oak Visual Polish
- **Lane:** `code`
- **Mode:** `amazon-ergo` (`remote/aiand/amazon-fmr/ergo`)
- **Status:** `[x]` (`d2dadb1` via `factory` job #49)
- **Deliverables:**
  1. Soften and curve `susuki_pampas` plumes in `geometric_meadow.rs` + `got_windswept_meadow.toml` / `got_tsushima_meadow.toml` so they arch gracefully downwind (`0.95–1.30m`) with bright silky silver-cream backlit plume tips (`COLOR_0.b >= 0.88` on plume fronds) over a lush `0.35–0.55m` emerald-gold grass sward.
  2. Trim the lone low-hanging outlier twig puff on `got_windswept_oak.toml` and deepen oak bark albedo one notch toward aged charcoal-umber.

---

### Step 3C — Pacific Northwest (PNW) Temperate Rainforest Biome Pack (PS5 AAA)
- **Lane:** `code`
- **Mode:** `amazon-ergo` (`remote/aiand/amazon-fmr/ergo`)
- **Status:** `[x]` (`1d9cf25` via `factory` job #53)
- **Depends On:** Step 3B
- **Deliverables:**
  1. **3 Hero PNW Tree Presets + 3D-Baked Conifer/Cedar/Bigleaf Bough Sprays:**
     - `presets/species/pnw_douglas_fir.toml` (*Pseudotsuga menziesii* — soaring Cascadia conifer, deep furrowed mossy bark, tiered horizontal 3D-baked needle-spray `DomedBough` boughs).
     - `presets/species/pnw_western_red_cedar.toml` (*Thuja plicata* — fluted buttress ancient giant, cinnamon fibrous bark + lush green moss coating, sweeping J-curved pendulous cedar-frond sprays).
     - `presets/species/pnw_bigleaf_maple.toml` (*Acer macrophyllum* — Hoh Rainforest sprawling moss-draped space-colonization scaffold limbs with huge 5-lobed maple `DomedBough` clouds).
  2. **Zero-Alpha 3D PNW Ground Flora (`geometric_meadow.rs`):**
     - `GeometricFern` (Western Sword Fern *Polystichum munitum* — radiating 12–18 arching 3D notched pinnate fronds, zero alpha-mask).
     - `GeometricSalal` (low evergreen salal/huckleberry understorey shrub with glossy oval leaves).
     - `GeometricMossHummock` (cushioned rainforest moss mounds + wood-sorrel/oxalis accents).
  3. **PNW Nature Patch & Volumetric Old-Growth Stand:**
     - `presets/nature/pnw_rainforest_floor.toml` (damp humus/needle-duff soil + ecological sword fern, salal, moss, wood-sorrel, sedge scatter).
     - `presets/stands/pnw_old_growth_rainforest.toml` (multi-stratum Douglas Fir + Western Red Cedar + Bigleaf Maple + 3D rainforest floor).
- **Check Commands:**
  - `cargo test --workspace`
  - `cargo clippy --workspace --all-targets -- -D warnings`
  - `midori nature` + `validate-nature` on `pnw_rainforest_floor.toml`
  - `midori stand` + `validate-stand` on `pnw_old_growth_rainforest.toml`

---

### Step 4 — GoT & PNW Lookdev Renderer Upgrade & Visual Sign-Off
- **Lane:** `visual`
- **Surface:** `agy` (`dispatch-visual`)
- **Status:** `[x]` (`73efb8f` Step 4A, `0321afb` PNW Mist mood, + Step 4B final WASM/viewport sign-off)
- **Allowed Files:**
  - `apps/desktop/src/FoliageViewport.tsx`
  - `apps/desktop/src/engine.ts`
  - `apps/desktop/src/presets.ts`
  - `apps/desktop/src/App.tsx`
  - `apps/desktop/src/panels/PreviewPanel.tsx`
- **Deliverables:**
  1. **Step 4A (Done — `73efb8f`):** Upgraded `FoliageViewport.tsx` with Tsushima golden mood, `AgX`, drifting volumetric sky clouds & synchronized ground cloud shadows, coherent travelling gust wind waves, canopy sky-visibility cooling, backlit SSS, and aerial height mist.
  2. **Step 4B (After Step 5 lands):** Add a **PNW Rainforest Mist** lighting mood, wire the new `midori-wasm` baked maps, 3D sky-visibility, and 3D geometric GoT + PNW presets into the live workbench; render Blender Cycles + WebGL sign-off frames.

---

### Step 5 — WASM Bindings, WASM Bundle Rebuild & Godot/glTF Docs
- **Lane:** `code`
- **Mode:** `amazon-ergo` (`remote/aiand/amazon-fmr/ergo`)
- **Status:** `[x]`
- **Depends On:** Step 3C
- **Allowed Files:**
  - `crates/midori-wasm/src/lib.rs`
  - `apps/desktop/src/wasm/`
  - `apps/desktop/src/presets.ts`
  - `docs/botanical-generators.md`
  - `docs/aaa-foliage.md` (new)
- **Deliverables:**
  1. Expose new baked maps (`leaf_back_albedo`, `leaf_roughness_transmission`, `bark_coating`), 3D `sky_visibility` volume metadata, and geometric meadow/rainforest prototypes through `midori-wasm` and register the new GoT & PNW presets in `apps/desktop/src/presets.ts`.
  2. Document the glTF 2.0 botanical optics contract & Godot 4 reference shader mapping in `docs/aaa-foliage.md`. (Unity & Unreal importers explicitly out of scope.)
- **Check Commands:**
  - `cargo test --workspace`
  - `cargo clippy --workspace --all-targets -- -D warnings`
