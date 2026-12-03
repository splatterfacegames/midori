//! Deterministic 3D canopy sky-visibility volumes.
//!
//! Leaves are splatted into a 32³ optical-density grid. Integrating density
//! toward +Y gives a compact sky-visibility field that can be sampled by
//! foliage vertices and exported for engine-side ambient shading.

use crate::mesh::{Mesh, Vertex};
use crate::tree::Tree;
use glam::Vec3;

/// Side length of the cubic sky-visibility volume.
pub const SKY_VISIBILITY_SIDE: u32 = 32;

pub const SKY_VISIBILITY_AO_FLOOR: f32 = 0.45;

fn baked_ao(visibility: f32) -> f32 {
    SKY_VISIBILITY_AO_FLOOR + (1.0 - SKY_VISIBILITY_AO_FLOOR) * visibility.clamp(0.0, 1.0)
}

/// A 32³ scalar sky-visibility field over a crown bounding box.
#[derive(Debug, Clone, PartialEq)]
pub struct SkyVisibilityVolume {
    pub origin: Vec3,
    pub extent: Vec3,
    pub side: u32,
    pub values: Vec<f32>,
}

impl SkyVisibilityVolume {
    pub fn new(origin: Vec3, extent: Vec3) -> Self {
        let side = SKY_VISIBILITY_SIDE;
        Self {
            origin,
            extent: extent.max(Vec3::splat(0.001)),
            side,
            values: vec![1.0; (side * side * side) as usize],
        }
    }

    pub fn index(&self, x: u32, y: u32, z: u32) -> usize {
        ((y * self.side + z) * self.side + x) as usize
    }

    pub fn get(&self, x: u32, y: u32, z: u32) -> f32 {
        self.values[self.index(
            x.min(self.side - 1),
            y.min(self.side - 1),
            z.min(self.side - 1),
        )]
    }

    /// Trilinear visibility lookup in world space.
    pub fn sample(&self, position: Vec3) -> f32 {
        let side = self.side as f32;
        let p = ((position - self.origin) / self.extent * side - 0.5)
            .clamp(Vec3::ZERO, Vec3::splat(side - 1.001));
        let x0 = p.x.floor() as u32;
        let y0 = p.y.floor() as u32;
        let z0 = p.z.floor() as u32;
        let x1 = (x0 + 1).min(self.side - 1);
        let y1 = (y0 + 1).min(self.side - 1);
        let z1 = (z0 + 1).min(self.side - 1);
        let tx = p.x.fract();
        let ty = p.y.fract();
        let tz = p.z.fract();
        let sample = |x: u32, y: u32, z: u32| self.get(x, y, z);
        let c00 = sample(x0, y0, z0) * (1.0 - tx) + sample(x1, y0, z0) * tx;
        let c10 = sample(x0, y1, z0) * (1.0 - tx) + sample(x1, y1, z0) * tx;
        let c01 = sample(x0, y0, z1) * (1.0 - tx) + sample(x1, y0, z1) * tx;
        let c11 = sample(x0, y1, z1) * (1.0 - tx) + sample(x1, y1, z1) * tx;
        let c0 = c00 * (1.0 - ty) + c10 * ty;
        let c1 = c01 * (1.0 - ty) + c11 * ty;
        (c0 * (1.0 - tz) + c1 * tz).clamp(0.0, 1.0)
    }

    /// Bake visibility into `COLOR_0.a`, preserving the existing RGB tint.
    pub fn bake_mesh_colors(&self, mesh: &mut Mesh) {
        for vertex in &mut mesh.vertices {
            vertex.color.w = baked_ao(self.sample(vertex.position));
        }
    }

    /// Quantized visibility bytes in x-fastest order.
    pub fn to_u8_bytes(&self) -> Vec<u8> {
        self.values
            .iter()
            .map(|value| (value.clamp(0.0, 1.0) * 255.0).round() as u8)
            .collect()
    }

