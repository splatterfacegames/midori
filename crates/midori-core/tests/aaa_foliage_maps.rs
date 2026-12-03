use std::path::{Path, PathBuf};

use midori_core::{
    ExportConfig, LeafConfig, LodGenerationConfig, MaterialType, Species, SpeciesError, TextureSet,
    bake_bough_atlas_with_config, export_lod_meshes_to_bytes, generate_leaf_mesh,
    generate_lod_meshes_with_config, generate_tree,
};

fn preset(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../presets/species/{name}.toml"))
}

fn test_species() -> Species {
    Species::from_toml(
        r#"
[species]
name = "AAA Foliage Maps Test"

[trunk]
height = 4.0
radius = 0.30
segments = 5

[branches.level1]
count = 4
length = 1.8
segments = 4

[branches.level2]
count = 3
length = 0.9
segments = 3

[leaves]
count = 64
min_level = 1
size = 0.34
distribution = "both"
geometry = "domed_bough"
shape = "maple"

[canopy]
vertex_color = "tint_ao"
sky_visibility = true
sky_visibility_strength = 1.2

[textures]
resolution = 64
leaf_color = [0.30, 0.52, 0.18]
leaf_underside_color = [0.44, 0.52, 0.30]
bough_baker = true
bough_resolution = 64
bough_leaf_count = 16
bough_seed = 77
bark_coating = true
leaf_transmission = 0.5
"#,
    )
    .unwrap()
}

fn glb_json(glb: &[u8]) -> serde_json::Value {
    assert_eq!(&glb[0..4], b"glTF");
    let json_len = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
    assert_eq!(&glb[16..20], b"JSON");
    serde_json::from_slice(&glb[20..20 + json_len]).unwrap()
}

fn channel_range(texture: &midori_core::RgbaTexture, channel: usize) -> (u8, u8) {
    let mut min = u8::MAX;
    let mut max = u8::MIN;
    for pixel in texture.pixels.as_chunks::<4>().0 {
        min = min.min(pixel[channel]);
        max = max.max(pixel[channel]);
    }
    (min, max)
}

#[test]
fn hero_presets_enable_step2_features() {
    for name in ["got_windswept_oak", "got_crimson_maple"] {
        let species = Species::from_file(&preset(name)).unwrap();
        assert!(species.textures.bough_baker, "{name}");
        assert!(species.textures.bark_coating, "{name}");
        assert!(species.textures.leaf_transmission > 0.0, "{name}");
        assert!(species.canopy.sky_visibility, "{name}");
        assert_eq!(
            species.leaves.geometry,
            midori_core::LeafGeometry::DomedBough,
            "{name}"
        );
    }
}

#[test]
fn bough_baker_produces_synchronized_material_maps() {
    let species = test_species();
    let config = midori_core::BoughBakeConfig {
        resolution: 96,
        leaf_count: 18,
        seed: 123,
    };
    let a = bake_bough_atlas_with_config(&species, &config);
    let b = bake_bough_atlas_with_config(&species, &config);
    assert_eq!(a, b);
    assert_eq!(a.leaf_albedo.width, 96);
    assert_eq!(a.leaf_albedo.height, 96);
    for texture in [
        &a.leaf_back_albedo,
        &a.leaf_normal,
        &a.leaf_roughness_transmission,
    ] {
        assert_eq!(texture.width, a.leaf_albedo.width);
        assert_eq!(texture.height, a.leaf_albedo.height);
    }
    assert!(a.leaf_albedo.alpha_coverage() > 0.01);
    assert!(a.leaf_albedo.alpha_coverage() < 0.95);
    let albedo_alpha: Vec<u8> = a
        .leaf_albedo
        .pixels
        .as_chunks::<4>()
        .0
        .iter()
        .map(|pixel| pixel[3])
        .collect();
    for texture in [
        &a.leaf_back_albedo,
        &a.leaf_normal,
        &a.leaf_roughness_transmission,
    ] {
        let alpha: Vec<u8> = texture
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .map(|pixel| pixel[3])
            .collect();
        assert_eq!(alpha, albedo_alpha);
    }
    let (rough_min, rough_max) = channel_range(&a.leaf_roughness_transmission, 0);
    let (thick_min, thick_max) = channel_range(&a.leaf_roughness_transmission, 1);
    let (ao_min, ao_max) = channel_range(&a.leaf_roughness_transmission, 2);
    assert!(rough_max > rough_min);
    assert!(thick_max > thick_min);
    assert!(ao_max > ao_min);
    let (_, blue_max) = channel_range(&a.leaf_normal, 2);
    assert!(blue_max > 128);
}

#[test]
fn texture_set_opts_into_bough_and_bark_coating_maps() {
    let species = test_species();
    let textures = TextureSet::generate(&species);
    assert!(textures.leaf_albedo.is_some());
    assert!(textures.leaf_back_albedo.is_some());
    assert!(textures.leaf_normal.is_some());
    assert!(textures.leaf_roughness_transmission.is_some());
    assert!(textures.bark_coating.is_some());
    assert_eq!(textures.leaf_transmission, 0.5);
    let coating = textures.bark_coating.unwrap();
    assert_eq!(coating.width, 64);
    for channel in 0..3 {
        let (_, max) = channel_range(&coating, channel);
        assert!(max > 0, "bark coating channel {channel} is empty");
    }
}

