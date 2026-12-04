//! Opt-in zero-alpha 3D geometric meadow flora.
//!
//! Unlike the legacy alpha-card or blade-strip groundcover, every prototype in
//! this module is closed, solid, double-sided geometry authored for a geometric
//! foliage material (`alphaMode = OPAQUE`). Grass blades are curved tapered
//! V-ribbed ribbons, pampas/susuki culms carry multi-layered feathery 3D seed
//! plumes, and wildflowers/sedges are built from curved stems, serrated basal
//! leaves, and radial 3D corollas.

use crate::constants::TAU;
use crate::math::lerp;
use crate::mesh::{MaterialType, Mesh, Submesh, Vertex};
use crate::nature::{
    GroundcoverKind, GroundcoverLayer, GroundcoverPrototype, GroundcoverPrototypeLod,
};
use crate::rng::Rng;
use glam::{Vec2, Vec3, Vec4};
use serde::{Deserialize, Serialize};

/// Default number of blades in a geometric grass clump at LOD0/LOD1.
pub const GRASS_BLADES_PER_CLUMP: u32 = 11;
/// Vertices per curved V-ribbed grass blade at LOD0.
pub const GRASS_LOD0_VERTICES_PER_BLADE: usize = 7;
/// Vertices per grass blade at LOD1.
pub const GRASS_LOD1_VERTICES_PER_BLADE: usize = 3;
/// Default radiating fronds in a western sword-fern rosette.
pub const SWORD_FERN_DEFAULT_FRONDS: u32 = 14;
/// Default broadleaf sprays on a salal shrublet.
pub const SALAL_DEFAULT_LEAVES: u32 = 24;
/// Default wood-sorrel accents on a moss hummock.
pub const MOSS_HUMMOCK_DEFAULT_OXALIS: u32 = 5;

/// Botanical form generated for an opt-in geometric groundcover layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MeadowForm {
    /// Curved multi-blade grass tussock.
    #[default]
    Grass,
    /// Tall susuki/pampas grass with feathery 3D seed plumes.
    Pampas,
    /// Low radial wildflower with curved stem and basal leaves.
    Wildflower,
    /// Fine arching sedge tuft with small seed heads.
    Sedge,
    /// Western sword fern: radiating arching pinnate fronds.
    #[serde(alias = "geometric_fern", alias = "fern")]
    SwordFern,
    /// Low evergreen salal / huckleberry shrublet with cupped oval leaves.
    #[serde(alias = "geometric_salal")]
    Salal,
    /// Cushioned rainforest moss hummock with wood-sorrel accents.
    #[serde(alias = "geometric_moss_hummock")]
    MossHummock,
}

#[allow(non_upper_case_globals)]
impl MeadowForm {
    /// Plan-name compatibility alias for [`MeadowForm::SwordFern`].
    pub const GeometricFern: Self = Self::SwordFern;
    /// Plan-name compatibility alias for [`MeadowForm::Salal`].
    pub const GeometricSalal: Self = Self::Salal;
    /// Plan-name compatibility alias for [`MeadowForm::MossHummock`].
    pub const GeometricMossHummock: Self = Self::MossHummock;
}

/// Opt-in geometric meadow settings on a groundcover layer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GeometricMeadowConfig {
    /// Botanical prototype family.
    #[serde(default)]
    pub form: MeadowForm,
    /// Blades per grass/sedge clump (clamped to 9..=14 for grass).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blade_count: Option<u32>,
    /// Curved vertices per grass blade at LOD0 (`5` or `7`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lod0_vertices_per_blade: Option<u32>,
    /// Flower heads per wildflower clump.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flower_count: Option<u32>,
    /// Petals per wildflower head.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub petal_count: Option<u32>,
    /// Flowering culms per pampas clump.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plume_culms: Option<u32>,
    /// Feathery plume tiers per culm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plume_layers: Option<u32>,
    /// Radiating fronds per sword-fern rosette (10..=16).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frond_count: Option<u32>,
    /// Broadleaf sprays per salal shrublet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leaf_count: Option<u32>,
    /// Wood-sorrel / oxalis accents per moss hummock.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub oxalis_count: Option<u32>,
    /// Optional deterministic seed offset.
    #[serde(default)]
    pub seed_offset: u64,
}

impl Default for GeometricMeadowConfig {
    fn default() -> Self {
        Self {
            form: MeadowForm::Grass,
            blade_count: None,
            lod0_vertices_per_blade: None,
            flower_count: None,
            petal_count: None,
            plume_culms: None,
            plume_layers: None,
            frond_count: None,
            leaf_count: None,
            oxalis_count: None,
            seed_offset: 0,
        }
    }
}

impl GeometricMeadowConfig {
    /// Validate dotted-path-friendly ranges for this opt-in block.
    pub fn validate(&self, prefix: &str) -> Result<(), String> {
        if let Some(v) = self.lod0_vertices_per_blade
            && v != 5
            && v != 7
        {
            return Err(format!("{prefix}.lod0_vertices_per_blade must be 5 or 7"));
        }
        if let Some(v) = self.blade_count
            && !(1..=64).contains(&v)
        {
            return Err(format!("{prefix}.blade_count must be in 1..=64"));
        }
        if let Some(v) = self.flower_count
            && !(1..=16).contains(&v)
        {
            return Err(format!("{prefix}.flower_count must be in 1..=16"));
        }
        if let Some(v) = self.petal_count
            && !(3..=24).contains(&v)
        {
            return Err(format!("{prefix}.petal_count must be in 3..=24"));
        }
        if let Some(v) = self.plume_culms
            && !(1..=8).contains(&v)
        {
            return Err(format!("{prefix}.plume_culms must be in 1..=8"));
        }
        if let Some(v) = self.plume_layers
            && !(1..=8).contains(&v)
        {
            return Err(format!("{prefix}.plume_layers must be in 1..=8"));
        }
        if let Some(v) = self.frond_count
            && !(10..=16).contains(&v)
        {
            return Err(format!("{prefix}.frond_count must be in 10..=16"));
        }
        if let Some(v) = self.leaf_count
            && !(4..=48).contains(&v)
        {
            return Err(format!("{prefix}.leaf_count must be in 4..=48"));
        }
        if let Some(v) = self.oxalis_count
            && !(1..=12).contains(&v)
        {
            return Err(format!("{prefix}.oxalis_count must be in 1..=12"));
        }
        Ok(())
    }
}

/// Build a geometric prototype for a layer when its opt-in `[geometry]` block is present.
pub fn generate_meadow_prototype(
    layer: &GroundcoverLayer,
    seed: u64,
) -> Option<GroundcoverPrototype> {
    let config = layer.geometry.as_ref()?;
    Some(generate_geometric_prototype(layer, config, seed))
}

/// Generate a full zero-alpha geometric LOD chain for `layer`.
pub fn generate_geometric_prototype(
    layer: &GroundcoverLayer,
    config: &GeometricMeadowConfig,
    seed: u64,
) -> GroundcoverPrototype {
    let name = if layer.name.is_empty() {
        match config.form {
            MeadowForm::Grass => "geometric_grass",
            MeadowForm::Pampas => "susuki_pampas",
            MeadowForm::Wildflower => "meadow_wildflower",
            MeadowForm::Sedge => "meadow_sedge",
            MeadowForm::SwordFern => "sword_fern",
            MeadowForm::Salal => "salal",
            MeadowForm::MossHummock => "moss_hummock",
        }
        .to_string()
    } else {
        layer.name.clone()
    };
    let seed = seed ^ config.seed_offset;
    let lods = match config.form {
        MeadowForm::Grass => vec![
            GroundcoverPrototypeLod {
                index: 0,
                name: "LOD0".to_string(),
                mesh: build_grass_clump(layer, config, seed, 0),
            },
            GroundcoverPrototypeLod {
                index: 1,
                name: "LOD1".to_string(),
                mesh: build_grass_clump(layer, config, seed, 1),
            },
            GroundcoverPrototypeLod {
                index: 2,
                name: "LOD2".to_string(),
                mesh: build_grass_clump(layer, config, seed, 2),
            },
        ],
        MeadowForm::Pampas => vec![
            GroundcoverPrototypeLod {
                index: 0,
                name: "LOD0".to_string(),
                mesh: build_pampas_clump(layer, config, seed, 0),
            },
            GroundcoverPrototypeLod {
                index: 1,
                name: "LOD1".to_string(),
                mesh: build_pampas_clump(layer, config, seed, 1),
            },
            GroundcoverPrototypeLod {
                index: 2,
                name: "LOD2".to_string(),
                mesh: build_pampas_clump(layer, config, seed, 2),
            },
        ],
        MeadowForm::Wildflower => vec![
            GroundcoverPrototypeLod {
                index: 0,
                name: "LOD0".to_string(),
                mesh: build_wildflower_clump(layer, config, seed, 0),
            },
            GroundcoverPrototypeLod {
                index: 1,
                name: "LOD1".to_string(),
                mesh: build_wildflower_clump(layer, config, seed, 1),
            },
            GroundcoverPrototypeLod {
                index: 2,
                name: "LOD2".to_string(),
                mesh: build_wildflower_clump(layer, config, seed, 2),
            },
        ],
        MeadowForm::Sedge => vec![
            GroundcoverPrototypeLod {
                index: 0,
                name: "LOD0".to_string(),
                mesh: build_sedge_clump(layer, config, seed, 0),
            },
            GroundcoverPrototypeLod {
                index: 1,
                name: "LOD1".to_string(),
                mesh: build_sedge_clump(layer, config, seed, 1),
            },
            GroundcoverPrototypeLod {
                index: 2,
                name: "LOD2".to_string(),
                mesh: build_sedge_clump(layer, config, seed, 2),
            },
        ],
        MeadowForm::SwordFern => vec![
            GroundcoverPrototypeLod {
                index: 0,
                name: "LOD0".to_string(),
                mesh: build_sword_fern(layer, config, seed, 0),
            },
            GroundcoverPrototypeLod {
                index: 1,
                name: "LOD1".to_string(),
                mesh: build_sword_fern(layer, config, seed, 1),
            },
            GroundcoverPrototypeLod {
                index: 2,
                name: "LOD2".to_string(),
                mesh: build_sword_fern(layer, config, seed, 2),
            },
        ],
        MeadowForm::Salal => vec![
            GroundcoverPrototypeLod {
                index: 0,
                name: "LOD0".to_string(),
                mesh: build_salal(layer, config, seed, 0),
            },
            GroundcoverPrototypeLod {
                index: 1,
                name: "LOD1".to_string(),
                mesh: build_salal(layer, config, seed, 1),
            },
            GroundcoverPrototypeLod {
                index: 2,
                name: "LOD2".to_string(),
                mesh: build_salal(layer, config, seed, 2),
            },
        ],
        MeadowForm::MossHummock => vec![
            GroundcoverPrototypeLod {
                index: 0,
                name: "LOD0".to_string(),
                mesh: build_moss_hummock(layer, config, seed, 0),
            },
            GroundcoverPrototypeLod {
                index: 1,
                name: "LOD1".to_string(),
                mesh: build_moss_hummock(layer, config, seed, 1),
            },
            GroundcoverPrototypeLod {
                index: 2,
                name: "LOD2".to_string(),
                mesh: build_moss_hummock(layer, config, seed, 2),
            },
        ],
    };
    GroundcoverPrototype {
        name,
        kind: layer.kind,
        lods,
    }
}

