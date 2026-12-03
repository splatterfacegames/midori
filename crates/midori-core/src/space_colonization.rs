//! Deterministic biological space-colonization growth.
//!
//! An attractor cloud shaped by the species' crown is grown into from a curved
//! trunk skeleton. Tips extend toward nearby attractors with phototropic,
//! gravitropic, wind and gnarl responses; negative-space crown windows and a
//! spatial self-avoidance query keep limbs and intentional openings clean.
//! Radii are then propagated with a Leonardo/pipe model from terminal twigs
//! back to the trunk, and the skeleton is decomposed into bounded stems.

use crate::{
    constants::{MIN_RADIUS, TAU},
    generation::{GenerationBudget, GenerationError, GenerationEstimate},
    math::create_basis,
    rng::Rng,
    species::{CrownShape, CrownWindow, GrowthParams, Species},
    tree::{Segment, Stem, Tree},
};
use glam::Vec3;
use std::collections::HashMap;

const MAX_SEGMENTS_PER_STEM: usize = 6;
const MAX_TWIG_STEPS: usize = 3;
const ATTRACTOR_SEED: u64 = 0x9E37_79B9_7F4A_7C15;
const TWIG_SEED: u64 = 0xD1B5_4A32_D192_ED03;

#[derive(Debug, Clone)]
struct Node {
    position: Vec3,
    parent: Option<usize>,
    children: Vec<usize>,
    depth: u32,
}

#[derive(Debug, Clone, Copy)]
struct Attractor {
    position: Vec3,
    alive: bool,
}

#[derive(Debug, Clone, Copy)]
struct BranchTask {
    from: usize,
    to: usize,
    parent_stem: u32,
    parent_offset: f32,
    level: u8,
}

/// Conservative generation estimate for the space-colonization family.
pub(crate) fn estimate_space_colonization(species: &Species) -> GenerationEstimate {
    let growth = species.growth.clone().unwrap_or_default();
    let max_stems = estimate_node_bound(species, &growth) as u64;
    let organs = species
        .inflorescence
        .as_ref()
        .map(|inf| inf.count as u64)
        .unwrap_or(0)
        .saturating_add(
            species
                .secondary_inflorescence
                .as_ref()
                .map(|inf| inf.count as u64)
                .unwrap_or(0),
        );
    GenerationEstimate {
        max_stems,
        max_leaves: (species.leaves.count as u64).saturating_add(organs),
    }
}

fn growth_step_limit(species: &Species, growth: &GrowthParams) -> usize {
    let height = species.trunk.height.abs().max(1.0);
    let step = growth.step_length.abs().max(0.05);
    let wind_shift = growth.wind_strength.abs() * height * 0.16;
    let span = height * (1.0 + species.crown.width_ratio.abs().max(0.25))
        + growth.influence_radius.abs().max(0.1)
        + step
        + wind_shift;
    ((span / step).ceil() as usize).saturating_add(4).max(8)
}

fn estimate_node_bound(species: &Species, growth: &GrowthParams) -> usize {
    let attractors = growth.attractor_count as u64;
    let trunk_nodes = species.trunk.segments.max(1) as u64 + 1;
    let growth_nodes = attractors
        .saturating_mul(growth_step_limit(species, growth) as u64)
        .saturating_add(
            attractors
                .saturating_add(1)
                .saturating_mul(MAX_TWIG_STEPS as u64),
        );
    trunk_nodes
        .saturating_add(growth_nodes)
        .min(usize::MAX as u64) as usize
}

