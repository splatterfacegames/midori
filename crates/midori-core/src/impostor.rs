//! Software-baked crown impostors for far LODs.
//!
//! A crown impostor replaces per-leaf geometry with two crossed quads
//! sampling a baked atlas: the left half is the crown seen from +Z, the
//! right half from +X. The bake is done in-engine (a small z-buffered
//! rasterizer over the same leaf cross-billboards and cut branches the
//! nearer LODs draw), so the impostor matches the actual tree — including
//! its generated material maps — rather than a generic billboard.
//!
//! Impostors always bake from the species' *procedural* texture set: host
//! file-slot overrides are resolved by the host at export time, after
//! geometry generation, so they cannot be sampled here.

use crate::{
    leaves::{LeafConfig, generate_leaf_mesh},
    mesh::{MaterialType, Mesh, Submesh, Vertex},
    mesh_builder::{MeshBuilder, MeshConfig},
    species::{LeafGeometry, Species},
    textures::{RgbaTexture, TextureSet},
    tree::Tree,
};
use glam::{Vec2, Vec3};

/// Baked crown impostor: crossed-quad geometry plus the atlas it samples.
#[derive(Debug, Clone)]
pub struct Impostor {
    /// Two crossed quads (front + back faces), one `Impostor` submesh.
    pub mesh: Mesh,
    /// RGBA atlas: left half = view from +Z, right half = view from +X.
    pub atlas: RgbaTexture,
}

/// Bake a crown impostor for `tree` at a LOD that keeps branches up to
/// `kept_branch_level`. Crown content is every leaf (as cross billboards)
/// plus all stems deeper than the kept level.
///
/// Returns `None` when the crown is empty (no leaves and no cut stems), so
/// degenerate species still get a valid bare-branch LOD.
pub fn bake_impostor(
    tree: &Tree,
    species: &Species,
    kept_branch_level: u32,
    textures: &TextureSet,
) -> Option<Impostor> {
    // Assemble crown content: single-sided leaves (bake_view rasterizes both
    // windings) shaded with natural TintAo colours, plus cut branches.
    let mut canopy = species.canopy.clone();
    canopy.single_sided = true;
    canopy.vertex_color = crate::species::FoliageVertexColor::TintAo;
    let leaf_config = LeafConfig {
        max_leaves: u32::MAX,
        geometry: LeafGeometry::CrossBillboard,
        shape: species.leaves.shape,
        polygon_resolution: 10,
        up_influence: species.leaves.up_influence,
        pivot_painter: false,
        palm_frond_ribbon: crate::leaves::is_pinnate_palm_species(species),
        paddle_leaf_ribbon: crate::leaves::is_paddle_ribbon_species(species),
        floral_quad_atlas: crate::leaves::is_floral_atlas_species(species),
        blade_ribbon: crate::rosette::BladeRibbon::from_species(species).map(|mut ribbon| {
            ribbon.rows = 3;
            ribbon
        }),
        foliage_atlas: species.uses_foliage_atlas(),
        canopy,
    };
    let mut leaf_mesh = generate_leaf_mesh(&tree.leaves, &leaf_config, tree);
    let mut separate_organ_mesh: Option<Mesh> = None;
    if !tree.organs.is_empty() {
        let organ_mesh = crate::organs::generate_organ_mesh(
            &tree.organs,
            tree,
            crate::species::FoliageVertexColor::TintAo,
            false,
            2,
        );
        if species.uses_separate_organ_material() {
            separate_organ_mesh = Some(organ_mesh);
        } else {
            crate::organs::append_foliage(&mut leaf_mesh, &organ_mesh);
        }
    }

    let stem_config = MeshConfig {
        ring_resolution: [6, 5, 4, 3],
        texture_v_scale: 1.0,
        pivot_painter: false,
        ..MeshConfig::default()
    };
    let mut stem_mesh =
        MeshBuilder::new(tree, stem_config).build_stems_from_level(kept_branch_level + 1);
    for v in &mut stem_mesh.vertices {
        v.color = glam::Vec4::ONE;
    }

    let mut content = Mesh::new();
    if !stem_mesh.is_empty() {
        content.merge(&stem_mesh, MaterialType::Bark);
    }
    if !leaf_mesh.is_empty() {
        content.merge(&leaf_mesh, MaterialType::Leaves);
    }
    if let Some(organ_mesh) = separate_organ_mesh
        && !organ_mesh.is_empty()
    {
        content.merge(&organ_mesh, MaterialType::Organ);
    }
    if content.is_empty() {
        return None;
    }

    // Crown bounds with a small pad so alpha edges don't clip the quads.
    let (mut min, mut max) = content_bounds(&content);
    let span = (max - min).max(Vec3::splat(0.01));
    min -= span * 0.02;
    max += span * 0.02;
    let span = max - min;

    // Atlas: two square views side by side. Cap view_res to 256 (512x256 atlas,
    // 2x supersampled) so far-LOD bakes stay fast even on dense crowns.
    let view_res = textures
        .bark_albedo
        .width
        .max(textures.leaf_card.width)
        .clamp(64, 256);
    let front = bake_view(&content, View::Front, min, span, view_res, textures);
    let side = bake_view(&content, View::Side, min, span, view_res, textures);
    let mut atlas = RgbaTexture::new(view_res * 2, view_res);
    for y in 0..view_res {
        for x in 0..view_res {
            atlas.set(x, y, front.get(x, y));
            atlas.set(view_res + x, y, side.get(x, y));
        }
    }
    atlas.dilate_alpha_rgb(4);

    Some(Impostor {
        mesh: impostor_quads(min, max),
        atlas,
    })
}

