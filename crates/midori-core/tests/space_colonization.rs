use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

use midori_core::{
    GenerationBudget, GenerationError, LodGenerationConfig, Mesh, Species, SpeciesError,
    build_mesh, estimate_tree, generate_lod_meshes_with_config, generate_tree,
    generate_tree_with_budget,
};

fn preset(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../presets/species/{name}.toml"))
}

fn tree_fingerprint(tree: &midori_core::Tree) -> u64 {
    let mut hasher = DefaultHasher::new();
    tree.stems.len().hash(&mut hasher);
    for stem in &tree.stems {
        stem.id.hash(&mut hasher);
        stem.level.hash(&mut hasher);
        stem.parent_id.hash(&mut hasher);
        stem.parent_offset.to_bits().hash(&mut hasher);
        stem.child_ids.hash(&mut hasher);
        for segment in &stem.segments {
            for value in [
                segment.start.x,
                segment.start.y,
                segment.start.z,
                segment.end.x,
                segment.end.y,
                segment.end.z,
                segment.start_radius,
                segment.end_radius,
            ] {
                value.to_bits().hash(&mut hasher);
            }
        }
    }
    tree.leaves.len().hash(&mut hasher);
    for leaf in &tree.leaves {
        for value in [
            leaf.position.x,
            leaf.position.y,
            leaf.position.z,
            leaf.rotation.x,
            leaf.rotation.y,
            leaf.rotation.z,
            leaf.rotation.w,
            leaf.scale,
        ] {
            value.to_bits().hash(&mut hasher);
        }
        leaf.stem_id.hash(&mut hasher);
    }
    tree.organs.len().hash(&mut hasher);
    hasher.finish()
}

fn mesh_fingerprint(mesh: &Mesh) -> u64 {
    let mut hasher = DefaultHasher::new();
    mesh.indices.hash(&mut hasher);
    for vertex in &mesh.vertices {
        for value in [
            vertex.position.x,
            vertex.position.y,
            vertex.position.z,
            vertex.normal.x,
            vertex.normal.y,
            vertex.normal.z,
        ] {
            value.to_bits().hash(&mut hasher);
        }
    }
    hasher.finish()
}

#[test]
fn hero_presets_use_space_colonization_and_growth_controls() {
    for name in ["got_windswept_oak", "got_crimson_maple"] {
        let species = Species::from_file(&preset(name)).unwrap();
        assert_eq!(
            species.generator.family,
            midori_core::GeneratorFamily::SpaceColonization
        );
        let growth = species.growth.as_ref().expect("missing [growth]");
        assert!(growth.attractor_count > 0);
        assert!(growth.influence_radius > growth.kill_radius);
        assert!(growth.step_length > 0.0);
        assert!(growth.pipe_model_exponent >= 1.0);
        assert!(growth.root_buttress_count > 0);
        assert!(growth.root_buttress_flare > 1.0);
        assert!(growth.branch_collar_swell > 1.0);
        assert!(!growth.crown_windows.is_empty());
        assert!(
            growth
                .crown_windows
                .iter()
                .all(|window| window.radius > 0.0)
        );
    }
}

#[test]
fn space_colonization_is_deterministic_and_seed_sensitive() {
    let species = Species::from_file(&preset("got_windswept_oak")).unwrap();
    let a = generate_tree(&species, 42).unwrap();
    let b = generate_tree(&species, 42).unwrap();
    assert_eq!(tree_fingerprint(&a), tree_fingerprint(&b));

    let c = generate_tree(&species, 43).unwrap();
    assert_ne!(tree_fingerprint(&a), tree_fingerprint(&c));
}

#[test]
fn hero_presets_fit_ps5_lod_budgets() {
    for name in ["got_windswept_oak", "got_crimson_maple"] {
        let species = Species::from_file(&preset(name)).unwrap();
        GenerationBudget::default()
            .check_estimate(&estimate_tree(&species))
            .unwrap();
        let tree = generate_tree(&species, 42).unwrap();
        let lods =
            generate_lod_meshes_with_config(&tree, &species, &LodGenerationConfig::balanced());
        let triangles: Vec<u32> = lods
            .meshes
            .iter()
            .map(|lod| lod.stats.triangle_count)
            .collect();
        assert_eq!(triangles.len(), 3);
        assert!(
            (18_000..=45_000).contains(&triangles[0]),
            "{name} LOD0 has {} triangles",
            triangles[0]
        );
        assert!(
            (8_000..=18_000).contains(&triangles[1]),
            "{name} LOD1 has {} triangles",
            triangles[1]
        );
        assert!(
            (1_500..=4_000).contains(&triangles[2]),
            "{name} LOD2 has {} triangles",
            triangles[2]
        );
    }
}

#[test]
fn budget_is_enforced_during_growth() {
    let species = Species::from_file(&preset("got_windswept_oak")).unwrap();
    let budget = GenerationBudget {
        max_stems: 1,
        ..GenerationBudget::default()
    };
    match generate_tree_with_budget(&species, 42, &budget) {
        Err(GenerationError::BudgetExceeded { resource, .. }) => {
            assert_eq!(resource, "stems");
        }
        other => panic!("expected stem budget error, got {other:?}"),
    }
}

