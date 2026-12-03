# PS5 stylized-real foliage: AAA architecture, glTF optics, and Godot 4

This is the reference for the Ghost of Tsushima (GoT) / Pacific Northwest
(PNW) vertical slice. It covers the runtime data produced by `midori-core`,
the exact glTF 2.0 contract, and Godot 4 `spatial` shaders that consume it.
Unity and Unreal importers are intentionally out of scope for this slice.

The companion documents are [`botanical-generators.md`](botanical-generators.md)
(generator families, including `GeneratorFamily::SpaceColonization`),
[`volumetric-stands.md`](volumetric-stands.md) (stand/tile streaming), and
[`species-schema.md`](species-schema.md) (authoring fields).

## 1. PS5 stylized-real foliage architecture

### 1.1 Biological scaffold: space colonization + pipe model

`GeneratorFamily::SpaceColonization` grows a scaffold into a deterministic
attractor cloud rather than placing branches from a fixed recursive recipe.

- Attractors are seeded in crown space. A bud grows toward the attractors in
  its influence radius; attractors inside the kill radius are consumed. The
  result is self-avoiding, phototropic limb structure with readable negative
  space instead of a solid card shell.
- `growth.wind_vector` / `wind_strength` bend the growth direction, while
  `crown_windows` carve spherical view corridors through the crown. The GoT
  oak uses these to keep open, calligraphic forks against the sky.
- Leonardo/pipe-model radius propagation (`growth.pipe_model_exponent`) makes
  every limb radius follow the foliage mass it supports. Branch collars and
  root buttresses (`root_buttress_count`, `root_buttress_flare`,
  `root_buttress_height`, `branch_collar_swell`) are opt-in mesh shaping, so
  legacy species stay byte-identical.
- `gnarl_frequency` / `gnarl_amplitude` add low-frequency limb character;
  `twig_density` controls the fine outer filigree.

The output is still the shared `Tree`, so the ordinary LOD, impostor,
budget, collision, and export paths apply unchanged.

### 1.2 3D-baked bough ortho-atlas (1024 px)

Hero foliage is not a stamped 2D leaf SDF. `bough_baker.rs` builds a small 3D
sprig (curved woody shoot, petioles, 15–48 individually tilted leaves) and
orthographically rasterizes it into synchronized maps at
`textures.bough_resolution` (1024 px by default, 2048 px supported):

| Map | Contents |
|-----|----------|
| `leaf_albedo` | front leaf color + alpha |
| `leaf_back_albedo` | discolorous underside; alpha is locked to the front atlas |
| `leaf_normal` | true tangent-space normal, including leaf curvature and veins |
| `leaf_roughness_transmission` | R=cuticle roughness, G=subsurface thickness/transmission, B=baked micro-AO, A=alpha |

`leaf_card` remains the compatibility foliage atlas. When `bough_baker` is
on, `leaf_card` aliases the baked front albedo, and `generateMaps()` exposes
the optional maps only when present.

### 1.3 `DomedBough` interlocking clusters

`LeafGeometry::DomedBough` replaces flat crossed cards with gently cupped
4–8 triangle arched clusters. Clusters are arranged as overlapping
sub-canopy puffs with per-cluster UV variation and outward-bent canopy
normals. The silhouette stays closed and sculptural while the interiors
retain deep shadow. Each cluster still costs only a handful of triangles, so
a 30k-triangle hero tree carries thousands of leaf silhouettes.

### 1.4 32³ canopy sky visibility

`sky_visibility.rs` splats the leaf cloud into a deterministic 32³
optical-density grid over the crown bounds and integrates density toward
`+Y`. The result is a compact sky-visibility field (1.0 = open sky).

- Meshes bake the field into leaf `COLOR_0.a` (an AO remap with a 0.45
  floor) in the glTF-bound mesh.
- The same volume is exported once as `extras.midori.sky_visibility` with an
  x-fastest u8 payload, so a runtime can upload it as a 32×32×32 3D texture
  instead of recomputing occlusion.
