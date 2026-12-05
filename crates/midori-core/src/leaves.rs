//! Leaf placement and geometry generation.
//!
//! This module provides leaf placement algorithms for distributing leaves
//! on tree branches, and geometry generation for rendering leaves with
//! different visual styles (polygon, cross_billboard, billboard).

use crate::{
    constants::*,
    math::*,
    mesh::{MaterialType, Mesh, Submesh, Vertex},
    rng::Rng,
    species::{
        CanopyParams, CardRoll, FoliageNormals, FoliageVertexColor, LeafDistribution, LeafGeometry,
        LeafShape, Species,
    },
    tree::{Leaf, Stem, Tree},
};
use glam::{Quat, Vec2, Vec3, Vec4};

/// Leaf generation configuration
#[derive(Debug, Clone)]
pub struct LeafConfig {
    /// Maximum leaves to generate
    pub max_leaves: u32,
    /// Leaf geometry type
    pub geometry: LeafGeometry,
    /// Leaf shape for polygon generation
    pub shape: LeafShape,
    /// Polygon resolution override (0 = use shape's recommended resolution)
    pub polygon_resolution: u32,
    /// Up influence factor (-1 to 1, how much leaves point upward)
    pub up_influence: f32,
    /// Enable Pivot Painter data
    pub pivot_painter: bool,
    /// Emit continuous 3D gullwing-cambered pinnate frond ribbons along arching palm rachises
    pub palm_frond_ribbon: bool,
    /// Emit continuous 3D V-keeled & arched tropical paddle blades (Bird-of-Paradise / banana)
    pub paddle_leaf_ribbon: bool,
    /// Remap each leaf's UVs into a 2x2 sub-card floral/foliage atlas indexed by `stem_id & 3`
    pub floral_quad_atlas: bool,
    /// Draw leaves as rosette blade ribbons with these settings
    pub blade_ribbon: Option<crate::rosette::BladeRibbon>,
    /// Remap leaf UVs into cell 0 of the 2x2 foliage atlas (species with an
    /// `[inflorescence]` section, and rosettes)
    pub foliage_atlas: bool,
    /// Canopy shaping (normals, card orientation, vertex tint/AO)
    pub canopy: CanopyParams,
}

impl Default for LeafConfig {
    fn default() -> Self {
        Self {
            max_leaves: 3000,
            geometry: LeafGeometry::CrossBillboard,
            shape: LeafShape::default(),
            polygon_resolution: 0, // Use shape's recommended resolution
            up_influence: 0.25,
            pivot_painter: true,
            palm_frond_ribbon: false,
            paddle_leaf_ribbon: false,
            floral_quad_atlas: false,
            blade_ribbon: None,
            foliage_atlas: false,
            canopy: CanopyParams::default(),
        }
    }
}

/// True when `species` represents a pinnate palm crown whose L1 stems are frond rachises.
pub(crate) fn is_pinnate_palm_species(species: &Species) -> bool {
    species.textures.leaf_card == crate::species::LeafCardLayout::Frond
        && species.leaves.shape == LeafShape::Willow
        && species.branches.level2.is_none()
        && species.leaves.distribution == LeafDistribution::AlongBranch
}

/// True when `species` emits continuous 3D arched & V-keeled tropical paddle blades.
pub(crate) fn is_paddle_ribbon_species(species: &Species) -> bool {
    species.generator.family == crate::species::GeneratorFamily::TropicalClump
        || (species.leaves.shape == LeafShape::Paddle
            && species.textures.leaf_card == crate::species::LeafCardLayout::Single)
}

/// True when `species` uses the 2x2 multi-blossom + foliage sub-card atlas.
pub(crate) fn is_floral_atlas_species(species: &Species) -> bool {
    species.textures.leaf_card == crate::species::LeafCardLayout::Floral
}

#[inline]
fn remap_floral_uv(uv: Vec2, stem_id: u32, enabled: bool) -> Vec2 {
    if !enabled {
        return uv;
    }
    let q = stem_id & 3;
    let u0 = if (q & 1) == 0 { 0.02 } else { 0.52 };
    let v0 = if (q & 2) == 0 { 0.02 } else { 0.52 };
    Vec2::new(
        u0 + uv.x.clamp(0.0, 1.0) * 0.46,
        v0 + uv.y.clamp(0.0, 1.0) * 0.46,
    )
}

impl LeafConfig {
    /// Create a LeafConfig from species parameters
    pub fn from_species(species: &Species) -> Self {
        Self {
            max_leaves: species.leaves.count,
            geometry: species.leaves.geometry,
            shape: species.leaves.shape,
            polygon_resolution: 0,
            up_influence: species.leaves.up_influence,
            pivot_painter: true,
            palm_frond_ribbon: is_pinnate_palm_species(species),
            paddle_leaf_ribbon: is_paddle_ribbon_species(species),
            floral_quad_atlas: is_floral_atlas_species(species),
            blade_ribbon: crate::rosette::BladeRibbon::from_species(species),
            foliage_atlas: species.uses_foliage_atlas(),
            canopy: species.canopy.clone(),
        }
    }

    /// Get the effective polygon resolution (shape default or override)
    pub fn effective_resolution(&self) -> u32 {
        if self.polygon_resolution > 0 {
            self.polygon_resolution
        } else {
            self.shape.recommended_resolution()
        }
    }
}

// LeafShape is defined in species.rs and re-exported from there

/// Place leaves on the tree structure
///
/// Distributes leaves across candidate stems based on the species parameters.
/// Leaves can be placed at branch endpoints, along branches, or both.
///
/// # Arguments
///
/// * `tree` - The tree structure to place leaves on
/// * `species` - Species parameters controlling leaf placement
/// * `rng` - Random number generator for deterministic placement
///
/// # Returns
///
/// A vector of Leaf instances positioned in world space
pub fn place_leaves(tree: &Tree, species: &Species, rng: &mut Rng) -> Vec<Leaf> {
    let params = &species.leaves;
    let mut leaves = Vec::new();

    // Collect candidate stems for leaf placement
    let candidate_stems: Vec<&Stem> = tree
        .stems
        .iter()
        .filter(|s| s.level as u32 >= params.min_level)
        .collect();

    if candidate_stems.is_empty() {
        return leaves;
    }

    // Calculate leaves per candidate based on weights
    let total_weight: f32 = candidate_stems
        .iter()
        .map(|s| calculate_stem_weight(s, params.distribution))
        .sum();

    if total_weight <= 0.0 {
        return leaves;
    }

    let tree_min_y = tree.bounds.min.y;
    let tree_span_y = (tree.bounds.max.y - tree.bounds.min.y).max(1.0);
    let is_pinnate_rachis = is_pinnate_palm_species(species);

    if is_pinnate_rachis {
        // Emit 1 continuous full-length 3D curved frond ribbon per palm rachis stem
        for stem in &candidate_stems {
            if leaves.len() >= params.count as usize {
                break;
            }
            let p_start = stem.point_at(0.06);
            let aim_dir = (stem.point_at(0.65) - p_start)
                .try_normalize()
                .unwrap_or_else(|| stem.direction_at(0.25));
            let base_rot = Quat::from_rotation_arc(Vec3::Y, aim_dir);
            let sky_in_plane = Vec3::Y - aim_dir * Vec3::Y.dot(aim_dir);
            let align_roll = if let Some(sky_dir) = sky_in_plane.try_normalize() {
                let base_z = base_rot * Vec3::Z;
                let base_x = base_rot * Vec3::X;
                sky_dir.dot(base_x).atan2(sky_dir.dot(base_z))
            } else {
                0.0
            };
            let rotation =
                Quat::from_axis_angle(aim_dir, align_roll + rng.range(-0.18, 0.18)) * base_rot;
            let scale = params.size * rng.variance_mul(params.size_variance);
            leaves.push(Leaf {
                position: p_start,
                rotation,
                scale,
                stem_id: stem.id,
            });
        }
        return leaves;
    }

    for stem in &candidate_stems {
        if leaves.len() >= params.count as usize {
            break;
        }

        let stem_weight = calculate_stem_weight(stem, params.distribution);
        let stem_leaf_count = ((stem_weight / total_weight) * params.count as f32) as usize;

        for k in 0..stem_leaf_count {
            if leaves.len() >= params.count as usize {
                break;
            }

            // Choose placement point (stratified along stem for AlongBranch)
            let (position, direction, along_scale) =
                choose_leaf_position(stem, params.distribution, k, stem_leaf_count, rng);

            // Calculate leaf orientation
            let rotation = calculate_leaf_rotation(direction, params.up_influence, rng);

            // Scale with variance + crisp conical spire taper near apex
            let crown_scale = if species.crown.shape == crate::species::CrownShape::Conical {
                let h = ((position.y - tree_min_y) / tree_span_y).clamp(0.0, 1.0);
                1.12 - 0.78 * h.powf(1.25)
            } else {
                1.0
            };
            let scale =
                params.size * along_scale * crown_scale * rng.variance_mul(params.size_variance);

            leaves.push(Leaf {
                position,
                rotation,
                scale,
                stem_id: stem.id,
            });
        }
    }

    leaves
}

/// Calculate the weight of a stem for leaf distribution
fn calculate_stem_weight(stem: &Stem, distribution: LeafDistribution) -> f32 {
    match distribution {
        LeafDistribution::Endpoint => {
            // Only terminal branches get leaves
            if stem.child_ids.is_empty() { 1.0 } else { 0.0 }
        }
        LeafDistribution::AlongBranch => {
            // Weight by branch length
            stem.length().max(0.1)
        }
        LeafDistribution::Both => {
            // Combination of endpoint and length-based weighting
            let endpoint_weight = if stem.child_ids.is_empty() { 1.0 } else { 0.0 };
            let length_weight = stem.length().max(0.1) * 0.3;
            endpoint_weight + length_weight
        }
        LeafDistribution::Whorl => {
            // Terminal shoots carry radial leaf rosettes behind the shoot tip
            if stem.child_ids.is_empty() { 1.0 } else { 0.0 }
        }
    }
}

/// Choose a position, direction, and natural taper scale for a leaf on a stem
fn choose_leaf_position(
    stem: &Stem,
    distribution: LeafDistribution,
    leaf_idx: usize,
    stem_leaf_count: usize,
    rng: &mut Rng,
) -> (Vec3, Vec3, f32) {
    match distribution {
        LeafDistribution::Endpoint => {
            // Anchor terminal sprays tightly at the twig tip and fan outward in a natural cone
            let tip = stem.tip();
            let stem_dir = stem.direction_at(1.0);
            let fan_dir = random_in_cone(stem_dir, 0.72, rng);
            let offset = fan_dir * 0.03;
            (tip + offset, fan_dir, 1.0)
        }
        LeafDistribution::AlongBranch => {
            // Stratified opposing ranks along the outer 88% of the stem (ideal for pinnate
            // palm fronds, weeping willow curtains, and lateral foliage sprays).
            let count_f = stem_leaf_count.max(1) as f32;
            let strat = (leaf_idx as f32 + rng.range(0.15, 0.85)) / count_f;
            let t = (0.10 + strat * 0.88).clamp(0.08, 0.99);
            let position = stem.point_at(t);
            let stem_dir = stem.direction_at(t);

            // Horizontal-first lateral vector so opposing ranks fan left/right cleanly
            let horiz_right = Vec3::Y
                .cross(stem_dir)
                .try_normalize()
                .unwrap_or_else(|| create_basis(stem_dir).0);
            let stem_up = stem_dir
                .cross(horiz_right)
                .try_normalize()
                .unwrap_or(Vec3::Y);

            let side = if leaf_idx.is_multiple_of(2) {
                1.0
            } else {
                -1.0
            };
            let dihedral = rng.range(0.08, 0.42);
            let lateral = (horiz_right * side * dihedral.cos() + stem_up * dihedral.sin())
                .try_normalize()
                .unwrap_or(horiz_right * side);

            let sweep = 0.92 - 0.30 * strat + rng.range(-0.10, 0.10);
            let spray_dir = (stem_dir * sweep.cos() + lateral * sweep.sin())
                .try_normalize()
                .unwrap_or(stem_dir);
            let r = stem.radius_at(t);
            // Natural frond/shoot envelope: slightly shorter at very base and tip
            let env = 0.68 + 0.42 * (strat * PI).sin().max(0.0).powf(0.45);
            (position + lateral * (r * 0.85 + 0.01), spray_dir, env)
        }
        LeafDistribution::Both => {
            if rng.next_f32() < 0.52 {
                choose_leaf_position(
                    stem,
                    LeafDistribution::Endpoint,
                    leaf_idx,
                    stem_leaf_count,
                    rng,
                )
            } else {
                choose_leaf_position(
                    stem,
                    LeafDistribution::AlongBranch,
                    leaf_idx,
                    stem_leaf_count,
                    rng,
                )
            }
        }
        LeafDistribution::Whorl => {
            // True radial leaf whorl sitting just behind the shoot tip (`t = 0.68..0.92`),
            // fanning outward around the stem axis so terminal banksia spikes sit cleanly
            // exposed above the foliage collar rather than buried inside a spray.
            let count_f = stem_leaf_count.max(1) as f32;
            let ring_frac = (leaf_idx as f32 + 0.5) / count_f;
            let t = lerp(0.68, 0.92, ring_frac) + rng.range(-0.02, 0.02);
            let t = t.clamp(0.55, 0.94);
            let pos = stem.point_at(t);
            let stem_dir = stem.direction_at(t).try_normalize().unwrap_or(Vec3::Y);
            let (tan, bit) = create_basis(stem_dir);
            let az = (leaf_idx as f32) * GOLDEN_ANGLE + rng.range(-0.14, 0.14);
            let radial = tan * az.cos() + bit * az.sin();
            // Lower whorl leaves spread wider (~78 deg); upper collar leaves angle forward (~42 deg)
            let polar = lerp(1.36, 0.72, ring_frac) + rng.range(-0.10, 0.10);
            let dir = (stem_dir * polar.cos() + radial * polar.sin())
                .try_normalize()
                .unwrap_or(radial);
            let r = stem.radius_at(t);
            let env = lerp(1.06, 0.84, ring_frac);
            (pos + radial * (r + 0.02), dir, env)
        }
    }
}