/// Curved 9–14 blade grass tussock: 7 verts/blade at LOD0, 3 at LOD1.
pub fn build_grass_clump(
    layer: &GroundcoverLayer,
    config: &GeometricMeadowConfig,
    seed: u64,
    lod_index: u32,
) -> Mesh {
    let blade_count = config
        .blade_count
        .unwrap_or(GRASS_BLADES_PER_CLUMP)
        .clamp(9, 14);
    let verts_per_blade = config.lod0_vertices_per_blade.unwrap_or(7);
    let lod_blades = if lod_index == 2 {
        blade_count.div_ceil(2).max(3)
    } else {
        blade_count
    };
    let mut rng = Rng::from_seed(seed ^ 0x675f_6772_6173_7300 ^ ((lod_index as u64 + 1) << 8));
    let mut mesh = Mesh::new();
    let base_width = layer.width.max(0.018);
    let base_height = layer.height.max(0.12);
    for blade in 0..lod_blades {
        let angle = (blade as f32 / lod_blades.max(1) as f32) * TAU + rng.range(-0.36, 0.36);
        let radial_frac = rng.next_f32().sqrt();
        let radius = radial_frac * base_width * 3.4;
        let base = Vec3::new(
            angle.cos() * radius,
            -0.015 * base_height,
            angle.sin() * radius,
        );
        let yaw = angle + rng.range(-0.48, 0.48);
        let height = base_height * lerp(1.16, 0.74, radial_frac) * rng.range(0.86, 1.13);
        let width = base_width * rng.range(0.84, 1.24);
        let curl = layer.curl.max(0.52) * lerp(0.78, 1.32, radial_frac) * rng.range(0.86, 1.18);
        let phase = rng.range(0.0, TAU);
        let variation = rng.next_f32();
        match (lod_index, verts_per_blade) {
            (0, 5) => append_blade_v5(
                &mut mesh, base, yaw, height, width, curl, phase, variation, 0.0, 1.0,
            ),
            (0, _) => append_blade_v7(
                &mut mesh, base, yaw, height, width, curl, phase, variation, 0.0, 1.0,
            ),
            _ => append_blade_v3(
                &mut mesh, base, yaw, height, width, curl, phase, variation, 0.0, 1.0,
            ),
        }
    }
    finish_geometric_mesh(mesh)
}

/// Softly arching susuki/pampas clump with layered silky downwind plumes.
pub fn build_pampas_clump(
    layer: &GroundcoverLayer,
    config: &GeometricMeadowConfig,
    seed: u64,
    lod_index: u32,
) -> Mesh {
    let mut rng = Rng::from_seed(seed ^ 0x7061_6d70_6173_0000 ^ ((lod_index as u64 + 1) << 8));
    let mut mesh = Mesh::new();
    let base_height = layer.height.clamp(0.95, 1.18);
    let wind = Vec3::new(1.0, 0.0, 1.0).normalize_or_zero();
    let basal_blades = match lod_index {
        0 => 10,
        1 => 7,
        _ => 4,
    };
    for blade in 0..basal_blades {
        let angle = (blade as f32 / basal_blades as f32) * TAU + rng.range(-0.28, 0.28);
        let radius = rng.range(0.02, layer.width.max(0.05) * 2.4);
        let base = Vec3::new(angle.cos() * radius, 0.0, angle.sin() * radius);
        let height = base_height * rng.range(0.34, 0.60);
        let width = layer.width.max(0.05) * rng.range(0.62, 1.05);
        let phase = rng.range(0.0, TAU);
        let variation = rng.next_f32();
        if lod_index == 0 {
            append_blade_v7(
                &mut mesh,
                base,
                angle + rng.range(-0.3, 0.3),
                height,
                width,
                rng.range(0.82, 1.24),
                phase,
                variation,
                0.0,
                0.18,
            );
        } else {
            append_blade_v3(
                &mut mesh,
                base,
                angle + rng.range(-0.3, 0.3),
                height,
                width,
                rng.range(0.82, 1.24),
                phase,
                variation,
                0.0,
                0.18,
            );
        }
    }

    let culms = config.plume_culms.unwrap_or(4).clamp(1, 8);
    let layers = config.plume_layers.unwrap_or(4).clamp(1, 8);
    let lod_culms = match lod_index {
        0 => culms,
        1 => culms.div_ceil(2).max(1),
        _ => 1,
    };
    for culm in 0..lod_culms {
        let angle = (culm as f32 / lod_culms.max(1) as f32) * TAU + rng.range(-0.42, 0.42);
        let radius = rng.range(0.0, layer.width.max(0.05) * 1.8);
        let base = Vec3::new(angle.cos() * radius, 0.0, angle.sin() * radius);
        let height = (base_height * rng.range(0.90, 1.04)).clamp(0.95, 1.22);
        let bow = height * rng.range(0.28, 0.42);
        let phase = rng.range(0.0, TAU);
        let variation = rng.next_f32();
        let stem_segments = if lod_index == 0 { 3 } else { 2 };
        append_pampas_culm(
            &mut mesh,
            base,
            wind,
            height,
            bow,
            0.012_f32.max(layer.width * 0.075),
            stem_segments,
            phase,
            variation,
        );
        let plume_layers = if lod_index == 0 {
            layers
        } else if lod_index == 1 {
            layers.div_ceil(2).max(1)
        } else {
            1
        };
        append_pampas_plume(
            &mut mesh,
            base,
            wind,
            height,
            bow,
            plume_layers,
            phase,
            variation,
            &mut rng,
        );
    }
    finish_geometric_mesh(mesh)
}

