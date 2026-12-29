//! TrameView: the functions offered to the name being typed, and the keys that
//! take one (`trame-cell-editing`).

use super::*;
use ambre_commands::{Key, ModifierKeys};
use ambre_core::StepDirection;
use ambre_core::index::{Delta, Len, Pos};
use ambre_core::text_offset::Byte;
use ambre_draw::Consumed;

use crate::ui::completion::{FormulaHelp, Offer, call_at, offer_at, offers_at, taking, typed_name};

/// What the user did in the list of one name. Another name forgets it.
#[derive(Clone, Debug)]
pub(crate) struct Offering {
    /// Where the name starts in the formula.
    start: Pos<Byte>,
    name: String,
    /// The place of the function `Tab` takes.
    chosen: Pos<Offer>,
    list: OfferList,
}

ambre_core::define_flag! {
    /// Whether the list of a name shows.
    enum OfferList {
        /// `Escape` closed it.
        Closed,
        /// It shows.
        Open,
    }
}

impl TrameView {
    /// What helps with the open formula where its caret stands.
    pub(crate) fn formula_help(&self) -> FormulaHelp {
        let Some((text, held)) = self.held_text().filter(|(_, held)| held.is_empty()) else {
            return FormulaHelp::Nothing;
        };
        let caret = held.start;
        // A reference just picked is no name.
        if self.pick.is_none()
            && let Some(offers) = offers_at(&text, caret)
        {
            let kept = self.offering.as_ref().filter(|kept| {
                typed_name(&text, caret).is_some_and(|name| {
                    name.start == kept.start
                        && text.get(name.to_usize_range()) == Some(kept.name.as_str())
                })
            });
            return match kept {
                Some(kept) if kept.list == OfferList::Closed => FormulaHelp::Dismissed,
                kept => FormulaHelp::Offers {
                    offers,
                    chosen: kept.map_or(Pos::ZERO, |kept| kept.chosen),
                },
            };
        }
        match call_at(&text, caret) {
            Some((function, argument)) => FormulaHelp::Call { function, argument },
            None => FormulaHelp::Nothing,
        }
    }

    /// Serve a key for the open list, or `None` when it is the editor's. `Tab`
    /// takes a function, and `Enter` stays the end of the formula
    /// (`TRAME-UI-372`).
    pub(super) fn handle_offers(&mut self, ev: &InputEvent) -> Option<Consumed> {
        let InputEvent::Key { key, mods } = ev else {
            return None;
        };
        let served = match key {
            Key::Tab | Key::Escape | Key::ArrowUp | Key::ArrowDown => *mods == ModifierKeys::NONE,
            _ => false,
        };
        if !served {
            return None;
        }
        let FormulaHelp::Offers { chosen, .. } = self.formula_help() else {
            return None;
        };
        match key {
            Key::Tab => self.take_offer(chosen),
            Key::Escape => self.dismiss_offers(),
            Key::ArrowUp => self.step_offer(StepDirection::Backward),
            _ => self.step_offer(StepDirection::Forward),
        }
        Some(Consumed::Yes)
    }

    /// Choose the function before or after the chosen one, around the ends.
    pub(crate) fn step_offer(&mut self, step: StepDirection) {
        let FormulaHelp::Offers { offers, chosen } = self.formula_help() else {
            return;
        };
        let count = Len::of(offers.iter().flatten().count());
        self.keep_offering(
            chosen.wrapped(Delta::step(step), count).unwrap_or(chosen),
            OfferList::Open,
        );
    }

    /// Close the list of the name being typed.
    pub(crate) fn dismiss_offers(&mut self) {
        self.keep_offering(Pos::ZERO, OfferList::Closed);
    }

    /// Remember what the user did in the list of the name being typed.
    fn keep_offering(&mut self, chosen: Pos<Offer>, list: OfferList) {
        self.offering = self.held_text().and_then(|(text, held)| {
            let name = typed_name(&text, held.start)?;
            Some(Offering {
                start: name.start,
                name: text.get(name.to_usize_range())?.to_owned(),
                chosen,
                list,
            })
        });
        self.edit_dirty = true;
    }

    /// Write the function at `place` of the list over the name being typed.
    pub(crate) fn take_offer(&mut self, place: Pos<Offer>) {
        let FormulaHelp::Offers { offers, .. } = self.formula_help() else {
            return;
        };
        let Some(function) = offer_at(&offers, place) else {
            return;
        };
        let Some((text, held)) = self.held_text() else {
            return;
        };
        let Some((name, text)) = taking(&text, held.start, function) else {
            return;
        };
        if let Some(editor) = self.editor.as_mut() {
            editor.push(ambre_canvas::EditIntent::Replace {
                start: name.start,
                end: name.end,
                text,
            });
        }
        self.offering = None;
        self.reset_blink();
    }
}
