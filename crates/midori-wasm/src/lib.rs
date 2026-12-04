//! WebAssembly bindings for Midori tree generator.
//!
//! This crate provides a WebAssembly interface for using Midori in web browsers
//! and other WASM-compatible environments. It wraps the core functionality
//! from midori-core with wasm-bindgen bindings.
//!
//! # Features
//!
//! - Generate trees directly in the browser
//! - Multiple LOD levels for efficient rendering (driven by the species' `[lod]` config)
//! - Species parameters round-trip between JSON (editors) and TOML (document authority)
//! - glTF 2.0 export as single-file GLB or `.gltf` + `.bin` parts

use midori_core::{
    ExportConfig, ExportMetadata, FoliageRenderMode, GenerationBudget, GenerationError,
    GeneratorFamily, GroundcoverKind, Mesh, NatureExportManifest, NaturePatch, NatureStand,
    RgbaTexture, ScatterSet, Species, SpeciesError, SpeciesFieldError, StandTileStats, TextureSet,
    estimate_tree, export_lod_meshes_to_bytes, export_lod_meshes_to_parts,
    generate_stand_preview_in_memory, generate_tree as core_generate_tree,
    lod::{
        LodGenerationConfig, generate_lod_meshes_with_config, generate_lod_meshes_with_foliage_mode,
    },
};
use std::collections::BTreeMap;
use wasm_bindgen::prelude::*;

/// Structured error thrown to JS callers.
///
/// The thrown value is a real `Error` (so `err.message` and
/// `error instanceof Error` work in TypeScript), with extra properties:
/// `kind` categorizes the failure (`"input" | "validation" | "generation" |
/// "export" | "internal"`), and `fields` — present on `"validation"` errors —
/// is `[{ field, message }]` with `field` the dotted species path so editors
/// can highlight the offending control.
fn js_error(kind: &str, message: impl std::fmt::Display) -> JsValue {
    js_error_with_fields(kind, message, Vec::new())
}

fn js_error_with_fields(
    kind: &str,
    message: impl std::fmt::Display,
    fields: Vec<SpeciesFieldError>,
) -> JsValue {
    let err = js_sys::Error::new(&message.to_string());
    let _ = js_sys::Reflect::set(&err, &"kind".into(), &JsValue::from_str(kind));
    if !fields.is_empty()
        && let Ok(value) = serde_wasm_bindgen::to_value(&fields)
    {
        let _ = js_sys::Reflect::set(&err, &"fields".into(), &value);
    }
    err.into()
}

fn species_js_error(e: &SpeciesError) -> JsValue {
    match e {
        SpeciesError::Validation(fields) => js_error_with_fields("validation", e, fields.clone()),
        SpeciesError::Parse(_) | SpeciesError::Io(_) => js_error("input", e),
    }
}

fn generation_js_error(e: &GenerationError) -> JsValue {
    js_error("generation", e)
}

/// Initialize panic hook for better error messages in WASM.
#[wasm_bindgen(start)]
pub fn init() {
    console_error_panic_hook::set_once();
}

/// Tree generator that holds a parsed species definition.
///
/// Create a generator from a TOML string, then use it to generate
/// trees with different seeds.
#[wasm_bindgen]
pub struct MidoriGenerator {
    species: Species,
}

/// Nature patch generator that holds a parsed NaturePatch definition.
#[wasm_bindgen]
pub struct MidoriNatureGenerator {
    patch: NaturePatch,
}

#[wasm_bindgen]
impl MidoriGenerator {
    /// Create a new generator from a TOML species definition string.
    #[wasm_bindgen(constructor)]
    pub fn new(toml: &str) -> Result<MidoriGenerator, JsValue> {
        let species = Species::from_toml(toml).map_err(|e| species_js_error(&e))?;
        Ok(Self { species })
    }

    /// Create a new generator from a species JSON object.
    ///
    /// Accepts the same shape produced by `toJson()`, so editors can mutate the
    /// object and round-trip it through the engine for validation.
    #[wasm_bindgen(js_name = fromJson)]
    pub fn from_json(value: JsValue) -> Result<MidoriGenerator, JsValue> {
        let species = serde_wasm_bindgen::from_value::<Species>(value)
            .map_err(|e| js_error("input", format_args!("Invalid species: {e}")))?;
        species.validate().map_err(|e| species_js_error(&e))?;
        Ok(Self { species })
    }

    /// Return the species definition as a plain JS object.
    ///
    /// All defaulted fields are present in the output, so editors can render
    /// every parameter without knowing the defaults.
    #[wasm_bindgen(js_name = toJson)]
    pub fn to_json(&self) -> Result<JsValue, JsValue> {
        serde_wasm_bindgen::to_value(&self.species)
            .map_err(|e| js_error("internal", format_args!("Serialization error: {e}")))
    }

    /// Serialize the species definition back to TOML.
    #[wasm_bindgen(js_name = toToml)]
    pub fn to_toml(&self) -> Result<String, JsValue> {
        toml::to_string_pretty(&self.species)
            .map_err(|e| js_error("internal", format_args!("TOML serialization error: {e}")))
    }

    /// Get the species name.
    #[wasm_bindgen(getter)]
    pub fn name(&self) -> String {
        self.species.species.name.clone()
    }

    /// Get parsed species metadata for editor/tooling use.
    #[wasm_bindgen]
    pub fn metadata(&self) -> Result<JsValue, JsValue> {
        let metadata = SpeciesMetadata::from_species(&self.species);
        serde_wasm_bindgen::to_value(&metadata)
            .map_err(|e| js_error("internal", format_args!("Serialization error: {e}")))
    }

