//! Bounded history of observed connected bond components, not a species
//! classifier. Links use membership overlap; attachment alone is not budding.

use crate::lineage::EntityId;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const MEMBER_LIMIT: usize = 16_384;
const HISTORY_LIMIT: usize = 512;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct BodyId(u64);

impl BodyId {
    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct TrackedBody {
    pub id: BodyId,
    pub members: Vec<EntityId>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum BodyEventKind {
    Observed { body: BodyId },
    Disappeared { body: BodyId },
    Split { from: BodyId, into: Vec<BodyId> },
    Fused { from: Vec<BodyId>, into: BodyId },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct BodyEvent {
    pub tick: u64,
    pub kind: BodyEventKind,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum CathedralLineageError {
    InvalidMemberships,
    TickReversed,
    IdExhausted,
}

impl std::fmt::Display for CathedralLineageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::InvalidMemberships => "body observations must be bounded, disjoint bonded groups",
            Self::TickReversed => "body observation tick cannot go backward",
            Self::IdExhausted => "body identity space exhausted",
        })
    }
}

impl std::error::Error for CathedralLineageError {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct CathedralLineage {
    bodies: Vec<TrackedBody>,
    events: VecDeque<BodyEvent>,
    dropped: u64,
    next_id: u64,
    last_tick: Option<u64>,
}

impl Default for CathedralLineage {
    fn default() -> Self {
        Self {
            bodies: Vec::new(),
            events: VecDeque::new(),
            dropped: 0,
            next_id: 1,
            last_tick: None,
        }
    }
}

impl CathedralLineage {
    pub fn bodies(&self) -> &[TrackedBody] {
        &self.bodies
    }

    pub fn events(&self) -> &VecDeque<BodyEvent> {
        &self.events
    }

    pub fn dropped_events(&self) -> u64 {
        self.dropped
    }

    pub fn last_tick(&self) -> Option<u64> {
        self.last_tick
    }

    /// Largest absolute surviving-membership intersections win one-to-one.
    /// Ties use lower previous body ID, then lexicographic new membership.
    /// Split/fusion evidence is stricter than identity matching: a link must
    /// share at least two surviving cells and 25% of both endpoints. Any
    /// overlap prevents a synthetic appearance/disappearance event.
    pub fn observe(
        &mut self,
        tick: u64,
        memberships: &[Vec<EntityId>],
    ) -> Result<(), CathedralLineageError> {
        if self.last_tick.is_some_and(|last| tick < last) {
            return Err(CathedralLineageError::TickReversed);
        }
        if memberships.len() > MEMBER_LIMIT / 2 {
            return Err(CathedralLineageError::InvalidMemberships);
        }
        let mut total = 0_usize;
        let mut seen = BTreeSet::new();
        for members in memberships {
            total = total.saturating_add(members.len());
            if members.len() < 2
                || total > MEMBER_LIMIT
                || !members.iter().all(|&id| id.get() > 0 && seen.insert(id))
            {
                return Err(CathedralLineageError::InvalidMemberships);
            }
        }

        let mut observed = memberships.to_vec();
        for members in &mut observed {
            members.sort_unstable();
        }
        observed.sort_unstable();

        let old_lookup: BTreeMap<_, _> = self
            .bodies
            .iter()
            .enumerate()
            .flat_map(|(old, body)| body.members.iter().map(move |&id| (id, old)))
            .collect();
        let mut counts = BTreeMap::new();
        for (new, members) in observed.iter().enumerate() {
            for id in members {
                if let Some(&old) = old_lookup.get(id) {
                    *counts.entry((old, new)).or_insert(0_usize) += 1;
                }
            }
        }
        let mut old_links = vec![Vec::new(); self.bodies.len()];
        let mut new_links = vec![Vec::new(); observed.len()];
        let mut old_seen = vec![false; self.bodies.len()];
        let mut new_seen = vec![false; observed.len()];
        let mut candidates = Vec::with_capacity(counts.len());
        for ((old, new), common) in counts {
            old_seen[old] = true;
            new_seen[new] = true;
            if common >= 2
                && common * 4 >= self.bodies[old].members.len()
                && common * 4 >= observed[new].len()
            {
                old_links[old].push(new);
                new_links[new].push(old);
            }
            candidates.push((std::cmp::Reverse(common), old, new));
        }
        candidates.sort_unstable();
        let mut consumed_old = vec![false; self.bodies.len()];
        let mut ids = vec![None; observed.len()];
        for (_, old, new) in candidates {
            if !consumed_old[old] && ids[new].is_none() {
                consumed_old[old] = true;
                ids[new] = Some(self.bodies[old].id);
            }
        }

        let mut next_id = self.next_id;
        let ids = ids
            .into_iter()
            .map(|id| {
                if let Some(id) = id {
                    Ok(id)
                } else {
                    let id = BodyId(next_id);
                    next_id = next_id
                        .checked_add(1)
                        .ok_or(CathedralLineageError::IdExhausted)?;
                    Ok(id)
                }
            })
            .collect::<Result<Vec<_>, CathedralLineageError>>()?;

        let mut changes = Vec::new();
        for (old, links) in old_links.into_iter().enumerate() {
            let from = self.bodies[old].id;
            if !old_seen[old] {
                changes.push(BodyEventKind::Disappeared { body: from });
            } else if links.len() > 1 {
                let mut into: Vec<_> = links.into_iter().map(|new| ids[new]).collect();
                into.sort_unstable();
                changes.push(BodyEventKind::Split { from, into });
            }
        }
        for (new, links) in new_links.into_iter().enumerate() {
            let into = ids[new];
            if !new_seen[new] {
                changes.push(BodyEventKind::Observed { body: into });
            } else if links.len() > 1 {
                let from = links.into_iter().map(|old| self.bodies[old].id).collect();
                changes.push(BodyEventKind::Fused { from, into });
            }
        }
        self.bodies = ids
            .into_iter()
            .zip(observed)
            .map(|(id, members)| TrackedBody { id, members })
            .collect();
        self.bodies.sort_unstable_by_key(|body| body.id);
        self.next_id = next_id;
        self.last_tick = Some(tick);
        for kind in changes {
            if self.events.len() == HISTORY_LIMIT {
                self.events.pop_front();
                self.dropped = self.dropped.saturating_add(1);
            }
            self.events.push_back(BodyEvent { tick, kind });
        }
        Ok(())
    }

