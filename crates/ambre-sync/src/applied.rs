//! The clocks are kept per author, per log head and per snapshot fold
//! (`SYNC-300`, `SYNC-301`, `SYNC-316`).

use super::*;

/// The most distinct log heads one author's applied deltas are kept under.
/// Past it, the heads merge into the empty head, which no readmission
/// passes: the bound fails closed (`SYNC-301`).
pub(super) const APPLIED_HEADS_PER_AUTHOR: Count<AppliedHeads> = Count::new(64);

/// The distinct log heads kept for one author's applied deltas.
pub(super) enum AppliedHeads {}

impl ambre_core::NarrowCount for AppliedHeads {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("AppliedHeads");
}

/// What a document applied of each author's deltas (`SYNC-300`,
/// `SYNC-301`).
#[derive(Clone, Debug, Default)]
pub(crate) struct Applied {
    /// The highest clock of each author's deltas, alone or folded in a
    /// snapshot. A revoke caps its member at the clock held here.
    pub(crate) clocks: HashMap<FixedBytes<PublicKey>, Seq<DeltaAuthor>>,
    /// The highest clock of each author's deltas under each log head they
    /// signed, for the deltas that reached the document alone. A snapshot
    /// names no head, so it adds nothing here.
    pub(super) heads:
        HashMap<FixedBytes<PublicKey>, Vec<(ambre_protocol::LogHead, Seq<DeltaAuthor>)>>,
    /// The highest clock of each author's deltas folded in a snapshot. No
    /// head proves when they were signed, so a cap a later grant lifted
    /// still reads them (`SYNC-316`).
    folded: HashMap<FixedBytes<PublicKey>, Seq<DeltaAuthor>>,
}

impl Applied {
    /// Notes a delta `author` signed at `clock`, alone or folded.
    fn note(&mut self, author: &FixedBytes<PublicKey>, clock: Seq<DeltaAuthor>) {
        self.clocks
            .entry(*author)
            .and_modify(|held| *held = (*held).max(clock))
            .or_insert(clock);
    }

    /// Notes a delta `author` signed at `clock`, folded in a snapshot.
    pub(super) fn note_folded(&mut self, author: &FixedBytes<PublicKey>, clock: Seq<DeltaAuthor>) {
        self.note(author, clock);
        self.folded
            .entry(*author)
            .and_modify(|held| *held = (*held).max(clock))
            .or_insert(clock);
    }

    /// Notes a delta `author` signed at `clock` under `head`, which reached
    /// the document alone.
    pub(super) fn note_signed(
        &mut self,
        author: &FixedBytes<PublicKey>,
        head: ambre_protocol::LogHead,
        clock: Seq<DeltaAuthor>,
    ) {
        self.note(author, clock);
        let heads = self.heads.entry(*author).or_default();
        if let Some(held) = heads.iter_mut().find(|(h, _)| *h == head) {
            held.1 = held.1.max(clock);
            return;
        }
        if Count::<AppliedHeads>::of(heads.len()) < APPLIED_HEADS_PER_AUTHOR {
            heads.push((head, clock));
            return;
        }
        // Past the bound, the clock counts under the empty head, which no
        // readmission passes.
        let empty = ambre_protocol::LogHead::EMPTY;
        match heads.iter_mut().find(|(h, _)| *h == empty) {
            Some(held) => held.1 = held.1.max(clock),
            None => {
                if let Some(slot) = heads.last_mut() {
                    *slot = (empty, slot.1.max(clock));
                }
            }
        }
    }

    /// Takes in what `other` applied: a reopen resumes from a local copy
    /// that folds it.
    pub(super) fn merge(&mut self, other: Self) {
        for (author, clock) in other.clocks {
            self.note(&author, clock);
        }
        for (author, clock) in other.folded {
            self.note_folded(&author, clock);
        }
        for (author, heads) in other.heads {
            for (head, clock) in heads {
                self.note_signed(&author, head, clock);
            }
        }
    }

    /// Whether nothing was applied.
    pub(crate) fn is_empty(&self) -> bool {
        self.clocks.is_empty()
    }

    /// Whether a delta applied lies past a cap `writers` sets. A cap a
    /// later grant lifted counts for a delta signed under a head before that
    /// grant, and for a clock a snapshot folded.
    pub(super) fn past_cap(&self, writers: &membership_log::Writers) -> bool {
        let capped = self
            .clocks
            .iter()
            .any(|(author, clock)| writers.cap(author).is_some_and(|cap| *clock > cap));
        let excluded = self.heads.iter().any(|(author, heads)| {
            heads
                .iter()
                .any(|(head, clock)| !writers.readmits(author, *clock, *head))
        });
        let folded = self
            .folded
            .iter()
            .any(|(author, clock)| writers.folds_past_cap_of(author, *clock));
        capped || excluded || folded
    }
}