- `canopy.sky_visibility_strength` scales optical depth; zero leaves the
  volume fully visible.

### 1.5 Zero-alpha 3D geometric ground flora

The meadow path emits closed, solid, double-sided meshes with no alpha mask,
no alpha test, and no transparent overdraw. Seven forms are supported:
`Grass`, `Pampas`, `Wildflower`, `Sedge`, `SwordFern`, `Salal`, and
`MossHummock`. Grass uses curved 5–7-vertex tapered/V-ribbed blades at LOD0
and 3-vertex blades at LOD1; pampas carries layered 3D seed plumes; ferns
and salal use radiating fronds/leaf sprays; moss hummocks are solid cushions.

All forms share `MaterialType::GeometricFoliage`, exported as a
`geometric_foliage` material with no `alphaMode` (therefore opaque), and the
WASM prototype metadata reports `is_geometric: true` / `alpha_mode:
"opaque"`.

### 1.6 Ecological niche placement

Scatter points are scored against slope, wetness/drainage, canopy shade from
placed trees, and wind exposure. A layer's `[niche]` ranges multiply into a
0–1 suitability score, so sunlit grassy swells, windy pampas ridges, damp
sedge hollows, shaded fern rings, and flower pockets partition the same tile
without hand-painted masks.

## 2. glTF 2.0 botanical optics contract

### 2.1 Texture and material layout

Hero exports use the existing two-slot material convention:
`materials[0]` = bark, `materials[1]` = leaves. Images are embedded in the
GLB buffer and referenced by name from `extras.midori` for importers that do
not want to infer them from material order.

| Image / field | Color space | Meaning |
|---------------|-------------|---------|
| `bark_albedo` | sRGB | tiled bark base color |
| `bark_normal` | linear | OpenGL +Y tangent normal |
| `leaf_albedo` | sRGB | baked bough front albedo + alpha |
| `leaf_card` | sRGB | compatibility foliage card / baked front alias |
| `leaf_back_albedo` | sRGB | discolorous underside albedo, same alpha as front |
| `leaf_normal` | linear | baked 3D tangent normal; assigned to leaf `normalTexture` |
| `leaf_roughness_transmission` | linear | R=cuticle roughness, G=thickness/transmission, B=micro-AO, A=alpha |
| `bark_coating` | linear | R=moss, G=lichen, B=base dirt, A=255 |

`bark_coating` uses a repeat sampler; bough maps use clamp. Both
`extras.midori.<name>` and `extras.midori.<name>_texture` carry the image
index for `bark_coating`, `leaf_back_albedo`, and
`leaf_roughness_transmission`.

### 2.2 `KHR_materials_diffuse_transmission`

When `leaf_roughness_transmission` is present, the leaf material receives:

```json
{
  "extensions": {
    "KHR_materials_diffuse_transmission": {
      "diffuseTransmissionFactor": 0.48,
      "diffuseTransmissionTexture": { "index": 5 },
      "diffuseTransmissionColorFactor": [1.0, 0.96, 0.88]
    }
  }
}
```

`diffuseTransmissionFactor` comes from `textures.leaf_transmission`
(clamped to 0–1; zero unless `bough_baker` is enabled). The packed texture's
G channel is the authored thickness/transmission signal. Importers that do
not implement the extension can still read the same texture through
`extras.midori.leaf_roughness_transmission` and
`extras.midori.leaf_thickness`.

### 2.3 `extras.midori.sky_visibility`

The root `extras.midori.sky_visibility` object is:

```json
{
  "origin": [min_x, min_y, min_z],
  "extent": [size_x, size_y, size_z],
  "side": 32,
  "encoding": "u8",
  "data": "<base64>"
}
```

`data` is exactly `32 * 32 * 32 = 32768` bytes before base64. Index order is
x-fastest, then z, then y:

```text
index = (y * 32 + z) * 32 + x
```

World position to volume UVW is `(world - origin) / extent`. The byte value
is `round(clamp(visibility, 0, 1) * 255)`. `origin` and `extent` are in
meters in the same coordinate system as the exported mesh.

