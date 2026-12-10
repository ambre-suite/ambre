//! The undo history of a draft: its steps, and when the next paint records
//! an edit.
use ambre_core::HistoryStep;

/// Which way a step of the history moved the draft.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Change {
    Grow,
    Shrink,
}

/// The history of one draft: the texts an undo goes back to, and those a redo
/// goes forward to. A step gathers the edits of one way. A caret move, a line
/// break, a paste or a space seals it, so one undo takes back a word.
#[derive(Default)]
pub(super) struct History {
    pub(super) undo: Vec<String>,
    pub(super) redo: Vec<String>,
    /// The draft as the last paint left it.
    pub(super) last: String,
    /// The way of the step still open, `None` once sealed.
    pub(super) open: Option<Change>,
    /// What the next paint does with the step once it records the edit.
    pub(super) seal_after: SealAfter,
    /// Whether an edit waits for the next paint.
    pub(super) pending: Pending,
    /// The steps asked since the last paint.
    pub(super) asked: Vec<HistoryStep>,
}

ambre_core::define_flag! {
    /// Whether an edit of a draft waits for the next paint to record it.
    pub(super) enum Pending {
        /// Every edit is recorded.
        Idle,
        /// An edit waits for the next paint.
        Waiting,
    }

    /// What the next paint does with the open step of a history once it
    /// records the edit.
    pub(super) enum SealAfter {
        /// The step stays open, and the next edit of its way joins it.
        Keep,
        /// The step closes, and the next edit starts one of its own.
        Seal,
    }
}

impl History {
    /// An edit landed, which the next paint records.
    pub(super) fn edit(&mut self) {
        self.pending = Pending::Waiting;
    }

    /// The next edit starts a step of its own. An edit not yet painted still
    /// joins the step it lands in, and closes it.
    pub(super) fn seal(&mut self) {
        match self.pending {
            Pending::Waiting => self.seal_after = SealAfter::Seal,
            Pending::Idle => self.open = None,
        }
    }

    /// The edit about to land is a step of its own: a paste, a cut, a line
    /// break.
    pub(super) fn apart(&mut self) {
        self.open = None;
        self.seal_after = SealAfter::Seal;
        self.pending = Pending::Waiting;
    }

    /// The draft reads `text` after a paint. A change opens a step, or joins
    /// the open one when it goes the same way. Any change drops the redo.
    pub(super) fn record(&mut self, text: &str) {
        if text != self.last {
            let change = if text.len() > self.last.len() {
                Change::Grow
            } else {
                Change::Shrink
            };
            let before = std::mem::replace(&mut self.last, text.to_owned());
            if self.open != Some(change) {
                self.undo.push(before);
            }
            self.redo.clear();
            self.open = Some(change);
        }
        if std::mem::take(&mut self.seal_after) == SealAfter::Seal {
            self.open = None;
        }
        self.pending = Pending::Idle;
    }

    /// Walk one step back, or forward for a redo, and answer the text the
    /// draft takes. `None` with nothing to walk.
    pub(super) fn step(&mut self, step: HistoryStep) -> Option<String> {
        let (from, to) = match step {
            HistoryStep::Redo => (&mut self.redo, &mut self.undo),
            HistoryStep::Undo => (&mut self.undo, &mut self.redo),
        };
        let text = from.pop()?;
        to.push(std::mem::replace(&mut self.last, text.clone()));
        self.open = None;
        Some(text)
    }
}