/// Orthographic view direction for the bake.
#[derive(Debug, Clone, Copy)]
enum View {
    /// Viewer on +Z looking toward -Z; screen u = +x, v = +y.
    Front,
    /// Viewer on +X looking toward -X; screen u = -z, v = +y.
    Side,
}

impl View {
    /// World → (u, v, depth); nearer = larger depth.
    fn project(self, p: Vec3, min: Vec3, span: Vec3) -> (f32, f32, f32) {
        match self {
            View::Front => (
                (p.x - min.x) / span.x.max(1e-6),
                (p.y - min.y) / span.y.max(1e-6),
                p.z,
            ),
            View::Side => (
                (min.z + span.z - p.z) / span.z.max(1e-6),
                (p.y - min.y) / span.y.max(1e-6),
                p.x,
            ),
        }
    }
}

/// Material of every triangle, derived from submesh index ranges.
fn tri_materials(mesh: &Mesh) -> Vec<MaterialType> {
    let mut out = vec![MaterialType::Bark; mesh.triangle_count()];
    for sub in &mesh.submeshes {
        let end = (sub.index_start + sub.index_count) as usize;
        for i in (sub.index_start as usize..end).step_by(3) {
            if i / 3 < out.len() {
                out[i / 3] = sub.material;
            }
        }
    }
    out
}

