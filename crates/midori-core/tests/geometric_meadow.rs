//! Acceptance tests for opt-in zero-alpha geometric meadows and ecological niches.

use midori_core::{
    ExportConfig, GRASS_BLADES_PER_CLUMP, GRASS_LOD0_VERTICES_PER_BLADE,
    GRASS_LOD1_VERTICES_PER_BLADE, MaterialType, Mesh, NaturePatch, NatureStand, export_mesh,
    geometric_meadow::{GeometricMeadowConfig, MeadowForm, generate_geometric_prototype},
    stand::inspect_glb_summary,
};
use std::path::{Path, PathBuf};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn assert_mesh_eq(a: &Mesh, b: &Mesh) {
    assert_eq!(a.vertices.len(), b.vertices.len());
    assert_eq!(a.indices, b.indices);
    for (va, vb) in a.vertices.iter().zip(&b.vertices) {
        assert_eq!(va.position, vb.position);
        assert_eq!(va.normal, vb.normal);
        assert_eq!(va.uv, vb.uv);
        assert_eq!(va.uv2, vb.uv2);
        assert_eq!(va.color, vb.color);
    }
}

fn glb_json(path: &Path) -> serde_json::Value {
    let bytes = std::fs::read(path).unwrap();
    assert!(bytes.len() > 20 && &bytes[0..4] == b"glTF");
    let json_len = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]) as usize;
    serde_json::from_slice(&bytes[20..20 + json_len]).unwrap()
}

const GRASS_TOML: &str = r##"
[asset]
kind = "nature_patch"
name = "Geometric Test"

[patch]
size = 12.0
seed = 123

[[groundcover.layers]]
kind = "grass"
name = "geo_grass"
density = 0.8
coverage = 0.9
height = 0.55
width = 0.045
curl = 0.9

[groundcover.layers.geometry]
form = "grass"
blade_count = 11
lod0_vertices_per_blade = 7
"##;

#[test]
fn geometric_grass_is_zero_alpha_and_has_lod_vertex_budgets() {
    let patch = NaturePatch::from_toml(GRASS_TOML).unwrap();
    let prototypes = patch.generate_groundcover_prototypes();
    assert_eq!(prototypes.len(), 1);
    let grass = &prototypes[0];
    assert_eq!(grass.lods.len(), 3);
    assert_eq!(
        grass.lods[0].mesh.vertex_count(),
        GRASS_BLADES_PER_CLUMP as usize * GRASS_LOD0_VERTICES_PER_BLADE
    );
    assert_eq!(
        grass.lods[1].mesh.vertex_count(),
        GRASS_BLADES_PER_CLUMP as usize * GRASS_LOD1_VERTICES_PER_BLADE
    );
    assert!(grass.lods[0].mesh.triangle_count() > grass.lods[1].mesh.triangle_count());
    assert_eq!(grass.lods[0].mesh.submeshes.len(), 1);
    assert_eq!(
        grass.lods[0].mesh.submeshes[0].material,
        MaterialType::GeometricFoliage
    );

    for (lod_index, verts_per_blade) in [(0usize, 7usize), (1, 3)] {
        let mesh = &grass.lods[lod_index].mesh;
        for blade in mesh.vertices.chunks(verts_per_blade) {
            assert_eq!(blade.len(), verts_per_blade);
            assert!(blade[0].color.z.abs() < 1e-5, "root t must be 0");
            assert!(
                (blade[verts_per_blade - 1].color.z - 1.0).abs() < 1e-5,
                "tip t must be 1"
            );
            assert!((blade[0].color.w - 1.0).abs() < 1e-5, "root stiffness");
            assert!(
                blade[verts_per_blade - 1].color.w.abs() < 1e-5,
                "tip stiffness"
            );
            for vertex in blade {
                assert!(vertex.position.is_finite());
                assert!((vertex.normal.length() - 1.0).abs() < 0.001);
                assert!(vertex.color.x > 0.0, "height stored in COLOR_0.x");
                assert!((0.0..=1.0).contains(&vertex.color.y));
                assert!((0.0..=1.0).contains(&vertex.color.z));
            }
        }
    }

    let dir = tempfile::tempdir().unwrap();
    let glb = dir.path().join("grass.glb");
    export_mesh(&grass.lods[0].mesh, &glb, &ExportConfig::default()).unwrap();
    let (_, material_count, has_alpha) = inspect_glb_summary(&glb).unwrap();
    assert!(
        !has_alpha,
        "geometric grass GLB must have zero MASK/BLEND materials"
    );
    assert!(material_count <= 3);
    let json = glb_json(&glb);
    let materials = json["materials"].as_array().unwrap();
    let geometric = materials
        .iter()
        .find(|material| material["name"] == "geometric_foliage")
        .expect("geometric foliage material");
    assert_eq!(geometric["doubleSided"], true);
    assert!(geometric.get("alphaMode").is_none());
    let geometric_index = materials
        .iter()
        .position(|material| material["name"] == "geometric_foliage")
        .unwrap();
    for mesh in json["meshes"].as_array().unwrap() {
        for primitive in mesh["primitives"].as_array().unwrap() {
            assert_eq!(
                primitive["material"].as_u64().unwrap() as usize,
                geometric_index
            );
        }
    }
}