    /// Generate a tree and return mesh data as a JavaScript object.
    ///
    /// Returns an object containing all LOD levels with their mesh data.
    #[wasm_bindgen]
    pub fn generate(&self, seed: u64) -> Result<JsValue, JsValue> {
        let tree = self.generate_tree(seed)?;
        let lods = self.generate_lods(&tree)?;

        // Convert to JS-friendly format
        let result = MeshOutput::from_lods(&lods);
        serde_wasm_bindgen::to_value(&result)
            .map_err(|e| js_error("internal", format_args!("Serialization error: {e}")))
    }

    /// Generate a tree in closed opaque low-poly foliage mode (zero alpha cutout).
    #[wasm_bindgen(js_name = generateOpaque)]
    pub fn generate_opaque(&self, seed: u64) -> Result<JsValue, JsValue> {
        let tree = self.generate_tree(seed)?;
        let lod_config = LodGenerationConfig::from_species(&self.species);
        let lods = generate_lod_meshes_with_foliage_mode(
            &tree,
            &self.species,
            &lod_config,
            FoliageRenderMode::Opaque,
        );
        let result = MeshOutput::from_lods(&lods);
        serde_wasm_bindgen::to_value(&result)
            .map_err(|e| js_error("internal", format_args!("Serialization error: {e}")))
    }

    /// Export tree as GLB binary data in opaque foliage mode (zero alpha materials).
    #[wasm_bindgen(js_name = exportGlbOpaque)]
    pub fn export_glb_opaque(
        &self,
        seed: u64,
        embed_textures: bool,
    ) -> Result<js_sys::Uint8Array, JsValue> {
        let tree = self.generate_tree(seed)?;
        let lod_config = LodGenerationConfig::from_species(&self.species);
        let lods = generate_lod_meshes_with_foliage_mode(
            &tree,
            &self.species,
            &lod_config,
            FoliageRenderMode::Opaque,
        );
        let mut config = self.export_config(embed_textures);
        config.opaque_foliage = true;
        config.metadata = Some(ExportMetadata {
            species_name: self.species.species.name.clone(),
            scientific_name: self.species.latin_name().to_string(),
            seed: Some(seed),
            lod_screen_heights: lods.meshes.iter().map(|m| m.screen_height).collect(),
        });
        let glb_bytes = export_lod_meshes_to_bytes(&lods, &config)
            .map_err(|e| js_error("export", format_args!("Export error: {e}")))?;
        let array = js_sys::Uint8Array::new_with_length(glb_bytes.len() as u32);
        array.copy_from(&glb_bytes);
        Ok(array)
    }

    /// Export tree as separate `.gltf` JSON + `.bin` parts in opaque foliage mode.
    #[wasm_bindgen(js_name = exportGltfOpaque)]
    pub fn export_gltf_opaque(
        &self,
        seed: u64,
        bin_name: &str,
        embed_textures: bool,
    ) -> Result<JsValue, JsValue> {
        let tree = self.generate_tree(seed)?;
        let lod_config = LodGenerationConfig::from_species(&self.species);
        let lods = generate_lod_meshes_with_foliage_mode(
            &tree,
            &self.species,
            &lod_config,
            FoliageRenderMode::Opaque,
        );
        let mut config = self.export_config(embed_textures);
        config.opaque_foliage = true;
        let (gltf, bin) = export_lod_meshes_to_parts(&lods, bin_name, &config)
            .map_err(|e| js_error("export", format_args!("Export error: {e}")))?;
        let result = js_sys::Object::new();
        let gltf_array = js_sys::Uint8Array::new_with_length(gltf.len() as u32);
        gltf_array.copy_from(&gltf);
        let bin_array = js_sys::Uint8Array::new_with_length(bin.len() as u32);
        bin_array.copy_from(&bin);
        js_sys::Reflect::set(&result, &"gltf".into(), &gltf_array)?;
        js_sys::Reflect::set(&result, &"bin".into(), &bin_array)?;
        Ok(result.into())
    }

    /// Generate only a specific LOD level.
    #[wasm_bindgen]
    pub fn generate_lod(&self, seed: u64, lod_level: u32) -> Result<JsValue, JsValue> {
        let tree = self.generate_tree(seed)?;
        let lods = self.generate_lods(&tree)?;

        if let Some(lod) = lods.get(lod_level) {
            let result = SingleMeshOutput::from_mesh(&lod.mesh, &lod.name);
            serde_wasm_bindgen::to_value(&result)
                .map_err(|e| js_error("internal", format_args!("Serialization error: {e}")))
        } else {
            Err(js_error(
                "input",
                format_args!("LOD level {lod_level} not found"),
            ))
        }
    }

    /// Get generation statistics without full mesh data.
    ///
    /// Useful for previewing tree complexity before generating full mesh.
    #[wasm_bindgen]
    pub fn get_stats(&self, seed: u64) -> Result<JsValue, JsValue> {
        let tree = self.generate_tree(seed)?;

        let stats = TreeStats {
            stem_count: tree.stems.len() as u32,
            branch_count: tree.stems.iter().filter(|stem| stem.level > 0).count() as u32,
            leaf_count: tree.leaves.len() as u32,
            bounds_min: [tree.bounds.min.x, tree.bounds.min.y, tree.bounds.min.z],
            bounds_max: [tree.bounds.max.x, tree.bounds.max.y, tree.bounds.max.z],
        };

        serde_wasm_bindgen::to_value(&stats)
            .map_err(|e| js_error("internal", format_args!("Serialization error: {e}")))
    }

