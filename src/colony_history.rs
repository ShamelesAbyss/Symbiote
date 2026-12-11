//! Colony continuity evidence, separate from an entity's biological lineage.
//! Observations are from consecutive censuses of the same surviving particles.

use crate::lineage::EntityId;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const MAX_OBSERVATIONS: usize = 16_384;
const MAX_EVENTS: usize = 1_024;
const MAX_HISTORY_REFERENCES: usize = 16_384;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ColonyId(pub u64);

#[derive(Clone, Copy, Debug)]
pub struct ColonyObservation {
    pub entity: EntityId,
    pub before: Option<ColonyId>,
    pub after: Option<ColonyId>,
}

#[derive(Clone, Copy, Debug)]
pub struct SpeciesTransition {
    pub species: u64,
    pub before_active: bool,
    pub after_active: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum CensusEventKind {
    Division {
        source: ColonyId,
        destinations: Vec<ColonyId>,
    },
    Merger {
        sources: Vec<ColonyId>,
        destination: ColonyId,
    },
    Extinction {
        species: u64,
    },
}

impl CensusEventKind {
    fn references(&self) -> usize {
        match self {
            Self::Division { destinations, .. } => destinations.len().saturating_add(1),
            Self::Merger { sources, .. } => sources.len().saturating_add(1),
            Self::Extinction { .. } => 1,
        }
    }

    fn valid(&self) -> bool {
        fn valid_ids(ids: &[ColonyId]) -> bool {
            (2..=4).contains(&ids.len())
                && ids.iter().all(|id| id.0 != 0)
                && ids.windows(2).all(|pair| pair[0] < pair[1])
        }
        match self {
            Self::Division {
                source,
                destinations,
            } => source.0 != 0 && valid_ids(destinations),
            Self::Merger {
                sources,
                destination,
            } => destination.0 != 0 && valid_ids(sources),
            Self::Extinction { species } => *species != 0,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct CensusEvent {
    pub tick: u64,
    pub kind: CensusEventKind,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CensusError {
    Capacity,
    DuplicateEntity,
    DuplicateSpecies,
    InvalidIdentity,
    ReversedTick,
    InvalidSnapshot,
}

impl std::fmt::Display for CensusError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Capacity => "census observation capacity exceeded",
            Self::DuplicateEntity => "duplicate surviving entity in census",
            Self::DuplicateSpecies => "duplicate species transition in census",
            Self::InvalidIdentity => "census identity cannot be zero",
            Self::ReversedTick => "census ticks must not go backward",
            Self::InvalidSnapshot => "invalid colony history snapshot",
        })
    }
}

impl std::error::Error for CensusError {}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ColonyHistory {
    events: VecDeque<CensusEvent>,
    dropped_events: u64,
    last_tick: Option<u64>,
}

impl ColonyHistory {
    pub fn events(&self) -> &VecDeque<CensusEvent> {
        &self.events
    }

    pub fn dropped_events(&self) -> u64 {
        self.dropped_events
    }

    /// Each edge needs at least two observed survivors and at least one quarter
    /// of the observed survivors in both its source and its destination.
    /// Unclustered survivors count in denominators; new/dead particles do not.
    pub fn record_census(
        &mut self,
        tick: u64,
        particles: &[ColonyObservation],
        species: &[SpeciesTransition],
    ) -> Result<(), CensusError> {
        if particles.len() > MAX_OBSERVATIONS || species.len() > MAX_OBSERVATIONS {
            return Err(CensusError::Capacity);
        }
        if self.last_tick.is_some_and(|last| last > tick) {
            return Err(CensusError::ReversedTick);
        }
        let mut entities = BTreeSet::new();
        let mut before = BTreeMap::<ColonyId, usize>::new();
        let mut after = BTreeMap::<ColonyId, usize>::new();
        let mut edges = BTreeMap::<(ColonyId, ColonyId), usize>::new();
        for observation in particles {
            if observation.entity.get() == 0
                || observation.before.is_some_and(|id| id.0 == 0)
                || observation.after.is_some_and(|id| id.0 == 0)
            {
                return Err(CensusError::InvalidIdentity);
            }
            if !entities.insert(observation.entity) {
                return Err(CensusError::DuplicateEntity);
            }
            if let Some(source) = observation.before {
                *before.entry(source).or_default() += 1;
            }
            if let Some(destination) = observation.after {
                *after.entry(destination).or_default() += 1;
            }
            if let (Some(source), Some(destination)) = (observation.before, observation.after) {
                *edges.entry((source, destination)).or_default() += 1;
            }
        }
        let mut transitions = BTreeMap::new();
        for transition in species {
            if transition.species == 0 {
                return Err(CensusError::InvalidIdentity);
            }
            if transitions.insert(transition.species, transition).is_some() {
                return Err(CensusError::DuplicateSpecies);
            }
        }

        let mut outgoing = BTreeMap::<ColonyId, Vec<ColonyId>>::new();
        let mut incoming = BTreeMap::<ColonyId, Vec<ColonyId>>::new();
        for ((source, destination), overlap) in edges {
            if overlap >= 2 && overlap * 4 >= before[&source] && overlap * 4 >= after[&destination]
            {
                outgoing.entry(source).or_default().push(destination);
                incoming.entry(destination).or_default().push(source);
            }
        }
        for (source, destinations) in outgoing {
            if destinations.len() >= 2 {
                self.push(
                    tick,
                    CensusEventKind::Division {
                        source,
                        destinations,
                    },
                );
            }
        }
        for (destination, sources) in incoming {
            if sources.len() >= 2 {
                self.push(
                    tick,
                    CensusEventKind::Merger {
                        sources,
                        destination,
                    },
                );
            }
        }
        for (species, transition) in transitions {
            if transition.before_active && !transition.after_active {
                self.push(tick, CensusEventKind::Extinction { species });
            }
        }
        self.last_tick = Some(tick);
        Ok(())
    }