/// Rasterize the crown content into a `res`×`res` RGBA view.
///
/// 2× supersampling turns per-texel alpha tests into coverage values, which
/// keeps leaf-card edges soft instead of blocky.
fn bake_view(
    mesh: &Mesh,
    view: View,
    min: Vec3,
    span: Vec3,
    res: u32,
    textures: &TextureSet,
) -> RgbaTexture {
    const SS: u32 = 2;
    let ss = res * SS;
    let mut color = vec![[0.0f32; 4]; (ss * ss) as usize];
    let mut depth = vec![f32::NEG_INFINITY; (ss * ss) as usize];

    let materials = tri_materials(mesh);
    for (tri_i, tri) in mesh.indices.as_chunks::<3>().0.iter().enumerate() {
        let [i0, i1, i2] = [tri[0] as usize, tri[1] as usize, tri[2] as usize];
        let (v0, v1, v2) = (&mesh.vertices[i0], &mesh.vertices[i1], &mesh.vertices[i2]);

        let p0 = view.project(v0.position, min, span);
        let p1 = view.project(v1.position, min, span);
        let p2 = view.project(v2.position, min, span);

        // Pixel space: u → x, v → y with v=0 at the top row.
        let s = |p: (f32, f32, f32)| (p.0 * ss as f32, (1.0 - p.1) * ss as f32, p.2);
        let (x0, y0, d0) = s(p0);
        let (x1, y1, d1) = s(p1);
        let (x2, y2, d2) = s(p2);

        let min_x = x0.min(x1).min(x2).floor().max(0.0) as u32;
        let max_x = x0.max(x1).max(x2).ceil().min(ss as f32) as u32;
        let min_y = y0.min(y1).min(y2).floor().max(0.0) as u32;
        let max_y = y0.max(y1).max(y2).ceil().min(ss as f32) as u32;
        if min_x >= max_x || min_y >= max_y {
            continue;
        }

        let edge = |ax: f32, ay: f32, bx: f32, by: f32, px: f32, py: f32| {
            (px - ax) * (by - ay) - (py - ay) * (bx - ax)
        };
        let area = edge(x0, y0, x1, y1, x2, y2);
        if area.abs() < 1e-9 {
            continue;
        }

        let material = materials.get(tri_i).copied().unwrap_or(MaterialType::Bark);
        for py in min_y..max_y {
            for px in min_x..max_x {
                let cx = px as f32 + 0.5;
                let cy = py as f32 + 0.5;
                let w0 = edge(x1, y1, x2, y2, cx, cy);
                let w1 = edge(x2, y2, x0, y0, cx, cy);
                let w2 = edge(x0, y0, x1, y1, cx, cy);
                let inside =
                    (w0 >= 0.0 && w1 >= 0.0 && w2 >= 0.0) || (w0 <= 0.0 && w1 <= 0.0 && w2 <= 0.0);
                if !inside {
                    continue;
                }
                let idx = (py * ss + px) as usize;
                let d = (w0 * d0 + w1 * d1 + w2 * d2) / area;
                if d <= depth[idx] {
                    continue;
                }
                let u = (w0 * v0.uv.x + w1 * v1.uv.x + w2 * v2.uv.x) / area;
                let v = (w0 * v0.uv.y + w1 * v1.uv.y + w2 * v2.uv.y) / area;
                let vc = (v0.color * w0 + v1.color * w1 + v2.color * w2) / area;
                let mut texel = match material {
                    MaterialType::Leaves | MaterialType::Impostor => {
                        textures.leaf_card.sample_clamp(u, v)
                    }
                    MaterialType::Organ => textures
                        .organ_albedo
                        .as_ref()
                        .unwrap_or(&textures.leaf_card)
                        .sample_clamp(u, v),
                    MaterialType::Bark => textures.bark_albedo.sample_wrap(u, v),
                    MaterialType::UpperBark => textures
                        .upper_bark_albedo
                        .as_ref()
                        .unwrap_or(&textures.bark_albedo)
                        .sample_wrap(u, v),
                    MaterialType::GeometricFoliage => textures.leaf_card.sample_clamp(u, v),
                };
                texel[0] = (texel[0] * vc.x).clamp(0.0, 1.0);
                texel[1] = (texel[1] * vc.y).clamp(0.0, 1.0);
                texel[2] = (texel[2] * vc.z).clamp(0.0, 1.0);
                // Low threshold: coverage accumulates at downsample.
                if texel[3] > 0.15 {
                    depth[idx] = d;
                    color[idx] = texel;
                }
            }
        }
    }

    // Downsample 2×2 → alpha becomes coverage; un-premultiply RGB.
    let mut out = RgbaTexture::new(res, res);
    for y in 0..res {
        for x in 0..res {
            let mut a_sum = 0.0;
            let mut rgb = [0.0f32; 3];
            for dy in 0..SS {
                for dx in 0..SS {
                    let c = color[((y * SS + dy) * ss + x * SS + dx) as usize];
                    a_sum += c[3];
                    rgb[0] += c[0] * c[3];
                    rgb[1] += c[1] * c[3];
                    rgb[2] += c[2] * c[3];
                }
            }
            let a = a_sum / 4.0;
            let px = if a_sum > 0.0 {
                [
                    (rgb[0] / a_sum * 255.0) as u8,
                    (rgb[1] / a_sum * 255.0) as u8,
                    (rgb[2] / a_sum * 255.0) as u8,
                    (a * 255.0) as u8,
                ]
            } else {
                [0, 0, 0, 0]
            };
            out.set(x, y, px);
        }
    }
    out.dilate_alpha_rgb(8);
    out
}

