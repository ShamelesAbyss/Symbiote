use crate::observatory_metrics::{self, EntityInspection, ObservatoryExport, ObservatoryHistory};
use crate::observer::ObserverState;
use crate::{
    automata::CellularAutomata,
    cathedral_lineage::CathedralLineage,
    cluster::{ClusterEvents, ClusterTracker},
    colony_history::{ColonyHistory, ColonyId, ColonyObservation, SpeciesTransition},
    density::DensitySnapshot,
    ecology::Ecology,
    field::{FieldConfig, PatternField},
    gaia::{Gaia, GaiaSample, GaiaScenario, GaiaStage},
    life::AxiomLattice,
    lineage::{EntityId, LineageLedger},
    memory::MemoryBank,
    morphology::{BudCandidate, CathedralInput, Morphology, MorphologyInput, MorphologyRole},
    multiverse::{ExperimentSpec, NativeMetrics},
    particle::{Genome, Particle, RareTrait, Tribe},
    pattern::{PatternKind, PatternMotion, PatternSignature},
    sim::{
        apply_axiom_imprint, build_rule_matrix, child_from, fused_child,
        lineage_axiom_imprint_strength, mutate_rules, scale_axiom_imprint, step_particles,
        step_particles_reference, RuleMatrix,
    },
    smarticles::SmarticleField,
    species::{derive_archetype, Archetype, SpeciesBank},
    symbiosis::{self, SymbiosisInput, SymbiosisStats},
    symbiosis_field::{FieldPoint, ResourceRequest, SymbiosisField},
    tree::TreeProfile,
};

use rand::{rngs::StdRng, Rng, SeedableRng};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, VecDeque},
    path::Path,
};

const ECOSYSTEM_PATH: &str = "memory/ecosystem_state.json";
const ECOSYSTEM_SCHEMA_PATH: &str = "memory/ecosystem_schema.txt";
const ECOSYSTEM_SCHEMA_VERSION: &str = "trunk-root-v1";
// Use a distinct prefix so legacy data is never overwritten or included in generation rotation.
const CHRONICLE_PATH: &str = "memory/chronicle/ecosystem.json";

pub const TRIBE_COUNT: usize = Tribe::COUNT;
pub const PARTICLE_COUNT: usize = 576;
pub const MAX_PARTICLES: usize = 1760;
pub const MIN_PARTICLES: usize = 256;
const DISPERSAL_WARMUP_TICKS: u64 = 200;
const REPRODUCTION_WARMUP_TICKS: u64 = 400;
const STRUCTURE_WARMUP_TICKS: u64 = 660;

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Environment {
    Calm,
    Bloom,
    Hunger,
    Storm,
    Drift,
}

impl Environment {
    pub fn name(self) -> &'static str {
        match self {
            Self::Calm => "calm",
            Self::Bloom => "bloom",
            Self::Hunger => "hunger",
            Self::Storm => "storm",
            Self::Drift => "drift",
        }
    }

    pub fn force_mult(self) -> f32 {
        match self {
            Self::Calm => 1.0,
            Self::Bloom => 0.92,
            Self::Hunger => 1.25,
            Self::Storm => 1.45,
            Self::Drift => 0.86,
        }
    }

    pub fn hunger_mult(self) -> f32 {
        match self {
            Self::Calm => 1.0,
            Self::Bloom => 0.5,
            Self::Hunger => 1.9,
            Self::Storm => 1.18,
            Self::Drift => 0.92,
        }
    }

    pub fn perception_mult(self) -> f32 {
        match self {
            Self::Calm => 1.0,
            Self::Bloom => 1.18,
            Self::Hunger => 0.9,
            Self::Storm => 0.82,
            Self::Drift => 1.28,
        }
    }
}

struct ArchetypeLookup {
    species: HashMap<u64, Archetype>,
    clusters: HashMap<u64, Archetype>,
}

impl ArchetypeLookup {
    fn for_particle(&self, particle: &Particle) -> Option<Archetype> {
        particle
            .cluster_id
            .and_then(|id| self.clusters.get(&id).copied())
            .or_else(|| {
                particle
                    .species_id
                    .and_then(|id| self.species.get(&id).copied())
            })
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct MorphologyState {
    enabled: bool,
    graph: Morphology,
}

fn deserialize_morphology<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<MorphologyState>, D::Error> {
    // Missing is legal in v2; an explicit null is not a graph in any version.
    MorphologyState::deserialize(deserializer).map(Some)
}

#[derive(Clone, Copy, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SymbiosisTurn {
    pub turn: u64,
    pub relations: SymbiosisStats,
    pub nutrient_start: f64,
    pub nutrient_abiotic_source: f64,
    pub nutrient_recycled_energy: f64,
    pub nutrient_consumed: f64,
    pub nutrient_end: f64,
    pub signal_start: f64,
    pub signal_emitted: f64,
    pub signal_decay: f64,
    pub signal_end: f64,
    pub particle_energy_start: f64,
    pub particle_energy_end: f64,
    pub uptake_energy: f64,
    pub signal_biased_requests: usize,
    pub uptake_conversion_loss: f64,
    pub rounding_residual: f64,
}

impl SymbiosisTurn {
    fn validate(&self, age: u64) -> anyhow::Result<()> {
        self.relations
            .validate_snapshot()
            .map_err(|error| anyhow::anyhow!("invalid Symbiosis interactions: {error}"))?;
        anyhow::ensure!(
            self.turn > 0 && self.turn <= age && self.signal_biased_requests <= MAX_PARTICLES,
            "Symbiosis turn outside world age"
        );
        let nonnegative = [
            self.nutrient_start,
            self.nutrient_abiotic_source,
            self.nutrient_recycled_energy,
            self.nutrient_consumed,
            self.nutrient_end,
            self.signal_start,
            self.signal_emitted,
            self.signal_decay,
            self.signal_end,
            self.uptake_energy,
            self.uptake_conversion_loss,
        ];
        anyhow::ensure!(
            nonnegative
                .into_iter()
                .all(|value| value.is_finite() && (0.0..=100_000.0).contains(&value))
                && self.particle_energy_start.is_finite()
                && self.particle_energy_end.is_finite()
                && self.rounding_residual.is_finite(),
            "invalid Symbiosis ledger numbers"
        );
        anyhow::ensure!(
            (self.nutrient_start + self.nutrient_abiotic_source + self.nutrient_recycled_energy
                - self.nutrient_consumed
                - self.nutrient_end)
                .abs()
                <= 1e-6,
            "Symbiosis nutrient ledger does not balance"
        );
        anyhow::ensure!(
            (self.signal_start + self.signal_emitted - self.signal_decay - self.signal_end).abs()
                <= 1e-6,
            "Symbiosis signal ledger does not balance"
        );
        let model = self.uptake_energy
            - self.nutrient_recycled_energy
            - f64::from(self.relations.conversion_loss)
            - f64::from(self.relations.maintenance_loss);
        anyhow::ensure!(
            (self.uptake_energy + self.uptake_conversion_loss - self.nutrient_consumed).abs()
                <= 1e-6
                && (self.particle_energy_end
                    - self.particle_energy_start
                    - model
                    - self.rounding_residual)
                    .abs()
                    <= 1e-6
                && self.rounding_residual.abs() <= 0.08,
            "Symbiosis particle energy ledger does not balance"
        );
        Ok(())
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SymbiosisState {
    enabled: bool,
    field: SymbiosisField,
    last: Option<SymbiosisTurn>,
}

impl SymbiosisState {
    fn new() -> Self {
        Self {
            enabled: true,
            field: SymbiosisField::new(24, 12).expect("fixed valid dimensions"),
            last: None,
        }
    }
}

fn deserialize_symbiosis<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<SymbiosisState>, D::Error> {
    SymbiosisState::deserialize(deserializer).map(Some)
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CathedralState {
    enabled: bool,
    last_observed: Option<u64>,
    bodies: Vec<crate::morphology::CathedralBody>,
    ledger: CathedralLineage,
    last_bud: Option<CathedralBud>,
}

impl CathedralState {
    fn new() -> Self {
        Self {
            enabled: true,
            ..Self::default()
        }
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CathedralBud {
    tick: u64,
    parent: EntityId,
    child: EntityId,
    energy_debit: f32,
    energy_inherited: f32,
}

fn deserialize_cathedral<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<CathedralState>, D::Error> {
    CathedralState::deserialize(deserializer).map(Some)
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct GaiaTurn {
    world_tick: u64,
    field_tick: u64,
    affected: usize,
    hazard_exposed: usize,
    stressed: usize,
    applied_current: f64,
    upkeep_energy_spent: f64,
}

impl GaiaTurn {
    fn validate(&self, world_tick: u64, stage: GaiaStage) -> anyhow::Result<()> {
        anyhow::ensure!(
            self.world_tick > 0
                && self.world_tick <= world_tick
                && self.field_tick == stage.tick
                && self.field_tick > 0
                && self.field_tick <= self.world_tick
                && self.affected <= MAX_PARTICLES
                && self.hazard_exposed <= self.affected
                && self.stressed <= self.affected,
            "Gaia ledger counters do not match the field"
        );
        anyhow::ensure!(
            (0.0..=f64::from(self.affected as u32) * 0.003).contains(&self.applied_current)
                && (0.0..=f64::from(self.affected as u32) * 0.101)
                    .contains(&self.upkeep_energy_spent),
            "Gaia ledger contains invalid pressure accounting"
        );
        Ok(())
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct GaiaSlot {
    field: Gaia,
    last: Option<GaiaTurn>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct GaiaState {
    enabled: bool,
    scenario: GaiaScenario,
    slots: [Option<GaiaSlot>; 3],
}

fn gaia_index(scenario: GaiaScenario) -> usize {
    match scenario {
        GaiaScenario::Temperate => 0,
        GaiaScenario::Arid => 1,
        GaiaScenario::Estuary => 2,
    }
}

impl GaiaState {
    fn new(seed: u64, scenario: GaiaScenario) -> Self {
        let mut state = Self {
            enabled: true,
            scenario,
            slots: [None, None, None],
        };
        state.select(seed, scenario);
        state
    }

    fn select(&mut self, seed: u64, scenario: GaiaScenario) {
        self.scenario = scenario;
        self.slots[gaia_index(scenario)].get_or_insert_with(|| GaiaSlot {
            field: Gaia::new(seed, scenario),
            last: None,
        });
    }

    fn slot(&self) -> Option<&GaiaSlot> {
        self.slots[gaia_index(self.scenario)].as_ref()
    }

    fn validate(&self, world_tick: u64) -> anyhow::Result<()> {
        anyhow::ensure!(self.slot().is_some(), "missing selected Gaia field");
        for (index, slot) in self
            .slots
            .iter()
            .enumerate()
            .filter_map(|(i, s)| Some((i, s.as_ref()?)))
        {
            slot.field
                .validate_snapshot()
                .map_err(|error| anyhow::anyhow!("invalid Gaia field: {error}"))?;
            let stage = slot.field.stage();
            anyhow::ensure!(
                gaia_index(stage.scenario) == index,
                "Gaia field stored in wrong scenario slot"
            );
            if let Some(last) = slot.last {
                last.validate(world_tick, stage)?;
            } else {
                anyhow::ensure!(
                    stage.tick == 0,
                    "Gaia field advanced without a pressure ledger"
                );
            }
        }
        Ok(())
    }
}

fn deserialize_gaia<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<GaiaState>, D::Error> {
    GaiaState::deserialize(deserializer).map(Some)
}

#[derive(Serialize, Deserialize)]
struct EcosystemState {
    particles: Vec<Particle>,
    rules: RuleMatrix,
    clusters: ClusterTracker,
    species_bank: SpeciesBank,
    ecology: Ecology,
    substrate: CellularAutomata,
    memory: MemoryBank,
    seed: u64,
    age: u64,
    generation: u64,
    tick_ms: u64,
    environment: Environment,
    events: Vec<String>,
    #[serde(default)]
    smarticle_field: Option<SmarticleField>,
    #[serde(default)]
    pattern_field: Option<PatternField>,
    #[serde(default)]
    axiom_lattice: Option<AxiomLattice>,
    #[serde(default)]
    lineage: Option<LineageLedger>,
    #[serde(default)]
    colony_history: Option<ColonyHistory>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_morphology"
    )]
    morphology: Option<MorphologyState>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_symbiosis"
    )]
    symbiosis: Option<SymbiosisState>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_cathedral"
    )]
    cathedral: Option<CathedralState>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_gaia"
    )]
    gaia: Option<GaiaState>,
}

impl crate::chronicle_schema::ArchiveState for EcosystemState {
    fn has_gaia(&self) -> bool {
        self.gaia.is_some()
    }
    fn has_morphology(&self) -> bool {
        self.morphology.is_some()
    }

    fn has_symbiosis(&self) -> bool {
        self.symbiosis.is_some()
    }

    fn has_cathedral(&self) -> bool {
        self.cathedral.is_some()
    }
}

impl EcosystemState {
    fn validate(&self) -> anyhow::Result<()> {
        use anyhow::ensure;
        ensure!(
            (4..=220).contains(&self.tick_ms),
            "invalid simulation cadence"
        );
        ensure!(
            self.particles.len() <= MAX_PARTICLES,
            "particle count exceeds legacy cap"
        );
        ensure!(
            self.rules.iter().flatten().all(|value| value.is_finite()),
            "nonfinite matrix rule"
        );
        ensure!(
            self.age < u64::MAX && self.generation < u64::MAX,
            "world counter overflow"
        );
        let a = &self.substrate;
        ensure!(
            a.width >= 24
                && a.height >= 12
                && a.width.checked_mul(a.height) == Some(a.cells.len())
                && a.cells.len() <= 1024 * 1024
                && a.cycle < u64::MAX,
            "invalid substrate dimensions or cycle"
        );
        ensure!(
            a.cells.iter().all(|cell| cell.energy.is_finite()),
            "nonfinite substrate energy"
        );
        ensure!(
            self.ecology.zones.iter().all(|zone| {
                zone.age < u64::MAX
                    && zone.radius > 0.0
                    && [zone.x, zone.y, zone.radius, zone.strength]
                        .iter()
                        .all(|value| value.is_finite())
            }),
            "invalid ecology zone"
        );
        ensure!(
            self.particles.iter().all(|particle| {
                let genome = particle.genome;
                [
                    particle.x,
                    particle.y,
                    particle.vx,
                    particle.vy,
                    particle.health,
                    particle.energy,
                    particle.mass,
                    genome.perception,
                    genome.hunger,
                    genome.bonding,
                    genome.volatility,
                    genome.orbit,
                    genome.membrane,
                    genome.metabolism,
                    genome.fertility,
                ]
                .iter()
                .all(|value| value.is_finite())
            }),
            "nonfinite particle or genome"
        );
        Ok(())
    }
}

#[derive(Default)]
struct ExperimentCensus {
    born: u64,
    died: u64,
    extinction_events: usize,
}

pub struct App {
    pub particles: Vec<Particle>,
    pub rules: RuleMatrix,
    pub clusters: ClusterTracker,
    pub species_bank: SpeciesBank,
    pub ecology: Ecology,
    pub substrate: CellularAutomata,
    pub smarticle_field: SmarticleField,
    pub pattern_field: PatternField,
    pub axiom_lattice: AxiomLattice,
    pub memory: MemoryBank,
    lineage: LineageLedger,
    colony_history: ColonyHistory,
    morphology: Option<MorphologyState>,
    symbiosis: Option<SymbiosisState>,
    cathedral: Option<CathedralState>,
    gaia: Option<GaiaState>,
    pub seed: u64,
    pub age: u64,
    pub generation: u64,
    pub observer: ObserverState,
    observatory_history: ObservatoryHistory,
    experiment_census: Option<ExperimentCensus>,
    pub energy: f32,
    pub cohesion: f32,
    pub chaos: f32,
    pub drift: f32,
    pub population: f32,
    pub matrix_attraction: f32,
    pub matrix_repulsion: f32,
    #[allow(dead_code)]
    pub tree_profile: TreeProfile,
    pub matrix_pressure: f32,
    pub environment: Environment,
    pub events: VecDeque<String>,
    pub save_protection: Option<String>,
}

impl App {
    pub fn new() -> Self {
        let save_protection = match Self::load_ecosystem() {
            Ok(Some(mut restored)) => {
                restored.measure();
                restored.measure_matrix();
                restored
                    .memory
                    .note("restored trunk-root ecosystem state".to_string());
                restored.push_event("trunk-root ecosystem restored");
                return restored;
            }
            Ok(None) => None,
            Err(error) => Some(format!("{error:#}")),
        };

        let seed = now_seed();
        let memory = if save_protection.is_some() {
            MemoryBank::new(seed)
        } else {
            MemoryBank::load_or_new(seed)
        };
        let mut app = Self::seeded(seed, memory, save_protection);
        app.save_all();
        app
    }

    pub fn seeded_session(seed: u64) -> Self {
        Self::seeded(
            seed,
            MemoryBank::new(seed),
            Some("Read-only seeded session".to_string()),
        )
    }

