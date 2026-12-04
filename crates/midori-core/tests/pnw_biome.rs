//! Pacific Northwest temperate-rainforest biome acceptance tests.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use midori_core::{
    BoughBakeConfig, ExportConfig, GenerationBudget, GroundcoverKind, GroundcoverLayer,
    LeafGeometry, LodGenerationConfig, MaterialType, NaturePackageConfig, NaturePatch, NatureStand,
    Species, StandBudget, StandExportOptions, StandTileInputs, TextureSet,
    bake_bough_atlas_with_config, export_mesh, generate_geometric_prototype,
    generate_lod_meshes_with_config, generate_stand_preview_in_memory, generate_stand_tiles,
    generate_tree, geometric_meadow::MeadowForm, stand::inspect_glb_summary,
    validate_nature_package, validate_stand_package,
};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn species_path(name: &str) -> PathBuf {
    root().join(format!("presets/species/{name}.toml"))
}

fn load_species(name: &str) -> Species {
    Species::from_file(&species_path(name)).unwrap()
}

fn test_layer(kind: GroundcoverKind, form_height: f32, form_width: f32) -> GroundcoverLayer {
    GroundcoverLayer {
        kind,
        name: "pnw_test".to_string(),
        density: 0.8,
        coverage: 0.9,
        patch_scale: 0.1,
        patch_softness: 0.3,
        seed_offset: 0.0,
        height: form_height,
        width: form_width,
        curl: 0.8,
        relief_scale: 0.3,
        relief_strength: 0.2,
        color_base: "#173516".to_string(),
        color_tip: "#63ad3c".to_string(),
        cards: None,
        geometry: None,
        niche: None,
    }
}

#[test]
fn pnw_species_validate_and_generate_deterministically() {
    for name in [
        "pnw_douglas_fir",
        "pnw_western_red_cedar",
        "pnw_bigleaf_maple",
    ] {
        let species = load_species(name);
        species.validate().unwrap();
        assert!(species.textures.bough_baker, "{name}");
        assert_eq!(species.textures.bough_resolution, 1024, "{name}");
        assert!(species.textures.bark_coating, "{name}");
        assert!(species.canopy.sky_visibility, "{name}");
        assert_eq!(species.leaves.geometry, LeafGeometry::DomedBough, "{name}");
        assert!(species.textures.leaf_transmission > 0.0, "{name}");

        let a = generate_tree(&species, 42).unwrap();
        let b = generate_tree(&species, 42).unwrap();
        assert_eq!(a.stem_count(), b.stem_count(), "{name}");
        assert_eq!(a.leaf_count(), b.leaf_count(), "{name}");
        assert_eq!(a.bounds.min, b.bounds.min, "{name}");
        assert_eq!(a.bounds.max, b.bounds.max, "{name}");
    }
}

#[test]
fn pnw_hero_lods_match_ps5_budgets() {
    for (name, minimum) in [
        ("pnw_douglas_fir", 22_000),
        ("pnw_western_red_cedar", 22_000),
        ("pnw_bigleaf_maple", 24_000),
    ] {
        let species = load_species(name);
        let tree = generate_tree(&species, 42).unwrap();
        let lods = generate_lod_meshes_with_config(
            &tree,
            &species,
            &LodGenerationConfig::from_species(&species),
        );
        assert_eq!(lods.meshes.len(), 3, "{name}");
        let hero = lods.meshes[0].stats.triangle_count;
        assert!(
            (minimum..=45_000).contains(&hero),
            "{name}: hero LOD0 has {hero} triangles"
        );
        assert!(
            (2_000..=4_000).contains(&lods.meshes[2].stats.triangle_count),
            "{name}: low LOD2 has {} triangles",
            lods.meshes[2].stats.triangle_count
        );
        assert!(
            lods.meshes[0].stats.triangle_count > lods.meshes[1].stats.triangle_count
                && lods.meshes[1].stats.triangle_count > lods.meshes[2].stats.triangle_count,
            "{name}: LOD chain must reduce"
        );
    }
}

