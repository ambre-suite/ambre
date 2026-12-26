//! Reactions / votes for [`ToileState`](super::ToileState) (`toile-reactions`).
//! Placing an emoji reaction or a vote on an element or frame is shared,
//! persisted state, keyed by target + canonical `Id<User>`. One user has at most
//! one emoji and one vote per target, each LWW on its own key, and counts are
//! convergent.
//!
//! **Physical layout.** A single `reactions` root `LoroMap`, keyed by the
//! composite `"{target_id}/{user_id}"` for an emoji and `"{target_id}/{user_id}/vote"`
//! for a vote. Each holds `Binary(postcard(Reaction))`:
//!
//! ```text
//! reactions (LoroMap) +-- "{target_id}/{user_id}"      : an emoji
//!                     +-- "{target_id}/{user_id}/vote" : a vote
//! ```
//!
//! This is a flat map, not a sub-`LoroMap` per target, on purpose: a per-target
//! nested container would be **created lazily on first reaction**. Two peers
//! reacting on the same fresh target would concurrently create two rival
//! containers. Loro's map register would keep only one, silently dropping the
//! loser's reactions. The root `reactions` map, by contrast, is a deterministic
//! root container that always exists, so concurrent inserts under distinct
//! composite keys all survive (verified). `Id<Element>`s are hex + `_` and
//! `Id<User>`s are hyphenated UUIDs, so neither contains `/`. The composite key is
//! unambiguous, and `target` is recovered by splitting on the first `/`.
//!
//! Keyed by `Id<User>`, never `PeerID`: a reaction is a per-user decision that must
//! survive reload and multi-device use. The count (count per emoji, vote totals)
//! is **derived on read** ([`reaction_counts`](ToileState::reaction_counts)), never
//! stored, so it can never drift from the entry set. A reaction on a
//! concurrently-deleted target is skipped at derivation, never destroyed
//! (data-never-destroyed).

use ambre_core::Count;
use ambre_core::hash::HashSet;
use std::collections::BTreeMap;

use loro::LoroValue;

use crate::ToileError;
use crate::logic::command::{Reaction, ReactionCounts, ReactionKind, ToileEvent, ToileOutcome};
use crate::message::{OwnReactions, Reactions, VoteWeight, Voted};
use ambre_core::id::{Element, Id};
use ambre_core::{Authored, Instant};

use super::ToileState;
use super::names::{ReactionKey, Root};
use ambre_core::crdt::CrdtName as _;

/// Encode a value for storage under a reactions key. A failure is a refusal
/// the user has to see (`TOILE-FEAT-064`). It becomes a typed error, not a
/// line in the log under an outcome that reads like success. The function is
/// generic so the failing arm has an input: no `Reaction` makes `postcard`
/// refuse, and the mapping is what the test holds.
fn encode<T: serde::Serialize>(value: &T) -> Result<Vec<u8>, ToileError> {
    postcard::to_allocvec(value).map_err(|e| {
        tracing::warn!("Toile: a reaction did not encode: {e}");
        ToileError::WriteFailed
    })
}

/// Fold one decoded reaction into a per-target accumulator: emoji counts (a
/// `BTreeMap` for stable, sorted rendering order) and the running vote total /
/// count. Shared by the single-target [`ToileState::reaction_counts`] and the
/// whole-viewport [`ToileState::reaction_counts_by_target`] so both derive identically.
fn accumulate(
    kind: ReactionKind,
    emoji: &mut BTreeMap<ambre_bus::Emoji, Count<Reactions>>,
    counts: &mut ReactionCounts,
) {
    match kind {
        ReactionKind::Emoji(e) => {
            let count = emoji.entry(e).or_default();
            *count = count.incremented();
        }
        ReactionKind::Vote(w) => {
            counts.vote_total = counts.vote_total.plus(w);
            counts.vote_count = counts.vote_count.incremented();
        }
    }
}