    pub fn current_archive_bytes() -> anyhow::Result<Vec<u8>> {
        let app = Self::load_ecosystem()?
            .ok_or_else(|| anyhow::anyhow!("No current ecosystem has been saved"))?;
        anyhow::ensure!(
            app.save_protection.is_none(),
            "Current ecosystem is in recovery; its files were not changed"
        );
        let bytes = crate::chronicle_schema::encode(&app.snapshot())?;
        Self::verify_archive(&bytes)?;
        Ok(bytes)
    }

    pub fn print_current_history() -> anyhow::Result<()> {
        let app = Self::load_ecosystem()?
            .ok_or_else(|| anyhow::anyhow!("No current ecosystem has been saved"))?;
        app.print_history()
    }

    pub fn print_history(&self) -> anyhow::Result<()> {
        #[derive(Serialize)]
        struct SymbiosisReport<'a> {
            enabled: bool,
            scope: &'static str,
            latest_turn: Option<&'a SymbiosisTurn>,
        }

        #[derive(Serialize)]
        struct GaiaSlotReport {
            stage: GaiaStage,
            latest_turn: Option<GaiaTurn>,
        }

        #[derive(Serialize)]
        struct GaiaReport {
            enabled: bool,
            scenario: GaiaScenario,
            scope: &'static str,
            scenarios: Vec<GaiaSlotReport>,
        }

        #[derive(Serialize)]
        struct Report<'a> {
            seed: u64,
            tick: u64,
            living_entity_ids: Vec<u64>,
            retained_entity_events: &'a VecDeque<crate::lineage::LineageEvent>,
            dropped_entity_events: u64,
            retained_colony_events: &'a VecDeque<crate::colony_history::CensusEvent>,
            dropped_colony_events: u64,
            #[serde(skip_serializing_if = "Option::is_none")]
            symbiosis: Option<SymbiosisReport<'a>>,
            #[serde(skip_serializing_if = "Option::is_none")]
            cathedral: Option<&'a CathedralState>,
            #[serde(skip_serializing_if = "Option::is_none")]
            gaia: Option<GaiaReport>,
        }
        let report = Report {
            seed: self.seed,
            tick: self.age,
            living_entity_ids: self.lineage.living_ids().map(EntityId::get).collect(),
            retained_entity_events: self.lineage.events(),
            dropped_entity_events: self.lineage.dropped_events(),
            retained_colony_events: self.colony_history.events(),
            dropped_colony_events: self.colony_history.dropped_events(),
            cathedral: self.cathedral.as_ref(),
            gaia: self.gaia.as_ref().map(|g| GaiaReport {
                enabled: g.enabled, scenario: g.scenario,
                scope: "optional local wind and energy upkeep only; habitat indices are not energy",
                scenarios: g.slots.iter().flatten().map(|slot| GaiaSlotReport {
                    stage: slot.field.stage(), latest_turn: slot.last,
                }).collect(),
            }),
            symbiosis: self.symbiosis.as_ref().map(|s| SymbiosisReport {
                enabled: s.enabled,
                scope: "latest modeled post-physics turn; not whole-world conservation; signal units separate",
                latest_turn: s.last.as_ref(),
            }),
        };
        println!("{}", serde_json::to_string_pretty(&report)?);
        Ok(())
    }

    pub fn verify_archive(bytes: &[u8]) -> anyhow::Result<()> {
        Self::decode_chronicle(bytes).map(|_| ())
    }

    pub fn open_archive_bytes(bytes: &[u8]) -> anyhow::Result<Self> {
        Ok(Self::restore(
            Self::decode_chronicle(bytes)?,
            Some("Read-only named archive".to_string()),
        ))
    }

    fn seeded(seed: u64, memory: MemoryBank, save_protection: Option<String>) -> Self {
        Self::seeded_habitat(
            seed,
            memory,
            save_protection,
            PARTICLE_COUNT,
            (64, 36),
            false,
        )
    }

    fn seeded_habitat(
        seed: u64,
        memory: MemoryBank,
        save_protection: Option<String>,
        population: usize,
        substrate_shape: (usize, usize),
        track_experiment: bool,
    ) -> Self {
        let mut app = Self {
            particles: Vec::new(),
            rules: build_rule_matrix(seed),
            clusters: ClusterTracker::new(),
            species_bank: SpeciesBank::new(),
            ecology: Ecology::new(seed),
            substrate: CellularAutomata::new(seed ^ 0xC011, substrate_shape.0, substrate_shape.1),
            smarticle_field: SmarticleField::from_seed(seed ^ 0x5A17_C1E5),
            pattern_field: PatternField::new(96, 48, FieldConfig::default()),
            axiom_lattice: AxiomLattice::new(seed ^ 0xA011_0C1C, 96, 48),
            memory,
            lineage: LineageLedger::default(),
            colony_history: ColonyHistory::default(),
            morphology: None,
            symbiosis: None,
            cathedral: None,
            gaia: None,
            seed,
            age: 0,
            generation: 0,
            observer: ObserverState::new(120),
            observatory_history: ObservatoryHistory::default(),
            experiment_census: track_experiment.then(ExperimentCensus::default),
            energy: 0.0,
            cohesion: 0.0,
            chaos: 0.0,
            drift: 0.0,
            population: 0.0,
            matrix_attraction: 0.0,
            matrix_repulsion: 0.0,
            tree_profile: TreeProfile::default(),
            matrix_pressure: 0.0,
            environment: Environment::Calm,
            events: VecDeque::new(),
            save_protection,
        };

        app.reseed_habitat(population, substrate_shape);
        app.push_event("bottom-seeded trunk roots online");
        app.push_event("organic upward root growth online");
        app.push_event("regenerative substrate online");
        app.push_event("reaper ecology online");
        app.push_event("adaptive ecosystem memory online");
        app.push_event("adaptive attraction matrix online");
        app.push_event("early dispersal warmup online");

        app
    }

    pub(crate) fn multiverse_world(spec: &ExperimentSpec) -> anyhow::Result<Self> {
        spec.validate()?;
        let mut world = Self::seeded_habitat(
            spec.seed,
            MemoryBank::new(spec.seed),
            Some("Read-only Multiverse experiment".to_owned()),
            spec.population,
            (spec.width, spec.height),
            true,
        );
        world.set_morphology_enabled(spec.morphology);
        world.set_symbiosis_enabled(spec.symbiosis);
        world.set_cathedral_enabled(spec.cathedral);
        world.gaia = spec
            .scenario
            .map(|scenario| GaiaState::new(spec.seed, scenario));
        anyhow::ensure!(
            (world.substrate.width, world.substrate.height) == (spec.width, spec.height),
            "experiment substrate dimensions were not honored"
        );
        Ok(world)
    }

    pub(crate) fn multiverse_snapshot_bytes(&self) -> anyhow::Result<Vec<u8>> {
        let bytes = crate::chronicle_schema::encode(&self.snapshot())?;
        anyhow::ensure!(
            bytes.len() as u64 <= crate::archive_store::MAX_SAVE_BYTES,
            "experiment archive exceeds the 32 MiB limit"
        );
        Self::verify_archive(&bytes)?;
        Ok(bytes)
    }

    pub(crate) fn multiverse_metrics(&self) -> NativeMetrics {
        let census = self.experiment_census.as_ref();
        let graph = self
            .morphology
            .as_ref()
            .filter(|m| m.enabled)
            .map(|m| m.graph.stats())
            .unwrap_or_default();
        let cathedral = self.cathedral.as_ref().filter(|_| self.cathedral_running());
        NativeMetrics {
            lineages_born: census.map_or(0, |c| c.born),
            lineages_died: census.map_or(0, |c| c.died),
            extinction_events: census.map_or(0, |c| c.extinction_events),
            dropped_census_events: self.colony_history.dropped_events(),
            bodies: graph.bodies,
            morphology_bonds: graph.bonds,
            differentiated_cells: graph.differentiated,
            largest_body: graph.largest_body,
            membrane_cycles: graph.membrane_cycles,
            body_segments: graph.segments,
            tracked_body_lineages: cathedral.map_or(0, |c| c.ledger.bodies().len()),
            body_ancestry_events: cathedral.map_or(0, |c| c.ledger.events().len()),
            dropped_body_ancestry_events: cathedral.map_or(0, |c| c.ledger.dropped_events()),
        }
    }

    fn note_experiment_birth(&mut self) {
        if let Some(census) = &mut self.experiment_census {
            census.born = census.born.saturating_add(1);
        }
    }

    pub(crate) fn benchmark_world(seed: u64, count: usize) -> Self {
        let mut app = Self::seeded_session(seed);
        if count != PARTICLE_COUNT {
            app.reseed_particle_count(count);
        }
        app
    }