/// Min/max bounds of a mesh's vertices.
fn content_bounds(mesh: &Mesh) -> (Vec3, Vec3) {
    let mut min = Vec3::splat(f32::MAX);
    let mut max = Vec3::splat(f32::MIN);
    for v in &mesh.vertices {
        min = min.min(v.position);
        max = max.max(v.position);
    }
    (min, max)
}

/// Two crossed quads in crown space: an XY quad at the crown's z-center
/// (normal +Z) and a ZY quad at its x-center (normal +X). Both get front
/// and back faces so the impostor reads from every direction without
/// relying on a double-sided material flag.
fn impostor_quads(min: Vec3, max: Vec3) -> Mesh {
    let c = (min + max) * 0.5;
    let mut mesh = Mesh::new();

    // Front quad (XY plane): atlas left half. Opaque white COLOR_0 so glTF 2.0
    // viewers don't multiply alpha by 0.0 and discard the impostor.
    let quad = |mesh: &mut Mesh, corners: [(Vec3, Vec2); 4]| {
        let base = mesh.vertices.len() as u32;
        for (position, uv) in corners {
            let mut vertex = Vertex::new(position, Vec3::Z, uv);
            vertex.color = glam::Vec4::ONE;
            mesh.vertices.push(vertex);
        }
        mesh.indices
            .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        // Back faces.
        mesh.indices
            .extend_from_slice(&[base + 2, base + 1, base, base + 3, base + 2, base]);
    };

    quad(
        &mut mesh,
        [
            (Vec3::new(min.x, min.y, c.z), Vec2::new(0.0, 1.0)),
            (Vec3::new(max.x, min.y, c.z), Vec2::new(0.5, 1.0)),
            (Vec3::new(max.x, max.y, c.z), Vec2::new(0.5, 0.0)),
            (Vec3::new(min.x, max.y, c.z), Vec2::new(0.0, 0.0)),
        ],
    );

    // Side quad (ZY plane): atlas right half. u runs 0.5→1.0 from
    // z=max to z=min, matching the -z view axis.
    quad(
        &mut mesh,
        [
            (Vec3::new(c.x, min.y, max.z), Vec2::new(0.5, 1.0)),
            (Vec3::new(c.x, min.y, min.z), Vec2::new(1.0, 1.0)),
            (Vec3::new(c.x, max.y, min.z), Vec2::new(1.0, 0.0)),
            (Vec3::new(c.x, max.y, max.z), Vec2::new(0.5, 0.0)),
        ],
    );
    // Correct normals for the second quad (+X).
    for v in &mut mesh.vertices[4..] {
        v.normal = Vec3::X;
    }

    mesh.submeshes.push(Submesh {
        index_start: 0,
        index_count: mesh.indices.len() as u32,
        material: MaterialType::Impostor,
    });
    mesh
}

/// Number of azimuth views per elevation ring in a multi-view parallax impostor atlas.
pub const MULTIVIEW_AZIMUTHS: u32 = 8;
/// Two elevation rings matching Valley's 8×2 parallax impostor specification (`9°` and `47°`).
pub const MULTIVIEW_ELEVATIONS_DEG: [f32; 2] = [9.0, 47.0];

/// Synchronized 8×2 multi-view parallax depth-tile impostor atlas set for mid/far flora
/// (`TarragonSwardField` Ring 3 & `tarragon_sward_impostor.gdshader`).
#[derive(Debug, Clone)]
pub struct MultiViewImpostorAtlas {
    /// Width & height in pixels of each individual view cell.
    pub cell_res: u32,
    /// Bounding sphere center in model space.
    pub center: Vec3,
    /// Bounding sphere diameter in meters (`heightSpan` in shader).
    pub diameter: f32,
    /// 8×2 atlas: `RGB` = albedo, `A` = coverage.
    pub color_atlas: RgbaTexture,
    /// 8×2 atlas: `RGB` = view-local normal (`*0.5 + 0.5`), `A` = parallax depth biased by `128/255`.
    pub tissue_atlas: RgbaTexture,
    /// 8×2 atlas: `RGB` = botanical transmittance tint, `A` = exact surface depth biased by `128/255`.
    pub light_atlas: RgbaTexture,
}