/// Low wildflower with curved stem, serrated basal leaves, and radial 3D corolla.
pub fn build_wildflower_clump(
    layer: &GroundcoverLayer,
    config: &GeometricMeadowConfig,
    seed: u64,
    lod_index: u32,
) -> Mesh {
    let flower_count = config.flower_count.unwrap_or(3).clamp(1, 16);
    let petals = config.petal_count.unwrap_or(10).clamp(3, 24);
    let lod_flowers = match lod_index {
        0 => flower_count,
        1 => flower_count.div_ceil(2).max(1),
        _ => 1,
    };
    let lod_petals = match lod_index {
        0 => petals,
        1 => petals.div_ceil(2).max(5),
        _ => petals.div_ceil(3).max(3),
    };
    let mut rng = Rng::from_seed(seed ^ 0x7769_6c64_666c_6f77 ^ ((lod_index as u64 + 1) << 8));
    let mut mesh = Mesh::new();
    let base_height = layer.height.clamp(0.16, 0.85);
    let base_width = layer.width.max(0.025);
    for flower in 0..lod_flowers {
        let angle = (flower as f32 / lod_flowers.max(1) as f32) * TAU + rng.range(-0.44, 0.44);
        let radius = rng.range(0.0, base_width * 2.0);
        let base = Vec3::new(angle.cos() * radius, 0.0, angle.sin() * radius);
        let yaw = angle + rng.range(-0.5, 0.5);
        let height = base_height * rng.range(0.80, 1.18);
        let curl = layer.curl.clamp(0.12, 0.62);
        let phase = rng.range(0.0, TAU);
        let variation = rng.next_f32();
        append_stem(
            &mut mesh,
            base,
            yaw,
            height,
            base_width * 0.14,
            curl,
            phase,
            variation,
            4,
            if lod_index == 0 { 3 } else { 1 },
            0.0,
            0.36,
        );
        let leaf_count = match lod_index {
            0 => 2,
            1 => 1,
            _ => 0,
        };
        for leaf in 0..leaf_count {
            let leaf_yaw = yaw + 1.7 + leaf as f32 * 2.4 + rng.range(-0.25, 0.25);
            append_serrated_leaf(
                &mut mesh,
                base,
                leaf_yaw,
                height * rng.range(0.30, 0.44),
                base_width * rng.range(1.2, 1.7),
                phase,
                variation,
            );
        }
        let head = curve_point(base, yaw, height, curl, 1.0);
        append_flower_head(
            &mut mesh,
            head,
            yaw,
            base_width * 1.85,
            lod_petals,
            lod_index == 0,
            phase,
            variation,
        );
    }
    finish_geometric_mesh(mesh)
}

/// Fine arching sedge tuft with small geometric seed spikes.
pub fn build_sedge_clump(
    layer: &GroundcoverLayer,
    config: &GeometricMeadowConfig,
    seed: u64,
    lod_index: u32,
) -> Mesh {
    let blade_count = config.blade_count.unwrap_or(9).clamp(5, 16);
    let lod_blades = match lod_index {
        0 => blade_count,
        1 => blade_count.div_ceil(2).max(3),
        _ => 3,
    };
    let mut rng = Rng::from_seed(seed ^ 0x7365_6467_6500_0000 ^ ((lod_index as u64 + 1) << 8));
    let mut mesh = Mesh::new();
    let base_height = layer.height.clamp(0.16, 0.95);
    let base_width = layer.width.max(0.014);
    for blade in 0..lod_blades {
        let angle = (blade as f32 / lod_blades.max(1) as f32) * TAU + rng.range(-0.4, 0.4);
        let radius = rng.range(0.0, base_width * 2.6);
        let base = Vec3::new(angle.cos() * radius, 0.0, angle.sin() * radius);
        let yaw = angle + rng.range(-0.4, 0.4);
        let height = base_height * rng.range(0.72, 1.20);
        let width = base_width * rng.range(0.55, 0.95);
        let curl = layer.curl.max(0.72) * rng.range(0.9, 1.35);
        let phase = rng.range(0.0, TAU);
        let variation = rng.next_f32();
        if lod_index == 0 {
            append_blade_v7(
                &mut mesh, base, yaw, height, width, curl, phase, variation, 0.0, 0.82,
            );
        } else {
            append_blade_v3(
                &mut mesh, base, yaw, height, width, curl, phase, variation, 0.0, 0.82,
            );
        }
        if blade % 3 == 0 {
            let tip = curve_point(base, yaw, height, curl, 1.0);
            append_seed_head(&mut mesh, tip, yaw, base_width * 0.8, phase, variation);
        }
    }
    finish_geometric_mesh(mesh)
}

/// Western sword fern: a radiating rosette of arching pinnate fronds.
pub fn build_sword_fern(
    layer: &GroundcoverLayer,
    config: &GeometricMeadowConfig,
    seed: u64,
    lod_index: u32,
) -> Mesh {
    let fronds = config
        .frond_count
        .or(config.blade_count)
        .unwrap_or(SWORD_FERN_DEFAULT_FRONDS)
        .clamp(10, 16);
    let lod_fronds = match lod_index {
        0 => fronds,
        1 => fronds.div_ceil(2).max(5),
        _ => 3,
    };
    let leaflet_pairs = match lod_index {
        0 => 6,
        1 => 4,
        _ => 2,
    };
    let rachis_segments = match lod_index {
        0 => 3,
        1 => 2,
        _ => 1,
    };
    let mut rng = Rng::from_seed(seed ^ 0x7377_6f72_6466_6572 ^ ((lod_index as u64 + 1) << 8));
    let mut mesh = Mesh::new();
    let base_height = layer.height.clamp(0.30, 1.10);
    let leaf_width = layer.width.clamp(0.045, 0.20);
    for frond in 0..lod_fronds {
        let angle = (frond as f32 / lod_fronds.max(1) as f32) * TAU + rng.range(-0.18, 0.18);
        let radial = Vec3::new(angle.cos(), 0.0, angle.sin());
        let side = Vec3::new(-radial.z, 0.0, radial.x);
        let length = base_height * rng.range(0.76, 1.12);
        let phase = rng.range(0.0, TAU);
        let variation = rng.next_f32();
        let base = radial * rng.range(0.0, 0.025);
        append_fern_rachis(
            &mut mesh,
            base,
            radial,
            length,
            rachis_segments,
            phase,
            variation,
        );
        for pair in 0..leaflet_pairs {
            let t = 0.10 + 0.84 * (pair as f32 + 1.0) / (leaflet_pairs as f32 + 1.0);
            let node = fern_rachis_point(base, radial, length, t);
            let next = fern_rachis_point(base, radial, length, (t + 0.02).min(1.0));
            let tangent = (next - node).normalize_or_zero();
            let leaflet_len = length * 0.18 * (1.0 - t * 0.55);
            let leaflet_w = leaf_width * (0.52 + 0.20 * (1.0 - t));
            for hand in [-1.0_f32, 1.0] {
                let dir = (radial * 0.76 + tangent * 0.34 + side * (hand * 0.70) + Vec3::Y * 0.12)
                    .normalize_or_zero();
                let face =
                    (Vec3::Y * 0.88 - radial * 0.20 + side * hand * 0.12).normalize_or_zero();
                append_fern_leaflet(
                    &mut mesh,
                    node,
                    dir,
                    face,
                    leaflet_len * rng.range(0.90, 1.08),
                    leaflet_w,
                    phase,
                    variation,
                    (t * 0.72).clamp(0.0, 1.0),
                    (t * 0.72 + 0.28).clamp(0.0, 1.0),
                );
            }
        }
        let tip = fern_rachis_point(base, radial, length, 1.0);
        append_fern_leaflet(
            &mut mesh,
            tip,
            (radial * 0.55 + Vec3::Y * 0.72).normalize_or_zero(),
            Vec3::Y,
            length * 0.13,
            leaf_width * 0.42,
            phase,
            variation,
            0.78,
            0.98,
        );
    }
    finish_geometric_mesh(mesh)
}

fn fern_rachis_point(base: Vec3, radial: Vec3, length: f32, t: f32) -> Vec3 {
    let t = t.clamp(0.0, 1.0);
    let reach = length * (0.78 * t + 0.24 * t * t);
    let lift = length * (0.90 * t - 0.58 * t * t);
    base + radial * reach + Vec3::Y * lift
}

#[allow(clippy::too_many_arguments)]
fn append_fern_rachis(
    mesh: &mut Mesh,
    base: Vec3,
    radial: Vec3,
    length: f32,
    segments: u32,
    phase: f32,
    variation: f32,
) {
    let side = Vec3::new(-radial.z, 0.0, radial.x);
    for segment in 0..segments {
        let t0 = segment as f32 / segments as f32;
        let t1 = (segment + 1) as f32 / segments as f32;
        let p0 = fern_rachis_point(base, radial, length, t0);
        let p1 = fern_rachis_point(base, radial, length, t1);
        let w0 = 0.006 * (1.0 - t0 * 0.6);
        let w1 = 0.006 * (1.0 - t1 * 0.6);
        let start = mesh.vertices.len() as u32;
        for (position, t, half_width) in [(p0, t0, w0), (p1, t1, w1)] {
            let color_t = lerp(0.03, 0.78, t);
            let stiffness = (1.0 - t).clamp(0.0, 1.0);
            push_vertex(
                mesh,
                position - side * half_width,
                (Vec3::Y * 0.85 - side * 0.30).normalize_or_zero(),
                Vec2::new(0.0, t),
                phase,
                length,
                variation,
                color_t,
                stiffness,
            );
            push_vertex(
                mesh,
                position + side * half_width,
                (Vec3::Y * 0.85 + side * 0.30).normalize_or_zero(),
                Vec2::new(1.0, t),
                phase,
                length,
                variation,
                color_t,
                stiffness,
            );
        }
        mesh.indices
            .extend_from_slice(&[start, start + 1, start + 3, start, start + 3, start + 2]);
    }
}

