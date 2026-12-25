//! One change of the look of a text, as a control states it
//! (`TOILE-UI-065`). Over a selected element it sets the style of the element
//! and every letter follows. Over letters in an editor it sets those alone.

use ambre_core::cell::CellVAlign;
use ambre_core::{
    Bounded, FontFamily, FontSize, FontWeight, Rgba, Slant, StepDirection, Strikethrough,
    TextAlign, Underline, Weight,
};

use super::{
    Body, ElementStyle, FontSizeChoice, ListItem, ListKind, ListLevel, ParagraphLook, RunLook,
};

/// One change of the look of a text.
#[derive(Clone, Debug, PartialEq)]
pub enum TextEdit {
    Weight(Weight),
    Slant(Slant),
    Underline(Underline),
    Strike(Strikethrough),
    /// The colour, `None` for the ink of the element.
    Ink(Option<Rgba>),
    /// The size, `None` for the size of the element.
    Size(Option<FontSize>),
    /// The family, `None` for the family of the element.
    Family(Option<FontFamily>),
    /// The alignment of the paragraphs.
    Align(TextAlign),
    /// Where the text stands in the height of its element.
    Place(CellVAlign),
    /// Make the paragraphs items of a list, or plain again.
    List(Option<ListKind>),
    /// Move the items one level in or out.
    Level(StepDirection),
}

impl TextEdit {
    /// Whether the change is of a paragraph rather than of its letters.
    #[must_use]
    pub fn is_of_paragraph(&self) -> bool {
        matches!(self, Self::Align(_) | Self::List(_) | Self::Level(_))
    }

    /// Set the change on a run. A change of the paragraphs or of the element
    /// leaves the run alone.
    pub fn on_run(&self, look: &mut RunLook) {
        match self {
            Self::Weight(weight) => look.weight = Some(*weight),
            Self::Slant(slant) => look.slant = Some(*slant),
            Self::Underline(line) => look.underline = Some(*line),
            Self::Strike(line) => look.strike = Some(*line),
            Self::Ink(ink) => look.ink = *ink,
            Self::Size(size) => look.size = *size,
            Self::Family(family) => look.family.clone_from(family),
            Self::Align(_) | Self::Place(_) | Self::List(_) | Self::Level(_) => {}
        }
    }

    /// Set the change on a paragraph. A list keeps the level of an item it
    /// already holds. A level past the last leaves the item alone. A step out of
    /// the first level takes the paragraph out of the list, as in Prose.
    pub fn on_paragraph(&self, look: &mut ParagraphLook) {
        match self {
            Self::Align(align) => look.align = Some(*align),
            Self::List(kind) => {
                let level = look
                    .list
                    .map_or(Bounded::<ListLevel>::MIN, |item| item.level);
                look.list = kind.map(|kind| ListItem { kind, level });
            }
            Self::Level(step) => {
                if let Some(item) = &mut look.list {
                    let level = item.level.get();
                    let next = match step {
                        StepDirection::Forward => level.checked_add(1),
                        StepDirection::Backward => level.checked_sub(1),
                    };
                    match (next, step) {
                        (None, StepDirection::Backward) => look.list = None,
                        _ => item.level = next.and_then(Bounded::new).unwrap_or(item.level),
                    }
                }
            }
            _ => {}
        }
    }

    /// Set the change on the style of an element. A list and its level belong
    /// to the paragraphs, so the style holds none.
    pub fn on_element(&self, style: &mut ElementStyle) {
        match self {
            // A weight that is not bold and is set to no bold keeps its exact
            // value, such as 500 (`TOILE-UI-174`).
            Self::Weight(weight) => {
                let weight = Bounded::<FontWeight>::of(*weight);
                if weight.is_bold() != style.font.weight.is_bold() {
                    style.font.weight = weight;
                }
            }
            Self::Slant(slant) => style.font.italic = *slant,
            Self::Underline(line) => style.font.underline = *line,
            Self::Strike(line) => style.font.strikethrough = *line,
            Self::Ink(ink) => style.text_color = *ink,
            Self::Size(size) => style.font.size = FontSizeChoice::picked(*size),
            Self::Family(family) => style.font.family.clone_from(family),
            Self::Align(align) => style.align = Some(*align),
            Self::Place(place) => style.place = Some(*place),
            Self::List(_) | Self::Level(_) => {}
        }
    }

    /// Set the change on the body of an element whose style took it. The runs
    /// and the paragraphs that set the field otherwise give it up. A list and
    /// its level are set on each paragraph.
    pub fn on_body(&self, body: &mut Body) {
        let whole = ambre_core::char_len(body.text()).span();
        match self {
            Self::Align(_) => body.realign(whole, |look| look.align = None),
            Self::List(_) | Self::Level(_) => {
                body.realign(whole, |look| self.on_paragraph(look));
                body.drop_unheld();
            }
            Self::Place(_) => {}
            _ => body.restyle(whole, |look| self.clear_run(look)),
        }
    }

    /// Take the field the change sets off a run, which then draws as its
    /// element does.
    fn clear_run(&self, look: &mut RunLook) {
        match self {
            Self::Weight(_) => look.weight = None,
            Self::Slant(_) => look.slant = None,
            Self::Underline(_) => look.underline = None,
            Self::Strike(_) => look.strike = None,
            Self::Ink(_) => look.ink = None,
            Self::Size(_) => look.size = None,
            Self::Family(_) => look.family = None,
            Self::Align(_) | Self::Place(_) | Self::List(_) | Self::Level(_) => {}
        }
    }
}