#[test]
fn five_vertex_grass_blades_are_supported() {
    let patch = NaturePatch::from_toml(
        &GRASS_TOML.replace("lod0_vertices_per_blade = 7", "lod0_vertices_per_blade = 5"),
    )
    .unwrap();
    let prototypes = patch.generate_groundcover_prototypes();
    assert_eq!(
        prototypes[0].lods[0].mesh.vertex_count(),
        GRASS_BLADES_PER_CLUMP as usize * 5
    );
}

#[test]
fn pampas_has_lush_plumes_and_wildflowers_have_3d_heads() {
    let pampas_layer = midori_core::GroundcoverLayer {
        kind: midori_core::GroundcoverKind::Weed,
        name: "pampas".to_string(),
        density: 0.5,
        coverage: 0.8,
        patch_scale: 0.1,
        patch_softness: 0.3,
        seed_offset: 0.0,
        height: 1.45,
        width: 0.08,
        curl: 0.8,
        relief_scale: 0.3,
        relief_strength: 0.2,
        color_base: "#334411".to_string(),
        color_tip: "#f3e3b0".to_string(),
        cards: None,
        geometry: None,
        niche: None,
    };
    let pampas_config = GeometricMeadowConfig {
        form: MeadowForm::Pampas,
        ..GeometricMeadowConfig::default()
    };
    let pampas = generate_geometric_prototype(&pampas_layer, &pampas_config, 42);
    let lod0 = &pampas.lods[0].mesh;
    assert_eq!(
        pampas.lods[0].mesh.submeshes[0].material,
        MaterialType::GeometricFoliage
    );
    assert!(
        lod0.triangle_count() > 200,
        "pampas must carry real plume geometry"
    );
    let plume_vertices: Vec<_> = lod0.vertices.iter().filter(|v| v.color.z > 0.7).collect();
    assert!(
        plume_vertices.len() > 120,
        "pampas must not be bare sticks: only {} plume vertices",
        plume_vertices.len()
    );
    assert!(
        plume_vertices
            .iter()
            .all(|v| (0.82..=1.0).contains(&v.color.z)),
        "silky plume fronds must use the upper COLOR_0.b palette"
    );
    let max_y = lod0
        .vertices
        .iter()
        .map(|v| v.position.y)
        .fold(f32::MIN, f32::max);
    assert!((0.95..=1.28).contains(&max_y), "pampas height {max_y}");

    let flower_layer = midori_core::GroundcoverLayer {
        kind: midori_core::GroundcoverKind::Flower,
        name: "oxeye".to_string(),
        height: 0.48,
        width: 0.05,
        ..pampas_layer.clone()
    };
    let flower_config = GeometricMeadowConfig {
        form: MeadowForm::Wildflower,
        flower_count: Some(3),
        petal_count: Some(11),
        ..GeometricMeadowConfig::default()
    };
    let flowers = generate_geometric_prototype(&flower_layer, &flower_config, 42);
    let flower_mesh = &flowers.lods[0].mesh;
    let petal_vertices = flower_mesh
        .vertices
        .iter()
        .filter(|v| v.color.z >= 0.78)
        .count();
    assert!(petal_vertices >= 3 * 11 * 4, "radial 3D petals missing");
    assert!(flower_mesh.triangle_count() > 100);
}