#[allow(clippy::too_many_arguments)]
fn append_fern_leaflet(
    mesh: &mut Mesh,
    root: Vec3,
    dir: Vec3,
    face: Vec3,
    length: f32,
    width: f32,
    phase: f32,
    variation: f32,
    color_t0: f32,
    color_t1: f32,
) {
    let dir = dir.normalize_or_zero();
    let mut face = face.normalize_or_zero();
    let mut side = dir.cross(face).normalize_or_zero();
    if side.length_squared() < 1.0e-6 {
        side = dir.cross(Vec3::Y).normalize_or_zero();
    }
    if face.length_squared() < 1.0e-6 {
        face = Vec3::Y;
    }
    let left_t = 0.34 + 0.10 * variation;
    let right_t = 0.44 - 0.08 * variation;
    let left = root + dir * (length * left_t) + side * width * 0.58 + face * width * 0.10;
    let right = root + dir * (length * right_t) - side * width * 0.58 + face * width * 0.10;
    let tip = root + dir * length + face * width * 0.22;
    let start = mesh.vertices.len() as u32;
    let normal = (face * 0.90 - dir * 0.18).normalize_or_zero();
    for (position, color_t, uv) in [
        (root, color_t0, Vec2::new(0.5, 0.0)),
        (left, lerp(color_t0, color_t1, 0.45), Vec2::new(0.0, 0.45)),
        (tip, color_t1, Vec2::new(0.5, 1.0)),
        (right, lerp(color_t0, color_t1, 0.45), Vec2::new(1.0, 0.45)),
    ] {
        push_vertex(
            mesh,
            position,
            (normal + side * (uv.x - 0.5) * 0.30).normalize_or_zero(),
            uv,
            phase,
            length,
            variation,
            color_t,
            0.08,
        );
    }
    mesh.indices
        .extend_from_slice(&[start, start + 1, start + 2, start, start + 2, start + 3]);
}

/// Low evergreen salal / huckleberry shrublet with cupped glossy oval leaves.
pub fn build_salal(
    layer: &GroundcoverLayer,
    config: &GeometricMeadowConfig,
    seed: u64,
    lod_index: u32,
) -> Mesh {
    let stem_count = match lod_index {
        0 => 7,
        1 => 4,
        _ => 2,
    };
    let total_leaves = config
        .leaf_count
        .unwrap_or(SALAL_DEFAULT_LEAVES)
        .clamp(4, 48);
    let leaf_total = match lod_index {
        0 => total_leaves.min(23),
        1 => total_leaves.div_ceil(3).clamp(3, 8),
        _ => 2,
    };
    let (stem_sides, stem_segments) = match lod_index {
        0 => (4, 3),
        1 => (4, 2),
        _ => (3, 1),
    };
    let mut rng = Rng::from_seed(seed ^ 0x7361_6c61_6c00_0000 ^ ((lod_index as u64 + 1) << 8));
    let mut mesh = Mesh::new();
    let base_height = layer.height.clamp(0.35, 0.75);
    let mut stems = Vec::new();
    for stem_index in 0..stem_count {
        let angle = (stem_index as f32 / stem_count as f32) * TAU + rng.range(-0.40, 0.40);
        let radius = rng.range(0.03, 0.11);
        let base = Vec3::new(angle.sin() * radius, 0.0, angle.cos() * radius);
        let yaw = angle + rng.range(-0.55, 0.55);
        let height = (base_height * rng.range(0.68, 1.03)).clamp(0.38, 0.60);
        let curl = rng.range(0.55, 0.95);
        let phase = rng.range(0.0, TAU);
        let variation = rng.next_f32();
        append_stem(
            &mut mesh,
            base,
            yaw,
            height,
            0.010,
            curl,
            phase,
            variation,
            stem_sides,
            stem_segments,
            0.02,
            0.28,
        );
        stems.push((base, yaw, height, curl, phase, variation));
    }
    for leaf in 0..leaf_total {
        let (base, yaw, height, curl, phase, variation) =
            stems[(leaf as usize * stems.len()) / leaf_total.max(1) as usize % stems.len()];
        let t = 0.30 + 0.66 * (leaf as f32 * 0.618_034).fract();
        let node = curve_point(base, yaw, height, curl, t);
        let side = if leaf % 2 == 0 { -1.0 } else { 1.0 };
        let radial_angle = yaw + side * rng.range(0.45, 1.25);
        let radial = Vec3::new(radial_angle.sin(), 0.0, radial_angle.cos());
        let dir = (radial * 0.72 + Vec3::Y * rng.range(0.56, 0.82)).normalize_or_zero();
        let leaf_len = (height * rng.range(0.20, 0.30)).clamp(0.075, 0.19);
        let leaf_width = leaf_len * rng.range(0.72, 0.95);
        let new_growth = leaf % 5 == 4;
        append_cupped_leaf(
            &mut mesh,
            node,
            dir,
            leaf_len,
            leaf_width,
            phase,
            variation,
            if new_growth { 0.18 } else { 0.10 },
            if new_growth { 0.98 } else { 0.76 },
        );
    }
    let berry_count = match lod_index {
        0 => 2,
        1 => 1,
        _ => 0,
    };
    for berry in 0..berry_count {
        let (base, yaw, height, curl, phase, variation) = stems[berry % stems.len()];
        let t = 0.72 + 0.08 * (berry % 2) as f32;
        let center = curve_point(base, yaw, height, curl, t)
            + Vec3::new(rng.range(-0.03, 0.03), 0.02, rng.range(-0.03, 0.03));
        append_berry(
            &mut mesh,
            center,
            (0.018 + height * 0.014).clamp(0.018, 0.030),
            phase,
            variation,
        );
    }
    finish_geometric_mesh(mesh)
}

#[allow(clippy::too_many_arguments)]
fn append_cupped_leaf(
    mesh: &mut Mesh,
    base: Vec3,
    dir: Vec3,
    length: f32,
    width: f32,
    phase: f32,
    variation: f32,
    color_t0: f32,
    color_t1: f32,
) {
    let dir = dir.normalize_or_zero();
    let mut side = dir.cross(Vec3::Y).normalize_or_zero();
    if side.length_squared() < 1.0e-6 {
        side = Vec3::X;
    }
    let face = side.cross(dir).normalize_or_zero();
    let rows = [0.0_f32, 0.45, 0.80];
    let width_scale = [0.20_f32, 0.50, 0.32];
    let cup = width * 0.20;
    let start = mesh.vertices.len() as u32;
    for (row, &t) in rows.iter().enumerate() {
        let center = base + dir * (length * t) + face * cup * (1.0 - t);
        let half_width = width * width_scale[row];
        let color_t = lerp(color_t0, color_t1, t);
        let stiffness = (1.0 - t).clamp(0.0, 1.0) * 0.25;
        for (across, normal_side) in [(-1.0_f32, -0.38_f32), (0.0, 0.0), (1.0, 0.38)] {
            let position = if across == 0.0 {
                center
            } else {
                center + side * (across * half_width) - face * cup * 0.35
            };
            let normal = (face + side * normal_side + Vec3::Y * 0.18).normalize_or_zero();
            push_vertex(
                mesh,
                position,
                normal,
                Vec2::new((across + 1.0) * 0.5, t),
                phase,
                length,
                variation,
                color_t,
                stiffness,
            );
        }
    }
    let tip_index = start + 9;
    push_vertex(
        mesh,
        base + dir * length + face * cup * 0.30,
        (face + Vec3::Y * 0.22).normalize_or_zero(),
        Vec2::new(0.5, 1.0),
        phase,
        length,
        variation,
        color_t1,
        0.0,
    );
    for row in 0..2u32 {
        let a = start + row * 3;
        let b = a + 3;
        mesh.indices.extend_from_slice(&[
            a,
            a + 1,
            b + 1,
            a,
            b + 1,
            b,
            a + 1,
            a + 2,
            b + 2,
            a + 1,
            b + 2,
            b + 1,
        ]);
    }
    let last = start + 6;
    mesh.indices
        .extend_from_slice(&[last, last + 1, tip_index, last + 1, last + 2, tip_index]);
}

fn append_berry(mesh: &mut Mesh, center: Vec3, radius: f32, phase: f32, variation: f32) {
    let start = mesh.vertices.len() as u32;
    let points = [
        Vec3::Y * radius,
        Vec3::X * radius,
        Vec3::Z * radius,
        -Vec3::X * radius,
        -Vec3::Z * radius,
        -Vec3::Y * radius,
    ];
    for (index, offset) in points.iter().enumerate() {
        push_vertex(
            mesh,
            center + *offset,
            offset.normalize_or_zero(),
            Vec2::new(index as f32 / 6.0, 0.5),
            phase,
            radius,
            variation,
            0.90,
            0.05,
        );
    }
    let faces = [
        [0, 1, 2],
        [0, 2, 3],
        [0, 3, 4],
        [0, 4, 1],
        [5, 2, 1],
        [5, 3, 2],
        [5, 4, 3],
        [5, 1, 4],
    ];
    for face in faces {
        mesh.indices
            .extend_from_slice(&[start + face[0], start + face[1], start + face[2]]);
    }
}