    /// Export tree as GLB binary data.
    ///
    /// Returns a Uint8Array containing the complete GLB file. When
    /// `embed_textures` is true the species' generated material maps (bark
    /// albedo+normal, leaf card) are embedded; baked impostor atlases are
    /// always embedded when a LOD uses `crown_impostor`.
    #[wasm_bindgen]
    pub fn export_glb(
        &self,
        seed: u64,
        embed_textures: bool,
    ) -> Result<js_sys::Uint8Array, JsValue> {
        let tree = self.generate_tree(seed)?;
        let lods = self.generate_lods(&tree)?;

        // Export to GLB bytes
        let mut config = self.export_config(embed_textures);
        config.metadata = Some(ExportMetadata {
            species_name: self.species.species.name.clone(),
            scientific_name: self.species.latin_name().to_string(),
            seed: Some(seed),
            lod_screen_heights: lods
                .meshes
                .iter()
                .map(|lod_mesh| lod_mesh.screen_height)
                .collect(),
        });
        let glb_bytes = export_lod_meshes_to_bytes(&lods, &config)
            .map_err(|e| js_error("export", format_args!("Export error: {e}")))?;

        // Convert to JS Uint8Array
        let array = js_sys::Uint8Array::new_with_length(glb_bytes.len() as u32);
        array.copy_from(&glb_bytes);
        Ok(array)
    }

    /// Export tree as separate `.gltf` JSON + `.bin` parts.
    ///
    /// `bin_name` is written into the glTF buffer URI. Returns an object with
    /// `gltf` and `bin` Uint8Array fields. Embedded images ride inside `.bin`
    /// via bufferView references.
    #[wasm_bindgen(js_name = exportGltf)]
    pub fn export_gltf(
        &self,
        seed: u64,
        bin_name: &str,
        embed_textures: bool,
    ) -> Result<JsValue, JsValue> {
        let tree = self.generate_tree(seed)?;
        let lods = self.generate_lods(&tree)?;

        let config = self.export_config(embed_textures);
        let (gltf, bin) = export_lod_meshes_to_parts(&lods, bin_name, &config)
            .map_err(|e| js_error("export", format_args!("Export error: {e}")))?;

        let result = js_sys::Object::new();
        let gltf_array = js_sys::Uint8Array::new_with_length(gltf.len() as u32);
        gltf_array.copy_from(&gltf);
        let bin_array = js_sys::Uint8Array::new_with_length(bin.len() as u32);
        bin_array.copy_from(&bin);
        js_sys::Reflect::set(&result, &"gltf".into(), &gltf_array)?;
        js_sys::Reflect::set(&result, &"bin".into(), &bin_array)?;
        Ok(result.into())
    }

    /// Generate the species' material maps.
    ///
    /// Returns `{ bark_albedo, bark_normal, leaf_card }` plus the opt-in
    /// `leaf_normal`, `leaf_back_albedo`, `leaf_roughness_transmission`, and
    /// `bark_coating` maps whenever the species bakes them. Each is a
    /// `GeneratedMap`: `png` carries PNG bytes for blob URLs and file
    /// inspection; `rgba` carries the same image as `{ data, width, height }`
    /// raw RGBA8 (top row first — the glTF/`TextureSource` V convention) for
    /// hosts that upload textures directly to the GPU. One `TextureSet` bake
    /// serves both encodings; `data`/`png` cross as Uint8Arrays.
    ///
    /// Deterministic for the species' `[textures]` parameters. The browser
    /// has no filesystem, so file-slot overrides are ignored here (procedural
    /// maps are used); native hosts resolve slots via `TextureSet::resolve`.
    /// Create a generator with an optional `[states.<name>]` overlay applied.
    #[wasm_bindgen(js_name = fromTomlWithState)]
    pub fn from_toml_with_state(
        toml: &str,
        state: Option<String>,
    ) -> Result<MidoriGenerator, JsValue> {
        let species = Species::from_toml_with_state(toml, state.as_deref())
            .map_err(|e| js_error("input", format_args!("Species parse error: {e}")))?;
        Ok(Self { species })
    }

    /// Sorted list of `[states.<name>]` names declared on this species document.
    #[wasm_bindgen(js_name = stateNames)]
    pub fn state_names(&self) -> Result<JsValue, JsValue> {
        let names: Vec<&str> = self.species.state_names();
        serde_wasm_bindgen::to_value(&names)
            .map_err(|e| js_error("internal", format_args!("Serialization error: {e}")))
    }

    #[wasm_bindgen(js_name = generateMaps)]
    pub fn generate_maps(&self) -> Result<JsValue, JsValue> {
        let textures = TextureSet::generate(&self.species);
        let result = MapsOutput {
            bark_albedo: GeneratedMap::strict(&textures.bark_albedo)?,
            bark_normal: GeneratedMap::strict(&textures.bark_normal)?,
            leaf_card: GeneratedMap::strict(&textures.leaf_card)?,
            upper_bark_albedo: textures
                .upper_bark_albedo
                .as_ref()
                .map(GeneratedMap::strict)
                .transpose()?,
            upper_bark_normal: textures
                .upper_bark_normal
                .as_ref()
                .map(GeneratedMap::strict)
                .transpose()?,
            organ_albedo: textures
                .organ_albedo
                .as_ref()
                .map(GeneratedMap::strict)
                .transpose()?,
            leaf_normal: textures
                .leaf_normal
                .as_ref()
                .map(GeneratedMap::strict)
                .transpose()?,
            leaf_back_albedo: textures
                .leaf_back_albedo
                .as_ref()
                .map(GeneratedMap::strict)
                .transpose()?,
            leaf_roughness_transmission: textures
                .leaf_roughness_transmission
                .as_ref()
                .map(GeneratedMap::strict)
                .transpose()?,
            bark_coating: textures
                .bark_coating
                .as_ref()
                .map(GeneratedMap::strict)
                .transpose()?,
        };
        serde_wasm_bindgen::to_value(&result)
            .map_err(|e| js_error("internal", format_args!("Serialization error: {e}")))
    }