#[test]
fn geometric_prototypes_are_deterministic() {
    let layer = midori_core::GroundcoverLayer {
        kind: midori_core::GroundcoverKind::Weed,
        name: "determinism".to_string(),
        density: 0.5,
        coverage: 0.8,
        patch_scale: 0.1,
        patch_softness: 0.3,
        seed_offset: 0.0,
        height: 1.4,
        width: 0.08,
        curl: 0.8,
        relief_scale: 0.3,
        relief_strength: 0.2,
        color_base: "#334411".to_string(),
        color_tip: "#f3e3b0".to_string(),
        cards: None,
        geometry: None,
        niche: None,
    };
    for form in [
        MeadowForm::Grass,
        MeadowForm::Pampas,
        MeadowForm::Wildflower,
        MeadowForm::Sedge,
    ] {
        let config = GeometricMeadowConfig {
            form,
            ..GeometricMeadowConfig::default()
        };
        let a = generate_geometric_prototype(&layer, &config, 987);
        let b = generate_geometric_prototype(&layer, &config, 987);
        assert_eq!(a.lods.len(), b.lods.len());
        for (la, lb) in a.lods.iter().zip(&b.lods) {
            assert_mesh_eq(&la.mesh, &lb.mesh);
        }
    }
}

const NICHE_TOML: &str = r##"
[asset]
kind = "nature_patch"
name = "Niche Partition"

[patch]
size = 32.0
seed = 5

[soil]
wetness_coverage = 0.48
wetness_scale = 0.11

[ecology]
canopy_shade = 0.85
canopy_scale = 0.08

[[groundcover.layers]]
kind = "weed"
name = "sun_pampas"
density = 0.8
coverage = 0.95
patch_scale = 0.20
patch_softness = 0.45
height = 1.4
width = 0.08

[groundcover.layers.geometry]
form = "pampas"

[groundcover.layers.niche]
light = [0.60, 1.0]
wind_exposure = [0.45, 1.0]
moisture = [0.0, 0.75]

[[groundcover.layers]]
kind = "weed"
name = "shade_sedge"
density = 0.8
coverage = 0.95
patch_scale = 0.20
patch_softness = 0.45
height = 0.45
width = 0.03

[groundcover.layers.geometry]
form = "sedge"

[groundcover.layers.niche]
light = [0.0, 0.50]
moisture = [0.45, 1.0]
"##;

#[test]
fn ecological_niche_partitions_pampas_and_sedges() {
    let patch = NaturePatch::from_toml(NICHE_TOML).unwrap();
    let field = patch.terrain_field();
    let sets = patch.generate_scatter_sets(8.0);
    assert_eq!(sets.len(), 2);
    let stats: Vec<(f32, f32, usize)> = sets
        .iter()
        .map(|set| {
            let mut light = 0.0;
            let mut moisture = 0.0;
            let mut count = 0usize;
            for instance in set.chunks.iter().flat_map(|chunk| &chunk.instances) {
                let sample = field.niche_at(instance.position[0], instance.position[2]);
                light += sample.light;
                moisture += sample.moisture;
                count += 1;
            }
            assert!(count > 10, "{} produced too few instances", set.layer_name);
            (light / count as f32, moisture / count as f32, count)
        })
        .collect();
    assert!(
        stats[0].0 > stats[1].0 + 0.10,
        "pampas should occupy brighter sites than sedges: {stats:?}"
    );
    assert!(
        stats[0].1 < stats[1].1,
        "sedges should occupy wetter sites than pampas: {stats:?}"
    );

    let sunny_pampas = midori_core::NichePreference {
        light: Some([0.6, 1.0]),
        ..Default::default()
    };
    let shaded = midori_core::NicheSample {
        light: 0.25,
        ..Default::default()
    };
    let sunlit = midori_core::NicheSample {
        light: 0.9,
        ..Default::default()
    };
    assert!(sunny_pampas.score(sunlit) > sunny_pampas.score(shaded));
}

#[test]
fn invalid_niche_and_geometry_paths_are_reported() {
    let bad_niche = NICHE_TOML.replace("light = [0.60, 1.0]", "light = [1.2, 0.4]");
    let err = NaturePatch::from_toml(&bad_niche).unwrap_err().to_string();
    assert!(err.contains("groundcover.layers[0].niche.light"), "{err}");

    let bad_geometry =
        GRASS_TOML.replace("lod0_vertices_per_blade = 7", "lod0_vertices_per_blade = 6");
    let err = NaturePatch::from_toml(&bad_geometry)
        .unwrap_err()
        .to_string();
    assert!(
        err.contains("groundcover.layers[0].geometry.lod0_vertices_per_blade"),
        "{err}"
    );
}

