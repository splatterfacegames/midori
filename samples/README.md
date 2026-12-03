# Sample glTF 2.0 Files

Pre-generated binary glTF 2.0 (`.glb`) assets exported directly from `midori` so you can inspect the geometry, LOD chains, procedural PBR textures, materials, and wind metadata without building from source first.

## Included Samples

| File | Preset | Family / Feature | Size | LOD Triangles (`LOD0` / `LOD1` / `LOD2`) | Materials & Embedded Maps |
|------|--------|------------------|------|------------------------------------------|---------------------------|
| [`oak.glb`](oak.glb) | [`presets/species/oak.toml`](../presets/species/oak.toml) | `weber_penn` broadleaf hero tree | 7.66 MB | 32,397 / 10,210 / 1,255 | `bark`, `leaves`, `impostor_Oak_LOD2` (4 PNGs: 1024px bark albedo+normal, lobed leaf spray, LOD2 impostor) |
| [`pine.glb`](pine.glb) | [`presets/species/pine.toml`](../presets/species/pine.toml) | `weber_penn` conifer | 7.63 MB | 28,187 / 10,455 / 1,765 | `bark`, `leaves`, `impostor_Pine_LOD2` (4 PNGs: plated bark albedo+normal, needle cluster, LOD2 impostor) |
| [`palm.glb`](palm.glb) | [`presets/species/palm.toml`](../presets/species/palm.toml) | Arching pinnate palm fronds | 4.63 MB | 8,144 / 5,550 / 3,612 | `bark`, `leaves`, `impostor_Palm_LOD2` (4 PNGs: ringed trunk albedo+normal, frond card, LOD2 impostor) |
| [`perth_jacaranda_flowering.glb`](perth_jacaranda_flowering.glb) | [`presets/species/perth_jacaranda.toml`](../presets/species/perth_jacaranda.toml) (`--state flowering`) | Seasonal `[states.flowering]` overlay + dedicated `Organ` slot | 5.51 MB | 13,715 / 4,907 / 888 | `bark`, `leaves`, `impostor_Jacaranda_flowering_LOD2`, `organ` (5 PNGs incl. lilac blossom organ atlas) |
| [`wa_grass_tree.glb`](wa_grass_tree.glb) | [`presets/species/wa_grass_tree.toml`](../presets/species/wa_grass_tree.toml) | `rosette` family (WA native *Xanthorrhoea preissii*) | 4.23 MB | 4,724 / 2,050 / 92 | `bark`, `leaves`, `impostor_Grass_Tree_LOD2` (4 PNGs: diamond caudex, 2x2 rosette/skirt/spear atlas, LOD2 impostor) |
| [`bistro_curved_hedge.glb`](bistro_curved_hedge.glb) | [`presets/species/bistro_curved_hedge.toml`](../presets/species/bistro_curved_hedge.toml) | `topiary` family (90° bent boxwood hedge) | 4.18 MB | 9,294 / 4,394 / 272 | `bark`, `leaves`, `impostor_Curved_Terrace_Hedge_LOD2` (4 PNGs: stem bark, boxwood card, LOD2 impostor) |
| [`wa_jarrah_opaque.glb`](wa_jarrah_opaque.glb) | [`presets/species/wa_jarrah.toml`](../presets/species/wa_jarrah.toml) (`--foliage opaque`) | Zero-alpha opaque low-poly leaf volumes (WA Jarrah) | 2.30 MB | 28,603 / 9,743 / 3,391 | `bark`, `leaves` (vertex-colored opaque PBR, zero `alphaMode: "MASK"` / `"BLEND"`) |
| [`temperate_forest_floor_preview.glb`](temperate_forest_floor_preview.glb) | [`presets/nature/temperate_forest_floor.toml`](../presets/nature/temperate_forest_floor.toml) | `midori nature` 16 m × 16 m soil terrain preview tile | 0.09 MB | 1,922 | Vertex-colored soil/moss/wetness relief mesh |

Total: **36.24 MB** across 8 files.

## Viewing Notes

- **Multi-LOD chains (`MSFT_lod`):** All seven tree/plant samples use Midori's default multi-LOD export, placing `_LOD0`, `_LOD1`, and `_LOD2` (including the far-LOD baked crown impostor on textured presets) as sibling scene nodes linked via `MSFT_lod` on node `0`. Viewers that do not evaluate `MSFT_lod` (such as Blender, Three.js / glTF Viewer, or Windows 3D Viewer) display all LOD nodes at once — hide `_LOD1` and `_LOD2` in the scene outliner to inspect `_LOD0` cleanly (or pass `--lod 0` when exporting single-mesh assets).
- **Vertex attributes & metadata:** Every mesh includes `POSITION`, `NORMAL`, `TANGENT`, `TEXCOORD_0`, `TEXCOORD_1` (branch depth & phase for Pivot Painter 2.0 wind), and `COLOR_0` (canopy tint & ambient occlusion on presets using `vertex_color = "tint_ao"`), plus `extras.midori` metadata (species name, scientific name, seed, and LOD screen-height thresholds).

## Regenerating These Samples

All samples are deterministic (`--seed 42`) and can be regenerated with:

```bash
cargo build --release -p midori-cli
npm run samples
```

Or individually with the `midori` CLI:

```bash
midori generate -s presets/species/oak.toml --seed 42 --lod-preset mobile --textures -o samples/oak.glb
midori generate -s presets/species/pine.toml --seed 42 --lod-preset mobile --textures -o samples/pine.glb
midori generate -s presets/species/palm.toml --seed 42 --lod-preset mobile --textures -o samples/palm.glb
midori generate -s presets/species/perth_jacaranda.toml --state flowering --seed 42 --lod-preset mobile --textures -o samples/perth_jacaranda_flowering.glb
midori generate -s presets/species/wa_grass_tree.toml --seed 42 --lod-preset mobile --textures -o samples/wa_grass_tree.glb
midori generate -s presets/species/bistro_curved_hedge.toml --seed 42 --lod-preset mobile --textures -o samples/bistro_curved_hedge.glb
midori generate -s presets/species/wa_jarrah.toml --seed 42 --lod-preset balanced --foliage opaque -o samples/wa_jarrah_opaque.glb
midori nature -p presets/nature/temperate_forest_floor.toml -o target/sample_nature_tmp --no-prototypes --no-scatter
# copy target/sample_nature_tmp/preview_tile.glb -> samples/temperate_forest_floor_preview.glb
```
