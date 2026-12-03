//! Species parameter definitions for procedural tree generation.
//!
//! This module provides Serde-deserializable structures for loading tree species
//! definitions from TOML files. Species files define all parameters needed to
//! generate a specific type of tree, including trunk, branches, crown, leaves,
//! textures, LOD configuration, and platform targeting.

use serde::{Deserialize, Serialize};

/// Complete species definition loaded from TOML.
///
/// A species defines all parameters needed to procedurally generate a specific
/// type of tree. This includes physical structure (trunk, branches, crown),
/// visual elements (leaves, textures), and optimization settings (LOD, platform).
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Species {
    /// Basic species identification
    pub species: SpeciesInfo,
    /// Generator family and family-specific routing metadata
    #[serde(default)]
    pub generator: GeneratorConfig,
    /// Optional biological space-colonization growth and organic bark/junction
    /// parameters (`[growth]`). Absent by default, preserving legacy output.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub growth: Option<GrowthParams>,
    /// Trunk geometry parameters
    pub trunk: TrunkParams,
    /// Branch parameters for each level
    #[serde(default)]
    pub branches: BranchLevels,
    /// Crown shape and density
    #[serde(default)]
    pub crown: CrownParams,
    /// Leaf rendering parameters
    #[serde(default)]
    pub leaves: LeafParams,
    /// Canopy shaping for foliage read from above/at a distance: clump
    /// normals, outward-facing cards, vertex tint and ambient occlusion.
    #[serde(default)]
    pub canopy: CanopyParams,
    /// AI texture generation prompts
    #[serde(default)]
    pub textures: TextureParams,
    /// Material placeholder names and notes.
    ///
    /// This is intentionally metadata only. Texture/PBR asset generation is a
    /// separate parked workflow.
    #[serde(default)]
    pub materials: MaterialPlaceholders,
    /// Optional editor control groups for mapping friendly UI controls to raw parameters.
    #[serde(default)]
    pub control_groups: Vec<ControlGroup>,
    /// Level of detail configuration
    #[serde(default)]
    pub lod: LodConfig,
    /// Target platform optimization
    #[serde(default)]
    pub platform: PlatformConfig,
    /// Optional sheared hedge and topiary hull parameters (`generator.family = "topiary"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub topiary: Option<TopiaryParams>,
    /// Optional ornamental floral planter/cushion/cascade parameters (`generator.family = "floral_shrub"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub floral: Option<FloralParams>,
    /// Optional climbing wall vine parameters (`generator.family = "climbing_vine"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vine: Option<VineParams>,
    /// Optional rosette parameters (`generator.family = "rosette"`): crowns of
    /// long blades on an optional trunk, dead-leaf skirt and flower spike.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rosette: Option<RosetteParams>,
    /// Optional inflorescence / fruit organs carried by a branching tree:
    /// flower spikes, nuts, crown-colouring flower clusters, berries.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inflorescence: Option<InflorescenceParams>,
    /// Optional second inflorescence / fruit layer (e.g. blossom + woody nuts
    /// together on marri). Enables the dedicated organ atlas/material.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secondary_inflorescence: Option<InflorescenceParams>,
    /// Optional pruning & epicormic regrowth operator (`[pruning]`):
    /// power-line lopping, pollard knuckles, crown lifting, post-fire shoots.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pruning: Option<PruningParams>,
    /// Named seasonal / condition overlays (`[states.<name>]`), deep-merged
    /// onto the document by [`Species::from_toml_with_state`].
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub states: std::collections::BTreeMap<String, toml::Value>,
}

/// Sheared hedge / topiary silhouette hull shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TopiaryShape {
    /// Straight rectangular clipped hedge (`Buxus` patio divider).
    #[default]
    Box,
    /// Curved arc hedge for café terrace corners (`bend_angle` degrees).
    BentBox,
    /// Sculpted globe / ball topiary.
    Sphere,
    /// Flat-topped drum / cylinder topiary.
    Cylinder,
    /// Tapered conical / pyramidal topiary.
    Cone,
}

/// Parametric sheared hedge and topiary controls (`[topiary]`).
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TopiaryParams {
    /// Target sheared silhouette shape.
    #[serde(default)]
    pub shape: TopiaryShape,
    /// Length along X (or arc length for `bent_box`) in meters.
    #[serde(default = "default_topiary_length")]
    pub length: f32,
    /// Depth/thickness along Z (or radial thickness) in meters.
    #[serde(default = "default_topiary_width")]
    pub width: f32,
    /// Total sheared height in meters.
    #[serde(default = "default_topiary_height")]
    pub height: f32,
    /// Corner and top-edge shear bevel radius in meters.
    #[serde(default = "default_topiary_bevel")]
    pub bevel: f32,
    /// Horizontal arc angle in degrees when `shape = "bent_box"`.
    #[serde(default = "default_topiary_bend_angle")]
    pub bend_angle: f32,
    /// Shear discipline (`0..=1`): higher keeps edges crisp; lower lets more new-growth sprigs break out.
    #[serde(default = "default_topiary_trim_tightness")]
    pub trim_tightness: f32,
    /// Clear basal woody stem collar height above `y = 0` in meters.
    #[serde(default = "default_topiary_skirt_clearance")]
    pub skirt_clearance: f32,
}

fn default_topiary_length() -> f32 {
    2.4
}
fn default_topiary_width() -> f32 {
    0.68
}
fn default_topiary_height() -> f32 {
    1.05
}
fn default_topiary_bevel() -> f32 {
    0.11
}
fn default_topiary_bend_angle() -> f32 {
    90.0
}
fn default_topiary_trim_tightness() -> f32 {
    0.80
}
fn default_topiary_skirt_clearance() -> f32 {
    0.06
}

impl Default for TopiaryParams {
    fn default() -> Self {
        Self {
            shape: TopiaryShape::default(),
            length: default_topiary_length(),
            width: default_topiary_width(),
            height: default_topiary_height(),
            bevel: default_topiary_bevel(),
            bend_angle: default_topiary_bend_angle(),
            trim_tightness: default_topiary_trim_tightness(),
            skirt_clearance: default_topiary_skirt_clearance(),
        }
    }
}

/// Growth habit for ornamental floral planters and window boxes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FloralHabit {
    /// Round domed floral cushion for café pots and beds.
    #[default]
    Mound,
    /// Elongated rectangular window-box / trough cushion.
    Trough,
    /// Mounded planter crown spilling long flowering vine streamers downward.
    Cascade,
}

/// Ornamental floral shrub and cascading window-box parameters (`[floral]`).
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct FloralParams {
    /// Planter arrangement habit.
    #[serde(default)]
    pub habit: FloralHabit,
    /// Planter length along X in meters.
    #[serde(default = "default_floral_length")]
    pub length: f32,
    /// Planter depth along Z in meters.
    #[serde(default = "default_floral_width")]
    pub width: f32,
    /// Cushion mound height above rim (`y = 0`) in meters.
    #[serde(default = "default_floral_height")]
    pub height: f32,
    /// Vertical drop of trailing vine streamers below `y = 0` when `habit = "cascade"`.
    #[serde(default = "default_floral_cascade_drop")]
    pub cascade_drop: f32,
    /// Share of outer clusters bearing multi-color blossoms vs pure green foliage (`0..=1`).
    #[serde(default = "default_floral_blossom_density")]
    pub blossom_density: f32,
}

fn default_floral_length() -> f32 {
    0.72
}
fn default_floral_width() -> f32 {
    0.72
}
fn default_floral_height() -> f32 {
    0.46
}
fn default_floral_cascade_drop() -> f32 {
    1.35
}
fn default_floral_blossom_density() -> f32 {
    0.68
}

impl Default for FloralParams {
    fn default() -> Self {
        Self {
            habit: FloralHabit::default(),
            length: default_floral_length(),
            width: default_floral_width(),
            height: default_floral_height(),
            cascade_drop: default_floral_cascade_drop(),
            blossom_density: default_floral_blossom_density(),
        }
    }
}

/// Wall-climbing woody vine parameters (`[vine]`).
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct VineParams {
    /// Horizontal wall spread along X in meters.
    #[serde(default = "default_vine_width")]
    pub width: f32,
    /// Vertical climb height along Y in meters.
    #[serde(default = "default_vine_height")]
    pub height: f32,
    /// Outward foliage projection along +Z from wall surface (`z = 0`) in meters.
    #[serde(default = "default_vine_depth")]
    pub depth: f32,
    /// Number of gnarled primary climbing stems rising from base.
    #[serde(default = "default_vine_main_vines")]
    pub main_vines: u32,
    /// Number of delicate pendant aerial tendrils draping off upper branches.
    #[serde(default = "default_vine_hanging_runners")]
    pub hanging_runners: u32,
}

fn default_vine_width() -> f32 {
    2.8
}
fn default_vine_height() -> f32 {
    4.2
}
fn default_vine_depth() -> f32 {
    0.46
}
fn default_vine_main_vines() -> u32 {
    5
}
fn default_vine_hanging_runners() -> u32 {
    8
}

impl Default for VineParams {
    fn default() -> Self {
        Self {
            width: default_vine_width(),
            height: default_vine_height(),
            depth: default_vine_depth(),
            main_vines: default_vine_main_vines(),
            hanging_runners: default_vine_hanging_runners(),
        }
    }
}

/// What is painted on a rosette blade ribbon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BladeCard {
    /// One strap leaf with a midrib (kangaroo paw, sedge straps).
    Single,
    /// Several fine needle leaves side by side, so a few hundred ribbons
    /// read as thousands of leaves (grass tree, rushes, spinifex).
    #[default]
    Tuft,
    /// A rachis with paired leaflets (cycad and feather-palm fronds).
    Pinnate,
    /// Palmate fan-palm blade: slender petiole opening into a pleated radiating fan
    /// (Mexican/cotton fan palm *Washingtonia robusta*).
    Fan,
}

/// Flower spike carried at the centre of a rosette crown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SpikeStyle {
    /// Bare scape topped by a long cylindrical flower spike (grass tree).
    #[default]
    Cylinder,
    /// Scape topped by a one-sided fan of tubular flowers (kangaroo paw).
    Raceme,
    /// Stout ovoid cone sitting in the crown (cycads).
    Cone,
    /// Loose airy branched plume/seed head on a slender arching stem (rushes, sedges, spinifex).
    Plume,
    /// Drooping branched fruit/flower panicle hanging below a palm crown.
    Panicle,
}

/// Flower spike parameters (`[rosette.spike]`).
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RosetteSpikeParams {
    /// Probability (`0..=1`) that a crown carries a spike; decided by the seed.
    #[serde(default = "default_spike_chance")]
    pub chance: f32,
    /// Spikes attempted per crown (each subject to `chance`).
    #[serde(default = "default_spike_count")]
    pub count: u32,
    /// Spike form.
    #[serde(default)]
    pub style: SpikeStyle,
    /// Bare stalk length below the flowering part, metres.
    #[serde(default = "default_spike_scape_length")]
    pub scape_length: f32,
    /// Bare stalk radius, metres.
    #[serde(default = "default_spike_scape_radius")]
    pub scape_radius: f32,
    /// Length of the flowering part (or of the cone), metres.
    #[serde(default = "default_spike_length")]
    pub length: f32,
    /// Radius of the flowering part (or of the cone), metres.
    #[serde(default = "default_spike_radius")]
    pub radius: f32,
    /// Maximum lean from the crown axis, degrees.
    #[serde(default = "default_spike_lean")]
    pub lean: f32,
    /// Flower / spike colour (sRGB 0-1).
    #[serde(default = "default_spike_color")]
    pub color: [f32; 3],
    /// Colour toward the spike tip or flower mouth (sRGB 0-1).
    #[serde(default = "default_spike_tip_color")]
    pub tip_color: [f32; 3],
    /// Scape colour (sRGB 0-1).
    #[serde(default = "default_spike_scape_color")]
    pub scape_color: [f32; 3],
    /// `raceme` only: number of tubular flowers at the top of the scape.
    #[serde(default)]
    pub flowers: u32,
    /// `raceme` only: flower length, metres.
    #[serde(default = "default_spike_flower_length")]
    pub flower_length: f32,
}

fn default_spike_chance() -> f32 {
    1.0
}
fn default_spike_count() -> u32 {
    1
}
fn default_spike_scape_length() -> f32 {
    0.9
}
fn default_spike_scape_radius() -> f32 {
    0.012
}
fn default_spike_length() -> f32 {
    1.2
}
fn default_spike_radius() -> f32 {
    0.025
}
fn default_spike_lean() -> f32 {
    8.0
}
fn default_spike_color() -> [f32; 3] {
    [0.36, 0.26, 0.16]
}
fn default_spike_tip_color() -> [f32; 3] {
    [0.80, 0.76, 0.58]
}
fn default_spike_scape_color() -> [f32; 3] {
    [0.30, 0.24, 0.16]
}
fn default_spike_flower_length() -> f32 {
    0.08
}

/// Rosette plant parameters (`[rosette]`, `generator.family = "rosette"`).
///
/// See `docs/botanical-generators.md`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RosetteParams {
    /// Number of crowns; more than one forks the trunk into that many arms.
    #[serde(default = "default_rosette_crowns")]
    pub crowns: u32,
    /// Fraction of trunk height where the arms leave (`crowns > 1`).
    #[serde(default = "default_rosette_fork_height")]
    pub fork_height: f32,
    /// Angle between an arm and the trunk axis, degrees.
    #[serde(default = "default_rosette_fork_angle")]
    pub fork_angle: f32,
    /// Live blades per crown.
    #[serde(default = "default_rosette_blades")]
    pub blades: u32,
    /// Blade length in metres.
    #[serde(default = "default_rosette_blade_length")]
    pub blade_length: f32,
    /// Random variance in blade length (`0..=1`).
    #[serde(default = "default_rosette_blade_length_variance")]
    pub blade_length_variance: f32,
    /// Ribbon width in metres.
    #[serde(default = "default_rosette_blade_width")]
    pub blade_width: f32,
    /// What is painted on each ribbon.
    #[serde(default)]
    pub blade_card: BladeCard,
    /// Angle from the crown axis of the youngest, central blades, degrees.
    #[serde(default = "default_rosette_spread_min")]
    pub spread_min: f32,
    /// Angle from the crown axis of the oldest, outer blades, degrees
    /// (above 90 they hang below the horizontal).
    #[serde(default = "default_rosette_spread_max")]
    pub spread_max: f32,
    /// Arching under gravity (`0` straight .. `1` strongly arching).
    #[serde(default = "default_rosette_droop")]
    pub droop: f32,
    /// Blade rigidity (`0` limp .. `1` rigid): less waver, and the value
    /// written as Pivot Painter stiffness.
    #[serde(default = "default_rosette_stiffness")]
    pub stiffness: f32,
    /// V fold along the midrib (`0` flat .. `1` deep).
    #[serde(default = "default_rosette_keel")]
    pub keel: f32,
    /// Blade colour at the base (sRGB 0-1); default derives from `textures.leaf_color`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color_base: Option<[f32; 3]>,
    /// Blade colour at the tip (sRGB 0-1); default derives from `textures.leaf_color`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color_tip: Option<[f32; 3]>,
    /// Fraction (`0..=1`) of the stem below each crown clothed in dead blades.
    #[serde(default)]
    pub skirt: f32,
    /// Dead skirt blades per crown.
    #[serde(default)]
    pub skirt_blades: u32,
    /// Dead blade colour (sRGB 0-1).
    #[serde(default = "default_rosette_skirt_color")]
    pub skirt_color: [f32; 3],
    /// Swollen trimmed leaf-base "pineapple" boss just below the crown (`0..=1.5`,
    /// 0 = off; ~0.45 for trimmed Canary Island date palms).
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub crown_boss: f32,
    /// Number of low creeping stolon/runner shoots radiating across the ground
    /// with secondary sub-tufts (0 = none; coastal spinifex).
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub runners: u32,
    /// Reach of each creeping runner in metres (`runners > 0`).
    #[serde(
        default = "default_runner_length",
        skip_serializing_if = "is_default_runner_length"
    )]
    pub runner_length: f32,
    /// Optional flower spike.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spike: Option<RosetteSpikeParams>,
}

fn is_zero_u32(v: &u32) -> bool {
    *v == 0
}
fn default_runner_length() -> f32 {
    1.2
}
fn is_default_runner_length(v: &f32) -> bool {
    *v == default_runner_length()
}

