//! The Layout section of the panel (`TOILE-UI-575`): the frame it edits, the
//! choices of each row, and which one the frame holds.

use ambre_core::id::{Element, Id};
use ambre_core::{Flag as _, Properties, StaticKey};

use super::panel;
use crate::message::{
    Align, AutoLayout, CrossAlign, Direction, DisplayElement, ElementKind, LayoutEdit, LockState,
    Sizing,
};

/// One selected frame, and the rule it lays its content out by.
#[derive(Debug, Clone, PartialEq)]
pub struct FrameLayout {
    /// The frame.
    pub id: Id<Element>,
    /// Its rule, `None` while each element keeps its own place.
    pub rule: Option<AutoLayout>,
}

ambre_core::define_flag! {
    /// Whether a rule reads the alignment along its direction.
    pub enum Slack {
        /// The size of the frame or of its members leaves no room to share.
        None,
        Shared,
    }
}

impl FrameLayout {
    /// The one selected frame of `selection`, when no lock holds it.
    #[must_use]
    pub fn of(selection: &[Id<Element>], selected: &[DisplayElement]) -> Option<Self> {
        let [only] = selection else {
            return None;
        };
        let frame = selected.iter().find(|e| {
            e.id == *only && e.kind == ElementKind::Frame && e.locked == LockState::Unlocked
        })?;
        Some(Self {
            id: frame.id.clone(),
            rule: frame.laid.as_deref().map(|laid| laid.rule),
        })
    }

    /// Whether the frame holds what `edit` would write.
    #[must_use]
    pub fn holds(&self, edit: LayoutEdit) -> bool {
        edit.over(self.rule) == self.rule
    }

    /// Whether the alignment along the direction changes anything. A `Wrap`
    /// that fits its content keeps its width, so its rows have room to share.
    #[must_use]
    pub fn slack(&self) -> Slack {
        Slack::from_bool(self.rule.is_some_and(|rule| match rule.sizing {
            Sizing::Fixed => true,
            Sizing::Hug => rule.direction == Direction::Wrap,
            Sizing::Fill => false,
        }))
    }
}

/// What each seat of the row of `id` writes, in order.
#[must_use]
pub fn seats(id: StaticKey<Properties>) -> &'static [LayoutEdit] {
    match id {
        panel::LAYOUT => &[
            LayoutEdit::Direction(None),
            LayoutEdit::Direction(Some(Direction::Horizontal)),
            LayoutEdit::Direction(Some(Direction::Vertical)),
            LayoutEdit::Direction(Some(Direction::Wrap)),
        ],
        panel::LAYOUT_SIZE => &[
            LayoutEdit::Sizing(Sizing::Fixed),
            LayoutEdit::Sizing(Sizing::Hug),
            LayoutEdit::Sizing(Sizing::Fill),
        ],
        panel::LAYOUT_ALONG => &[
            LayoutEdit::Align(Align::Start),
            LayoutEdit::Align(Align::Center),
            LayoutEdit::Align(Align::End),
            LayoutEdit::Align(Align::SpaceBetween),
        ],
        panel::LAYOUT_ACROSS => &[
            LayoutEdit::Cross(CrossAlign::Start),
            LayoutEdit::Cross(CrossAlign::Center),
            LayoutEdit::Cross(CrossAlign::End),
        ],
        _ => &[],
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "layout_tests.rs"]
mod tests;
