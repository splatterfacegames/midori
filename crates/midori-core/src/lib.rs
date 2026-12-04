//! Midori - Procedural tree generation library
//!
//! A standalone procedural tree generation tool for real-time game engines.
//! Generates 3D tree meshes with LOD, wind animation data, and procedural textures.
//!
//! # Example
//!
//! ```
//! use midori_core::{Species, generate_tree};
//!
//! let toml = r#"
//! [species]
//! name = "Oak"
//!
//! [trunk]
//! height = 6.0
//! radius = 0.45
//!
//! [branches.level1]
//! count = 5
//! length = 3.0
//! "#;
//!
//! let species = Species::from_toml(toml).unwrap();
//! let tree = generate_tree(&species, 12345).unwrap();
//!
//! println!("Generated {} stems", tree.stem_count());
//! ```

pub mod bark_layers;
pub mod bistro_cards;
pub mod botanical_cards;
pub mod bough_baker;
pub mod constants;
pub mod error;
pub mod export;
pub mod generation;
pub mod geo3d_foliage;
pub mod geometric_meadow;
pub mod impostor;
pub mod leaves;
pub mod lod;
pub mod math;
pub mod mesh;
pub mod mesh_builder;
pub mod nature;
pub mod nature_cards;
pub mod opaque_foliage;
pub mod organs;
pub mod ornamental;
pub mod rng;
pub mod rosette;
pub mod sky_visibility;
pub mod space_colonization;
pub mod species;
pub mod stand;
pub mod stand_gen;
pub mod textures;
pub mod tree;
pub mod wind_rig;