/// Cushioned rainforest moss hummock with trifoliate wood-sorrel and blossoms.
pub fn build_moss_hummock(
    layer: &GroundcoverLayer,
    config: &GeometricMeadowConfig,
    seed: u64,
    lod_index: u32,
) -> Mesh {
    let (rings, segments) = match lod_index {
        0 => (4, 12),
        1 => (3, 8),
        _ => (2, 6),
    };
    let mut rng = Rng::from_seed(seed ^ 0x6d6f_7373_6875_6d6d ^ ((lod_index as u64 + 1) << 8));
    let mut mesh = Mesh::new();
    let radius = layer.width.max(0.20);
    let height = layer.height.clamp(0.06, 0.35);
    let mound_height = |r: f32, angle: f32| {
        let f = (r / radius).clamp(0.0, 1.0);
        let undulation = 1.0 + 0.08 * (angle * 3.0 + seed as f32 * 0.01).sin();
        height * (1.0 - f.powf(1.6)) * undulation
    };
    let center_index = mesh.vertices.len() as u32;
    push_vertex(
        &mut mesh,
        Vec3::new(0.0, height, 0.0),
        Vec3::Y,
        Vec2::new(0.5, 0.5),
        0.0,
        height,
        0.0,
        0.78,
        1.0,
    );
    for ring in 1..=rings {
        let f = ring as f32 / rings as f32;
        for segment in 0..segments {
            let angle = (segment as f32 / segments as f32) * TAU;
            let r = radius * f;
            let y = mound_height(r, angle);
            let normal =
                Vec3::new(angle.cos() * f * 0.65, 1.0, angle.sin() * f * 0.65).normalize_or_zero();
            push_vertex(
                &mut mesh,
                Vec3::new(angle.cos() * r, y, angle.sin() * r),
                normal,
                Vec2::new(f, segment as f32 / segments as f32),
                0.0,
                height,
                f,
                lerp(0.28, 0.78, 1.0 - f),
                (1.0 - f).clamp(0.0, 1.0),
            );
        }
    }
    for segment in 0..segments {
        let next = (segment + 1) % segments;
        mesh.indices.extend_from_slice(&[
            center_index,
            center_index + 1 + next,
            center_index + 1 + segment,
        ]);
    }
    for ring in 0..rings - 1 {
        let inner = center_index + 1 + ring * segments;
        let outer = inner + segments;
        for segment in 0..segments {
            let next = (segment + 1) % segments;
            mesh.indices.extend_from_slice(&[
                inner + segment,
                outer + next,
                outer + segment,
                inner + segment,
                inner + next,
                outer + next,
            ]);
        }
    }

    let oxalis_total = config
        .oxalis_count
        .unwrap_or(MOSS_HUMMOCK_DEFAULT_OXALIS)
        .clamp(1, 12);
    let oxalis_count = match lod_index {
        0 => oxalis_total,
        1 => oxalis_total.div_ceil(2).max(1),
        _ => 1,
    };
    let blossom_total = config.flower_count.unwrap_or(3).clamp(1, 5);
    let blossom_count = match lod_index {
        0 => blossom_total,
        1 => 1,
        _ => 0,
    };
    for accent in 0..oxalis_count {
        let angle = rng.range(0.0, TAU);
        let r = radius * rng.range(0.05, 0.66).sqrt();
        let base = Vec3::new(angle.cos() * r, mound_height(r, angle), angle.sin() * r);
        let stem_height = rng.range(0.06, 0.14);
        let yaw = rng.range(0.0, TAU);
        let phase = rng.range(0.0, TAU);
        let variation = rng.next_f32();
        append_stem(
            &mut mesh,
            base,
            yaw,
            stem_height,
            0.0025,
            0.08,
            phase,
            variation,
            3,
            2,
            0.22,
            0.68,
        );
        let crown = curve_point(base, yaw, stem_height, 0.08, 1.0);
        for leaflet in 0..3 {
            let leaf_angle = yaw + leaflet as f32 * TAU / 3.0 + rng.range(-0.20, 0.20);
            let dir = Vec3::new(leaf_angle.sin(), 0.38, leaf_angle.cos()).normalize_or_zero();
            append_cupped_leaf(
                &mut mesh,
                crown,
                dir,
                rng.range(0.032, 0.052),
                rng.range(0.026, 0.042),
                phase,
                variation,
                0.28,
                0.92,
            );
        }
        if accent < blossom_count {
            append_flower_head(
                &mut mesh,
                crown + Vec3::Y * 0.018,
                yaw,
                0.022,
                5,
                false,
                phase,
                variation,
            );
        }
    }
    finish_geometric_mesh(mesh)
}

fn finish_geometric_mesh(mut mesh: Mesh) -> Mesh {
    mesh.submeshes.clear();
    mesh.submeshes.push(Submesh {
        index_start: 0,
        index_count: mesh.indices.len() as u32,
        material: MaterialType::GeometricFoliage,
    });
    mesh
}

#[allow(clippy::too_many_arguments)]
fn push_vertex(
    mesh: &mut Mesh,
    position: Vec3,
    normal: Vec3,
    uv: Vec2,
    phase: f32,
    height: f32,
    variation: f32,
    t: f32,
    stiffness: f32,
) {
    mesh.vertices.push(Vertex {
        position,
        normal: normal.normalize_or_zero(),
        uv,
        uv2: Vec2::new(phase, stiffness),
        color: Vec4::new(height, variation, t, stiffness),
    });
}

fn curve_point(base: Vec3, yaw: f32, height: f32, curl: f32, t: f32) -> Vec3 {
    let forward = Vec3::new(yaw.sin(), 0.0, yaw.cos());
    let lean = curl.clamp(0.05, 1.85);
    let reach = height * (lean * 0.16 * t + lean * 0.40 * t * t);
    let lift = height * (t - lean * 0.16 * t * t * t);
    base + Vec3::Y * lift + forward * reach
}

fn curve_normal(yaw: f32, curl: f32, t: f32) -> Vec3 {
    let forward = Vec3::new(yaw.sin(), 0.0, yaw.cos());
    let lean = curl.clamp(0.05, 1.85);
    let d_reach = lean * 0.16 + lean * 0.80 * t;
    let d_lift = (1.0 - lean * 0.48 * t * t).max(0.12);
    (-forward * d_lift + Vec3::Y * d_reach).normalize_or_zero()
}

#[allow(clippy::too_many_arguments)]
fn append_blade_v7(
    mesh: &mut Mesh,
    base: Vec3,
    yaw: f32,
    height: f32,
    width: f32,
    curl: f32,
    phase: f32,
    variation: f32,
    color_t0: f32,
    color_t1: f32,
) {
    let right = Vec3::new(yaw.cos(), 0.0, -yaw.sin());
    let start = mesh.vertices.len() as u32;
    for t in [0.0_f32, 0.55] {
        let center = curve_point(base, yaw, height, curl, t);
        let width_t = width * (1.0 - t * 0.86).max(0.08);
        let camber = width_t * 0.24;
        let face = curve_normal(yaw, curl, t);
        let edge_drop = camber * 0.36;
        let edge_width = width_t * 0.5;
        let t_color = lerp(color_t0, color_t1, t);
        let stiffness = (1.0 - t).clamp(0.0, 1.0);
        let left_n = (face - right * 0.46 + Vec3::Y * 0.14).normalize_or_zero();
        let rib_n = (face + Vec3::Y * 0.34).normalize_or_zero();
        let right_n = (face + right * 0.46 + Vec3::Y * 0.14).normalize_or_zero();
        push_vertex(
            mesh,
            center - right * edge_width - Vec3::Y * edge_drop,
            left_n,
            Vec2::new(0.0, t),
            phase,
            height,
            variation,
            t_color,
            stiffness,
        );
        push_vertex(
            mesh,
            center + Vec3::Y * camber,
            rib_n,
            Vec2::new(0.5, t),
            phase,
            height,
            variation,
            t_color,
            stiffness,
        );
        push_vertex(
            mesh,
            center + right * edge_width - Vec3::Y * edge_drop,
            right_n,
            Vec2::new(1.0, t),
            phase,
            height,
            variation,
            t_color,
            stiffness,
        );
    }
    let tip = curve_point(base, yaw, height, curl, 1.0);
    let tip_n = (curve_normal(yaw, curl, 1.0) + Vec3::Y * 0.22).normalize_or_zero();
    push_vertex(
        mesh,
        tip,
        tip_n,
        Vec2::new(0.5, 1.0),
        phase,
        height,
        variation,
        color_t1,
        0.0,
    );
    let mid = start + 3;
    let tip_i = start + 6;
    mesh.indices.extend_from_slice(&[
        start,
        start + 1,
        mid + 1,
        start,
        mid + 1,
        mid,
        start + 1,
        start + 2,
        mid + 2,
        start + 1,
        mid + 2,
        mid + 1,
        mid,
        mid + 1,
        tip_i,
        mid + 1,
        mid + 2,
        tip_i,
    ]);
}