    pub(crate) fn benchmark_fingerprint(&self) -> anyhow::Result<u64> {
        // FNV-1a regression fingerprint of the complete saved state; not a security checksum.
        Ok(crate::chronicle_schema::encode(&self.snapshot())?
            .iter()
            .fold(0xcbf29ce484222325u64, |hash, byte| {
                (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
            }))
    }

    pub fn morphology_enabled(&self) -> bool {
        self.morphology.as_ref().is_some_and(|m| m.enabled)
    }

    pub fn set_morphology_enabled(&mut self, enabled: bool) {
        if let Some(m) = &mut self.morphology {
            m.enabled = enabled;
        } else if enabled {
            self.morphology = Some(MorphologyState {
                enabled,
                graph: Morphology::default(),
            });
        }
    }

    pub fn morphology_stats(&self) -> (usize, usize) {
        self.morphology.as_ref().map_or((0, 0), |m| {
            let stats = m.graph.stats();
            (stats.bonds, stats.differentiated)
        })
    }

    pub fn morphology_bonds(&self) -> &[crate::morphology::MorphologyBond] {
        self.morphology
            .as_ref()
            .filter(|m| m.enabled)
            .map_or(&[], |m| m.graph.bonds())
    }

    fn step_morphology(&mut self) {
        let Some(m) = self.morphology.as_mut().filter(|m| m.enabled) else {
            return;
        };
        let inputs: Vec<_> = self
            .particles
            .iter()
            .filter_map(|p| {
                Some(MorphologyInput {
                    id: p.entity_id?,
                    x: p.x,
                    y: p.y,
                    energy: p.energy,
                })
            })
            .collect();
        let step = match m.graph.advance(&inputs) {
            Ok(step) => step,
            Err(error) => {
                m.enabled = false;
                self.push_event(&format!("Morphology paused; graph kept: {error}"));
                return;
            }
        };
        let effects: BTreeMap<_, _> = step.effects.into_iter().map(|e| (e.id, e)).collect();
        for particle in &mut self.particles {
            if let Some(effect) = particle.entity_id.and_then(|id| effects.get(&id)) {
                particle.vx += effect.dvx;
                particle.vy += effect.dvy;
                // The normal kernel caps energy at 160 before damage, which may take it
                // negative. The graph uses real balances/headroom, not a clamped baseline.
                // No extra per-particle clamp here: it would mint or discard transferred energy.
                particle.energy += effect.energy_delta;
            }
        }
    }

    pub fn symbiosis_enabled(&self) -> bool {
        self.symbiosis.as_ref().is_some_and(|state| state.enabled)
    }

    pub fn set_symbiosis_enabled(&mut self, enabled: bool) {
        if let Some(state) = &mut self.symbiosis {
            state.enabled = enabled;
        } else if enabled {
            self.symbiosis = Some(SymbiosisState::new());
        }
    }

    pub(crate) fn symbiosis_turn(&self) -> Option<&SymbiosisTurn> {
        self.symbiosis.as_ref()?.last.as_ref()
    }

    fn step_symbiosis(&mut self) {
        let Some(state) = self.symbiosis.as_mut().filter(|state| state.enabled) else {
            return;
        };
        let point = |p: &Particle| FieldPoint { x: p.x, y: p.y };
        let eligible = |p: &Particle| {
            p.entity_id.is_some()
                && (0.0..=160.0).contains(&p.energy)
                && (-1.2..=1.2).contains(&p.x)
                && (-1.2..=1.2).contains(&p.y)
        };
        let inputs: Vec<_> = self
            .particles
            .iter()
            .filter(|p| eligible(p))
            .filter_map(|p| {
                Some(SymbiosisInput {
                    id: p.entity_id?,
                    species: symbiosis_guild(p),
                    x: p.x,
                    y: p.y,
                    energy: p.energy,
                })
            })
            .collect();
        let result = match symbiosis::step(&inputs) {
            Ok(result) => result,
            Err(error) => {
                state.enabled = false;
                self.push_event(&format!("Symbiosis paused; field retained: {error}"));
                return;
            }
        };
        let effects: BTreeMap<_, _> = result
            .effects
            .into_iter()
            .map(|effect| (effect.id, effect.energy_delta))
            .collect();
        let start: f64 = self.particles.iter().map(|p| f64::from(p.energy)).sum();
        for p in &mut self.particles {
            if let Some(delta) = p.entity_id.and_then(|id| effects.get(&id)) {
                p.energy += *delta;
            }
            if eligible(p)
                && p.energy > 125.0
                && p.entity_id.is_some_and(|id| id.get() % 7 == self.age % 7)
            {
                let moved = state.field.deposit_stock(point(p), 0.010);
                p.energy -= moved as f32;
                // This is a separate, non-energy chemical cue of accepted recycling.
                state.field.emit(point(p), moved * 2.0);
            }
        }
        let mut recipients = Vec::new();
        let mut requests = Vec::new();
        let mut signal_biased_requests = 0;
        for (index, p) in self.particles.iter().enumerate() {
            if !eligible(p) || p.energy >= 105.0 {
                continue;
            }
            let at = point(p);
            let Some(sample) = state.field.sample(at) else {
                continue;
            };
            let guild = symbiosis_guild(p);
            let amount = symbiosis_nutrient_demand(guild, sample.nutrient, sample.signal);
            let unassisted = symbiosis_nutrient_demand(guild, sample.nutrient, 0.0);
            signal_biased_requests += usize::from(amount > unassisted);
            recipients.push(index);
            requests.push(ResourceRequest { at, amount });
        }
        const UPTAKE_EFFICIENCY: f64 = 0.8;
        let mut uptake_energy = 0.0;
        for (index, taken) in recipients
            .into_iter()
            .zip(state.field.split_stock(&requests))
        {
            let usable = taken * UPTAKE_EFFICIENCY;
            self.particles[index].energy += usable as f32;
            uptake_energy += usable;
        }
        let field = state.field.advance();
        let end: f64 = self.particles.iter().map(|p| f64::from(p.energy)).sum();
        let modeled = uptake_energy
            - field.nutrient_recycled
            - f64::from(result.stats.conversion_loss)
            - f64::from(result.stats.maintenance_loss);
        let turn = SymbiosisTurn {
            turn: self.age + 1,
            relations: result.stats,
            nutrient_start: field.nutrient_start,
            nutrient_abiotic_source: field.nutrient_source,
            nutrient_recycled_energy: field.nutrient_recycled,
            nutrient_consumed: field.nutrient_consumed,
            nutrient_end: field.nutrient_end,
            signal_start: field.signal_start,
            signal_emitted: field.signal_emitted,
            signal_decay: field.signal_decay,
            signal_end: field.signal_end,
            particle_energy_start: start,
            particle_energy_end: end,
            uptake_energy,
            signal_biased_requests,
            uptake_conversion_loss: field.nutrient_consumed - uptake_energy,
            rounding_residual: end - start - modeled,
        };
        debug_assert!(
            turn.validate(self.age + 1).is_ok(),
            "Symbiosis model ledger must balance"
        );
        state.last = Some(turn);
    }

    pub fn cathedral_enabled(&self) -> bool {
        self.cathedral.as_ref().is_some_and(|c| c.enabled)
    }

    pub fn cathedral_running(&self) -> bool {
        self.cathedral_enabled() && self.morphology_enabled()
    }

    pub fn toggle_cathedral(&mut self) {
        self.set_cathedral_enabled(!self.cathedral_enabled());
    }

    pub fn set_cathedral_enabled(&mut self, enabled: bool) {
        if !enabled {
            if let Some(cathedral) = &mut self.cathedral {
                cathedral.enabled = false;
            }
        } else if self.morphology_enabled() {
            if let Some(cathedral) = &mut self.cathedral {
                cathedral.enabled = true;
            } else {
                self.cathedral = Some(CathedralState::new());
            }
        } else {
            self.push_event("Cathedral needs physical Morphogenesis bonds; press m first");
        }
    }

    pub fn cathedral_body_count(&self) -> usize {
        self.cathedral.as_ref().map_or(0, |c| c.bodies.len())
    }

    fn cathedral_inputs(&self) -> Vec<CathedralInput> {
        self.particles
            .iter()
            .filter_map(|p| {
                Some(CathedralInput {
                    id: p.entity_id?,
                    species: symbiosis_guild(p),
                    x: p.x,
                    y: p.y,
                    vx: p.vx,
                    vy: p.vy,
                    energy: p.energy,
                })
            })
            .collect()
    }

    fn step_cathedral(&mut self) {
        if !self.cathedral_running() {
            return;
        }
        // Few transactional, fully debited buds; normal reproduction is independent.
        if self.age >= 64 && self.age.is_multiple_of(64) && self.particles.len() < MAX_PARTICLES {
            let inputs = self.cathedral_inputs();
            let candidates = self
                .morphology
                .as_ref()
                .unwrap()
                .graph
                .bud_candidates(&inputs);
            match candidates {
                Ok(candidates) => {
                    let mut committed = 0;
                    for candidate in candidates {
                        if committed >= 2 {
                            break;
                        }
                        if let Some(bud) = self.try_cathedral_bud(candidate) {
                            self.cathedral.as_mut().unwrap().last_bud = Some(bud);
                            committed += 1;
                        }
                    }
                    if committed > 0 {
                        self.push_event(&format!("Cathedral connected buds: {committed}"));
                    }
                }
                Err(error) => {
                    self.push_event(&format!("Cathedral bud survey unavailable: {error}"))
                }
            }
        }
        let inputs = self.cathedral_inputs();
        let bodies = self
            .morphology
            .as_ref()
            .unwrap()
            .graph
            .observe_bodies(&inputs);
        let cathedral = self.cathedral.as_mut().unwrap();
        match bodies {
            Ok(bodies) => {
                let memberships: Vec<_> = bodies.iter().map(|b| b.members.clone()).collect();
                match cathedral.ledger.observe(self.age, &memberships) {
                    Ok(()) => {
                        cathedral.last_observed = Some(self.age);
                        cathedral.bodies = bodies;
                    }
                    Err(error) => {
                        cathedral.enabled = false;
                        self.push_event(&format!("Cathedral observation paused: {error:?}"));
                    }
                }
            }
            Err(error) => {
                cathedral.enabled = false;
                self.push_event(&format!("Cathedral observation paused: {error}"));
            }
        }
    }

    fn try_cathedral_bud(&mut self, bud: BudCandidate) -> Option<CathedralBud> {
        if self.particles.len() >= MAX_PARTICLES
            || !(-1.2..=1.2).contains(&bud.x)
            || !(-1.2..=1.2).contains(&bud.y)
            || !(0.0..=24.0).contains(&bud.energy_cost)
            || !(0.0..=bud.energy_cost).contains(&bud.offspring_energy)
            || bud.offspring_energy == 0.0
        {
            return None;
        }
        let index = self
            .particles
            .iter()
            .position(|p| p.entity_id == Some(bud.parent))?;
        let parent = self.particles[index];
        let remaining = parent.energy - bud.energy_cost;
        if !(45.0..=160.0).contains(&remaining)
            || !(0.0..=160.0).contains(&parent.energy)
            || parent.health < 35.0
            || self
                .particles
                .iter()
                .any(|p| dist(p.x, p.y, bud.x, bud.y) < 0.025)
        {
            return None;
        }
        let paid = parent.energy - remaining;
        if bud.offspring_energy > paid {
            return None;
        }
        let mut trial_lineage = self.lineage.clone();
        let id = trial_lineage.birth(self.age, Some(bud.parent)).ok()?;
        let morph = self.morphology.as_mut().filter(|m| m.enabled)?;
        let seed = self.seed ^ self.age.rotate_left(17) ^ id.get();
        let mut trial_graph = morph.graph.clone();
        if !trial_graph.link_bud(bud.parent, id, seed) {
            return None;
        }

        let mut child = child_from(parent, seed);
        child.entity_id = Some(id);
        child.cluster_id = None;
        child.x = bud.x;
        child.y = bud.y;
        child.energy = bud.offspring_energy;
        morph.graph = trial_graph;
        self.lineage = trial_lineage;
        self.note_experiment_birth();
        self.particles[index].energy = remaining;
        self.particles.push(child);
        self.species_bank.record_birth(parent.species_id);
        self.memory.total_reproductions = self.memory.total_reproductions.saturating_add(1);
        Some(CathedralBud {
            tick: self.age,
            parent: bud.parent,
            child: id,
            energy_debit: paid,
            energy_inherited: child.energy,
        })
    }

    pub fn gaia_enabled(&self) -> bool {
        self.gaia.as_ref().is_some_and(|g| g.enabled)
    }

    pub fn set_gaia_enabled(&mut self, enabled: bool) {
        if let Some(g) = &mut self.gaia {
            g.enabled = enabled;
        } else if enabled {
            self.gaia = Some(GaiaState::new(self.seed, GaiaScenario::Temperate));
        }
    }

    pub fn cycle_gaia_scenario(&mut self) {
        let Some(g) = &mut self.gaia else {
            self.push_event("Gaia scenario selection needs an active field; press g first");
            return;
        };
        let next = match g.scenario {
            GaiaScenario::Temperate => GaiaScenario::Arid,
            GaiaScenario::Arid => GaiaScenario::Estuary,
            GaiaScenario::Estuary => GaiaScenario::Temperate,
        };
        g.select(self.seed, next);
        self.push_event(&format!(
            "Gaia climate selected: {next:?}; other climate fields retained"
        ));
    }

    pub fn gaia_scenario(&self) -> Option<GaiaScenario> {
        self.gaia.as_ref().filter(|g| g.enabled).map(|g| g.scenario)
    }

    pub fn gaia_stage(&self) -> Option<GaiaStage> {
        self.gaia_scenario()?;
        Some(self.gaia.as_ref()?.slot()?.field.stage())
    }

    pub fn gaia_sample(&self, x: f32, y: f32) -> Option<GaiaSample> {
        self.gaia_scenario()?;
        self.gaia.as_ref()?.slot()?.field.sample(x, y)
    }

    fn step_gaia(&mut self) {
        let Some(g) = self.gaia.as_mut().filter(|g| g.enabled) else {
            return;
        };
        let Some(slot) = g.slots[gaia_index(g.scenario)].as_mut() else {
            return;
        };
        let stage = slot.field.advance();
        let mut ledger = GaiaTurn {
            world_tick: self.age + 1,
            field_tick: stage.tick,
            affected: 0,
            hazard_exposed: 0,
            stressed: 0,
            applied_current: 0.0,
            upkeep_energy_spent: 0.0,
        };
        for p in &mut self.particles {
            let Some(s) = slot.field.sample(p.x, p.y) else {
                continue;
            };
            ledger.affected += 1;
            ledger.hazard_exposed += usize::from(s.hazard >= 0.12);
            let vx = p.vx;
            let vy = p.vy;
            p.vx += s.current_x * 0.095;
            p.vy += s.current_y * 0.095;
            ledger.applied_current += f64::from((p.vx - vx).hypot(p.vy - vy));

            // Soil fertility here reduces local maintenance pressure; it is not a new energy source.
            let thermal = (s.temperature - 0.5).abs() * 0.024;
            let dryness = (0.42 - s.moisture).max(0.0) * 0.034;
            let pressure =
                (thermal + dryness) * (1.0 - s.nutrient * 0.60) + s.hazard * 0.041 + s.scar * 0.009;
            if p.energy > 0.0 {
                let before = p.energy;
                p.energy = (p.energy - pressure).max(0.0);
                let paid = f64::from(before) - f64::from(p.energy);
                ledger.stressed += usize::from(paid > 0.02);
                ledger.upkeep_energy_spent += paid;
            }
        }
        slot.last = Some(ledger);
    }

    pub fn observatory_history(&self) -> &ObservatoryHistory {
        &self.observatory_history
    }

    pub fn inspect_entity(&self, id: EntityId) -> Option<EntityInspection> {
        observatory_metrics::inspect(&self.particles, &self.lineage, id)
    }

    #[cfg(test)]
    pub(crate) fn test_archive_fixture() -> Vec<u8> {
        crate::chronicle_schema::encode(&Self::benchmark_world(12, 5).snapshot()).unwrap()
    }

    pub(crate) fn observatory_export(
        &self,
        entity: Option<u64>,
    ) -> anyhow::Result<ObservatoryExport> {
        let selected = if let Some(id) = entity {
            let stable = self
                .particles
                .iter()
                .filter_map(|p| p.entity_id)
                .find(|e| e.get() == id)
                .ok_or_else(|| {
                    anyhow::anyhow!("entity {id} is not alive in the inspected snapshot")
                })?;
            Some(
                self.inspect_entity(stable)
                    .ok_or_else(|| anyhow::anyhow!("entity {id} could not be inspected"))?,
            )
        } else {
            None
        };
        let mut history = ObservatoryHistory::default();
        // Archives contain a saved state, not unrecorded earlier display samples.
        history.record(self.age, &self.particles);
        Ok(ObservatoryExport::new(self.age, &history, selected))
    }

    pub fn sample_observatory(&mut self) {
        self.observatory_history.record(self.age, &self.particles);
    }

    pub fn cycle_observed_entity(&mut self, backwards: bool) {
        let mut ids: Vec<_> = self.particles.iter().filter_map(|p| p.entity_id).collect();
        ids.sort_unstable();
        let prior = self.observer.selected_entity();
        let next = if backwards {
            prior
                .and_then(|id| ids.iter().rev().find(|&&candidate| candidate < id))
                .or_else(|| ids.last())
        } else {
            prior
                .and_then(|id| ids.iter().find(|&&candidate| candidate > id))
                .or_else(|| ids.first())
        };
        self.observer.select_entity(next.copied());
        if next.is_some() {
            self.observer.show_inspector();
        }
        self.refresh_observed_entity();
    }

    pub fn toggle_entity_tracking(&mut self) {
        if self.observer.selected_entity().is_none() {
            let (left, right, top, bottom) = self.observer.bounds();
            let center = ((left + right) * 0.5, (top + bottom) * 0.5);
            if let Some(id) =
                observatory_metrics::pick_entity(&self.particles, center.0, center.1, 4.0)
            {
                self.observer.select_entity(Some(id));
                self.observer.show_inspector();
            } else {
                self.cycle_observed_entity(false);
            }
        }
        self.observer.toggle_tracking();
        self.refresh_observed_entity();
    }

    fn refresh_observed_entity(&mut self) {
        let Some(id) = self.observer.selected_entity() else {
            return;
        };
        if let Some(p) = self.particles.iter().find(|p| p.entity_id == Some(id)) {
            self.observer.follow_entity_at(p.x, p.y);
        } else {
            self.observer.select_entity(None);
        }
    }

    pub fn step(&mut self) {
        self.step_inner(None, false);
        if self.age.is_multiple_of(12) {
            self.sample_observatory();
        }
        self.refresh_observed_entity();
    }

    pub(crate) fn measured_step(&mut self, reference: bool) -> std::time::Duration {
        let mut particle_phase = std::time::Duration::ZERO;
        self.step_inner(Some(&mut particle_phase), reference);
        particle_phase
    }

    fn step_inner(&mut self, particle_phase: Option<&mut std::time::Duration>, reference: bool) {
        self.pattern_field.step();

        if self.age.is_multiple_of(16) {
            self.axiom_lattice.tick_b3s23();
            self.reinforce_pattern_field_from_clusters();
        }

        if self.age > 0 && self.age.is_multiple_of(360) {
            let axiom = self.axiom_lattice.stats();

            if self.age.is_multiple_of(360)
                && !matches!(axiom.state, crate::life::AxiomPatternState::Dormant)
            {
                self.push_event(&format!(
                    "axiom imprint {:?} shaping offspring | live:{} birth:{} death:{}",
                    axiom.state, axiom.alive, axiom.births, axiom.deaths
                ));
            }
            self.push_event(&format!(
                "axiom lattice {:?} gen:{} live:{} birth:{} death:{}",
                axiom.state, axiom.generation, axiom.alive, axiom.births, axiom.deaths
            ));
        }

        if self.age.is_multiple_of(240) {
            self.push_event(&format!(
                "pattern field tick {} | active {} | avg {:.2} | strongest {}",
                self.pattern_field.tick(),
                self.pattern_field.active_cells(),
                self.pattern_field.average_intensity(),
                self.pattern_field.strongest_kind().short()
            ));
        }
        let lookup = self.build_archetype_lookup();
        let archetype_lookup: Vec<_> = self
            .particles
            .iter()
            .map(|p| lookup.for_particle(p))
            .collect();

        let particle_started = particle_phase.as_ref().map(|_| std::time::Instant::now());
        let kernel = if reference {
            step_particles_reference
        } else {
            step_particles
        };
        let roles: Option<Vec<_>> = self.morphology.as_ref().filter(|m| m.enabled).map(|m| {
            let bonded = m.graph.bonded_roles();
            self.particles
                .iter()
                .map(|p| p.entity_id.and_then(|id| bonded.get(&id).copied()))
                .collect()
        });
        let report = if let Some(roles) = roles
            .as_ref()
            .filter(|roles| roles.iter().any(Option::is_some))
        {
            crate::sim::step_particles_with_morphology(
                &mut self.particles,
                &self.rules,
                self.environment,
                &self.ecology,
                &mut self.substrate,
                &self.pattern_field,
                crate::sim::ParticleKernel {
                    archetypes: &archetype_lookup,
                    roles,
                    use_grid: !reference,
                },
            )
        } else {
            kernel(
                &mut self.particles,
                &self.rules,
                self.environment,
                &self.ecology,
                &mut self.substrate,
                &self.pattern_field,
                &archetype_lookup,
            )
        };
        if let (Some(elapsed), Some(started)) = (particle_phase, particle_started) {
            *elapsed = started.elapsed();
        }
        self.step_morphology();
        self.step_symbiosis();
        self.step_gaia();

        if self.age < DISPERSAL_WARMUP_TICKS {
            self.apply_early_dispersal();
        }

        if report.cells_consumed > 0 {
            self.memory.total_cells_consumed += report.cells_consumed as u64;

            if report.cells_consumed >= 12 && self.age.is_multiple_of(120) {
                self.push_event(&format!(
                    "harvesters consumed {} substrate cells",
                    report.cells_consumed
                ));
            }
        }

        if report.harvesters_consumed > 0 {
            self.memory.total_harvesters_consumed += report.harvesters_consumed as u64;

            self.push_event(&format!(
                "reaper consumed {} harvester(s)",
                report.harvesters_consumed
            ));
        }

        if report.harvester_particles >= 15 && self.age.is_multiple_of(180) {
            self.push_event(&format!(
                "harvester pressure rising: {} bodies",
                report.harvester_particles
            ));
        }

        if report.reaper_particles > 0 && self.age.is_multiple_of(240) {
            self.push_event(&format!(
                "reaper pressure active: {}",
                report.reaper_particles
            ));
        }

        if self.age > 0 && self.age.is_multiple_of(720) {
            self.push_event(&self.adaptive_summary());
        }

        self.age += 1;

        self.ecology.tick(self.seed, self.age, self.environment);

        if self.age.is_multiple_of(72) {
            self.deposit_to_substrate();
        }

        if self.age.is_multiple_of(16) {
            self.substrate.tick(&self.smarticle_field);
        }

        if self.memory.substrate_recovery_bias() > 0.52 && self.age.is_multiple_of(96) {
            self.substrate.tick(&self.smarticle_field);
        }

        if self.memory.substrate_throttle_pressure() > 0.62 && self.age.is_multiple_of(72) {
            self.thin_overgrown_substrate_pressure();
        }

        if self.age >= REPRODUCTION_WARMUP_TICKS && self.age.is_multiple_of(64) {
            self.native_reproduction();
        }

        if self.age.is_multiple_of(72) {
            let before_species = self.species_bank.species.len();
            let old_colonies: BTreeMap<_, _> = self
                .particles
                .iter()
                .filter_map(|p| p.entity_id.map(|id| (id, p.cluster_id.map(ColonyId))))
                .collect();
            let old_active_species: BTreeSet<_> = self
                .species_bank
                .species
                .iter()
                .filter(|species| !species.extinct)
                .map(|species| species.id)
                .collect();

            let cluster_events =
                self.clusters
                    .update(&mut self.particles, &mut self.species_bank, self.age);

            let after_species = self.species_bank.species.len();
            let survivors: Vec<_> = self
                .particles
                .iter()
                .filter_map(|p| {
                    let entity = p.entity_id?;
                    let before = *old_colonies.get(&entity)?;
                    Some(ColonyObservation {
                        entity,
                        before,
                        after: p.cluster_id.map(ColonyId),
                    })
                })
                .collect();
            let extinctions: Vec<_> = self
                .species_bank
                .species
                .iter()
                .filter(|species| species.extinct && old_active_species.contains(&species.id))
                .map(|species| SpeciesTransition {
                    species: species.id,
                    before_active: true,
                    after_active: false,
                })
                .collect();
            if let Err(error) =
                self.colony_history
                    .record_census(self.age, &survivors, &extinctions)
            {
                self.save_protection = Some(format!("Colony census rejected: {error}"));
                self.push_event("Colony census error; prior archive protected");
            }

            if after_species > before_species {
                self.memory.total_species_created += (after_species - before_species) as u64;

                self.push_event(&format!(
                    "{} new species emerged",
                    after_species - before_species
                ));
            }

            self.process_cluster_events(cluster_events);
        }

        if (self.age.is_multiple_of(120) && self.age < STRUCTURE_WARMUP_TICKS)
            || self.age.is_multiple_of(180)
        {
            self.apply_migration_pressure();
        }

        if self.age >= STRUCTURE_WARMUP_TICKS && self.age.is_multiple_of(240) {
            self.reinforce_matrix_from_clusters();
        }

        if self.age.is_multiple_of(360) {
            self.shift_environment();
        }

        if self.age.is_multiple_of(560) {
            let base_intensity = match self.environment {
                Environment::Calm => 0.018,
                Environment::Bloom => 0.014,
                Environment::Hunger => 0.035,
                Environment::Storm => 0.052,
                Environment::Drift => 0.022,
            };

            let adaptive_mutation = 1.0 + self.memory.mutation_pressure() * 0.42;
            let pressure_mutation = 1.0 + (self.matrix_pressure / 100.0) * 0.28;
            let pathfinder_mutation = 1.0 + self.memory.pathfinder_bias() * 0.22;

            let intensity =
                (base_intensity * adaptive_mutation * pressure_mutation * pathfinder_mutation)
                    .clamp(0.008, 0.082);

            mutate_rules(&mut self.rules, self.seed ^ self.age, intensity);
            self.evolve_attraction_matrix(intensity);

            self.generation += 1;

            self.push_event(&format!(
                "matrix evolved pressure:{:.0} attr:{:.0} rep:{:.0}",
                self.matrix_pressure, self.matrix_attraction, self.matrix_repulsion
            ));
        }

        self.step_cathedral();
        self.measure();
        self.measure_matrix();
        self.update_memory();
        if self.age.is_multiple_of(1800) {
            self.save_all();
        }
    }

    fn deposit_to_substrate(&mut self) {
        let lookup = self.build_archetype_lookup();

        let throttle = self.memory.substrate_throttle_pressure();
        let step = if throttle > 0.72 {
            17
        } else if throttle > 0.48 {
            13
        } else {
            9
        };

        for particle in self.particles.iter().step_by(step) {
            let archetype = lookup.for_particle(particle);

            self.substrate.deposit_particle(particle, archetype);
        }
    }

    fn population_pressure(&self) -> f32 {
        let soft_start = MIN_PARTICLES as f32 + (MAX_PARTICLES - MIN_PARTICLES) as f32 * 0.52;
        let soft_full = MAX_PARTICLES as f32;

        ((self.particles.len() as f32 - soft_start) / (soft_full - soft_start)).clamp(0.0, 1.0)
    }

    fn fertility_pressure_multiplier(
        &self,
        population_pressure: f32,
        substrate_density: f32,
        root_density: f32,
    ) -> f32 {
        let refill_bias = self.memory.density_refill_pressure as f32 / 1000.0;
        let crowding_bias = self.memory.density_crowding_pressure as f32 / 1000.0;
        let earned_density = (substrate_density * 1.15 + root_density * 0.85).clamp(0.0, 0.38);

        (1.0 + refill_bias * 0.26 + earned_density * 0.32
            - crowding_bias * 0.34
            - population_pressure * 0.42)
            .clamp(0.42, 1.18)
    }

    fn native_reproduction(&mut self) {
        if self.particles.len() >= MAX_PARTICLES {
            return;
        }

        let mut rng = StdRng::seed_from_u64(self.seed ^ self.age ^ self.generation);
        let snapshot = self.particles.clone();
        let bonded = self
            .morphology
            .as_ref()
            .filter(|m| m.enabled)
            .map(|m| m.graph.bonded_roles());

        let mut children: Vec<Particle> = Vec::new();

        let substrate_density = if self.substrate.total_cells() == 0 {
            0.0
        } else {
            self.substrate.living_cells() as f32 / self.substrate.total_cells() as f32
        };

        let root_density = if self.substrate.total_cells() == 0 {
            0.0
        } else {
            self.substrate.protected_cells() as f32 / self.substrate.total_cells() as f32
        };

        let mutation_pressure = self.memory.mutation_pressure();
        let pathfinder_bias = self.memory.pathfinder_bias();
        let corridor_pressure = self.memory.corridor_pressure();
        let population_pressure = self.population_pressure();

        let fertility_pressure = self.fertility_pressure_multiplier(
            population_pressure,
            substrate_density,
            root_density,
        );

        let structure_maturity = ((self.age.saturating_sub(REPRODUCTION_WARMUP_TICKS)) as f32
            / (STRUCTURE_WARMUP_TICKS - REPRODUCTION_WARMUP_TICKS).max(1) as f32)
            .clamp(0.0, 1.0);

        for parent in snapshot.iter() {
            if self.particles.len() + children.len() >= MAX_PARTICLES {
                break;
            }

            let clustered_bonus = if parent.cluster_id.is_some() {
                0.18 * structure_maturity
            } else {
                0.0
            };

            let rare_bonus = if parent.rare_trait != RareTrait::None {
                0.12
            } else {
                0.0
            };

            let adaptive_fertility_drag = population_pressure * 18.0;

            let threshold = 118.0 - parent.genome.fertility * 11.5 - clustered_bonus * 14.0
                + adaptive_fertility_drag;
            let threshold = match parent
                .entity_id
                .and_then(|id| bonded.as_ref()?.get(&id).copied())
            {
                Some(MorphologyRole::Tip) => threshold - 3.0,
                Some(MorphologyRole::Scaffold | MorphologyRole::Membrane) => threshold + 2.0,
                _ => threshold,
            };

            if parent.energy < threshold || parent.health < 48.0 || parent.age < 220 {
                continue;
            }

            let chance = (0.012
                + parent.genome.fertility * 0.014
                + clustered_bonus
                + rare_bonus
                + mutation_pressure * 0.012
                + pathfinder_bias * 0.006)
                .clamp(0.006, 0.30)
                * fertility_pressure;

            if !rng.gen_bool(chance as f64) {
                continue;
            }

            let maybe_partner = snapshot
                .iter()
                .find(|other| {
                    other.species_id != parent.species_id
                        && other.energy > 95.0
                        && dist(parent.x, parent.y, other.x, other.y)
                            < 0.11 + structure_maturity * 0.03
                })
                .copied();

            let mut child = if let Some(partner) = maybe_partner {
                self.memory.total_fusions += 1;
                fused_child(*parent, partner, rng.gen())
            } else {
                child_from(*parent, rng.gen())
            };

            if substrate_density > 0.09
                && rng.gen_bool((substrate_density * 0.075).clamp(0.01, 0.10) as f64)
            {
                child.genome.perception =
                    (child.genome.perception + rng.gen_range(0.004..0.024)).clamp(0.1, 0.38);
                child.genome.fertility =
                    (child.genome.fertility + rng.gen_range(0.018..0.095)).clamp(0.2, 2.4);
                child.genome.hunger =
                    (child.genome.hunger + rng.gen_range(-0.0002..0.0012)).clamp(0.005, 0.04);
                child.genome.metabolism =
                    (child.genome.metabolism + rng.gen_range(-0.0002..0.0011)).clamp(0.004, 0.05);
                child.species_id = None;
            }

            if root_density > 0.035
                && rng.gen_bool((pathfinder_bias * 0.08).clamp(0.01, 0.18) as f64)
            {
                child.genome.perception =
                    (child.genome.perception + rng.gen_range(0.012..0.04)).clamp(0.1, 0.38);
                child.genome.orbit =
                    (child.genome.orbit + rng.gen_range(0.04..0.20)).clamp(0.0, 1.55);
                child.genome.volatility =
                    (child.genome.volatility + rng.gen_range(0.015..0.11)).clamp(0.36, 1.95);
                child.genome.bonding =
                    (child.genome.bonding - rng.gen_range(0.01..0.12)).clamp(0.5, 2.25);
                child.species_id = None;
            }

            if corridor_pressure > 0.38 && rng.gen_bool((corridor_pressure * 0.08) as f64) {
                let radial = (child.x * child.x + child.y * child.y).sqrt();
                let mature_world = if self.age > STRUCTURE_WARMUP_TICKS {
                    1.0
                } else {
                    0.0
                };
                let outward_bias = 0.08 + corridor_pressure * 0.16 + mature_world * 0.08;

                if radial < 0.52 {
                    let len = radial.max(0.001);
                    child.x += (child.x / len) * outward_bias;
                    child.y += (child.y / len) * outward_bias;
                }

                let orbital_bias = 0.010 + pathfinder_bias * 0.012 + corridor_pressure * 0.014;
                child.vx += -child.y * orbital_bias;
                child.vy += child.x * orbital_bias;

                child.x += rng.gen_range(-0.06..0.06);
                child.y += rng.gen_range(-0.06..0.06);
                child.x = child.x.clamp(-1.16, 1.16);
                child.y = child.y.clamp(-1.16, 1.16);
                child.vx += rng.gen_range(-0.004..0.004);
                child.vy += rng.gen_range(-0.004..0.004);
            }

            if child.genome.perception > 0.295
                && child.genome.fertility > 1.35
                && child.genome.hunger < 0.018
            {
                child.genome.hunger =
                    (child.genome.hunger + rng.gen_range(0.0008..0.0022)).clamp(0.005, 0.04);
                child.genome.fertility =
                    (child.genome.fertility - rng.gen_range(0.018..0.05)).clamp(0.2, 2.4);
                child.genome.metabolism =
                    (child.genome.metabolism + rng.gen_range(0.0003..0.0012)).clamp(0.004, 0.05);
                child.species_id = None;
            }

            if mutation_pressure > 0.45 && rng.gen_bool((mutation_pressure * 0.035) as f64) {
                child.genome.volatility =
                    (child.genome.volatility + rng.gen_range(0.04..0.16)).clamp(0.36, 1.95);
                child.genome.orbit =
                    (child.genome.orbit + rng.gen_range(-0.06..0.12)).clamp(0.0, 1.55);
                child.genome.membrane =
                    (child.genome.membrane + rng.gen_range(0.02..0.14)).clamp(0.0, 1.8);
                child.species_id = None;
            }

            let evolved = child.species_id.is_some();
            let imprint_strength = lineage_axiom_imprint_strength(child.age, evolved);

            if imprint_strength > 0.0 {
                let imprint =
                    scale_axiom_imprint(self.axiom_lattice.current_imprint(), imprint_strength);

                child.genome = apply_axiom_imprint(child.genome, imprint);
                child.species_id = None;
            }

            child.entity_id = self.record_birth(
                self.age,
                parent.entity_id,
                maybe_partner.and_then(|p| p.entity_id),
            );
            if let Some(id) = child.entity_id {
                if let Some(morphology) = self.morphology.as_mut().filter(|m| m.enabled) {
                    let mutation_seed = self.seed ^ self.age.rotate_left(17) ^ id.get();
                    let inherited = parent.entity_id.is_some_and(|parent_id| {
                        morphology.graph.inherit(id, parent_id, mutation_seed)
                    });
                    if !inherited {
                        if let Some(partner_id) = maybe_partner.and_then(|p| p.entity_id) {
                            morphology.graph.inherit(id, partner_id, mutation_seed);
                        }
                    }
                }
                // Compare against the pre-mutation inherited genome, not just parent identity.
                let baseline = if let Some(partner) = maybe_partner {
                    inherited_pair_genome(parent.genome, partner.genome)
                } else {
                    parent.genome
                };
                if child.genome != baseline {
                    if let Err(error) = self.lineage.mutation(self.age, id) {
                        self.protect_lineage(error);
                    }
                }
            }
            self.species_bank.record_birth(parent.species_id);
            children.push(child);
        }

        if !children.is_empty() {
            let amount = children.len();

            for child in children {
                self.particles.push(child);
            }

            self.memory.total_reproductions += amount as u64;

            if amount > 4 {
                self.push_event(&format!("native reproduction bloom: {}", amount));
            }
        }

        self.apply_selection_pressure(&mut rng);
        self.reseed_extinction_remnant();
    }
    fn apply_selection_pressure(&mut self, rng: &mut StdRng) {
        let before = self.particles.len();
        let adaptive_stability = 1.0 - self.memory.mutation_pressure() * 0.08;
        let pathfinder_relief = self.memory.pathfinder_bias() * 0.035;

        let mut removed_ids = Vec::new();
        self.particles.retain(|particle| {
            let old_age_pressure = if particle.age > 36_000 { 0.03 } else { 0.0 };
            let energy_score = (particle.energy / 130.0).clamp(0.0, 1.0);
            let health_score = (particle.health / 100.0).clamp(0.0, 1.0);

            let clustered_bonus = if particle.cluster_id.is_some() {
                if u64::from(particle.age) < STRUCTURE_WARMUP_TICKS {
                    0.06
                } else {
                    0.24
                }
            } else {
                0.0
            };

            let species_bonus = if particle.species_id.is_some() {
                0.22
            } else {
                0.0
            };

            let rare_bonus = if particle.rare_trait != RareTrait::None {
                0.08
            } else {
                0.0
            };

            let edge_explorer_bonus = if particle.x.abs() > 0.82 || particle.y.abs() > 0.82 {
                pathfinder_relief
            } else {
                0.0
            };

            let baseline_survival = 0.62;

            let survival = (baseline_survival
                + energy_score * 0.18
                + health_score * 0.18
                + clustered_bonus
                + species_bonus
                + rare_bonus
                + edge_explorer_bonus
                - old_age_pressure)
                .clamp(0.35, 0.9995)
                * adaptive_stability.clamp(0.96, 1.02);

            let keep =
                particle.energy > 0.0 && particle.health > 0.0 && rng.gen_bool(survival as f64);
            if !keep {
                removed_ids.extend(particle.entity_id);
            }
            keep
        });
        if !removed_ids.is_empty() {
            if let Some(m) = &mut self.morphology {
                let living: Vec<_> = self.particles.iter().filter_map(|p| p.entity_id).collect();
                m.graph.retain_living(&living);
            }
        }
        for id in removed_ids {
            match self.lineage.death(self.age, id) {
                Ok(()) => {
                    if let Some(census) = &mut self.experiment_census {
                        census.died = census.died.saturating_add(1);
                    }
                }
                Err(error) => self.protect_lineage(error),
            }
        }

        let density_particle_floor = 0usize;

        if self.particles.len() < density_particle_floor {
            self.push_event("genesis lockdown: particle refill suppressed");
        }
        let after = self.particles.len();

        if after < before {
            self.memory.total_deaths += (before - after) as u64;
        }
    }

    fn apply_early_dispersal(&mut self) {
        if self.particles.is_empty() {
            return;
        }

        let warmup_left = 1.0 - (self.age as f32 / DISPERSAL_WARMUP_TICKS as f32).clamp(0.0, 1.0);

        let mut cx = 0.0;
        let mut cy = 0.0;

        for particle in &self.particles {
            cx += particle.x;
            cy += particle.y;
        }

        cx /= self.particles.len() as f32;
        cy /= self.particles.len() as f32;

        for particle in &mut self.particles {
            let dx = particle.x - cx;
            let dy = particle.y - cy;
            let len = (dx * dx + dy * dy).sqrt().max(0.001);

            let center_pullout = if particle.x.abs() < 0.72 && particle.y.abs() < 0.72 {
                1.0
            } else {
                0.35
            };

            let jitter_x =
                (self.seed as f32 * 0.000001 + particle.y * 19.0 + self.age as f32 * 0.021).sin();
            let jitter_y =
                (self.seed as f32 * 0.000002 + particle.x * 23.0 - self.age as f32 * 0.017).cos();

            let force = warmup_left * center_pullout * 0.0065;

            particle.vx += (dx / len) * force + jitter_x * force * 0.55;
            particle.vy += (dy / len) * force + jitter_y * force * 0.55;

            particle.genome.bonding =
                (particle.genome.bonding - warmup_left * 0.00022).clamp(0.5, 2.25);
            particle.genome.orbit =
                (particle.genome.orbit + warmup_left * 0.00010).clamp(0.0, 1.55);
        }
    }

    fn apply_migration_pressure(&mut self) {
        if self.particles.is_empty() {
            return;
        }

        let mut cx = 0.0;
        let mut cy = 0.0;

        for particle in &self.particles {
            cx += particle.x;
            cy += particle.y;
        }

        cx /= self.particles.len() as f32;
        cy /= self.particles.len() as f32;

        let mut avg_radius = 0.0;

        for particle in &self.particles {
            avg_radius += (particle.x * particle.x + particle.y * particle.y).sqrt();
        }

        avg_radius /= self.particles.len() as f32;

        let root_bias = self.memory.pathfinder_bias();
        let corridor_bias = self.memory.corridor_pressure();
        let crowding_bias = if avg_radius < 0.62 { 1.0 } else { 0.0 };
        let early_bias = if self.age < STRUCTURE_WARMUP_TICKS {
            1.0
        } else {
            0.0
        };

        let migration_strength = (0.0022
            + root_bias * 0.007
            + corridor_bias * 0.0035
            + crowding_bias * 0.007
            + early_bias * 0.006)
            .clamp(0.0, 0.021);

        if migration_strength <= 0.0 {
            return;
        }

        for particle in &mut self.particles {
            let away_x = particle.x - cx;
            let away_y = particle.y - cy;
            let len = (away_x * away_x + away_y * away_y).sqrt().max(0.001);

            let radial = (particle.x * particle.x + particle.y * particle.y).sqrt();

            let dish_room = (1.16 - radial).clamp(0.0, 1.0);
            let edge_softener = if radial > 1.03 {
                (1.18 - radial).clamp(0.0, 1.0)
            } else {
                1.0
            };

            let mid_dish_bonus = if radial > 0.44 && radial < 1.02 {
                1.0
            } else {
                0.55
            };

            let local_push = migration_strength * dish_room.max(0.18) * edge_softener;

            particle.vx += (away_x / len) * local_push * mid_dish_bonus;
            particle.vy += (away_y / len) * local_push * mid_dish_bonus;

            let lane_strength = migration_strength
                * (0.10 + root_bias * 0.26 + corridor_bias * 0.32)
                * mid_dish_bonus;

            particle.vx += (-particle.y) * lane_strength;
            particle.vy += particle.x * lane_strength;

            if radial < 0.42 {
                let center_release = migration_strength * (0.55 + early_bias * 0.45);
                particle.vx += (away_x / len) * center_release;
                particle.vy += (away_y / len) * center_release;
            }

            if radial > 1.08 {
                let boundary_nudge = (radial - 1.08).clamp(0.0, 0.22) * 0.018;
                particle.vx -= (particle.x / radial.max(0.001)) * boundary_nudge;
                particle.vy -= (particle.y / radial.max(0.001)) * boundary_nudge;
            }

            let organic_wander =
                ((self.seed as f32 * 0.000003 + particle.x * 11.0 + self.age as f32 * 0.006).sin()
                    + (particle.y * 13.0 - self.age as f32 * 0.004).cos())
                    * migration_strength
                    * 0.22;

            particle.vx += organic_wander * particle.y.signum();
            particle.vy -= organic_wander * particle.x.signum();
        }

        if self.age.is_multiple_of(450) {
            self.push_event("organic migration pressure broadened dish paths");
        }
    }

    fn thin_overgrown_substrate_pressure(&mut self) {
        self.memory.note(format!(
            "[{}] substrate throttle pressure engaged",
            self.age
        ));
    }

    fn evolve_attraction_matrix(&mut self, intensity: f32) {
        let recovery_bias = self.memory.substrate_recovery_bias();
        let mutation_pressure = self.memory.mutation_pressure();
        let pathfinder_bias = self.memory.pathfinder_bias();
        let corridor_pressure = self.memory.corridor_pressure();

        for a in 0..TRIBE_COUNT {
            for b in 0..TRIBE_COUNT {
                let value = self.rules[a][b];

                let stabilizer = if a == b {
                    0.006 + recovery_bias * 0.01
                } else {
                    0.0
                };

                let corridor_split = if a != b && value > 0.28 {
                    -corridor_pressure * 0.006
                } else if a == b {
                    pathfinder_bias * 0.003
                } else {
                    0.0
                };

                let mutation_drift = if a != b {
                    ((a as f32 * 1.37 + b as f32 * 2.11 + self.age as f32 * 0.007).cos())
                        * mutation_pressure
                        * intensity
                        * 0.004
                } else {
                    0.0
                };

                let chaos_drift = ((self.age as f32 * 0.013 + a as f32 * 1.7 + b as f32 * 2.3)
                    .sin())
                    * intensity
                    * 0.12;

                self.rules[a][b] =
                    (value + stabilizer + corridor_split + mutation_drift + chaos_drift)
                        .clamp(-1.0, 1.0);
            }
        }

        self.measure_matrix();
    }

    fn reinforce_matrix_from_clusters(&mut self) {
        if self.clusters.clusters.is_empty() {
            return;
        }

        let mut tribe_counts = [0usize; TRIBE_COUNT];

        for cluster in &self.clusters.clusters {
            if cluster.size >= 8 {
                tribe_counts[cluster.dominant.index()] += cluster.size;
            }
        }

        let total: usize = tribe_counts.iter().sum();

        if total == 0 {
            return;
        }

        let corridor_pressure = self.memory.corridor_pressure();

        for tribe in 0..TRIBE_COUNT {
            let share = tribe_counts[tribe] as f32 / total as f32;

            if share <= 0.08 {
                continue;
            }

            let self_reinforce = 0.004 + share * 0.018 - corridor_pressure * 0.004;
            let neighbor = (tribe + 1) % TRIBE_COUNT;
            let counter = (tribe + TRIBE_COUNT - 1) % TRIBE_COUNT;

            self.rules[tribe][tribe] = (self.rules[tribe][tribe] + self_reinforce).clamp(-1.0, 1.0);
            self.rules[tribe][neighbor] =
                (self.rules[tribe][neighbor] + share * 0.006).clamp(-1.0, 1.0);
            self.rules[tribe][counter] =
                (self.rules[tribe][counter] - share * 0.005).clamp(-1.0, 1.0);
        }

        self.measure_matrix();
    }

    pub fn reset_particles(&mut self) {
        self.reseed_particles();
        self.save_all();
    }

    fn reseed_particles(&mut self) {
        self.reseed_particle_count(PARTICLE_COUNT);
    }

    fn reseed_particle_count(&mut self, count: usize) {
        self.reseed_habitat(count, (64, 36));
    }

    fn reseed_habitat(&mut self, count: usize, shape: (usize, usize)) {
        if let Some(census) = &mut self.experiment_census {
            *census = ExperimentCensus::default();
        }
        // A reseed starts a distinct simulation history, not a mass ecological death.
        self.lineage = LineageLedger::default();
        self.colony_history = ColonyHistory::default();
        self.observatory_history = ObservatoryHistory::default();
        self.observer.select_entity(None);
        // Reset graph identity before the lineage allocator can reuse IDs. Keep only
        // a currently enabled preference for the new world; paused old history is gone.
        self.morphology = self.morphology_enabled().then(|| MorphologyState {
            enabled: true,
            graph: Morphology::default(),
        });
        self.symbiosis = self.symbiosis_enabled().then(SymbiosisState::new);
        self.cathedral = self.cathedral_running().then(CathedralState::new);
        self.gaia = self
            .gaia_scenario()
            .map(|scenario| GaiaState::new(self.seed, scenario));
        let mut rng = StdRng::seed_from_u64(self.seed ^ self.age);

        self.particles.clear();
        self.clusters = ClusterTracker::new();
        self.species_bank = SpeciesBank::new();
        self.ecology = Ecology::new(self.seed ^ self.age);
        self.substrate = CellularAutomata::new(self.seed ^ self.age ^ 0xC011, shape.0, shape.1);
        self.smarticle_field = SmarticleField::from_seed(self.seed ^ self.age ^ 0x5A17_C1E5);
        self.pattern_field = PatternField::new(96, 48, FieldConfig::default());
        self.axiom_lattice = AxiomLattice::new(self.seed ^ self.age ^ 0xA011_0C1C, 96, 48);

        for i in 0..count {
            let tribe = Tribe::from_index(i % TRIBE_COUNT);

            let entity_id = self.record_birth(0, None, None);
            self.particles.push(Particle {
                entity_id,
                x: rng.gen_range(-1.17..1.17),
                y: rng.gen_range(-1.17..1.17),
                vx: rng.gen_range(-0.020..0.020),
                vy: rng.gen_range(-0.020..0.020),
                tribe,
                age: 0,
                health: rng.gen_range(58.0..100.0),
                energy: rng.gen_range(60.0..110.0),
                mass: rng.gen_range(0.58..1.32),
                cluster_id: None,
                species_id: None,
                rare_trait: RareTrait::None,
                genome: Genome {
                    perception: rng.gen_range(0.145..0.285),
                    hunger: rng.gen_range(0.009..0.023),
                    bonding: rng.gen_range(0.58..1.42),
                    volatility: rng.gen_range(0.82..1.55),
                    orbit: rng.gen_range(0.10..1.02),
                    membrane: rng.gen_range(0.0..0.92),
                    metabolism: rng.gen_range(0.008..0.024),
                    fertility: rng.gen_range(0.55..1.18),
                },
            });
        }

        self.age = 0;
        self.generation = 0;
        self.environment = Environment::Calm;

        self.measure();
        self.measure_matrix();
        self.push_event("particle field reseeded across full dish");
        self.push_event("trunk-root substrate reseeded from bottom band");
        self.sample_observatory();
    }

    fn reseed_extinction_remnant(&mut self) {
        if !self.particles.is_empty() {
            return;
        }

        let mut rng = StdRng::seed_from_u64(self.seed ^ self.age ^ 0xE771_7EAF);
        let remnant_count = 128usize.min(MAX_PARTICLES);

        for i in 0..remnant_count {
            let tribe = Tribe::from_index(i % TRIBE_COUNT);

            let entity_id = self.record_birth(self.age, None, None);
            self.particles.push(Particle {
                entity_id,
                x: rng.gen_range(-1.10..1.10),
                y: rng.gen_range(-1.10..1.10),
                vx: rng.gen_range(-0.018..0.018),
                vy: rng.gen_range(-0.018..0.018),
                tribe,
                age: 0,
                health: rng.gen_range(72.0..112.0),
                energy: rng.gen_range(80.0..125.0),
                mass: rng.gen_range(0.58..1.32),
                cluster_id: None,
                species_id: None,
                rare_trait: RareTrait::None,
                genome: Genome {
                    perception: rng.gen_range(0.150..0.295),
                    hunger: rng.gen_range(0.008..0.020),
                    bonding: rng.gen_range(0.62..1.48),
                    volatility: rng.gen_range(0.78..1.48),
                    orbit: rng.gen_range(0.10..1.08),
                    membrane: rng.gen_range(0.08..1.00),
                    metabolism: rng.gen_range(0.007..0.020),
                    fertility: rng.gen_range(0.72..1.32),
                },
            });
        }

        if let Some(census) = &mut self.experiment_census {
            census.extinction_events = census.extinction_events.saturating_add(1);
        }
        self.memory.total_deaths = self.memory.total_deaths.saturating_add(1);
        self.push_event("extinction failsafe: genesis remnant reseeded");
    }

    pub fn randomize_world(&mut self) {
        self.save_all();

        self.seed = now_seed();
        self.rules = build_rule_matrix(self.seed);
        self.memory = MemoryBank::new(self.seed);
        self.events.clear();

        self.reset_particles();
        self.push_event("new trunk-root symbiote seed generated");
    }
    pub fn save_all(&mut self) {
        if let Err(error) = self.save_on_exit() {
            self.push_event(&format!("Save failed: {error:#}"));
        }
    }

    pub fn save_on_exit(&mut self) -> anyhow::Result<()> {
        if self.save_protection.is_some() {
            return Ok(());
        }
        self.update_memory();
        self.save_ecosystem()
    }

    fn reinforce_pattern_field_from_clusters(&mut self) {
        for cluster in &self.clusters.clusters {
            if cluster.size < 4 {
                continue;
            }

            let archetype = cluster.effective_archetype();
            let kind = match archetype {
                Some(Archetype::Reaper) | Some(Archetype::Hunter) => PatternKind::Swarmfront,
                Some(Archetype::Harvester)
                | Some(Archetype::Grazer)
                | Some(Archetype::Mycelial) => PatternKind::Nest,
                Some(Archetype::Orbiter) => PatternKind::Halo,
                Some(Archetype::Architect) | Some(Archetype::Leviathan) => PatternKind::Lattice,
                Some(Archetype::Swarmer) => PatternKind::Chain,
                Some(Archetype::Phantom) => PatternKind::Glider,
                Some(Archetype::Parasite) | None => PatternKind::Bloom,
            };

            let speed = (cluster.vx * cluster.vx + cluster.vy * cluster.vy)
                .sqrt()
                .clamp(0.0, 1.0);

            let signature = PatternSignature {
                kind,
                motion: if speed > 0.025 {
                    PatternMotion::Translate
                } else if cluster.membrane > 42.0 {
                    PatternMotion::Pulse
                } else {
                    PatternMotion::Static
                },
                stability: (cluster.stability / 100.0).clamp(0.0, 1.0),
                pulse: ((cluster.membrane / 100.0) * 0.62 + speed * 0.38).clamp(0.0, 1.0),
                drift: (cluster.drift_heat / 100.0).clamp(0.0, 1.0),
                cohesion: (cluster.size as f32 / 80.0).clamp(0.0, 1.0),
                fertility: cluster.avg_genome.fertility.clamp(0.0, 1.0),
                danger: if matches!(archetype, Some(Archetype::Reaper) | Some(Archetype::Hunter)) {
                    0.85
                } else {
                    0.0
                },
            };

            self.pattern_field
                .reinforce_world(cluster.x, cluster.y, signature, cluster.vx, cluster.vy);
        }
    }

    fn build_archetype_lookup(&self) -> ArchetypeLookup {
        ArchetypeLookup {
            species: self
                .species_bank
                .species
                .iter()
                .map(|species| (species.id, species.archetype))
                .collect(),
            clusters: self
                .clusters
                .clusters
                .iter()
                .filter_map(|cluster| Some((cluster.id, cluster.effective_archetype()?)))
                .collect(),
        }
    }

    fn load_ecosystem() -> anyhow::Result<Option<Self>> {
        if let Some(loaded) =
            crate::archive_store::load(Path::new(CHRONICLE_PATH), Self::decode_chronicle)?
        {
            let protection = if loaded.warnings.is_empty() {
                None
            } else {
                Some(format!(
                    "Recovered {} without overwriting newer data: {}",
                    loaded.source.display(),
                    loaded.warnings.join("; ")
                ))
            };
            return Ok(Some(Self::restore(loaded.value, protection)));
        }
        let Some(state) = crate::persistence::load_legacy::<EcosystemState>(
            Path::new(ECOSYSTEM_PATH),
            Path::new(ECOSYSTEM_SCHEMA_PATH),
            ECOSYSTEM_SCHEMA_VERSION,
        )?
        else {
            return Ok(None);
        };
        state.validate()?;
        anyhow::ensure!(
            state.morphology.is_none()
                && state.symbiosis.is_none()
                && state.cathedral.is_none()
                && state.gaia.is_none(),
            "unexpected experimental layer in legacy archive"
        );
        Self::validate_lineage(&state)?;
        Ok(Some(Self::restore(state, None)))
    }

    fn decode_chronicle(bytes: &[u8]) -> anyhow::Result<EcosystemState> {
        let state: EcosystemState = crate::chronicle_schema::decode(bytes)?;
        state.validate()?;
        state
            .smarticle_field
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("missing Smarticle snapshot"))?
            .validate_snapshot()
            .map_err(|error| anyhow::anyhow!("invalid Smarticle snapshot: {error}"))?;
        state
            .pattern_field
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("missing PatternField snapshot"))?
            .validate_snapshot()
            .map_err(|error| anyhow::anyhow!("invalid PatternField snapshot: {error}"))?;
        state
            .axiom_lattice
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("missing Axiom snapshot"))?
            .validate_snapshot()
            .map_err(|error| anyhow::anyhow!("invalid Axiom snapshot: {error}"))?;
        Self::validate_lineage(&state)?;
        if let Some(morphology) = &state.morphology {
            morphology
                .graph
                .validate_snapshot()
                .map_err(|error| anyhow::anyhow!("invalid Morphology snapshot: {error}"))?;
            let lineage = state
                .lineage
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("morphology snapshot requires stable lineage"))?;
            anyhow::ensure!(
                morphology.graph.entity_ids().all(|id| lineage.is_alive(id)),
                "morphology roster contains nonliving entity"
            );
        }
        if let Some(symbiosis) = &state.symbiosis {
            anyhow::ensure!(state.lineage.is_some(), "Symbiosis requires stable lineage");
            anyhow::ensure!(
                symbiosis.field.is_valid(),
                "invalid Symbiosis chemistry field"
            );
            if let Some(last) = &symbiosis.last {
                last.validate(state.age)?;
            }
        }
        if let Some(cathedral) = &state.cathedral {
            Self::validate_cathedral(&state, cathedral)?;
        }
        if let Some(gaia) = &state.gaia {
            gaia.validate(state.age)?;
        }
        if let Some(history) = &state.colony_history {
            history.validate_snapshot()?;
            anyhow::ensure!(
                history
                    .events()
                    .back()
                    .is_none_or(|event| event.tick <= state.age),
                "colony census event beyond world tick"
            );
        }
        Ok(state)
    }

    fn validate_cathedral(
        state: &EcosystemState,
        cathedral: &CathedralState,
    ) -> anyhow::Result<()> {
        use anyhow::ensure;
        ensure!(
            cathedral.ledger.is_valid() && cathedral.ledger.last_tick() == cathedral.last_observed,
            "invalid Cathedral ancestry"
        );
        let morph = state
            .morphology
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("Cathedral requires a Morphogenesis graph"))?;
        let mut observed = BTreeSet::new();
        for body in &cathedral.bodies {
            body.validate_snapshot()
                .map_err(|error| anyhow::anyhow!("invalid Cathedral phenotype: {error}"))?;
            ensure!(
                body.members.iter().all(|id| observed.insert(*id)),
                "duplicate Cathedral member"
            );
        }
        ensure!(
            observed.len() <= MAX_PARTICLES,
            "Cathedral roster exceeds population bound"
        );
        let catalog_memberships: BTreeSet<_> = cathedral
            .bodies
            .iter()
            .map(|b| b.members.as_slice())
            .collect();
        let ancestry_memberships: BTreeSet<_> = cathedral
            .ledger
            .bodies()
            .iter()
            .map(|b| b.members.as_slice())
            .collect();
        ensure!(
            catalog_memberships == ancestry_memberships,
            "Cathedral phenotype/ancestry topology mismatch"
        );
        if let Some(tick) = cathedral.last_observed {
            ensure!(
                tick <= state.age
                    && cathedral
                        .ledger
                        .events()
                        .back()
                        .is_none_or(|event| event.tick <= tick),
                "Cathedral observation beyond saved tick"
            );
            if tick == state.age {
                let inputs: Vec<_> = state
                    .particles
                    .iter()
                    .filter_map(|p| {
                        Some(CathedralInput {
                            id: p.entity_id?,
                            species: symbiosis_guild(p),
                            x: p.x,
                            y: p.y,
                            vx: p.vx,
                            vy: p.vy,
                            energy: p.energy,
                        })
                    })
                    .collect();
                let physical = morph
                    .graph
                    .observe_bodies(&inputs)
                    .map_err(|error| anyhow::anyhow!("invalid Cathedral graph: {error}"))?;
                let physical_memberships: BTreeSet<_> =
                    physical.iter().map(|b| b.members.as_slice()).collect();
                ensure!(
                    catalog_memberships == physical_memberships,
                    "Cathedral record differs from physical graph"
                );
            }
        } else {
            ensure!(
                cathedral.bodies.is_empty() && cathedral.ledger.events().is_empty(),
                "Cathedral history has no observation tick"
            );
        }
        if let Some(bud) = cathedral.last_bud {
            ensure!(
                bud.tick > 0
                    && bud.tick <= state.age
                    && bud.parent.get() != 0
                    && bud.child > bud.parent
                    && (0.0..=24.0).contains(&bud.energy_debit)
                    && (0.0..=bud.energy_debit).contains(&bud.energy_inherited)
                    && bud.energy_inherited > 0.0,
                "invalid Cathedral bud record"
            );
        }
        Ok(())
    }

    fn validate_lineage(state: &EcosystemState) -> anyhow::Result<()> {
        if let Some(ledger) = &state.lineage {
            ledger.validate_snapshot()?;
            let ids: BTreeSet<_> = state.particles.iter().filter_map(|p| p.entity_id).collect();
            anyhow::ensure!(
                ids.len() == state.particles.len(),
                "missing or duplicate particle identity"
            );
            anyhow::ensure!(
                ledger.living_ids().eq(ids.iter().copied()),
                "lineage roster differs from saved particles"
            );
            anyhow::ensure!(
                ledger.events().back().is_none_or(|e| e.tick <= state.age),
                "lineage event beyond world tick"
            );
        } else {
            anyhow::ensure!(
                state.particles.iter().all(|p| p.entity_id.is_none()),
                "particle identity present without its lineage"
            );
        }
        Ok(())
    }

    fn record_birth(
        &mut self,
        tick: u64,
        parent: Option<EntityId>,
        partner: Option<EntityId>,
    ) -> Option<EntityId> {
        let result = match (parent, partner) {
            (Some(a), Some(b)) => self.lineage.recombine(tick, [a, b]),
            (parent, None) => self.lineage.birth(tick, parent),
            (None, Some(_)) => self.lineage.adopt(tick),
        };
        match result {
            Ok(id) => {
                self.note_experiment_birth();
                Some(id)
            }
            Err(error) => {
                self.protect_lineage(error);
                None
            }
        }
    }

    fn protect_lineage(&mut self, error: crate::lineage::LineageError) {
        self.save_protection = Some(format!("Lineage record rejected: {error}"));
        self.push_event("Lineage error; prior archive protected");
    }

    fn restore(mut state: EcosystemState, save_protection: Option<String>) -> Self {
        let lineage = state.lineage.take().unwrap_or_else(|| {
            let mut ledger = LineageLedger::default();
            for particle in &mut state.particles {
                // Legacy saves have no evidence for birth time or parentage.
                particle.entity_id = ledger.adopt(state.age).ok();
            }
            ledger
        });
        let mut app = Self {
            particles: state.particles,
            rules: state.rules,
            clusters: state.clusters,
            species_bank: state.species_bank,
            ecology: state.ecology,
            substrate: state.substrate,
            smarticle_field: state
                .smarticle_field
                .unwrap_or_else(|| SmarticleField::from_seed(state.seed ^ state.age ^ 0x5A17_C1E5)),
            pattern_field: state
                .pattern_field
                .unwrap_or_else(|| PatternField::new(96, 48, FieldConfig::default())),
            axiom_lattice: state
                .axiom_lattice
                .unwrap_or_else(|| AxiomLattice::new(state.seed ^ state.age ^ 0xA011_0C1C, 96, 48)),
            memory: state.memory,
            lineage,
            colony_history: state.colony_history.unwrap_or_default(),
            morphology: state.morphology,
            symbiosis: state.symbiosis,
            cathedral: state.cathedral,
            gaia: state.gaia,
            seed: state.seed,
            age: state.age,
            generation: state.generation,
            observer: ObserverState::new(state.tick_ms),
            observatory_history: ObservatoryHistory::default(),
            experiment_census: None,
            energy: 0.0,
            cohesion: 0.0,
            chaos: 0.0,
            drift: 0.0,
            population: 0.0,
            matrix_attraction: 0.0,
            matrix_repulsion: 0.0,
            tree_profile: TreeProfile::default(),
            matrix_pressure: 0.0,
            environment: state.environment,
            events: recent_events(state.events),
            save_protection,
        };
        app.measure();
        app.measure_matrix();
        app
    }

    fn snapshot(&self) -> EcosystemState {
        EcosystemState {
            particles: self.particles.clone(),
            rules: self.rules,
            clusters: ClusterTracker {
                clusters: self.clusters.clusters.clone(),
                next_id: self.clusters.next_id,
            },
            species_bank: self.species_bank.clone(),
            ecology: self.ecology.clone(),
            substrate: self.substrate.clone(),
            memory: self.memory.clone(),
            seed: self.seed,
            age: self.age,
            generation: self.generation,
            tick_ms: self.observer.tick_ms(),
            environment: self.environment,
            events: self.events.iter().cloned().collect(),
            smarticle_field: Some(self.smarticle_field.clone()),
            pattern_field: Some(self.pattern_field.clone()),
            axiom_lattice: Some(self.axiom_lattice.clone()),
            lineage: Some(self.lineage.clone()),
            colony_history: Some(self.colony_history.clone()),
            morphology: self.morphology.clone(),
            symbiosis: self.symbiosis.clone(),
            cathedral: self.cathedral.clone(),
            gaia: self.gaia.clone(),
        }
    }

    fn save_ecosystem(&self) -> anyhow::Result<()> {
        let bytes = crate::chronicle_schema::encode(&self.snapshot())?;
        crate::archive_store::save(Path::new(CHRONICLE_PATH), &bytes, |bytes| {
            Self::decode_chronicle(bytes).map(|_| ())
        })?;
        Ok(())
    }

    fn process_cluster_events(&mut self, events: ClusterEvents) {
        if events.births > 0 {
            self.memory.total_births += events.births as u64;
            self.push_event(&format!("{} organism cluster(s) formed", events.births));
        }

        if events.merges > 0 {
            self.memory.total_merges += events.merges as u64;
            self.push_event("clusters merged into a larger body");
            self.memory
                .note(format!("[{}] merge event detected", self.age));
        }

        if events.splits > 0 {
            self.memory.total_splits += events.splits as u64;
            self.push_event("cluster split into daughter forms");
            self.memory
                .note(format!("[{}] split event detected", self.age));
        }

        if events.extinctions > 0 {
            self.memory.total_extinctions += events.extinctions as u64;
            self.push_event(&format!("{} species went extinct", events.extinctions));
        }
    }

    fn shift_environment(&mut self) {
        let roll = hash(self.seed, self.age as usize, self.generation as usize) % 100;
        let pathfinder_bias = self.memory.pathfinder_bias();

        self.environment = if pathfinder_bias > 0.55 && roll > 40 {
            Environment::Drift
        } else {
            match roll {
                0..=44 => Environment::Calm,
                45..=58 => Environment::Bloom,
                59..=68 => Environment::Hunger,
                69..=84 => Environment::Drift,
                _ => Environment::Storm,
            }
        };

        self.push_event(&format!(
            "environment shifted to {}",
            self.environment.name()
        ));
    }

    fn measure(&mut self) {
        if self.particles.is_empty() {
            return;
        }

        let mut speed_sum = 0.0;
        let mut cx = 0.0;
        let mut cy = 0.0;

        for particle in &self.particles {
            speed_sum += (particle.vx * particle.vx + particle.vy * particle.vy).sqrt();
            cx += particle.x;
            cy += particle.y;
        }

        cx /= self.particles.len() as f32;
        cy /= self.particles.len() as f32;

        let mut spread = 0.0;

        for particle in &self.particles {
            let dx = particle.x - cx;
            let dy = particle.y - cy;

            spread += (dx * dx + dy * dy).sqrt();
        }

        spread /= self.particles.len() as f32;

        self.energy = (speed_sum / self.particles.len() as f32 * 1750.0).clamp(0.0, 100.0);
        self.cohesion = ((1.52 - spread) * 70.0).clamp(0.0, 100.0);
        self.chaos = (self.energy * 0.72 + spread * 24.0).clamp(0.0, 100.0);
        self.drift = ((cx.abs() + cy.abs()) * 55.0).clamp(0.0, 100.0);
        self.population =
            ((self.particles.len() as f32 / MAX_PARTICLES as f32) * 100.0).clamp(0.0, 100.0);
    }

    fn measure_matrix(&mut self) {
        let mut attraction = 0.0;
        let mut repulsion = 0.0;
        let mut tension = 0.0;

        for row in &self.rules[..TRIBE_COUNT] {
            for &value in &row[..TRIBE_COUNT] {
                if value >= 0.0 {
                    attraction += value;
                } else {
                    repulsion += value.abs();
                }

                tension += value.abs();
            }
        }

        let max = (TRIBE_COUNT * TRIBE_COUNT) as f32;

        self.matrix_attraction = ((attraction / max) * 100.0).clamp(0.0, 100.0);
        self.matrix_repulsion = ((repulsion / max) * 100.0).clamp(0.0, 100.0);
        self.matrix_pressure = ((tension / max) * 100.0).clamp(0.0, 100.0);
    }

    fn active_particle_archetype_counts(&self) -> [usize; 11] {
        let lookup = self.build_archetype_lookup();
        let mut counts = [0usize; 11];

        for particle in &self.particles {
            let archetype = lookup
                .for_particle(particle)
                .unwrap_or_else(|| derive_archetype(particle.genome, particle.rare_trait, 1));

            counts[archetype.index()] += 1;
        }

        counts
    }

    fn update_memory(&mut self) {
        self.memory.seed = self.seed;

        self.memory.longest_age = self.memory.longest_age.max(self.age);
        self.memory.highest_generation = self.memory.highest_generation.max(self.generation);
        self.memory.peak_population = self.memory.peak_population.max(self.particles.len());
        self.memory.peak_clusters = self.memory.peak_clusters.max(self.clusters.clusters.len());
        self.memory.peak_species = self
            .memory
            .peak_species
            .max(self.species_bank.active_count());
        self.memory.peak_living_cells = self
            .memory
            .peak_living_cells
            .max(self.substrate.living_cells());

        let particle_archetype_counts = self.active_particle_archetype_counts();
        self.memory.observe_archetypes(particle_archetype_counts);

        let mut primitive_population = 0usize;
        let mut evolved_population = 0usize;
        let mut mature_population = 0usize;
        let mut mature_evolved_population = 0usize;

        for particle in &self.particles {
            let evolved = particle.species_id.is_some();

            if evolved {
                evolved_population += 1;
            } else {
                primitive_population += 1;
            }

            if particle.age >= 90 {
                mature_population += 1;

                if evolved {
                    mature_evolved_population += 1;
                }
            }
        }

        self.memory.observe_evolution_stage(
            primitive_population,
            evolved_population,
            mature_population,
            mature_evolved_population,
        );

        self.memory.observe_substrate(
            self.substrate.living_cells(),
            self.substrate.total_cells(),
            self.substrate.protected_cells(),
            0,
        );

        self.memory.observe_density(DensitySnapshot::new(
            self.substrate.width,
            self.substrate.height,
            self.substrate.living_cells(),
            self.particles.len(),
            self.substrate.protected_cells(),
        ));

        let rare_count = self
            .particles
            .iter()
            .filter(|particle| particle.rare_trait != RareTrait::None)
            .count();

        self.memory.peak_rare_lifeforms = self.memory.peak_rare_lifeforms.max(rare_count);

        let mut counts = [0usize; 11];

        for species in self
            .species_bank
            .species
            .iter()
            .filter(|species| !species.extinct)
        {
            counts[species.archetype.index()] += 1;
        }

        self.memory.peak_harvesters = self
            .memory
            .peak_harvesters
            .max(counts[Archetype::Harvester.index()]);

        self.memory.peak_reapers = self
            .memory
            .peak_reapers
            .max(counts[Archetype::Reaper.index()]);

        let archetypes = [
            Archetype::Swarmer,
            Archetype::Hunter,
            Archetype::Grazer,
            Archetype::Orbiter,
            Archetype::Parasite,
            Archetype::Architect,
            Archetype::Leviathan,
            Archetype::Mycelial,
            Archetype::Phantom,
            Archetype::Harvester,
            Archetype::Reaper,
        ];

        let mut best = 0;

        for i in 1..11 {
            if counts[i] > counts[best] {
                best = i;
            }
        }

        self.memory.dominant_archetype = archetypes[best].name().to_string();

        if let Some(zone) = self.ecology.zones.iter().max_by(|a, b| {
            a.strength
                .partial_cmp(&b.strength)
                .unwrap_or(std::cmp::Ordering::Equal)
        }) {
            self.memory.richest_zone = zone.kind.name().to_string();
        }

        for cluster in &self.clusters.clusters {
            self.memory.strongest_cluster_size =
                self.memory.strongest_cluster_size.max(cluster.size);
            self.memory.strongest_cluster_age = self.memory.strongest_cluster_age.max(cluster.age);
        }
    }

    fn adaptive_summary(&self) -> String {
        format!(
            "memory root:{:.2} corridor:{:.2} substrate:{:.2} mutation:{:.2}",
            self.memory.root_avoidance_pressure(),
            self.memory.corridor_pressure(),
            self.memory.substrate_throttle_pressure(),
            self.memory.mutation_pressure()
        )
    }

    fn push_event(&mut self, msg: &str) {
        self.events.push_back(format!("[{}] {}", self.age, msg));

        self.events
            .drain(..self.events.len().saturating_sub(EVENT_HISTORY_LIMIT));
    }
}

