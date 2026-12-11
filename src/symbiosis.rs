//! Opt-in computational ecology. This ledger covers only the deltas produced here,
//! not the legacy engine, external fields, or total world energy.
use crate::lineage::EntityId;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const MAX_POPULATION: usize = 2048;
const MAX_ENERGY: f64 = 160.0;
const CONTACT: f32 = 0.08;
const CONTACT2: f32 = CONTACT * CONTACT;
const BUCKET_CAP: usize = 24;
const MAX_CONTACTS: usize = 6;

#[derive(Clone, Copy)]
pub struct SymbiosisInput {
    pub id: EntityId,
    pub species: u64,
    pub x: f32,
    pub y: f32,
    pub energy: f32,
}

pub struct SymbiosisEffect {
    pub id: EntityId,
    pub energy_delta: f32,
}

pub struct SymbiosisStep {
    pub effects: Vec<SymbiosisEffect>,
    pub stats: SymbiosisStats,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct SymbiosisStats {
    pub mutualisms: usize,
    pub commensalisms: usize,
    pub parasitisms: usize,
    pub predations: usize,
    pub cooperative_hunts: usize,
    pub host_stresses: usize,
    pub signal_contacts: usize,
    pub displaced_competitors: usize,
    pub transferred_energy: f32,
    pub conversion_loss: f32,
    pub maintenance_loss: f32,
}

impl SymbiosisStats {
    pub fn validate_snapshot(&self) -> Result<(), &'static str> {
        if self.cooperative_hunts > self.predations
            || [
                self.mutualisms,
                self.commensalisms,
                self.parasitisms,
                self.predations,
                self.cooperative_hunts,
                self.host_stresses,
                self.signal_contacts,
                self.displaced_competitors,
            ]
            .into_iter()
            .any(|count| count > MAX_POPULATION)
            || [
                self.transferred_energy,
                self.maintenance_loss,
                self.conversion_loss,
            ]
            .into_iter()
            .any(|value| !value.is_finite() || !(0.0..=327_680.0).contains(&value))
            || self.conversion_loss > self.transferred_energy
        {
            return Err("invalid symbiosis tick ledger");
        }
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Niche {
    Producer,
    Recycler,
    Commensal,
    Parasite,
    Hunter,
    Generalist,
}

fn niche(species: u64) -> Niche {
    match species % 8 {
        0 => Niche::Producer,
        1 => Niche::Recycler,
        2 => Niche::Commensal,
        3 => Niche::Parasite,
        4 => Niche::Hunter,
        _ => Niche::Generalist,
    }
}

fn bucket(x: f32, y: f32) -> (i32, i32) {
    ((x / CONTACT).floor() as i32, (y / CONTACT).floor() as i32)
}

fn transfer(
    energy: &mut [f64],
    donor: usize,
    recipient: usize,
    requested: f64,
    efficiency: f64,
    stats: &mut SymbiosisStats,
) -> bool {
    let gross = requested
        .min(energy[donor])
        .min((MAX_ENERGY - energy[recipient]) / efficiency);
    if donor == recipient || gross <= 0.0 {
        return false;
    }
    let received = gross * efficiency;
    energy[donor] -= gross;
    energy[recipient] = (energy[recipient] + received).min(MAX_ENERGY);
    stats.transferred_energy += gross as f32;
    stats.conversion_loss += (gross - received) as f32;
    true
}

fn spend(energy: &mut f64, cost: f64, stats: &mut SymbiosisStats) {
    let paid = cost.min(*energy);
    *energy -= paid;
    stats.maintenance_loss += paid as f32;
}

/// One deterministic tick, independent of input slice order. Does not initialize
/// or modify the legacy ecology. Finite underflow/overflow energy is excluded,
/// rather than used as phantom credit; malformed coordinates and duplicate IDs
/// fail before any calculation. Dense bins expose only their lowest stable IDs
/// to the neighbor search; tail cells can still act, but this is not an
/// exhaustive census of dense crowds.
pub fn step(inputs: &[SymbiosisInput]) -> Result<SymbiosisStep, &'static str> {
    if inputs.len() > MAX_POPULATION {
        return Err("symbiosis population capacity exceeded");
    }
    let mut ordered: Vec<_> = inputs.iter().collect();
    ordered.sort_unstable_by_key(|input| input.id);
    if ordered.windows(2).any(|p| p[0].id == p[1].id) {
        return Err("duplicate symbiosis entity ID");
    }
    if ordered.iter().any(|p| {
        !p.energy.is_finite() || !(-4.0..=4.0).contains(&p.x) || !(-4.0..=4.0).contains(&p.y)
    }) {
        return Err("invalid symbiosis input");
    }
    ordered.retain(|p| (0.0..=MAX_ENERGY as f32).contains(&p.energy));
    let mut stats = SymbiosisStats::default();
    let mut bins: BTreeMap<_, Vec<usize>> = BTreeMap::new();
    let mut energy = Vec::with_capacity(ordered.len());
    let mut niches = Vec::with_capacity(ordered.len());
    for (i, p) in ordered.iter().enumerate() {
        energy.push(f64::from(p.energy));
        niches.push(niche(p.species));
        let bin = bins.entry(bucket(p.x, p.y)).or_default();
        if bin.len() < BUCKET_CAP {
            bin.push(i);
        }
    }
    let mut contacts = Vec::with_capacity(ordered.len());
    for (i, a) in ordered.iter().enumerate() {
        let (bx, by) = bucket(a.x, a.y);
        let mut nearest = Vec::<(f32, usize)>::with_capacity(MAX_CONTACTS);
        for x in bx - 1..=bx + 1 {
            for y in by - 1..=by + 1 {
                for &j in bins.get(&(x, y)).into_iter().flatten() {
                    if i == j {
                        continue;
                    }
                    let b = ordered[j];
                    let dx = a.x - b.x;
                    let dy = a.y - b.y;
                    let dist = dx * dx + dy * dy;
                    if dist <= CONTACT2 {
                        let item = (dist, j);
                        let at = nearest.partition_point(|p| *p <= item);
                        if at < MAX_CONTACTS {
                            if nearest.len() == MAX_CONTACTS {
                                nearest.pop();
                            }
                            nearest.insert(at, item);
                        }
                    }
                }
            }
        }
        contacts.push(nearest);
    }

