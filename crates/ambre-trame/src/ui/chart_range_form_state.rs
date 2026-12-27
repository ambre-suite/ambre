//! The cells a chart reads, as the user types them
//! (`features/ambre-spec-trame-sheet-charts.md` section 4).

use ambre_core::id::{Floating, Id};

use super::data_forms::a1;
use super::typed_range::typed_range;
use crate::message::CellRect;

ambre_core::define_flag! {
    /// Whether the text of the field names no cells.
    pub enum Refused {
        No,
        Yes,
    }
}

/// The field, and the cells the document last said.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    heard: Option<(Id<Floating>, Option<CellRect>)>,
    text: String,
    refused: Refused,
}

/// What happened to the field.
#[derive(Clone, Debug)]
pub enum Msg {
    /// The document says what the chart reads, `None` once its cells are gone.
    Listed(Id<Floating>, Option<CellRect>),
    Typed(String),
    /// The user left the field, or pressed Enter in it.
    Left,
}

impl State {
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    #[must_use]
    pub const fn refused(&self) -> Refused {
        self.refused
    }

    /// Apply `msg`. The cells to read from now on, if they changed.
    pub fn update(&mut self, msg: Msg) -> Option<CellRect> {
        match msg {
            Msg::Listed(chart, range) => {
                let heard = Some((chart, range));
                if self.heard != heard {
                    self.text = range.map(a1).unwrap_or_default();
                    self.refused = Refused::No;
                    self.heard = heard;
                }
                None
            }
            Msg::Typed(text) => {
                self.text = text;
                None
            }
            Msg::Left => {
                let held = self.heard.as_ref().and_then(|(_, range)| *range);
                let Some(range) = typed_range(&self.text) else {
                    self.refused = Refused::Yes;
                    return None;
                };
                self.refused = Refused::No;
                (held != Some(range)).then_some(range)
            }
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
#[path = "chart_range_form_state_tests.rs"]
mod tests;