fn default_rosette_crowns() -> u32 {
    1
}
fn default_rosette_fork_height() -> f32 {
    0.55
}
fn default_rosette_fork_angle() -> f32 {
    32.0
}
fn default_rosette_blades() -> u32 {
    240
}
fn default_rosette_blade_length() -> f32 {
    1.0
}
fn default_rosette_blade_length_variance() -> f32 {
    0.15
}
fn default_rosette_blade_width() -> f32 {
    0.03
}
fn default_rosette_spread_min() -> f32 {
    5.0
}
fn default_rosette_spread_max() -> f32 {
    120.0
}
fn default_rosette_droop() -> f32 {
    0.35
}
fn default_rosette_stiffness() -> f32 {
    0.7
}
fn default_rosette_keel() -> f32 {
    0.2
}
fn default_rosette_skirt_color() -> [f32; 3] {
    [0.40, 0.31, 0.20]
}

impl Default for RosetteParams {
    fn default() -> Self {
        Self {
            crowns: default_rosette_crowns(),
            fork_height: default_rosette_fork_height(),
            fork_angle: default_rosette_fork_angle(),
            blades: default_rosette_blades(),
            blade_length: default_rosette_blade_length(),
            blade_length_variance: default_rosette_blade_length_variance(),
            blade_width: default_rosette_blade_width(),
            blade_card: BladeCard::default(),
            spread_min: default_rosette_spread_min(),
            spread_max: default_rosette_spread_max(),
            droop: default_rosette_droop(),
            stiffness: default_rosette_stiffness(),
            keel: default_rosette_keel(),
            color_base: None,
            color_tip: None,
            skirt: 0.0,
            skirt_blades: 0,
            skirt_color: default_rosette_skirt_color(),
            crown_boss: 0.0,
            runners: 0,
            runner_length: default_runner_length(),
            spike: None,
        }
    }
}

/// Kind of inflorescence / fruit organ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum InflorescenceKind {
    /// Capped cylinder painted with spiralled florets (banksia spikes and cones).
    #[default]
    Spike,
    /// Urn-shaped woody fruit (marri "honky nuts", large gumnuts).
    Nut,
    /// Crossed cards painted with a panicle of small flowers; used in the
    /// hundreds to colour a crown.
    Cluster,
    /// Crossed cards painted with hanging round fruit on fine stalks.
    Berries,
}

/// Where organs sit on a stem.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OrganPlacement {
    /// At the tip of terminal stems.
    #[default]
    Endpoint,
    /// Spread along stems.
    AlongBranch,
}

/// Which way an organ's axis points.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OrganOrientation {
    /// Erect, a little off vertical.
    #[default]
    Up,
    /// Continuing the direction of the stem it sits on.
    Branch,
    /// Hanging, a little off straight down.
    Hang,
}

/// Inflorescence / fruit parameters (`[inflorescence]`).
///
/// See `docs/botanical-generators.md`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct InflorescenceParams {
    /// Organ kind.
    #[serde(default)]
    pub kind: InflorescenceKind,
    /// Organs on the whole tree.
    #[serde(default = "default_inflorescence_count")]
    pub count: u32,
    /// Only stems at or beyond this branch level carry organs.
    #[serde(default = "default_min_level")]
    pub min_level: u32,
    /// Where organs sit on a stem.
    #[serde(default)]
    pub placement: OrganPlacement,
    /// Which way the organ axis points.
    #[serde(default)]
    pub orientation: OrganOrientation,
    /// Length in metres (spike/nut length; card size for clusters and berries).
    #[serde(default = "default_inflorescence_length")]
    pub length: f32,
    /// Diameter in metres (spike/nut); ignored by cards.
    #[serde(default = "default_inflorescence_width")]
    pub width: f32,
    /// Random variance in size (`0..=1`).
    #[serde(default)]
    pub size_variance: f32,
    /// Distance in metres from the attachment point to the organ's base,
    /// along the organ axis. Lifts terminal spikes clear of the leaf spray
    /// that surrounds the shoot tip.
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub offset: f32,
    /// Fresh colour (sRGB 0-1).
    #[serde(default = "default_inflorescence_color")]
    pub color: [f32; 3],
    /// Colour toward the tip / centre (sRGB 0-1); defaults to `color`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color_tip: Option<[f32; 3]>,
    /// Share (`0..=1`) of organs drawn as aged.
    #[serde(default)]
    pub aged_fraction: f32,
    /// Aged colour (sRGB 0-1): old cones, spent flowers, pods.
    #[serde(default = "default_inflorescence_aged_color")]
    pub aged_color: [f32; 3],
    /// When true, organs use their own dedicated `Organ` material & 2x2 organ
    /// atlas so leaf cards stay at full 100% texture resolution and organs get
    /// independent PBR roughness (e.g. glossy fruit/berries vs matte leaves).
    #[serde(default, skip_serializing_if = "is_false")]
    pub separate_material: bool,
    /// Material roughness when `separate_material = true` (0..=1, default 0.7).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roughness: Option<f32>,
}

fn is_false(v: &bool) -> bool {
    !*v
}

/// Pruning / urban-shaping operator mode (`[pruning]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PruningMode {
    /// No geometric cutting (only optional `epicormic_count` trunk sprouts).
    #[default]
    None,
    /// Flat-topped power-line lopping: truncates stems above `cut_height` into
    /// stubbed limb ends and bursts dense upright epicormic regrowth tufts.
    Lopped,
    /// Pollard pruning: shortens primary limbs back to `cut_height` with
    /// swollen clubbed pollard knuckles and radiating whippy annual shoots.
    Pollard,
    /// Crown lifting: raises/prunes lower limbs below `lift_height` so trunks,
    /// street sightlines, or fig buttresses stay cleanly exposed.
    CrownLift,
}

/// Pruning and epicormic regrowth parameters (`[pruning]`).
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PruningParams {
    /// Pruning mode.
    #[serde(default)]
    pub mode: PruningMode,
    /// Horizontal cut plane height in metres (`lopped` / `pollard`).
    #[serde(default = "default_pruning_cut_height")]
    pub cut_height: f32,
    /// Lower clearance height in metres (`crown_lift`).
    #[serde(default)]
    pub lift_height: f32,
    /// Number of regrowth shoots sprouting from each lopped/pollarded stub tip.
    #[serde(default = "default_regrowth_per_stub")]
    pub regrowth_per_stub: u32,
    /// Length of regrowth shoots in metres.
    #[serde(default = "default_regrowth_length")]
    pub regrowth_length: f32,
    /// Extra epicormic shoots sprouting directly along the trunk & major limbs
    /// (post-fire resprouting sleeves or heavy urban regrowth).
    #[serde(default)]
    pub epicormic_count: u32,
}

fn default_pruning_cut_height() -> f32 {
    5.5
}
fn default_regrowth_per_stub() -> u32 {
    4
}
fn default_regrowth_length() -> f32 {
    1.1
}

impl Default for PruningParams {
    fn default() -> Self {
        Self {
            mode: PruningMode::None,
            cut_height: default_pruning_cut_height(),
            lift_height: 0.0,
            regrowth_per_stub: default_regrowth_per_stub(),
            regrowth_length: default_regrowth_length(),
            epicormic_count: 0,
        }
    }
}

fn default_inflorescence_count() -> u32 {
    40
}
fn default_inflorescence_length() -> f32 {
    0.2
}
fn default_inflorescence_width() -> f32 {
    0.08
}
fn default_inflorescence_color() -> [f32; 3] {
    [0.86, 0.72, 0.20]
}
fn default_inflorescence_aged_color() -> [f32; 3] {
    [0.36, 0.31, 0.27]
}

impl Default for InflorescenceParams {
    fn default() -> Self {
        Self {
            kind: InflorescenceKind::default(),
            count: default_inflorescence_count(),
            min_level: default_min_level(),
            placement: OrganPlacement::default(),
            orientation: OrganOrientation::default(),
            length: default_inflorescence_length(),
            width: default_inflorescence_width(),
            size_variance: 0.0,
            offset: 0.0,
            color: default_inflorescence_color(),
            color_tip: None,
            aged_fraction: 0.0,
            aged_color: default_inflorescence_aged_color(),
            separate_material: false,
            roughness: None,
        }
    }
}

/// Basic species identification information.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SpeciesInfo {
    /// Common name of the tree species (e.g., "Oak")
    pub name: String,
    /// Scientific name (e.g., "Quercus robur")
    #[serde(default)]
    pub scientific: String,
    /// Latin/binomial name alias for workflows that prefer `latin`.
    #[serde(default)]
    pub latin: String,
    /// Broad biome label such as `temperate`, `desert`, or `tropical`.
    #[serde(default)]
    pub biome: String,
    /// Search/classification tags for editor filtering and future preset tooling.
    #[serde(default)]
    pub tags: Vec<String>,
}

/// Generator family selector.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GeneratorFamily {
    /// Current branch/trunk/leaf tree path.
    WeberPenn,
    /// Biological space-colonization growth with attractor-driven, self-avoiding
    /// limbs and pipe-model radius propagation (`[growth]`).
    SpaceColonization,
    /// Planned fork grammar path for rosette plants and other dichotomous forms.
    Dichotomous,
    /// Sheared hedges and sculpted topiary shrubs (`[topiary]`).
    Topiary,
    /// Ornamental floral planter cushions, troughs, and hanging cascades (`[floral]`).
    FloralShrub,
    /// Wall-clinging woody vines and trailing facade ivy (`[vine]`).
    ClimbingVine,
    /// Basal rosette/fan clumps of arching petioles with 3D paddle blades.
    TropicalClump,
    /// Crowns of long blades on an optional trunk, with dead-leaf skirt and
    /// flower spike: grass trees, cycads, strap-leaf clumps, feather palms (`[rosette]`).
    Rosette,
    /// Reserved for explicit cactus/ribbed-column implementations.
    Cactus,
    /// Reserved for pad/segment chain plants.
    PadChain,
    /// Explicit custom family marker for external tooling.
    Custom,
}

/// Generator routing metadata.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct GeneratorConfig {
    /// Family of generator used for this species.
    #[serde(default = "default_generator_family")]
    pub family: GeneratorFamily,
    /// Optional note explaining why this family was selected.
    #[serde(default)]
    pub notes: String,
}

/// A spherical negative-space carve volume inside the crown (`[[growth.crown_windows]]`).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
pub struct CrownWindow {
    /// World-space center of the window in meters.
    #[serde(default)]
    pub center: [f32; 3],
    /// Radius of the carve sphere in meters.
    #[serde(default = "default_crown_window_radius")]
    pub radius: f32,
}

impl Default for CrownWindow {
    fn default() -> Self {
        Self {
            center: [0.0; 3],
            radius: default_crown_window_radius(),
        }
    }
}

fn default_crown_window_radius() -> f32 {
    0.8
}

/// Opt-in biological growth parameters for `generator.family = "space_colonization"`
/// plus organic bark/junction controls shared with the mesh builder.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct GrowthParams {
    /// Number of attractor points scattered through the crown volume.
    #[serde(default = "default_growth_attractor_count")]
    pub attractor_count: u32,
    /// Distance within which an attractor can pull a growing tip.
    #[serde(default = "default_growth_influence_radius")]
    pub influence_radius: f32,
    /// Distance at which an attractor is consumed by a branch tip.
    #[serde(default = "default_growth_kill_radius")]
    pub kill_radius: f32,
    /// Length of each space-colonization growth step in meters.
    #[serde(default = "default_growth_step_length")]
    pub step_length: f32,
    /// Upward phototropic response blended into each growth direction (`0..=1`).
    #[serde(default = "default_growth_phototropism")]
    pub phototropism: f32,
    /// Directional wind vector sculpting growth and crown placement.
    #[serde(default)]
    pub wind_vector: [f32; 3],
    /// Strength of the directional wind response.
    #[serde(default)]
    pub wind_strength: f32,
    /// Gravitropic response (`-1..=1`): positive droops, negative lifts.
    #[serde(default = "default_growth_gravitropism")]
    pub gravitropism: f32,
    /// Spherical negative-space windows carved out of the crown.
    #[serde(default)]
    pub crown_windows: Vec<CrownWindow>,
    /// Exponent of the Leonardo/pipe-model radius propagation.
    #[serde(default = "default_growth_pipe_model_exponent")]
    pub pipe_model_exponent: f32,
    /// Frequency of the gnarl wiggle along growing limbs.
    #[serde(default)]
    pub gnarl_frequency: f32,
    /// Amplitude of the gnarl wiggle along growing limbs.
    #[serde(default)]
    pub gnarl_amplitude: f32,
    /// Probability of extending terminal branches into fine outer twigs (`0..=1`).
    #[serde(default = "default_growth_twig_density")]
    pub twig_density: f32,
    /// Number of sculptural root buttresses on the trunk base.
    #[serde(default = "default_growth_root_buttress_count")]
    pub root_buttress_count: u32,
    /// Radial flare multiplier for the root buttress skirt.
    #[serde(default = "default_growth_root_buttress_flare")]
    pub root_buttress_flare: f32,
    /// Height in meters of the root buttress flare (`0` = legacy proportion).
    #[serde(default)]
    pub root_buttress_height: f32,
    /// Smooth branch-collar swelling factor at fork bases.
    #[serde(default = "default_growth_branch_collar_swell")]
    pub branch_collar_swell: f32,
}

impl Default for GrowthParams {
    fn default() -> Self {
        Self {
            attractor_count: default_growth_attractor_count(),
            influence_radius: default_growth_influence_radius(),
            kill_radius: default_growth_kill_radius(),
            step_length: default_growth_step_length(),
            phototropism: default_growth_phototropism(),
            wind_vector: [0.0; 3],
            wind_strength: 0.0,
            gravitropism: default_growth_gravitropism(),
            crown_windows: Vec::new(),
            pipe_model_exponent: default_growth_pipe_model_exponent(),
            gnarl_frequency: 0.0,
            gnarl_amplitude: 0.0,
            twig_density: default_growth_twig_density(),
            root_buttress_count: default_growth_root_buttress_count(),
            root_buttress_flare: default_growth_root_buttress_flare(),
            root_buttress_height: 0.0,
            branch_collar_swell: default_growth_branch_collar_swell(),
        }
    }
}

fn default_growth_attractor_count() -> u32 {
    600
}
fn default_growth_influence_radius() -> f32 {
    3.0
}
fn default_growth_kill_radius() -> f32 {
    0.45
}
fn default_growth_step_length() -> f32 {
    0.35
}
fn default_growth_phototropism() -> f32 {
    0.35
}
fn default_growth_gravitropism() -> f32 {
    0.08
}
fn default_growth_pipe_model_exponent() -> f32 {
    2.0
}
fn default_growth_twig_density() -> f32 {
    0.5
}
fn default_growth_root_buttress_count() -> u32 {
    5
}
fn default_growth_root_buttress_flare() -> f32 {
    1.45
}
fn default_growth_branch_collar_swell() -> f32 {
    1.35
}

/// Placeholder material identifiers.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct MaterialPlaceholders {
    /// Bark/stem material placeholder name.
    #[serde(default)]
    pub bark: String,
    /// Leaf/foliage material placeholder name.
    #[serde(default)]
    pub foliage: String,
    /// Human notes for future material work. No texture/PBR pipeline behavior.
    #[serde(default)]
    pub notes: String,
}

/// Editor control group metadata.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct ControlGroup {
    /// Stable group key.
    #[serde(default)]
    pub key: String,
    /// User-facing group label.
    #[serde(default)]
    pub label: String,
    /// Controls in this group.
    #[serde(default)]
    pub controls: Vec<ControlSpec>,
}

/// Editor control metadata mapping a friendly control to a raw parameter path.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct ControlSpec {
    /// Stable control key.
    #[serde(default)]
    pub key: String,
    /// User-facing label.
    #[serde(default)]
    pub label: String,
    /// Dotted path to the underlying species parameter.
    #[serde(default)]
    pub parameter: String,
    /// Minimum numeric value when applicable.
    #[serde(default)]
    pub min: Option<f32>,
    /// Maximum numeric value when applicable.
    #[serde(default)]
    pub max: Option<f32>,
    /// Step size when applicable.
    #[serde(default)]
    pub step: Option<f32>,
}

