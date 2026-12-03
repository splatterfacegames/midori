# Midori

A procedural nature asset generator for real-time game engines. Midori generates trees today, and is expanding into soil tiles, grass, moss, and low groundcover for mobile and console workflows.

## Features

- **Weber-Penn branching algorithm** - Biologically-inspired recursive branching with configurable parameters
- **Multiple LOD levels** - Automatic generation of level-of-detail meshes with configurable triangle budgets
- **Leaf systems** - Polygon, cross-billboard, and billboard leaf geometries
- **Pivot Painter 2.0** - Wind animation vertex data compatible with Unreal Engine 5
- **glTF 2.0 export** - Binary (.glb) or JSON (.gltf) output with split bark/foliage material slots and Midori metadata
- **Procedural textures** - Deterministic bark albedo/normal and leaf albedo+alpha card generation from `[textures]` params; `midori maps` writes PNGs, glTF export can embed them; file-override slots for host-provided maps
- **Nature patches** - Deterministic soil height fields, baked procedural `maps/ground_albedo.png` (opt-in), grass density, moss/wetness/crack masks, and low-cost groundcover prototype LODs across 11 presets (5 classic + 6 WA/Perth biomes)
- **Volumetric nature stands (`midori stand`)** - Multi-stratum dense bushland stands combining a ground patch with interacting canopy/midstorey/shrub/ground strata, seamless world-space tiling (`--tile`, `--region`), mask/exclusion edge response, Stand LOD 0/1/2 volumes, 4 tile rasters, collision capsules, `--foliage opaque` zero-alpha mode (also available on `midori generate`), and 7 Perth/WA stand presets; see `docs/volumetric-stands.md`
- **Rosette plants** - Grass trees, cycads, strap-leaf clumps, coastal spinifex (with creeping runners & plumes), and feather/fan palms: crowns of blade ribbons on an optional (forked, fire-blackened, diamond-scarred) trunk, with a dead-leaf skirt, pineapple boss, and flower spikes
- **Inflorescences, fruit & multi-material bark** - Flower spikes, woody nuts, crown-colouring flower clusters, berries, optional `[secondary_inflorescence]` dual organs, dedicated `Organ` & half-barked `UpperBark` material slots, and pruning/fire-recovery operators (`lopped`, `pollard`, `crown_lift`, epicormic shoots)
- **Seasonal states & interactive workbench** - `[states.<name>]` overlays in a species file (`--state flowering` in CLI, plus live state switcher in the desktop/WebGL workbench) for in-flower, bare, burnt, pruned, or site-form variants
- **Species presets (68 total)** - 19 classic/bistro/top-down presets, all 29 native south-west Western Australian species (`wa_*`), and 20 planted 1980s–90s Perth street, park and garden species (`perth_*`); see `docs/wa-flora.md`

## Sample glTF Files

Ready-to-inspect glTF 2.0 (`.glb`) exports generated directly by `midori` live in [`samples/`](samples/) — see [`samples/README.md`](samples/README.md) for triangle counts, materials, embedded procedural textures, and exact reproduction commands:

- Broadleaf & conifer trees: [`oak.glb`](samples/oak.glb), [`pine.glb`](samples/pine.glb)
- Palm & architectural topiary: [`palm.glb`](samples/palm.glb), [`bistro_curved_hedge.glb`](samples/bistro_curved_hedge.glb)
- Seasonal state & WA native flora: [`perth_jacaranda_flowering.glb`](samples/perth_jacaranda_flowering.glb) (`--state flowering`), [`wa_grass_tree.glb`](samples/wa_grass_tree.glb) (`rosette` family)
- Zero-alpha opaque foliage mode: [`wa_jarrah_opaque.glb`](samples/wa_jarrah_opaque.glb) (`--foliage opaque`)
- Nature patch terrain tile: [`temperate_forest_floor_preview.glb`](samples/temperate_forest_floor_preview.glb)