const EVENT_HISTORY_LIMIT: usize = 9;

fn symbiosis_guild(p: &Particle) -> u64 {
    // Before species classification, tribe is an ecological guild, not a species claim.
    p.species_id.unwrap_or(u64::MAX - p.tribe.index() as u64)
}

fn symbiosis_nutrient_demand(guild: u64, stock: f64, signal: f64) -> f64 {
    let (base, sensitivity) = match guild % 3 {
        0 => (0.025, 0.014),
        1 => (0.035, 0.009),
        _ => (0.045, 0.003),
    };
    (base + sensitivity * signal.clamp(0.0, 1.0)).min(stock)
}

fn recent_events(mut events: Vec<String>) -> VecDeque<String> {
    let cutoff = events.len().saturating_sub(EVENT_HISTORY_LIMIT);
    events.drain(..cutoff);
    VecDeque::from(events)
}

#[cfg(test)]
mod runtime_history_tests {
    use super::{recent_events, EVENT_HISTORY_LIMIT};

    #[test]
    fn legacy_history_retains_only_latest_entries_in_order() {
        let events = recent_events((0..20).map(|i| i.to_string()).collect());
        assert_eq!(events.len(), EVENT_HISTORY_LIMIT);
        assert_eq!(events.front().map(String::as_str), Some("11"));
        assert_eq!(events.back().map(String::as_str), Some("19"));
        assert!(recent_events(Vec::new()).is_empty());
    }
}

