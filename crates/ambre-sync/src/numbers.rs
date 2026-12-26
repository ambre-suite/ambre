//! Which numbers of the relay reached an open document, and which one is
//! missing (`ambre-spec-delta-order.md` section 3).
//!
//! The relay numbers every delta of a document in one order. A delta reaches
//! this client whole and signed, so nothing is missing below it as long as no
//! number is. A number the relay spent on a delta it could not store never
//! comes. So a hole counts until the relay answers the request it raises.

use std::collections::BTreeSet;

use ambre_core::{Count, Relay, Seq};

use crate::document::APPLIED_WINDOW;

/// The numbers one open document received past the horizon it started from.
#[derive(Debug, Default)]
pub(crate) struct Numbers {
    /// No number at or below this one is missing.
    through: Seq<Relay>,
    /// The numbers received past the first missing one. Bounded by
    /// [`APPLIED_WINDOW`]: past it, the answer of the relay settles the rest.
    beyond: BTreeSet<Seq<Relay>>,
    /// Where `through` stood when the missing history was last asked for.
    asked: Option<Seq<Relay>>,
}

impl Numbers {
    /// A document that holds every delta up to `horizon`, the last number the
    /// snapshot it starts from covers.
    pub(crate) fn starting_at(horizon: Seq<Relay>) -> Self {
        Self {
            through: horizon,
            ..Self::default()
        }
    }

    /// The last number with none missing at or below it. A request for the
    /// missing history starts after it.
    pub(crate) fn through(&self) -> Seq<Relay> {
        self.through
    }

    /// Notes that the delta numbered `seq` arrived.
    pub(crate) fn arrive(&mut self, seq: Seq<Relay>) {
        if seq > self.through && Count::of(self.beyond.len()) < APPLIED_WINDOW {
            self.beyond.insert(seq);
            self.advance();
        }
    }

    /// Notes a page of the replay that ends at `last`, or an empty one. The
    /// relay names there every delta it holds from the cursor on. So a number
    /// the page skips is one it holds no delta for.
    pub(crate) fn answered(&mut self, last: Option<Seq<Relay>>) {
        let last = last.or_else(|| self.beyond.last().copied());
        self.through = last.map_or(self.through, |last| last.max(self.through));
        self.beyond = self.beyond.split_off(&self.through.next());
        self.advance();
    }

    /// The cursor to ask the missing history from, once per hole
    /// (`SYNC-031`). `None` when this hole was asked for already.
    pub(crate) fn ask(&mut self) -> Option<Seq<Relay>> {
        (self.asked.replace(self.through) != Some(self.through)).then_some(self.through)
    }

    /// Moves `through` past each number received right after it.
    fn advance(&mut self) {
        while self.beyond.remove(&self.through.next()) {
            self.through = self.through.next();
        }
    }
}

/// The unit tests of the numbers.
#[cfg(test)]
mod tests {
    use super::*;

    fn at(n: u64) -> Seq<Relay> {
        Seq::<Relay>::new(n)
    }

    /// A number that arrives late closes its hole, and the ones received past
    /// it count from then on. A number at or below the start moves nothing.
    #[test]
    fn a_late_number_closes_its_hole() {
        let mut numbers = Numbers::starting_at(at(4));
        numbers.arrive(at(3));
        numbers.arrive(at(6));
        numbers.arrive(at(7));
        assert_eq!(numbers.through(), at(4));
        numbers.arrive(at(5));
        assert_eq!(numbers.through(), at(7));
        numbers.arrive(at(8));
        assert_eq!(numbers.through(), at(8));
    }

    /// The answer of the relay settles each number it skips, and none past
    /// its end. An empty answer settles every hole.
    #[test]
    fn the_answer_of_the_relay_settles_the_holes_it_reaches() {
        let mut numbers = Numbers::default();
        for seq in [2, 3, 6] {
            numbers.arrive(at(seq));
        }
        numbers.answered(Some(at(2)));
        assert_eq!(numbers.through(), at(3), "3 follows the answer");
        numbers.answered(Some(at(1)));
        assert_eq!(
            numbers.through(),
            at(3),
            "an older answer moves nothing back"
        );
        numbers.answered(None);
        assert_eq!(numbers.through(), at(6));
    }

    /// `SYNC-031`: one hole is asked for once, and the next one again.
    #[test]
    fn each_hole_is_asked_for_once() {
        let mut numbers = Numbers::default();
        numbers.arrive(at(1));
        numbers.arrive(at(3));
        assert_eq!((numbers.ask(), numbers.ask()), (Some(at(1)), None));
        numbers.arrive(at(4));
        assert_eq!(numbers.ask(), None, "the same hole");
        numbers.answered(Some(at(4)));
        numbers.arrive(at(6));
        assert_eq!(numbers.ask(), Some(at(4)));
    }

    /// The numbers held past a hole stay within the window.
    #[test]
    fn the_numbers_past_a_hole_are_bounded() {
        let mut numbers = Numbers::default();
        for seq in 0..APPLIED_WINDOW.get() * 2 {
            numbers.arrive(at(u64::from(seq) + 2));
        }
        assert_eq!(Count::of(numbers.beyond.len()), APPLIED_WINDOW);
    }
}