All tree samples carry Midori's default multi-LOD `MSFT_lod` chain (`_LOD0`, `_LOD1`, `_LOD2`) plus Pivot Painter 2.0 wind attributes. In viewers that do not evaluate `MSFT_lod` (such as Blender or Three.js), toggle the individual `_LOD*` scene nodes to inspect one LOD at a time.

## Installation

### From source

```bash
git clone https://github.com/splatterfacegames/midori.git
cd midori
cargo build --release
```

The binary will be at `target/release/midori`.

## Usage

### Generate a tree

```bash
midori generate -s presets/species/oak.toml -o tree.glb
```

### Generate multiple variants

```bash
midori generate -s presets/species/pine.toml -n 10 --seed 42 -o forest/pine.glb
```

Output files will be named `pine_0.glb`, `pine_1.glb`, etc.

**Seed rule:** each generated variant uses its own seed — variant `i` uses `seed + i`. Keep a single base seed per species to get reproducible, uncorrelated variants.

### Generate a nature package

```bash
midori nature -p presets/nature/temperate_forest_floor.toml -o forest_floor_midori
```

This writes `midori_nature.json`, baked maps, a preview tile GLB, prototype groundcover GLBs, and scatter data into the output directory.

### Generate a volumetric nature stand

```bash
midori stand -p presets/stands/wa_banksia_woodland.toml -o out/banksia_woodland \
  --tile-size 128 --tile 0,0 --foliage opaque --max-instances-per-tile 300
midori validate-stand -i out/banksia_woodland
```

This builds a bounded reusable plant library (`library/*.glb`) and deterministic, seamless world-space tiles with binary instances (`instances.bin`), Stand LOD 0/1/2 volumetric canopy meshes, 4 canopy rasters, trunk collision capsules (`collision.json`), and stats. See `docs/volumetric-stands.md`.

### Generate a seasonal or site state

```bash
midori generate -s presets/species/perth_jacaranda.toml --state flowering -o jacaranda_november.glb
midori info -s presets/species/perth_jacaranda.toml      # lists the states a file defines
```

A species file may carry `[states.<name>]` overlays (in flower, bare, burnt, a site form). `--state` deep-merges one onto the document before validation; `generate`, `maps` and `info` accept it. See `docs/botanical-generators.md`.

### Show species information

```bash
midori info -s presets/species/willow.toml
```

### Tree Options

| Option | Description | Default |
|--------|-------------|---------|
| `-s, --species <FILE>` | Species TOML file | required |
| `--state <NAME>` | Apply the species file's `[states.<NAME>]` overlay | none |
| `-o, --output <PATH>` | Output path | `tree.glb` |
| `-n, --count <N>` | Number of variants | `1` |
| `--seed <N>` | Random seed | random |
| `--lod <all\|0\|1\|2\|3>` | LOD level(s) to export | `all` |
| `--format <glb\|gltf>` | Output format | `glb` |
| `--lod-preset <PRESET>` | LOD quality preset | `balanced` |
| `--foliage <cutout\|opaque>` | Alpha-cutout leaf cards or closed opaque low-poly leaf volumes | `cutout` |
| `--max-stems <N>` | Stem budget (0 = unbounded) | `50000` |
| `--max-leaves <N>` | Leaf budget (0 = unbounded) | `250000` |
| `--max-vertices <N>` | Vertex budget across all LODs (0 = unbounded) | `500000` |
| `--max-triangles <N>` | Triangle budget across all LODs (0 = unbounded) | `1000000` |
| `-v, --verbose` | Verbose output | off |

### Global Flags and Exit Codes

`--quiet` suppresses progress output on every command; `--json` emits machine-readable output (for `generate`, a JSON summary of every exported file with its byte size, LOD level, screen coverage, and sha256) and turns errors into `{"error": {"kind": ..., "message": ...}}` on stderr.

| Exit code | Meaning |
|-----------|---------|
| `0` | Success |
| `2` | Bad command-line arguments |
| `3` | Invalid input (species/patch parse or validation failure, generation budget exceeded) |
| `4` | I/O error (missing file, unwritable output) |
| `1` | Anything else |