/// Trunk geometry parameters.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TrunkParams {
    /// Base height of the trunk in meters
    #[serde(default = "default_trunk_height")]
    pub height: f32,
    /// Random variance in height (0.0 - 1.0)
    #[serde(default)]
    pub height_variance: f32,
    /// Base radius of the trunk at ground level in meters
    #[serde(default = "default_trunk_radius")]
    pub radius: f32,
    /// Taper factor (0.0 = cylinder, 1.0 = cone)
    #[serde(default = "default_taper")]
    pub taper: f32,
    /// Profile used to apply taper along trunk height.
    #[serde(default = "default_trunk_taper_profile")]
    pub taper_profile: TaperProfile,
    /// Curvature of the trunk in degrees
    #[serde(default)]
    pub curve: f32,
    /// Random variance in curvature
    #[serde(default)]
    pub curve_variance: f32,
    /// Back-curve amount (S-curve effect)
    #[serde(default)]
    pub curve_back: f32,
    /// Number of segments along trunk height
    #[serde(default = "default_segments")]
    pub segments: u32,
    /// Height in metres of fire-blackened bark from the ground (0 = none).
    /// A vertex-colour layer: needs `canopy.vertex_color = "tint_ao"`.
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub char_height: f32,
    /// Strength of the root-buttress flare and flutes at the trunk base and of
    /// exposed surface roots: 1 = the built-in look, 0 = a plain column
    /// (palms, grass trees), up to 3 = heavy buttresses (figs, tingle).
    #[serde(
        default = "default_trunk_buttress",
        skip_serializing_if = "is_default_trunk_buttress"
    )]
    pub buttress: f32,
    /// How black the charred base is (`0..=1`).
    #[serde(
        default = "default_char_strength",
        skip_serializing_if = "is_default_char_strength"
    )]
    pub char_strength: f32,
    /// Number of trunks rising from a shared basal lignotuber / rootstock
    /// (`1` = default single trunk; `2..=12` = multi-stem / mallee habit).
    #[serde(
        default = "default_trunk_stems",
        skip_serializing_if = "is_default_trunk_stems"
    )]
    pub stems: u32,
    /// Basal outward splay angle in degrees for multi-stem trunks (`stems > 1`).
    #[serde(
        default = "default_stem_spread",
        skip_serializing_if = "is_default_stem_spread"
    )]
    pub stem_spread: f32,
    /// Radial lignotuber offset in metres for multi-stem bases (`stems > 1`).
    #[serde(
        default = "default_stem_offset",
        skip_serializing_if = "is_default_stem_offset"
    )]
    pub stem_offset: f32,
    /// Height variation (`0..=0.7`) across co-dominant stems (`stems > 1`).
    #[serde(
        default = "default_stem_height_variation",
        skip_serializing_if = "is_default_stem_height_variation"
    )]
    pub stem_height_variation: f32,
    /// Explicit height in metres of trunk root-buttress flutes (`0` = default 18% of trunk height).
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub buttress_height: f32,
    /// Extended radial reach in metres of sinuous exposed surface roots (`0` = built-in reach).
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub surface_root_reach: f32,
    /// Number of hanging aerial curtain roots descending from spreading primary limbs (`0` = none).
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub aerial_roots: u32,
    /// Height in metres of a basal fire-hollow cavern carved into the trunk (`0` = none; red tingle).
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub hollow_height: f32,
    /// Angular opening width in radians of the basal fire-hollow (`0.3..=2.2`, default `1.15`).
    #[serde(
        default = "default_hollow_width",
        skip_serializing_if = "is_default_hollow_width"
    )]
    pub hollow_width: f32,
}

fn default_trunk_stems() -> u32 {
    1
}
fn is_default_trunk_stems(v: &u32) -> bool {
    *v == default_trunk_stems()
}
fn default_stem_spread() -> f32 {
    20.0
}
fn is_default_stem_spread(v: &f32) -> bool {
    *v == default_stem_spread()
}
fn default_stem_offset() -> f32 {
    0.16
}
fn is_default_stem_offset(v: &f32) -> bool {
    *v == default_stem_offset()
}
fn default_stem_height_variation() -> f32 {
    0.25
}
fn is_default_stem_height_variation(v: &f32) -> bool {
    *v == default_stem_height_variation()
}
fn default_hollow_width() -> f32 {
    1.15
}
fn is_default_hollow_width(v: &f32) -> bool {
    *v == default_hollow_width()
}

fn is_zero_f32(v: &f32) -> bool {
    *v == 0.0
}
fn default_trunk_buttress() -> f32 {
    1.0
}
fn is_default_trunk_buttress(v: &f32) -> bool {
    *v == default_trunk_buttress()
}
fn default_char_strength() -> f32 {
    0.85
}
fn is_default_char_strength(v: &f32) -> bool {
    *v == default_char_strength()
}

/// Container for branch parameters at different levels.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct BranchLevels {
    /// Primary branches off the trunk
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level1: Option<BranchParams>,
    /// Secondary branches
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level2: Option<BranchParams>,
    /// Tertiary branches (twigs)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level3: Option<BranchParams>,
    /// Quaternary fine twigs for tall trees (>25 m; opt-in)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level4: Option<BranchParams>,
}

/// Branch geometry and distribution parameters.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct BranchParams {
    /// Number of branches at this level
    #[serde(default = "default_branch_count")]
    pub count: u32,
    /// Random variance in branch count
    #[serde(default)]
    pub count_variance: u32,
    /// Length of branches in meters
    #[serde(default = "default_branch_length")]
    pub length: f32,
    /// Random variance in length (0.0 - 1.0)
    #[serde(default)]
    pub length_variance: f32,
    /// Ratio of branch radius to parent radius
    #[serde(default = "default_radius_ratio")]
    pub radius_ratio: f32,
    /// Child radius model: direct ratio or pipe-model sibling split.
    #[serde(default)]
    pub radius_model: BranchRadiusModel,
    /// Exponent used by pipe-model radius splitting.
    #[serde(default = "default_pipe_exponent")]
    pub pipe_exponent: f32,
    /// Branch taper factor (0.0 = cylinder, 1.0 = taper to minimum radius)
    #[serde(default = "default_branch_taper")]
    pub taper: f32,
    /// Profile used to apply taper along branch length.
    #[serde(default = "default_branch_taper_profile")]
    pub taper_profile: TaperProfile,
    /// Angle from parent branch in degrees
    #[serde(default = "default_branch_angle")]
    pub angle: f32,
    /// Random variance in angle
    #[serde(default)]
    pub angle_variance: f32,
    /// Rotation around parent (golden angle = 137.5)
    #[serde(default = "default_rotation")]
    pub rotation: f32,
    /// Gravity influence (-1.0 to 1.0, negative = droop)
    #[serde(default)]
    pub gravity: f32,
    /// Curvature of the branch in degrees
    #[serde(default)]
    pub curve: f32,
    /// Random variance in curvature
    #[serde(default)]
    pub curve_variance: f32,
    /// Number of segments along branch length
    #[serde(default = "default_branch_segments")]
    pub segments: u32,
    /// Upward tip sweep in degrees over the outer 40% of the branch (0 = off;
    /// Norfolk Island pine upturned cord-like tips).
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub tip_upturn: f32,
    /// Vertical spacing jitter (`0..=0.5`) between successive whorled tiers
    /// when `rotation` produces N-fold whorls (0 = built-in spacing).
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub whorl_spacing_variance: f32,
}

/// Child branch radius calculation model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BranchRadiusModel {
    /// Child radius is parent radius multiplied by `radius_ratio`.
    #[default]
    Ratio,
    /// Child radii are split across siblings using a pipe-model exponent.
    Pipe,
}

/// Radius taper curve along a trunk or branch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TaperProfile {
    /// Interpolate directly from base to tip radius.
    #[default]
    Linear,
    /// Smoothstep curve, retaining more thickness near the base and tip.
    Smooth,
    /// Exponential curve for fast early narrowing with a controlled tip ratio.
    Exponential,
    /// Legacy per-segment multiplicative taper, kept for branch compatibility.
    Compound,
}

/// Crown shape enumeration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CrownShape {
    /// Round, ball-shaped crown (oak, maple)
    Spherical,
    /// Cone-shaped crown (pine, spruce)
    Conical,
    /// Half-sphere crown
    Hemispherical,
    /// Flame or teardrop shape (cypress, poplar)
    Flame,
    /// Tall, narrow column shape
    Columnar,
}

/// Crown shape and density parameters.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CrownParams {
    /// Overall crown shape
    #[serde(default = "default_crown_shape")]
    pub shape: CrownShape,
    /// Vertical offset of crown center (0.0 - 1.0 of tree height)
    #[serde(default = "default_crown_offset")]
    pub offset: f32,
    /// Leaf/branch density multiplier
    #[serde(default = "default_one")]
    pub density: f32,
    /// Width to height ratio of crown
    #[serde(default = "default_one")]
    pub width_ratio: f32,
}

/// Leaf distribution pattern.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LeafDistribution {
    /// Leaves only at branch endpoints
    Endpoint,
    /// Leaves distributed along branches
    AlongBranch,
    /// Both endpoint and along branches
    Both,
    /// Radial shoot-tip whorl collar placed just behind the stem apex, leaving
    /// terminal flower spikes cleanly exposed above the leaf rosette (banksias, Queensland box).
    Whorl,
}

/// Leaf rendering geometry type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LeafGeometry {
    /// Full polygon mesh leaves
    Polygon,
    /// Two crossed billboard quads
    #[default]
    CrossBillboard,
    /// Single camera-facing billboard
    Billboard,
    /// Single quad centred on the leaf and facing out of its clump/crown —
    /// a "sphere of cards" canopy that reads from above and at a distance
    CanopyCard,
    /// Gently cupped 4–8 triangle arched bough cluster with bent sub-lobe normals
    DomedBough,
    /// No leaves rendered
    None,
}

/// Leaf shape for polygon generation using SDF.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LeafShape {
    /// Elliptical leaf shape (common in many trees)
    Oval,
    /// Egg-shaped leaf, narrower at tip (default)
    #[default]
    Pointed,
    /// Long thin needle (pine, spruce, fir)
    Needle,
    /// Oak-style with 7 rounded lobes
    #[serde(alias = "lobed")]
    OakLobed,
    /// 5-point maple leaf
    Maple,
    /// Serrated oval (birch, elm)
    Serrated,
    /// Long narrow willow-style leaf
    Willow,
    /// Heart-shaped leaf (linden, redbud)
    Heart,
    /// Compound palmate (horse chestnut style)
    Palmate,
    /// Bilobed fan-shaped leaf (Ginkgo biloba)
    Ginkgo,
    /// 5-lobed palmate climbing ivy leaf (Hedera helix)
    Ivy,
    /// Broad tropical paddle leaf with wind splits (Strelitzia / banana)
    Paddle,
    /// Long falcate (sickle-curved) lanceolate blade of adult eucalypt leaves
    Sickle,
    /// Long narrow strap with saw-toothed margins and a blunt tip (Banksia)
    Banksia,
    /// Twice-divided fern-like leaf of tiny leaflets (Jacaranda, wattles)
    Bipinnate,
    /// Drooping tuft of jointed wire-like branchlets (sheoaks)
    Branchlet,
    /// Giant deeply pinnatifid saw-toothed triangular-lobed strap leaf (Bull banksia *B. grandis*)
    BullBanksia,
    /// Fine soft airy narrow-elliptic / terete leaf spray on slender pale twigs (paperbarks / melaleucas)
    Paperbark,
    /// Broad ovate-lanceolate glossy adult eucalypt leaf (marri, tuart, sugar gum)
    BroadEucalypt,
    /// Three-leaflet compound leaf (coral tree *Erythrina x sykesii*)
    Trifoliate,
    /// Flattened scale-leaf cedar frond with feathery pinnate branching
    /// (western red cedar *Thuja plicata*).
    #[serde(alias = "cedar", alias = "scale_frond")]
    CedarFrond,
    /// Broad five-lobed palmate leaf of Pacific Northwest bigleaf maple
    /// (*Acer macrophyllum*).
    #[serde(alias = "bigleaf", alias = "acer_macrophyllum")]
    BigleafMaple,
}

impl LeafShape {
    /// Get the recommended polygon resolution for this shape
    pub fn recommended_resolution(&self) -> u32 {
        match self {
            LeafShape::Oval | LeafShape::Pointed | LeafShape::Heart | LeafShape::BroadEucalypt => {
                12
            }
            LeafShape::Needle | LeafShape::Willow | LeafShape::Branchlet | LeafShape::Paperbark => {
                8
            }
            LeafShape::Sickle | LeafShape::Bipinnate | LeafShape::Trifoliate => 12,
            LeafShape::Banksia | LeafShape::BullBanksia => 28,
            LeafShape::Serrated | LeafShape::Ginkgo | LeafShape::Ivy | LeafShape::Paddle => 24,
            LeafShape::OakLobed => 20,
            LeafShape::Maple | LeafShape::CedarFrond => 30,
            LeafShape::BigleafMaple | LeafShape::Palmate => 36,
        }
    }
}

/// Leaf rendering parameters.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct LeafParams {
    /// Total number of leaves
    #[serde(default = "default_leaf_count")]
    pub count: u32,
    /// Minimum branch level for leaves (0 = trunk)
    #[serde(default = "default_min_level")]
    pub min_level: u32,
    /// Base size of leaves in meters
    #[serde(default = "default_leaf_size")]
    pub size: f32,
    /// Random variance in size (0.0 - 1.0)
    #[serde(default)]
    pub size_variance: f32,
    /// Where leaves are placed
    #[serde(default = "default_distribution")]
    pub distribution: LeafDistribution,
    /// Rendering geometry type
    #[serde(default = "default_leaf_geometry")]
    pub geometry: LeafGeometry,
    /// Leaf shape for polygon generation
    #[serde(default)]
    pub shape: LeafShape,
    /// Influence of upward direction on leaf orientation (-1.0 droop - 1.0 upright)
    #[serde(default)]
    pub up_influence: f32,
}

/// How foliage vertex normals are produced.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FoliageNormals {
    /// Flat per-card normals (the card's own plane).
    #[default]
    Geometric,
    /// Normals bent outward from the leaf's clump and the crown volume, so
    /// card foliage shades like a lumpy, rounded canopy.
    Canopy,
}

/// In-plane orientation of `canopy_card` quads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CardRoll {
    /// Random roll about the card normal.
    #[default]
    Random,
    /// Card +v (texture top) points radially away from the trunk axis, so
    /// frond/spray textures fan outward and the crown outline turns spiky
    /// (star-shaped conifers from above).
    Radial,
}

/// What foliage/bark `COLOR_0` carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FoliageVertexColor {
    /// Pivot Painter pivot position + stiffness (Unreal wind workflow).
    #[default]
    PivotPainter,
    /// Linear RGB tint (per-clump colour variation x baked canopy AO), alpha 1.
    /// Engines that multiply albedo by vertex colour (Godot's glTF import does
    /// this automatically when COLOR_0 is present) get variation for free.
    TintAo,
}