    pub fn validate_snapshot(&self) -> Result<(), CensusError> {
        if self.events.len() > MAX_EVENTS
            || self.dropped_events > 0 && self.events.len() != MAX_EVENTS
            || self.events.iter().any(|event| !event.kind.valid())
            || self
                .events
                .iter()
                .map(|event| event.kind.references())
                .sum::<usize>()
                > MAX_HISTORY_REFERENCES
            || self
                .events
                .back()
                .is_some_and(|event| self.last_tick.is_none_or(|last| event.tick > last))
            || !self.events.iter().map(|event| event.tick).is_sorted()
        {
            return Err(CensusError::InvalidSnapshot);
        }
        Ok(())
    }

    fn push(&mut self, tick: u64, kind: CensusEventKind) {
        if self.events.len() == MAX_EVENTS {
            self.events.pop_front();
            self.dropped_events = self.dropped_events.saturating_add(1);
        }
        self.events.push_back(CensusEvent { tick, kind });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lineage::LineageLedger;

    fn observations(pairs: &[(Option<u64>, Option<u64>)]) -> Vec<ColonyObservation> {
        let mut lineage = LineageLedger::default();
        pairs
            .iter()
            .map(|&(before, after)| ColonyObservation {
                entity: lineage.adopt(0).unwrap(),
                before: before.map(ColonyId),
                after: after.map(ColonyId),
            })
            .collect()
    }

    #[test]
    fn detects_split_merge_and_explicit_extinction_by_identity() {
        let mut history = ColonyHistory::default();
        history
            .record_census(
                1,
                &observations(&[
                    (Some(1), Some(1)),
                    (Some(1), Some(1)),
                    (Some(1), Some(2)),
                    (Some(1), Some(2)),
                    (Some(3), Some(4)),
                    (Some(3), Some(4)),
                    (Some(4), Some(4)),
                    (Some(4), Some(4)),
                ]),
                &[SpeciesTransition {
                    species: 7,
                    before_active: true,
                    after_active: false,
                }],
            )
            .unwrap();
        assert_eq!(
            history
                .events()
                .iter()
                .map(|event| &event.kind)
                .collect::<Vec<_>>(),
            [
                &CensusEventKind::Division {
                    source: ColonyId(1),
                    destinations: vec![ColonyId(1), ColonyId(2)],
                },
                &CensusEventKind::Merger {
                    sources: vec![ColonyId(3), ColonyId(4)],
                    destination: ColonyId(4),
                },
                &CensusEventKind::Extinction { species: 7 },
            ]
        );
        let bytes = serde_json::to_vec(&history).unwrap();
        let copy: ColonyHistory = serde_json::from_slice(&bytes).unwrap();
        copy.validate_snapshot().unwrap();
        assert_eq!(copy.events(), history.events());
    }

    #[test]
    fn unrelated_appearances_and_tiny_overlap_are_not_lineage() {
        let mut history = ColonyHistory::default();
        history
            .record_census(
                2,
                &observations(&[
                    (Some(1), None),
                    (Some(1), None),
                    (None, Some(2)),
                    (None, Some(2)),
                    (Some(3), Some(4)),
                    (Some(3), Some(3)),
                    (Some(3), Some(3)),
                ]),
                &[],
            )
            .unwrap();
        assert!(history.events().is_empty());
    }

    #[test]
    fn duplicate_inputs_fail_without_advancing_history() {
        let mut history = ColonyHistory::default();
        let sample = observations(&[(Some(1), Some(1))])[0];
        assert_eq!(
            history.record_census(9, &[sample, sample], &[]),
            Err(CensusError::DuplicateEntity)
        );
        let transition = SpeciesTransition {
            species: 3,
            before_active: true,
            after_active: false,
        };
        assert_eq!(
            history.record_census(9, &[], &[transition, transition]),
            Err(CensusError::DuplicateSpecies)
        );
        assert!(history.events().is_empty());
        history.record_census(1, &[], &[transition]).unwrap();
    }
}