### 2.4 `COLOR_0` / `TEXCOORD_1` packing

Tree foliage and geometric ground flora intentionally use different vertex
payloads. Do not share a vertex-color decoder between them.

| Stream | Hero tree foliage (`tint_ao`) | Geometric meadow / rainforest |
|--------|-------------------------------|-------------------------------|
| `COLOR_0.r` | linear tint × AO | world height in meters |
| `COLOR_0.g` | linear tint × AO | per-clump variation (0–1) |
| `COLOR_0.b` | linear tint × AO | root-to-tip `height_t` (0 at root, 1 at tip) |
| `COLOR_0.a` | sky visibility after the 0.45-floor AO remap (1.0 if disabled) | stiffness (1 at root, 0 at tip) |
| `TEXCOORD_1.x` | wind phase (Pivot Painter leaf stream) | wind phase in radians |
| `TEXCOORD_1.y` | Pivot Painter depth/flex data | stiffness (duplicate for material convenience) |

The geometric meadow tuple is therefore **(variation, phase, height_t,
stiffness)** when the color and UV streams are read together: `COLOR_0` is
`(height_m, variation, height_t, stiffness)` and `TEXCOORD_1` is
`(phase, stiffness)`. Wind phase must not be read from `COLOR_0.g` in this
layout.

For a geometric primitive, the material metadata is:

```json
{
  "name": "geometric_foliage",
  "doubleSided": true,
  "extras": {
    "midori": {
      "shading_model": "geometric_meadow",
      "zero_alpha": true,
      "wind_phase": "TEXCOORD_1.x",
      "wind_stiffness": "TEXCOORD_1.y"
    }
  }
}
```

There is deliberately no `alphaMode`, no alpha cutoff, and no alpha discard.

## 3. Godot 4 reference shaders

All three shaders use ordinary Godot 4 `spatial` features available to
Forward+ and Mobile. Bind the baked textures with linear/sRGB import flags
matching the table above. The 32³ volume is uploaded as an
`ImageTexture3D` from the base64 bytes in `extras.midori.sky_visibility`;
set `sky_origin` / `sky_extent` from the same object. For glTF imports,
map the image indices to the uniforms once and share them across materials.

### 3.1 Hero tree foliage — backlit SSS, sky visibility, coherent gust

```glsl
shader_type spatial;
render_mode cull_disabled, diffuse_burley, specular_schlick_ggx;

uniform sampler2D leaf_albedo : source_color, filter_linear_mipmap, repeat_disable;
uniform sampler2D leaf_back_albedo : source_color, filter_linear_mipmap, repeat_disable;
uniform sampler2D leaf_roughness_transmission : hint_default_white, filter_linear_mipmap, repeat_disable;
uniform sampler3D sky_visibility : hint_default_white, filter_linear, repeat_disable;
uniform vec3 sky_origin = vec3(0.0);
uniform vec3 sky_extent = vec3(1.0);
uniform vec3 sky_cool_tint : source_color = vec3(0.16, 0.22, 0.28);
uniform vec3 subsurface_color : source_color = vec3(0.72, 0.90, 0.42);
uniform float backlight_strength = 1.15;
uniform vec2 wind_direction = vec2(0.94, 0.34);
uniform float gust_frequency = 0.32;
uniform float gust_speed = 1.35;
uniform float gust_amplitude = 0.055;

varying vec3 v_world_pos;
varying vec2 v_uv2;

void vertex() {
    v_uv2 = UV2;
    vec3 world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
    v_world_pos = world;

    // One coherent travelling wave in world XZ; UV2.y supplies per-leaf phase.
    vec2 dir = normalize(wind_direction);
    float wave = sin(dot(world.xz, dir) * gust_frequency - TIME * gust_speed + UV2.y * 6.2831853);
    float depth = clamp(UV2.x, 0.0, 1.0);
    VERTEX.xz += dir * wave * gust_amplitude * depth;
}

void fragment() {
    vec4 front = texture(leaf_albedo, UV);
    vec4 optics = texture(leaf_roughness_transmission, UV);
    vec3 back = texture(leaf_back_albedo, UV).rgb;

    vec3 uvw = (v_world_pos - sky_origin) / max(sky_extent, vec3(0.001));
    float visibility = texture(sky_visibility, clamp(uvw, vec3(0.0), vec3(1.0))).r;

    ALBEDO = front.rgb * COLOR.rgb;
    ALBEDO *= mix(sky_cool_tint, vec3(1.0), visibility);
    ROUGHNESS = optics.r;
    // COLOR.a already contains the baked visibility AO on hero foliage.
    ALBEDO *= COLOR.a;

    // G is thickness/transmission; the back map supplies the discolorous SSS tint.
    BACKLIGHT = back * optics.g * subsurface_color * backlight_strength;
}
```

