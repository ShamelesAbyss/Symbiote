//! Bounded, deterministic organism lineage history. No inference from proximity.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, VecDeque};

const MAX_LIVING: usize = 16_384;
const MAX_EVENTS: usize = 8_192;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(transparent)]
pub struct EntityId(u64);

impl EntityId {
    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum LineageEventKind {
    Adopted,
    Birth { parent: Option<EntityId> },
    Death,
    Mutation,
    Fragment { parent: EntityId },
    Fusion { parents: [EntityId; 2] },
    Recombination { parents: [EntityId; 2] },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct LineageEvent {
    pub tick: u64,
    pub entity: EntityId,
    pub kind: LineageEventKind,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LineageError {
    DeadOrUnknownEntity,
    DuplicateParent,
    LivingCapacity,
    IdExhausted,
    TickReversed,
    InvalidSnapshot,
}

impl std::fmt::Display for LineageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::DeadOrUnknownEntity => "lineage entity is not living",
            Self::DuplicateParent => "biparental lineage requires two distinct parents",
            Self::LivingCapacity => "lineage living-entity limit reached",
            Self::IdExhausted => "lineage identity space exhausted",
            Self::TickReversed => "lineage ticks must not go backward",
            Self::InvalidSnapshot => "invalid lineage snapshot",
        })
    }
}

impl std::error::Error for LineageError {}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LineageLedger {
    next_id: u64,
    living: BTreeSet<EntityId>,
    events: VecDeque<LineageEvent>,
    dropped_events: u64,
}

// A manual reset starts a new world with a fresh ledger, not ecological deaths.
// Entity IDs are scoped to one world (including its restored snapshots).
impl Default for LineageLedger {
    fn default() -> Self {
        Self {
            next_id: 1,
            living: BTreeSet::new(),
            events: VecDeque::new(),
            dropped_events: 0,
        }
    }
}

impl LineageLedger {
    pub fn events(&self) -> &VecDeque<LineageEvent> {
        &self.events
    }

    pub fn is_alive(&self, entity: EntityId) -> bool {
        self.living.contains(&entity)
    }