#[test]
fn existing_presets_remain_opt_out_and_hero_presets_are_geometric() {
    let root = repo_root();
    let existing_nature = [
        "alpine_meadow",
        "arid_scrub",
        "flowering_meadow",
        "pampas_meadow",
        "perth_jacaranda_carpet",
        "perth_verge_lawn",
        "temperate_forest_floor",
        "wa_banksia_woodland_floor",
        "wa_coastal_dune",
        "wa_jarrah_forest_floor",
        "wa_paperbark_wetland_edge",
    ];
    for name in existing_nature {
        let path = root.join(format!("presets/nature/{name}.toml"));
        let patch = NaturePatch::from_file(&path).unwrap();
        assert_eq!(patch.ecology.canopy_shade, 0.0, "{name}");
        for layer in &patch.groundcover.layers {
            assert!(layer.geometry.is_none(), "{name}: geometry must be opt-in");
            assert!(layer.niche.is_none(), "{name}: niche must be opt-in");
        }
        for prototype in patch.generate_groundcover_prototypes() {
            for lod in prototype.lods {
                assert!(
                    lod.mesh
                        .submeshes
                        .iter()
                        .all(|submesh| submesh.material != MaterialType::GeometricFoliage),
                    "{name}: legacy prototype must not use geometric foliage"
                );
            }
        }
    }

    let existing_stands = [
        "perth_pine_plantation",
        "wa_banksia_woodland",
        "wa_coastal_heath",
        "wa_flooded_gum_fringe",
        "wa_jarrah_marri_forest",
        "wa_paperbark_swamp",
        "wa_tuart_woodland",
    ];
    for name in existing_stands {
        let path = root.join(format!("presets/stands/{name}.toml"));
        let stand = NatureStand::from_file(&path).unwrap();
        assert!(stand.meadow_strata.is_empty(), "{name}");
        assert!(stand.strata.iter().all(|stratum| stratum.niche.is_none()));
    }

    let hero_meadow =
        NaturePatch::from_file(&root.join("presets/nature/got_windswept_meadow.toml")).unwrap();
    assert!(
        hero_meadow
            .groundcover
            .layers
            .iter()
            .any(|layer| layer.geometry.as_ref().map(|g| g.form) == Some(MeadowForm::Grass))
    );
    assert!(
        hero_meadow
            .groundcover
            .layers
            .iter()
            .any(|layer| layer.geometry.as_ref().map(|g| g.form) == Some(MeadowForm::Pampas))
    );

    let hero_stand =
        NatureStand::from_file(&root.join("presets/stands/got_tsushima_meadow.toml")).unwrap();
    assert_eq!(hero_stand.meadow_strata.len(), 6);
    assert!(hero_stand.strata.iter().any(|stratum| {
        stratum
            .species
            .iter()
            .any(|species| species.preset.contains("got_windswept_oak"))
    }));
}

#[test]
fn hero_meadow_palette_and_pampas_drifts_match_art_direction() {
    let root = repo_root();
    let meadow =
        NaturePatch::from_file(&root.join("presets/nature/got_windswept_meadow.toml")).unwrap();
    let sward = meadow
        .groundcover
        .layers
        .iter()
        .find(|layer| layer.name == "wind_swept_sward")
        .unwrap();
    assert!((0.35..=0.55).contains(&sward.height));
    assert_eq!(sward.color_base, "#2f4b1a");
    assert_eq!(sward.color_tip, "#b4c85a");

    let pampas = meadow
        .groundcover
        .layers
        .iter()
        .find(|layer| layer.name == "susuki_pampas_drifts")
        .unwrap();
    assert!((0.95..=1.28).contains(&pampas.height));
    assert!((0.30..=0.40).contains(&pampas.coverage));
    assert_eq!(pampas.color_base, "#3c5420");
    assert_eq!(pampas.color_tip, "#fff8e6");

    let stand =
        NatureStand::from_file(&root.join("presets/stands/got_tsushima_meadow.toml")).unwrap();
    let stand_pampas = stand
        .meadow_strata
        .iter()
        .find(|stratum| stratum.layer.name == "stand_susuki_drifts")
        .unwrap();
    assert!((0.30..=0.40).contains(&stand_pampas.layer.coverage));
    assert!((0.30..=0.40).contains(&stand_pampas.cover));
}