/// Canopy shaping parameters (`[canopy]`). Defaults leave existing output
/// unchanged.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CanopyParams {
    /// Foliage normal mode
    #[serde(default)]
    pub normals: FoliageNormals,
    /// Blend from geometric to canopy normals (0-1)
    #[serde(default = "default_canopy_normal_blend")]
    pub normal_blend: f32,
    /// Extra upward bias added to canopy normals (brightens crown tops)
    #[serde(default = "default_canopy_up_bias")]
    pub up_bias: f32,
    /// Weight of clump-outward vs crown-outward in canopy normals (0-1)
    #[serde(default = "default_canopy_clump_weight")]
    pub clump_weight: f32,
    /// Stem level whose subtree defines one foliage clump (1 = per main limb)
    #[serde(default = "default_canopy_clump_level")]
    pub clump_level: u32,
    /// Extra foliage cards scattered over the crown envelope (upper
    /// hemisphere biased) to close holes between limb clumps; each joins the
    /// clump of its nearest branch leaf
    #[serde(default)]
    pub crown_fill: u32,
    /// Pull leaves toward their clump's surface shell (0 = as placed, 1 = on the shell)
    #[serde(default)]
    pub shell: f32,
    /// Random tilt of `canopy_card` quads away from the outward normal, degrees
    #[serde(default = "default_canopy_card_tilt")]
    pub card_tilt: f32,
    /// Maximum angle of a `canopy_card` normal from straight up, degrees
    /// (90 = unlimited). Lower values stop rim cards turning edge-on/back-on
    /// to a top-down camera.
    #[serde(default = "default_canopy_card_max_angle")]
    pub card_max_angle: f32,
    /// In-plane card orientation
    #[serde(default)]
    pub card_roll: CardRoll,
    /// Push each card along its +v axis by this fraction of its half size
    /// (with `radial` roll, fronds then start at the leaf and reach outward)
    #[serde(default)]
    pub card_offset: f32,
    /// Emit one face per card and rely on a double-sided material instead of
    /// duplicating back faces (halves foliage triangles)
    #[serde(default)]
    pub single_sided: bool,
    /// What `COLOR_0` carries
    #[serde(default)]
    pub vertex_color: FoliageVertexColor,
    /// Per-clump lightness variation (0-1) for `tint_ao`
    #[serde(default = "default_canopy_tint_variation")]
    pub tint_variation: f32,
    /// Per-clump warm/cool hue variation (0-1) for `tint_ao`
    #[serde(default = "default_canopy_hue_variation")]
    pub hue_variation: f32,
    /// Strength of baked crown/clump interior darkening (0-1) for `tint_ao`
    #[serde(default = "default_canopy_ao_strength")]
    pub ao_strength: f32,
    /// Scale reduced-leaf LOD cards up so crown coverage is preserved
    #[serde(default = "default_true")]
    pub lod_scale_compensation: bool,
    /// Opt-in: also scale surviving `billboard`/`cross_billboard` cards on reduced LODs
    /// so medium-distance LOD1 retains LOD0's optical foliage density.
    #[serde(default)]
    pub billboard_lod_compensation: bool,
    /// Scale each `canopy_card` by its clump's size relative to the mean
    /// clump (0 = off, 1 = fully proportional). Keeps short upper conifer
    /// limbs from wearing full-size cards, so cones stay conical.
    #[serde(default)]
    pub card_scale_by_clump: f32,
    /// Bake a deterministic 32³ canopy sky-visibility volume into leaf
    /// `COLOR_0.a` and glTF `extras.midori.sky_visibility`.
    #[serde(default, skip_serializing_if = "is_false")]
    pub sky_visibility: bool,
    /// Optical-depth multiplier for the baked sky-visibility volume.
    #[serde(
        default = "default_sky_visibility_strength",
        skip_serializing_if = "is_default_sky_visibility_strength"
    )]
    pub sky_visibility_strength: f32,
    /// Foliage material roughness written on export (unset = exporter default)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roughness: Option<f32>,
}

fn default_canopy_normal_blend() -> f32 {
    0.85
}
fn default_canopy_up_bias() -> f32 {
    0.35
}
fn default_canopy_clump_weight() -> f32 {
    0.6
}
fn default_canopy_clump_level() -> u32 {
    1
}
fn default_canopy_card_tilt() -> f32 {
    25.0
}
fn default_canopy_card_max_angle() -> f32 {
    90.0
}
fn default_canopy_tint_variation() -> f32 {
    0.18
}
fn default_canopy_hue_variation() -> f32 {
    0.12
}
fn default_canopy_ao_strength() -> f32 {
    0.5
}
fn default_sky_visibility_strength() -> f32 {
    1.0
}
fn is_default_sky_visibility_strength(v: &f32) -> bool {
    *v == default_sky_visibility_strength()
}
fn default_true() -> bool {
    true
}

impl Default for CanopyParams {
    fn default() -> Self {
        Self {
            normals: FoliageNormals::default(),
            normal_blend: default_canopy_normal_blend(),
            up_bias: default_canopy_up_bias(),
            clump_weight: default_canopy_clump_weight(),
            clump_level: default_canopy_clump_level(),
            crown_fill: 0,
            shell: 0.0,
            card_tilt: default_canopy_card_tilt(),
            card_max_angle: default_canopy_card_max_angle(),
            card_roll: CardRoll::default(),
            card_offset: 0.0,
            single_sided: false,
            vertex_color: FoliageVertexColor::default(),
            tint_variation: default_canopy_tint_variation(),
            hue_variation: default_canopy_hue_variation(),
            ao_strength: default_canopy_ao_strength(),
            lod_scale_compensation: true,
            billboard_lod_compensation: false,
            card_scale_by_clump: 0.0,
            sky_visibility: false,
            sky_visibility_strength: default_sky_visibility_strength(),
            roughness: None,
        }
    }
}

/// Bark relief style for generated bark maps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BarkStyle {
    /// Deep vertical furrows and ridges (oak, ash)
    #[default]
    Furrowed,
    /// Scaly plated bark (pine, spruce)
    Plated,
    /// Smooth bark with lenticel dashes (beech, birch, palm)
    Smooth,
    /// Long vertical fibrous strands with shallow interlaced furrows (jarrah)
    Stringy,
    /// Small squarish plates separated by cracks (marri, tuart "box" bark)
    Tessellated,
    /// Smooth bark shed in large flakes exposing differently coloured patches
    /// (karri, wandoo, plane, lemon-scented gum); see `bark_patch_colors`
    Patchy,
    /// Thin overlapping torn sheets (paperbarks)
    Papery,
    /// Persistent diamond leaf-base scar relief on stout palm trunks
    /// (Canary Island date palm, cotton fan palm)
    PalmDiamond,
}

/// Leaf card layout — how leaf silhouettes are arranged on the card texture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LeafCardLayout {
    /// A single leaf filling the card. Best for `polygon` leaf geometry.
    Single,
    /// A spray of several leaves — gives billboard quads foliage volume.
    #[default]
    Cluster,
    /// A dense, roughly round puff of overlapping leaves with painted
    /// self-shadow (dark underlayer, lit top layer) — for `canopy_card`.
    Puff,
    /// A top-down canopy clump: well over a thousand small leaves heaped into
    /// a few round lobes, each lobe lit on its dome and dark at its foot, so
    /// a crown seen from far above reads as soft rounded masses instead of
    /// individual leaf blades — for `canopy_card` at RTS / top-down scale.
    Dense,
    /// A flat conifer frond: needle tufts along a branchlet, fanned — for
    /// `canopy_card` conifers.
    Frond,
    /// Opposite-decussate glossy Boxwood (`Buxus`) woody sprig — for sheared hedges & topiary.
    Buxus,
    /// Dichotomous scale-leaf Italian Cypress / Arborvitae fan spray.
    ScaleCypress,
    /// 2x2 sub-card floral bouquet & leaf-bed atlas (pansy/viola mounds & cascades).
    Floral,
}

/// Texture material slots and generation parameters.
///
/// Midori can procedurally generate bark albedo+normal and a leaf albedo+alpha
/// card from these parameters (deterministic, license-clean), or consume
/// host-provided image files via the slot paths — the same slots the project
/// sidecar fills when maps arrive over the studio tool bus.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TextureParams {
    /// Prompt for bark texture generation (authoring hint for art pipelines)
    #[serde(default)]
    pub bark_prompt: String,
    /// Prompt for leaf texture generation
    #[serde(default)]
    pub leaf_prompt: String,
    /// Generated map resolution in pixels (square), default 512
    #[serde(default = "default_texture_resolution")]
    pub resolution: u32,
    /// Seed for procedural maps; when unset, derived from the species name
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<u64>,
    /// Bark relief style for generated maps
    #[serde(default)]
    pub bark_style: BarkStyle,
    /// Leaf silhouette stamped into generated cards
    #[serde(default)]
    pub leaf_shape: LeafShape,
    /// Leaf card layout: single leaf or cluster spray
    #[serde(default)]
    pub leaf_card: LeafCardLayout,
    /// Base bark color as sRGB 0-1 triple; default is a mid brown
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bark_color: Option<[f32; 3]>,
    /// Base leaf color as sRGB 0-1 triple; default is a mid green
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leaf_color: Option<[f32; 3]>,
    /// Up to four extra bark colours (sRGB 0-1): exposed patches for
    /// `patchy` bark, sheet-edge underlayers for `papery`
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bark_patch_colors: Vec<[f32; 3]>,
    /// Amount (`0..=1`) of dark red gum (kino) bleeding down from bark cracks
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub bark_kino: f32,
    /// Optional bark albedo+alpha override, resolved relative to the species
    /// document by native hosts (empty = generate procedurally)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub bark_albedo: String,
    /// Optional bark normal override (OpenGL +Y, glTF convention)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub bark_normal: String,
    /// Optional leaf albedo+alpha card override
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub leaf_albedo_alpha: String,
    /// Optional upper-trunk / limb bark style for half-barked species (flooded
    /// gum, river red gum, Queensland box, karri, lemon-scented gum).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upper_bark_style: Option<BarkStyle>,
    /// Base sRGB 0-1 colour for upper bark when `upper_bark_style` or
    /// `upper_bark_color` is set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upper_bark_color: Option<[f32; 3]>,
    /// Up to four extra patch colours for upper bark (`patchy` / `papery`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub upper_bark_patch_colors: Vec<[f32; 3]>,
    /// World height in metres where lower rough bark transitions to upper
    /// smooth bark (default `2.5` when upper bark is enabled).
    #[serde(
        default = "default_bark_transition_height",
        skip_serializing_if = "is_default_bark_transition_height"
    )]
    pub bark_transition_height: f32,
    /// Vertical jaggedness / blend span in metres across the bark transition.
    #[serde(
        default = "default_bark_transition_span",
        skip_serializing_if = "is_default_bark_transition_span"
    )]
    pub bark_transition_span: f32,
    /// Optional discolorous leaf underside colour (sRGB 0-1): paler glaucous
    /// underside on eucalypts, silvery-white underside on banksias, rusty
    /// underside on Port Jackson fig.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leaf_underside_color: Option<[f32; 3]>,
    /// Optional new-growth flushing tip colour (sRGB 0-1, e.g. bronze/crimson
    /// new shoots on WA eucalypts and banksias).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leaf_new_growth_color: Option<[f32; 3]>,
    /// Fraction (`0..=0.5`) of spray tip leaves painted as new growth.
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub leaf_new_growth_fraction: f32,
    /// Fraction (`0..=0.35`) of spray leaves painted as held yellowing/brown dead leaves.
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub leaf_dead_fraction: f32,
    /// Optional colour (sRGB 0-1) for held dead leaves in the crown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leaf_dead_color: Option<[f32; 3]>,
    /// Opt-in 3D bough/sprig ortho-baker (mini woody twig + curved leaves).
    #[serde(default, skip_serializing_if = "is_false")]
    pub bough_baker: bool,
    /// Square resolution of baked bough atlases (16..=2048, default 1024).
    #[serde(
        default = "default_bough_resolution",
        skip_serializing_if = "is_default_bough_resolution"
    )]
    pub bough_resolution: u32,
    /// Number of curved 3D leaves on the baked bough/sprig (15..=48).
    #[serde(
        default = "default_bough_leaf_count",
        skip_serializing_if = "is_default_bough_leaf_count"
    )]
    pub bough_leaf_count: u32,
    /// Optional deterministic seed for the bough baker.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bough_seed: Option<u64>,
    /// Opt-in layered bark weathering mask (R=moss, G=lichen, B=base dirt).
    #[serde(default, skip_serializing_if = "is_false")]
    pub bark_coating: bool,
    /// Diffuse transmission factor for baked bough foliage (0 = disabled).
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub leaf_transmission: f32,
}

fn default_bark_transition_height() -> f32 {
    2.5
}
fn is_default_bark_transition_height(v: &f32) -> bool {
    *v == default_bark_transition_height()
}
fn default_bark_transition_span() -> f32 {
    0.8
}
fn is_default_bark_transition_span(v: &f32) -> bool {
    *v == default_bark_transition_span()
}
fn default_bough_resolution() -> u32 {
    1024
}
fn is_default_bough_resolution(v: &u32) -> bool {
    *v == default_bough_resolution()
}
fn default_bough_leaf_count() -> u32 {
    24
}
fn is_default_bough_leaf_count(v: &u32) -> bool {
    *v == default_bough_leaf_count()
}

/// LOD preset enumeration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LodPreset {
    /// Maximum quality, many LOD levels
    Ultra,
    /// High quality for modern PCs
    HighQuality,
    /// Balanced quality and performance
    Balanced,
    /// Optimized for mobile devices
    Mobile,
    /// Minimal LOD for low-end devices
    Minimal,
    /// Optimized for open-world forests (10-50 trees on screen)
    OpenWorld,
    /// High detail for single prominent/hero trees
    HeroTree,
    /// Custom LOD configuration
    Custom,
}

/// Level of detail configuration.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct LodConfig {
    /// LOD preset to use
    #[serde(default = "default_lod_preset")]
    pub preset: LodPreset,
    /// Override number of LOD levels
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<u32>,
    /// Custom LOD level definitions
    #[serde(default)]
    pub levels: Vec<LodLevel>,
}

/// Individual LOD level definition.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct LodLevel {
    /// LOD index (0 = highest quality)
    pub index: u32,
    /// Optional name for this level
    #[serde(default)]
    pub name: String,
    /// Target triangle count
    pub target_triangles: u32,
    /// Maximum allowed triangles
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_triangles: Option<u32>,
    /// Number of branch levels to include
    #[serde(default = "default_branch_levels")]
    pub branch_levels: u32,
    /// Leaf rendering mode for this LOD
    #[serde(default = "default_leaf_geometry")]
    pub leaf_geometry: LeafGeometry,
    /// Leaf count reduction factor (0.0 - 1.0)
    #[serde(default = "default_one")]
    pub leaf_reduction: f32,
    /// Ring resolution for trunk/branches [trunk, level1, level2, level3]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ring_resolution: Option<[u32; 4]>,
    /// Screen height threshold for LOD switching
    #[serde(default)]
    pub screen_height: f32,
    /// Whether to use crown impostor at this LOD
    #[serde(default)]
    pub crown_impostor: bool,
}

/// Target platform for optimization.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PlatformTarget {
    /// Modern PC with high-end GPU
    ModernPc,
    /// Mobile phones and tablets
    Mobile,
    /// Nintendo Switch
    Switch,
    /// Meta Quest VR headsets
    Quest,
    /// WebGL/WebGPU browsers
    Web,
    /// Universal compatibility
    Universal,
}

/// Platform-specific optimization configuration.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PlatformConfig {
    /// Target platform
    #[serde(default = "default_platform")]
    pub target: PlatformTarget,
}

// Default value functions
fn default_trunk_height() -> f32 {
    8.0
}
fn default_trunk_radius() -> f32 {
    0.45
}
fn default_taper() -> f32 {
    0.75
}
fn default_trunk_taper_profile() -> TaperProfile {
    TaperProfile::Linear
}
fn default_segments() -> u32 {
    8
}
fn default_branch_count() -> u32 {
    5
}
fn default_branch_length() -> f32 {
    3.0
}
fn default_radius_ratio() -> f32 {
    0.5
}
fn default_pipe_exponent() -> f32 {
    2.0
}
fn default_branch_taper() -> f32 {
    0.7
}
fn default_branch_taper_profile() -> TaperProfile {
    TaperProfile::Compound
}
fn default_branch_angle() -> f32 {
    45.0
}
fn default_rotation() -> f32 {
    137.5 // Golden angle
}
fn default_branch_segments() -> u32 {
    4
}
fn default_crown_shape() -> CrownShape {
    CrownShape::Spherical
}
fn default_crown_offset() -> f32 {
    0.35
}
fn default_one() -> f32 {
    1.0
}
fn default_leaf_count() -> u32 {
    2000
}
fn default_min_level() -> u32 {
    2
}
fn default_leaf_size() -> f32 {
    0.12
}
fn default_distribution() -> LeafDistribution {
    LeafDistribution::Both
}
fn default_leaf_geometry() -> LeafGeometry {
    LeafGeometry::CrossBillboard
}
fn default_lod_preset() -> LodPreset {
    LodPreset::Balanced
}
fn default_branch_levels() -> u32 {
    4
}
fn default_platform() -> PlatformTarget {
    PlatformTarget::ModernPc
}
fn default_generator_family() -> GeneratorFamily {
    GeneratorFamily::WeberPenn
}

fn default_texture_resolution() -> u32 {
    512
}