/// Generate a random direction inside a cone of `max_angle` radians around `direction`
fn random_in_cone(direction: Vec3, max_angle: f32, rng: &mut Rng) -> Vec3 {
    let theta = rng.next_f32() * TAU;
    let phi = rng.next_f32().sqrt() * max_angle;
    let (tangent, bitangent) = create_basis(direction);
    let x = phi.sin() * theta.cos();
    let y = phi.sin() * theta.sin();
    let z = phi.cos();
    (tangent * x + bitangent * y + direction * z)
        .try_normalize()
        .unwrap_or(direction)
}

/// Generate a random point in a hemisphere oriented along the given direction
#[cfg(test)]
fn random_in_hemisphere(direction: Vec3, rng: &mut Rng) -> Vec3 {
    let theta = rng.next_f32() * TAU;
    let phi = rng.next_f32() * PI * 0.5;

    let (tangent, bitangent) = create_basis(direction);

    let x = phi.sin() * theta.cos();
    let y = phi.sin() * theta.sin();
    let z = phi.cos();

    tangent * x + bitangent * y + direction * z
}

/// Calculate leaf rotation based on branch direction and up influence.
/// Maps local `+Y` to `target_dir` (leaf tip) and biases local `+Z` skyward (`+Y`)
/// with natural roll variance so leaf faces catch overhead sun rather than hanging edge-on.
fn calculate_leaf_rotation(branch_direction: Vec3, up_influence: f32, rng: &mut Rng) -> Quat {
    let target_dir = (branch_direction * (1.0 - up_influence.abs()) + Vec3::Y * up_influence)
        .normalize_or_zero();
    let target_dir = if target_dir.length_squared() < 0.001 {
        Vec3::Y
    } else {
        target_dir
    };

    let base_rotation = Quat::from_rotation_arc(Vec3::Y, target_dir);

    // Project world +Y perpendicular to target_dir so local +Z faces skyward
    let sky_in_plane = Vec3::Y - target_dir * Vec3::Y.dot(target_dir);
    let align_roll = if let Some(sky_dir) = sky_in_plane.try_normalize() {
        let base_z = base_rotation * Vec3::Z;
        let base_x = base_rotation * Vec3::X;
        let y_comp = sky_dir.dot(base_z);
        let x_comp = sky_dir.dot(base_x);
        x_comp.atan2(y_comp)
    } else {
        rng.range(-PI, PI)
    };

    let roll = align_roll + rng.range(-0.42, 0.42);
    let roll_rotation = Quat::from_axis_angle(target_dir, roll);
    roll_rotation * base_rotation
}

/// Generate leaf mesh geometry
///
/// Creates mesh geometry for all leaves based on the specified geometry type.
///
/// # Arguments
///
/// * `leaves` - The leaf instances to generate geometry for
/// * `config` - Configuration for leaf geometry generation
/// * `tree` - The tree for bounds information (used in Pivot Painter encoding)
///
/// # Returns
///
/// A Mesh containing all leaf geometry with proper UV and Pivot Painter data
pub fn generate_leaf_mesh(leaves: &[Leaf], config: &LeafConfig, tree: &Tree) -> Mesh {
    if config.geometry == LeafGeometry::None || leaves.is_empty() {
        return Mesh::new();
    }
    let canopy = CanopyContext::new(leaves, tree, &config.canopy);
    // Optionally pull leaves onto their clump's shell so cards form puffy
    // outer surfaces instead of filling crown interiors nobody sees.
    let shelled;
    let leaves = if config.canopy.shell > 0.0 {
        shelled = canopy.apply_shell(leaves);
        &shelled[..]
    } else {
        leaves
    };
    let (mut mesh, per_leaf) = if let Some(ribbon) = &config.blade_ribbon {
        (
            crate::rosette::generate_blade_ribbons(leaves, config, ribbon, tree),
            (ribbon.rows.max(1) + 1) * 3,
        )
    } else if config.palm_frond_ribbon {
        let rows = 18usize;
        let cols = 7usize;
        (
            generate_palm_frond_ribbons(leaves, config, tree, rows),
            (rows + 1) * cols,
        )
    } else if config.paddle_leaf_ribbon {
        let rows = 16usize;
        let cols = 7usize;
        (
            generate_paddle_leaf_ribbons(leaves, config, tree, rows),
            (rows + 1) * cols,
        )
    } else if config.floral_quad_atlas {
        let grid = if config.geometry == LeafGeometry::Billboard {
            3usize
        } else {
            5usize
        };
        (
            generate_floral_organs(leaves, config, tree, grid),
            grid * grid,
        )
    } else {
        let mesh = match config.geometry {
            LeafGeometry::Polygon => generate_polygon_leaves(leaves, config, tree),
            LeafGeometry::CrossBillboard => generate_cross_billboards(leaves, config, tree),
            LeafGeometry::Billboard => generate_billboards(leaves, config, tree),
            LeafGeometry::CanopyCard => generate_canopy_cards(leaves, config, tree, &canopy),
            LeafGeometry::DomedBough => generate_domed_boughs(leaves, config, tree, &canopy),
            LeafGeometry::None => Mesh::new(),
        };
        let per_leaf = match config.geometry {
            LeafGeometry::Polygon => 1 + config.effective_resolution().max(6) as usize,
            LeafGeometry::CrossBillboard => {
                if config.canopy.single_sided {
                    18
                } else {
                    8
                }
            }
            LeafGeometry::Billboard => {
                if config.canopy.single_sided {
                    9
                } else {
                    4
                }
            }
            LeafGeometry::CanopyCard => 4,
            LeafGeometry::DomedBough => 7,
            LeafGeometry::None => 0,
        };
        (mesh, per_leaf)
    };
    canopy.shade(
        &mut mesh,
        leaves,
        per_leaf,
        config.geometry,
        config.palm_frond_ribbon || config.paddle_leaf_ribbon || config.blade_ribbon.is_some(),
        config.floral_quad_atlas,
    );
    if config.foliage_atlas {
        for v in &mut mesh.vertices {
            v.uv = crate::botanical_cards::atlas_uv(crate::botanical_cards::CELL_LEAF, v.uv);
        }
    }
    mesh
}

/// Per-tree foliage analysis used for canopy normals, card orientation,
/// shells and baked tint/AO. Leaves are grouped into clumps by the stem
/// subtree they hang from (`canopy.clump_level`).
pub struct CanopyContext {
    params: CanopyParams,
    crown_center: Vec3,
    crown_radii: Vec3,
    crown_min_y: f32,
    crown_max_y: f32,
    tree_min_y: f32,
    tree_span_y: f32,
    leaf_clump: Vec<usize>,
    clump_center: Vec<Vec3>,
    clump_radius: Vec<f32>,
    clump_tint: Vec<Vec3>,
}