#[test]
fn pnw_bough_atlases_have_alpha_and_plus_z_normals() {
    for (name, expected_shape, underside) in [
        (
            "pnw_douglas_fir",
            midori_core::LeafShape::Needle,
            [0.16, 0.34, 0.16],
        ),
        (
            "pnw_western_red_cedar",
            midori_core::LeafShape::CedarFrond,
            [0.19, 0.38, 0.17],
        ),
        (
            "pnw_bigleaf_maple",
            midori_core::LeafShape::BigleafMaple,
            [0.38, 0.56, 0.16],
        ),
    ] {
        let species = load_species(name);
        assert_eq!(species.textures.leaf_shape, expected_shape, "{name}");
        assert_eq!(
            species.textures.leaf_underside_color.unwrap(),
            underside,
            "{name}"
        );
        let config = BoughBakeConfig {
            resolution: 96,
            leaf_count: species.textures.bough_leaf_count,
            seed: species.textures.bough_seed.unwrap(),
        };
        let atlas = bake_bough_atlas_with_config(&species, &config);
        assert!(
            atlas.leaf_albedo.alpha_coverage() > 0.01,
            "{name}: empty bough atlas"
        );
        for pixel in atlas.leaf_normal.pixels.as_chunks::<4>().0 {
            if pixel[3] > 0 {
                assert!(
                    pixel[2] > 128,
                    "{name}: baked normal is not clamped to +Z: {pixel:?}"
                );
            }
        }
        let mut coating_species = species.clone();
        coating_species.textures.resolution = 128;
        coating_species.textures.bough_baker = false;
        let textures = TextureSet::generate(&coating_species);
        assert!(
            textures.bark_coating.is_some(),
            "{name}: missing bark coating"
        );
    }
}

#[test]
fn pnw_geometric_forms_are_zero_alpha_and_reduce_lods() {
    for (form, kind, height, width) in [
        (MeadowForm::SwordFern, GroundcoverKind::Weed, 0.74, 0.11),
        (MeadowForm::Salal, GroundcoverKind::Shrub, 0.58, 0.09),
        (MeadowForm::MossHummock, GroundcoverKind::Moss, 0.20, 0.44),
    ] {
        let layer = test_layer(kind, height, width);
        let config = midori_core::GeometricMeadowConfig {
            form,
            ..Default::default()
        };
        let a = generate_geometric_prototype(&layer, &config, 9876);
        let b = generate_geometric_prototype(&layer, &config, 9876);
        assert_eq!(a.lods.len(), 3, "{form:?}");
        for (la, lb) in a.lods.iter().zip(&b.lods) {
            assert_eq!(la.mesh.indices, lb.mesh.indices, "{form:?}");
            assert_eq!(la.mesh.vertices.len(), lb.mesh.vertices.len(), "{form:?}");
        }
        let lod0 = &a.lods[0].mesh;
        let lod1 = &a.lods[1].mesh;
        let lod2 = &a.lods[2].mesh;
        assert!(lod0.triangle_count() > lod1.triangle_count(), "{form:?}");
        assert!(lod1.triangle_count() > lod2.triangle_count(), "{form:?}");
        assert!(
            lod0.submeshes
                .iter()
                .all(|submesh| submesh.material == MaterialType::GeometricFoliage),
            "{form:?}: not geometric foliage"
        );
        assert!(
            lod0.vertices.iter().any(|vertex| vertex.color.z > 0.85),
            "{form:?}: missing bright tip / flower gradient"
        );
        if form == MeadowForm::SwordFern {
            assert!(
                lod0.vertices.iter().any(|vertex| vertex.color.z < 0.10),
                "sword fern: missing dark base gradient"
            );
            let max_y = lod0
                .vertices
                .iter()
                .map(|vertex| vertex.position.y)
                .fold(f32::MIN, f32::max);
            assert!((0.35..=1.1).contains(&max_y), "sword fern height {max_y}");
        }
        if form == MeadowForm::Salal {
            let max_y = lod0
                .vertices
                .iter()
                .map(|vertex| vertex.position.y)
                .fold(f32::MIN, f32::max);
            assert!((0.35..=0.80).contains(&max_y), "salal height {max_y}");
        }

        let dir = tempfile::tempdir().unwrap();
        let glb = dir.path().join("form.glb");
        export_mesh(lod0, &glb, &ExportConfig::default()).unwrap();
        let (_, _, has_alpha) = inspect_glb_summary(&glb).unwrap();
        assert!(!has_alpha, "{form:?}: alpha material found");
    }
}