impl Default for TextureParams {
    /// Matches the per-field serde defaults so an absent `[textures]` section
    /// resolves to the documented values (512px maps, procedural slots).
    fn default() -> Self {
        Self {
            bark_prompt: String::new(),
            leaf_prompt: String::new(),
            resolution: default_texture_resolution(),
            seed: None,
            bark_style: BarkStyle::default(),
            leaf_shape: LeafShape::default(),
            leaf_card: LeafCardLayout::default(),
            bark_color: None,
            leaf_color: None,
            bark_patch_colors: Vec::new(),
            bark_kino: 0.0,
            bark_albedo: String::new(),
            bark_normal: String::new(),
            leaf_albedo_alpha: String::new(),
            upper_bark_style: None,
            upper_bark_color: None,
            upper_bark_patch_colors: Vec::new(),
            bark_transition_height: default_bark_transition_height(),
            bark_transition_span: default_bark_transition_span(),
            leaf_underside_color: None,
            leaf_new_growth_color: None,
            leaf_new_growth_fraction: 0.0,
            leaf_dead_fraction: 0.0,
            leaf_dead_color: None,
            bough_baker: false,
            bough_resolution: default_bough_resolution(),
            bough_leaf_count: default_bough_leaf_count(),
            bough_seed: None,
            bark_coating: false,
            leaf_transmission: 0.0,
        }
    }
}

// Default implementations
impl Default for CrownParams {
    fn default() -> Self {
        Self {
            shape: default_crown_shape(),
            offset: default_crown_offset(),
            density: default_one(),
            width_ratio: default_one(),
        }
    }
}

impl Default for LeafParams {
    fn default() -> Self {
        Self {
            count: default_leaf_count(),
            min_level: default_min_level(),
            size: default_leaf_size(),
            size_variance: 0.0,
            distribution: default_distribution(),
            geometry: default_leaf_geometry(),
            shape: LeafShape::default(),
            up_influence: 0.0,
        }
    }
}

impl Default for LodConfig {
    fn default() -> Self {
        Self {
            preset: default_lod_preset(),
            count: None,
            levels: Vec::new(),
        }
    }
}

impl Default for PlatformConfig {
    fn default() -> Self {
        Self {
            target: default_platform(),
        }
    }
}

impl Default for GeneratorFamily {
    fn default() -> Self {
        default_generator_family()
    }
}

/// A single field-level validation failure on a species document.
///
/// `field` is the dotted TOML path (e.g. `trunk.radius`,
/// `branches.level2.length`) so UIs and structured error consumers can map
/// the failure back to the offending control.
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct SpeciesFieldError {
    /// Dotted path to the offending parameter.
    pub field: String,
    /// Human-readable description of what is wrong.
    pub message: String,
}

/// Error type for species loading operations.
#[derive(Debug)]
pub enum SpeciesError {
    /// IO error reading file
    Io(std::io::Error),
    /// TOML parsing error
    Parse(toml::de::Error),
    /// Semantically invalid values (non-finite floats, out-of-range
    /// parameters, non-positive dimensions). Carries every violation found.
    Validation(Vec<SpeciesFieldError>),
}

impl From<std::io::Error> for SpeciesError {
    fn from(err: std::io::Error) -> Self {
        SpeciesError::Io(err)
    }
}

impl From<toml::de::Error> for SpeciesError {
    fn from(err: toml::de::Error) -> Self {
        SpeciesError::Parse(err)
    }
}

impl std::fmt::Display for SpeciesError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SpeciesError::Io(e) => write!(f, "IO error: {e}"),
            SpeciesError::Parse(e) => write!(f, "Parse error: {e}"),
            SpeciesError::Validation(errors) => {
                writeln!(f, "Invalid species ({} problem(s)):", errors.len())?;
                for err in errors {
                    writeln!(f, "  {}: {}", err.field, err.message)?;
                }
                Ok(())
            }
        }
    }
}

impl std::error::Error for SpeciesError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            SpeciesError::Io(e) => Some(e),
            SpeciesError::Parse(e) => Some(e),
            SpeciesError::Validation(_) => None,
        }
    }
}

impl Species {
    /// Load species from TOML string.
    ///
    /// # Example
    ///
    /// ```
    /// use midori_core::species::Species;
    ///
    /// let toml = r#"
    /// [species]
    /// name = "Oak"
    /// scientific = "Quercus robur"
    ///
    /// [trunk]
    /// height = 6.0
    /// radius = 0.45
    /// "#;
    ///
    /// let species = Species::from_toml(toml).unwrap();
    /// assert_eq!(species.species.name, "Oak");
    /// ```
    ///
    /// Runs [`Species::validate`] after parsing, so semantically invalid
    /// values (non-positive dimensions, out-of-range variances, NaN/inf)
    /// are rejected here rather than producing degenerate geometry later.
    pub fn from_toml(toml_str: &str) -> Result<Self, SpeciesError> {
        let species: Self = toml::from_str(toml_str)?;
        species.validate()?;
        Ok(species)
    }

    /// Validate the species' semantic constraints.
    ///
    /// TOML parsing only enforces types; this pass rejects values that would
    /// silently produce degenerate output or runaway generation: non-positive
    /// heights/radii/lengths, zero segments, variance factors outside their
    /// documented 0..=1 range, crown offset/gravity outside their ranges, and
    /// NaN or infinite floats. Collects every violation before returning.
    pub fn validate(&self) -> Result<(), SpeciesError> {
        let mut errors = Vec::new();
        let mut check = |field: &str, rule: &str, ok: bool| {
            if !ok {
                errors.push(SpeciesFieldError {
                    field: field.to_string(),
                    message: rule.to_string(),
                });
            }
        };
        let finite = |v: f32| v.is_finite();
        let positive = |v: f32| v.is_finite() && v > 0.0;
        let nonnegative = |v: f32| v.is_finite() && v >= 0.0;
        let unit = |v: f32| v.is_finite() && (0.0..=1.0).contains(&v);
        let signed_unit = |v: f32| v.is_finite() && (-1.0..=1.0).contains(&v);

        check(
            "species.name",
            "must not be empty",
            !self.species.name.trim().is_empty(),
        );

        check(
            "trunk.height",
            "must be positive and finite",
            positive(self.trunk.height),
        );
        check(
            "trunk.height_variance",
            "must be in 0..=1",
            unit(self.trunk.height_variance),
        );
        check(
            "trunk.radius",
            "must be positive and finite",
            positive(self.trunk.radius),
        );
        check(
            "trunk.taper",
            "must be non-negative and finite",
            nonnegative(self.trunk.taper),
        );
        check("trunk.curve", "must be finite", finite(self.trunk.curve));
        check(
            "trunk.curve_variance",
            "must be finite",
            finite(self.trunk.curve_variance),
        );
        check(
            "trunk.curve_back",
            "must be finite",
            finite(self.trunk.curve_back),
        );
        check(
            "trunk.segments",
            "must be at least 1",
            self.trunk.segments > 0,
        );

        for (level, params) in [
            (1u32, self.branches.level1.as_ref()),
            (2, self.branches.level2.as_ref()),
            (3, self.branches.level3.as_ref()),
            (4, self.branches.level4.as_ref()),
        ] {
            let Some(p) = params else { continue };
            let prefix = format!("branches.level{level}");
            check(
                &format!("{prefix}.length"),
                "must be positive and finite",
                positive(p.length),
            );
            check(
                &format!("{prefix}.length_variance"),
                "must be in 0..=1",
                unit(p.length_variance),
            );
            check(
                &format!("{prefix}.radius_ratio"),
                "must be positive and finite",
                positive(p.radius_ratio),
            );
            check(
                &format!("{prefix}.pipe_exponent"),
                "must be positive and finite",
                positive(p.pipe_exponent),
            );
            check(
                &format!("{prefix}.taper"),
                "must be non-negative and finite",
                nonnegative(p.taper),
            );
            check(
                &format!("{prefix}.angle"),
                "must be finite",
                finite(p.angle),
            );
            check(
                &format!("{prefix}.angle_variance"),
                "must be finite",
                finite(p.angle_variance),
            );
            check(
                &format!("{prefix}.rotation"),
                "must be finite",
                finite(p.rotation),
            );
            check(
                &format!("{prefix}.gravity"),
                "must be in -1..=1",
                signed_unit(p.gravity),
            );
            check(
                &format!("{prefix}.curve"),
                "must be finite",
                finite(p.curve),
            );
            check(
                &format!("{prefix}.curve_variance"),
                "must be finite",
                finite(p.curve_variance),
            );
            check(
                &format!("{prefix}.count"),
                "level with count 0 contributes nothing; remove it or raise the count",
                p.count > 0 || p.count_variance > 0,
            );
            check(
                &format!("{prefix}.segments"),
                "must be at least 1",
                p.segments > 0,
            );
        }

        check("crown.offset", "must be in 0..=1", unit(self.crown.offset));
        check(
            "crown.density",
            "must be positive and finite",
            positive(self.crown.density),
        );
        check(
            "crown.width_ratio",
            "must be positive and finite",
            positive(self.crown.width_ratio),
        );

        check(
            "leaves.size",
            "must be positive and finite",
            positive(self.leaves.size),
        );
        check(
            "leaves.size_variance",
            "must be in 0..=1",
            unit(self.leaves.size_variance),
        );
        check(
            "leaves.up_influence",
            "must be in -1..=1",
            signed_unit(self.leaves.up_influence),
        );
        check(
            "leaves.min_level",
            "out of supported range",
            self.leaves.min_level <= crate::constants::MAX_BRANCH_LEVELS,
        );
        check(
            "canopy.sky_visibility_strength",
            "must be in 0..=4",
            finite(self.canopy.sky_visibility_strength)
                && (0.0..=4.0).contains(&self.canopy.sky_visibility_strength),
        );

        check(
            "textures.resolution",
            "must be in 1..=8192",
            (1..=8192).contains(&self.textures.resolution),
        );
        check(
            "textures.bough_resolution",
            "must be in 16..=2048",
            (16..=2048).contains(&self.textures.bough_resolution),
        );
        check(
            "textures.bough_leaf_count",
            "must be in 15..=48",
            (15..=48).contains(&self.textures.bough_leaf_count),
        );
        check(
            "textures.leaf_transmission",
            "must be in 0..=1",
            unit(self.textures.leaf_transmission),
        );
        for (field, color) in [
            ("textures.bark_color", self.textures.bark_color),
            ("textures.leaf_color", self.textures.leaf_color),
        ] {
            if let Some(c) = color {
                for (i, v) in c.iter().enumerate() {
                    check(&format!("{field}[{i}]"), "must be in 0..=1", unit(*v));
                }
            }
        }

        if let Some(count) = self.lod.count {
            check("lod.count", "must be at least 1", count > 0);
        }
        for (i, level) in self.lod.levels.iter().enumerate() {
            let prefix = format!("lod.levels[{i}]");
            check(
                &format!("{prefix}.leaf_reduction"),
                "must be in 0..=1",
                unit(level.leaf_reduction),
            );
            check(
                &format!("{prefix}.screen_height"),
                "must be non-negative and finite",
                nonnegative(level.screen_height),
            );
            // branch_levels = 0 is allowed: trunk-only bark for far LODs
            // whose crown cards hide every limb anyway.
            if let Some(ring) = level.ring_resolution {
                check(
                    &format!("{prefix}.ring_resolution"),
                    "entries must be at least 1",
                    ring.iter().all(|r| *r > 0),
                );
            }
        }

        if let Some(topiary) = &self.topiary {
            check(
                "topiary.length",
                "must be positive and finite",
                positive(topiary.length),
            );
            check(
                "topiary.width",
                "must be positive and finite",
                positive(topiary.width),
            );
            check(
                "topiary.height",
                "must be positive and finite",
                positive(topiary.height),
            );
            check(
                "topiary.bevel",
                "must be non-negative and finite",
                nonnegative(topiary.bevel),
            );
            check(
                "topiary.bend_angle",
                "must be finite and within -180..=180",
                finite(topiary.bend_angle) && (-180.0..=180.0).contains(&topiary.bend_angle),
            );
            check(
                "topiary.trim_tightness",
                "must be in 0..=1",
                unit(topiary.trim_tightness),
            );
            check(
                "topiary.skirt_clearance",
                "must be non-negative and finite",
                nonnegative(topiary.skirt_clearance),
            );
        }

        if let Some(floral) = &self.floral {
            check(
                "floral.length",
                "must be positive and finite",
                positive(floral.length),
            );
            check(
                "floral.width",
                "must be positive and finite",
                positive(floral.width),
            );
            check(
                "floral.height",
                "must be positive and finite",
                positive(floral.height),
            );
            check(
                "floral.cascade_drop",
                "must be non-negative and finite",
                nonnegative(floral.cascade_drop),
            );
            check(
                "floral.blossom_density",
                "must be in 0..=1",
                unit(floral.blossom_density),
            );
        }

        if let Some(vine) = &self.vine {
            check(
                "vine.width",
                "must be positive and finite",
                positive(vine.width),
            );
            check(
                "vine.height",
                "must be positive and finite",
                positive(vine.height),
            );
            check(
                "vine.depth",
                "must be positive and finite",
                positive(vine.depth),
            );
            check(
                "vine.main_vines",
                "must be at least 1",
                vine.main_vines >= 1,
            );
        }

        check(
            "trunk.char_height",
            "must be non-negative and finite",
            nonnegative(self.trunk.char_height),
        );
        check(
            "trunk.buttress",
            "must be in 0..=3",
            finite(self.trunk.buttress) && (0.0..=3.0).contains(&self.trunk.buttress),
        );
        check(
            "trunk.char_strength",
            "must be in 0..=1",
            unit(self.trunk.char_strength),
        );
        check(
            "textures.bark_kino",
            "must be in 0..=1",
            unit(self.textures.bark_kino),
        );
        check(
            "textures.bark_patch_colors",
            "at most 4 colours",
            self.textures.bark_patch_colors.len() <= 4,
        );
        for (i, c) in self.textures.bark_patch_colors.iter().enumerate() {
            for (j, v) in c.iter().enumerate() {
                check(
                    &format!("textures.bark_patch_colors[{i}][{j}]"),
                    "must be in 0..=1",
                    unit(*v),
                );
            }
        }

        let mut check_color = |field: &str, c: &[f32; 3]| {
            for (i, v) in c.iter().enumerate() {
                check(&format!("{field}[{i}]"), "must be in 0..=1", unit(*v));
            }
        };

        if self.generator.family == GeneratorFamily::Rosette || self.rosette.is_some() {
            let r = self.rosette.clone().unwrap_or_default();
            check_color("rosette.skirt_color", &r.skirt_color);
            if let Some(c) = &r.color_base {
                check_color("rosette.color_base", c);
            }
            if let Some(c) = &r.color_tip {
                check_color("rosette.color_tip", c);
            }
            if let Some(spike) = &r.spike {
                check_color("rosette.spike.color", &spike.color);
                check_color("rosette.spike.tip_color", &spike.tip_color);
                check_color("rosette.spike.scape_color", &spike.scape_color);
            }
        }
        if let Some(inf) = &self.inflorescence {
            check_color("inflorescence.color", &inf.color);
            check_color("inflorescence.aged_color", &inf.aged_color);
            if let Some(c) = &inf.color_tip {
                check_color("inflorescence.color_tip", c);
            }
        }

        if let Some(r) = &self.rosette {
            check(
                "rosette.crowns",
                "must be in 1..=12",
                (1..=12).contains(&r.crowns),
            );
            check(
                "rosette.fork_height",
                "must be in 0..=1",
                unit(r.fork_height),
            );
            check(
                "rosette.fork_angle",
                "must be finite and within 0..=90",
                finite(r.fork_angle) && (0.0..=90.0).contains(&r.fork_angle),
            );
            check("rosette.blades", "must be at least 1", r.blades >= 1);
            check(
                "rosette.blade_length",
                "must be positive and finite",
                positive(r.blade_length),
            );
            check(
                "rosette.blade_length_variance",
                "must be in 0..=1",
                unit(r.blade_length_variance),
            );
            check(
                "rosette.blade_width",
                "must be positive and finite",
                positive(r.blade_width),
            );
            check(
                "rosette.spread_min",
                "must be finite and within 0..=180",
                finite(r.spread_min) && (0.0..=180.0).contains(&r.spread_min),
            );
            check(
                "rosette.spread_max",
                "must be finite, within 0..=180 and not below spread_min",
                finite(r.spread_max)
                    && (0.0..=180.0).contains(&r.spread_max)
                    && r.spread_max >= r.spread_min,
            );
            check("rosette.droop", "must be in 0..=1", unit(r.droop));
            check("rosette.stiffness", "must be in 0..=1", unit(r.stiffness));
            check("rosette.keel", "must be in 0..=1", unit(r.keel));
            check("rosette.skirt", "must be in 0..=1", unit(r.skirt));
            if let Some(spike) = &r.spike {
                check(
                    "rosette.spike.chance",
                    "must be in 0..=1",
                    unit(spike.chance),
                );
                check(
                    "rosette.spike.count",
                    "must be in 1..=64",
                    (1..=64).contains(&spike.count),
                );
                check(
                    "rosette.spike.scape_length",
                    "must be non-negative and finite",
                    nonnegative(spike.scape_length),
                );
                check(
                    "rosette.spike.scape_radius",
                    "must be positive and finite",
                    positive(spike.scape_radius),
                );
                check(
                    "rosette.spike.length",
                    "must be positive and finite",
                    positive(spike.length),
                );
                check(
                    "rosette.spike.radius",
                    "must be positive and finite",
                    positive(spike.radius),
                );
                check(
                    "rosette.spike.lean",
                    "must be finite and within 0..=90",
                    finite(spike.lean) && (0.0..=90.0).contains(&spike.lean),
                );
                check(
                    "rosette.spike.flower_length",
                    "must be positive and finite",
                    positive(spike.flower_length),
                );
            }
        }

        if let Some(inf) = &self.inflorescence {
            check(
                "inflorescence.offset",
                "must be non-negative and finite",
                nonnegative(inf.offset),
            );
            check(
                "inflorescence.length",
                "must be positive and finite",
                positive(inf.length),
            );
            check(
                "inflorescence.width",
                "must be positive and finite",
                positive(inf.width),
            );
            check(
                "inflorescence.size_variance",
                "must be in 0..=1",
                unit(inf.size_variance),
            );
            check(
                "inflorescence.aged_fraction",
                "must be in 0..=1",
                unit(inf.aged_fraction),
            );
            check(
                "inflorescence.min_level",
                "out of supported range",
                inf.min_level <= crate::constants::MAX_BRANCH_LEVELS,
            );
            if let Some(r) = inf.roughness {
                check("inflorescence.roughness", "must be in 0..=1", unit(r));
            }
        }
        if let Some(inf) = &self.secondary_inflorescence {
            check(
                "secondary_inflorescence.offset",
                "must be non-negative and finite",
                nonnegative(inf.offset),
            );
            check(
                "secondary_inflorescence.length",
                "must be positive and finite",
                positive(inf.length),
            );
            check(
                "secondary_inflorescence.width",
                "must be positive and finite",
                positive(inf.width),
            );
            check(
                "secondary_inflorescence.size_variance",
                "must be in 0..=1",
                unit(inf.size_variance),
            );
            check(
                "secondary_inflorescence.aged_fraction",
                "must be in 0..=1",
                unit(inf.aged_fraction),
            );
            check(
                "secondary_inflorescence.min_level",
                "out of supported range",
                inf.min_level <= crate::constants::MAX_BRANCH_LEVELS,
            );
            if let Some(r) = inf.roughness {
                check(
                    "secondary_inflorescence.roughness",
                    "must be in 0..=1",
                    unit(r),
                );
            }
            for (i, v) in inf.color.iter().enumerate() {
                check(
                    &format!("secondary_inflorescence.color[{i}]"),
                    "must be in 0..=1",
                    unit(*v),
                );
            }
            for (i, v) in inf.aged_color.iter().enumerate() {
                check(
                    &format!("secondary_inflorescence.aged_color[{i}]"),
                    "must be in 0..=1",
                    unit(*v),
                );
            }
            if let Some(c) = &inf.color_tip {
                for (i, v) in c.iter().enumerate() {
                    check(
                        &format!("secondary_inflorescence.color_tip[{i}]"),
                        "must be in 0..=1",
                        unit(*v),
                    );
                }
            }
        }
        check(
            "trunk.stems",
            "must be in 1..=12",
            (1..=12).contains(&self.trunk.stems),
        );
        check(
            "trunk.stem_spread",
            "must be finite and within 0..=75",
            finite(self.trunk.stem_spread) && (0.0..=75.0).contains(&self.trunk.stem_spread),
        );
        check(
            "trunk.stem_offset",
            "must be non-negative and finite",
            nonnegative(self.trunk.stem_offset),
        );
        check(
            "trunk.stem_height_variation",
            "must be in 0..=0.7",
            finite(self.trunk.stem_height_variation)
                && (0.0..=0.7).contains(&self.trunk.stem_height_variation),
        );
        check(
            "trunk.buttress_height",
            "must be non-negative and finite",
            nonnegative(self.trunk.buttress_height),
        );
        check(
            "trunk.surface_root_reach",
            "must be non-negative and finite",
            nonnegative(self.trunk.surface_root_reach),
        );
        check(
            "trunk.hollow_height",
            "must be non-negative and finite",
            nonnegative(self.trunk.hollow_height),
        );
        check(
            "trunk.hollow_width",
            "must be finite and within 0.2..=2.4",
            finite(self.trunk.hollow_width) && (0.2..=2.4).contains(&self.trunk.hollow_width),
        );
        if let Some(growth) = &self.growth {
            check(
                "growth.attractor_count",
                "must be in 1..=10000",
                (1..=10_000).contains(&growth.attractor_count),
            );
            check(
                "growth.influence_radius",
                "must be positive and finite",
                positive(growth.influence_radius),
            );
            check(
                "growth.kill_radius",
                "must be positive and finite",
                positive(growth.kill_radius),
            );
            check(
                "growth.kill_radius",
                "must be smaller than growth.influence_radius",
                growth.kill_radius < growth.influence_radius,
            );
            check(
                "growth.step_length",
                "must be positive and finite",
                positive(growth.step_length),
            );
            check(
                "growth.phototropism",
                "must be in 0..=1",
                unit(growth.phototropism),
            );
            for (i, v) in growth.wind_vector.iter().enumerate() {
                check(
                    &format!("growth.wind_vector[{i}]"),
                    "must be finite",
                    finite(*v),
                );
            }
            check(
                "growth.wind_strength",
                "must be in 0..=4",
                finite(growth.wind_strength) && (0.0..=4.0).contains(&growth.wind_strength),
            );
            check(
                "growth.gravitropism",
                "must be in -1..=1",
                signed_unit(growth.gravitropism),
            );
            check(
                "growth.pipe_model_exponent",
                "must be in 1..=4",
                finite(growth.pipe_model_exponent)
                    && (1.0..=4.0).contains(&growth.pipe_model_exponent),
            );
            check(
                "growth.gnarl_frequency",
                "must be non-negative and finite",
                nonnegative(growth.gnarl_frequency),
            );
            check(
                "growth.gnarl_amplitude",
                "must be in 0..=1",
                unit(growth.gnarl_amplitude),
            );
            check(
                "growth.twig_density",
                "must be in 0..=1",
                unit(growth.twig_density),
            );
            check(
                "growth.root_buttress_count",
                "must be in 0..=16",
                growth.root_buttress_count <= 16,
            );
            check(
                "growth.root_buttress_flare",
                "must be in 0.25..=4",
                finite(growth.root_buttress_flare)
                    && (0.25..=4.0).contains(&growth.root_buttress_flare),
            );
            check(
                "growth.root_buttress_height",
                "must be non-negative and finite",
                nonnegative(growth.root_buttress_height),
            );
            check(
                "growth.branch_collar_swell",
                "must be in 1..=2.5",
                finite(growth.branch_collar_swell)
                    && (1.0..=2.5).contains(&growth.branch_collar_swell),
            );
            for (i, window) in growth.crown_windows.iter().enumerate() {
                for (axis, value) in window.center.iter().enumerate() {
                    check(
                        &format!("growth.crown_windows[{i}].center[{axis}]"),
                        "must be finite",
                        finite(*value),
                    );
                }
                check(
                    &format!("growth.crown_windows[{i}].radius"),
                    "must be positive and finite",
                    positive(window.radius),
                );
            }
        }
        if let Some(p) = &self.pruning {
            check(
                "pruning.cut_height",
                "must be positive and finite",
                positive(p.cut_height),
            );
            check(
                "pruning.lift_height",
                "must be non-negative and finite",
                nonnegative(p.lift_height),
            );
            check(
                "pruning.regrowth_length",
                "must be positive and finite",
                positive(p.regrowth_length),
            );
        }
        if let Some(r) = &self.rosette {
            check(
                "rosette.crown_boss",
                "must be in 0..=1.5",
                finite(r.crown_boss) && (0.0..=1.5).contains(&r.crown_boss),
            );
            check(
                "rosette.runner_length",
                "must be positive and finite",
                positive(r.runner_length),
            );
        }
        check(
            "textures.bark_transition_height",
            "must be non-negative and finite",
            nonnegative(self.textures.bark_transition_height),
        );
        check(
            "textures.bark_transition_span",
            "must be non-negative and finite",
            nonnegative(self.textures.bark_transition_span),
        );
        check(
            "textures.upper_bark_patch_colors",
            "at most 4 colours",
            self.textures.upper_bark_patch_colors.len() <= 4,
        );
        for (field, color) in [
            ("textures.upper_bark_color", self.textures.upper_bark_color),
            (
                "textures.leaf_underside_color",
                self.textures.leaf_underside_color,
            ),
            (
                "textures.leaf_new_growth_color",
                self.textures.leaf_new_growth_color,
            ),
            ("textures.leaf_dead_color", self.textures.leaf_dead_color),
        ] {
            if let Some(c) = color {
                for (i, v) in c.iter().enumerate() {
                    check(&format!("{field}[{i}]"), "must be in 0..=1", unit(*v));
                }
            }
        }
        for (i, c) in self.textures.upper_bark_patch_colors.iter().enumerate() {
            for (j, v) in c.iter().enumerate() {
                check(
                    &format!("textures.upper_bark_patch_colors[{i}][{j}]"),
                    "must be in 0..=1",
                    unit(*v),
                );
            }
        }
        check(
            "textures.leaf_new_growth_fraction",
            "must be in 0..=0.5",
            finite(self.textures.leaf_new_growth_fraction)
                && (0.0..=0.5).contains(&self.textures.leaf_new_growth_fraction),
        );
        check(
            "textures.leaf_dead_fraction",
            "must be in 0..=0.35",
            finite(self.textures.leaf_dead_fraction)
                && (0.0..=0.35).contains(&self.textures.leaf_dead_fraction),
        );

        if errors.is_empty() {
            Ok(())
        } else {
            Err(SpeciesError::Validation(errors))
        }
    }