    let mut protected = vec![false; ordered.len()];
    for i in 0..ordered.len() {
        if niches[i] != Niche::Producer || energy[i] < 1.0 {
            continue;
        }
        if let Some(j) = contacts[i]
            .iter()
            .map(|(_, j)| *j)
            .find(|j| niches[*j] == Niche::Recycler && !protected[*j] && energy[*j] < 159.0)
        {
            // Sponsor food buys protection, not a reciprocal energy refund.
            // Both partners are less attractive to hunters this tick.
            if transfer(&mut energy, i, j, 0.26, 0.90, &mut stats) {
                protected[i] = true;
                protected[j] = true;
                stats.mutualisms += 1;
            }
        }
    }
    for i in 0..ordered.len() {
        if niches[i] != Niche::Producer {
            continue;
        }
        // Producers dissipate once per tick independently of any commensal.
        let gross = energy[i].min(0.12);
        if gross <= 0.0 {
            continue;
        }
        energy[i] -= gross;
        let receiver = contacts[i]
            .iter()
            .map(|(_, j)| *j)
            .find(|j| niches[*j] == Niche::Commensal && energy[*j] < MAX_ENERGY);
        if let Some(j) = receiver {
            let received = (gross * 0.8).min(MAX_ENERGY - energy[j]);
            energy[j] += received;
            stats.transferred_energy += gross as f32;
            stats.conversion_loss += (gross - received) as f32;
            stats.commensalisms += 1;
        } else {
            stats.maintenance_loss += gross as f32;
        }
    }
    let mut hunted = vec![false; ordered.len()];
    let mut hunter_used = vec![false; ordered.len()];
    for (i, a) in ordered.iter().enumerate() {
        let neighbors = &contacts[i];
        let local = |role| {
            neighbors
                .iter()
                .map(|(_, j)| *j)
                .find(|j| niches[*j] == role)
        };
        match niches[i] {
            Niche::Commensal => {
                if local(Niche::Producer).is_none()
                    && local(Niche::Recycler).is_none()
                    && energy[i] > 0.0
                {
                    spend(&mut energy[i], 0.09, &mut stats);
                    stats.host_stresses += 1;
                }
            }
            Niche::Parasite => {
                if let Some(j) = neighbors.iter().map(|(_, j)| *j).find(|j| {
                    matches!(niches[*j], Niche::Producer | Niche::Generalist) && energy[*j] >= 1.0
                }) {
                    if transfer(&mut energy, j, i, 0.48, 0.74, &mut stats) {
                        stats.parasitisms += 1;
                    }
                } else if energy[i] > 0.0 {
                    spend(&mut energy[i], 0.17, &mut stats);
                    stats.host_stresses += 1;
                }
            }
            Niche::Hunter if !hunter_used[i] && energy[i] < 156.0 => {
                if let Some((dist, prey)) = neighbors.iter().copied().find(|(_, j)| {
                    niches[*j] != Niche::Hunter
                        && !protected[*j]
                        && !hunted[*j]
                        && energy[*j] >= 2.0
                }) {
                    let partner = neighbors.iter().map(|(_, j)| *j).find(|j| {
                        niches[*j] == Niche::Hunter
                            && !hunter_used[*j]
                            && energy[*j] < 156.0
                            && contacts[*j].iter().any(|(_, k)| *k == prey)
                    });
                    let did_hunt = if let Some(j) = partner {
                        let x = transfer(&mut energy, prey, i, 0.58, 0.62, &mut stats);
                        let y = transfer(&mut energy, prey, j, 0.58, 0.62, &mut stats);
                        if x && y {
                            spend(&mut energy[i], 0.04, &mut stats);
                            spend(&mut energy[j], 0.04, &mut stats);
                            stats.cooperative_hunts += 1;
                            stats.signal_contacts += 1;
                            hunter_used[j] = true;
                        }
                        x || y
                    } else if dist <= CONTACT2 * 0.25 {
                        transfer(&mut energy, prey, i, 0.65, 0.58, &mut stats)
                    } else {
                        false
                    };
                    if did_hunt {
                        stats.predations += 1;
                        hunted[prey] = true;
                        hunter_used[i] = true;
                    }
                }
            }
            Niche::Generalist => {
                // Crowding pressure is restricted to a lower-energy, same-species
                // contestant at contact; the stronger cell does not acquire this energy.
                if energy[i] > 0.0
                    && neighbors.iter().any(|(d, j)| {
                        *d <= CONTACT2 * 0.25
                            && ordered[*j].species == a.species
                            && f64::from(ordered[*j].energy) >= f64::from(a.energy) + 2.0
                    })
                {
                    spend(&mut energy[i], 0.025, &mut stats);
                    stats.displaced_competitors += 1;
                }
            }
            _ => {}
        }
    }

