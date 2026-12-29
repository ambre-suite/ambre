//! The marks pressed with no text selected, which the next letters take
//! (`features/ambre-spec-prose-inline-styles.md section 3`).

use super::mark::MarkRoot;
use super::toolbar::{ActiveMarks, MarkAction, TriState};

/// One action for each mark pressed at a caret. A mark not pressed follows the
/// text before the caret.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HeldMarks([Option<MarkAction>; Self::ROOTS.len()]);

impl HeldMarks {
    /// The marks a press holds, in the order of the format bar.
    pub const ROOTS: [MarkRoot; 7] = [
        MarkRoot::Bold,
        MarkRoot::Italic,
        MarkRoot::Underline,
        MarkRoot::Strike,
        MarkRoot::Code,
        MarkRoot::Superscript,
        MarkRoot::Subscript,
    ];

    /// Hold `action` for `root`, or nothing for it with `None`. A root no
    /// press holds changes nothing.
    #[must_use]
    pub fn with(mut self, root: MarkRoot, action: Option<MarkAction>) -> Self {
        for (held, slot) in Self::ROOTS.iter().zip(&mut self.0) {
            if *held == root {
                *slot = action;
            }
        }
        self
    }

    /// The action held for `root`.
    #[must_use]
    pub fn of(self, root: MarkRoot) -> Option<MarkAction> {
        self.iter()
            .find_map(|(held, action)| (held == root).then_some(action))
    }

    /// Each mark held, with its action.
    pub fn iter(self) -> impl Iterator<Item = (MarkRoot, MarkAction)> {
        let slots = Self::ROOTS.into_iter().zip(self.0);
        slots.filter_map(|(root, action)| Some((root, action?)))
    }

    /// Whether no mark is held.
    #[must_use]
    pub fn is_empty(self) -> bool {
        self == Self::default()
    }

    /// `marks` as the next letter would carry them.
    #[must_use]
    pub fn over(self, mut marks: ActiveMarks) -> ActiveMarks {
        for (root, action) in self.iter() {
            let state = match action {
                MarkAction::Apply => TriState::On,
                MarkAction::Remove => TriState::Off,
            };
            let slot = match root {
                MarkRoot::Bold => &mut marks.bold,
                MarkRoot::Italic => &mut marks.italic,
                MarkRoot::Underline => &mut marks.underline,
                MarkRoot::Strike => &mut marks.strikethrough,
                MarkRoot::Code => &mut marks.code,
                MarkRoot::Superscript => &mut marks.superscript,
                MarkRoot::Subscript => &mut marks.subscript,
                _ => continue,
            };
            *slot = state;
        }
        marks
    }
}