    /// Load species from TOML with an optional named state applied.
    ///
    /// A document may carry `[states.<name>]` overlays (seasonal or condition
    /// variants: in flower, bare, burnt). The overlay is deep-merged onto the
    /// document — tables merge key by key, any other value replaces — and the
    /// result is validated like any species. `None` is [`Species::from_toml`].
    ///
    /// # Example
    ///
    /// ```
    /// use midori_core::species::Species;
    ///
    /// let toml = r#"
    /// [species]
    /// name = "Seasonal"
    ///
    /// [trunk]
    /// height = 5.0
    ///
    /// [leaves]
    /// count = 2000
    ///
    /// [states.bare]
    /// leaves.count = 0
    /// "#;
    ///
    /// assert_eq!(Species::from_toml(toml).unwrap().leaves.count, 2000);
    /// let bare = Species::from_toml_with_state(toml, Some("bare")).unwrap();
    /// assert_eq!(bare.leaves.count, 0);
    /// assert!(Species::from_toml_with_state(toml, Some("nope")).is_err());
    /// ```
    pub fn from_toml_with_state(toml_str: &str, state: Option<&str>) -> Result<Self, SpeciesError> {
        let Some(state) = state else {
            return Self::from_toml(toml_str);
        };
        let mut root: toml::Table = toml::from_str(toml_str)?;
        let overlay = root
            .get("states")
            .and_then(toml::Value::as_table)
            .and_then(|states| states.get(state))
            .and_then(toml::Value::as_table)
            .cloned();
        let Some(overlay) = overlay else {
            let mut names: Vec<String> = root
                .get("states")
                .and_then(toml::Value::as_table)
                .map(|t| t.keys().cloned().collect())
                .unwrap_or_default();
            names.sort();
            let available = if names.is_empty() {
                "the document defines no states".to_string()
            } else {
                format!("available: {}", names.join(", "))
            };
            return Err(SpeciesError::Validation(vec![SpeciesFieldError {
                field: format!("states.{state}"),
                message: format!("unknown state ({available})"),
            }]));
        };
        merge_toml_tables(&mut root, &overlay);
        let species: Self = toml::Value::Table(root).try_into()?;
        species.validate()?;
        Ok(species)
    }

    /// Load species from a file with an optional named state applied.
    pub fn from_file_with_state(
        path: &std::path::Path,
        state: Option<&str>,
    ) -> Result<Self, SpeciesError> {
        let content = std::fs::read_to_string(path)?;
        Self::from_toml_with_state(&content, state)
    }

    /// Names of the `[states.<name>]` overlays this document defines, sorted.
    pub fn state_names(&self) -> Vec<&str> {
        self.states.keys().map(String::as_str).collect()
    }

    /// True when the foliage texture is the 2x2 atlas (leaf card plus organ
    /// cells): rosettes and species carrying an `[inflorescence]` without a
    /// separate organ material.
    pub fn uses_foliage_atlas(&self) -> bool {
        if self.generator.family == GeneratorFamily::Rosette {
            return true;
        }
        self.inflorescence
            .as_ref()
            .is_some_and(|inf| !inf.separate_material)
            && self.secondary_inflorescence.is_none()
    }

    /// True when organs use their own dedicated `Organ` material and 2x2 organ atlas.
    pub fn uses_separate_organ_material(&self) -> bool {
        self.inflorescence
            .as_ref()
            .is_some_and(|inf| inf.separate_material)
            || self.secondary_inflorescence.is_some()
    }

    /// True when the species defines a height-varying upper bark transition.
    pub fn uses_upper_bark(&self) -> bool {
        self.textures.upper_bark_style.is_some() || self.textures.upper_bark_color.is_some()
    }

    /// Load species from file path.
    ///
    /// # Example
    ///
    /// ```no_run
    /// use midori_core::species::Species;
    /// use std::path::Path;
    ///
    /// let species = Species::from_file(Path::new("species/oak.toml")).unwrap();
    /// ```
    pub fn from_file(path: &std::path::Path) -> Result<Self, SpeciesError> {
        let content = std::fs::read_to_string(path)?;
        Self::from_toml(&content)
    }

    /// Get branch params for a level (0 = trunk, 1-4 = branches).
    ///
    /// Returns `None` for level 0 (trunk) or if the level is not defined.
    pub fn get_branch_level(&self, level: u32) -> Option<&BranchParams> {
        match level {
            1 => self.branches.level1.as_ref(),
            2 => self.branches.level2.as_ref(),
            3 => self.branches.level3.as_ref(),
            4 => self.branches.level4.as_ref(),
            _ => None,
        }
    }

    /// Get effective LOD configuration based on preset or custom levels.
    ///
    /// If custom levels are defined, returns those. Otherwise generates
    /// appropriate levels based on the selected preset.
    pub fn get_lod_levels(&self) -> Vec<LodLevel> {
        if !self.lod.levels.is_empty() {
            return self.lod.levels.clone();
        }
        // Generate from preset
        match self.lod.preset {
            LodPreset::Ultra => generate_ultra_lods(),
            LodPreset::HighQuality => generate_high_quality_lods(),
            LodPreset::Balanced => generate_balanced_lods(),
            LodPreset::Mobile => generate_mobile_lods(),
            LodPreset::Minimal => generate_minimal_lods(),
            LodPreset::OpenWorld => generate_open_world_lods(),
            LodPreset::HeroTree => generate_hero_tree_lods(),
            LodPreset::Custom => Vec::new(), // Custom but no levels defined
        }
    }

    /// Get the effective Latin/binomial name.
    ///
    /// `species.scientific` is the original field. `species.latin` is an alias
    /// added for richer metadata workflows.
    pub fn latin_name(&self) -> &str {
        if self.species.latin.is_empty() {
            &self.species.scientific
        } else {
            &self.species.latin
        }
    }
}