fn dist(ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let dx = ax - bx;
    let dy = ay - by;

    (dx * dx + dy * dy).sqrt()
}

fn hash(seed: u64, x: usize, y: usize) -> usize {
    let mut value = seed as usize;

    value ^= x.wrapping_mul(374_761_393);
    value ^= y.wrapping_mul(668_265_263);
    value = (value ^ (value >> 13)).wrapping_mul(1_274_126_177);

    value ^ (value >> 16)
}

fn inherited_pair_genome(a: Genome, b: Genome) -> Genome {
    Genome {
        perception: (a.perception + b.perception) / 2.0,
        hunger: (a.hunger + b.hunger) / 2.0,
        bonding: (a.bonding + b.bonding) / 2.0,
        volatility: (a.volatility + b.volatility) / 2.0,
        orbit: (a.orbit + b.orbit) / 2.0,
        membrane: (a.membrane + b.membrane) / 2.0,
        metabolism: (a.metabolism + b.metabolism) / 2.0,
        fertility: (a.fertility + b.fertility) / 2.0,
    }
}

fn now_seed() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};

    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as u64
}

#[cfg(test)]
mod foundation_tests {
    use super::*;

    #[test]
    fn cluster_override_does_not_affect_other_members_of_same_species() {
        let lookup = ArchetypeLookup {
            species: HashMap::from([(7, Archetype::Harvester)]),
            clusters: HashMap::from([(11, Archetype::Reaper)]),
        };
        let mut particle = Particle {
            entity_id: None,
            x: 0.0,
            y: 0.0,
            vx: 0.0,
            vy: 0.0,
            tribe: Tribe::Moss,
            age: 0,
            health: 1.0,
            energy: 1.0,
            mass: 1.0,
            cluster_id: Some(11),
            species_id: Some(7),
            rare_trait: RareTrait::None,
            genome: Genome {
                perception: 0.2,
                hunger: 0.8,
                bonding: 1.0,
                volatility: 0.1,
                orbit: 0.1,
                membrane: 0.1,
                metabolism: 0.8,
                fertility: 0.8,
            },
        };
        assert!(matches!(
            lookup.for_particle(&particle),
            Some(Archetype::Reaper)
        ));
        particle.cluster_id = Some(12);
        assert!(matches!(
            lookup.for_particle(&particle),
            Some(Archetype::Harvester)
        ));
    }
}