Invalid species reject with a per-field report; e.g. `trunk.height: must be positive and finite`. Generation refuses to start when the estimated worst-case stem or leaf count exceeds the budget, and fails mid-flight if the actual counts pass it — the budget protects downstream consumers from unbounded output.

### Nature Package Options

| Option | Description | Default |
|--------|-------------|---------|
| `-p, --patch <FILE>` | NaturePatch TOML file | required |
| `-o, --output <PATH>` | Output package directory | `nature_midori` |
| `--map-resolution <N>` | Baked map resolution | `64` |
| `--preview-resolution <N>` | Preview terrain mesh resolution | `32` |
| `--scatter-chunk-size <N>` | Scatter chunk size in world units | `8.0` |
| `--no-preview` | Skip `preview_tile.glb` | off |
| `--no-prototypes` | Skip prototype GLBs | off |
| `--no-scatter` | Skip all scatter outputs | off |
| `--no-scatter-binary` | Skip binary scatter buffers | off |
| `-v, --verbose` | Verbose output | off |

### Nature Package Validation

Use `midori validate-nature -i <package_dir>` to validate an exported package before handing it to Unity or Unreal import tooling. The validator reads `midori_nature.json`, verifies referenced maps and prototype meshes, checks scatter JSON, and validates every `midori.scatter.bin.v1` binary chunk header and record against the manifest.

Unity and Unreal helper importers live under `integrations/`:

- `integrations/unity/Editor/MidoriNaturePackageImporter.cs`
- `integrations/unreal/midori_nature_importer.py`

### Engine Validation Status

The current nature package and editorless import checks are automated through:

```bash
pwsh -NoProfile -File scripts/validate_engine_imports.ps1
python scripts/verify_engine_evidence.py --validation-root target/midori_engine_validation --allow-pending
```