On Mobile, reduce `backlight_strength` slightly and keep the volume at 32³;
do not replace it with a screen-space approximation if foliage and clouds
must stay synchronized.

### 3.2 Weathered bark — moss/dirt/lichen on upward world normals

```glsl
shader_type spatial;
render_mode diffuse_burley, specular_schlick_ggx;

uniform sampler2D bark_albedo : source_color, filter_linear_mipmap;
uniform sampler2D bark_normal : hint_normal, filter_linear_mipmap;
uniform sampler2D bark_coating : hint_default_white, filter_linear_mipmap;
uniform vec3 moss_color : source_color = vec3(0.16, 0.27, 0.10);
uniform vec3 lichen_color : source_color = vec3(0.55, 0.58, 0.40);
uniform float dirt_strength = 0.55;
uniform float coating_strength = 1.0;

varying vec3 v_world_normal;

void vertex() {
    v_world_normal = normalize(MODEL_NORMAL_MATRIX * NORMAL);
}

void fragment() {
    vec3 coat = texture(bark_coating, UV).rgb;
    float upward = smoothstep(0.15, 0.80, normalize(v_world_normal).y);

    // R = moss on upward/shaded faces, G = lichen, B = dirt at the root.
    float moss = coat.r * upward * coating_strength;
    float lichen = coat.g * upward * 0.80 * coating_strength;
    float dirt = coat.b * dirt_strength;

    vec3 base = texture(bark_albedo, UV).rgb * COLOR.rgb;
    base *= 1.0 - dirt * 0.45;
    base = mix(base, moss_color, clamp(moss, 0.0, 1.0));
    base = mix(base, lichen_color, clamp(lichen, 0.0, 1.0));

    ALBEDO = base;
    NORMAL_MAP = texture(bark_normal, UV).rgb;
    ROUGHNESS = mix(0.88, 0.97, clamp(max(moss, lichen), 0.0, 1.0));
}
```

`bark_coating.a` is 255 and is reserved; do not use it as transparency.
The world-normal test is what keeps moss off undersides of limbs.

### 3.3 Zero-alpha geometric meadow / rainforest groundcover

```glsl
shader_type spatial;
render_mode cull_disabled, diffuse_burley;

uniform vec3 root_color : source_color = vec3(0.10, 0.20, 0.055);
uniform vec3 tip_color : source_color = vec3(0.52, 0.66, 0.20);
uniform vec2 wind_direction = vec2(0.94, 0.34);
uniform float gust_frequency = 0.45;
uniform float gust_speed = 1.7;
uniform float wind_bend = 0.16;

void vertex() {
    float height_t = clamp(COLOR.b, 0.0, 1.0);
    float stiffness = clamp(COLOR.a, 0.0, 1.0);
    float phase = UV2.x;
    vec3 world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
    vec2 dir = normalize(wind_direction);
    float wave = sin(dot(world.xz, dir) * gust_frequency - TIME * gust_speed + phase);
    float flutter = sin(TIME * 3.1 + phase * 2.0 + height_t * 4.0) * 0.18;
    float bend = (wave + flutter) * wind_bend * height_t * (1.0 - stiffness);
    VERTEX.xz += dir * bend;
}

void fragment() {
    float height_t = clamp(COLOR.b, 0.0, 1.0);
    float variation = COLOR.g;
    ALBEDO = mix(root_color, tip_color, height_t);
    ALBEDO *= 0.90 + variation * 0.20;
    ROUGHNESS = 0.92;
}
```

