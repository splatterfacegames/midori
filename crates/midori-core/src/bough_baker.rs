//! Deterministic 3D bough/sprig ortho-baker.
//!
//! A small woody shoot carrying curved, tilted, overlapping 3D leaves is
//! software-rasterized from front and back orthographic cameras into the
//! synchronized material maps used by hero foliage.

use crate::leaves::generate_leaf_outline;
use crate::math::create_basis;
use crate::rng::Rng;
use crate::species::{LeafShape, Species};
use crate::textures::{RgbaTexture, species_texture_seed};
use glam::{Vec2, Vec3};

/// Synchronized material maps produced by the 3D bough baker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoughAtlas {
    pub leaf_albedo: RgbaTexture,
    pub leaf_back_albedo: RgbaTexture,
    pub leaf_normal: RgbaTexture,
    pub leaf_roughness_transmission: RgbaTexture,
}

/// Bake configuration. `resolution` is clamped to the supported 16..=2048 range.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoughBakeConfig {
    pub resolution: u32,
    pub leaf_count: u32,
    pub seed: u64,
}

impl BoughBakeConfig {
    pub fn from_species(species: &Species) -> Self {
        let seed = species
            .textures
            .bough_seed
            .unwrap_or_else(|| species_texture_seed(species) ^ 0xB0A6_1EAF);
        Self {
            resolution: species.textures.bough_resolution.clamp(16, 2048),
            leaf_count: species.textures.bough_leaf_count.clamp(15, 48),
            seed,
        }
    }
}