#[test]
fn growth_validation_uses_dotted_field_paths() {
    let err = Species::from_toml(
        r#"
[species]
name = "Invalid Growth"

[generator]
family = "space_colonization"

[trunk]
height = 5.0
radius = 0.3
segments = 4

[growth]
attractor_count = 0
influence_radius = -1.0
kill_radius = 0.0
step_length = 0.0
phototropism = 2.0
wind_strength = 9.0
gravitropism = 2.0
pipe_model_exponent = 0.5
gnarl_frequency = -1.0
gnarl_amplitude = 2.0
twig_density = 2.0
root_buttress_count = 17
root_buttress_flare = 0.1
root_buttress_height = -1.0
branch_collar_swell = 0.5
crown_windows = [{ center = [0.0, 0.0, 0.0], radius = 0.0 }]
"#,
    )
    .unwrap_err();
    let SpeciesError::Validation(errors) = err else {
        panic!("expected validation errors");
    };
    let fields: Vec<&str> = errors.iter().map(|error| error.field.as_str()).collect();
    for expected in [
        "growth.attractor_count",
        "growth.influence_radius",
        "growth.kill_radius",
        "growth.step_length",
        "growth.phototropism",
        "growth.wind_strength",
        "growth.gravitropism",
        "growth.pipe_model_exponent",
        "growth.gnarl_frequency",
        "growth.gnarl_amplitude",
        "growth.twig_density",
        "growth.root_buttress_count",
        "growth.root_buttress_flare",
        "growth.root_buttress_height",
        "growth.branch_collar_swell",
        "growth.crown_windows[0].radius",
    ] {
        assert!(
            fields.contains(&expected),
            "missing validation field {expected}: {fields:?}"
        );
    }
}

#[test]
fn crown_windows_stay_free_of_grown_limbs() {
    for name in ["got_windswept_oak", "got_crimson_maple"] {
        let species = Species::from_file(&preset(name)).unwrap();
        let growth = species.growth.as_ref().unwrap();
        let tree = generate_tree(&species, 42).unwrap();
        for stem in tree.stems.iter().filter(|stem| stem.level >= 1) {
            for segment in &stem.segments {
                for window in &growth.crown_windows {
                    let center = glam::Vec3::from_array(window.center);
                    let ab = segment.end - segment.start;
                    let length_squared = ab.length_squared();
                    let t = if length_squared > 1.0e-10 {
                        ((center - segment.start).dot(ab) / length_squared).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let distance_squared = center.distance_squared(segment.start + ab * t);
                    assert!(
                        distance_squared >= window.radius * window.radius - 1.0e-5,
                        "{name} limb entered crown window {:?}",
                        window.center
                    );
                }
            }
        }
        for leaf in &tree.leaves {
            for window in &growth.crown_windows {
                let center = glam::Vec3::from_array(window.center);
                assert!(
                    leaf.position.distance_squared(center)
                        >= window.radius * window.radius - 1.0e-5,
                    "{name} leaf remained inside crown window {:?}",
                    window.center
                );
            }
        }
    }
}

#[test]
fn pipe_model_radii_stay_nested_under_parents() {
    for name in ["got_windswept_oak", "got_crimson_maple"] {
        let species = Species::from_file(&preset(name)).unwrap();
        let tree = generate_tree(&species, 42).unwrap();
        let trunk_radius = tree.trunk().unwrap().base_radius();
        assert!((trunk_radius - species.trunk.radius).abs() < 1.0e-5);
        for stem in &tree.stems {
            let Some(parent_id) = stem.parent_id else {
                continue;
            };
            let parent = tree.get_stem(parent_id).unwrap();
            let parent_radius = parent.radius_at(stem.parent_offset);
            assert!(
                stem.base_radius() <= parent_radius + 1.0e-5,
                "{name} stem {} radius {} exceeds parent {} radius {}",
                stem.id,
                stem.base_radius(),
                parent_id,
                parent_radius
            );
            for segment in &stem.segments {
                assert!(segment.end_radius <= segment.start_radius + 1.0e-5);
                assert!(segment.end_radius >= 0.001);
            }
        }
    }
}

#[test]
fn windswept_oak_has_no_low_dangling_twig_and_aged_umber_bark() {
    let species = Species::from_file(&preset("got_windswept_oak")).unwrap();
    assert_eq!(
        species.textures.bark_color,
        Some([0.16, 0.13, 0.11]),
        "oak bark should be aged charcoal-umber"
    );

    let tree = generate_tree(&species, 42).unwrap();
    let height = species.trunk.height.abs();
    let crown_min_y = height * (0.78 - 0.38 * 0.85);
    let lowest_leaf = tree
        .leaves
        .iter()
        .map(|leaf| leaf.position.y)
        .fold(f32::MAX, f32::min);
    assert!(
        lowest_leaf >= crown_min_y,
        "low dangling twig leaves reached {lowest_leaf}, below crown floor {crown_min_y}"
    );
}

#[test]
fn organic_roots_and_branch_collars_change_the_mesh() {
    let base = Species::from_file(&preset("got_windswept_oak")).unwrap();

    let mut no_roots = base.clone();
    no_roots.growth.as_mut().unwrap().root_buttress_count = 0;
    let roots_tree = generate_tree(&base, 42).unwrap();
    let no_roots_tree = generate_tree(&no_roots, 42).unwrap();
    let roots_mesh = build_mesh(&roots_tree);
    let no_roots_mesh = build_mesh(&no_roots_tree);
    assert!(
        roots_mesh.triangle_count() > no_roots_mesh.triangle_count(),
        "root_buttress_count should add buttress geometry"
    );

    let mut no_collar = base.clone();
    no_collar.growth.as_mut().unwrap().branch_collar_swell = 1.0;
    let no_collar_tree = generate_tree(&no_collar, 42).unwrap();
    let no_collar_mesh = build_mesh(&no_collar_tree);
    assert_eq!(roots_mesh.triangle_count(), no_collar_mesh.triangle_count());
    assert_ne!(
        mesh_fingerprint(&roots_mesh),
        mesh_fingerprint(&no_collar_mesh)
    );
}
