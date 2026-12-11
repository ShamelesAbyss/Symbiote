//! Read-only scientific views of live Symbiote data. Missing species and evicted
//! lineage records are shown as missing, not inferred from spatial proximity.
use crate::lineage::{EntityId, LineageEvent, LineageEventKind, LineageLedger};
use crate::particle::{Genome, Particle, RareTrait, Tribe};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const HISTORY_CAP: usize = 256;
const ENTITY_EVENT_CAP: usize = 16;
const ANCESTRY_DEPTH: u8 = 4;
pub const GENOME_LABELS: [&str; 8] = [
    "perception",
    "hunger",
    "bonding",
    "volatility",
    "orbit",
    "membrane",
    "metabolism",
    "fertility",
];

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct PopulationSample {
    pub tick: u64,
    pub population: usize,
    pub classified: usize,
    pub species_richness: usize,
    /// Shannon entropy in natural-log units, over classified particles only.
    /// Zero includes the empty case; consult classified to distinguish it.
    pub shannon_nats: f64,
    pub extant_tribes: usize,
    pub tribes: [usize; Tribe::COUNT],
}

impl PopulationSample {
    fn count(tick: u64, particles: &[Particle]) -> Self {
        let mut tribes = [0; Tribe::COUNT];
        let mut species = BTreeMap::<_, usize>::new();
        let mut classified = 0;
        for p in particles {
            tribes[p.tribe.index()] += 1;
            if let Some(id) = p.species_id {
                *species.entry(id).or_default() += 1;
                classified += 1;
            }
        }
        let shannon_nats = species
            .values()
            .map(|&value| {
                let p = value as f64 / classified as f64;
                -p * p.ln()
            })
            .sum();
        Self {
            tick,
            population: particles.len(),
            classified,
            species_richness: species.len(),
            shannon_nats,
            extant_tribes: tribes.iter().filter(|&&count| count != 0).count(),
            tribes,
        }
    }
}

/// Bounded observations for the current open world, not part of simulation.
#[derive(Clone, Debug, Default)]
pub struct ObservatoryHistory {
    samples: VecDeque<PopulationSample>,
}

impl ObservatoryHistory {
    pub fn record(&mut self, tick: u64, particles: &[Particle]) {
        if let Some(previous) = self.samples.back() {
            if previous.tick > tick {
                // Rewinding (load/reset) is not a forward population transition.
                self.samples.clear();
            } else if previous.tick == tick {
                self.samples.pop_back();
            }
        }
        if self.samples.len() == HISTORY_CAP {
            self.samples.pop_front();
        }
        self.samples
            .push_back(PopulationSample::count(tick, particles));
    }

    pub fn samples(&self) -> &VecDeque<PopulationSample> {
        &self.samples
    }
}