    /// Generate a tree under the default [`GenerationBudget`].
    ///
    /// The estimate is checked first so pathological species are refused
    /// before spending any time, then the real stem/leaf counts are enforced
    /// during generation. Both failures throw a `"generation"` error.
    fn generate_tree(&self, seed: u64) -> Result<midori_core::Tree, JsValue> {
        let budget = GenerationBudget::default();
        budget
            .check_estimate(&estimate_tree(&self.species))
            .map_err(|e| generation_js_error(&e))?;
        core_generate_tree(&self.species, seed).map_err(|e| generation_js_error(&e))
    }

    /// Estimate worst-case generation cost (`{ max_stems, max_leaves }`)
    /// without generating — lets the editor warn or refuse cheaply.
    #[wasm_bindgen(js_name = estimateGeneration)]
    pub fn estimate_generation(&self) -> Result<JsValue, JsValue> {
        serde_wasm_bindgen::to_value(&estimate_tree(&self.species))
            .map_err(|e| js_error("internal", format_args!("Serialization error: {e}")))
    }

    fn export_config(&self, embed_textures: bool) -> ExportConfig {
        ExportConfig {
            textures: embed_textures.then(|| TextureSet::generate(&self.species)),
            leaf_roughness: self.species.canopy.roughness,
            organ_roughness: self
                .species
                .inflorescence
                .as_ref()
                .and_then(|i| i.roughness),
            ..ExportConfig::default()
        }
    }

    fn generate_lods(&self, tree: &midori_core::Tree) -> Result<midori_core::LodMeshSet, JsValue> {
        let lod_config = LodGenerationConfig::from_species(&self.species);
        let lods = generate_lod_meshes_with_config(tree, &self.species, &lod_config);
        let stats = lods.total_stats();
        GenerationBudget::default()
            .check_mesh_stats(stats.vertex_count as usize, stats.triangle_count as usize)
            .map_err(|e| generation_js_error(&e))?;
        Ok(lods)
    }
}

#[wasm_bindgen]
impl MidoriNatureGenerator {
    /// Create a new nature generator from a TOML NaturePatch definition string.
    #[wasm_bindgen(constructor)]
    pub fn new(toml: &str) -> Result<MidoriNatureGenerator, JsValue> {
        let patch = NaturePatch::from_toml(toml)
            .map_err(|e| js_error("input", format_args!("Nature patch error: {e}")))?;
        Ok(Self { patch })
    }

    /// Get the patch display name.
    #[wasm_bindgen(getter)]
    pub fn name(&self) -> String {
        self.patch.asset.name.clone()
    }

    /// Generate terrain, prototype, scatter, and manifest data for browser preview.
    #[wasm_bindgen]
    pub fn preview(
        &self,
        preview_resolution: u32,
        scatter_chunk_size: f32,
    ) -> Result<JsValue, JsValue> {
        if preview_resolution < 2 {
            return Err(js_error("input", "preview resolution must be at least 2"));
        }
        if scatter_chunk_size <= 0.0 || !scatter_chunk_size.is_finite() {
            return Err(js_error(
                "input",
                "scatter chunk size must be a positive finite number",
            ));
        }

        let field = self.patch.terrain_field();
        let terrain_mesh = field.build_preview_mesh(preview_resolution);
        let terrain = MeshPreviewOutput::from_mesh(&terrain_mesh, "terrain_tile");
        let surface_res = preview_resolution.clamp(128, 256);
        let (albedo_tex, normal_tex) = field.bake_preview_surface_maps(surface_res);
        let terrain_albedo = RgbaOutput::from(&albedo_tex);
        let terrain_normal = RgbaOutput::from(&normal_tex);
        let prototypes: Vec<NaturePrototypeOutput> = self
            .patch
            .generate_groundcover_prototypes()
            .into_iter()
            .enumerate()
            .map(|(index, prototype)| {
                let layer = self.patch.groundcover.layers.get(index);
                let is_geometric = prototype.lods.iter().any(|lod| {
                    lod.mesh.submeshes.iter().any(|submesh| {
                        submesh.material == midori_core::MaterialType::GeometricFoliage
                    })
                });
                let uses_alpha = prototype.lods.iter().any(|lod| {
                    lod.mesh.submeshes.iter().any(|submesh| {
                        matches!(
                            submesh.material,
                            midori_core::MaterialType::Leaves
                                | midori_core::MaterialType::Organ
                                | midori_core::MaterialType::Impostor
                        )
                    })
                });
                NaturePrototypeOutput {
                    name: prototype.name,
                    kind: groundcover_kind_name(prototype.kind).to_string(),
                    uses_card_atlas: layer.is_some_and(|l| l.cards.is_some()),
                    is_geometric,
                    alpha_mode: if uses_alpha { "masked" } else { "opaque" },
                    color_base: layer
                        .map(|l| l.color_base.clone())
                        .filter(|c| !c.is_empty()),
                    color_tip: layer.map(|l| l.color_tip.clone()).filter(|c| !c.is_empty()),
                    lods: prototype
                        .lods
                        .into_iter()
                        .map(|lod| MeshPreviewOutput::from_mesh(&lod.mesh, &lod.name))
                        .collect(),
                }
            })
            .collect();
        let prototype_count = prototypes.len() as u32;
        let scatter_sets = self.patch.generate_scatter_sets(scatter_chunk_size);
        let scatter_instance_count = scatter_sets
            .iter()
            .flat_map(|set| &set.chunks)
            .map(|chunk| chunk.instances.len())
            .sum::<usize>() as u32;
        let card_atlas = self.patch.card_atlas().map(|atlas| {
            GeneratedMap::lossy_png(&RgbaTexture {
                width: atlas.image.width(),
                height: atlas.image.height(),
                pixels: atlas.image.into_raw(),
            })
        });
        let manifest = self.patch.export_manifest(preview_resolution);
        let result = NaturePreviewOutput {
            manifest,
            biome: self.patch.patch.biome.clone(),
            wind: self.patch.wind.clone(),
            terrain,
            terrain_albedo,
            terrain_normal,
            prototypes,
            scatter_sets,
            card_atlas,
            stats: NaturePreviewStats {
                tile_size: self.patch.patch.size,
                terrain_vertex_count: terrain_mesh.vertex_count() as u32,
                terrain_triangle_count: terrain_mesh.triangle_count() as u32,
                prototype_count,
                scatter_instance_count,
            },
        };

        serde_wasm_bindgen::to_value(&result)
            .map_err(|e| js_error("internal", format_args!("Serialization error: {e}")))
    }
}