    let effects = ordered
        .iter()
        .zip(&energy)
        .filter_map(|(p, updated)| {
            let energy_delta = (*updated - f64::from(p.energy)) as f32;
            (energy_delta != 0.0).then_some(SymbiosisEffect {
                id: p.id,
                energy_delta,
            })
        })
        .collect();
    debug_assert!(stats.validate_snapshot().is_ok());
    Ok(SymbiosisStep { effects, stats })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cell(id: u64, species: u64, x: f32, energy: f32) -> SymbiosisInput {
        SymbiosisInput {
            id: serde_json::from_str(&id.to_string()).unwrap(),
            species,
            x,
            y: 0.0,
            energy,
        }
    }

    fn delta(tick: &SymbiosisStep, input: SymbiosisInput) -> f32 {
        tick.effects
            .iter()
            .find(|e| e.id == input.id)
            .map_or(0.0, |e| e.energy_delta)
    }

    fn assert_budget(tick: &SymbiosisStep, inputs: &[SymbiosisInput]) {
        let total: f32 = tick.effects.iter().map(|e| e.energy_delta).sum();
        assert!((total + tick.stats.conversion_loss + tick.stats.maintenance_loss).abs() < 1e-5);
        for p in inputs {
            if (0.0..=160.0).contains(&p.energy) {
                assert!((0.0..=160.0).contains(&(p.energy + delta(tick, *p))));
            } else {
                assert_eq!(delta(tick, *p), 0.0);
            }
        }
        assert!(tick.stats.validate_snapshot().is_ok());
    }