impl Default for BoughBakeConfig {
    fn default() -> Self {
        Self {
            resolution: 1024,
            leaf_count: 24,
            seed: 0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct BakeMaterial {
    front: Vec3,
    back: Vec3,
    vein: Vec3,
    tip: Vec3,
    roughness: f32,
    thickness: f32,
    ao: f32,
    leaf: bool,
}

#[derive(Debug, Clone)]
struct SprayTwig {
    points: Vec<Vec3>,
    radii: Vec<f32>,
}

#[derive(Debug, Clone, Copy)]
struct BakeTriangle {
    positions: [Vec3; 3],
    normals: [Vec3; 3],
    uvs: [Vec2; 3],
    material: BakeMaterial,
}

#[derive(Debug)]
struct RasterPass {
    albedo: RgbaTexture,
    normal: RgbaTexture,
    packed: RgbaTexture,
    depth: Vec<f32>,
}

impl RasterPass {
    fn new(resolution: u32, front: bool) -> Self {
        let depth = if front {
            vec![f32::NEG_INFINITY; (resolution * resolution) as usize]
        } else {
            vec![f32::INFINITY; (resolution * resolution) as usize]
        };
        Self {
            albedo: RgbaTexture::new(resolution, resolution),
            normal: RgbaTexture::new(resolution, resolution),
            packed: RgbaTexture::new(resolution, resolution),
            depth,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Frame {
    origin: Vec3,
    x: Vec3,
    y: Vec3,
    z: Vec3,
}

impl Frame {
    fn point(self, p: Vec3) -> Vec3 {
        self.origin + self.x * p.x + self.y * p.y + self.z * p.z
    }

    fn normal(self, n: Vec3) -> Vec3 {
        (self.x * n.x + self.y * n.y + self.z * n.z).normalize_or_zero()
    }
}

/// Bake the species' configured bough atlas.
pub fn bake_bough_atlas(species: &Species) -> BoughAtlas {
    bake_bough_atlas_with_config(species, &BoughBakeConfig::from_species(species))
}

/// Bake a bough atlas with an explicit configuration.
pub fn bake_bough_atlas_with_config(species: &Species, config: &BoughBakeConfig) -> BoughAtlas {
    let resolution = config.resolution.clamp(16, 2048);
    let leaf_count = config.leaf_count.clamp(15, 48) as usize;
    let mut rng = Rng::from_seed(config.seed);
    let leaf_shape = species.textures.leaf_shape;
    let leaf_color = species.textures.leaf_color.unwrap_or([0.24, 0.44, 0.15]);
    let underside = species.textures.leaf_underside_color.unwrap_or([
        (leaf_color[0] * 0.72 + 0.12).min(1.0),
        (leaf_color[1] * 0.82 + 0.10).min(1.0),
        (leaf_color[2] * 0.70 + 0.08).min(1.0),
    ]);
    let wood_color = species.textures.bark_color.unwrap_or([0.34, 0.25, 0.16]);

    let mut triangles: Vec<BakeTriangle> = Vec::new();
    let wood = BakeMaterial {
        front: Vec3::from_array(wood_color),
        back: Vec3::from_array(wood_color) * 0.75,
        vein: Vec3::from_array(wood_color),
        tip: Vec3::from_array(wood_color),
        roughness: 0.82,
        thickness: 1.0,
        ao: 0.80,
        leaf: false,
    };
    let petiole = BakeMaterial {
        front: Vec3::from_array(wood_color) * 0.88 + Vec3::new(0.04, 0.06, 0.02),
        back: Vec3::from_array(wood_color) * 0.68,
        vein: Vec3::from_array(wood_color),
        tip: Vec3::from_array(wood_color),
        roughness: 0.74,
        thickness: 0.8,
        ao: 0.82,
        leaf: false,
    };
    let twigs = build_spray_twigs_for_shape(leaf_shape, &mut rng);
    for twig in &twigs {
        push_tube(&mut triangles, &twig.points, &twig.radii, 6, wood);
    }

    let outline = generate_leaf_outline(leaf_shape, outline_resolution(leaf_shape));
    for (twig_index, twig) in twigs.iter().enumerate() {
        let count = leaf_count / twigs.len() + usize::from(twig_index < leaf_count % twigs.len());
        if count == 0 {
            continue;
        }
        for k in 0..count {
            let t = if twig_index == 0 {
                // Start at the foot of the shoot so basal leaves hide the stem.
                0.03 + 0.94 * (k as f32 + 0.5) / count as f32
            } else {
                0.10 + 0.86 * (k as f32 + 0.5) / count as f32
            };
            let (node, tangent) = sample_twig(twig, t);
            let side = if (k + twig_index).is_multiple_of(2) {
                1.0
            } else {
                -1.0
            };
            let (right, _) = create_basis(tangent);
            let spread = if twig_index == 0 { 0.78 } else { 0.96 };
            let mut dir = if twig_index == 0 && k < 2 {
                // Basal pair sweeps out and down across the lower woody stem.
                (tangent * -0.20 + right * (side * 0.98) - Vec3::Y * 0.25
                    + Vec3::Z * rng.range(-0.10, 0.14))
                .normalize_or_zero()
            } else {
                (tangent * (0.48 + 0.10 * (1.0 - t))
                    + right * (side * spread)
                    + Vec3::Y * 0.20
                    + Vec3::Z * rng.range(-0.10, 0.14))
                .normalize_or_zero()
            };
            if dir.length_squared() < 1.0e-6 {
                dir = Vec3::Y;
            }
            let mut length = lerp(0.55, 0.42, t)
                * rng.variance_mul(0.14)
                * if twig_index == 0 { 0.88 } else { 1.0 };
            if leaf_shape == LeafShape::BigleafMaple {
                length *= 1.32;
            }
            let width = match leaf_shape {
                LeafShape::Willow | LeafShape::Needle | LeafShape::Sickle => length * 0.44,
                LeafShape::Maple | LeafShape::Palmate | LeafShape::Ginkgo => length * 0.94,
                LeafShape::CedarFrond => length * 0.62,
                LeafShape::BigleafMaple => length * 1.08,
                _ => length * 0.72,
            };
            let petiole_length = length * rng.range(0.12, 0.20);
            let leaf_base = node + dir * petiole_length;
            let petiole_mid = node + dir * (petiole_length * 0.5) + Vec3::Y * 0.004;
            push_tube(
                &mut triangles,
                &[node, petiole_mid, leaf_base],
                &[0.0014, 0.0010, 0.00055],
                5,
                petiole,
            );
            let tilt = side * rng.range(-0.35, 0.35);
            let frame = leaf_frame(leaf_base, dir, tilt);
            let (front_color, back_color, vein, tip) =
                leaf_palette(leaf_shape, leaf_color, underside, &mut rng);
            let material = BakeMaterial {
                front: front_color,
                back: back_color,
                vein,
                tip,
                roughness: rng.range(0.32, 0.52),
                thickness: rng.range(0.38, 0.78),
                ao: rng.range(0.78, 1.0),
                leaf: true,
            };
            match leaf_shape {
                LeafShape::Needle => {
                    push_needle_spray(&mut triangles, frame, length, material, &mut rng);
                }
                LeafShape::CedarFrond => {
                    push_cedar_frond(&mut triangles, frame, length, material, &mut rng);
                }
                _ => push_leaf(&mut triangles, &outline, frame, length, width, material),
            }
        }
    }
    fit_spray_to_atlas(&mut triangles);

    let mut front = RasterPass::new(resolution, true);
    let mut back = RasterPass::new(resolution, false);
    rasterize(&mut front, &triangles, true);
    rasterize(&mut back, &triangles, false);
    apply_micro_ao(&mut front);
    apply_micro_ao(&mut back);

    let mut leaf_albedo = front.albedo;
    let mut leaf_back_albedo = back.albedo;
    for i in 0..(resolution * resolution) as usize {
        let front_alpha = leaf_albedo.pixels[i * 4 + 3];
        let back_alpha = leaf_back_albedo.pixels[i * 4 + 3];
        if front_alpha > 0 {
            leaf_back_albedo.pixels[i * 4 + 3] = front_alpha;
            if back_alpha == 0 {
                let shade = 0.72;
                leaf_back_albedo.pixels[i * 4] = (leaf_albedo.pixels[i * 4] as f32 * shade) as u8;
                leaf_back_albedo.pixels[i * 4 + 1] =
                    (leaf_albedo.pixels[i * 4 + 1] as f32 * shade) as u8;
                leaf_back_albedo.pixels[i * 4 + 2] =
                    (leaf_albedo.pixels[i * 4 + 2] as f32 * shade) as u8;
            }
        } else {
            leaf_back_albedo.pixels[i * 4 + 3] = 0;
        }
    }
    // 6-pass frontier-BFS RGB dilation across ALL synchronized bough maps eliminates
    // dark albedo, normal, and roughness halos down through mip 3-4!
    let alpha_mask: Vec<u8> = leaf_albedo
        .pixels
        .as_chunks::<4>()
        .0
        .iter()
        .map(|px| px[3])
        .collect();
    leaf_albedo.dilate_rgb_from_mask(&alpha_mask, 6);
    leaf_back_albedo.dilate_rgb_from_mask(&alpha_mask, 6);
    front.normal.dilate_rgb_from_mask(&alpha_mask, 6);
    front.packed.dilate_rgb_from_mask(&alpha_mask, 6);

    BoughAtlas {
        leaf_albedo,
        leaf_back_albedo,
        leaf_normal: front.normal,
        leaf_roughness_transmission: front.packed,
    }
}

fn push_needle_spray(
    triangles: &mut Vec<BakeTriangle>,
    frame: Frame,
    length: f32,
    material: BakeMaterial,
    rng: &mut Rng,
) {
    // Slender woody Douglas-fir shoot axis carrying dense bottle-brush evergreen needles.
    let shoot_wood = BakeMaterial {
        front: Vec3::new(0.28, 0.18, 0.11),
        back: Vec3::new(0.22, 0.14, 0.08),
        vein: Vec3::new(0.28, 0.18, 0.11),
        tip: Vec3::new(0.36, 0.24, 0.13),
        roughness: 0.78,
        thickness: 0.9,
        ao: 0.80,
        leaf: false,
    };
    let axis_pts = [
        frame.point(Vec3::ZERO),
        frame.point(Vec3::new(0.0, length * 0.48, length * 0.012)),
        frame.point(Vec3::new(0.0, length * 0.96, 0.0)),
    ];
    push_tube(
        triangles,
        &axis_pts,
        &[0.0022, 0.0014, 0.0006],
        5,
        shoot_wood,
    );

    // Tapered blunt-tipped conifer needle silhouette (slender, never wide cactus triangles).
    let outline = vec![
        Vec2::new(0.0, -0.50),
        Vec2::new(0.14, -0.18),
        Vec2::new(0.12, 0.34),
        Vec2::new(0.0, 0.50),
        Vec2::new(-0.12, 0.34),
        Vec2::new(-0.14, -0.18),
    ];
    let pairs = 22;
    for pair in 0..pairs {
        let along = 0.03 + 0.94 * pair as f32 / (pairs - 1) as f32;
        for side in [-1.0_f32, 1.0] {
            let base = frame.point(Vec3::new(0.0, length * along * 0.94, 0.0));
            // Bottle-brush spiral phyllotaxis angled gently forward along the shoot.
            let azimuth = pair as f32 * 2.399_963_2
                + if side < 0.0 {
                    0.0
                } else {
                    std::f32::consts::PI
                };
            let radial = frame.x * (azimuth.cos() * 0.96) + frame.z * (azimuth.sin() * 0.58);
            let dir = (frame.y * (0.58 + along * 0.18) + radial * (0.82 - along * 0.16))
                .normalize_or_zero();
            let needle_len = length * rng.range(0.18, 0.27) * (1.0 - along * 0.28);
            let needle_frame = leaf_frame(base, dir, side * rng.range(-0.34, 0.34));
            let mut needle_material = material;
            let tip_t = (along * along * 0.72 + rng.range(0.0, 0.20)).clamp(0.0, 0.85);
            needle_material.front = material.front.lerp(material.tip, tip_t);
            needle_material.back = material.back.lerp(material.tip, tip_t * 0.65);
            push_leaf(
                triangles,
                &outline,
                needle_frame,
                needle_len,
                needle_len * 0.17,
                needle_material,
            );
        }
    }
    // Fresh spring-bud apical needle rosette capping the shoot tip.
    for k in 0..5 {
        let a = (k as f32 - 2.0) * 0.42;
        let dir = (frame.y * 0.92 + frame.x * a.sin() * 0.45 + frame.z * a.cos() * 0.20)
            .normalize_or_zero();
        let mut tip_mat = material;
        tip_mat.front = material.front.lerp(material.tip, 0.78);
        push_leaf(
            triangles,
            &outline,
            leaf_frame(frame.point(Vec3::new(0.0, length * 0.94, 0.0)), dir, 0.0),
            length * 0.15,
            length * 0.026,
            tip_mat,
        );
    }
}

fn push_cedar_frond(
    triangles: &mut Vec<BakeTriangle>,
    frame: Frame,
    length: f32,
    material: BakeMaterial,
    rng: &mut Rng,
) {
    // Authentic Thuja plicata (Western Red Cedar) glossy braided flat scale-leaf spray:
    // overlapping shingled scale-ribbons with genuine 3D Z-layering, deep shaded inner axils,
    // and luminous golden-emerald sunlit tips (zero disconnected dot-screen gaps!).
    let stem_mat = BakeMaterial {
        front: Vec3::new(0.24, 0.16, 0.08),
        back: Vec3::new(0.18, 0.12, 0.06),
        vein: Vec3::new(0.24, 0.16, 0.08),
        tip: Vec3::new(0.16, 0.28, 0.09),
        roughness: 0.70,
        thickness: 0.85,
        ao: 0.68,
        leaf: false,
    };
    let rachis = [
        frame.point(Vec3::new(0.0, 0.0, -length * 0.032)),
        frame.point(Vec3::new(0.0, length * 0.50, length * 0.052)),
        frame.point(Vec3::new(0.0, length * 0.98, length * 0.012)),
    ];
    push_tube(triangles, &rachis, &[0.0020, 0.0011, 0.0004], 5, stem_mat);

    // Slender braided cedar scale-leaflet chevron (feathery lacy silhouette — NEVER solid spade sheets!).
    let scale_outline = vec![
        Vec2::new(0.0, -0.50),
        Vec2::new(0.24, -0.15),
        Vec2::new(0.17, 0.25),
        Vec2::new(0.0, 0.50),
        Vec2::new(-0.17, 0.25),
        Vec2::new(-0.24, -0.15),
    ];

    // Deep cool-emerald interior shadow pigment for inner rachis axils & occluded back layers.
    let deep_shade = Vec3::new(
        material.front.x * 0.48,
        material.front.y * 0.56,
        material.front.z * 0.58,
    );

    let lateral_pairs = 8;
    for pair in 0..lateral_pairs {
        let along = 0.04 + 0.89 * pair as f32 / (lateral_pairs - 1) as f32;
        let env =
            (1.0 - along * 0.66).max(0.22) * (0.76 + 0.24 * (along * std::f32::consts::PI).sin());
        // Arched shingled Z layering: mid-upper branchlets bow forward over lower ones -> true 3D relief & AO!
        let arch_z = (along * std::f32::consts::PI).sin() * 0.044;
        let z_layer = (lerp(-0.028, 0.024, along) + arch_z) * length;
        for side in [-1.0_f32, 1.0] {
            let stagger = if side > 0.0 { 0.028 } else { 0.0 };
            let t_base = (along + stagger).min(0.95);
            let branch_base = frame.point(Vec3::new(0.0, length * t_base, z_layer));
            let branch_dir = (frame.y * (0.72 + along * 0.12)
                + frame.x * (side * (0.68 - along * 0.14))
                + frame.z * (0.08 - along * 0.12 + rng.range(-0.04, 0.04)))
            .normalize_or_zero();
            let branch_len = length * 0.34 * env * rng.range(0.90, 1.10);
            let branch_mid =
                branch_base + branch_dir * (branch_len * 0.50) + frame.z * (branch_len * 0.048);
            let branch_end = branch_base + branch_dir * branch_len - frame.z * (branch_len * 0.018);
            push_tube(
                triangles,
                &[branch_base, branch_mid, branch_end],
                &[0.0009, 0.0006, 0.00032],
                4,
                stem_mat,
            );

            // Feathery braided scale-leaflets with cohesive 3D arched lobe roll (survives LOD0 mipmaps!).
            let sub_steps = 6;
            let lobe_roll = side * (0.30 + 0.14 * (1.0 - along));
            let lat_frame = leaf_frame(branch_base, branch_dir, lobe_roll);
            for s in 0..sub_steps {
                let st = 0.06 + 0.90 * s as f32 / (sub_steps - 1) as f32;
                let sub_arch = (st * std::f32::consts::PI).sin() * 0.045;
                let sub_z = (lerp(-0.012, 0.010, st) + sub_arch) * branch_len;
                let sub_origin = branch_base + branch_dir * (branch_len * st) + lat_frame.z * sub_z;

                // Luminous radial & axial ambient-occlusion gradient: rich emerald axils -> warm sunlit tips.
                let radial_open = (along * 0.40 + st * 0.60).clamp(0.0, 1.0);
                let axil_ao = lerp(0.54, 1.0, radial_open.powf(0.75));

                for sub_side in [-1.0_f32, 1.0] {
                    // Cohesive shingled roof-tile pitch so overlapping scales sculpt directional raking light.
                    let sub_dir = (lat_frame.y * 0.76
                        + lat_frame.x * (sub_side * 0.62)
                        + lat_frame.z * (0.14 - st * 0.18))
                        .normalize_or_zero();
                    let pinna_len = branch_len * (0.45 - 0.18 * st) * rng.range(0.90, 1.10);
                    let mut pinna_mat = material;
                    let tip_mix =
                        (along * 0.36 + st * 0.54 + rng.range(-0.02, 0.10)).clamp(0.0, 0.90);
                    let sunlit = material.front.lerp(material.tip, tip_mix);
                    pinna_mat.front = deep_shade.lerp(sunlit, axil_ao);
                    pinna_mat.back =
                        deep_shade.lerp(material.back.lerp(material.tip, tip_mix * 0.5), axil_ao);
                    pinna_mat.ao = (material.ao * lerp(0.62, 1.0, radial_open)).clamp(0.50, 1.0);
                    // Waxy cedar cuticle roughness: slightly lower on outer sunlit scales, rougher inside.
                    pinna_mat.roughness = lerp(0.52, 0.34, radial_open);
                    let scale_roll = lobe_roll * 0.55 + sub_side * 0.24;
                    push_leaf(
                        triangles,
                        &scale_outline,
                        leaf_frame(sub_origin, sub_dir, scale_roll),
                        pinna_len,
                        pinna_len * 0.41,
                        pinna_mat,
                    );
                }
            }
            // Delicate tapering scale tip matching lateral scale width.
            let mut tip_mat = material;
            tip_mat.front = material
                .front
                .lerp(material.tip, (0.58 + along * 0.32).clamp(0.0, 0.90));
            tip_mat.roughness = 0.34;
            push_leaf(
                triangles,
                &scale_outline,
                leaf_frame(branch_end, branch_dir, lobe_roll * 0.4),
                branch_len * 0.17,
                branch_len * 0.068,
                tip_mat,
            );
        }
    }
    // Delicate tapering terminal scale spray at the main rachis apex.
    let mut apex_mat = material;
    apex_mat.front = material.front.lerp(material.tip, 0.78);
    push_leaf(
        triangles,
        &scale_outline,
        leaf_frame(
            frame.point(Vec3::new(0.0, length * 0.96, length * 0.010)),
            frame.y,
            0.0,
        ),
        length * 0.12,
        length * 0.055,
        apex_mat,
    );
}

fn main_spray_point(t: f32) -> Vec3 {
    let t = t.clamp(0.0, 1.0);
    Vec3::new(
        0.040 * (t * 2.8).sin() + 0.012 * (t * 11.0).sin(),
        -0.48 + 0.98 * t,
        0.030 * (t * std::f32::consts::PI).sin() - 0.012 * (t * 7.0).sin(),
    )
}

fn build_spray_twigs_for_shape(shape: LeafShape, rng: &mut Rng) -> Vec<SprayTwig> {
    if matches!(shape, LeafShape::Needle | LeafShape::CedarFrond) {
        // Feathered horizontal conifer bough fan: central shoot + 6 alternating spreading branchlets.
        let mut twigs = Vec::new();
        let main_samples = 18usize;
        let mut main_points = Vec::with_capacity(main_samples + 1);
        let mut main_radii = Vec::with_capacity(main_samples + 1);
        for i in 0..=main_samples {
            let t = i as f32 / main_samples as f32;
            main_points.push(Vec3::new(
                0.022 * (t * 2.5).sin(),
                -0.48 + 0.96 * t,
                0.024 * (t * std::f32::consts::PI).sin(),
            ));
            main_radii.push(lerp(0.0075, 0.0012, t));
        }
        twigs.push(SprayTwig {
            points: main_points,
            radii: main_radii,
        });

        let sub_count = 6usize;
        for i in 0..sub_count {
            let t0 = 0.14 + 0.68 * i as f32 / (sub_count - 1) as f32;
            let side = if i.is_multiple_of(2) { 1.0 } else { -1.0 };
            let base = Vec3::new(
                0.022 * (t0 * 2.5).sin(),
                -0.48 + 0.96 * t0,
                0.024 * (t0 * std::f32::consts::PI).sin(),
            );
            let angle = side * (0.72 + 0.22 * rng.next_f32()) * (1.08 - 0.34 * t0);
            let length = (0.76 - 0.34 * t0) * rng.variance_mul(0.10);
            let dir =
                Vec3::new(angle.sin(), angle.cos(), rng.range(-0.10, 0.14)).normalize_or_zero();
            let bend = Vec3::new(
                side * rng.range(0.02, 0.07),
                rng.range(-0.04, 0.04),
                rng.range(-0.04, 0.04),
            );
            let samples = 10usize;
            let mut points = Vec::with_capacity(samples + 1);
            let mut radii = Vec::with_capacity(samples + 1);
            for j in 0..=samples {
                let t = j as f32 / samples as f32;
                points.push(base + dir * (length * t) + bend * (t * t));
                radii.push(lerp(0.0032, 0.0006, t));
            }
            twigs.push(SprayTwig { points, radii });
        }
        return twigs;
    }
    build_spray_twigs(rng)
}

fn build_spray_twigs(rng: &mut Rng) -> Vec<SprayTwig> {
    let mut twigs = Vec::new();
    let main_samples = 18usize;
    let mut main_points = Vec::with_capacity(main_samples + 1);
    let mut main_radii = Vec::with_capacity(main_samples + 1);
    for i in 0..=main_samples {
        let t = i as f32 / main_samples as f32;
        main_points.push(main_spray_point(t));
        main_radii.push(lerp(0.0090, 0.0015, t));
    }
    twigs.push(SprayTwig {
        points: main_points,
        radii: main_radii,
    });

    let sub_count = 4 + rng.index(2);
    for i in 0..sub_count {
        let t0 = 0.20 + 0.64 * i as f32 / (sub_count - 1).max(1) as f32;
        let side = if i.is_multiple_of(2) { 1.0 } else { -1.0 };
        let base = main_spray_point(t0);
        let angle = side * (0.55 + 0.30 * rng.next_f32()) * (1.12 - 0.30 * t0);
        let length = (0.85 - 0.25 * t0) * rng.variance_mul(0.12);
        let dir = Vec3::new(angle.sin(), angle.cos(), rng.range(-0.16, 0.22)).normalize_or_zero();
        let bend = Vec3::new(
            side * rng.range(0.02, 0.10),
            rng.range(-0.02, 0.08),
            rng.range(-0.06, 0.06),
        );
        let samples = 10usize;
        let mut points = Vec::with_capacity(samples + 1);
        let mut radii = Vec::with_capacity(samples + 1);
        for j in 0..=samples {
            let t = j as f32 / samples as f32;
            points.push(
                base + dir * (length * t)
                    + bend * (t * t)
                    + Vec3::Y * (0.05 * length * (t - t * t)),
            );
            radii.push(lerp(0.0035, 0.0007, t));
        }
        twigs.push(SprayTwig { points, radii });
    }
    twigs
}

fn sample_twig(twig: &SprayTwig, t: f32) -> (Vec3, Vec3) {
    if twig.points.len() == 1 {
        return (twig.points[0], Vec3::Y);
    }
    let scaled = t.clamp(0.0, 1.0) * (twig.points.len() - 1) as f32;
    let index = (scaled.floor() as usize).min(twig.points.len() - 2);
    let frac = scaled - index as f32;
    let position = twig.points[index].lerp(twig.points[index + 1], frac);
    let before = twig.points[index.saturating_sub(1)];
    let after = twig.points[(index + 2).min(twig.points.len() - 1)];
    (position, (after - before).normalize_or_zero())
}

fn fit_spray_to_atlas(triangles: &mut [BakeTriangle]) {
    let mut lo = Vec2::splat(f32::MAX);
    let mut hi = Vec2::splat(f32::MIN);
    for triangle in triangles.iter() {
        for position in triangle.positions {
            lo = lo.min(position.truncate());
            hi = hi.max(position.truncate());
        }
    }
    let size = hi - lo;
    if size.x <= 1.0e-6 || size.y <= 1.0e-6 {
        return;
    }
    let scale = 0.84 / size.x.max(size.y);
    let center = (lo + hi) * 0.5;
    for triangle in triangles.iter_mut() {
        for position in &mut triangle.positions {
            position.x = (position.x - center.x) * scale;
            position.y = (position.y - center.y) * scale;
            position.z *= scale;
        }
    }
}

fn leaf_palette(
    shape: LeafShape,
    configured: [f32; 3],
    underside: [f32; 3],
    rng: &mut Rng,
) -> (Vec3, Vec3, Vec3, Vec3) {
    let cfg = Vec3::from_array(configured);
    let under = Vec3::from_array(underside);
    let jitter = rng.range(0.88, 1.10);
    let warm = rng.range(-0.16, 0.22);
    if matches!(shape, LeafShape::Maple | LeafShape::Palmate)
        && cfg.x > cfg.y * 1.5
        && cfg.x > cfg.z * 1.4
    {
        let palette = [
            Vec3::new(0.55, 0.015, 0.055),
            Vec3::new(0.82, 0.035, 0.025),
            Vec3::new(0.95, 0.16, 0.025),
            Vec3::new(0.95, 0.38, 0.045),
        ];
        let a = palette[rng.index(palette.len())];
        let b = palette[rng.index(palette.len())];
        let front = a.lerp(b, rng.range(0.15, 0.55)) * jitter;
        let back = under * rng.range(0.90, 1.08);
        return (
            front,
            back,
            Vec3::new(1.0, 0.55, 0.20),
            Vec3::new(1.0, 0.42, 0.08),
        );
    }
    if matches!(shape, LeafShape::OakLobed) {
        let olive = Vec3::new(0.26, 0.34, 0.055);
        let emerald = Vec3::new(0.055, 0.36, 0.11);
        let front = olive.lerp(emerald, rng.next_f32()).lerp(cfg, 0.35) * jitter;
        let back = under * rng.range(0.90, 1.08);
        return (
            front,
            back,
            Vec3::new(0.60, 0.62, 0.22),
            Vec3::new(0.55, 0.45, 0.10),
        );
    }
    if matches!(shape, LeafShape::Needle) {
        let front = cfg * jitter;
        let back = under * rng.range(0.92, 1.08);
        return (
            front,
            back,
            cfg.lerp(Vec3::new(0.44, 0.58, 0.28), 0.40),
            cfg.lerp(Vec3::new(0.42, 0.66, 0.20), 0.62),
        );
    }
    if matches!(shape, LeafShape::CedarFrond) {
        let front = cfg * jitter;
        let back = under * rng.range(0.90, 1.08);
        return (
            front,
            back,
            cfg.lerp(Vec3::new(0.56, 0.66, 0.22), 0.42),
            cfg.lerp(Vec3::new(0.62, 0.72, 0.20), 0.64),
        );
    }
    if matches!(shape, LeafShape::BigleafMaple) {
        let moss_green = Vec3::new(0.16, 0.38, 0.09);
        let sunlit_gold_green = Vec3::new(0.36, 0.50, 0.12);
        let front = moss_green
            .lerp(sunlit_gold_green, rng.next_f32())
            .lerp(cfg, 0.38)
            * jitter;
        let back = under * rng.range(0.90, 1.08);
        return (
            front,
            back,
            Vec3::new(0.68, 0.76, 0.28),
            Vec3::new(0.76, 0.80, 0.22),
        );
    }
    let front = Vec3::new(
        cfg.x * jitter + warm * 0.20,
        cfg.y * jitter + warm * 0.05,
        cfg.z * jitter - warm * 0.12,
    );
    let back = under * rng.range(0.88, 1.08);
    let vein = cfg.lerp(Vec3::new(0.65, 0.72, 0.32), 0.45);
    let tip = cfg.lerp(Vec3::new(0.55, 0.48, 0.16), 0.25);
    (front, back, vein, tip)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn outline_resolution(shape: LeafShape) -> u32 {
    match shape {
        LeafShape::Maple | LeafShape::Palmate | LeafShape::BigleafMaple => 96,
        LeafShape::OakLobed | LeafShape::Serrated | LeafShape::Ginkgo => 80,
        LeafShape::Needle | LeafShape::Willow => 32,
        _ => 56,
    }
}

fn leaf_frame(origin: Vec3, dir: Vec3, roll: f32) -> Frame {
    let y = dir.normalize_or_zero();
    let base_z = if y.z.abs() < 0.95 { Vec3::Z } else { Vec3::Y };
    let x = base_z.cross(y).normalize_or_zero();
    let z = x.cross(y).normalize_or_zero();
    let (s, c) = roll.sin_cos();
    let xr = x * c + z * s;
    let zr = z * c - x * s;
    Frame {
        origin,
        x: xr,
        y,
        z: zr,
    }
}

fn smooth_normals(positions: &[Vec3], indices: &[u32]) -> Vec<Vec3> {
    let mut normals = vec![Vec3::ZERO; positions.len()];
    for triangle in indices.as_chunks::<3>().0 {
        let a = positions[triangle[0] as usize];
        let b = positions[triangle[1] as usize];
        let c = positions[triangle[2] as usize];
        let face = (b - a).cross(c - a);
        for &index in triangle {
            normals[index as usize] += face;
        }
    }
    for normal in &mut normals {
        *normal = normal.normalize_or_zero();
    }
    normals
}

fn push_leaf(
    triangles: &mut Vec<BakeTriangle>,
    outline: &[Vec2],
    frame: Frame,
    length: f32,
    width: f32,
    material: BakeMaterial,
) {
    let mut local_positions = Vec::with_capacity(outline.len() + 1);
    let mut local_uvs = Vec::with_capacity(outline.len() + 1);
    local_positions.push(Vec3::new(0.0, length * 0.46, length * 0.035));
    local_uvs.push(Vec2::new(0.5, 0.46));
    for point in outline {
        let along = (point.y + 0.5).clamp(0.0, 1.0);
        let across = (point.x * 1.85).clamp(-1.0, 1.0);
        let cup = -0.11 * across * across - 0.055 * along * along;
        let ripple = 0.012 * (along * 18.0 + point.x * 7.0).sin() * across.abs();
        local_positions.push(Vec3::new(
            point.x * width,
            along * length,
            (cup + ripple) * length,
        ));
        local_uvs.push(Vec2::new(
            (point.x / 0.62 * 0.5 + 0.5).clamp(0.0, 1.0),
            (1.0 - along).clamp(0.0, 1.0),
        ));
    }
    let mut indices = Vec::with_capacity(outline.len() * 3);
    for i in 0..outline.len() {
        indices.extend_from_slice(&[0, 1 + i as u32, 1 + ((i + 1) % outline.len()) as u32]);
    }
    let normals = smooth_normals(&local_positions, &indices);
    for triangle in indices.as_chunks::<3>().0 {
        let mut positions = [Vec3::ZERO; 3];
        let mut world_normals = [Vec3::ZERO; 3];
        let mut uvs = [Vec2::ZERO; 3];
        for (slot, &index) in triangle.iter().enumerate() {
            let index = index as usize;
            positions[slot] = frame.point(local_positions[index]);
            world_normals[slot] = frame.normal(normals[index]);
            uvs[slot] = local_uvs[index];
        }
        triangles.push(BakeTriangle {
            positions,
            normals: world_normals,
            uvs,
            material,
        });
    }
}

fn push_tube(
    triangles: &mut Vec<BakeTriangle>,
    points: &[Vec3],
    radii: &[f32],
    sides: usize,
    material: BakeMaterial,
) {
    if points.len() < 2 {
        return;
    }
    let sides = sides.max(3);
    let mut frames = Vec::with_capacity(points.len());
    let mut previous_x = Vec3::X;
    for (i, point) in points.iter().enumerate() {
        let before = points[i.saturating_sub(1)];
        let after = points[(i + 1).min(points.len() - 1)];
        let tangent = (after - before).normalize_or_zero();
        let projected = previous_x - tangent * previous_x.dot(tangent);
        let x = if projected.length_squared() > 1.0e-6 {
            projected.normalize()
        } else {
            create_basis(tangent).0
        };
        let z = tangent.cross(x).normalize_or_zero();
        previous_x = x;
        frames.push((*point, x, z, tangent));
    }
    let mut positions = Vec::with_capacity(points.len() * sides);
    let mut uvs = Vec::with_capacity(points.len() * sides);
    for (i, (center, x, z, _)) in frames.iter().enumerate() {
        let v = i as f32 / (frames.len() - 1) as f32;
        for side in 0..sides {
            let angle = side as f32 / sides as f32 * std::f32::consts::TAU;
            let radial = *x * angle.cos() + *z * angle.sin();
            positions.push(*center + radial * radii[i]);
            uvs.push(Vec2::new(side as f32 / sides as f32, v));
        }
    }
    let mut indices = Vec::new();
    for ring in 0..frames.len() - 1 {
        for side in 0..sides {
            let next = (side + 1) % sides;
            let a = (ring * sides + side) as u32;
            let b = (ring * sides + next) as u32;
            let c = ((ring + 1) * sides + next) as u32;
            let d = ((ring + 1) * sides + side) as u32;
            indices.extend_from_slice(&[a, b, c, a, c, d]);
        }
    }
    let normals = smooth_normals(&positions, &indices);
    for triangle in indices.as_chunks::<3>().0 {
        let mut tri_positions = [Vec3::ZERO; 3];
        let mut tri_normals = [Vec3::ZERO; 3];
        let mut tri_uvs = [Vec2::ZERO; 3];
        for (slot, &index) in triangle.iter().enumerate() {
            let index = index as usize;
            tri_positions[slot] = positions[index];
            tri_normals[slot] = normals[index];
            tri_uvs[slot] = uvs[index];
        }
        triangles.push(BakeTriangle {
            positions: tri_positions,
            normals: tri_normals,
            uvs: tri_uvs,
            material,
        });
    }
}

fn edge(a: Vec2, b: Vec2, p: Vec2) -> f32 {
    (p.x - a.x) * (b.y - a.y) - (p.y - a.y) * (b.x - a.x)
}

fn rasterize(pass: &mut RasterPass, triangles: &[BakeTriangle], front_camera: bool) {
    let resolution = pass.albedo.width;
    let res = resolution as f32;
    for triangle in triangles {
        let projected = triangle
            .positions
            .map(|p| Vec2::new((p.x + 0.5) * res, (0.5 - p.y) * res));
        let area = edge(projected[0], projected[1], projected[2]);
        if area.abs() <= 1.0e-7 {
            continue;
        }
        let min_x = projected
            .iter()
            .map(|p| p.x)
            .fold(f32::INFINITY, f32::min)
            .floor()
            .max(0.0) as u32;
        let max_x = projected
            .iter()
            .map(|p| p.x)
            .fold(f32::NEG_INFINITY, f32::max)
            .ceil()
            .min(res - 1.0) as u32;
        let min_y = projected
            .iter()
            .map(|p| p.y)
            .fold(f32::INFINITY, f32::min)
            .floor()
            .max(0.0) as u32;
        let max_y = projected
            .iter()
            .map(|p| p.y)
            .fold(f32::NEG_INFINITY, f32::max)
            .ceil()
            .min(res - 1.0) as u32;
        if min_x > max_x || min_y > max_y {
            continue;
        }
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let w0 = edge(projected[1], projected[2], p) / area;
                let w1 = edge(projected[2], projected[0], p) / area;
                let w2 = edge(projected[0], projected[1], p) / area;
                if w0 < -1.0e-5 || w1 < -1.0e-5 || w2 < -1.0e-5 {
                    continue;
                }
                let depth = triangle.positions[0].z * w0
                    + triangle.positions[1].z * w1
                    + triangle.positions[2].z * w2;
                let index = (y * resolution + x) as usize;
                let visible = if front_camera {
                    depth > pass.depth[index]
                } else {
                    depth < pass.depth[index]
                };
                if !visible {
                    continue;
                }
                pass.depth[index] = depth;
                let normal = plus_z_normal(
                    (triangle.normals[0] * w0
                        + triangle.normals[1] * w1
                        + triangle.normals[2] * w2)
                        .normalize_or_zero(),
                );
                let uv = triangle.uvs[0] * w0 + triangle.uvs[1] * w1 + triangle.uvs[2] * w2;
                let material = triangle.material;
                let faces_camera = if front_camera {
                    normal.z >= 0.0
                } else {
                    normal.z <= 0.0
                };
                let base = if material.leaf {
                    if faces_camera {
                        material.front
                    } else {
                        material.back
                    }
                } else if front_camera {
                    material.front
                } else {
                    material.back
                };
                let along = (1.0 - uv.y).clamp(0.0, 1.0);
                let across = ((uv.x - 0.5) * 2.0).clamp(-1.0, 1.0);
                let edge_dark = (1.0 - across.abs() * 0.22).clamp(0.72, 1.0);
                let light = if material.leaf {
                    (0.84 + 0.16 * normal.z.abs()) * edge_dark
                } else {
                    0.78 + 0.22 * normal.z.abs()
                };
                let mut color = base * light;
                if material.leaf {
                    let midrib = (-across.abs() * 95.0).exp() * (0.60 + 0.40 * (1.0 - along));
                    let lateral = ((along * 11.0 - across.abs() * 4.5) * std::f32::consts::PI)
                        .sin()
                        .abs()
                        .powf(18.0)
                        * (1.0 - along * 0.55)
                        * (1.0 - across.abs()).clamp(0.0, 1.0);
                    let vein = (midrib * 0.42 + lateral * 0.18).clamp(0.0, 0.55);
                    let tip_blend =
                        (along.powi(3) * 0.28 + across.abs() * along * 0.10).clamp(0.0, 0.35);
                    color = color.lerp(material.tip * light, tip_blend);
                    color = color.lerp(material.vein * light, vein);
                }
                let color = color.clamp(Vec3::ZERO, Vec3::ONE);
                let offset = index * 4;
                pass.albedo.pixels[offset] = (color.x * 255.0).round() as u8;
                pass.albedo.pixels[offset + 1] = (color.y * 255.0).round() as u8;
                pass.albedo.pixels[offset + 2] = (color.z * 255.0).round() as u8;
                pass.albedo.pixels[offset + 3] = 255;
                let map_normal = if front_camera {
                    normal
                } else {
                    Vec3::new(-normal.x, normal.y, normal.z)
                };
                pass.normal.pixels[offset] = ((map_normal.x * 0.5 + 0.5) * 255.0).round() as u8;
                pass.normal.pixels[offset + 1] = ((map_normal.y * 0.5 + 0.5) * 255.0).round() as u8;
                pass.normal.pixels[offset + 2] = ((map_normal.z * 0.5 + 0.5) * 255.0).round() as u8;
                pass.normal.pixels[offset + 3] = 255;
                let edge_transmission = if material.leaf {
                    (1.0 - (uv.x - 0.5).abs() * 1.5).clamp(0.20, 1.0)
                } else {
                    0.0
                };
                let thickness = (material.thickness * edge_transmission).clamp(0.0, 1.0);
                pass.packed.pixels[offset] = (material.roughness.clamp(0.0, 1.0) * 255.0) as u8;
                pass.packed.pixels[offset + 1] = (thickness * 255.0) as u8;
                pass.packed.pixels[offset + 2] = (material.ao.clamp(0.0, 1.0) * 255.0) as u8;
                pass.packed.pixels[offset + 3] = 255;
            }
        }
    }
}

fn plus_z_normal(normal: Vec3) -> Vec3 {
    let mut n = if normal.length_squared() > 1.0e-10 {
        normal.normalize()
    } else {
        Vec3::Z
    };
    if n.z < 0.0 {
        n = -n;
    }
    const MIN_Z: f32 = 0.40;
    if n.z < MIN_Z {
        let max_xy = (1.0 - MIN_Z * MIN_Z).sqrt();
        let xy = Vec2::new(n.x, n.y);
        let length = xy.length();
        let xy = if length > max_xy && length > 1.0e-6 {
            xy * (max_xy / length)
        } else {
            xy
        };
        n = Vec3::new(xy.x, xy.y, MIN_Z);
    }
    n.normalize_or_zero()
}

fn apply_micro_ao(pass: &mut RasterPass) {
    let resolution = pass.albedo.width;
    if resolution < 3 {
        return;
    }
    let source = pass.packed.clone();
    let depth = pass.depth.clone();
    let res_i = resolution as i32;
    let r_fine = ((resolution as f32) / 220.0).round().max(1.0) as i32;
    let r_broad = ((resolution as f32) / 48.0).round().max(2.0) as i32;
    const DIRS: [(i32, i32); 8] = [
        (-1, 0),
        (1, 0),
        (0, -1),
        (0, 1),
        (-1, -1),
        (1, -1),
        (-1, 1),
        (1, 1),
    ];

    for y in 0..res_i {
        for x in 0..res_i {
            let index = (y as u32 * resolution + x as u32) as usize;
            if pass.albedo.pixels[index * 4 + 3] == 0 {
                continue;
            }
            let z = depth[index];
            let mut fine_occ = 0.0f32;
            let mut broad_occ = 0.0f32;
            for (dx, dy) in DIRS {
                let nx1 = (x + dx * r_fine).clamp(0, res_i - 1);
                let ny1 = (y + dy * r_fine).clamp(0, res_i - 1);
                let dz1 = depth[(ny1 as u32 * resolution + nx1 as u32) as usize] - z;
                if dz1.is_finite() && dz1 > 0.0 {
                    fine_occ += (dz1 * 24.0).clamp(0.0, 0.16);
                }
                let nx2 = (x + dx * r_broad).clamp(0, res_i - 1);
                let ny2 = (y + dy * r_broad).clamp(0, res_i - 1);
                let dz2 = depth[(ny2 as u32 * resolution + nx2 as u32) as usize] - z;
                if dz2.is_finite() && dz2 > 0.0 {
                    broad_occ += (dz2 * 14.0).clamp(0.0, 0.14);
                }
            }
            let raw_occ = (fine_occ * 0.58 + broad_occ * 0.42).clamp(0.0, 0.65);
            // Relight-safe micro-AO floor in packed.b (>= 0.62) plus subtle cool-shadow depth
            // sculpted into albedo so inner overlapping fronds/scales read with genuine 3D volume!
            let ao = (1.0 - raw_occ).clamp(0.62, 1.0);
            pass.packed.pixels[index * 4 + 2] =
                (source.pixels[index * 4 + 2] as f32 * ao).round() as u8;

            // Modulate occluded pixels gently toward cool deep shadow while leaving sunlit tips vibrant.
            let shade = (1.0 - raw_occ * 0.46).clamp(0.66, 1.0);
            let cool = 1.0 - shade;
            let px = &mut pass.albedo.pixels[index * 4..index * 4 + 4];
            px[0] = ((px[0] as f32) * shade * (1.0 - cool * 0.14))
                .round()
                .clamp(0.0, 255.0) as u8;
            px[1] = ((px[1] as f32) * shade).round().clamp(0.0, 255.0) as u8;
            px[2] = ((px[2] as f32) * (shade * (1.0 + cool * 0.16)).min(1.0))
                .round()
                .clamp(0.0, 255.0) as u8;

            // Multi-scale 3D depth-derivative + macro bough cushion normal enhancement:
            // adds cohesive meso frond ridges & overlapping-layer step bevels that survive LOD0 mipmaps!
            let sample_z = |sx: i32, sy: i32| -> f32 {
                let cx = sx.clamp(0, res_i - 1) as u32;
                let cy = sy.clamp(0, res_i - 1) as u32;
                let idx = (cy * resolution + cx) as usize;
                let sz = depth[idx];
                if sz.is_finite() { sz } else { z }
            };
            let dz_dx_fine = (sample_z(x + r_fine, y) - sample_z(x - r_fine, y)) * 18.0;
            let dz_dy_fine = (sample_z(x, y - r_fine) - sample_z(x, y + r_fine)) * 18.0;
            let dz_dx_broad = (sample_z(x + r_broad, y) - sample_z(x - r_broad, y)) * 9.0;
            let dz_dy_broad = (sample_z(x, y - r_broad) - sample_z(x, y + r_broad)) * 9.0;
            let gx = (dz_dx_fine * 0.45 + dz_dx_broad * 0.55).clamp(-0.75, 0.75);
            let gy = (dz_dy_fine * 0.45 + dz_dy_broad * 0.55).clamp(-0.75, 0.75);
            // Macro bough-fan cushion dome: center faces +Z, flanks roll outward, drooping tip curls smoothly.
            let ux = ((x as f32 + 0.5) / resolution as f32) * 2.0 - 1.0;
            let uy = 1.0 - ((y as f32 + 0.5) / resolution as f32) * 2.0;
            let dome = Vec3::new(ux * 0.34, uy * 0.24, 1.0).normalize_or_zero();
            let depth_n = Vec3::new(-gx, -gy, 1.0).normalize_or_zero();

            let n_off = index * 4;
            let tri_n = Vec3::new(
                pass.normal.pixels[n_off] as f32 / 127.5 - 1.0,
                pass.normal.pixels[n_off + 1] as f32 / 127.5 - 1.0,
                pass.normal.pixels[n_off + 2] as f32 / 127.5 - 1.0,
            )
            .normalize_or_zero();
            let blended = plus_z_normal(tri_n * 0.54 + depth_n * 0.30 + dome * 0.16);
            pass.normal.pixels[n_off] = ((blended.x * 0.5 + 0.5) * 255.0).round() as u8;
            pass.normal.pixels[n_off + 1] = ((blended.y * 0.5 + 0.5) * 255.0).round() as u8;
            pass.normal.pixels[n_off + 2] = ((blended.z * 0.5 + 0.5) * 255.0).round() as u8;
        }
    }
}

/// Encode bytes as base64 for compact glTF extras payloads.
pub fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_round_trip_shape() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
    }

    #[test]
    fn baker_is_deterministic() {
        let species = Species::from_toml(
            r#"
[species]
name = "Bough Test"
[trunk]
height = 4.0
[textures]
leaf_color = [0.3, 0.5, 0.2]
bough_baker = true
bough_resolution = 64
bough_leaf_count = 15
"#,
        )
        .unwrap();
        let a = bake_bough_atlas(&species);
        let b = bake_bough_atlas(&species);
        assert_eq!(a, b);
        assert_eq!(a.leaf_albedo.width, 64);
        assert!(a.leaf_albedo.alpha_coverage() > 0.0);
        let albedo_alpha: Vec<u8> = a
            .leaf_albedo
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .map(|pixel| pixel[3])
            .collect();
        let packed_alpha: Vec<u8> = a
            .leaf_roughness_transmission
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .map(|pixel| pixel[3])
            .collect();
        assert_eq!(albedo_alpha, packed_alpha);
        assert!(
            a.leaf_roughness_transmission
                .pixels
                .as_chunks::<4>()
                .0
                .iter()
                .any(|pixel| pixel[1] > 0)
        );
    }
}