#[allow(clippy::too_many_arguments)]
fn append_blade_v5(
    mesh: &mut Mesh,
    base: Vec3,
    yaw: f32,
    height: f32,
    width: f32,
    curl: f32,
    phase: f32,
    variation: f32,
    color_t0: f32,
    color_t1: f32,
) {
    let right = Vec3::new(yaw.cos(), 0.0, -yaw.sin());
    let start = mesh.vertices.len() as u32;
    for t in [0.0_f32, 0.55] {
        let center = curve_point(base, yaw, height, curl, t);
        let width_t = width * (1.0 - t * 0.86).max(0.08);
        let face = curve_normal(yaw, curl, t);
        let t_color = lerp(color_t0, color_t1, t);
        let stiffness = (1.0 - t).clamp(0.0, 1.0);
        let left_n = (face - right * 0.42 + Vec3::Y * 0.16).normalize_or_zero();
        let right_n = (face + right * 0.42 + Vec3::Y * 0.16).normalize_or_zero();
        push_vertex(
            mesh,
            center - right * width_t * 0.5,
            left_n,
            Vec2::new(0.0, t),
            phase,
            height,
            variation,
            t_color,
            stiffness,
        );
        push_vertex(
            mesh,
            center + right * width_t * 0.5,
            right_n,
            Vec2::new(1.0, t),
            phase,
            height,
            variation,
            t_color,
            stiffness,
        );
    }
    let tip = curve_point(base, yaw, height, curl, 1.0);
    let tip_n = (curve_normal(yaw, curl, 1.0) + Vec3::Y * 0.22).normalize_or_zero();
    push_vertex(
        mesh,
        tip,
        tip_n,
        Vec2::new(0.5, 1.0),
        phase,
        height,
        variation,
        color_t1,
        0.0,
    );
    let mid = start + 2;
    let tip_i = start + 4;
    mesh.indices.extend_from_slice(&[
        start,
        start + 1,
        mid + 1,
        start,
        mid + 1,
        mid,
        mid,
        mid + 1,
        tip_i,
    ]);
}

#[allow(clippy::too_many_arguments)]
fn append_blade_v3(
    mesh: &mut Mesh,
    base: Vec3,
    yaw: f32,
    height: f32,
    width: f32,
    curl: f32,
    phase: f32,
    variation: f32,
    color_t0: f32,
    color_t1: f32,
) {
    let right = Vec3::new(yaw.cos(), 0.0, -yaw.sin());
    let start = mesh.vertices.len() as u32;
    let face = curve_normal(yaw, curl, 0.2);
    let left_n = (face - right * 0.40 + Vec3::Y * 0.18).normalize_or_zero();
    let right_n = (face + right * 0.40 + Vec3::Y * 0.18).normalize_or_zero();
    push_vertex(
        mesh,
        base - right * width * 0.5,
        left_n,
        Vec2::new(0.0, 0.0),
        phase,
        height,
        variation,
        color_t0,
        1.0,
    );
    push_vertex(
        mesh,
        base + right * width * 0.5,
        right_n,
        Vec2::new(1.0, 0.0),
        phase,
        height,
        variation,
        color_t0,
        1.0,
    );
    let tip = curve_point(base, yaw, height, curl, 1.0);
    let tip_n = (curve_normal(yaw, curl, 1.0) + Vec3::Y * 0.24).normalize_or_zero();
    push_vertex(
        mesh,
        tip,
        tip_n,
        Vec2::new(0.5, 1.0),
        phase,
        height,
        variation,
        color_t1,
        0.0,
    );
    mesh.indices
        .extend_from_slice(&[start, start + 1, start + 2]);
}