#[cfg(test)]
mod chronicle_tests {
    use super::*;

    fn deterministic_fixture(seed: u64) -> App {
        App::seeded(
            seed,
            MemoryBank::new(seed),
            Some("test does not write saves".to_string()),
        )
    }

    #[test]
    fn equal_seeds_initialize_equal_worlds() {
        let a = deterministic_fixture(5701);
        let b = deterministic_fixture(5701);
        let other = deterministic_fixture(5702);
        let snapshot = |app: &App| crate::chronicle_schema::encode(&app.snapshot()).unwrap();
        assert_eq!(snapshot(&a), snapshot(&b));
        assert_ne!(snapshot(&a), snapshot(&other));
    }

    #[test]
    fn modern_snapshots_keep_full_fields_and_continue_for_fixed_ticks() {
        let mut uninterrupted = deterministic_fixture(5701);
        for _ in 0..24 {
            uninterrupted.step();
        }
        let encoded = crate::chronicle_schema::encode(&uninterrupted.snapshot()).unwrap();
        let mut resumed = App::restore(
            App::decode_chronicle(&encoded).unwrap(),
            Some("test does not write saves".to_string()),
        );
        assert_eq!(
            encoded,
            crate::chronicle_schema::encode(&resumed.snapshot()).unwrap()
        );

        for _ in 0..52 {
            uninterrupted.step();
            resumed.step();
        }

        assert_eq!(
            crate::chronicle_schema::encode(&uninterrupted.snapshot()).unwrap(),
            crate::chronicle_schema::encode(&resumed.snapshot()).unwrap()
        );
    }

