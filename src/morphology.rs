//! Optional computational morphology for Symbiote's digital particles.
//! Stable entity IDs own heritable programs; edges are real elastic constraints.

use crate::lineage::EntityId;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const MAX_NODES: usize = 2_048;
const MAX_DEGREE: usize = 6;
const MAX_BONDS: usize = MAX_NODES * MAX_DEGREE / 2;
const LINK_RANGE: f32 = 0.12;
const ENERGY_CEILING: f32 = 160.0;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum MorphologyRole {
    Scaffold,
    Conduit,
    Membrane,
    Tip,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
struct Program {
    adhesion: f32,
    elasticity: f32,
    polarity: f32,
    branch_budget: u8,
    role: MorphologyRole,
}

impl Program {
    fn founder(id: EntityId) -> Self {
        let seed = id.get().wrapping_mul(0x9e37_79b9_7f4a_7c15);
        Self {
            adhesion: 0.55 + roll(seed, 0) * 0.35,
            elasticity: 0.20 + roll(seed, 1) * 0.55,
            polarity: roll(seed, 2) * std::f32::consts::TAU,
            branch_budget: 3 + (seed % 4) as u8,
            role: role(seed),
        }
    }

    fn mutated(self, seed: u64) -> Self {
        let budget_delta = (seed % 3) as i8 - 1;
        Self {
            adhesion: (self.adhesion + (roll(seed, 0) - 0.5) * 0.10).clamp(0.2, 1.0),
            elasticity: (self.elasticity + (roll(seed, 1) - 0.5) * 0.10).clamp(0.1, 1.0),
            polarity: (self.polarity + (roll(seed, 2) - 0.5) * 0.65)
                .rem_euclid(std::f32::consts::TAU),
            branch_budget: (self.branch_budget as i8 + budget_delta).clamp(2, 6) as u8,
            role: if roll(seed, 3) < 0.06 {
                role(seed.rotate_left(19))
            } else {
                self.role
            },
        }
    }

    fn valid(self) -> bool {
        (0.2..=1.0).contains(&self.adhesion)
            && (0.1..=1.0).contains(&self.elasticity)
            && (0.0..=std::f32::consts::TAU).contains(&self.polarity)
            && (2..=MAX_DEGREE as u8).contains(&self.branch_budget)
    }
}

fn role(seed: u64) -> MorphologyRole {
    match seed % 8 {
        0 | 1 => MorphologyRole::Conduit,
        2 | 3 => MorphologyRole::Membrane,
        4 | 5 => MorphologyRole::Tip,
        _ => MorphologyRole::Scaffold,
    }
}

fn roll(seed: u64, salt: u32) -> f32 {
    let mut z = seed ^ u64::from(salt).wrapping_mul(0xd6e8_feb8_6659_fd93);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((z ^ (z >> 31)) >> 40) as f32 / 16_777_216.0
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct Node {
    id: EntityId,
    program: Program,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct MorphologyBond {
    pub a: EntityId,
    pub b: EntityId,
    pub rest_length: f32,
    pub integrity: f32,
}

impl MorphologyBond {
    fn pair(self) -> (EntityId, EntityId) {
        (self.a, self.b)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct MorphologyInput {
    pub id: EntityId,
    pub x: f32,
    pub y: f32,
    pub energy: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct MorphologyEffect {
    pub id: EntityId,
    pub dvx: f32,
    pub dvy: f32,
    pub energy_delta: f32,
    pub role: MorphologyRole,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MorphologyStats {
    pub bonds: usize,
    pub bodies: usize,
    pub largest_body: usize,
    pub differentiated: usize,
    pub fragmentations: usize,
    pub transferred_energy: f32,
    pub healing_energy: f32,
}

#[derive(Debug)]
pub struct MorphologyStep {
    pub effects: Vec<MorphologyEffect>,
    pub stats: MorphologyStats,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Morphology {
    nodes: Vec<Node>,
    bonds: Vec<MorphologyBond>,
    stats: MorphologyStats,
}

impl Morphology {
    pub fn stats(&self) -> MorphologyStats {
        self.stats
    }

    pub fn entity_ids(&self) -> impl Iterator<Item = EntityId> + '_ {
        self.nodes.iter().map(|node| node.id)
    }

    pub fn bonds(&self) -> &[MorphologyBond] {
        &self.bonds
    }

    /// Obtain roles for bonded nodes in one pass for simulation-wide consumers.
    pub fn bonded_roles(&self) -> BTreeMap<EntityId, MorphologyRole> {
        let bonded: BTreeSet<_> = self
            .bonds
            .iter()
            .flat_map(|bond| [bond.a, bond.b])
            .collect();
        self.nodes
            .iter()
            .filter(|node| bonded.contains(&node.id))
            .map(|node| (node.id, node.program.role))
            .collect()
    }

    pub fn bonded_role(&self, id: EntityId) -> Option<MorphologyRole> {
        let index = self.nodes.binary_search_by_key(&id, |node| node.id).ok()?;
        self.bonds
            .iter()
            .any(|bond| bond.a == id || bond.b == id)
            .then_some(self.nodes[index].program.role)
    }

    /// Copy a known parent's developmental program, with a deterministic mutation.
    /// Return false when the parent has no recorded program or the child exists.
    pub fn inherit(&mut self, child: EntityId, parent: EntityId, mutation_seed: u64) -> bool {
        let Ok(parent_index) = self.nodes.binary_search_by_key(&parent, |n| n.id) else {
            return false;
        };
        if child.get() == 0 || self.nodes.len() >= MAX_NODES {
            return false;
        }
        let Err(insert) = self.nodes.binary_search_by_key(&child, |n| n.id) else {
            return false;
        };
        let program = self.nodes[parent_index].program.mutated(mutation_seed);
        self.nodes.insert(insert, Node { id: child, program });
        true
    }

    /// Retain only observed living entity IDs, including when the graph is paused.
    pub fn retain_living(&mut self, living: &[EntityId]) {
        let living: BTreeSet<_> = living.iter().copied().collect();
        self.nodes.retain(|node| living.contains(&node.id));
        self.bonds
            .retain(|bond| living.contains(&bond.a) && living.contains(&bond.b));
        let indices = self
            .nodes
            .iter()
            .enumerate()
            .map(|(index, node)| (node.id, index))
            .collect();
        let (_, bodies, largest_body) = components(self.nodes.len(), &self.bonds, &indices);
        self.stats.bonds = self.bonds.len();
        self.stats.bodies = bodies;
        self.stats.largest_body = largest_body;
        self.stats.differentiated = self
            .nodes
            .iter()
            .filter(|node| node.program.role != MorphologyRole::Scaffold)
            .count();
        self.stats.fragmentations = self.stats.fragmentations.min(self.nodes.len());
    }

    pub fn validate_snapshot(&self) -> Result<(), &'static str> {
        if self.nodes.len() > MAX_NODES
            || self.bonds.len() > MAX_BONDS
            || !self.nodes.windows(2).all(|pair| pair[0].id < pair[1].id)
            || self
                .nodes
                .iter()
                .any(|node| node.id.get() == 0 || !node.program.valid())
            || !self
                .bonds
                .windows(2)
                .all(|pair| pair[0].pair() < pair[1].pair())
        {
            return Err("invalid morphology topology");
        }
        let mut degree = vec![0; self.nodes.len()];
        for &bond in &self.bonds {
            if bond.a >= bond.b
                || !(0.005..=LINK_RANGE).contains(&bond.rest_length)
                || !(0.0..=1.0).contains(&bond.integrity)
                || bond.integrity == 0.0
            {
                return Err("invalid morphology bond");
            }
            for endpoint in [bond.a, bond.b] {
                let index = self
                    .nodes
                    .binary_search_by_key(&endpoint, |node| node.id)
                    .map_err(|_| "unknown morphology bond endpoint")?;
                degree[index] += 1;
                if degree[index] > self.nodes[index].program.branch_budget {
                    return Err("invalid morphology branch bounds");
                }
            }
        }
        if self.stats.bonds != self.bonds.len()
            || self.stats.bodies > self.nodes.len()
            || self.stats.largest_body > self.nodes.len()
            || self.stats.differentiated > self.nodes.len()
            || self.stats.fragmentations > self.nodes.len()
            || !self.stats.transferred_energy.is_finite()
            || !self.stats.healing_energy.is_finite()
            || self.stats.transferred_energy < 0.0
            || self.stats.healing_energy < 0.0
        {
            return Err("invalid morphology measurements");
        }
        Ok(())
    }

    pub fn advance(&mut self, inputs: &[MorphologyInput]) -> Result<MorphologyStep, &'static str> {
        if inputs.len() > MAX_NODES {
            return Err("morphology population limit exceeded");
        }
        let mut inputs = inputs.to_vec();
        inputs.sort_unstable_by_key(|node| node.id);
        if inputs.windows(2).any(|pair| pair[0].id == pair[1].id)
            || inputs.iter().any(|p| {
                p.id.get() == 0
                    || !(-4.0..=4.0).contains(&p.x)
                    || !(-4.0..=4.0).contains(&p.y)
                    || !p.energy.is_finite()
            })
        {
            return Err("invalid morphology input");
        }

        self.nodes = inputs
            .iter()
            .map(|input| {
                let program = self
                    .nodes
                    .binary_search_by_key(&input.id, |node| node.id)
                    .map_or_else(|_| Program::founder(input.id), |i| self.nodes[i].program);
                Node {
                    id: input.id,
                    program,
                }
            })
            .collect();

        let indices: BTreeMap<_, _> = inputs.iter().enumerate().map(|(i, p)| (p.id, i)).collect();
        self.bonds
            .retain(|bond| indices.contains_key(&bond.a) && indices.contains_key(&bond.b));
        let old_components = components(inputs.len(), &self.bonds, &indices).0;
        let mut effects: Vec<_> = self
            .nodes
            .iter()
            .map(|node| MorphologyEffect {
                id: node.id,
                role: node.program.role,
                dvx: 0.0,
                dvy: 0.0,
                energy_delta: 0.0,
            })
            .collect();
        let mut stats = MorphologyStats::default();
        let nodes = &self.nodes;
        self.bonds.retain_mut(|bond| {
            let i = indices[&bond.a];
            let j = indices[&bond.b];
            let a = inputs[i];
            let b = inputs[j];
            let pa = nodes[i].program;
            let pb = nodes[j].program;
            let dx = b.x - a.x;
            let dy = b.y - a.y;
            let length = dx.hypot(dy);
            let strain = length / bond.rest_length;
            let tolerance = 1.7 + (pa.adhesion + pb.adhesion) * 0.45;
            if strain > tolerance {
                bond.integrity -= ((strain - tolerance) * 0.18).min(1.0);
                if bond.integrity <= 0.0 {
                    return false;
                }
            } else if strain < 1.25
                && bond.integrity < 1.0
                && valid_energy(a.energy)
                && valid_energy(b.energy)
            {
                let e1 = a.energy + effects[i].energy_delta;
                let e2 = b.energy + effects[j].energy_delta;
                let healed = (1.0 - bond.integrity)
                    .min(0.025)
                    .min(e1.max(0.0) * 0.2)
                    .min(e2.max(0.0) * 0.2);
                bond.integrity += healed;
                effects[i].energy_delta -= healed * 5.0;
                effects[j].energy_delta -= healed * 5.0;
                stats.healing_energy += healed * 10.0;
            }

            if length > 0.000_01 {
                let stiffness = (pa.elasticity + pb.elasticity) * 0.5;
                let impulse = ((length - bond.rest_length) * stiffness * bond.integrity * 0.05)
                    .clamp(-0.0015, 0.0015);
                let vx = (dx / length) * impulse;
                let vy = (dy / length) * impulse;
                effects[i].dvx += vx;
                effects[i].dvy += vy;
                effects[j].dvx -= vx;
                effects[j].dvy -= vy;
            }

            if valid_energy(a.energy) && valid_energy(b.energy) {
                let e1 = a.energy + effects[i].energy_delta;
                let e2 = b.energy + effects[j].energy_delta;
                let (donor, receiver, high, low) = if e1 >= e2 {
                    (i, j, e1, e2)
                } else {
                    (j, i, e2, e1)
                };
                let coefficient =
                    if pa.role == MorphologyRole::Conduit || pb.role == MorphologyRole::Conduit {
                        0.045
                    } else {
                        0.015
                    };
                let transfer = ((high - low) * coefficient * bond.integrity)
                    .min(0.3)
                    .min(high.max(0.0))
                    .min((ENERGY_CEILING - low).max(0.0));
                effects[donor].energy_delta -= transfer;
                effects[receiver].energy_delta += transfer;
                stats.transferred_energy += transfer;
            }
            true
        });
        let ruptured_components = components(inputs.len(), &self.bonds, &indices).0;
        stats.fragmentations = ruptured_components.saturating_sub(old_components);

        let mut degree = vec![0; inputs.len()];
        let mut pairs = BTreeSet::new();
        for &bond in &self.bonds {
            degree[indices[&bond.a]] += 1;
            degree[indices[&bond.b]] += 1;
            pairs.insert(bond.pair());
        }
        let mut bins: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for (index, &p) in inputs.iter().enumerate() {
            bins.entry(cell(p)).or_default().push(index);
        }
        for (i, &a) in inputs.iter().enumerate() {
            let pa = self.nodes[i].program;
            if degree[i] >= pa.branch_budget || a.energy <= 20.0 {
                continue;
            }
            let (cx, cy) = cell(a);
            for gx in cx - 1..=cx + 1 {
                for gy in cy - 1..=cy + 1 {
                    if let Some(bin) = bins.get(&(gx, gy)) {
                        for &j in bin {
                            let b = inputs[j];
                            let pb = self.nodes[j].program;
                            if j <= i
                                || degree[i] >= pa.branch_budget
                                || degree[j] >= pb.branch_budget
                                || b.energy <= 20.0
                                || pairs.contains(&(a.id, b.id))
                            {
                                continue;
                            }
                            let dx = b.x - a.x;
                            let dy = b.y - a.y;
                            let length = dx.hypot(dy);
                            let range = LINK_RANGE * (pa.adhesion + pb.adhesion) * 0.5;
                            if length < 0.005 || length > range {
                                continue;
                            }
                            let facing_a =
                                (dx * pa.polarity.cos() + dy * pa.polarity.sin()) / length;
                            let facing_b =
                                (-dx * pb.polarity.cos() - dy * pb.polarity.sin()) / length;
                            // Tips prefer axial neighbors; scaffolds admit nearby branches.
                            if length > 0.025
                                && (pa.role == MorphologyRole::Tip
                                    || pb.role == MorphologyRole::Tip)
                                && facing_a.max(facing_b) < 0.18
                            {
                                continue;
                            }
                            self.bonds.push(MorphologyBond {
                                a: a.id,
                                b: b.id,
                                rest_length: length,
                                integrity: 1.0,
                            });
                            degree[i] += 1;
                            degree[j] += 1;
                        }
                    }
                }
            }
        }
        self.bonds.sort_unstable_by_key(|bond| bond.pair());
        let (_, bodies, largest_body) = components(inputs.len(), &self.bonds, &indices);
        stats.bonds = self.bonds.len();
        stats.bodies = bodies;
        stats.largest_body = largest_body;
        stats.differentiated = effects
            .iter()
            .filter(|effect| effect.role != MorphologyRole::Scaffold)
            .count();
        self.stats = stats;
        Ok(MorphologyStep { effects, stats })
    }
}

fn valid_energy(energy: f32) -> bool {
    (0.0..=ENERGY_CEILING).contains(&energy)
}

fn cell(p: MorphologyInput) -> (i32, i32) {
    (
        (p.x / LINK_RANGE).floor() as i32,
        (p.y / LINK_RANGE).floor() as i32,
    )
}

fn find(roots: &mut [usize], mut i: usize) -> usize {
    while roots[i] != i {
        roots[i] = roots[roots[i]];
        i = roots[i];
    }
    i
}

fn components(
    count: usize,
    bonds: &[MorphologyBond],
    indices: &BTreeMap<EntityId, usize>,
) -> (usize, usize, usize) {
    let mut roots: Vec<_> = (0..count).collect();
    for bond in bonds {
        let a = find(&mut roots, indices[&bond.a]);
        let b = find(&mut roots, indices[&bond.b]);
        roots[a.max(b)] = a.min(b);
    }
    let mut sizes = vec![0; count];
    for i in 0..count {
        let root = find(&mut roots, i);
        sizes[root] += 1;
    }
    (
        sizes.iter().filter(|&&size| size != 0).count(),
        sizes.iter().filter(|&&size| size >= 2).count(),
        sizes
            .into_iter()
            .max()
            .filter(|&size| size >= 2)
            .unwrap_or(0),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lineage::LineageLedger;

    fn pair() -> [MorphologyInput; 2] {
        let mut ledger = LineageLedger::default();
        [80.0, 40.0].map(|energy| MorphologyInput {
            id: ledger.birth(0, None).unwrap(),
            x: energy * 0.0005,
            y: 0.0,
            energy,
        })
    }

    #[test]
    fn bonds_persist_and_broken_bodies_measure_fragmentation() {
        let mut graph = Morphology::default();
        let mut points = pair();
        assert_eq!(graph.advance(&points).unwrap().stats.largest_body, 2);
        let bytes = serde_json::to_vec(&graph).unwrap();
        let mut restored: Morphology = serde_json::from_slice(&bytes).unwrap();
        restored.validate_snapshot().unwrap();
        points[0].x += 0.008;
        let step = restored.advance(&points).unwrap();
        assert_eq!(step.stats.bonds, 1);
        assert_eq!(step.effects[0].dvx, -step.effects[1].dvx);
        assert_ne!(step.effects[0].dvx, 0.0);
        assert_eq!(step.effects[0].energy_delta, -step.effects[1].energy_delta);
        assert!(step.stats.transferred_energy > 0.0);
        points[0].x += 0.5;
        let broken = restored.advance(&points).unwrap();
        assert_eq!(broken.stats.fragmentations, 1);
        assert_eq!(broken.stats.bonds, 0);
    }

    #[test]
    fn inheritance_differs_deterministically_from_a_new_founder() {
        let mut graph = Morphology::default();
        let points = pair();
        graph.advance(&points[..1]).unwrap();
        let parent = graph.nodes[0].program;
        assert!(graph.inherit(points[1].id, points[0].id, 42));
        let inherited = graph.nodes[1].program;
        assert_eq!(inherited, parent.mutated(42));
        graph.advance(&points).unwrap();
        assert_eq!(graph.nodes[1].program, inherited);
        assert!(!graph.inherit(points[1].id, points[0].id, 42));
    }

    #[test]
    fn damaged_edges_heal_with_explicit_energy_cost() {
        let mut graph = Morphology::default();
        let points = pair();
        graph.advance(&points).unwrap();
        graph.bonds[0].integrity = 0.6;
        let healed = graph.advance(&points).unwrap();
        assert!(graph.bonds[0].integrity > 0.6);
        let net: f32 = healed
            .effects
            .iter()
            .map(|effect| effect.energy_delta)
            .sum();
        assert!((net + healed.stats.healing_energy).abs() < 0.000_01);
    }

    #[test]
    fn invalid_inputs_leave_the_graph_unchanged() {
        let mut graph = Morphology::default();
        let points = pair();
        graph.advance(&points).unwrap();
        let before = serde_json::to_vec(&graph).unwrap();
        assert!(graph.advance(&[points[0], points[0]]).is_err());
        assert_eq!(serde_json::to_vec(&graph).unwrap(), before);
    }
    #[test]
    fn pause_cleanup_prunes_removed_nodes_without_reticking() {
        let mut graph = Morphology::default();
        let points = pair();
        graph.advance(&points).unwrap();
        assert_eq!(graph.stats().bonds, 1);
        assert_eq!(graph.bonded_roles().len(), 2);
        assert_eq!(
            graph.bonded_role(points[0].id),
            Some(graph.nodes[0].program.role)
        );
        graph.retain_living(&[points[0].id]);
        assert_eq!(graph.stats().bonds, 0);
        assert_eq!(graph.stats().bodies, 0);
        assert!(graph.bonded_roles().is_empty());
        assert_eq!(graph.bonded_role(points[0].id), None);
        assert_eq!(graph.nodes.len(), 1);
        graph.validate_snapshot().unwrap();
    }

    #[test]
    fn transport_never_spends_below_zero_or_exceeds_headroom() {
        let mut graph = Morphology::default();
        let mut points = pair();
        graph.advance(&points).unwrap();
        points[0].energy = ENERGY_CEILING;
        points[1].energy = ENERGY_CEILING - 0.000_1;
        let step = graph.advance(&points).unwrap();
        for (point, effect) in points.iter().zip(step.effects) {
            assert!(valid_energy(point.energy + effect.energy_delta));
        }
        points[1].energy = -0.01;
        let step = graph.advance(&points).unwrap();
        assert!(step.effects.iter().all(|effect| effect.energy_delta == 0.0));
    }
}