/// What the entry under `key` counts as, or `None` when it counts for nobody.
/// It binds to the user the key names: its last write resolves to that user
/// (`TOILE-FEAT-116`, `AUTHOR-039`). An entry another member wrote under the
/// key of someone else counts for nobody. Nor does an entry whose kind is not
/// the one its key is for.
fn counted(
    binder: &ambre_crdt::authored::Binder<'_>,
    map: &loro::LoroMap,
    key: &str,
    value: &LoroValue,
) -> Option<ReactionKind> {
    let LoroValue::Binary(bytes) = value else {
        return None;
    };
    let Reaction { kind, .. } = postcard::from_bytes(bytes).ok()?;
    let user = ReactionKey::user_of(key)?;
    (ReactionKey::holds(key, &kind) && binder.writer(map, key) == Some(user)).then_some(kind)
}

impl ToileState {
    /// Place `kind` for the local user on each of `targets` that lacks it.
    /// When each holds it, take it back from all of them (`TOILE-FEAT-133`).
    /// Keyed by the canonical `Id<User>`, so another emoji is LWW on this
    /// user's own key. A target the board no longer holds refuses the whole
    /// command, and nothing is written. The targets share one `doc.commit()`,
    /// which the undo history excludes, as it excludes a comment
    /// (`TOILE-FEAT-023`).
    pub(super) fn toggle_reaction(
        &mut self,
        targets: &[Id<Element>],
        kind: ReactionKind,
    ) -> ToileOutcome {
        // Without an authenticated identity there is no key to write the per-user
        // entry under. The UI cannot reach this pre-`SessionReady`; guard anyway.
        let Some(user_id) = self.my_user_id else {
            return ToileOutcome::display_only(Vec::new());
        };
        // The caller MUST name a target the board still holds (`TOILE-FEAT-060`).
        if let Some(gone) = targets.iter().find(|t| self.element_map(t).is_none()) {
            return self.err_no_element(gone);
        }
        let lacking: Vec<&Id<Element>> = targets
            .iter()
            .filter(|target| self.my_entry(target, &kind).as_ref() != Some(&kind))
            .collect();
        let map = self.doc.get_map(Root::Reactions.as_str());
        let mut touched = Vec::new();
        if lacking.is_empty() {
            for target in targets {
                let _ = map.delete(ReactionKey::of(target, &user_id, &kind).as_str());
                touched.push(ToileEvent::ReactionsUpdated(target.clone()));
            }
        } else {
            let entry = |ts| {
                encode(&Reaction {
                    kind: kind.clone(),
                    ts: Instant::<Authored>::new(ts),
                })
            };
            let (bytes, other) = match entry(0).and_then(|bytes| Ok((bytes, entry(1)?))) {
                Ok(entries) => entries,
                Err(e) => return ToileOutcome::display_only(vec![ToileEvent::Error(e)]),
            };
            for target in lacking {
                let key = ReactionKey::of(target, &user_id, &kind);
                // Another member may have written these same bytes under this
                // key. Loro keeps the writer of a value that does not change,
                // here and on a peer, so the entry must differ from theirs.
                let stored = map.get(key.as_str()).and_then(|v| v.into_value().ok());
                let taken = matches!(&stored, Some(LoroValue::Binary(b)) if b.as_slice() == bytes.as_slice());
                let _ = map.insert(key.as_str(), if taken { &other } else { &bytes }.clone());
                touched.push(ToileEvent::ReactionsUpdated(target.clone()));
            }
        }
        if touched.is_empty() {
            return ToileOutcome::display_only(Vec::new());
        }
        // A teammate reads a reaction at once, so no undo withdraws it. The
        // commit carries the origin the history excludes, as a comment's
        // does (`TOILE-FEAT-023`).
        self.doc
            .set_next_commit_origin(ambre_core::crdt::CommitOrigin::Comment.as_str());
        self.doc.commit();
        self.emit_with_update(touched)
    }

    /// The read-time reaction count of `target`, aggregated from the
    /// per-user entries. A deleted target (no element map) yields an empty count:
    /// its orphan entries are skipped at derivation, never rendered, never
    /// destroyed. Scans the shared `reactions` map for the target's prefix.
    pub fn reaction_counts(&self, target: &Id<Element>) -> ReactionCounts {
        // Skip a deleted / never-created target ("reactions on a deleted
        // target"): its entries may still exist but are not rendered.
        if self.element_map(target).is_none() {
            return ReactionCounts::default();
        }
        let mut emoji: BTreeMap<ambre_bus::Emoji, Count<Reactions>> = BTreeMap::new();
        let mut counts = ReactionCounts::default();
        let map = self.doc.get_map(Root::Reactions.as_str());
        let binder = self.binder();
        if let LoroValue::Map(entries) = map.get_deep_value() {
            for (k, value) in entries.iter() {
                if ReactionKey::names_target(k, target)
                    && let Some(kind) = counted(&binder, &map, k, value)
                {
                    self.mark_own(k, &kind, &mut counts);
                    accumulate(kind, &mut emoji, &mut counts);
                }
            }
        }
        counts.emoji = emoji.into_iter().collect();
        counts
    }

