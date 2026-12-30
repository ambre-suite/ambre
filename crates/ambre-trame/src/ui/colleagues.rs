//! The cells of the collaborators, and the name that stands over each one for
//! a moment (`TRAME-UI-414`).

use ambre_core::{FracMs, Instant, PageLoad, TimeSpan};

use crate::message::RemoteCursor;

/// How long the name stands over the cell after a move. A sheet of ten
/// collaborators would hide its cells under names, so the frame alone stays, as
/// the owner ruled on 2026-12-28.
const NAME_STANDS: TimeSpan<FracMs> = TimeSpan::<FracMs>::new(3_000.0);

ambre_core::define_flag! {
    /// Whether the name of a collaborator stands over their cell.
    pub(crate) enum NameShown {
        /// The frame alone.
        Gone,
        /// The frame and the name.
        Standing,
    }
}

/// One collaborator on the sheet.
#[derive(Clone, Debug)]
pub(crate) struct Colleague {
    pub(crate) cursor: RemoteCursor,
    pub(crate) name: NameShown,
    moved: Instant<PageLoad>,
}

/// The collaborators on the sheet the grid shows.
#[derive(Clone, Debug, Default)]
pub struct Colleagues(Vec<Colleague>);

impl Colleagues {
    /// Take the whole live set (`PRESENCE-009`). One who left is absent from
    /// it. The name stands again for one who moved since the last set.
    pub(crate) fn adopt(&mut self, cursors: Vec<RemoteCursor>, now: Instant<PageLoad>) {
        let held = std::mem::take(&mut self.0);
        self.0 = cursors
            .into_iter()
            .map(|cursor| {
                let still = held.iter().find(|one| {
                    one.cursor.user_id == cursor.user_id && one.cursor.step == cursor.step
                });
                let (name, moved) =
                    still.map_or((NameShown::Standing, now), |one| (one.name, one.moved));
                Colleague {
                    cursor,
                    name,
                    moved,
                }
            })
            .collect();
    }

    /// Take down the names that stood their time. `true` when one went, so the
    /// overlay draws once more.
    pub(crate) fn names_ended(&mut self, now: Instant<PageLoad>) -> bool {
        let mut ended = false;
        for one in &mut self.0 {
            if one.name == NameShown::Standing && now - one.moved >= NAME_STANDS {
                one.name = NameShown::Gone;
                ended = true;
            }
        }
        ended
    }

    /// Each collaborator, in one order on every frame.
    pub(crate) fn iter(&self) -> impl Iterator<Item = &Colleague> {
        self.0.iter()
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "colleagues_tests.rs"]
mod tests;