/// Generate a tree with the opt-in biological space-colonization family.
pub fn generate_space_colonization(
    species: &Species,
    seed: u64,
    budget: GenerationBudget,
) -> Result<Tree, GenerationError> {
    let growth = species.growth.clone().unwrap_or_default();
    let trunk = crate::generation::space_colonization_trunk(species, seed);

    let mut nodes = Vec::new();
    for (i, segment) in trunk.segments.iter().enumerate() {
        if i == 0 {
            nodes.push(Node {
                position: segment.start,
                parent: None,
                children: Vec::new(),
                depth: 0,
            });
        }
        let parent = nodes.len() - 1;
        let index = nodes.len();
        nodes.push(Node {
            position: segment.end,
            parent: Some(parent),
            children: Vec::new(),
            depth: 0,
        });
        nodes[parent].children.push(index);
    }
    let trunk_node_count = nodes.len();

    let mut attractors = scatter_attractors(species, &growth, &trunk, seed);
    let cell_size = growth.influence_radius.abs().max(0.1);
    let mut grid = SpatialGrid::new(cell_size);
    for (index, node) in nodes.iter().enumerate() {
        grid.insert(index, node.position);
    }

    let estimated_cap = estimate_node_bound(species, &growth);
    let budget_cap = (trunk_node_count as u64)
        .saturating_add((budget.max_stems as u64).saturating_mul(MAX_SEGMENTS_PER_STEM as u64))
        .saturating_add(1)
        .min(usize::MAX as u64) as usize;
    let node_cap = estimated_cap.min(budget_cap).max(trunk_node_count + 1);

    let max_steps = growth_step_limit(species, &growth);
    for _ in 0..max_steps {
        let mut nearest: Vec<Option<(usize, f32)>> = vec![None; attractors.len()];
        for (index, attractor) in attractors.iter_mut().enumerate() {
            if !attractor.alive {
                continue;
            }
            if let Some((node, distance)) =
                grid.nearest(attractor.position, growth.influence_radius, &nodes)
            {
                if distance <= growth.kill_radius {
                    attractor.alive = false;
                } else {
                    nearest[index] = Some((node, distance));
                }
            }
        }

        let mut influences: Vec<Vec<usize>> = vec![Vec::new(); nodes.len()];
        let mut any_influence = false;
        for (attractor_index, nearest_node) in nearest.into_iter().enumerate() {
            if let Some((node, _)) = nearest_node {
                influences[node].push(attractor_index);
                any_influence = true;
            }
        }
        if !any_influence {
            break;
        }

        let step = growth.step_length.abs().max(0.02);
        let avoid_radius = step * 0.30;
        let mut pending: Vec<(usize, Vec3, Vec<usize>)> = Vec::new();
        for (node_index, influenced) in influences.iter().enumerate() {
            if influenced.is_empty() {
                continue;
            }
            let position = nodes[node_index].position;
            let mut attraction = Vec3::ZERO;
            for &attractor_index in influenced {
                attraction += (attractors[attractor_index].position - position).normalize_or_zero();
            }
            if attraction.length_squared() < 1.0e-8 {
                kill_attractors(&mut attractors, influenced);
                continue;
            }
            let direction = growth_direction(&growth, attraction, nodes[node_index].depth, seed);
            let candidate = position + direction * step;

            if segment_hits_window(position, candidate, &growth.crown_windows)
                || grid.any_within_except(candidate, avoid_radius, node_index, &nodes)
            {
                kill_attractors(&mut attractors, influenced);
                continue;
            }
            pending.push((node_index, candidate, influenced.clone()));
        }

        if pending.is_empty() {
            break;
        }

        let mut accepted: Vec<(usize, Vec3, Vec<usize>)> = Vec::new();
        for (parent, candidate, influenced) in pending {
            if accepted.iter().any(|(_, other, _)| {
                other.distance_squared(candidate) < avoid_radius * avoid_radius
            }) {
                kill_attractors(&mut attractors, &influenced);
                continue;
            }
            accepted.push((parent, candidate, influenced));
        }

        if accepted.is_empty() {
            break;
        }
        if nodes.len() + accepted.len() > node_cap {
            return Err(GenerationError::BudgetExceeded {
                resource: "stems",
                limit: budget.max_stems as u64,
                actual: (budget.max_stems as u64).saturating_add(1),
            });
        }

        for (parent, candidate, _) in accepted {
            let depth = nodes[parent].depth + 1;
            let index = nodes.len();
            nodes.push(Node {
                position: candidate,
                parent: Some(parent),
                children: Vec::new(),
                depth,
            });
            nodes[parent].children.push(index);
            grid.insert(index, candidate);
        }
    }

    add_twigs(
        &mut nodes,
        &mut grid,
        &growth,
        seed,
        node_cap,
        budget.max_stems,
        trunk_node_count,
    )?;

    let radii = pipe_model_radii(species, &growth, &nodes);

    let mut tree = Tree::new(species.species.name.clone(), seed);
    tree.growth = Some(growth.clone());
    let mut trunk_stem = Stem::new(0, 0);
    for (i, segment) in trunk.segments.iter().enumerate() {
        trunk_stem.segments.push(Segment {
            start: segment.start,
            end: segment.end,
            start_radius: radii[i],
            end_radius: radii[i + 1],
            direction: segment.direction,
        });
    }
    tree.stems.push(trunk_stem);

    let mut bindings: Vec<Option<(u32, f32)>> = vec![None; nodes.len()];
    let trunk_span = trunk_node_count.saturating_sub(1).max(1) as f32;
    for (index, binding) in bindings.iter_mut().enumerate().take(trunk_node_count) {
        *binding = Some((0, index as f32 / trunk_span));
    }

    let mut stack: Vec<BranchTask> = Vec::new();
    for index in 0..trunk_node_count {
        for &child in &nodes[index].children {
            if child < trunk_node_count {
                continue;
            }
            stack.push(BranchTask {
                from: index,
                to: child,
                parent_stem: 0,
                parent_offset: bindings[index].map(|(_, t)| t).unwrap_or(0.0),
                level: 1,
            });
        }
    }
    stack.reverse();

    while let Some(task) = stack.pop() {
        let mut path = vec![task.from, task.to];
        let mut current = task.to;
        while nodes[current].children.len() == 1 {
            current = nodes[current].children[0];
            path.push(current);
        }
        let endpoint = current;

        let mut chunk_start = 0usize;
        let mut parent_stem = task.parent_stem;
        let mut parent_offset = task.parent_offset;
        let mut last_stem = parent_stem;

        while chunk_start < path.len() - 1 {
            let chunk_end = (chunk_start + MAX_SEGMENTS_PER_STEM).min(path.len() - 1);
            let chunk = &path[chunk_start..=chunk_end];
            let total_length: f32 = chunk
                .windows(2)
                .map(|pair| nodes[pair[1]].position.distance(nodes[pair[0]].position))
                .sum();
            let id = tree.stems.len() as u32;
            let mut stem = Stem::new(
                id,
                task.level.min(crate::constants::MAX_BRANCH_LEVELS as u8),
            );
            stem.parent_id = Some(parent_stem);
            stem.parent_offset = parent_offset;

            let mut accumulated = 0.0f32;
            for (local_index, pair) in chunk.windows(2).enumerate() {
                let start = nodes[pair[0]].position;
                let end = nodes[pair[1]].position;
                let segment_length = start.distance(end);
                let mut start_radius = radii[pair[0]];
                if chunk_start == 0 && local_index == 0 {
                    start_radius = radii[pair[1]];
                }
                stem.segments.push(Segment {
                    start,
                    end,
                    start_radius,
                    end_radius: radii[pair[1]],
                    direction: (end - start).normalize_or_zero(),
                });

                if bindings[pair[0]].is_none() {
                    let t = if total_length > 1.0e-6 {
                        (accumulated / total_length).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    bindings[pair[0]] = Some((id, t));
                }
                accumulated += segment_length;
                if bindings[pair[1]].is_none() {
                    let t = if total_length > 1.0e-6 {
                        (accumulated / total_length).clamp(0.0, 1.0)
                    } else {
                        1.0
                    };
                    bindings[pair[1]] = Some((id, t));
                }
            }

            tree.stems.push(stem);
            if let Some(parent) = tree.get_stem_mut(parent_stem) {
                parent.child_ids.push(id);
            }
            last_stem = id;
            if chunk_end == path.len() - 1 {
                break;
            }
            parent_stem = id;
            parent_offset = 1.0;
            chunk_start = chunk_end;
        }

        let (endpoint_stem, endpoint_offset) =
            bindings[endpoint].unwrap_or((last_stem, parent_offset));
        let next_level = task
            .level
            .saturating_add(1)
            .min(crate::constants::MAX_BRANCH_LEVELS as u8);
        let mut child_tasks = Vec::new();
        for &child in &nodes[endpoint].children {
            child_tasks.push(BranchTask {
                from: endpoint,
                to: child,
                parent_stem: endpoint_stem,
                parent_offset: endpoint_offset,
                level: next_level,
            });
        }
        for child_task in child_tasks.into_iter().rev() {
            stack.push(child_task);
        }
    }

    tree.update_bounds();
    crate::leaves::add_leaves_to_tree(&mut tree, species, seed);
    if !growth.crown_windows.is_empty() {
        tree.leaves.retain(|leaf| {
            !growth.crown_windows.iter().any(|window| {
                leaf.position
                    .distance_squared(Vec3::from_array(window.center))
                    < window.radius * window.radius
            })
        });
    }
    tree.organs = crate::organs::place_inflorescence(&tree, species, seed);
    budget.check_tree(&tree)?;

    Ok(tree)
}

fn growth_direction(growth: &GrowthParams, attraction: Vec3, depth: u32, seed: u64) -> Vec3 {
    let mut direction = attraction.normalize_or_zero();
    direction += Vec3::Y * growth.phototropism;
    let wind = Vec3::from_array(growth.wind_vector);
    if wind.length_squared() > 1.0e-8 {
        direction += wind.normalize() * (growth.wind_strength * 0.35);
    }
    direction -= Vec3::Y * (growth.gravitropism * 0.35);
    if growth.gnarl_amplitude > 0.0 && growth.gnarl_frequency > 0.0 {
        let (tangent, bitangent) = create_basis(direction.normalize_or_zero());
        let phase = depth as f32 * growth.gnarl_frequency + (seed as f32 * 0.000_137) % TAU;
        direction += (tangent * phase.sin() + bitangent * (phase * 0.73).cos())
            * (growth.gnarl_amplitude * 0.35);
    }
    direction.try_normalize().unwrap_or(Vec3::Y)
}

fn kill_attractors(attractors: &mut [Attractor], indices: &[usize]) {
    for &index in indices {
        attractors[index].alive = false;
    }
}

#[allow(clippy::too_many_arguments)]
fn add_twigs(
    nodes: &mut Vec<Node>,
    grid: &mut SpatialGrid,
    growth: &GrowthParams,
    seed: u64,
    node_cap: usize,
    max_stems: u32,
    trunk_node_count: usize,
) -> Result<(), GenerationError> {
    if growth.twig_density <= 0.0 {
        return Ok(());
    }
    let mut rng = Rng::from_seed(seed ^ TWIG_SEED);
    let terminal_nodes: Vec<usize> = nodes
        .iter()
        .enumerate()
        .filter(|(index, node)| {
            *index >= trunk_node_count && node.children.is_empty() && node.depth >= 2
        })
        .map(|(index, _)| index)
        .collect();
    let step = growth.step_length.abs().max(0.02);

    for terminal in terminal_nodes {
        if rng.next_f32() > growth.twig_density {
            continue;
        }
        let parent_direction = nodes[terminal]
            .parent
            .map(|parent| (nodes[terminal].position - nodes[parent].position).normalize_or_zero())
            .unwrap_or(Vec3::Y);
        let (tangent, bitangent) = create_basis(parent_direction);
        let mut direction = (parent_direction * 0.65
            + tangent * rng.range(-0.55, 0.55)
            + bitangent * rng.range(-0.55, 0.55)
            + Vec3::Y * (0.18 + growth.phototropism * 0.25))
            .normalize_or_zero();
        let twig_steps = 1 + rng.index(MAX_TWIG_STEPS);
        let mut parent = terminal;

        for twig_index in 0..twig_steps {
            let twig_step = step * if twig_index == 0 { 0.55 } else { 0.45 };
            let candidate = nodes[parent].position + direction * twig_step;
            if segment_hits_window(nodes[parent].position, candidate, &growth.crown_windows)
                || grid.any_within_except(candidate, twig_step * 0.25, parent, nodes)
            {
                break;
            }
            if nodes.len() + 1 > node_cap {
                return Err(GenerationError::BudgetExceeded {
                    resource: "stems",
                    limit: max_stems as u64,
                    actual: (max_stems as u64).saturating_add(1),
                });
            }
            let index = nodes.len();
            nodes.push(Node {
                position: candidate,
                parent: Some(parent),
                children: Vec::new(),
                depth: nodes[parent].depth + 1,
            });
            nodes[parent].children.push(index);
            grid.insert(index, candidate);
            parent = index;
            direction = (direction * 0.82
                + tangent * rng.range(-0.18, 0.18)
                + bitangent * rng.range(-0.18, 0.18)
                + Vec3::Y * 0.08)
                .normalize_or_zero();
        }
    }
    Ok(())
}

fn pipe_model_radii(species: &Species, growth: &GrowthParams, nodes: &[Node]) -> Vec<f32> {
    let mut terminal_counts = vec![0u32; nodes.len()];
    for index in (0..nodes.len()).rev() {
        terminal_counts[index] = if nodes[index].children.is_empty() {
            1
        } else {
            nodes[index]
                .children
                .iter()
                .map(|&child| terminal_counts[child])
                .sum::<u32>()
                .max(1)
        };
    }
    let total = terminal_counts.first().copied().unwrap_or(1).max(1) as f32;
    let exponent = growth.pipe_model_exponent.clamp(1.0, 4.0);
    terminal_counts
        .iter()
        .map(|&count| {
            (species.trunk.radius * (count as f32 / total).powf(1.0 / exponent)).max(MIN_RADIUS)
        })
        .collect()
}

fn scatter_attractors(
    species: &Species,
    growth: &GrowthParams,
    trunk: &Stem,
    seed: u64,
) -> Vec<Attractor> {
    let count = growth.attractor_count as usize;
    if count == 0 {
        return Vec::new();
    }
    let mut rng = Rng::from_seed(seed ^ ATTRACTOR_SEED);
    let crown = &species.crown;
    let height = species.trunk.height.abs().max(0.5);
    let width = crown.width_ratio.abs().max(0.25);
    let radius_x = height * 0.30 * width;
    let radius_y = height * 0.29;
    let radius_z = height * 0.26 * width;
    let mut wind = Vec3::new(growth.wind_vector[0], 0.0, growth.wind_vector[2]);
    if wind.length_squared() > 1.0e-8 {
        wind = wind.normalize();
    } else {
        wind = Vec3::ZERO;
    }
    let center =
        trunk.tip() + wind * (growth.wind_strength * height * 0.16) - Vec3::Y * (radius_y * 0.72);

    let mut attractors = Vec::with_capacity(count);
    let max_attempts = count.saturating_mul(200).max(1_000);
    for _ in 0..max_attempts {
        if attractors.len() >= count {
            break;
        }
        let local = Vec3::new(
            rng.range(-1.0, 1.0),
            rng.range(-1.0, 1.0),
            rng.range(-1.0, 1.0),
        );
        if local.length_squared() > 1.0 {
            continue;
        }
        let radial_limit = match crown.shape {
            CrownShape::Spherical | CrownShape::Hemispherical => 1.0,
            CrownShape::Conical => (1.0 - (local.y + 1.0) * 0.45).clamp(0.05, 1.0),
            CrownShape::Flame => (1.0 - local.y * local.y * 0.55).max(0.1),
            CrownShape::Columnar => 0.72,
        };
        if local.x * local.x + local.z * local.z > radial_limit * radial_limit {
            continue;
        }
        let position =
            center + Vec3::new(local.x * radius_x, local.y * radius_y, local.z * radius_z);
        if growth.crown_windows.iter().any(|window| {
            position.distance_squared(Vec3::from_array(window.center))
                < window.radius * window.radius
        }) {
            continue;
        }
        attractors.push(Attractor {
            position,
            alive: true,
        });
    }
    attractors
}

fn segment_hits_window(a: Vec3, b: Vec3, windows: &[CrownWindow]) -> bool {
    windows.iter().any(|window| {
        let center = Vec3::from_array(window.center);
        let radius = window.radius.max(0.0);
        point_segment_distance_squared(center, a, b) <= radius * radius
    })
}

fn point_segment_distance_squared(point: Vec3, a: Vec3, b: Vec3) -> f32 {
    let ab = b - a;
    let length_squared = ab.length_squared();
    if length_squared <= 1.0e-10 {
        return point.distance_squared(a);
    }
    let t = ((point - a).dot(ab) / length_squared).clamp(0.0, 1.0);
    point.distance_squared(a + ab * t)
}

struct SpatialGrid {
    cell_size: f32,
    cells: HashMap<(i32, i32, i32), Vec<usize>>,
}

impl SpatialGrid {
    fn new(cell_size: f32) -> Self {
        Self {
            cell_size: cell_size.max(0.05),
            cells: HashMap::new(),
        }
    }

    fn key(&self, point: Vec3) -> (i32, i32, i32) {
        (
            (point.x / self.cell_size).floor() as i32,
            (point.y / self.cell_size).floor() as i32,
            (point.z / self.cell_size).floor() as i32,
        )
    }

    fn insert(&mut self, index: usize, point: Vec3) {
        self.cells.entry(self.key(point)).or_default().push(index);
    }

    fn nearest(&self, point: Vec3, radius: f32, nodes: &[Node]) -> Option<(usize, f32)> {
        let radius = radius.max(0.0);
        let radius_squared = radius * radius;
        let base = self.key(point);
        let range = (radius / self.cell_size).ceil() as i32;
        let mut best: Option<(usize, f32)> = None;
        for z in -range..=range {
            for y in -range..=range {
                for x in -range..=range {
                    let key = (base.0 + x, base.1 + y, base.2 + z);
                    let Some(indices) = self.cells.get(&key) else {
                        continue;
                    };
                    for &index in indices {
                        let distance_squared = nodes[index].position.distance_squared(point);
                        if distance_squared > radius_squared {
                            continue;
                        }
                        let replace = match best {
                            None => true,
                            Some((best_index, best_distance)) => {
                                distance_squared < best_distance
                                    || (distance_squared == best_distance && index < best_index)
                            }
                        };
                        if replace {
                            best = Some((index, distance_squared));
                        }
                    }
                }
            }
        }
        best.map(|(index, distance)| (index, distance.sqrt()))
    }

    fn any_within_except(&self, point: Vec3, radius: f32, except: usize, nodes: &[Node]) -> bool {
        let radius_squared = radius * radius;
        let base = self.key(point);
        let range = (radius / self.cell_size).ceil() as i32;
        for z in -range..=range {
            for y in -range..=range {
                for x in -range..=range {
                    let key = (base.0 + x, base.1 + y, base.2 + z);
                    let Some(indices) = self.cells.get(&key) else {
                        continue;
                    };
                    for &index in indices {
                        if index != except
                            && nodes[index].position.distance_squared(point) < radius_squared
                        {
                            return true;
                        }
                    }
                }
            }
        }
        false
    }
}