/// Deep-merge `overlay` into `base`: tables merge key by key, anything else replaces.
fn merge_toml_tables(base: &mut toml::Table, overlay: &toml::Table) {
    for (key, value) in overlay {
        match (base.get_mut(key), value) {
            (Some(toml::Value::Table(dst)), toml::Value::Table(src)) => {
                merge_toml_tables(dst, src);
            }
            _ => {
                base.insert(key.clone(), value.clone());
            }
        }
    }
}

/// Generate ultra quality LOD levels.
fn generate_ultra_lods() -> Vec<LodLevel> {
    vec![
        LodLevel {
            index: 0,
            name: "Ultra".to_string(),
            target_triangles: 70000,
            max_triangles: Some(135000),
            branch_levels: 4,
            leaf_geometry: LeafGeometry::Polygon,
            leaf_reduction: 1.0,
            ring_resolution: Some([32, 24, 16, 10]),
            screen_height: 0.5,
            crown_impostor: false,
        },
        LodLevel {
            index: 1,
            name: "High".to_string(),
            target_triangles: 28000,
            max_triangles: Some(42000),
            branch_levels: 4,
            leaf_geometry: LeafGeometry::CrossBillboard,
            leaf_reduction: 0.8,
            ring_resolution: Some([24, 16, 10, 6]),
            screen_height: 0.25,
            crown_impostor: false,
        },
        LodLevel {
            index: 2,
            name: "Medium".to_string(),
            target_triangles: 10000,
            max_triangles: Some(15000),
            branch_levels: 3,
            leaf_geometry: LeafGeometry::CrossBillboard,
            leaf_reduction: 0.5,
            ring_resolution: Some([16, 10, 6, 4]),
            screen_height: 0.1,
            crown_impostor: false,
        },
        LodLevel {
            index: 3,
            name: "Low".to_string(),
            target_triangles: 3000,
            max_triangles: Some(5000),
            branch_levels: 2,
            leaf_geometry: LeafGeometry::Billboard,
            leaf_reduction: 0.25,
            ring_resolution: Some([10, 6, 4, 3]),
            screen_height: 0.05,
            crown_impostor: true,
        },
        LodLevel {
            index: 4,
            name: "Impostor".to_string(),
            target_triangles: 500,
            max_triangles: Some(1000),
            branch_levels: 1,
            leaf_geometry: LeafGeometry::None,
            leaf_reduction: 0.0,
            ring_resolution: Some([6, 4, 3, 3]),
            screen_height: 0.02,
            crown_impostor: true,
        },
    ]
}

/// Generate high quality LOD levels.
fn generate_high_quality_lods() -> Vec<LodLevel> {
    vec![
        LodLevel {
            index: 0,
            name: "High".to_string(),
            target_triangles: 65000,
            max_triangles: Some(125000),
            branch_levels: 4,
            leaf_geometry: LeafGeometry::CrossBillboard,
            leaf_reduction: 1.0,
            ring_resolution: Some([32, 22, 14, 8]),
            screen_height: 0.4,
            crown_impostor: false,
        },
        LodLevel {
            index: 1,
            name: "Medium".to_string(),
            target_triangles: 20000,
            max_triangles: Some(32000),
            branch_levels: 3,
            leaf_geometry: LeafGeometry::CrossBillboard,
            leaf_reduction: 0.6,
            ring_resolution: Some([16, 10, 6, 4]),
            screen_height: 0.15,
            crown_impostor: false,
        },
        LodLevel {
            index: 2,
            name: "Low".to_string(),
            target_triangles: 4000,
            max_triangles: Some(6000),
            branch_levels: 2,
            leaf_geometry: LeafGeometry::Billboard,
            leaf_reduction: 0.3,
            ring_resolution: Some([10, 6, 4, 3]),
            screen_height: 0.05,
            crown_impostor: true,
        },
        LodLevel {
            index: 3,
            name: "Impostor".to_string(),
            target_triangles: 500,
            max_triangles: Some(1000),
            branch_levels: 1,
            leaf_geometry: LeafGeometry::None,
            leaf_reduction: 0.0,
            ring_resolution: Some([4, 3, 3, 3]),
            screen_height: 0.02,
            crown_impostor: true,
        },
    ]
}

/// Generate balanced LOD levels.
fn generate_balanced_lods() -> Vec<LodLevel> {
    vec![
        LodLevel {
            index: 0,
            name: "High".to_string(),
            target_triangles: 20000,
            max_triangles: Some(30000),
            branch_levels: 3,
            leaf_geometry: LeafGeometry::CrossBillboard,
            leaf_reduction: 1.0,
            ring_resolution: Some([8, 6, 4, 3]),
            screen_height: 0.3,
            crown_impostor: false,
        },
        LodLevel {
            index: 1,
            name: "Medium".to_string(),
            target_triangles: 8000,
            max_triangles: Some(12000),
            branch_levels: 2,
            leaf_geometry: LeafGeometry::CrossBillboard,
            leaf_reduction: 0.5,
            ring_resolution: Some([6, 4, 3, 3]),
            screen_height: 0.1,
            crown_impostor: false,
        },
        LodLevel {
            index: 2,
            name: "Low".to_string(),
            target_triangles: 2000,
            max_triangles: Some(4000),
            branch_levels: 1,
            leaf_geometry: LeafGeometry::Billboard,
            leaf_reduction: 0.2,
            ring_resolution: Some([4, 3, 3, 3]),
            screen_height: 0.03,
            crown_impostor: true,
        },
    ]
}

/// Generate mobile-optimized LOD levels.
fn generate_mobile_lods() -> Vec<LodLevel> {
    vec![
        LodLevel {
            index: 0,
            name: "High".to_string(),
            target_triangles: 8000,
            max_triangles: Some(12000),
            branch_levels: 2,
            leaf_geometry: LeafGeometry::CrossBillboard,
            leaf_reduction: 0.7,
            ring_resolution: Some([6, 4, 3, 3]),
            screen_height: 0.25,
            crown_impostor: false,
        },
        LodLevel {
            index: 1,
            name: "Medium".to_string(),
            target_triangles: 3000,
            max_triangles: Some(5000),
            branch_levels: 2,
            leaf_geometry: LeafGeometry::Billboard,
            leaf_reduction: 0.4,
            ring_resolution: Some([4, 3, 3, 3]),
            screen_height: 0.08,
            crown_impostor: true,
        },
        LodLevel {
            index: 2,
            name: "Low".to_string(),
            target_triangles: 800,
            max_triangles: Some(1500),
            branch_levels: 1,
            leaf_geometry: LeafGeometry::None,
            leaf_reduction: 0.0,
            ring_resolution: Some([3, 3, 3, 3]),
            screen_height: 0.02,
            crown_impostor: true,
        },
    ]
}

/// Generate minimal LOD levels.
fn generate_minimal_lods() -> Vec<LodLevel> {
    vec![
        LodLevel {
            index: 0,
            name: "Main".to_string(),
            target_triangles: 4000,
            max_triangles: Some(6000),
            branch_levels: 2,
            leaf_geometry: LeafGeometry::Billboard,
            leaf_reduction: 0.5,
            ring_resolution: Some([4, 3, 3, 3]),
            screen_height: 0.15,
            crown_impostor: true,
        },
        LodLevel {
            index: 1,
            name: "Low".to_string(),
            target_triangles: 500,
            max_triangles: Some(1000),
            branch_levels: 1,
            leaf_geometry: LeafGeometry::None,
            leaf_reduction: 0.0,
            ring_resolution: Some([3, 3, 3, 3]),
            screen_height: 0.02,
            crown_impostor: true,
        },
    ]
}

/// Generate open-world forest optimized LOD levels.
fn generate_open_world_lods() -> Vec<LodLevel> {
    vec![
        LodLevel {
            index: 0,
            name: "Near".to_string(),
            target_triangles: 8000,
            max_triangles: Some(10000),
            branch_levels: 4,
            leaf_geometry: LeafGeometry::CrossBillboard,
            leaf_reduction: 1.0,
            ring_resolution: Some([20, 14, 8, 5]),
            screen_height: 0.25,
            crown_impostor: false,
        },
        LodLevel {
            index: 1,
            name: "Medium".to_string(),
            target_triangles: 3000,
            max_triangles: Some(4000),
            branch_levels: 3,
            leaf_geometry: LeafGeometry::Billboard,
            leaf_reduction: 0.5,
            ring_resolution: Some([12, 8, 5, 4]),
            screen_height: 0.08,
            crown_impostor: false,
        },
        LodLevel {
            index: 2,
            name: "Far".to_string(),
            target_triangles: 800,
            max_triangles: Some(1200),
            branch_levels: 2,
            leaf_geometry: LeafGeometry::Billboard,
            leaf_reduction: 0.2,
            ring_resolution: Some([8, 5, 4, 3]),
            screen_height: 0.03,
            crown_impostor: false,
        },
        LodLevel {
            index: 3,
            name: "Distant".to_string(),
            target_triangles: 200,
            max_triangles: Some(400),
            branch_levels: 1,
            leaf_geometry: LeafGeometry::None,
            leaf_reduction: 0.0,
            ring_resolution: Some([4, 3, 3, 3]),
            screen_height: 0.01,
            crown_impostor: true,
        },
    ]
}