#[test]
fn pnw_moss_hummock_mound_winding_matches_outward_normals() {
    let layer = test_layer(GroundcoverKind::Moss, 0.20, 0.44);
    let config = midori_core::GeometricMeadowConfig {
        form: MeadowForm::MossHummock,
        ..Default::default()
    };
    let mesh = midori_core::geometric_meadow::build_moss_hummock(&layer, &config, 9876, 0);
    let mound_triangles = 12 + 3 * 12 * 2;

    for triangle in mesh.indices[..mound_triangles * 3].as_chunks::<3>().0 {
        let a = mesh.vertices[triangle[0] as usize];
        let b = mesh.vertices[triangle[1] as usize];
        let c = mesh.vertices[triangle[2] as usize];
        let geometric_normal = (b.position - a.position)
            .cross(c.position - a.position)
            .normalize_or_zero();
        assert!(
            geometric_normal.y > 0.0,
            "moss mound triangle faces downward: {geometric_normal:?}"
        );
        for vertex in [a, b, c] {
            assert!(
                geometric_normal.dot(vertex.normal) > 0.0,
                "moss mound winding opposes vertex normal: geometric={geometric_normal:?}, vertex={:?}",
                vertex.normal
            );
        }
    }
}

#[test]
fn pnw_floor_and_stand_presets_generate_and_validate() {
    let floor_path = root().join("presets/nature/pnw_rainforest_floor.toml");
    let floor = NaturePatch::from_file(&floor_path).unwrap();
    for form in [
        MeadowForm::SwordFern,
        MeadowForm::Salal,
        MeadowForm::MossHummock,
        MeadowForm::Sedge,
    ] {
        assert!(
            floor.groundcover.layers.iter().any(|layer| layer
                .geometry
                .as_ref()
                .map(|geometry| geometry.form)
                == Some(form)),
            "floor is missing {form:?}"
        );
    }
    let floor_dir = tempfile::tempdir().unwrap();
    floor
        .write_package(floor_dir.path(), &NaturePackageConfig::default())
        .unwrap();
    let floor_report = validate_nature_package(floor_dir.path()).unwrap();
    for summary in &floor_report.profile_budget_summaries {
        assert_eq!(
            summary.triangle_budget_violation_count, 0,
            "{} budget violations",
            summary.profile
        );
        assert_eq!(
            summary.material_slot_violation_count, 0,
            "{} material violations",
            summary.profile
        );
        assert_eq!(
            summary.instance_budget_violation_count, 0,
            "{} instance violations",
            summary.profile
        );
    }

    let stand_path = root().join("presets/stands/pnw_old_growth_rainforest.toml");
    let stand = NatureStand::from_file(&stand_path).unwrap();
    for species in [
        "pnw_douglas_fir",
        "pnw_western_red_cedar",
        "pnw_bigleaf_maple",
    ] {
        assert!(
            stand
                .strata
                .iter()
                .flat_map(|stratum| &stratum.species)
                .any(|entry| entry.preset.contains(species)),
            "stand is missing {species}"
        );
    }
    assert_eq!(stand.meadow_strata.len(), 4);

    let stand_dir = tempfile::tempdir().unwrap();
    let opts = StandExportOptions {
        tile_size_m: 64.0,
        foliage_mode: midori_core::FoliageRenderMode::Cutout,
        budget: StandBudget::default(),
        write_library: true,
        raster_resolution: 32,
    };
    let (_, library, stats) = generate_stand_tiles(
        &stand,
        stand_path.parent().unwrap(),
        stand_dir.path(),
        &[[0, 0]],
        &StandTileInputs::default(),
        &opts,
    )
    .unwrap();
    assert!(!library.variants.is_empty());
    assert!(!stats.is_empty());
    let report = validate_stand_package(stand_dir.path()).unwrap();
    assert!(report.ok);
    assert!(report.library_variants >= 3);
    assert!(report.total_instances > 0);

    let budget = GenerationBudget::default();
    budget
        .check_estimate(&midori_core::estimate_tree(&load_species(
            "pnw_bigleaf_maple",
        )))
        .unwrap();
}