The `scripts/*.ps1` orchestration requires [PowerShell Core (`pwsh`)](https://github.com/PowerShell/PowerShell) ≥ 7.4 — it runs on Windows, macOS, and Linux (the editorless path: `pwsh -NoProfile -File scripts/validate_engine_imports.ps1 -SkipUnity -SkipUnrealEditor`). Real editor imports additionally need a licensed Unity/Unreal install; the scripts auto-detect editors from the conventional per-OS install roots. The Unity compile-stub preflight needs a .NET 8 SDK (`dotnet`).

The latest local evidence report is `pending` with 1610 passing checks, 7 missing editor-only artifacts, and 0 failed checks. Local Unity is installed but license-blocked for batch import, and Unreal Editor is not installed on this host.

To finish Phase 7, run the handoff bundle on a machine with licensed Unity and installed Unreal:

```powershell
pwsh -NoProfile -File scripts/export_engine_validation_handoff.ps1
cd target/midori_engine_validation_handoff
.\run_editor_validation.ps1 -UnityExe "C:\Program Files\Unity\Hub\Editor\<version>\Editor\Unity.exe" -UnrealEditorExe "C:\Program Files\Epic Games\UE_<version>\Engine\Binaries\Win64\UnrealEditor.exe" -AllowPending
```

Then complete `docs/validation/midori-nature-engine-profile-notes.md`, rerun `.\run_editor_validation.ps1 -VerifyOnly`, and ingest the returned bundle with `scripts/import_engine_validation_handoff.ps1`.

### Native profile-notes check (partial tooling migration)

```powershell
cargo run -p midori-cli -- verify-profile-notes --profile-notes docs/validation/midori-nature-engine-profile-notes.md --output target/profile-notes-only.json
cargo test -p midori-cli --test profile_notes
```

This native command checks the complete profile-note text policy only. It does
not verify images, GLBs, scatter buffers, recipes, checksums or real engine
execution, and its report is not a Phase 7 completion report. The full existing
Python evidence verifier and engine/handoff wrappers remain required until
their separate migrations pass review; this checkout is not yet Python-free.

Missing/empty notes produce `pending` and exit 1, or exit 0 with
`--allow-pending`. Failed checks always exit 1, even with that flag. This fixes
the legacy verifier's success-on-failed-report exit bug without changing its
JSON finding shape. The old full Python command itself is unchanged here.

For a cold-start resume guide with current blockers, key files, and verification commands, see `docs/session-handoff.md`.

### LOD Presets

| Preset | Levels | Max Triangles |
|--------|--------|---------------|
| `ultra` | 5 | 50,000 |
| `high_quality` | 4 | 30,000 |
| `balanced` | 3 | 8,000 |
| `mobile` | 3 | 3,000 |
| `minimal` | 2 | 1,500 |

## Species Files

Trees are defined in TOML files. Example:

```toml
[species]
name = "Oak"
scientific = "Quercus robur"
latin = "Quercus robur"
biome = "temperate"
tags = ["broadleaf", "deciduous", "spreading_crown"]

[generator]
family = "weber_penn"
notes = "Broadleaf tree using the current trunk/branch/leaf path."

[trunk]
height = 6.0
radius = 0.45
taper = 0.75
curve = 8.0
segments = 8

[branches.level1]
count = 6
length = 4.5
radius_ratio = 0.55
angle = 55.0
rotation = 137.5
gravity = -0.15

[crown]
shape = "spherical"
offset = 0.35

[leaves]
count = 3000
size = 0.12
geometry = "cross_billboard"

[materials]
bark = "oak_bark"
foliage = "oak_leaf"
notes = "Metadata placeholders only; texture/PBR asset pipeline is parked."

[[control_groups]]
key = "shape"
label = "Shape"

[[control_groups.controls]]
key = "height"
label = "Height"
parameter = "trunk.height"
min = 3.0
max = 18.0
step = 0.1
```

See `presets/species/` for complete examples.

### Western Australian flora

`presets/species/wa_*.toml` are the native trees, banksias, paperbarks, grass tree, zamia, kangaroo paw, shrubs and sedges of the Perth region and the South West; `presets/species/perth_*.toml` are the planted, non-native trees of 1980s-90s Perth (jacaranda, Norfolk Island pine, London plane, figs, date palm and others), kept under their own prefix so the two are never confused. `presets/nature/wa_*.toml` are the matching ground patches. `docs/wa-flora.md` has the botany, the sources, and an honest verdict on how well each preset matches its plant; `docs/botanical-generators.md` documents the generator features they use (`rosette` family, `[inflorescence]`, the `sickle`/`banksia`/`bipinnate`/`branchlet` leaf shapes, the `stringy`/`tessellated`/`patchy`/`papery` bark styles, `trunk.buttress`, `trunk.char_height`, `[states]`).

## Nature Patches

Midori's nature pipeline is in active development. The first slice adds `NaturePatch` TOML for soil, grass, moss, flowers, weeds, litter, wind, and mobile/console profile metadata, with deterministic Rust-side height/mask sampling, prototype groundcover meshes, chunked scatter data, and an initial package writer.

The texture/PBR asset generation pipeline is intentionally parked. Current nature outputs focus on geometry, masks, density, normal conventions, JSON and binary scatter data, and import metadata that can be consumed by Unity and Unreal pipelines.

Groundcover layers can also be built as **alpha-card clumps** (`[groundcover.layers.cards]`): each card samples one species cell (grass, golden grass, oat seeds, daisy, buttercup, clover, bellflower, lupin, fern, yarrow, poppy) of a procedurally painted RGBA atlas that the package writes to `textures/groundcover_cards.png`. A `[scatter_mask]` (a grayscale PNG over an X/Z extent, plus clearing discs) lets a host drive density from its own data, and `patch.edge_fade = 0` turns off the edge fade for patches cut from a larger ground. See `presets/nature/alpine_meadow.toml` and `integrations/usagi/README.md`.

Use `midori nature -p <patch.toml> -o <package_dir>` to write the current package layout, then `midori validate-nature -i <package_dir>` to run the package conformance gate.
In the desktop workbench, choose a patch under NATURE PATCHES in the species library with Rust/WASM terrain, prototype, and scatter data.

See `docs/midori-nature-mobile-console-goal.md` and `presets/nature/temperate_forest_floor.toml`. Species TOML fields are documented in `docs/species-schema.md` with a JSON Schema at `schemas/species.schema.json`.

### Branch Radius And Taper

Branches default to direct ratio sizing for compatibility:

```toml
radius_ratio = 0.55
radius_model = "ratio"
taper = 0.7
taper_profile = "compound"
```

For terminal fork species, `radius_model = "pipe"` splits child radii across siblings using `pipe_exponent` so fork bases stay more physically coherent. Taper profiles are `linear`, `smooth`, `exponential`, and `compound`.

### Crown Shapes

- `spherical` - Round, spreading crown (oak, maple)
- `conical` - Triangular profile (pine, spruce)
- `hemispherical` - Dome-shaped (palm)
- `flame` - Pointed oval (cypress)
- `columnar` - Tall and narrow (poplar)

### Leaf Geometries

- `polygon` - Actual leaf-shaped mesh, no alpha testing needed
- `cross_billboard` - Two quads at 90°, good balance of quality/performance
- `billboard` - Single quad, cheapest option
- `none` - No leaves (used for lowest LOD)

Leaf shapes (`leaves.shape`, `textures.leaf_shape`) and bark styles (`textures.bark_style`) are listed in `docs/species-schema.md`.

## Output Format

Midori exports glTF 2.0 with:

- Multiple meshes (one per LOD level)
- Predictable node and mesh names such as `<species>_LOD0`
- Separate bark and foliage material primitives when both submeshes are present (inflorescences, fruit, skirt blades and flower spikes share the foliage material through a 2x2 atlas, so the slot count never changes)
- Vertex attributes: `POSITION`, `NORMAL`, `TEXCOORD_0`, `TEXCOORD_1`, `COLOR_0`
- Midori export metadata in glTF extras, including species, seed, and LOD thresholds
- Pivot Painter data encoded in `TEXCOORD_1` and `COLOR_0`
- Geometry-only far LOD crown cards when `crown_impostor` is enabled

### Pivot Painter Data

For wind animation in game engines:

| Attribute | Channel | Data |
|-----------|---------|------|
| `TEXCOORD_1.x` | U | Branch depth (0=trunk, 1=leaf) |
| `TEXCOORD_1.y` | V | Phase offset |
| `COLOR_0.xyz` | RGB | Pivot position (normalized) |
| `COLOR_0.w` | A | Stiffness (0=flexible, 1=rigid) |

## Project Structure

```
midori/
├── crates/
│   ├── midori-core/       # Core generation library
│   ├── midori-cli/        # Command-line interface
│   ├── midori-wasm/       # WebAssembly bindings
│   ├── midori-ffi/        # C FFI for engine plugins
│   ├── midori-contracts/  # FlatBuffers tree-compute wire contract (WIP)
│   ├── midori-ui-domain/  # UI-facing composition helpers (WIP)
│   └── midori-desktop/    # Tauri host (excluded from the workspace)
├── apps/
│   └── desktop/        # React + Tauri workbench (Vite, private jethaforge stack)
├── presets/
│   ├── species/        # Species TOML files
│   ├── nature/         # Nature patch TOML files
│   └── stands/         # Volumetric nature stand TOML files
└── samples/            # Pre-generated sample glTF 2.0 (.glb) assets
```

## Development Checks

Core checks:

```bash
cargo fmt --check
cargo test
```

Workbench checks (`apps/desktop`, private `@jethac/tools-frontend-stack` git dep):

```bash
npm ci
npm run typecheck
npm test
npm run build
```

Run the workbench in dev mode with `npm run dev`; package the Tauri app with `npm run desktop`.

## Library Usage

```rust
use midori_core::{Species, generate_tree, generate_lod_meshes, export_lod_meshes, ExportConfig};
use std::path::Path;

let species = Species::from_file(Path::new("oak.toml")).unwrap();
let tree = generate_tree(&species, 12345);
let lods = generate_lod_meshes(&tree, &species);

export_lod_meshes(&lods, Path::new("tree.glb"), &ExportConfig::default()).unwrap();
```

## License

MIT OR Apache-2.0