    pub fn living_ids(&self) -> impl Iterator<Item = EntityId> + '_ {
        self.living.iter().copied()
    }

    pub fn dropped_events(&self) -> u64 {
        self.dropped_events
    }

    /// Adopt an existing entity of unknown origin; this is not a recorded birth.
    pub fn adopt(&mut self, tick: u64) -> Result<EntityId, LineageError> {
        self.spawn(tick, LineageEventKind::Adopted, 0)
    }

    pub fn birth(&mut self, tick: u64, parent: Option<EntityId>) -> Result<EntityId, LineageError> {
        if let Some(parent) = parent {
            self.require_alive(parent)?;
        }
        self.spawn(tick, LineageEventKind::Birth { parent }, 0)
    }

    pub fn death(&mut self, tick: u64, entity: EntityId) -> Result<(), LineageError> {
        self.validate_tick(tick)?;
        self.require_alive(entity)?;
        self.living.remove(&entity);
        self.record(tick, entity, LineageEventKind::Death);
        Ok(())
    }

    /// Call only after a mutation was observed, not merely attempted.
    pub fn mutation(&mut self, tick: u64, entity: EntityId) -> Result<(), LineageError> {
        self.validate_tick(tick)?;
        self.require_alive(entity)?;
        self.record(tick, entity, LineageEventKind::Mutation);
        Ok(())
    }

    /// Record a detached descendant without retiring its still-living parent.
    // The archive supports this event, but the live engine does not produce it.
    #[cfg(test)]
    pub fn fragment(&mut self, tick: u64, parent: EntityId) -> Result<EntityId, LineageError> {
        self.require_alive(parent)?;
        self.spawn(tick, LineageEventKind::Fragment { parent }, 0)
    }

    /// Record an observed biparental descendant without retiring either parent.
    pub fn recombine(
        &mut self,
        tick: u64,
        parents: [EntityId; 2],
    ) -> Result<EntityId, LineageError> {
        if parents[0] == parents[1] {
            return Err(LineageError::DuplicateParent);
        }
        self.require_alive(parents[0])?;
        self.require_alive(parents[1])?;
        self.spawn(tick, LineageEventKind::Recombination { parents }, 0)
    }

    /// Retire both contributing organisms and allocate a new identity in one event.
    // The archive supports this event, but the live engine does not produce it.
    #[cfg(test)]
    pub fn fuse(&mut self, tick: u64, parents: [EntityId; 2]) -> Result<EntityId, LineageError> {
        if parents[0] == parents[1] {
            return Err(LineageError::DuplicateParent);
        }
        self.require_alive(parents[0])?;
        self.require_alive(parents[1])?;
        let id = self.spawn(tick, LineageEventKind::Fusion { parents }, 2)?;
        for parent in parents {
            self.living.remove(&parent);
        }
        Ok(id)
    }

    pub fn validate_snapshot(&self) -> Result<(), LineageError> {
        let invalid = LineageError::InvalidSnapshot;
        let issued = |id: EntityId| id.0 != 0 && id.0 < self.next_id;
        if self.next_id == 0
            || self.living.len() > MAX_LIVING
            || self.events.len() > MAX_EVENTS
            || self.dropped_events > 0 && self.events.len() != MAX_EVENTS
            || !self.living.iter().copied().all(issued)
            || !self.events.iter().map(|event| event.tick).is_sorted()
        {
            return Err(invalid);
        }

        // Replay the retained events backward so a bounded snapshot can still reject
        // impossible orderings, duplicate deaths, and invalid parent references.
        let mut living = self.living.clone();
        let mut next_id = self.next_id;
        for event in self.events.iter().rev() {
            if !issued(event.entity) {
                return Err(invalid);
            }
            match event.kind {
                LineageEventKind::Death if living.insert(event.entity) => continue,
                LineageEventKind::Mutation if living.contains(&event.entity) => continue,
                LineageEventKind::Death | LineageEventKind::Mutation => return Err(invalid),
                _ => {}
            }
            if next_id.checked_sub(1) != Some(event.entity.0) || !living.remove(&event.entity) {
                return Err(invalid);
            }
            next_id = event.entity.0;
            match event.kind {
                LineageEventKind::Birth {
                    parent: Some(parent),
                }
                | LineageEventKind::Fragment { parent } => {
                    if parent >= event.entity || !living.contains(&parent) {
                        return Err(invalid);
                    }
                }
                LineageEventKind::Recombination { parents } => {
                    if parents[0] == parents[1]
                        || parents
                            .iter()
                            .any(|parent| *parent >= event.entity || !living.contains(parent))
                    {
                        return Err(invalid);
                    }
                }
                LineageEventKind::Fusion { parents } => {
                    for parent in parents {
                        if !issued(parent) || parent >= event.entity || !living.insert(parent) {
                            return Err(invalid);
                        }
                    }
                }
                _ => {}
            }
        }
        if self.dropped_events == 0 && (!living.is_empty() || next_id != 1) {
            return Err(invalid);
        }
        Ok(())
    }

    fn spawn(
        &mut self,
        tick: u64,
        kind: LineageEventKind,
        retiring: usize,
    ) -> Result<EntityId, LineageError> {
        self.validate_tick(tick)?;
        if self.living.len().saturating_sub(retiring) >= MAX_LIVING {
            return Err(LineageError::LivingCapacity);
        }
        let id = EntityId(self.next_id);
        self.next_id = self
            .next_id
            .checked_add(1)
            .ok_or(LineageError::IdExhausted)?;
        self.living.insert(id);
        self.record(tick, id, kind);
        Ok(id)
    }

    fn require_alive(&self, id: EntityId) -> Result<(), LineageError> {
        if self.is_alive(id) {
            Ok(())
        } else {
            Err(LineageError::DeadOrUnknownEntity)
        }
    }

    fn validate_tick(&self, tick: u64) -> Result<(), LineageError> {
        if self.events.back().is_some_and(|last| last.tick > tick) {
            Err(LineageError::TickReversed)
        } else {
            Ok(())
        }
    }

    fn record(&mut self, tick: u64, entity: EntityId, kind: LineageEventKind) {
        if self.events.len() == MAX_EVENTS {
            self.events.pop_front();
            self.dropped_events = self.dropped_events.saturating_add(1);
        }
        self.events.push_back(LineageEvent { tick, entity, kind });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_preserves_events_and_next_identity() {
        let mut ledger = LineageLedger::default();
        let a = ledger.adopt(0).unwrap();
        let b = ledger.birth(1, Some(a)).unwrap();
        let c = ledger.fragment(2, a).unwrap();
        ledger.mutation(2, c).unwrap();
        let d = ledger.fuse(3, [b, c]).unwrap();
        ledger.death(4, d).unwrap();
        let bytes = serde_json::to_vec(&ledger).unwrap();
        let mut copy: LineageLedger = serde_json::from_slice(&bytes).unwrap();
        copy.validate_snapshot().unwrap();
        assert_eq!(copy.events(), ledger.events());
        assert_eq!(copy.living_ids().collect::<Vec<_>>(), [a]);
        assert_eq!(copy.birth(5, None), ledger.birth(5, None));
    }

    #[test]
    fn history_is_bounded_without_reusing_an_identity() {
        let mut ledger = LineageLedger::default();
        for tick in 0..MAX_EVENTS {
            let id = ledger.birth(tick as u64, None).unwrap();
            assert_eq!(id.get(), tick as u64 + 1);
            ledger.death(tick as u64, id).unwrap();
        }
        assert_eq!(ledger.events().len(), MAX_EVENTS);
        assert_eq!(ledger.dropped_events(), MAX_EVENTS as u64);
        ledger.validate_snapshot().unwrap();
    }

    #[test]
    fn failed_transitions_do_not_change_the_ledger() {
        let mut ledger = LineageLedger::default();
        let a = ledger.adopt(2).unwrap();
        let b = ledger.adopt(2).unwrap();
        let old = serde_json::to_vec(&ledger).unwrap();
        assert_eq!(ledger.fuse(3, [a, a]), Err(LineageError::DuplicateParent));
        assert_eq!(ledger.death(1, b), Err(LineageError::TickReversed));
        assert_eq!(
            ledger.mutation(2, EntityId(3)),
            Err(LineageError::DeadOrUnknownEntity)
        );
        assert_eq!(serde_json::to_vec(&ledger).unwrap(), old);
        ledger.next_id = u64::MAX;
        assert_eq!(ledger.fuse(3, [a, b]), Err(LineageError::IdExhausted));
        assert!(ledger.is_alive(a) && ledger.is_alive(b));
    }

    #[test]
    fn contradictory_snapshot_is_rejected() {
        let mut ledger = LineageLedger::default();
        let a = ledger.birth(1, None).unwrap();
        let b = ledger.birth(2, Some(a)).unwrap();
        ledger.death(3, b).unwrap();
        ledger.living.insert(b);
        assert_eq!(
            ledger.validate_snapshot(),
            Err(LineageError::InvalidSnapshot)
        );
    }

    #[test]
    fn recombination_preserves_both_parents_and_validates_ancestry() {
        let mut ledger = LineageLedger::default();
        let a = ledger.birth(1, None).unwrap();
        let b = ledger.birth(1, None).unwrap();
        let c = ledger.recombine(2, [a, b]).unwrap();
        assert_eq!(ledger.living_ids().collect::<Vec<_>>(), [a, b, c]);
        assert_eq!(
            ledger.events().back().unwrap().kind,
            LineageEventKind::Recombination { parents: [a, b] }
        );
        ledger.validate_snapshot().unwrap();
        ledger.death(3, a).unwrap();
        assert_eq!(
            ledger.recombine(4, [a, b]),
            Err(LineageError::DeadOrUnknownEntity)
        );
        ledger.validate_snapshot().unwrap();
    }
}