    pub fn is_valid(&self) -> bool {
        if self.next_id == 0
            || self.bodies.len() > MEMBER_LIMIT / 2
            || self.events.len() > HISTORY_LIMIT
            || (self.dropped > 0 && self.events.len() != HISTORY_LIMIT)
        {
            return false;
        }
        let Some(last_tick) = self.last_tick else {
            return self.next_id == 1
                && self.bodies.is_empty()
                && self.events.is_empty()
                && self.dropped == 0;
        };

        let valid_id = |id: BodyId| id.get() > 0 && id.get() < self.next_id;
        let valid_ids = |ids: &[BodyId]| {
            (2..=MEMBER_LIMIT / 2).contains(&ids.len())
                && ids.windows(2).all(|w| w[0] < w[1])
                && ids.iter().copied().all(valid_id)
        };
        let mut total = 0_usize;
        let mut seen = BTreeSet::new();
        let valid_bodies = self.bodies.windows(2).all(|w| w[0].id < w[1].id)
            && self.bodies.iter().all(|body| {
                total = total.saturating_add(body.members.len());
                valid_id(body.id)
                    && body.members.len() >= 2
                    && total <= MEMBER_LIMIT
                    && body.members.windows(2).all(|w| w[0] < w[1])
                    && body
                        .members
                        .iter()
                        .all(|&id| id.get() > 0 && seen.insert(id))
            });
        let mut previous = 0;
        valid_bodies
            && self.events.iter().all(|event| {
                if event.tick < previous || event.tick > last_tick {
                    return false;
                }
                previous = event.tick;
                match &event.kind {
                    BodyEventKind::Observed { body } | BodyEventKind::Disappeared { body } => {
                        valid_id(*body)
                    }
                    BodyEventKind::Split { from, into } => valid_id(*from) && valid_ids(into),
                    BodyEventKind::Fused { from, into } => valid_ids(from) && valid_id(*into),
                }
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lineage::LineageLedger;

    fn entities(n: usize) -> Vec<EntityId> {
        let mut living = LineageLedger::default();
        (0..n).map(|_| living.adopt(0).unwrap()).collect()
    }

    #[test]
    fn attachment_preserves_body_without_fabricating_a_new_body() {
        let cells = entities(3);
        let mut history = CathedralLineage::default();
        history.observe(1, &[cells[..2].to_vec()]).unwrap();
        let first = history.bodies()[0].id;
        history.observe(2, std::slice::from_ref(&cells)).unwrap();
        history.observe(2, &[cells]).unwrap();
        assert_eq!(history.bodies()[0].id, first);
        assert_eq!(history.events().len(), 1);
    }

    #[test]
    fn split_and_fusion_follow_overlap_with_stable_tie_break() {
        let cells = entities(4);
        let mut history = CathedralLineage::default();
        history.observe(1, std::slice::from_ref(&cells)).unwrap();
        let root = history.bodies()[0].id;
        history
            .observe(2, &[cells[2..].to_vec(), cells[..2].to_vec()])
            .unwrap();
        let branch = history.bodies()[1].id;
        assert_eq!(history.bodies()[0].members, cells[..2]);
        assert_eq!(
            history.events().back().unwrap().kind,
            BodyEventKind::Split {
                from: root,
                into: vec![root, branch]
            }
        );
        history.observe(3, &[cells]).unwrap();
        assert_eq!(
            history.events().back().unwrap().kind,
            BodyEventKind::Fused {
                from: vec![root, branch],
                into: root
            }
        );
        assert_eq!(history.bodies()[0].id, root);
        assert!(history.is_valid());
    }

    #[test]
    fn single_cell_defection_does_not_fake_split_or_fusion() {
        let cells = entities(6);
        let mut history = CathedralLineage::default();
        history
            .observe(1, &[cells[..3].to_vec(), cells[3..].to_vec()])
            .unwrap();
        let ids: Vec<_> = history.bodies().iter().map(|body| body.id).collect();
        let initial = history.events().len();
        history
            .observe(2, &[cells[..2].to_vec(), cells[2..].to_vec()])
            .unwrap();
        assert_eq!(history.events().len(), initial);
        assert!(history.bodies().iter().map(|body| body.id).eq(ids));
    }

    #[test]
    fn tiny_aggregate_overlap_does_not_meet_bilateral_threshold() {
        let cells = entities(20);
        let mut history = CathedralLineage::default();
        history
            .observe(1, &[cells[..10].to_vec(), cells[10..].to_vec()])
            .unwrap();
        let initial = history.events().len();
        let mut new_large = cells[10..].to_vec();
        new_large.extend_from_slice(&cells[8..10]);
        history
            .observe(2, &[cells[..8].to_vec(), new_large])
            .unwrap();
        assert_eq!(history.events().len(), initial);
    }

    #[test]
    fn rejects_ineligible_observations_without_mutating_history() {
        let cells = entities(3);
        let mut history = CathedralLineage::default();
        history.observe(2, std::slice::from_ref(&cells)).unwrap();
        let before = history.clone();
        assert_eq!(
            history.observe(3, &[vec![cells[0]]]),
            Err(CathedralLineageError::InvalidMemberships)
        );
        assert_eq!(
            history.observe(3, &[cells[..2].to_vec(), cells[1..].to_vec()]),
            Err(CathedralLineageError::InvalidMemberships)
        );
        assert_eq!(
            history.observe(1, &[]),
            Err(CathedralLineageError::TickReversed)
        );
        assert_eq!(history, before);
    }

    #[test]
    fn snapshot_replay_matches_and_retains_only_bounded_history() {
        let cells = entities(4);
        let mut history = CathedralLineage::default();
        for tick in 0..600 {
            let body = if tick % 2 == 0 {
                &cells[..2]
            } else {
                &cells[2..]
            };
            history.observe(tick, &[body.to_vec()]).unwrap();
        }
        assert_eq!(history.events().len(), HISTORY_LIMIT);
        assert!(history.dropped_events() > 0);
        let bytes = serde_json::to_vec(&history).unwrap();
        let mut reread: CathedralLineage = serde_json::from_slice(&bytes).unwrap();
        assert!(reread.is_valid());
        reread.observe(600, std::slice::from_ref(&cells)).unwrap();
        history.observe(600, &[cells]).unwrap();
        assert_eq!(reread, history);
        reread.next_id = 1;
        assert!(!reread.is_valid());
    }
}