fn preview_species_map(stand: &NatureStand) -> BTreeMap<(String, Option<String>), Species> {
    let mut map = BTreeMap::new();
    for entry in stand.strata.iter().flat_map(|stratum| &stratum.species) {
        let key = (entry.preset.clone(), entry.state.clone());
        if map.contains_key(&key) {
            continue;
        }
        let species =
            Species::from_file_with_state(&root().join(&entry.preset), entry.state.as_deref())
                .unwrap();
        map.insert(key, species);
    }
    map
}

fn assert_centered_stand_preview(preset: &str) {
    let stand = NatureStand::from_file(&root().join(format!("presets/stands/{preset}"))).unwrap();
    let species_map = preview_species_map(&stand);
    let tile_size_m = 64.0;
    let preview = generate_stand_preview_in_memory(
        &stand,
        &species_map,
        tile_size_m,
        true,
        [0.68, 0.64, 0.56],
    )
    .unwrap();
    let half = tile_size_m * 0.5;

    assert!(!preview.instances.is_empty(), "{preset}: no tree instances");
    assert_eq!(
        preview.instances.len(),
        preview.stats.total_stems as usize,
        "{preset}: instance count must match in-tile stems"
    );
    for instance in &preview.instances {
        assert!(
            instance.position[0].abs() <= half && instance.position[2].abs() <= half,
            "{preset}: instance outside centered tile: {:?}",
            instance.position
        );
        assert!(instance.height_m > 0.0, "{preset}: non-positive height");
        assert!(
            (0.35..=1.85).contains(&instance.scale),
            "{preset}: scale {} out of range",
            instance.scale
        );
    }

    assert!(
        !preview.meadow_prototypes.is_empty(),
        "{preset}: no meadow prototypes"
    );
    for prototype in &preview.meadow_prototypes {
        assert!(prototype.is_geometric, "{preset}: non-geometric prototype");
        assert!(
            !prototype.lods.is_empty(),
            "{preset}: prototype without LODs"
        );
    }

    assert!(
        !preview.meadow_scatter.is_empty(),
        "{preset}: no meadow scatter"
    );
    let meadow_instances: usize = preview
        .meadow_scatter
        .iter()
        .map(|set| set.instances.len())
        .sum();
    assert!(meadow_instances > 0, "{preset}: empty meadow scatter");
    assert!(
        meadow_instances <= 10_000,
        "{preset}: {meadow_instances} meadow instances exceeds preview cap"
    );
    for set in &preview.meadow_scatter {
        for instance in &set.instances {
            assert!(
                instance.position[0].abs() <= half && instance.position[2].abs() <= half,
                "{preset}: meadow instance outside centered tile: {:?}",
                instance.position
            );
        }
    }
}

#[test]
fn stand_preview_exposes_centered_tree_instances_and_geometric_meadows() {
    for preset in ["got_tsushima_meadow.toml", "pnw_old_growth_rainforest.toml"] {
        assert_centered_stand_preview(preset);
    }
}