/// Select the nearest live stable identity; equidistant candidates pick the
/// lower native ID, not whichever particle happens to come first in memory.
pub fn pick_entity(particles: &[Particle], x: f32, y: f32, max_distance: f32) -> Option<EntityId> {
    if !x.is_finite() || !y.is_finite() || !max_distance.is_finite() || max_distance < 0.0 {
        return None;
    }
    let cap = f64::from(max_distance).powi(2);
    particles
        .iter()
        .filter_map(|p| {
            let id = p.entity_id?;
            let dx = f64::from(p.x) - f64::from(x);
            let dy = f64::from(p.y) - f64::from(y);
            let d2 = dx * dx + dy * dy;
            (id.get() != 0 && d2 <= cap).then_some((d2, id))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
        .map(|(_, id)| id)
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct LineageNode {
    pub id: EntityId,
    pub depth: u8,
    /// None: this ID's origin is not in the retained record. An actual recorded
    /// founder is Birth { parent: None }; Adopted is not a birth.
    pub origin: Option<LineageEvent>,
}

#[derive(Clone, Debug, Serialize)]
pub struct EntityInspection {
    pub id: EntityId,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub age: u32,
    pub health: f32,
    pub energy: f32,
    pub mass: f32,
    pub tribe: Tribe,
    pub species_id: Option<u64>,
    pub cluster_id: Option<u64>,
    pub rare_trait: RareTrait,
    pub genome: [f32; 8],
    pub lineage: Vec<LineageEvent>,
    /// Global ledger evictions, not an estimate of this organism's ancestry.
    pub history_dropped: u64,
    /// Evidence-only breadth-first ancestry, including selected entity at 0.
    pub ancestry: Vec<LineageNode>,
}

fn raw_genome(genome: Genome) -> [f32; 8] {
    [
        genome.perception,
        genome.hunger,
        genome.bonding,
        genome.volatility,
        genome.orbit,
        genome.membrane,
        genome.metabolism,
        genome.fertility,
    ]
}

pub fn inspect(
    particles: &[Particle],
    ledger: &LineageLedger,
    id: EntityId,
) -> Option<EntityInspection> {
    let p = particles.iter().find(|p| p.entity_id == Some(id))?;
    let genome = raw_genome(p.genome);
    if [p.x, p.y, p.vx, p.vy, p.health, p.energy, p.mass]
        .into_iter()
        .chain(genome)
        .any(|v| !v.is_finite())
    {
        return None;
    }
    let mut origins = BTreeMap::new();
    let mut lineage = VecDeque::with_capacity(ENTITY_EVENT_CAP);
    for &event in ledger.events() {
        if !matches!(
            event.kind,
            LineageEventKind::Death | LineageEventKind::Mutation
        ) {
            origins.insert(event.entity, event);
        }
        if event.entity == id {
            if lineage.len() == ENTITY_EVENT_CAP {
                lineage.pop_front();
            }
            lineage.push_back(event);
        }
    }

    let mut ancestry = Vec::new();
    let mut pending = VecDeque::from([(id, 0)]);
    let mut visited = BTreeSet::from([id]);
    while let Some((entity, depth)) = pending.pop_front() {
        let origin = origins.get(&entity).copied();
        ancestry.push(LineageNode {
            id: entity,
            depth,
            origin,
        });
        if depth < ANCESTRY_DEPTH {
            let kind = origin.map(|event| event.kind);
            let parents = match kind {
                Some(LineageEventKind::Birth { parent }) => [parent, None],
                Some(LineageEventKind::Fragment { parent }) => [Some(parent), None],
                Some(
                    LineageEventKind::Fusion { parents }
                    | LineageEventKind::Recombination { parents },
                ) => [
                    Some(parents[0].min(parents[1])),
                    Some(parents[0].max(parents[1])),
                ],
                _ => [None, None],
            };
            for parent in parents.into_iter().flatten() {
                if visited.insert(parent) {
                    pending.push_back((parent, depth + 1));
                }
            }
        }
    }

    Some(EntityInspection {
        id,
        x: p.x,
        y: p.y,
        vx: p.vx,
        vy: p.vy,
        age: p.age,
        health: p.health,
        energy: p.energy,
        mass: p.mass,
        tribe: p.tribe,
        species_id: p.species_id,
        cluster_id: p.cluster_id,
        rare_trait: p.rare_trait,
        genome,
        lineage: lineage.into_iter().collect(),
        history_dropped: ledger.dropped_events(),
        ancestry,
    })
}

#[derive(Serialize)]
pub struct ObservatoryExport {
    pub schema_version: u16,
    pub tick: u64,
    /// Name the raw genome vector's axis order for headless consumers.
    pub genome_labels: [&'static str; 8],
    pub samples: Vec<PopulationSample>,
    pub selected: Option<EntityInspection>,
}

impl ObservatoryExport {
    pub fn new(
        tick: u64,
        history: &ObservatoryHistory,
        selected: Option<EntityInspection>,
    ) -> Self {
        Self {
            schema_version: 1,
            tick,
            genome_labels: GENOME_LABELS,
            samples: history.samples().iter().copied().collect(),
            selected,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn particle(
        entity_id: Option<EntityId>,
        x: f32,
        species_id: Option<u64>,
        tribe: Tribe,
    ) -> Particle {
        Particle {
            entity_id,
            x,
            y: 0.0,
            vx: 0.0,
            vy: 0.0,
            tribe,
            age: 10,
            health: 1.0,
            energy: 35.0,
            mass: 1.0,
            cluster_id: None,
            species_id,
            rare_trait: RareTrait::None,
            genome: Genome {
                perception: 1.0,
                hunger: 2.0,
                bonding: 3.0,
                volatility: 4.0,
                orbit: 5.0,
                membrane: 6.0,
                metabolism: 7.0,
                fertility: 8.0,
            },
        }
    }

    #[test]
    fn diversity_has_real_denominators_and_bounded_history() {
        let p = [
            particle(None, 0.0, Some(1), Tribe::Blood),
            particle(None, 0.0, Some(2), Tribe::Moss),
            particle(None, 0.0, None, Tribe::Moss),
        ];
        let mut history = ObservatoryHistory::default();
        for tick in 0..300 {
            history.record(tick, &p);
        }
        assert_eq!(history.samples().len(), HISTORY_CAP);
        assert_eq!(history.samples()[0].tick, 44);
        let last = history.samples().back().unwrap();
        assert_eq!(last.population, 3);
        assert_eq!(last.classified, 2);
        assert_eq!(last.species_richness, 2);
        assert_eq!(last.shannon_nats, 2.0_f64.ln());
        assert_eq!(last.tribes, [1, 2, 0, 0, 0, 0]);
        history.record(299, &[]);
        assert_eq!(history.samples().len(), HISTORY_CAP);
        assert_eq!(history.samples().back().unwrap().population, 0);
        history.record(2, &[]);
        assert_eq!(history.samples().len(), 1);
        assert_eq!(history.samples()[0].shannon_nats, 0.0);
    }

    #[test]
    fn stable_pick_has_ties_and_sparse_case() {
        let mut ledger = LineageLedger::default();
        let low = ledger.birth(0, None).unwrap();
        let high = ledger.birth(0, None).unwrap();
        let mut p = [
            particle(Some(high), -0.2, None, Tribe::Moss),
            particle(None, 0.0, None, Tribe::Deep),
            particle(Some(low), 0.2, None, Tribe::Dream),
        ];
        assert_eq!(pick_entity(&p, 0.0, 0.0, 0.2), Some(low));
        assert_eq!(pick_entity(&p, 0.0, 0.0, 0.19), None);
        assert_eq!(pick_entity(&p, f32::NAN, 0.0, 0.2), None);
        p.reverse();
        assert_eq!(pick_entity(&p, 0.0, 0.0, 0.2), Some(low));
    }

    #[test]
    fn inspector_exports_real_genome_and_recorded_ancestors_only() {
        let mut ledger = LineageLedger::default();
        let adopted = ledger.adopt(0).unwrap();
        let founder = ledger.birth(0, None).unwrap();
        let child = ledger.recombine(1, [founder, adopted]).unwrap();
        let unrelated = ledger.birth(2, None).unwrap();
        ledger.mutation(2, child).unwrap();
        let particles = [
            particle(Some(unrelated), 0.0, None, Tribe::Moss),
            particle(Some(child), 0.0, Some(4), Tribe::Dream),
        ];
        let inspection = inspect(&particles, &ledger, child).unwrap();
        assert_eq!(inspection.genome, [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0]);
        let ids: Vec<_> = inspection.ancestry.iter().map(|n| n.id).collect();
        assert_eq!(ids, vec![child, adopted, founder]);
        assert_eq!(
            inspection.ancestry[1].origin.unwrap().kind,
            LineageEventKind::Adopted
        );
        assert_eq!(
            inspection.ancestry[2].origin.unwrap().kind,
            LineageEventKind::Birth { parent: None }
        );
        assert_eq!(inspection.lineage.len(), 2);
        let export = ObservatoryExport::new(2, &ObservatoryHistory::default(), Some(inspection));
        let json = serde_json::to_value(export).unwrap();
        assert_eq!(json["schema_version"], 1);
        assert_eq!(json["genome_labels"][3], "volatility");
        assert_eq!(json["selected"]["ancestry"][1]["depth"], 1);
    }

    #[test]
    fn evicted_origin_remains_unknown_and_recent_events_stay_bounded() {
        let mut ledger = LineageLedger::default();
        let a = ledger.adopt(0).unwrap();
        for tick in 1..=8300 {
            ledger.mutation(tick, a).unwrap();
        }
        let node = inspect(&[particle(Some(a), 0.0, None, Tribe::Dream)], &ledger, a).unwrap();
        assert_eq!(node.ancestry.len(), 1);
        assert_eq!(node.ancestry[0].origin, None);
        assert!(node.history_dropped > 0);
        assert_eq!(node.lineage.len(), ENTITY_EVENT_CAP);
        assert_eq!(node.lineage.last().unwrap().tick, 8300);
    }
}