/// Quick generation without creating a generator instance.
///
/// Convenience function for one-off tree generation.
#[wasm_bindgen]
pub fn generate_tree_from_toml(toml: &str, seed: u64) -> Result<JsValue, JsValue> {
    let generator = MidoriGenerator::new(toml)?;
    generator.generate(seed)
}

/// Convenience function for one-off nature preview generation.
#[wasm_bindgen]
pub fn generate_nature_preview_from_toml(
    toml: &str,
    preview_resolution: u32,
    scatter_chunk_size: f32,
) -> Result<JsValue, JsValue> {
    let generator = MidoriNatureGenerator::new(toml)?;
    generator.preview(preview_resolution, scatter_chunk_size)
}

/// Generate an in-memory volumetric nature stand preview (ground + Stand LOD 0/1/2 + stats).
///
/// `species_tomls_json` is a JSON object mapping species preset paths
/// (e.g. `"presets/species/wa_slender_banksia.toml"`) to their raw TOML strings.
#[wasm_bindgen]
pub fn generate_stand_preview_from_toml(
    stand_toml: &str,
    species_tomls_json: &str,
    tile_size_m: f32,
    include_track: bool,
    ground_r: f32,
    ground_g: f32,
    ground_b: f32,
) -> Result<JsValue, JsValue> {
    let stand = NatureStand::from_toml(stand_toml)
        .map_err(|e| js_error("input", format_args!("Stand parse error: {e}")))?;
    let parsed_js = js_sys::JSON::parse(species_tomls_json)
        .map_err(|e| js_error("input", format_args!("Species map JSON parse error: {e:?}")))?;
    let raw_map: BTreeMap<String, String> = serde_wasm_bindgen::from_value(parsed_js)
        .map_err(|e| js_error("input", format_args!("Species map JSON error: {e}")))?;

    let mut species_map: BTreeMap<(String, Option<String>), Species> = BTreeMap::new();
    for stratum in &stand.strata {
        for sp_entry in &stratum.species {
            let key = (sp_entry.preset.clone(), sp_entry.state.clone());
            if species_map.contains_key(&key) {
                continue;
            }
            let Some(raw_toml) = raw_map.get(&sp_entry.preset) else {
                return Err(js_error(
                    "input",
                    format_args!("Missing bundled species preset {:?}", sp_entry.preset),
                ));
            };
            let parsed = Species::from_toml_with_state(raw_toml, sp_entry.state.as_deref())
                .map_err(|e| {
                    js_error(
                        "input",
                        format_args!("Species {:?} parse error: {e}", sp_entry.preset),
                    )
                })?;
            species_map.insert(key, parsed);
        }
    }

    let preview = generate_stand_preview_in_memory(
        &stand,
        &species_map,
        tile_size_m.clamp(16.0, 128.0),
        include_track,
        [ground_r, ground_g, ground_b],
    )
    .map_err(|e| js_error("generation", format_args!("Stand generation error: {e}")))?;

    let is_geometric = stand
        .meadow_strata
        .iter()
        .any(|meadow| meadow.layer.geometry.is_some());
    let instances: Vec<StandPreviewInstanceOutput> = preview
        .instances
        .iter()
        .map(|instance| StandPreviewInstanceOutput {
            preset: instance.preset.clone(),
            state: instance.state.clone(),
            stratum: instance.stratum.clone(),
            seed: instance.seed as u32,
            position: instance.position,
            yaw: instance.yaw,
            scale: instance.scale,
            height_m: instance.height_m,
            is_dead: instance.is_dead,
        })
        .collect();
    let meadow_prototypes: Vec<NaturePrototypeOutput> = preview
        .meadow_prototypes
        .iter()
        .map(|prototype| NaturePrototypeOutput {
            name: prototype.name.clone(),
            kind: groundcover_kind_name(prototype.kind).to_string(),
            uses_card_atlas: false,
            is_geometric: prototype.is_geometric,
            alpha_mode: "opaque",
            color_base: Some(prototype.color_base.clone()),
            color_tip: Some(prototype.color_tip.clone()),
            lods: prototype
                .lods
                .iter()
                .map(|lod| MeshPreviewOutput::from_mesh(&lod.mesh, &lod.name))
                .collect(),
        })
        .collect();
    let meadow_scatter: Vec<StandMeadowScatterOutput> = preview
        .meadow_scatter
        .iter()
        .map(|set| StandMeadowScatterOutput {
            layer_name: set.stratum.clone(),
            kind: stand
                .meadow_strata
                .get(set.stratum_index)
                .map(|meadow| groundcover_kind_name(meadow.layer.kind).to_string())
                .unwrap_or_default(),
            instances: set
                .instances
                .iter()
                .map(|instance| ScatterInstanceOutput {
                    position: instance.position,
                    yaw: instance.yaw,
                    height: instance.height,
                    width: instance.width,
                    phase: instance.phase,
                    color_variation: instance.color_variation,
                })
                .collect(),
        })
        .collect();
    let out = StandPreviewOutput {
        name: preview.name,
        biome: preview.biome,
        tile_size_m: preview.tile_size_m,
        ground: MeshPreviewOutput::from_mesh(&preview.ground_mesh, "stand_ground"),
        lod0: MeshPreviewOutput::from_mesh(&preview.lod0_mesh, "stand_lod0"),
        lod1: MeshPreviewOutput::from_mesh(&preview.lod1_mesh, "stand_lod1"),
        lod2: MeshPreviewOutput::from_mesh(&preview.lod2_mesh, "stand_lod2"),
        is_geometric,
        alpha_mode: if is_geometric { "opaque" } else { "masked" },
        stats: preview.stats,
        instances,
        meadow_prototypes,
        meadow_scatter,
    };
    serde_wasm_bindgen::to_value(&out)
        .map_err(|e| js_error("internal", format_args!("Serialization error: {e}")))
}