    pub fn to_base64(&self) -> String {
        crate::bough_baker::base64_encode(&self.to_u8_bytes())
    }

    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "origin": [self.origin.x, self.origin.y, self.origin.z],
            "extent": [self.extent.x, self.extent.y, self.extent.z],
            "side": self.side,
            "encoding": "u8",
            "data": self.to_base64(),
        })
    }
}

/// Build the canopy volume from the tree's leaf cloud. `strength` scales
/// optical depth; 0 leaves the volume fully visible.
pub fn bake_sky_visibility(tree: &Tree, strength: f32) -> Option<SkyVisibilityVolume> {
    if tree.leaves.is_empty() {
        return None;
    }
    let mut lo = Vec3::splat(f32::MAX);
    let mut hi = Vec3::splat(f32::MIN);
    for leaf in &tree.leaves {
        let radius = leaf.scale.max(0.06) * 0.5;
        lo = lo.min(leaf.position - Vec3::splat(radius));
        hi = hi.max(leaf.position + Vec3::splat(radius));
    }
    let extent = (hi - lo).max(Vec3::splat(0.1));
    let side = SKY_VISIBILITY_SIDE;
    let mut volume = SkyVisibilityVolume::new(lo, extent);
    let cell = extent / side as f32;
    let cell_area = (cell.x * cell.z).max(1.0e-5);
    let mut density = vec![0.0f32; (side * side * side) as usize];
    let mut weights = Vec::with_capacity(27);
    for leaf in &tree.leaves {
        let grid = (leaf.position - lo) / extent * side as f32 - 0.5;
        let base = grid.floor();
        weights.clear();
        let mut weight_sum = 0.0;
        for dz in -1..=1 {
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let offset = Vec3::new(dx as f32, dy as f32, dz as f32);
                    let distance_sq = (base + offset + 0.5 - grid).length_squared();
                    let weight = (-distance_sq * 1.4).exp();
                    weights.push((offset, weight));
                    weight_sum += weight;
                }
            }
        }
        let leaf_area = leaf.scale.max(0.04).powi(2);
        for (offset, weight) in weights.drain(..) {
            let voxel = base + offset;
            if voxel.x < 0.0
                || voxel.y < 0.0
                || voxel.z < 0.0
                || voxel.x >= side as f32
                || voxel.y >= side as f32
                || voxel.z >= side as f32
            {
                continue;
            }
            let x = voxel.x as u32;
            let y = voxel.y as u32;
            let z = voxel.z as u32;
            let index = ((y * side + z) * side + x) as usize;
            density[index] += leaf_area * weight / weight_sum.max(1.0e-6) / cell_area;
        }
    }
    for z in 0..side {
        for x in 0..side {
            let mut optical_depth = 0.0f32;
            for y in (0..side).rev() {
                let index = ((y * side + z) * side + x) as usize;
                volume.values[index] = (-optical_depth).exp().clamp(0.0, 1.0);
                optical_depth += density[index] * cell.y.abs() * strength.max(0.0);
            }
        }
    }
    Some(volume)
}

/// Convenience for callers that already have a mutable vertex buffer.
pub fn bake_vertex_sky_visibility(vertex: &mut Vertex, volume: &SkyVisibilityVolume) {
    vertex.color.w = baked_ao(volume.sample(vertex.position));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Species, generate_tree};

    #[test]
    fn volume_is_deterministic_and_top_sees_sky() {
        let species = Species::from_file(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../presets/species/got_windswept_oak.toml"),
        )
        .unwrap();
        let tree = generate_tree(&species, 42).unwrap();
        let a = bake_sky_visibility(&tree, 1.0).unwrap();
        let b = bake_sky_visibility(&tree, 1.0).unwrap();
        assert_eq!(a, b);
        assert_eq!(a.side, 32);
        assert_eq!(a.values.len(), 32 * 32 * 32);
        let top = a.get(16, 31, 16);
        assert!(top > 0.5);
        assert!(a.values.iter().all(|v| (0.0..=1.0).contains(v)));
        assert_eq!(a.to_u8_bytes().len(), 32 * 32 * 32);
    }
}