    #[test]
    fn commensal_recovers_existing_host_waste_without_extra_cost() {
        let host = cell(1, 0, 0.0, 10.0);
        let commensal = cell(2, 2, 0.02, 10.0);
        let alone = step(&[host]).unwrap();
        let inputs = [host, commensal];
        let together = step(&inputs).unwrap();
        assert_eq!(delta(&alone, host), delta(&together, host));
        assert!(delta(&together, commensal) > 0.0);
        assert_eq!(together.stats.commensalisms, 1);
        assert_budget(&together, &inputs);
    }

    #[test]
    fn mutualism_trades_food_for_protection() {
        let host = cell(1, 0, 0.0, 10.0);
        let recycler = cell(2, 1, 0.01, 10.0);
        let hunter = cell(3, 4, 0.02, 10.0);
        let alone = step(&[host, hunter]).unwrap();
        assert_eq!(alone.stats.predations, 1);
        let inputs = [host, recycler, hunter];
        let together = step(&inputs).unwrap();
        assert_eq!(together.stats.mutualisms, 1);
        assert_eq!(together.stats.predations, 0);
        assert!(delta(&together, host) > delta(&alone, host));
        assert!(delta(&together, recycler) > 0.0);
        assert_budget(&together, &inputs);
    }

    #[test]
    fn pack_requires_two_hunters_who_both_reach_same_prey() {
        let left = cell(1, 4, -0.026, 10.0);
        let prey = cell(2, 5, 0.029, 10.0);
        let right = cell(3, 4, -0.022, 10.0);
        assert_eq!(step(&[left, prey]).unwrap().stats.predations, 0);
        let inputs = [left, prey, right];
        let pack = step(&inputs).unwrap();
        assert_eq!(pack.stats.predations, 1);
        assert_eq!(pack.stats.cooperative_hunts, 1);
        assert_eq!(pack.stats.signal_contacts, 1);
        assert!(delta(&pack, left) > 0.0 && delta(&pack, right) > 0.0);
        assert!(delta(&pack, prey) < -1.0);
        assert_budget(&pack, &inputs);
    }

    #[test]
    fn host_dependence_and_parasitism_are_directional() {
        let parasite = cell(1, 3, 0.0, 10.0);
        let host = cell(2, 5, 0.045, 10.0);
        let alone = step(&[parasite]).unwrap();
        assert_eq!(alone.stats.host_stresses, 1);
        assert!(delta(&alone, parasite) < 0.0);
        let inputs = [parasite, host];
        let feeding = step(&inputs).unwrap();
        assert_eq!(feeding.stats.parasitisms, 1);
        assert!(delta(&feeding, host) < 0.0 && delta(&feeding, parasite) > 0.0);
        assert_budget(&feeding, &inputs);
    }

    #[test]
    fn competition_is_local_dissipation_not_a_transfer() {
        let weak = cell(1, 5, 0.0, 10.0);
        let strong = cell(2, 5, 0.02, 15.0);
        let far = cell(3, 5, 0.3, 10.0);
        let inputs = [weak, strong, far];
        let tick = step(&inputs).unwrap();
        assert_eq!(tick.stats.displaced_competitors, 1);
        assert_eq!(tick.stats.transferred_energy, 0.0);
        assert!(delta(&tick, weak) < 0.0);
        assert_eq!(delta(&tick, strong), 0.0);
        assert_eq!(delta(&tick, far), 0.0);
        assert_budget(&tick, &inputs);
    }

    #[test]
    fn stable_order_excludes_invalid_balance_and_limits_headroom() {
        let a = cell(1, 3, -0.002, 159.99);
        let b = cell(2, 5, 0.02, 30.0);
        let negative = cell(3, 4, 0.01, -0.4);
        let inputs = [b, negative, a];
        let first = step(&inputs).unwrap();
        let second = step(&[a, b, negative]).unwrap();
        assert_eq!(first.stats, second.stats);
        assert_eq!(first.effects.len(), second.effects.len());
        assert!(first
            .effects
            .iter()
            .zip(&second.effects)
            .all(|(a, b)| a.id == b.id && a.energy_delta == b.energy_delta));
        assert_budget(&first, &inputs);
        assert!(step(&[a, a]).is_err());
        assert!(step(&[cell(1, 3, f32::NAN, 50.0)]).is_err());
    }
}
