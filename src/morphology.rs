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

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub enum MorphologyBondKind {
    #[default]
    Structural,
    Membrane,
    Articulation,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct MorphologyBond {
    pub a: EntityId,
    pub b: EntityId,
    pub rest_length: f32,
    pub integrity: f32,
    #[serde(default)]
    pub kind: MorphologyBondKind,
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
    #[serde(default)]
    pub membrane_cycles: usize,
    #[serde(default)]
    pub segments: usize,
    pub fragmentations: usize,
    pub transferred_energy: f32,
    pub healing_energy: f32,
}

#[derive(Debug)]
pub struct MorphologyStep {
    pub effects: Vec<MorphologyEffect>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Morphology {
    nodes: Vec<Node>,
    bonds: Vec<MorphologyBond>,
    stats: MorphologyStats,
}

/// A live roster sample. Species keys report observed composition, not ancestry.
#[derive(Clone, Copy, Debug)]
pub struct CathedralInput {
    pub id: EntityId,
    pub species: u64,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub energy: f32,
}

/// Read-only, current-tick topology. Anchor is the lowest member ID, not a
/// persistent body identity. 'Viable' is an operational growth-eligibility
/// proxy, not a prediction of survival or reproduction.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CathedralBody {
    pub anchor: EntityId,
    pub members: Vec<EntityId>,
    pub species_count: usize,
    pub bonds: usize,
    pub cycle_rank: usize,
    pub membrane_cycle_rank: usize,
    pub branch_points: usize,
    pub segments: usize,
    pub articulation_chain: usize,
    pub scaffold: usize,
    pub conduit: usize,
    pub membrane: usize,
    pub tips: usize,
    pub centroid_x: f32,
    pub centroid_y: f32,
    /// Magnitude of mean velocity, versus mean magnitude of velocity (speed).
    pub drift: f32,
    pub speed: f32,
    pub mean_energy: f32,
    pub viable: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BudCandidate {
    pub parent: EntityId,
    pub x: f32,
    pub y: f32,
    pub energy_cost: f32,
    pub offspring_energy: f32,
}

const BUD_LENGTH: f32 = 0.06;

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

    #[cfg(test)]
    fn bonded_role(&self, id: EntityId) -> Option<MorphologyRole> {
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
            .bonded_roles()
            .values()
            .filter(|&&role| role != MorphologyRole::Scaffold)
            .count();
        self.stats.fragmentations = self.stats.fragmentations.min(self.nodes.len());
        (self.stats.membrane_cycles, self.stats.segments) =
            structural_metrics(self.nodes.len(), &self.bonds, &indices);
    }

    pub fn observe_bodies(
        &self,
        inputs: &[CathedralInput],
    ) -> Result<Vec<CathedralBody>, &'static str> {
        let input = cathedral_roster(inputs)?;
        let mut groups: BTreeMap<_, Vec<MorphologyBond>> = BTreeMap::new();
        let indices: BTreeMap<_, _> = input
            .keys()
            .copied()
            .enumerate()
            .map(|(i, id)| (id, i))
            .collect();
        let active: Vec<_> = self
            .bonds
            .iter()
            .copied()
            .filter(|b| indices.contains_key(&b.a) && indices.contains_key(&b.b))
            .collect();
        let mut roots: Vec<_> = (0..input.len()).collect();
        for bond in &active {
            let ra = find(&mut roots, indices[&bond.a]);
            let rb = find(&mut roots, indices[&bond.b]);
            roots[ra.max(rb)] = ra.min(rb);
        }
        for bond in active {
            groups
                .entry(find(&mut roots, indices[&bond.a]))
                .or_default()
                .push(bond);
        }

        let mut result = Vec::with_capacity(groups.len());
        for (_, bonds) in groups {
            let members: Vec<_> = bonds
                .iter()
                .flat_map(|b| [b.a, b.b])
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect();
            let local: BTreeMap<_, _> = members
                .iter()
                .copied()
                .enumerate()
                .map(|(i, id)| (id, i))
                .collect();
            let mut degree = vec![0; members.len()];
            for b in &bonds {
                degree[local[&b.a]] += 1;
                degree[local[&b.b]] += 1;
            }
            let mut species = BTreeSet::new();
            let (mut scaffold, mut conduit, mut membrane, mut tips) = (0, 0, 0, 0);
            let (mut x, mut y, mut vx, mut vy, mut speed, mut energy) =
                (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
            for id in &members {
                let p = input[id];
                species.insert(p.species);
                let index = self
                    .nodes
                    .binary_search_by_key(id, |node| node.id)
                    .map_err(|_| "unknown cathedral bond endpoint")?;
                match self.nodes[index].program.role {
                    MorphologyRole::Scaffold => scaffold += 1,
                    MorphologyRole::Conduit => conduit += 1,
                    MorphologyRole::Membrane => membrane += 1,
                    MorphologyRole::Tip => tips += 1,
                }
                x += f64::from(p.x);
                y += f64::from(p.y);
                vx += f64::from(p.vx);
                vy += f64::from(p.vy);
                speed += f64::from(p.vx).hypot(f64::from(p.vy));
                energy += f64::from(p.energy);
            }
            let n = members.len() as f64;
            let mean_energy = (energy / n) as f32;
            let drift = (vx.hypot(vy) / n) as f32;
            let speed = (speed / n) as f32;
            if !drift.is_finite() || !speed.is_finite() || !mean_energy.is_finite() {
                return Err("cathedral observation outside measurement range");
            }
            let (membrane_cycle_rank, segments) = structural_metrics(members.len(), &bonds, &local);
            result.push(CathedralBody {
                anchor: members[0],
                cycle_rank: bonds.len() + 1 - members.len(),
                viable: members.len() >= 4
                    && conduit != 0
                    && mean_energy >= 45.0
                    && bonds.iter().all(|b| b.integrity >= 0.5),
                members,
                bonds: bonds.len(),
                species_count: species.len(),
                membrane_cycle_rank,
                branch_points: degree.into_iter().filter(|&d| d >= 3).count(),
                segments,
                articulation_chain: longest_articulation_chain(local.len(), &bonds, &local),
                scaffold,
                conduit,
                membrane,
                tips,
                centroid_x: (x / n) as f32,
                centroid_y: (y / n) as f32,
                drift,
                speed,
                mean_energy,
            });
        }
        Ok(result)
    }

    /// Offer at most eight local candidates and at most one per viable body,
    /// without mutating particles, lineage or graph. Placement follows the
    /// frontier joint outward; a tip may fail for crowding or lack of reserve.
    pub fn bud_candidates(
        &self,
        inputs: &[CathedralInput],
    ) -> Result<Vec<BudCandidate>, &'static str> {
        let roster = cathedral_roster(inputs)?;
        let bodies = self.observe_bodies(inputs)?;
        let mut adjacent: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for b in &self.bonds {
            if roster.contains_key(&b.a) && roster.contains_key(&b.b) {
                adjacent.entry(b.a).or_default().push((b.b, b.integrity));
                adjacent.entry(b.b).or_default().push((b.a, b.integrity));
            }
        }
        // Binned placement collision checking covers the entire live roster,
        // including unbonded neighbors, without scanning the whole world per tip.
        let cell = |x: f32, y: f32| {
            (
                (x / BUD_LENGTH).floor() as i32,
                (y / BUD_LENGTH).floor() as i32,
            )
        };
        let mut bins: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for p in inputs {
            bins.entry(cell(p.x, p.y)).or_default().push((p.x, p.y));
        }
        let mut proposals = Vec::new();
        for body in bodies.iter().filter(|b| b.viable) {
            if proposals.len() == 8 {
                break;
            }
            for id in &body.members {
                let p = roster[id];
                let node_idx = self
                    .nodes
                    .binary_search_by_key(id, |node| node.id)
                    .map_err(|_| "unknown cathedral bud tip")?;
                let program = self.nodes[node_idx].program;
                if program.role != MorphologyRole::Tip
                    || !(75.0..=ENERGY_CEILING).contains(&p.energy)
                {
                    continue;
                }
                let [(peer, integrity)] = adjacent[id].as_slice() else {
                    continue;
                };
                if *integrity < 0.65 {
                    continue;
                }
                let peer = roster[peer];
                let dx = p.x - peer.x;
                let dy = p.y - peer.y;
                let length = dx.hypot(dy);
                if length < 0.005 {
                    continue;
                }
                let x = p.x + dx * (BUD_LENGTH / length);
                let y = p.y + dy * (BUD_LENGTH / length);
                if !(-4.0..=4.0).contains(&x) || !(-4.0..=4.0).contains(&y) {
                    continue;
                }
                let (cx, cy) = cell(x, y);
                let crowded = (cx - 1..=cx + 1).any(|a| {
                    (cy - 1..=cy + 1).any(|b| {
                        bins.get(&(a, b))
                            .into_iter()
                            .flatten()
                            .any(|(px, py)| (px - x).hypot(py - y) < 0.028)
                    })
                });
                if !crowded {
                    proposals.push(BudCandidate {
                        parent: *id,
                        x,
                        y,
                        energy_cost: 18.0,
                        offspring_energy: 12.0,
                    });
                    bins.entry((cx, cy)).or_default().push((x, y));
                    break;
                }
            }
        }
        Ok(proposals)
    }

    /// Attach a funded native-lineage birth at the candidate's rest length.
    /// No mutation on failed preconditions; call before committing the birth.
    pub fn link_bud(&mut self, parent: EntityId, child: EntityId, seed: u64) -> bool {
        let Ok(i) = self.nodes.binary_search_by_key(&parent, |n| n.id) else {
            return false;
        };
        let mut links = self.bonds.iter().filter(|b| b.a == parent || b.b == parent);
        if self.nodes[i].program.role != MorphologyRole::Tip
            || !links.next().is_some_and(|b| b.integrity >= 0.65)
            || links.next().is_some()
            || self.nodes[i].program.branch_budget < 2
            || self.bonds.len() == MAX_BONDS
            || !self.inherit(child, parent, seed)
        {
            return false;
        }
        let a = parent.min(child);
        let b = parent.max(child);
        let index = self.bonds.partition_point(|bond| bond.pair() < (a, b));
        self.bonds.insert(
            index,
            MorphologyBond {
                a,
                b,
                rest_length: BUD_LENGTH,
                integrity: 0.8,
                kind: MorphologyBondKind::Articulation,
            },
        );
        let roster: Vec<_> = self.entity_ids().collect();
        self.retain_living(&roster);
        true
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
        let indices = self
            .nodes
            .iter()
            .enumerate()
            .map(|(index, node)| (node.id, index))
            .collect();
        let (_, bodies, largest_body) = components(self.nodes.len(), &self.bonds, &indices);
        let (cycles, segments) = structural_metrics(self.nodes.len(), &self.bonds, &indices);
        let differentiated = self
            .nodes
            .iter()
            .zip(degree)
            .filter(|(node, degree)| *degree != 0 && node.program.role != MorphologyRole::Scaffold)
            .count();
        if self.stats.bonds != self.bonds.len()
            || self.stats.bodies != bodies
            || self.stats.largest_body != largest_body
            || self.stats.differentiated != differentiated
            || self.stats.membrane_cycles != cycles
            || self.stats.segments != segments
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
            let tolerance = match bond.kind {
                MorphologyBondKind::Structural => 1.7,
                MorphologyBondKind::Membrane => 2.05,
                MorphologyBondKind::Articulation => 2.2,
            } + (pa.adhesion + pb.adhesion) * 0.45;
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
                let stiffness = (pa.elasticity + pb.elasticity)
                    * match bond.kind {
                        MorphologyBondKind::Structural => 0.5,
                        MorphologyBondKind::Membrane => 0.58,
                        MorphologyBondKind::Articulation => 0.24,
                    };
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
        let mut membrane_neighbors = vec![Vec::new(); inputs.len()];
        for &bond in &self.bonds {
            degree[indices[&bond.a]] += 1;
            degree[indices[&bond.b]] += 1;
            pairs.insert(bond.pair());
            if bond.kind == MorphologyBondKind::Membrane {
                let a = indices[&bond.a];
                let b = indices[&bond.b];
                membrane_neighbors[a].push(b);
                membrane_neighbors[b].push(a);
            }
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
                            let kind = match (pa.role, pb.role) {
                                (MorphologyRole::Membrane, MorphologyRole::Membrane) => {
                                    MorphologyBondKind::Membrane
                                }
                                (MorphologyRole::Tip, MorphologyRole::Scaffold)
                                | (MorphologyRole::Scaffold, MorphologyRole::Tip) => {
                                    MorphologyBondKind::Articulation
                                }
                                _ => MorphologyBondKind::Structural,
                            };
                            let closes_local_loop = kind == MorphologyBondKind::Membrane
                                && membrane_neighbors[i]
                                    .iter()
                                    .any(|neighbor| membrane_neighbors[j].contains(neighbor));
                            let bias = if closes_local_loop { 1.2 } else { 1.0 };
                            let range = (LINK_RANGE * (pa.adhesion + pb.adhesion) * 0.5 * bias)
                                .min(LINK_RANGE);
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
                                kind,
                            });
                            if kind == MorphologyBondKind::Membrane {
                                membrane_neighbors[i].push(j);
                                membrane_neighbors[j].push(i);
                            }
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
        (stats.membrane_cycles, stats.segments) =
            structural_metrics(inputs.len(), &self.bonds, &indices);
        stats.differentiated = effects
            .iter()
            .zip(degree)
            .filter(|(effect, degree)| *degree != 0 && effect.role != MorphologyRole::Scaffold)
            .count();
        self.stats = stats;
        Ok(MorphologyStep { effects })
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

// Cycle rank counts independent graph loops, not enclosed physical volume.
// Segments are bonded blocks after cutting the intentionally soft articulations.
fn structural_metrics(
    count: usize,
    bonds: &[MorphologyBond],
    indices: &BTreeMap<EntityId, usize>,
) -> (usize, usize) {
    let mut membrane_roots: Vec<_> = (0..count).collect();
    let mut segment_roots = membrane_roots.clone();
    let mut participants = vec![false; count];
    let mut cycles = 0;
    for bond in bonds {
        let a = indices[&bond.a];
        let b = indices[&bond.b];
        participants[a] = true;
        participants[b] = true;
        if bond.kind == MorphologyBondKind::Membrane {
            let ra = find(&mut membrane_roots, a);
            let rb = find(&mut membrane_roots, b);
            if ra == rb {
                cycles += 1;
            } else {
                membrane_roots[ra.max(rb)] = ra.min(rb);
            }
        }
        if bond.kind != MorphologyBondKind::Articulation {
            let ra = find(&mut segment_roots, a);
            let rb = find(&mut segment_roots, b);
            segment_roots[ra.max(rb)] = ra.min(rb);
        }
    }
    let segments = participants
        .into_iter()
        .enumerate()
        .filter(|&(_, present)| present)
        .map(|(index, _)| find(&mut segment_roots, index))
        .collect::<BTreeSet<_>>()
        .len();
    (cycles, segments)
}

fn cathedral_roster(
    inputs: &[CathedralInput],
) -> Result<BTreeMap<EntityId, &CathedralInput>, &'static str> {
    if inputs.len() > MAX_NODES {
        return Err("cathedral roster capacity exceeded");
    }
    let mut roster = BTreeMap::new();
    for p in inputs {
        if p.id.get() == 0
            || !(-4.0..=4.0).contains(&p.x)
            || !(-4.0..=4.0).contains(&p.y)
            || !p.vx.is_finite()
            || !p.vy.is_finite()
            || !p.energy.is_finite()
            || roster.insert(p.id, p).is_some()
        {
            return Err("invalid cathedral roster observation");
        }
    }
    Ok(roster)
}