/// Bake a synchronized 8-azimuth × 2-elevation (`9°`, `47°`) parallax depth-tile impostor atlas
/// from any Midori 3D flora mesh (wildflower, fern, pampas, salal, or shrub).
pub fn bake_multiview_impostor(
    mesh: &Mesh,
    albedo_tint: Vec3,
    cell_res: u32,
) -> Option<MultiViewImpostorAtlas> {
    if mesh.vertices.is_empty() || mesh.indices.len() < 3 {
        return None;
    }
    let cell = cell_res.clamp(32, 256);
    let (min, max) = content_bounds(mesh);
    let center = (min + max) * 0.5;
    let mut max_r2 = 0.0f32;
    for v in &mesh.vertices {
        max_r2 = max_r2.max((v.position - center).length_squared());
    }
    let radius = max_r2.sqrt().max(0.05) * 1.04;
    let diameter = radius * 2.0;

    let atlas_w = cell * MULTIVIEW_AZIMUTHS;
    let atlas_h = cell * 2;
    let mut color_atlas = RgbaTexture::new(atlas_w, atlas_h);
    let mut tissue_atlas = RgbaTexture::new(atlas_w, atlas_h);
    let mut light_atlas = RgbaTexture::new(atlas_w, atlas_h);

    for (elev_i, &elev_deg) in MULTIVIEW_ELEVATIONS_DEG.iter().enumerate() {
        let elev = elev_deg.to_radians();
        let ce = elev.cos();
        let se = elev.sin();
        for az_i in 0..MULTIVIEW_AZIMUTHS {
            let az = (az_i as f32 / MULTIVIEW_AZIMUTHS as f32) * std::f32::consts::TAU;
            // View direction pointing FROM origin TOWARD camera (matches `projectRay` in shader).
            let fwd = Vec3::new(az.sin() * ce, se, az.cos() * ce).normalize();
            let right = Vec3::new(az.cos(), 0.0, -az.sin()).normalize();
            let up = fwd.cross(right).normalize();

            let mut depth_buf = vec![f32::NEG_INFINITY; (cell * cell) as usize];
            let mut tile_col = RgbaTexture::new(cell, cell);
            let mut tile_tissue = RgbaTexture::new(cell, cell);
            let mut tile_light = RgbaTexture::new(cell, cell);

            for tri in mesh.indices.as_chunks::<3>().0 {
                let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
                if i0 >= mesh.vertices.len()
                    || i1 >= mesh.vertices.len()
                    || i2 >= mesh.vertices.len()
                {
                    continue;
                }
                let verts = [&mesh.vertices[i0], &mesh.vertices[i1], &mesh.vertices[i2]];
                let proj: [(f32, f32, f32); 3] = std::array::from_fn(|k| {
                    let rel = (verts[k].position - center) / diameter;
                    let u = 0.5 + rel.dot(right);
                    let v = 0.5 + rel.dot(up);
                    let d = 0.5 + rel.dot(fwd); // [0..1], 0.5 = mid-plane, >0.5 = nearer camera
                    (u * cell as f32, (1.0 - v) * cell as f32, d)
                });

                let (x0, y0, d0) = proj[0];
                let (x1, y1, d1) = proj[1];
                let (x2, y2, d2) = proj[2];
                let edge = |ax: f32, ay: f32, bx: f32, by: f32, px: f32, py: f32| {
                    (px - ax) * (by - ay) - (py - ay) * (bx - ax)
                };
                let area = edge(x0, y0, x1, y1, x2, y2);
                if area.abs() < 1e-7 {
                    continue;
                }
                let min_x = x0.min(x1).min(x2).floor().max(0.0) as u32;
                let max_x = x0.max(x1).max(x2).ceil().min(cell as f32) as u32;
                let min_y = y0.min(y1).min(y2).floor().max(0.0) as u32;
                let max_y = y0.max(y1).max(y2).ceil().min(cell as f32) as u32;

                for py in min_y..max_y {
                    for px in min_x..max_x {
                        let cx = px as f32 + 0.5;
                        let cy = py as f32 + 0.5;
                        let w0 = edge(x1, y1, x2, y2, cx, cy);
                        let w1 = edge(x2, y2, x0, y0, cx, cy);
                        let w2 = edge(x0, y0, x1, y1, cx, cy);
                        let inside = (w0 >= 0.0 && w1 >= 0.0 && w2 >= 0.0)
                            || (w0 <= 0.0 && w1 <= 0.0 && w2 <= 0.0);
                        if !inside {
                            continue;
                        }
                        let inv_a = 1.0 / area;
                        let b0 = w0 * inv_a;
                        let b1 = w1 * inv_a;
                        let b2 = w2 * inv_a;
                        let d = b0 * d0 + b1 * d1 + b2 * d2;
                        let idx = (py * cell + px) as usize;
                        if d <= depth_buf[idx] {
                            continue;
                        }
                        depth_buf[idx] = d;
                        let n_world =
                            (verts[0].normal * b0 + verts[1].normal * b1 + verts[2].normal * b2)
                                .normalize_or_zero();
                        let h_shade = (0.72
                            + 0.28
                                * ((verts[0].uv.y * b0 + verts[1].uv.y * b1 + verts[2].uv.y * b2)
                                    .clamp(0.0, 1.0)))
                        .clamp(0.55, 1.0);
                        let col = (albedo_tint * h_shade).clamp(Vec3::ZERO, Vec3::ONE);
                        let depth_u8 = (d.clamp(0.0, 1.0) * 255.0).round() as u8;
                        let trans =
                            (col * Vec3::new(0.85, 1.10, 0.55)).clamp(Vec3::ZERO, Vec3::ONE);

                        tile_col.set(
                            px,
                            py,
                            [
                                (col.x * 255.0).round() as u8,
                                (col.y * 255.0).round() as u8,
                                (col.z * 255.0).round() as u8,
                                255,
                            ],
                        );
                        tile_tissue.set(
                            px,
                            py,
                            [
                                ((n_world.x * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8,
                                ((n_world.y * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8,
                                ((n_world.z * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8,
                                depth_u8,
                            ],
                        );
                        tile_light.set(
                            px,
                            py,
                            [
                                (trans.x * 255.0).round() as u8,
                                (trans.y * 255.0).round() as u8,
                                (trans.z * 255.0).round() as u8,
                                depth_u8,
                            ],
                        );
                    }
                }
            }

            // Dilate each tile independently BEFORE blitting into the atlas so adjacent views
            // can NEVER bleed across tile boundaries!
            let mask: Vec<u8> = tile_col
                .pixels
                .as_chunks::<4>()
                .0
                .iter()
                .map(|p| p[3])
                .collect();
            tile_col.dilate_rgb_from_mask(&mask, 6);
            tile_tissue.dilate_rgb_from_mask(&mask, 6);
            tile_light.dilate_rgb_from_mask(&mask, 6);

            let ox = az_i * cell;
            let oy = elev_i as u32 * cell;
            for py in 0..cell {
                for px in 0..cell {
                    color_atlas.set(ox + px, oy + py, tile_col.get(px, py));
                    tissue_atlas.set(ox + px, oy + py, tile_tissue.get(px, py));
                    light_atlas.set(ox + px, oy + py, tile_light.get(px, py));
                }
            }
        }
    }

    Some(MultiViewImpostorAtlas {
        cell_res: cell,
        center,
        diameter,
        color_atlas,
        tissue_atlas,
        light_atlas,
    })
}

#[cfg(test)]
mod multiview_tests {
    use super::*;

    #[test]
    fn multiview_8x2_impostor_bakes_all_16_depth_tiles_cleanly() {
        let mut mesh = Mesh::new();
        // Crossed 3D botanical clump (2 orthogonal tilted cards + top corolla disc).
        let quads = [
            [
                Vec3::new(-0.22, 0.0, 0.0),
                Vec3::new(0.22, 0.0, 0.0),
                Vec3::new(0.20, 0.52, 0.06),
                Vec3::new(-0.20, 0.52, 0.06),
            ],
            [
                Vec3::new(0.0, 0.0, -0.22),
                Vec3::new(0.0, 0.0, 0.22),
                Vec3::new(-0.06, 0.52, 0.20),
                Vec3::new(-0.06, 0.52, -0.20),
            ],
            [
                Vec3::new(-0.18, 0.48, -0.18),
                Vec3::new(0.18, 0.48, -0.18),
                Vec3::new(0.18, 0.48, 0.18),
                Vec3::new(-0.18, 0.48, 0.18),
            ],
        ];
        for q in quads {
            let base = mesh.vertices.len() as u32;
            let n = (q[1] - q[0]).cross(q[2] - q[0]).normalize_or_zero();
            for (k, p) in q.into_iter().enumerate() {
                mesh.vertices
                    .push(Vertex::new(p, n, Vec2::new((k & 1) as f32, (k / 2) as f32)));
            }
            mesh.indices
                .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
        let baked = bake_multiview_impostor(&mesh, Vec3::new(0.90, 0.88, 0.72), 32)
            .expect("wildflower multiview impostor should bake");
        assert_eq!(baked.color_atlas.width, 32 * 8);
        assert_eq!(baked.color_atlas.height, 32 * 2);
        assert_eq!(baked.tissue_atlas.width, 32 * 8);
        assert_eq!(baked.light_atlas.height, 32 * 2);
        assert!(baked.diameter > 0.1);
        assert!(baked.color_atlas.alpha_coverage() > 0.05);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{generation::generate_tree, textures::TextureSet};

    fn crown_species() -> Species {
        Species::from_toml(
            r#"
[species]
name = "Impostor Test"

[trunk]
height = 5.0
radius = 0.3
segments = 4

[branches.level1]
count = 4
length = 2.0
segments = 3

[leaves]
count = 200
min_level = 1
size = 0.2
distribution = "both"
geometry = "cross_billboard"

[textures]
resolution = 64
"#,
        )
        .unwrap()
    }

    #[test]
    fn impostor_bakes_quads_and_atlas() {
        let species = crown_species();
        let tree = generate_tree(&species, 7).unwrap();
        let textures = TextureSet::generate(&species);

        let imp = bake_impostor(&tree, &species, 0, &textures).expect("crown should bake");
        // Two quads, front+back → 8 triangles, one Impostor submesh.
        assert_eq!(imp.mesh.triangle_count(), 8);
        assert_eq!(imp.mesh.submeshes.len(), 1);
        assert_eq!(imp.mesh.submeshes[0].material, MaterialType::Impostor);
        // Atlas is 2:1 (front | side).
        assert_eq!(imp.atlas.width, imp.atlas.height * 2);
        // The bake should have real coverage, not an empty card.
        let coverage = imp.atlas.alpha_coverage();
        assert!(coverage > 0.02, "atlas coverage {coverage} too low");
        // UVs stay inside each view half.
        for v in &imp.mesh.vertices {
            assert!(v.uv.x >= 0.0 && v.uv.x <= 1.0);
            assert!(v.uv.y >= 0.0 && v.uv.y <= 1.0);
        }
    }

    #[test]
    fn empty_crown_returns_none() {
        let species = crown_species();
        let mut tree = Tree::new("Bare".to_string(), 1);
        tree.leaves.clear();
        let textures = TextureSet::generate(&species);
        // No stems above level 0, no leaves → no impostor.
        let mut trunk = crate::tree::Stem::new(0, 0);
        trunk.segments.push(crate::tree::Segment {
            start: Vec3::ZERO,
            end: Vec3::Y,
            start_radius: 0.1,
            end_radius: 0.05,
            direction: Vec3::Y,
        });
        tree.add_stem(trunk);
        assert!(bake_impostor(&tree, &species, 0, &textures).is_none());
    }
}