    /// Derive the reaction counts of every `visible`, still-existing target in
    /// one scan of the `reactions` map, for the display viewport. Keyed only by
    /// targets that carry at least one reaction. A target absent from `visible`
    /// (culled or deleted) is skipped, so its orphan entries never render. This
    /// is O(reactions), not O(elements x reactions). The whole map is walked
    /// once, each entry routed to its target by splitting the composite key on
    /// the first `/`.
    pub(super) fn reaction_counts_by_target(
        &self,
        visible: &HashSet<Id<Element>>,
    ) -> BTreeMap<Id<Element>, ReactionCounts> {
        let mut emoji: BTreeMap<Id<Element>, BTreeMap<ambre_bus::Emoji, Count<Reactions>>> =
            BTreeMap::new();
        let mut by_target: BTreeMap<Id<Element>, ReactionCounts> = BTreeMap::new();
        let map = self.doc.get_map(Root::Reactions.as_str());
        let binder = self.binder();
        if let LoroValue::Map(entries) = map.get_deep_value() {
            for (k, value) in entries.iter() {
                let Some(target) = ReactionKey::target_of(k) else {
                    continue;
                };
                if !visible.contains(&target) {
                    continue;
                }
                let Some(kind) = counted(&binder, &map, k, value) else {
                    continue;
                };
                let emoji = emoji.entry(target.clone()).or_default();
                let counts = by_target.entry(target).or_default();
                self.mark_own(k, &kind, counts);
                accumulate(kind, emoji, counts);
            }
        }
        // Flush the per-target sorted emoji maps into their count vectors.
        for (target, e) in emoji {
            if let Some(counts) = by_target.get_mut(&target) {
                counts.emoji = e.into_iter().collect();
            }
        }
        by_target
    }

    /// Say in `counts` that the vote under `key` is the one of the local user.
    fn mark_own(&self, key: &str, kind: &ReactionKind, counts: &mut ReactionCounts) {
        if matches!(kind, ReactionKind::Vote(_)) && ReactionKey::user_of(key) == self.my_user_id {
            counts.own_vote = Voted::Yes;
        }
    }

    /// What the local user has on every one of `targets` (`TOILE-UI-563`).
    pub(super) fn own_reactions(&self, targets: &[Id<Element>]) -> OwnReactions {
        let any = ReactionKind::Emoji(ambre_bus::Emoji::from_static(""));
        let mut held = targets.iter().map(|t| match self.my_entry(t, &any)? {
            ReactionKind::Emoji(emoji) => Some(emoji),
            ReactionKind::Vote(_) => None,
        });
        let first = held.next().flatten();
        let vote = ReactionKind::Vote(VoteWeight::ONE);
        let mut votes = targets.iter().map(|t| self.my_entry(t, &vote));
        let voted = !targets.is_empty() && votes.all(|held| held.as_ref() == Some(&vote));
        OwnReactions {
            vote: <Voted as ambre_core::Flag>::from_bool(voted),
            emoji: first.filter(|first| held.all(|emoji| emoji.as_ref() == Some(first))),
        }
    }

    /// What the local user has on `target` under the key of `kind`, if any:
    /// their emoji for an emoji, their vote for a vote.
    fn my_entry(&self, target: &Id<Element>, kind: &ReactionKind) -> Option<ReactionKind> {
        let key = ReactionKey::of(target, &self.my_user_id?, kind);
        let map = self.doc.get_map(Root::Reactions.as_str());
        let value = map.get(key.as_str())?.into_value().ok()?;
        counted(&self.binder(), &map, key.as_str(), &value)
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "reactions_tests.rs"]
mod tests;