There is no `ALPHA`, no alpha scissor, and no `discard`. Back faces stay
visible through `cull_disabled`; depth pre-pass/overdraw costs are therefore
the same as opaque static geometry.

## 4. Hero preset catalog and verified PS5 budgets

### 4.1 Species

Measured with `midori generate -s <preset> --seed 42 --lod-preset species`.
"Authored targets" are the preset's `[lod]` target/max values; measured
counts include bark + foliage.

| Preset | Role | Authored targets LOD0/1/2 | Measured tris LOD0/1/2 | Verification |
|--------|------|---------------------------|------------------------|--------------|
| `got_windswept_oak` | space-colonization coastal oak, domed boughs | 30k/12k/2.5k (max 45k/18k/4k) | 38,221 / 17,889 / 3,739 | within GoT 18–45k / 8–18k / 1.5–4k envelope |
| `got_crimson_maple` | terraced crimson maple, domed boughs | 30k/12k/2.5k (max 45k/18k/4k) | 34,338 / 17,079 / 3,507 | within the same GoT envelope |
| `pnw_douglas_fir` | old-growth emergent conifer, needle-spray boughs | 34k/12k/2.6k (max 44k/18k/4k) | 43,351 / 21,435 / 3,343 | LOD0 22–45k and LOD2 2–4k verified; LOD1 above authored max |
| `pnw_western_red_cedar` | fluted cedar, pendulous frond sprays | 34k/12k/2.6k (max 44k/18k/4k) | 43,288 / 22,860 / 3,782 | LOD0 22–45k and LOD2 2–4k verified; LOD1 above authored max |
| `pnw_bigleaf_maple` | moss-draped mid-canopy maple | 34k/12k/2.6k (max 44k/18k/4k) | 37,441 / 16,914 / 2,172 | LOD0 24–45k and LOD2 2–4k verified |

The two PNW conifers currently exceed their authored LOD1 triangle ceiling at
seed 42. That is a preset-tuning issue, not a binding/documentation issue;
the values above are reported rather than hidden. The existing core tests
verify their LOD0/LOD2 ranges and monotonic LOD reduction.

### 4.2 Nature patches

Validated with `midori nature` followed by `midori validate-nature`.

| Preset | Zero-alpha forms | Package proof (seed defaults) |
|--------|------------------|-------------------------------|
| `got_windswept_meadow` — GoT Windswept Meadow (3D Zero-Alpha) | grass, pampas, sedge, wildflower | 24 m tile, 7 layers, 20 prototype LOD meshes, 9,524 instances, 41 binary chunks, validation OK |
| `pnw_rainforest_floor` — PNW Rainforest Floor (3D Zero-Alpha) | sword fern, salal, moss hummock, sedge | 24 m tile, 4 layers, 12 prototype LOD meshes, 12,237 instances, 36 binary chunks, validation OK |

### 4.3 Volumetric stands

Validated with `midori stand --tile-size 64 --tile 0,0` followed by
`midori validate-stand`.

| Preset | Ground RGB | Canopy / floor | 64 m tile proof |
|--------|------------|----------------|-----------------|
| `got_tsushima_meadow` — GoT Tsushima Meadow | `[0.22, 0.25, 0.13]` | GoT oak + crimson maple over `got_windswept_meadow` | 16 stems, 2 library variants, validation OK |
| `pnw_old_growth_rainforest` — PNW Old-Growth Rainforest | `[0.14, 0.11, 0.08]` | Douglas fir + western red cedar emergents, bigleaf maple mid-canopy, `pnw_rainforest_floor` | 21 stems, 3 library variants, validation OK |

Stand export budgets default to 40,000 / 4,000 / 200 triangles for the
merged Stand LOD0/1/2 meshes; individual hero trees retain the LOD budgets
above and are instanced through the stand library.