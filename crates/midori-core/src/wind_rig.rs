//! Skeletal-free wind pose-texture joint extraction (`TarragonWindPose`) and
//! two-attribute shrub/bramble wind (`cane_mount`, `leaf_lever`) encoding.
//!
//! Matches Tarragon's `TarragonWindPose` (4 RGBA32F texels/joint: pivot, bend, qBase, qTip)
//! and `tarragon_scrub_wind.gdshader` (`caneMount` + `leafLever`) cleanly without requiring
//! per-vertex bone skinning matrices on foliage.

use crate::mesh::Mesh;
use crate::tree::Tree;
use glam::{Vec3, Vec4};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// A single topological limb joint consumed by `TarragonWindPose`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WindJoint {
    /// Rest pivot in tree-local space.
    pub origin: [f32; 3],
    /// Normalized rest limb tangent direction.
    pub tangent: [f32; 3],
    /// Topological parent index (`-1` for trunk root; strictly `< index`).
    pub parent: i32,
    /// Normalized attachment position along parent limb `[0..1]`.
    pub at_parent: f32,
    /// Compliance under unit wind load.
    pub flex: f32,
    /// Deterministic phase offset in radians.
    pub phase: f32,
    /// Gust propagation delay in seconds.
    pub delay: f32,
}

/// Extract a topologically sorted limb skeleton (`<= max_joints`) from any Midori `Tree`
/// for Tarragon's skeletal-free GPU pose-texture wind (`TarragonWindPose`).
pub fn extract_tree_wind_joints(tree: &Tree, max_joints: usize) -> Vec<WindJoint> {
    let cap = max_joints.clamp(1, 256);
    if tree.stems.is_empty() {
        return Vec::new();
    }

    // Sort stems by ascending branch level (trunk = 0 first, then primary, secondary...) so
    // parents always precede children in topological order.
    let mut order: Vec<usize> = (0..tree.stems.len()).collect();
    order.sort_by_key(|&i| (tree.stems[i].level, tree.stems[i].id));

    let mut stem_to_joint: HashMap<u32, i32> = HashMap::new();
    let mut joints: Vec<WindJoint> = Vec::with_capacity(order.len().min(cap));

    for stem_idx in order {
        if joints.len() >= cap {
            break;
        }
        let stem = &tree.stems[stem_idx];
        if stem.segments.is_empty() {
            continue;
        }
        let origin = stem.base();
        let tip = stem.tip();
        let chord = tip - origin;
        let tangent = if chord.length_squared() > 1e-6 {
            chord.normalize()
        } else {
            stem.segments[0].direction.normalize_or_zero()
        };
        let parent = stem
            .parent_id
            .and_then(|pid| stem_to_joint.get(&pid).copied())
            .unwrap_or(-1);
        let at_parent = stem.parent_offset.clamp(0.0, 1.0);
        // Compliance scales up organically with branch level while keeping trunks grounded.
        let flex = match stem.level {
            0 => 0.12,
            1 => 0.34,
            2 => 0.56,
            _ => 0.78,
        };
        let phase = (stem.id as f32 * 2.399_963_2) % std::f32::consts::TAU;
        let delay = (stem.level as f32) * 0.18 + at_parent * 0.14;

        let j_idx = joints.len() as i32;
        stem_to_joint.insert(stem.id, j_idx);
        joints.push(WindJoint {
            origin: [origin.x, origin.y, origin.z],
            tangent: [tangent.x, tangent.y, tangent.z],
            parent,
            at_parent,
            flex,
            phase,
            delay,
        });
    }

    joints
}

/// Zero-texture 2-attribute hierarchical wind attributes for shrubs, brambles, ferns & salal.
#[derive(Debug, Clone, PartialEq)]
pub struct ScrubWindAttributes {
    /// `(foot_local.x, foot_local.z, cane_phase, 0.0)` per vertex.
    pub cane_mount: Vec<Vec4>,
    /// `(lever_offset.xyz, azimuth_flag)` where `w == 0` for woody stems and `w > 0` for leaves/fronds.
    pub leaf_lever: Vec<Vec4>,
}

/// Compute `cane_mount` and `leaf_lever` wind attributes for any shrub/fern/understory mesh.
pub fn compute_scrub_cane_lever(mesh: &Mesh) -> ScrubWindAttributes {
    let n = mesh.vertices.len();
    let mut min_y = f32::MAX;
    let mut max_y = f32::MIN;
    for v in &mesh.vertices {
        min_y = min_y.min(v.position.y);
        max_y = max_y.max(v.position.y);
    }
    let height = (max_y - min_y).max(0.05);

    let mut cane_mount = Vec::with_capacity(n);
    let mut leaf_lever = Vec::with_capacity(n);

    for v in &mesh.vertices {
        let h_rel = ((v.position.y - min_y) / height).clamp(0.0, 1.0);
        let az = v
            .position
            .z
            .atan2(v.position.x)
            .rem_euclid(std::f32::consts::TAU);
        // Project cane foot radially inward near the ground root cluster.
        let foot_scale = (1.0 - 0.65 * h_rel).clamp(0.15, 1.0);
        let foot_x = v.position.x * foot_scale;
        let foot_z = v.position.z * foot_scale;
        let phase = (az * 1.7 + (foot_x * 3.1 + foot_z * 2.7)).rem_euclid(std::f32::consts::TAU);

        cane_mount.push(Vec4::new(foot_x, foot_z, phase, 0.0));

        // Upper/outer foliage vertices carry a Rodrigues hinge lever from their local mount point.
        if h_rel > 0.14 {
            let mount = Vec3::new(foot_x, v.position.y * 0.85 + min_y * 0.15, foot_z);
            let lever = (v.position - mount) * h_rel;
            let az_flag = 1.0 + az;
            leaf_lever.push(Vec4::new(lever.x, lever.y, lever.z, az_flag));
        } else {
            leaf_lever.push(Vec4::ZERO);
        }
    }

    ScrubWindAttributes {
        cane_mount,
        leaf_lever,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Species, generate_tree};

    #[test]
    fn extracted_tree_wind_joints_are_topologically_ordered() {
        let species = Species::from_file(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../presets/species/got_windswept_oak.toml"),
        )
        .unwrap();
        let tree = generate_tree(&species, 42).unwrap();
        let joints = extract_tree_wind_joints(&tree, 64);
        assert!(!joints.is_empty());
        assert!(joints.len() <= 64);
        assert_eq!(joints[0].parent, -1);
        for (i, j) in joints.iter().enumerate() {
            assert!(j.parent < i as i32);
            let tlen = Vec3::from_array(j.tangent).length();
            assert!((tlen - 1.0).abs() < 1e-3);
        }
    }

    #[test]
    fn scrub_cane_lever_keeps_basal_stems_rigid_and_tips_hinged() {
        let mut mesh = Mesh::new();
        mesh.vertices.push(crate::mesh::Vertex::new(
            Vec3::new(0.05, 0.0, 0.0),
            Vec3::Y,
            glam::Vec2::ZERO,
        ));
        mesh.vertices.push(crate::mesh::Vertex::new(
            Vec3::new(0.45, 0.7, 0.15),
            Vec3::Y,
            glam::Vec2::ONE,
        ));
        let attrs = compute_scrub_cane_lever(&mesh);
        assert_eq!(attrs.leaf_lever[0].w, 0.0);
        assert!(attrs.leaf_lever[1].w >= 1.0);
        assert!(attrs.leaf_lever[1].truncate().length() > 0.05);
    }
}