/// Browser preview output for a volumetric NatureStand.
#[derive(serde::Serialize)]
struct StandPreviewOutput {
    name: String,
    biome: String,
    tile_size_m: f32,
    ground: MeshPreviewOutput,
    lod0: MeshPreviewOutput,
    lod1: MeshPreviewOutput,
    lod2: MeshPreviewOutput,
    /// True when the stand contributes zero-alpha geometric meadow strata.
    is_geometric: bool,
    /// Alpha mode for those geometric strata (`"opaque"` when present).
    alpha_mode: &'static str,
    stats: StandTileStats,
    instances: Vec<StandPreviewInstanceOutput>,
    meadow_prototypes: Vec<NaturePrototypeOutput>,
    meadow_scatter: Vec<StandMeadowScatterOutput>,
}

/// One ecologically placed tree instance for GPU instancing in the browser.
#[derive(serde::Serialize)]
struct StandPreviewInstanceOutput {
    preset: String,
    state: Option<String>,
    stratum: String,
    seed: u32,
    position: [f32; 3],
    yaw: f32,
    scale: f32,
    height_m: f32,
    is_dead: bool,
}

/// Geometric meadow placements for one stand stratum.
#[derive(serde::Serialize)]
struct StandMeadowScatterOutput {
    layer_name: String,
    kind: String,
    instances: Vec<ScatterInstanceOutput>,
}

/// One geometric meadow clump placement for GPU instancing.
#[derive(serde::Serialize)]
struct ScatterInstanceOutput {
    position: [f32; 3],
    yaw: f32,
    height: f32,
    width: f32,
    phase: f32,
    color_variation: f32,
}

// Serializable output structures

/// Browser preview output for a NaturePatch.
#[derive(serde::Serialize)]
struct NaturePreviewOutput {
    manifest: NatureExportManifest,
    biome: String,
    wind: midori_core::WindParams,
    terrain: MeshPreviewOutput,
    terrain_albedo: RgbaOutput,
    terrain_normal: RgbaOutput,
    prototypes: Vec<NaturePrototypeOutput>,
    scatter_sets: Vec<ScatterSet>,
    #[serde(skip_serializing_if = "Option::is_none")]
    card_atlas: Option<GeneratedMap>,
    stats: NaturePreviewStats,
}

/// Groundcover prototype plus LOD meshes for preview.
#[derive(serde::Serialize)]
struct NaturePrototypeOutput {
    name: String,
    kind: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    uses_card_atlas: bool,
    /// True for zero-alpha 3D geometric meadow/rainforest prototypes.
    is_geometric: bool,
    /// Material alpha mode: `"opaque"` for geometric forms, otherwise
    /// `"masked"` (or `"opaque"` for solid rock/log prototypes).
    alpha_mode: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    color_base: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    color_tip: Option<String>,
    lods: Vec<MeshPreviewOutput>,
}

/// Mesh output used by the nature preview path.
#[derive(serde::Serialize)]
struct MeshPreviewOutput {
    name: String,
    vertices: VertexData,
    indices: Vec<u32>,
    submeshes: Vec<SubmeshOutput>,
    vertex_count: u32,
    triangle_count: u32,
}

/// Nature preview stats for UI overlays and smoke checks.
#[derive(serde::Serialize)]
struct NaturePreviewStats {
    tile_size: f32,
    terrain_vertex_count: u32,
    terrain_triangle_count: u32,
    prototype_count: u32,
    scatter_instance_count: u32,
}

/// Complete mesh output containing all LOD levels.
#[derive(serde::Serialize)]
struct MeshOutput {
    lods: Vec<LodOutput>,
    /// Baked 32³ canopy sky-visibility volume (present only when the species
    /// enables `canopy.sky_visibility`).
    #[serde(skip_serializing_if = "Option::is_none")]
    sky_visibility: Option<SkyVisibilityOutput>,
}

/// Compact canopy optical-depth volume for WebGL upload. `data` is the
/// x-fastest u8 visibility grid encoded as base64.
#[derive(serde::Serialize)]
struct SkyVisibilityOutput {
    origin: [f32; 3],
    extent: [f32; 3],
    side: u32,
    encoding: &'static str,
    data: String,
}