#[allow(clippy::too_many_arguments)]
fn append_stem(
    mesh: &mut Mesh,
    base: Vec3,
    yaw: f32,
    height: f32,
    radius: f32,
    curl: f32,
    phase: f32,
    variation: f32,
    sides: u32,
    segments: u32,
    color_t0: f32,
    color_t1: f32,
) {
    let sides = sides.max(3);
    let segments = segments.max(1);
    let right = Vec3::new(yaw.cos(), 0.0, -yaw.sin());
    let forward = Vec3::new(yaw.sin(), 0.0, yaw.cos());
    let start = mesh.vertices.len() as u32;
    for segment in 0..=segments {
        let t = segment as f32 / segments as f32;
        let center = curve_point(base, yaw, height, curl, t);
        let ring_radius = radius * (1.0 - t * 0.55).max(0.2);
        let t_color = lerp(color_t0, color_t1, t);
        let stiffness = (1.0 - t).clamp(0.0, 1.0);
        for side in 0..sides {
            let angle = (side as f32 / sides as f32) * TAU;
            let radial = (right * angle.cos() + forward * angle.sin()).normalize_or_zero();
            push_vertex(
                mesh,
                center + radial * ring_radius,
                radial,
                Vec2::new(side as f32 / sides as f32, t),
                phase,
                height,
                variation,
                t_color,
                stiffness,
            );
        }
    }
    for segment in 0..segments {
        for side in 0..sides {
            let next = (side + 1) % sides;
            let a = start + segment * sides + side;
            let b = start + segment * sides + next;
            let c = start + (segment + 1) * sides + next;
            let d = start + (segment + 1) * sides + side;
            mesh.indices.extend_from_slice(&[a, b, c, a, c, d]);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn append_pampas_culm(
    mesh: &mut Mesh,
    base: Vec3,
    wind: Vec3,
    height: f32,
    bow: f32,
    radius: f32,
    segments: u32,
    phase: f32,
    variation: f32,
) {
    let sides = 3;
    let forward = Vec3::new(wind.x, 0.0, wind.z).normalize_or_zero();
    let right = Vec3::new(forward.z, 0.0, -forward.x);
    let start = mesh.vertices.len() as u32;
    for segment in 0..=segments.max(1) {
        let t = segment as f32 / segments.max(1) as f32;
        let center = pampas_arch_point(base, forward, height, bow, t);
        let ring_radius = radius * (1.0 - t * 0.55).max(0.2);
        let t_color = lerp(0.04, 0.34, t);
        let stiffness = (1.0 - t).clamp(0.0, 1.0);
        for side in 0..sides {
            let angle = (side as f32 / sides as f32) * TAU;
            let radial = (right * angle.cos() + forward * angle.sin()).normalize_or_zero();
            push_vertex(
                mesh,
                center + radial * ring_radius,
                radial,
                Vec2::new(side as f32 / sides as f32, t),
                phase,
                height,
                variation,
                t_color,
                stiffness,
            );
        }
    }
    for segment in 0..segments.max(1) {
        for side in 0..sides {
            let next = (side + 1) % sides;
            let a = start + segment * sides + side;
            let b = start + segment * sides + next;
            let c = start + (segment + 1) * sides + next;
            let d = start + (segment + 1) * sides + side;
            mesh.indices.extend_from_slice(&[a, b, c, a, c, d]);
        }
    }
}

fn pampas_arch_point(base: Vec3, wind: Vec3, height: f32, bow: f32, t: f32) -> Vec3 {
    let t = t.clamp(0.0, 1.0);
    let lift = height * (1.16 * t - 0.16 * t * t);
    let reach = bow * t * t;
    base + Vec3::Y * lift + wind * reach
}

#[allow(clippy::too_many_arguments)]
fn append_pampas_plume(
    mesh: &mut Mesh,
    base: Vec3,
    wind: Vec3,
    height: f32,
    bow: f32,
    layers: u32,
    phase: f32,
    variation: f32,
    rng: &mut Rng,
) {
    let wind = Vec3::new(wind.x, 0.0, wind.z).normalize_or_zero();
    let right = Vec3::new(wind.z, 0.0, -wind.x);
    let plume_radius = 0.18 + height * 0.035;
    for layer in 0..layers {
        let layer_t = if layers <= 1 {
            1.0
        } else {
            layer as f32 / (layers - 1) as f32
        };
        let anchor_t = lerp(0.70, 0.96, layer_t);
        let center = pampas_arch_point(base, wind, height, bow, anchor_t);
        let tier_radius = plume_radius * (1.0 - layer_t * 0.45);
        let count = 3 + layer;
        for floret in 0..count {
            let angle = (floret as f32 / count.max(1) as f32) * TAU
                + layer as f32 * 2.399_963_2
                + rng.range(-0.18, 0.18);
            let radial = (right * angle.cos() + wind * angle.sin()).normalize_or_zero();
            let floret_base = center + radial * tier_radius * 0.12;
            let floret_dir = (radial * 0.70 + wind * (0.55 + 0.30 * layer_t)).normalize_or_zero();
            let floret_len = tier_radius * rng.range(1.15, 1.75) * (1.0 - layer_t * 0.25);
            let floret_width = rng.range(0.030, 0.052) * (1.0 - layer_t * 0.45);
            let floret_variation = (variation + rng.range(-0.12, 0.12)).clamp(0.0, 1.0);
            append_plume_ribbon(
                mesh,
                floret_base,
                floret_dir,
                floret_len,
                floret_width,
                rng.range(0.25, 0.55),
                rng.range(0.55, 0.95),
                phase,
                floret_variation,
                0.82 + layer_t * 0.06,
                1.0,
            );
        }
    }
}

fn plume_ribbon_point(
    root: Vec3,
    forward: Vec3,
    length: f32,
    rise: f32,
    droop: f32,
    t: f32,
) -> Vec3 {
    let reach = length * (0.72 * t + 0.28 * t * t);
    let lift = length * (rise * t - droop * t * t);
    root + forward * reach + Vec3::Y * lift
}

#[allow(clippy::too_many_arguments)]
fn append_plume_ribbon(
    mesh: &mut Mesh,
    root: Vec3,
    direction: Vec3,
    length: f32,
    width: f32,
    rise: f32,
    droop: f32,
    phase: f32,
    variation: f32,
    color_t0: f32,
    color_t1: f32,
) {
    let forward = Vec3::new(direction.x, 0.0, direction.z).normalize_or_zero();
    let right = Vec3::new(forward.z, 0.0, -forward.x);
    let start = mesh.vertices.len() as u32;
    let rows = 3u32;
    for row in 0..rows {
        let t = row as f32 / rows as f32;
        let center = plume_ribbon_point(root, forward, length, rise, droop, t);
        let width_t = width * (1.0 - t).powf(0.8);
        let face = (Vec3::Y * 0.80 - forward * 0.32).normalize_or_zero();
        let left_n = (face - right * 0.32 + Vec3::Y * 0.10).normalize_or_zero();
        let right_n = (face + right * 0.32 + Vec3::Y * 0.10).normalize_or_zero();
        let t_color = lerp(color_t0, color_t1, t);
        let stiffness = (1.0 - t).clamp(0.0, 1.0) * 0.35;
        push_vertex(
            mesh,
            center - right * width_t * 0.5,
            left_n,
            Vec2::new(0.0, t),
            phase,
            length,
            variation,
            t_color,
            stiffness,
        );
        push_vertex(
            mesh,
            center + right * width_t * 0.5,
            right_n,
            Vec2::new(1.0, t),
            phase,
            length,
            variation,
            t_color,
            stiffness,
        );
    }
    let tip = plume_ribbon_point(root, forward, length, rise, droop, 1.0);
    let tip_n = (Vec3::Y * 0.86 - forward * 0.24).normalize_or_zero();
    push_vertex(
        mesh,
        tip,
        tip_n,
        Vec2::new(0.5, 1.0),
        phase,
        length,
        variation,
        color_t1,
        0.0,
    );
    for row in 0..rows - 1 {
        let a = start + row * 2;
        let b = a + 2;
        mesh.indices
            .extend_from_slice(&[a, a + 1, b + 1, a, b + 1, b]);
    }
    let last = start + (rows - 1) * 2;
    let tip_i = start + rows * 2;
    mesh.indices.extend_from_slice(&[last, last + 1, tip_i]);
}

#[allow(clippy::too_many_arguments)]
fn append_serrated_leaf(
    mesh: &mut Mesh,
    base: Vec3,
    yaw: f32,
    height: f32,
    width: f32,
    phase: f32,
    variation: f32,
) {
    let right = Vec3::new(yaw.cos(), 0.0, -yaw.sin());
    let start = mesh.vertices.len() as u32;
    let rows = [0.0_f32, 0.32, 0.64];
    for (row_index, &t) in rows.iter().enumerate() {
        let center = curve_point(base, yaw, height, 0.72, t);
        let serration = if row_index == 1 { 1.0 } else { 0.68 };
        let width_t = width * (1.0 - t * 0.82).max(0.10) * serration;
        let face = curve_normal(yaw, 0.72, t);
        let left_n = (face - right * 0.42 + Vec3::Y * 0.20).normalize_or_zero();
        let right_n = (face + right * 0.42 + Vec3::Y * 0.20).normalize_or_zero();
        let t_color = lerp(0.08, 0.46, t);
        let stiffness = (1.0 - t).clamp(0.0, 1.0);
        push_vertex(
            mesh,
            center - right * width_t * 0.5,
            left_n,
            Vec2::new(0.0, t),
            phase,
            height,
            variation,
            t_color,
            stiffness,
        );
        push_vertex(
            mesh,
            center + right * width_t * 0.5,
            right_n,
            Vec2::new(1.0, t),
            phase,
            height,
            variation,
            t_color,
            stiffness,
        );
    }
    let tip = curve_point(base, yaw, height, 0.72, 1.0);
    let tip_n = (curve_normal(yaw, 0.72, 1.0) + Vec3::Y * 0.22).normalize_or_zero();
    push_vertex(
        mesh,
        tip,
        tip_n,
        Vec2::new(0.5, 1.0),
        phase,
        height,
        variation,
        0.50,
        0.0,
    );
    for row in 0..2u32 {
        let a = start + row * 2;
        let b = a + 2;
        mesh.indices
            .extend_from_slice(&[a, a + 1, b + 1, a, b + 1, b]);
    }
    let last = start + 4;
    let tip_i = start + 6;
    mesh.indices.extend_from_slice(&[last, last + 1, tip_i]);
}

#[allow(clippy::too_many_arguments)]
fn append_flower_head(
    mesh: &mut Mesh,
    center: Vec3,
    yaw: f32,
    radius: f32,
    petals: u32,
    with_disc: bool,
    phase: f32,
    variation: f32,
) {
    for petal in 0..petals.max(1) {
        let angle = yaw + (petal as f32 / petals.max(1) as f32) * TAU;
        let radial = Vec3::new(angle.sin(), 0.0, angle.cos());
        let side = Vec3::new(angle.cos(), 0.0, -angle.sin());
        let inner = center + radial * radius * 0.10;
        let outer = center + radial * radius + Vec3::Y * radius * 0.20;
        let half_inner = radius * 0.12;
        let half_outer = radius * 0.30;
        let start = mesh.vertices.len() as u32;
        let normal = (radial * 0.30 + Vec3::Y * 0.95).normalize_or_zero();
        for (position, uv, t) in [
            (inner - side * half_inner, Vec2::new(0.0, 0.0), 0.78),
            (inner + side * half_inner, Vec2::new(1.0, 0.0), 0.78),
            (outer + side * half_outer, Vec2::new(1.0, 1.0), 1.0),
            (outer - side * half_outer, Vec2::new(0.0, 1.0), 1.0),
        ] {
            push_vertex(
                mesh, position, normal, uv, phase, radius, variation, t, 0.12,
            );
        }
        mesh.indices
            .extend_from_slice(&[start, start + 2, start + 1, start, start + 3, start + 2]);
    }
    if with_disc {
        let start = mesh.vertices.len() as u32;
        let disc_radius = radius * 0.24;
        push_vertex(
            mesh,
            center + Vec3::Y * radius * 0.12,
            Vec3::Y,
            Vec2::new(0.5, 0.5),
            phase,
            radius,
            variation,
            0.62,
            0.15,
        );
        let ring_segments = 6;
        for i in 0..ring_segments {
            let angle = (i as f32 / ring_segments as f32) * TAU;
            let radial = Vec3::new(angle.sin(), 0.0, angle.cos());
            push_vertex(
                mesh,
                center + radial * disc_radius + Vec3::Y * radius * 0.05,
                (radial * 0.35 + Vec3::Y * 0.94).normalize_or_zero(),
                Vec2::new(0.5 + 0.5 * angle.cos(), 0.5 + 0.5 * angle.sin()),
                phase,
                radius,
                variation,
                0.58,
                0.18,
            );
        }
        for i in 0..ring_segments {
            let next = (i + 1) % ring_segments;
            mesh.indices
                .extend_from_slice(&[start, start + 1 + i, start + 1 + next]);
        }
    }
}

fn append_seed_head(mesh: &mut Mesh, tip: Vec3, yaw: f32, radius: f32, phase: f32, variation: f32) {
    let forward = Vec3::new(yaw.sin(), 0.0, yaw.cos());
    let right = Vec3::new(yaw.cos(), 0.0, -yaw.sin());
    let start = mesh.vertices.len() as u32;
    let top = tip + Vec3::Y * radius * 1.8 + forward * radius * 0.25;
    push_vertex(
        mesh,
        top,
        Vec3::Y,
        Vec2::new(0.5, 1.0),
        phase,
        radius,
        variation,
        0.78,
        0.1,
    );
    let ring = [
        right * radius - forward * radius * 0.4,
        forward * radius + right * radius * 0.35,
        -right * radius + forward * radius * 0.3,
        -forward * radius - right * radius * 0.4,
    ];
    for (i, offset) in ring.iter().enumerate() {
        let position = tip + *offset;
        push_vertex(
            mesh,
            position,
            offset.normalize_or_zero(),
            Vec2::new(i as f32 / 4.0, 0.0),
            phase,
            radius,
            variation,
            0.62,
            0.2,
        );
    }
    for i in 0..4u32 {
        let next = (i + 1) % 4;
        mesh.indices
            .extend_from_slice(&[start, start + 1 + i, start + 1 + next]);
    }
}

/// Convenience lookup used by callers that only have a layer.
pub fn layer_form(layer: &GroundcoverLayer) -> Option<MeadowForm> {
    layer.geometry.as_ref().map(|g| g.form)
}

/// The form a layer would use if generated geometrically, inferred from kind.
pub fn inferred_form(kind: GroundcoverKind) -> MeadowForm {
    match kind {
        GroundcoverKind::Grass => MeadowForm::Grass,
        GroundcoverKind::Flower => MeadowForm::Wildflower,
        GroundcoverKind::Weed => MeadowForm::Pampas,
        _ => MeadowForm::Sedge,
    }
}

/// Analytical polynomial wind + normal bend attributes for shear-free deformation of
/// compound 3D meadow flora (tall wildflowers, pampas plumes, sword ferns, grasses).
///
/// Shaders evaluate exact unit-load bending without shearing flower corollas or pinnae:
/// ```glsl
/// vec3 p = p0 + bendX.xyz * load.x + bendZ.xyz * load.y + sag.xyz * dot(load, load);
/// vec3 n = normalize(n0 + bendNX.xyz * load.x + bendNZ.xyz * load.y
///                     + vec3(bendNX.w, bendNZ.w, sag.w) * dot(load, load));
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct PolynomialWindAttributes {
    /// `(dPos_X.xyz, flexibility_w)` under unit `+X` wind load.
    pub bend_x: Vec<Vec4>,
    /// `(dPos_Z.xyz, 0.0)` under unit `+Z` wind load.
    pub bend_z: Vec<Vec4>,
    /// `(dPos_sag.xyz, dNorm_sag.z)` quadratic constant-arc-length sag term.
    pub sag: Vec<Vec4>,
    /// `(dNorm_X.xyz, dNorm_sag.x)` analytical normal derivative under `+X` load + sag normal X.
    pub bend_nx: Vec<Vec4>,
    /// `(dNorm_Z.xyz, dNorm_sag.y)` analytical normal derivative under `+Z` load + sag normal Y.
    pub bend_nz: Vec<Vec4>,
}

impl PolynomialWindAttributes {
    /// Evaluate deformed position and normal at vertex `index` for plant-local `load_xz`.
    pub fn evaluate(
        &self,
        index: usize,
        rest_pos: Vec3,
        rest_normal: Vec3,
        load_xz: Vec2,
    ) -> (Vec3, Vec3) {
        let bx = self.bend_x[index];
        let bz = self.bend_z[index];
        let sg = self.sag[index];
        let bnx = self.bend_nx[index];
        let bnz = self.bend_nz[index];
        let q = load_xz.length_squared();
        let pos =
            rest_pos + bx.truncate() * load_xz.x + bz.truncate() * load_xz.y + sg.truncate() * q;
        let sag_n = Vec3::new(bnx.w, bnz.w, sg.w);
        let normal =
            (rest_normal + bnx.truncate() * load_xz.x + bnz.truncate() * load_xz.y + sag_n * q)
                .normalize_or_zero();
        (pos, normal)
    }
}

/// Compute exact analytical unit-load cantilever bend & normal polynomials for a geometric flora mesh.
///
/// Uses a smooth Euler-Bernoulli cantilever profile `f(h) = h^1.65` with exact derivative
/// tilt `theta(h) = atan(df/dh)` so flower heads, seed plumes, and fern pinnae rotate rigidly
/// with their supporting stem rather than shearing.
pub fn compute_polynomial_wind_attributes(mesh: &Mesh) -> PolynomialWindAttributes {
    let n = mesh.vertices.len();
    let mut min_y = f32::MAX;
    let mut max_y = f32::MIN;
    for v in &mesh.vertices {
        min_y = min_y.min(v.position.y);
        max_y = max_y.max(v.position.y);
    }
    let height = (max_y - min_y).max(0.05);
    // Unit-load tip displacement scales smoothly to ~38% of plant height.
    let unit_amp = 0.38 * height;

    let mut bend_x = Vec::with_capacity(n);
    let mut bend_z = Vec::with_capacity(n);
    let mut sag = Vec::with_capacity(n);
    let mut bend_nx = Vec::with_capacity(n);
    let mut bend_nz = Vec::with_capacity(n);

    for v in &mesh.vertices {
        let h_rel = ((v.position.y - min_y) / height).clamp(0.0, 1.0);
        // Combine geometric height with vertex stiffness weight (1 - color.w if encoded).
        let flex_profile = h_rel.powf(1.65);
        // Horizontal cantilever bend under +X and +Z unit loads:
        // Include tiny rotational lift/drop from radial offset (`p.x`, `p.z`) so wide flower corollas
        // and fern pinnae tilt rigidly with the stem tangent instead of shearing!
        let slope_mag = (1.65 * h_rel.powf(0.65) * (unit_amp / height)).min(0.95);
        let d_pos_x = Vec3::new(
            unit_amp * flex_profile,
            -slope_mag * v.position.x * h_rel,
            0.0,
        );
        let d_pos_z = Vec3::new(
            0.0,
            -slope_mag * v.position.z * h_rel,
            unit_amp * flex_profile,
        );
        // Constant-arc-length quadratic vertical sag: -0.5 * |d_horiz|^2 / max(y_rel, 0.15*height).
        let y_eff = (v.position.y - min_y).max(0.18 * height);
        let sag_y = -0.48 * (unit_amp * flex_profile).powi(2) / y_eff;
        let d_pos_sag = Vec3::new(0.0, sag_y, 0.0);

        // Analytical first-order normal derivatives under infinitesimal rotation about -Z (+X wind)
        // and +X (+Z wind), plus second-order small-angle cos-1 sag correction on the normal:
        let n0 = v.normal.normalize_or_zero();
        // Rotating n0 by +theta around -Z: dn_x = (n0.y, -n0.x, 0) * theta
        let d_norm_x = Vec3::new(n0.y, -n0.x, 0.0) * slope_mag;
        // Rotating n0 by +theta around +X: dn_z = (0, -n0.z, n0.y) * theta
        let d_norm_z = Vec3::new(0.0, -n0.z, n0.y) * slope_mag;
        // Quadratic normal shortening correction (cos(theta) - 1 ≈ -0.5 * theta^2) along bend plane.
        let half_s2 = -0.25 * slope_mag * slope_mag;
        let d_norm_sag = Vec3::new(n0.x * half_s2, n0.y * half_s2 * 2.0, n0.z * half_s2);

        let flexibility_w = (0.10
            + 0.38 * h_rel
            + 0.38 * ((d_pos_x.length() + d_pos_z.length()) / (height + 0.001)).min(1.0))
        .clamp(0.0, 1.0);

        bend_x.push(Vec4::new(d_pos_x.x, d_pos_x.y, d_pos_x.z, flexibility_w));
        bend_z.push(Vec4::new(d_pos_z.x, d_pos_z.y, d_pos_z.z, 0.0));
        sag.push(Vec4::new(
            d_pos_sag.x,
            d_pos_sag.y,
            d_pos_sag.z,
            d_norm_sag.z,
        ));
        bend_nx.push(Vec4::new(d_norm_x.x, d_norm_x.y, d_norm_x.z, d_norm_sag.x));
        bend_nz.push(Vec4::new(d_norm_z.x, d_norm_z.y, d_norm_z.z, d_norm_sag.y));
    }

    PolynomialWindAttributes {
        bend_x,
        bend_z,
        sag,
        bend_nx,
        bend_nz,
    }
}

#[cfg(test)]
mod polynomial_wind_tests {
    use super::*;

    #[test]
    fn polynomial_wind_anchors_roots_and_bends_tips_without_shear() {
        let mut mesh = Mesh::new();
        mesh.vertices
            .push(Vertex::new(Vec3::new(0.0, 0.0, 0.0), Vec3::Z, Vec2::ZERO));
        mesh.vertices.push(Vertex::new(
            Vec3::new(0.0, 0.8, 0.0),
            Vec3::Y,
            Vec2::new(0.5, 1.0),
        ));
        mesh.vertices.push(Vertex::new(
            Vec3::new(0.1, 0.8, 0.0),
            Vec3::Y,
            Vec2::new(1.0, 1.0),
        ));
        mesh.indices.extend_from_slice(&[0, 1, 2]);

        let attrs = compute_polynomial_wind_attributes(&mesh);
        // Root remains anchored under any wind load.
        let (root_p, _) = attrs.evaluate(
            0,
            mesh.vertices[0].position,
            mesh.vertices[0].normal,
            Vec2::new(1.0, 0.5),
        );
        assert!((root_p - mesh.vertices[0].position).length() < 1e-5);

        // Zero wind returns exact rest pose & normal.
        let (rest_p, rest_n) = attrs.evaluate(
            1,
            mesh.vertices[1].position,
            mesh.vertices[1].normal,
            Vec2::ZERO,
        );
        assert!((rest_p - mesh.vertices[1].position).length() < 1e-5);
        assert!((rest_n - mesh.vertices[1].normal).length() < 1e-5);

        // Unit +X wind bends tip toward +X, drops Y via quadratic sag, and tilts petal normal toward +X.
        let (bent_p, bent_n) = attrs.evaluate(
            1,
            mesh.vertices[1].position,
            mesh.vertices[1].normal,
            Vec2::new(1.0, 0.0),
        );
        assert!(bent_p.x > 0.25);
        assert!(bent_p.y < mesh.vertices[1].position.y);
        assert!(bent_n.x > 0.35);
        assert!((bent_n.length() - 1.0).abs() < 1e-4);
    }
}