#[test]
fn default_species_stays_free_of_step2_maps_and_fields() {
    let species = Species::from_toml(
        r#"
[species]
name = "Legacy"
[trunk]
height = 3.0
"#,
    )
    .unwrap();
    let value = serde_json::to_value(&species).unwrap();
    assert!(value["textures"].get("bough_baker").is_none());
    assert!(value["textures"].get("bark_coating").is_none());
    assert!(value["canopy"].get("sky_visibility").is_none());
    let textures = TextureSet::generate(&species);
    assert!(textures.leaf_albedo.is_none());
    assert!(textures.leaf_back_albedo.is_none());
    assert!(textures.leaf_normal.is_none());
    assert!(textures.leaf_roughness_transmission.is_none());
    assert!(textures.bark_coating.is_none());
    assert_eq!(textures.leaf_transmission, 0.0);
}

#[test]
fn domed_bough_is_six_triangles_per_cluster() {
    let species = Species::from_file(&preset("got_windswept_oak")).unwrap();
    let tree = generate_tree(&species, 42).unwrap();
    assert!(tree.leaves.len() >= 8);
    let leaves = tree.leaves[..8].to_vec();
    let config = LeafConfig::from_species(&species);
    let mesh = generate_leaf_mesh(&leaves, &config, &tree);
    assert_eq!(mesh.vertices.len(), 8 * 7);
    assert_eq!(mesh.triangle_count(), 8 * 6);
    for vertex in &mesh.vertices {
        assert!((vertex.normal.length() - 1.0).abs() < 1.0e-4);
        assert!(vertex.uv.is_finite());
    }
}

#[test]
fn sky_visibility_bakes_color_alpha_and_exports_volume() {
    let species = test_species();
    let tree = generate_tree(&species, 42).unwrap();
    let lods = generate_lod_meshes_with_config(&tree, &species, &LodGenerationConfig::balanced());
    let volume = lods.sky_visibility.as_ref().expect("missing sky volume");
    assert_eq!(volume.side, 32);
    assert_eq!(volume.values.len(), 32 * 32 * 32);
    let again =
        midori_core::bake_sky_visibility(&tree, species.canopy.sky_visibility_strength).unwrap();
    assert_eq!(volume, &again);

    let mut saw_occluded_vertex = false;
    for lod in &lods.meshes {
        for submesh in lod
            .mesh
            .submeshes
            .iter()
            .filter(|submesh| submesh.material == MaterialType::Leaves)
        {
            let start = submesh.index_start as usize;
            let end = start + submesh.index_count as usize;
            for &index in &lod.mesh.indices[start..end] {
                let alpha = lod.mesh.vertices[index as usize].color.w;
                assert!((0.0..=1.0).contains(&alpha));
                saw_occluded_vertex |= alpha < 0.99;
            }
        }
    }
    assert!(saw_occluded_vertex, "all canopy vertices see full sky");

    let glb = export_lod_meshes_to_bytes(&lods, &ExportConfig::default()).unwrap();
    let json = glb_json(&glb);
    let sky = &json["extras"]["midori"]["sky_visibility"];
    assert_eq!(sky["side"], 32);
    assert!(sky["origin"].as_array().is_some());
    assert!(sky["extent"].as_array().is_some());
    assert!(!sky["data"].as_str().unwrap().is_empty());
}

#[test]
fn gltf_exports_transmission_and_botanical_texture_extras() {
    let species = test_species();
    let tree = generate_tree(&species, 42).unwrap();
    let lods = generate_lod_meshes_with_config(&tree, &species, &LodGenerationConfig::balanced());
    let config = ExportConfig {
        textures: Some(TextureSet::generate(&species)),
        ..ExportConfig::default()
    };
    let glb = export_lod_meshes_to_bytes(&lods, &config).unwrap();
    let json = glb_json(&glb);
    let names: Vec<&str> = json["images"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|image| image["name"].as_str())
        .collect();
    for expected in [
        "leaf_albedo",
        "leaf_back_albedo",
        "leaf_normal",
        "leaf_roughness_transmission",
        "bark_coating",
    ] {
        assert!(names.contains(&expected), "missing image {expected}");
    }
    assert!(
        json["extensionsUsed"]
            .as_array()
            .unwrap()
            .iter()
            .any(|extension| extension == "KHR_materials_diffuse_transmission")
    );
    let transmission = &json["materials"][1]["extensions"]["KHR_materials_diffuse_transmission"];
    assert_eq!(transmission["diffuseTransmissionFactor"], 0.5);
    assert!(transmission["diffuseTransmissionTexture"]["index"].is_number());
    assert!(
        json["materials"][1]["extras"]["midori"]["leaf_back_albedo_texture"]["index"].is_number()
    );
    assert!(json["materials"][0]["extras"]["midori"]["bark_coating_texture"]["index"].is_number());
}

#[test]
fn step2_validation_uses_dotted_field_paths() {
    let err = Species::from_toml(
        r#"
[species]
name = "Invalid Step 2"
[trunk]
height = 3.0
[canopy]
sky_visibility_strength = 9.0
[textures]
bough_resolution = 8
bough_leaf_count = 10
leaf_transmission = 2.0
"#,
    )
    .unwrap_err();
    let SpeciesError::Validation(errors) = err else {
        panic!("expected validation errors");
    };
    let fields: Vec<&str> = errors.iter().map(|error| error.field.as_str()).collect();
    for expected in [
        "canopy.sky_visibility_strength",
        "textures.bough_resolution",
        "textures.bough_leaf_count",
        "textures.leaf_transmission",
    ] {
        assert!(fields.contains(&expected), "missing {expected}: {fields:?}");
    }
}