impl From<&midori_core::SkyVisibilityVolume> for SkyVisibilityOutput {
    fn from(volume: &midori_core::SkyVisibilityVolume) -> Self {
        Self {
            origin: [volume.origin.x, volume.origin.y, volume.origin.z],
            extent: [volume.extent.x, volume.extent.y, volume.extent.z],
            side: volume.side,
            encoding: "u8",
            data: volume.to_base64(),
        }
    }
}

/// Single LOD level output.
#[derive(serde::Serialize)]
struct LodOutput {
    index: u32,
    name: String,
    vertices: VertexData,
    indices: Vec<u32>,
    submeshes: Vec<SubmeshOutput>,
    /// Baked impostor atlas as a `GeneratedMap` (absent unless crown_impostor).
    #[serde(skip_serializing_if = "Option::is_none")]
    impostor_atlas: Option<GeneratedMap>,
    vertex_count: u32,
    triangle_count: u32,
    branch_count: u32,
    leaf_count: u32,
    screen_height: f32,
}

/// A material range over the index buffer.
#[derive(serde::Serialize)]
struct SubmeshOutput {
    index_start: u32,
    index_count: u32,
    material: &'static str,
}

/// Raw RGBA8 image: `{ data, width, height }`, row-major, top row first
/// (v = 0 at the top — the glTF UV origin). `data` crosses the boundary as
/// a Uint8Array.
#[derive(serde::Serialize)]
struct RgbaOutput {
    #[serde(serialize_with = "serialize_bytes")]
    data: Vec<u8>,
    width: u32,
    height: u32,
}

impl From<&RgbaTexture> for RgbaOutput {
    fn from(tex: &RgbaTexture) -> Self {
        Self {
            data: tex.pixels.clone(),
            width: tex.width,
            height: tex.height,
        }
    }
}

/// A generated image in both encodings: `png` for blob URLs and file
/// inspection, `rgba` for direct GPU texture upload.
#[derive(serde::Serialize)]
struct GeneratedMap {
    /// PNG-encoded bytes (absent only if encoding failed — the atlas path
    /// tolerates it, `generateMaps` does not).
    #[serde(
        skip_serializing_if = "Option::is_none",
        serialize_with = "serialize_opt_bytes"
    )]
    png: Option<Vec<u8>>,
    rgba: RgbaOutput,
}

fn serialize_bytes<S: serde::Serializer>(bytes: &[u8], serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_bytes(bytes)
}

fn serialize_opt_bytes<S: serde::Serializer>(
    bytes: &Option<Vec<u8>>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    struct ByteSlice<'a>(&'a [u8]);
    impl serde::Serialize for ByteSlice<'_> {
        fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            serializer.serialize_bytes(self.0)
        }
    }
    match bytes {
        Some(b) => serializer.serialize_some(&ByteSlice(b)),
        None => serializer.serialize_none(),
    }
}

impl GeneratedMap {
    /// Both encodings; PNG encode failure is an error.
    fn strict(tex: &RgbaTexture) -> Result<Self, JsValue> {
        Ok(Self {
            png: Some(
                tex.to_png()
                    .map_err(|e| js_error("internal", format_args!("Texture encode error: {e}")))?,
            ),
            rgba: RgbaOutput::from(tex),
        })
    }

    /// Both encodings; a failed PNG encode just omits `png`.
    fn lossy_png(tex: &RgbaTexture) -> Self {
        Self {
            png: tex.to_png().ok(),
            rgba: RgbaOutput::from(tex),
        }
    }
}

/// All generated material maps.
#[derive(serde::Serialize)]
struct MapsOutput {
    bark_albedo: GeneratedMap,
    bark_normal: GeneratedMap,
    leaf_card: GeneratedMap,
    #[serde(skip_serializing_if = "Option::is_none")]
    upper_bark_albedo: Option<GeneratedMap>,
    #[serde(skip_serializing_if = "Option::is_none")]
    upper_bark_normal: Option<GeneratedMap>,
    #[serde(skip_serializing_if = "Option::is_none")]
    organ_albedo: Option<GeneratedMap>,
    #[serde(skip_serializing_if = "Option::is_none")]
    leaf_normal: Option<GeneratedMap>,
    #[serde(skip_serializing_if = "Option::is_none")]
    leaf_back_albedo: Option<GeneratedMap>,
    #[serde(skip_serializing_if = "Option::is_none")]
    leaf_roughness_transmission: Option<GeneratedMap>,
    #[serde(skip_serializing_if = "Option::is_none")]
    bark_coating: Option<GeneratedMap>,
}

/// Single mesh output (for generate_lod).
#[derive(serde::Serialize)]
struct SingleMeshOutput {
    index: u32,
    name: String,
    vertices: VertexData,
    indices: Vec<u32>,
    submeshes: Vec<SubmeshOutput>,
    vertex_count: u32,
    triangle_count: u32,
}

/// Vertex attribute data in flat arrays for WebGL/WebGPU.
#[derive(serde::Serialize)]
struct VertexData {
    /// Positions as flat array [x,y,z, x,y,z, ...]
    positions: Vec<f32>,
    /// Normals as flat array [x,y,z, x,y,z, ...]
    normals: Vec<f32>,
    /// UV coordinates as flat array [u,v, u,v, ...]
    uvs: Vec<f32>,
    /// Pivot painter UV2 data [u,v, u,v, ...]
    uv2s: Vec<f32>,
    /// Vertex colors as flat array [r,g,b,a, r,g,b,a, ...]
    colors: Vec<f32>,
}

/// Tree statistics without mesh data.
#[derive(serde::Serialize)]
struct TreeStats {
    stem_count: u32,
    branch_count: u32,
    leaf_count: u32,
    bounds_min: [f32; 3],
    bounds_max: [f32; 3],
}