/// Generate hero tree LOD levels for prominent single trees.
fn generate_hero_tree_lods() -> Vec<LodLevel> {
    vec![
        LodLevel {
            index: 0,
            name: "Hero".to_string(),
            target_triangles: 25000,
            max_triangles: Some(35000),
            branch_levels: 4,
            leaf_geometry: LeafGeometry::Polygon,
            leaf_reduction: 1.0,
            ring_resolution: Some([32, 24, 16, 10]),
            screen_height: 0.4,
            crown_impostor: false,
        },
        LodLevel {
            index: 1,
            name: "Medium".to_string(),
            target_triangles: 12000,
            max_triangles: Some(16000),
            branch_levels: 4,
            leaf_geometry: LeafGeometry::CrossBillboard,
            leaf_reduction: 0.8,
            ring_resolution: Some([24, 16, 10, 6]),
            screen_height: 0.15,
            crown_impostor: false,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINIMAL_TOML: &str = r#"
[species]
name = "Test Tree"

[trunk]
height = 5.0
"#;

    const FULL_OAK_TOML: &str = r#"
[species]
name = "Oak"
scientific = "Quercus robur"
latin = "Quercus robur"
biome = "temperate"
tags = ["broadleaf", "deciduous"]

[generator]
family = "weber_penn"
notes = "Broadleaf tree path."

[trunk]
height = 6.0
height_variance = 0.15
radius = 0.45
taper = 0.75
curve = 8.0
curve_variance = 4.0
curve_back = 3.0
segments = 8

[branches.level1]
count = 6
count_variance = 2
length = 4.5
length_variance = 0.25
radius_ratio = 0.55
radius_model = "pipe"
pipe_exponent = 2.0
taper = 0.6
taper_profile = "smooth"
angle = 45.0
angle_variance = 20.0
rotation = 137.5
gravity = -0.15
curve = 25.0
curve_variance = 10.0
segments = 6

[branches.level2]
count = 4
count_variance = 1
length = 2.5
length_variance = 0.3
radius_ratio = 0.5
angle = 50.0
angle_variance = 15.0
rotation = 137.5
gravity = -0.1
curve = 15.0
curve_variance = 8.0
segments = 4

[branches.level3]
count = 3
count_variance = 1
length = 1.0
length_variance = 0.4
radius_ratio = 0.4
angle = 55.0
angle_variance = 10.0
rotation = 137.5
gravity = -0.05
curve = 10.0
curve_variance = 5.0
segments = 2

[crown]
shape = "spherical"
offset = 0.35
density = 1.0
width_ratio = 1.2

[leaves]
count = 3000
min_level = 2
size = 0.12
size_variance = 0.25
distribution = "both"
geometry = "cross_billboard"

[textures]
bark_prompt = "Rough oak bark with deep fissures"
leaf_prompt = "Oak leaf with rounded lobes"

[materials]
bark = "oak_bark"
foliage = "oak_leaf"
notes = "Placeholders only; texture/PBR pipeline is parked."

[[control_groups]]
key = "shape"
label = "Shape"

[[control_groups.controls]]
key = "height"
label = "Height"
parameter = "trunk.height"
min = 3.0
max = 20.0
step = 0.1

[lod]
preset = "balanced"

[platform]
target = "modern_pc"
"#;

    #[test]
    fn test_parse_minimal_toml() {
        let species = Species::from_toml(MINIMAL_TOML).unwrap();
        assert_eq!(species.species.name, "Test Tree");
        assert_eq!(species.trunk.height, 5.0);
        // Check defaults
        assert_eq!(species.trunk.radius, default_trunk_radius());
        assert_eq!(species.crown.shape, CrownShape::Spherical);
        assert_eq!(species.leaves.count, default_leaf_count());
    }

    #[test]
    fn test_parse_full_oak_toml() {
        let species = Species::from_toml(FULL_OAK_TOML).unwrap();

        // Species info
        assert_eq!(species.species.name, "Oak");
        assert_eq!(species.species.scientific, "Quercus robur");
        assert_eq!(species.species.latin, "Quercus robur");
        assert_eq!(species.species.biome, "temperate");
        assert_eq!(species.species.tags, vec!["broadleaf", "deciduous"]);
        assert_eq!(species.latin_name(), "Quercus robur");
        assert_eq!(species.generator.family, GeneratorFamily::WeberPenn);

        // Trunk
        assert_eq!(species.trunk.height, 6.0);
        assert_eq!(species.trunk.height_variance, 0.15);
        assert_eq!(species.trunk.radius, 0.45);
        assert_eq!(species.trunk.segments, 8);

        // Branches
        let level1 = species.get_branch_level(1).unwrap();
        assert_eq!(level1.count, 6);
        assert_eq!(level1.length, 4.5);
        assert_eq!(level1.rotation, 137.5);
        assert_eq!(level1.radius_model, BranchRadiusModel::Pipe);
        assert_eq!(level1.pipe_exponent, 2.0);
        assert_eq!(level1.taper, 0.6);
        assert_eq!(level1.taper_profile, TaperProfile::Smooth);

        let level2 = species.get_branch_level(2).unwrap();
        assert_eq!(level2.count, 4);
        assert_eq!(level2.radius_model, BranchRadiusModel::Ratio);
        assert_eq!(level2.taper_profile, TaperProfile::Compound);

        let level3 = species.get_branch_level(3).unwrap();
        assert_eq!(level3.count, 3);

        // Crown
        assert_eq!(species.crown.shape, CrownShape::Spherical);
        assert_eq!(species.crown.offset, 0.35);
        assert_eq!(species.crown.width_ratio, 1.2);

        // Leaves
        assert_eq!(species.leaves.count, 3000);
        assert_eq!(species.leaves.distribution, LeafDistribution::Both);
        assert_eq!(species.leaves.geometry, LeafGeometry::CrossBillboard);

        // Textures
        assert!(species.textures.bark_prompt.contains("oak bark"));

        // Material placeholders and controls
        assert_eq!(species.materials.bark, "oak_bark");
        assert_eq!(species.materials.foliage, "oak_leaf");
        assert_eq!(species.control_groups.len(), 1);
        assert_eq!(
            species.control_groups[0].controls[0].parameter,
            "trunk.height"
        );

        // LOD
        assert_eq!(species.lod.preset, LodPreset::Balanced);

        // Platform
        assert_eq!(species.platform.target, PlatformTarget::ModernPc);
    }

    #[test]
    fn test_crown_shapes() {
        let toml = |shape| {
            format!(
                r#"
[species]
name = "Test"
[trunk]
[crown]
shape = "{shape}"
"#
            )
        };

        assert_eq!(
            Species::from_toml(&toml("spherical")).unwrap().crown.shape,
            CrownShape::Spherical
        );
        assert_eq!(
            Species::from_toml(&toml("conical")).unwrap().crown.shape,
            CrownShape::Conical
        );
        assert_eq!(
            Species::from_toml(&toml("hemispherical"))
                .unwrap()
                .crown
                .shape,
            CrownShape::Hemispherical
        );
        assert_eq!(
            Species::from_toml(&toml("flame")).unwrap().crown.shape,
            CrownShape::Flame
        );
        assert_eq!(
            Species::from_toml(&toml("columnar")).unwrap().crown.shape,
            CrownShape::Columnar
        );
    }

    #[test]
    fn test_leaf_distributions() {
        let toml = |dist| {
            format!(
                r#"
[species]
name = "Test"
[trunk]
[leaves]
distribution = "{dist}"
"#
            )
        };

        assert_eq!(
            Species::from_toml(&toml("endpoint"))
                .unwrap()
                .leaves
                .distribution,
            LeafDistribution::Endpoint
        );
        assert_eq!(
            Species::from_toml(&toml("along_branch"))
                .unwrap()
                .leaves
                .distribution,
            LeafDistribution::AlongBranch
        );
        assert_eq!(
            Species::from_toml(&toml("both"))
                .unwrap()
                .leaves
                .distribution,
            LeafDistribution::Both
        );
    }

    #[test]
    fn test_leaf_geometries() {
        let toml = |geom| {
            format!(
                r#"
[species]
name = "Test"
[trunk]
[leaves]
geometry = "{geom}"
"#
            )
        };

        assert_eq!(
            Species::from_toml(&toml("polygon"))
                .unwrap()
                .leaves
                .geometry,
            LeafGeometry::Polygon
        );
        assert_eq!(
            Species::from_toml(&toml("cross_billboard"))
                .unwrap()
                .leaves
                .geometry,
            LeafGeometry::CrossBillboard
        );
        assert_eq!(
            Species::from_toml(&toml("billboard"))
                .unwrap()
                .leaves
                .geometry,
            LeafGeometry::Billboard
        );
        assert_eq!(
            Species::from_toml(&toml("none")).unwrap().leaves.geometry,
            LeafGeometry::None
        );
    }

    #[test]
    fn test_lod_presets() {
        let toml = |preset| {
            format!(
                r#"
[species]
name = "Test"
[trunk]
[lod]
preset = "{preset}"
"#
            )
        };

        assert_eq!(
            Species::from_toml(&toml("ultra")).unwrap().lod.preset,
            LodPreset::Ultra
        );
        assert_eq!(
            Species::from_toml(&toml("high_quality"))
                .unwrap()
                .lod
                .preset,
            LodPreset::HighQuality
        );
        assert_eq!(
            Species::from_toml(&toml("balanced")).unwrap().lod.preset,
            LodPreset::Balanced
        );
        assert_eq!(
            Species::from_toml(&toml("mobile")).unwrap().lod.preset,
            LodPreset::Mobile
        );
        assert_eq!(
            Species::from_toml(&toml("minimal")).unwrap().lod.preset,
            LodPreset::Minimal
        );
    }

    #[test]
    fn test_generator_family_metadata() {
        let toml = r#"
[species]
name = "Joshua Prototype"
latin = "Yucca brevifolia"
biome = "desert"
tags = ["rosette", "desert"]

[generator]
family = "dichotomous"

[trunk]
"#;

        let species = Species::from_toml(toml).unwrap();
        assert_eq!(species.generator.family, GeneratorFamily::Dichotomous);
        assert_eq!(species.latin_name(), "Yucca brevifolia");
        assert_eq!(species.species.biome, "desert");
    }

    #[test]
    fn test_invalid_generator_family_errors() {
        let toml = r#"
[species]
name = "Invalid"

[generator]
family = "space_magic"

[trunk]
"#;

        let err = Species::from_toml(toml).unwrap_err().to_string();
        assert!(err.contains("space_magic"));
    }

    #[test]
    fn test_platform_targets() {
        let toml = |target| {
            format!(
                r#"
[species]
name = "Test"
[trunk]
[platform]
target = "{target}"
"#
            )
        };

        assert_eq!(
            Species::from_toml(&toml("modern_pc"))
                .unwrap()
                .platform
                .target,
            PlatformTarget::ModernPc
        );
        assert_eq!(
            Species::from_toml(&toml("mobile")).unwrap().platform.target,
            PlatformTarget::Mobile
        );
        assert_eq!(
            Species::from_toml(&toml("switch")).unwrap().platform.target,
            PlatformTarget::Switch
        );
        assert_eq!(
            Species::from_toml(&toml("quest")).unwrap().platform.target,
            PlatformTarget::Quest
        );
        assert_eq!(
            Species::from_toml(&toml("web")).unwrap().platform.target,
            PlatformTarget::Web
        );
        assert_eq!(
            Species::from_toml(&toml("universal"))
                .unwrap()
                .platform
                .target,
            PlatformTarget::Universal
        );
    }

    #[test]
    fn test_get_branch_level() {
        let species = Species::from_toml(FULL_OAK_TOML).unwrap();

        // Level 0 (trunk) returns None
        assert!(species.get_branch_level(0).is_none());

        // Levels 1-3 return Some
        assert!(species.get_branch_level(1).is_some());
        assert!(species.get_branch_level(2).is_some());
        assert!(species.get_branch_level(3).is_some());

        // Level 4+ returns None
        assert!(species.get_branch_level(4).is_none());
    }

    #[test]
    fn test_get_lod_levels_from_preset() {
        let species = Species::from_toml(MINIMAL_TOML).unwrap();
        let lods = species.get_lod_levels();

        // Balanced preset should have 3 levels
        assert_eq!(lods.len(), 3);
        assert_eq!(lods[0].index, 0);
        assert_eq!(lods[1].index, 1);
        assert_eq!(lods[2].index, 2);
    }

    #[test]
    fn test_custom_lod_levels() {
        let toml = r#"
[species]
name = "Test"

[trunk]

[lod]
preset = "custom"

[[lod.levels]]
index = 0
name = "Custom High"
target_triangles = 15000
branch_levels = 3

[[lod.levels]]
index = 1
name = "Custom Low"
target_triangles = 2000
branch_levels = 1
crown_impostor = true
"#;

        let species = Species::from_toml(toml).unwrap();
        let lods = species.get_lod_levels();

        assert_eq!(lods.len(), 2);
        assert_eq!(lods[0].name, "Custom High");
        assert_eq!(lods[0].target_triangles, 15000);
        assert_eq!(lods[1].name, "Custom Low");
        assert!(lods[1].crown_impostor);
    }

    #[test]
    fn test_default_values() {
        let toml = r#"
[species]
name = "Defaults Test"

[trunk]
"#;

        let species = Species::from_toml(toml).unwrap();

        // Trunk defaults
        assert_eq!(species.trunk.height, 8.0);
        assert_eq!(species.trunk.radius, 0.45);
        assert_eq!(species.trunk.taper, 0.75);
        assert_eq!(species.trunk.taper_profile, TaperProfile::Linear);
        assert_eq!(species.trunk.segments, 8);

        // Crown defaults
        assert_eq!(species.crown.shape, CrownShape::Spherical);
        assert_eq!(species.crown.offset, 0.35);
        assert_eq!(species.crown.density, 1.0);

        // Leaf defaults
        assert_eq!(species.leaves.count, 2000);
        assert_eq!(species.leaves.min_level, 2);
        assert_eq!(species.leaves.size, 0.12);
        assert_eq!(species.leaves.geometry, LeafGeometry::CrossBillboard);

        // Platform defaults
        assert_eq!(species.platform.target, PlatformTarget::ModernPc);
    }

    #[test]
    fn test_parse_error_invalid_toml() {
        let invalid = "this is not valid toml {{{{";
        assert!(Species::from_toml(invalid).is_err());
    }

    #[test]
    fn test_parse_error_missing_required() {
        // Missing [species] section
        let missing_species = r#"
[trunk]
height = 5.0
"#;
        assert!(Species::from_toml(missing_species).is_err());

        // Missing name in species
        let missing_name = r#"
[species]
scientific = "Test"
[trunk]
"#;
        assert!(Species::from_toml(missing_name).is_err());
    }

    #[test]
    fn test_species_error_display() {
        let io_err = SpeciesError::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "file not found",
        ));
        assert!(io_err.to_string().contains("IO error"));

        let species_err = Species::from_toml("invalid").unwrap_err();
        assert!(matches!(species_err, SpeciesError::Parse(_)));
        assert!(species_err.to_string().contains("Parse error"));
    }

    #[test]
    fn test_validate_rejects_nonpositive_dimensions() {
        let toml = r#"
[species]
name = "Neg2"

[trunk]
height = 0.0
radius = -1.0
segments = 3
"#;
        let err = Species::from_toml(toml).unwrap_err();
        let SpeciesError::Validation(fields) = err else {
            panic!("expected validation error, got {err:?}");
        };
        let paths: Vec<&str> = fields.iter().map(|f| f.field.as_str()).collect();
        assert!(paths.contains(&"trunk.height"));
        assert!(paths.contains(&"trunk.radius"));
    }

    #[test]
    fn test_validate_rejects_out_of_range_and_nonfinite() {
        let toml = r#"
[species]
name = "Bad Ranges"

[trunk]
height = 5.0
height_variance = 1.5
radius = 0.3

[crown]
offset = 2.0

[leaves]
size = nan
up_influence = -1.5
"#;
        let err = Species::from_toml(toml).unwrap_err();
        let SpeciesError::Validation(fields) = err else {
            panic!("expected validation error, got {err:?}");
        };
        let paths: Vec<&str> = fields.iter().map(|f| f.field.as_str()).collect();
        for expected in [
            "trunk.height_variance",
            "crown.offset",
            "leaves.size",
            "leaves.up_influence",
        ] {
            assert!(paths.contains(&expected), "missing {expected} in {paths:?}");
        }
    }

    #[test]
    fn test_validate_rejects_zero_segments_and_lod_violations() {
        let toml = r#"
[species]
name = "ZeroSeg"

[trunk]
height = 5.0
radius = 0.3
segments = 0

[branches.level1]
count = 0
length = 2.0
segments = 4

[[lod.levels]]
index = 0
target_triangles = 1000
leaf_reduction = 1.5
"#;
        let err = Species::from_toml(toml).unwrap_err();
        let SpeciesError::Validation(fields) = err else {
            panic!("expected validation error, got {err:?}");
        };
        let paths: Vec<&str> = fields.iter().map(|f| f.field.as_str()).collect();
        for expected in [
            "trunk.segments",
            "branches.level1.count",
            "lod.levels[0].leaf_reduction",
        ] {
            assert!(paths.contains(&expected), "missing {expected} in {paths:?}");
        }
    }

    const STATEFUL_TOML: &str = r#"
[species]
name = "Seasonal"

[trunk]
height = 5.0

[branches.level1]
count = 6
length = 2.0

[leaves]
count = 2000
size = 0.5

[inflorescence]
kind = "cluster"
count = 0
color = [0.6, 0.5, 0.9]

[states.flowering]
"species.name" = "ignored literal key"
leaves.count = 200
inflorescence.count = 900

[states.bare]
species.name = "Seasonal (bare)"
leaves.count = 0
"#;

    #[test]
    fn test_states_overlay_merges_tables_and_replaces_values() {
        let base = Species::from_toml(STATEFUL_TOML).unwrap();
        assert_eq!(base.leaves.count, 2000);
        assert_eq!(base.state_names(), vec!["bare", "flowering"]);
        assert_eq!(base.inflorescence.as_ref().unwrap().count, 0);

        let flowering = Species::from_toml_with_state(STATEFUL_TOML, Some("flowering")).unwrap();
        assert_eq!(flowering.leaves.count, 200);
        // Untouched keys of a merged table survive.
        assert_eq!(flowering.leaves.size, 0.5);
        let inf = flowering.inflorescence.as_ref().unwrap();
        assert_eq!(inf.count, 900);
        assert_eq!(inf.kind, InflorescenceKind::Cluster);
        assert_eq!(inf.color, [0.6, 0.5, 0.9]);
        assert_eq!(flowering.species.name, "Seasonal");

        let bare = Species::from_toml_with_state(STATEFUL_TOML, Some("bare")).unwrap();
        assert_eq!(bare.leaves.count, 0);
        assert_eq!(bare.species.name, "Seasonal (bare)");

        assert_eq!(
            Species::from_toml_with_state(STATEFUL_TOML, None)
                .unwrap()
                .leaves
                .count,
            2000
        );
    }

    #[test]
    fn test_unknown_state_lists_the_available_ones() {
        let err = Species::from_toml_with_state(STATEFUL_TOML, Some("autumn")).unwrap_err();
        let SpeciesError::Validation(fields) = err else {
            panic!("expected validation error, got {err:?}");
        };
        assert_eq!(fields[0].field, "states.autumn");
        assert!(fields[0].message.contains("bare, flowering"));

        let err = Species::from_toml_with_state(MINIMAL_TOML, Some("any")).unwrap_err();
        assert!(err.to_string().contains("defines no states"));
    }

    #[test]
    fn test_state_overlay_is_validated() {
        let toml = r#"
[species]
name = "Bad State"
[trunk]
height = 5.0
[states.broken]
trunk.height = -1.0
"#;
        assert!(Species::from_toml(toml).is_ok());
        let err = Species::from_toml_with_state(toml, Some("broken")).unwrap_err();
        assert!(err.to_string().contains("trunk.height"));
    }

    #[test]
    fn test_new_enum_values_parse() {
        for shape in ["sickle", "banksia", "bipinnate", "branchlet"] {
            let toml = format!(
                "[species]\nname = \"T\"\n[trunk]\n[leaves]\nshape = \"{shape}\"\n[textures]\nleaf_shape = \"{shape}\"\n"
            );
            let species = Species::from_toml(&toml).unwrap();
            assert_eq!(species.leaves.shape, species.textures.leaf_shape);
            assert!(species.leaves.shape.recommended_resolution() >= 8);
        }
        for (style, expected) in [
            ("stringy", BarkStyle::Stringy),
            ("tessellated", BarkStyle::Tessellated),
            ("patchy", BarkStyle::Patchy),
            ("papery", BarkStyle::Papery),
        ] {
            let toml =
                format!("[species]\nname = \"T\"\n[trunk]\n[textures]\nbark_style = \"{style}\"\n");
            assert_eq!(
                Species::from_toml(&toml).unwrap().textures.bark_style,
                expected
            );
        }
        let rosette = Species::from_toml(
            "[species]\nname = \"R\"\n[generator]\nfamily = \"rosette\"\n[trunk]\n",
        )
        .unwrap();
        assert_eq!(rosette.generator.family, GeneratorFamily::Rosette);
        assert!(rosette.uses_foliage_atlas());
    }

    #[test]
    fn test_validate_rejects_bad_layer_and_inflorescence_values() {
        let toml = r#"
[species]
name = "Bad Layers"

[trunk]
height = 5.0
buttress = 9.0
char_height = -1.0
char_strength = 2.0

[textures]
bark_kino = 1.5
bark_patch_colors = [[0.5, 0.5, 2.0], [0.1, 0.1, 0.1], [0.1, 0.1, 0.1], [0.1, 0.1, 0.1], [0.1, 0.1, 0.1]]

[inflorescence]
length = 0.0
aged_fraction = 1.5
offset = -0.1
color = [1.5, 0.0, 0.0]
"#;
        let err = Species::from_toml(toml).unwrap_err();
        let SpeciesError::Validation(fields) = err else {
            panic!("expected validation error, got {err:?}");
        };
        let paths: Vec<&str> = fields.iter().map(|f| f.field.as_str()).collect();
        for expected in [
            "trunk.buttress",
            "trunk.char_height",
            "trunk.char_strength",
            "textures.bark_kino",
            "textures.bark_patch_colors",
            "textures.bark_patch_colors[0][2]",
            "inflorescence.length",
            "inflorescence.aged_fraction",
            "inflorescence.offset",
            "inflorescence.color[0]",
        ] {
            assert!(paths.contains(&expected), "missing {expected} in {paths:?}");
        }
    }

    #[test]
    fn test_new_fields_are_not_serialized_at_their_defaults() {
        // Existing documents must serialize exactly as before the new fields existed.
        let species = Species::from_toml(FULL_OAK_TOML).unwrap();
        let value = serde_json::to_value(&species).unwrap();
        for key in ["rosette", "inflorescence", "states"] {
            assert!(
                value.get(key).is_none(),
                "{key} serialized for a plain species"
            );
        }
        for key in ["buttress", "char_height", "char_strength"] {
            assert!(value["trunk"].get(key).is_none(), "trunk.{key} serialized");
        }
        for key in ["bark_patch_colors", "bark_kino"] {
            assert!(
                value["textures"].get(key).is_none(),
                "textures.{key} serialized"
            );
        }
    }
}