pub use bough_baker::{
    BoughAtlas, BoughBakeConfig, bake_bough_atlas, bake_bough_atlas_with_config,
};
pub use constants::*;
pub use error::Error;
pub use export::{
    ExportConfig, ExportError, ExportFormat, ExportMetadata, export_lod_meshes,
    export_lod_meshes_to_bytes, export_lod_meshes_to_parts, export_mesh,
};
pub use generation::{
    GenerationBudget, GenerationError, GenerationEstimate, estimate_tree, generate_tree,
    generate_tree_with_budget,
};
pub use geo3d_foliage::{Geo3dResult, generate_geo3d_foliage_mesh};
pub use geometric_meadow::{
    GRASS_BLADES_PER_CLUMP, GRASS_LOD0_VERTICES_PER_BLADE, GRASS_LOD1_VERTICES_PER_BLADE,
    GeometricMeadowConfig, MOSS_HUMMOCK_DEFAULT_OXALIS, MeadowForm, PolynomialWindAttributes,
    SALAL_DEFAULT_LEAVES, SWORD_FERN_DEFAULT_FRONDS, build_grass_clump, build_moss_hummock,
    build_pampas_clump, build_salal, build_sedge_clump, build_sword_fern, build_wildflower_clump,
    compute_polynomial_wind_attributes, generate_geometric_prototype, generate_meadow_prototype,
};
pub use impostor::{
    Impostor, MULTIVIEW_AZIMUTHS, MULTIVIEW_ELEVATIONS_DEG, MultiViewImpostorAtlas, bake_impostor,
    bake_multiview_impostor,
};
pub use leaves::{LeafConfig, add_leaves_to_tree, generate_leaf_mesh, place_leaves};
pub use lod::{
    LodGenerationConfig, LodLevelConfig, LodMesh, LodMeshSet, LodStats, generate_lod_meshes,
    generate_lod_meshes_with_config, generate_lod_meshes_with_foliage_mode,
};
pub use mesh::{MaterialType, Mesh, Submesh, Vertex};
pub use mesh_builder::{MeshBuilder, MeshConfig, build_mesh, build_mesh_with_config};
pub use nature::{
    AxisConventions, EcologyParams, GroundcoverConfig, GroundcoverKind, GroundcoverLayer,
    GroundcoverPrototype, GroundcoverPrototypeLod, GroundcoverPrototypeLodManifest,
    GroundcoverPrototypeManifest, MapChannel, MaskSample, MaterialSlotManifest, NatureAssetInfo,
    NatureExportManifest, NatureMapSet, NaturePackageConfig, NaturePackageSummary,
    NaturePackageValidationReport, NaturePatch, NaturePatchError, NatureProfile, NatureProfiles,
    NichePreference, NicheSample, NormalConventions, PatchParams, ScatterBinaryFileManifest,
    ScatterBinaryFormatManifest, ScatterChunk, ScatterInstance, ScatterManifest, ScatterSet,
    SoilCracks, SoilParams, TerrainField, TerrainManifest, TerrainSample, UnityImportHints,
    UnrealImportHints, WindPackingManifest, WindParams, validate_nature_package,
};
pub use opaque_foliage::FoliageRenderMode;
pub use organs::{Organ, OrganKind};
pub use rng::Rng;
pub use sky_visibility::{
    SHRUB_SKY_ACCESS_SIDE, SKY_VISIBILITY_AO_FLOOR, SKY_VISIBILITY_SIDE, SkyVisibilityVolume,
    bake_mesh_sky_access_24, bake_sky_visibility, bake_vertex_sky_visibility,
};
pub use space_colonization::generate_space_colonization;
pub use species::{
    BarkStyle, ControlGroup, ControlSpec, CrownWindow, FloralHabit, FloralParams, GeneratorConfig,
    GeneratorFamily, GrowthParams, LeafCardLayout, LeafGeometry, LeafShape, MaterialPlaceholders,
    TextureParams, TopiaryParams, TopiaryShape, VineParams,
};
pub use species::{
    BladeCard, InflorescenceKind, InflorescenceParams, OrganOrientation, OrganPlacement,
    PruningMode, PruningParams, RosetteParams, RosetteSpikeParams, SpikeStyle,
};
pub use species::{Species, SpeciesError, SpeciesFieldError};
pub use stand::{
    MeadowPrototypeLodManifest, MeadowPrototypeManifest, MeadowScatterInstance, MeadowScatterSet,
    MeadowStratum, MoistureZone, NatureStand, STAND_INSTANCE_RECORD_BYTES, STAND_INSTANCES_MAGIC,
    STAND_INSTANCES_VERSION, STAND_MANIFEST_SCHEMA_VERSION, SizeClass, StandAssetInfo, StandBudget,
    StandCanopyHeightfield, StandCollisionCapsule, StandCollisionFile, StandCondition, StandError,
    StandInstanceRecord, StandLibrary, StandManifest, StandMaterialSlot, StandParams, StandPattern,
    StandSpeciesEntry, StandTier, StandTileManifest, StandTileRastersManifest, StandTileStats,
    StandValidationReport, StandVariantProfile, StratumParams, StratumStats, UnderstoryTolerance,
    build_stand_library, encode_stand_instances_bin, scale_species_for_size_class,
    validate_stand_package,
};
pub use stand_gen::{
    StandExportOptions, StandPreviewData, StandPreviewInstance, StandPreviewMeadowPrototype,
    StandRaster, StandTileInputs, generate_stand_preview_in_memory, generate_stand_tiles,
};
pub use textures::{RgbaTexture, TextureError, TextureSet, species_texture_seed};
pub use tree::{BoundingBox, Leaf, Segment, Stem, Tree};
pub use wind_rig::{
    ScrubWindAttributes, WindJoint, compute_scrub_cane_lever, extract_tree_wind_joints,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tree_generation() {
        let toml = r#"
[species]
name = "Test Oak"

[trunk]
height = 6.0
radius = 0.45
segments = 6

[branches.level1]
count = 5
length = 3.0
segments = 4

[crown]
shape = "spherical"
"#;

        let species = Species::from_toml(toml).unwrap();
        let tree = generate_tree(&species, 42).unwrap();

        // Verify basic tree structure
        assert_eq!(tree.species_name, "Test Oak");
        assert_eq!(tree.seed, 42);
        assert!(!tree.stems.is_empty());

        // Verify trunk exists
        let trunk = tree.trunk().unwrap();
        assert_eq!(trunk.level, 0);
        assert!(!trunk.segments.is_empty());

        // Verify branches were generated
        let branch_count = tree.stems_at_level(1).count();
        assert!(branch_count > 0);

        // Verify bounds are valid
        assert!(tree.bounds.is_valid());
    }

    #[test]
    fn test_deterministic_generation() {
        let toml = r#"
[species]
name = "Determinism Test"

[trunk]
height = 5.0

[branches.level1]
count = 4
length = 2.0
"#;

        let species = Species::from_toml(toml).unwrap();

        let tree1 = generate_tree(&species, 12345).unwrap();
        let tree2 = generate_tree(&species, 12345).unwrap();

        assert_eq!(tree1.stem_count(), tree2.stem_count());

        for (s1, s2) in tree1.stems.iter().zip(tree2.stems.iter()) {
            assert_eq!(s1.id, s2.id);
            assert_eq!(s1.level, s2.level);
            assert_eq!(s1.segments.len(), s2.segments.len());
        }
    }

    #[test]
    fn test_mesh_generation_integration() {
        let toml = r#"
[species]
name = "Mesh Test Oak"

[trunk]
height = 6.0
radius = 0.45
segments = 4

[branches.level1]
count = 5
length = 3.0
segments = 3
"#;

        let species = Species::from_toml(toml).unwrap();
        let tree = generate_tree(&species, 42).unwrap();

        // Generate mesh with default config
        let mesh = build_mesh(&tree);

        // Verify mesh was generated
        assert!(!mesh.is_empty(), "Mesh should not be empty");
        assert!(mesh.vertex_count() > 0, "Should have vertices");
        assert!(mesh.triangle_count() > 0, "Should have triangles");

        // Verify submesh
        assert_eq!(mesh.submeshes.len(), 1, "Should have one submesh");
        assert_eq!(mesh.submeshes[0].material, MaterialType::Bark);

        // Verify Pivot Painter data was encoded
        for vertex in &mesh.vertices {
            // UV2.x (depth) should be valid
            assert!(vertex.uv2.x >= 0.0 && vertex.uv2.x <= 1.0);
        }
    }

    #[test]
    fn test_mesh_config_customization() {
        let toml = r#"
[species]
name = "Config Test"

[trunk]
height = 4.0
radius = 0.3
"#;

        let species = Species::from_toml(toml).unwrap();
        let tree = generate_tree(&species, 123).unwrap();

        // Generate mesh with custom config
        let config = MeshConfig {
            ring_resolution: [8, 6, 4, 3],
            texture_v_scale: 2.0,
            pivot_painter: false,
            ..MeshConfig::default()
        };
        let mesh = build_mesh_with_config(&tree, config);

        // Verify mesh was generated
        assert!(!mesh.is_empty());

        // Verify pivot painter data is NOT encoded (disabled in config)
        for vertex in &mesh.vertices {
            assert_eq!(vertex.uv2, glam::Vec2::ZERO);
            assert_eq!(vertex.color, glam::Vec4::ZERO);
        }
    }
}