// Collapse bonded blocks after cutting soft joints, then measure the longest
// unbranched path between segment endpoints/branch points. A closed loop is
// reported by cycle rank instead; do not count closed walks as a chain.
fn longest_articulation_chain(
    count: usize,
    bonds: &[MorphologyBond],
    indices: &BTreeMap<EntityId, usize>,
) -> usize {
    let mut parents: Vec<_> = (0..count).collect();
    for bond in bonds
        .iter()
        .filter(|b| b.kind != MorphologyBondKind::Articulation)
    {
        let a = find(&mut parents, indices[&bond.a]);
        let b = find(&mut parents, indices[&bond.b]);
        parents[a.max(b)] = a.min(b);
    }
    let mut edges = vec![BTreeSet::new(); count];
    for bond in bonds
        .iter()
        .filter(|b| b.kind == MorphologyBondKind::Articulation)
    {
        let a = find(&mut parents, indices[&bond.a]);
        let b = find(&mut parents, indices[&bond.b]);
        if a != b {
            edges[a].insert(b);
            edges[b].insert(a);
        }
    }
    let mut longest = 0;
    for (start, exits) in edges.iter().enumerate().filter(|(_, e)| e.len() != 2) {
        for &next in exits {
            let mut prev = start;
            let mut at = next;
            let mut length = 1;
            while at != start && edges[at].len() == 2 {
                let Some(&following) = edges[at].iter().find(|&peer| *peer != prev) else {
                    break;
                };
                prev = at;
                at = following;
                length += 1;
            }
            if at != start {
                longest = longest.max(length);
            }
        }
    }
    longest
}