impl CanopyContext {
    /// Analyse `leaves` on `tree`.
    pub fn new(leaves: &[Leaf], tree: &Tree, params: &CanopyParams) -> Self {
        use std::collections::HashMap;
        let mut lo = Vec3::splat(f32::MAX);
        let mut hi = Vec3::splat(f32::MIN);
        for leaf in leaves {
            lo = lo.min(leaf.position);
            hi = hi.max(leaf.position);
        }
        if leaves.is_empty() {
            lo = Vec3::ZERO;
            hi = Vec3::ONE;
        }
        let crown_center = (lo + hi) * 0.5;
        let crown_radii = ((hi - lo) * 0.5).max(Vec3::splat(0.05));

        let mut key_to_clump: HashMap<u32, usize> = HashMap::new();
        let mut leaf_clump = Vec::with_capacity(leaves.len());
        let mut sums: Vec<(Vec3, u32)> = Vec::new();
        for leaf in leaves {
            let key = clump_key(tree, leaf.stem_id, params.clump_level);
            let next = key_to_clump.len();
            let c = *key_to_clump.entry(key).or_insert(next);
            if c == sums.len() {
                sums.push((Vec3::ZERO, 0));
            }
            sums[c].0 += leaf.position;
            sums[c].1 += 1;
            leaf_clump.push(c);
        }
        let clump_center: Vec<Vec3> = sums.iter().map(|(s, n)| *s / (*n).max(1) as f32).collect();
        let mut rad_acc = vec![(0.0f32, 0u32); clump_center.len()];
        for (leaf, &c) in leaves.iter().zip(&leaf_clump) {
            rad_acc[c].0 += (leaf.position - clump_center[c]).length_squared();
            rad_acc[c].1 += 1;
        }
        let clump_radius = rad_acc
            .iter()
            .map(|(s, n)| (s / (*n).max(1) as f32).sqrt().max(0.05) * 1.2)
            .collect();
        let clump_tint = (0..clump_center.len())
            .map(|i| {
                let mut rng =
                    Rng::from_seed(tree.seed ^ (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
                let light = 1.0 - params.tint_variation * rng.next_f32();
                let hue = params.hue_variation * rng.range(-1.0, 1.0);
                // +hue = warmer/yellower, -hue = cooler/bluer.
                Vec3::new(
                    light * (1.0 + hue * 0.55),
                    light * (1.0 + hue * 0.12),
                    light * (1.0 - hue * 0.9),
                )
                .clamp(Vec3::ZERO, Vec3::ONE)
            })
            .collect();

        let tree_min_y = if tree.bounds.is_valid() {
            tree.bounds.min.y.min(0.0)
        } else {
            lo.y.min(0.0)
        };
        let tree_max_y = if tree.bounds.is_valid() {
            tree.bounds.max.y.max(hi.y)
        } else {
            hi.y
        };
        let tree_span_y = (tree_max_y - tree_min_y).max(0.5);

        Self {
            params: params.clone(),
            crown_center,
            crown_radii,
            crown_min_y: lo.y,
            crown_max_y: hi.y,
            tree_min_y,
            tree_span_y,
            leaf_clump,
            clump_center,
            clump_radius,
            clump_tint,
        }
    }

    /// Number of foliage clumps found.
    pub fn clump_count(&self) -> usize {
        self.clump_center.len()
    }

    /// Card size multiplier for leaf `i` from `card_scale_by_clump`.
    pub fn card_scale(&self, i: usize) -> f32 {
        let k = self.params.card_scale_by_clump.clamp(0.0, 1.0);
        if k == 0.0 || self.clump_radius.is_empty() {
            return 1.0;
        }
        let mean = self.clump_radius.iter().sum::<f32>() / self.clump_radius.len() as f32;
        let c = self.leaf_clump.get(i).copied().unwrap_or(0);
        let rel = self.clump_radius.get(c).copied().unwrap_or(mean) / mean.max(1e-4);
        (1.0 + (rel - 1.0) * k).clamp(0.3, 1.6)
    }

    /// Outward direction of leaf `i` at `pos`: clump-out blended with
    /// crown-out plus an upward bias.
    pub fn outward(&self, i: usize, pos: Vec3) -> Vec3 {
        let c = self.leaf_clump.get(i).copied().unwrap_or(0);
        let cc = self
            .clump_center
            .get(c)
            .copied()
            .unwrap_or(self.crown_center);
        let w = self.params.clump_weight.clamp(0.0, 1.0);
        let n_clump = (pos - cc).try_normalize().unwrap_or(Vec3::Y);
        let n_crown = ((pos - self.crown_center) / self.crown_radii)
            .try_normalize()
            .unwrap_or(Vec3::Y);
        (n_clump * w + n_crown * (1.0 - w) + Vec3::Y * self.params.up_bias)
            .try_normalize()
            .unwrap_or(Vec3::Y)
    }

    fn apply_shell(&self, leaves: &[Leaf]) -> Vec<Leaf> {
        let t = self.params.shell.clamp(0.0, 1.0);
        leaves
            .iter()
            .enumerate()
            .map(|(i, leaf)| {
                let c = self.leaf_clump[i];
                let cc = self.clump_center[c];
                let d = leaf.position - cc;
                let len = d.length();
                let mut out = *leaf;
                if len > 1e-4 {
                    // Keep natural depth jitter and clamp max shift so leaves never float detached
                    let target = self.clump_radius[c] * (0.75 + 0.25 * (i as f32 * 0.618).fract());
                    let max_shift = leaf.scale * 0.35;
                    let delta = ((target - len) * t).clamp(-max_shift, max_shift);
                    out.position = cc + d / len * (len + delta);
                }
                out
            })
            .collect()
    }

    /// Bend normals and/or write tint+AO colours for leaf vertices laid out
    /// as `per_leaf` consecutive vertices per leaf.
    fn shade(
        &self,
        mesh: &mut Mesh,
        leaves: &[Leaf],
        per_leaf: usize,
        geometry: LeafGeometry,
        per_vertex_pos: bool,
        floral_atlas: bool,
    ) {
        let bend = self.params.normals == FoliageNormals::Canopy;
        let tint = self.params.vertex_color == FoliageVertexColor::TintAo;
        if (!bend && !tint) || per_leaf == 0 {
            return;
        }
        let blend = self.params.normal_blend.clamp(0.0, 1.0);
        for (i, leaf) in leaves.iter().enumerate() {
            let start = i * per_leaf;
            let end = (start + per_leaf).min(mesh.vertices.len());
            if start >= end {
                break;
            }
            let is_floral_blossom = floral_atlas && (leaf.stem_id & 3) < 3;
            let leaf_out = self.outward(i, leaf.position);
            let leaf_color = (!per_vertex_pos && tint).then(|| {
                let raw = self.tint_ao(i, leaf.position);
                if is_floral_blossom {
                    // Flower petals have high diffuse subsurface translucency: keep blossoms
                    // luminous and clean rather than darkening ivory/primrose petals grey.
                    let lit = raw.truncate().lerp(Vec3::ONE, 0.68);
                    Vec4::new(lit.x, lit.y, lit.z, 1.0)
                } else {
                    raw
                }
            });
            let use_vertex_outward = per_vertex_pos || per_leaf >= 9;
            for v in &mut mesh.vertices[start..end] {
                if bend {
                    let out = if use_vertex_outward {
                        self.outward(i, v.position)
                    } else {
                        leaf_out
                    };
                    // Canopy cards already face `out`; bending each vertex
                    // toward its own offset rounds the card a little too.
                    let local = if geometry == LeafGeometry::CanopyCard {
                        (out + (v.position - leaf.position) * 0.6 / leaf.scale.max(1e-3))
                            .try_normalize()
                            .unwrap_or(out)
                    } else {
                        out
                    };
                    let geom = if v.normal.dot(local) < 0.0 {
                        -v.normal
                    } else {
                        v.normal
                    };
                    let mut bent = geom.lerp(local, blend).try_normalize().unwrap_or(local);
                    // Anti-crease clump normal projection: keep card normals inside the positive
                    // outward clump hemisphere (dot >= 0.35) so overlapping domed boughs never
                    // produce dark self-shadowing creases!
                    const MIN_OUTWARD_DOT: f32 = 0.35;
                    let d_out = bent.dot(out);
                    if d_out < MIN_OUTWARD_DOT {
                        bent = (bent + out * (MIN_OUTWARD_DOT - d_out))
                            .try_normalize()
                            .unwrap_or(out);
                    }
                    v.normal = bent;
                }
                if tint {
                    // Bake smooth crown-depth interior AO and root-to-crown height into TEXCOORD_1
                    // so foliage shaders can drive subsurface translucency, rim glow, and height wind.
                    let crown_ao = self.crown_ao_at(i, v.position);
                    let height_norm = self.height_norm_at(v.position);
                    v.uv2 = Vec2::new(crown_ao, height_norm);
                }
                if per_vertex_pos && tint {
                    v.color = self.tint_ao(i, v.position);
                } else if let Some(c) = leaf_color {
                    if is_floral_blossom {
                        let r_rel = ((v.position - leaf.position).length()
                            / (leaf.scale * 0.5).max(1e-3))
                        .clamp(0.0, 1.0);
                        let cup_ao = 0.86 + 0.14 * r_rel.sqrt();
                        v.color = Vec4::new(
                            (c.x * cup_ao).clamp(0.0, 1.0),
                            (c.y * cup_ao).clamp(0.0, 1.0),
                            (c.z * cup_ao).clamp(0.0, 1.0),
                            1.0,
                        );
                    } else {
                        v.color = c;
                    }
                }
            }
        }
    }

    /// Smooth crown-depth interior ambient occlusion in `[0.18, 1.0]`
    /// (deep interior canopy dark, outer sunlit tips bright).
    pub fn crown_ao_at(&self, i: usize, pos: Vec3) -> f32 {
        let c = self.leaf_clump.get(i).copied().unwrap_or(0);
        let crown_depth = 1.0
            - ((pos - self.crown_center) / self.crown_radii)
                .length()
                .clamp(0.0, 1.0);
        let clump_depth = self
            .clump_center
            .get(c)
            .map(|cc| 1.0 - ((pos - *cc).length() / self.clump_radius[c]).clamp(0.0, 1.0))
            .unwrap_or(0.0);
        let span = (self.crown_max_y - self.crown_min_y).max(1e-3);
        let height_frac = ((pos.y - self.crown_min_y) / span).clamp(0.0, 1.0);
        let low = 1.0 - height_frac;
        let occl = (0.44 * crown_depth + 0.32 * clump_depth + 0.34 * low).clamp(0.0, 1.0);
        (1.0 - self.params.ao_strength.clamp(0.0, 1.0) * occl).clamp(0.18, 1.0)
    }

    /// Normalized height from tree root (`0.0`) to crown apex (`1.0`).
    pub fn height_norm_at(&self, pos: Vec3) -> f32 {
        ((pos.y - self.tree_min_y) / self.tree_span_y).clamp(0.0, 1.0)
    }

    /// Linear-RGB tint x ambient occlusion for leaf `i` at `pos`.
    pub fn tint_ao(&self, i: usize, pos: Vec3) -> Vec4 {
        let c = self.leaf_clump.get(i).copied().unwrap_or(0);
        let crown_depth = 1.0
            - ((pos - self.crown_center) / self.crown_radii)
                .length()
                .clamp(0.0, 1.0);
        let clump_depth = self
            .clump_center
            .get(c)
            .map(|cc| 1.0 - ((pos - *cc).length() / self.clump_radius[c]).clamp(0.0, 1.0))
            .unwrap_or(0.0);
        let span = (self.crown_max_y - self.crown_min_y).max(1e-3);
        let height_frac = ((pos.y - self.crown_min_y) / span).clamp(0.0, 1.0);
        let low = 1.0 - height_frac;
        let occl = (0.44 * crown_depth + 0.32 * clump_depth + 0.34 * low).clamp(0.0, 1.0);
        let ao = (1.0 - self.params.ao_strength.clamp(0.0, 1.0) * occl).clamp(0.18, 1.0);
        // Subtle cool-sky shadow shift in deep interior vs warm sunlit radiance at outer tips.
        let sun_rim = ((1.0 - occl).powf(1.3) * (0.45 + 0.55 * height_frac)).clamp(0.0, 1.0);
        let sky_cool = Vec3::new(0.86, 0.96, 1.05);
        let sun_warm = Vec3::new(1.06, 1.03, 0.92);
        let atmos_grade = sky_cool.lerp(sun_warm, sun_rim);
        // Deterministic per-sprig botanical variation: ~12% subtle sun-baked ochre/bronze
        // sclerophyll accent on sunlit outer sprigs when hue variation is active.
        let h_sprig = (i as f32 * 0.618_034 + c as f32 * 0.381_966).fract();
        let dry_accent = if self.params.hue_variation >= 0.08 && h_sprig > 0.87 && sun_rim > 0.28 {
            let dry_k = (((h_sprig - 0.87) / 0.13) * sun_rim).clamp(0.0, 1.0) * 0.65;
            Vec3::ONE.lerp(Vec3::new(1.16, 0.97, 0.76), dry_k)
        } else {
            Vec3::ONE
        };
        // Small per-leaf jitter keeps clumps from looking flat-filled.
        let jitter = 1.0 - 0.09 * (i as f32 * 0.754_877_7).fract();
        let base_tint = self.clump_tint.get(c).copied().unwrap_or(Vec3::ONE);
        let t = (base_tint * atmos_grade * dry_accent * ao * jitter).clamp(Vec3::ZERO, Vec3::ONE);
        Vec4::new(t.x, t.y, t.z, 1.0)
    }
}

/// Rotate `n` toward +Y so it is at most `max_angle` radians from up.
fn clamp_from_up(n: Vec3, max_angle: f32) -> Vec3 {
    let angle = n.dot(Vec3::Y).clamp(-1.0, 1.0).acos();
    if angle <= max_angle || max_angle >= PI {
        return n;
    }
    let axis = n.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X);
    Quat::from_axis_angle(axis, angle - max_angle) * n
}

/// Clump key for a leaf: the id of the ancestor stem at `clump_level`.
fn clump_key(tree: &Tree, stem_id: u32, clump_level: u32) -> u32 {
    let mut id = stem_id;
    for _ in 0..16 {
        let Some(stem) = tree.get_stem(id) else {
            return id;
        };
        if stem.level as u32 <= clump_level.max(1) {
            return id;
        }
        match stem.parent_id {
            Some(p) => id = p,
            None => return id,
        }
    }
    id
}

/// Outward-facing canopy cards: one quad per leaf, centred on the leaf and
/// oriented along the clump/crown outward direction with tilt and roll jitter.
fn generate_canopy_cards(
    leaves: &[Leaf],
    config: &LeafConfig,
    tree: &Tree,
    canopy: &CanopyContext,
) -> Mesh {
    let mut mesh = Mesh::new();
    let tilt_max = config.canopy.card_tilt.to_radians();
    for (i, leaf) in leaves.iter().enumerate() {
        let mut rng = Rng::from_seed(tree.seed ^ (i as u64).wrapping_mul(0xA24B_AED4_963E_E407));
        let out = canopy.outward(i, leaf.position);
        let (t0, _) = create_basis(out);
        let tilt_axis = Quat::from_axis_angle(out, rng.range(-PI, PI)) * t0;
        let normal = Quat::from_axis_angle(tilt_axis, rng.range(-tilt_max, tilt_max)) * out;
        let normal = clamp_from_up(normal, config.canopy.card_max_angle.to_radians());
        let (tan, bit) = create_basis(normal);
        let roll = rng.range(-PI, PI);
        let (sr, cr) = roll.sin_cos();
        let mut u = tan * cr + bit * sr;
        let mut v = bit * cr - tan * sr;
        if config.canopy.card_roll == CardRoll::Radial {
            // Radial direction from the trunk axis, projected into the card.
            let radial = Vec3::new(leaf.position.x, 0.0, leaf.position.z);
            let jitter = Quat::from_rotation_y(rng.range(-0.35, 0.35));
            let radial = jitter * radial.try_normalize().unwrap_or(t0);
            let in_plane = radial - normal * radial.dot(normal);
            if let Some(dir) = in_plane.try_normalize() {
                v = dir;
                u = v.cross(normal);
            }
        }
        // Make (u, v, normal) right-handed so CCW winding faces outward.
        if u.cross(v).dot(normal) < 0.0 {
            u = -u;
        }
        let h = leaf.scale * 0.5 * canopy.card_scale(i);
        let center = leaf.position + v * (h * config.canopy.card_offset);
        let base = mesh.vertices.len() as u32;
        for (cx, cy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            // Subtle convex canopy cupping eliminates razor-flat card silhouettes from 3/4 angles
            let cup = -normal * (0.11 * h * (0.45 * cx * cx + 0.55 * (cy + 0.35).max(0.0).powi(2)));
            let pos = center + u * (cx * h) + v * (cy * h) + cup;
            let uv = remap_floral_uv(
                Vec2::new(cx * 0.5 + 0.5, 0.5 - cy * 0.5),
                leaf.stem_id,
                config.floral_quad_atlas,
            );
            let mut vertex = Vertex::new(pos, normal, uv);
            if config.pivot_painter {
                encode_leaf_pivot_painter(&mut vertex, leaf, tree);
            }
            mesh.vertices.push(vertex);
        }
        mesh.indices
            .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        if !config.canopy.single_sided {
            mesh.indices
                .extend_from_slice(&[base, base + 2, base + 1, base, base + 3, base + 2]);
        }
    }
    if !mesh.indices.is_empty() {
        mesh.submeshes.push(Submesh {
            index_start: 0,
            index_count: mesh.indices.len() as u32,
            material: MaterialType::Leaves,
        });
    }
    mesh
}

/// Generate gently cupped six-triangle bough clusters. Each leaf instance
/// becomes one arched sub-canopy puff with bent sub-lobe normals. Cards are
/// pitched/yawed around the clump outward vector so neighboring sprays
/// interlock in 3D, while UV v=1 stays anchored toward the parent branch.
fn generate_domed_boughs(
    leaves: &[Leaf],
    config: &LeafConfig,
    tree: &Tree,
    canopy: &CanopyContext,
) -> Mesh {
    let mut mesh = Mesh::new();
    for (i, leaf) in leaves.iter().enumerate() {
        let mut rng = Rng::from_seed(tree.seed ^ (i as u64).wrapping_mul(0xD0AE_D1B0_4C39_2A77));
        let out = canopy.outward(i, leaf.position);
        let (out_tangent, out_bitangent) = create_basis(out);
        let tilt = rng.range(45.0_f32.to_radians(), 65.0_f32.to_radians());
        let tilt_azimuth = rng.range(0.0, TAU);
        let tilt_axis = out_tangent * tilt_azimuth.cos() + out_bitangent * tilt_azimuth.sin();
        let normal = (Quat::from_axis_angle(tilt_axis, tilt) * out)
            .try_normalize()
            .unwrap_or(out);

        // The bough atlas carries its petiole/stem at v=1. Aim that edge back
        // into the parent limb instead of letting a random basis roll it skyward.
        let clump = canopy.leaf_clump.get(i).copied().unwrap_or(0);
        let clump_center = canopy
            .clump_center
            .get(clump)
            .copied()
            .unwrap_or(canopy.crown_center);
        let branch_base = tree
            .get_stem(leaf.stem_id)
            .and_then(|stem| stem.segments.first())
            .map(|segment| segment.start)
            .unwrap_or(clump_center);
        let inward_target = branch_base.lerp(clump_center, 0.20);
        let inward_world = inward_target - leaf.position;
        let inward_flat = inward_world - normal * inward_world.dot(normal);
        let inward = inward_flat.try_normalize().unwrap_or_else(|| {
            let away = -out;
            let away_flat = away - normal * away.dot(normal);
            away_flat
                .try_normalize()
                .unwrap_or_else(|| create_basis(normal).0)
        });
        let mut bitangent = -inward;
        let tangent = bitangent
            .cross(normal)
            .try_normalize()
            .unwrap_or_else(|| create_basis(normal).0);
        bitangent = normal.cross(tangent).try_normalize().unwrap_or(bitangent);

        let phase = rng.range(0.0, TAU);
        let size = leaf.scale * rng.range(1.85, 2.25);
        let center = leaf.position + normal * (size * 0.035);
        let dome_depth = rng.range(0.18, 0.24);
        let uv_rotation = rng.range(-22.0_f32.to_radians(), 22.0_f32.to_radians());
        let (uv_s, uv_c) = uv_rotation.sin_cos();
        let uv_scale = rng.range(0.92, 1.08);
        let uv_offset = Vec2::new(rng.range(-0.04, 0.04), rng.range(-0.04, 0.04));
        let base = mesh.vertices.len() as u32;
        for ring in 0..7u32 {
            let (local, radial, dome, raw_uv) = if ring == 0 {
                (Vec3::ZERO, Vec3::ZERO, 0.035, Vec2::new(0.5, 0.5))
            } else {
                let angle = phase + (ring - 1) as f32 / 6.0 * TAU;
                let lobe = 0.86 + 0.18 * (angle * 3.0 + phase).sin();
                let radius = size * 0.5 * lobe;
                let radial_dir = tangent * angle.cos() + bitangent * angle.sin();
                (
                    radial_dir * radius,
                    radial_dir,
                    dome_depth + 0.025 * (angle * 2.0 - phase).cos(),
                    Vec2::new(
                        0.5 + angle.cos() * 0.46 * lobe,
                        0.5 - angle.sin() * 0.46 * lobe,
                    ),
                )
            };
            let pos = center + local + normal * (dome * size);
            let bent = if ring == 0 {
                (normal + Vec3::Y * 0.20).normalize_or_zero()
            } else {
                (normal * 0.72 + radial * 0.42 + Vec3::Y * 0.16).normalize_or_zero()
            };
            let centered = raw_uv - Vec2::splat(0.5);
            let uv = Vec2::new(
                centered.x * uv_c - centered.y * uv_s,
                centered.x * uv_s + centered.y * uv_c,
            ) * uv_scale
                + Vec2::splat(0.5)
                + uv_offset;
            let mut vertex = Vertex::new(pos, bent, uv);
            if config.pivot_painter {
                encode_leaf_pivot_painter(&mut vertex, leaf, tree);
            }
            mesh.vertices.push(vertex);
        }
        for side in 0..6u32 {
            mesh.indices
                .extend_from_slice(&[base, base + 1 + side, base + 1 + (side + 1) % 6]);
        }
    }
    if !mesh.indices.is_empty() {
        mesh.submeshes.push(Submesh {
            index_start: 0,
            index_count: mesh.indices.len() as u32,
            material: MaterialType::Leaves,
        });
    }
    mesh
}

/// Generate polygon leaf shapes (no alpha testing needed)
///
/// Creates actual polygonal leaf geometry using SDF-based outline generation.
/// This produces higher quality leaves but uses more triangles.
fn generate_polygon_leaves(leaves: &[Leaf], config: &LeafConfig, tree: &Tree) -> Mesh {
    let mut mesh = Mesh::new();
    let resolution = config.effective_resolution().max(6);

    // Generate leaf outline vertices using SDF for the configured shape
    let outline = generate_leaf_outline(config.shape, resolution);

    for leaf in leaves {
        let base_idx = mesh.vertices.len() as u32;

        // Blade local space matches add_billboard_quad:
        // +Y is leaf tip (anchored at petiole base y = 0), +Z is skyward blade normal.
        let normal = leaf.rotation * Vec3::Z;
        let center_local = Vec3::new(0.0, 0.50 * leaf.scale, 0.0);
        let center = leaf.position + leaf.rotation * center_local;

        let mut center_vertex = Vertex::new(center, normal, Vec2::new(0.5, 0.5));
        if config.pivot_painter {
            encode_leaf_pivot_painter(&mut center_vertex, leaf, tree);
        }
        mesh.vertices.push(center_vertex);

        // Add perimeter vertices with natural 3D blade arch/camber and Single-card-aligned UVs
        for (i, &outline_pos) in outline.iter().enumerate() {
            let along = (outline_pos.y + 0.50).max(0.0);
            // Slight V-fold keel + graceful downward tip arch along length
            let camber = -0.08 * outline_pos.x.abs() - 0.14 * along * along;
            let local_pos = Vec3::new(outline_pos.x, along, camber) * leaf.scale;
            let world_pos = leaf.position + leaf.rotation * local_pos;

            // Match Single leaf_card scale (0.78) so polygon blade samples 100% veined green lamina
            let uv = Vec2::new(
                (outline_pos.x * 0.78 + 0.5).clamp(0.02, 0.98),
                (0.50 - outline_pos.y * 0.78).clamp(0.02, 0.96),
            );

            let mut vertex = Vertex::new(world_pos, normal, uv);
            if config.pivot_painter {
                encode_leaf_pivot_painter(&mut vertex, leaf, tree);
            }
            mesh.vertices.push(vertex);

            // Add triangle (CCW fan from center facing +Z)
            let next_i = (i + 1) % outline.len();
            mesh.indices.push(base_idx); // center
            mesh.indices.push(base_idx + 1 + i as u32);
            mesh.indices.push(base_idx + 1 + next_i as u32);
        }
    }

    if !mesh.indices.is_empty() {
        mesh.submeshes.push(Submesh {
            index_start: 0,
            index_count: mesh.indices.len() as u32,
            material: MaterialType::Leaves,
        });
    }

    mesh
}

/// Generate cross billboard leaves (two skyward-dihedral V-wing quads)
///
/// Tilting the two quads at +-34 deg around the spray axis instead of 0/90 deg
/// gives rich 3D volume from hero side angles while eliminating vertical 90-deg
/// knife-edge slivers from RTS 60-deg and top-down cameras.
fn generate_cross_billboards(leaves: &[Leaf], config: &LeafConfig, tree: &Tree) -> Mesh {
    let mut mesh = Mesh::new();

    for (idx, leaf) in leaves.iter().enumerate() {
        // Vary dihedral wing splay and pitch asymmetrically per sprig so crossed 3D curved
        // branchlets interlock as botanical volumes and never read as rigid planar X-cards.
        let jitter_a = ((idx as f32 * 0.618_034).fract() - 0.5) * 0.28;
        let jitter_b = ((idx as f32 * 0.754_877_7).fract() - 0.5) * 0.24;
        let wing_a = Vec3::new(0.56 + jitter_a, 0.14 + jitter_b * 0.45, 0.816).normalize();
        let wing_b = Vec3::new(-0.52 + jitter_b, -0.10 + jitter_a * 0.40, 0.848).normalize();
        add_billboard_quad(&mut mesh, leaf, wing_a, config, tree);
        add_billboard_quad(&mut mesh, leaf, wing_b, config, tree);
    }

    if !mesh.indices.is_empty() {
        mesh.submeshes.push(Submesh {
            index_start: 0,
            index_count: mesh.indices.len() as u32,
            material: MaterialType::Leaves,
        });
    }

    mesh
}

/// Generate single billboard leaves
///
/// Creates a single quad for each leaf. Cheapest geometry option,
/// suitable for distant LODs or performance-critical scenarios.
fn generate_billboards(leaves: &[Leaf], config: &LeafConfig, tree: &Tree) -> Mesh {
    let mut mesh = Mesh::new();

    for leaf in leaves {
        add_billboard_quad(&mut mesh, leaf, Vec3::Z, config, tree);
    }

    if !mesh.indices.is_empty() {
        mesh.submeshes.push(Submesh {
            index_start: 0,
            index_count: mesh.indices.len() as u32,
            material: MaterialType::Leaves,
        });
    }

    mesh
}

/// Generate continuous 3D gullwing-cambered pinnate palm frond ribbons following each L1 rachis.
///
/// Each frond is a wide (`~2.0m`), sweeping 17x5 grid that rises in an authentic V-keel off the
/// central rachis, droops gracefully at the sword-pinnae tips, and twists subtly in 3D so broad
/// leafy planes catch sunlight from every viewing angle (eliminating cylindrical pipe artifacts).
fn generate_palm_frond_ribbons(
    leaves: &[Leaf],
    config: &LeafConfig,
    tree: &Tree,
    rows: usize,
) -> Mesh {
    let mut mesh = Mesh::new();
    let xs = [-1.0_f32, -0.68, -0.34, 0.0, 0.34, 0.68, 1.0];
    let cols = xs.len();

    for leaf in leaves {
        let base_idx = mesh.vertices.len() as u32;
        let stem_opt = tree
            .get_stem(leaf.stem_id)
            .filter(|s| !s.segments.is_empty());

        // Sample spine positions & tangents along the arching 3D rachis (+ feathery tip overhang)
        let mut spine = Vec::with_capacity(rows + 1);
        let mut tangs = Vec::with_capacity(rows + 1);

        if let Some(stem) = stem_opt {
            let tip_dir = stem
                .direction_at(1.0)
                .try_normalize()
                .unwrap_or(Vec3::NEG_Y);
            let overhang = (stem.length() * 0.08).clamp(0.18, 0.40);
            for r in 0..=rows {
                let u = r as f32 / rows as f32;
                let t = 0.06 + u * 0.94;
                let p_base = stem.point_at(t.min(1.0));
                let extra = if u > 0.88 {
                    let eu = (u - 0.88) / 0.12;
                    tip_dir * (overhang * eu) + Vec3::NEG_Y * (overhang * 0.28 * eu * eu)
                } else {
                    Vec3::ZERO
                };
                spine.push(p_base + extra);
            }
        } else {
            let fwd = (leaf.rotation * Vec3::Y).try_normalize().unwrap_or(Vec3::X);
            let len = leaf.scale * 2.2;
            for r in 0..=rows {
                let u = r as f32 / rows as f32;
                let p =
                    leaf.position + fwd * (len * u) + Vec3::Y * (len * (0.12 * u - 0.36 * u * u));
                spine.push(p);
            }
        }

        for r in 0..=rows {
            let d = if r == 0 {
                spine[1] - spine[0]
            } else if r == rows {
                spine[rows] - spine[rows - 1]
            } else {
                spine[r + 1] - spine[r - 1]
            };
            tangs.push(d.try_normalize().unwrap_or(Vec3::Y));
        }

        // Parallel-transported horizontal side axis (`side x tang = +skyward up`)
        let mut side = tangs[0]
            .cross(Vec3::Y)
            .try_normalize()
            .unwrap_or_else(|| create_basis(tangs[0]).0);
        // Deterministic natural tropical wind/gravity twist per frond (-28..+28 deg along outer half)
        let hash = ((leaf.stem_id as f32 * 0.618_034 + tree.seed as f32 * 0.317).fract()) - 0.5;
        let max_twist = hash * 0.96;

        for r in 0..=rows {
            let tang = tangs[r];
            if r > 0 {
                let proj = side - tang * side.dot(tang);
                if let Some(s) = proj.try_normalize() {
                    side = s;
                }
            }
            let up = side.cross(tang).try_normalize().unwrap_or(Vec3::Y);
            let u = r as f32 / rows as f32;

            let twist = max_twist * u.powf(1.18);
            let s_vec = rotate_around_axis(side, tang, twist);
            let u_vec = rotate_around_axis(up, tang, twist);

            let base_grow = (0.48 + 0.52 * (u / 0.22).clamp(0.0, 1.0).sqrt()).min(1.0);
            let tip_taper = if u > 0.58 {
                let tu = (u - 0.58) / 0.42;
                1.0 - 0.68 * tu.powf(1.35)
            } else {
                1.0
            };
            let width_env = base_grow * tip_taper * (0.94 + 0.12 * (u * PI).sin());
            let half_w = leaf.scale * 0.50 * width_env;

            for &xn in &xs {
                let ax = xn.abs();
                // Smooth C2 gullwing profile: V-keel rise near rachis + graceful drooping pinnae tips
                let rise = 0.28 * ax * (1.0 - 0.30 * u);
                let droop = -0.48 * ax.powf(1.85) * (0.50 + 0.55 * u);
                let gull_y = half_w * (0.020 + rise + droop);
                let fwd_sweep = half_w * 0.14 * ax * (0.30 + 0.70 * u);

                let pos = spine[r] + s_vec * (xn * half_w) + u_vec * gull_y + tang * fwd_sweep;

                // Analytic derivative dgull_y / dx for silky-smooth cross-sectional shading
                let dgull_dax =
                    0.28 * (1.0 - 0.30 * u) - 0.48 * 1.85 * ax.powf(0.85) * (0.50 + 0.55 * u);
                let slope_x = -xn.signum() * dgull_dax;
                let nrm = (u_vec + s_vec * slope_x - tang * 0.07)
                    .try_normalize()
                    .unwrap_or(u_vec);
                let uv = Vec2::new(xn * 0.5 + 0.5, (1.0 - u).clamp(0.0, 1.0));

                let mut vertex = Vertex::new(pos, nrm, uv);
                if config.pivot_painter {
                    encode_leaf_pivot_painter(&mut vertex, leaf, tree);
                }
                mesh.vertices.push(vertex);
            }
        }

        for r in 0..rows as u32 {
            for c in 0..(cols as u32 - 1) {
                let i00 = base_idx + r * (cols as u32) + c;
                let i10 = i00 + 1;
                let i01 = i00 + (cols as u32);
                let i11 = i01 + 1;
                mesh.indices
                    .extend_from_slice(&[i00, i10, i11, i00, i11, i01]);
            }
        }
    }

    if !mesh.indices.is_empty() {
        mesh.submeshes.push(Submesh {
            index_start: 0,
            index_count: mesh.indices.len() as u32,
            material: MaterialType::Leaves,
        });
    }

    mesh
}

/// Generate continuous 3D V-keeled & arching tropical paddle blades (`Strelitzia` / banana)
fn generate_paddle_leaf_ribbons(
    leaves: &[Leaf],
    config: &LeafConfig,
    tree: &Tree,
    rows: usize,
) -> Mesh {
    let mut mesh = Mesh::new();
    let cols = 7usize;
    let xs = [-1.0_f32, -0.66, -0.32, 0.0, 0.32, 0.66, 1.0];

    for (leaf_idx, leaf) in leaves.iter().enumerate() {
        let base_idx = mesh.vertices.len() as u32;
        let len = leaf.scale.max(0.18);
        let init_dir = (leaf.rotation * Vec3::Y).normalize_or_zero();
        let init_up = (leaf.rotation * Vec3::Z).normalize_or_zero();
        let mut side = init_up
            .cross(init_dir)
            .try_normalize()
            .unwrap_or_else(|| create_basis(init_dir).0);

        let hash = ((leaf_idx as f32 * 0.618_034).fract() - 0.5) * 2.0;
        let max_twist = hash * 0.28;
        let wave_phase = leaf_idx as f32 * 1.91;

        // Build smooth longitudinal spine arching outward and drooping gently toward the tip
        let mut spine = Vec::with_capacity(rows + 1);
        let mut cur = leaf.position;
        let mut cur_dir = init_dir;
        let step = len / rows as f32;
        spine.push(cur);
        for r in 0..rows {
            let u = (r as f32 + 0.5) / rows as f32;
            let droop = 0.72 * (0.28 + 0.95 * u) / rows as f32;
            cur_dir = (cur_dir - Vec3::Y * droop)
                .try_normalize()
                .unwrap_or(cur_dir);
            cur += cur_dir * step;
            spine.push(cur);
        }

        for r in 0..=rows {
            let tang = if r == 0 {
                (spine[1] - spine[0]).try_normalize().unwrap_or(init_dir)
            } else if r == rows {
                (spine[rows] - spine[rows - 1])
                    .try_normalize()
                    .unwrap_or(init_dir)
            } else {
                (spine[r + 1] - spine[r - 1])
                    .try_normalize()
                    .unwrap_or(init_dir)
            };
            if r > 0 {
                let proj = side - tang * side.dot(tang);
                if let Some(s) = proj.try_normalize() {
                    side = s;
                }
            }
            let up = side.cross(tang).try_normalize().unwrap_or(Vec3::Y);
            let u = r as f32 / rows as f32;

            let twist = max_twist * u.powf(1.2);
            let s_vec = rotate_around_axis(side, tang, twist);
            let u_vec = rotate_around_axis(up, tang, twist);

            // Broad oblong-ovate Strelitzia paddle silhouette: short petiole collar -> wide belly -> rounded blunt apex
            let collar = ((u / 0.13).clamp(0.0, 1.0)).powf(0.65);
            let apex_round = ((1.0 - u) / 0.18).clamp(0.0, 1.0).powf(0.52);
            let belly = 0.88 + 0.16 * (u * PI).sin();
            let half_w = len * 0.22 * (0.10 + 0.90 * collar * apex_round * belly);

            for &xn in &xs {
                let ax = xn.abs();
                // Deep V-channel midrib rising to arched lamina halves, rolling gently down at outer margins
                let rise = 0.24 * ax * (1.0 - 0.22 * u);
                let roll = -0.32 * ax.powf(2.0) * (0.45 + 0.55 * u);
                let ruffle = 0.032 * (u * 10.5 + wave_phase + xn * 0.8).sin() * ax.powf(1.3);
                let keel_y = half_w * (rise + roll + ruffle);

                let pos = spine[r] + s_vec * (xn * half_w) + u_vec * keel_y;

                let dkeel_dax = 0.24 * (1.0 - 0.22 * u) - 0.64 * ax * (0.45 + 0.55 * u);
                let slope_x = -xn.signum() * dkeel_dax;
                let nrm = (u_vec + s_vec * slope_x - tang * 0.05)
                    .try_normalize()
                    .unwrap_or(u_vec);
                // Map UV tightly into paddle_leaf_card [0..1]
                let uv = Vec2::new(xn * 0.44 + 0.5, (0.96 - u * 0.92).clamp(0.02, 0.98));

                let mut vertex = Vertex::new(pos, nrm, uv);
                if config.pivot_painter {
                    encode_leaf_pivot_painter(&mut vertex, leaf, tree);
                }
                mesh.vertices.push(vertex);
            }
        }

        for r in 0..rows as u32 {
            for c in 0..(cols as u32 - 1) {
                let i00 = base_idx + r * (cols as u32) + c;
                let i10 = i00 + 1;
                let i01 = i00 + (cols as u32);
                let i11 = i01 + 1;
                mesh.indices
                    .extend_from_slice(&[i00, i10, i11, i00, i11, i01]);
            }
        }
    }

    if !mesh.indices.is_empty() {
        mesh.submeshes.push(Submesh {
            index_start: 0,
            index_count: mesh.indices.len() as u32,
            material: MaterialType::Leaves,
        });
    }

    mesh
}

/// Generate true 3D cupped zygomorphic Pansy corollas (`stem_id & 3 < 3`) and 3D arched &
/// V-keeled *Viola* / *Vinca* green leaf blades (`stem_id & 3 == 3`) on a uniform `grid x grid`
/// surface patch, completely eliminating flat-card slivers and X-billboard self-intersections.
fn generate_floral_organs(leaves: &[Leaf], config: &LeafConfig, tree: &Tree, grid: usize) -> Mesh {
    let mut mesh = Mesh::new();
    let g = grid.max(3);
    let step = 2.0 / (g - 1) as f32;

    for (leaf_idx, leaf) in leaves.iter().enumerate() {
        let base_idx = mesh.vertices.len() as u32;
        let is_blossom = (leaf.stem_id & 3) < 3;
        let phase = (leaf_idx as f32 * 1.618_034).fract() * TAU;
        let twist_amt = ((leaf_idx as f32 * 0.754_877_7).fract() - 0.5) * 0.16;

        if is_blossom {
            // Individual 3D cupped 5-petal Pansy corolla centered on its calyx throat (`leaf.position`)
            let half = leaf.scale * 0.5;
            let corolla_z = |gx: f32, gy: f32| -> f32 {
                let r2 = gx * gx + gy * gy;
                let r = r2.sqrt().min(1.42);
                let ang = gy.atan2(gx);
                // Deep sculptural throat bowl cupping forward, then reflexing softly at outer rims
                let bowl = 0.56 * r.powf(1.20) - 0.18 * r.powi(3);
                // Zygomorphic posture: upper banners reflex slightly back; lower lip arches forward & droops at tip
                let lip_t = (-gy).max(0.0);
                let zygo = -0.14 * gy.max(0.0).powf(1.3)
                    + (0.20 * lip_t - 0.12 * lip_t * lip_t) * (1.0 - 0.35 * gx * gx).max(0.0);
                // 5-petal lobe camber & organic margin undulation
                let wave = 0.068 * r2.min(1.0) * (5.0 * ang + phase).sin();
                bowl + zygo + wave
            };

            let eps = 0.025_f32;
            for ry in 0..g {
                let gy = -1.0 + ry as f32 * step;
                for rx in 0..g {
                    let gx = -1.0 + rx as f32 * step;
                    let z = corolla_z(gx, gy);
                    let dz_dx = (corolla_z(gx + eps, gy) - corolla_z(gx - eps, gy)) / (2.0 * eps);
                    let dz_dy = (corolla_z(gx, gy + eps) - corolla_z(gx, gy - eps)) / (2.0 * eps);

                    let local_pos = Vec3::new(gx, gy, z) * half;
                    let local_nrm = Vec3::new(-dz_dx, -dz_dy, 1.0).normalize();

                    let world_pos = leaf.position + leaf.rotation * local_pos;
                    let world_nrm = (leaf.rotation * local_nrm).normalize_or_zero();
                    let uv = remap_floral_uv(
                        Vec2::new(gx * 0.5 + 0.5, 0.5 - gy * 0.5),
                        leaf.stem_id,
                        true,
                    );

                    let mut vertex = Vertex::new(world_pos, world_nrm, uv);
                    if config.pivot_painter {
                        encode_leaf_pivot_painter(&mut vertex, leaf, tree);
                    }
                    mesh.vertices.push(vertex);
                }
            }
        } else {
            // Individual 3D arched & V-keeled Viola / Vinca leaf blade anchored at petiole (`leaf.position`)
            let len = leaf.scale;
            let half_w = len * 0.45;
            for ry in 0..g {
                let gy = -1.0 + ry as f32 * step;
                let yn = gy * 0.5 + 0.5; // 0.0 at petiole base -> 1.0 at crenate tip
                let z_arch = len * (0.24 * yn - 0.44 * yn * yn);
                let dz_dy = 0.24 - 0.88 * yn;

                for rx in 0..g {
                    let xn = -1.0 + rx as f32 * step;
                    let ax = xn.abs();
                    let z_keel = half_w * (0.17 * ax - 0.25 * ax * ax);
                    let z_twist = half_w * twist_amt * yn * xn;
                    let dz_dx = 0.17 * xn.signum() - 0.50 * xn + twist_amt * yn;

                    let local_pos = Vec3::new(xn * half_w, yn * len, z_arch + z_keel + z_twist);
                    let local_nrm = Vec3::new(-dz_dx * 0.65, -dz_dy * 0.65, 1.0).normalize();

                    let world_pos = leaf.position + leaf.rotation * local_pos;
                    let world_nrm = (leaf.rotation * local_nrm).normalize_or_zero();
                    let uv = remap_floral_uv(Vec2::new(xn * 0.5 + 0.5, 1.0 - yn), 3, true);

                    let mut vertex = Vertex::new(world_pos, world_nrm, uv);
                    if config.pivot_painter {
                        encode_leaf_pivot_painter(&mut vertex, leaf, tree);
                    }
                    mesh.vertices.push(vertex);
                }
            }
        }

        let cols = g as u32;
        for ry in 0..(cols - 1) {
            for rx in 0..(cols - 1) {
                let i00 = base_idx + ry * cols + rx;
                let i10 = i00 + 1;
                let i01 = i00 + cols;
                let i11 = i01 + 1;
                mesh.indices
                    .extend_from_slice(&[i00, i10, i11, i00, i11, i01]);
            }
        }
    }

    if !mesh.indices.is_empty() {
        mesh.submeshes.push(Submesh {
            index_start: 0,
            index_count: mesh.indices.len() as u32,
            material: MaterialType::Leaves,
        });
    }

    mesh
}

/// Add a billboard or 3D-arched botanical spray wing for a leaf
fn add_billboard_quad(
    mesh: &mut Mesh,
    leaf: &Leaf,
    normal_dir: Vec3,
    config: &LeafConfig,
    tree: &Tree,
) {
    let quad_rotation = Quat::from_rotation_arc(Vec3::Z, normal_dir);
    let final_rotation = leaf.rotation * quad_rotation;

    if config.canopy.single_sided {
        // Emit a 3x3 (9-vertex, 8-triangle) curved & V-folded 3D branchlet sub-mesh with
        // longitudinal arch, lateral V-cupping/camber, subtle per-sprig roll/twist, and
        // graceful world-space pendulous gravity droop on weeping/hanging species!
        let base_idx = mesh.vertices.len() as u32;
        let half_w = leaf.scale * 0.5;
        let xs = [-1.0_f32, 0.0, 1.0];
        let ys = [0.0_f32, 0.52, 1.0];

        // Deterministic per-sprig organic variation from stem_id and position
        let h_a =
            ((leaf.stem_id as f32 * 0.618_034 + leaf.position.x * 1.37 + leaf.position.z * 2.19)
                .fract())
            .abs();
        let h_b = ((leaf.stem_id as f32 * 0.381_966 + leaf.position.y * 1.73).fract()).abs();
        let twist_rad = (h_a - 0.5) * 0.42; // subtle +-12 deg organic roll along sprig
        let arch_gain = 0.86 + 0.32 * h_b;
        let cup_gain = 0.88 + 0.30 * h_a;
        // Pendulous species (WA Peppermint, weeping eucalypts) cascade smoothly toward world -Y
        let pendulous = ((-config.up_influence - 0.22) / 0.78).clamp(0.0, 1.0);
        let gravity_droop_m = leaf.scale * (0.04 + 0.34 * pendulous * pendulous);

        for &yn in &ys {
            // Rise gently out from petiole, crest near mid-spray, then droop organically at tip
            let z_arch = leaf.scale * arch_gain * (0.19 * yn - 0.36 * yn * yn);
            let dz_dy = arch_gain * (0.19 - 0.72 * yn);
            let local_twist = twist_rad * yn;
            let (st, ct) = local_twist.sin_cos();

            for &xn in &xs {
                // Pronounced V-folded central twig keel (+z) cupping softly back at lateral margins (-z)
                let ax = xn.abs();
                let z_keel = leaf.scale * cup_gain * (0.058 * (1.0 - ax) - 0.105 * xn * xn);
                let dz_dx = cup_gain * (-0.058 * xn.signum() - 0.210 * xn);

                let lx = xn * half_w;
                let lz = z_arch + z_keel;
                // Apply subtle progressive twist around sprig axis (+Y)
                let rx = lx * ct - lz * st;
                let rz = lx * st + lz * ct;
                let local_pos = Vec3::new(rx, yn * leaf.scale, rz);

                let local_nrm_raw = Vec3::new(-dz_dx * 0.85, -dz_dy * 0.60, 1.0).normalize();
                let local_nrm = Vec3::new(
                    local_nrm_raw.x * ct - local_nrm_raw.z * st,
                    local_nrm_raw.y,
                    local_nrm_raw.x * st + local_nrm_raw.z * ct,
                )
                .normalize_or_zero();

                let droop_world = Vec3::NEG_Y * (gravity_droop_m * yn * yn);
                let world_pos = leaf.position + final_rotation * local_pos + droop_world;
                let world_nrm = (final_rotation * local_nrm).normalize_or_zero();
                let uv = remap_floral_uv(
                    Vec2::new(xn * 0.5 + 0.5, 1.0 - yn),
                    leaf.stem_id,
                    config.floral_quad_atlas,
                );

                let mut vertex = Vertex::new(world_pos, world_nrm, uv);
                if config.pivot_painter {
                    encode_leaf_pivot_painter(&mut vertex, leaf, tree);
                }
                mesh.vertices.push(vertex);
            }
        }

        for ry in 0..2_u32 {
            for rx in 0..2_u32 {
                let i00 = base_idx + ry * 3 + rx;
                let i10 = i00 + 1;
                let i01 = i00 + 3;
                let i11 = i01 + 1;
                mesh.indices
                    .extend_from_slice(&[i00, i10, i11, i00, i11, i01]);
            }
        }
        return;
    }

    let base_idx = mesh.vertices.len() as u32;
    let half_size = leaf.scale * 0.5;

    // Quad corners in local space with subtle 3D tip droop + lateral camber
    let keel = -leaf.scale * 0.045;
    let tip_droop = -leaf.scale * 0.12;
    let corners = [
        Vec3::new(-half_size, 0.0, keel),             // bottom-left
        Vec3::new(half_size, 0.0, keel),              // bottom-right
        Vec3::new(half_size, leaf.scale, tip_droop),  // top-right
        Vec3::new(-half_size, leaf.scale, tip_droop), // top-left
    ];

    // glTF UV origin is top-left: v = 1.0 is card bottom (petiole/stem attachment at y = 0),
    // v = 0.0 is card top (leaf/spray apex at y = leaf.scale).
    let uvs = [
        Vec2::new(0.0, 1.0),
        Vec2::new(1.0, 1.0),
        Vec2::new(1.0, 0.0),
        Vec2::new(0.0, 0.0),
    ];

    let normal = final_rotation * Vec3::Z;

    for i in 0..4 {
        let world_pos = leaf.position + final_rotation * corners[i];
        let uv = remap_floral_uv(uvs[i], leaf.stem_id, config.floral_quad_atlas);
        let mut vertex = Vertex::new(world_pos, normal, uv);

        if config.pivot_painter {
            encode_leaf_pivot_painter(&mut vertex, leaf, tree);
        }

        mesh.vertices.push(vertex);
    }

    // Front face triangles (CCW winding)
    mesh.indices.push(base_idx);
    mesh.indices.push(base_idx + 1);
    mesh.indices.push(base_idx + 2);

    mesh.indices.push(base_idx);
    mesh.indices.push(base_idx + 2);
    mesh.indices.push(base_idx + 3);

    // Back face triangles (opposite winding for legacy two-sided mode)
    mesh.indices.push(base_idx);
    mesh.indices.push(base_idx + 2);
    mesh.indices.push(base_idx + 1);

    mesh.indices.push(base_idx);
    mesh.indices.push(base_idx + 3);
    mesh.indices.push(base_idx + 2);
}

/// Encode Pivot Painter data for a leaf vertex
pub(crate) fn encode_leaf_pivot_painter(vertex: &mut Vertex, leaf: &Leaf, tree: &Tree) {
    // UV2: depth=1.0 (leaves are deepest in hierarchy), phase from stem
    let phase = (leaf.stem_id as f32 * GOLDEN_RATIO).fract();
    vertex.uv2 = Vec2::new(1.0, phase);

    // Color: normalized pivot position, stiffness=0 (most flexible)
    let bounds = &tree.bounds;
    let size = bounds.size();
    let pivot_norm = if size.length() > 0.001 {
        (leaf.position - bounds.min) / size
    } else {
        Vec3::ZERO
    };

    vertex.color = Vec4::new(pivot_norm.x, pivot_norm.y, pivot_norm.z, 0.0);
}

/// Generate leaf outline using SDF marching
///
/// Creates a polygon outline for a leaf shape by marching around the
/// SDF boundary at regular angular intervals.
pub(crate) fn generate_leaf_outline(shape: LeafShape, resolution: u32) -> Vec<Vec2> {
    let mut outline = Vec::with_capacity(resolution as usize);

    for i in 0..resolution {
        let angle = (i as f32 / resolution as f32) * TAU;
        let dir = Vec2::new(angle.cos(), angle.sin());

        // Binary search for edge point along this direction
        let t = find_sdf_edge(dir, shape, 0.0, 1.0, 8);
        outline.push(dir * t);
    }

    outline
}

/// Find the SDF edge point using binary search
fn find_sdf_edge(dir: Vec2, shape: LeafShape, min: f32, max: f32, iterations: u32) -> f32 {
    let mut lo = min;
    let mut hi = max;

    for _ in 0..iterations {
        let mid = (lo + hi) * 0.5;
        let sdf = leaf_sdf(dir * mid, shape);

        if sdf < 0.0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }

    (lo + hi) * 0.5
}

/// Signed distance function for leaf shapes
///
/// Returns negative values inside the shape, positive outside.
/// `pub(crate)` so the texture pipeline can stamp the same silhouettes.
pub(crate) fn leaf_sdf(p: Vec2, shape: LeafShape) -> f32 {
    let px = p.x.abs();
    let py = p.y;

    match shape {
        LeafShape::Oval => {
            // Botanical ovate blade: broadest slightly below middle, gently pointed apex
            let y_norm = ((py + 0.50) / 1.02).clamp(0.0, 1.0);
            let envelope = (y_norm * PI).sin().max(0.0);
            let base_bulge = 1.0 + 0.18 * (1.0 - y_norm);
            let half_w = 0.29 * envelope.powf(0.82) * base_bulge;
            let d_side = px - half_w;
            let d_end = py.abs() - 0.51;
            smooth_max_2d(d_side, d_end)
        }
        LeafShape::Pointed => {
            // Ovate-acuminate broadleaf: rounded basal belly tapering to a crisp drip-tip
            let y_norm = ((py + 0.48) / 1.02).clamp(0.0, 1.0);
            let belly = (y_norm * PI).sin().max(0.0).powf(0.78);
            let acuminate = (1.0 - y_norm * 0.52).max(0.08);
            let half_w = 0.33 * belly * acuminate;
            let d_side = px - half_w;
            let end_cap = (py - 0.03).abs() - 0.51;
            smooth_max_2d(d_side, end_cap)
        }
        LeafShape::Needle => {
            // Slender tapered conifer/yucca needle (~13:1 aspect ratio, tip at +y, base at -y)
            let y_norm = ((py + 0.52) / 1.04).clamp(0.0, 1.0);
            let taper = (y_norm * PI).sin().max(0.0).powf(0.65);
            let half_w = 0.042 * taper;
            let d_side = px - half_w;
            let d_end = py.abs() - 0.52;
            smooth_max_2d(d_side, d_end)
        }
        LeafShape::OakLobed => {
            // Quercus robur obovate blade: cuneate narrow base, widest in upper third,
            // 4-5 pairs of deep forward-swept rounded lobes + rounded terminal lobe.
            let y_norm = ((py + 0.50) / 1.02).clamp(0.0, 1.0);
            let obovate =
                (y_norm * PI).sin().max(0.0).powf(0.72) * (0.56 + 0.64 * y_norm.powf(0.68));
            let wave_phase = (y_norm * 4.5 - px * 0.92) * TAU;
            let lobe_wave = 0.52 + 0.50 * (wave_phase.cos() * 0.5 + 0.5).max(0.0).powf(0.78);
            let half_w = 0.36 * obovate * lobe_wave;
            let d_side = px - half_w;
            let d_end = py.abs() - 0.51;
            smooth_max_2d(d_side, d_end)
        }
        LeafShape::Maple => {
            // 7-lobed Acer palmatum (Momiji Japanese Maple) deeply incised palmate star blade
            let shifted = Vec2::new(p.x, py + 0.18);
            let r = shifted.length();
            let angle = shifted.x.abs().atan2(shifted.y); // 0 at +y apex, PI at -y base
            let l0 = (-((angle - 0.0) / 0.185).powi(2)).exp();
            let l1 = 0.92 * (-((angle - 0.68) / 0.175).powi(2)).exp();
            let l2 = 0.76 * (-((angle - 1.36) / 0.165).powi(2)).exp();
            let l3 = 0.46 * (-((angle - 1.98) / 0.150).powi(2)).exp();
            let lobe_env = l0.max(l1).max(l2).max(l3);
            let teeth = 0.026 * (angle * 28.0).sin().abs() * lobe_env.powf(0.7);
            let target_r = 0.088 + 0.51 * lobe_env + teeth;
            r - target_r
        }
        LeafShape::Ginkgo => {
            // Bilobed fan-shaped Ginkgo biloba blade: slender cuneate petiole opening into
            // a crisp ~115-deg fan with a prominent central V-notch and ruffled margin.
            let fan = Vec2::new(p.x, py + 0.44);
            let r = fan.length();
            let angle = fan.x.abs().atan2(fan.y.max(1e-4));
            let notch = 0.19 * (-(angle / 0.105).powi(2)).exp();
            let ruffle = 0.024 * (angle * 17.0).cos() * (1.0 - (angle / 1.02).clamp(0.0, 1.0));
            let max_r = 0.88 - notch + ruffle - 0.09 * (angle / 1.02).powi(2);
            let wedge_angle = 1.00_f32;
            let d_side = fan.x.abs() * wedge_angle.cos() - fan.y * wedge_angle.sin() - 0.020;
            let d_bot = -0.45 - py;
            let d_arc = r - max_r;
            smooth_max_2d(d_side, d_arc.max(d_bot))
        }
        LeafShape::Serrated => {
            // Birch / elm ovate leaf with crisp forward-pointing marginal serrations
            let y_norm = ((py + 0.48) / 1.00).clamp(0.0, 1.0);
            let sin_y = (y_norm * PI).sin().max(0.0);
            let base = sin_y.powf(0.80) * (1.08 - 0.25 * y_norm);
            let saw = (y_norm * 14.0).fract();
            let tooth = (1.0 - saw) * saw.max(0.0).powf(0.25) * 0.045 * sin_y;
            let half_w = 0.28 * base + tooth;
            let d_side = px - half_w;
            let d_end = (py - 0.02).abs() - 0.50;
            smooth_max_2d(d_side, d_end)
        }
        LeafShape::Willow => {
            // Salix lanceolate blade: long, graceful, narrow (~6.5:1), tapering to a fine point
            let y_norm = ((py + 0.53) / 1.06).clamp(0.0, 1.0);
            let blade = (y_norm * PI).sin().max(0.0).powf(0.78) * (1.15 - 0.38 * y_norm);
            let half_w = 0.088 * blade;
            let d_side = px - half_w;
            let d_end = py.abs() - 0.53;
            smooth_max_2d(d_side, d_end)
        }
        LeafShape::Heart => {
            // Tilia cordata (European Linden): deep cordate notched basal lobes at -y,
            // broad rounded shoulders with crisp marginal teeth, acuminate drip-tip at +y.
            let y_norm = ((py + 0.44) / 0.98).clamp(0.0, 1.0);
            let shoulder = (y_norm * PI).sin().max(0.0).powf(0.68) * (1.32 - 0.62 * y_norm);
            let saw = (y_norm * 16.0).fract();
            let serration =
                (1.0 - saw) * saw.max(0.0).powf(0.3) * 0.030 * (y_norm * PI).sin().max(0.0);
            let basal_notch = if py < -0.20 && px < 0.18 {
                0.13 * (1.0 - (px / 0.18).powf(1.2)) * ((-0.20 - py) / 0.24).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let half_w = 0.35 * shoulder + serration;
            let d_side = px - half_w;
            let d_top = py - 0.54;
            let d_bot = (-0.44 + basal_notch) - py;
            smooth_max_2d(d_side, d_top.max(d_bot))
        }
        LeafShape::Palmate => {
            // 7-leaflet radiating fan anchored at a palmate hub
            let hub = Vec2::new(p.x, py + 0.20);
            let r = hub.length();
            let a = hub.x.abs().atan2(hub.y); // 0..PI
            if a > 2.25 {
                return r - 0.12;
            }
            let step = 2.10 / 3.0;
            let k = (a / step).round().clamp(0.0, 3.0);
            let da = (a - k * step).abs();
            let len = 0.62 * (1.0 - 0.12 * k);
            let t = (r / len).clamp(0.0, 1.0);
            let w = 0.075 * (t * PI).sin().max(0.0).powf(0.75) + 0.025 * (1.0 - t);
            let d_side = r * da.sin() - w;
            let d_tip = r - len;
            (r - 0.11).min(smooth_max_2d(d_side, d_tip))
        }
        LeafShape::Ivy => {
            // Hedera helix 5-lobed English Ivy blade: prominent pointed apical lobe (+y),
            // two broad forward-swept lateral lobes, two smaller rounded basal lobes, cordate sinus.
            let shifted = Vec2::new(p.x, py + 0.14);
            let r = shifted.length();
            let angle = shifted.x.abs().atan2(shifted.y); // 0 at +y tip, PI at -y petiole sinus
            let apical = 0.64 * (-((angle - 0.0) / 0.42).powi(2)).exp();
            let lateral = 0.54 * (-((angle - 1.10) / 0.40).powi(2)).exp();
            let basal = 0.36 * (-((angle - 2.08) / 0.42).powi(2)).exp();
            let sinus_cut = 0.14 * (-((angle - PI) / 0.32).powi(2)).exp();
            let target_r = (0.14 + apical.max(lateral).max(basal) - sinus_cut).max(0.05);
            r - target_r
        }
        LeafShape::Paddle => {
            // Strelitzia / banana oblong-ovate tropical paddle leaf with 2 natural marginal wind-splits
            let y_norm = ((py + 0.50) / 1.02).clamp(0.0, 1.0);
            let env = (y_norm * PI).sin().max(0.0).powf(0.46) * (0.94 + 0.10 * y_norm);
            let half_w = 0.29 * env;
            // Clean natural V-splits along lateral lamina (asymmetric left vs right)
            let split_a = if p.x < -0.03 {
                let dy = (py - (0.08 + p.x.abs() * 0.24)).abs();
                (0.016 - dy).max(0.0) * 8.5
            } else {
                0.0
            };
            let split_b = if p.x > 0.03 {
                let dy = (py - (-0.14 + p.x.abs() * 0.22)).abs();
                (0.015 - dy).max(0.0) * 8.0
            } else {
                0.0
            };
            let d_side = (px - (half_w - split_a - split_b)).max(px - half_w);
            let d_notch = if split_a > 0.01 || split_b > 0.01 {
                (split_a + split_b) * 0.08 - (px - 0.035).max(0.0) * 0.02
            } else {
                -1.0
            };
            let d_end = py.abs() - 0.51;
            smooth_max_2d(d_side.max(d_notch), d_end)
        }
        LeafShape::Sickle => {
            // Adult eucalypt leaf: narrow lanceolate (~7:1), widest in the lower third,
            // drawn out to a long fine point and curved to one side like a sickle.
            let y_norm = ((py + 0.53) / 1.06).clamp(0.0, 1.0);
            let bow = 0.085 * (1.0 - (2.0 * y_norm - 1.0).powi(2)) - 0.03;
            let x = (p.x - bow).abs();
            let blade = (y_norm.powf(0.62) * PI).sin().max(0.0).powf(0.85);
            let half_w = 0.076 * blade;
            let d_side = x - half_w;
            let d_end = py.abs() - 0.53;
            smooth_max_2d(d_side, d_end)
        }
        LeafShape::Banksia => {
            // Banksia leaf: a long, almost parallel-sided strap (~8:1) narrowing to the
            // petiole, with regular triangular saw teeth and a blunt (truncate) tip.
            let y_norm = ((py + 0.52) / 1.04).clamp(0.0, 1.0);
            let strap = (y_norm / 0.30).clamp(0.0, 1.0).powf(0.7)
                * ((1.0 - y_norm) / 0.05).clamp(0.0, 1.0).powf(0.5);
            let saw = (y_norm * 15.0).fract();
            let tooth = (1.0 - saw).powf(1.4) * 0.030 * (y_norm / 0.12).clamp(0.0, 1.0);
            let half_w = (0.034 + tooth) * strap + 0.006;
            let d_side = px - half_w;
            let d_end = py.abs() - 0.52;
            smooth_max_2d(d_side, d_end)
        }
        LeafShape::Bipinnate => {
            // Outline of the whole twice-divided leaf: an elongated ovate frond.
            let y_norm = ((py + 0.50) / 1.0).clamp(0.0, 1.0);
            let half_w = 0.30 * (y_norm.powf(0.6) * PI).sin().max(0.0).powf(0.8);
            let d_side = px - half_w;
            let d_end = py.abs() - 0.50;
            smooth_max_2d(d_side, d_end)
        }
        LeafShape::Branchlet => {
            // Outline of a drooping branchlet tuft: a narrow brush widening to the tip.
            let y_norm = ((py + 0.50) / 1.0).clamp(0.0, 1.0);
            let half_w =
                0.04 + 0.20 * y_norm.powf(0.8) * ((1.0 - y_norm) / 0.12).clamp(0.0, 1.0).sqrt();
            let d_side = px - half_w;
            let d_end = py.abs() - 0.50;
            smooth_max_2d(d_side, d_end)
        }
        LeafShape::BullBanksia => {
            // Giant pinnatifid Banksia grandis leaf: bold broad strap deeply cut nearly
            // to the midrib into 9 prominent crisp triangular lobes per side.
            let y_norm = ((py + 0.52) / 1.04).clamp(0.0, 1.0);
            let env = (y_norm / 0.18).clamp(0.0, 1.0).powf(0.65)
                * ((1.0 - y_norm) / 0.10).clamp(0.0, 1.0).powf(0.55);
            let lobe_phase = (y_norm * 9.0).fract();
            // Sharp triangular lobe: steep basal edge, sweeping outer point
            let tri = if lobe_phase < 0.35 {
                lobe_phase / 0.35
            } else {
                (1.0 - lobe_phase) / 0.65
            };
            let half_w = (0.018 + 0.155 * tri * env).max(0.012);
            let d_side = px - half_w;
            let d_end = py.abs() - 0.52;
            smooth_max_2d(d_side, d_end)
        }
        LeafShape::Paperbark => {
            // Soft narrow-elliptic Melaleuca leaf (~5:1) tapering softly at both ends.
            let y_norm = ((py + 0.50) / 1.0).clamp(0.0, 1.0);
            let blade = (y_norm * PI).sin().max(0.0).powf(0.75);
            let half_w = 0.095 * blade;
            let d_side = px - half_w;
            let d_end = py.abs() - 0.50;
            smooth_max_2d(d_side, d_end)
        }
        LeafShape::BroadEucalypt => {
            // Broad ovate-lanceolate adult marri / tuart / sugar gum leaf (~3.6:1) with slight falcate curve.
            let y_norm = ((py + 0.52) / 1.04).clamp(0.0, 1.0);
            let bow = 0.045 * (1.0 - (2.0 * y_norm - 1.0).powi(2)) - 0.015;
            let x = (p.x - bow).abs();
            let blade = (y_norm.powf(0.68) * PI).sin().max(0.0).powf(0.78);
            let half_w = 0.145 * blade;
            let d_side = x - half_w;
            let d_end = py.abs() - 0.52;
            smooth_max_2d(d_side, d_end)
        }
        LeafShape::Trifoliate => {
            // Coral tree three-leaflet silhouette: broad diamond central leaflet + 2 lateral leaflets.
            let c_y = py - 0.16;
            let c_d = (Vec2::new(px * 1.35, c_y * 1.15)).length() - 0.32;
            let l_p = Vec2::new((px - 0.28).abs(), py + 0.14);
            let l_d = (Vec2::new(l_p.x * 1.45, l_p.y * 1.35)).length() - 0.24;
            c_d.min(l_d)
        }
        LeafShape::CedarFrond => {
            // Thuja plicata flat spray: a tapered rachis edged with overlapping
            // scale-leaf scallops and short pinnate side branchlets.
            let y_norm = ((py + 0.50) / 1.02).clamp(0.0, 1.0);
            let taper = (y_norm * PI).sin().max(0.0).powf(0.72);
            let scale_scallop = 0.78 + 0.22 * (y_norm * 30.0).cos();
            let side_spray = 0.86 + 0.14 * (y_norm * 11.0).sin().abs() * (1.0 - y_norm * 0.35);
            let half_w = 0.20 * taper * scale_scallop * side_spray;
            let d_side = px - half_w;
            let d_end = py.abs() - 0.51;
            smooth_max_2d(d_side, d_end)
        }
        LeafShape::BigleafMaple => {
            // Acer macrophyllum: dramatic deeply-cut five-lobed palmate leaf with sharp
            // acuminate tips, secondary lateral sub-lobes, and deep rounded U/V sinuses.
            let shifted = Vec2::new(p.x, py + 0.18);
            let r = shifted.length();
            let angle = shifted.x.abs().atan2(shifted.y);
            // Sharp acuminate lobe peaks (exponent 1.35 -> crisp pointed tips instead of blunt fingers!).
            let apical = 1.00 * (-((angle - 0.0).abs() / 0.23).powf(1.35)).exp();
            let apical_sub = 0.72 * (-((angle - 0.21).abs() / 0.085).powf(1.30)).exp();
            let lateral = 0.88 * (-((angle - 0.82).abs() / 0.22).powf(1.35)).exp();
            let lateral_sub_hi = 0.62 * (-((angle - 0.62).abs() / 0.080).powf(1.30)).exp();
            let lateral_sub_lo = 0.60 * (-((angle - 1.03).abs() / 0.080).powf(1.30)).exp();
            let basal = 0.64 * (-((angle - 1.62).abs() / 0.20).powf(1.35)).exp();
            let lobe_env = apical
                .max(apical_sub)
                .max(lateral)
                .max(lateral_sub_hi)
                .max(lateral_sub_lo)
                .max(basal);
            let sinus = 0.18 * (-((angle - 0.44) / 0.11).powi(2)).exp()
                + 0.16 * (-((angle - 1.24) / 0.11).powi(2)).exp();
            let target_r = (0.10 + 0.66 * lobe_env - sinus).max(0.05);
            r - target_r
        }
    }
}

fn smooth_max_2d(a: f32, b: f32) -> f32 {
    let outside = Vec2::new(a.max(0.0), b.max(0.0)).length();
    let inside = a.max(b).min(0.0);
    outside + inside
}

/// Add leaves to tree structure
///
/// Generates leaves for the tree using species parameters and mutates
/// the tree to include them.
///
/// # Arguments
///
/// * `tree` - The tree to add leaves to (mutated)
/// * `species` - Species parameters for leaf generation
/// * `seed` - Random seed for deterministic generation
pub fn add_leaves_to_tree(tree: &mut Tree, species: &Species, seed: u64) {
    // Use a different seed offset for leaves to avoid correlation with branches
    let mut rng = Rng::from_seed(seed.wrapping_add(0xDEAD_1EAF));
    tree.leaves = place_leaves(tree, species, &mut rng);
    let fill = crown_fill_leaves(&tree.leaves, species, &mut rng);
    tree.leaves.extend(fill);
}

/// Extra leaves over the crown envelope (`canopy.crown_fill`). The envelope is
/// the axis-aligned ellipsoid of the placed leaves, shrunk slightly; points
/// are spread on a jittered Fibonacci sphere, skipping most of the underside.
/// Each fill leaf borrows the stem of its nearest placed leaf so clump
/// grouping, tint and normals treat it as part of that limb.
fn crown_fill_leaves(leaves: &[Leaf], species: &Species, rng: &mut Rng) -> Vec<Leaf> {
    let n = species.canopy.crown_fill as usize;
    if n == 0 || leaves.is_empty() {
        return Vec::new();
    }
    let mut lo = Vec3::splat(f32::MAX);
    let mut hi = Vec3::splat(f32::MIN);
    for leaf in leaves {
        lo = lo.min(leaf.position);
        hi = hi.max(leaf.position);
    }
    let center = (lo + hi) * 0.5;
    let radii = (hi - lo) * 0.5 * 0.82;
    let params = &species.leaves;
    let mut out = Vec::with_capacity(n);
    // Generate over a sphere but only keep y >= -0.35 (about 85% of it).
    let total = (n as f32 / 0.675).ceil() as usize;
    for i in 0..total {
        if out.len() >= n {
            break;
        }
        let y = 1.0 - 2.0 * (i as f32 + 0.5) / total as f32;
        if y < -0.35 {
            continue;
        }
        let r = (1.0 - y * y).max(0.0).sqrt();
        let lateral_scale = if species.crown.shape == crate::species::CrownShape::Conical {
            1.08 - ((y + 0.35) / 1.35).clamp(0.0, 1.0) * 0.88
        } else {
            1.0
        };
        let phi = i as f32 * 2.399_963 + rng.range(-0.25, 0.25);
        let dir = Vec3::new(
            r * lateral_scale * phi.cos(),
            y,
            r * lateral_scale * phi.sin(),
        );
        let depth = rng.range(0.78, 1.0);
        let position = center + dir * radii * depth;
        let nearest = leaves
            .iter()
            .min_by(|a, b| {
                (a.position - position)
                    .length_squared()
                    .total_cmp(&(b.position - position).length_squared())
            })
            .map(|l| l.stem_id)
            .unwrap_or(0);
        out.push(Leaf {
            position,
            rotation: Quat::from_rotation_arc(Vec3::Y, dir),
            scale: params.size * rng.variance_mul(params.size_variance),
            stem_id: nearest,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::Segment;

    fn create_test_tree() -> Tree {
        let mut tree = Tree::new("Test".to_string(), 42);

        // Add a simple trunk
        let mut trunk = Stem::new(0, 0);
        trunk.segments.push(Segment {
            start: Vec3::ZERO,
            end: Vec3::new(0.0, 5.0, 0.0),
            start_radius: 0.3,
            end_radius: 0.2,
            direction: Vec3::Y,
        });
        tree.add_stem(trunk);

        // Add a branch at level 2
        let mut branch = Stem::new(1, 2);
        branch.parent_id = Some(0);
        branch.parent_offset = 0.8;
        branch.segments.push(Segment {
            start: Vec3::new(0.0, 4.0, 0.0),
            end: Vec3::new(1.0, 4.5, 0.0),
            start_radius: 0.1,
            end_radius: 0.05,
            direction: Vec3::new(1.0, 0.5, 0.0).normalize(),
        });
        tree.add_stem(branch);

        tree.update_bounds();
        tree
    }

    fn create_test_species() -> Species {
        let toml = r#"
[species]
name = "Test Tree"

[trunk]
height = 5.0

[branches.level1]
count = 3
length = 2.0

[leaves]
count = 100
min_level = 2
size = 0.1
distribution = "both"
geometry = "cross_billboard"
"#;
        Species::from_toml(toml).unwrap()
    }

    #[test]
    fn test_place_leaves() {
        let tree = create_test_tree();
        let species = create_test_species();
        let mut rng = Rng::from_seed(42);

        let leaves = place_leaves(&tree, &species, &mut rng);

        // Should have placed some leaves
        assert!(!leaves.is_empty());

        // All leaves should have valid positions
        for leaf in &leaves {
            assert!(leaf.position.is_finite());
            assert!(leaf.scale > 0.0);
        }
    }

    #[test]
    fn test_place_leaves_deterministic() {
        let tree = create_test_tree();
        let species = create_test_species();

        let mut rng1 = Rng::from_seed(12345);
        let mut rng2 = Rng::from_seed(12345);

        let leaves1 = place_leaves(&tree, &species, &mut rng1);
        let leaves2 = place_leaves(&tree, &species, &mut rng2);

        assert_eq!(leaves1.len(), leaves2.len());

        for (l1, l2) in leaves1.iter().zip(leaves2.iter()) {
            assert!((l1.position - l2.position).length() < f32::EPSILON);
            assert!((l1.scale - l2.scale).abs() < f32::EPSILON);
        }
    }

    #[test]
    fn test_generate_polygon_leaves() {
        let tree = create_test_tree();
        let leaves = vec![Leaf {
            position: Vec3::new(1.0, 4.5, 0.0),
            rotation: Quat::IDENTITY,
            scale: 0.1,
            stem_id: 1,
        }];

        let config = LeafConfig {
            geometry: LeafGeometry::Polygon,
            polygon_resolution: 8,
            ..Default::default()
        };

        let mesh = generate_polygon_leaves(&leaves, &config, &tree);

        // Should have vertices (center + 8 perimeter)
        assert_eq!(mesh.vertex_count(), 9);

        // Should have 8 triangles (one per perimeter segment)
        assert_eq!(mesh.triangle_count(), 8);

        // Should have one submesh with Leaves material
        assert_eq!(mesh.submeshes.len(), 1);
        assert_eq!(mesh.submeshes[0].material, MaterialType::Leaves);
    }

    #[test]
    fn test_generate_cross_billboards() {
        let tree = create_test_tree();
        let leaves = vec![Leaf {
            position: Vec3::new(1.0, 4.5, 0.0),
            rotation: Quat::IDENTITY,
            scale: 0.1,
            stem_id: 1,
        }];

        let config = LeafConfig {
            geometry: LeafGeometry::CrossBillboard,
            ..Default::default()
        };

        let mesh = generate_cross_billboards(&leaves, &config, &tree);

        // 2 quads * 4 vertices = 8 vertices
        assert_eq!(mesh.vertex_count(), 8);

        // 2 quads * 4 triangles (front + back) = 8 triangles
        assert_eq!(mesh.triangle_count(), 8);
    }

    #[test]
    fn test_generate_billboards() {
        let tree = create_test_tree();
        let leaves = vec![Leaf {
            position: Vec3::new(1.0, 4.5, 0.0),
            rotation: Quat::IDENTITY,
            scale: 0.1,
            stem_id: 1,
        }];

        let config = LeafConfig {
            geometry: LeafGeometry::Billboard,
            ..Default::default()
        };

        let mesh = generate_billboards(&leaves, &config, &tree);

        // 1 quad * 4 vertices = 4 vertices
        assert_eq!(mesh.vertex_count(), 4);

        // 1 quad * 4 triangles (front + back) = 4 triangles
        assert_eq!(mesh.triangle_count(), 4);
    }

    #[test]
    fn test_generate_leaf_mesh_none() {
        let tree = create_test_tree();
        let leaves = vec![Leaf {
            position: Vec3::new(1.0, 4.5, 0.0),
            rotation: Quat::IDENTITY,
            scale: 0.1,
            stem_id: 1,
        }];

        let config = LeafConfig {
            geometry: LeafGeometry::None,
            ..Default::default()
        };

        let mesh = generate_leaf_mesh(&leaves, &config, &tree);

        // Should be empty
        assert!(mesh.is_empty());
    }

    #[test]
    fn test_leaf_sdf_shapes() {
        // Test that SDF returns negative inside, positive outside
        let center = Vec2::ZERO;
        let far = Vec2::new(2.0, 2.0);

        // Test all shapes
        let shapes = [
            LeafShape::Oval,
            LeafShape::Pointed,
            LeafShape::Needle,
            LeafShape::OakLobed,
            LeafShape::Maple,
            LeafShape::Serrated,
            LeafShape::Willow,
            LeafShape::Heart,
            LeafShape::Palmate,
            LeafShape::Ginkgo,
        ];

        for shape in shapes {
            // All shapes should have negative SDF at center (inside)
            assert!(
                leaf_sdf(center, shape) < 0.0,
                "{:?} should be negative at center",
                shape
            );

            // Points far from center should be outside
            assert!(
                leaf_sdf(far, shape) > 0.0,
                "{:?} should be positive far from center",
                shape
            );
        }
    }

    #[test]
    fn test_generate_leaf_outline() {
        let outline = generate_leaf_outline(LeafShape::Oval, 12);

        // Should have correct number of points
        assert_eq!(outline.len(), 12);

        // All points should be at similar distances from center (roughly)
        for point in &outline {
            assert!(point.length() > 0.1);
            assert!(point.length() < 1.0);
        }
    }

    #[test]
    fn test_add_leaves_to_tree() {
        let mut tree = create_test_tree();
        let species = create_test_species();

        assert!(tree.leaves.is_empty());

        add_leaves_to_tree(&mut tree, &species, 42);

        // Should have leaves now
        assert!(!tree.leaves.is_empty());
    }

    #[test]
    fn test_leaf_config_from_species() {
        let species = create_test_species();
        let config = LeafConfig::from_species(&species);

        assert_eq!(config.max_leaves, species.leaves.count);
        assert_eq!(config.geometry, species.leaves.geometry);
        assert_eq!(config.up_influence, species.leaves.up_influence);
    }

    #[test]
    fn test_calculate_stem_weight() {
        let mut stem = Stem::new(0, 2);
        stem.segments.push(Segment {
            start: Vec3::ZERO,
            end: Vec3::new(0.0, 2.0, 0.0),
            start_radius: 0.1,
            end_radius: 0.05,
            direction: Vec3::Y,
        });

        // Terminal stem (no children) should have weight for endpoint distribution
        let endpoint_weight = calculate_stem_weight(&stem, LeafDistribution::Endpoint);
        assert_eq!(endpoint_weight, 1.0);

        // Along branch should use length
        let along_weight = calculate_stem_weight(&stem, LeafDistribution::AlongBranch);
        assert!(along_weight > 0.0);

        // Add a child to make it non-terminal
        stem.child_ids.push(1);
        let endpoint_weight_with_child = calculate_stem_weight(&stem, LeafDistribution::Endpoint);
        assert_eq!(endpoint_weight_with_child, 0.0);
    }

    #[test]
    fn test_pivot_painter_encoding() {
        let tree = create_test_tree();
        // Place leaf within tree bounds (0,0,0) to (1,5,0)
        let leaf = Leaf {
            position: Vec3::new(0.5, 2.5, 0.0),
            rotation: Quat::IDENTITY,
            scale: 0.1,
            stem_id: 1,
        };

        let mut vertex = Vertex::new(leaf.position, Vec3::Y, Vec2::ZERO);
        encode_leaf_pivot_painter(&mut vertex, &leaf, &tree);

        // UV2.x should be 1.0 (leaf depth)
        assert!((vertex.uv2.x - 1.0).abs() < f32::EPSILON);

        // UV2.y should be a valid phase (0-1)
        assert!(vertex.uv2.y >= 0.0 && vertex.uv2.y < 1.0);

        // Color.w should be 0.0 (leaf stiffness)
        assert!((vertex.color.w - 0.0).abs() < f32::EPSILON);

        // Color xyz should be normalized position (values can be outside 0-1 if outside bounds)
        // Since we placed the leaf at (0.5, 2.5, 0.0) and bounds are (0,0,0) to (1,5,0):
        // x normalized: 0.5 / 1.0 = 0.5
        // y normalized: 2.5 / 5.0 = 0.5
        // z normalized: 0.0 / 0.0 = NaN, but we handle zero size, so it should be 0
        assert!(vertex.color.x >= 0.0 && vertex.color.x <= 1.0);
        assert!(vertex.color.y >= 0.0 && vertex.color.y <= 1.0);
        // Z bounds are 0 to 0, so z should be 0 (handled by zero-size check)
        assert!(vertex.color.z == 0.0 || (vertex.color.z >= 0.0 && vertex.color.z <= 1.0));
    }

    #[test]
    fn test_random_in_hemisphere() {
        let direction = Vec3::Y;
        let mut rng = Rng::from_seed(42);

        for _ in 0..100 {
            let point = random_in_hemisphere(direction, &mut rng);

            // Point should be normalized-ish (within reasonable bounds)
            assert!(point.length() > 0.0);
            assert!(point.length() <= 1.5);

            // Should generally point in the hemisphere direction
            // (dot product with direction should be >= 0 for hemisphere)
            assert!(point.dot(direction) >= -0.01);
        }
    }

    #[test]
    fn test_calculate_leaf_rotation() {
        let mut rng = Rng::from_seed(42);

        // With up_influence = 0, should align with branch direction
        let branch_dir = Vec3::new(1.0, 0.5, 0.0).normalize();
        let rotation = calculate_leaf_rotation(branch_dir, 0.0, &mut rng);

        // Rotation should be valid quaternion
        assert!((rotation.length() - 1.0).abs() < 0.001);

        // With up_influence = 1, should point mostly up
        let mut rng2 = Rng::from_seed(42);
        let rotation_up = calculate_leaf_rotation(branch_dir, 1.0, &mut rng2);

        // The rotated Y axis should be close to world Y
        let rotated_y = rotation_up * Vec3::Y;
        assert!(rotated_y.y > 0.5);
    }

    fn canopy_species(extra: &str) -> Species {
        Species::from_toml(&format!(
            r#"
[species]
name = "Canopy Test"

[trunk]
height = 2.0
radius = 0.1

[branches.level1]
count = 5
length = 0.8

[branches.level2]
count = 3
length = 0.3

[leaves]
count = 120
min_level = 1
size = 0.3
geometry = "canopy_card"

{extra}
"#
        ))
        .unwrap()
    }

    fn canopy_tree(species: &Species) -> Tree {
        crate::generation::generate_tree(species, 7).unwrap()
    }

    #[test]
    fn canopy_cards_single_sided_halves_triangles() {
        let double = canopy_species("");
        let single = canopy_species("[canopy]\nsingle_sided = true");
        let tree = canopy_tree(&double);
        let a = generate_leaf_mesh(&tree.leaves, &LeafConfig::from_species(&double), &tree);
        let b = generate_leaf_mesh(&tree.leaves, &LeafConfig::from_species(&single), &tree);
        assert_eq!(a.vertex_count(), tree.leaves.len() * 4);
        assert_eq!(b.vertex_count(), a.vertex_count());
        assert_eq!(a.triangle_count(), b.triangle_count() * 2);
    }

    #[test]
    fn canopy_cards_respect_max_angle_from_up() {
        let species = canopy_species("[canopy]\ncard_max_angle = 40.0\ncard_tilt = 60.0");
        let tree = canopy_tree(&species);
        let mesh = generate_leaf_mesh(&tree.leaves, &LeafConfig::from_species(&species), &tree);
        let limit = 40.0f32.to_radians().cos() - 1e-3;
        for v in &mesh.vertices {
            assert!(
                v.normal.y >= limit,
                "normal {:?} exceeds max angle",
                v.normal
            );
        }
    }

    #[test]
    fn tint_ao_writes_opaque_colours_in_unit_range() {
        let species = canopy_species(
            "[canopy]\nnormals = \"canopy\"\nvertex_color = \"tint_ao\"\nao_strength = 0.6",
        );
        let tree = canopy_tree(&species);
        let mesh = generate_leaf_mesh(&tree.leaves, &LeafConfig::from_species(&species), &tree);
        let mut lo = f32::MAX;
        let mut hi = f32::MIN;
        for v in &mesh.vertices {
            assert_eq!(v.color.w, 1.0);
            for c in [v.color.x, v.color.y, v.color.z] {
                assert!((0.0..=1.0).contains(&c));
                lo = lo.min(c);
                hi = hi.max(c);
            }
            assert!((v.normal.length() - 1.0).abs() < 1e-3);
        }
        assert!(hi - lo > 0.1, "expected visible tint/AO variation");
    }

    #[test]
    fn crown_fill_adds_requested_leaves() {
        let base = canopy_species("");
        let filled = canopy_species("[canopy]\ncrown_fill = 50");
        let a = canopy_tree(&base);
        let b = canopy_tree(&filled);
        assert_eq!(b.leaves.len(), a.leaves.len() + 50);
    }
}