    #[test]
    fn dormant_world_retains_v2_encoding_and_matches_untouched_twin() {
        let mut world = deterministic_fixture(5701);
        let mut untouched = deterministic_fixture(5701);
        world.set_morphology_enabled(false);
        for _ in 0..88 {
            world.step();
            untouched.step();
        }
        let bytes = crate::chronicle_schema::encode(&world.snapshot()).unwrap();
        assert!(
            bytes.starts_with(br#"{"format":"symbiote-ecosystem","version":2,"state":"#.as_slice())
        );
        assert!(
            serde_json::from_slice::<serde_json::Value>(&bytes).unwrap()["state"]
                .get("morphology")
                .is_none()
        );
        assert_eq!(
            bytes,
            crate::chronicle_schema::encode(&untouched.snapshot()).unwrap()
        );
        assert!(App::decode_chronicle(&bytes).is_ok());
    }

    fn bonded_world() -> App {
        let mut world = App::benchmark_world(187, 8);
        world.age = DISPERSAL_WARMUP_TICKS;
        for (i, p) in world.particles.iter_mut().enumerate() {
            p.x = i as f32 * 0.014;
            p.y = 0.0;
            p.vx = 0.0;
            p.vy = 0.0;
            p.energy = 60.0 + i as f32 * 10.0;
        }
        world.set_morphology_enabled(true);
        world.step();
        assert!(world.morphology_stats().0 > 0);
        assert_eq!(world.morphology_bonds().len(), world.morphology_stats().0);
        world
    }

    #[test]
    fn enabled_app_tick_archives_graph_and_continues_identically() {
        let mut world = bonded_world();
        let bytes = crate::chronicle_schema::encode(&world.snapshot()).unwrap();
        let mut value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(value["version"], 3);
        value["version"] = 2.into();
        assert!(App::verify_archive(&serde_json::to_vec(&value).unwrap()).is_err());
        let mut restored = App::open_archive_bytes(&bytes).unwrap();
        assert!(restored.morphology_enabled());
        assert_eq!(restored.morphology_stats(), world.morphology_stats());
        let mut control = App::open_archive_bytes(&bytes).unwrap();
        control.set_morphology_enabled(false);
        world.step();
        restored.step();
        control.step();
        assert!(world
            .particles
            .iter()
            .zip(&control.particles)
            .any(|(a, b)| { (a.vx, a.vy, a.energy) != (b.vx, b.vy, b.energy) }));
        for _ in 0..19 {
            world.step();
            restored.step();
        }
        assert_eq!(
            crate::chronicle_schema::encode(&world.snapshot()).unwrap(),
            crate::chronicle_schema::encode(&restored.snapshot()).unwrap()
        );
    }

    #[test]
    fn paused_graph_survives_archive_and_prunes_deaths_then_resets_on_reseed() {
        let mut world = bonded_world();
        world.set_morphology_enabled(false);
        assert!(world.morphology_bonds().is_empty());
        let dead = world.particles[0].entity_id.unwrap();
        let mut stale = world.snapshot();
        stale.particles.remove(0);
        stale
            .lineage
            .as_mut()
            .unwrap()
            .death(world.age, dead)
            .unwrap();
        let stale_bytes = crate::chronicle_schema::encode(&stale).unwrap();
        assert!(App::verify_archive(&stale_bytes)
            .unwrap_err()
            .to_string()
            .contains("morphology roster contains nonliving entity"));
        world.particles[0].energy = 0.0;
        world.apply_selection_pressure(&mut StdRng::seed_from_u64(7));
        assert!(!world
            .morphology
            .as_ref()
            .unwrap()
            .graph
            .entity_ids()
            .any(|id| id == dead));
        let bytes = crate::chronicle_schema::encode(&world.snapshot()).unwrap();
        let mut restored = App::open_archive_bytes(&bytes).unwrap();
        assert!(!restored.morphology_enabled());
        assert!(restored.morphology.is_some());
        assert_eq!(restored.morphology_stats(), world.morphology_stats());
        restored.set_morphology_enabled(true);
        restored.reseed_particle_count(8);
        assert!(restored.morphology_enabled());
        assert_eq!(restored.morphology_stats(), (0, 0));
        assert!(restored
            .morphology
            .as_ref()
            .unwrap()
            .graph
            .entity_ids()
            .next()
            .is_none());
    }

    fn assert_same_archive(expected: &[u8], actual: &[u8]) {
        if expected != actual {
            let at = expected
                .iter()
                .zip(actual)
                .position(|(a, b)| a != b)
                .unwrap_or(expected.len().min(actual.len()));
            let snippet = |bytes: &[u8]| {
                String::from_utf8_lossy(&bytes[at.saturating_sub(24)..(at + 32).min(bytes.len())])
                    .into_owned()
            };
            panic!(
                "Archive first differs at {at}: expected {:?}, actual {:?}",
                snippet(expected),
                snippet(actual)
            );
        }
    }

    #[test]
    fn symbiosis_nutrient_preferences_are_local_and_bounded() {
        let low = symbiosis_nutrient_demand(0, 2.0, 0.0);
        let high = symbiosis_nutrient_demand(2, 2.0, 0.0);
        assert!(high > low);
        let first_bias = symbiosis_nutrient_demand(0, 2.0, 1.0) - low;
        let second_bias = symbiosis_nutrient_demand(2, 2.0, 1.0) - high;
        assert!(first_bias > second_bias && second_bias > 0.0);
        assert_eq!(symbiosis_nutrient_demand(0, 0.01, 1.0), 0.01);
        assert_eq!(
            symbiosis_nutrient_demand(2, 2.0, 99.0),
            symbiosis_nutrient_demand(2, 2.0, 1.0)
        );
    }

    #[test]
    fn symbiosis_routes_energy_and_replays_a_real_v4_turn() {
        let mut live = App::benchmark_world(8731, 16);
        for (i, particle) in live.particles.iter_mut().enumerate() {
            particle.x = i as f32 * 0.009;
            particle.y = 0.0;
            particle.vx = 0.0;
            particle.vy = 0.0;
            particle.energy = if i % 2 == 0 { 135.0 } else { 40.0 };
        }
        let v2 = crate::chronicle_schema::encode(&live.snapshot()).unwrap();
        let mut control = App::open_archive_bytes(&v2).unwrap();
        control.set_symbiosis_enabled(false);
        assert_eq!(
            crate::chronicle_schema::encode(&control.snapshot()).unwrap(),
            v2
        );
        assert!(!control.symbiosis_enabled());

        live.set_symbiosis_enabled(true);
        live.step();
        control.step();
        let turn = live.symbiosis_turn().unwrap();
        turn.validate(live.age).unwrap();
        assert!(turn.nutrient_consumed > 0.0);
        assert!(turn.uptake_energy > 0.0 && turn.uptake_conversion_loss > 0.0);
        assert!(live
            .particles
            .iter()
            .zip(&control.particles)
            .any(|(a, b)| a.energy != b.energy));
        let bytes = crate::chronicle_schema::encode(&live.snapshot()).unwrap();
        assert!(bytes.starts_with(br#"{"format":"symbiote-ecosystem","version":4,"state":"#));
        for old_version in [2, 3] {
            let mut wrong: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            wrong["version"] = old_version.into();
            assert!(App::verify_archive(&serde_json::to_vec(&wrong).unwrap()).is_err());
        }
        let mut broken: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        broken["state"]["symbiosis"]["last"]["signal_end"] = 999.0.into();
        assert!(App::verify_archive(&serde_json::to_vec(&broken).unwrap()).is_err());

        let mut restored = App::open_archive_bytes(&bytes).unwrap();
        assert!(restored.symbiosis_enabled());
        assert_eq!(restored.symbiosis_turn().unwrap().turn, live.age);
        let reencoded = crate::chronicle_schema::encode(&restored.snapshot()).unwrap();
        assert_same_archive(&bytes, &reencoded);
        for _ in 0..10 {
            live.step();
            restored.step();
        }
        assert_same_archive(
            &crate::chronicle_schema::encode(&live.snapshot()).unwrap(),
            &crate::chronicle_schema::encode(&restored.snapshot()).unwrap(),
        );
        restored.set_symbiosis_enabled(false);
        let last = restored.symbiosis_turn().unwrap().turn;
        restored.step();
        assert_eq!(restored.symbiosis_turn().unwrap().turn, last);
        let paused = crate::chronicle_schema::encode(&restored.snapshot()).unwrap();
        let paused = App::open_archive_bytes(&paused).unwrap();
        assert!(!paused.symbiosis_enabled());
        assert_eq!(paused.symbiosis_turn().unwrap().turn, last);
    }

    #[test]
    fn cathedral_bud_is_linked_paid_transactional_and_archivable() {
        let mut world = App::benchmark_world(5843, 4);
        world.set_morphology_enabled(true);
        world.age = 64;
        for (index, p) in world.particles.iter_mut().enumerate() {
            p.x = index as f32 * 0.051;
            p.y = 0.0;
            p.vx = 0.0;
            p.vy = 0.0;
            p.health = 90.0;
            p.energy = 112.0;
        }
        let graph_inputs: Vec<_> = world
            .particles
            .iter()
            .map(|p| MorphologyInput {
                id: p.entity_id.unwrap(),
                x: p.x,
                y: p.y,
                energy: p.energy,
            })
            .collect();
        let graph = &mut world.morphology.as_mut().unwrap().graph;
        graph.advance(&graph_inputs).unwrap();
        let mut serialized = serde_json::to_value(&*graph).unwrap();
        for (row, role) in serialized["nodes"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .zip(["Tip", "Conduit", "Membrane", "Membrane"])
        {
            row["program"]["role"] = role.into();
            row["program"]["branch_budget"] = 6.into();
        }
        serialized["bonds"] = serde_json::Value::Array(
            graph_inputs
                .windows(2)
                .map(|pair| {
                    serde_json::json!({ "a": pair[0].id, "b": pair[1].id,
                "rest_length": 0.06, "integrity": 0.9, "kind": "Structural" })
                })
                .collect(),
        );
        *graph = serde_json::from_value(serialized).unwrap();
        graph.retain_living(&graph_inputs.iter().map(|p| p.id).collect::<Vec<_>>());
        graph.validate_snapshot().unwrap();
        let v3 = crate::chronicle_schema::encode(&world.snapshot()).unwrap();
        let old = App::open_archive_bytes(&v3).unwrap();
        assert!(!old.cathedral_enabled());
        assert_eq!(
            crate::chronicle_schema::encode(&old.snapshot()).unwrap(),
            v3
        );

        let candidates = world
            .morphology
            .as_ref()
            .unwrap()
            .graph
            .bud_candidates(&world.cathedral_inputs())
            .unwrap();
        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].parent, world.particles[0].entity_id.unwrap());
        world.toggle_cathedral();
        let before: f64 = world.particles.iter().map(|p| f64::from(p.energy)).sum();
        world.step_cathedral();
        let c = world.cathedral.as_ref().unwrap();
        let bud = c.last_bud.expect("bonded tip must give one paid live bud");
        assert_eq!(c.last_observed, Some(64));
        assert_eq!(c.ledger.bodies().len(), 1);
        assert!(c.bodies[0].members.contains(&bud.child));
        assert!(world
            .morphology_bonds()
            .iter()
            .any(|b| { [b.a, b.b].contains(&bud.child) && [b.a, b.b].contains(&bud.parent) }));
        let after: f64 = world.particles.iter().map(|p| f64::from(p.energy)).sum();
        assert!((before - after - f64::from(bud.energy_debit - bud.energy_inherited)).abs() < 1e-8);
        assert!(after < before);
        // Include all three overlays so the downgrade to v4 has an otherwise valid v4 payload.
        world.set_symbiosis_enabled(true);
        let archive = crate::chronicle_schema::encode(&world.snapshot()).unwrap();
        let mut restored = App::open_archive_bytes(&archive).unwrap();
        assert!(restored.cathedral_running());
        for _ in 0..12 {
            world.step();
            restored.step();
        }
        assert_same_archive(
            &crate::chronicle_schema::encode(&world.snapshot()).unwrap(),
            &crate::chronicle_schema::encode(&restored.snapshot()).unwrap(),
        );
        let mut wrong: serde_json::Value = serde_json::from_slice(&archive).unwrap();
        assert_eq!(wrong["version"], 5);
        for version in [2, 3, 4] {
            wrong["version"] = version.into();
            assert!(App::verify_archive(&serde_json::to_vec(&wrong).unwrap()).is_err());
        }
        wrong["version"] = 5.into();
        wrong["state"].as_object_mut().unwrap().remove("morphology");
        assert!(App::verify_archive(&serde_json::to_vec(&wrong).unwrap()).is_err());
        restored.set_morphology_enabled(false);
        let last = restored.cathedral.as_ref().unwrap().last_observed;
        restored.step();
        assert!(!restored.cathedral_running());
        assert_eq!(restored.cathedral.as_ref().unwrap().last_observed, last);
        assert!(App::verify_archive(
            &crate::chronicle_schema::encode(&restored.snapshot()).unwrap()
        )
        .is_ok());
    }

    #[test]
    fn cathedral_rejected_bud_leaves_energy_graph_and_lineage_untouched() {
        let mut world = App::benchmark_world(100, 2);
        world.set_morphology_enabled(true);
        world.toggle_cathedral();
        world.particles[0].energy = 100.0;
        let before = crate::chronicle_schema::encode(&world.snapshot()).unwrap();
        let invalid = BudCandidate {
            parent: world.particles[0].entity_id.unwrap(),
            x: 0.0,
            y: 0.0,
            energy_cost: 18.0,
            offspring_energy: 12.0,
        };
        assert!(world.try_cathedral_bud(invalid).is_none());
        assert_same_archive(
            &before,
            &crate::chronicle_schema::encode(&world.snapshot()).unwrap(),
        );
    }

    #[test]
    fn gaia_local_pressure_ledger_and_v6_replay() {
        let mut climate = App::benchmark_world(825, 20);
        let v2 = crate::chronicle_schema::encode(&climate.snapshot()).unwrap();
        let mut control = App::open_archive_bytes(&v2).unwrap();
        control.set_gaia_enabled(false);
        assert_same_archive(
            &v2,
            &crate::chronicle_schema::encode(&control.snapshot()).unwrap(),
        );

        climate.set_gaia_enabled(true);
        climate.step();
        control.step();
        let slot = climate.gaia.as_ref().unwrap().slot().unwrap();
        let ledger = slot.last.unwrap();
        ledger.validate(climate.age, slot.field.stage()).unwrap();
        assert!(ledger.affected > 0 && ledger.upkeep_energy_spent > 0.0);
        let measured: f64 = climate
            .particles
            .iter()
            .zip(&control.particles)
            .map(|(a, b)| f64::from(b.energy) - f64::from(a.energy))
            .sum();
        assert!((measured - ledger.upkeep_energy_spent).abs() < 1e-8);
        assert!(climate
            .particles
            .iter()
            .zip(&control.particles)
            .any(|(a, b)| (a.vx, a.vy) != (b.vx, b.vy)));

        climate.set_morphology_enabled(true);
        climate.set_cathedral_enabled(true);
        climate.set_symbiosis_enabled(true);
        let archive = crate::chronicle_schema::encode(&climate.snapshot()).unwrap();
        let mut expanded: serde_json::Value = serde_json::from_slice(&archive).unwrap();
        assert_eq!(expanded["version"], 6);
        for older in [2, 3, 4, 5] {
            expanded["version"] = older.into();
            assert!(App::verify_archive(&serde_json::to_vec(&expanded).unwrap()).is_err());
        }
        expanded["version"] = 6.into();
        expanded["state"]["gaia"]["slots"][0]["last"]["upkeep_energy_spent"] = 1e30.into();
        assert!(App::verify_archive(&serde_json::to_vec(&expanded).unwrap()).is_err());

        let mut restored = App::open_archive_bytes(&archive).unwrap();
        assert_same_archive(
            &archive,
            &crate::chronicle_schema::encode(&restored.snapshot()).unwrap(),
        );
        for _ in 0..13 {
            climate.step();
            restored.step();
        }
        assert_same_archive(
            &crate::chronicle_schema::encode(&climate.snapshot()).unwrap(),
            &crate::chronicle_schema::encode(&restored.snapshot()).unwrap(),
        );
    }

    #[test]
    fn gaia_switch_preserves_organisms_and_independent_climate_slots() {
        let mut world = App::benchmark_world(1759, 12);
        world.set_gaia_enabled(true);
        world.step();
        let pond_before = serde_json::to_vec(&world.particles).unwrap();
        let cached_temperate = world.gaia_stage().unwrap();
        world.cycle_gaia_scenario();
        assert_eq!(world.gaia_scenario(), Some(GaiaScenario::Arid));
        assert_eq!(world.gaia_stage().unwrap().tick, 0);
        assert_eq!(serde_json::to_vec(&world.particles).unwrap(), pond_before);
        world.step();
        let arid = world.gaia_stage().unwrap();
        assert_eq!(arid.tick, 1);
        world.set_gaia_enabled(false);
        world.step();
        assert_eq!(world.gaia_stage(), None);
        let paused = crate::chronicle_schema::encode(&world.snapshot()).unwrap();
        let mut restored = App::open_archive_bytes(&paused).unwrap();
        assert!(!restored.gaia_enabled());
        restored.set_gaia_enabled(true);
        assert_eq!(restored.gaia_stage(), Some(arid));
        restored.cycle_gaia_scenario();
        assert_eq!(restored.gaia_scenario(), Some(GaiaScenario::Estuary));
        restored.cycle_gaia_scenario();
        assert_eq!(restored.gaia_stage(), Some(cached_temperate));
    }

    #[test]
    fn observatory_selection_tracks_real_live_entities_without_altering_archive() {
        let mut world = App::benchmark_world(881, 3);
        let before = crate::chronicle_schema::encode(&world.snapshot()).unwrap();
        assert_eq!(world.observatory_history().samples().len(), 1);
        world.cycle_observed_entity(false);
        let first = world.observer.selected_entity().unwrap();
        assert!(world.inspect_entity(first).is_some());
        assert!(world.observer.inspector_enabled());
        world.cycle_observed_entity(false);
        assert!(world.observer.selected_entity().unwrap() > first);
        world.cycle_observed_entity(true);
        assert_eq!(world.observer.selected_entity(), Some(first));
        world.toggle_entity_tracking();
        assert!(world.observer.tracking());
        assert!(world.observer.bounds().1 - world.observer.bounds().0 < 2.4);
        world.observer.pan_right();
        assert!(!world.observer.tracking());
        world.observer.toggle_braille();
        world.observer.toggle_high_contrast();
        world.observer.toggle_fullscreen_habitat();
        world.observer.toggle_minimap();
        world.observer.cycle_palette();
        assert_same_archive(
            &before,
            &crate::chronicle_schema::encode(&world.snapshot()).unwrap(),
        );

        world.toggle_entity_tracking();
        world.particles.retain(|p| p.entity_id != Some(first));
        world.refresh_observed_entity();
        assert_eq!(world.observer.selected_entity(), None);
        assert!(!world.observer.tracking());
        assert!(world.observatory_export(Some(first.get())).is_err());
    }

    #[test]
    fn multiverse_world_respects_shape_seed_preset_and_read_only_roundtrip() {
        let spec = ExperimentSpec {
            seed: 1783,
            steps: 25,
            sample_every: 5,
            population: 12,
            width: 49,
            height: 27,
            scenario: Some(GaiaScenario::Estuary),
            morphology: true,
            symbiosis: true,
            cathedral: true,
        };
        let mut a = App::multiverse_world(&spec).unwrap();
        let mut b = App::multiverse_world(&spec).unwrap();
        assert_eq!((a.substrate.width, a.substrate.height), (49, 27));
        assert_eq!(a.substrate.cells.len(), 49 * 27);
        assert_eq!(a.particles.len(), 12);
        let native_shape = ExperimentSpec {
            width: 64,
            height: 36,
            ..spec
        };
        let native = App::multiverse_world(&native_shape).unwrap();
        let geometry = |world: &App| {
            world
                .particles
                .iter()
                .map(|p| (p.x, p.y))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            geometry(&a),
            geometry(&native),
            "grid dimensions do not re-scale habitat"
        );
        let invalid = ExperimentSpec { width: 23, ..spec };
        assert!(App::multiverse_world(&invalid).is_err());

        assert_eq!(a.multiverse_metrics().lineages_born, 12);
        assert!(a.save_protection.is_some() && a.cathedral_running());
        assert_eq!(a.gaia_scenario(), Some(GaiaScenario::Estuary));
        for _ in 0..25 {
            a.step();
            b.step();
        }
        let archive = a.multiverse_snapshot_bytes().unwrap();
        assert_same_archive(&archive, &b.multiverse_snapshot_bytes().unwrap());
        assert_eq!(a.multiverse_metrics(), b.multiverse_metrics());
        let mut restored = App::open_archive_bytes(&archive).unwrap();
        assert!(restored.save_protection.is_some());
        assert_eq!(
            (restored.substrate.width, restored.substrate.height),
            (49, 27)
        );
        assert_eq!(restored.particles.len(), 12);
        assert_eq!(restored.gaia_scenario(), Some(GaiaScenario::Estuary));
        for _ in 0..8 {
            a.step();
            restored.step();
        }
        assert_same_archive(
            &a.multiverse_snapshot_bytes().unwrap(),
            &restored.multiverse_snapshot_bytes().unwrap(),
        );
    }

    #[test]
    fn multiverse_counts_actual_remnant_reseed_not_final_population() {
        let spec = ExperimentSpec {
            seed: 18,
            steps: 480,
            sample_every: 16,
            population: 6,
            width: 24,
            height: 12,
            scenario: None,
            morphology: false,
            symbiosis: false,
            cathedral: false,
        };
        let mut world = App::multiverse_world(&spec).unwrap();
        assert_eq!(world.multiverse_metrics().extinction_events, 0);
        world.age = 447;
        for p in &mut world.particles {
            p.health = 0.0;
            p.energy = 0.0;
        }
        world.apply_selection_pressure(&mut StdRng::seed_from_u64(41));
        assert!(world.particles.is_empty());
        assert_eq!(world.multiverse_metrics().lineages_died, 6);
        assert_eq!(world.multiverse_metrics().extinction_events, 0);
        // At the next native reproduction census the actual fallback must re-seed.
        world.step();
        let census = world.multiverse_metrics();
        assert_eq!(world.particles.len(), 128);
        assert_eq!(census.extinction_events, 1);
        assert_eq!(census.lineages_died, 6);
        assert_eq!(census.lineages_born, 134);
        world.reseed_extinction_remnant();
        assert_eq!(world.multiverse_metrics(), census);
        assert!(world.multiverse_snapshot_bytes().is_ok());
    }

    #[test]
    fn actual_reproduction_and_selection_update_the_saved_roster() {
        use crate::lineage::LineageEventKind;
        let mut world = deterministic_fixture(433);
        world.age = 704;
        for (index, particle) in world.particles.iter_mut().enumerate() {
            particle.age = 500;
            particle.x = 0.0;
            particle.y = 0.0;
            particle.energy = 190.0;
            particle.health = 98.0;
            particle.species_id = Some((index % 2 + 1) as u64);
        }
        let removed_id = world.particles[0].entity_id.unwrap();
        world.particles[0].energy = 0.0;
        world.native_reproduction();
        assert!(world
            .lineage
            .events()
            .iter()
            .any(|e| matches!(e.kind, LineageEventKind::Recombination { .. })));
        assert!(world
            .lineage
            .events()
            .iter()
            .any(|e| e.entity == removed_id && e.kind == LineageEventKind::Death));
        assert!(!world.lineage.is_alive(removed_id));
        assert!(App::decode_chronicle(
            &crate::chronicle_schema::encode(&world.snapshot()).unwrap()
        )
        .is_ok());
    }

    #[test]
    fn legacy_records_migrate_but_current_snapshots_must_have_every_field() {
        let original = deterministic_fixture(9);
        let mut legacy = serde_json::to_value(original.snapshot()).unwrap();
        let map = legacy.as_object_mut().unwrap();
        map.remove("smarticle_field");
        map.remove("pattern_field");
        map.remove("axiom_lattice");
        map.remove("lineage");
        for particle in map.get_mut("particles").unwrap().as_array_mut().unwrap() {
            particle.as_object_mut().unwrap().remove("entity_id");
        }
        let legacy_state: EcosystemState = serde_json::from_value(legacy).unwrap();
        legacy_state.validate().unwrap();
        let invalid_modern = crate::chronicle_schema::encode(&legacy_state).unwrap();
        assert!(App::decode_chronicle(&invalid_modern).is_err());
        let migrated = App::restore(legacy_state, None);
        assert_eq!(migrated.seed, 9);
        assert_eq!(migrated.particles.len(), original.particles.len());
        assert!(migrated
            .lineage
            .events()
            .iter()
            .all(|event| event.kind == crate::lineage::LineageEventKind::Adopted));
        assert!(App::decode_chronicle(
            &crate::chronicle_schema::encode(&migrated.snapshot()).unwrap()
        )
        .is_ok());
    }
}

#[cfg(test)]
mod velocity_oracle {
    use super::*;

    #[test]
    fn accelerated_full_steps_match_reference_saved_state() {
        for seed in [5701, 8702] {
            let mut indexed = App::benchmark_world(seed, 160);
            let mut baseline = App::benchmark_world(seed, 160);
            for _ in 0..80 {
                indexed.measured_step(false);
                baseline.measured_step(true);
            }
            let actual = crate::chronicle_schema::encode(&indexed.snapshot()).unwrap();
            let expected = crate::chronicle_schema::encode(&baseline.snapshot()).unwrap();
            assert!(
                actual == expected,
                "complete archive differs for seed {seed}"
            );
        }
    }
}

#[cfg(test)]
mod morphology_runtime_tests {
    use super::*;

    #[test]
    fn opt_in_graph_runs_across_reproduction_censuses_and_remains_archivable() {
        for seed in [5701, 8702, 9917] {
            let mut app = App::benchmark_world(seed, 96);
            app.set_morphology_enabled(true);
            let mut saw_bonds = false;
            for _ in 0..520 {
                app.step();
                saw_bonds |= !app.morphology_bonds().is_empty();
                assert!(app.morphology_enabled(), "invalid graph in seed {seed}");
                assert!(app.save_protection.as_deref() == Some("Read-only seeded session"));
            }
            assert!(saw_bonds, "no bonded bodies in seed {seed}");
            let bytes = crate::chronicle_schema::encode(&app.snapshot()).unwrap();
            App::verify_archive(&bytes).unwrap();
        }
    }

    #[test]
    fn active_morphology_grid_keeps_reference_results() {
        let mut indexed = App::benchmark_world(5701, 160);
        let mut reference = App::benchmark_world(5701, 160);
        indexed.set_morphology_enabled(true);
        reference.set_morphology_enabled(true);
        for _ in 0..60 {
            indexed.measured_step(false);
            reference.measured_step(true);
        }
        assert!(indexed.morphology_stats().0 > 0);
        assert_eq!(
            indexed.benchmark_fingerprint().unwrap(),
            reference.benchmark_fingerprint().unwrap()
        );
    }
}

#[cfg(test)]
mod symbiosis_runtime_tests {
    use super::*;

    #[test]
    fn local_energy_and_field_ledgers_stay_balanced_through_reproduction_census() {
        for (seed, morphology) in [(6203, false), (9161, true)] {
            let mut world = App::benchmark_world(seed, 128);
            world.set_morphology_enabled(morphology);
            world.set_symbiosis_enabled(true);
            let mut total_usable = 0.0;
            for _ in 0..520 {
                world.step();
                assert!(world.symbiosis_enabled());
                let turn = world
                    .symbiosis_turn()
                    .expect("active step produced a ledger");
                turn.validate(world.age).unwrap();
                total_usable += turn.uptake_energy;
            }
            assert!(total_usable > 0.0, "seed {seed} did not use finite stock");
            let snapshot = crate::chronicle_schema::encode(&world.snapshot()).unwrap();
            let restored = App::open_archive_bytes(&snapshot).unwrap();
            assert_eq!(restored.morphology_enabled(), morphology);
            assert_eq!(
                snapshot,
                crate::chronicle_schema::encode(&restored.snapshot()).unwrap()
            );
        }
    }
}

#[cfg(test)]
mod cathedral_runtime_tests {
    use super::*;

    #[test]
    fn active_cathedral_publishes_a_body_catalog_and_replays_after_mature_census() {
        let mut world = App::benchmark_world(5701, 144);
        world.set_morphology_enabled(true);
        world.toggle_cathedral();
        let mut observed_bodies = false;
        for _ in 0..520 {
            world.step();
            assert!(world.cathedral_running());
            observed_bodies |= world.cathedral_body_count() != 0;
        }
        assert!(observed_bodies);
        let snapshot = crate::chronicle_schema::encode(&world.snapshot()).unwrap();
        let mut restored = App::open_archive_bytes(&snapshot).unwrap();
        assert!(restored.cathedral_running());
        for _ in 0..24 {
            world.step();
            restored.step();
        }
        assert_eq!(
            world.benchmark_fingerprint().unwrap(),
            restored.benchmark_fingerprint().unwrap()
        );
    }
}

#[cfg(test)]
mod gaia_runtime_tests {
    use super::*;
    use crate::gaia::{GaiaScenario, GaiaSeason};

    #[test]
    fn gaia_rotates_real_seasons_and_keeps_dormant_presets_intact() {
        let mut world = App::benchmark_world(7781, 112);
        world.set_gaia_enabled(true);
        assert_eq!(world.gaia_scenario(), Some(GaiaScenario::Temperate));
        let mut seasons_seen = [false; 4];
        for _ in 0..780 {
            world.step();
            let stage = world.gaia_stage().unwrap();
            let index = match stage.season {
                GaiaSeason::Spring => 0,
                GaiaSeason::Summer => 1,
                GaiaSeason::Autumn => 2,
                GaiaSeason::Winter => 3,
            };
            seasons_seen[index] = true;
        }
        assert!(seasons_seen.iter().all(|seen| *seen));
        let temperate = world.gaia_stage().unwrap();
        let previous_climate = world.gaia_sample(0.3, -0.5).unwrap();
        world.cycle_gaia_scenario();
        assert_eq!(world.gaia_scenario(), Some(GaiaScenario::Arid));
        for _ in 0..32 {
            world.step();
        }
        world.cycle_gaia_scenario();
        assert_eq!(world.gaia_scenario(), Some(GaiaScenario::Estuary));
        world.cycle_gaia_scenario();
        assert_eq!(world.gaia_stage(), Some(temperate));
        assert_eq!(world.gaia_sample(0.3, -0.5), Some(previous_climate));
        let snapshot = crate::chronicle_schema::encode(&world.snapshot()).unwrap();
        let mut restored = App::open_archive_bytes(&snapshot).unwrap();
        for _ in 0..16 {
            world.step();
            restored.step();
        }
        assert_eq!(
            world.benchmark_fingerprint().unwrap(),
            restored.benchmark_fingerprint().unwrap()
        );
    }
}