impl CathedralBody {
    /// Cheap internal checks. An archive reader must also compare against the
    /// live roster (or recompute from its graph and particle observations).
    pub fn validate_snapshot(&self) -> Result<(), &'static str> {
        let n = self.members.len();
        let roles = [self.scaffold, self.conduit, self.membrane, self.tips];
        if !(2..=MAX_NODES).contains(&n)
            || self.members.first() != Some(&self.anchor)
            || self.anchor.get() == 0
            || !self.members.windows(2).all(|ids| ids[0] < ids[1])
            || !(n - 1..=n * MAX_DEGREE / 2).contains(&self.bonds)
            || self.cycle_rank != self.bonds + 1 - n
            || self.membrane_cycle_rank > self.cycle_rank
            || !(1..=n).contains(&self.segments)
            || self.articulation_chain >= self.segments
            || self.branch_points > n
            || !(1..=n).contains(&self.species_count)
            || roles.iter().any(|&c| c > n)
            || roles.iter().sum::<usize>() != n
            || !(-4.0..=4.0).contains(&self.centroid_x)
            || !(-4.0..=4.0).contains(&self.centroid_y)
            || !self.drift.is_finite()
            || self.drift < 0.0
            || !self.speed.is_finite()
            || self.speed < 0.0
            || !self.mean_energy.is_finite()
            || (self.viable && (n < 4 || self.conduit == 0 || self.mean_energy < 45.0))
        {
            return Err("invalid cathedral body snapshot");
        }
        Ok(())
    }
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
        graph.advance(&points).unwrap();
        assert_eq!(graph.stats().largest_body, 2);
        let bytes = serde_json::to_vec(&graph).unwrap();
        let mut restored: Morphology = serde_json::from_slice(&bytes).unwrap();
        restored.validate_snapshot().unwrap();
        points[0].x += 0.008;
        let step = restored.advance(&points).unwrap();
        assert_eq!(restored.stats().bonds, 1);
        assert_eq!(step.effects[0].dvx, -step.effects[1].dvx);
        assert_ne!(step.effects[0].dvx, 0.0);
        assert_eq!(step.effects[0].energy_delta, -step.effects[1].energy_delta);
        assert!(restored.stats().transferred_energy > 0.0);
        points[0].x += 0.5;
        restored.advance(&points).unwrap();
        assert_eq!(restored.stats().fragmentations, 1);
        assert_eq!(restored.stats().bonds, 0);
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
        assert!((net + graph.stats().healing_energy).abs() < 0.000_01);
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

    #[test]
    fn membrane_bonds_close_a_measurable_structural_cycle() {
        let mut ledger = LineageLedger::default();
        let points = [(0.0, 0.0), (0.02, 0.0), (0.01, 0.018)].map(|(x, y)| MorphologyInput {
            id: ledger.birth(0, None).unwrap(),
            x,
            y,
            energy: 50.0,
        });
        let mut graph = Morphology::default();
        graph.advance(&points).unwrap();
        graph.bonds.clear();
        for node in &mut graph.nodes {
            node.program.role = MorphologyRole::Membrane;
        }
        graph.advance(&points).unwrap();
        let stats = graph.stats();
        assert_eq!(stats.bonds, 3);
        assert_eq!(stats.membrane_cycles, 1);
        assert_eq!(stats.segments, 1);
        assert!(graph
            .bonds()
            .iter()
            .all(|bond| bond.kind == MorphologyBondKind::Membrane));
    }

    #[test]
    fn articulation_is_a_soft_joint_between_measured_segments() {
        let mut points = pair();
        let mut graph = Morphology::default();
        graph.advance(&points).unwrap();
        graph.bonds.clear();
        graph.nodes[0].program.role = MorphologyRole::Tip;
        graph.nodes[1].program.role = MorphologyRole::Scaffold;
        graph.advance(&points).unwrap();
        let stats = graph.stats();
        assert_eq!(stats.bodies, 1);
        assert_eq!(stats.segments, 2);
        assert_eq!(graph.bonds()[0].kind, MorphologyBondKind::Articulation);
        let mut rigid = graph.clone();
        rigid.bonds[0].kind = MorphologyBondKind::Structural;
        points[0].x += 0.01;
        let soft = graph.advance(&points).unwrap();
        let stiff = rigid.advance(&points).unwrap();
        assert!(soft.effects[0].dvx.abs() < stiff.effects[0].dvx.abs());
    }

    // Construct measured fixtures directly, independent of incidental founder seeds.
    fn cathedral_fixture(
        links: &[(usize, usize, MorphologyBondKind)],
    ) -> (Morphology, Vec<CathedralInput>) {
        let mut ledger = LineageLedger::default();
        let inputs: Vec<_> = (0..8)
            .map(|i| CathedralInput {
                id: ledger.birth(0, None).unwrap(),
                species: if i % 3 == 0 { 17 } else { 23 },
                x: i as f32 * 0.051,
                y: 0.0,
                vx: if i % 2 == 0 { 0.1 } else { -0.1 },
                vy: 0.0,
                energy: 90.0,
            })
            .collect();
        let nodes = inputs
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let mut program = Program::founder(p.id);
                program.role = match i % 4 {
                    0 => MorphologyRole::Tip,
                    1 => MorphologyRole::Conduit,
                    _ => MorphologyRole::Membrane,
                };
                program.branch_budget = 6;
                Node { id: p.id, program }
            })
            .collect();
        let bonds = links
            .iter()
            .map(|&(a, b, kind)| MorphologyBond {
                a: inputs[a].id,
                b: inputs[b].id,
                rest_length: BUD_LENGTH,
                integrity: 0.9,
                kind,
            })
            .collect();
        let mut graph = Morphology {
            nodes,
            bonds,
            ..Morphology::default()
        };
        graph.bonds.sort_by_key(|b| b.pair());
        graph.retain_living(&inputs.iter().map(|p| p.id).collect::<Vec<_>>());
        (graph, inputs)
    }

    #[test]
    fn cathedral_measures_real_motion_membership_cycles_and_segments() {
        use MorphologyBondKind::{Articulation, Membrane};
        let (graph, mut p) = cathedral_fixture(&[
            (0, 1, Articulation),
            (1, 2, Articulation),
            (2, 3, Membrane),
            (2, 4, Membrane),
            (3, 4, Membrane),
        ]);
        let bodies = graph.observe_bodies(&p).unwrap();
        let body = &bodies[0];
        assert_eq!(bodies.len(), 1);
        assert_eq!(
            body.members,
            p[..5].iter().map(|c| c.id).collect::<Vec<_>>()
        );
        assert_eq!(body.species_count, 2);
        assert_eq!(body.membrane_cycle_rank, 1);
        assert_eq!(body.cycle_rank, 1);
        assert_eq!(body.branch_points, 1);
        assert_eq!(body.segments, 3);
        assert_eq!(body.articulation_chain, 2);
        assert!(body.speed > body.drift);
        assert!(body.viable);
        body.validate_snapshot().unwrap();
        p.reverse();
        assert_eq!(graph.observe_bodies(&p).unwrap(), bodies);
        p.push(p[0]);
        assert!(graph.observe_bodies(&p).is_err());
    }

    #[test]
    fn cathedral_bud_requires_open_viable_tip_and_survives_next_step() {
        use MorphologyBondKind::Structural;
        let (mut graph, mut p) =
            cathedral_fixture(&[(0, 1, Structural), (1, 2, Structural), (2, 3, Structural)]);
        let candidates = graph.bud_candidates(&p).unwrap();
        let bud = candidates[0];
        assert_eq!(candidates.len(), 1);
        let mut obstructed = p.clone();
        obstructed[4].x = bud.x;
        obstructed[4].y = bud.y;
        assert!(graph.bud_candidates(&obstructed).unwrap().is_empty());
        let mut starved = p.clone();
        starved[0].energy = 74.0;
        assert!(graph.bud_candidates(&starved).unwrap().is_empty());
        assert_eq!(bud.parent, p[0].id);
        assert!(bud.x < p[0].x && bud.energy_cost > bud.offspring_energy);
        let mut ledger = LineageLedger::default();
        for _ in &p {
            ledger.birth(0, None).unwrap();
        }
        let child = ledger.birth(0, Some(bud.parent)).unwrap();
        assert!(!graph.link_bud(bud.parent, bud.parent, 42));
        p[0].energy -= bud.energy_cost;
        p.push(CathedralInput {
            id: child,
            species: p[0].species,
            x: bud.x,
            y: bud.y,
            vx: 0.0,
            vy: 0.0,
            energy: bud.offspring_energy,
        });
        assert!(graph.link_bud(bud.parent, child, 42));
        graph.validate_snapshot().unwrap();
        let roster: Vec<_> = p
            .iter()
            .map(|c| MorphologyInput {
                id: c.id,
                x: c.x,
                y: c.y,
                energy: c.energy,
            })
            .collect();
        graph.advance(&roster).unwrap();
        assert!(graph
            .bonds()
            .iter()
            .any(|b| b.a == bud.parent && b.b == child));
    }

    #[test]
    fn structural_break_leaves_two_observable_viable_fragments() {
        use MorphologyBondKind::Structural;
        let links: Vec<_> = (0..7).map(|i| (i, i + 1, Structural)).collect();
        let (mut graph, mut p) = cathedral_fixture(&links);
        assert_eq!(graph.observe_bodies(&p).unwrap().len(), 1);
        for cell in &mut p[4..] {
            cell.x += 0.60;
        }
        let morphology: Vec<_> = p
            .iter()
            .map(|c| MorphologyInput {
                id: c.id,
                x: c.x,
                y: c.y,
                energy: c.energy,
            })
            .collect();
        graph.advance(&morphology).unwrap();
        let fragments = graph.observe_bodies(&p).unwrap();
        assert_eq!(graph.stats().fragmentations, 1);
        assert_eq!(fragments.len(), 2);
        assert!(fragments.iter().all(|b| b.viable));
        assert_eq!(fragments.iter().map(|b| b.members.len()).sum::<usize>(), 8);
    }
}