/// Species metadata exposed without requiring callers to parse TOML.
#[derive(serde::Serialize)]
struct SpeciesMetadata {
    name: String,
    scientific: String,
    latin: String,
    biome: String,
    tags: Vec<String>,
    generator_family: &'static str,
    material_bark: String,
    material_foliage: String,
    material_notes: String,
    control_group_count: u32,
}

impl SpeciesMetadata {
    fn from_species(species: &Species) -> Self {
        Self {
            name: species.species.name.clone(),
            scientific: species.species.scientific.clone(),
            latin: species.latin_name().to_string(),
            biome: species.species.biome.clone(),
            tags: species.species.tags.clone(),
            generator_family: generator_family_name(species.generator.family),
            material_bark: species.materials.bark.clone(),
            material_foliage: species.materials.foliage.clone(),
            material_notes: species.materials.notes.clone(),
            control_group_count: species.control_groups.len() as u32,
        }
    }
}

fn generator_family_name(family: GeneratorFamily) -> &'static str {
    match family {
        GeneratorFamily::WeberPenn => "weber_penn",
        GeneratorFamily::SpaceColonization => "space_colonization",
        GeneratorFamily::Dichotomous => "dichotomous",
        GeneratorFamily::Topiary => "topiary",
        GeneratorFamily::FloralShrub => "floral_shrub",
        GeneratorFamily::ClimbingVine => "climbing_vine",
        GeneratorFamily::TropicalClump => "tropical_clump",
        GeneratorFamily::Rosette => "rosette",
        GeneratorFamily::Cactus => "cactus",
        GeneratorFamily::PadChain => "pad_chain",
        GeneratorFamily::Custom => "custom",
    }
}

impl MeshOutput {
    fn from_lods(lods: &midori_core::LodMeshSet) -> Self {
        Self {
            lods: lods
                .meshes
                .iter()
                .map(|lod| LodOutput {
                    index: lod.index,
                    name: lod.name.clone(),
                    vertices: VertexData::from_mesh(&lod.mesh),
                    indices: lod.mesh.indices.clone(),
                    submeshes: submesh_outputs(&lod.mesh),
                    impostor_atlas: lod.impostor_atlas.as_ref().map(GeneratedMap::lossy_png),
                    vertex_count: lod.stats.vertex_count,
                    triangle_count: lod.stats.triangle_count,
                    branch_count: lod.stats.branch_count,
                    leaf_count: lod.stats.leaf_count,
                    screen_height: lod.screen_height,
                })
                .collect(),
            sky_visibility: lods.sky_visibility.as_ref().map(SkyVisibilityOutput::from),
        }
    }
}

impl SingleMeshOutput {
    fn from_mesh(mesh: &Mesh, name: &str) -> Self {
        Self {
            index: 0,
            name: name.to_string(),
            vertices: VertexData::from_mesh(mesh),
            indices: mesh.indices.clone(),
            submeshes: submesh_outputs(mesh),
            vertex_count: mesh.vertices.len() as u32,
            triangle_count: (mesh.indices.len() / 3) as u32,
        }
    }
}

fn submesh_outputs(mesh: &Mesh) -> Vec<SubmeshOutput> {
    mesh.submeshes
        .iter()
        .map(|s| SubmeshOutput {
            index_start: s.index_start,
            index_count: s.index_count,
            material: match s.material {
                midori_core::MaterialType::Bark => "bark",
                midori_core::MaterialType::Leaves => "leaves",
                midori_core::MaterialType::Impostor => "impostor",
                midori_core::MaterialType::UpperBark => "upper_bark",
                midori_core::MaterialType::Organ => "organ",
                midori_core::MaterialType::GeometricFoliage => "geometric_foliage",
            },
        })
        .collect()
}

impl MeshPreviewOutput {
    fn from_mesh(mesh: &Mesh, name: &str) -> Self {
        Self {
            name: name.to_string(),
            vertices: VertexData::from_mesh(mesh),
            indices: mesh.indices.clone(),
            submeshes: submesh_outputs(mesh),
            vertex_count: mesh.vertex_count() as u32,
            triangle_count: mesh.triangle_count() as u32,
        }
    }
}

impl VertexData {
    fn from_mesh(mesh: &Mesh) -> Self {
        let mut positions = Vec::with_capacity(mesh.vertices.len() * 3);
        let mut normals = Vec::with_capacity(mesh.vertices.len() * 3);
        let mut uvs = Vec::with_capacity(mesh.vertices.len() * 2);
        let mut uv2s = Vec::with_capacity(mesh.vertices.len() * 2);
        let mut colors = Vec::with_capacity(mesh.vertices.len() * 4);

        for v in &mesh.vertices {
            positions.extend_from_slice(&[v.position.x, v.position.y, v.position.z]);
            normals.extend_from_slice(&[v.normal.x, v.normal.y, v.normal.z]);
            uvs.extend_from_slice(&[v.uv.x, v.uv.y]);
            uv2s.extend_from_slice(&[v.uv2.x, v.uv2.y]);
            colors.extend_from_slice(&[v.color.x, v.color.y, v.color.z, v.color.w]);
        }

        Self {
            positions,
            normals,
            uvs,
            uv2s,
            colors,
        }
    }
}

fn groundcover_kind_name(kind: GroundcoverKind) -> &'static str {
    match kind {
        GroundcoverKind::Grass => "grass",
        GroundcoverKind::Moss => "moss",
        GroundcoverKind::Flower => "flower",
        GroundcoverKind::Weed => "weed",
        GroundcoverKind::Litter => "litter",
        GroundcoverKind::Shrub => "shrub",
        GroundcoverKind::Rock => "rock",
        GroundcoverKind::Log => "log",
    }
}
